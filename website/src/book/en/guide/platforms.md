---
title: "Platform support"
description: "Islet is designed for cross-platform apps. Check what runs today, what compiles as a library and what the browser demos cover."
keywords: "platform roadmap windows macOS linux Android wasm 跨平台 兼容 原生"
---

## Current support

| Target | Verified scope in 1.0 |
| --- | --- |
| Windows 10 / 11 x64 | Native windowing, input, text, accessibility, rendering and GPU materials. The starter and native examples use this backend. |
| Linux x64 | The core library passes a target check. A desktop window backend is still needed. |
| Android arm64 | The core library passes a target check. An application host is still needed. |
| WebAssembly | This site runs selected core logic in the browser. Browser APIs handle input and drawing. |
| Other targets | No released native backend or compatibility commitment yet. |

Windowing, platform input and graphics devices need host integration. A library build verifies Rust types and implementations for that target. Native support also requires testing composition, focus, fonts, accessibility and presentation on real devices.

Filter the API index by [core](../../api/?scope=core) or [native host](../../api/?scope=host). A single type can span both. For example, `Image::rgba` accepts pixels directly, while [`Image::decode`](../../api/struct-image/#method-decode) comes from the current host. Keep decoding at the platform boundary and pass an `Image` to the view to reuse the same UI with different image sources.

## Reproduce the library checks

Run these commands from the repository root. They target the library only. Building a Linux desktop window or Android package would require a host.

```powershell
rustup target add x86_64-unknown-linux-gnu aarch64-linux-android wasm32-unknown-unknown
cargo check --locked -p islet-ui --lib --target x86_64-unknown-linux-gnu
cargo check --locked -p islet-ui --lib --target aarch64-linux-android
cargo check --locked -p islet-ui --lib --target wasm32-unknown-unknown
```

See [Islet in the browser](../browser/) for the working demos. The `wasm32-unknown-unknown` build does not launch a desktop window.

## Prepare your app for other hosts

- Keep application data in Rust types and return a `Widget` from each view. Isolate `win::window` in an entry point or host module.
- Pass in file selection, clipboard and notification services as callbacks. Substitute in-memory versions in tests.
- Give every custom material a fallback color. Keep parameters such as color, time and position independent of the shading language.
- Use logical dimensions and constraints. Validate text metrics, composition and keyboard behavior on each host.

## Roadmap

The direction is to bring the component, layout and interaction model to additional native hosts. Each host needs validation of window lifetimes, input, shaping, accessibility semantics and rendering. There is no promised release order or date. Share your device, preferred input method and most important example in [GitHub Issues](https://github.com/streetartist/Islet/issues).
