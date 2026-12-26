//! Puts screenshots side by side for comparing them: `cargo run --example sheet -- <out.png> <columns> <a.png> <b.png> …`

use image::{GenericImage, Rgba, RgbaImage, imageops};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [out, columns, files @ ..] = arguments.as_slice() else { panic!("<out.png> <columns> <files…>") };
    let columns: usize = columns.parse().expect("number of columns");
    // The pictures have two pixels per point.
    let pictures: Vec<RgbaImage> = files
        .iter()
        .map(|file| {
            let picture = image::open(file).unwrap_or_else(|error| panic!("{file}: {error}")).to_rgba8();
            imageops::resize(&picture, picture.width() / 2, picture.height() / 2, imageops::FilterType::Triangle)
        })
        .collect();
    let rows: Vec<&[RgbaImage]> = pictures.chunks(columns).collect();
    let gap = 8;
    let width = rows.iter().map(|row| row.iter().map(|p| p.width() + gap).sum::<u32>()).max().unwrap_or(0);
    let height = rows.iter().map(|row| row.iter().map(|p| p.height() + gap).max().unwrap_or(0)).sum();
    let mut sheet = RgbaImage::from_pixel(width, height, Rgba([90, 90, 90, 255]));
    let mut y = 0;
    for row in rows {
        let mut x = 0;
        for picture in row {
            sheet.copy_from(picture, x, y).unwrap();
            x += picture.width() + gap;
        }
        y += row.iter().map(|p| p.height() + gap).max().unwrap_or(0);
    }
    sheet.save(out).unwrap();
}
