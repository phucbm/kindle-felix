//! The screen that follows the book, as a note written by hand: the last books, the words that come next
//! or the reader's highlights, and what was looked up lately.
//! Sizes are fixed: what doesn't fit is left out, never made smaller or squeezed.
use crate::ahead::{self, Next};
use crate::art::{H, W};
use crate::book::{Lang, Reading};
use crate::data::{self, Place};
use crate::settings::Settings;
use crate::text::{Align, Align::*, Fonts, Run, is_cjk};
use std::collections::HashSet;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Quote { pub text: String, pub book: String, pub author: String, pub mark: String }
#[derive(Clone, Default, Debug)]
pub struct Seen { pub word: String, pub sentence: String, pub vi: String }
#[derive(Clone, Default, Debug)]
pub struct Note {
    /// Title and percent, the one being read first.
    pub books: Vec<(String, u32)>,
    pub words: Vec<Next>,
    pub quotes: Vec<Quote>,
    /// Newest first.
    pub seen: Vec<Seen>,
}

const INK: &str = "#000";
const SOFT: &str = "#4c4c4c";
const COLUMN: f32 = 436.0;
/// Between the word and how it is said.
const GAP: f32 = 24.0;
const READING: f32 = 24.0;
const PINYIN: f32 = 29.0;
const QUOTE: f32 = 33.0;
const QUOTE_STEP: f32 = 1.32;
const QUOTE_WIDTH: f32 = 770.0;
const ROW: f32 = 45.0;
const LATELY: f32 = 29.0;
const LEFT_EDGE: f32 = 96.0;
const RIGHT_EDGE: f32 = 976.0;
/// Under this nothing is written.
const FOOT: f32 = 1412.0;

fn word_size(w: &str) -> f32 { if w.chars().any(is_cjk) { 35.0 } else { 33.0 } }
fn reading_size(r: &str) -> f32 { if r.starts_with(['/', '[']) { READING } else { PINYIN } }

/// The same text always gives the same number.
fn seed(s: &str) -> u32 { s.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619)) }

// ---- What is on it ----

/// "Tide_ A Story (Z-Library)" is only how the file is called.
pub fn tidy(title: &str, author: &str) -> String {
    let mut t = title.replace("_ ", ": ").replace('_', " ");
    let low = |s: &str| s.to_lowercase().replace([' ', '-', '.', ','], "");
    let of_author = |s: &str| { let a: Vec<String> = author.split([' ', ',']).map(low).filter(|x| x.chars().count() > 1).collect(); !a.is_empty() && a.iter().all(|x| low(s).contains(x.as_str())) };
    let not_title = |s: &str| ["zlib", "1lib", "libgen", "annasarchive", "ebook", "epub", "mobi", "azw"].iter().any(|x| low(s).contains(x)) || of_author(s);
    for (open, close) in [('(', ')'), ('[', ']')] {
        let mut from = 0;
        while let Some(a) = t[from..].find(open).map(|i| i + from) {
            let Some(b) = t[a..].find(close).map(|i| i + a) else { break };
            if not_title(&t[a + 1..b]) { t.replace_range(a..=b, " ") } else { from = b }
        }
    }
    for x in ["Z-Library", "z-library", "Z Library", "z-lib.org", "Z-Lib"] { t = t.replace(x, " ") }
    if let Some((a, b)) = t.rsplit_once(" - ") && of_author(b) { t = a.into() }
    let out = t.split_whitespace().collect::<Vec<_>>().join(" ").trim_end_matches([' ', '-', ':', '.', ',']).trim_start_matches([' ', '-']).to_string();
    if out.is_empty() { title.trim().into() } else { out }
}

/// A quotation mark around the whole highlight goes: the note draws its own.
fn bare(t: &str) -> String {
    for (a, b) in [('“', '”'), ('"', '"'), ('«', '»'), ('「', '」'), ('‘', '’')] {
        if let Some(x) = t.strip_prefix(a).and_then(|x| x.strip_suffix(b)) && !x.contains([a, b]) { return x.trim().into() }
    }
    t.into()
}

/// Every entry of "My Clippings.txt" that Felix let through, newest first.
fn clippings(p: &Place) -> Vec<Quote> {
    let allowed: HashSet<String> = ahead::lines(p, "answer").iter().filter_map(|l| l.strip_prefix("clip ").map(String::from)).collect();
    if allowed.is_empty() { return vec![] }
    let all = String::from_utf8_lossy(&std::fs::read(&p.clippings).unwrap_or_default()).replace(['\u{feff}', '\r'], "");
    let mut had = HashSet::new();
    all.split("==========").collect::<Vec<_>>().into_iter().rev().filter_map(|e| {
        let mut l = e.trim_start_matches('\n').splitn(3, '\n');
        let (head, _, text) = (l.next()?.trim(), l.next()?, l.next()?);
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let mark = ahead::mark(&text);
        if !allowed.contains(&mark) || !had.insert(mark.clone()) { return None }
        // "Title (Writer, Anna)": the last brackets.
        let (title, author) = match head.strip_suffix(')').and_then(|h| h.rfind(" (").map(|i| (&h[..i], &h[i + 2..]))) { Some((t, a)) => (t, data::author(a)), None => (head, String::new()) };
        Some(Quote { text: bare(&text), book: title.into(), author, mark })
    }).collect()
}

/// In which order they come: those of this book, then the others; those shown lately last.
/// Each line of `state/quoted` is one picture. `stay`: that of the last one again.
fn in_turn(p: &Place, all: Vec<Quote>, title: &str, one: bool, stay: bool) -> Vec<Quote> {
    let shown = ahead::lines(p, "quoted");
    let at = |m: &str| shown.iter().rposition(|l| l.split(' ').any(|x| x == m)).map_or(0, |i| i + 1);
    let mut out: Vec<(usize, Quote)> = all.into_iter().enumerate().collect();
    out.sort_by_key(|(i, q)| {
        let mine = !title.is_empty() && q.book == title;
        let now = stay && at(&q.mark) == shown.len() && !shown.is_empty();
        // The one under the words is the newest of this book, as long as there is one.
        (!(one && mine), !now, if one && mine { 0 } else { at(&q.mark) }, !mine, *i)
    });
    out.into_iter().map(|(_, q)| q).collect()
}

/// A meaning from the reviews can be long; the first of it is enough here.
fn short(vi: &str) -> String { vi.split([';', '(', '\n']).next().unwrap_or("").trim().trim_end_matches(',').into() }

pub fn gather(p: &Place, s: &Settings, all: &data::All, stay: bool, f: &Fonts) -> Note {
    let _ = s;
    let entries = data::entries(p, 5);
    let mut n = Note { books: entries.iter().map(|e| (tidy(&e.title, &e.author), e.percent as u32)).collect(), ..Default::default() };
    let reading = Reading::now(p);
    if let Some(mut r) = reading && matches!(r.lang, Lang::English | Lang::Chinese) {
        n.words = ahead::coming(p, &mut r, 8, |w| fits(w, f));
    }
    let title = entries.first().map(|e| e.title.trim().to_string()).unwrap_or_default();
    let mut y = 372.0;
    for q in in_turn(p, clippings(p), &title, !n.words.is_empty(), stay) {
        let q = Quote { book: tidy(&q.book, &q.author), ..q };
        if !n.words.is_empty() {
            if quote_lines(&q, f).len() <= 2 { n.quotes.push(q); break }
        } else {
            let h = quote_height(&q, f);
            if quote_lines(&q, f).len() <= 5 && y + h <= 1096.0 { y += h + 66.0; n.quotes.push(q) }
            if n.quotes.len() == 3 { break }
        }
    }
    n.seen = all.lately(20).into_iter().map(|(word, sentence, vi)| Seen { word, sentence, vi: short(&vi) }).collect();
    n
}

/// These were on the picture.
pub fn shown(p: &Place, n: &Note) {
    if !n.words.is_empty() && let Some(r) = Reading::now(p) { ahead::pictured(p, &r, &n.words) }
    if !n.quotes.is_empty() {
        let line = n.quotes.iter().map(|q| q.mark.as_str()).collect::<Vec<_>>().join(" ");
        let mut l = ahead::lines(p, "quoted");
        if l.last() != Some(&line) { l.push(line) }
        let from = l.len().saturating_sub(300);
        let _ = ahead::save(p, "quoted", &l[from..]);
    }
}

// ---- How it is written ----

/// Each letter in the font that has it.
fn hand(f: &Fonts, t: &str, bold: bool) -> Vec<Run> {
    let mut out: Vec<Run> = vec![];
    for c in t.chars() {
        let mark = matches!(c as u32, 0x300..=0x36f);
        let font = match out.last() {
            Some(r) if mark || c == ' ' => r.font,
            _ if is_cjk(c) => "Felix-Chinese",
            _ if f.own("Felix-Hand", c) => "Felix-Hand",
            _ => "Felix-Phonetics",
        };
        match out.last_mut() { Some(r) if r.font == font => r.text.push(c), _ => out.push(Run { text: c.into(), font, underline: false, bold }) }
    }
    out
}
/// All in one font, not from two: phonetics always, pinyin when a letter is missing.
fn said(f: &Fonts, r: &str) -> Run {
    let t = r.replace('ʧ', "tʃ").replace('ʤ', "dʒ").replace(['\u{361}', '\u{35c}'], "");
    let font = if reading_size(r) == PINYIN && t.chars().all(|c| f.own("Felix-Hand", c)) { "Felix-Hand" } else { "Felix-Phonetics" };
    Run { text: t, font, underline: false, bold: false }
}

/// Whether a word with all that belongs to it has room.
pub fn fits(w: &Next, f: &Fonts) -> bool {
    let wide = |t: &str, bold, size| f.line_width(&hand(f, t, bold), size);
    let r = if w.reading.is_empty() { 0.0 } else { GAP + f.line_width(&[said(f, &w.reading)], reading_size(&w.reading)) };
    wide(&w.word, true, word_size(&w.word)) + r <= COLUMN && wide(&w.meaning, false, 32.0) <= COLUMN && wide(&w.vi, false, 29.0) <= COLUMN
}
fn quote_lines(q: &Quote, f: &Fonts) -> Vec<Vec<Run>> { f.block(&hand(f, &q.text, false), QUOTE_WIDTH, QUOTE, QUOTE, 9, QUOTE_STEP, true).lines }
fn quote_height(q: &Quote, f: &Fonts) -> f32 { quote_lines(q, f).len() as f32 * QUOTE * QUOTE_STEP + 42.0 }

struct Pen<'a> { f: &'a Fonts, n: u32, out: String }
impl Pen<'_> {
    /// Between -1 and 1.
    fn r(&mut self) -> f32 {
        self.n = self.n.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.n >> 8) as f32 / 8388608.0 - 1.0
    }
    /// A line as a hand draws it: never quite straight, sometimes a little too long.
    fn line(&mut self, [x1, y1, x2, y2]: [f32; 4], a: f32, w: f32, ink: &str) {
        let len = ((x2 - x1).powi(2) + (y2 - y1).powi(2)).sqrt().max(1.0);
        let n = (len / 70.0).ceil().max(2.0) as usize;
        let (ux, uy) = ((x2 - x1) / len, (y2 - y1) / len);
        let pts: Vec<(f32, f32)> = (0..=n).map(|i| {
            let t = len * i as f32 / n as f32;
            let off = self.r() * a;
            let over = if i == 0 || i == n { self.r() * a * 1.2 } else { 0.0 };
            (x1 + ux * (t + over) - uy * off, y1 + uy * (t + over) + ux * off)
        }).collect();
        let mut d = format!("M{:.1} {:.1}", pts[0].0, pts[0].1);
        for i in 1..n { d += &format!("Q{:.1} {:.1} {:.1} {:.1}", pts[i].0, pts[i].1, (pts[i].0 + pts[i + 1].0) / 2.0, (pts[i].1 + pts[i + 1].1) / 2.0) }
        self.out += &format!(r##"<path d="{d}L{:.1} {:.1}" fill="none" stroke="{ink}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>"##, pts[n].0, pts[n].1);
    }
    /// One line of writing, a touch crooked. `least`: how small it may become; then it is cut.
    #[allow(clippy::too_many_arguments)]
    fn write(&mut self, runs: &[Run], size: f32, least: f32, x: f32, top: f32, width: f32, align: Align, ink: &str) -> f32 {
        let b = self.f.block(runs, width, size, least, 1, 1.25, false);
        let (tilt, dy) = (self.r() * 0.28, self.r() * 1.3);
        self.out += &format!(r##"<g transform="rotate({tilt:.2} {x:.1} {top:.1})">{}</g>"##, b.svg(self.f, x, top + dy, align, ink, ""));
        b.lines.first().map_or(0.0, |l| self.f.line_width(l, b.size))
    }
    fn text(&mut self, t: &str, bold: bool, size: f32, x: f32, top: f32, width: f32, ink: &str) -> f32 {
        let r = hand(self.f, t, bold);
        self.write(&r, size, size, x, top, width, Left, ink)
    }

    fn shelf(&mut self, books: &[(String, u32)]) {
        const FLOOR: f32 = 306.0;
        let mut x = 108.0;
        for (i, (title, percent)) in books.iter().take(5).enumerate() {
            // A book looks the same as long as it is there.
            let own = seed(title);
            let (wide, high, look) = (78.0 + (own % 3) as f32 * 4.0, 218.0 + (own / 3 % 8) as f32 * 4.0, own / 24 % 3);
            let (y, foot) = (FLOOR - high, FLOOR - 52.0);
            // The last book leans on the others.
            let leans = i > 1 && i + 1 == books.len().min(5);
            self.out += &if leans { format!(r##"<g transform="translate(21 -1) rotate(-5 {x} {FLOOR})">"##) } else { "<g>".into() };
            if look == 1 {
                // Shaded with a pencil.
                let mut k = y + 26.0;
                while k < foot + wide * 0.5 - 6.0 {
                    let (a, b) = (k.min(foot - 5.0), (k - wide * 0.5).max(y + 20.0));
                    let (xa, xb) = (x + 5.0 + (k - a) * 2.0, x + 5.0 + (k - b) * 2.0);
                    if xa < x + wide - 6.0 { self.line([xa, a, xb.min(x + wide - 5.0), b], 0.8, 2.0, "#d4d4d4") }
                    k += 9.0;
                }
            }
            for _ in 0..2 { for l in [[x, y, x + wide, y], [x, y, x, FLOOR], [x + wide, y, x + wide, FLOOR]] { self.line(l, 1.4, 2.4, INK) } }
            let mut bands = vec![foot, y + 14.0];
            if look == 2 { bands.extend([y + 21.0, foot - 7.0]) }
            for b in bands { self.line([x + 2.0, b, x + wide - 2.0, b], 1.2, 2.4, INK) }
            let from = if title.chars().count() > 6 { 29.0 } else { 38.0 };
            let b = self.f.block(&hand(self.f, title, true), high - 92.0, from, 26.0, 2, 1.1, true);
            let inside = b.svg(self.f, 0.0, -b.height() / 2.0, Left, INK, "");
            let turn = 90.0 + self.r();
            self.out += &format!(r##"<g transform="translate({} {}) rotate({turn:.1})">{inside}</g>"##, x + wide / 2.0, y + 30.0);
            let p = hand(self.f, &format!("{percent}%"), true);
            self.write(&p, 30.0, 26.0, x + wide / 2.0, FLOOR - 46.0, wide, Center, INK);
            self.out += "</g>";
            x += wide + 5.0;
        }
        for _ in 0..2 { self.line([92.0, 309.0, 980.0, 308.0], 1.8, 3.6, INK) }
    }

    fn header(&mut self, head: &str, second: &str, third: &str) {
        let r = hand(self.f, head, true);
        let wide = self.write(&r, 62.0, 40.0, 972.0, 128.0, 420.0, Right, INK);
        self.line([972.0 - wide, 203.0, 976.0, 199.0], 2.2, 3.6, INK);
        self.line([990.0 - wide, 210.0, 964.0, 207.0], 2.0, 3.0, INK);
        for (t, bold, size, y, ink) in [(second, true, 34.0, 218.0, INK), (third, false, 29.0, 260.0, SOFT)] {
            let r = hand(self.f, t, bold);
            self.write(&r, size, 29.0, 972.0, y, 376.0, Right, ink);
        }
    }

    fn word(&mut self, w: &Next, x: f32, y: f32) {
        let size = word_size(&w.word);
        let wide = self.f.line_width(&hand(self.f, &w.word, true), size);
        // A swipe of a marker behind it.
        let up = self.r();
        self.line([x + 4.0, y + 25.0 + up, x + wide - 3.0, y + 23.0], 1.6, 25.0, "#d6d6d6");
        self.text(&w.word, true, size, x, y, COLUMN, INK);
        let small = reading_size(&w.reading);
        let r = said(self.f, &w.reading);
        self.write(&[r], small, small, x + wide + GAP, y + if small == PINYIN { 3.0 } else { 6.0 }, COLUMN, Left, SOFT);
        self.text(&w.meaning, false, 32.0, x, y + 41.0, COLUMN + 10.0, INK);
        self.text(&w.vi, false, 29.0, x, y + 81.0, COLUMN + 10.0, SOFT);
    }

    fn quote(&mut self, q: &Quote, y: f32) {
        // Two pen strokes, thick at the foot: “
        for dx in [0.0, 30.0] {
            let (a, b) = (104.0 + dx + self.r(), y + 8.0 + self.r());
            let c = |x: f32, y: f32| format!("{:.1} {:.1}", a + x, b + y);
            self.out += &format!(r##"<path d="M{}C{} {} {}C{} {} {}C{} {} {}Z" fill="#000" stroke="#000" stroke-width="3" stroke-linejoin="round"/>"##,
                c(18.0, 0.0), c(4.0, 6.0), c(-3.0, 18.0), c(-1.0, 31.0), c(1.0, 43.0), c(19.0, 42.0), c(18.0, 29.0), c(17.0, 21.0), c(10.0, 19.0), c(6.0, 21.0));
        }
        let lines = quote_lines(q, self.f);
        for (i, l) in lines.iter().enumerate() { self.write(l, QUOTE, QUOTE, 190.0, y + i as f32 * QUOTE * QUOTE_STEP, 800.0, Left, INK); }
        let from = if q.author.is_empty() { q.book.clone() } else { format!("{}, {}", q.book, q.author) };
        self.text(&format!("– {from}"), false, 28.0, 190.0, y + lines.len() as f32 * QUOTE * QUOTE_STEP + 4.0, 780.0, SOFT);
    }

    /// The words looked up, each in its sentence.
    fn lately(&mut self, seen: &[Seen], mut y: f32, step: f32) {
        for s in seen {
            if y + ROW > FOOT + 6.0 { break }
            let vi = hand(self.f, &s.vi, false);
            let right = self.f.line_width(&vi, LATELY).min(330.0);
            let room = RIGHT_EDGE - LEFT_EDGE - if s.vi.is_empty() { 0.0 } else { right + 24.0 };
            let f = self.f;
            let runs = |n: usize| data::around(&s.sentence, &s.word, n);
            let most = s.sentence.chars().count().clamp(12, 120);
            // As much of the sentence around the word as fits.
            let parts = (s.word.chars().count()..=most).rev().map(runs).find(|a| (0..3).map(|i| f.line_width(&hand(f, &a[i], i == 1), LATELY)).sum::<f32>() <= room);
            let parts = parts.filter(|a| !a[1].is_empty()).unwrap_or([String::new(), s.word.clone(), String::new()]);
            let wide: Vec<f32> = (0..3).map(|i| f.line_width(&hand(f, &parts[i], i == 1), LATELY)).collect();
            let line: Vec<Run> = (0..3).flat_map(|i| hand(f, &parts[i], i == 1)).collect();
            self.write(&line, LATELY, LATELY, LEFT_EDGE, y, room, Left, INK);
            let from = LEFT_EDGE + wide[0];
            self.line([from + 1.0, y + 35.0, (from + wide[1]).min(LEFT_EDGE + room) + 2.0, y + 34.0], 1.3, 2.6, INK);
            if !s.vi.is_empty() { self.write(&vi, LATELY, LATELY, RIGHT_EDGE, y, 330.0, Right, SOFT); }
            y += step;
        }
    }
    fn rule(&mut self, y: f32) { self.line([LEFT_EDGE, y, RIGHT_EDGE, y - 2.0], 2.0, 2.4, INK) }
}

/// Where "Looked up lately" begins, when there is something above it.
const LATELY_AT: f32 = 1110.0;

pub fn svg(n: &Note, notice: Option<&str>, f: &Fonts) -> String {
    // From what is on it: the same picture again is the same to the last dot.
    let mut p = Pen { f, n: seed(&format!("{n:?}")), out: format!(r##"<rect width="{W}" height="{H}" fill="#fff"/>"##) };
    p.shelf(&n.books);
    if let Some(t) = notice {
        let r = hand(f, t, false);
        p.write(&r, 28.0, 28.0, 972.0, 66.0, 420.0, Right, INK);
    }
    let book = n.books.first().map(|b| b.0.as_str()).unwrap_or_default();
    let mut y;
    if !n.words.is_empty() {
        p.header("Coming up", &format!("in {book}"), "next 15 minutes");
        // Down the left column first, in the order they come.
        let rows = n.words.len().div_ceil(2).max(1);
        for (i, w) in n.words.iter().take(8).enumerate() {
            let x = LEFT_EDGE + (i / rows) as f32 * 464.0 + p.r() * 3.0;
            p.word(w, x, 350.0 + (i % rows) as f32 * 148.0);
        }
        y = 350.0 + rows as f32 * 148.0;
        if let Some(q) = n.quotes.first() {
            p.rule(y);
            p.quote(q, y + 20.0);
            y += 20.0 + quote_height(q, f) + 19.0;
        }
    } else if !n.quotes.is_empty() {
        p.header("Highlights", "from my books", "a new choice each time");
        let mut at = 372.0;
        for q in &n.quotes { p.quote(q, at); at += quote_height(q, f) + 66.0 }
        y = (at - 26.0).min(LATELY_AT);
    } else {
        p.header("Looked up lately", "", "");
        p.lately(&n.seen, 356.0, 58.0);
        y = H;
    }
    if y < H && !n.seen.is_empty() {
        p.rule(y);
        p.text("Looked up lately", true, 33.0, LEFT_EDGE, y + 14.0, 600.0, INK);
        p.lately(&n.seen, y + 68.0, ROW);
    }
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}">{}</svg>"##, p.out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::{hex, tests::story};
    use crate::data::tests::{kindle, open_book};
    use crate::mobi::tests::{Made, make};
    use std::fs;

    #[test]
    fn titles_as_a_person_would_write_them() {
        for (t, a, want) in [
            ("Tide_ A Long Story (Z-Library)", "Anna Writer", "Tide: A Long Story"), ("The_Quiet_Garden", "", "The Quiet Garden"), ("Tide (Anna Writer) (z-lib.org)", "Anna Writer", "Tide"),
            ("Tide (Writer, Anna)", "Anna Writer", "Tide"), ("Tide - Anna Writer", "Anna Writer", "Tide"), ("Tide (Book 2)", "Anna Writer", "Tide (Book 2)"), ("Tide - A Story", "Anna Writer", "Tide - A Story"),
            ("Tide Z Library", "", "Tide"), ("(Z-Library)", "", "(Z-Library)"), ("Biển (Lê An) [EPUB]", "Lê An", "Biển"), ("Broken (bracket", "", "Broken (bracket"), ("", "", ""),
        ] { assert_eq!(tidy(t, a), want) }
        assert_eq!([bare("“All of it.”"), bare("“One,” said she, “two.”"), bare("\"a\" and \"b\"")], ["All of it.", "“One,” said she, “two.”", "\"a\" and \"b\""].map(String::from));
        assert_eq!([short("đèn lồng; đèn"), short("đi (chậm)"), short("")], ["đèn lồng", "đi", ""].map(String::from));
    }
    #[test]
    fn every_sign_is_there() {
        let f = Fonts::new(None);
        for c in "abcdefhijklmnprstuvwxyzæðŋɑɒɔəɜɛɡɪʃʊʌʒθɹˈˌː/().".chars() { assert!(f.own("Felix-Phonetics", c), "{c}") }
        for c in "ɐɕɖɘɚɝɞɟɠɢɣɤɥɦɧɨɫɬɭɮɯɰɱɲɳɴɵɶɸɺɻɽɾʀʁʂʄʈʉʋʍʎʏʐʑʔʕʘʙʛʜʝʟʡʢβχʰʲʷˠˤˑ˥˦˧˨˩˞‿‖\u{329}\u{32f}\u{30a}\u{32c}\u{32a}\u{31a}\u{303}".chars() { assert!(f.has(c), "{c}") }
        for c in "āáǎàēéěèīíǐìōóǒòūúǔùǖǘǚǜüńňǹ".chars() { assert!(said(&f, &c.to_string()).text.chars().all(|c| f.own("Felix-Phonetics", c)), "{c}") }
        assert_eq!((said(&f, "/t͡ʃɜːʤ/").text.as_str(), said(&f, "lǜ").font, said(&f, "shān").font), ("/tʃɜːdʒ/", "Felix-Phonetics", "Felix-Hand"));
        for c in "ắằẳẵặẾỄộửưđĐỷ“”‘’–—…%&?!:;,.".chars() { assert!(f.own("Felix-Hand", c), "{c}") }
        let f = Fonts::new(Some(&[]));
        for c in "觉得，。！？；：“”《》、…—".chars().filter(|c| is_cjk(*c)) { assert!(f.own("Felix-Chinese", c), "{c}") }
    }
    #[test]
    fn nothing_that_does_not_fit() {
        let f = Fonts::new(None);
        let w = |a: &str, r: &str, m: &str, v: &str| fits(&Next { at: 0, word: a.into(), base: a.into(), reading: r.into(), meaning: m.into(), vi: v.into() }, &f);
        assert!(w("lantern", "/ˈlæntən/", "a lamp you can carry", "đèn lồng"));
        assert!(w("灯笼", "dēnglong", &"灯".repeat(12), "đèn lồng"), "without the Chinese font it is measured the same");
        assert!(!w("characteristically", "/ˌkærəktəˈrɪstɪk(ə)li/", "x", "x"));
        assert!(!w("lantern", "", &"wide ".repeat(12), "x") && !w("灯笼", "", &"灯".repeat(14), "x"));
    }

    fn clip(title: &str, text: &str) -> String { format!("\u{feff}{title}\r\n- Your Highlight on page 5 | Location 60-61 | Added on Friday, January 1, 2027 9:00:00 PM\r\n\r\n{text}\r\n==========\r\n") }

    #[test]
    fn highlights_take_turns() {
        let p = kindle("quotes", &[("2027-01-02 20:00", "glow", "", "I had to glow it.")]);
        let vi = "<p>Những chiếc thuyền nhỏ đi về phía biển.</p>".repeat(400);
        open_book(&p, &make(&Made { text: &vi, ..Default::default() }), 1.0, p.now);
        let texts: Vec<String> = ["one", "two", "three", "four", "five"].iter().map(|n| format!("The {n} boats came home late in the evening.")).collect();
        let mut all: String = texts[..4].iter().map(|t| clip("Tides (Writer, Anna)", t)).collect();
        all += &clip("A Book (Doe, Jane)", &format!("“{}”", texts[4]));
        all += &clip("Tides (Writer, Anna)", "Not let through by Felix at all.");
        fs::write(&p.clippings, all).unwrap();
        let s = Settings::default();
        let f = Fonts::new(None);
        let get = |stay| gather(&p, &s, &data::All::read(&p, &s), stay, &f);
        assert!(get(false).quotes.is_empty(), "nothing before Felix looked at them");
        fs::write(p.state("answer"), texts.iter().enumerate().map(|(i, t)| format!("clip {}\n", ahead::mark(&if i == 4 { format!("“{t}”") } else { t.clone() }))).collect::<String>()).unwrap();
        let names = |n: &Note| n.quotes.iter().map(|q| q.text.split(' ').nth(1).unwrap().to_string()).collect::<Vec<_>>().join(" ");
        let a = get(false);
        assert_eq!(names(&a), "five four three", "of this book first, then the newest");
        assert_eq!((a.quotes[0].book.as_str(), a.quotes[0].author.as_str(), a.quotes[0].text.starts_with("The")), ("A Book", "Jane Doe", true));
        shown(&p, &a);
        assert_eq!(names(&get(true)), "five four three", "the same picture again");
        let b = get(false);
        assert_eq!(names(&b), "two one five", "other ones next time");
        shown(&p, &b);
        let mut again: Vec<String> = get(true).quotes.into_iter().map(|q| q.mark).collect();
        let mut had: Vec<String> = b.quotes.iter().map(|q| q.mark.clone()).collect();
        again.sort();
        had.sort();
        assert_eq!(again, had);
        // An English book with words: one highlight, the newest of this book.
        let text = story();
        let at = |i: usize| text.find(&format!("Keeper {i} ")).unwrap();
        open_book(&p, &make(&Made { text: &text, ..Default::default() }), at(10) as f64 * 100.0 / text.len() as f64, p.now);
        assert_eq!(names(&get(false)).split(' ').count(), 3, "no words were prepared: highlights");
        ahead::take(&p, &format!("ahead {} {}\nnext {} {} {} {} {} {}\nend\n", at(10), at(300), at(20), hex("tower"), hex("tower"), hex("/ˈtaʊə/"), hex("a high building"), hex("tháp"))).unwrap();
        for _ in 0..2 { let n = get(false); assert_eq!((n.words.len(), names(&n).as_str()), (1, "five")); shown(&p, &n) }
        assert_eq!(ahead::lines(&p, "pictured").len(), 1);
        fs::remove_dir_all(&p.home).unwrap();
    }
    #[test]
    fn the_same_again_is_the_same_picture() {
        let f = Fonts::new(None);
        for (name, c) in crate::samples::all() {
            let a = svg(&c.note, c.notice.as_deref(), &f);
            assert_eq!(a, svg(&c.note, c.notice.as_deref(), &f), "{name}");
            assert!(!a.contains("NaN") && !a.contains("inf"), "{name}");
        }
    }
}
