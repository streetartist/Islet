---
title: "Wrap shapes and paginate"
description: "Wrap a paragraph around a moving figure. Keep the prepared text and continue it across columns and pages."
keywords: "RichText InlineLayout Exclusion Silhouette page cursor 字形 重排 排版 蝴蝶"
---

## Watch the Studio example

In the [live demo](../../#tab-flow), move the butterfly from the center to one edge. Watch for the point where the text switches from two sides to one.

Run `cargo run --locked --release -p islet-ui --example studio` and select **轮廓** (Contour). Drag the butterfly or use the arrow keys. Watch the short lines near the tips of the wings.

<figure><img src="../../../examples/contour-148.webp" width="1280" height="720" loading="lazy" alt="Two columns of Chinese text with a Blue Morpho in the right column" /><figcaption>Native Studio example. The right column follows the wing contour.</figcaption></figure>

## Start with a simple shape

`float` takes an exclusion and a drawing callback. The exclusion determines where words can go. The callback determines what appears there. A circle makes it easy to check that they agree.

```rust
use islet_ui::*;

fn chapter(body: &str) -> Widget {
    let disc = Exclusion::new(Align::Center, 24., 108., 108.)
        .ellipse()
        .gap(10.);
    RichText::new(font(17.))
        .line_height(27.)
        .min_lane(58.)
        .text(body)
        .float(disc, |s, r| {
            s.dot(r.cx(), r.cy(), r.w.min(r.h) * 0.5, rgb(0x225AE9));
        })
        .into_element()
}
```

`gap` leaves clearance around the shape. `min_lane` skips slivers too narrow for readable text. By default `max_fraction` limits the figure to half the available width. When the window narrows, draw with the actual bounds supplied to the callback.

## Move the figure without preparing again

Use a closed path for an irregular illustration. `Silhouette` keeps the left and right edges of horizontal bands. Interior holes within a band are still excluded. If an image has transparent margins, give its path and pixels the same coordinate system.

```rust
use islet_ui::*;

fn illustration(text: &str, art: Image, outline: &Path) -> PreparedRich<'static, ()> {
    let bounds = Exclusion::new(Align::Start, 12., 160., 120.)
        .path(outline).gap(8.);
    RichText::new(font(16.))
        .text(text)
        .float(bounds, move |s, r| s.image(r, &art))
        .prepare()
}

fn drag(page: &mut PreparedRich<'_, ()>, x: f32, y: f32) {
    if let Some(figure) = page.figure_mut(0) {
        figure.offset = x;
        figure.top = y;
    }
}
```

Call `drag` during pointer movement and draw with `PreparedRich::draw` or `draw_columns`. Moving a figure reuses the contour and shaped text. Prepare a new value if the body text or font changes.

## Continue on the next page

`columns` consumes rectangles in the order supplied. Keep one cursor until `finished`. Reuse that cursor on the next page. This small page counter guards an important edge case.

```rust
use islet_ui::*;

fn page_count(layout: &InlineLayout) -> Option<usize> {
    let frame = rect(0., 0., 620., 380.);
    let columns = [rect(0., 0., 300., 380.), rect(320., 0., 300., 380.)];
    let mut cursor = InlineCursor::default();
    let mut pages = 0;
    while !cursor.finished() {
        let before = cursor;
        layout.columns(&mut cursor, frame, &columns, |_| {});
        if cursor == before { return None; }
        pages += 1;
    }
    Some(pages)
}
```

If a page cannot fit even one line, retrying forever cannot help. On `None`, increase the available height, scale tall inline images or show a clear error. For a balanced final spread, call `balance_columns` on a copy of the cursor and a mutable column array before consuming the page. Keep the original layout if it returns `false`.

Compare the [browser implementation](../browser/) and the [native contour source](https://github.com/streetartist/Islet/blob/main/islet-ui/examples/studio/specimen.rs).
