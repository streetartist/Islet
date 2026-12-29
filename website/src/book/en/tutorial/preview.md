---
title: "Open a live preview"
description: "Add a second window with its own layout and focus. Both windows observe the same color as you drag the sliders."
keywords: "window open_once clone Signal 窗口"
---

## Try opening it twice

```powershell
cargo run --locked --release -p islet-starter --example preview
```

<figure><img src="../../../examples/preview.webp" alt="The mixer now has a Preview button. Keep using the sliders in the main window after opening the preview." width="420" height="456" loading="lazy" /><figcaption>The mixer now has a Preview button. Keep using the sliders in the main window after opening the preview.</figcaption></figure>

Click **Preview**, then drag Red. The second window changes with it. Click Preview a second time to bring the existing window to the front. Close it, change green, then reopen it. The new window starts with the latest color.

## Group the channels into a model

The previous lesson used three separate variables. The callback now needs to pass all three around together. A small, cloneable `Mixer` groups their handles.

```rust
use islet_ui::*;

#[derive(Clone)]
struct Mixer {
    r: Signal<f32>,
    g: Signal<f32>,
    b: Signal<f32>,
}

impl Mixer {
    fn bind(cx: &mut Scope<'_>) -> Self {
        Self {
            r: cx.state("red", || 40.0),
            g: cx.state("green", || 100.0),
            b: cx.state("blue", || 240.0),
        }
    }

    fn color(&self) -> Color {
        Color(self.r.get() as u8, self.g.get() as u8, self.b.get() as u8, 255)
    }

    fn hex(&self) -> String {
        let Color(r, g, b, _) = self.color();
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}
```

You can call `bind` each time the main view runs. `cx.state` retrieves the stored signals from the main window’s component scope using the same three keys. Cloning `Mixer` clones the `Signal` handles. Both windows read the current value by calling `color()`.

> Capture `let value = mixer.color();` on click and the preview will show a snapshot. Pass `mixer.clone()` into the view and call `live.color()` there to subscribe to changes.

## Give the preview a lifetime

Obtain `cx.window()` while building the main view. On each click, clone the model for the new window, then call `open_once`. There are two nested `move` closures.

- The button owns the outer closure. It must still have its window handle and model the next time someone clicks.
- The preview owns the inner closure. Its own `Scope` manages the selectable hex value and its focus.

The key `"proof"` identifies a unique preview. To compare several frozen swatches, use `open` and capture the `Color` at the time of the click. Give those windows separate identities.

[Open `starter/examples/preview.rs` on GitHub](https://github.com/streetartist/Islet/blob/main/starter/examples/preview.rs)

<details>
<summary>Show the complete main.rs</summary>

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Palette").size(420., 456.).run(view)?;
    Ok(())
}

#[derive(Clone)]
struct Mixer {
    r: Signal<f32>,
    g: Signal<f32>,
    b: Signal<f32>,
}

impl Mixer {
    fn bind(cx: &mut Scope<'_>) -> Self {
        Self {
            r: cx.state("red", || 40.0),
            g: cx.state("green", || 100.0),
            b: cx.state("blue", || 240.0),
        }
    }

    fn color(&self) -> Color {
        Color(
            self.r.get() as u8,
            self.g.get() as u8,
            self.b.get() as u8,
            255,
        )
    }

    fn hex(&self) -> String {
        let Color(r, g, b, _) = self.color();
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

fn view(cx: &mut Scope<'_>) -> Widget {
    let m = Mixer::bind(cx);
    col![
        cx.selectable("hex", m.hex()).heading(),
        card().background(m.color()).radius(12.).flex(1.),
        channel(cx, "Red", &m.r),
        channel(cx, "Green", &m.g),
        channel(cx, "Blue", &m.b),
        preview(cx, m),
    ]
    .padding(22.)
    .gap(12.)
}

fn channel(cx: &Scope<'_>, label: &str, value: &Signal<f32>) -> Widget {
    row![
        text(label).width(62.),
        cx.slider(label, value, 0.0..=255.0, 1.).flex(1.),
        text(format!("{:3.0}", value.get())).code().width(38.),
    ]
    .gap(10.)
    .align(Cross::Center)
}

fn preview(cx: &Scope<'_>, mixer: Mixer) -> Widget {
    let windows = cx.window();
    cx.button("Preview", move || {
        let live = mixer.clone();
        windows.open_once("proof", window("Proof").size(340., 245.), move |cx| {
            col![
                card().flex(1.).background(live.color()),
                cx.selectable("hex", live.hex()).code(),
            ]
            .padding(18.)
            .gap(12.)
        });
    })
}
```

</details>

## Check what is shared

| Action | Expected result |
| --- | --- |
| Drag Blue in the main window | The preview swatch and hex value update together. |
| Select the hex value in the preview | The main window keeps its own selection. |
| Click Preview three times | You still have one preview. |
| Close and reopen the preview | The new window shows the current value. |

If Rust says it cannot move `mixer` out of an `Fn` closure, move the `clone()` back inside the click callback. If the preview only shows the starting color, check for a second call to `Mixer::bind` in the preview. Matching keys share state only inside the same scope.
