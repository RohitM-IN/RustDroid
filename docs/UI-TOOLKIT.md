# UI toolkit compared with Android's

What `rd_sdk::design` has beside Android's Views, Compose and Material components. The aim is
[AOSP parity](ROADMAP.md#aosp-parity-the-end-goal). `examples/gallery` shows what there is.

## How they differ

| | Android | RustDroid |
|---|---|---|
| A screen is | A tree of views or composables, nested as wished | A tree of parts, one below another or side by side |
| State | Views are changed, or composables redraw from state | The page is made afresh from the application's state |
| Drawing | GPU, on a render thread | Software, on the application's own thread |

## Parts

| Android | Here |
|---|---|
| Rows, columns and cards | `row`, `column`, `card`, with `weight`, `margin`, `spacing`, `align` and `justify`; a group can be tapped and held |
| Text of your own | `label` |
| A box that scrolls by itself | `scroll`, up and down only, with a mark of how far |
| Button, switch, checkbox, radio button, slider, progress, spinner | Yes |
| Disabled state | `enabled` on any part or group |
| Filter chips | `chips` |
| Segmented buttons, tabs, navigation bar | Yes; `nav_symbols` floats it, with a symbol over each name |
| Full-screen dialog | `close` and `confirm`, a cross and a tick |
| List item with trailing text | `Item::value` |
| Navigation drawer | `drawer`, from a button; it scrolls, and is swiped out and away |
| Badge | On the navigation bar |
| Persistent bottom bar, such as a small player | `dock`, a drawing above the navigation bar |
| Swipe on a custom view | `Drawing::swipe` |
| Drawing with a finger (`onTouchEvent`) | `Drawing::touch` and `lifted` |
| Slider's end of touch | `released` |
| Floating action button | `floating`, with a word; `round`, round buttons with a symbol |
| Snackbar | `snackbar`; the application takes it away |
| Divider | `divider` |
| Scroll indicator | Yes; it cannot be dragged |
| Swipe to dismiss | `Item::dismiss` |
| Swipe between tabs | Yes |
| Lists and grids that make only what shows | `list`, `tiles` |
| Dialog, menu | Yes; a menu comes up from the bottom, as a sheet. `popup` drops a short one from the top right (`more`, the three dots) or `under` a row |
| Drop-down, search bar | `dropdown`, a row whose choices drop from it; `search`, a field with a way to clear it |
| Two panes | `panes`, side by side from 600 units wide |
| Date and time pickers | Stepped with `date` and `time`; `calendar` (`calendar_from` for weeks from Sunday) and `clock`, grids to choose from; `dial`, clock faces |
| Icon buttons and tooltips | `icon`, whose name shows while a finger rests on it; `tip` on any part |
| Text of several styles | `rich`, with links and pictures |
| Bottom sheet | `sheet`, of any parts |
| Pull to refresh | `refresh` |
| Drag to reorder | `reorderable` |
| Text field | One line, several lines, password; `field` and `text_area` have a cursor a tap moves, and select a word under a resting finger; `keyboard` asks for numbers, email, search or send; `submit` answers Enter; selected text has handles and can be cut and copied |
| Ripple and overscroll stretch | On what is pressed, and at the ends of a page |
| Larger text, high contrast | Chosen under Display settings; applications do nothing |
| String resources | `language` with `Words`, for the system's own words only; set it before adding parts |

## Missing

1. **Screen reader**: descriptions read aloud need speech, which the system lacks.
2. **Languages**: an application translates its own words itself, and the keyboard is English only.
   Right-to-left and scripts beyond Latin need text shaping and fonts.
3. **GPU drawing**, on the roadmap for 0.10.

## Not yet seen on screen

Some of what is above has not been tried on screen. [ROADMAP.md](ROADMAP.md#known-issues-and-where-to-carry-on)
lists what to try.
