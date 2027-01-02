# Themes and icon packs

How to make a look for RustDroid and get it onto a device. Nothing here needs the system image
to be rebuilt.

## The idea

A look is **data, never code**: one `.rdtheme` file holding a theme, an icon pack or both.
Every route onto the device ends with the same file, read by the same rules.

| Route | What you ship | How the user gets it |
|---|---|---|
| Store file | `<id>.rdtheme` on the store's server | Theme Store, Download |
| Import | `<id>.rdtheme` on the SD card or in the shared folder | Theme Store, Mine, Files to import |
| Theme app | A signed `.rdpkg` carrying `.rdtheme` files | Theme Store, Theme apps, Get; or any install |

### Compared with Android

| Android | Here |
|---|---|
| APK with resources | `.rdpkg` with `kind = "looks"` and no program |
| Icon pack app a launcher reads | `[icons]` in a `.rdtheme`, used by the whole system |
| `appfilter.xml` maps apps to icons | Applications ask for an icon by a generic name; a pack draws the names |
| PNG or vector drawables | Shapes on a 100 by 100 square |
| Overlay APK (resource overlays) | `[theme]`: five colours, font, home style |
| Package signature, same key to update | The same, for theme apps |

## The file

```toml
name = "Chalk"                  # at most 20 letters
author = "A Designer"           # at most 32
about = "Slate and fine lines"  # at most 48, may be left out

[theme]                         # may be left out: an icon pack alone
mode = "dark"                   # dark or light
accent = "#E8E4D8"
background = ["#171C1C", "#0C1010"]
glow = ["#2A3A38", "#283038"]
home = "horizon"                # ribbon, horizon, monogram, split or dial
font = "comfortaa"              # inter, lato, comfortaa, quicksand or plex
icons = "sticker"               # a pack by name; without it, this file's own, or orbit

[icons]                         # may be left out: a theme alone
tile = "#232a2a"                # "app", "accent", "paper", "white" or a colour
ink = "#E8E4D8"                 # "app", "white", "on-accent" or a colour
border = "#8a9290"              # as tile, or "none"
comet = "none"                  # as tile, or "none"
corner = 18                     # 0 is square, 50 is round

[icons.symbols]
music = [
    { line = [[-10, 18], [-10, -18], [22, -26], [22, 10]], width = 3 },
    { dot = [-17, 19, 10] },
    { dot = [15, 11, 10] },
]
```

The file's name is its id: lower-case letters, digits and `-`. At most 8 MiB.

### Required icons

A pack **must draw all of these**, or it cannot be installed. The user is told which are missing.

`settings` `themes` `browser` `files` `clock` `calculator` `notes` `music` `info` `sketch`
`phone` `messages` `camera` `photos` `calendar`

These may be left out, and then the system's own shapes are used: `tally` `maps` `weather`
`tasks` `terminal` `packages` `recorder` `monitor` `network` `vault`. The list is `REQUIRED` in
`crates/rd-ui/src/icons/pack.rs`. Adding to it later refuses packs that were fit before, so add
names with care.

### Names beyond the system's

A name says what an icon shows, not which application it is for. A pack may draw any number of
further names, up to 32 of `a-z`, `0-9`, `-` and `_`:

```toml
mail = [{ box = [0, 0, 60, 44, 8] }]
```

An application asks for one in its manifest (`icon = "mail"`) and gets the applied pack's
drawing, so changing packs changes its icon too. If the pack has no drawing of that name, and it
is not one of the system's symbols, the application shows its initial on the pack's tile. Packs
and applications should use the plainest word (`mail`, `shopping`, `bank`), so that they meet.

### An application's own icon

Put `icon.svg` beside the application's `manifest.toml`. `scripts/app.sh` turns it into
`assets/icon.rdicon` in the package, which is checked when the package is built and again when it
is installed. What is drawn is the first of:

1. the applied pack's drawing of the name in `icon = "..."`, so that changing packs changes it;
2. the application's own icon;
3. the system's symbol of that name;
4. the application's initial.

An application that should always show its own leaves `icon` out. Its drawing sits on the pack's
tile, and follows the same colour rules as a pack's.

### Shapes

The square runs from -50 to 50, with (0, 0) in the middle. Shapes are drawn in order, at most 64
to a symbol.

| Shape | Values |
|---|---|
| `line` | 2 to 32 points; `width` 2 to 12, usually 4 |
| `arc` | centre x, y, radius, from and to in degrees clockwise from the right; `width` |
| `ring` | x, y, radius: a circle outline that clears its inside |
| `box` | x, y, width, height, corner radius; `hole = true` cuts it out |
| `dot` | x, y, radius; `hole = true` cuts it out |
| `fill` | outlines of 3 to 200 points each, in tenths; `even_odd = true` for holes |
| `stroke` | 2 to 200 points and `width` 5 to 300, in tenths |

Any shape may have its own `color = "#2fb37a"`; without one it takes the pack's ink. A symbol
none of whose colours can be seen on the tile is drawn in the ink.

`fill` and `stroke` are what the converter writes, in tenths of a unit (-600 to 600). One symbol
may have 900 points in all.

The system's own shapes are in
[symbols.toml](../crates/rd-ui/src/icons/symbols.toml): copy it under `[icons.symbols]` (renaming
`[symbols]`) as the start of a new pack.

### What a pack or theme cannot do

- Text, quiet text, cards and warnings are the system's. Colours that would hide them are refused.
- A symbol too faint for its tile is lightened or darkened until it can be seen.
- Anything unknown in the file refuses it. There is nothing to run.

## From SVG drawings

Draw the icons in any editor, save each as `<symbol>.svg` in one folder, and run:

```sh
docker compose run --rm dev cargo run -p rd-icons -- my-icons/ mine.rdtheme
```

It writes the pack and `mine.png`, a picture of every icon. Colours are kept; black and
`currentColor` follow the pack's ink. The full rules are in
[rd-icons](../crates/rd-icons/README.md), and [examples/pop-icons](../examples/pop-icons/) is the
source of the store's Pop pack.

## Making a theme app

```text
my-looks/
  manifest.toml
  assets/
    chalk.rdtheme      # any number, right in assets/
```

```toml
id = "com.example.looks.chalk"
name = "Chalk"
version = 1
kind = "looks"         # no program, no permissions
```

```sh
docker compose run --rm dev scripts/app.sh my-looks       # writes dist/my-looks.rdpkg
docker compose run --rm dev scripts/app.sh my-looks run   # boots with it installed
```

Building it checks every `.rdtheme` in it, and so does installing it, so a package with a pack
that lacks a required icon is never installed. It has no icon on the home screen; remove it from
Settings, Apps, or from the store.

[examples/chalk](../examples/chalk/) is one.

## Running a store

A folder of files on a web server:

```toml
# index.toml
looks = ["bubblegum", "sticker"]   # newest first; <id>.rdtheme beside this file
featured = ["bubblegum"]

[[apps]]                           # <id>.rdpkg beside this file, at most 16 MiB
id = "org.rustdroid.looks.chalk"
name = "Chalk"
about = "A theme and its icons, as an app"
```

`scripts/theme-server.sh` serves [themes/store](../themes/store/) and packs the theme apps among
the examples. The device asks the server named by the `themes.store` setting: `host:port`, or an
address with a folder, reached by HTTPS unless it starts `http://`. The emulator's setting does,
as that script serves plain HTTP.

## How it works inside

| Part | Where |
|---|---|
| Reading and checking the file | `rd_ui::look` |
| Packs and their shapes | `rd_ui::icons` |
| SVG to icon pack, on the design computer | `crates/rd-icons` |
| Package rules for theme apps | `crates/rd-package` |
| The store | `crates/rd-themes` |

Applying writes the `ui.theme` setting. When the icons are not one of the system's four, the
pack is first written to `/data/rd-looks/<id>.rdicons`, which only the store can write to and
every program can read (sandboxed applications see the folder at `/looks`). That file starts
with an index, so a program reads the shapes of only the icons it draws.

The store may install and remove theme apps, and nothing else: the package service refuses it
any package with a program.

## Not yet

- A store on the internet. Whoever runs it, or a store set with `http://` and anyone on its
  network, chooses what is offered: it must still pass the rules, but a theme app's developer is
  not checked against anything on first install.
- Picture wallpapers, PNG icon art, and gradients in icons.
- A store that lists a pack without downloading it: each one offered is fetched whole.
- Downloadable fonts, and Always On Display.
