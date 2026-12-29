---
title: "Copy, reset and keyboard use"
description: "Finish the tool with clipboard feedback, a reset action and a compact layout. Test the entire workflow with just a keyboard."
keywords: "copy keyboard reset theme RGB"
---

## Run the finished tool

```powershell
cargo run --locked --release -p islet-starter --example polish
```

<figure><img src="../../../examples/polish.webp" alt="Copy is the primary action. Reset and Preview use a secondary style. A status line explains the result." width="454" height="480" loading="lazy" /><figcaption>Copy is the primary action. Reset and Preview use a secondary style. A status line explains the result.</figcaption></figure>

To continue from your own code, keep `Mixer`, `channel` and `preview`. Replace `main` and `view` and add the `secondary` helper. The complete file is below.

[Open `starter/examples/polish.rs` on GitHub](https://github.com/streetartist/Islet/blob/main/starter/examples/polish.rs)

<details>
<summary>Show the complete main.rs</summary>

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Palette")
        .size(454., 480.)
        .resizable(350., 440.)
        .run(view)?;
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
    let hex = m.hex();
    let result = cx.state("copy-result", || None::<(String, bool)>);
    let title = cx.selectable("hex", hex.clone()).heading();
    let message = match result.get() {
        Some((value, true)) if value == hex => format!("Copied {hex}"),
        Some((value, false)) if value == hex => "Select the value and press Ctrl+C".into(),
        _ => "Drag a slider or use the arrow keys.".into(),
    };
    let copy = cx.button("Copy", move || {
        result.set(Some((hex.clone(), win::copy_text(&hex))));
    });
    let reset = m.clone();
    let reset_button = cx.button("Reset", move || {
        reset.r.set(40.);
        reset.g.set(100.);
        reset.b.set(240.);
    });
    let inset = if cx.below(390.) { 14. } else { 22. };

    col![
        title,
        card().background(m.color()).radius(12.).flex(1.),
        channel(cx, "Red", &m.r),
        channel(cx, "Green", &m.g),
        channel(cx, "Blue", &m.b),
        row![
            copy.flex(1.),
            secondary(reset_button),
            secondary(preview(cx, m)),
        ]
        .gap(8.),
        text(message).caption().secondary(),
    ]
    .padding(inset)
    .gap(10.)
}

fn secondary(button: Widget) -> Widget {
    button.flex(1.).background(rgb(0xE3E8F5)).ink(rgb(0x233250))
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

## Keep feedback tied to the right value

`win::copy_text` returns a boolean. Announce success only if it returns `true`. If it fails, the selectable label still lets users copy with Ctrl+C. The platform-specific call lives in one callback so you can change the clipboard integration independently.

Consider storing a single `copied: bool`. Click Copy, then drag a slider. That flag would still tell the user the new color was copied. The finished version remembers both the attempted hex value and the outcome. It displays feedback only for the matching color. The view reads the current value, and the click performs the write.

## Give the primary action priority

All three actions start with `cx.button`. The `secondary` helper only changes appearance, keeping the built-in focus, keyboard and click behavior. Each button gets `flex(1.)`, so the row divides available space equally. If you add dark mode, replace the light color constants with [theme tokens](../../guide/themes/).

The minimum window size is 350 × 440. When `cx.below(390.)` is true, the padding shrinks from 22 to 14, leaving 16 more logical pixels for content. The swatch still takes the remaining height.

## Test the entire workflow

1. Resize to the minimum size. Check that the three channel values remain visible.
2. Tab to Red and use the arrow keys. Each step changes the value by one. The hex label and the preview should agree.
3. Activate Copy with the keyboard. Paste into a scratch text field and compare it to the hex value you saw.
4. Change another channel. The previous success message should disappear. Activate Reset and check for `#2864F0`.
5. Open Preview and close the main window. Preview still owns the cloned signals. Closing the last window exits the app.

## Exercise and solution

Add a “Swap red and blue” action. First predict what would happen if you called `r.set(b.get())` followed by `b.set(r.get())`.

<details>
<summary>Show a solution</summary>

The first assignment overwrites red. Save its previous value before changing either channel. Add this helper outside `view` and put `swap(cx, m.r.clone(), m.b.clone())` in a menu or extra row.

```rust
use islet_ui::*;

fn swap(cx: &Scope<'_>, r: Signal<f32>, b: Signal<f32>) -> Widget {
    cx.button("Swap red and blue", move || {
        let old_red = r.get();
        r.set(b.get());
        b.set(old_red);
    })
}
```

The initial color becomes `#F06428`. Swap again to return to `#2864F0`.

</details>

Read [components and state](../../guide/state/) for cleanup rules, or try a [virtual list](../../guide/lists/) to keep a history of swatches.
