# Scene speed test

Throwaway test for [#244](https://github.com/tommyri/sideband/issues/244). How large can
an app's scene be before it stutters, also while someone shares a screen?

**In short:** 1,000 shapes, all moving, with 20 people on top, held 60 pictures a second
on one Mac, with and without a shared screen. Draw scenes as SVG and keep the limit at
1,000 shapes. Nothing in a scene can be in front of a shared screen.

## Results · 28 December 2026

MacBook with an M4 Pro, macOS 27, a release build and a 1440 × 900 window at double
resolution. The scene has large see-through shapes, small ones and text. Of the 20
people, five glow as if they talk. Pictures a second in two runs:

| Scene | SVG | Canvas | SVG, screen shared | Canvas, screen shared |
|---|---|---|---|---|
| 400 shapes, all move | 60, 57 | 60, 59 | 60, 60 | 54, 60 |
| 1,000 shapes, all move | 60, 60 | 60, 60 | 60, 60 | 60, 60 |
| 2,500 shapes, all move | 57, 59 | 60, 60 | 56, 58 | 60, 60 |

The shared screen itself showed 60 pictures a second in the 1,000 and 2,500 rows.

| | SVG | Canvas |
|---|---|---|
| Drawing a new scene of 1,000 shapes | 6 ms | 1 to 2 ms |
| Drawing a new scene of 5,000 shapes | 30 ms | 7 ms |
| Scrolling 12 cards of 1,000 shapes | 60 a second | 60 a second |

- **SVG is fast enough, so use it.** Every shape stays a real element, so pressing,
  keyboard focus and names work without a second layer. Canvas only wins above 1,000.
- **There were dips to between 51 and 57 a second,** also with an empty scene and with
  light ones, but never with 1,000 shapes all moving. The Mac was compiling other
  work, which is the likely reason. It isn't proven. A third run repeated the light
  scenes, and most rounds held 60.

## What a shared screen means for a scene

Sideband shows a shared screen in a native surface above the page
([why](../../docs/plan/notes/embedded-viewer.md#decision-approved-15-december-2026)). In a scene that means:

- **It covers everything behind it,** people too. Keep seats and people clear of it.
- It's always an upright rectangle. It can't be tilted, rounded or see-through.
- It should stay still. Moving it wasn't tested.
- Menus over it hide the picture while they're open, as in the voice room today.

## Not tested

- **Windows and Linux.** Both draw pages with another engine.
- A slower Mac, or one without other work running.
- Real screen capture and the network. The pictures were made by the test, then
  encoded and decoded on the same Mac.
- An app sending its scene. The page made the shapes itself. The
  [isolation test](../app-isolation/README.md#results--22-december-2026) covers that part, up to 400 shapes.

## Run it

It takes about 70 seconds and shows a window on top of everything. Keep it visible.

```sh
cp experiments/app-scenes/scene_speed.* apps/desktop/src-tauri/examples/
cargo build --locked --release -p socialspeak-desktop --example scene_speed
target/release/examples/scene_speed | python3 experiments/app-scenes/show.py
rm apps/desktop/src-tauri/examples/scene_speed.*
```

Add `few` after `scene_speed` to repeat only the light scenes under a shared screen.
