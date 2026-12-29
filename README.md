# Felix for the Kindle

> [!IMPORTANT]
> **This is a personal project, made for my own Kindle. Please don't install it on yours.**
> It is only tested on one jailbroken Paperwhite 4 (firmware 5.18), it changes system files, and any version can break or change without notice. There is no support, and no promise that it works or is safe on another Kindle.
>
> It is public only because KPM, the package manager, needs a public address, and because Slint is used under the GPL. You are welcome to read the code and reuse it under that licence, at your own risk.

Sleep pictures drawn on the Kindle itself. The main one follows the book like a handwritten note: a few lines of what I read last ("Previously"), words that come up in the next 15 minutes, one of my highlights, and what I looked up lately. Besides it: the book as a climb in ink, the last 12 months with a moon for every day, and a bookshelf. They come shuffled; a page on the Kindle says how often each one shows, and lists all notes and highlights. It works together with a private server of mine that keeps the words; that server is not offered to anyone else.

## How it gets on my Kindle

Notes for myself, not install instructions. In the Kindle's search bar, with [KPM](https://github.com/KindleModding/KPM):

```
;kpm add-repo https://phucbm.github.io/kindle-felix/manifest.json
;kpm install felix
```

`;kpm uninstall felix` takes it off again. The minutes read and the keys stay behind for the next time; `sh /var/local/felix/uninstall.sh all` before that removes those too.

## What is here

| | |
|---|---|
| `src/reading.rs` | the note that follows the book |
| `src/designs.rs`, `src/climb.rs`, `src/art.rs` | the other pictures, as SVG; `art/` has the ink painting, made with an image model |
| `src/clips.rs` | highlights and notes from the Kindle's own file |
| `src/mobi.rs`, `src/book.rs` | reads the text of an unprotected MOBI or AZW3, the place in it and the reading speed |
| `src/ahead.rs` | which text to ask about, and the words and the brief that came back |
| `src/text.rs` | fitting text: size, lines, fonts for Vietnamese and Chinese |
| `src/data.rs` | reads the Kindle's words and books (never writes them) |
| `src/turn.rs` | which picture comes next |
| `src/page.rs`, `src/screen.rs` | the settings page; Slint holds the screen and the touch |
| `ssh-options.h` | the SSH server's settings: Dropbear without passwords |

`cargo test`, then `sh build.sh` for the Kindle. `felix-app samples <folder>` draws every picture with made-up words. The scripts that run it are in the package, as plain text.

GPL-3.0. Dropbear and the fonts (Inter, Literata, Playfair Display, and cut and renamed versions of Patrick Hand, Playpen Sans and LXGW WenKai, made by `fonts/hand.py`; SIL OFL) have licences of their own, beside this file and in `fonts/`.
