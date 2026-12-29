//! Which picture comes next, and putting it where the Kindle looks.
use crate::data::{All, Place, photos};
use crate::designs::{Card, NAMES, svg};
use crate::settings::{Settings, next};
use crate::text::Fonts;
use crate::{art, draw, reading};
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

/// All that the designs show. `stay`: the same highlights as last time.
pub fn card(p: &Place, s: &Settings, stay: bool) -> Card {
    let data = All::read(p, s);
    let note = reading::gather(p, s, &data, stay, &Fonts::new(None));
    data.card(p, note)
}

/// The screen that follows the book is chosen by itself, once: with the version that brought it.
pub fn choose_once(p: &Place) {
    let done = p.state("reading-chosen");
    if done.exists() { return }
    let mut s = Settings::read(&p.settings());
    s.selected = vec!["reading".into()];
    s.changed = p.now.max(s.changed + 1);
    if s.save(&p.settings()).is_ok() { let _ = fs::write(done, ""); }
}

pub fn title(name: &str) -> &str {
    match name {
        "reading" => "Reading", "year" => "Year", "moons" => "Moons", "bookshelf" => "Bookshelf", n => n.strip_prefix("photo:").unwrap_or(n),
    }
}

/// Draws the picture for the next sleep. `go_on`: take the next in turn; otherwise the same design
/// again with what is new, unless it is no longer chosen.
pub fn draw(p: &Place, go_on: bool, chinese: &[String]) -> Result<String, String> {
    choose_once(p);
    let s = Settings::read(&p.settings());
    let card = card(p, &s, !go_on);
    let all = all(p);
    let can = |n: &str| !NAMES.contains(&n) || card.can(n);
    let last = lines(p, "turn").first().cloned();
    let stay = last.as_ref().filter(|l| !go_on && all.contains(l) && can(l) && (s.selected.is_empty() || s.selected.contains(l)));
    let name = stay.cloned().or_else(|| next(&s.selected, &all, can, last.as_deref())).ok_or("nothing to show")?;
    let folder = p.home.join("pictures");
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let new = p.home.join("picture.png");
    match name.strip_prefix("photo:") {
        Some(photo) => { fs::copy(p.photos().join(format!("{photo}.png")), &new).map_err(|e| e.to_string())?; }
        None => {
            let fonts = Fonts::new(needs_chinese(&card).then_some(chinese));
            draw::save(&draw::pixels(&svg(&name, &card, &fonts), &fonts, W, H)?, W, H, &new)?;
            if name == "reading" { reading::shown(p, &card.note) }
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
    fn draws_in_turn() {
        let p = kindle("turn", &[("2027-01-02 20:00", "glow", "", "I had to glow it."), ("2027-01-02 20:10", "maple", "", "An old maple came.")]);
        fs::write(p.settings(), "changed=9999999999\nselected=stars|moons\nwords=all\nkeep=en:glow\n").unwrap();
        let first = |p: &Place| draw(p, true, &[]).unwrap();
        assert_eq!([first(&p), first(&p)], ["reading", "reading"], "chosen by itself, whatever was chosen before");
        assert_eq!(Settings::read(&p.settings()).changed, 10000000000, "and later than any change before");
        for n in 0..20 { assert_eq!(fs::read(p.home.join(format!("pictures/bg_ss{n:02}.png"))).unwrap(), fs::read(p.home.join("picture.png")).unwrap()) }
        assert_eq!(fs::read_dir(p.home.join("pictures")).unwrap().count(), 20);
        fs::write(p.settings(), "selected=").unwrap();
        assert_eq!([first(&p), first(&p), first(&p), first(&p)], ["year", "moons", "bookshelf", "reading"], "only once by itself");
        assert_eq!(draw(&p, false, &[]).unwrap(), "reading", "the same design when only the words are new");
        fs::write(p.settings(), "selected=chinese|year|stars|photo:cat").unwrap();
        fs::write(p.photos().join("cat.png"), "a photo").unwrap();
        assert_eq!(draw(&p, false, &[]).unwrap(), "year", "those that are gone are passed over");
        assert_eq!([first(&p), first(&p)], ["photo:cat", "year"]);
        first(&p);
        assert_eq!(fs::read(p.home.join("pictures/bg_ss19.png")).unwrap(), b"a photo");
        fs::remove_file(p.photos().join("cat.png")).unwrap();
        assert_eq!(first(&p), "year");
        fs::write(p.settings(), "selected=quote|stars").unwrap();
        assert_eq!(first(&p), "moons", "none of them is left: all in turn");
        fs::remove_dir_all(&p.home).unwrap();
    }
}
