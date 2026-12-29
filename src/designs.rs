//! The sleep screens: 1072 by 1448, black, white and greys. The one that follows the book is in reading.rs.
use crate::art::*;
use crate::reading::{self, Note};
use crate::text::{Align::*, Fonts, run};

#[derive(Clone, Default, Debug)]
pub struct Book {
    pub title: String,
    pub author: String,
    pub percent: u32,
}
#[derive(Clone, Default, Debug)]
pub struct Year {
    pub label: String,
    pub finished: u32,
    pub minutes: u32,
    pub words: u32,
    pub learned: u32,
    pub months: [u32; 12],
    pub month: usize,
}
#[derive(Clone, Default, Debug)]
pub struct Month {
    pub name: String,
    /// Minutes read on each day of the month.
    pub days: Vec<u32>,
    /// 0 is Monday.
    pub starts: usize,
    pub finished: u32,
}
/// All that a picture can show.
#[derive(Clone, Default, Debug)]
pub struct Card {
    pub note: Note,
    pub year: Year,
    pub month: Month,
    /// Finished this year, newest first.
    pub shelf: Vec<String>,
    pub reading_now: Book,
    /// "Not synced since Monday"
    pub notice: Option<String>,
}

pub const NAMES: [&str; 4] = ["reading", "year", "moons", "bookshelf"];

const LIT: &str = "Literata-Regular";
const LIT_B: &str = "Literata-Bold";
const LIT_SB: &str = "Literata-SemiBold";
const PLAY: &str = "Playfair-SemiBold";

fn plural(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}
fn time_read(minutes: u32) -> (u32, &'static str) {
    let h = (minutes as f32 / 60.0).round() as u32;
    match (minutes, h) { (1, _) => (1, "minute"), (0..60, _) => (minutes, "minutes"), (_, 1) => (1, "hour"), _ => (h, "hours") }
}

struct Page<'a> {
    f: &'a Fonts,
    out: String,
}
impl Page<'_> {
    fn add(&mut self, s: impl AsRef<str>) { self.out += s.as_ref(); }
    /// One line, made smaller until it fits, cut when that isn't enough.
    #[allow(clippy::too_many_arguments)]
    fn line(&mut self, text: &str, font: &'static str, size: f32, least: f32, x: f32, top: f32, width: f32, align: crate::text::Align, fill: &str) -> f32 {
        let b = self.f.block(&[run(text, font)], width, size, least, 1, 1.25, false);
        self.out += &b.svg(self.f, x, top, align, fill, "");
        b.size
    }
}

impl Card {
    /// Whether the design has something to show.
    pub fn can(&self, design: &str) -> bool {
        match design {
            "reading" => self.note.brief.is_some() || self.note.top.is_some() || !self.note.words.is_empty() || !self.note.quotes.is_empty() || !self.note.seen.is_empty(),
            "bookshelf" => !self.shelf.is_empty() || !self.reading_now.title.is_empty(),
            _ => true,
        }
    }
}

pub fn svg(design: &str, c: &Card, f: &Fonts) -> String {
    let mut p = Page { f, out: String::new() };
    match design {
        "reading" => return reading::svg(&c.note, c.notice.as_deref(), f),
        "moons" => moons(&mut p, c),
        "bookshelf" => bookshelf(&mut p, c),
        _ => year(&mut p, c),
    }
    if let Some(n) = &c.notice {
        let w = f.width(n, "Inter-SemiBold", 28.0) + 48.0;
        p.add(format!(r##"<rect x="{}" y="12" width="{w}" height="50" rx="25" fill="#fff" stroke="#000" stroke-width="3"/>"##, (W - w) / 2.0));
        p.line(n, "Inter-SemiBold", 28.0, 28.0, W / 2.0, 19.0, W, Center, "#000");
    }
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{W}" height="{H}" viewBox="0 0 {W} {H}"><rect width="{W}" height="{H}" fill="#000"/>{}</svg>"##, p.out)
}

fn year(p: &mut Page, c: &Card) {
    let y = &c.year;
    p.add(stars(5, 120, 330.0) + &moon(y.month as f32 / 11.0 * 100.0, 860.0, 190.0, 92.0));
    let size = if y.label.chars().count() > 6 { 64.0 } else { 130.0 };
    p.line(&y.label, PLAY, size, 40.0, 76.0, 112.0, 640.0, Left, "#fff");
    let (n, unit) = time_read(y.minutes);
    let numbers = [(y.finished, if y.finished == 1 { "book finished" } else { "books finished" }.to_string()), (n, format!("{unit} read")), (y.words, if y.words == 1 { "word looked up" } else { "words looked up" }.into()), (y.learned, if y.learned == 1 { "word learned" } else { "words learned" }.into())];
    for (i, (n, name)) in numbers.iter().enumerate() {
        let (x, top) = (76.0 + (i % 2) as f32 * 460.0, 360.0 + (i / 2) as f32 * 230.0);
        p.line(&n.to_string(), PLAY, 128.0, 60.0, x, top, 430.0, Left, "#fff");
        p.line(name, LIT, 34.0, 28.0, x, top + 148.0, 430.0, Left, "#fff");
    }
    let top = y.months.iter().copied().max().unwrap_or(0).max(1) as f32;
    for (i, m) in y.months.iter().enumerate() {
        let (x, w) = (76.0 + i as f32 * 78.0, 62.0);
        let h = if *m > 0 { (*m as f32 / top * 230.0).round().max(8.0) } else { 4.0 };
        p.add(format!(r##"<rect x="{x}" y="{}" width="{w}" height="{h}" rx="3" fill="{}"/>"##, 1090.0 - h, if *m > 0 { "#fff" } else { "#666" }));
        let now = i == y.month;
        p.line(&"JFMAMJJASOND"[i..=i], if now { LIT_B } else { LIT }, 28.0, 28.0, x + w / 2.0, 1102.0, 78.0, Center, if now { "#fff" } else { "#bbb" });
    }
    p.add(r##"<rect x="76" y="1196" width="920" height="3" fill="#fff"/>"##);
    now_reading(p, &c.reading_now, 1222.0);
}

fn now_reading(p: &mut Page, b: &Book, y: f32) {
    if b.title.is_empty() { return }
    p.line("Reading now", LIT, 30.0, 28.0, 76.0, y, 920.0, Left, "#ccc");
    p.line(&b.title, LIT_SB, 46.0, 38.0, 76.0, y + 40.0, 920.0, Left, "#fff");
    p.line(&if b.author.is_empty() { format!("{}% read", b.percent) } else { format!("{}, {}% read", b.author, b.percent) }, LIT, 32.0, 28.0, 76.0, y + 100.0, 920.0, Left, "#fff");
}

/// "v · · · · · · n"

fn moons(p: &mut Page, c: &Card) {
    let m = &c.month;
    p.line(&m.name, PLAY, 130.0, 60.0, 92.0, 112.0, 880.0, Left, "#fff");
    p.line("The fuller the moon, the longer you read", LIT, 36.0, 30.0, 96.0, 282.0, 880.0, Left, "#ccc");
    for (d, minutes) in m.days.iter().enumerate() {
        let cell = d + m.starts;
        let (x, y) = (140.0 + (cell % 7) as f32 * 132.0, 470.0 + (cell / 7) as f32 * 134.0);
        p.add(format!(r##"<circle cx="{x}" cy="{y}" r="44" fill="#262626"/>"##));
        // Full at an hour and a half.
        if *minutes > 0 { p.add(lit((*minutes as f32 / 90.0).clamp(0.08, 1.0), x, y, 44.0, "#f4f4f4")) }
    }
    let (n, unit) = time_read(m.days.iter().sum());
    p.line(&plural(m.days.iter().filter(|d| **d > 0).count() as u32, "day", "days"), LIT_SB, 38.0, 30.0, 96.0, 1310.0, 280.0, Left, "#fff");
    p.line(&format!("{n} {unit}"), LIT_SB, 38.0, 30.0, W / 2.0, 1310.0, 300.0, Center, "#fff");
    p.line(&plural(m.finished, "book", "books"), LIT_SB, 38.0, 30.0, 976.0, 1310.0, 280.0, Right, "#fff");
}

fn bookshelf(p: &mut Page, c: &Card) {
    p.add(r##"<radialGradient id="g" cx=".5" cy=".45" r=".7"><stop offset="0" stop-color="#3a3a3a"/><stop offset="1" stop-color="#050505"/></radialGradient><rect width="1072" height="1448" fill="url(#g)"/>"##);
    let label = if c.year.label.chars().count() > 6 { 64.0 } else { 120.0 };
    p.line(&c.year.label, PLAY, label, 44.0, 76.0, 100.0, 920.0, Left, "#fff");
    p.line(&(plural(c.year.finished, "book", "books") + " finished"), LIT, 38.0, 30.0, 80.0, 246.0, 900.0, Left, "#ccc");
    // The book being read stands first.
    let titles: Vec<&String> = Some(&c.reading_now.title).filter(|t| !t.is_empty()).into_iter().chain(c.shelf.iter().filter(|t| **t != c.reading_now.title)).collect();
    let paint = [("#fff", "#000"), ("#4a4a4a", "#fff"), ("#d0d0d0", "#000"), ("#000", "#fff"), ("#8a8a8a", "#000"), ("#efefef", "#000"), ("#2c2c2c", "#fff")];
    let size = [(118.0, 560.0), (84.0, 500.0), (104.0, 590.0), (72.0, 470.0), (92.0, 540.0), (78.0, 490.0), (96.0, 520.0)];
    let narrow = if titles.len() > 8 { (8.0 / titles.len() as f32).max(0.62) } else { 1.0 };
    let mut x = 100.0;
    for (i, t) in titles.iter().enumerate() {
        let ((bg, fg), (w, h)) = (paint[i % 7], size[i % 7]);
        let w = (w * narrow).max(50.0);
        if x + w > 990.0 { break }
        p.add(format!(r##"<rect x="{x}" y="{}" width="{w}" height="{h}" fill="{bg}" stroke="#777" stroke-width="2"/><rect x="{x}" y="{}" width="{w}" height="4" fill="{fg}"/><rect x="{x}" y="944" width="{w}" height="4" fill="{fg}"/>"##, 980.0 - h, 1010.0 - h));
        let b = p.f.block(&[run(t, "Playfair-Bold")], h - 100.0, if w < 64.0 { 32.0 } else { 38.0 }, 28.0, 1, 1.2, false);
        let inside = b.svg(p.f, 0.0, -b.step / 2.0, Left, fg, "");
        p.add(format!(r##"<g transform="translate({} {}) rotate(90)">{inside}</g>"##, x + w / 2.0, 1032.0 - h));
        x += w + 8.0;
    }
    if x < 800.0 { p.add(format!(r##"<circle cx="{0}" cy="900" r="80" fill="#f4f4f4"/><circle cx="{1}" cy="878" r="14" fill="#ddd"/>"##, x + 96.0, x + 70.0)) }
    p.add(r##"<rect x="70" y="980" width="932" height="22" fill="#fff"/><rect x="70" y="1002" width="932" height="12" fill="#666"/>"##);
    if !c.reading_now.title.is_empty() {
        now_reading(p, &c.reading_now, 1090.0);
        p.add(format!(r##"<rect x="76" y="1262" width="920" height="12" rx="6" fill="#444"/><rect x="76" y="1262" width="{:.0}" height="12" rx="6" fill="#fff"/>"##, 9.2 * c.reading_now.percent.clamp(2, 100) as f32));
    }
}

