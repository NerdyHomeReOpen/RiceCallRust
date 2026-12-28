//! `cargo run --example compare -- <pictures of the App> <pictures of --shots> <folder for the result>`
//!
//! For every picture that both folders have: the App's, ours and the difference side by side, and a line that says how much differs.

use std::{error::Error, path::PathBuf};

use image::{GenericImage, Rgba, RgbaImage, imageops};

/// Smaller differences of a colour channel are not visible beside each other.
const VISIBLE: u8 = 40;
const TILE: u32 = 20;

fn distance(a: &Rgba<u8>, b: &Rgba<u8>) -> u8 {
    (0..3).map(|channel| a.0[channel].abs_diff(b.0[channel])).max().unwrap_or(0)
}

/// The smallest difference to a pixel around the same place, so that a text half a pixel further does not count.
fn nearest(a: &Rgba<u8>, other: &RgbaImage, x: u32, y: u32) -> u8 {
    let around = |at: u32, end: u32| at.saturating_sub(1)..(at + 2).min(end);
    around(y, other.height()).flat_map(|y| around(x, other.width()).map(move |x| (x, y))).map(|(x, y)| distance(a, other.get_pixel(x, y))).min().unwrap_or(255)
}

fn main() -> Result<(), Box<dyn Error>> {
    let folders: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let [app, ours, result] = folders.as_slice() else { return Err("three folders are needed".into()) };
    std::fs::create_dir_all(result)?;
    let mut lines = Vec::new();
    let mut names: Vec<_> = std::fs::read_dir(ours)?.filter_map(|entry| Some(entry.ok()?.file_name())).collect();
    names.sort();
    for name in names {
        let (Ok(theirs), Ok(mine)) = (image::open(app.join(&name)), image::open(ours.join(&name))) else { continue };
        let (theirs, mine) = (theirs.into_rgba8(), mine.into_rgba8());
        let (width, height) = (theirs.width().max(mine.width()), theirs.height().max(mine.height()));
        let mut sheet = RgbaImage::from_pixel(width * 3 + 20, height, Rgba([255, 0, 255, 255]));
        sheet.copy_from(&theirs, 0, 0)?;
        sheet.copy_from(&mine, width + 10, 0)?;
        let mut difference = RgbaImage::from_pixel(width, height, Rgba([255, 255, 255, 255]));
        let mut tiles = std::collections::BTreeMap::<(u32, u32), u32>::new();
        let mut count = 0;
        for (x, y, pixel) in difference.enumerate_pixels_mut() {
            let (Some(a), Some(b)) = (theirs.get_pixel_checked(x, y), mine.get_pixel_checked(x, y)) else { continue };
            let amount = nearest(a, &mine, x, y).max(nearest(b, &theirs, x, y));
            let gray = 255 - (distance(a, b) / 4);
            *pixel = if amount > VISIBLE { Rgba([255, 0, 0, 255]) } else { Rgba([gray, gray, gray, 255]) };
            if amount > VISIBLE {
                count += 1;
                *tiles.entry((y / TILE, x / TILE)).or_default() += 1;
            }
        }
        imageops::replace(&mut sheet, &difference, i64::from(width) * 2 + 20, 0);
        sheet.save(result.join(&name))?;
        let share = f64::from(count) * 100.0 / f64::from(width * height);
        let mut worst: Vec<_> = tiles.into_iter().collect();
        worst.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        let places: Vec<String> = worst.iter().take(6).map(|((y, x), count)| format!("{},{}:{count}", x * TILE, y * TILE)).collect();
        let size = if theirs.dimensions() == mine.dimensions() { String::new() } else { format!(" size {:?} not {:?}", mine.dimensions(), theirs.dimensions()) };
        lines.push((share, format!("{share:6.2} %  {}{size}  {}", name.to_string_lossy(), places.join(" "))));
    }
    lines.sort_by(|a, b| b.0.total_cmp(&a.0));
    lines.iter().for_each(|(_, line)| println!("{line}"));
    Ok(())
}
