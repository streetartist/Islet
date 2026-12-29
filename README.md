<div align="center">
  <img src="docs/assets/islet.svg" width="108" alt="" />
  <h1>Islet</h1>
  <p><strong>A native UI framework for Rust. Widgets, typography and shaders in one tree.</strong></p>
  <p>English · <a href="README.zh-CN.md">简体中文</a></p>
  <p><a href="https://streetartist.github.io/Islet/en/">Website</a> · <a href="https://streetartist.github.io/Islet/en/guide/">Documentation</a> · <a href="https://streetartist.github.io/Islet/en/tutorial/">Tutorial</a> · <a href="https://streetartist.github.io/Islet/en/examples/">Examples</a> · <a href="https://streetartist.github.io/Islet/en/api/">API</a></p>
</div>

Islet is a native UI framework for Rust, designed for cross-platform applications. Start with a button. Give it a highlight that follows the pointer while keeping its keyboard focus and click handler. In the same window, text can flow around a curved path and a long list can build just the rows near the viewport.

![Gallery showing a sunset shader next to its theme controls](docs/assets/gallery.png)

*An actual Gallery window. Drag the sun, change the theme or jump to the 100,000th palette to see the preview respond.*

Try the [live demos](https://streetartist.github.io/Islet/en/#lab) before installing anything. Drag the sun, flow text around a butterfly or jump to palette 100,000. The demos use selected Islet core algorithms compiled to WebAssembly, with the browser drawing the results. Read [how it works](https://streetartist.github.io/Islet/en/guide/browser/).

## Run your first window

**Platform support in 1.0.** The first native backend runs on Windows 10 and 11 (x64). See the [platform matrix](https://streetartist.github.io/Islet/en/guide/platforms/) for core portability checks and plans for more native backends.

Install [stable Rust for MSVC](https://rustup.rs/), the [Visual Studio Desktop development with C++ tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) and a Windows SDK. Run these commands in PowerShell.

```powershell
git clone https://github.com/streetartist/Islet.git
cd Islet
cargo run --locked --release -p islet-starter
```

Click **打开预览** (Open preview), then edit the title in the main window. Both views update. Click again to focus the existing preview. The first build downloads the dependencies pinned in `Cargo.lock`.

For a smaller starting point, replace [starter/src/main.rs](starter/src/main.rs) with this program and repeat the last command.

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Islet").size(360., 220.).run(|cx| {
        let count = cx.state("count", || 0u32);
        col![
            text(format!("{} notes", count.get())).heading(),
            cx.button("Add a note", move || count.update(|n| *n += 1)),
        ].gap(16.).padding(24.)
    })?;
    Ok(())
}
```

`cx.state` keeps the value under a key local to the component. `get` subscribes the view to changes. The button calls `update` to change the value and request a refresh. Give repeated rows stable `.key(id)` values when they can move.

## Build a palette editor

Follow the [four lessons](https://streetartist.github.io/Islet/en/tutorial/) from the first color swatch to an RGB mixer with a live second window. Each step is an independent program. Start with the first one or run the finished editor.

```sh
cargo run --locked --release -p islet-starter --example palette
cargo run --locked --release -p islet-starter --example polish
```

[First swatch](starter/examples/palette.rs) · [Sliders](starter/examples/mix.rs) · [Preview](starter/examples/preview.rs) · [Copy and reset](starter/examples/polish.rs)

## Explore by task

| Task | Example | Try this |
| --- | --- | --- |
| Input and state | [counter](islet-ui/examples/counter.rs) | Type a name, click the counter and switch `Theme::dark()` to `Theme::light()` in the source. |
| Controls and materials | [gallery](islet-ui/examples/gallery/view.rs) | Jump to the last palette. See how the [HLSL](islet-ui/examples/gallery/lagoon.hlsl) reads its parameters. |
| Multiple windows | [desk](islet-ui/examples/desk.rs) | Open two previews, change the theme and close the windows in a different order. |
| Text and motion | [studio](islet-ui/examples/studio/specimen.rs) | Drag the shape and watch the neighboring lines reflow. |
| Local measurements | [performance](islet-ui/examples/performance.rs) | Change the row height and compare the number of built rows with the CPU cost. |

To see typography and motion, run

```powershell
cargo run --locked --release -p islet-ui --example studio
```

Replace `studio` with any example name in the table. The example applications currently use mostly Chinese UI labels.

### Run the homepage examples locally

[Islet Lab](web-demo/examples/lab.rs) puts the three [Rust views](web-demo/src/native.rs) from the homepage in one resizable window. Try [text flow](https://streetartist.github.io/Islet/en/#tab-flow) in the browser, then run the same experiment with native text and change the gap around the butterfly.

```powershell
cargo run --locked --release -p islet-web-demo --example lab
```

Append `-- --zh` to open the window in Chinese. The [demo guide](https://streetartist.github.io/Islet/en/guide/browser/) explains how to change the outline and export snapshots.

## Add Islet to an existing app

Islet ships as source. Place your application next to `islet-ui` and add a local dependency to your application's `Cargo.toml`.

```toml
[dependencies]
islet-ui = { path = "../islet-ui" }
```

- **Components.** Ordinary Rust functions, `Scope` and `Signal` own state. Taffy powers Flex and Grid. Override a theme anywhere in the tree.
- **Typography.** Prepare a paragraph once and reuse shaped clusters as the width changes. `RichText` supports spans, links, embedded objects and path exclusions.
- **Drawing.** `Scene` records drawing and interaction. The Windows backend uses DirectWrite, Direct2D and DirectComposition. Materials run via D3D11.
- **Input.** The Windows EDIT control handles single-line entry. AccessKit publishes accessibility semantics. Custom controls supply roles, labels and actions.

## Measure and verify

On one Core Ultra 9 285H release build, reflowing a prepared paragraph of 2,072 Unicode scalars took a median 5.5 µs as its width changed. The final viewport in the 100,000-row example built 19 rows. These timings cover CPU work only and exclude GPU execution and display. Read the [raw measurements](docs/benchmarks.txt) or reproduce them locally.

```powershell
cargo run --locked --release -p islet-ui --example performance
cargo test --locked --release -p islet-ui --all-targets
cargo doc --locked --no-deps -p islet-ui --open
```

See the [framework guide](islet-ui/README.md), [benchmark method](https://streetartist.github.io/Islet/en/guide/performance/) and [website source](website/README.md). The [searchable API](https://streetartist.github.io/Islet/en/api/) links each declaration to the code that implements it.

## Scope and contributions

Keep your application state, layout and view functions separate from the window entry point. Platform integration currently lives in `islet_ui::win`. The rich text engine provides display and layout. Applications own document editing, persistence and undo history.

Issues and focused changes are welcome. Include a minimal example, OS version, scaling and expected behavior. For rendering issues, include a screenshot and hardware acceleration setting. See [Contributing](CONTRIBUTING.md).

Distributed under the [MIT license](LICENSE). Keep the original notice and [third-party notices](islet-ui/NOTICES.txt) with redistributed copies.
