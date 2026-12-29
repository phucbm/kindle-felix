//! Which picture comes next, and putting it where the Kindle looks.
use crate::data::{All, Place, photos};
use crate::designs::{Card, NAMES, svg};
use crate::settings::{Settings, round};
use crate::text::Fonts;
use crate::{ahead, art, data, draw, reading};
use std::fs;
use std::path::Path;

pub const W: u32 = art::W as u32;
pub const H: u32 = art::H as u32;

/// A design, or a photo that is ready.
pub fn there(p: &Place) -> impl Fn(&str) -> bool {
    let photos = photos(p);
    move |n| NAMES.contains(&n) || n.strip_prefix("photo:").is_some_and(|n| photos.iter().any(|x| x == n))
}

fn lines(p: &Place, name: &str) -> Vec<String> {
    fs::read_to_string(p.state(name)).unwrap_or_default().lines().map(String::from).collect()
}

/// All that the designs show. `stay`: the same highlights as last time.
pub fn card(p: &Place, s: &Settings, stay: bool) -> Card {
    let data = All::read(p, s);
    let note = reading::gather(p, &data, stay, &Fonts::new(None));
    data.card(p, note, stay)
}

/// The round of four is chosen by itself, once: with the version that brought it.
pub fn choose_once(p: &Place) {
    let done = p.state("round-chosen");
    if done.exists() { return }
    let mut s = Settings::read(&p.settings());
    s.selected = NAMES.map(String::from).to_vec();
    s.mix = NAMES.iter().map(|n| (n.to_string(), crate::settings::usual(n))).collect();
    s.changed = p.now.max(s.changed + 1);
    if s.save(&p.settings()).is_ok() { let _ = fs::write(done, ""); let _ = fs::remove_file(p.state("reading-chosen")); }
}

/// The next one of the round, a new round when it is over or the choice was changed. In `state/bag`: the choice, then what is left.
fn next(p: &Place, mix: &[(String, u32)], can: impl Fn(&str) -> bool, last: Option<&str>) -> Option<String> {
    let choice = mix.iter().map(|(n, t)| format!("{n}:{t}")).collect::<Vec<_>>().join("|");
    let mut bag = lines(p, "bag");
    let mut left: Vec<String> = if bag.first() == Some(&choice) { bag.split_off(1) } else { vec![] };
    let mut random = art::Random::new((p.now as u32).wrapping_mul(2654435761) ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos()));
    for _ in 0..2 {
        // Those with nothing to show now are passed over.
        while !left.is_empty() {
            let n = left.remove(0);
            if !can(&n) { continue }
            let _ = ahead::save(p, "bag", &std::iter::once(choice.clone()).chain(left).collect::<Vec<_>>());
            return Some(n);
        }
        left = round(mix, last, &mut random);
    }
    NAMES.iter().find(|n| can(n)).map(|n| n.to_string())
}

pub fn title(name: &str) -> &str {
    match name {
        "reading" => "Reading", "book" => "This book", "year" => "12 months", "bookshelf" => "Bookshelf", n => n.strip_prefix("photo:").unwrap_or(n),
    }
}

/// Draws the picture for the next sleep. `go_on`: take the next of the round; otherwise the same design
/// again with what is new, unless it is no longer chosen.
pub fn draw(p: &Place, go_on: bool, chinese: &[String]) -> Result<String, String> {
    choose_once(p);
    let s = Settings::read(&p.settings());
    All::read(p, &s).keep_pace(p);
    let card = card(p, &s, !go_on);
    let chosen = s.chosen(there(p));
    let can = |n: &str| !NAMES.contains(&n) || card.can(n);
    let last = lines(p, "turn").first().cloned();
    let stay = last.as_ref().filter(|l| !go_on && chosen.contains(l) && can(l));
    let name = stay.cloned().or_else(|| next(p, &chosen.iter().map(|n| (n.clone(), s.times(n))).collect::<Vec<_>>(), can, last.as_deref())).ok_or("nothing to show")?;
    let folder = p.home.join("pictures");
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let new = p.home.join("picture.png");
    match name.strip_prefix("photo:") {
        Some(photo) => { fs::copy(p.photos().join(format!("{photo}.png")), &new).map_err(|e| e.to_string())?; }
        None => {
            let fonts = Fonts::new((name != "reading" || needs_chinese(&card)).then_some(chinese));
            draw::save(&draw::pixels(&svg(&name, &card, &fonts), &fonts, W, H)?, W, H, &new)?;
            if name == "reading" { reading::shown(p, &card.note) }
            if name == "book" && let Some(m) = card.now.as_ref().and_then(|n| n.mark.as_ref()) { data::marked(p, m) }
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
    fn draws_a_round() {
        let p = kindle("turn", &[("2027-01-02 20:00", "glow", "", "I had to glow it."), ("2027-01-02 20:10", "maple", "", "An old maple came.")]);
        fs::write(p.settings(), "changed=9999999999\nselected=stars|moons\nwords=all\nkeep=en:glow\n").unwrap();
        let go = |n: usize| { let mut l: Vec<String> = (0..n).map(|_| draw(&p, true, &[]).unwrap()).collect(); l.sort(); l };
        let ten = ["book", "book", "bookshelf", "reading", "reading", "reading", "reading", "reading", "year", "year"];
        assert_eq!(go(10), ten, "chosen by itself, whatever was chosen before");
        assert_eq!(Settings::read(&p.settings()).changed, 10000000000, "and later than any change before");
        for n in 0..20 { assert_eq!(fs::read(p.home.join(format!("pictures/bg_ss{n:02}.png"))).unwrap(), fs::read(p.home.join("picture.png")).unwrap()) }
        assert_eq!(fs::read_dir(p.home.join("pictures")).unwrap().count(), 20);
        let one = go(1);
        assert_eq!([draw(&p, false, &[]).unwrap(), draw(&p, false, &[]).unwrap()], [one[0].clone(), one[0].clone()], "the same design when only the words are new");
        fs::write(p.settings(), "selected=reading|year\nmix=reading:1|year:3\n").unwrap();
        assert_eq!(go(4), ["reading", "year", "year", "year"], "another choice begins at once, and only once by itself");
        fs::write(p.settings(), "selected=chinese|year|stars|photo:cat").unwrap();
        fs::write(p.photos().join("cat.png"), "a photo").unwrap();
        assert_eq!(go(3), ["photo:cat", "year", "year"], "those that are gone are passed over");
        fs::write(p.settings(), "selected=photo:cat").unwrap();
        assert_eq!(draw(&p, false, &[]).unwrap(), "photo:cat");
        assert_eq!(fs::read(p.home.join("pictures/bg_ss19.png")).unwrap(), b"a photo");
        fs::remove_file(p.photos().join("cat.png")).unwrap();
        assert_eq!(go(10), ten, "none of them is left: all");
        fs::remove_dir_all(&p.home).unwrap();
    }
    #[test]
    fn what_has_nothing_to_show_is_passed_over() {
        let mut p = kindle("nothing", &[]);
        p.books = "/none".into();
        let mut l: Vec<String> = (0..3).map(|_| draw(&p, true, &[]).unwrap()).collect();
        l.sort();
        assert_eq!(l, ["bookshelf", "year", "year"]);
        fs::write(p.settings(), "selected=reading|book").unwrap();
        assert_eq!(draw(&p, true, &[]).unwrap(), "year", "none of the chosen can: another");
        fs::remove_dir_all(&p.home).unwrap();
    }
}
