//! The owner's photos: turned upright, cut to the screen, in grey.
use crate::turn::{H, W};
use image::{DynamicImage, ImageDecoder, ImageReader, Limits, imageops::FilterType};
use std::path::Path;

pub fn prepare(from: &Path, to: &Path) -> Result<(), String> {
    let e = |e: image::ImageError| e.to_string();
    let mut r = ImageReader::open(from).map_err(|e| e.to_string())?.with_guessed_format().map_err(|e| e.to_string())?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(12000);
    limits.max_image_height = Some(12000);
    limits.max_alloc = Some(180 << 20);
    r.limits(limits);
    let mut d = r.into_decoder().map_err(e)?;
    let turn = d.orientation().map_err(e)?;
    let mut img = DynamicImage::from_decoder(d).map_err(e)?;
    if img.color().has_alpha() {
        let mut white = image::RgbaImage::from_pixel(img.width(), img.height(), image::Rgba([255; 4]));
        image::imageops::overlay(&mut white, &img.to_rgba8(), 0, 0);
        img = white.into();
    }
    let mut img = DynamicImage::ImageLuma8(img.into_luma8());
    img.apply_orientation(turn);
    crate::draw::save(img.resize_to_fill(W, H, FilterType::Triangle).into_luma8().as_raw(), W, H, to)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cuts_to_the_screen_and_refuses_the_rest() {
        let d = std::env::temp_dir().join(format!("felix-photo-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut wide = image::RgbImage::from_pixel(1600, 900, image::Rgb([200, 30, 30]));
        for y in 0..900 { for x in 0..300 { wide.put_pixel(x, y, image::Rgb([0, 0, 0])) } }
        wide.save(d.join("a.jpg")).unwrap();
        prepare(&d.join("a.jpg"), &d.join("a.png")).unwrap();
        let out = image::open(d.join("a.png")).unwrap().into_luma8();
        assert_eq!(out.dimensions(), (W, H));
        assert!(out.pixels().all(|p| p[0] > 40 && p[0] < 130), "the black edge is cut off");
        std::fs::write(d.join("b.heic"), b"\0\0\0\x18ftypheic").unwrap();
        assert!(prepare(&d.join("b.heic"), &d.join("b.png")).is_err() && !d.join("b.png").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
