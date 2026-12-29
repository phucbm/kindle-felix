mod ahead;
mod art;
mod book;
mod climb;
mod clips;
mod data;
mod days;
mod designs;
mod draw;
#[cfg(target_os = "linux")]
mod kindle;
mod mobi;
mod page;
mod photo;
mod reading;
mod samples;
#[cfg(all(target_os = "linux", target_arch = "arm"))]
mod screen;
mod settings;
mod text;
mod turn;

use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.first().map(String::as_str) {
        Some("samples") => samples(&args[1..]),
        Some("draw") => turn::draw(&data::Place::from_env(), args.get(1).is_some_and(|a| a == "next"), &chinese()).map(|n| println!("{n}")),
        Some("thumbs") if args.len() == 2 => { let p = data::Place::from_env(); thumbs(&p, &settings::Settings::read(&p.settings()), Path::new(&args[1])).map(|_| ()) }
        #[cfg(all(target_os = "linux", target_arch = "arm"))]
        Some("page") => { turn::choose_once(&data::Place::from_env()); screen::show() }
        #[cfg(target_os = "linux")]
        Some("watch") => kindle::watch(),
        #[cfg(target_os = "linux")]
        Some("grab") if args.len() == 2 => kindle::grab(Path::new(&args[1])),
        // Exit code 3: nothing to ask.
        Some("ahead") if args.len() == 3 && args[1] == "ask" => match ahead::request(&data::Place::from_env()) { Some(b) => std::fs::write(&args[2], b).map_err(|e| e.to_string()), None => std::process::exit(3) },
        Some("ahead") if args.len() == 3 && args[1] == "take" => std::fs::read_to_string(&args[2]).map_err(|e| e.to_string()).and_then(|a| ahead::take(&data::Place::from_env(), &a)),
        Some("where") => place(&data::Place::from_env()),
        Some("photo") if args.len() == 3 => photo::prepare(Path::new(&args[1]), Path::new(&args[2])),
        Some("preview") => preview(&args[1..]),
        _ => Err("page | watch | grab <to> | where | ahead ask <to> | ahead take <from> | draw next | draw fresh | thumbs <folder> | photo <from> <to> | samples <folder> | preview <folder>".into()),
    };
    if let Err(e) = done {
        eprintln!("felix-app: {e}");
        std::process::exit(1);
    }
}

/// What is known of the book being read, in numbers: never its name or its words.
fn place(p: &data::Place) -> Result<(), String> {
    let all = data::all_entries(p);
    println!("books {} readable {}", all.len(), all.iter().filter(|e| mobi::Mobi::open(Path::new(&e.file)).is_ok()).count());
    let start = std::time::Instant::now();
    let Some(entry) = data::last_opened(p) else { return Err("no book was opened yet".into()) };
    let r = book::Reading::of(p, entry)?;
    println!("language {:?} bytes {} place {} guess {} speed {:.0} looked up, exact, found {:?} in {} ms", r.lang, r.text.len, r.place, r.guess, r.speed, r.looked, start.elapsed().as_millis());
    Ok(())
}

/// The Kindle's own font files, for what ours don't have. FELIX_CHINESE names others.
fn chinese() -> Vec<String> {
    if let Ok(l) = std::env::var("FELIX_CHINESE") { return l.split(':').map(String::from).collect() }
    let mut found = vec![];
    for d in ["/usr/java/lib/fonts", "/usr/share/fonts"] {
        for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().to_lowercase();
            if ["songti", "stsong", "mying", "sinosong", "notoseriscjk", "notoserifcjk"].iter().any(|n| name.replace(['-', '_'], "").contains(n)) { found.push(f.path().to_string_lossy().into_owned()) }
        }
    }
    found.sort();
    found.truncate(2);
    found
}

/// The small pictures of the page.
fn thumbs(p: &data::Place, s: &settings::Settings, to: &Path) -> Result<std::collections::HashSet<String>, String> {
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    let c = turn::card(p, s, true);
    let own = chinese();
    let fonts = text::Fonts::new(Some(&own));
    let (w, h) = page::THUMB;
    let mut empty = std::collections::HashSet::new();
    for d in designs::NAMES {
        if !c.can(d) { empty.insert(d.to_string()); continue }
        draw::save(&draw::pixels(&designs::svg(d, &c, &fonts), &fonts, w, h)?, w, h, &to.join(format!("{d}.png")))?;
    }
    Ok(empty)
}

/// The page as pictures, to look at on the Mac.
fn preview(args: &[String]) -> Result<(), String> {
    let folder = Path::new(args.first().ok_or("which folder?")?);
    let p = data::Place::from_env();
    let s = settings::Settings::read(&p.settings());
    let empty = thumbs(&p, &s, &folder.join("thumbs"))?;
    let fonts = text::Fonts::new(Some(&chinese()));
    let clips = clips::all(&p);
    let mut facts = page::Facts { photos: data::photos(&p), empty, notes: clips.iter().filter(|c| c.note).count(), highlights: clips.iter().filter(|c| !c.note).count(), next: "reading".into(), version: "17".into(), blocked: true, ssh: Some(String::new()), sync: "Last sync 11:45".into(), ..Default::default() };
    for (name, view) in [("home", page::View::Home), ("notes", page::View::List(page::Kind::Notes, 0)), ("highlights", page::View::List(page::Kind::Highlights, 0)), ("highlights-2", page::View::List(page::Kind::Highlights, 1))] {
        if let page::View::List(kind, _) = view { facts.list = page::pages(&clips, kind == page::Kind::Notes, &fonts) }
        draw::save(&draw::pixels(&page::draw(&s, &facts, view, &folder.join("thumbs"), &fonts).svg, &fonts, turn::W, turn::H)?, turn::W, turn::H, &folder.join(format!("page-{name}.png")))?;
    }
    Ok(())
}

fn samples(args: &[String]) -> Result<(), String> {
    let folder = Path::new(args.first().ok_or("which folder?")?);
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let fonts = text::Fonts::new(Some(&args[1..]));
    for (name, card) in samples::all() {
        for d in designs::NAMES {
            if !card.can(d) { continue }
            let start = std::time::Instant::now();
            let svg = designs::svg(d, &card, &fonts);
            let grey = draw::pixels(&svg, &fonts, 1072, 1448).map_err(|e| format!("{d} {name}: {e}"))?;
            draw::save(&grey, 1072, 1448, &folder.join(format!("{name}-{d}.png")))?;
            println!("{name} {d} {} ms", start.elapsed().as_millis());
        }
    }
    Ok(())
}
