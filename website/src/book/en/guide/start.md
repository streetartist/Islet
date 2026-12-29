---
title: "Quick start"
description: "Run an app with two windows, then build a small counter that works with a mouse or keyboard."
keywords: "install start hello world 安装 开始 入门 下载 cargo counter rustup"
---

## Set up the toolchain

Islet views are Rust functions. The native backend in 1.0 runs on Windows 10 and 11 on x64. On another system, try the [browser examples](../../#lab) and check [platform support](../platforms/).

Install the following tools.

- [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with **Desktop development with C++** and a Windows SDK.
- Stable Rust for MSVC from [rustup](https://rustup.rs/).
- [Git](https://git-scm.com/downloads), or the [source ZIP](https://github.com/streetartist/Islet/archive/refs/heads/main.zip). For the ZIP, extract it and open PowerShell in the directory containing `Cargo.lock`.

Open a new terminal to check the compiler.

```powershell
rustc -vV
cargo -V
```

Look for `host: x86_64-pc-windows-msvc`. With multiple toolchains installed, you can select one per command, for example `cargo +stable-x86_64-pc-windows-msvc -V`.

## Run the starter

If you use Git, get the source first. Skip these two lines if you downloaded the ZIP.

```powershell
git clone https://github.com/streetartist/Islet.git
cd Islet
```

Run this from the repository root. The first build downloads dependencies. Wait until Cargo prints `Running`.

```powershell
cargo run --locked --release -p islet-starter
```

The main window shows “海上日出” (Sunrise at sea) and an **打开预览** (Open preview) button. Click it, then type “Forest path” in the main window. The preview updates as you type. Click the button again to bring the same preview to the front.

<figure><img src="../../../examples/starter.webp" width="460" height="310" loading="lazy" alt="The starter window with 海上日出 as the title and an Open preview button" /><figcaption>The starter opens in Chinese. The text field edits the title and the bottom button opens a live preview.</figcaption></figure>

> To explore a larger app, close both windows and run `cargo run --release --locked -p islet-ui --example gallery`. Drag the sun, change the theme, then jump to the end of the palette list.

## Write your first view

Save any changes you made to the starter. Replace `starter/src/main.rs` with the complete program below. Keep the original manifest.

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Islet").size(360., 220.).run(view)?;
    Ok(())
}

fn view(cx: &mut Scope<'_>) -> Widget {
    let count = cx.state("count", || 0u32);

    col![
        text(format!("Notes · {}", count.get())).heading(),
        cx.button("Add a note", move || count.update(|n| *n += 1)),
    ]
    .gap(16.)
    .padding(24.)
}
```

Run `cargo run --locked --release -p islet-starter` again. You should see `Notes · 0`. Click the button to change the count to 1. Use Tab to focus the button and press Space to increment it again.

<figure><img src="../../../examples/counter.webp" alt="Native Islet window with Notes · 0 above an Add a note button" width="360" height="220" loading="lazy" /><figcaption>The first frame rendered offscreen by the same view function.</figcaption></figure>

## Trace a click

1. `window` builds the window configuration. `run` owns the event loop and calls `view` when it needs to refresh.
2. `cx.state` locates a value by component and key. The initializer runs when the state is first created. A local `let mut count = 0` would lose the previous value every time the view ran.
3. `count.get()` reads the number and registers a dependency. The `move` closure owns the signal handle, so it can change the value after `view` returns.
4. `update` adds one to the stored value. The dependent view runs again, and `text` gets its new label. The native host continues to manage focus and input.

## Try a small change

Add a Reset button. Both callbacks need the same state, so put `let reset = count.clone();` just before `col!`. Insert this item after the first button.

```text
cx.button("Reset", move || { reset.set(0); }),
```

If Rust reports `use of moved value`, make sure you cloned the handle before the first `move` closure. Both handles still refer to the same counter.

Continue with the [palette editor tutorial](../../tutorial/palette/) or [add Islet to an existing Cargo project](../integrate/). If you get stuck on linking, fonts or window creation, find the symptom in [troubleshooting](../troubleshooting/).
