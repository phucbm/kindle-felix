//! What the owner chose. A plain file of "name=value" lines: the page, the scripts and Felix all read it.
use crate::art::Random;
use crate::designs::NAMES;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Settings {
    /// When it was last changed, in seconds: the later change wins.
    pub changed: i64,
    /// Designs, and photos ("photo:<name>") chosen in chat; none means all designs.
    pub selected: Vec<String>,
    /// How often each comes in a round, when it isn't as usual.
    pub mix: BTreeMap<String, u32>,
    pub screens_off: bool,
    pub hidden: Vec<String>,
    /// Lookups before this day are never shown or counted.
    pub since: Option<i64>,
    /// Lines from a newer version, kept as they are.
    pub other: BTreeMap<String, String>,
}

pub const MOST: u32 = 9;
/// The usual round of ten.
pub fn usual(name: &str) -> u32 { match name { "reading" => 5, "book" | "year" => 2, _ => 1 } }

fn list(v: &str) -> Vec<String> { v.split('|').filter(|s| !s.is_empty()).map(String::from).collect() }

impl Settings {
    pub fn parse(s: &str) -> Settings {
        let mut out = Settings::default();
        for (k, v) in s.lines().filter_map(|l| l.split_once('=')) {
            match k {
                "changed" => out.changed = v.parse().unwrap_or(0),
                "selected" => out.selected = list(v),
                "mix" => out.mix = list(v).iter().filter_map(|x| x.rsplit_once(':')).filter_map(|(n, t)| Some((n.to_string(), t.parse::<u32>().ok()?.clamp(1, MOST)))).collect(),
                "screens" => out.screens_off = v == "off",
                "hidden" => out.hidden = list(v),
                // Of the pictures of single words, which are gone.
                "words" | "keep" => {}
                "since" => out.since = crate::days::parse(v),
                _ => { out.other.insert(k.into(), v.into()); }
            }
        }
        out
    }
    pub fn read(file: &Path) -> Settings { Self::parse(&std::fs::read_to_string(file).unwrap_or_default()) }
    pub fn text(&self) -> String {
        let mut out = format!("changed={}\nselected={}\nscreens={}\nhidden={}\n", self.changed, self.selected.join("|"), if self.screens_off { "off" } else { "on" }, self.hidden.join("|"));
        if !self.mix.is_empty() { out += &format!("mix={}\n", self.mix.iter().map(|(n, t)| format!("{n}:{t}")).collect::<Vec<_>>().join("|")) }
        if let Some(d) = self.since { out += &format!("since={}\n", crate::days::text(d)) }
        for (k, v) in &self.other { out += &format!("{k}={v}\n") }
        out
    }
    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        let part = file.with_extension("part");
        std::fs::write(&part, self.text())?;
        std::fs::rename(part, file)
    }
    pub fn times(&self, name: &str) -> u32 { self.mix.get(name).copied().unwrap_or(usual(name)) }
    /// Those chosen, of what there is. None: every design.
    pub fn chosen(&self, there: impl Fn(&str) -> bool) -> Vec<String> {
        let l: Vec<String> = self.selected.iter().filter(|n| there(n)).cloned().collect();
        if l.is_empty() { NAMES.map(String::from).to_vec() } else { l }
    }
    /// A tap on a picture: chosen, or no longer chosen. The last one stays: to have none, the screens are switched off.
    pub fn tap(&mut self, name: &str, there: impl Fn(&str) -> bool) -> bool {
        let mut l = self.chosen(there);
        match l.iter().position(|s| s == name) {
            Some(_) if l.len() == 1 => return false,
            Some(i) => { l.remove(i); }
            None => l.push(name.into()),
        }
        self.selected = l;
        true
    }
    /// One more or one less in a round.
    pub fn step(&mut self, name: &str, more: bool) -> bool {
        let was = self.times(name);
        let now = if more { was + 1 } else { was - 1 };
        if !(1..=MOST).contains(&now) { return false }
        self.mix.insert(name.into(), now);
        true
    }
}

/// A round, shuffled: each as often as it should come. Only the most frequent one may come twice in a row,
/// as long as that can be; `last` is what was shown before.
pub fn round(mix: &[(String, u32)], last: Option<&str>, random: &mut Random) -> Vec<String> {
    let all: Vec<&String> = mix.iter().flat_map(|(n, t)| std::iter::repeat_n(n, *t as usize)).collect();
    let top = mix.iter().map(|m| m.1).max().unwrap_or(0);
    let often: Vec<&String> = mix.iter().filter(|m| m.1 == top).map(|m| &m.0).collect();
    let mut best = (usize::MAX, vec![]);
    for _ in 0..400 {
        let mut l = all.clone();
        for i in (1..l.len()).rev() { l.swap(i, (random.next() * (i + 1) as f32) as usize % (i + 1)) }
        let twice = |a: &str, b: &String| a == b && (often.len() > 1 || a != often[0]);
        let bad = l.windows(2).filter(|w| twice(w[0], w[1])).count() + (l.first().zip(last).is_some_and(|(f, last)| twice(last, f))) as usize;
        if bad < best.0 { best = (bad, l) }
        if bad == 0 { break }
    }
    best.1.into_iter().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    fn v(s: &str) -> Vec<String> { s.split_whitespace().map(String::from).collect() }

    #[test]
    fn a_round_has_each_as_often_as_it_should() {
        let mix = |l: &[(&str, u32)]| l.iter().map(|(n, t)| (n.to_string(), *t)).collect::<Vec<_>>();
        let mut r = Random::new(7);
        let m = mix(&[("reading", 5), ("book", 2), ("year", 2), ("bookshelf", 1)]);
        let (mut last, mut seen, mut reading_twice) = (None::<String>, HashSet::new(), false);
        for _ in 0..300 {
            let l = round(&m, last.as_deref(), &mut r);
            for (n, t) in &m { assert_eq!(l.iter().filter(|x| *x == n).count(), *t as usize) }
            for w in last.iter().chain(&l).collect::<Vec<_>>().windows(2) { if w[0] == w[1] { assert_eq!(w[0], "reading"); reading_twice = true } }
            last = l.last().cloned();
            seen.insert(l);
        }
        assert!(seen.len() > 100 && reading_twice, "another order each time: {}", seen.len());
        let l = round(&mix(&[("a", 1), ("b", 1)]), Some("a"), &mut r);
        assert_eq!(l, v("b a"), "not again what was there last");
        assert_eq!(round(&mix(&[("a", 1), ("b", 9)]), None, &mut r).len(), 10);
        assert_eq!(round(&mix(&[("a", 2)]), Some("a"), &mut r), v("a a"), "one alone");
        assert!(round(&[], None, &mut r).is_empty());
    }
    #[test]
    fn chosen_and_how_often() {
        let there = |n: &str| NAMES.contains(&n);
        let mut s = Settings::parse("selected=moons|photo:cat\nmix=reading:3|year:99|book:x|:|bookshelf:0\n");
        assert_eq!(s.chosen(there), NAMES, "none of those is there: all");
        assert_eq!(NAMES.map(|n| s.times(n)), [3, 2, 9, 1]);
        for n in ["book", "year", "bookshelf"] { assert!(s.tap(n, there)) }
        assert!(!s.tap("reading", there) && s.selected == v("reading"), "the last one stays");
        assert!(s.tap("year", there) && s.selected == v("reading year"));
        assert!(!s.step("year", true) && !s.step("bookshelf", false) && s.step("reading", false) && s.step("book", true));
        assert_eq!(NAMES.map(|n| Settings::parse(&s.text()).times(n)), [2, 3, 9, 1]);
    }
    #[test]
    fn a_file_and_back() {
        let mut s = Settings::parse("changed=12\nselected=stars|photo:cat\nwords=week\nscreens=off\nhidden=en:tide|zh:的\nkeep=\nsince=2026-12-28\nlater=x=y\n");
        assert_eq!((s.selected.len(), s.screens_off, s.hidden.len()), (2, true, 2));
        assert!(!s.text().contains("words="));
        assert_eq!(Settings::parse(&s.text()), s);
        assert!(s.text().contains("later=x=y"));
        s.tap("stars", |_| true); s.tap("year", |_| true);
        assert_eq!(s.selected, v("photo:cat year"));
        assert_eq!(Settings::parse(""), Settings::default());
        assert_eq!(Settings::parse("garbage\n=\nchanged=x"), Settings::parse("="));
    }
}
