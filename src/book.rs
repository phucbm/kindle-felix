//! The book being read: where the reader is in it, how fast they read, in which language, and what comes next.
use crate::data::{self, Place};
use crate::mobi::Mobi;
use crate::text::is_cjk;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang { English, Chinese, Vietnamese, Other }
impl Lang {
    /// None: a book for which nothing is asked.
    pub fn code(self) -> Option<&'static str> { match self { Lang::English => Some("en"), Lang::Chinese => Some("zh"), Lang::Vietnamese => Some("vi"), Lang::Other => None } }
    /// Whether coming words are looked for in it.
    pub fn has_words(self) -> bool { matches!(self, Lang::English | Lang::Chinese) }
}

/// The library's entry of the book opened last.
pub struct Entry { pub key: String, pub title: String, pub author: String, pub file: String, pub percent: f64, pub opened: i64 }
/// A word looked up in it.
pub struct Looked { pub time: i64, pub at: Option<usize>, pub word: String, pub sentence: String }

pub struct Reading {
    pub entry: Entry,
    pub lang: Lang,
    pub text: Mobi,
    /// Read up to here, for certain.
    pub place: usize,
    /// Read up to here, probably: the library learns of the place only when the book is closed.
    pub guess: usize,
    /// Words a minute; characters in Chinese.
    pub speed: f32,
    /// Of the words looked up: how many, how many stand where the Kindle says, how many were found at all.
    pub looked: [usize; 3],
}

type Chars = [(u32, char)];

/// Words, and in Chinese characters: the start of each, as an index.
fn starts(t: &Chars) -> Vec<usize> {
    let mut out = vec![];
    let mut inside = false;
    for (i, (_, c)) in t.iter().enumerate() {
        if is_cjk(*c) { if c.is_alphanumeric() { out.push(i) } inside = false; continue }
        let part = c.is_alphanumeric() || inside && matches!(c, '\'' | '’' | '-');
        if part && !inside { out.push(i) }
        inside = part;
    }
    out
}

/// The text from `from` on that holds `n` words, and where it ends.
pub fn walk(m: &mut Mobi, from: usize, n: usize) -> Result<(Vec<(u32, char)>, usize), String> {
    let mut span = n * 8 + 2000;
    loop {
        let to = from.saturating_add(span).min(m.end);
        let mut t = m.plain(from, to)?;
        let s = starts(&t);
        if let Some(i) = s.get(n) { let end = t[*i].0 as usize; t.truncate(*i); return Ok((t, end)) }
        if to == m.end { return Ok((t, m.end)) }
        span *= 2;
    }
}
/// The last `n` words before `to`, and whether that is all there is before it.
pub fn back(m: &mut Mobi, to: usize, n: usize) -> Result<(Vec<(u32, char)>, bool), String> {
    let mut span = n * 8 + 2000;
    loop {
        let from = to.saturating_sub(span);
        let t = m.plain(from, to)?;
        let s = starts(&t);
        if s.len() > n { return Ok((t[s[s.len() - n]..].to_vec(), false)) }
        if from == 0 { return Ok((t, true)) }
        span *= 2;
    }
}
pub fn count(m: &mut Mobi, a: usize, b: usize) -> Result<usize, String> { Ok(starts(&m.plain(a, b)?).len()) }

/// Sentences, each with the byte it begins at.
pub fn sentences(t: &Chars) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = vec![];
    let mut now = String::new();
    let (mut at, mut n) = (0, 0);
    for (i, (p, c)) in t.iter().enumerate() {
        if now.is_empty() { if c.is_whitespace() { continue } at = *p as usize; n = 0 }
        if *c != '\n' { now.push(*c); n += 1 }
        let next = t.get(i + 1).map_or('\n', |x| x.1);
        let stop = |c: char| matches!(c, '.' | '!' | '?' | '…');
        let wide = |c: char| matches!(c, '。' | '！' | '？');
        let closing = |c: char| matches!(c, '"' | '”' | '’' | '\'' | ')' | '」' | '』' | '》' | '）');
        let last = now.trim_end_matches(closing).chars().last().unwrap_or(' ');
        let done = *c == '\n' || next == '\n' || stop(last) && next == ' ' || wide(last) && !closing(next) && !wide(next) || n > 400 && (next == ' ' || is_cjk(next));
        if done { let s = now.trim(); if !s.is_empty() { out.push((at, s.to_string())) } now.clear() }
    }
    if !now.trim().is_empty() { out.push((at, now.trim().to_string())) }
    out
}

/// By its letters, not by what the file says of itself.
fn language(m: &mut Mobi) -> Result<Lang, String> {
    let (mut letters, mut cjk, mut kana, mut viet, mut words, mut common) = (0, 0, 0, 0, 0, 0);
    for part in [1, 4, 7] {
        let from = m.end / 10 * part;
        let s: String = m.plain(from, from + 12_000)?.iter().map(|c| c.1).collect::<String>().to_lowercase();
        for c in s.chars() {
            if c.is_alphabetic() { letters += 1 }
            if matches!(c as u32, 0x3040..=0x30ff) { kana += 1 } else if is_cjk(c) && c.is_alphabetic() { cjk += 1 }
            if matches!(c, 'ă' | 'đ' | 'ơ' | 'ư' | '\u{1ea0}'..='\u{1ef9}') { viet += 1 }
        }
        for w in s.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()) { words += 1; if ["the", "and", "of", "to", "was", "that", "he", "she", "it", "with"].contains(&w) { common += 1 } }
    }
    Ok(if letters == 0 { Lang::Other } else if cjk * 10 > letters * 4 && kana * 20 < cjk { Lang::Chinese } else if viet * 100 > letters * 6 { Lang::Vietnamese } else if common * 100 > words * 8 { Lang::English } else { Lang::Other })
}

fn bare(s: impl Iterator<Item = (u32, char)>) -> Vec<(u32, char)> { s.filter(|c| c.1.is_alphanumeric()).map(|(p, c)| (p, c.to_lowercase().next().unwrap_or(c))).collect() }

/// Whether the word stands at that byte.
fn stands(m: &mut Mobi, at: usize, word: &str) -> bool {
    let want: Vec<char> = bare(word.chars().map(|c| (0, c))).iter().map(|c| c.1).collect();
    if want.is_empty() || at >= m.end { return false }
    let Ok(t) = m.plain(at, at + word.len() * 2 + 60) else { return false };
    if !t.first().is_some_and(|c| c.0 as usize <= at + 3) { return false }
    let have = bare(t.into_iter());
    have.len() >= want.len() && have.iter().zip(&want).all(|(a, b)| a.1 == *b)
}

/// Where these words stand, found by their sentences: for files in which the Kindle counts differently.
fn find(m: &mut Mobi, list: &[(&str, &str)]) -> Vec<Option<usize>> {
    let want: Vec<(Vec<char>, usize)> = list.iter().map(|(sentence, word)| {
        let [before, _, _] = data::around(sentence, word, usize::MAX);
        let all = |s: &str| bare(s.chars().map(|c| (0, c))).iter().map(|c| c.1).collect::<Vec<_>>();
        (all(sentence), all(&before).len())
    }).collect();
    let mut out = vec![None; list.len()];
    let mut from = 0;
    // In pieces that overlap by more than a sentence.
    while from < m.end && out.iter().any(Option::is_none) {
        let Ok(t) = m.plain(from, from + 72_000) else { break };
        let t = bare(t.into_iter());
        for (o, (s, at)) in out.iter_mut().zip(&want) {
            if o.is_some() || s.len() < 12 || s.len() > t.len() { continue }
            *o = t.windows(s.len()).position(|w| w[0].1 == s[0] && w.iter().zip(s).all(|(a, b)| a.1 == *b)).and_then(|i| t.get(i + at)).map(|c| c.0 as usize);
        }
        from += 64_000;
    }
    out
}

/// The middle of the speeds between lookups that follow each other closely. 100 until there are enough.
fn speed(m: &mut Mobi, l: &[(i64, usize)]) -> f32 {
    let mut all: Vec<f32> = l.windows(2).filter(|w| w[1].0 > w[0].0 && w[1].0 - w[0].0 <= 300 && w[1].1 > w[0].1 && w[1].1 - w[0].1 < 60_000)
        .filter_map(|w| Some(count(m, w[0].1, w[1].1).ok()? as f32 * 60.0 / (w[1].0 - w[0].0) as f32)).collect();
    if all.len() < 10 { return 100.0 }
    all.sort_by(f32::total_cmp);
    all[all.len() / 2].clamp(40.0, 300.0)
}

pub fn hex(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }

impl Reading {
    /// None: nothing was opened yet, or its text can't be read.
    pub fn now(p: &Place) -> Option<Reading> {
        let entry = data::last_opened(p)?;
        Reading::of(p, entry).map_err(|e| eprintln!("felix-app: the book can't be read: {e}")).ok()
    }
    pub fn of(p: &Place, entry: Entry) -> Result<Reading, String> {
        let mut m = Mobi::open(Path::new(&entry.file))?;
        let lang = language(&mut m)?;
        // Newest first: those of two weeks, and the last one in any case.
        let looked: Vec<Looked> = data::looked_in(p, &entry).into_iter().enumerate().filter(|(i, l)| *i == 0 || l.time > p.now - 14 * 86400).map(|l| l.1).collect();
        let mut at: Vec<Option<usize>> = looked.iter().map(|l| l.at.filter(|a| stands(&mut m, *a, &l.word))).collect();
        let exact = at.iter().flatten().count();
        let lost: Vec<usize> = (0..at.len()).filter(|i| at[*i].is_none()).take(40).collect();
        if !lost.is_empty() {
            let list: Vec<(&str, &str)> = lost.iter().map(|i| (looked[*i].sentence.as_str(), looked[*i].word.as_str())).collect();
            for (i, f) in lost.iter().zip(find(&mut m, &list)) { at[*i] = f }
        }
        let found: Vec<(i64, usize)> = looked.iter().zip(&at).rev().filter_map(|(l, a)| Some((l.time, (*a)?))).collect();
        let speed = speed(&mut m, &found);
        let library = (entry.opened, (entry.percent / 100.0 * m.len as f64).round() as usize);
        let (since, place) = found.last().copied().filter(|f| f.0 > library.0).unwrap_or(library);
        let place = place.min(m.end);
        let mut out = Reading { entry, lang, text: m, place, guess: place, speed, looked: [looked.len(), exact, at.iter().flatten().count()] };
        // Read on since then, with the book open: at most a quarter of an hour of it is believed.
        let s = std::fs::read_to_string(p.state("session")).unwrap_or_default();
        if let [key, from, to] = s.split_whitespace().collect::<Vec<_>>()[..] && key == hex(&out.entry.key) && let (Ok(from), Ok(to)) = (from.parse::<i64>(), to.parse::<i64>()) {
            let minutes = ((to - from.max(since)) as f32 / 60.0).clamp(0.0, 15.0);
            if minutes >= 1.0 { out.guess = out.after(place, minutes)? }
        }
        Ok(out)
    }
    /// The byte that many minutes of reading later.
    pub fn after(&mut self, from: usize, minutes: f32) -> Result<usize, String> { Ok(walk(&mut self.text, from, (minutes * self.speed) as usize)?.1) }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::data::tests::{kindle, open_book};
    use crate::mobi::tests::{Made, file, make};

    fn mobi(name: &str, text: &str) -> Mobi { let f = file(name, &make(&Made { text, ..Default::default() })); let m = Mobi::open(&f).unwrap(); std::fs::remove_file(f).unwrap(); m }

    #[test]
    fn languages() {
        for (name, line, lang) in [("en", "The old keeper walked to the tower and it was cold. ", Lang::English), ("zh", "她觉得这本书很有意思，所以每天晚上都看。", Lang::Chinese), ("vi", "Những chiếc thuyền nhỏ đi về phía biển lúc trời sáng. ", Lang::Vietnamese), ("fr", "Le vieux gardien marchait vers la tour et il faisait froid. ", Lang::Other), ("ja", "彼女はこの本がとても面白いと思いました。", Lang::Other), ("none", "12345 ", Lang::Other)] {
            assert_eq!(language(&mut mobi(name, &format!("<p>{}</p>", line.repeat(300)))).unwrap(), lang, "{name}");
        }
    }
    #[test]
    fn walks_by_words_and_cuts_sentences() {
        let text = "<p>One two-three it’s <b>fo</b>ur. “Five six!” Seven</p><p>他说：“好。”走了。</p>";
        let mut m = mobi("walk", text);
        let (t, end) = walk(&mut m, 0, 4).unwrap();
        assert_eq!((t.iter().map(|c| c.1).collect::<String>().as_str(), &text[end..end + 4]), ("One two-three it’s four. “", "Five"));
        let (t, end) = walk(&mut m, 0, 999).unwrap();
        assert_eq!((end, starts(&t).len()), (m.end, 12));
        let (b, all) = back(&mut m, text.find("Seven").unwrap(), 2).unwrap();
        assert_eq!((b.iter().map(|c| c.1).collect::<String>().trim(), all), ("Five six!”", false));
        assert!(back(&mut m, 40, 99).unwrap().1);
        let s = sentences(&t);
        assert_eq!(s.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["One two-three it’s four.", "“Five six!”", "Seven", "他说：“好。”", "走了。"]);
        assert!(text[s[1].0..].starts_with("“Five") && text[s[4].0..].starts_with("走了"));
    }

    /// 600 sentences of ten words each.
    pub fn story() -> String { format!("<html><body>{}</body></html>", (0..600).map(|i| format!("<p>Keeper {i} walked to the tower and it was w{i}x.</p>")).collect::<String>()) }

    #[test]
    fn the_place_the_speed_and_a_word_that_moved() {
        let text = story();
        let at = |i: usize| text.find(&format!("w{i}x")).unwrap();
        // One lookup a minute, each 8 sentences on: 80 words a minute.
        let list: Vec<(String, String, String)> = (0..12).map(|i| (format!("2027-01-02 20:{:02}", 10 + i), format!("w{}x", i * 8), format!("Keeper {} walked to the tower and it was w{}x. ", i * 8, i * 8))).collect();
        let looked: Vec<(&str, &str, &str, &str)> = list.iter().map(|(a, b, c)| (a.as_str(), b.as_str(), "", c.as_str())).collect();
        let p = kindle("place", &looked);
        let c = rusqlite::Connection::open(&p.vocab).unwrap();
        for i in 0..12 { c.execute("update LOOKUPS set pos=?1 where id=?2", (at(i * 8).to_string(), i.to_string())).unwrap(); }
        open_book(&p, &make(&Made { text: &text, ..Default::default() }), 1.0, p.zone.start(crate::days::parse("2027-01-02").unwrap()));
        let r = Reading::now(&p).unwrap();
        assert_eq!((r.lang, r.place, r.guess, r.speed.round()), (Lang::English, at(88), at(88), 80.0));
        // Its byte is wrong, and it isn't there at all: the sentence says where, or the one before counts.
        c.execute_batch("update LOOKUPS set pos='77' where id='11'").unwrap();
        assert_eq!(Reading::now(&p).unwrap().place, at(88));
        c.execute_batch("update LOOKUPS set pos='AbC:12', usage='Not in this book at all, really.' where id='11'").unwrap();
        assert_eq!(Reading::now(&p).unwrap().place, at(80));
        // Four minutes awake after the last known place.
        let last = p.zone.start(crate::days::parse("2027-01-02").unwrap()) + 20 * 3600 + 20 * 60;
        std::fs::write(p.state("session"), format!("{} {} {}\n", hex("k1"), last - 3600, last + 240)).unwrap();
        let r = Reading::now(&p).unwrap();
        assert_eq!(r.place, at(80));
        assert!(text[r.guess..].starts_with("w112x"), "{}", &text[r.guess..r.guess + 30]);
        // Closed later than the last lookup: the library knows better.
        open_book(&p, &make(&Made { text: &text, ..Default::default() }), 50.0, last + 600);
        let r = Reading::now(&p).unwrap();
        assert_eq!((r.place, r.guess), (text.len() / 2, text.len() / 2));
        open_book(&p, b"%PDF", 50.0, last + 600);
        assert!(Reading::now(&p).is_none());
        std::fs::remove_dir_all(&p.home).unwrap();
    }
}
