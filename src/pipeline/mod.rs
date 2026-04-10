use crossbeam_channel::{Receiver, Sender};
use image::ImageFormat;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use rayon::prelude::*;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::Duration;
use std::{fs, io};
use walkdir::WalkDir;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

// ─── Status per file ──────────────────────────────────────────────────────────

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

// ─── Progress events (dikirim dari thread ke UI) ───────────────────────────────

#[derive(Debug, Clone)]
pub enum ProgressEvent {
    Status { path: PathBuf, status: FileStatus },
    Log(String),
}

// ─── Entry point: jalankan pipeline untuk semua file ──────────────────────────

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

fn send_status(tx: &Sender<ProgressEvent>, path: &Path, status: FileStatus) {
    let _ = tx.send(ProgressEvent::Status {
        path: path.to_path_buf(),
        status,
    });
}

fn send_log(tx: &Sender<ProgressEvent>, msg: impl Into<String>) {
    let _ = tx.send(ProgressEvent::Log(msg.into()));
}

fn process_single(kpf_path: &Path, quality: u8, tx: &Sender<ProgressEvent>, calibre_path: &Path) {
    let stem = kpf_path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let parent = kpf_path.parent().unwrap_or(Path::new("."));
    let work_dir = parent.join(format!("__kpf_work_{stem}"));

    send_log(tx, format!("Mulai proses: {}", kpf_path.display()));

    // ── 1. Ekstrak KPF ──
    send_status(tx, kpf_path, FileStatus::Extracting);
    send_log(tx, format!("  Mengekstrak ke {:?}", work_dir));

    if let Err(e) = extract_kpf(kpf_path, &work_dir) {
        send_status(tx, kpf_path, FileStatus::Error(e.clone()));
        send_log(tx, format!("  Gagal ekstrak: {e}"));
        return;
    }

    // ── 2. Temukan folder resources/res ──
    let res_dir = work_dir.join("resources").join("res");
    if !res_dir.exists() {
        let err = "Folder resources/res tidak ditemukan".to_string();
        send_status(tx, kpf_path, FileStatus::Error(err.clone()));
        send_log(tx, format!("  Error: {err}"));
        let _ = fs::remove_dir_all(&work_dir);
        return;
    }

    // ── 3. Hapus semua kecuali folder resources ──
    if let Err(e) = keep_only_resources(&work_dir) {
        send_status(tx, kpf_path, FileStatus::Error(e.clone()));
        send_log(tx, format!("  Gagal membersihkan folder kerja: {e}"));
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

    let total_images = images.len() as u32;
    send_log(tx, format!("  Ditemukan {} file gambar", total_images));

    if total_images > 0 {
        // ── 5. Kompres gambar secara paralel dengan progress real‑time ──
        let processed = Arc::new(AtomicU32::new(0));
        let processed_clone = Arc::clone(&processed);
        let tx_progress = tx.clone();
        let kpf_path_clone = kpf_path.to_path_buf();
        let total = total_images;

        // Thread pengirim progress setiap 100 ms
        let progress_handle = thread::spawn(move || {
            while processed_clone.load(Ordering::Relaxed) < total {
                let current = processed_clone.load(Ordering::Relaxed);
                let _ = tx_progress.send(ProgressEvent::Status {
                    path: kpf_path_clone.clone(),
                    status: FileStatus::CompressingImages { current, total },
                });
                thread::sleep(Duration::from_millis(100));
            }
            // Kirim final setelah selesai
            let _ = tx_progress.send(ProgressEvent::Status {
                path: kpf_path_clone,
                status: FileStatus::CompressingImages {
                    current: total,
                    total,
                },
            });
        });

        // Proses paralel
        images.par_iter().for_each(|img_path| {
            if let Err(e) = compress_image(img_path, quality) {
                log::warn!("Gagal kompres {:?}: {}", img_path, e);
                send_log(tx, format!("    ⚠ Gagal kompres {:?}: {}", img_path, e));
            }
            processed.fetch_add(1, Ordering::Relaxed);
        });

        progress_handle.join().unwrap();
    }

    // ── 6. Repack ke .kpf baru ──
    send_status(tx, kpf_path, FileStatus::Repacking);
    send_log(tx, "  Mengemas ulang KPF...".to_string());
    let new_kpf = parent.join(format!("{stem}_compressed.kpf"));
    if let Err(e) = repack_to_kpf(&work_dir, &new_kpf) {
        send_status(tx, kpf_path, FileStatus::Error(e.clone()));
        send_log(tx, format!("  Gagal mengemas ulang: {e}"));
        let _ = fs::remove_dir_all(&work_dir);
        return;
    }

    // ── 7. Jalankan calibre-debug ──
    send_status(tx, kpf_path, FileStatus::Converting);
    send_log(tx, "  Menjalankan calibre-debug...".to_string());
    let kfx_out = parent.join(format!("{stem}.kfx"));
    if let Err(e) = run_calibre(calibre_path, &new_kpf, &kfx_out) {
        send_status(tx, kpf_path, FileStatus::Error(e.clone()));
        send_log(tx, format!("  Gagal konversi ke KFX: {e}"));
        let _ = fs::remove_dir_all(&work_dir);
        let _ = fs::remove_file(&new_kpf);
        return;
    }

    // ── 8. Bersihkan file sementara ──
    let _ = fs::remove_dir_all(&work_dir);
    let _ = fs::remove_file(&new_kpf);
    let _ = fs::remove_file(kpf_path);

    send_status(tx, kpf_path, FileStatus::Done);
    send_log(tx, format!("  ✅ Selesai: {}", kfx_out.display()));
}

// ─── Helpers ──────────────────────────────────────────────────────────────────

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

/// Kompres + resize gambar agar optimal untuk Kindle
pub fn compress_image(path: &Path, quality: u8) -> Result<(), String> {
    // 1. Baca file
    let bytes = fs::read(path).map_err(|e| e.to_string())?;

    // 2. Deteksi format
    let format = image::guess_format(&bytes).unwrap_or(ImageFormat::Jpeg);

    match format {
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP => {
            // 3. Decode image
            let img = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;

            // 🔥 4. Resize ke resolusi Kindle (aspect ratio aman)
            let max_width = 1200;
            let max_height = 1600;

            let resized = img.resize(max_width, max_height, FilterType::Lanczos3);

            // 5. Encode ke JPEG
            let mut out_buf = Cursor::new(Vec::new());

            let mut encoder = JpegEncoder::new_with_quality(&mut out_buf, quality);
            encoder.encode_image(&resized).map_err(|e| e.to_string())?;

            // 6. Overwrite file
            fs::write(path, out_buf.into_inner()).map_err(|e| e.to_string())?;
        }
        _ => {
            // Format lain tidak diproses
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
            io::copy(&mut f, &mut zip).map_err(|e| e.to_string())?;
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

// ─── Public channel helper (bounded untuk mencegah antrian tak terbatas) ─────

pub fn make_channel() -> (Sender<ProgressEvent>, Receiver<ProgressEvent>) {
    crossbeam_channel::bounded(100) // Batasi buffer 100 event
}
