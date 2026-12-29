//! The text of a MOBI or AZW3 file, only read: the bytes the Kindle counts its places in. Every length
//! in the file is checked, so that a damaged one is "can't be read" and nothing worse.
use std::collections::HashMap;
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::Path;

const MOST_RECORD: u64 = 4 << 20;
const MOST_TEXT: usize = 64 << 20;
const NONE: u32 = u32::MAX;

fn be16(d: &[u8], at: usize) -> Option<u16> { Some(u16::from_be_bytes(d.get(at..at.checked_add(2)?)?.try_into().ok()?)) }
fn be32(d: &[u8], at: usize) -> Option<u32> { Some(u32::from_be_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?)) }

pub struct Mobi {
    file: File,
    /// Where each record begins, and the end of the file.
    starts: Vec<u64>,
    /// The first record of the part that is read: in a combined file the newer one, as on the Kindle.
    base: usize,
    records: usize,
    record: usize,
    /// All of the text in bytes, with its tags.
    pub len: usize,
    /// Where the book itself ends; after it come styles.
    pub end: usize,
    utf8: bool,
    extra: u16,
    packed: bool,
    huff: Option<Huff>,
    cache: HashMap<usize, Vec<u8>>,
    /// All of it, when the records aren't of even length.
    whole: Option<Vec<u8>>,
}

impl Mobi {
    pub fn open(path: &Path) -> Result<Mobi, String> { Self::read(path).unwrap_or_else(|| Err("damaged".into())) }

    /// None: a length or a place in it is wrong.
    fn read(path: &Path) -> Option<Result<Mobi, String>> {
        let file = File::open(path).ok()?;
        let size = file.metadata().ok()?.len();
        let mut head = [0; 78];
        file.read_exact_at(&mut head, 0).ok()?;
        if &head[60..68] != b"BOOKMOBI" { return Some(Err("not a MOBI or AZW3".into())) }
        let n = be16(&head, 76)? as usize;
        let mut table = vec![0; n * 8];
        file.read_exact_at(&mut table, 78).ok()?;
        let mut starts: Vec<u64> = (0..n).map(|i| be32(&table, i * 8).map(u64::from)).collect::<Option<_>>()?;
        starts.push(size);
        if n < 2 || starts.windows(2).any(|w| w[0] > w[1]) { return None }
        let mut m = Mobi { file, starts, base: 0, records: 0, record: 0, len: 0, end: 0, utf8: false, extra: 0, packed: false, huff: None, cache: HashMap::new(), whole: None };
        let mut first = m.raw_record(0)?;
        if let Some(at) = second_part(&first) {
            m.base = at;
            first = m.raw_record(at)?;
        }
        if first.get(16..20)? != b"MOBI" { return None }
        if be16(&first, 12)? != 0 { return Some(Err("protected".into())) }
        let header = be32(&first, 20)? as usize;
        m.utf8 = match be32(&first, 28)? { 65001 => true, 1252 => false, _ => return Some(Err("an unknown code page".into())) };
        m.len = be32(&first, 4)? as usize;
        m.records = be16(&first, 8)? as usize;
        m.record = be16(&first, 10)? as usize;
        if m.len == 0 || m.len > MOST_TEXT || m.record == 0 || m.records == 0 || m.base + m.records >= n { return None }
        // More text than its records can hold.
        if m.len > m.records * m.record { return None }
        if header >= 228 { m.extra = be16(&first, 242).unwrap_or(0) }
        match be16(&first, 0)? {
            1 => {}
            2 => m.packed = true,
            17480 => {
                let (at, count) = (be32(&first, 112)? as usize, be32(&first, 116)? as usize);
                if count < 2 || count > 100 { return None }
                let parts = (0..count).map(|i| m.raw_record(m.base.checked_add(at)?.checked_add(i)?)).collect::<Option<Vec<_>>>()?;
                m.huff = Some(Huff::read(&parts)?);
            }
            _ => return Some(Err("an unknown compression".into())),
        }
        m.end = m.len;
        // Newer files: the book is the first of several pieces.
        if be32(&first, 36)? == 8 && let Some(at) = be32(&first, 192).filter(|a| *a != NONE) && let Some(f) = m.base.checked_add(at as usize).and_then(|a| m.raw_record(a)) && f.starts_with(b"FDST") {
            let end = be32(&f, 4).and_then(|t| be32(&f, t as usize + 4)).map_or(m.len, |e| e as usize);
            if end > 0 && end <= m.len { m.end = end }
        }
        Some(Ok(m))
    }

    fn raw_record(&self, i: usize) -> Option<Vec<u8>> {
        let (a, b) = (*self.starts.get(i)?, *self.starts.get(i + 1)?);
        if b - a > MOST_RECORD { return None }
        let mut out = vec![0; (b - a) as usize];
        self.file.read_exact_at(&mut out, a).ok()?;
        Some(out)
    }

    fn text_record(&self, i: usize) -> Option<Vec<u8>> {
        let mut d = self.raw_record(self.base + 1 + i)?;
        // What a program for making books added at the end, each piece with its own length last.
        for _ in 0..(self.extra >> 1).count_ones() {
            let mut n = 0usize;
            for b in &d[d.len().saturating_sub(4)..] { if b & 0x80 != 0 { n = 0 } n = n << 7 | (b & 0x7f) as usize }
            if n == 0 || n > d.len() { return None }
            d.truncate(d.len() - n);
        }
        if self.extra & 1 != 0 {
            let n = (*d.last()? & 3) as usize + 1;
            d.truncate(d.len().checked_sub(n)?);
        }
        match &self.huff {
            Some(h) => h.unpack(&d, self.record * 2),
            None if self.packed => unpack(&d, self.record * 2),
            None => Some(d),
        }
    }

    /// The bytes from `a` to `b`, tags and all. Only the records they lie in are unpacked.
    pub fn bytes(&mut self, a: usize, b: usize) -> Result<Vec<u8>, String> {
        let (a, b) = (a.min(self.end), b.min(self.end));
        if a >= b { return Ok(vec![]) }
        if self.whole.is_none() {
            let mut out = Vec::with_capacity(b - a);
            let (first, last) = (a / self.record, (b - 1) / self.record);
            let mut even = true;
            for i in first..=last {
                if !self.cache.contains_key(&i) {
                    let d = self.text_record(i).ok_or("damaged")?;
                    self.cache.insert(i, d);
                }
                let d = &self.cache[&i];
                if d.len() != self.record && (i + 1) * self.record < self.len { even = false; break }
                let from = i * self.record;
                out.extend_from_slice(d.get(a.saturating_sub(from)..(b - from).min(d.len())).ok_or("damaged")?);
            }
            if even { return Ok(out) }
            let mut all = Vec::with_capacity(self.len);
            for i in 0..self.records { all.extend(self.text_record(i).ok_or("damaged")?) }
            self.cache.clear();
            self.whole = Some(all);
        }
        let all = self.whole.as_ref().unwrap();
        Ok(all[a.min(all.len())..b.min(all.len())].to_vec())
    }

    /// The text from `a` to `b` without tags, each character with the byte it came from. A new
    /// paragraph is a line break.
    pub fn plain(&mut self, a: usize, b: usize) -> Result<Vec<(u32, char)>, String> {
        let raw = self.bytes(a, b)?;
        Ok(plain(&raw, a, self.utf8))
    }
}

/// In a combined file: the record where the newer part begins.
fn second_part(first: &[u8]) -> Option<usize> {
    let at = 16 + be32(first, 20)? as usize;
    if first.get(at..at.checked_add(4)?)? != b"EXTH" { return None }
    let mut p = at + 12;
    for _ in 0..be32(first, at + 8)?.min(2000) {
        let (kind, len) = (be32(first, p)?, be32(first, p + 4)? as usize);
        if kind == 121 && len == 12 { return be32(first, p + 8).filter(|v| *v != NONE && *v != 0).map(|v| v as usize) }
        p = p.checked_add(len.max(8))?;
    }
    None
}

/// PalmDOC: copies of what came shortly before.
fn unpack(d: &[u8], most: usize) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::with_capacity(4096);
    let mut i = 0;
    while i < d.len() {
        let c = d[i];
        i += 1;
        match c {
            1..=8 => { out.extend_from_slice(d.get(i..i + c as usize)?); i += c as usize }
            0 | 9..=0x7f => out.push(c),
            0x80..=0xbf => {
                let v = (c as usize) << 8 | *d.get(i)? as usize;
                i += 1;
                let (back, n) = ((v & 0x3fff) >> 3, (v & 7) + 3);
                if back == 0 || back > out.len() { return None }
                for _ in 0..n { out.push(out[out.len() - back]) }
            }
            0xc0..=0xff => { out.push(b' '); out.push(c ^ 0x80) }
        }
        if out.len() > most { return None }
    }
    Some(out)
}

/// HUFF/CDIC: numbers for phrases, and phrases made of phrases.
struct Huff { short: Vec<(u32, bool, u64)>, low: [u64; 33], high: [u64; 33], phrases: Vec<(Vec<u8>, bool)> }
impl Huff {
    fn read(parts: &[Vec<u8>]) -> Option<Huff> {
        let h = &parts[0];
        if !h.starts_with(b"HUFF") { return None }
        let (a, b) = (be32(h, 8)? as usize, be32(h, 12)? as usize);
        let mut short = Vec::with_capacity(256);
        for i in 0..256 {
            let v = be32(h, a.checked_add(i * 4)?)?;
            let n = v & 0x1f;
            if n == 0 || n <= 8 && v & 0x80 == 0 { return None }
            short.push((n, v & 0x80 != 0, ((v as u64 >> 8) + 1 << (32 - n)) - 1));
        }
        let (mut low, mut high) = ([0; 33], [0; 33]);
        for n in 1..=32 {
            low[n] = (be32(h, b.checked_add((n - 1) * 8)?)? as u64) << (32 - n);
            high[n] = ((be32(h, b + (n - 1) * 8 + 4)? as u64 + 1) << (32 - n)) - 1;
        }
        let mut phrases = vec![];
        for c in &parts[1..] {
            if !c.starts_with(b"CDIC") { return None }
            let (all, bits) = (be32(c, 8)? as usize, be32(c, 12)?);
            if bits > 16 { return None }
            for i in 0..(1usize << bits).min(all.saturating_sub(phrases.len())) {
                let at = 16 + be16(c, 16 + i * 2)? as usize;
                let n = be16(c, at)?;
                phrases.push((c.get(at + 2..at + 2 + (n & 0x7fff) as usize)?.to_vec(), n & 0x8000 != 0));
            }
        }
        Some(Huff { short, low, high, phrases })
    }
    fn unpack(&self, d: &[u8], most: usize) -> Option<Vec<u8>> {
        let mut out = vec![];
        self.add(d, most, 0, &mut out)?;
        Some(out)
    }
    fn add(&self, d: &[u8], most: usize, deep: u32, out: &mut Vec<u8>) -> Option<()> {
        if deep > 32 { return None }
        let bits = d.len() * 8;
        let mut at = 0;
        loop {
            // The next 32 bits, zeros after the end.
            let mut w = 0u64;
            for i in 0..5 { w = w << 8 | *d.get(at / 8 + i).unwrap_or(&0) as u64 }
            let code = w >> (8 - at % 8) & 0xffff_ffff;
            let (mut n, done, mut high) = self.short[(code >> 24) as usize];
            if !done {
                while n < 33 && code < self.low[n as usize] { n += 1 }
                if n > 32 { return None }
                high = self.high[n as usize];
            }
            at += n as usize;
            if at > bits { return Some(()) }
            let (phrase, plain) = self.phrases.get((high.checked_sub(code)? >> (32 - n)) as usize)?;
            if *plain { out.extend_from_slice(phrase) } else { self.add(phrase, most, deep + 1, out)? }
            if out.len() > most { return None }
        }
    }
}

const BLOCKS: &[&str] = &["p", "div", "br", "h1", "h2", "h3", "h4", "h5", "h6", "li", "tr", "td", "blockquote", "hr", "section", "body", "mbp:pagebreak", "dt", "dd"];
const WINDOWS: [char; 32] = ['€', ' ', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', ' ', 'Ž', ' ', ' ', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', ' ', 'ž', 'Ÿ'];

fn entity(s: &str) -> Option<char> {
    if let Some(n) = s.strip_prefix('#') { return char::from_u32(n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?) }
    Some(match s { "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', "nbsp" => ' ', "mdash" => '—', "ndash" => '–', "hellip" => '…', "lsquo" => '‘', "rsquo" => '’', "ldquo" => '“', "rdquo" => '”', "shy" => '\u{ad}', "eacute" => 'é', "egrave" => 'è', "agrave" => 'à', "aacute" => 'á', "ccedil" => 'ç', "ouml" => 'ö', "uuml" => 'ü', "auml" => 'ä', "ntilde" => 'ñ', "copy" => '©', _ => return None })
}

/// One character and its length in bytes. A broken one is passed over.
fn letter(d: &[u8], utf8: bool) -> (Option<char>, usize) {
    let c = d[0];
    if c < 0x80 { return (Some(c as char), 1) }
    if !utf8 { return (Some(if c < 0xa0 { WINDOWS[c as usize - 0x80] } else { c as char }), 1) }
    let n = match c { 0xc0..=0xdf => 2, 0xe0..=0xef => 3, 0xf0..=0xf7 => 4, _ => return (None, 1) };
    match d.get(..n).and_then(|p| std::str::from_utf8(p).ok()) { Some(s) => (s.chars().next(), n), None => (None, 1) }
}

fn plain(raw: &[u8], start: usize, utf8: bool) -> Vec<(u32, char)> {
    let mut out: Vec<(u32, char)> = Vec::with_capacity(raw.len());
    let find = |from: usize, c: u8| raw[from..].iter().position(|b| *b == c).map(|i| from + i);
    // Cut in the middle of a tag: go on after it.
    let mut i = match (find(0, b'<'), find(0, b'>')) { (Some(a), Some(b)) if b < a => b + 1, (None, Some(b)) => b + 1, _ => 0 };
    let mut hidden: Option<String> = None;
    while i < raw.len() {
        if raw[i] == b'<' {
            if raw[i..].starts_with(b"<!--") { i = raw[i..].windows(3).position(|w| w == b"-->").map_or(raw.len(), |n| i + n + 3); continue }
            let Some(end) = find(i, b'>') else { break };
            let tag = String::from_utf8_lossy(&raw[i + 1..end]).to_lowercase();
            let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_alphanumeric() || *c == ':').collect();
            match &hidden {
                Some(h) => if tag.starts_with('/') && name == *h { hidden = None },
                None if ["head", "style", "script"].contains(&name.as_str()) && !tag.starts_with('/') && !tag.ends_with('/') => hidden = Some(name.clone()),
                None => if BLOCKS.contains(&name.as_str()) && out.last().is_some_and(|l| l.1 != '\n') { out.push(((start + i) as u32, '\n')) },
            }
            i = end + 1;
            continue;
        }
        let (mut c, mut n) = letter(&raw[i..], utf8);
        if c == Some('&') && let Some(e) = raw[i..raw.len().min(i + 12)].iter().position(|b| *b == b';') && let Some(x) = std::str::from_utf8(&raw[i + 1..i + e]).ok().and_then(entity) { (c, n) = (Some(x), e + 1) }
        if hidden.is_none() && let Some(c) = c && !matches!(c, '\u{ad}' | '\u{200b}'..='\u{200d}' | '\u{feff}') {
            let c = if c.is_whitespace() || c.is_control() { ' ' } else { c };
            if c != ' ' || out.last().is_some_and(|l| l.1 != ' ' && l.1 != '\n') { out.push(((start + i) as u32, c)) }
        }
        i += n;
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[derive(Clone, Copy, PartialEq)]
    pub enum Pack { None, Palm, Huff }
    pub struct Made<'a> { pub text: &'a str, pub pack: Pack, pub version: u32, pub windows: bool, pub locked: bool, pub extra: u16, pub styles: &'a str, pub old: Option<&'a str> }
    impl Default for Made<'_> { fn default() -> Self { Made { text: "", pack: Pack::Palm, version: 6, windows: false, locked: false, extra: 3, styles: "", old: None } } }

    const RECORD: usize = 4096;
    fn palm(d: &[u8]) -> Vec<u8> {
        let (mut out, mut i) = (vec![], 0);
        while i < d.len() {
            // The longest copy of 3 to 10 bytes within reach.
            let best = (1..=i.min(2047)).filter_map(|b| { let n = (0..10.min(d.len() - i)).take_while(|k| d[i + k] == d[i - b + k]).count(); (n >= 3).then_some((n, b)) }).max();
            if let Some((n, back)) = best { let v = 0x8000 | back << 3 | (n - 3); out.extend([(v >> 8) as u8, v as u8]); i += n }
            else if d[i] == b' ' && d.get(i + 1).is_some_and(|c| (0x40..0x80).contains(c)) { out.push(d[i + 1] ^ 0x80); i += 2 }
            else if d[i] == 0 || (9..0x80).contains(&d[i]) { out.push(d[i]); i += 1 }
            else { let n = d[i..].iter().take(8).take_while(|c| **c >= 0x80 || (1..9).contains(*c)).count(); out.push(n as u8); out.extend(&d[i..i + n]); i += n }
        }
        out
    }
    /// Phrase 255 is "the ", itself packed; the bytes 0 and 1 have codes of 9 bits.
    fn huff_parts() -> Vec<Vec<u8>> {
        let mut h = b"HUFF\0\0\0\x18".to_vec();
        h.extend(24u32.to_be_bytes()); h.extend((24u32 + 1024).to_be_bytes()); h.extend([0; 8]);
        for i in 0..256u32 { h.extend(if i == 0 { 9u32 } else { 256 << 8 | 0x80 | 8 }.to_be_bytes()) }
        for n in 1..=32u32 { h.extend(if n == 9 { [0u32, 257] } else { [u32::MAX >> (32 - n), 0] }.map(u32::to_be_bytes).concat()) }
        let mut c = b"CDIC\0\0\0\x10".to_vec();
        c.extend(258u32.to_be_bytes()); c.extend(9u32.to_be_bytes());
        // high - code: 256 - byte for 8 bits, 257 - code for 9.
        let phrase = |i: usize| -> (Vec<u8>, bool) { match i { 1 => (huff_bytes(b"the "), false), 256 => (vec![1], true), 257 => (vec![0], true), i => (vec![(256 - i) as u8], true) } };
        let (mut at, mut body) = (258 * 2, vec![]);
        for i in 0..258 { let p = if i == 0 { (vec![], true) } else { phrase(i) }; c.extend((at as u16).to_be_bytes()); body.extend((p.0.len() as u16 | if p.1 { 0x8000 } else { 0 }).to_be_bytes()); at += 2 + p.0.len(); body.extend(p.0) }
        c.extend(body);
        vec![h, c]
    }
    fn huff_bytes(d: &[u8]) -> Vec<u8> {
        let (mut bits, mut i) = (String::new(), 0);
        while i < d.len() { if d[i..].starts_with(b"the ") && d.len() > 4 { bits += "11111111"; i += 4 } else { if d[i] < 2 { bits += &format!("{:09b}", d[i]) } else { bits += &format!("{:08b}", d[i]) } i += 1 } }
        while bits.len() % 8 != 0 { bits.push('1') }
        bits.as_bytes().chunks(8).map(|b| u8::from_str_radix(std::str::from_utf8(b).unwrap(), 2).unwrap()).collect()
    }
    fn part(m: &Made, first: usize) -> Vec<Vec<u8>> {
        let book: Vec<u8> = if m.windows { m.text.chars().map(|c| WINDOWS.iter().position(|w| *w == c && c != ' ').map_or(c as u8, |i| i as u8 + 0x80)).collect() } else { m.text.as_bytes().to_vec() };
        let mut all = book.clone();
        all.extend(m.styles.as_bytes());
        let mut records: Vec<Vec<u8>> = all.chunks(RECORD).map(|c| {
            let mut d = match m.pack { Pack::None => c.to_vec(), Pack::Palm => palm(c), Pack::Huff => huff_bytes(c) };
            if m.extra & 1 != 0 { d.push(0) }
            if m.extra & 2 != 0 { d.extend([7, 7, 0x83]) }
            d
        }).collect();
        let n = records.len();
        let (huff, flows) = (n + 1, n + 1 + if m.pack == Pack::Huff { 2 } else { 0 });
        if m.pack == Pack::Huff { records.extend(huff_parts()) }
        if m.version == 8 { let mut f = b"FDST".to_vec(); for v in [12, 2, 0, book.len(), book.len(), all.len()] { f.extend((v as u32).to_be_bytes()) } records.push(f) }
        let mut h = vec![0u8; 16 + 232];
        let mut set = |at: usize, d: &[u8]| h[at..at + d.len()].copy_from_slice(d);
        set(0, &(match m.pack { Pack::None => 1u16, Pack::Palm => 2, Pack::Huff => 17480 }).to_be_bytes());
        set(4, &(all.len() as u32).to_be_bytes()); set(8, &(n as u16).to_be_bytes()); set(10, &(RECORD as u16).to_be_bytes()); set(12, &(m.locked as u16 * 2).to_be_bytes());
        set(16, b"MOBI"); set(20, &232u32.to_be_bytes()); set(28, &(if m.windows { 1252u32 } else { 65001 }).to_be_bytes()); set(36, &m.version.to_be_bytes());
        set(112, &(huff as u32).to_be_bytes()); set(116, &2u32.to_be_bytes()); set(192, &(flows as u32).to_be_bytes()); set(242, &m.extra.to_be_bytes());
        if first > 0 { h.extend(b"EXTH"); for v in [36u32, 2, 100, 12, 0, 121, 12, first as u32] { h.extend(v.to_be_bytes()) } }
        records.insert(0, h);
        records
    }
    pub fn make(m: &Made) -> Vec<u8> {
        let mut records = vec![];
        if let Some(old) = m.old { let o = Made { text: old, ..Default::default() }; let n = part(&o, 1).len(); records = part(&o, n) }
        records.extend(part(m, 0));
        let mut out = vec![0u8; 60];
        out.extend(b"BOOKMOBI"); out.extend([0; 8]); out.extend((records.len() as u16).to_be_bytes());
        let mut at = 78 + records.len() * 8;
        for r in &records { out.extend((at as u32).to_be_bytes()); out.extend([0; 4]); at += r.len() }
        for r in records { out.extend(r) }
        out
    }
    pub fn file(name: &str, d: &[u8]) -> std::path::PathBuf {
        let f = std::env::temp_dir().join(format!("felix-mobi-{name}-{}", std::process::id()));
        std::fs::write(&f, d).unwrap();
        f
    }
    fn all(m: &mut Mobi) -> String { m.plain(0, m.len).unwrap().iter().map(|c| c.1).collect() }
    fn long() -> String { (0..400).map(|i| format!("<p class=\"x\">Line {i} of the made book, where the tall windmill sang “đường về” to the sea.</p>")).collect() }

    #[test]
    fn every_kind_reads_the_same() {
        let text = format!("<html><head><title>Hidden</title></head><body>{}\u{1}</body></html>", long());
        for (name, pack, version, styles, old, extra) in [("plain", Pack::None, 6, "", None, 0), ("palm", Pack::Palm, 6, "", None, 3), ("huff", Pack::Huff, 6, "", None, 1), ("new", Pack::Palm, 8, ".a{color:red}", None, 3), ("both", Pack::Huff, 8, ".b{}", Some("<p>The old part.</p>"), 2)] {
            let f = file(name, &make(&Made { text: &text, pack, version, styles, old, extra, ..Default::default() }));
            let mut m = Mobi::open(&f).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!((m.len, m.end), (text.len() + styles.len(), text.len()), "{name}");
            assert_eq!(m.bytes(0, usize::MAX).unwrap(), text.as_bytes(), "{name}");
            let words = all(&mut m);
            assert!(words.starts_with("Line 0 of the made book, where the tall windmill sang “đường về” to the sea.\nLine 1 of") && !words.contains("Hidden") && !words.contains("color"), "{name}: {}", &words[..90]);
            // Only a piece, from the middle of a tag or a letter: the bytes are the same ones.
            let at = text.find("Line 300").unwrap();
            for cut in 0..60 {
                let mut m = Mobi::open(&f).unwrap();
                let p = m.plain(at - cut, at + 400).unwrap();
                let i = p.windows(8).position(|w| w.iter().map(|c| c.1).collect::<String>() == "Line 300").unwrap();
                assert_eq!(p[i].0 as usize, at);
                assert!(m.cache.len() <= 2);
            }
            std::fs::remove_file(f).unwrap();
        }
    }
    #[test]
    fn the_older_code_page_and_signs() {
        let f = file("windows", &make(&Made { text: "<p>“Café” – it&#8217;s &amp; caf&eacute;&nbsp;x &unknown; a&shy;b</p><style>p{}</style><!-- <p>no</p> --><P>End", windows: true, version: 4, extra: 0, ..Default::default() }));
        assert_eq!(all(&mut Mobi::open(&f).unwrap()), "“Café” – it’s & café x &unknown; ab\nEnd");
        std::fs::remove_file(f).unwrap();
    }
    #[test]
    fn protected_damaged_and_other_files_are_refused() {
        let text = long();
        let why = |name: &str, d: &[u8]| { let f = file(name, d); let r = Mobi::open(&f).err(); std::fs::remove_file(f).unwrap(); r };
        assert_eq!(why("locked", &make(&Made { text: &text, locked: true, ..Default::default() })).unwrap(), "protected");
        assert_eq!(why("pdf", &[b'%'; 200]).unwrap(), "not a MOBI or AZW3");
        assert!(why("empty", b"").is_some() && Mobi::open(Path::new("/none")).is_err());
        // Cut short, and with bytes changed everywhere: an error or some text, never a crash.
        for pack in [Pack::Palm, Pack::Huff] {
            let good = make(&Made { text: &text, pack, version: 8, old: Some("<p>old</p>"), ..Default::default() });
            let mut seed = 7u32;
            for n in 0..400 {
                let mut d = good.clone();
                if n % 4 == 0 { d.truncate(good.len() * n / 400) }
                for _ in 0..1 + n % 20 { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); if !d.is_empty() { let near = if seed & 1 == 0 { d.len() } else { d.len().min(2000) }; let i = (seed >> 8) as usize % near; d[i] = (seed >> 3) as u8 } }
                let f = file("damaged", &d);
                if let Ok(mut m) = Mobi::open(&f) { let _ = m.plain(0, m.len); }
                std::fs::remove_file(f).unwrap();
            }
        }
    }
}
