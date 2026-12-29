//! The Felix page: what is on it, and what a tap does. Drawn like the pictures; screen.rs shows it.
use crate::art::W;
use crate::clips::Clip;
use crate::data::Place;
use crate::designs::NAMES;
use crate::settings::{MOST, Settings};
use crate::text::{Align::*, Fonts, is_cjk, mixed, run};
use crate::turn::title;
use std::collections::HashSet;

#[derive(Clone, PartialEq, Debug)]
pub enum Tap { Close, Picture(String), Less(String), More(String), List(Kind, usize), Home, Screens, Ssh, Update, Sync }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Highlights, Notes }

/// What the page knows besides the settings.
#[derive(Clone, Default)]
pub struct Facts {
    /// Photos that are ready: they can only be chosen in chat.
    pub photos: Vec<String>,
    /// Designs that have nothing to show now.
    pub empty: HashSet<String>,
    pub notes: usize,
    pub highlights: usize,
    /// The pages of the list that is open.
    pub list: Vec<String>,
    pub next: String,
    pub version: String,
    pub blocked: bool,
    /// None: being switched. Some(""): off. Otherwise how to reach it.
    pub ssh: Option<String>,
    pub sync: String,
    pub busy: bool,
}
impl Facts {
    fn there(&self) -> impl Fn(&str) -> bool { |n| NAMES.contains(&n) || n.strip_prefix("photo:").is_some_and(|n| self.photos.iter().any(|x| x == n)) }
}

#[derive(Clone, Copy, PartialEq)]
pub enum View { Home, List(Kind, usize) }

pub struct Page { pub svg: String, pub zones: Vec<([f32; 4], Tap)> }
impl Page {
    pub fn tap(&self, x: f32, y: f32) -> Option<Tap> {
        self.zones.iter().find(|([a, b, w, h], _)| x >= *a && x < a + w && y >= *b && y < b + h).map(|z| z.1.clone())
    }
}

const R: &str = "Inter-Regular";
const S: &str = "Inter-SemiBold";
const B: &str = "Inter-Bold";
/// The place of the small pictures: also their size in pixels.
pub const THUMB: (u32, u32) = (176, 238);
const SHELF: f32 = 496.0;
const ROW: f32 = 102.0;
const LOWER: f32 = 898.0;
const COLUMNS: [f32; 4] = [161.0, 411.0, 661.0, 911.0];

struct Pen<'a> { f: &'a Fonts, out: String, zones: Vec<([f32; 4], Tap)> }
impl Pen<'_> {
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, t: &str, font: &'static str, size: f32, x: f32, y: f32, width: f32, a: crate::text::Align, fill: &str) -> f32 {
        let b = self.f.block(&[run(t, font)], width, size, 26.0_f32.min(size), 1, 1.25, false);
        self.out += &b.svg(self.f, x, y - b.step / 2.0, a, fill, "");
        b.lines.first().map_or(0.0, |l| self.f.line_width(l, b.size))
    }
    fn add(&mut self, s: impl AsRef<str>) { self.out += s.as_ref() }
    fn rect(&mut self, [x, y, w, h]: [f32; 4], rx: f32, fill: &str, stroke: f32) {
        let line = if stroke > 0.0 { format!(r##" stroke="#000" stroke-width="{stroke}""##) } else { String::new() };
        self.add(format!(r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{fill}"{line}/>"##));
    }
    fn board(&mut self, y: f32) { self.rect([36.0, y + 18.0, 1000.0, 9.0], 0.0, "#c4c4c4", 0.0); self.rect([26.0, y, 1020.0, 18.0], 3.0, "#000", 0.0) }
    /// What stands on the board throws a little shadow.
    fn shadow(&mut self, x: f32, y: f32, w: f32, h: f32) { self.add(format!(r##"<path d="M{0} {1}l12 10V{2}H{0}z" fill="#d6d6d6"/>"##, x + w, y + 16.0, y + h)) }
    fn rule(&mut self, y: f32) { self.out += &format!(r##"<rect x="56" y="{y}" width="960" height="1.5" fill="#999"/>"##) }
    fn row(&mut self, y: f32, name: &str, under: &str) {
        self.rule(y);
        self.text(name, S, 33.0, 56.0, y + 33.0, 600.0, Left, "#000");
        self.text(under, R, 27.0, 56.0, y + 72.0, 640.0, Left, "#444");
    }
    fn switch(&mut self, y: f32, on: bool, tap: Tap) {
        let (fill, knob, x) = if on { ("#000", "#fff", 991.0) } else { ("#fff", "#000", 949.0) };
        self.out += &format!(r##"<rect x="925.5" y="{}" width="89" height="47" rx="23.5" fill="{fill}" stroke="#000" stroke-width="3"/><circle cx="{x}" cy="{}" r="17" fill="{knob}"/>"##, y + 27.5, y + 51.0);
        self.zones.push(([0.0, y, W, ROW], tap));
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
    let (name, back, tap) = match view { View::Home => ("Felix", "Close", Tap::Close), View::List(Kind::Notes, _) => ("My notes", "‹ Back", Tap::Home), View::List(..) => ("My highlights", "‹ Back", Tap::Home) };
    p.text(name, B, 50.0, 56.0, 72.0, 600.0, Left, "#000");
    p.text(back, S, 34.0, 1016.0, 76.0, 300.0, Right, "#000");
    p.zones.push(([700.0, 0.0, 372.0, 128.0], tap));
    match view { View::Home => home(&mut p, s, f, thumbs), View::List(kind, n) => list(&mut p, f, kind, n) }
    Page { svg: format!(r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1072" height="1448"><rect width="1072" height="1448" fill="#fff"/>{}</svg>"##, p.out), zones: p.zones }
}

fn home(p: &mut Pen, s: &Settings, f: &Facts, thumbs: &std::path::Path) {
    let chosen = s.chosen(f.there());
    p.text("Sleep pictures", B, 34.0, 56.0, 158.0, 420.0, Left, "#000");
    let says = match &chosen[..] { [one] => format!("Always {}", title(one)), all => format!("Shuffled, {} in a round", all.iter().map(|n| s.times(n)).sum::<u32>()) };
    p.text(&says, R, 29.0, 1016.0, 160.0, 520.0, Right, "#444");
    for (i, name) in NAMES.iter().enumerate() {
        let (c, on) = (COLUMNS[i], chosen.iter().any(|x| x == name));
        let (w, h) = (210.0, 274.0);
        let (x, y) = (c - w / 2.0, SHELF - h);
        p.shadow(x, y, w, h);
        p.rect([x + 2.0, y + 2.0, w - 4.0, h - 4.0], 0.0, "#fff", 4.0);
        if on { p.rect([x + 5.0, y + 5.0, w - 10.0, h - 10.0], 0.0, "#fff", 10.0) }
        let (tx, ty) = (x + 17.0, y + 18.0);
        let file = thumbs.join(format!("{name}.png"));
        if f.empty.contains(*name) {
            p.add(format!(r##"<rect x="{tx}" y="{ty}" width="176" height="238" fill="#eee"/>"##));
            let b = p.f.block(&[run(if *name == "book" { "No book yet" } else { "Nothing to show yet" }, R)], 150.0, 27.0, 27.0, 4, 1.3, true);
            let t = b.svg(p.f, c, ty + 119.0 - b.height() / 2.0, Center, "#444", "");
            p.add(t);
        } else if file.is_file() {
            p.add(format!(r##"<image x="{tx}" y="{ty}" width="176" height="238" xlink:href="{}"/>"##, crate::text::escape(&file.to_string_lossy())));
        } else {
            p.add(format!(r##"<rect x="{tx}" y="{ty}" width="176" height="238" fill="#ddd"/>"##));
        }
        p.add(format!(r##"<rect x="{tx}" y="{ty}" width="176" height="238" fill="none" stroke="#888" stroke-width="1.5"/>"##));
        if on { p.add(format!(r##"<circle cx="{}" cy="{}" r="26" fill="#000" stroke="#fff" stroke-width="5"/><path d="M{} {}l8 8 15 -16" fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>"##, x + w - 8.0, y + 8.0, x + w - 19.0, y + 9.0)) }
        p.text(title(name), if on { B } else { R }, 30.0, c, 550.0, 240.0, Center, "#000");
        p.zones.push(([c - 125.0, 194.0, 250.0, 382.0], Tap::Picture(name.to_string())));
        // How often it comes.
        let (ink, n) = (if on { "#000" } else { "#999" }, s.times(name));
        p.add(format!(r##"<rect x="{}" y="582" width="210" height="64" rx="32" fill="#fff" stroke="{ink}" stroke-width="3"/>"##, c - 105.0));
        for side in [-1.0, 1.0] {
            let q = c + side * 72.0;
            let ink = if on && (if side < 0.0 { n > 1 } else { n < MOST }) { "#000" } else { "#999" };
            p.add(format!(r##"<path d="M{} 602l{} 12l{} 12" fill="none" stroke="{ink}" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/><rect x="{}" y="584" width="2" height="60" fill="#bbb"/>"##, q - side * 6.0, side * 12.0, -side * 12.0, c + side * 40.0 - 1.0));
        }
        p.text(&format!("{n}×"), S, 33.0, c, 614.0, 80.0, Center, ink);
        if on {
            p.zones.push(([c - 125.0, 576.0, 100.0, 84.0], Tap::Less(name.to_string())));
            p.zones.push(([c + 25.0, 576.0, 100.0, 84.0], Tap::More(name.to_string())));
        }
    }
    p.board(SHELF);

    let (w, h, y) = (160.0, 200.0, LOWER - 200.0);
    let x = COLUMNS[0] - 80.0;
    p.shadow(x, y, w, h);
    p.rect([x, y, w, h], 8.0, "#1c1c1c", 0.0);
    p.rect([x + 128.0, y, 8.0, h], 0.0, "#8a8a8a", 0.0);
    p.rect([x + 20.0, y + 42.0, 90.0, 54.0], 4.0, "#fff", 0.0);
    p.rect([x + 32.0, y + 60.0, 66.0, 4.0], 0.0, "#000", 0.0);
    p.rect([x + 32.0, y + 76.0, 42.0, 4.0], 0.0, "#000", 0.0);
    let x = COLUMNS[1] - 80.0;
    p.shadow(x, y, w, h);
    p.rect([x + 2.0, y + 2.0, w - 4.0, h - 4.0], 6.0, "#fff", 4.0);
    p.rect([x + 4.0, y + 4.0, 14.0, h - 8.0], 0.0, "#000", 0.0);
    for (k, long) in [106.0, 106.0, 80.0, 106.0, 106.0, 58.0].into_iter().enumerate() {
        let (at, marked) = (y + 38.0 + k as f32 * 24.0, k == 1 || k == 2);
        if marked { p.rect([x + 31.0, at - 8.0, long + 8.0, 20.0], 3.0, "#c0c0c0", 0.0) }
        p.rect([x + 35.0, at, long, 5.0], 2.0, if marked { "#000" } else { "#999" }, 0.0);
    }
    // Only to look at: books lying down, and a plant on them.
    for (r, fill) in [([606.0, LOWER - 38.0, 366.0, 36.0], "#fff"), ([634.0, LOWER - 76.0, 326.0, 38.0], "#333"), ([620.0, LOWER - 110.0, 316.0, 34.0], "#c8c8c8")] { p.rect(r, 3.0, fill, 4.0) }
    for (r, fill) in [([634.0, LOWER - 38.0, 10.0, 36.0], "#000"), ([936.0, LOWER - 38.0, 10.0, 36.0], "#000"), ([664.0, LOWER - 74.0, 8.0, 34.0], "#ccc")] { p.rect(r, 0.0, fill, 0.0) }
    let (x, b) = (778.0, LOWER - 112.0);
    for ([a, c, d, h, e, g], fill) in [([-31.0, -48.0, -51.0, 100.0, -17.0, -4.0], "#6a6a6a"), ([31.0, 48.0, 51.0, 103.0, 17.0, 4.0], "#6a6a6a"), ([-21.0, -16.0, 0.0, 124.0, 16.0, 21.0], "#222")] {
        p.add(format!(r##"<path d="M{x} {0}C{1} {2} {3} {4} {5} {6}C{7} {8} {9} {10} {x} {0}z" fill="{fill}"/>"##, b - 50.0, x + a, b - 78.0, x + c, b - 100.0, x + d, b - h, x + e, b - 94.0, x + g, b - 72.0));
    }
    p.add(format!(r##"<path d="M{} {}h62l-8 52h-46z" fill="#fff" stroke="#000" stroke-width="4" stroke-linejoin="round"/>"##, x - 31.0, b - 52.0));
    p.rect([x - 36.0, b - 58.0, 72.0, 13.0], 3.0, "#fff", 4.0);
    p.board(LOWER);
    for (c, name, n, kind) in [(COLUMNS[0], "My notes ›", f.notes, Kind::Notes), (COLUMNS[1], "My highlights ›", f.highlights, Kind::Highlights)] {
        p.text(name, S, 30.0, c, 948.0, 250.0, Center, "#000");
        p.text(&if n == 0 { "None yet".into() } else { n.to_string() }, R, 27.0, c, 983.0, 240.0, Center, "#444");
        p.zones.push(([c - 125.0, 664.0, 250.0, 350.0], Tap::List(kind, 0)));
    }

    let y = 1022.0;
    p.row(y, "Felix sleep screens", "Off brings back the Kindle's own");
    p.switch(y, !s.screens_off, Tap::Screens);
    let under = match &f.ssh { None => "One moment…", Some(a) if a.is_empty() => "Turns itself off after one hour", Some(a) => a };
    p.row(y + ROW, "Wi-Fi SSH", under);
    p.switch(y + ROW, f.ssh.as_ref().is_some_and(|a| !a.is_empty() && !a.starts_with("Failed")), Tap::Ssh);
    p.row(y + 2.0 * ROW, &format!("Version {}", f.version), if f.blocked { "Amazon updates are blocked" } else { "Amazon updates are not blocked" });
    p.button(y + 2.5 * ROW, "Check for update", f.busy, Tap::Update);
    p.row(y + 3.0 * ROW, &f.sync, &if f.next.is_empty() { String::new() } else { format!("Next picture: {}", title(&f.next)) });
    p.button(y + 3.5 * ROW, "Sync now", f.busy, Tap::Sync);
}

fn list(p: &mut Pen, f: &Facts, kind: Kind, n: usize) {
    p.rect([56.0, 126.0, 960.0, 3.0], 0.0, "#000", 0.0);
    let pages = f.list.len();
    let Some(page) = f.list.get(n) else {
        let b = p.f.block(&[run(if kind == Kind::Notes { "No notes yet. Select a text in a book and tap Note." } else { "No highlights yet. Select a text in a book and tap Highlight." }, R)], 820.0, 34.0, 30.0, 6, 1.5, true);
        let t = b.svg(p.f, W / 2.0, 620.0, Center, "#000", "");
        p.add(t);
        return;
    };
    p.add(page);
    if pages < 2 { return }
    p.rule(1348.0);
    p.text(&format!("Page {} of {pages}", n + 1), R, 29.0, W / 2.0, 1392.0, 360.0, Center, "#444");
    for (t, there, x, a, left, to) in [("‹ Newer", n > 0, 56.0, Left, 0.0, n.wrapping_sub(1)), ("Older ›", n + 1 < pages, 1016.0, Right, 706.0, n + 1)] {
        p.text(t, S, 32.0, x, 1392.0, 300.0, a, if there { "#000" } else { "#999" });
        if there { p.zones.push(([left, 1330.0, 366.0, 118.0], Tap::List(kind, to))) }
    }
}

const LINE: f32 = 47.0;
const BOTTOM: f32 = 1330.0;
/// A list as pages: by book, the one marked last first, and in it the newest first. A text longer than
/// what is left goes on the next page; only one longer than a whole page is divided.
pub fn pages(all: &[Clip], note: bool, f: &Fonts) -> Vec<String> {
    let mut books: Vec<(&str, Vec<&Clip>)> = vec![];
    for c in all.iter().filter(|c| c.note == note) {
        match books.iter_mut().find(|b| b.0 == c.book) { Some(b) => b.1.push(c), None => books.push((&c.book, vec![c])) }
    }
    let (mut out, mut page, mut y) = (vec![], String::new(), 160.0);
    for (book, l) in books {
        let name = crate::reading::tidy(book, &l[0].author);
        let head = |page: &mut String, y: &mut f32| { let b = f.block(&mixed(&name, B, false), 960.0, 31.0, 31.0, 1, 1.25, false); *page += &b.svg(f, 56.0, *y, Left, "#000", ""); *y += 50.0 };
        let mut headed = false;
        for c in l {
            let mut lines = f.block(&mixed(&c.text, "Literata-Regular", false), 916.0, 34.0, 34.0, usize::MAX, LINE / 34.0, false).lines;
            let under = [c.month.clone(), if c.page.is_empty() { String::new() } else { format!("page {}", c.page) }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
            loop {
                let top = if headed { 0.0 } else { 50.0 };
                let need = top + lines.len() as f32 * LINE + 40.0;
                let whole = need <= BOTTOM - 160.0 - (50.0 - top);
                if y > 160.0 && y + need > BOTTOM && (whole || y + top + 4.0 * LINE > BOTTOM) { out.push(std::mem::take(&mut page)); y = 160.0; headed = false; continue }
                if !headed { head(&mut page, &mut y); headed = true }
                let room = (((BOTTOM - y - 40.0) / LINE) as usize).max(1);
                let rest = if lines.len() > room { lines.split_off(room) } else { vec![] };
                let from = y;
                let b = crate::text::Block { lines: std::mem::take(&mut lines), size: 34.0, step: LINE };
                page += &b.svg(f, 84.0, y, Left, "#000", "");
                y += b.height();
                if rest.is_empty() && !under.is_empty() { let b = f.block(&[run(&under, R)], 900.0, 26.0, 26.0, 1, 1.4, false); page += &b.svg(f, 84.0, y, Left, "#555", ""); y += 36.0 }
                page += &format!(r##"<rect x="56" y="{}" width="6" height="{}" rx="3" fill="{}"/>"##, from + 6.0, y - from - 4.0, if note { "#999" } else { "#000" });
                y += 26.0;
                if rest.is_empty() { break }
                lines = rest;
                out.push(std::mem::take(&mut page)); y = 160.0; headed = false;
            }
        }
        y += 16.0;
    }
    if !page.is_empty() { out.push(page) }
    out
}
/// Whether the list needs the Chinese font.
pub fn chinese(all: &[Clip]) -> bool { all.iter().any(|c| c.text.chars().chain(c.book.chars()).any(is_cjk)) }

/// A tap that only changes the settings. True when it did.
pub fn change(s: &mut Settings, tap: &Tap, f: &Facts, p: &Place) -> bool {
    let done = match tap {
        Tap::Picture(n) => s.tap(n, f.there()),
        Tap::Less(n) => s.step(n, false),
        Tap::More(n) => s.step(n, true),
        Tap::Screens => { s.screens_off = !s.screens_off; true }
        _ => false,
    };
    // Later than any change before, also when the clock was set back.
    if done { s.changed = p.now.max(s.changed + 1) }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    fn apart(page: &Page) {
        for (i, a) in page.zones.iter().enumerate() { for b in &page.zones[i + 1..] {
            let ([x, y, w, h], [x2, y2, w2, h2]) = (a.0, b.0);
            assert!(x + w <= x2 + 0.5 || x2 + w2 <= x + 0.5 || y + h <= y2 + 0.5 || y2 + h2 <= y + 0.5, "{:?} and {:?} overlap", a, b);
        } }
    }
    #[test]
    fn every_button_is_where_it_is_drawn() {
        let fonts = Fonts::new(None);
        let mut f = Facts { version: "7".into(), ssh: Some(String::new()), ..Default::default() };
        let mut s = Settings { selected: vec!["reading".into(), "year".into()], ..Default::default() };
        let none = std::path::Path::new("/none");
        let page = draw(&s, &f, View::Home, none, &fonts);
        for (x, y, t) in [(980.0, 72.0, Some(Tap::Close)), (161.0, 340.0, Some(Tap::Picture("reading".into()))), (411.0, 550.0, Some(Tap::Picture("book".into()))), (911.0, 340.0, Some(Tap::Picture("bookshelf".into()))),
            (89.0, 614.0, Some(Tap::Less("reading".into()))), (161.0, 614.0, None), (233.0, 614.0, Some(Tap::More("reading".into()))), (589.0, 614.0, Some(Tap::Less("year".into()))), (339.0, 614.0, None), (983.0, 614.0, None),
            (161.0, 800.0, Some(Tap::List(Kind::Notes, 0))), (411.0, 950.0, Some(Tap::List(Kind::Highlights, 0))), (800.0, 850.0, None),
            (970.0, 1073.0, Some(Tap::Screens)), (970.0, 1175.0, Some(Tap::Ssh)), (850.0, 1277.0, Some(Tap::Update)), (900.0, 1379.0, Some(Tap::Sync)), (300.0, 1379.0, None)] {
            assert_eq!(page.tap(x, y), t, "{x} {y}");
        }
        apart(&page);
        assert!(page.svg.contains("Shuffled, 7 in a round"));
        let p = crate::data::tests::kindle("page", &[]);
        s.changed = p.now + 100;
        assert!(change(&mut s, &Tap::More("year".into()), &f, &p) && s.changed == p.now + 101 && s.times("year") == 3);
        assert!(change(&mut s, &Tap::Picture("reading".into()), &f, &p) && !change(&mut s, &Tap::Picture("year".into()), &f, &p) && !change(&mut s, &Tap::Sync, &f, &p));
        assert!(draw(&s, &f, View::Home, none, &fonts).svg.contains("Always 12 months"));
        f.list = vec!["<g/>".into(); 3];
        let at = |n| { let l = draw(&s, &f, View::List(Kind::Notes, n), none, &fonts); apart(&l); (l.tap(100.0, 1392.0), l.tap(980.0, 1392.0), l.tap(980.0, 72.0)) };
        assert_eq!(at(0), (None, Some(Tap::List(Kind::Notes, 1)), Some(Tap::Home)));
        assert_eq!(at(2), (Some(Tap::List(Kind::Notes, 1)), None, Some(Tap::Home)));
        assert!(draw(&s, &f, View::List(Kind::Notes, 9), none, &fonts).svg.contains("No notes yet"));
        std::fs::remove_dir_all(&p.home).unwrap();
    }
    #[test]
    fn the_lists_have_everything_once() {
        let fonts = Fonts::new(None);
        let c = |i: usize, note| Clip { note, text: format!("mark{i:03}. {}", "Some words of it. ".repeat(i * 7 % 40)), book: format!("Book {}", i / 9), author: String::new(), page: "5".into(), month: "May 2023".into() };
        let mut all: Vec<Clip> = (0..120).map(|i| c(i, i % 5 == 0)).collect();
        all.push(Clip { text: format!("mark999. {} theveryend", "An endless one. ".repeat(400)), ..c(1, false) });
        let l = pages(&all, false, &fonts);
        let text = l.concat();
        for (i, c) in all.iter().enumerate().filter(|x| x.1.text != all[0].text) { assert_eq!(text.matches(&c.text[..8]).count(), !c.note as usize, "{i}") }
        assert!(text.contains("theveryend") && l.len() > 20 && !text.contains('…'));
        // Nothing lies under the foot, and every page says which book it is.
        for p in &l {
            assert!(p.contains(">Book "));
            for y in p.split(" y=\"").skip(1) { assert!(y.split('"').next().unwrap().parse::<f32>().unwrap() < BOTTOM + 4.0) }
        }
        assert_eq!(pages(&all[..1], true, &fonts).len(), 1);
        assert!(pages(&[], true, &fonts).is_empty() && !chinese(&all) && chinese(&[Clip { text: "山".into(), ..Default::default() }]));
    }
}
