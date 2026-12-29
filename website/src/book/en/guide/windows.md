---
title: "Multiple windows"
description: "Open separate documents and reuse a single settings window. Decide which state follows the document and when a window may close."
keywords: "Window WindowHandle open_once lifecycle preview closing on_close_requested"
---

## Decide how many windows to open

- `windows.open` creates a new window each time. Use it for separate documents, snapshots and side-by-side comparisons.
- `windows.open_once` finds an existing window by key and focuses it. Use it for settings, inspectors or a single live preview. After the window closes, the next call creates a new one.
- `cx.window()` returns a handle for the current window. Acquire it while building the view, then use it in an event callback.

## Keep the preview live

The two windows share a title. Each keeps its own focus and selection. Paste this entire program into the starter.

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Editor").size(450., 260.).run(|cx| {
        let host = cx.window();
        let title = cx.state("title", || "January".to_owned());
        col![
            cx.input("Title", &title),
            cx.button("Preview", move || {
                let shared = title.clone();
                host.open_once("preview", window("Preview").size(360., 210.), move |cx| {
                    cx.selectable("title", shared.get()).heading().padding(24.)
                });
            }),
        ].gap(14.).padding(20.)
    })?;
    Ok(())
}
```

Moving the title read outside `open_once` would capture a string at one point in time. Read inside the preview view to receive later changes. To synchronize colors as well, see [themes](../themes/).

## Handle unsaved changes

When a close request arrives, read a signal owned outside the view. Return `true` to allow closing. If the user must decide, show a prompt and return `false`. This example uses an inline choice so you can see the transitions.

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dirty = Signal::new(true);
    let asking = Signal::new(false);
    let (check, prompt) = (dirty.clone(), asking.clone());

    window("Draft").size(390., 260.)
        .on_close_requested(move || {
            if !check.get() { return true; }
            prompt.set(true);
            false
        })
        .run(move |cx| {
            if !asking.get() {
                return text("Try closing this window.").padding(20.);
            }
            let host = cx.window();
            let (discard, cancel) = (dirty.clone(), asking.clone());
            col![
                text("Discard this draft?"),
                cx.button("Keep editing", move || { cancel.set(false); }),
                cx.button("Discard", move || {
                    discard.set(false);
                    host.close();
                }),
            ].padding(20.).gap(10.)
        })?;
    Ok(())
}
```

Clear the dirty flag before closing. For “Save and close”, wait for a successful save first. Put one-time bookkeeping, such as decrementing a window count, in `on_closed`.

## Host boundaries

Each window has its own root view, focus and animation state. The root window sets device options such as `hardware(false)`. A workspace shares its rendering device and task queue. Closing the last window exits by default. Use `close` for one window and `quit` to exit the application.

Avoid nesting `run` inside a view. If you only need an image, [Window::snapshot](../../api/win-struct-window/#method-snapshot) can render it without opening a visible window.
