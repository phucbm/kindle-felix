//! The words that come next, and a brief of what was read last: when to ask Felix for them, what is sent, and what was prepared.
//! `state/ahead-<book>` holds what Felix answered: "ahead <from> <to>", then its words, best first; `state/brief-<book>` its last briefs.
use crate::book::{self, Reading, hex};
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
pub fn save(p: &Place, name: &str, l: &[String]) -> Result<(), String> {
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

/// What was read last, told in a few sentences by the AI. "next": a book just begun, what it is about to tell.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Brief { pub at: usize, pub kind: String, pub text: String }
fn brief_file(key: &str) -> String { format!("brief-{}", mark(key)) }
/// Newest place first; not those of pages further on, when the reader went back.
fn briefs(p: &Place, r: &mut Reading) -> Vec<Brief> {
    let until = r.after(r.place, 5.0).unwrap_or(r.place);
    let mut l: Vec<Brief> = lines(p, &brief_file(&r.entry.key)).iter().filter_map(|l| {
        let ["brief", at, kind, text] = l.split(' ').collect::<Vec<_>>()[..] else { return None };
        Some(Brief { at: at.parse().ok()?, kind: kind.into(), text: unhex(text) })
    }).filter(|b| b.at <= until).collect();
    l.sort_by_key(|b| std::cmp::Reverse(b.at));
    l
}
/// Whether that many minutes were read since then.
fn since(r: &mut Reading, at: usize, minutes: f32) -> bool { let place = r.place; r.after(at, minutes).is_ok_and(|t| t <= place) }

/// The brief to show, as long as it is of pages not far back.
pub fn told(p: &Place, r: &mut Reading) -> Option<Brief> {
    let b = briefs(p, r).into_iter().find(|b| b.kind != "none" && !b.text.is_empty())?;
    let long = if b.kind == "next" { MINUTES } else { 45.0 };
    (!since(r, b.at, long)).then_some(b)
}
/// `along`: words are asked for anyway, so that a newer brief costs little more.
fn brief_wanted(p: &Place, r: &mut Reading, along: bool) -> bool {
    if r.text.end.saturating_sub(r.place) < 500 { return false }
    match briefs(p, r).first() {
        None => true,
        Some(b) => since(r, b.at, if along { 3.0 } else if b.kind == "previously" { MINUTES } else { 5.0 }),
    }
}

/// The sentences for which words are wanted, from where to where. None: enough is prepared.
fn words_wanted(p: &Place, r: &mut Reading) -> Option<(usize, usize, Vec<(usize, String)>)> {
    if !r.lang.has_words() { return None }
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
    Some((from, to, list))
}

/// What to send to Felix. None: nothing is needed, or nothing can be asked for this book.
pub fn request(p: &Place) -> Option<String> {
    let mut r = Reading::now(p)?;
    let lang = r.lang.code()?;
    let words = words_wanted(p, &mut r);
    let brief = brief_wanted(p, &mut r, words.is_some());
    if words.is_none() && !brief { return None }
    let mut out = format!("ahead 1\nbook {} {} {lang}\n", hex(&r.entry.key), hex(&r.entry.title));
    let mut before = String::new();
    let mut text = vec![];
    if brief {
        out += &format!("brief {}\n", r.place);
        // Only what was read for certain: about the last half hour.
        let (t, all) = book::back(&mut r.text, r.place, ((r.speed * 2.0 * MINUTES) as usize).clamp(1500, 3500)).ok()?;
        let mut list = book::sentences(&t);
        // The ends are cut.
        if list.len() > 2 { list.pop(); if !all { list.remove(0); } }
        let mut from = list.len();
        let mut size = 0;
        while from > 0 && size + list[from - 1].1.len() + 12 < 18_000 { from -= 1; size += list[from].1.len() + 12 }
        for (at, s) in &list[from..] { before += &format!("{at}|{s}\n") }
        // Only just begun: the first pages, for a look ahead.
        if words.is_none() && all && t.len() < 1500 {
            let (t, _) = book::walk(&mut r.text, r.place, 1500).ok()?;
            text = book::sentences(&t);
            if text.len() > 1 { text.pop(); }
        }
    }
    let part = words.map(|(from, to, list)| { text = list; (from, to) });
    let mut known: Vec<String> = known(p, &r).into_iter().collect();
    known.sort();
    let all_text = if part.is_some() { text.iter().map(|s| s.1.to_lowercase()).collect::<Vec<_>>().join(" ") } else { String::new() };
    for k in known.iter().filter(|k| k.chars().count() < 60 && all_text.contains(k.trim_end_matches(['e', 'y']))).take(300) { out += &format!("known {}\n", hex(k)) }
    let mut body = String::new();
    let mut cut = None;
    for (at, s) in &text {
        if out.len() + before.len() + body.len() + s.len() + 80 > MOST_BYTES { cut = Some(*at); break }
        body += &format!("{at}|{s}\n");
    }
    if body.is_empty() && (part.is_some() || before.is_empty()) { return None }
    if let Some((from, to)) = part { out += &format!("part {from} {}\n", cut.unwrap_or(to)) }
    Some(format!("{out}text\n{body}{}{before}", if before.is_empty() { "" } else { "before\n" }))
}

/// Keeps Felix's answer. An error when it isn't whole.
pub fn take(p: &Place, answer: &str) -> Result<(), String> {
    let r = data::last_opened(p).ok_or("no book")?;
    let mut l: Vec<String> = answer.lines().map(String::from).collect();
    if l.pop().as_deref() != Some("end") { return Err("the answer isn't whole".into()) }
    let of = |kinds: &[&str]| l.iter().filter(|x| kinds.iter().any(|s| x.starts_with(s))).cloned().collect::<Vec<_>>();
    let (gloss, cost, brief, mine) = (of(&["gloss "]), of(&["cost "]), of(&["brief "]), of(&["ahead ", "next "]));
    if mine.is_empty() && brief.is_empty() || mine.first().is_some_and(|x| !x.starts_with("ahead ")) { return Err("not an answer".into()) }
    if !gloss.is_empty() || !cost.is_empty() {
        let mut a = lines(p, "answer");
        if !cost.is_empty() { a.retain(|x| !x.starts_with("cost ")) }
        a.extend(gloss);
        a.extend(cost);
        save(p, "answer", &a)?
    }
    if !brief.is_empty() {
        let mut old = lines(p, &brief_file(&r.key));
        old.extend(brief);
        save(p, &brief_file(&r.key), &old[old.len().saturating_sub(20)..])?
    }
    if mine.is_empty() { return Ok(()) }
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
        let told = |i: usize| take(&p, &format!("brief {} previously {}\nend\n", at(i), hex("The keeper walked."))).unwrap();
        told(10);
        let body = request(&p).unwrap();
        let (from, to) = part(&body);
        assert_eq!((from, to), (at(10), at(309)), "without the last sentence, which could be cut");
        assert_eq!(get(&body, "book "), [format!("{} {} en", hex("k1"), hex("A Book"))]);
        let said: Vec<&str> = body.split_once("\ntext\n").unwrap().1.lines().collect();
        assert_eq!((said.len(), said[0]), (299, format!("{from}|Keeper 10 walked to the tower and it was w10x.").as_str()));
        assert!(take(&p, "ahead 1 2\nnext 1").is_err() && take(&p, "<html>\nend\n").is_err());
        take(&p, &format!("gloss {} - {}\n{}", hex("en:glow"), hex("sáng"), answer(from, to, &[(at(40), "tower"), (at(20), "keeper"), (at(200), "later")]))).unwrap();
        assert_eq!(get(&lines(&p, "answer").join("\n"), "gloss ").len(), 1);
        for i in [10, 12, 100, 155] { open(i); told(i); assert!(request(&p).is_none(), "prepared: {i}") }
        open(170); told(170);
        assert_eq!(part(&request(&p).unwrap()).0, to, "goes on where the prepared part ends");
        open(450);
        assert_eq!(part(&request(&p).unwrap()), (at(450), text.len()), "a jump, and up to the end");
        open(2);
        assert_eq!(part(&request(&p).unwrap()).0, at(2), "before all that was prepared");
        open(599);
        assert!(request(&p).is_none(), "the end of the book");
        open_book(&p, &make(&Made { text: &"<p>Những chiếc thuyền nhỏ đi về phía biển.</p>".repeat(400), ..Default::default() }), 1.0, p.now);
        fs::remove_file(p.state(&brief_file("k1"))).unwrap();
        let body = request(&p).unwrap();
        assert!(get(&body, "part ").is_empty() && get(&body, "book ")[0].ends_with(" vi") && get(&body, "brief ").len() == 1, "Vietnamese: a brief, no words");
        take(&p, &format!("brief {} none -\nend\n", get(&body, "brief ")[0])).unwrap();
        assert!(request(&p).is_none(), "it was asked for, also when nothing could be said");
        open_book(&p, b"no book", 1.0, p.now);
        assert!(request(&p).is_none(), "can't be read");
        fs::remove_dir_all(&p.home).unwrap();
    }
    #[test]
    fn a_brief_of_what_was_read() {
        let p = kindle("brief", &[]);
        let text = story();
        let at = |i: usize| text.find(&format!("Keeper {i} ")).unwrap();
        let open = |i: usize| { open_book(&p, &make(&Made { text: &text, ..Default::default() }), at(i) as f64 * 100.0 / text.len() as f64, p.now - 60); Reading::now(&p).unwrap() };
        let sides = |b: &str| { let (_, t) = b.split_once("\ntext\n").unwrap(); let (t, b) = if let Some(b) = t.strip_prefix("before\n") { ("", b) } else { t.split_once("\nbefore\n").unwrap_or((t, "")) }; [t, b].map(|x| x.lines().map(String::from).collect::<Vec<_>>()) };
        let say = |i: usize, kind: &str, t: &str| take(&p, &format!("cost 0.0{}\nbrief {} {kind} {}\nend\n", i % 10, at(i), if t.is_empty() { "-".into() } else { hex(t) })).unwrap();
        // The first page: nothing was read, the text is there for a look ahead.
        open(0);
        let b = request(&p).unwrap();
        let [t, before] = sides(&b);
        assert!(t.len() > 100 && before.len() < 2 && get(&b, "brief ").len() == 1);
        // In the middle: with the words, in one request, and nothing of the pages to come among what was read.
        let mut r = open(400);
        let b = request(&p).unwrap();
        let [t, before] = sides(&b);
        assert_eq!((get(&b, "brief "), get(&b, "part ").len()), (vec![at(400).to_string().as_str()], 1));
        assert!(before.len() > 250 && before.last().unwrap().contains("Keeper 398") && !before.iter().any(|l| l.contains("Keeper 400")) && t[0].contains("Keeper 400"));
        assert!(told(&p, &mut r).is_none());
        let end = part(&b).1;
        take(&p, &answer(at(400), end, &[])).unwrap();
        // The words are there: the brief alone.
        let b = request(&p).unwrap();
        let [t, before] = sides(&b);
        assert!(t.is_empty() && before.len() > 250 && get(&b, "part ").is_empty());
        fs::write(p.state("answer"), "saved 1\ncost 0.50\nsign example.test\n").unwrap();
        say(400, "previously", "The keeper walked.");
        assert_eq!(lines(&p, "answer"), ["saved 1", "sign example.test", "cost 0.00"]);
        assert!(request(&p).is_none());
        assert_eq!(told(&p, &mut r).unwrap().text, "The keeper walked.");
        // Ten sentences are a minute.
        take(&p, &answer(end, text.len(), &[])).unwrap();
        assert!({ open(540); request(&p).is_none() });
        let mut r = open(551);
        assert!(request(&p).is_some() && told(&p, &mut r).is_some(), "a quarter of an hour on: a new one is due, the old one still stands");
        // Back to an earlier page: not the brief of a later one.
        let mut r = open(200);
        assert!(told(&p, &mut r).is_none() && !get(&request(&p).unwrap(), "brief ").is_empty());
        say(180, "next", "A keeper is about to walk.");
        let mut r = open(300);
        assert_eq!(told(&p, &mut r).unwrap().kind, "next");
        assert!(!get(&request(&p).unwrap(), "brief ").is_empty(), "enough was read now");
        assert!({ let mut r = open(340); told(&p, &mut r).is_none() }, "a look ahead is soon past");
        assert!(take(&p, "gloss a b c\nend\n").is_err());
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
        open_book(&p, &make(&Made { text: &format!("<p>{}</p>", "The incomprehensibilities of it and the antidisestablishmentarianisms was there. ".repeat(3000)), ..Default::default() }), 50.0, p.now);
        let b = request(&p).unwrap();
        assert!(b.len() < 60_000 && b.split_once("\nbefore\n").unwrap().1.len() > 10_000, "with what was read last");
        assert_eq!(mark("a"), "af63dc4c8601ec8c", "the same as in Felix");
        fs::remove_dir_all(&p.home).unwrap();
    }
}
