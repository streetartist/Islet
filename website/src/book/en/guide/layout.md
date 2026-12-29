---
title: "Layout and resizing"
description: "Build a toolbar and an adaptive grid. Decide which dimensions are fixed, which absorb free space and when to rearrange the view."
keywords: "layout flex grid taffy responsive constraints row col stack pin gap padding 约束 网格"
---

## Start with free space

A search field can absorb changes in width while a button keeps its label readable. Give the field `flex(1.)` and the button a fixed width with shrinking disabled. Use this function as the starter view.

```rust
use islet_ui::*;

fn view(cx: &mut Scope<'_>) -> Widget {
    let query = cx.state("query", String::new);
    let field = cx.input("Find a page", &query).flex(1.);
    let clear = cx.button("Clear", move || {
        query.set(String::new());
    });
    row![field, clear.width(96.).shrink(0.)]
        .align(Cross::Center)
        .padding(16.)
        .gap(10.)
}
```

For 480 logical pixels of content width, subtract 16 on each side, a 10-pixel gap and a 96-pixel button. That leaves 342 for the input. Minimum sizes and extra borders can affect the result, so inspect the solved bounds when debugging.

## Know your axes

| Call | Inside a row | Inside a column |
| --- | --- | --- |
| `justify(Pack::Center)` | Horizontal centering | Vertical centering |
| `align(Cross::Center)` | Vertical centering | Horizontal centering |
| `center()` | Both axes | Both axes |
| `flex(1.)` on a child | Share available width | Share available height |

`flex(n)` sets a zero basis, growth weight `n` and shrink factor 1. `grow(n)` only changes the growth weight, leaving the original basis in the calculation. For equal panels, give them equal `flex` values and check their minimum widths.

## Adapt a grid to the window

Below 560 logical pixels this layout uses one column. Above that it uses two. The heading spans the whole grid in either case. Enable `resizable` on the window so you can drag an edge to test the change.

```rust
use islet_ui::*;

fn board(cx: &mut Scope<'_>) -> Widget {
    let n = if cx.below(560.) { 1 } else { 2 };
    grid(n)
        .child(text("Workspace").heading().span(n, 1))
        .children(["Drafts", "Shared", "Archive", "Trash"]
            .into_iter()
            .map(|name| card().key(name).padding(16.).child(text(name))))
        .gap(12.)
        .padding(18.)
}
```

`cx.constraints()` reports available root constraints. With no imposed width, `below` returns `false`. `cx.previous_bounds()` describes the last solved rectangle and may be `None` on the first frame. Switching layouts based on a previous frame can oscillate near a breakpoint.

## Diagnose clipping

1. Temporarily add `.border(rgb(0x2764FF), 1.)` to find the container that loses content.
2. For horizontal overflow, add up fixed widths, `min_width`, gaps and padding. Long paragraphs need `.wrap()`.
3. For vertical overflow, decide what should scroll. Give that viewport a bounded height before attaching the full content.
4. Use `stack!` for layers. Use `pin` for absolute placement. An absolutely positioned child does not reserve space in normal flow.

Continue with [virtual lists](../lists/) or [text measurement](../typography/).
