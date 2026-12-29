//! The settings page: what is on it, and what a tap does. Drawn like the pictures; screen.rs shows it.
use crate::art::W;
use crate::data::Place;
use crate::designs::NAMES;
use crate::settings::{Settings, Words};
use crate::text::{Align::*, Fonts, run};
use crate::turn::title;
use std::collections::HashSet;

#[derive(Clone, PartialEq, Debug)]
pub enum Tap { Close, Clear, Picture(String), Photos(usize), Designs, Words(Words), Screens, Ssh, Update, Sync }

/// What the page knows besides the settings.
#[derive(Clone, Default)]
pub struct Facts {
    pub photos: Vec<String>,
    /// Designs that have nothing to show now.
    pub empty: HashSet<String>,
    pub next: String,
    pub version: String,
    pub blocked: bool,
    /// None: being switched. Some(""): off. Otherwise how to reach it.
    pub ssh: Option<String>,
    pub sync: String,
    pub busy: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum View { Designs, Photos(usize) }

pub struct Page { pub svg: String, pub zones: Vec<([f32; 4], Tap)> }
impl Page {
    pub fn tap(&self, x: f32, y: f32) -> Option<Tap> {
        self.zones.iter().find(|([a, b, w, h], _)| x >= *a && x < a + w && y >= *b && y < b + h).map(|z| z.1.clone())
    }
}

const R: &str = "Inter-Regular";
const S: &str = "Inter-SemiBold";
const B: &str = "Inter-Bold";
pub const PHOTOS_A_PAGE: usize = 20;
/// The place of the small pictures: also their size in pixels.
pub const THUMB: (u32, u32) = (177, 234);

struct Pen<'a> { f: &'a Fonts, out: String, zones: Vec<([f32; 4], Tap)> }
impl Pen<'_> {
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, t: &str, font: &'static str, size: f32, x: f32, y: f32, width: f32, a: crate::text::Align, fill: &str) -> f32 {
        let b = self.f.block(&[run(t, font)], width, size, 26.0_f32.min(size), 1, 1.25, false);
        self.out += &b.svg(self.f, x, y - b.step / 2.0, a, fill, "");
        b.lines.first().map_or(0.0, |l| self.f.line_width(l, b.size))
    }
    /// An underlined word to tap, ending at `right`.
    fn link(&mut self, t: &str, right: f32, y: f32, tap: Tap) -> f32 {
        let w = self.text(t, B, 30.0, right, y, 500.0, Right, "#000");
        self.out += &format!(r##"<rect x="{}" y="{}" width="{w}" height="3" fill="#000"/>"##, right - w, y + 19.0);
        // Up to the pictures, not into them.
        let up = if y < 200.0 { 45.0 } else { 21.0 };
        self.zones.push(([right - w - 30.0, y - up, w + 86.0, up + 36.0], tap));
        right - w
    }
    fn rule(&mut self, y: f32) { self.out += &format!(r##"<rect x="56" y="{y}" width="960" height="1.5" fill="#999"/>"##) }
    fn row(&mut self, y: f32, name: &str, under: &str) {
        self.rule(y);
        if under.is_empty() { self.text(name, R, 34.0, 56.0, y + 46.0, 560.0, Left, "#000"); return }
        self.text(name, R, 34.0, 56.0, y + 30.0, 640.0, Left, "#000");
        self.text(under, R, 28.0, 56.0, y + 68.0, 700.0, Left, "#444");
    }
    fn switch(&mut self, y: f32, on: bool, tap: Tap) {
        let (fill, knob, x) = if on { ("#000", "#fff", 991.0) } else { ("#fff", "#000", 949.0) };
        self.out += &format!(r##"<rect x="925.5" y="{}" width="89" height="47" rx="23.5" fill="{fill}" stroke="#000" stroke-width="3"/><circle cx="{x}" cy="{}" r="17" fill="{knob}"/>"##, y + 21.5, y + 45.0);
        self.zones.push(([0.0, y, W, 90.0], tap));
    }
    fn button(&mut self, y: f32, t: &str, busy: bool, tap: Tap) {
        let w = self.f.width(t, S, 34.0) + 58.0;
        let ink = if busy { "#888" } else { "#000" };
        self.out += &format!(r##"<rect x="{}" y="{}" width="{w}" height="70" rx="14" fill="#fff" stroke="{ink}" stroke-width="3"/>"##, 1014.5 - w, y - 35.0);
        self.text(t, S, 34.0, 1014.5 - w / 2.0, y, w, Center, ink);
        if !busy { self.zones.push(([1000.0 - w - 20.0, y - 44.0, w + 80.0, 88.0], tap)) }
    }
}

pub fn draw(s: &Settings, f: &Facts, view: View, thumbs: &std::path::Path, fonts: &Fonts) -> Page {
    let mut p = Pen { f: fonts, out: String::new(), zones: vec![] };
    p.text("Felix", B, 50.0, 56.0, 72.0, 600.0, Left, "#000");
    match view {
        View::Designs => { p.text("Close", S, 34.0, 1016.0, 72.0, 300.0, Right, "#000"); p.zones.push(([760.0, 0.0, 312.0, 128.0], Tap::Close)) }
        View::Photos(_) => { p.text("‹ Back", S, 34.0, 1016.0, 72.0, 300.0, Right, "#000"); p.zones.push(([760.0, 0.0, 312.0, 128.0], Tap::Designs)) }
    }
    p.out += r##"<rect x="56" y="126" width="960" height="3" fill="#000"/>"##;
    p.text(if view == View::Designs { "Sleep pictures" } else { "My photos" }, B, 36.0, 56.0, 180.0, 500.0, Left, "#000");
    let there = |n: &String| NAMES.contains(&n.as_str()) || n.strip_prefix("photo:").is_some_and(|n| f.photos.iter().any(|x| x == n));
    let chosen: Vec<&String> = s.selected.iter().filter(|n| there(n)).collect();
    let total = NAMES.len() + f.photos.len();
    let says = match chosen.len() { 0 => format!("Showing all {total}, one by one"), 1 => "Always this one".into(), n => format!("Showing {n}, one by one") };
    let right = if s.selected.is_empty() { 1016.0 } else { p.link("Clear", 1016.0, 180.0, Tap::Clear) - 24.0 };
    p.text(&says, R, 30.0, right, 181.0, 520.0, Right, "#000");

    let tiles: Vec<(String, String)> = match view {
        View::Designs => NAMES.iter().map(|n| (n.to_string(), title(n).to_string())).collect(),
        View::Photos(n) => f.photos.iter().skip(n * PHOTOS_A_PAGE).take(PHOTOS_A_PAGE).map(|n| (format!("photo:{n}"), n.clone())).collect(),
    };
    for (i, (name, label)) in tiles.iter().enumerate() {
        let (x, y) = (56.0 + (i % 5) as f32 * 195.75, 222.0 + (i / 5) as f32 * 292.0);
        let place = chosen.iter().position(|c| *c == name);
        let file = thumbs.join(format!("{}.png", name.replace(':', "-")));
        if f.empty.contains(name) {
            p.out += &format!(r##"<rect x="{x}" y="{y}" width="177" height="234" rx="10" fill="#eee" stroke="#888" stroke-width="2"/>"##);
            let why = match name.as_str() { "chinese" => "No Chinese words yet", "bookshelf" => "No books yet", _ => "No words yet" };
            let b = fonts.block(&[run(why, R)], 150.0, 27.0, 27.0, 4, 1.3, true);
            p.out += &b.svg(fonts, x + 88.5, y + 117.0 - b.height() / 2.0, Center, "#444", "");
        } else if file.is_file() {
            p.out += &format!(r##"<clipPath id="t{i}"><rect x="{x}" y="{y}" width="177" height="234" rx="10"/></clipPath><image clip-path="url(#t{i})" x="{x}" y="{y}" width="177" height="234" xlink:href="{}"/><rect x="{x}" y="{y}" width="177" height="234" rx="10" fill="none" stroke="#888" stroke-width="2"/>"##, crate::text::escape(&file.to_string_lossy()));
        } else {
            p.out += &format!(r##"<rect x="{x}" y="{y}" width="177" height="234" rx="10" fill="#222"/>"##);
        }
        if let Some(n) = place {
            p.out += &format!(r##"<rect x="{}" y="{}" width="183" height="240" rx="12" fill="none" stroke="#000" stroke-width="8"/><circle cx="{2}" cy="{3}" r="27" fill="#fff" stroke="#000" stroke-width="5"/>"##, x - 3.0, y - 3.0, x + 143.0, y + 36.0);
            p.text(&(n + 1).to_string(), B, 30.0, x + 143.0, y + 36.0, 60.0, Center, "#000");
        }
        p.text(label, if place.is_some() { B } else { R }, 28.0, x + 88.5, y + 255.0, 186.0, Center, "#000");
        p.zones.push(([x - 9.0, y - 2.0, 195.0, 288.0], Tap::Picture(name.clone())));
    }

    match view {
        View::Designs => {
            p.text("Page 1 of 2: designs", R, 30.0, 56.0, 822.0, 560.0, Left, "#000");
            p.link("My photos ›", 1016.0, 822.0, Tap::Photos(0));
            p.row(856.0, "Words from", "");
            let mut x = 625.5;
            p.out += r##"<rect x="625.5" y="869.5" width="389" height="63" rx="14" fill="#fff" stroke="#000" stroke-width="3"/>"##;
            for (w, name, wide) in [(Words::Night, "Last night", 178.0), (Words::Week, "7 days", 126.0), (Words::All, "All", 85.0)] {
                let on = s.words == w;
                if on { p.out += &format!(r##"<rect x="{x}" y="869.5" width="{wide}" height="63" rx="12" fill="#000"/>"##) }
                p.text(name, S, 29.0, x + wide / 2.0, 901.0, wide, Center, if on { "#fff" } else { "#000" });
                p.zones.push(([x, 858.0, if w == Words::All { 200.0 } else { wide }, 86.0], Tap::Words(w)));
                x += wide;
            }
            p.row(946.0, "Felix sleep screens", "Off brings back the Kindle's own");
            p.switch(946.0, !s.screens_off, Tap::Screens);
            let under = match &f.ssh { None => "One moment…", Some(a) if a.is_empty() => "Turns itself off after one hour", Some(a) => a };
            p.row(1036.0, "Wi-Fi SSH", under);
            p.switch(1036.0, f.ssh.as_ref().is_some_and(|a| !a.is_empty() && !a.starts_with("Failed")), Tap::Ssh);
            p.row(1126.0, &format!("Version {}", f.version), if f.blocked { "Amazon updates are blocked" } else { "Amazon updates are not blocked" });
            p.button(1171.0, "Check for update", f.busy, Tap::Update);
        }
        View::Photos(n) => {
            if f.photos.is_empty() {
                let b = fonts.block(&[run("No photos yet. Put them in the folder \"photos\" of your kindle-words repository on GitHub, as JPEG or PNG. They come with the next sync.", R)], 820.0, 34.0, 30.0, 6, 1.5, true);
                p.out += &b.svg(fonts, W / 2.0, 620.0, Center, "#000", "");
            } else {
                let pages = f.photos.len().div_ceil(PHOTOS_A_PAGE);
                p.text(&format!("Page {} of {pages}", n + 1), R, 30.0, 56.0, 1290.0, 400.0, Left, "#000");
                if pages > 1 { p.link(if n + 1 < pages { "Next ›" } else { "First ›" }, 1016.0, 1290.0, Tap::Photos((n + 1) % pages)); }
            }
        }
    }
    if view == View::Designs {
        p.rule(1318.0);
        p.text(&f.sync, R, 34.0, 56.0, 1346.0, 640.0, Left, "#000");
        p.text(&format!("Next picture: {}", title(&f.next)), R, 28.0, 56.0, 1385.0, 640.0, Left, "#444");
        p.button(1364.0, "Sync now", f.busy, Tap::Sync);
    }
    Page { svg: format!(r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1072" height="1448"><rect width="1072" height="1448" fill="#fff"/>{}</svg>"##, p.out), zones: p.zones }
}

/// A tap that only changes the settings. True when it did.
pub fn change(s: &mut Settings, tap: &Tap, p: &Place) -> bool {
    match tap {
        Tap::Clear => s.selected.clear(),
        Tap::Picture(n) => s.tap(n),
        Tap::Words(w) if s.words != *w => s.words = *w,
        Tap::Screens => s.screens_off = !s.screens_off,
        _ => return false,
    }
    // Later than any change before, also when the clock was set back.
    s.changed = p.now.max(s.changed + 1);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_button_is_where_it_is_drawn() {
        let fonts = Fonts::new(&[]);
        let f = Facts { photos: (0..45).map(|n| format!("p{n:02}")).collect(), version: "7".into(), ssh: Some(String::new()), ..Default::default() };
        let mut s = Settings { selected: vec!["stars".into()], ..Default::default() };
        let page = draw(&s, &f, View::Designs, std::path::Path::new("/none"), &fonts);
        for (x, y, t) in [(980.0, 72.0, Some(Tap::Close)), (980.0, 180.0, Some(Tap::Clear)), (145.0, 340.0, Some(Tap::Picture("book-cover".into()))), (927.0, 768.0, Some(Tap::Picture("chinese".into()))), (930.0, 822.0, Some(Tap::Photos(0))), (700.0, 901.0, Some(Tap::Words(Words::Night))), (870.0, 901.0, Some(Tap::Words(Words::Week))), (980.0, 901.0, Some(Tap::Words(Words::All))), (970.0, 990.0, Some(Tap::Screens)), (970.0, 1080.0, Some(Tap::Ssh)), (850.0, 1171.0, Some(Tap::Update)), (900.0, 1364.0, Some(Tap::Sync)), (300.0, 1260.0, None)] {
            assert_eq!(page.tap(x, y), t, "{x} {y}");
        }
        for (i, a) in page.zones.iter().enumerate() { for b in &page.zones[i + 1..] {
            let ([x, y, w, h], [x2, y2, w2, h2]) = (a.0, b.0);
            assert!(x + w <= x2 + 0.5 || x2 + w2 <= x + 0.5 || y + h <= y2 + 0.5 || y2 + h2 <= y + 0.5, "{:?} and {:?} overlap", a, b);
        } }
        let photos = draw(&s, &f, View::Photos(2), std::path::Path::new("/none"), &fonts);
        assert_eq!((photos.tap(145.0, 340.0), photos.tap(980.0, 1290.0), photos.tap(980.0, 72.0)), (Some(Tap::Picture("photo:p40".into())), Some(Tap::Photos(0)), Some(Tap::Designs)));
        let p = crate::data::tests::kindle("page", &[]);
        s.changed = p.now + 100;
        assert!(change(&mut s, &Tap::Picture("year".into()), &p) && s.changed == p.now + 101 && s.selected.len() == 2);
        assert!(!change(&mut s, &Tap::Words(Words::Night), &p) && !change(&mut s, &Tap::Sync, &p));
        std::fs::remove_dir_all(&p.home).unwrap();
    }
}
