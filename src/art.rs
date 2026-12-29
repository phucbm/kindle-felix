//! The drawings behind the words, made in code: they suit any book.

pub const W: f32 = 1072.0;
pub const H: f32 = 1448.0;

pub struct Random(u32);
impl Random {
    pub fn new(seed: u32) -> Self { Random(seed) }
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f32 / 4294967296.0
    }
}

pub fn grey(n: f32) -> String {
    let n = n.round().clamp(0.0, 255.0) as u8;
    format!("rgb({n},{n},{n})")
}

pub fn stars(seed: u32, count: usize, until: f32) -> String {
    let mut r = Random::new(seed);
    (0..count).map(|_| format!(r#"<circle cx="{:.0}" cy="{:.0}" r="{}" fill="{}"/>"#, r.next() * W, r.next() * until, [0.8, 1.0, 1.6][(r.next() * 3.0) as usize % 3], grey(90.0 + (r.next() * 160.0).floor()))).collect()
}

/// The lit part of a moon, `p` from 0 to 1.
pub fn lit(p: f32, cx: f32, cy: f32, r: f32, fill: &str) -> String {
    if p >= 0.995 {
        return format!(r#"<circle cx="{cx}" cy="{cy}" r="{r}" fill="{fill}"/>"#);
    }
    let edge = (1.0 - 2.0 * p) * r;
    format!(r#"<path d="M{cx} {}A{r} {r} 0 0 1 {cx} {}A{:.1} {r} 0 0 {} {cx} {}Z" fill="{fill}"/>"#, cy - r, cy + r, edge.abs().max(0.1), if edge > 0.0 { 0 } else { 1 }, cy - r)
}

pub fn moon(percent: f32, cx: f32, cy: f32, r: f32) -> String {
    let p = (percent / 100.0).clamp(0.045, 1.0);
    format!(
        r##"<radialGradient id="glow"><stop offset=".45" stop-color="#fff" stop-opacity="{:.2}"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient><radialGradient id="lit" cx=".62" cy=".4" r=".75"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#c8c8c8"/></radialGradient><circle cx="{cx}" cy="{cy}" r="{}" fill="url(#glow)"/><circle cx="{cx}" cy="{cy}" r="{r}" fill="#2c2c2c"/>{}"##,
        0.1 + 0.3 * p, r * 2.1, lit(p, cx, cy, r, "url(#lit)")
    )
}

