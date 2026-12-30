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
| Segmented buttons, tabs, navigation bar | Yes |
| Navigation drawer | `drawer`, from a button; it scrolls, and is swiped out and away |
| Badge | On the navigation bar |
| Floating action button | `floating`, with a word rather than an icon |
| Snackbar | `snackbar`; the application takes it away |
| Divider | `divider` |
| Scroll indicator | Yes; it cannot be dragged |
| Swipe to dismiss | `Item::dismiss` |
| Swipe between tabs | Yes |
| Lists and grids that make only what shows | `list`, `tiles` |
| Dialog, menu | Yes; a menu comes up from the bottom, as a sheet |
| Drop-down, search bar | `dropdown`, which opens in place; `search`, a field with a way to clear it |
| Two panes | `panes`, side by side from 600 units wide |
| Date and time pickers | Stepped with `date` and `time`; `calendar` and `clock`, grids to choose from; `dial`, clock faces |
| Icon buttons and tooltips | `icon`; its name shows while a finger rests on it |
| Text of several styles | `rich`, with links |
| Bottom sheet | `sheet`, of any parts |
| Pull to refresh | `refresh` |
| Drag to reorder | `reorderable` |
| Text field | One line, several lines, password; `field` and `text_area` have a cursor a tap moves, and select a word under a resting finger; `keyboard` asks for numbers or email |

## Missing

1. **Text editing**: nothing for `field`, `text_area` or `Dialog::field`. The deprecated
   `input`, `editor` and `Dialog::input` type at the end only.
2. **Accessibility**: descriptions for a screen reader, which needs speech the system lacks.
   Larger text and high contrast are chosen under Display settings.
3. **Languages**: `words` gives the system's own words in another language. Right-to-left and
   scripts beyond Latin need text shaping and fonts.
4. **GPU drawing**, on the roadmap for 0.10.
