//! The ten sleep screens: 1072 by 1448, black, white and greys. No text under 28 pixels.
use crate::art::*;
use crate::text::{Align::*, Fonts, Run, escape, is_cjk, run};

#[derive(Clone, Default, Debug)]
pub struct Book {
    pub title: String,
    pub author: String,
    pub percent: u32,
    /// A JPEG or PNG on the Kindle.
    pub cover: Option<String>,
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
    /// The word's key, as Felix has it.
    pub key: String,
    pub word: String,
    pub sentence: [String; 3],
    pub meaning: String,
    pub reading: String,
    /// The book of the word.
    pub book: Book,
    pub others: Vec<(String, String)>,
    pub repeated: Vec<(String, u32)>,
    /// The words of the last evening or day of reading, newest first, and how that is called.
    pub night: Vec<String>,
    pub night_label: String,
    pub night_count: u32,
    pub night_book: String,
    pub year: Year,
    pub month: Month,
    /// Finished this year, newest first.
    pub shelf: Vec<String>,
    pub reading_now: Book,
    pub seed: u32,
    /// "Not synced since Monday"
    pub notice: Option<String>,
}

pub const NAMES: [&str; 10] = ["book-cover", "landscape", "ipad", "year", "quote", "remember", "stars", "moons", "bookshelf", "chinese"];

const LIT: &str = "Literata-Regular";
const LIT_B: &str = "Literata-Bold";
const LIT_SB: &str = "Literata-SemiBold";
const LIT_I: &str = "Literata-Italic";
const PLAY: &str = "Playfair-SemiBold";
const INTER: &str = "Inter-Regular";
const INTER_B: &str = "Inter-Bold";

fn plural(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}
fn time_read(minutes: u32) -> (u32, &'static str) {
    let h = (minutes as f32 / 60.0).round() as u32;
    match (minutes, h) { (1, _) => (1, "minute"), (0..60, _) => (minutes, "minutes"), (_, 1) => (1, "hour"), _ => (h, "hours") }
}
fn join(parts: &[&str]) -> String {
    parts.iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(", ")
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
    pub fn is_chinese(&self) -> bool { self.word.chars().any(is_cjk) }
    fn sentence_runs(&self, font: &'static str, strong: &'static str, underline: bool) -> Vec<Run> {
        let [a, b, c] = &self.sentence;
        vec![run(a, font), Run { underline, ..run(b, strong) }, run(c, font)]
    }
    /// Whether the design has something to show.
    pub fn can(&self, design: &str) -> bool {
        match design {
            "year" | "moons" => true,
            "bookshelf" => !self.shelf.is_empty() || !self.reading_now.title.is_empty(),
            "stars" => self.night.len() > 1,
            "quote" | "remember" => !self.word.is_empty() && !self.sentence[1].is_empty(),
            _ => !self.word.is_empty(),
        }
    }
}

pub fn svg(design: &str, c: &Card, f: &Fonts) -> String {
    let mut p = Page { f, out: String::new() };
    match design {
        "landscape" => landscape(&mut p, c),
        "ipad" => ipad(&mut p, c),
        "year" => year(&mut p, c),
        "quote" => quote(&mut p, c),
        "remember" => remember(&mut p, c),
        "stars" => star_words(&mut p, c),
        "moons" => moons(&mut p, c),
        "bookshelf" => bookshelf(&mut p, c),
        "chinese" => chinese(&mut p, c),
        _ => book_cover(&mut p, c),
    }
    if let Some(n) = &c.notice {
        let w = f.width(n, "Inter-SemiBold", 28.0) + 48.0;
        p.add(format!(r##"<rect x="{}" y="12" width="{w}" height="50" rx="25" fill="#fff" stroke="#000" stroke-width="3"/>"##, (W - w) / 2.0));
        p.line(n, "Inter-SemiBold", 28.0, 28.0, W / 2.0, 19.0, W, Center, "#000");
    }
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{W}" height="{H}" viewBox="0 0 {W} {H}"><rect width="{W}" height="{H}" fill="#000"/>{}</svg>"##, p.out)
}

fn book_cover(p: &mut Page, c: &Card) {
    p.add(sunrise());
    let under = !c.meaning.is_empty() || !c.reading.is_empty();
    let h = if under { 380.0 } else { 330.0 };
    p.add(format!(r##"<rect x="158" y="168" width="756" height="{}" fill="#000" stroke="#fff" stroke-width="2"/><rect x="168" y="178" width="736" height="{}" fill="#000" stroke="#fff" stroke-width="4"/>"##, h + 16.0, h - 4.0));
    let meaning = p.f.block(&[run(&c.meaning, LIT_SB)], 660.0, 42.0, 32.0, 2, 1.25, true);
    let most = if meaning.lines.len() > 1 { 140.0 } else { 176.0 };
    let word = p.f.block(&[run(&c.word, "Playfair-Bold")], 660.0, most, 44.0, 1, 1.12, false);
    let mut all = word.height();
    if !c.reading.is_empty() { all += 59.0 }
    if !c.meaning.is_empty() { all += 12.0 + meaning.height() }
    let mut y = 176.0 + (h - all) / 2.0;
    p.add(word.svg(p.f, W / 2.0, y, Center, "#fff", ""));
    y += word.height();
    if !c.reading.is_empty() {
        p.line(&c.reading, LIT, 36.0, 28.0, W / 2.0, y + 14.0, 660.0, Center, "#fff");
        y += 59.0;
    }
    if !c.meaning.is_empty() { p.add(meaning.svg(p.f, W / 2.0, y + 12.0, Center, "#fff", "")) }
    let s = p.f.block(&c.sentence_runs(LIT_I, "Literata-BoldItalic", false), 852.0, 37.0, 32.0, 3, 1.42, true);
    p.add(s.svg(p.f, W / 2.0, 1180.0 - s.height() / 2.0, Center, "#fff", ""));
    p.line(&c.book.title, "Playfair-Bold", 42.0, 34.0, W / 2.0, 1276.0, 852.0, Center, "#fff");
    p.line(&join(&[&c.book.author, &format!("{}% read", c.book.percent)]), LIT, 29.0, 28.0, W / 2.0, 1334.0, 852.0, Center, "#fff");
}

const HALO: &str = r##"stroke="#000" stroke-opacity=".45" stroke-width="10" stroke-linejoin="round" paint-order="stroke""##;

fn landscape(p: &mut Page, c: &Card) {
    p.add(format!(r##"<linearGradient id="sky" x1="0" x2="0" y1="0" y2="1"><stop offset=".25" stop-color="#050505"/><stop offset=".75" stop-color="#343434"/></linearGradient><rect width="{W}" height="{H}" fill="url(#sky)"/>{}{}{}"##, stars(c.seed, 150, 400.0), moon(c.book.percent as f32, 780.0, 240.0, 135.0), mountains(c.seed, 40.0, 1.0)));
    let under = !c.meaning.is_empty() || !c.reading.is_empty();
    let mut y = if under { 410.0 } else { 470.0 };
    let word = p.f.block(&[run(&c.word, "Literata-Medium")], 920.0, if c.is_chinese() { 210.0 } else { 190.0 }, 48.0, 1, 1.15, false);
    p.add(word.svg(p.f, 76.0, y, Left, "#fff", HALO));
    y += word.height() + 6.0;
    if !c.reading.is_empty() {
        p.line(&c.reading, LIT, 40.0, 28.0, 76.0, y, 920.0, Left, "#fff");
        y += 60.0;
    }
    if !c.meaning.is_empty() {
        let m = p.f.block(&[run(&c.meaning, LIT_SB)], 920.0, 46.0, 34.0, 2, 1.25, true);
        p.add(m.svg(p.f, 76.0, y, Left, "#fff", HALO));
    }
    let s = p.f.block(&c.sentence_runs(LIT_I, "Literata-BoldItalic", true), 920.0, 40.0, 34.0, 4, 1.5, true);
    p.add(s.svg(p.f, 76.0, 1190.0 - s.height() / 2.0, Left, "#fff", HALO));
    p.line(&join(&[&c.book.title, &c.book.author]), LIT_SB, 32.0, 28.0, 76.0, 1352.0, 780.0, Left, "#fff");
    p.line(&format!("{}%", c.book.percent), LIT_SB, 32.0, 28.0, 996.0, 1352.0, 120.0, Right, "#fff");
}

fn rows(p: &mut Page, list: &[(String, String)], x: f32, mut y: f32, width: f32) {
    for (a, b) in list {
        let room = p.f.width(b, INTER, 33.0).min(width * 0.55);
        p.line(a, INTER_B, 33.0, 28.0, x, y + 11.0, width - room - 20.0, Left, "#fff");
        p.line(b, INTER, 33.0, 28.0, x + width, y + 11.0, width * 0.55, Right, "#fff");
        y += 64.0;
    }
}

fn ipad(p: &mut Page, c: &Card) {
    p.add(mountains(c.seed, -400.0, 0.62));
    p.add(r##"<rect x="56" y="64" width="960" height="560" rx="52" fill="#fff"/>"##);
    let word = p.f.block(&[run(&c.word, INTER_B)], 872.0, 150.0, 44.0, 1, 1.15, false);
    p.add(word.svg(p.f, 100.0, 100.0, Left, "#000", ""));
    let mut y = 100.0 + word.height();
    if !c.reading.is_empty() {
        p.line(&c.reading, INTER, 38.0, 28.0, 100.0, y + 4.0, 872.0, Left, "#000");
        y += 56.0;
    }
    if !c.meaning.is_empty() {
        let m = p.f.block(&[run(&c.meaning, "Inter-SemiBold")], 872.0, 44.0, 34.0, 2, 1.25, true);
        p.add(m.svg(p.f, 100.0, y + 8.0, Left, "#000", ""));
        y += m.height() + 8.0;
    }
    let room = ((584.0 - y - 16.0) / (34.0 * 1.45)).floor().clamp(1.0, 4.0) as usize;
    let s = p.f.block(&c.sentence_runs(INTER, INTER_B, false), 872.0, 37.0, 30.0, room, 1.45, true);
    p.add(s.svg(p.f, 100.0, 584.0 - s.height(), Left, "#000", ""));

    let card = |x: f32, y: f32, w: f32, h: f32| format!(r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="52" fill="#1a1a1a" stroke="#666" stroke-width="2"/>"##);
    p.add(card(57.0, 661.0, 462.0, 722.0));
    match &c.book.cover {
        Some(file) => p.add(format!(r##"<clipPath id="cover"><rect x="100" y="704" width="226" height="360" rx="14"/></clipPath><filter id="grey"><feColorMatrix type="saturate" values="0"/></filter><g clip-path="url(#cover)" filter="url(#grey)"><image x="100" y="704" width="226" height="360" preserveAspectRatio="xMidYMid slice" xlink:href="{}"/></g>"##, escape(file))),
        None => {
            p.add(r##"<rect x="100" y="704" width="226" height="360" rx="14" fill="#fff"/>"##);
            let t = p.f.block(&[run(&c.book.title, INTER_B)], 180.0, 31.0, 28.0, 7, 1.4, false);
            p.add(t.svg(p.f, 122.0, 726.0, Left, "#000", ""));
        }
    }
    let t = p.f.block(&[run(&c.book.title, INTER_B)], 374.0, 42.0, 34.0, 2, 1.2, false);
    p.add(t.svg(p.f, 100.0, 1212.0 - t.height(), Left, "#fff", ""));
    p.line(&c.book.author, INTER, 30.0, 28.0, 100.0, 1218.0, 374.0, Left, "#fff");
    p.add(format!(r##"<rect x="100" y="1280" width="374" height="14" rx="7" fill="#555"/><rect x="100" y="1280" width="{:.0}" height="14" rx="7" fill="#fff"/>"##, 374.0 * (c.book.percent.max(4) as f32) / 100.0));
    p.line(&format!("{}% read", c.book.percent), INTER, 30.0, 28.0, 100.0, 1304.0, 374.0, Left, "#fff");

    let both = !c.others.is_empty() && !c.repeated.is_empty();
    let seen: Vec<_> = c.others.iter().take(if both { 4 } else { 9 }).cloned().collect();
    let again: Vec<_> = c.repeated.iter().take(if both { 3 } else { 9 }).map(|(w, n)| (w.clone(), format!("{n} times"))).collect();
    let mut side = |y: f32, h: f32, title: &str, list: &[(String, String)]| {
        p.add(card(553.0, y + 1.0, 462.0, h - 2.0));
        p.line(title, INTER_B, 33.0, 28.0, 596.0, y + 36.0, 374.0, Left, "#fff");
        rows(p, list, 596.0, y + 90.0, 374.0);
    };
    match (seen.is_empty(), again.is_empty()) {
        (false, false) => {
            side(660.0, 368.0, "Also from this book", &seen);
            side(1064.0, 320.0, "Looked up again", &again);
        }
        (false, true) => side(660.0, 724.0, "Also from this book", &seen),
        (true, false) => side(660.0, 724.0, "Looked up again", &again),
        (true, true) => side(660.0, 724.0, &c.year.label, &[("Words".into(), c.year.words.to_string()), ("Learned".into(), c.year.learned.to_string()), ("Minutes read".into(), c.year.minutes.to_string()), ("Finished".into(), c.year.finished.to_string())]),
    }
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
    p.line(&join(&[&b.author, &format!("{}% read", b.percent)]), LIT, 32.0, 28.0, 76.0, y + 100.0, 920.0, Left, "#fff");
}

fn quote(p: &mut Page, c: &Card) {
    p.add(r##"<text x="76" y="400" font-family="Playfair-Medium" font-size="420" fill="#2b2b2b">“</text><rect x="96" y="1190" width="120" height="6" fill="#fff"/>"##);
    let q = p.f.block(&c.sentence_runs("Playfair-Medium", "Playfair-ExtraBoldItalic", true), 880.0, 132.0, 50.0, 14, 1.14, false);
    // As large as it goes while it still ends above the line.
    let mut q = q;
    let mut size = q.size;
    while q.height() > 890.0 && size > 50.0 {
        size -= 3.0;
        q = p.f.block(&c.sentence_runs("Playfair-Medium", "Playfair-ExtraBoldItalic", true), 880.0, size, 50.0, 17, 1.16, false);
    }
    p.add(q.svg(p.f, 96.0, 250.0, Left, "#fff", ""));
    p.line(&c.book.title, LIT_SB, 40.0, 34.0, 96.0, 1226.0, 880.0, Left, "#fff");
    p.line(&c.book.author, LIT, 32.0, 28.0, 96.0, 1282.0, 880.0, Left, "#bbb");
}

/// "v · · · · · · n"
fn hint(word: &str) -> String {
    let all: Vec<char> = word.chars().collect();
    match all.len() {
        0 => String::new(),
        1 | 2 => all.iter().map(|_| "·").collect::<Vec<_>>().join(" "),
        n if is_cjk(all[0]) => format!("{} {}", all[0], vec!["·"; n - 1].join(" ")),
        n => format!("{} {} {}", all[0], vec!["·"; (n - 2).min(16)].join(" "), all[n - 1]),
    }
}

fn remember(p: &mut Page, c: &Card) {
    p.add(stars(8, 90, 500.0) + &moon(100.0, 536.0, 330.0, 150.0) + &mountains(77, 420.0, 0.7));
    p.line("Do you remember?", LIT, 36.0, 30.0, W / 2.0, 566.0, 880.0, Center, "#ccc");
    // The gap is as wide for every word, and stays in one piece.
    let [a, _, z] = &c.sentence;
    let gap = "_".repeat(6);
    let runs = [run(a, "Literata-Medium"), run(&gap, "Literata-Medium"), run(z, "Literata-Medium")];
    let mut size = 74.0;
    let mut s = p.f.block(&runs, 880.0, size, 40.0, 12, 1.32, true);
    while s.height() > 560.0 && size > 40.0 {
        size -= 2.0;
        s = p.f.block(&runs, 880.0, size, 40.0, 12, 1.32, true);
    }
    p.add(s.svg(p.f, W / 2.0, 640.0, Center, "#fff", ""));
    p.line(&hint(&c.sentence[1]), LIT_SB, 36.0, 28.0, W / 2.0, 1340.0, 880.0, Center, "#fff");
}

fn star_words(p: &mut Page, c: &Card) {
    let at = [[250.0, 330.0], [560.0, 210.0], [740.0, 420.0], [610.0, 560.0], [250.0, 640.0], [480.0, 780.0], [740.0, 720.0], [700.0, 950.0], [380.0, 1000.0], [150.0, 860.0], [540.0, 1130.0]];
    let links = [(0, 1), (1, 2), (2, 3), (3, 0), (3, 5), (4, 5), (5, 6), (5, 8), (8, 9), (6, 7), (7, 10), (8, 10)];
    let words: Vec<&String> = c.night.iter().take(at.len()).collect();
    p.add(stars(c.seed | 1, 330, H));
    for (a, b) in links {
        if a < words.len() && b < words.len() {
            p.add(format!(r##"<path d="M{} {}L{} {}" stroke="#777" stroke-width="2"/>"##, at[a][0], at[a][1], at[b][0], at[b][1]));
        }
    }
    for (i, w) in words.iter().enumerate() {
        let ([x, y], r) = (at[i], if i == 0 { 17.0 } else { 10.0 });
        p.add(format!(r##"<circle cx="{x}" cy="{y}" r="{}" fill="#fff" opacity=".12"/><circle cx="{x}" cy="{y}" r="{r}" fill="#fff"/>"##, r * 3.0));
        let (font, size) = if i == 0 { (LIT_B, 54.0) } else { ("Literata-Medium", 38.0) };
        let b = p.f.block(&[run(w, font)], W - x - 60.0, size, 28.0, 1, 1.25, false);
        p.add(b.svg(p.f, x + 32.0, y - b.step / 2.0, Left, "#fff", r##"stroke="#000" stroke-width="9" stroke-linejoin="round" paint-order="stroke""##));
    }
    p.line(&c.night_label, PLAY, 60.0, 44.0, 76.0, 1262.0, 920.0, Left, "#fff");
    p.line(&join(&[&plural(c.night_count, "word", "words"), &c.night_book]), LIT, 32.0, 28.0, 76.0, 1342.0, 920.0, Left, "#ccc");
}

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

fn chinese(p: &mut Page, c: &Card) {
    p.add(r##"<rect width="1072" height="1448" fill="#f2f2f2"/><circle cx="330" cy="470" r="250" fill="#111"/>"##);
    for i in 0..3 {
        let k = i as f32;
        p.add(format!(r##"<path d="M0 {}C200 {} 380 {} 560 {}S900 {} 1072 {}V1448H0Z" fill="{}"/>"##, 1120.0 + k * 110.0, 1020.0 + k * 120.0, 1160.0 + k * 90.0, 1080.0 + k * 110.0, 1040.0 + k * 120.0, 1120.0 + k * 100.0, grey(190.0 - k * 60.0)));
    }
    // Characters one under the other, columns from right to left. Written one by one: the marks
    // that would have to turn are turned here.
    let mut column = |text: &[char], x: f32, top: f32, size: f32, step: f32, fill: &str, bold: bool| {
        for (i, ch) in text.iter().enumerate() {
            let y = top + i as f32 * step;
            let edge = if bold { format!(r##"stroke="{fill}" stroke-width="{:.1}""##, size / 48.0) } else { String::new() };
            let (dx, dy) = if "，。、".contains(*ch) { (size * 0.55, -size * 0.5) } else { (0.0, 0.0) };
            let turn = if "…—（）《》「」".contains(*ch) { format!(r#"transform="rotate(90 {x} {})""#, y + size / 2.0) } else { String::new() };
            p.add(format!(r##"<text x="{}" y="{}" font-family="Literata-Regular" font-size="{size}" fill="{fill}" text-anchor="middle" {edge} {turn}>{}</text>"##, x + dx, y + size * 0.88 + dy, escape(&ch.to_string())));
        }
    };
    let word: Vec<char> = c.word.chars().take(6).collect();
    let size = if word.len() <= 2 { 270.0 } else { 590.0 / word.len() as f32 };
    column(&word, 952.0 - size / 2.0, 110.0, size, size * 1.02, "#000", true);
    let s: Vec<char> = c.sentence.concat().chars().filter(|c| !c.is_whitespace()).collect();
    let (each, size) = if s.len() <= 21 { (7, 48.0) } else { (9, 38.0) };
    let columns: Vec<&[char]> = s.chunks(each).take(5).collect();
    let (gap, step) = (size * 1.75, size * 1.12);
    let right = 330.0 + (columns.len() as f32 - 1.0) * gap / 2.0;
    for (i, col) in columns.iter().enumerate() {
        column(col, right - i as f32 * gap, 470.0 - each as f32 * step / 2.0, size, step, "#fff", false);
    }
    let mut y = 740.0;
    if !c.reading.is_empty() {
        p.line(&c.reading, LIT, 42.0, 30.0, 952.0, y, 800.0, Right, "#000");
        y += 62.0;
    }
    if !c.meaning.is_empty() {
        let m = p.f.block(&[run(&c.meaning, LIT_B)], 800.0, 50.0, 36.0, 2, 1.25, true);
        p.add(m.svg(p.f, 952.0, y, Right, "#000", ""));
        y += m.height() + 10.0;
    }
    p.line(&c.book.title, LIT, 32.0, 28.0, 952.0, y.max(900.0), 800.0, Right, "#444");
}
