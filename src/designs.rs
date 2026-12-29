//! The sleep screens: 1072 by 1448, black, white and greys. The twelve months and the bookshelf are here;
//! the one that follows the book is in reading.rs, the climb in climb.rs.
use crate::art::*;
use crate::reading::{self, Note};
use crate::text::{Align::{self, *}, Fonts, mixed};
use crate::{climb, days};

/// So many weeks of moons.
pub const WEEKS: usize = 5;

/// The last 12 months and the last weeks: nothing begins again at New Year.
#[derive(Clone, Default, Debug)]
pub struct Rolling {
    /// Year and month of the first and the last of the twelve.
    pub from: (i64, u32),
    pub to: (i64, u32),
    /// Minutes, the oldest month first.
    pub months: [u32; 12],
    pub finished: u32,
    pub minutes: u32,
    pub words: u32,
    pub learned: u32,
    /// Weeks in a row with reading.
    pub streak: u32,
    /// The first day of the weeks, and the minutes of each day until today.
    pub monday: i64,
    pub days: Vec<u32>,
    pub finished_lately: u32,
}
/// A highlight or a note of the owner's.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Mark { pub note: bool, pub text: String, pub page: String, pub id: String }
/// The book being read.
#[derive(Clone, Default, Debug)]
pub struct Now {
    pub title: String,
    pub author: String,
    pub percent: u32,
    pub minutes: u32,
    pub days: u32,
    pub words: u32,
    /// Minutes until the end; None while that isn't known.
    pub left: Option<u32>,
    pub mark: Option<Mark>,
    /// Words looked up in it, newest first: for when there is no mark.
    pub seen: Vec<String>,
}
/// All that a picture can show.
#[derive(Clone, Default, Debug)]
pub struct Card {
    pub note: Note,
    pub rolling: Rolling,
    /// Finished in the last 12 months, newest first, with the minutes read.
    pub shelf: Vec<(String, u32)>,
    pub now: Option<Now>,
    /// "Not synced since Monday"
    pub notice: Option<String>,
}

pub const NAMES: [&str; 4] = ["reading", "book", "year", "bookshelf"];

pub const LIT: &str = "Literata-Regular";
const LIT_SB: &str = "Literata-SemiBold";
pub const PLAY: &str = "Playfair-SemiBold";

/// A number of minutes as a picture says it: "9" and "小时".
pub fn time_read(minutes: u32) -> (u32, &'static str) {
    if minutes < 60 { (minutes, "分钟") } else { ((minutes as f32 / 60.0).round() as u32, "小时") }
}

pub struct Page<'a> { pub f: &'a Fonts, pub out: String }
impl Page<'_> {
    pub fn add(&mut self, s: impl AsRef<str>) { self.out += s.as_ref(); }
    /// One line standing on `base`, made smaller down to `least` until it fits, cut when that isn't enough.
    #[allow(clippy::too_many_arguments)]
    pub fn line(&mut self, text: &str, font: &'static str, bold: bool, (size, least): (f32, f32), (x, base): (f32, f32), width: f32, align: Align, fill: &str) {
        let b = self.f.block(&mixed(text, font, bold), width, size, least, 1, 1.25, false);
        self.out += &b.svg(self.f, x, base - b.step / 2.0 - b.size * 0.34, align, fill, "");
    }
    /// Chinese with numbers in it.
    pub fn say(&mut self, text: &str, size: f32, at: (f32, f32), align: Align, fill: &str) { self.line(text, LIT, false, (size, size * 0.8), at, 920.0, align, fill) }
    fn head(&mut self, text: &str, size: f32, at: (f32, f32)) { self.line(text, LIT, true, (size, size), at, 700.0, Left, "#fff") }
    /// Four numbers in a row, with what they are.
    pub fn numbers(&mut self, all: &[(String, &str)], x: f32, step: f32, base: f32, size: f32, (ink, soft): (&str, &str)) {
        for (i, (n, what)) in all.iter().enumerate() {
            let x = x + i as f32 * step;
            self.line(n, PLAY, false, (size, size * 0.6), (x, base), step - 24.0, Left, ink);
            self.say(what, 33.0, (x, base + 46.0 + (size - 74.0) * 0.3), Left, soft);
        }
    }
}

impl Card {
    /// Whether the design has something to show.
    pub fn can(&self, design: &str) -> bool {
        match design {
            "reading" => self.note.brief.is_some() || self.note.top.is_some() || !self.note.words.is_empty() || !self.note.quotes.is_empty() || !self.note.seen.is_empty(),
            "book" => self.now.is_some(),
            _ => true,
        }
    }
}

pub fn svg(design: &str, c: &Card, f: &Fonts) -> String {
    let mut p = Page { f, out: String::new() };
    let mut paper = "#000";
    match design {
        "reading" => return reading::svg(&c.note, c.notice.as_deref(), f),
        "book" => { paper = "#fff"; if let Some(n) = &c.now { climb::draw(&mut p, n) } }
        "bookshelf" => bookshelf(&mut p, c),
        _ => year(&mut p, &c.rolling),
    }
    if let Some(n) = &c.notice {
        let w = f.width(n, "Inter-SemiBold", 28.0) + 48.0;
        // At the left on the climb: the summit is in the middle.
        let x = if design == "book" { 48.0 } else { (W - w) / 2.0 };
        p.add(format!(r##"<rect x="{x}" y="8" width="{w}" height="50" rx="25" fill="#fff" stroke="#000" stroke-width="3"/>"##));
        p.line(n, "Inter-SemiBold", false, (28.0, 28.0), (x + w / 2.0, 43.0), W, Center, "#000");
    }
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{W}" height="{H}" viewBox="0 0 {W} {H}"><rect width="{W}" height="{H}" fill="{paper}"/>{}</svg>"##, p.out)
}

fn glow(id: &str, x: f32, y: f32, r: f32, from: f32) -> String {
    format!(r##"<radialGradient id="{id}"><stop offset="{from}" stop-color="#777"/><stop offset="1" stop-color="#000"/></radialGradient><circle cx="{x}" cy="{y}" r="{r}" fill="url(#{id})"/>"##)
}

fn year(p: &mut Page, y: &Rolling) {
    // The streak stands in the moon; it is dark while there is none. The stars lie over its glow's black edge.
    if y.streak > 0 { p.add(glow("g", 896.0, 156.0, 176.0, 0.5)) }
    p.add(stars(5, 90, 250.0));
    let (moon, ink) = if y.streak > 0 { ("#f4f4f4", "#000") } else { ("#2a2a2a", "#fff") };
    p.add(format!(r##"<circle cx="896" cy="156" r="100" fill="{moon}"/>"##));
    p.say("连续阅读", 30.0, (896.0, 112.0), Center, ink);
    p.line(&y.streak.to_string(), PLAY, false, (84.0, 50.0), (896.0, 186.0), 150.0, Center, ink);
    p.say("周", 32.0, (896.0, 228.0), Center, ink);
    p.head("最近十二个月", 88.0, (72.0, 146.0));
    p.say(&format!("{}年{}月至{}年{}月", y.from.0, y.from.1, y.to.0, y.to.1), 34.0, (76.0, 208.0), Left, "#ccc");
    let (n, unit) = time_read(y.minutes);
    p.numbers(&[(y.finished.to_string(), "读完的书"), (n.to_string(), if unit == "小时" { "阅读小时" } else { "阅读分钟" }), (y.words.to_string(), "查过的词"), (y.learned.to_string(), "学会的词")], 76.0, 240.0, 346.0, 88.0, ("#fff", "#ccc"));
    let top = y.months.iter().copied().max().unwrap_or(0).max(1) as f32;
    for (i, m) in y.months.iter().enumerate() {
        let (x, now) = (76.0 + i as f32 * 78.0, i == 11);
        let h = if *m > 0 { (*m as f32 / top * 170.0).round().max(8.0) } else { 4.0 };
        p.add(format!(r##"<rect x="{x}" y="{}" width="62" height="{h}" rx="3" fill="{}"/>"##, 632.0 - h, if *m > 0 { "#fff" } else { "#555" }));
        let month = (y.from.1 as usize + i + 11) % 12 + 1;
        p.line(&if now { format!("{month}月") } else { month.to_string() }, if now { LIT_SB } else { LIT }, false, (29.0, 29.0), (x + 31.0, 672.0), 90.0, Center, if now { "#fff" } else { "#bbb" });
    }
    p.add(r##"<rect x="76" y="714" width="920" height="2" fill="#777"/>"##);
    p.head("最近五周", 62.0, (74.0, 796.0));
    let (n, unit) = time_read(y.days.iter().sum());
    p.say(&format!("{}天，{n}{unit}，{}本书", y.days.iter().filter(|d| **d > 0).count(), y.finished_lately), 35.0, (996.0, 792.0), Right, "#ccc");
    let across = |c: usize| 262.0 + c as f32 * 116.3;
    for (i, d) in ["一", "二", "三", "四", "五", "六", "日"].iter().enumerate() { p.say(d, 31.0, (across(i), 864.0), Center, "#bbb") }
    for week in 0..WEEKS {
        let (_, m, d) = days::date(y.monday + 7 * week as i64);
        p.say(&format!("{m}月{d}日"), 30.0, (76.0, 933.0 + week as f32 * 102.0), Left, if week + 1 == WEEKS { "#fff" } else { "#bbb" });
    }
    for (i, minutes) in y.days.iter().enumerate() {
        let (cx, cy) = (across(i % 7), 922.0 + (i / 7) as f32 * 102.0);
        p.add(format!(r##"<circle cx="{cx}" cy="{cy}" r="36" fill="#262626"/>"##));
        // Full at an hour and a half.
        if *minutes > 0 { p.add(lit((*minutes as f32 / 90.0).clamp(0.08, 1.0), cx, cy, 36.0, "#f4f4f4")) }
        if i + 1 == y.days.len() { p.add(format!(r##"<circle cx="{cx}" cy="{cy}" r="43" fill="none" stroke="#fff" stroke-width="3"/>"##)) }
    }
    p.say("月亮越圆，读得越久。满月：九十分钟", 31.0, (W / 2.0, 1414.0), Center, "#aaa");
}

fn plank(p: &mut Page, y: f32) { p.add(format!(r##"<rect x="60" y="{y}" width="952" height="16" rx="3" fill="#f4f4f4"/><rect x="70" y="{}" width="932" height="9" fill="#5a5a5a"/>"##, y + 16.0)) }

fn bookshelf(p: &mut Page, c: &Card) {
    let b = 700.0;
    if c.now.is_some() { p.add(glow("g", 862.0, b - 128.0, 215.0, 0.4)) }
    p.add(stars(9, 80, 330.0));
    p.head("我的书架", 88.0, (72.0, 146.0));
    p.say(&format!("最近十二个月读完{}本书", c.rolling.finished), 34.0, (76.0, 208.0), Left, "#ccc");
    if let Some(n) = &c.now {
        // The book being read shows its face; the moon beside it is as full as it is read.
        p.add(format!(r##"<rect x="346" y="{}" width="12" height="352" fill="#8a8a8a"/><rect x="96" y="{1}" width="250" height="360" rx="5" fill="#f4f4f4"/><rect x="110" y="{1}" width="4" height="360" fill="#bbb"/>"##, b - 352.0, b - 360.0));
        let t = p.f.block(&mixed(&n.title, PLAY, false), 204.0, 42.0, 24.0, 5, 1.14, true);
        let top = b - 205.0 - t.height() / 2.0;
        let s = t.svg(p.f, 230.0, top, Center, "#000", "");
        p.add(s);
        p.add(format!(r##"<rect x="200" y="{}" width="60" height="3" fill="#000"/>"##, b - 82.0));
        p.line(&n.author, LIT, false, (26.0, 22.0), (230.0, b - 38.0), 204.0, Center, "#333");
        p.say("正在读", 36.0, (400.0, 468.0), Left, "#ccc");
        p.line(&format!("{}%", n.percent), PLAY, false, (112.0, 80.0), (396.0, 580.0), 330.0, Left, "#fff");
        let (h, unit) = time_read(n.minutes);
        p.say(&format!("已读{h}{unit}"), 34.0, (400.0, 638.0), Left, "#ccc");
        let (x, y) = (862.0, b - 128.0);
        p.add(format!(r##"<circle cx="{x}" cy="{y}" r="104" fill="#2a2a2a"/>{}<path d="M{} {b}l12 -34h80l12 34z" fill="#8a8a8a"/>"##, lit((n.percent as f32 / 100.0).clamp(0.03, 1.0), x, y, 104.0, "#f4f4f4"), x - 52.0));
    }
    plank(p, b);
    p.line("最近读完", LIT, true, (46.0, 46.0), (74.0, 806.0), 400.0, Left, "#fff");
    if !c.shelf.is_empty() { p.say("书越厚，读得越久", 32.0, (996.0, 802.0), Right, "#aaa") }
    spines(p, &c.shelf);
    plank(p, SHELF);
}

const SHELF: f32 = 1316.0;
/// How thick a book is: by the time it took. Of one read elsewhere that isn't known.
fn thick(minutes: u32) -> f32 { if minutes == 0 { 62.0 } else { 46.0 + (minutes as f32 / 60.0).min(30.0) * 2.1 } }
/// Those that have room, thinner when there are many; the oldest go first.
fn widths(all: &[(String, u32)]) -> Vec<f32> {
    let room = 880.0;
    let mut n = all.len();
    loop {
        let w: Vec<f32> = all[..n].iter().map(|b| thick(b.1)).collect();
        let much = w.iter().sum::<f32>();
        let by = ((room - 5.0 * n as f32) / much).min(1.0);
        if n == 0 || by * w.iter().copied().fold(f32::MAX, f32::min) >= 40.0 { return w.iter().map(|x| x * by).collect() }
        n -= 1;
    }
}
fn spines(p: &mut Page, all: &[(String, u32)]) {
    let paint = [("#f4f4f4", "#000"), ("#4a4a4a", "#fff"), ("#cfcfcf", "#000"), ("#1c1c1c", "#fff"), ("#8c8c8c", "#000"), ("#e6e6e6", "#000"), ("#333", "#fff")];
    let high = [430.0, 376.0, 450.0, 350.0, 410.0, 390.0, 436.0, 364.0];
    let w = widths(all);
    let mut x = 92.0;
    for (i, w) in w.iter().enumerate() {
        let ((bg, fg), h) = (paint[i % 7], high[i % 8]);
        let y = SHELF - h;
        let size = (w * 0.62).min(34.0);
        let t = p.f.block(&mixed(&all[i].0, "Playfair-Bold", false), h - 92.0, size, (size * 0.7).max(22.0).min(size), 1, 1.2, false);
        let name = t.svg(p.f, 0.0, -t.step / 2.0, Left, fg, "");
        // The last one leans on the one before, when there is room.
        let before = if i > 0 { high[(i - 1) % 8].min(h) } else { 0.0 };
        let lean = i > 0 && i + 1 == all.len() && x + before * 0.105 + w + 50.0 < 1000.0;
        let turn = if lean { format!(r#" transform="translate({:.1} 0) rotate(-6 {x} {SHELF})""#, before * 0.105 + 1.0) } else { String::new() };
        p.add(format!(r##"<g{turn}><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="3" fill="{bg}" stroke="#777" stroke-width="2"/><rect x="{x}" y="{}" width="{w}" height="4" fill="{fg}"/><rect x="{x}" y="{}" width="{w}" height="4" fill="{fg}"/><g transform="translate({} {}) rotate(90)">{name}</g></g>"##, y + 24.0, SHELF - 34.0, x + w / 2.0, y + 46.0));
        x += w + 5.0;
    }
    // A plant where there is room for one.
    if x < 760.0 { plant(p, if all.is_empty() { 220.0 } else { 900.0 }) }
    if all.is_empty() { p.say("第一本书在等你", 44.0, (400.0, 1130.0), Left, "#ccc") }
}
fn plant(p: &mut Page, x: f32) {
    let b = SHELF;
    let leaf = |[a, c, d, h, e, g]: [f32; 6], fill: &str| format!(r##"<path d="M{x} {0}C{1} {2} {3} {4} {5} {6}C{7} {8} {9} {10} {x} {0}z" fill="{fill}"/>"##, b - 84.0, x + a, b - 130.0, x + c, b - 170.0, x + d, b - h, x + e, b - 160.0, x + g, b - 120.0);
    p.add(leaf([-50.0, -80.0, -84.0, 176.0, -30.0, -6.0], "#777") + &leaf([50.0, 80.0, 84.0, 182.0, 30.0, 6.0], "#777") + &leaf([-34.0, -26.0, 0.0, 232.0, 26.0, 34.0], "#bbb"));
    p.add(format!(r##"<path d="M{} {}h100l-13 88h-74z" fill="#d8d8d8"/><rect x="{}" y="{}" width="112" height="20" rx="3" fill="#f4f4f4"/>"##, x - 50.0, b - 88.0, x - 56.0, b - 98.0));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_sample_can_be_drawn_with_all_its_letters() {
        let f = Fonts::new(Some(&[]));
        for (name, c) in crate::samples::all() {
            for d in NAMES.iter().filter(|d| c.can(d)) {
                let s = svg(d, &c, &f);
                // Not in the painting, where any letters can come together.
                assert!(s.split("base64,").enumerate().all(|(i, x)| { let x = if i > 0 { x.split_once('"').unwrap().1 } else { x }; !x.contains("NaN") && !x.contains("inf") }), "{name} {d}");
                assert_eq!(s, svg(d, &c, &f), "{name} {d}: the same again");
            }
        }
        for c in "连续阅读周最近十二个月年至完的书小时分钟查过词学会五一三四六日天，本越圆得久。满：九我架正在已厚第等你划线笔记页还需数".chars() { assert!(f.own("Felix-Chinese", c), "{c}") }
    }
    #[test]
    fn the_shelf_holds_what_it_can() {
        let books = |n: usize, m: u32| (0..n).map(|i| (format!("B{i}"), m)).collect::<Vec<_>>();
        for (n, m) in [(0, 0), (1, 5000), (5, 600), (14, 600), (14, 0), (30, 90), (200, 3000)] {
            let w = widths(&books(n, m));
            assert!(w.len() == n.min(w.len()) && w.iter().sum::<f32>() + 5.0 * w.len() as f32 <= 880.5 && w.iter().all(|w| *w >= 40.0), "{n} {m}");
            assert!(n > 14 || w.len() == n, "{n} {m}: {}", w.len());
        }
        assert!(thick(60) < thick(600) && thick(600) < thick(1200) && thick(9000) == thick(1800));
    }
}
