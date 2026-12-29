//! The book being read as a climb, in ink: the man walks up the ridge as the book is read, and stands on the
//! summit at its end. The painting was made with an image model for this program.
use crate::art::{H, W};
use crate::designs::{LIT, Now, PLAY, Page, time_read};
use crate::text::{Align::*, Block, Fonts, mixed};
use std::sync::LazyLock;

static RIDGE: LazyLock<String> = LazyLock::new(|| base64(include_bytes!("../art/ridge.png")));
static MAN: LazyLock<String> = LazyLock::new(|| base64(include_bytes!("../art/man.png")));

fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    b.chunks(3).flat_map(|c| {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        (0..4).map(move |i| if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' })
    }).collect()
}

/// The painting is 896 wide; its top lies here.
const SCALE: f32 = W / 896.0;
const TOP: f32 = 30.0;
/// Where the ridge can be walked, in the painting. The summit comes after it.
const WAY: [(f32, f32); 10] = [(205.0, 768.0), (262.0, 750.0), (300.0, 728.0), (345.0, 699.0), (385.0, 664.0), (430.0, 612.0), (500.0, 560.0), (560.0, 503.0), (600.0, 480.0), (640.0, 412.0)];
const SUMMIT: (f32, f32) = (622.0, 97.0);

fn stands(percent: u32) -> (f32, f32) {
    if percent >= 100 { return SUMMIT }
    let long: Vec<f32> = WAY.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).collect();
    let mut d = percent as f32 / 100.0 * long.iter().sum::<f32>();
    for (w, l) in WAY.windows(2).zip(&long) {
        if d <= *l { return (w[0].0 + (w[1].0 - w[0].0) * d / l, w[0].1 + (w[1].1 - w[0].1) * d / l) }
        d -= l;
    }
    WAY[WAY.len() - 1]
}

const EDGE: f32 = 60.0;
const ACROSS: f32 = W - 2.0 * EDGE;
/// A highlight or note in the room there is for it: three lines.
fn written(t: &str, f: &Fonts) -> Block { f.block(&mixed(t, LIT, false), ACROSS, 37.0, 30.0, 3, 1.3, false) }
/// Whether all of it can be shown.
pub fn fits(t: &str) -> bool {
    static F: LazyLock<Fonts> = LazyLock::new(|| Fonts::new(None));
    t.chars().count() < 300 && !written(t, &F).lines.last().is_some_and(|l| l.last().is_some_and(|r| r.text.ends_with('…'))) || t.ends_with('…') && t.chars().count() < 120
}

pub fn draw(p: &mut Page, n: &Now) {
    let (x, y) = stands(n.percent);
    // Smaller with the distance. In his picture, 74 by 142, he stands at 32, 131.
    let s = 1.0 - 0.28 * n.percent as f32 / 100.0;
    p.add(format!(r##"<image x="0" y="{TOP}" width="{W}" height="{:.1}" xlink:href="data:image/png;base64,{}"/>"##, 1200.0 * SCALE, *RIDGE));
    // A little mist behind him: he is seen on dark rock too.
    p.add(format!(r##"<radialGradient id="air"><stop offset="0.35" stop-color="#fff" stop-opacity="0.86"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient><ellipse cx="{:.1}" cy="{:.1}" rx="{:.1}" ry="{:.1}" fill="url(#air)"/>"##, (x + 6.0 * s) * SCALE, (y - 66.0 * s) * SCALE + TOP, 74.0 * s * SCALE, 92.0 * s * SCALE));
    p.add(format!(r##"<image x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" xlink:href="data:image/png;base64,{}"/>"##, (x - 32.0 * s) * SCALE, (y - 131.0 * s) * SCALE + TOP, 74.0 * s * SCALE, 142.0 * s * SCALE, *MAN));
    p.add(format!(r##"<linearGradient id="mist" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#fff"/></linearGradient><rect x="0" y="975" width="{W}" height="102" fill="url(#mist)"/><rect x="0" y="1076" width="{W}" height="{}" fill="#fff"/>"##, H - 1076.0));
    p.say("正在读", 34.0, (EDGE, 92.0), Left, "#444");
    let t = p.f.block(&mixed(&n.title, PLAY, false), 430.0, 68.0, 40.0, 4, 1.09, false);
    let title = t.svg(p.f, EDGE - 2.0, 104.0, Left, "#000", "");
    p.add(title);
    p.line(&n.author, LIT, false, (31.0, 26.0), (EDGE, 104.0 + t.height() + 40.0), 400.0, Left, "#444");
    let (h, unit) = time_read(n.minutes);
    let hours = unit == "小时";
    let last = match n.left { Some(m) => { let (n, unit) = time_read(m); (n.to_string(), if unit == "小时" { "还需小时" } else { "还需分钟" }) } None => (n.words.to_string(), "查过的词") };
    p.numbers(&[(format!("{}%", n.percent), "已读"), (n.days.to_string(), "阅读天数"), (h.to_string(), if hours { "阅读小时" } else { "阅读分钟" }), last], EDGE, 248.0, 1138.0, 74.0, ("#000", "#444"));
    p.add(format!(r##"<rect x="{EDGE}" y="1212" width="{ACROSS}" height="2" fill="#999"/>"##));
    let (kind, text) = match &n.mark {
        Some(m) => (if m.note { "我的笔记" } else { "我的划线" }, m.text.clone()),
        None => {
            // As many whole words as have room.
            let mut l = n.seen.clone();
            while l.len() > 1 && !fits(&l.join("，")) { l.pop(); }
            ("查过的词", l.join("，"))
        }
    };
    if text.is_empty() { return }
    p.line(kind, LIT, true, (37.0, 37.0), (EDGE - 1.0, 1266.0), 500.0, Left, "#000");
    if let Some(m) = n.mark.as_ref().filter(|m| !m.page.is_empty()) { p.say(&format!("第{}页", m.page), 30.0, (W - EDGE, 1264.0), Right, "#555") }
    let b = written(&text, p.f);
    let text = b.svg(p.f, EDGE, 1284.0, Left, "#000", "");
    p.add(text);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn he_only_goes_up() {
        let all: Vec<(f32, f32)> = (0..=100).map(stands).collect();
        assert!(all.windows(2).all(|w| w[1].1 < w[0].1), "every percent is higher");
        assert_eq!((all[0], all[100]), (WAY[0], SUMMIT));
        assert_eq!(stands(140), SUMMIT);
    }
    #[test]
    fn long_ones_are_left_out_whole() {
        assert!(fits("Wow.") && fits(&"wide ".repeat(30)) && fits(&"山".repeat(80)) && fits("And then…"));
        assert!(!fits(&"wide ".repeat(59)) && !fits(&"山".repeat(120)) && !fits(&"wide ".repeat(400)));
    }
    #[test]
    fn base64_is_right() {
        assert_eq!(["", "f", "fo", "foo", "foob"].map(|s| base64(s.as_bytes())), ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]);
    }
}
