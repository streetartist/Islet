---
title: "Test and ship"
description: "Test logic, compare rendered frames and verify real input separately. Finish by running a release build on a clean machine."
keywords: "test CI delivery release debug screenshot inspector 快照 测试 发布 调试 检查器 导出"
---

## Begin with a state transition

Append this test to `starter/src/main.rs`. It isolates the button’s update from the window and checks that a cloned handle still refers to the same value.

```rust
#[test]
fn reset_updates_the_view_model() {
    let count = islet_ui::Signal::new(0u32);
    let reset = count.clone();
    count.update(|n| *n += 1);
    assert_eq!(reset.get(), 1);
    reset.set(0);
    assert_eq!(count.get(), 0);
}
```

```powershell
cargo test --locked --release -p islet-starter reset_updates_the_view_model
```

Replace `count.clone()` temporarily with `islet_ui::Signal::new(0u32)` and the first assertion will fail. Undo that change. As the behavior grows, extract the real update into a function and test that function.

## Save an offscreen snapshot

Save this program as `starter/examples/receipt.rs` and run it from the repository root. It renders the same card twice in software. Keep the inputs, font environment, themes and scale constant across builds.

```rust
use islet_ui::{win::window, *};

fn receipt(_: &mut Scope<'_>) -> Widget {
    col![
        text("Receipt").heading(),
        text("Prints  ·  3"),
        text("Total  ·  $24").bold(),
    ].gap(12.).padding(24.)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    for (file, theme) in [("day.png", Theme::light()), ("night.png", Theme::dark())] {
        window("Receipt").size(340., 210.)
            .hardware(false)
            .theme(theme)
            .snapshot(file, 1.5, receipt)?;
    }
    Ok(())
}
```

```powershell
cargo run --locked --release -p islet-starter --example receipt
```

Inspect text, margins, color and clipping in `day.png` and `night.png`. Repeat with `1.0` in place of `1.5`. A snapshot renders once. It does not wait for a network response, background job or input method. Supply prepared data and keep wall-clock time and randomness out of the image.

The website’s [snapshot tool](https://github.com/streetartist/Islet/blob/main/web-demo/examples/render-guides.rs) imports the actual view functions from the lessons to keep the code and images together.

## Exercise native input

1. Run `cargo run --locked --release -p islet-ui --example gallery`. Press Ctrl+Shift+F12, move the pointer to inspect hit regions, then press the shortcut again.
2. Use the [keyboard checklist](../access/) to check focus, popup menus and accessible names. Move the window to a display at a different scale and test the pointer targets.
3. Run the full suite. Host and GPU tests require a desktop environment. [material.rs](https://github.com/streetartist/Islet/blob/main/web-demo/tests/material.rs) compares runtime and precompiled versions of the same material.

```powershell
cargo test --locked --release --workspace --all-targets
cargo run --locked --release -p islet-web-demo --example render-guides -- target/guide-images
```

## Prepare a release

Build with `cargo build --locked --release -p islet-starter`. The default output is `target/release/islet-starter.exe`. Use the corresponding directory if you set `CARGO_TARGET_DIR`. Account for fonts, images and external files in the package.

On a test machine without development tools, launch the program from several working directories. Check resource loading, permissions, DPI, graphics fallback and exit behavior. Review the [MIT license](https://github.com/streetartist/Islet/blob/main/LICENSE), [dependency notices](https://github.com/streetartist/Islet/blob/main/islet-ui/NOTICES.txt) and distribution terms for any assets you add.
