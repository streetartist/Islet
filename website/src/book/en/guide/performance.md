---
title: "Measure performance"
description: "Separate layout, painting and submission costs. Run the 1.0 workloads, instrument a window and decide what to change."
keywords: "benchmark profiling 性能 测量 优化 缓存 帧率 fps p50 p95 Retained FrameInfo"
---

## Run the workloads

Run the [performance example](https://github.com/streetartist/Islet/blob/main/islet-ui/examples/performance.rs) at the workspace root. Use the same power and build settings, close busy applications and allow the machine to settle. Save the entire output across several runs.

```powershell
cargo run --locked --release -p islet-ui --example performance
```

The [1.0.0 measurements](https://github.com/streetartist/Islet/blob/main/docs/benchmarks.txt) were taken on a Core Ultra 9 285H with a release build of the x64 native backend. They cover CPU work, including command recording in the list example. GPU execution and presentation are excluded. The median is p50. Check p95 for slower iterations.

| Workload | Samples | p50 | p95 |
| --- | ---: | ---: | ---: |
| Change width of a prepared paragraph | 2,000 | 5.5 µs | 7.0 µs |
| Move an ellipse in rich text | 1,000 | 4.4 µs | 5.5 µs |
| 100k rows, build, layout and record | 1,300 | 43.3 µs | 93.4 µs |
| Variable heights, update and seek | 10,000 | 0.2 µs | 0.3 µs |
| Switch theme on 15 controls | 1,000 | 20.3 µs | 24.0 µs |
| Move pointer, rebuild controls | 2,000 | 20.8 µs | 28.3 µs |
| Move pointer, reuse layout | 2,000 | 7.2 µs | 11.1 µs |

## Account for the work

The paragraph held 2,072 Unicode scalar values. Preparation took 6.095 ms once. The next 2,000 width changes added no shaping passes. Measure preparation separately when the text, face or size changes. See [typography](../typography/).

The viewport was 672 logical pixels high with 48-pixel rows and two overscan rows on each side. The last iteration built 19 rows. A partial row can appear at both edges. Shift the offset by one pixel to see the difference.

```rust
use islet_ui::RowHeights;

let rows = RowHeights::new(0..100_000, 48.);
let top = 500. * 48.;
assert_eq!(rows.visible(top, 672., 2), 498..516);
assert_eq!(rows.visible(top + 1., 672., 2), 498..517);
```

## Instrument a window

This prints one sample every 120 rendered frames. It does not trigger new frames. Try resizing the window continuously. For percentiles, collect every sample in memory and sort after the interaction ends.

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut frames = 0usize;
    window("Profile")
        .size(480., 320.)
        .resizable(300., 200.)
        .on_frame(move |f| {
            frames += 1;
            if frames % 120 == 0 {
                eprintln!("build {:?}, submit {:?}, {} pixels, {} regions",
                    f.build, f.submit, f.repainted_pixels, f.regions);
            }
        })
        .run(|_| text("Resize this window").padding(24.))?;
    Ok(())
}
```

## Investigate a symptom

- If `build` grows while scrolling, count constructed rows. Make sure you do not create widgets for the whole data set before entering the [virtual list](../lists/).
- If `text_cache_stats().shaped` keeps growing on resize, look for new paragraphs or changing font parameters.
- If a pointer move triggers layout, inspect identity, parent constraints and subscriptions. For stable geometry, try `Retained` and compare layout counts.
- If `submit` grows, check stage timings, repainted pixels and shader failures in [FrameInfo](../../api/win-struct-frameinfo/). Use platform tools for GPU and presentation timing.

Change one thing at a time. Replay the same interaction at the same size and compare tail latency, responsiveness and image quality. Inverting a microbenchmark time will not give you a frame rate.
