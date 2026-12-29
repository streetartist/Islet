---
title: "Islet in the browser"
description: "Look inside the three live demos. See what comes from Rust, what the browser supplies and how to reproduce the WebAssembly build."
keywords: "wasm WebAssembly WebGL HLSL demo browser"
---

## Follow the data

Open the [homepage demos](../../#lab). The page loads `islet.wasm` when the examples approach the viewport. The module and the page exchange numbers and arrays of floats locally. Interaction needs no remote rendering service.

## Wrap text and turn pages

The browser measures words and groups of Chinese characters with punctuation in the current font. Rust feeds each measurement to `RichText::inline`, then calls `prepare`. An SVG path supplies the butterfly’s `Silhouette`. Dragging updates the bounds of `figure_mut(0)` and calls `InlineLayout::columns` again.

At a page boundary the same `InlineCursor` continues on the next page. Rust returns fragment coordinates and page offsets. Canvas draws the words, and the page moves the image. In a native app, `RichText::text` uses the host’s text shaping.

## Index 100,000 rows

`RowHeights` maintains a row index. A browser scroll container supplies offset and viewport height. Rust returns a half-open range from `visible(offset, height, 2)` with up to two extra rows at each edge. The page adds and removes DOM nodes by difference. The displayed count is the number of row elements currently retained.

Jump to the end. The final record should be `100000`, with the scrollbar at the bottom. See [performance measurement](../performance/) for native data.

## Draw the landscape

A `Signal<Point>` holds the sun position. `Ease::Smoother` interpolates palette changes. `Shader::uniform` packs the parameters into four vectors. The page adapts the single Gallery landscape from HLSL to GLSL for WebGL. With WebGL unavailable, a simplified Canvas 2D landscape still responds to dragging and palette changes.

This adapter covers the included lake shader only. Test other HLSL on the native backend. Native input methods, windowing and assistive technology remain host responsibilities.

## Rebuild locally

Run from the repository root with Node.js 22 and Rust. The build script remaps machine paths, checks module imports and runs both a text layout and a final-row check.

```powershell
rustup target add wasm32-unknown-unknown
node scripts/build-web-demo.mjs
cargo test --locked --release -p islet-web-demo
cd website
npm ci
npm run dev
```

Read the [Rust adapter](https://github.com/streetartist/Islet/blob/main/web-demo/src/lib.rs), [browser input and drawing](https://github.com/streetartist/Islet/blob/main/website/src/lib/lab.ts) and [native views](https://github.com/streetartist/Islet/blob/main/web-demo/src/native.rs) side by side.
