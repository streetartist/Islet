---
title: "Background work and images"
description: "Keep input responsive while loading files or decoding images. Handle stale work, errors and retries in the view."
keywords: "image load thumbnail resource TaskHub jobs background asynchronous 线程 异步 取消"
---

## Preview a file

The first argument to `cx.resource` identifies the task. The second determines when the task restarts. Use a path and a retry number so changing either starts a new read.

```rust
use islet_ui::*;
use std::{fs::File, io::Read, path::PathBuf};

fn file_preview(cx: &mut Scope<'_>, path: PathBuf) -> Widget {
    let attempt = cx.state("attempt", || 0u32);
    let work = cx.resource("preview", (path, attempt.get()), |(path, _), cancel| {
        let file = File::open(path).map_err(|e| e.to_string())?;
        if cancel.is_cancelled() { return Err("Cancelled".into()); }
        let mut bytes = Vec::new();
        file.take(4096).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    });

    match work {
        Resource::Idle => text("Waiting for a host"),
        Resource::Pending => text("Loading"),
        Resource::Ready(body) => text(body.as_str()).wrap(),
        Resource::Failed(err) => col![
            text(err.to_string()).wrap(),
            cx.button("Retry", move || attempt.update(|n| *n += 1)),
        ].gap(8.),
    }
}
```

This preview reads at most 4 KiB. A partial final character may appear as a replacement character. Choose a decoder for your file format. Test with a missing file, create it at the same path, then click Retry. The new `attempt` restarts the work.

## Understand cancellation

Inputs and outputs cross a thread boundary. Pass owned values such as a `PathBuf` or a query to workers. Keep `Scope` and `Signal` on the UI thread.

- Unchanged dependencies allow a rebuilt view to reuse the result.
- After a dependency change or unmount, a late result from the previous job is discarded.
- Cancellation cannot interrupt a blocking call already in progress. Split larger operations into batches and check `is_cancelled()` between them.
- Cancellation cannot undo side effects such as writing a file. Put writes behind an explicit commit action and handle repeated submissions.

## Display a thumbnail

Decode a thumbnail in the background. `max_edge` limits the decoded image, while `size` controls the logical display size. Allow enough source pixels for high-density displays.

```rust
use islet_ui::*;

fn cover(cx: &mut Scope<'_>, path: &str, revision: u64) -> Widget {
    match cx.image_resource(("cover", revision), path, 960) {
        Resource::Ready(image) => picture(&image)
            .image_fit(ImageFit::Cover)
            .image_position(0.5, 0.3)
            .radius(16.),
        Resource::Failed(_) => text("Cover unavailable"),
        _ => text("Loading cover"),
    }
    .size(320., 180.)
}
```

Increment `revision` when a file is edited in place. `Cover` fills and crops. `Contain` shows the full image. `ScaleDown` only shrinks oversized images. `Stretch` fits both axes independently. Use `nearest` for sharp pixel art.

## Troubleshoot loading

The native decoder reads the first frame. It caps encoded input at 64 MiB and decoded output at 33,554,432 pixels. `Image::rgba` expects straight alpha. Passing premultiplied pixels can darken transparent edges.

`Window::snapshot` does not start background workers. Preload assets for offscreen export. Custom hosts can use [TaskHub](../../api/struct-taskhub/) with `enter` and `drain`. See the [task tests](https://github.com/streetartist/Islet/blob/main/islet-ui/tests/jobs.rs).
