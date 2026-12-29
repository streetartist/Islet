---
title: "How a frame works"
description: "Follow a click through input, state, layout and drawing. Use the frame model to decide where a piece of application logic belongs."
keywords: "Scope Widget Element Signal Paint Layout lifecycle 架构 原理"
---

## Three objects to recognize

| Object | Lifetime | Responsibility |
| --- | --- | --- |
| [Scope](../../api/struct-scope/) | Borrowed during view construction | Look up state, create handlers and read constraints |
| [Signal](../../api/struct-signal/) | While a handle is alive | Share mutable data and track reads |
| [Widget](../../api/type-widget/) | The current view description | Describe children, style, layout and actions |

`Widget` is an alias for `Element<'static, Handler>`. A callback stored on a widget may run long after the view function returns. Capture owned values, cloned signal handles or a window handle. Use `&mut Scope` only while building the view.

## Trace a toggle

Use this function as the root view in the starter. Turn on the switch to insert the explanation into the tree. Turn it off to remove that row.

```rust
use islet_ui::*;

fn view(cx: &mut Scope<'_>) -> Widget {
    let details = cx.state("details", || false);
    column()
        .child(cx.toggle("Details", &details))
        .maybe(details.get().then(|| text("Saved locally").secondary()))
        .gap(12.)
        .padding(20.)
}
```

1. Initially `details` is `false`. A read through `get` registers a dependency. `maybe` receives `None`.
2. A pointer or keyboard event toggles the control. Its handler updates the same `Signal<bool>`.
3. An observer sees the revision change. On reevaluation `maybe` gets a text row. The layout solver assigns bounds under the current constraints.
4. Drawing records text, backgrounds and hit regions into a `Scene`. The host submits it to the renderer.

A resize or theme switch can also rebuild a view. Writing a file, starting a request or opening a window during that work can repeat the action. Use an explicit callback or a lifecycle hook.

## Choose the right invalidation

Ordinary `get` and `with` reads register `Phase::Layout`. Use them when content, visibility or text size might change. A drawing callback can use `read(Phase::Paint)` for a value that affects only pixels. This swatch keeps the same size when the color changes.

```rust
use islet_ui::*;

fn chip(color: Signal<Color>) -> Widget {
    canvas(move |scene, bounds, _| {
        let ink = color.read(Phase::Paint);
        scene.fill(bounds, 8., ink);
    })
    .size(60., 36.)
}
```

Keep width, item counts and wrapping decisions on the layout path. Reading a paint value outside the drawing callback can leave the closure holding an older snapshot.

## Where code belongs

| Task | Entry point |
| --- | --- |
| Map data to a view tree | A plain view function or `component` |
| Store a local draft | `cx.state` |
| Start and clean up a subscription | `cx.effect` |
| Read a thumbnail | `cx.image_resource` |
| Open a window on click | A `cx.button` callback with `cx.window()` |
| Paint custom pixels | A `canvas` callback or `Shader` |

Continue with [state and lifetime](../state/), [background tasks](../jobs/) or [performance measurement](../performance/).
