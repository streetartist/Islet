---
title: "Virtual lists and scrolling"
description: "Build just the rows around a viewport of 100,000 items. Start with fixed heights, then handle variable rows, reordering and scroll position."
keywords: "list virtual scroll overscan RowHeights visible 10万 性能 列表"
---

## Start with fixed rows

Use `cx.list` when rows share a height. It retains the scroll offset and reusable list instance. Keep string formatting and widget creation inside the row builder.

```rust
use islet_ui::*;

fn inbox(cx: &mut Scope<'_>) -> Widget {
    cx.list("inbox", 100_000, 48., |i| {
        row![
            text(format!("Message {}", i + 1)),
            spacer(),
            text("Saved").secondary(),
        ].key(i).padding(10.).align(Cross::Center)
    })
    .flex(1.)
}
```

Indexes work here because this data never reorders. A real inbox can insert or remove messages, so use message IDs there. The viewport needs a bounded height. An expanding parent can defeat virtualization.

## Jump to a specific row

Use `cx.list_at` to supply the scroll signal. Row 50,001 has index 50,000. At a height of 48 its top is `50,000 × 48` logical pixels.

```rust
use islet_ui::*;

fn browse(cx: &mut Scope<'_>) -> Widget {
    let offset = cx.state("offset", || 0.0f32);
    let rows = cx.list_at("data", &offset, 100_000, 48., |i| {
        text(format!("Record {}", i + 1)).key(i).padding(10.)
    });
    col![
        cx.button("Jump to 50,001", move || { offset.set(50_000. * 48.); }),
        rows.flex(1.),
    ].gap(10.)
}
```

Use `VirtualList::fixed` for direct control over `overscan`. A wider buffer trades extra builds and measurement for less churn at the edges. Try Virtual lists in the [live demos](../../#lab), then measure with representative rows.

## Preserve the reading position

Imagine reading row 21 when an image in the first row finishes loading and adds 40 pixels. Keeping the old scroll offset shifts the text on screen. `preserve` saves an anchor, applies the change and restores the same row and local offset.

```rust
use islet_ui::*;

fn check_anchor() {
    let mut rows = RowHeights::new(0u64..1000, 48.);
    let mut scroll = rows.top(20) + 6.;
    rows.preserve(&mut scroll, 320., |index| {
        index.measure(0, 88.);
    });
    assert_eq!(scroll, rows.top(20) + 6.);
    let visible = rows.visible(scroll, 320., 2);
    assert!(visible.contains(&20));
}
```

Pair `RowHeights` with `VirtualList::indexed`. On reorder, call `replace` with the new keys to reuse measurements by identity. Start with a realistic estimate and batch related measurements inside one `preserve` call.

## Find the expensive work

- Slow before first paint? Move formatting out of the full-data loop and into the row builder.
- Drafts disappear offscreen? Store them by record ID in the parent model.
- Images decode on every scroll? Cache thumbnails and load them in a persistent resource layer.
- Lists move together? Check for an accidentally shared key or offset.

See the [list tests](https://github.com/streetartist/Islet/blob/main/islet-ui/tests/list.rs) for measurements, lookup and scroll anchors.
