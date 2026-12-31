# rd-themes

The Theme Store: themes, wallpapers, icon packs, fonts and home screen layouts, previewed with
the real home screen and applied to the whole system. It is part of the system, with a user of
its own, because what it changes is what everyone sees.

Making themes, icon packs and theme apps, and running a store, is described in
[docs/THEMES.md](../../docs/THEMES.md).

| File | Contents |
|---|---|
| `src/main.rs` | Starting it |
| `src/app.rs` | What is on the shelf, and what choosing does |
| `src/page.rs` | The tabs, the grids and the detail page |
| `src/art.rs` | Banners, wallpapers, icon panels and home screen miniatures |
| `src/catalogue.rs` | Where files come from: built in, saved, packages, shared storage |
| `src/store.rs` | Fetching from the store and keeping downloads |
| `themes/` | The themes that are part of the system |

Downloads and imports are kept in `/data/rd-themes`. Removing what is in use leaves it in force
until something else is applied.
