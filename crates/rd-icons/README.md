# rd-icons

Makes an icon pack from a folder of SVG drawings. It runs on the computer you design on, never on
the device.

```sh
cargo run -p rd-icons -- my-icons/ mine.rdtheme
```

It writes `mine.rdtheme` and a picture of every icon in it, `mine.png`.

## The folder

One SVG per icon, named for the symbol: `clock.svg`, `music.svg` and so on. All of the required
ones must be there, or nothing is written and the missing ones are listed:

`settings` `themes` `browser` `files` `clock` `calculator` `notes` `music` `info` `sketch`
`phone` `messages` `camera` `photos` `calendar`

Any further drawing is an icon under its own name, such as `mail.svg`: applications that ask for
`mail` get it. Name it for what it shows, not for one application.

An optional `pack.toml` says who made it and what is behind the symbols:

```toml
name = "Pop"
author = "A Designer"
about = "Bright shapes on white"
tile = "white"      # "app", "accent", "paper" or a colour
ink = "app"         # what black and currentColor become
border = "none"
corner = 36
scale = 64          # how much of the tile the drawing's square fills, out of 100
```

## One application's icon

```sh
cargo run -p rd-icons -- --app icon.svg icon.rdicon
```

`scripts/app.sh` does this for an application with an `icon.svg` beside its manifest.

## Drawing

- **Colours are kept.** Black (`#000000`, the SVG default) and `currentColor` become the pack's
  ink, so they follow the pack. Any other colour stays as drawn.
- **The square is the drawing's `viewBox`.** It is centred on the tile at `scale` percent. Do not
  draw a background: the tile is the background.
- **Fills, strokes, curves, shapes and transforms work.** Stroke ends and corners come out round.
- **Gradients become one colour**, their average. Text, pictures, clipping, masks, filters and
  see-through paint are not carried over, and you are told.
- An icon with no colour that stands out from the tile is drawn in the ink instead, so that none
  is ever invisible.
