//! The screen that follows the book, as a note written by hand: what was read last beside the last books,
//! the words that come next, the reader's highlights, and at the foot what was looked up lately.
//! What doesn't fit is left out whole, never cut or squeezed.
use crate::ahead::{self, Brief, Next};
use crate::art::{H, W};
use crate::book::Reading;
use crate::data::{self, Place};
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
    /// Who wrote the one being read.
    pub author: String,
    pub brief: Option<Brief>,
    pub words: Vec<Next>,
    /// In the place of the brief when there is none.
    pub top: Option<Quote>,
    pub quotes: Vec<Quote>,
    /// Newest first.
    pub seen: Vec<Seen>,
    /// What the AI cost this month, in dollars, as Felix says it.
    pub cost: String,
    /// The line at the very end.
    pub sign: String,
    /// When this was drawn: "2027/01/02 20:15".
    pub updated: String,
}

const INK: &str = "#000";
const SOFT: &str = "#4c4c4c";
const COLUMN: f32 = 466.0;
/// Between the word and how it is said.
const GAP: f32 = 24.0;
const READING: f32 = 24.0;
const PINYIN: f32 = 29.0;
const QUOTE: f32 = 33.0;
const QUOTE_STEP: f32 = 1.32;
const QUOTE_WIDTH: f32 = 850.0;
const ROW: f32 = 45.0;
const LATELY: f32 = 29.0;
const LEFT_EDGE: f32 = 56.0;
const RIGHT_EDGE: f32 = 1016.0;
/// Under this nothing is written.
const FOOT: f32 = 1402.0;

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
        let now = stay && !shown.is_empty() && at(&q.mark) == shown.len();
        let place = if now { shown.last().and_then(|l| l.split(' ').position(|x| x == q.mark)).unwrap_or(0) } else { 0 };
        // The one under the words is the newest of this book, as long as there is one.
        (!now, place, !(one && mine), if one && mine { 0 } else { at(&q.mark) }, !mine, *i)
    });
    out.into_iter().map(|(_, q)| q).collect()
}

/// A meaning from the reviews can be long; the first of it is enough here.
fn short(vi: &str) -> String { vi.split([';', '(', '\n']).next().unwrap_or("").trim().trim_end_matches(',').into() }

pub fn gather(p: &Place, all: &data::All, stay: bool, f: &Fonts) -> Note {
    let entries = data::entries(p, 3);
    let mut n = Note { books: entries.iter().map(|e| (tidy(&e.title, &e.author), e.percent as u32)).collect(), author: entries.first().map(|e| e.author.clone()).unwrap_or_default(), ..Default::default() };
    if let Some(mut r) = Reading::now(p) {
        if r.lang.has_words() { n.words = ahead::coming(p, &mut r, 8, |w| fits(w, f)) }
        n.brief = ahead::told(p, &mut r);
    }
    let day = p.zone.day(p.now);
    let ((y, m, d), minute) = (crate::days::date(day), (p.now - p.zone.start(day)) / 60);
    n.updated = format!("{y}/{m:02}/{d:02} {:02}:{:02}", minute / 60, minute % 60);
    for l in ahead::lines(p, "answer") {
        if let Some(c) = l.strip_prefix("cost ").filter(|c| c.len() < 9 && c.parse::<f32>().is_ok()) { n.cost = c.into() }
        if let Some(t) = l.strip_prefix("sign ") { n.sign = t.chars().take(40).collect() }
    }
    n.seen = all.lately(20).into_iter().map(|(word, sentence, vi)| Seen { word, sentence, vi: short(&vi) }).collect();
    let title = entries.first().map(|e| e.title.trim().to_string()).unwrap_or_default();
    let quotes = in_turn(p, clippings(p), &title, !n.words.is_empty(), stay).into_iter().map(|q| Quote { book: tidy(&q.book, &q.author), ..q });
    arrange(n, quotes, f)
}

/// Gives each part its place: the brief or a highlight at the top, and in the middle as many highlights as have room.
pub fn arrange(mut n: Note, quotes: impl IntoIterator<Item = Quote>, f: &Fonts) -> Note {
    let room = shelf_left(&n.books) - 30.0 - LEFT_EDGE;
    n.brief = n.brief.and_then(|b| brief_that_fits(b, room, f));
    n.quotes.clear();
    n.top = None;
    let lines = n.seen.len().min(LATELY_LINES);
    let (from, to) = (middle(&n), foot(lines) - 12.0);
    let mut high = 0.0;
    for q in quotes {
        if n.brief.is_none() && n.top.is_none() && beside(&q.text, room, &TOP_QUOTE, f).is_some() { n.top = Some(q); continue }
        let Some(l) = quote_lines(&q, f) else { continue };
        let h = quote_height(l.len());
        if l.len() <= 5 && from + high + h + QUOTE_GAP * n.quotes.len() as f32 <= to { high += h; n.quotes.push(q) }
    }
    // Nothing for the middle: the foot goes up instead.
    if n.words.is_empty() && n.quotes.is_empty() { n.seen.truncate(20) } else { n.seen.truncate(lines) }
    n
}
/// Without its last sentences when it is too long.
fn brief_that_fits(mut b: Brief, room: f32, f: &Fonts) -> Option<Brief> {
    while beside(&b.text, room, &TOP_BRIEF, f).is_none() {
        let t = b.text.trim_end().trim_end_matches(['.', '!', '?', '。', '！', '？', '”', '"', '’']);
        let (i, c) = t.char_indices().rev().find(|(i, c)| matches!(c, '。' | '！' | '？') || matches!(c, '.' | '!' | '?') && t[i + 1..].starts_with([' ', '”', '"', '’']))?;
        b.text.truncate(i + c.len_utf8());
    }
    Some(b)
}

/// These were on the picture.
pub fn shown(p: &Place, n: &Note) {
    if !n.words.is_empty() && let Some(r) = Reading::now(p) { ahead::pictured(p, &r, &n.words) }
    if n.top.is_some() || !n.quotes.is_empty() {
        let line = n.top.iter().chain(&n.quotes).map(|q| q.mark.as_str()).collect::<Vec<_>>().join(" ");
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
/// The whole text in lines of that size; None when a word is too long for them.
fn whole(t: &str, width: f32, size: f32, step: f32, f: &Fonts) -> Option<Vec<Vec<Run>>> {
    let l = f.block(&hand(f, t, false), width, size, size, 40, step, true).lines;
    let letters = |t: &str| t.chars().filter(|c| !c.is_whitespace()).count();
    (l.iter().flatten().map(|r| letters(&r.text)).sum::<usize>() == letters(t) && l.iter().all(|x| f.line_width(x, size) <= width)).then_some(l)
}
fn quote_lines(q: &Quote, f: &Fonts) -> Option<Vec<Vec<Run>>> { whole(&q.text, QUOTE_WIDTH, QUOTE, QUOTE_STEP, f) }
fn quote_height(lines: usize) -> f32 { lines as f32 * QUOTE * QUOTE_STEP + 42.0 }

/// Beside the books: size of the letters, from line to line, how many lines.
const TOP_BRIEF: [(f32, f32, usize); 2] = [(30.0, 36.0, 5), (26.0, 30.0, 6)];
const TOP_QUOTE: [(f32, f32, usize); 1] = [(30.0, 36.0, 4)];
type Lines = Vec<Vec<Run>>;
fn beside(t: &str, room: f32, sizes: &[(f32, f32, usize)], f: &Fonts) -> Option<(Lines, f32, f32)> {
    sizes.iter().find_map(|(size, step, most)| whole(t, room, *size, 1.2, f).filter(|l| l.len() <= *most).map(|l| (l, *size, *step)))
}
/// All books are of one size.
const BOOK: (f32, f32) = (96.0, 244.0);
/// The last book but one leans on the last: how much room that takes.
fn lean(books: &[(String, u32)]) -> f32 { if books.len() > 2 { BOOK.1 * 0.0875 + 2.0 } else { 0.0 } }
/// Where the first book stands: they stand at the right edge.
fn shelf_left(books: &[(String, u32)]) -> f32 {
    if books.is_empty() { return RIGHT_EDGE + 30.0 }
    1017.0 - books.len().min(3) as f32 * (BOOK.0 + 5.0) - lean(books) - if books.len() > 2 { 8.0 } else { 0.0 }
}
const LATELY_LINES: usize = 4;
/// The foot always stands at the bottom, as high as its lines need.
fn foot(lines: usize) -> f32 { if lines == 0 { FOOT } else { FOOT + 2.0 - 68.0 - lines as f32 * ROW } }
const QUOTE_GAP: f32 = 36.0;
/// Where the highlights begin.
fn middle(n: &Note) -> f32 { if n.words.is_empty() { 414.0 } else { 422.0 + n.words.len().min(8).div_ceil(2) as f32 * 148.0 } }

fn source(q: &Quote) -> String { if q.author.is_empty() { q.book.clone() } else { format!("{}, {}", q.book, q.author) } }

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

    /// A heading with two pen strokes under it, and lines of writing.
    fn top(&mut self, n: &Note) {
        let room = shelf_left(&n.books) - 30.0 - LEFT_EDGE;
        let f = self.f;
        let (head, text, sizes): (&str, &str, &[_]) = match (&n.brief, &n.top) {
            (Some(b), _) => (if b.kind == "next" { "Next chapter" } else { "Previously" }, &b.text, &TOP_BRIEF),
            (_, Some(q)) => ("A highlight", &q.text, &TOP_QUOTE),
            _ => {
                let Some((title, percent)) = n.books.first() else { return };
                let b = f.block(&hand(f, title, true), room, 52.0, 34.0, 3, 1.15, true);
                for (i, l) in b.lines.iter().enumerate() { self.write(l, b.size, b.size, LEFT_EDGE, 60.0 + i as f32 * b.step, room + 20.0, Left, INK); }
                let y = 70.0 + b.height();
                if !n.author.is_empty() { self.text(&n.author, false, 30.0, LEFT_EDGE, y, room, SOFT); }
                self.text(&format!("{percent}% read"), false, 30.0, LEFT_EDGE, y + if n.author.is_empty() { 0.0 } else { 40.0 }, room, SOFT);
                return
            }
        };
        self.text(head, true, 52.0, LEFT_EDGE, 46.0, room, INK);
        let w = f.line_width(&hand(f, head, true), 52.0);
        self.line([LEFT_EDGE - 2.0, 110.0, LEFT_EDGE + w + 3.0, 107.0], 2.2, 3.4, INK);
        self.line([LEFT_EDGE + 10.0, 117.0, LEFT_EDGE + w - 14.0, 115.0], 2.0, 2.8, INK);
        let Some((lines, size, step)) = beside(text, room, sizes, f) else { return };
        for (i, l) in lines.iter().enumerate() { self.write(l, size, size, LEFT_EDGE, 130.0 + i as f32 * step, room + 20.0, Left, INK); }
        if let (None, Some(q)) = (&n.brief, &n.top) { self.text(&format!("– {}", source(q)), false, 27.0, LEFT_EDGE, 134.0 + lines.len() as f32 * step, room, SOFT); }
    }

    fn shelf(&mut self, books: &[(String, u32)]) {
        const FLOOR: f32 = 318.0;
        // The one being read first; they stand at the edge.
        let n = books.len().min(3);
        let gap = lean(books);
        let mut x = shelf_left(books);
        for (i, (title, percent)) in books.iter().take(3).enumerate() {
            // A book looks the same as long as it is there.
            let own = seed(title);
            let ((wide, high), look) = (BOOK, own / 24 % 3);
            let (y, foot) = (FLOOR - high, FLOOR - 52.0);
            // The middle one leans on the last.
            let leans = i == 1 && n > 2;
            self.out += &if leans { format!(r##"<g transform="rotate(5 {} {FLOOR})">"##, x + wide) } else { "<g>".into() };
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
            let from = if title.chars().count() > 6 { 33.0 } else { 44.0 };
            let b = self.f.block(&hand(self.f, title, true), high - 100.0, from, 26.0, 2, 1.1, true);
            let inside = b.svg(self.f, 0.0, -b.height() / 2.0, Left, INK, "");
            let turn = 90.0 + self.r();
            self.out += &format!(r##"<g transform="translate({} {}) rotate({turn:.1})">{inside}</g>"##, x + wide / 2.0, y + 30.0);
            let p = hand(self.f, &format!("{percent}%"), true);
            self.write(&p, 32.0, 26.0, x + wide / 2.0, FLOOR - 47.0, wide, Center, INK);
            self.out += "</g>";
            x += wide + 5.0 + if leans { gap } else if i == 0 && n > 2 { 8.0 } else { 0.0 };
        }
        for _ in 0..2 { self.line([52.0, 321.0, 1020.0, 320.0], 1.8, 3.6, INK) }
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
            let (a, b) = (64.0 + dx + self.r(), y + 8.0 + self.r());
            let c = |x: f32, y: f32| format!("{:.1} {:.1}", a + x, b + y);
            self.out += &format!(r##"<path d="M{}C{} {} {}C{} {} {}C{} {} {}Z" fill="#000" stroke="#000" stroke-width="3" stroke-linejoin="round"/>"##,
                c(18.0, 0.0), c(4.0, 6.0), c(-3.0, 18.0), c(-1.0, 31.0), c(1.0, 43.0), c(19.0, 42.0), c(18.0, 29.0), c(17.0, 21.0), c(10.0, 19.0), c(6.0, 21.0));
        }
        let lines = quote_lines(q, self.f).unwrap_or_default();
        for (i, l) in lines.iter().enumerate() { self.write(l, QUOTE, QUOTE, 150.0, y + i as f32 * QUOTE * QUOTE_STEP, QUOTE_WIDTH + 14.0, Left, INK); }
        self.text(&format!("– {}", source(q)), false, 28.0, 150.0, y + lines.len() as f32 * QUOTE * QUOTE_STEP + 4.0, 840.0, SOFT);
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

pub fn svg(n: &Note, notice: Option<&str>, f: &Fonts) -> String {
    // From what is on it: the same picture again is the same to the last dot.
    let mut p = Pen { f, n: seed(&format!("{:?}", Note { updated: String::new(), ..n.clone() })), out: format!(r##"<rect width="{W}" height="{H}" fill="#fff"/>"##) };
    p.top(n);
    p.shelf(&n.books);
    let foot = foot(n.seen.len());
    if !n.words.is_empty() {
        let book = n.books.first().map(|b| b.0.as_str()).unwrap_or_default();
        let r = [hand(f, "Coming up ", true), hand(f, &format!("in {book}"), false)].concat();
        p.write(&r, 42.0, 30.0, LEFT_EDGE, 332.0, 680.0, Left, INK);
        let r = hand(f, "next 15 minutes", false);
        p.write(&r, 28.0, 28.0, RIGHT_EDGE, 345.0, 250.0, Right, SOFT);
        // Down the left column first, in the order they come.
        let rows = n.words.len().min(8).div_ceil(2);
        for (i, w) in n.words.iter().take(8).enumerate() {
            let x = LEFT_EDGE + (i / rows) as f32 * 494.0 + p.r() * 3.0;
            p.word(w, x, 402.0 + (i % rows) as f32 * 148.0);
        }
        if !n.quotes.is_empty() { p.rule(402.0 + rows as f32 * 148.0) }
    } else if !n.quotes.is_empty() {
        p.text(if n.top.is_some() { "More from my books" } else { "From my books" }, true, 42.0, LEFT_EDGE, 332.0, 680.0, INK);
    }
    // The same space between them.
    let heights: Vec<f32> = n.quotes.iter().map(|q| quote_height(quote_lines(q, f).map_or(0, |l| l.len()))).collect();
    let mut y = middle(n);
    let between = ((foot - 24.0 - y - heights.iter().sum::<f32>()) / n.quotes.len().max(1) as f32).clamp(QUOTE_GAP, 90.0);
    for (q, h) in n.quotes.iter().zip(heights) { p.quote(q, y); y += h + between }
    if !n.seen.is_empty() {
        p.rule(foot);
        p.text("Looked up lately", true, 33.0, LEFT_EDGE, foot + 14.0, 600.0, INK);
        p.lately(&n.seen, foot + 68.0, ROW);
    }
    if let Some(t) = notice { p.write(&hand(f, t, false), 23.0, 23.0, RIGHT_EDGE, if n.seen.is_empty() { 1366.0 } else { foot + 24.0 }, 330.0, Right, SOFT); }
    // The very last line: whose it is, what the AI cost, and when this was drawn.
    if !n.sign.is_empty() { p.write(&hand(f, &n.sign, false), 21.0, 21.0, LEFT_EDGE, 1407.0, 340.0, Left, SOFT); }
    let cost = (!n.cost.is_empty()).then(|| format!("AI ${} this month", n.cost));
    let small = match (cost, n.updated.as_str()) { (Some(c), "") => c, (Some(c), u) => format!("{c} (last update {u})"), (None, "") => String::new(), (None, u) => format!("Last update {u}") };
    if !small.is_empty() { p.write(&hand(f, &small, false), 21.0, 21.0, RIGHT_EDGE, 1407.0, 600.0, Right, SOFT); }
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}">{}</svg>"##, p.out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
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
        assert!(!w("lantern", "", &"wide ".repeat(13), "x") && !w("灯笼", "", &"灯".repeat(15), "x"));
    }

    fn clip(title: &str, text: &str) -> String { format!("\u{feff}{title}\r\n- Your Highlight on page 5 | Location 60-61 | Added on Friday, January 1, 2027 9:00:00 PM\r\n\r\n{text}\r\n==========\r\n") }

    #[test]
    fn highlights_take_turns() {
        let p = kindle("quotes", &[("2027-01-02 20:00", "glow", "", "I had to glow it.")]);
        let vi = "<p>Những chiếc thuyền nhỏ đi về phía biển.</p>".repeat(400);
        open_book(&p, &make(&Made { text: &vi, ..Default::default() }), 1.0, p.now);
        const N: [&str; 16] = ["n01", "n02", "n03", "n04", "n05", "n06", "n07", "n08", "n09", "n10", "n11", "n12", "n13", "n14", "n15", "mine"];
        let texts: Vec<String> = N.iter().map(|n| format!("The {n} boats came home late in the evening.")).collect();
        let mut all: String = texts[..15].iter().map(|t| clip("Tides (Writer, Anna)", t)).collect();
        all += &clip("A Book (Doe, Jane)", &format!("“{}”", texts[15]));
        all += &clip("Tides (Writer, Anna)", "Not let through by Felix at all.");
        fs::write(&p.clippings, all).unwrap();
        let s = Settings::default();
        let f = Fonts::new(None);
        let get = |stay| gather(&p, &data::All::read(&p, &s), stay, &f);
        assert!(get(false).top.is_none(), "nothing before Felix looked at them");
        fs::write(p.state("answer"), texts.iter().enumerate().map(|(i, t)| format!("clip {}\n", ahead::mark(&if i == 15 { format!("“{t}”") } else { t.clone() }))).collect::<String>() + "cost 0.08\nsign example.test\n").unwrap();
        let names = |n: &Note| n.top.iter().chain(&n.quotes).map(|q| q.text.split(' ').nth(1).unwrap().to_string()).collect::<Vec<_>>();
        let a = get(false);
        let many = names(&a).len();
        assert!(many > 4 && names(&a)[..3] == ["mine", "n15", "n14"], "of this book first, then the newest");
        assert_eq!((a.cost.as_str(), a.sign.as_str()), ("0.08", "example.test"));
        assert!(a.updated.starts_with("2027/01/") && a.updated.len() == 16, "{}", a.updated);
        let t = a.top.clone().unwrap();
        assert_eq!((t.book.as_str(), t.author.as_str(), t.text.starts_with("The")), ("A Book", "Jane Doe", true));
        shown(&p, &a);
        assert_eq!(names(&get(true)), names(&a), "the same picture again");
        let b = get(false);
        assert!(names(&b).iter().all(|n| !names(&a).contains(n)) && names(&b).len() == many, "other ones next time");
        shown(&p, &b);
        assert_eq!(names(&get(true)), names(&b));
        // With a brief there is none at the top.
        ahead::take(&p, &format!("brief 0 previously {}\nend\n", hex("Hai người bạn gặp nhau ở bến tàu. Họ nói về một chuyến đi xa."))).unwrap();
        let n = get(false);
        assert!(n.top.is_none() && n.brief.is_some() && n.quotes.len() == many - 1);
        // An English book with words: one highlight, the newest of this book.
        let text = story();
        let at = |i: usize| text.find(&format!("Keeper {i} ")).unwrap();
        fs::write(p.state("quoted"), "").unwrap();
        open_book(&p, &make(&Made { text: &text, ..Default::default() }), at(10) as f64 * 100.0 / text.len() as f64, p.now);
        let words: String = ["tower", "lamp", "door", "stair", "coat", "rope", "boat"].iter().enumerate().map(|(i, w)| format!("next {} {} {} {} {} {}\n", at(20 + i), hex(w), hex(w), hex("/ˈtaʊə/"), hex("a thing"), hex("tháp"))).collect();
        ahead::take(&p, &format!("brief {} previously {}\nahead {} {}\n{words}end\n", at(10), hex("The keeper walked to the tower."), at(10), at(300))).unwrap();
        for _ in 0..2 { let n = get(false); assert_eq!((n.words.len(), names(&n).len(), names(&n)[0].as_str()), (7, 2, "mine"), "one lookup leaves room for two"); shown(&p, &n) }
        assert_eq!(ahead::lines(&p, "pictured").len(), 7);
        fs::remove_dir_all(&p.home).unwrap();
    }
    #[test]
    fn nothing_is_cut() {
        let f = Fonts::new(None);
        let b = |t: &str| Brief { at: 0, kind: "previously".into(), text: t.into() };
        let books = |n: usize| (0..n).map(|i| (format!("Tides {i}"), 5)).collect::<Vec<_>>();
        let three = Note { books: books(3), ..Default::default() };
        let line = "The keeper went to the tower at night. ";
        let n = arrange(Note { brief: Some(b(line.repeat(12).trim())), ..three.clone() }, [], &f);
        let t = n.brief.unwrap().text;
        assert!(t.len() > 200 && t.len() < 400 && t.ends_with("night."), "whole sentences: {t}");
        assert!(arrange(Note { brief: Some(b(&"word ".repeat(200))), ..three.clone() }, [], &f).brief.is_none(), "one endless sentence");
        // Of every length: all of it, or none of it.
        for n in 1..90 {
            let q = Quote { text: format!("{}end.", "chances ".repeat(n)), ..Default::default() };
            for books in [books(1), books(3)] {
                let a = arrange(Note { books, brief: Some(b("The keeper walked.")), ..Default::default() }, [q.clone(), q.clone()], &f);
                let s = svg(&a, None, &f);
                assert!(!s.contains('…') && s.matches("end.").count() == a.quotes.len() && (n > 33 || a.quotes.len() == 2), "{n}");
                assert!(!svg(&arrange(Note { books: a.books, ..Default::default() }, [q.clone()], &f), None, &f).contains('…'), "{n}");
            }
        }
    }
    #[test]
    fn the_foot_is_at_the_bottom() {
        for n in 1..=20 { assert_eq!(foot(n) + 68.0 + n as f32 * ROW, FOOT + 2.0) }
        for (name, c) in crate::samples::all() { let end = c.note.quotes.iter().map(|q| quote_height(quote_lines(q, &Fonts::new(None)).unwrap().len())).sum::<f32>(); assert!(middle(&c.note) + end <= foot(c.note.seen.len()) || c.note.quotes.is_empty(), "{name}") }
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
