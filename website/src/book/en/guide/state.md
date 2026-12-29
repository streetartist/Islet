---
title: "Components and state"
description: "Keep state attached to the right component through sorting, filtering and removal. Learn how reads, derived values and cleanup interact."
keywords: "cx.state Signal Memo component key effect remember reactive lifecycle 状态"
---

## Functions and component boundaries

A plain function is enough to reuse markup. Use `component` to give a subtree its own state and cleanup lifetime. The cards below all use `"done"` but each checkbox has an independent value.

```rust
use islet_ui::*;

fn task(id: u64, label: String) -> Widget {
    component(move |cx| {
        let done = cx.state("done", || false);
        cx.checkbox(label.clone(), &done)
    })
    .key(id)
}

fn tasks() -> Widget {
    col![task(7, "Draft".into()), task(12, "Review".into())]
        .gap(10.)
}
```

Swap the two calls. The checked state follows the task ID. Keys based on a position would leave the state attached to that position. If filtering unmounts a task, lift its state into the parent model when it needs to survive.

## Reading and writing signals

| Method | Behavior |
| --- | --- |
| `get()` | Track a dependency and clone a small value. |
| `with(closure)` | Track a dependency and borrow a large value briefly. |
| `peek(closure)` | Read without registering a dependency. |
| `set(value)` | Compare with `PartialEq`. Return `false` for an equal value. |
| `update(closure)` | Mutate in place and advance the revision on return, even for a no-op. |
| `replace(value)` | Store a new value and return the old one. |

Signals use single-threaded shared borrowing. Avoid writing a signal from inside its own `with` closure. Extract the value first and let the borrow end. Send owned work inputs to background threads.

## Cache expensive derived values

Formatting a title is usually cheap. If deriving a value scans thousands of rows, keep a `Memo` in `remember` so rebuilding the view keeps the cache.

```rust
use islet_ui::*;

fn totals(cx: &mut Scope<'_>) -> Widget {
    let prices = cx.state("prices", || vec![140u64, 250, 330]);
    let input = prices.clone();
    let sum = cx.remember("sum", move || {
        Memo::new(move || input.with(|v| v.iter().sum::<u64>()))
    });
    let label = format!("Total {}", sum.get());
    col![
        text(label),
        cx.button("Add 10", move || prices.update(|v| v.push(10))),
    ]
}
```

The first result is 720. Click once to see 730. A `Memo` observes values read in its most recent evaluation. Cache hits still forward those dependencies to enclosing observers. Use `remember` for caches and stable handles. Mutating a remembered value alone sends no notification.

## Clean up subscriptions

Give `effect` a key, a dependency and a setup function that returns cleanup. Cleanup runs before a dependency change replaces the old effect, when the effect disappears, or when the component unmounts.

```rust
use islet_ui::*;

fn watch(cx: &mut Scope<'_>, channel: u64) {
    cx.effect("subscription", channel, move || {
        eprintln!("subscribe {channel}");
        Box::new(move || eprintln!("unsubscribe {channel}"))
    });
}
```

Across successive builds with 7, 7 and 12, expect “subscribe 7”, “unsubscribe 7”, then “subscribe 12”. Unmounting adds “unsubscribe 12”. For fetching only the latest result, see [background tasks](../jobs/).
