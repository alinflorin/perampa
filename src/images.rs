//! Stamp and logo processing: resize very small, make the near-white background transparent, store as PNG.

use std::io::Cursor;

use anyhow::{anyhow, Result};
use image::{imageops::FilterType, DynamicImage, ImageFormat, Rgba, RgbaImage};

/// Longest side in pixels (about 4 cm at 300 dpi on an A4 quote).
pub const MAX_SIDE: u32 = 480;
/// Upload limit before resizing.
pub const MAX_UPLOAD_BYTES: usize = 16 * 1024 * 1024;

/// Pixels whose darkest channel is at least this are fully transparent.
const WHITE_FULL: u8 = 235;
/// Pixels whose darkest channel is below this are fully opaque; in between the alpha ramps.
const WHITE_START: u8 = 200;

pub fn process(bytes: &[u8]) -> Result<Vec<u8>> {
    if bytes.is_empty() {
        return Err(anyhow!("empty file"));
    }
    if bytes.len() > MAX_UPLOAD_BYTES {
        return Err(anyhow!("file is larger than 16 MB"));
    }
    let img = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()?
        .decode()
        .map_err(|e| anyhow!("unsupported or corrupted image: {e}"))?;
    let img = if img.width() > MAX_SIDE || img.height() > MAX_SIDE { img.resize(MAX_SIDE, MAX_SIDE, FilterType::Triangle) } else { img };
    let mut rgba = img.to_rgba8();
    knock_out_white(&mut rgba);
    let mut out = Vec::new();
    DynamicImage::ImageRgba8(rgba).write_to(&mut Cursor::new(&mut out), ImageFormat::Png)?;
    Ok(out)
}

fn knock_out_white(img: &mut RgbaImage) {
    for Rgba([r, g, b, a]) in img.pixels_mut() {
        let m = (*r).min(*g).min(*b);
        let factor = if m >= WHITE_FULL {
            0u32
        } else if m <= WHITE_START {
            255
        } else {
            255 * u32::from(WHITE_FULL - m) / u32::from(WHITE_FULL - WHITE_START)
        };
        *a = ((u32::from(*a) * factor) / 255) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_of(img: RgbaImage) -> Vec<u8> {
        let mut out = Vec::new();
        DynamicImage::ImageRgba8(img).write_to(&mut Cursor::new(&mut out), ImageFormat::Png).unwrap();
        out
    }

    fn decode(bytes: &[u8]) -> RgbaImage {
        image::load_from_memory(bytes).unwrap().to_rgba8()
    }

    #[test]
    fn white_background_becomes_transparent_and_ink_stays() {
        let mut img = RgbaImage::from_pixel(100, 100, Rgba([255, 255, 255, 255]));
        for x in 40..60 {
            for y in 40..60 {
                img.put_pixel(x, y, Rgba([10, 20, 120, 255]));
            }
        }
        let out = decode(&process(&png_of(img)).unwrap());
        assert_eq!(out.get_pixel(2, 2).0[3], 0, "background is transparent");
        assert_eq!(out.get_pixel(50, 50).0, [10, 20, 120, 255], "ink is untouched");
    }

    #[test]
    fn large_images_are_resized_to_max_side_keeping_aspect() {
        let img = RgbaImage::from_pixel(1920, 960, Rgba([0, 0, 0, 255]));
        let out = decode(&process(&png_of(img)).unwrap());
        assert_eq!((out.width(), out.height()), (480, 240));
    }

    #[test]
    fn small_images_are_not_upscaled() {
        let img = RgbaImage::from_pixel(120, 80, Rgba([0, 0, 0, 255]));
        let out = decode(&process(&png_of(img)).unwrap());
        assert_eq!((out.width(), out.height()), (120, 80));
    }

    #[test]
    fn rejects_garbage_empty_and_oversized() {
        assert!(process(b"not an image").is_err());
        assert!(process(b"").is_err());
        assert!(process(&vec![0u8; MAX_UPLOAD_BYTES + 1]).is_err());
    }

    #[test]
    fn light_grey_paper_shadow_is_partially_transparent() {
        let img = RgbaImage::from_pixel(10, 10, Rgba([218, 218, 218, 255]));
        let out = decode(&process(&png_of(img)).unwrap());
        let a = out.get_pixel(5, 5).0[3];
        assert!(a > 0 && a < 255, "alpha was {a}");
    }
}
