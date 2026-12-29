//! The Kindle's own "My Clippings.txt": highlights and notes, only read.
use crate::data::{self, Place};
use crate::days::MONTHS;
use std::collections::HashSet;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Clip {
    pub note: bool,
    /// As the file has it, without line breaks.
    pub text: String,
    pub book: String,
    pub author: String,
    /// "133", also "xii"; empty when the book has no pages.
    pub page: String,
    /// "May 2023"
    pub month: String,
}

/// Newest first. The Kindle writes a changed highlight again: the same one counts once.
pub fn all(p: &Place) -> Vec<Clip> { parse(&String::from_utf8_lossy(&std::fs::read(&p.clippings).unwrap_or_default())) }

pub fn parse(file: &str) -> Vec<Clip> {
    let file = file.replace(['\u{feff}', '\r'], "");
    let mut had = HashSet::new();
    file.split("==========").collect::<Vec<_>>().into_iter().rev().filter_map(|e| {
        let mut l = e.trim_start_matches('\n').splitn(3, '\n');
        let (head, about, text) = (l.next()?.trim(), l.next()?, l.next()?);
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let words: Vec<&str> = about.split([' ', ',', '|']).filter(|w| !w.is_empty()).collect();
        if text.is_empty() || words.contains(&"Bookmark") { return None }
        // "Title (Writer, Anna)": the last brackets.
        let (book, author) = match head.strip_suffix(')').and_then(|h| h.rfind(" (").map(|i| (&h[..i], &h[i + 2..]))) { Some((t, a)) => (t, data::author(a)), None => (head, String::new()) };
        let page = words.windows(2).find(|w| w[0] == "page").map_or("", |w| w[1].split('-').next().unwrap_or("")).to_string();
        let month = words.iter().position(|w| MONTHS.contains(w)).and_then(|i| Some(format!("{} {}", words[i], words[i + 1..].iter().find(|w| w.len() == 4 && w.bytes().all(|b| b.is_ascii_digit()))?))).unwrap_or_default();
        let c = Clip { note: words.contains(&"Note"), text, book: book.into(), author, page, month };
        had.insert((c.note, c.text.clone(), c.book.clone(), about.split("| Added").next().unwrap_or("").to_string())).then_some(c)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_highlights_and_notes() {
        let e = |head: &str, about: &str, text: &str| format!("\u{feff}{head}\r\n- Your {about} | Added on Friday, May 5, 2023 9:00:00 PM\r\n\r\n{text}\r\n==========\r\n");
        let file = e("Tides (Writer, Anna)", "Highlight on page 12-13 | Location 60-61", "The boats  came\r\nhome.") + &e("Tides (Writer, Anna)", "Bookmark on page 13", "") + &e("Tides (Writer, Anna)", "Note on page xii", "Why Note (this)?") + &e("Plain", "Note on Location 4", "Wow.") + &e("Plain", "Note on Location 4", "Wow.") + "half an ent";
        let c = parse(&file);
        assert_eq!(c.iter().map(|c| (c.note, c.text.as_str(), c.page.as_str())).collect::<Vec<_>>(), [(true, "Wow.", ""), (true, "Why Note (this)?", "xii"), (false, "The boats came home.", "12")]);
        assert_eq!((c[2].book.as_str(), c[2].author.as_str(), c[2].month.as_str(), c[0].author.as_str()), ("Tides", "Anna Writer", "May 2023", ""));
        assert!(parse("").is_empty() && parse("==========\n\n==========").is_empty());
    }
}
