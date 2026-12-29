---
title: "Wire up the sliders"
description: "Use one row design for all three channels. Store just red, green and blue, then derive the swatch and the hex label from them."
keywords: "slider state Signal RGB"
---

## Try the checkpoint

```powershell
cargo run --locked --release -p islet-starter --example mix
```

<figure><img src="../../../examples/mix.webp" alt="Red, green and blue start at 40, 100 and 240. The heading shows the same color in hexadecimal." width="420" height="408" loading="lazy" /><figcaption>Red, green and blue start at 40, 100 and 240. The heading shows the same color in hexadecimal.</figcaption></figure>

## Replace a constant with a signal

Rename `_cx` to `cx` and increase the window height to 408. Give each channel its own key. The slider and its label will read the same signal. A slider works with `f32` values, so we use a step of one to keep every position on a whole number.

```rust
use islet_ui::*;

fn red_channel(cx: &mut Scope<'_>) -> Widget {
    let red = cx.state("red", || 40.0f32);
    cx.slider("Red", &red, 0.0..=255.0, 1.)
}
```

Put this function outside `view` and temporarily replace the hex label with `red_channel(cx)`. Drag and release. The thumb should stay at its new position. Remove this experiment before wiring up all three rows.

## Reuse one control row

```rust
use islet_ui::*;

fn channel(cx: &Scope<'_>, label: &str, value: &Signal<f32>) -> Widget {
    row![
        text(label).width(62.),
        cx.slider(label, value, 0.0..=255.0, 1.).flex(1.),
        text(format!("{:3.0}", value.get())).code().width(38.),
    ]
    .gap(10.)
    .align(Cross::Center)
}
```

The helper borrows a scope and an existing signal. It owns no state, so a plain function is enough. A fixed label width and a fixed number width leave the rest of the row to the slider. Its track stays put as the number grows from 9 to 100.

## Derive the hex label

Call `cx.state` three times in `view`. Read the values with `get`, convert each to `u8` and add 255 for an opaque alpha channel. The format specifier `{:02X}` gives each channel two uppercase hexadecimal digits. There is no fourth signal for a hex string to keep in sync.

[Open `starter/examples/mix.rs` on GitHub](https://github.com/streetartist/Islet/blob/main/starter/examples/mix.rs)

<details>
<summary>Show the complete main.rs</summary>

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Palette").size(420., 408.).run(view)?;
    Ok(())
}

fn view(cx: &mut Scope<'_>) -> Widget {
    let r = cx.state("red", || 40.0f32);
    let g = cx.state("green", || 100.0f32);
    let b = cx.state("blue", || 240.0f32);
    let color = Color(r.get() as u8, g.get() as u8, b.get() as u8, 255);
    let hex = format!("#{:02X}{:02X}{:02X}", color.0, color.1, color.2);

    col![
        cx.selectable("hex", hex).heading(),
        card().background(color).radius(12.).flex(1.),
        channel(cx, "Red", &r),
        channel(cx, "Green", &g),
        channel(cx, "Blue", &b),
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
```

</details>

Run `cargo run --locked --release -p islet-starter`. Move red to 0 and blue to 255. Leave green at 100. The heading should read `#0064FF`. You can select and copy the heading.

## Diagnose two common mistakes

**All three sliders move together.** Check the keys passed to `cx.state`. Use `"red"`, `"green"` and `"blue"`. A repeated key in the same scope retrieves the same state.

**The hex label is too short.** Move all three channels to zero. If you see `#000`, you likely used `{:X}`. Restore `{:02X}` and check for `#000000`.

Change `.gap(10.)` to `.gap(16.)` and all three rows will update. Next, two separate windows will observe the same signals.
