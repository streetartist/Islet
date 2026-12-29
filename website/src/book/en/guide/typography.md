---
title: "Text measurement and reflow"
description: "Keep shaping separate from line breaking. Reuse measurements as width changes and use the resulting layout for hit tests, carets and selection."
keywords: "paragraph typography reflow hit_test whitespace unicode text shaping 排版 文字 光标"
---

## Pick the smallest useful API

| Need | Start here |
| --- | --- |
| A label or ordinary paragraph | `text(value).wrap()` |
| Many widths or balanced headings | `Paragraph` |
| Carets, hit tests and selection | `ParagraphLayout` |
| Mixed fonts, links, objects and wrap paths | [RichText and InlineLayout](../flow/) |

Preparing a paragraph computes font-dependent clusters and possible break positions. Dragging a divider changes only the available width. Retain the prepared result outside the view or in `remember`. Replace it when the text or font changes.

## Change just the width

The sample mixes Latin and Chinese text. Use `measure` to get dimensions. For repeated queries about lines, create a `layout` and call `reflow` on that same object.

```rust
use islet_ui::*;

fn widths() {
    let p = Paragraph::prepare(
        "Mountain mist · 山间晨雾。The light is changing.",
        font(17.).wrap(),
    );
    for w in [180., 270., 420.] {
        let metrics = p.measure(w);
        println!("{w}: {} lines, height {}", metrics.lines, metrics.height);
    }

    let mut page = p.layout(180.);
    page.reflow(420.);
    assert_eq!(page.rows().len(), p.measure(420.).lines);
}
```

`natural_width` gives the unconstrained width. `min_width` reports the intrinsic minimum. For a short heading, `balanced_width(max)` finds a narrower measure without adding a line. Check the target fonts because fallback can change breakpoints.

## Map a point to text

Pass `hit_test` coordinates relative to the paragraph origin. Check `inside` to distinguish positions within the text. Preserve `row` to resolve ambiguity when adjacent lines share a byte position.

```rust
use islet_ui::*;

fn inspect(page: &ParagraphLayout, point: Point) -> Option<(Rect, Vec<Rect>)> {
    let hit = page.hit_test(point);
    if !hit.inside { return None; }
    let caret = page.caret_in(hit.row, hit.byte);
    let mut highlight = Vec::new();
    page.selection(0..hit.byte, |r| highlight.push(r));
    Some((caret, highlight))
}
```

`byte` is a UTF-8 offset into `Paragraph::text()`. A CJK character, a combining sequence or an emoji can span multiple bytes. A selection may have multiple rectangles even on one line. Keep all the rectangles produced by `selection`.

## Whitespace and discretionary hyphens

Use `WhiteSpace::Normal` for collapsed whitespace. Choose `PreWrap` for indentation, tabs and hard breaks. `KeepAll` reduces breaks inside East Asian text. Emergency cluster breaks may still occur at narrow widths.

```rust
use islet_ui::*;

fn print_lines() {
    let p = Paragraph::with_options(
        "a\tb\nco\u{ad}operate", font(16.).wrap(),
        TextOptions { white_space: WhiteSpace::PreWrap, word_break: WordBreak::Normal },
    );
    for line in p.lines(62.) {
        if let Some(s) = p.display_line(&line) {
            println!("{s}");
        }
    }
}
```

`materialize` returns the original slice. `display_line` handles soft hyphens and zero-width spaces for painting. Text for copying can differ from text for display. Keep the font size, locale and leading consistent between measurement and drawing.
