# rd-settings

The Settings application: the shell around the section crates. A section is loaded when it is opened and dropped when it is left.

| File | Contents |
|---|---|
| `src/lib.rs` | The library's parts |
| `src/sections.rs` | The list of sections, the home page and routes |
| `src/about.rs` | About phone |
| `src/search.rs` | Finding a setting by name |
| `src/scroll.rs` | Momentum after a flick |
| `src/view/` | How pages look: layout, rows, icons, keyboard and colours |
| `src/main.rs` | The program's entry |
| `src/screen.rs` | The window and moving between pages |
| `src/input.rs` | Taps, drags, flicks and keys |

## Adding a setting

Add a `Row` to the page in its section's crate. Layout, drawing and search follow from that.

## Adding a section

Make a crate like `rd-settings-storage`, then list it in `SECTIONS` and `HOME` in `src/sections.rs`.
See [docs/STRUCTURE-PLAN.md](../../docs/STRUCTURE-PLAN.md).
