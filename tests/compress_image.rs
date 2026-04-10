use image::RgbImage;
use kpf_comic_reducer::compress_image;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

#[test]
fn test_compress_jpg_large_image() {
    let input_path = Path::new("./test_input.jpg");
    // let comic_path = Path::new("./rsrc1AD");

    // 1. Generate dummy image (3429x5000)
    let img: RgbImage = RgbImage::new(3429, 5000);

    // 2. Save sebagai JPEG (quality tinggi biar besar)
    let file = File::create(input_path).unwrap();
    let mut writer = BufWriter::new(file);

    img.write_to(&mut writer, image::ImageFormat::Jpeg).unwrap();

    // 3. Ambil size original
    let original_size = std::fs::metadata(input_path).unwrap().len();
    // println!("original_size: {:.2} MB", byte_to_mb(original_size));

    // let comic_size = fs::metadata(comic_path).unwrap().len();
    // println!("comic_size_original : {:.2} MB", byte_to_mb(comic_size));

    // 4. Compress
    compress_image(input_path, 50).unwrap();
    // compress_image(comic_path, 75).unwrap();
    // 5. Ambil size hasil
    let compressed_size = std::fs::metadata(input_path).unwrap().len();
    // let comic_compress_size = fs::metadata(comic_path).unwrap().len();
    // println!("compressed_size: {:.2} MB", byte_to_mb(compressed_size));
    // println!(
    //     "comic_size_compress: {:.2}MB",
    //     byte_to_mb(comic_compress_size)
    // );

    // 6. Assert hasil lebih kecil
    assert!(
        compressed_size < original_size,
        "Compressed image harus lebih kecil"
    );

    // 7. Cleanup (optional tapi bagus)
    // let _ = std::fs::remove_file(input_path);
    // let _ = std::fs::remove_file(output_path);
}
//
// fn byte_to_mb(bytes: u64) -> f64 {
//     bytes as f64 / (1024.0 * 1024.0)
// }
