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
| Date and time pickers | Stepped with `date` and `time`; `calendar` and `clock`, grids to choose from |
| Icon buttons and tooltips | `icon`; its name shows while a finger rests on it |
| Text of several styles | `rich`, with links |
| Bottom sheet | `sheet`, of any parts |
| Pull to refresh | `refresh` |
| Drag to reorder | `reorderable` |
| Text field | One line, several lines, password; `field` and `text_area` have a cursor a tap moves, and select a word under a resting finger; `keyboard` asks for numbers or email |

## Missing

In the order worth doing them:

1. **Text editing**: handles to see where a selection is dragged from; it is stretched by
   dragging from either end. `input`, `editor` and the field of a dialog still type at the end only.
2. **Accessibility**: descriptions for a screen reader, larger text, high contrast.
3. **Languages**: translated strings, right-to-left, scripts beyond those of the fonts.
4. **Motion**: ripples, rows of a long `list` that follow the finger, stretch at the end of a
   list, the list scrolling while a row is dragged to reorder.
5. **Parts**: a clock face, tooltips on anything but `icon` buttons, pictures within rich text.
6. **GPU drawing**, on the roadmap for 0.10.
