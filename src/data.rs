//! What there is to show: from the Kindle's own files (only read), and what Felix sent.
use crate::book::{Entry, Looked};
use crate::days::{self, Zone};
use crate::ahead;
use crate::book::hex;
use crate::designs::{Card, Mark, Now, Rolling, WEEKS};
use crate::settings::Settings;
use crate::reading::{self, Note, tidy};
use rusqlite::{Connection, OpenFlags};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

pub struct Place {
    /// /var/local/felix
    pub home: PathBuf,
    pub vocab: PathBuf,
    pub books: PathBuf,
    pub clippings: PathBuf,
    pub zone: Zone,
    pub now: i64,
}
impl Place {
    pub fn from_env() -> Place {
        let get = |k: &str, d: &str| PathBuf::from(std::env::var(k).unwrap_or(d.into()));
        let zone = std::env::var("FELIX_ZONE").ok().or_else(|| String::from_utf8(std::process::Command::new("date").arg("+%z").output().ok()?.stdout).ok()).unwrap_or_default();
        let now = std::env::var("FELIX_NOW").ok().and_then(|n| n.parse().ok()).unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64));
        Place { home: get("FELIX_DIR", "/var/local/felix"), vocab: get("FELIX_VOCAB", "/mnt/us/system/vocabulary/vocab.db"), books: get("FELIX_BOOKS", "/var/local/cc.db"), clippings: get("FELIX_CLIPS", "/mnt/us/documents/My Clippings.txt"), zone: Zone::parse(zone.trim()), now }
    }
    pub fn state(&self, name: &str) -> PathBuf { self.home.join("state").join(name) }
    pub fn settings(&self) -> PathBuf { self.home.join("settings") }
    pub fn photos(&self) -> PathBuf { self.home.join("photos") }
}

fn open(file: &Path) -> Option<Connection> {
    let c = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()?;
    c.busy_timeout(std::time::Duration::from_secs(3)).ok()?;
    Some(c)
}

pub struct Lookup { time: i64, word: String, stem: String, lang: String, sentence: String }

/// The same key as in Felix: wander and wandering are one word.
fn key(l: &Lookup) -> String { format!("{}:{}", l.lang.split('-').next().unwrap_or("").to_lowercase(), if l.stem.is_empty() { &l.word } else { &l.stem }.to_lowercase()) }

pub struct Word { pub key: String, pub word: String, last: usize }

/// The newest lookup's time, to see whether anything is new.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn newest(p: &Place) -> i64 {
    open(&p.vocab).and_then(|c| c.query_row("select coalesce(max(timestamp),0) from LOOKUPS", [], |r| r.get(0)).ok()).unwrap_or(0)
}

fn lookups(p: &Place, from: i64) -> Vec<Lookup> {
    let Some(c) = open(&p.vocab) else { return vec![] };
    let sql = "select l.timestamp/1000, w.word, coalesce(w.stem,''), coalesce(w.lang,''), coalesce(l.usage,'') from LOOKUPS l join WORDS w on w.id=l.word_key where l.timestamp>=?1 and w.word<>'' order by l.timestamp";
    let Ok(mut q) = c.prepare(sql) else { return vec![] };
    let tidy = |s: String| s.split_whitespace().collect::<Vec<_>>().join(" ");
    q.query_map([from * 1000], |r| Ok(Lookup { time: r.get(0)?, word: tidy(r.get(1)?), stem: tidy(r.get(2)?), lang: r.get(3)?, sentence: tidy(r.get(4)?) }))
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
}

/// "Writer, Anna" is how the library sorts it.
pub fn author(s: &str) -> String {
    match s.split_once(", ") { Some((b, a)) if !a.contains(',') && !s.contains(['&', ';']) => format!("{a} {b}"), _ => s.into() }
}

pub fn entries(p: &Place, most: u32) -> Vec<Entry> {
    let Some(c) = open(&p.books) else { return vec![] };
    let _ = c.execute("attach ?1 as v", [p.vocab.to_string_lossy()]);
    // The same rule as in sync.sh: no dictionaries, samples, scripts or text files.
    let sql = "select p_cdeKey, p_titles_0_nominal, coalesce(p_credits_0_name_collation,''), p_location, cast(coalesce(p_percentFinished,0) as real), cast(p_lastAccess as int) from Entries where p_type='Entry:Item' and p_location is not null and p_lastAccess>0 and p_titles_0_nominal<>'' and coalesce(p_cdeType,'')<>'EBSP' and coalesce(p_mimeType,'') not like 'text/%' and p_cdeKey not in (select id from v.DICT_INFO) order by p_lastAccess desc limit ?1";
    let Ok(mut q) = c.prepare(sql) else { return vec![] };
    q.query_map([most], |r| Ok(Entry { key: r.get(0)?, title: r.get(1)?, author: author(&r.get::<_, String>(2)?), file: r.get(3)?, percent: r.get::<_, f64>(4)?.clamp(0.0, 100.0), opened: r.get(5)? }))
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
}
/// The book being read.
pub fn last_opened(p: &Place) -> Option<Entry> { entries(p, 1).pop() }
/// Every book there, to count which can be read.
pub fn all_entries(p: &Place) -> Vec<Entry> { entries(p, 1000) }

/// Every word ever looked up, and as a dictionary has it, in small letters.
pub fn looked_words(p: &Place) -> HashSet<String> { lookups(p, 0).into_iter().flat_map(|l| [l.word.to_lowercase(), l.stem.to_lowercase()]).filter(|w| !w.is_empty()).collect() }
/// Those the owner never wants to see.
pub fn hidden_words(p: &Place) -> HashSet<String> { Settings::read(&p.settings()).hidden.iter().map(|k| k.split_once(':').map_or(k.as_str(), |x| x.1).to_string()).collect() }

/// What was looked up in this book, newest first.
pub fn looked_in(p: &Place, e: &Entry) -> Vec<Looked> {
    let Some(c) = open(&p.vocab) else { return vec![] };
    let sql = "select l.timestamp/1000, cast(coalesce(l.pos,'') as text), w.word, coalesce(l.usage,'') from LOOKUPS l join WORDS w on w.id=l.word_key join BOOK_INFO b on b.id=l.book_key where w.word<>'' and (b.asin=?1 or coalesce(b.asin,'')='' and b.title=?2) order by l.timestamp desc limit 300";
    let Ok(mut q) = c.prepare(sql) else { return vec![] };
    q.query_map([&e.key, &e.title], |r| Ok(Looked { time: r.get(0)?, at: r.get::<_, String>(1)?.parse().ok(), word: r.get(2)?, sentence: r.get(3)? })).map(|rows| rows.flatten().collect()).unwrap_or_default()
}

/// How many different words were looked up in it.
fn looked_count(p: &Place, e: &Entry) -> u32 {
    open(&p.vocab).and_then(|c| c.query_row("select count(distinct l.word_key) from LOOKUPS l join BOOK_INFO b on b.id=l.book_key where b.asin=?1 or coalesce(b.asin,'')='' and b.title=?2", [&e.key, &e.title], |r| r.get(0)).ok()).unwrap_or(0)
}

fn unhex(s: &str) -> String {
    let b: Vec<u8> = (0..s.len() / 2).filter_map(|i| u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()).collect();
    String::from_utf8_lossy(&b).into_owned()
}

struct Done { day: i64, key: String, title: String }
/// What Felix's last answer said: Vietnamese meanings, books finished in the last 12 months, words learned.
#[derive(Default)]
struct Known { words: HashMap<String, String>, done: Vec<Done>, learned: u32 }
fn known(p: &Place) -> Known {
    let mut out = Known::default();
    for l in std::fs::read_to_string(p.state("answer")).unwrap_or_default().lines() {
        let f: Vec<&str> = l.split(' ').collect();
        match f[..] {
            // A studied word's own meaning goes before the one the AI gave.
            ["word", k, meaning, _, _] if meaning != "-" => { out.words.insert(unhex(k), unhex(meaning)); }
            ["gloss", k, _, vi] => { out.words.entry(unhex(k)).or_insert(unhex(vi)); }
            ["done", d, k, t] => if let Some(day) = days::parse(d) { out.done.push(Done { day, key: k.into(), title: unhex(t) }) },
            ["learned", n] => out.learned = n.parse().unwrap_or(0),
            _ => {}
        }
    }
    out.done.sort_by_key(|d| std::cmp::Reverse(d.day));
    out
}

/// Minutes of each day and book, from the files sync.sh keeps: one line a minute, with the book's key in hex.
fn minutes(p: &Place) -> BTreeMap<i64, HashMap<String, u32>> {
    std::fs::read_dir(p.home.join("state")).into_iter().flatten().flatten()
        .filter_map(|e| {
            let day = days::parse(e.file_name().to_str()?.strip_prefix("read-")?)?;
            let mut m = HashMap::new();
            for l in std::fs::read_to_string(e.path()).ok()?.lines() { *m.entry(l.trim().to_string()).or_insert(0) += 1 }
            Some((day, m))
        })
        .collect()
}

/// The first day of the month, 11 months before this one.
fn year_before(today: i64) -> i64 {
    let (y, m, _) = days::date(today);
    if m == 12 { days::number(y, 1, 1) } else { days::number(y - 1, m + 1, 1) }
}
/// So many minutes make a week count.
const WEEK_COUNTS: u32 = 10;

/// The part of the sentence around the word that fits on a picture.
pub fn around(sentence: &str, word: &str, max: usize) -> [String; 3] {
    let s: Vec<char> = sentence.chars().collect();
    let low = |c: &char| c.to_lowercase().next().unwrap_or(*c);
    let (sl, wl): (Vec<char>, Vec<char>) = (s.iter().map(low).collect(), word.chars().collect::<Vec<_>>().iter().map(low).collect());
    let n = wl.len();
    let whole = |i: usize| (i == 0 || !s[i - 1].is_alphanumeric()) && (i + n == s.len() || !s[i + n].is_alphanumeric());
    let places: Vec<usize> = if n == 0 || n > sl.len() { vec![] } else { (0..=sl.len() - n).filter(|i| sl[*i..i + n] == wl[..]).collect() };
    let text = |a: usize, b: usize| s[a..b].iter().collect::<String>();
    let Some(at) = places.iter().copied().find(|i| whole(*i)).or(places.first().copied()) else { return [text(0, s.len().min(max)), String::new(), String::new()] };
    let (mut from, mut to) = (0, s.len());
    if s.len() > max {
        from = at.saturating_sub(max.saturating_sub(n) / 2).min(s.len() - max);
        to = (from + max).max(at + n).min(s.len());
        let spaced = s.contains(&' ');
        if spaced && from > 0 { from = (from..at).find(|i| s[*i] == ' ').map_or(at, |i| i + 1) }
        if spaced && to < s.len() { to = (at + n..to).rev().find(|i| s[*i] == ' ').unwrap_or(at + n) }
    }
    [format!("{}{}", if from > 0 { "…" } else { "" }, text(from, at)), text(at, at + n), format!("{}{}", text(at + n, to), if to < s.len() { "…" } else { "" })]
}

const COMMON: &str = " a about after again all also always am an and any are as at away back be because been before being but by came can come could day did do does down each even ever every few first for from get give go good had has have he her here him his how i if in into is it its just know last let like little long look made make many me more most much must my never new no not now of off old on once one only or other our out over own right said same say see she should so some still such take than that the their them then there these they thing think this those through time to too two under up upon us very was way we well went were what when where which while who why will with would year yes you your 的 了 是 我 你 他 她 不 在 有 和 就 也 都 这 那 一 个 们 ";

fn vietnamese(l: &Lookup) -> bool { l.lang.starts_with("vi") || l.word.to_lowercase().chars().any(|c| matches!(c as u32, 0x1ea0..=0x1ef9) || "ăđơư".contains(c)) }

pub struct All {
    looked: Vec<Lookup>,
    /// Newest first.
    pub words: Vec<Word>,
    known: Known,
    minutes: BTreeMap<i64, HashMap<String, u32>>,
    from: i64,
}

impl All {
    pub fn read(p: &Place, s: &Settings) -> All {
        let today = p.zone.day(p.now);
        let year = year_before(today);
        let since = s.since.unwrap_or(i64::MIN / 200000);
        let looked = lookups(p, p.zone.start(since.max(year)).max(0));
        let mut words: Vec<Word> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        for (i, l) in looked.iter().enumerate() {
            let k = key(l);
            match at.get(&k) {
                Some(n) => { words[*n].last = i }
                None => { at.insert(k.clone(), words.len()); words.push(Word { key: k, word: if l.stem.is_empty() { l.word.clone() } else { l.stem.clone() }, last: i }) }
            }
        }
        words.retain(|w| !COMMON.contains(&format!(" {} ", w.word.to_lowercase())) && !s.hidden.contains(&w.key));
        words.sort_by_key(|w| std::cmp::Reverse(w.last));
        All { looked, words, known: known(p), minutes: minutes(p), from: since.max(year) }
    }

    /// The words looked up last, as they stood in the sentence, with the Vietnamese. Newest first.
    pub fn lately(&self, most: usize) -> Vec<(String, String, String)> {
        self.words.iter().map(|w| (w, &self.looked[w.last])).filter(|(_, l)| !vietnamese(l)).take(most)
            .map(|(w, l)| (l.word.clone(), l.sentence.clone(), self.known.words.get(&w.key).cloned().unwrap_or_default())).collect()
    }

    fn on(&self, day: i64) -> u32 { self.minutes.get(&day).map_or(0, |m| m.values().sum()) }
    fn of_book(&self, key: &str) -> u32 { self.minutes.values().filter_map(|m| m.get(key)).sum() }

    /// `stay`: the same highlight or note of the book as last time.
    pub fn card(&self, p: &Place, note: Note, stay: bool) -> Card {
        let today = p.zone.day(p.now);
        let first = year_before(today);
        let (y0, m0, _) = days::date(first);
        let (y, m, _) = days::date(today);
        let mut r = Rolling { from: (y0, m0), to: (y, m), learned: self.known.learned, ..Default::default() };
        for d in self.minutes.keys().filter(|d| **d >= self.from && **d <= today) {
            let (a, b, _) = days::date(*d);
            r.months[((a - y0) * 12 + b as i64 - m0 as i64) as usize] += self.on(*d);
        }
        r.minutes = r.months.iter().sum();
        let begin = p.zone.start(self.from);
        r.words = self.looked.iter().filter(|l| l.time >= begin).map(key).collect::<HashSet<_>>().len() as u32;
        let done: Vec<&Done> = self.known.done.iter().filter(|d| d.day >= first).collect();
        r.finished = done.len() as u32;
        let monday = today - days::weekday(today) as i64;
        r.monday = monday - 7 * (WEEKS as i64 - 1);
        r.days = (r.monday..=today).map(|d| if d >= self.from { self.on(d) } else { 0 }).collect();
        r.finished_lately = done.iter().filter(|d| d.day >= r.monday).count() as u32;
        // This week can still come: it doesn't end the streak.
        let counts = |monday: i64| (monday..monday + 7).filter(|d| *d >= self.from).map(|d| self.on(d)).sum::<u32>() >= WEEK_COUNTS;
        r.streak = counts(monday) as u32 + (1..).take_while(|n| counts(monday - 7 * n)).count() as u32;
        Card {
            note, rolling: r, notice: notice(p),
            shelf: done.iter().map(|d| (tidy(&d.title, ""), self.of_book(&d.key))).collect(),
            now: last_opened(p).map(|e| self.now(p, &e, stay)),
        }
    }

    fn now(&self, p: &Place, e: &Entry, stay: bool) -> Now {
        let k = hex(&e.key);
        let minutes = self.of_book(&k);
        let done = e.percent >= 99.0 || self.known.done.iter().any(|d| d.key == k) && e.percent >= 95.0;
        let mark = mark(p, &e.title, stay);
        let mut seen: Vec<String> = vec![];
        if mark.is_none() { for l in looked_in(p, e) { if !seen.contains(&l.word) && seen.len() < 12 { seen.push(l.word) } } }
        Now {
            title: tidy(&e.title, &e.author), author: e.author.clone(), percent: if done { 100 } else { e.percent as u32 }, minutes,
            days: self.minutes.values().filter(|m| m.contains_key(&k)).count() as u32, words: looked_count(p, e),
            left: if done { None } else { left(p, &k, e.percent, minutes) }, mark, seen,
        }
    }

    /// Where the book stood when it was first seen: from then on the pace is known.
    pub fn keep_pace(&self, p: &Place) {
        let Some(e) = last_opened(p) else { return };
        let k = hex(&e.key);
        let mut l = ahead::lines(p, "pace");
        // Going back in the book begins anew.
        if pace(&l, &k).is_some_and(|(from, _)| from <= e.percent) { return }
        l.retain(|x| !x.starts_with(&format!("{k} ")));
        l.push(format!("{k} {:.2} {}", e.percent, self.of_book(&k)));
        let from = l.len().saturating_sub(100);
        let _ = ahead::save(p, "pace", &l[from..]);
    }
}

fn pace(l: &[String], key: &str) -> Option<(f64, u32)> {
    l.iter().find_map(|x| { let mut f = x.strip_prefix(key)?.strip_prefix(' ')?.split(' '); Some((f.next()?.parse().ok()?, f.next()?.parse().ok()?)) })
}
/// Minutes until the end, at the pace since then. None while too little is known.
fn left(p: &Place, key: &str, percent: f64, minutes: u32) -> Option<u32> {
    let (from, had) = pace(&ahead::lines(p, "pace"), key)?;
    let (gained, took) = (percent - from, minutes.saturating_sub(had));
    (gained >= 3.0 && took >= 20).then(|| ((100.0 - percent) * took as f64 / gained).round().max(1.0) as u32)
}

/// A highlight Felix let through, or a note of the owner's, from this book: in turn, those shown lately last.
/// Each line of `state/marked` is one picture.
fn mark(p: &Place, title: &str, stay: bool) -> Option<Mark> {
    let allowed: HashSet<String> = reading::clippings(p).into_iter().map(|q| q.mark).collect();
    let shown = ahead::lines(p, "marked");
    let id = |c: &crate::clips::Clip| format!("{}{}", if c.note { "n" } else { "h" }, ahead::mark(&c.text));
    let here: Vec<crate::clips::Clip> = crate::clips::all(p).into_iter()
        .filter(|c| c.book.trim() == title.trim() && (c.note || allowed.contains(&ahead::mark(&c.text))) && crate::climb::fits(&c.text)).collect();
    let at = |c: &crate::clips::Clip| shown.iter().rposition(|l| *l == id(c)).map_or(0, |i| i + 1);
    let last = here.iter().max_by_key(|c| at(c)).filter(|c| at(c) > 0);
    let c = match last {
        Some(c) if stay => c,
        // A note after a highlight, and the other way round, when there are both.
        _ => { let turn = last.is_some_and(|l| !l.note); here.iter().enumerate().min_by_key(|(i, c)| (c.note != turn, at(c), *i))?.1 }
    };
    Some(Mark { note: c.note, text: if c.note { c.text.clone() } else { reading::bare(&c.text) }, page: c.page.clone(), id: id(c) })
}
/// This one was on the picture.
pub fn marked(p: &Place, m: &Mark) {
    let mut l = ahead::lines(p, "marked");
    l.retain(|x| *x != m.id);
    l.push(m.id.clone());
    let from = l.len().saturating_sub(1000);
    let _ = ahead::save(p, "marked", &l[from..]);
}

/// Shown when several syncs in a row failed and the last good one is two days ago or more.
fn notice(p: &Place) -> Option<String> {
    let read = |n: &str| std::fs::read_to_string(p.state(n)).unwrap_or_default();
    let failed = read("failed").lines().count();
    let last: i64 = read("last").trim().parse().ok()?;
    if failed < 6 || p.now - last < 2 * 86400 { return None }
    let day = p.zone.day(last);
    Some(if p.zone.day(p.now) - day < 7 { format!("Not synced since {}", days::WEEKDAYS[days::weekday(day)]) } else { let (_, m, d) = days::date(day); format!("Not synced since {d} {}", days::MONTHS[m as usize - 1]) })
}

/// The photos that are ready, by name.
pub fn photos(p: &Place) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(p.photos()).into_iter().flatten().flatten().filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".png")?.to_string())).collect();
    out.sort();
    out
}

/// What is started from here gets none of our open files. The touchscreen is ours alone while the page is
/// open: an SSH server that inherited it would keep it from the Kindle long after the page is gone.
#[cfg_attr(not(all(target_os = "linux", target_arch = "arm")), allow(dead_code))]
pub fn keep_open_files() {
    for fd in 3..256 { unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC); } }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A Kindle in a folder, at 2027-01-02 21:00 in Hanoi.
    pub fn kindle(name: &str, looked: &[(&str, &str, &str, &str)]) -> Place {
        let home = std::env::temp_dir().join(format!("felix-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("state")).unwrap();
        std::fs::create_dir_all(home.join("photos")).unwrap();
        let zone = Zone(25200);
        let (vocab, books) = (home.join("vocab.db"), home.join("cc.db"));
        let c = Connection::open(&vocab).unwrap();
        c.execute_batch("create table WORDS(id text primary key,word text,stem text,lang text); create table LOOKUPS(id text primary key,word_key text,book_key text,usage text,timestamp integer,pos text); create table BOOK_INFO(id text primary key,title text,authors text,asin text); create table DICT_INFO(id text); insert into BOOK_INFO values('b','A Book','Doe, Jane','k1');").unwrap();
        for (i, (when, word, stem, usage)) in looked.iter().enumerate() {
            let (d, h) = when.split_once(' ').unwrap();
            let (h, m) = h.split_once(':').unwrap();
            let t = zone.start(days::parse(d).unwrap()) + h.parse::<i64>().unwrap() * 3600 + m.parse::<i64>().unwrap() * 60;
            let lang = if word.chars().any(crate::text::is_cjk) { "zh" } else { "en" };
            c.execute("insert or ignore into WORDS values(?1,?2,?3,?4)", (format!("{lang}:{word}"), word, stem, lang)).unwrap();
            c.execute("insert into LOOKUPS values(?1,?2,'b',?3,?4,null)", (i.to_string(), format!("{lang}:{word}"), usage, t * 1000)).unwrap();
        }
        let c = Connection::open(&books).unwrap();
        c.execute_batch("create table Entries(p_type,p_location,p_lastAccess,p_titles_0_nominal,p_cdeType,p_mimeType,p_cdeKey,p_credits_0_name_collation,p_percentFinished,p_thumbnail); insert into Entries values('Entry:Item','/x',5,'A Book','EBOK','application/x','k1','Doe, Jane',41.7,''),('Entry:Item','/y',9,'Jobman','PDOC','text/x-shellscript','k2','',0,'');").unwrap();
        Place { clippings: home.join("clips.txt"), home, vocab, books, zone, now: zone.start(days::parse("2027-01-02").unwrap()) + 21 * 3600 }
    }

    pub fn look_up(p: &Place, word: &str, time: i64) {
        let c = Connection::open(&p.vocab).unwrap();
        c.execute("insert or ignore into WORDS values(?1,?2,?2,'en')", (format!("en:{word}"), word)).unwrap();
        c.execute("insert into LOOKUPS values(?1,?2,'b','',?3,null)", (format!("{word}{time}"), format!("en:{word}"), time * 1000)).unwrap();
    }
    /// Puts a file in place of the test's book.
    pub fn open_book(p: &Place, file: &[u8], percent: f64, opened: i64) {
        let f = p.home.join("book.mobi");
        std::fs::write(&f, file).unwrap();
        Connection::open(&p.books).unwrap().execute("update Entries set p_location=?1, p_percentFinished=?2, p_lastAccess=?3 where p_cdeKey='k1'", (f.to_string_lossy(), percent, opened)).unwrap();
    }

    #[test]
    fn cuts_the_sentence_around_the_word() {
        assert_eq!(around("The cat sat.", "cat", 130), ["The ", "cat", " sat."].map(String::from));
        assert_eq!(around("A category of Cats, one cat.", "cat", 130)[0], "A category of Cats, one ", "the word itself, not a part of another");
        let long = format!("{} needle {}", "before ".repeat(40), "after ".repeat(40));
        let [a, b, c] = around(&long, "NEEDLE", 130);
        assert!(a.starts_with("…before") && b == "needle" && c.ends_with("after…"), "{a}|{b}|{c}");
        assert!([&a, &b, &c].iter().map(|s| s.chars().count()).sum::<usize>() <= 133);
        assert_eq!(around("nothing here", "word", 5), ["nothi", "", ""].map(String::from));
        assert_eq!(around("", "word", 5)[1], "");
        assert_eq!(around("ế", "ẾẾẾ", 5)[1], "");
        let zh = "这".repeat(60) + "觉得" + &"那".repeat(60);
        let [a, b, c] = around(&zh, "觉得", 44);
        assert!(a.starts_with('…') && b == "觉得" && c.ends_with('…') && a.chars().count() + c.chars().count() < 46);
    }

    #[test]
    fn a_card_has_everything() {
        let p = kindle("card", &[("2026-12-20 20:00", "old", "", "x old"), ("2026-12-28 22:00", "glow", "", "to glow"), ("2027-01-01 21:00", "wander", "", "they wander"), ("2027-01-01 23:30", "wandering", "wander", "it was wandering by"), ("2027-01-02 00:10", "the", "", "the"), ("2027-01-02 00:20", "mưa", "", "trời mưa"), ("2027-01-02 00:30", "maple", "", "a maple")]);
        let hex = crate::book::hex;
        std::fs::write(p.state("answer"), format!("saved 5\nword {} {} - 1\ndone 2026-12-30 6b39 {}\ndone 2025-12-30 6b38 78\ndone x 1 2\nlearned 3\ngloss {} - {}\ngloss {} - {}\nword {} - - 0\n", hex("en:wander"), hex("đi lang thang"), hex("Đường về phía biển"), hex("en:wander"), hex("other"), hex("en:glow"), hex("toả sáng"), hex("en:glow"))).unwrap();
        std::fs::write(p.state("read-2027-01-01"), "6b31\n".repeat(35)).unwrap();
        std::fs::write(p.state("read-2026-12-31"), "6b39\n".repeat(50)).unwrap();
        let mut s = Settings { since: days::parse("2026-12-28"), ..Default::default() };
        let a = All::read(&p, &s);
        let said = |a: &All| a.lately(9).iter().map(|(w, s, v)| format!("{w}|{s}|{v}")).collect::<Vec<_>>();
        assert_eq!(said(&a), ["maple|a maple|", "wandering|it was wandering by|đi lang thang", "glow|to glow|toả sáng"], "none from before the start, no common or Vietnamese words");
        let c = a.card(&p, Note::default(), false);
        let r = &c.rolling;
        assert_eq!((r.from, r.to, r.minutes, r.months[10], r.months[11]), ((2026, 2), (2027, 1), 85, 50, 35), "December stays in January");
        assert_eq!((r.words, r.finished, r.finished_lately, r.learned, r.streak), (5, 1, 1, 3, 1), "everything since the start");
        assert_eq!((days::text(r.monday).as_str(), r.days.len(), &r.days[28..]), ("2026-11-30", 34, &[0, 0, 0, 50, 35, 0][..]), "five weeks, until today");
        let n = c.now.clone().unwrap();
        assert_eq!((n.title.as_str(), n.author.as_str(), n.percent, n.minutes, n.days, n.left), ("A Book", "Jane Doe", 41, 35, 1, None), "Jobman is no book");
        assert_eq!((n.words, n.seen[0].as_str(), n.mark.is_none()), (7, "maple", true));
        assert_eq!(c.shelf, [("Đường về phía biển".to_string(), 50)]);
        s.hidden = vec!["en:maple".into()];
        assert_eq!(said(&All::read(&p, &s)).len(), 2);
        assert!(c.notice.is_none());
        std::fs::write(p.state("last"), (p.now - 3 * 86400).to_string()).unwrap();
        std::fs::write(p.state("failed"), "x\n".repeat(6)).unwrap();
        assert_eq!(notice(&p).unwrap(), "Not synced since Wednesday");
        std::fs::write(p.state("failed"), "x\n".repeat(5)).unwrap();
        assert!(notice(&p).is_none(), "a few misses are nothing to worry about");
        std::fs::remove_dir_all(&p.home).unwrap();
    }

    #[test]
    fn a_streak_of_weeks() {
        let p = kindle("streak", &[]);
        let s = Settings { since: days::parse("2026-11-02"), ..Default::default() };
        let read = |d: &str, n: usize| std::fs::write(p.state(&format!("read-{d}")), "6b31\n".repeat(n)).unwrap();
        let streak = || All::read(&p, &s).card(&p, Note::default(), false).rolling.streak;
        assert_eq!(streak(), 0);
        read("2026-12-21", 6); read("2026-12-27", 4); read("2026-12-14", 90); read("2026-11-30", 90);
        assert_eq!(streak(), 2, "this week can still come, and ten minutes in a week are enough");
        read("2027-01-02", 9);
        assert_eq!(streak(), 2);
        read("2027-01-01", 1);
        assert_eq!(streak(), 3);
        read("2026-12-08", 9);
        assert_eq!(streak(), 3, "nine are not");
        read("2026-12-08", 10);
        assert_eq!(streak(), 5);
        read("2026-10-30", 90); read("2026-11-24", 90); read("2026-11-17", 90); read("2026-11-10", 90); read("2026-11-02", 90);
        assert_eq!(streak(), 9, "nothing from before the start");
        std::fs::remove_dir_all(&p.home).unwrap();
    }

    #[test]
    fn the_pace_is_known_after_a_while() {
        let p = kindle("pace", &[]);
        let read = |n: usize| std::fs::write(p.state("read-2027-01-02"), "6b31\n".repeat(n)).unwrap();
        let now = |percent: f64| {
            Connection::open(&p.books).unwrap().execute("update Entries set p_percentFinished=?1 where p_cdeKey='k1'", [percent]).unwrap();
            let a = All::read(&p, &Settings::default());
            a.keep_pace(&p);
            a.card(&p, Note::default(), false).now.unwrap()
        };
        read(30);
        assert_eq!(now(40.0).left, None);
        read(50);
        assert_eq!(now(42.0).left, None, "too little");
        read(90);
        assert_eq!(now(50.0).left, Some(300), "60 minutes for 10 percent");
        assert_eq!((now(10.0).left, now(99.2).percent, now(99.2).left), (None, 100, None), "back to the start; the end");
        std::fs::remove_dir_all(&p.home).unwrap();
    }

    #[test]
    fn highlights_and_notes_of_the_book_take_turns() {
        let p = kindle("marks", &[]);
        let e = |book: &str, about: &str, text: &str| format!("{book}\n- Your {about} | Added on Friday, January 1, 2027 9:00:00 PM\n\n{text}\n==========\n");
        let mut file = e("A Book (Doe, Jane)", "Highlight on page 5", "“The first of the boats came home.”") + &e("A Book (Doe, Jane)", "Highlight on page 6", "The second of the boats came home.") + &e("Tides (X)", "Note on page 1", "Of another book.");
        let get = |stay| All::read(&p, &Settings::default()).card(&p, Note::default(), stay).now.unwrap().mark;
        std::fs::write(&p.clippings, &file).unwrap();
        assert!(get(false).is_none(), "no highlight before Felix let it through");
        std::fs::write(p.state("answer"), ["“The first of the boats came home.”", "The second of the boats came home."].map(|t| format!("clip {}\n", crate::ahead::mark(t))).concat()).unwrap();
        let next = || { let m = get(false).unwrap(); marked(&p, &m); assert_eq!(get(true).unwrap(), m, "the same again"); (m.text.split(' ').nth(1).unwrap_or("").to_string(), m.page) };
        assert_eq!([next(), next(), next()], [("second", "6"), ("first", "5"), ("second", "6")].map(|(a, b)| (a.to_string(), b.to_string())));
        file += &e("A Book (Doe, Jane)", "Note on Location 9", "Why boats?");
        file += &e("A Book (Doe, Jane)", "Note on Location 9", &"far too long ".repeat(60));
        std::fs::write(&p.clippings, &file).unwrap();
        assert_eq!([next().0, next().0, next().0, next().0], ["boats?", "first", "boats?", "second"]);
        std::fs::remove_dir_all(&p.home).unwrap();
    }

    #[test]
    fn an_empty_or_missing_kindle_is_no_problem() {
        let mut p = kindle("empty", &[]);
        for gone in [false, true] {
            if gone { p.vocab = "/none".into(); p.books = "/none".into() }
            let s = Settings::default();
            let a = All::read(&p, &s);
            assert!(a.lately(5).is_empty());
            let c = a.card(&p, crate::reading::gather(&p, &a, false, &crate::text::Fonts::new(None)), false);
            assert!(c.can("year") && c.can("bookshelf") && !c.can("reading") && c.can("book") != gone);
        }
        std::fs::remove_dir_all(&p.home).unwrap();
    }
}

#[cfg(test)]
mod open_files {
    #[test]
    fn are_not_inherited() {
        let fd = unsafe { libc::open(c"/dev/null".as_ptr(), libc::O_RDONLY) };
        let seen = || std::process::Command::new("sh").args(["-c", &format!("[ -e /dev/fd/{fd} ]")]).status().unwrap().success();
        assert!(seen());
        super::keep_open_files();
        assert!(!seen());
    }
}
