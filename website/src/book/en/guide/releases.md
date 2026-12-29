---
title: "Release notes"
description: "Review what ships in 1.0.0, the current limits and what to capture before updating an application."
keywords: "release notes 1.0.0 version download changelog 版本更新 下载 日志 源码 限制"
---

## Islet 1.0.0

The first open-source version ships as Rust source. The framework crate is `islet-ui`. `islet-starter` contains the starter app. `islet-web-demo` connects the website demos and native examples. Use the clone or ZIP instructions in [quick start](../start/).

| Area | Starting points |
| --- | --- |
| Components | [Signals, derived values and cleanup](../state/), [background work](../jobs/) |
| Layout | [Flex and Grid](../layout/), [variable-height lists](../lists/) |
| Text | [Preparation and hit testing](../typography/), [flow and pagination](../flow/) |
| Drawing | [Vector paths](../drawing/), [motion](../motion/), [control materials](../shaders/) |
| Apps | [Multiple windows](../windows/), [custom themes](../themes/), [accessibility](../access/) |

## Current scope

Islet is designed for cross-platform applications. See [platform support](../platforms/) for the current native backend. The website uses a subset of core calculations through WebAssembly. Native input provides single-line editing. Applications implementing document editing supply the document model, undo and cross-paragraph selection.

The [examples](../../examples/) include commands and source links. The API signatures reflect the source used to build this site. The development branch can change.

## Pin and update

Keep your current revision and `Cargo.lock`. Pin applications to a tested revision. With Git, use the first command below to record the revision. For a ZIP, save the download URL for that exact commit.

```powershell
git rev-parse HEAD
cargo test --locked --release --workspace --all-targets
cargo run --locked --release -p islet-ui --example performance
```

Before and after the update, run [tests and snapshots](../testing/) in the same environment. Check input, layout, fonts and materials. Use the [performance guide](../performance/) to separate workload changes from noise. See the [commit history](https://github.com/streetartist/Islet/commits/main/) for all changes.
