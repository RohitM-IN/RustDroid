# rd-themes

The Theme Store: themes, wallpapers, icon sets, fonts and home screen layouts, previewed with the real
home screen and applied to the whole system. It is part of the system, with a user of its own,
because what it changes is what everyone sees.

| File | Contents |
|---|---|
| `src/main.rs` | Starting it |
| `src/app.rs` | What is on the shelf, and what choosing does |
| `src/page.rs` | The tabs, the grids and the detail page |
| `src/art.rs` | Banners, wallpapers, icon panels and home screen miniatures |
| `src/catalogue.rs` | Theme files and the rules they must pass |
| `src/store.rs` | Fetching from the store and keeping downloads |
| `themes/` | The themes that are part of the system |

## Making a theme

A theme is one small file of data. It has no code and no pictures.

```toml
name = "Lagoon"                       # at most 20 letters
author = "RustDroid"                  # at most 32
about = "Deep water off a reef"       # at most 48, may be left out

mode = "dark"                         # dark or light
accent = "#3FB8C4"                    # buttons, the chosen tab, the home comet
background = ["#04141C", "#020A10"]   # wallpaper, top and bottom
glow = ["#15525F", "#23345C"]         # its two patches of light

icons = "line"                        # orbit, line, mono or comet
home = "horizon"                      # ribbon, horizon, monogram, split or dial
font = "lato"                         # inter, lato, comfortaa, quicksand or plex; may be left out
```

The file's name is the theme's id: lower-case letters, digits and `-`.

### What a theme cannot break

Text, quiet text, cards and warnings belong to the system, chosen by `mode`. A theme whose colours
would hide them is refused, by the store and by every program that reads the setting:

- Text stands out from the background by at least 4.5 to 1.
- Quiet text does by 4.4 to 1 on the plain background, and 3 to 1 on cards and lit patches.
- The accent does by 3 to 1.

In practice a dark theme wants deep backgrounds and glows, and a light one pale ones. The system
puts white or near-black on the accent, whichever reads better. A test reads every file in
`themes/` and `themes/store/`, so `cargo test -p rd-themes` says what is wrong with a new one.

## Fonts

Five open-licensed typefaces come with the system: Inter, Lato, Comfortaa, Quicksand and IBM Plex
Serif. Their licences are beside them in `/usr/share/rustdroid/fonts`. A theme chooses one by
name, as does the Fonts tab. Fonts cannot yet be downloaded: every program reads them, so a
downloaded one would need a place all of them may read and a check of what is in the file.

To add one, give it a name in `rd_ui::Typeface` (`crates/rd-ui/src/font.rs`), its two files in
`scripts/post-build.sh` and its package in `docker/Dockerfile`.

## Publishing to a store

A store is a folder of theme files on a web server, with an `index.toml`:

```toml
themes = ["lagoon", "dusk"]   # newest first; each is <id>.toml beside this file
featured = ["lagoon"]         # Editor's choices
```

`themes/store/` is the example. Add a file, list it, and it appears in the store the next time the
app is opened. Serve it to the emulator with `scripts/theme-server.sh`, on the machine or in the
container where QEMU runs.

The device asks the server named by the `themes.store` setting, `host:port`, over plain HTTP.
Whatever comes back is only ever read as a theme file and checked by the rules above, but someone
on the network could change which themes are offered. A store on the open internet needs HTTPS,
which the system does not have yet.

Downloads are kept in `/data/rd-themes`. Removing a theme that is in use leaves its colours in
force until another is applied.
