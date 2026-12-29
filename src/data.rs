//! What there is to show: from the Kindle's own files (only read), and what Felix sent.
use crate::book::{Entry, Looked};
use crate::days::{self, Zone};
use crate::designs::{Book, Card, Month, Year};
use crate::settings::{Settings, Words};
use crate::text::is_cjk;
use rusqlite::{Connection, OpenFlags};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub struct Place {
    /// /var/local/felix
    pub home: PathBuf,
    pub vocab: PathBuf,
    pub books: PathBuf,
    pub zone: Zone,
    pub now: i64,
}
impl Place {
    pub fn from_env() -> Place {
        let get = |k: &str, d: &str| PathBuf::from(std::env::var(k).unwrap_or(d.into()));
        let zone = std::env::var("FELIX_ZONE").ok().or_else(|| String::from_utf8(std::process::Command::new("date").arg("+%z").output().ok()?.stdout).ok()).unwrap_or_default();
        let now = std::env::var("FELIX_NOW").ok().and_then(|n| n.parse().ok()).unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64));
        Place { home: get("FELIX_DIR", "/var/local/felix"), vocab: get("FELIX_VOCAB", "/mnt/us/system/vocabulary/vocab.db"), books: get("FELIX_BOOKS", "/var/local/cc.db"), zone: Zone::parse(zone.trim()), now }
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

pub struct Lookup { time: i64, word: String, stem: String, lang: String, sentence: String, book: String, author: String }

/// The same key as in Felix: wander and wandering are one word.
fn key(l: &Lookup) -> String { format!("{}:{}", l.lang.split('-').next().unwrap_or("").to_lowercase(), if l.stem.is_empty() { &l.word } else { &l.stem }.to_lowercase()) }

pub struct Word { pub key: String, pub word: String, pub times: u32, last: usize }

/// The newest lookup's time, to see whether anything is new.
pub fn newest(p: &Place) -> i64 {
    open(&p.vocab).and_then(|c| c.query_row("select coalesce(max(timestamp),0) from LOOKUPS", [], |r| r.get(0)).ok()).unwrap_or(0)
}

fn lookups(p: &Place, from: i64) -> Vec<Lookup> {
    let Some(c) = open(&p.vocab) else { return vec![] };
    let sql = "select l.timestamp/1000, w.word, coalesce(w.stem,''), coalesce(w.lang,''), coalesce(l.usage,''), coalesce(b.title,''), coalesce(b.authors,'') from LOOKUPS l join WORDS w on w.id=l.word_key left join BOOK_INFO b on b.id=l.book_key where l.timestamp>=?1 and w.word<>'' order by l.timestamp";
    let Ok(mut q) = c.prepare(sql) else { return vec![] };
    let tidy = |s: String| s.split_whitespace().collect::<Vec<_>>().join(" ");
    q.query_map([from * 1000], |r| Ok(Lookup { time: r.get(0)?, word: tidy(r.get(1)?), stem: tidy(r.get(2)?), lang: r.get(3)?, sentence: tidy(r.get(4)?), book: tidy(r.get(5)?), author: tidy(r.get(6)?) }))
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
}

/// "Writer, Anna" is how the library sorts it.
fn author(s: &str) -> String {
    match s.split_once(", ") { Some((b, a)) if !a.contains(',') && !s.contains(['&', ';']) => format!("{a} {b}"), _ => s.into() }
}

fn entries(p: &Place, most: u32) -> Vec<Entry> {
    let Some(c) = open(&p.books) else { return vec![] };
    let _ = c.execute("attach ?1 as v", [p.vocab.to_string_lossy()]);
    // The same rule as in sync.sh: no dictionaries, samples, scripts or text files.
    let sql = "select p_cdeKey, p_titles_0_nominal, coalesce(p_credits_0_name_collation,''), p_location, cast(coalesce(p_percentFinished,0) as real), cast(p_lastAccess as int) from Entries where p_type='Entry:Item' and p_location is not null and p_lastAccess>0 and p_titles_0_nominal<>'' and coalesce(p_cdeType,'')<>'EBSP' and coalesce(p_mimeType,'') not like 'text/%' and p_cdeKey not in (select id from v.DICT_INFO) order by p_lastAccess desc limit ?1";
    let Ok(mut q) = c.prepare(sql) else { return vec![] };
    q.query_map([most], |r| Ok(Entry { key: r.get(0)?, title: r.get(1)?, author: author(&r.get::<_, String>(2)?), file: r.get(3)?, percent: r.get::<_, f64>(4)?.clamp(0.0, 100.0), opened: r.get(5)? }))
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
}
fn book_list(p: &Place) -> Vec<Book> { entries(p, 200).into_iter().map(|e| Book { title: e.title, author: e.author, percent: e.percent as u32 }).collect() }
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

fn unhex(s: &str) -> String {
    let b: Vec<u8> = (0..s.len() / 2).filter_map(|i| u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()).collect();
    String::from_utf8_lossy(&b).into_owned()
}

/// What Felix's last answer said: meanings of studied words, books finished this year, words learned.
#[derive(Default)]
struct Known { words: HashMap<String, (String, String, bool)>, finished: Vec<String>, learned: u32 }
fn known(p: &Place) -> Known {
    let mut out = Known::default();
    for l in std::fs::read_to_string(p.state("answer")).unwrap_or_default().lines() {
        let f: Vec<&str> = l.split(' ').collect();
        match f[..] {
            ["word", k, meaning, reading, learned] => { out.words.insert(unhex(k), (unhex(meaning.trim_start_matches('-')), unhex(reading.trim_start_matches('-')), learned == "1")); }
            ["finished", t] => out.finished.push(unhex(t)),
            ["learned", n] => out.learned = n.parse().unwrap_or(0),
            _ => {}
        }
    }
    out
}

/// Minutes of each day, from the files sync.sh keeps: one line a minute.
fn minutes(p: &Place) -> HashMap<i64, u32> {
    std::fs::read_dir(p.home.join("state")).into_iter().flatten().flatten()
        .filter_map(|e| Some((days::parse(e.file_name().to_str()?.strip_prefix("read-")?)?, std::fs::read(e.path()).ok()?.iter().filter(|b| **b == b'\n').count() as u32)))
        .collect()
}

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

pub struct All {
    looked: Vec<Lookup>,
    /// Newest first.
    pub words: Vec<Word>,
    known: Known,
    books: Vec<Book>,
    minutes: HashMap<i64, u32>,
    from: i64,
}

impl All {
    pub fn read(p: &Place, s: &Settings) -> All {
        let today = p.zone.day(p.now);
        let year = days::number(days::date(today).0, 1, 1);
        // In the first days of a year the last evening may lie in the old one.
        let since = s.since.unwrap_or(i64::MIN / 200000);
        let looked = lookups(p, p.zone.start(since.max(year - 40)).max(0));
        let mut words: Vec<Word> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        for (i, l) in looked.iter().enumerate() {
            let k = key(l);
            match at.get(&k) {
                Some(n) => { words[*n].times += 1; words[*n].last = i }
                None => { at.insert(k.clone(), words.len()); words.push(Word { key: k, word: if l.stem.is_empty() { l.word.clone() } else { l.stem.clone() }, times: 1, last: i }) }
            }
        }
        words.retain(|w| !COMMON.contains(&format!(" {} ", w.word.to_lowercase())) && !s.hidden.contains(&w.key));
        words.sort_by_key(|w| std::cmp::Reverse(w.last));
        All { looked, words, known: known(p), books: book_list(p), minutes: minutes(p), from: since.max(year) }
    }

    fn time(&self, w: &Word) -> i64 { self.looked[w.last].time }

    /// The words that may be on a picture now, by the setting.
    pub fn choice(&self, p: &Place, s: &Settings) -> Vec<&Word> {
        if let Some(k) = self.words.iter().find(|w| Some(&w.key) == s.keep.as_ref()) { return vec![k] }
        let last = self.words.first().map_or(0, |w| p.zone.reading_day(self.time(w)));
        let from = match s.words { Words::Night => last, Words::Week => p.zone.reading_day(p.now) - 6, Words::All => i64::MIN };
        let out: Vec<&Word> = self.words.iter().filter(|w| p.zone.reading_day(self.time(w)) >= from).collect();
        // Nothing read this week: better the last evening than an empty screen.
        if out.is_empty() { self.words.iter().filter(|w| p.zone.reading_day(self.time(w)) == last).collect() } else { out }
    }

    pub fn is_chinese(w: &Word) -> bool { w.word.chars().any(is_cjk) }

    pub fn card(&self, p: &Place, s: &Settings, word: Option<&Word>) -> Card {
        let today = p.zone.day(p.now);
        let (y, m, _) = days::date(today);
        let january = days::number(y, 1, 1);
        let mut c = Card::default();
        c.reading_now = self.books.first().cloned().unwrap_or_default();
        let meaning = |k: &str| self.known.words.get(k).map(|w| w.0.clone()).unwrap_or_default();
        if let Some(w) = word {
            let l = &self.looked[w.last];
            c.word = w.word.clone();
            c.key = w.key.clone();
            c.sentence = around(&l.sentence, &l.word, if All::is_chinese(w) { 44 } else { 130 });
            if let Some((a, b, _)) = self.known.words.get(&w.key) { c.meaning = a.clone(); c.reading = b.clone() }
            c.book = self.books.iter().find(|b| b.title == l.book).cloned().unwrap_or(Book { title: l.book.clone(), author: author(&l.author), ..Default::default() });
            c.others = self.words.iter().filter(|o| o.key != w.key && self.looked[o.last].book == l.book).take(9).map(|o| (o.word.clone(), meaning(&o.key))).collect();
            // Steady for a word, so that its mountains stay the same.
            c.seed = w.key.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619)) % 100000;
        }
        let mut again: Vec<&Word> = self.words.iter().filter(|w| w.times > 1).collect();
        again.sort_by_key(|w| std::cmp::Reverse(w.times));
        c.repeated = again.iter().take(9).map(|w| (w.word.clone(), w.times)).collect();

        if let Some(first) = self.words.first() {
            let t = self.time(first);
            let (day, now) = (p.zone.reading_day(t), p.zone.reading_day(p.now));
            let evening = p.zone.hour(t) >= 18 || p.zone.hour(t) < 5;
            c.night_label = match (now - day, evening) {
                (0, true) => "Tonight".into(),
                (0, false) => "Today".into(),
                (1, true) => "Last night".into(),
                (1, false) => "Yesterday".into(),
                _ => { let (_, m, d) = days::date(day); format!("{d} {}", days::MONTHS[m as usize - 1]) }
            };
            let night: Vec<&Word> = self.words.iter().filter(|w| p.zone.reading_day(self.time(w)) == day).collect();
            c.night_count = night.len() as u32;
            c.night_book = self.looked[first.last].book.clone();
            c.night = night.iter().map(|w| w.word.clone()).collect();
        }

        let label = if self.from > january { let (_, m, d) = days::date(self.from); format!("Since {d} {}", days::MONTHS[m as usize - 1]) } else { y.to_string() };
        let mut months = [0; 12];
        for (d, n) in &self.minutes { if *d >= self.from && *d <= today { months[days::date(*d).1 as usize - 1] += n } }
        let begin = p.zone.start(self.from);
        let counted: HashSet<String> = self.looked.iter().filter(|l| l.time >= begin).map(key).collect();
        c.year = Year { label, finished: self.known.finished.len() as u32, minutes: months.iter().sum(), words: counted.len() as u32, learned: self.known.learned, months, month: m as usize - 1 };
        let first = days::number(y, m, 1);
        let next = if m == 12 { days::number(y + 1, 1, 1) } else { days::number(y, m + 1, 1) };
        c.month = Month { name: days::MONTHS[m as usize - 1].into(), days: (first..next).map(|d| self.minutes.get(&d).copied().unwrap_or(0)).collect(), starts: days::weekday(first), finished: 0 };
        c.shelf = self.known.finished.clone();
        c.month.finished = std::fs::read_to_string(p.state("answer")).unwrap_or_default().lines().filter_map(|l| l.strip_prefix("finished-this-month ")?.parse().ok()).next().unwrap_or(0);
        c.notice = notice(p);
        let _ = s;
        c
    }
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
            let lang = if word.chars().any(is_cjk) { "zh" } else { "en" };
            c.execute("insert or ignore into WORDS values(?1,?2,?3,?4)", (format!("{lang}:{word}"), word, stem, lang)).unwrap();
            c.execute("insert into LOOKUPS values(?1,?2,'b',?3,?4,null)", (i.to_string(), format!("{lang}:{word}"), usage, t * 1000)).unwrap();
        }
        let c = Connection::open(&books).unwrap();
        c.execute_batch("create table Entries(p_type,p_location,p_lastAccess,p_titles_0_nominal,p_cdeType,p_mimeType,p_cdeKey,p_credits_0_name_collation,p_percentFinished,p_thumbnail); insert into Entries values('Entry:Item','/x',5,'A Book','EBOK','application/x','k1','Doe, Jane',41.7,''),('Entry:Item','/y',9,'Jobman','PDOC','text/x-shellscript','k2','',0,'');").unwrap();
        Place { home, vocab, books, zone, now: zone.start(days::parse("2027-01-02").unwrap()) + 21 * 3600 }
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
    fn which_words() {
        let p = kindle("words", &[("2026-12-20 20:00", "old", "", "x old"), ("2026-12-28 22:00", "glow", "", "to glow"), ("2027-01-01 21:00", "wander", "", "they wander"), ("2027-01-02 00:30", "wandering", "wander", "it was wandering"), ("2027-01-02 00:40", "maple", "", "the maple"), ("2027-01-02 00:41", "the", "", "the")]);
        let mut s = Settings { since: days::parse("2026-12-28"), ..Default::default() };
        let names = |s: &Settings| { let a = All::read(&p, s); a.choice(&p, s).iter().map(|w| w.word.clone()).collect::<Vec<_>>().join(" ") };
        assert_eq!(names(&s), "maple wander", "one evening goes on after midnight; common words are left out");
        s.words = Words::All;
        assert_eq!(names(&s), "maple wander glow", "nothing from before the start");
        s.hidden = vec!["en:maple".into()];
        assert_eq!(names(&s), "wander glow");
        s.keep = Some("en:glow".into());
        assert_eq!(names(&s), "glow");
        s.keep = Some("en:unknown".into());
        assert_eq!(names(&s), "wander glow");
        std::fs::remove_dir_all(&p.home).unwrap();
    }

    #[test]
    fn a_card_has_everything() {
        let p = kindle("card", &[("2026-12-28 22:00", "glow", "", "to glow"), ("2027-01-01 21:00", "wander", "", "they wander"), ("2027-01-01 23:30", "wandering", "wander", "it was wandering by")]);
        let hex = |s: &str| s.bytes().map(|b| format!("{b:02x}")).collect::<String>();
        std::fs::write(p.state("answer"), format!("saved 5\nword {} {} - 1\nfinished {}\nlearned 3\nfinished-this-month 1\n", hex("en:wander"), hex("đi lang thang"), hex("Đường về phía biển"))).unwrap();
        std::fs::write(p.state("read-2027-01-01"), "k\n".repeat(35)).unwrap();
        std::fs::write(p.state("read-2026-12-31"), "k\n".repeat(50)).unwrap();
        let s = Settings { since: days::parse("2026-12-28"), ..Default::default() };
        let a = All::read(&p, &s);
        let c = a.card(&p, &s, a.choice(&p, &s).first().copied());
        assert_eq!((c.word.as_str(), c.sentence[1].as_str(), c.meaning.as_str(), c.reading.as_str()), ("wander", "wandering", "đi lang thang", ""));
        assert_eq!((c.book.title.as_str(), c.book.author.as_str(), c.book.percent), ("A Book", "Jane Doe", 41));
        assert_eq!((c.night_label.as_str(), c.night_count, c.others[0].0.as_str()), ("Last night", 1, "glow"));
        assert_eq!((c.year.label.as_str(), c.year.minutes, c.year.words, c.year.finished, c.year.learned), ("2027", 35, 1, 1, 3));
        assert_eq!((c.month.name.as_str(), c.month.days.len(), c.month.days[0], c.month.starts, c.month.finished), ("January", 31, 35, 4, 1));
        assert_eq!(c.reading_now.title, "A Book", "Jobman is no book");
        assert!(c.notice.is_none());
        std::fs::write(p.state("last"), (p.now - 3 * 86400).to_string()).unwrap();
        std::fs::write(p.state("failed"), "x\n".repeat(6)).unwrap();
        assert_eq!(notice(&p).unwrap(), "Not synced since Wednesday");
        std::fs::write(p.state("failed"), "x\n".repeat(5)).unwrap();
        assert!(notice(&p).is_none(), "a few misses are nothing to worry about");
        std::fs::remove_dir_all(&p.home).unwrap();
    }

    #[test]
    fn an_empty_or_missing_kindle_is_no_problem() {
        let mut p = kindle("empty", &[]);
        for gone in [false, true] {
            if gone { p.vocab = "/none".into(); p.books = "/none".into() }
            let s = Settings::default();
            let a = All::read(&p, &s);
            assert!(a.choice(&p, &s).is_empty());
            let c = a.card(&p, &s, None);
            assert!(c.can("year") && c.can("moons") && !c.can("quote") && !c.can("stars") && !c.can("chinese"));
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
