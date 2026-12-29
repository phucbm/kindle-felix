//! Text for the pictures: measured, broken into lines and put into an SVG.
use resvg::usvg::fontdb::{Database, ID, Source};
use std::collections::HashMap;
use std::sync::Arc;

/// A piece of text in one font. The families are the file names in fonts/.
#[derive(Clone, Debug)]
pub struct Run {
    pub text: String,
    pub font: &'static str,
    pub underline: bool,
    /// Drawn with a thicker pen: the handwriting has one weight only.
    pub bold: bool,
}
pub fn run(text: &str, font: &'static str) -> Run {
    Run { text: text.into(), font, underline: false, bold: false }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub struct Fonts {
    db: Arc<Database>,
    pub resolver: resvg::usvg::FontdbResolver,
    ids: HashMap<String, ID>,
    all: Vec<ID>,
}

macro_rules! fonts { ($($n:literal),*) => { &[$(include_bytes!(concat!("../fonts/", $n, ".ttf")) as &[u8]),*] } }
static FILES: &[&[u8]] = fonts!(
    "Felix-Hand", "Felix-Phonetics", "Inter-Regular", "Inter-SemiBold", "Inter-Bold", "Literata-Regular", "Literata-SemiBold", "Literata-Bold", "Playfair-SemiBold", "Playfair-Bold"
);
static CHINESE: &[u8] = include_bytes!("../fonts/Felix-Chinese.ttf");

impl Fonts {
    /// `chinese`: None when there is none to write. Otherwise ours, and these files of the Kindle itself
    /// for the rare characters ours doesn't have.
    pub fn new(chinese: Option<&[String]>) -> Fonts {
        let mut db = Database::new();
        for f in FILES.iter().chain(chinese.map(|_| &CHINESE)) {
            db.load_font_source(Source::Binary(Arc::new(*f)));
        }
        for f in chinese.unwrap_or_default() {
            let _ = db.load_font_file(f);
        }
        db.set_serif_family("Literata-Regular");
        db.set_sans_serif_family("Inter-Regular");
        let ids = db.faces().map(|f| (f.families[0].0.clone(), f.id)).collect();
        let all = db.faces().map(|f| f.id).collect();
        let db = Arc::new(db);
        let shared = db.clone();
        Fonts { resolver: resvg::usvg::FontdbResolver::new(move || shared), db, ids, all }
    }

    fn advance(&self, id: ID, c: char) -> Option<f32> {
        self.db.with_face_data(id, |data, index| {
            let face = ttf_parser::Face::parse(data, index).ok()?;
            let glyph = face.glyph_index(c)?;
            Some(face.glyph_hor_advance(glyph)? as f32 / face.units_per_em() as f32)
        })?
    }

    #[cfg(test)]
    pub fn has(&self, c: char) -> bool {
        self.all.iter().any(|id| self.advance(*id, c).is_some())
    }

    pub fn own(&self, font: &str, c: char) -> bool { self.ids.get(font).is_some_and(|id| self.advance(*id, c).is_some()) }

    pub fn width(&self, text: &str, font: &str, size: f32) -> f32 {
        let own = self.ids.get(font).copied();
        text.chars()
            .filter(|c| !matches!(*c as u32, 0x300..=0x36f))
            .map(|c| own.and_then(|id| self.advance(id, c)).or_else(|| self.all.iter().find_map(|id| self.advance(*id, c))).unwrap_or(if is_cjk(c) { 1.0 } else { 0.6 }))
            .sum::<f32>()
            * size
    }
}

/// Each letter in the font that has it: Chinese in ours, everything else in `font`.
pub fn mixed(t: &str, font: &'static str, bold: bool) -> Vec<Run> {
    let mut out: Vec<Run> = vec![];
    for c in t.chars() {
        let cjk = is_cjk(c);
        let own = match out.last() { Some(r) if c == ' ' => r.font, _ if cjk => "Felix-Chinese", _ => font };
        match out.last_mut() { Some(r) if r.font == own => r.text.push(c), _ => out.push(Run { text: c.into(), font: own, underline: false, bold: bold && cjk }) }
    }
    out
}

pub fn escape(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '"' => "&quot;".into(),
            c => c.to_string(),
        })
        .collect()
}

pub fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x2e80..=0x9fff | 0xf900..=0xfaff | 0xff00..=0xffef | 0x20000..=0x3ffff)
}
/// A line may not start with these.
fn closes(c: char) -> bool {
    "，。！？；：、）》」』”’…,.!?;:)".contains(c)
}

#[derive(Clone)]
struct Piece {
    run: usize,
    text: String,
    width: f32,
    space: bool,
    /// Glued to the piece before it: no line break between them.
    glued: bool,
}

pub struct Block {
    pub lines: Vec<Vec<Run>>,
    pub size: f32,
    pub step: f32,
}

impl Fonts {
    fn pieces(&self, runs: &[Run], size: f32) -> Vec<Piece> {
        let mut out: Vec<Piece> = Vec::new();
        let mut open = false; // the last piece is a word that may go on
        for (i, r) in runs.iter().enumerate() {
            let mut same_run = false;
            for c in r.text.chars() {
                let (space, cjk) = (c.is_whitespace(), is_cjk(c));
                if !space && !cjk && open && same_run {
                    out.last_mut().unwrap().text.push(c);
                } else {
                    let after_dash = out.last().is_some_and(|p| p.text.ends_with(['-', '–', '—']) && p.text.chars().count() > 1);
                    let glued = !space && out.last().is_some_and(|p| !p.space) && ((open && !cjk && !after_dash) || closes(c));
                    out.push(Piece { run: i, text: if space { " ".into() } else { c.to_string() }, width: 0.0, space, glued });
                }
                // "little-death" may break after its dash.
                open = !space && !cjk && !(matches!(c, '-' | '–' | '—') && out.last().unwrap().text.chars().count() > 1);
                same_run = true;
            }
        }
        for p in &mut out {
            p.width = self.width(&p.text, runs[p.run].font, size);
        }
        out
    }

    fn lines(&self, pieces: &[Piece], width: f32) -> Vec<Vec<Piece>> {
        let mut words: Vec<Vec<Piece>> = Vec::new();
        for p in pieces {
            if p.glued && !words.is_empty() { words.last_mut().unwrap().push(p.clone()) } else { words.push(vec![p.clone()]) }
        }
        let mut lines: Vec<Vec<Piece>> = vec![vec![]];
        let mut at = 0.0;
        for w in words {
            let wide: f32 = w.iter().map(|p| p.width).sum();
            if at + wide > width && !w[0].space && !lines.last().unwrap().is_empty() {
                lines.push(vec![]);
                at = 0.0;
            }
            if w[0].space && (lines.last().unwrap().is_empty() || lines.last().unwrap().last().unwrap().space) {
                continue;
            }
            at += wide;
            lines.last_mut().unwrap().extend(w);
        }
        for l in &mut lines {
            while l.last().is_some_and(|p| p.space) {
                l.pop();
            }
        }
        lines.retain(|l| !l.is_empty());
        lines
    }

    /// Fits text into a box: the largest size from `from` down to `to` that needs at most `max` lines
    /// and has no word wider than the box; lines of about the same length when `balance`.
    pub fn block(&self, runs: &[Run], width: f32, from: f32, to: f32, max: usize, step: f32, balance: bool) -> Block {
        let mut size = from;
        loop {
            let pieces = self.pieces(runs, size);
            let mut lines = self.lines(&pieces, width);
            let wide = lines.iter().map(|l| l.iter().map(|p| p.width).sum::<f32>()).fold(0.0, f32::max);
            let last = size <= to;
            if (lines.len() <= max && wide <= width) || last {
                if balance && lines.len() > 1 && lines.len() <= max {
                    let (mut low, mut high) = (width * 0.4, width);
                    for _ in 0..10 {
                        let mid = (low + high) / 2.0;
                        let tried = self.lines(&pieces, mid);
                        let fits = tried.len() == lines.len() && tried.iter().all(|l| l.iter().map(|p| p.width).sum::<f32>() <= mid);
                        if fits { high = mid } else { low = mid }
                    }
                    lines = self.lines(&pieces, high);
                }
                let cut = lines.len() > max;
                lines.truncate(max);
                let mut out: Vec<Vec<Run>> = lines
                    .into_iter()
                    .map(|l| {
                        let mut line: Vec<Run> = Vec::new();
                        let mut was = usize::MAX;
                        for p in l {
                            if p.run == was { line.last_mut().unwrap().text.push_str(&p.text) } else { line.push(Run { text: p.text, ..runs[p.run].clone() }) }
                            was = p.run;
                        }
                        line
                    })
                    .collect();
                for (i, line) in out.iter_mut().enumerate() {
                    let total: f32 = line.iter().map(|r| self.width(&r.text, r.font, size)).sum();
                    if total > width || (cut && i + 1 == max) {
                        self.shorten(line, width, size);
                    }
                }
                return Block { lines: out, size, step: size * step };
            }
            size = (size - 2.0).max(to);
        }
    }

    fn shorten(&self, line: &mut Vec<Run>, width: f32, size: f32) {
        while let Some(r) = line.last_mut() {
            r.text.pop();
            if r.text.is_empty() {
                line.pop();
                continue;
            }
            let total: f32 = line.iter().map(|r| self.width(&r.text, r.font, size)).sum();
            if total + self.width("…", line.last().unwrap().font, size) <= width {
                let r = line.last_mut().unwrap();
                r.text = format!("{}…", r.text.trim_end());
                return;
            }
        }
    }

    pub fn line_width(&self, line: &[Run], size: f32) -> f32 {
        line.iter().map(|r| self.width(&r.text, r.font, size)).sum()
    }
}

impl Block {
    pub fn height(&self) -> f32 {
        self.lines.len() as f32 * self.step
    }

    /// `x` is the left edge, the middle or the right edge, by `align`; `top` is the top of the first line.
    pub fn svg(&self, fonts: &Fonts, x: f32, top: f32, align: Align, fill: &str, more: &str) -> String {
        let mut out = String::new();
        for (i, line) in self.lines.iter().enumerate() {
            let y = top + i as f32 * self.step + self.step / 2.0 + self.size * 0.34;
            let wide = fonts.line_width(line, self.size);
            let start = match align { Align::Left => x, Align::Center => x - wide / 2.0, Align::Right => x - wide };
            let anchor = match align { Align::Left => "start", Align::Center => "middle", Align::Right => "end" };
            out += &format!(r#"<text xml:space="preserve" x="{x:.1}" y="{y:.1}" font-size="{:.1}" fill="{fill}" text-anchor="{anchor}" {more}>"#, self.size);
            for r in line {
                let pen = if r.bold { format!(r#" stroke="{fill}" stroke-width="{:.2}" stroke-linejoin="round""#, self.size * 0.04) } else { String::new() };
                out += &format!(r#"<tspan font-family="{}"{pen}>{}</tspan>"#, r.font, escape(&r.text));
            }
            out += "</text>";
            let mut at = start;
            for r in line {
                let w = fonts.width(&r.text, r.font, self.size);
                if r.underline {
                    let thick = (self.size / 22.0).clamp(3.0, 6.0);
                    out += &format!(r#"<rect x="{at:.1}" y="{:.1}" width="{w:.1}" height="{thick:.1}" fill="{fill}"/>"#, y + self.size * 0.2);
                }
                at += w;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn joined(b: &Block) -> Vec<String> {
        b.lines.iter().map(|l| l.iter().map(|r| r.text.as_str()).collect()).collect()
    }

    #[test]
    fn breaks_and_fits() {
        let f = Fonts::new(None);
        let b = f.block(&[run("Rain on a half-open window tells a slow ", "Literata-Regular"), run("constellation", "Literata-Bold"), run(".", "Literata-Regular")], 500.0, 80.0, 30.0, 9, 1.3, false);
        let l = joined(&b);
        assert!(l.iter().any(|x| x.ends_with("constellation.")), "the full stop stays with its word: {l:?}");
        assert_eq!(l.join(" ").replace("half- ", "half-"), "Rain on a half-open window tells a slow constellation.");
        assert!(b.lines.iter().all(|x| f.line_width(x, b.size) <= 500.0));
    }
    #[test]
    fn one_long_word_shrinks_and_too_much_is_cut() {
        let f = Fonts::new(None);
        let b = f.block(&[run("Pneumonoultramicroscopicsilicovolcanoconiosis", "Playfair-Bold")], 700.0, 176.0, 28.0, 1, 1.1, false);
        assert!(b.size < 60.0 && f.line_width(&b.lines[0], b.size) <= 700.0);
        let long = "word ".repeat(400);
        let b = f.block(&[run(&long, "Literata-Regular")], 700.0, 40.0, 30.0, 3, 1.4, true);
        assert_eq!(b.lines.len(), 3);
        assert!(joined(&b)[2].ends_with('…') && f.line_width(&b.lines[2], b.size) <= 700.0);
    }
    #[test]
    fn vietnamese_is_there_and_nothing_breaks_the_svg() {
        let f = Fonts::new(None);
        assert!("ắằẳẵặẾỄộửưđĐỷ“”…".chars().all(|c| f.has(c)));
        assert_eq!(escape("a<b & \"c\"\u{0}"), "a&lt;b &amp; &quot;c&quot;");
    }
    #[test]
    fn chinese_breaks_anywhere_but_not_before_a_full_stop() {
        let f = Fonts::new(None);
        for w in 100..400 {
            let b = f.block(&[run("我觉得这本书很有意思。你觉得呢？", "Literata-Regular")], w as f32, 40.0, 40.0, 20, 1.4, false);
            assert!(joined(&b).iter().all(|l| !l.starts_with(['。', '？'])));
        }
    }
}
