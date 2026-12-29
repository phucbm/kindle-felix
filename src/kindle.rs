//! What only the Kindle itself has: its lookups arriving, and its screen.
use crate::data::{Place, newest};
use crate::turn::{H, W};
use std::path::Path;
use std::time::Duration;

/// Waits for new lookups and draws them. It sleeps in the kernel until the vocabulary file is
/// written to: no timer, no Wi-Fi. 20 quiet seconds, so that a run of lookups is one drawing.
pub fn watch() -> Result<(), String> {
    let p = Place::from_env();
    let folder = p.vocab.parent().ok_or("no folder")?;
    let c = std::ffi::CString::new(folder.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    // SAFETY: plain system calls with a valid path and buffer.
    let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
    if fd < 0 || unsafe { libc::inotify_add_watch(fd, c.as_ptr(), libc::IN_MODIFY | libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO) } < 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let quiet: i32 = std::env::var("FELIX_QUIET").ok().and_then(|q| q.parse().ok()).unwrap_or(20_000);
    let mut seen = newest(&p);
    let mut buffer = [0u8; 4096];
    loop {
        let mut wait = -1;
        loop {
            let mut f = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
            match unsafe { libc::poll(&mut f, 1, wait) } {
                0 => break,
                n if n < 0 => {
                    let e = std::io::Error::last_os_error();
                    if e.raw_os_error() != Some(libc::EINTR) { return Err(e.to_string()) }
                }
                _ => {
                    if unsafe { libc::read(fd, buffer.as_mut_ptr().cast(), buffer.len()) } <= 0 { return Err("the watch ended".into()) }
                    wait = quiet;
                }
            }
        }
        let now = newest(&p);
        if now <= seen { continue }
        seen = now;
        // In a process of its own: its memory goes back at once.
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        let _ = std::process::Command::new(me).args(["draw", "fresh"]).stdout(std::process::Stdio::null()).status();
        // The place in the book is known anew: maybe a brief or words are due. It ends at once without Wi-Fi.
        let ahead = p.home.join("app/ahead.sh");
        if ahead.exists() { let _ = std::process::Command::new("sh").arg(ahead).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).status(); }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// The screen as it is now, as a picture.
pub fn grab(to: &Path) -> Result<(), String> {
    let number = |n: &str| std::fs::read_to_string(format!("/sys/class/graphics/fb0/{n}")).ok()?.trim().parse::<usize>().ok();
    let (bits, stride) = (number("bits_per_pixel").ok_or("no screen")?, number("stride").ok_or("no screen")?);
    if bits != 8 || stride < W as usize { return Err(format!("a screen with {bits} bits, {stride} a line")) }
    use std::io::Read;
    let mut all = vec![0; stride * H as usize];
    std::fs::File::open("/dev/fb0").and_then(|mut f| f.read_exact(&mut all)).map_err(|e| e.to_string())?;
    let grey: Vec<u8> = all.chunks(stride).flat_map(|l| l[..W as usize].to_vec()).collect();
    crate::draw::save(&grey, W, H, to)
}
