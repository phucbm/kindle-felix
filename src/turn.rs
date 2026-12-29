//! Which picture comes next, and putting it where the Kindle looks.
use crate::data::{All, Place, Word, photos};
use crate::designs::{Card, NAMES, svg};
use crate::settings::{Settings, next};
use crate::text::Fonts;
use crate::{art, draw};
use std::fs;
use std::path::Path;

pub const W: u32 = art::W as u32;
pub const H: u32 = art::H as u32;

/// Every design and photo there is.
pub fn all(p: &Place) -> Vec<String> {
    NAMES.iter().map(|n| n.to_string()).chain(photos(p).into_iter().map(|n| format!("photo:{n}"))).collect()
}

fn lines(p: &Place, name: &str) -> Vec<String> {
    fs::read_to_string(p.state(name)).unwrap_or_default().lines().map(String::from).collect()
}

/// The word for a design: one not shown yet, newest first; then the one shown longest ago.
/// `stay`: the last one again, unless a newer one came.
fn pick<'a>(d: &str, data: &'a All, choice: &[&'a Word], p: &Place, s: &Settings, shown: &[String], stay: bool) -> Card {
    let mut order: Vec<(usize, &Word)> = choice.iter().filter(|w| d != "chinese" || All::is_chinese(w)).map(|w| (shown.iter().rposition(|k| *k == w.key).map_or(0, |i| i + 1), *w)).collect();
    order.sort_by_key(|(at, _)| *at);
    if stay {
        // `choice` has the newest first.
        let place = |w: &Word| choice.iter().position(|c| c.key == w.key);
        if let Some(i) = order.iter().position(|(_, w)| Some(&w.key) == shown.last()) {
            let newer = order[0].0 == 0 && place(order[0].1) < place(order[i].1);
            if !newer { let last = order.remove(i); order.insert(0, last) }
        }
    }
    order.iter().map(|(_, w)| data.card(p, s, Some(w))).find(|c| c.can(d)).unwrap_or_else(|| {
        let mut c = data.card(p, s, None);
        if d == "chinese" { c.word.clear() }
        c
    })
}

/// The cards of all designs, for the small pictures on the page.
pub fn cards(p: &Place, s: &Settings, stay: bool) -> Vec<(&'static str, Card)> {
    let data = All::read(p, s);
    let choice = data.choice(p, s);
    let shown = lines(p, "shown");
    NAMES.iter().map(|d| (*d, pick(d, &data, &choice, p, s, &shown, stay))).collect()
}

pub fn title(name: &str) -> &str {
    match name {
        "book-cover" => "Book cover", "landscape" => "Landscape", "ipad" => "iPad", "year" => "Year", "quote" => "Quote", "remember" => "Remember?",
        "stars" => "Stars", "moons" => "Moons", "bookshelf" => "Bookshelf", "chinese" => "Chinese", n => n.strip_prefix("photo:").unwrap_or(n),
    }
}

/// Draws the picture for the next sleep. `go_on`: take the next in turn; otherwise the same design
/// again with what is new, unless it is no longer chosen.
pub fn draw(p: &Place, go_on: bool, chinese: &[String]) -> Result<String, String> {
    let s = Settings::read(&p.settings());
    let cards = cards(p, &s, !go_on);
    let all = all(p);
    let can = |n: &str| match cards.iter().find(|(d, _)| *d == n) { Some((_, c)) => c.can(n), None => true };
    let last = lines(p, "turn").first().cloned();
    let stay = last.as_ref().filter(|l| !go_on && all.contains(l) && can(l) && (s.selected.is_empty() || s.selected.contains(l)));
    let name = stay.cloned().or_else(|| next(&s.selected, &all, can, last.as_deref())).ok_or("nothing to show")?;
    let folder = p.home.join("pictures");
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let new = p.home.join("picture.png");
    match name.strip_prefix("photo:") {
        Some(photo) => { fs::copy(p.photos().join(format!("{photo}.png")), &new).map_err(|e| e.to_string())?; }
        None => {
            let card = &cards.iter().find(|(d, _)| *d == name).unwrap().1;
            let fonts = Fonts::new(if needs_chinese(card) { chinese } else { &[] });
            draw::save(&draw::pixels(&svg(&name, card, &fonts), &fonts, W, H)?, W, H, &new)?;
            // Remembered by its key's word: the newest at the end, at most 500.
            if !card.key.is_empty() {
                let mut shown = lines(p, "shown");
                shown.retain(|k| *k != card.key);
                shown.push(card.key.clone());
                let from = shown.len().saturating_sub(500);
                let _ = fs::write(p.state("shown"), shown[from..].join("\n") + "\n");
            }
        }
    }
    put(&new, &folder)?;
    fs::write(p.state("turn"), format!("{name}\n")).map_err(|e| e.to_string())?;
    Ok(name)
}

pub fn needs_chinese(c: &Card) -> bool { format!("{c:?}").chars().any(crate::text::is_cjk) }

/// The Kindle picks one of 20 names at random: all of them are this one picture.
fn put(file: &Path, folder: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let e = |e: std::io::Error| e.to_string();
    fs::set_permissions(file, fs::Permissions::from_mode(0o644)).map_err(e)?;
    fs::set_permissions(folder, fs::Permissions::from_mode(0o755)).map_err(e)?;
    let part = folder.join("part");
    for n in 0..20 {
        let _ = fs::remove_file(&part);
        if fs::hard_link(file, &part).is_err() { fs::copy(file, &part).map_err(e)?; }
        fs::rename(&part, folder.join(format!("bg_ss{n:02}.png"))).map_err(e)?;
        // Renaming one name of a file onto another name of the same file does nothing and leaves it.
        let _ = fs::remove_file(&part);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tests::kindle;

    #[test]
    fn draws_in_turn_and_new_words_at_once() {
        let p = kindle("turn", &[("2027-01-02 20:00", "glow", "", "I had to glow it."), ("2027-01-02 20:10", "maple", "", "An old maple came.")]);
        let first = |p: &Place| draw(p, true, &[]).unwrap();
        assert_eq!([first(&p), first(&p), first(&p)], ["book-cover", "landscape", "ipad"]);
        assert_eq!(lines(&p, "shown").join(" "), "glow maple".replace("glow", "en:glow").replace("maple", "en:maple"), "each word in turn");
        assert_eq!(draw(&p, false, &[]).unwrap(), "ipad", "the same design when only the words are new");
        assert_eq!(lines(&p, "shown").last().unwrap(), "en:maple", "and the same word");
        rusqlite::Connection::open(&p.vocab).unwrap().execute_batch("insert into WORDS values('en:new','new','newt','en'); insert into LOOKUPS select 'n','en:new','b','A new newt.',max(timestamp)+1000,null from LOOKUPS").unwrap();
        draw(&p, false, &[]).unwrap();
        assert_eq!(lines(&p, "shown").last().unwrap(), "en:newt", "a word looked up just now comes at once");
        for n in 0..20 { assert_eq!(fs::read(p.home.join(format!("pictures/bg_ss{n:02}.png"))).unwrap(), fs::read(p.home.join("picture.png")).unwrap()) }
        assert_eq!(fs::read_dir(p.home.join("pictures")).unwrap().count(), 20);
        fs::write(p.settings(), "selected=chinese|stars|photo:cat").unwrap();
        fs::write(p.photos().join("cat.png"), "a photo").unwrap();
        assert_eq!(draw(&p, false, &[]).unwrap(), "stars", "no longer chosen; and there is no Chinese word");
        assert_eq!([first(&p), first(&p)], ["photo:cat", "stars"]);
        first(&p);
        assert_eq!(fs::read(p.home.join("pictures/bg_ss19.png")).unwrap(), b"a photo");
        fs::remove_file(p.photos().join("cat.png")).unwrap();
        assert_eq!(first(&p), "stars");
        fs::remove_dir_all(&p.home).unwrap();
    }
}
