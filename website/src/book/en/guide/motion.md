---
title: "Motion and timelines"
description: "Use springs for interrupted interactions and keyframes for seeking. Treat time as an input so motion can pause, scrub and respect reduced motion."
keywords: "Clip Ease Cue Timeline spring animation shader motion 动效 动画 弹簧"
---

## Pick a clock

| Goal | Use | Reason |
| --- | --- | --- |
| Selection changes and moving targets | `Timeline::spring` | A new target can arrive mid-flight. |
| Seeking, preview and frame export | `Clip::at` | The same input time produces the same value. |
| Continuous motion, speed and pause | `Timeline::playback` | Each track keeps its own accumulated time. |
| Offset entrances across a list | `Cue::stagger` | Index and spacing define local time. |

Separate a target value from its current on-screen value. A user action can update the model immediately while the visual state settles.

## Follow a changing selection

This marker follows a boolean selection. `animation_id` scopes the key to its component. For several indicators in the same scope, include a record ID in each key.

```rust
use islet_ui::*;

fn marker(cx: &Scope<'_>, selected: Signal<bool>) -> Widget {
    let key = cx.animation_id("marker");
    canvas(move |s, r, _| {
        let goal = if selected.read(Phase::Paint) { 1. } else { 0. };
        let t = s.input.timeline.spring(key, goal, 16.);
        s.fill(r, 12., rgb(0xDDE6FF));
        s.dot(r.x + 12. + t * (r.w - 24.), r.cy(), 9., rgb(0x2353DA));
    }).size(80., 24.)
}
```

Connect the same signal to `cx.toggle` and toggle twice quickly. The marker changes direction toward the latest target. Keep selection semantics tied to the boolean so assistive technology receives the change immediately.

## Seek to an exact time

Pass a scrub position directly to `at`. To export, evaluate each frame with the same method without waiting for wall-clock time.

```rust
use islet_ui::*;

fn sample_frame(index: usize, fps: f32) -> Point {
    let path = Clip::new(pt(16., 60.))
        .to(0.36, pt(126., 60.), Ease::Smoother)
        .hold(0.20)
        .to(0.44, pt(126., 16.), Ease::Out);
    path.at(index as f32 / fps.max(1.))
}
```

This clip lasts one second. At 60 frames per second, frame 24 lands inside the hold at `(126, 60)`. Use `looped(time, true)` for alternating directions. If the keyframes stay the same, store the `Clip` in your model or retain it with `cx.remember`.

## Stagger a title

`kinetic_text` exposes the index and bounds of a cluster. Offset its local time by index and use that one time for position and opacity.

```rust
use islet_ui::*;

fn entrance(s: &mut Scene<Handler>, r: Rect, title: &Paragraph, time: f32) {
    s.kinetic_text(r, title, rgb(0x2460DB), |glyph| {
        let t = Cue(time).stagger(glyph.index, 0.025).progress(0.30, Ease::Out);
        Pose {
            offset: pt(0., (1. - t) * 12.),
            opacity: t,
            ..Pose::default()
        }
    });
}
```

For joining scripts prefer animating a whole word or paragraph. When reduced motion is enabled, sample a readable final state. For paused loops, give `playback` zero speed and stop unnecessary refresh requests.
