---
title: "Your first swatch"
description: "Start with a color and a label. In four lessons you’ll have a working RGB mixer with clipboard support and a live preview window."
keywords: "col! flex padding radius color"
---

## Set up your workspace

Follow the [quick start](../../guide/start/) to get the source. Keep `starter/examples` as a set of checkpoints. Make your own changes in `starter/src/main.rs`.

You can run the finished version of any lesson before writing code. From the repository root, launch the first checkpoint.

```powershell
cargo run --locked --release -p islet-starter --example palette
```

<figure><img src="../../../examples/palette.webp" alt="A fixed-size window. The blue swatch fills the space between the title and the hex value." width="400" height="280" loading="lazy" /><figcaption>A fixed-size window. The blue swatch fills the space between the title and the hex value.</figcaption></figure>

## Divide the view into three rows

Start with the elements that have a natural height. The title follows the font. The hex value takes one line. Give the swatch all remaining vertical space. Each has a place in `col!`.

- `text("Cobalt").heading()` uses the heading style from the theme. Changing themes will update the type size.
- `card()` supplies a surface. `rgb(0x2864F0)` gives it an opaque color. `flex(1.)` lets it take the remaining height.
- `text("#2864F0").code()` displays a literal value in a monospaced font. In the next lesson the RGB controls will generate this value.

Set `padding(22.)` on the column to put 22 logical pixels around its content. `gap(14.)` separates adjacent items. The column now owns the spacing, so no child needs to know its position.

## Run your version

[Open `starter/examples/palette.rs` on GitHub](https://github.com/streetartist/Islet/blob/main/starter/examples/palette.rs)

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Palette").size(400., 280.).run(view)?;
    Ok(())
}

fn view(_cx: &mut Scope<'_>) -> Widget {
    col![
        text("Cobalt").heading(),
        card().background(rgb(0x2864F0)).radius(12.).flex(1.),
        text("#2864F0").code(),
    ]
    .padding(22.)
    .gap(14.)
}
```

Put that program in `starter/src/main.rs`. Use the following command for your own version throughout the tutorial.

```powershell
cargo run --locked --release -p islet-starter
```

Window creation and the event loop live in `main`. The `view` function returns a tree of widgets. We call its context `_cx` because this version has no state or input yet.

## Check the layout

Change the second argument in `size(400., 280.)` to `380.`. Predict which row will grow, then run the app. The swatch should gain 100 logical pixels. The text keeps its original height. Try `radius(0.)` on the card to give just the swatch square corners.

If the window ignores your edits, check whether the command still includes `--example palette`. That option always runs the checkpoint. If the swatch disappears, check that the empty card has either `flex(1.)` or an explicit height.

The next lesson addresses a common bug. A user changes the red channel, but the hex label still shows the old color. We’ll derive both from the same three numbers.
