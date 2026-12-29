//! What the owner chose. A plain file of "name=value" lines: the page, the scripts and Felix all read it.
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Words { #[default] Night, Week, All }

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Settings {
    /// When it was last changed, in seconds: the later change wins.
    pub changed: i64,
    /// Designs and photos ("photo:<name>") in the order they were chosen; none means all.
    pub selected: Vec<String>,
    pub words: Words,
    pub screens_off: bool,
    pub hidden: Vec<String>,
    pub keep: Option<String>,
    /// Lookups before this day are never shown or counted.
    pub since: Option<i64>,
    /// Lines from a newer version, kept as they are.
    pub other: BTreeMap<String, String>,
}

fn list(v: &str) -> Vec<String> { v.split('|').filter(|s| !s.is_empty()).map(String::from).collect() }

impl Settings {
    pub fn parse(s: &str) -> Settings {
        let mut out = Settings::default();
        for (k, v) in s.lines().filter_map(|l| l.split_once('=')) {
            match k {
                "changed" => out.changed = v.parse().unwrap_or(0),
                "selected" => out.selected = list(v),
                "words" => out.words = match v { "week" => Words::Week, "all" => Words::All, _ => Words::Night },
                "screens" => out.screens_off = v == "off",
                "hidden" => out.hidden = list(v),
                "keep" => out.keep = Some(v.to_string()).filter(|v| !v.is_empty()),
                "since" => out.since = crate::days::parse(v),
                _ => { out.other.insert(k.into(), v.into()); }
            }
        }
        out
    }
    pub fn read(file: &Path) -> Settings { Self::parse(&std::fs::read_to_string(file).unwrap_or_default()) }
    pub fn text(&self) -> String {
        let mut out = format!("changed={}\nselected={}\nwords={}\nscreens={}\nhidden={}\nkeep={}\n", self.changed, self.selected.join("|"), match self.words { Words::Night => "night", Words::Week => "week", Words::All => "all" }, if self.screens_off { "off" } else { "on" }, self.hidden.join("|"), self.keep.as_deref().unwrap_or(""));
        if let Some(d) = self.since { out += &format!("since={}\n", crate::days::text(d)) }
        for (k, v) in &self.other { out += &format!("{k}={v}\n") }
        out
    }
    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        let part = file.with_extension("part");
        std::fs::write(&part, self.text())?;
        std::fs::rename(part, file)
    }
    /// A tap on a picture: chosen, or no longer chosen.
    pub fn tap(&mut self, name: &str) {
        match self.selected.iter().position(|s| s == name) {
            Some(i) => { self.selected.remove(i); }
            None => self.selected.push(name.into()),
        }
    }
}

/// The picture after `last`, of those that have something to show. None chosen: all in turn.
/// Chosen ones that can't show anything are passed over; when none can, all are used.
pub fn next(selected: &[String], all: &[String], can: impl Fn(&str) -> bool, last: Option<&str>) -> Option<String> {
    let usable = |l: &[String]| l.iter().filter(|n| all.contains(n) && can(n)).cloned().collect::<Vec<_>>();
    let mut turn = usable(selected);
    if turn.is_empty() { turn = usable(all) }
    // Where `last` stood, also when it is gone now.
    let order = if selected.iter().any(|s| turn.contains(s)) { selected } else { all };
    let at = last.and_then(|l| order.iter().position(|n| n == l));
    match at {
        Some(at) => order.iter().skip(at + 1).chain(order.iter().take(at + 1)).find(|n| turn.contains(n)).cloned(),
        None => turn.first().cloned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(s: &str) -> Vec<String> { s.split_whitespace().map(String::from).collect() }

    #[test]
    fn none_one_several() {
        let all = v("a b c d");
        let go = |sel: &str, can: fn(&str) -> bool| { let (s, mut last, mut out) = (v(sel), None::<String>, vec![]); for _ in 0..5 { last = next(&s, &all, can, last.as_deref()); out.push(last.clone().unwrap()) } out.join("") };
        assert_eq!(go("", |_| true), "abcda", "none chosen: all of them, one after another");
        assert_eq!(go("c", |_| true), "ccccc", "one: always that one");
        assert_eq!(go("d a", |_| true), "dadad", "several: in the order chosen");
        assert_eq!(go("d b a", |n| n != "b"), "dadad", "one with nothing to show is passed over");
        assert_eq!(go("b", |n| n != "b"), "acdac", "when none can show anything: the others");
        assert_eq!(go("gone", |_| true), "abcda", "a photo that was taken away");
        assert_eq!(next(&v("d a"), &all, |_| true, Some("b")).unwrap(), "d", "the last one is no longer chosen");
        assert_eq!(next(&[], &all, |_| false, None), None);
    }
    #[test]
    fn a_file_and_back() {
        let mut s = Settings::parse("changed=12\nselected=stars|photo:cat\nwords=week\nscreens=off\nhidden=en:tide|zh:的\nkeep=\nsince=2026-12-28\nlater=x=y\n");
        assert_eq!((s.selected.len(), s.words, s.screens_off, s.hidden.len(), s.keep.clone()), (2, Words::Week, true, 2, None));
        assert_eq!(Settings::parse(&s.text()), s);
        assert!(s.text().contains("later=x=y"));
        s.tap("stars"); s.tap("year");
        assert_eq!(s.selected, v("photo:cat year"));
        assert_eq!(Settings::parse(""), Settings::default());
        assert_eq!(Settings::parse("garbage\n=\nchanged=x"), Settings::parse("="));
    }
}
