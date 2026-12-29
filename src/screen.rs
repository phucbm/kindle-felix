//! Shows the page on the Kindle and passes on the taps. Slint only holds the screen and the touch:
//! the page is a picture in strips, and only strips that changed are drawn again.
use crate::data::{Place, photos};
use crate::draw::pixels;
use crate::page::{self, Facts, Kind, Page, Tap, View};
use crate::settings::Settings;
use crate::text::Fonts;
use crate::turn::{H, W};
use slint::{Model, ModelRc, Rgb8Pixel, SharedPixelBuffer, VecModel};
use std::cell::RefCell;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc;

slint::slint! {
    export struct Strip { image: image, y: length, h: length }
    export component Main inherits Window {
        background: white;
        in property <[Strip]> strips;
        callback tapped(length, length);
        for s in strips: Image { x: 0; y: s.y; width: 1072px; height: s.h; source: s.image; }
        area := TouchArea { clicked => { root.tapped(self.mouse-x, self.mouse-y); } }
    }
}

const STRIP: usize = 58;
static FONT: &[u8] = include_bytes!("../fonts/Inter-Regular.ttf");

struct App { place: Place, settings: Settings, facts: Facts, view: View, page: Page, before: Vec<u8>, fonts: Fonts, chinese: bool, strips: Rc<VecModel<Strip>>, work: mpsc::Sender<Work> }
enum Work { Apply, Thumbs, Sync, Ssh(bool), SshState }

/// Runs one of our scripts; its last line says how it went.
fn script(p: &Place, args: &[&str]) -> String {
    crate::data::keep_open_files();
    let out = Command::new("sh").arg(p.home.join("start.sh")).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).trim().lines().last().unwrap_or("").to_string()).unwrap_or_default()
}
fn read(p: &Place, name: &str) -> String { std::fs::read_to_string(p.home.join(name)).unwrap_or_default().trim().to_string() }
fn synced(p: &Place) -> String {
    match read(p, "state/last").parse::<i64>() {
        Err(_) => "Not synced yet".into(),
        Ok(t) => {
            let s = (t + p.zone.0).rem_euclid(86400);
            let day = p.zone.day(t);
            let on = if day == p.zone.day(p.now) { String::new() } else { let (_, m, d) = crate::days::date(day); format!("{d} {}, ", crate::days::MONTHS[m as usize - 1]) };
            format!("Last sync {on}{:02}:{:02}", s / 3600, s % 3600 / 60)
        }
    }
}

/// How many notes and highlights there are.
fn marks(p: &Place) -> (usize, usize) { let all = crate::clips::all(p); let n = all.iter().filter(|c| c.note).count(); (n, all.len() - n) }

impl App {
    fn thumbs(&self) -> std::path::PathBuf { self.place.home.join("thumbs") }
    fn draw(&mut self) {
        self.page = page::draw(&self.settings, &self.facts, self.view, &self.thumbs(), &self.fonts);
        let Ok(now) = pixels(&self.page.svg, &self.fonts, W, H) else { return };
        let row = STRIP * W as usize;
        for (i, part) in now.chunks(row).enumerate() {
            if self.before.get(i * row..i * row + part.len()) == Some(part) { continue }
            let h = part.len() / W as usize;
            let mut b = SharedPixelBuffer::<Rgb8Pixel>::new(W, h as u32);
            for (to, v) in b.make_mut_slice().iter_mut().zip(part) { *to = Rgb8Pixel { r: *v, g: *v, b: *v } }
            let strip = Strip { image: slint::Image::from_rgb8(b), y: (i * STRIP) as f32, h: h as f32 };
            if i < self.strips.row_count() { self.strips.set_row_data(i, strip) } else { self.strips.push(strip) }
        }
        self.before = now;
    }
    fn tap(&mut self, x: f32, y: f32) {
        let Some(tap) = self.page.tap(x, y) else { return };
        self.place.now = Place::from_env().now;
        if page::change(&mut self.settings, &tap, &self.facts, &self.place) {
            let _ = self.settings.save(&self.place.settings());
            let _ = self.work.send(Work::Apply);
        }
        match tap {
            Tap::Close => { let _ = slint::quit_event_loop(); return }
            Tap::List(kind, n) => {
                // Laid out when it is opened; turning the page is quick then.
                if self.view == View::Home {
                    let all = crate::clips::all(&self.place);
                    if page::chinese(&all) && !self.chinese { self.fonts = Fonts::new(Some(&crate::chinese())); self.chinese = true }
                    self.facts.list = page::pages(&all, kind == Kind::Notes, &self.fonts);
                }
                self.view = View::List(kind, n)
            }
            Tap::Home => self.view = View::Home,
            Tap::Ssh => { let on = self.facts.ssh.as_ref().is_some_and(|a| !a.is_empty() && !a.starts_with("Failed")); self.facts.ssh = None; let _ = self.work.send(Work::Ssh(!on)); }
            Tap::Sync | Tap::Update => { self.facts.busy = true; self.facts.sync = "Syncing…".into(); let _ = self.work.send(Work::Sync); }
            _ => {}
        }
        self.draw();
    }
}

thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }
fn with(change: impl FnOnce(&mut App) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || APP.with(|a| if let Some(a) = a.borrow_mut().as_mut() { change(a); a.draw() }));
}

/// The slow things, one after another, beside the page.
fn worker(jobs: mpsc::Receiver<Work>) {
    while let Ok(mut job) = jobs.recv() {
        // Several taps in a row are one change.
        if matches!(job, Work::Apply) {
            while let Ok(next) = jobs.recv_timeout(std::time::Duration::from_millis(1200)) { if !matches!(next, Work::Apply) { run(Work::Apply); job = next; break } }
        }
        run(job);
    }
}
fn run(job: Work) {
    let p = Place::from_env();
    match job {
        Work::Apply => { script(&p, &["apply"]); let next = read(&p, "state/turn"); with(move |a| a.facts.next = next); }
        Work::Thumbs => {
            let s = Settings::read(&p.settings());
            if let Ok(empty) = crate::thumbs(&p, &s, &p.home.join("thumbs")) { let (photos, (notes, highlights)) = (photos(&p), marks(&p)); with(move |a| { a.facts.empty = empty; a.facts.photos = photos; (a.facts.notes, a.facts.highlights) = (notes, highlights); a.before.clear() }) }
        }
        Work::Sync => {
            let before = read(&p, "state/last");
            let said = script(&p, &["once", "sync"]);
            let p = Place::from_env();
            let done = read(&p, "state/last") != before;
            let (text, version, next) = (if done { synced(&p) } else if said.is_empty() { "Couldn't reach Felix".into() } else { said }, read(&p, "app/version"), read(&p, "state/turn"));
            // Felix may have sent a change made in chat.
            with(move |a| { a.facts.sync = text; a.facts.version = version; a.facts.next = next; a.facts.busy = false; a.settings = Settings::read(&a.place.settings()); });
            run(Work::Thumbs);
        }
        Work::Ssh(on) => { let s = script(&p, &["ssh", if on { "on" } else { "off" }]); with(move |a| a.facts.ssh = Some(s)); }
        Work::SshState => { let s = script(&p, &["ssh", "state"]); with(move |a| a.facts.ssh = Some(s)); }
    }
}

pub fn show() -> Result<(), String> {
    let e = |e: slint::PlatformError| e.to_string();
    let _backend = slint_backend_kindle::install(FONT).map_err(e)?;
    let main = Main::new().map_err(e)?;
    let place = Place::from_env();
    let settings = Settings::read(&place.settings());
    let (notes, highlights) = marks(&place);
    let facts = Facts { photos: photos(&place), notes, highlights, next: read(&place, "state/turn"), version: read(&place, "app/version"), blocked: !std::path::Path::new("/usr/bin/otav3").exists(), ssh: None, sync: synced(&place), ..Default::default() };
    let strips = Rc::new(VecModel::<Strip>::default());
    main.set_strips(ModelRc::from(strips.clone()));
    let (work, jobs) = mpsc::channel();
    let _ = work.send(Work::SshState);
    let _ = work.send(Work::Thumbs);
    let mut app = App { place, settings, facts, view: View::Home, page: Page { svg: String::new(), zones: vec![] }, before: vec![], fonts: Fonts::new(None), chinese: false, strips, work };
    app.draw();
    APP.with(|a| *a.borrow_mut() = Some(app));
    main.on_tapped(|x, y| APP.with(|a| if let Some(a) = a.borrow_mut().as_mut() { a.tap(x, y) }));
    std::thread::spawn(move || worker(jobs));
    main.run().map_err(e)
}
