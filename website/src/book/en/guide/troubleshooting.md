---
title: "Troubleshooting"
description: "Start with the symptom. Reproduce it in the smallest example and change a single variable before trying another fix."
keywords: "troubleshooting errors blank crashes link.exe LNK1181 报错 故障 编译 无响应 错误 乱码 GPU"
---

## The linker fails or win is missing

Run these at the workspace root. The last command builds and opens the smallest example.

```powershell
rustc -vV
cargo -V
git rev-parse --short HEAD
cargo run --locked --release -p islet-starter --example notes
```

- **link.exe or LNK1181.** Check the `host` line. Native examples use `x86_64-pc-windows-msvc`. Verify the C++ desktop workload, x64 tools and Windows SDK. Retry from a new developer terminal.
- **could not find win.** Check `build.target` in `.cargo/config.toml` and any `--target` argument. Only the current native host exports that module. On other targets, [check the core separately](../platforms/).
- **Missing islet-ui or support.** Resolve the path relative to the application’s `Cargo.toml` and retain the entire `islet-ui` folder. Skip the Git command above when using a ZIP.
- **Lockfile needs updating.** Check for a branch or file mismatch in a clean checkout. After changing your own dependencies, let Cargo generate your application’s lockfile and review it before using `--locked`.

## A click has no effect or state resets

1. Press Ctrl+Shift+F12 to inspect the region under the pointer. Temporarily remove overlays. If the keyboard works, inspect clipping, transforms and hit bounds.
2. Log `signal.revision()` in the callback. If it changes while the view stays still, check that the view subscribes using `get` or `with`. A `peek` does not subscribe.
3. Resize the window. If a counter returns to its initial value, look for a new `Signal` created on every view call. Use `cx.state` for local state.
4. If input values migrate after sorting, give both `.key(id)` and `cx.action(id, ...)` a stable record identity. Store drafts in the parent model if they must survive scrolling out of view.

## Text overflows or stops flowing

Remove the fixed height, bound the available text width and enable `.wrap()`. Check minimum widths when a container must shrink. Test a long URL, Chinese punctuation and large type together.

Give the figure and the text the same logical coordinate space. If the figure spans the full available width, shrink it first. Log the start and end cursor of each page. Break on zero progress and retry with a wider or taller column. See [flow around shapes](../flow/).

## Images are blank or a shader is flat

- Paint a solid rectangle in the same bounds. Check its area and clip first.
- Surface the error from `Resource::Failed`. Check the working directory, decode limits and the identity passed to `image_resource`. Snapshots need preloaded images.
- Give the shader an obvious fallback color. Compare `FrameInfo::shader_failures` and the result of `.hardware(false)`. Run the [pointer highlight test](../shaders/) to isolate compiler, entry point, uniforms and alpha.
- If only the website’s lake looks simpler, check whether the browser can create a WebGL context. See [how the demos work](../browser/).

## Report a reproducible issue

Open a [GitHub issue](https://github.com/streetartist/Islet/issues) with a minimal source file, command, expected result and observed result. Include the source revision, Rust version, OS, scale and graphics adapter. For input issues, add the keyboard layout and IME. Redact usernames, private paths and secrets. Crop screenshots to the relevant window.
