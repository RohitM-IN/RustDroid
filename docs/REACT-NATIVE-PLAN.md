# React Native plan

The aim is to support React Native applications, with [Craby](https://github.com/leegeunhyeok/craby)
for native modules in Rust. It is not scheduled. What is scheduled is making the UI and SDK sound,
in a shape that React Native's renderer, Fabric, can later use.

## What Fabric needs from a platform

Fabric keeps a tree of components, lays it out in C++ with Yoga (flexbox), compares it with the
tree on screen, and tells the platform what changed: create, update, insert, remove and delete a
view. See [render, commit and mount](https://reactnative.dev/architecture/render-pipeline).

| Fabric needs | `rd_sdk` today |
|---|---|
| Views nested in a tree | `Page` holds a tree, laid out with flexbox |
| Each view drawn at the position it is given | `Layout` takes positions from flexbox, and cannot be given them |
| Views kept between changes, each with an identity | The page is made afresh; a node is known by its kind and how many of it come before |
| A few general views (`View`, `Text`, `Image`, text input, scroll view) | One kind of block for each finished part |
| Text measured by the platform | `Measure` gives the width of a line |
| Events sent back from the view touched | A touch gives a message or the place of a block |

## Making the UI and SDK ready

These are worth doing for Rust applications too. Applications keep the `Page` builder throughout.

| Step | Work | Done when |
|---|---|---|
| 1 | Done, not yet checked on screen: a tree of nodes under `Page`, with identity, kind, style and children | Every block is built as nodes, and screens look as before |
| 2 | Done, not yet checked on screen: flexbox layout of that tree, using a library such as [Taffy](https://github.com/DioxusLabs/taffy) | Rows, columns, nesting and cards work |
| 3 | Done for the parts so far, not yet checked on screen: drawing, touch and scrolling that walk the tree | Positions are decided in one place only |
| 4 | Done, not yet checked on screen: general view, text and scroll nodes; headers, notes and paragraphs are one text node; steppers, segments, breadcrumbs, calendars and drop-downs are made of these. Rows, buttons and sliders stay kinds of their own, as what others are made of | A new part needs no change to layout, drawing and touch |
| 5 | Done, not yet run: `rd_sdk::view` takes the five changes for boxes, text, images, one-line inputs and scroll boxes, placed by its caller, and measures text | Something other than `Page` can drive a screen |

## Supporting React Native and Craby

| Phase | Work | Done when |
|---|---|---|
| 0 | Check that Hermes and React Native's C++ core build for Linux musl (x86-64, then ARM64), and measure build space and package size | A written go or no-go |
| 1 | Build Hermes, embed it in a Rust application and package it | A packaged application runs a JavaScript bundle |
| 2 | JSI, the module registry and the event loop, without UI | JavaScript calls a C++ module |
| 3 | Build a `crabygen` module for this system, and add it to Craby's build step | JavaScript calls a Rust function through Craby's bindings |
| 4 | Craby modules for system APIs, under the existing permissions | A denied permission is refused from JavaScript |
| 5 | Connect Fabric to the node tree, drawing and touch | `View`, `Text` and `Pressable` work |
| 6 | Packaging and developer tools | A new React Native project installs and starts |

## Risks

- Craby supports iOS and Android only, so phase 3 may need a fork or a change sent to them.
- Building Hermes and React Native's C++ code needs much disk space. Phase 0 settles how much.
- Most "done when" tests need the system to run.
