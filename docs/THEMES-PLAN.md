# Home screen, themes and icon packs

## Rules that keep it fast

The renderer is the processor alone, so these are requirements.

1. **Idle costs nothing new.** Nothing moves unless a finger moves it or something has just
   happened. The home screen does no work while an application covers it.
2. **Draw once, copy after.** Wallpaper, icons, labels and panels are drawn when the theme or the
   application list changes, and kept. A frame of an animation is only copies of them.
3. **Applications pay nothing for what they do not use.** An application reads one setting, the
   theme, as today. Icons and packs are loaded only by screens that show icons.
4. **Bounded memory.** Kept pictures are dropped with the theme that drew them.
5. **Measured.** A frame of page swiping and of drawer movement is timed by a test, with a budget
   of 8 ms in a release build.

## Parts

| Part | What it is | Where |
|---|---|---|
| Colours | Dark or light, and optionally an accent, background and glows | `rd_ui::theme` |
| Home style | Where things are on the home screen: Ribbon, Dial, Split, Monogram | `rd-launcher`, one module each |
| Icon pack | How an application's symbol is drawn | `rd_ui::icons` |
| Wallpaper | The background | `rd_ui` |
| Font | What everything is written in: one of those the system ships | `rd_ui::Typeface` |
| Theme | A named choice of the five above, in one data file | Theme Store (`rd-themes`) |

Each part is chosen separately, and a theme is a preset of all of them.

## Icon packs

An application names a symbol (`music`), never a picture. A pack says how symbols look: the shape
behind them, the colours, the stroke, and its own drawing for any symbol it wants to change. A
symbol a pack does not draw comes from the built-in pack, so no pack can leave a gap.

First packs, in the code: **Orbit** (today's), **Line** (an outline on a dark tile) and **Mono**
(one colour, taken from the theme).

Later, installable packs: a signed package holding only data (lines, circles, boxes and colours),
never code, with limits on size and on shapes per symbol.

## Theme Store

A system application with its own user, like Settings, because it changes what everyone sees.
The appearance is one configuration value, so reading it stays one call. Only system programs may
write it. It shows previews drawn by the same code as the home screen.

New themes come from a store: data files on a web server, downloaded and checked for legibility.
The format and its rules are in [Themes and icon packs](THEMES.md). Sandboxed,
with the network and its own folder.

The parts of the system that name Settings specially (application manager, compositor) are made
to take a list of system applications first.

## Order of work

1. Ribbon home: pages, dock, app drawer with search. Sprites and the frame timing test.
2. Home style as a choice, and the Themes app with colours and home style.
3. Icon packs: Orbit, Line, Mono, chosen in the Themes app.

Done: 1 to 4, with a fourth icon pack, Comet, and a fifth style, Horizon.
4. Dial, Split and Monogram styles.
5. Wallpapers and accent colours. Done, as parts of a theme.
6. Installable icon packs. Done: see [Themes and icon packs](THEMES.md).
7. Fonts. Done: five that ship with the system. Downloaded fonts are still to come.
8. Always On Display: a later feature.
