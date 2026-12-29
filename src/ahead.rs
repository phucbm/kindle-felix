//! The words that come next: when to ask Felix for them, what is sent, and what was prepared.
//! `state/ahead-<book>` holds what Felix answered: "ahead <from> <to>", then its words, best first.
use crate::book::{self, Lang, Reading, hex};
use crate::data::{self, Place};
use std::collections::HashSet;
use std::fs;

/// Felix takes 60 kB.
const MOST_BYTES: usize = 55_000;
const MINUTES: f32 = 15.0;

#[derive(Clone, PartialEq, Debug)]
pub struct Next { pub at: usize, pub word: String, pub base: String, pub reading: String, pub meaning: String, pub vi: String }
struct Part { from: usize, to: usize, words: Vec<Next> }

/// The same as in Felix: FNV-1a.
pub fn mark(s: &str) -> String { format!("{:016x}", s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))) }
pub fn unhex(s: &str) -> String {
    if s.len() % 2 != 0 || !s.is_ascii() { return String::new() }
    String::from_utf8((0..s.len()).step_by(2).filter_map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()).unwrap_or_default()
}
pub fn lines(p: &Place, name: &str) -> Vec<String> { fs::read_to_string(p.state(name)).unwrap_or_default().lines().map(String::from).collect() }
fn save(p: &Place, name: &str, l: &[String]) -> Result<(), String> {
    let part = p.state(&format!("{name}.part"));
    fs::write(&part, l.iter().map(|x| format!("{x}\n")).collect::<String>()).and_then(|_| fs::rename(&part, p.state(name))).map_err(|e| e.to_string())
}
fn file(key: &str) -> String { format!("ahead-{}", mark(key)) }

fn parts(l: &[String]) -> Vec<Part> {
    let mut out: Vec<Part> = vec![];
    for x in l {
        let f: Vec<&str> = x.split(' ').collect();
        match f[..] {
            ["ahead", a, b] => if let (Ok(from), Ok(to)) = (a.parse(), b.parse()) { out.push(Part { from, to, words: vec![] }) },
            ["next", at, w, b, r, m, v] => if let (Some(p), Ok(at)) = (out.last_mut(), at.parse()) { p.words.push(Next { at, word: unhex(w), base: unhex(b), reading: unhex(r), meaning: unhex(m), vi: unhex(v) }) },
            _ => {}
        }
    }
    out
}
/// Prepared without a gap from there up to where; None: not even there.
fn covered(all: &[Part], from: usize) -> Option<usize> {
    let mut to = None;
    while let Some(n) = all.iter().filter(|p| p.from <= to.unwrap_or(from) && p.to > to.unwrap_or(from)).map(|p| p.to).max() { to = Some(n) }
    to
}

/// Words shown, read past and not looked up are known. Noted here, because the place can go back.
fn known(p: &Place, r: &Reading) -> HashSet<String> {
    let mut known = lines(p, "known");
    let looked = data::looked_words(p);
    let book = mark(&r.entry.key);
    let (past, left): (Vec<String>, Vec<String>) = lines(p, "pictured").into_iter().partition(|l| {
        let f: Vec<&str> = l.split(' ').collect();
        f.len() == 3 && f[0] == book && f[1].parse::<usize>().is_ok_and(|at| at < r.place)
    });
    if !past.is_empty() {
        for l in past { let w = unhex(l.rsplit(' ').next().unwrap()); if !looked.contains(&w) && !known.contains(&w) { known.push(w) } }
        let from = known.len().saturating_sub(2000);
        if save(p, "known", &known[from..]).is_ok() { let _ = save(p, "pictured", &left); }
    }
    known.into_iter().collect()
}

/// Up to `max` words of the next 15 minutes in the order they come: the most useful of them.
pub fn coming(p: &Place, r: &mut Reading, max: usize, fits: impl Fn(&Next) -> bool) -> Vec<Next> {
    let until = r.after(r.guess, MINUTES).unwrap_or(r.guess);
    let known = known(p, r);
    let looked = data::looked_words(p);
    let hidden = data::hidden_words(p);
    let mut seen = HashSet::new();
    let all = parts(&lines(p, &file(&r.entry.key)));
    // The first of each part before the second of any.
    let mut found: Vec<(usize, &Next)> = all.iter().flat_map(|x| x.words.iter().enumerate()).filter(|(_, w)| w.at >= r.guess && w.at < until).collect();
    found.sort_by_key(|(i, w)| (*i, w.at));
    let mut out: Vec<Next> = found.into_iter().map(|(_, w)| w)
        .filter(|w| ![&w.base, &w.word.to_lowercase()].iter().any(|k| known.contains(*k) || looked.contains(*k) || hidden.contains(*k)) && fits(w) && seen.insert(w.base.clone())).take(max).cloned().collect();
    out.sort_by_key(|w| w.at);
    out
}
/// These are on the picture now.
pub fn pictured(p: &Place, r: &Reading, words: &[Next]) {
    let mut l = lines(p, "pictured");
    for w in words { let x = format!("{} {} {}", mark(&r.entry.key), w.at, hex(&w.base)); if !l.contains(&x) { l.push(x) } }
    let from = l.len().saturating_sub(500);
    let _ = save(p, "pictured", &l[from..]);
}

/// What to send to Felix. None: nothing is needed, or nothing can be asked for this book.
pub fn request(p: &Place) -> Option<String> {
    let mut r = Reading::now(p)?;
    let lang = r.lang.code()?;
    let all = parts(&lines(p, &file(&r.entry.key)));
    let until = r.after(r.guess, MINUTES).ok()?;
    let from = covered(&all, r.guess).unwrap_or(r.guess);
    // At the very end of a book there is nothing worth asking for.
    if from >= until && from > r.guess || r.text.end - from < 500 { return None }
    let words = ((r.speed * 2.0 * MINUTES) as usize).clamp(1500, 6000);
    let (text, mut to) = book::walk(&mut r.text, from, words).ok()?;
    let mut list = book::sentences(&text);
    // The last one is cut: the next request begins with it.
    if to < r.text.end && list.len() > 1 { to = list.pop()?.0 }
    let known = known(p, &r);
    let mut out = format!("ahead 1\nbook {} {} {lang}\n", hex(&r.entry.key), hex(&r.entry.title));
    let mut known: Vec<String> = known.into_iter().collect();
    known.sort();
    let all_text = list.iter().map(|s| s.1.to_lowercase()).collect::<Vec<_>>().join(" ");
    for k in known.iter().filter(|k| k.chars().count() < 60 && all_text.contains(k.trim_end_matches(['e', 'y']))).take(300) { out += &format!("known {}\n", hex(k)) }
    let mut body = String::new();
    for (at, s) in &list {
        if out.len() + body.len() + s.len() + 60 > MOST_BYTES { to = *at; break }
        body += &format!("{at}|{s}\n");
    }
    (!body.is_empty()).then(|| format!("{out}part {from} {to}\ntext\n{body}"))
}

/// Keeps Felix's answer. An error when it isn't whole.
pub fn take(p: &Place, answer: &str) -> Result<(), String> {
    let r = data::last_opened(p).ok_or("no book")?;
    let mut l: Vec<String> = answer.lines().map(String::from).collect();
    if l.pop().as_deref() != Some("end") { return Err("the answer isn't whole".into()) }
    let (gloss, mine): (Vec<String>, Vec<String>) = l.into_iter().filter(|x| ["ahead ", "next ", "gloss "].iter().any(|s| x.starts_with(s))).partition(|x| x.starts_with("gloss "));
    if !mine.first().is_some_and(|x| x.starts_with("ahead ")) { return Err("not an answer".into()) }
    if !gloss.is_empty() { let mut a = lines(p, "answer"); a.extend(gloss); save(p, "answer", &a)? }
    let mut old = lines(p, &file(&r.key));
    old.extend(mine);
    // Some weeks of reading are enough.
    let from = old.iter().enumerate().filter(|(_, x)| x.starts_with("ahead ")).map(|(i, _)| i).rev().nth(59).unwrap_or(0);
    save(p, &file(&r.key), &old[from..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::tests::story;
    use crate::data::tests::{kindle, look_up, open_book};
    use crate::mobi::tests::{Made, make};

    fn get<'a>(body: &'a str, k: &str) -> Vec<&'a str> { body.lines().filter_map(|l| l.strip_prefix(k)).collect() }
    fn part(body: &str) -> (usize, usize) { let (a, b) = get(body, "part ")[0].split_once(' ').unwrap(); (a.parse().unwrap(), b.parse().unwrap()) }
    fn answer(from: usize, to: usize, w: &[(usize, &str)]) -> String { format!("ahead {from} {to}\n{}end\n", w.iter().map(|(at, w)| format!("next {at} {} {} {} {} {}\n", hex(w), hex(w), hex("/x/"), hex("meaning"), hex("nghĩa"))).collect::<String>()) }

    #[test]
    fn asks_only_when_it_should() {
        let p = kindle("ahead", &[]);
        assert!(request(&p).is_none(), "no book there");
        let text = story();
        let at = |i: usize| text.find(&format!("Keeper {i} ")).unwrap();
        let open = |i: usize| open_book(&p, &make(&Made { text: &text, ..Default::default() }), at(i) as f64 * 100.0 / text.len() as f64, p.now - 60);
        open(10);
        // 100 words a minute until more is known: 30 minutes are 3,000 words, 300 sentences.
        let body = request(&p).unwrap();
        let (from, to) = part(&body);
        assert_eq!((from, to), (at(10), at(309)), "without the last sentence, which could be cut");
        assert_eq!(get(&body, "book "), [format!("{} {} en", hex("k1"), hex("A Book"))]);
        let said: Vec<&str> = body.split_once("\ntext\n").unwrap().1.lines().collect();
        assert_eq!((said.len(), said[0]), (299, format!("{from}|Keeper 10 walked to the tower and it was w10x.").as_str()));
        assert!(take(&p, "ahead 1 2\nnext 1").is_err() && take(&p, "<html>\nend\n").is_err());
        take(&p, &format!("gloss {} - {}\n{}", hex("en:glow"), hex("sáng"), answer(from, to, &[(at(40), "tower"), (at(20), "keeper"), (at(200), "later")]))).unwrap();
        assert_eq!(get(&lines(&p, "answer").join("\n"), "gloss ").len(), 1);
        for i in [10, 12, 100, 155] { open(i); assert!(request(&p).is_none(), "prepared: {i}") }
        open(170);
        assert_eq!(part(&request(&p).unwrap()).0, to, "goes on where the prepared part ends");
        open(450);
        assert_eq!(part(&request(&p).unwrap()), (at(450), text.len()), "a jump, and up to the end");
        open(2);
        assert_eq!(part(&request(&p).unwrap()).0, at(2), "before all that was prepared");
        open(599);
        assert!(request(&p).is_none(), "the end of the book");
        open_book(&p, &make(&Made { text: &"<p>Những chiếc thuyền nhỏ đi về phía biển.</p>".repeat(400), ..Default::default() }), 1.0, p.now);
        assert!(request(&p).is_none(), "Vietnamese");
        open_book(&p, b"no book", 1.0, p.now);
        assert!(request(&p).is_none(), "can't be read");
        fs::remove_dir_all(&p.home).unwrap();
    }
    #[test]
    fn what_was_shown_and_read_past_is_known() {
        let p = kindle("known", &[]);
        let text = story();
        let at = |i: usize| text.find(&format!("Keeper {i} ")).unwrap();
        let open = |i: usize| { open_book(&p, &make(&Made { text: &text, ..Default::default() }), at(i) as f64 * 100.0 / text.len() as f64, p.now - 60); Reading::now(&p).unwrap() };
        let mut r = open(10);
        take(&p, &answer(at(10), at(310), &[(at(150), "best"), (at(20), "tower"), (at(30), "walked"), (at(40), "third"), (at(200), "far"), (at(5), "past")])).unwrap();
        let words = |r: &mut Reading, n| coming(&p, r, n, |w| w.word != "third").into_iter().map(|w| w.word).collect::<Vec<_>>();
        assert_eq!(words(&mut r, 8), ["tower", "walked", "best"], "in their order, without those too far or that don't fit");
        assert_eq!(words(&mut r, 2), ["tower", "best"], "the most useful ones");
        let now = coming(&p, &mut r, 8, |_| true);
        pictured(&p, &r, &now);
        pictured(&p, &r, &now);
        assert_eq!(lines(&p, "pictured").len(), 4);
        look_up(&p, "walked", p.now);
        let mut r = open(35);
        assert_eq!(words(&mut r, 8), ["best"]);
        assert_eq!(lines(&p, "known"), ["tower"], "walked was looked up");
        // Back again: it stays known, and is sent along.
        let mut r = open(12);
        assert_eq!(words(&mut r, 8), ["best"]);
        open(2);
        assert_eq!(get(&request(&p).unwrap(), "known "), [hex("tower")]);
        fs::remove_dir_all(&p.home).unwrap();
    }
    #[test]
    fn a_long_text_is_cut_to_what_felix_takes() {
        let p = kindle("cut", &[]);
        open_book(&p, &make(&Made { text: &format!("<p>{}</p>", "The incomprehensibilities of it and the antidisestablishmentarianisms was there. ".repeat(3000)), ..Default::default() }), 1.0, p.now);
        fs::write(p.state("known"), "x\n").unwrap();
        let b = request(&p).unwrap();
        assert!(b.len() < 60_000 && b.len() > 20_000);
        assert_eq!(mark("a"), "af63dc4c8601ec8c", "the same as in Felix");
        fs::remove_dir_all(&p.home).unwrap();
    }
}
