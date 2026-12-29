//! The drawings behind the words, made in code: they suit any book.
use std::f32::consts::PI;
use std::fmt::Write;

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

/// A mountain line: rough noise at several sizes, from -1 to 1.
fn noise(seed: u32, points: usize, octaves: u32) -> Vec<f32> {
    let mut r = Random::new(seed);
    let mut out = vec![0.0; points];
    let mut size = 1.0;
    for k in 0..octaves {
        let marks: Vec<f32> = (0..3 * (1 << k) + 2).map(|_| r.next() * 2.0 - 1.0).collect();
        for (i, o) in out.iter_mut().enumerate() {
            let at = i as f32 / (points - 1) as f32 * (marks.len() - 1) as f32;
            let j = (at as usize).min(marks.len() - 2);
            *o += (marks[j] + (marks[j + 1] - marks[j]) * (at - j as f32)) * size;
        }
        size *= 0.52;
    }
    out
}

pub fn grey(n: f32) -> String {
    let n = n.round().clamp(0.0, 255.0) as u8;
    format!("rgb({n},{n},{n})")
}

pub fn mountains(seed: u32, shift: f32, light: f32) -> String {
    let layers = [[890.0, 105.0, 138.0, 160.0], [965.0, 125.0, 106.0, 130.0], [1065.0, 135.0, 70.0, 100.0], [1195.0, 125.0, 38.0, 70.0], [1340.0, 85.0, 8.0, 8.0]];
    let mut out = String::new();
    for (i, [base, height, top, mist]) in layers.into_iter().enumerate() {
        let (n, s) = (270, seed.wrapping_add(i as u32 * 101));
        let (rough, wide) = (noise(s, n, 7), noise(s.wrapping_add(50), n, 3));
        let ys: Vec<f32> = (0..n).map(|x| base + shift - rough[x].abs() * height - wide[x] * height * 0.45).collect();
        let peak = ys.iter().copied().fold(f32::MAX, f32::min);
        let line: Vec<String> = ys.iter().enumerate().map(|(x, y)| format!("{:.1} {y:.1}", x as f32 / (n - 1) as f32 * W)).collect();
        let _ = write!(out, r##"<linearGradient id="m{i}" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1="{peak:.0}" y2="{:.0}"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient><path d="M{}L{W} {H}L0 {H}Z" fill="url(#m{i})"/>"##, peak + 330.0, grey(top * light), grey(mist * light), line.join("L"));
    }
    out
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

/// A sun over waves, as on the cover of an old book.
pub fn sunrise() -> String {
    let (cx, cy) = (536.0_f32, 905.0_f32);
    let at = |r: f32, t: f32| format!("{:.1} {:.1}", cx + r * t.cos(), cy + r * t.sin());
    let mut out = format!(r##"<defs><radialGradient id="ray" gradientUnits="userSpaceOnUse" cx="{cx}" cy="{cy}" r="860"><stop offset=".22" stop-color="#fff"/><stop offset=".62" stop-color="#777"/><stop offset="1" stop-color="#111"/></radialGradient><clipPath id="page"><rect x="62" y="62" width="948" height="1324"/></clipPath></defs><g clip-path="url(#page)">"##);
    for i in 0..36 {
        let (a, b) = (PI * (1.0 + i as f32 / 36.0), PI * (1.0 + (i as f32 + 0.5) / 36.0));
        let _ = write!(out, r##"<path d="M{}L{}L{}L{}Z" fill="url(#ray)"/>"##, at(206.0, a), at(1200.0, a), at(1200.0, b), at(206.0, b));
    }
    for (r, w) in [(180.0, 5), (150.0, 2), (138.0, 2)] {
        let _ = write!(out, r##"<path d="M{} {cy}A{r} {r} 0 0 1 {} {cy}" fill="none" stroke="#fff" stroke-width="{w}"/>"##, cx - r, cx + r);
    }
    let _ = write!(out, r##"<path d="M{} {cy}a118 118 0 0 1 236 0Z" fill="#fff"/>"##, cx - 118.0);
    for row in 0..5 {
        let y = cy + 34.0 + row as f32 * 34.0;
        for c in -8..=8 {
            for s in [34.0, 23.0, 12.0] {
                let _ = write!(out, r##"<path d="M{} {y}a{s} {s} 0 0 1 {} 0" fill="#000" stroke="#fff" stroke-width="2.5"/>"##, cx + c as f32 * 68.0 + if row % 2 == 1 { 34.0 } else { 0.0 } - s, s * 2.0);
            }
        }
    }
    let _ = write!(out, r##"<rect y="{0}" width="{W}" height="400" fill="#000"/><rect x="62" y="{0}" width="948" height="5" fill="#fff"/></g><rect x="36" y="36" width="1000" height="1376" fill="none" stroke="#fff" stroke-width="6"/><rect x="54" y="54" width="964" height="1340" fill="none" stroke="#fff" stroke-width="2"/>"##, cy + 170.0);
    out
}
