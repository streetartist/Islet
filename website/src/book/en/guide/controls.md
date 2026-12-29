---
title: "Controls and input"
description: "Connect fields, buttons, selectors and dialogs to data. Give repeated actions stable identities and support the same workflow on a keyboard."
keywords: "button checkbox toggle input IME edit keyboard handler select segment dialog popup 键盘 焦点 输入法 弹窗"
---

## Choose a control

| Task | Entry point | Data |
| --- | --- | --- |
| Single-line editing | `cx.input` | `Signal<String>` |
| Commit with Enter | `cx.entry` | A string signal and a submit callback |
| Boolean preference | `cx.toggle` or `cx.checkbox` | `Signal<bool>` |
| Pick an option | `cx.segments` or `cx.select` | Zero-based `Signal<usize>` |
| Adjust a value | `cx.slider` | `Signal<f32>`, range and step |
| Select and copy read-only text | `cx.selectable` | A stable key and display text |

Single-line editing uses the host’s native editor. Multi-line content supports display and selection. A document editor also needs its own document model, editing operations and undo history.

## Keep drafts separate from saved values

The preview changes only after the user submits. The draft can change freely, and an empty submission leaves the saved title untouched.

```rust
use islet_ui::*;

fn title_editor(cx: &mut Scope<'_>) -> Widget {
    let draft = cx.state("draft", String::new);
    let saved = cx.state("saved", || "Untitled".to_owned());
    let label = saved.get();
    col![
        text(label).heading(),
        cx.entry("Title", &draft, move |value| {
            let next = value.trim();
            if !next.is_empty() {
                saved.set(next.to_owned());
            }
        }),
        text("Press Enter to apply").caption(),
    ].gap(12.).padding(20.)
}
```

Test with a composition-based input method. Select a candidate before committing the final value. Use the submit callback from `entry` so individual keystrokes remain available for editing.

## Identify actions in loops

A convenient `cx.button` identity uses the call site. Inside a loop, pass a stable action key to `cx.action` and give the element a `.key` as well. Event routing and layout identity serve different purposes.

```rust
use islet_ui::*;

fn choices(cx: &mut Scope<'_>) -> Widget {
    let choice = cx.state("chosen", || 0u64);
    let buttons = [4u64, 9, 12].into_iter().map(|id| {
        let value = choice.clone();
        cx.action(("choose", id), format!("Page {id}"), move || {
            value.set(id);
        }).key(id)
    });
    column().child(text(format!("Page {}", choice.get())))
        .children(buttons).gap(10.)
}
```

## Close a dialog

A click updates state. The view decides whether to mount an overlay. Share one dismissal handler between the dialog and the close button so Escape and click have the same effect.

```rust
use islet_ui::*;

fn help(cx: &mut Scope<'_>) -> Widget {
    let visible = cx.state("help", || false);
    let open = visible.clone();
    let trigger = cx.button("Help", move || { open.set(true); });
    if !visible.get() { return trigger; }

    let dismiss = Handler::click("dismiss-help", move || { visible.set(false); });
    let body = card()
        .child(text("Tab moves focus. Space activates a button.").wrap())
        .child(button(dismiss.clone(), "Close"))
        .padding(20.).gap(16.);
    trigger.popup(Popup::dialog(dismiss, body))
}
```

Check focus while the dialog is open and after closing it. For a clickable row, custom drawing or screen-reader support, see [accessibility and focus](../access/).
