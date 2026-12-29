//! From an SVG to the picture the Kindle shows: 16 greys, no alpha.
use crate::text::Fonts;
use resvg::{tiny_skia, usvg};
use std::path::Path;

pub fn pixels(svg: &str, fonts: &Fonts, w: u32, h: u32) -> Result<Vec<u8>, String> {
    let options = usvg::Options { font_family: "Literata-Regular".into(), ..Default::default() };
    let resolvers = usvg::Resolvers { font: &fonts.resolver, ..Default::default() };
    let tree = usvg::Tree::from_str(svg, &options, &resolvers).map_err(|e| e.to_string())?;
    let mut map = tiny_skia::Pixmap::new(w, h).ok_or("no room")?;
    map.fill(tiny_skia::Color::BLACK);
    let size = tree.size();
    resvg::render(&tree, tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height()), &mut map.as_mut());
    Ok(map.data().chunks_exact(4).map(|p| ((p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114 + 500) / 1000) as u8).collect())
}

/// Written next to it first, then renamed: never half a picture.
pub fn save(grey: &[u8], w: u32, h: u32, to: &Path) -> Result<(), String> {
    let part = to.with_extension("part");
    let file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut e = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    e.set_color(png::ColorType::Grayscale);
    e.set_depth(png::BitDepth::Four);
    e.set_compression(png::Compression::Fast);
    let mut out = Vec::with_capacity((w as usize).div_ceil(2) * h as usize);
    for (y, row) in grey.chunks_exact(w as usize).enumerate() {
        // Spread the rounding a little, so skies have no hard steps.
        const SPREAD: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
        let four: Vec<u8> = row.iter().enumerate().map(|(x, v)| if *v == 0 || *v == 255 { v >> 4 } else { ((*v as i32 + SPREAD[y % 4][x % 4]) / 17).min(15) as u8 }).collect();
        out.extend(four.chunks(2).map(|p| p[0] << 4 | p.get(1).copied().unwrap_or(0)));
    }
    let mut writer = e.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&out).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    std::fs::rename(&part, to).map_err(|e| e.to_string())
}
