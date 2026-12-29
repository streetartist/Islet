---
title: "Canvas, paths and hit tests"
description: "Draw charts, tracks and irregular controls inside a view. Keep visible geometry, hit regions and focus feedback in agreement."
keywords: "Path measuredpath canvas svg kurbo scene role 命中 自绘 画布"
---

## Start with the solved bounds

A `canvas` participates in layout alongside text and buttons. Its callback receives the current `Scene`, solved bounds and a response. Check dimensions and use the bounds origin for positions.

```rust
use islet_ui::*;

fn meter(value: f32) -> Widget {
    canvas(move |s, r, _| {
        s.fill(r, 6., rgb(0xDBE5FB));
        let w = r.w * value.clamp(0., 1.);
        if w > 0. {
            s.fill(rect(r.x, r.y, w, r.h), 6., rgb(0x2457EA));
        }
    }).height(12.).fill_width()
}
```

The bar displays a value. For adjustable input use `cx.slider` with a range, step and keyboard support. Keep state mutations out of frame drawing callbacks.

## Paint and hit the same path

This diamond only accepts clicks inside its outline. Parse path data with `Path::svg` and map it to the layout rectangle. `fit` scales each axis separately. For a fixed aspect ratio compute a proportional destination first.

```rust
use islet_ui::*;

fn diamond(action: Handler) -> Widget {
    let path = Path::svg("M50 0 L100 50 L50 100 L0 50 Z").unwrap();
    canvas(move |s: &mut Scene<Handler>, r, _| {
        let shape = path.fit(r);
        let response = s.interact_path(action.clone(), &shape, Role::Button, "Select");
        let ink = if response.hovered { rgb(0x1542BE) } else { rgb(0x285FFF) };
        s.path(r, shape, ink, 0.);
    }).size(64., 64.)
}
```

The example unwraps a fixed, embedded path. When importing user files, return a `Result` so the caller can report a parse error. When applying `Scene::transform`, call `interact_path` inside the same callback. Add a [focus indication](../access/) for keyboard users.

## Sample by arc length

Use one path for a route, progress marker and distance check. Retain the result of `measure` until the geometry changes.

```rust
use islet_ui::*;

fn track() {
    let path = Path::svg("M0 90 C50 0 120 0 180 90").unwrap();
    let guide = path.measure();
    let halfway = guide.sample(0.5);
    let visible = guide.trim(0.0, 0.5);
    if let Some((fraction, distance)) = guide.nearest(halfway) {
        assert!((fraction - 0.5).abs() < 0.01);
        assert!(distance < 0.1);
    }
    let _ = (visible, guide.pose(0.5));
}
```

`sample` and `trim` take a fraction of total arc length. `pose` also provides the tangent angle in radians. `nearest` returns the fraction and distance in logical pixels. For stroke geometry use `stroke_outline`, or use `to_kurbo` and `from_kurbo` for curve operations.

## Bound the work

`clipped` limits a region. `opacity` and `transform` restore their previous values when the callback returns. Allow for strokes, glow and shadows in paint bounds. Undersized bounds can lose edges during scrolling or damage-based updates. Verify clipping and hit tests at more than one display scale.
