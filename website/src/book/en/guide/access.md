---
title: "Accessibility and focus"
description: "Design for pointer, keyboard and assistive technology. Give custom content an accessible name, role, state and action."
keywords: "accessibility a11y focus keyboard accesskit ui automation tab 无障碍 键盘 读屏"
---

## Preserve built-in semantics

Buttons, toggles and sliders already have interaction semantics. Start with them when changing shape, color or material. Choose a label that describes the actual action. This button can be activated from the keyboard, and the checkbox reports its state.

```rust
use islet_ui::*;

fn options(cx: &mut Scope<'_>) -> Widget {
    let enabled = cx.state("high-contrast", || false);
    col![
        cx.checkbox("High contrast", &enabled),
        cx.button("Restore defaults", move || { enabled.set(false); })
            .radius(6.)
            .tooltip("Turn off high contrast"),
    ]
    .gap(12.)
}
```

Use color to reinforce a message. Give errors readable text and represent selection with more than a background tint. Tooltips should be supplemental because some users never hover.

## Make a custom shape actionable

When a standard control cannot express the geometry, use the same shape for drawing and interaction. Give it `Role::Button` and a meaningful verb. Draw a visible focus ring when it receives focus.

```rust
use islet_ui::*;

fn next_page(cx: &Scope<'_>, page: Signal<u32>) -> Widget {
    let action = Handler::click(("next", cx.id()), move || {
        page.update(|n| *n += 1);
    });
    canvas(move |s: &mut Scene<Handler>, r, _| {
        let response = s.interact(action.clone(), r, 10., Role::Button, "Next page");
        let p = s.palette();
        s.fill(r, 10., p.accent);
        s.text(r, "Next", font(16.).center(), p.on_accent);
        if response.focused {
            s.outline(r.inset(3.), 8., 2., p.on_accent);
        }
    }).size(120., 46.)
}
```

If several “Next” actions exist in the same scope, include a unique record ID in each action key. For nonrectangular controls, see `interact_path` in [canvas and hit tests](../drawing/).

## Test the keyboard path

1. Put the pointer aside. Move with Tab and Shift+Tab. Check order and visible focus.
2. Use Space or Enter to activate buttons and arrows to adjust a slider. Compare its value with the visible scale.
3. Open a modal. Tab should stay within it. After Escape, locate the original trigger again.
4. Resize to a narrow window and repeat. Verify that scrolling keeps focus visible.
5. Compose text with the target input method. Committing a candidate should not submit twice.

## Check the accessibility tree

The current native host publishes semantics to UI Automation through AccessKit. Inspect names, roles and values, then listen with a real screen reader. A shape alone has no business-specific name. Tree assertions cover structure, while a listening test checks how the interface sounds.

```powershell
cargo test --locked --release -p islet-ui --test widgets
cargo test --locked --release -p islet-ui --test host
```

Also exercise reduced motion. Essential state and instructions must remain visible when continuous motion stops.
