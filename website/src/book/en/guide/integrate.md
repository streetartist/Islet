---
title: "Add Islet to an app"
description: "Add a native window to a Cargo project. Keep the host, application state and reusable views separate."
keywords: "install Cargo.toml dependencies 依赖 Git integration"
---

## Choose a directory layout

Suppose you maintain an app named `sketch` and want to add a preview window. Clone Islet next to it, keeping the two repositories independent.

```text
dev/
  Islet/
    islet-ui/
      Cargo.toml
      src/
      support/
      examples/
  sketch/
    Cargo.toml
    src/main.rs
```

To reproduce this in an empty directory, run the following. Skip `cargo new` if you already have a project.

```powershell
git clone https://github.com/streetartist/Islet.git
cargo new sketch
cd sketch
cargo add islet-ui --path ../Islet/islet-ui
```

Check your application manifest. The path resolves relative to this file. If the manifest already has a `[dependencies]` table, add the entry there.

```toml
[dependencies]
islet-ui = { path = "../Islet/islet-ui" }
```

Keep the entire `islet-ui` directory. Its `build.rs` also reads files from `support` and the example shader sources. Copying `src` alone drops required build inputs.

## Separate the view from the host

Put this single-file example in `src/main.rs` of a new app. If your app already owns an event loop, start with a separate binary in `src/bin/preview.rs` to test the view independently.

```rust
use islet_ui::*;

fn view(cx: &mut Scope<'_>) -> Widget {
    let title = cx.state("title", || String::from("Sketch"));
    col![
        text(title.get()).heading(),
        cx.input("Title", &title),
    ]
    .padding(20.)
    .gap(12.)
}

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    win::window("Preview").size(420., 240.).run(view)?;
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This example needs a native window backend.");
}
```

Run `cargo run` from the new project or `cargo run --bin preview` for the separate binary. Edit the input to update the heading. The call to `run` owns the event loop on the current thread. Call it once at startup.

## Pin the dependency for a team

After the first `cargo check`, commit your own app’s `Cargo.lock`. Pin a local checkout with a submodule or an agreed commit. Alternatively, replace the path dependency with a Git dependency. Set `rev` to a commit you have tested.

```toml
[dependencies]
islet-ui = { git = "https://github.com/streetartist/Islet.git", rev = "e7d3162e4fa75fd50f9bdcffe1e1c7ce7188f485" }
```

The revision `e7d3162` contains the 1.0.0 library used in this guide. On upgrades, change the revision, review the lockfile and rerun your window smoke test. A local checkout gives the easiest access to `support/islet_build.rs` for precompiling custom HLSL.

## Verify which copy is in use

From the app root, inspect the dependency graph. You should see one intended source of `islet-ui`. If two types have the same name but Rust considers them different, check for duplicate sources first.

```powershell
cargo tree -i islet-ui
cargo check --locked
cargo run --locked
```
