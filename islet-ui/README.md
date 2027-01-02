# Islet framework guide

English · [简体中文](README.zh-CN.md) · [Project home](../README.md)

Islet combines retained UI, native input, text layout and direct drawing. The Windows backend uses DirectWrite, Direct2D, DirectComposition and D3D11. Applications can run without a WebView.

## Open a window

Use Windows 10 or 11 on x64, stable Rust for MSVC, Visual Studio Desktop development with C++ and a Windows SDK. From the workspace root, run this example.

```powershell
cargo run --locked --release -p islet-ui --example counter
```

The [counter](examples/counter.rs) adds input and an event handler. This smaller program demonstrates the same state model. Paste it into [starter/src/main.rs](../starter/src/main.rs) and run `cargo run --locked -p islet-starter`.

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Counter").size(380., 240.).run(|cx| {
        let count = cx.state("count", || 0u32);
        col![
            text(format!("Count {}", count.get())).heading(),
            cx.button("Increment", move || count.update(|n| *n += 1)),
        ].gap(16.).padding(24.)
    })?;
    Ok(())
}
```

To use the framework in a sibling crate, add `islet-ui = { path = "../islet-ui" }` to its dependencies. Adjust the path relative to that crate's manifest. The SDK ships with a lockfile.

| Goal | Starting point |
| --- | --- |
| Component state and events | [Counter](examples/counter.rs) |
| Themes, menus, dialogs, sliders and long lists | [Gallery](examples/gallery/view.rs) |
| Share a theme across native windows | [Desk](examples/desk.rs) |
| Flow text around a moving object | [Studio](examples/studio/specimen.rs) |
| Measure layout and command recording | [Performance](examples/performance.rs) |
| Cancel work or recover from errors | [Resource tests](tests/jobs.rs) |

## Components and state

A window takes a view function from `&mut Scope` to `Widget`. The launcher owns the event loop, keyboard focus, background jobs and redraw requests. A plain function can return a subtree. Use `component` when it needs a separate lifetime for state.

- `row!`, `col!` and `stack!` construct elements. Builder forms such as `row().child(...)`, `children`, `maybe` and `when` support data-driven output. Taffy solves Flex and Grid in logical pixels. `cx.constraints()` reports available space. `cx.previous_bounds()` reports the last completed layout.
- `cx.state(key, init)` returns a cloneable `Signal<T>`. `get` reads a clone. `with` borrows for one closure. `peek` reads without subscribing. `set` skips equal values and `update` changes an existing value. `Memo` caches derived values. Use `cx.remember` for retained data that should not trigger redraws by itself.
- A component runs effect cleanup when dependencies change or the component unmounts. Give siblings stable `.key(id)` values. Keep durable edits in the model if a list may recycle a row.
- `cx.button` derives an action identity from its call site. In a loop use `cx.action(id, label, callback)` to give each item its own identity. `cx.handler` exposes lower-level `Interaction` messages.

## Themes and geometry

```rust
use islet_ui::*;
let theme = Theme::light()
    .corner_radius(0.)
    .style("Button", Style::new().radius(6.).min_height(40.))
    .style("Primary", Style::new().background(rgb(0x20543e)))
    .type_scale(1.05);
let submit = button(1u8, "Save").class("Primary").radius(3.).theme(theme);
```

An instance overrides its class, which overrides the control style, then the theme default. The button above uses radius 3. `Window::radius` controls the outside frame. Use `title_bar(false)` for a custom title bar. `Theme::provide` supplies typed tokens to a subtree. Bind a `Signal<Theme>` to more than one window with `bind_theme` to update them together.

## Window management

Run `cargo run --locked -p islet-ui --example window_modes` to try a [native window and a floating strip](examples/window_modes.rs) in one workspace.

* `window("Main")` defaults to `WindowMode::Native`. The anchor determines initial placement. Add `.resizable(320., 240.)` for system resizing, maximizing and snapping with the built-in custom title bar.
* `.mode(WindowMode::Custom)` gives the framework control of placement and sizing. The `popup("Strip")` preset also hides the title bar and taskbar entry and keeps the window on top.
* Configure `.title_bar(...)`, `.taskbar(...)` and `.always_on_top(...)` separately. Use `.passive(true)` for clicks without activation or `.click_through(true)` to let clicks pass through the entire window.

Low-level `Application` implementations set `WindowSpec::min_size` for resizable native windows. Choose an initial size, then use the client bounds and maximized state in `Display::native`. Supply custom title bar regions through `View::caption`. Animated top popups can use `WindowSpec::popup` with `View::stable_top`.

## Multiple windows

Get `let windows = cx.window()` while building the view. Capture the handle in a callback. `windows.open` creates a fresh native window. `open_once("settings", spec, view)` focuses a matching window when one already exists. Reopening after close creates a new identity. Windows have separate component trees, input, animation and focus. Clone a shared signal wherever the data must stay in sync.

| Task | API |
| --- | --- |
| Minimum size | `window("Proof").size(624., 398.).resizable(410., 300.)` |
| Position and stacking | `.anchor(Anchor::Center)` and `.always_on_top(true)` |
| Unsaved changes | Return `false` from `on_close_requested` and call `windows.close()` after confirmation |
| Cleanup | `on_closed` runs once per mounted window |
| Change a window | `set_title`, `maximize`, `restore`, `toggle_maximize`, `minimize`, `focus` |
| Lifetime | Closing the last window exits by default. `close_on_escape(false)` changes Escape behavior. `quit()` exits the app. |

A workspace shares the rendering device and task queue. Set `hardware(false)` on the root window to select software rendering. `Window::snapshot` renders an offscreen PNG. It has no live window and does not start background tasks.

## Input, lists and accessibility

`cx.input` and `cx.entry` support one line of editable text. The Windows EDIT control handles composition and editing. DirectWrite draws the text. `cx.selectable` and `text(...).wrap().selectable(...)` support multi-line selection, arrow keys, Shift extension, Ctrl+A and Ctrl+C.

Standard controls cover buttons, switches, checkboxes, segments, sliders, progress, menus, tooltips and modal dialogs. `Popup::menu` and `Popup::dialog` manage overlays. Escape dismisses overlays first. Tab and Shift+Tab traverse focus. AccessKit exposes controls and visible text to Windows UI Automation. A custom control must supply its role, label and action.

- Use `cx.list` for fixed rows. `cx.list_at` accepts a shared offset. `VirtualList::fixed` exposes the range directly.
- For variable heights, combine `RowHeights` and `VirtualList::indexed`. Preserve a stable row ID when restoring a scroll anchor after sorting or measuring. See [list tests](tests/list.rs).
- `Scene::interact` uses a rectangular area. `interact_path` follows a shape. `Element::indicator` moves between solved child bounds. `matched` follows an identity across layout changes.

## Background work and images

`cx.resource(key, deps, work)` returns `Idle`, `Pending`, `Ready` or `Failed`. Move thread-safe data into the worker. Check cancellation during long loops. Completions for old dependencies or unmounted components are discarded. If you manage your own thread, use `Proxy::send` to wake the UI. Keep I/O outside paint callbacks.

```rust
use islet_ui::*;
fn photo(cx: &mut Scope<'_>) -> Widget {
    match cx.image_resource("cover", "cover.png", 1024) {
        Resource::Ready(img) => picture(&img)
            .size(340., 210.).image_fit(ImageFit::Cover)
            .image_position(0.5, 0.3).radius(14.),
        Resource::Failed(_) => text("Cannot read the cover"),
        _ => text("Loading"),
    }
}
```

On Windows, WIC decodes the first frame. `Image::decode` and `load` preserve dimensions. `decode_thumbnail` and `load_thumbnail` limit the longest edge. Encoded input is limited to 64 MiB and decoded images to 33,554,432 pixels. `Image::rgba` accepts straight RGBA. Select nearest-neighbor sampling for pixel art using `nearest()`.

## Typography and flow

Keep a prepared `Paragraph` alive while changing the width. Rebuild it when text or font changes. Measurement and breaking reuse prepared clusters and break opportunities. Materialize text only for lines you need to display.

```rust
use islet_ui::*;
let p = Paragraph::prepare("Wind moves through the trees.", font(17.).wrap());
let mut layout = p.layout(260.);
let hit = layout.hit_test(pt(42., 10.));
let caret = layout.caret_in(hit.row, hit.byte);
layout.reflow(420.);
```

| Task | API |
| --- | --- |
| Choose a width | `natural_width`, `min_width`, `measure`, `balanced_width` |
| Read shaped clusters | `segments` exposes UTF-8 ranges, type, advance, bidi level and break opportunities |
| Vary the width per line | `flow` or `next_line` with a `LineCursor` |
| Columns and page breaks | `Paragraph::columns`, `InlineLayout::columns`, `balance_columns` and `InlineCursor` |
| Text for each line | `materialize` returns a source range. `display_line` and `display_fragment` handle soft hyphens and zero-width spaces. |
| Hit testing | `ParagraphLayout::hit_test`, `caret_in`, `selection` and `draw` |
| Links and inline objects | `RichText`, `TextSpan`, `inline`, `image`, `link` and `action` |
| Flow around a shape | `Exclusion` accepts rectangles, ellipses and paths. Move a figure with `figure_mut` and avoid narrow lanes with `min_lane`. |

Offsets refer to UTF-8 bytes in `Paragraph::text()`. `WhiteSpace::Normal` collapses whitespace. `PreWrap` retains tabs and line breaks. `WordBreak::KeepAll` reduces breaks inside East Asian text, with emergency cluster breaks when necessary. A page needs room for a line. Scale tall inline objects before retrying a page that cannot advance its cursor.

## Paths, animation and materials

`Path::svg` reads SVG path data. Convert to and from Kurbo's `BezPath` for geometry operations. `MeasuredPath` provides sampling, tangents, nearest points and subpaths. `Scene::text_on_path` places decorative text along a curve. `kinetic_text` transforms clusters. Animate joined scripts as a unit where possible.

`Timeline::spring` handles interruptible motion. `playback` accepts a speed of zero to pause. Combine `Clip`, `Cue`, `Ease` and `Playhead` for keyframes, segments and staggered entrances.

A material implements `float4 shade(float2 uv)` and returns straight sRGB and alpha. Inputs include `time`, `pointer`, `size`, `resolution`, `scale` and four vectors in `params`. See the [contract](support/material_contract.rs) and [landscape shader](examples/gallery/lagoon.hlsl). Use `Shader::new` for trusted application HLSL. Use `uniform` to set slots 0 through 3. Enable `live(60)` for motion or `interactive()` for pointer input.

To precompile a material, add this to `starter/build.rs`.

```rust
#[path = "../islet-ui/support/islet_build.rs"]
mod islet_build;

fn main() {
    islet_build::material("cloud", "src/cloud.hlsl");
}
```

Write `starter/src/cloud.hlsl` and use `islet_ui::material!("cloud", "cloud.hlsl")` in `starter/src/main.rs`. Attach it with `.material(...)` or `Scene::shader`. Set `ISLET_FXC` for a custom Windows SDK compiler. The embedded source lets the backend retry compilation if bytecode is missing or rejected. Set `ISLET_RUNTIME_SHADERS=1` to exercise this path.

The material backend targets D3D11 feature level 11_0 and Shader Model 5. Try WARP for software rendering. Provide a `Shader::fallback` and watch `FrameInfo::shader_failures`. The GPU texture cache retains up to 32 textures and 128 MiB after a submit. The image cache has a separate 32 MiB limit.

## Diagnostics and limits

Run `cargo test --locked --release -p islet-ui --all-targets` and `cargo doc --locked --no-deps -p islet-ui --open` from the root. Ctrl+Shift+F12 toggles the window inspector. Submission time measures application work, and the monitor may present later. Build examples before using the Windows regression scripts in [scripts](../scripts).

Windows is the supported native backend. Display, layout and selection are available for rich content. Applications must supply document editing, storage and history. Verify complex scripts, IME composition, font fallback and real screen readers on target devices.

See [third-party notices](NOTICES.txt).
