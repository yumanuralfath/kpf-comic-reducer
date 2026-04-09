use crossbeam_channel::{Receiver, Sender};
use image::ImageFormat;
use std::{
    fs,
    io::{BufWriter, Read, Write},
    path::{Path, PathBuf},
    thread,
};
use walkdir::WalkDir;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

// ── Status per file ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum FileStatus {
    Queued,
    Extracting,
    CompressingImages { current: u32, total: u32 },
    Repacking,
    Converting,
    Done,
    Error(String),
}

impl FileStatus {
    pub fn label(&self) -> String {
        match self {
            Self::Queued => "Menunggu…".into(),
            Self::Extracting => "Mengekstrak…".into(),
            Self::CompressingImages { current, total } => {
                format!("Kompres gambar {current}/{total}")
            }
            Self::Repacking => "Mengemas ulang…".into(),
            Self::Converting => "Konversi ke KFX…".into(),
            Self::Done => "Selesai ✓".into(),
            Self::Error(e) => format!("Error: {e}"),
        }
    }

    pub fn progress(&self) -> f32 {
        match self {
            Self::Queued => 0.0,
            Self::Extracting => 0.10,
            Self::CompressingImages { current, total } => {
                let t = *total as f32;
                if t == 0.0 {
                    0.30
                } else {
                    0.10 + (*current as f32 / t) * 0.60
                }
            }
            Self::Repacking => 0.75,
            Self::Converting => 0.90,
            Self::Done => 1.0,
            Self::Error(_) => 0.0,
        }
    }

    pub fn is_finished(&self) -> bool {
        matches!(self, Self::Done | Self::Error(_))
    }
}

// ── Progress events (dikirim dari thread ke UI) ───────────────────────────────

#[derive(Debug, Clone)]
pub struct ProgressEvent {
    pub path: PathBuf,
    pub status: FileStatus,
}

// ── Entry point: jalankan pipeline untuk semua file ──────────────────────────

pub fn run_pipeline(
    files: Vec<PathBuf>,
    quality: u8,
    tx: Sender<ProgressEvent>,
    calibre_path: PathBuf,
) {
    thread::spawn(move || {
        for path in files {
            process_single(&path, quality, &tx, &calibre_path);
        }
    });
}

fn send(tx: &Sender<ProgressEvent>, path: &Path, status: FileStatus) {
    let _ = tx.send(ProgressEvent {
        path: path.to_path_buf(),
        status,
    });
}

fn process_single(kpf_path: &Path, quality: u8, tx: &Sender<ProgressEvent>, calibre_path: &Path) {
    // ── 1. Ekstrak KPF ──
    send(tx, kpf_path, FileStatus::Extracting);

    let stem = kpf_path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let parent = kpf_path.parent().unwrap_or(Path::new("."));
    let work_dir = parent.join(format!("__kpf_work_{stem}"));

    if let Err(e) = extract_kpf(kpf_path, &work_dir) {
        send(tx, kpf_path, FileStatus::Error(e));
        return;
    }

    // ── 2. Temukan folder resources/res ──
    let res_dir = work_dir.join("resources").join("res");
    if !res_dir.exists() {
        send(
            tx,
            kpf_path,
            FileStatus::Error("Folder resources/res tidak ditemukan".into()),
        );
        let _ = fs::remove_dir_all(&work_dir);
        return;
    }

    // ── 3. Hapus semua kecuali folder resources ──
    if let Err(e) = keep_only_resources(&work_dir) {
        send(tx, kpf_path, FileStatus::Error(e));
        let _ = fs::remove_dir_all(&work_dir);
        return;
    }

    // ── 4. Kumpulkan semua file gambar di res/ ──
    let images: Vec<PathBuf> = WalkDir::new(&res_dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.path().to_path_buf())
        .collect();

    let total = images.len() as u32;

    // ── 5. Kompres gambar satu per satu ──
    for (i, img_path) in images.iter().enumerate() {
        send(
            tx,
            kpf_path,
            FileStatus::CompressingImages {
                current: i as u32 + 1,
                total,
            },
        );
        if let Err(e) = compress_image(img_path, quality) {
            // Log tapi lanjut saja, jangan batalkan seluruh file
            log::warn!("Gagal kompres {:?}: {}", img_path, e);
        }
    }

    // ── 6. Repack ke .kpf baru ──
    send(tx, kpf_path, FileStatus::Repacking);
    let new_kpf = parent.join(format!("{stem}_compressed.kpf"));
    if let Err(e) = repack_to_kpf(&work_dir, &new_kpf) {
        send(tx, kpf_path, FileStatus::Error(e));
        let _ = fs::remove_dir_all(&work_dir);
        return;
    }

    // ── 7. Jalankan calibre-debug ──
    send(tx, kpf_path, FileStatus::Converting);
    let kfx_out = parent.join(format!("{stem}.kfx"));
    if let Err(e) = run_calibre(calibre_path, &new_kpf, &kfx_out) {
        send(tx, kpf_path, FileStatus::Error(e));
        let _ = fs::remove_dir_all(&work_dir);
        let _ = fs::remove_file(&new_kpf);
        return;
    }

    // ── 8. Bersihkan file sementara ──
    let _ = fs::remove_dir_all(&work_dir);
    let _ = fs::remove_file(&new_kpf);
    // Hapus KPF asli
    let _ = fs::remove_file(kpf_path);

    send(tx, kpf_path, FileStatus::Done);
}

// ── Helpers ──────────────────────────────────────────────────────────────────

fn extract_kpf(kpf: &Path, dest: &Path) -> Result<(), String> {
    let file = fs::File::open(kpf).map_err(|e| e.to_string())?;
    let mut archive = ZipArchive::new(file).map_err(|e| e.to_string())?;
    archive.extract(dest).map_err(|e| e.to_string())?;
    Ok(())
}

fn keep_only_resources(work_dir: &Path) -> Result<(), String> {
    for entry in fs::read_dir(work_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        if name.to_str() != Some("resources") {
            let path = entry.path();
            if path.is_dir() {
                fs::remove_dir_all(&path).map_err(|e| e.to_string())?;
            } else {
                fs::remove_file(&path).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

fn compress_image(path: &Path, quality: u8) -> Result<(), String> {
    // Baca raw bytes — file tanpa extension tapi isinya JPEG
    let mut bytes = Vec::new();
    {
        let mut f = fs::File::open(path).map_err(|e| e.to_string())?;
        f.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    }

    // Deteksi format; kalau bukan gambar, skip saja
    let format = image::guess_format(&bytes).unwrap_or(ImageFormat::Jpeg);
    let img = match image::load_from_memory(&bytes) {
        Ok(i) => i,
        Err(_) => return Ok(()), // bukan gambar, lewati
    };

    // Encode ulang sebagai JPEG dengan quality yang dipilih
    let file = fs::File::create(path).map_err(|e| e.to_string())?;
    let mut writer = BufWriter::new(file);

    match format {
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP => {
            let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, quality);
            enc.encode_image(&img).map_err(|e| e.to_string())?;
        }
        _ => {
            // Format lain: tulis ulang apa adanya
            writer.write_all(&bytes).map_err(|e| e.to_string())?;
        }
    }

    Ok(())
}

fn repack_to_kpf(src_dir: &Path, dest_kpf: &Path) -> Result<(), String> {
    let file = fs::File::create(dest_kpf).map_err(|e| e.to_string())?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o644);

    for entry in WalkDir::new(src_dir) {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let rel = path.strip_prefix(src_dir).map_err(|e| e.to_string())?;
        let rel_str = rel.to_string_lossy().replace('\\', "/");

        if rel_str.is_empty() {
            continue;
        }

        if path.is_dir() {
            zip.add_directory(&rel_str, options)
                .map_err(|e| e.to_string())?;
        } else {
            zip.start_file(&rel_str, options)
                .map_err(|e| e.to_string())?;
            let mut f = fs::File::open(path).map_err(|e| e.to_string())?;
            let mut buf = Vec::new();
            f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            zip.write_all(&buf).map_err(|e| e.to_string())?;
        }
    }

    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn run_calibre(calibre: &Path, input: &Path, output: &Path) -> Result<(), String> {
    let status = std::process::Command::new(calibre)
        .args([
            "-r",
            "KFX Output",
            "--",
            &input.to_string_lossy(),
            &output.to_string_lossy(),
        ])
        .status()
        .map_err(|e| format!("Gagal jalankan calibre: {e}"))?;

    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "calibre-debug keluar dengan kode: {}",
            status.code().unwrap_or(-1)
        ))
    }
}

// ── Public channel helper ─────────────────────────────────────────────────────

pub fn make_channel() -> (Sender<ProgressEvent>, Receiver<ProgressEvent>) {
    crossbeam_channel::unbounded()
}
