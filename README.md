# Felix for the Kindle

Sleep pictures drawn on the Kindle itself, from the words you look up while reading: book covers, landscapes, star maps, a year of reading, or your own photos. A settings page picks which ones show. Made for one person's jailbroken Paperwhite 4 (firmware 5.18); it is public because KPM needs a public place and because Slint is used under the GPL.

It works together with a private server that keeps the words. Without a key for one it draws from the words on the Kindle and sends nothing anywhere.

## Install

In the Kindle's search bar, with [KPM](https://github.com/KindleModding/KPM) installed:

```
;kpm add-repo https://phucbm.github.io/kindle-felix/manifest.json
;kpm install felix
```

`;kpm uninstall felix` takes it off again. The minutes read stay behind for the next time; `sh /var/local/felix/uninstall.sh all` before that removes those too.

## What is here

| | |
|---|---|
| `src/designs.rs`, `src/art.rs` | the ten pictures, as SVG |
| `src/text.rs` | fitting text: size, lines, fonts for Vietnamese and Chinese |
| `src/data.rs` | reads the Kindle's words and books (never writes them) |
| `src/turn.rs` | which picture comes next |
| `src/page.rs`, `src/screen.rs` | the settings page; Slint holds the screen and the touch |
| `ssh-options.h` | the SSH server's settings: Dropbear without passwords |

`cargo test`, then `sh build.sh` for the Kindle. `felix-app samples <folder>` draws every picture with made-up words. The scripts that run it are in the package, as plain text.

GPL-3.0. Dropbear and the fonts (Inter, Literata, Playfair Display; SIL OFL) have licences of their own, beside this file and in `fonts/`.
