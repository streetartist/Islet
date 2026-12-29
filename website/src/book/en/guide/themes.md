---
title: "Themes and styling"
description: "Set a palette, define rules for controls and supply your own design tokens. Apply a local override or share a live theme across windows."
keywords: "Theme Palette Style radius style provide design system dark light 圆角 主题"
---

## Choose application defaults

A theme contains a palette, typography, corners, motion and control rules. Semantic names let the same view adapt to different appearances. Start with the light theme and change just the accent, focus and radii.

```rust
use islet_ui::*;

fn studio_theme() -> Theme {
    let mut p = Theme::light().colors();
    p.accent = rgb(0x1947C5);
    p.on_accent = rgb(0xFFFFFF);
    p.focus = rgb(0x285FF0);
    Theme::new(p)
        .corner_radius(0.)
        .type_scale(1.05)
        .style("Button", Style::new().radius(6.).min_height(40.))
        .style("Publish", Style::new().background(rgb(0x12694D)))
}
```

Pass `.theme(studio_theme())` to `window("Studio")`. The native frame uses a separate `Window::radius` setting. A frame, a card and a button can all use different corners.

## Resolve overlapping rules

A property resolves from the theme default, then the control kind, class and explicit instance value. Here the control gets its minimum height from `Button`, a green background from `Publish` and a three-pixel radius from the instance.

```rust
use islet_ui::*;

fn publish(cx: &Scope<'_>, save: impl Fn() + 'static) -> Widget {
    cx.button("Publish", save).class("Publish").radius(3.)
}
```

Remove `.radius(3.)` and the radius becomes 6. Remove the `Button` rule as well to see the default. For a dark preview inside a light app, attach `.theme(Theme::dark())` to the preview subtree.

## Provide application tokens

The palette does not know what “success” and “warning” mean in your product. Group them into a type, provide it through the theme and read it from each component with a fallback.

```rust
use islet_ui::*;

struct Feedback { good: Color, warning: Color }

fn themed() -> Theme {
    Theme::light().provide(Feedback {
        good: rgb(0x106044),
        warning: rgb(0x8B3C10),
    })
}

fn status(cx: &Scope<'_>, ok: bool) -> Widget {
    let color = cx.theme().get::<Feedback>()
        .map(|p| if ok { p.good } else { p.warning })
        .unwrap_or(cx.theme().colors().text);
    text(if ok { "Saved" } else { "Check the file" }).ink(color)
}
```

## Switch at runtime

For synchronized themes, bind all windows to one `Signal<Theme>`. Create it once at startup and change it through the signal.

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let theme = Signal::new(Theme::light());
    window("Theme").bind_theme(&theme).run(move |cx| {
        let next = theme.clone();
        let dark = cx.state("dark", || false);
        cx.button("Switch theme", move || {
            dark.toggle();
            next.set(if dark.get() { Theme::dark() } else { Theme::light() });
        })
    })?;
    Ok(())
}
```

Check hover, press, focus, disabled and error states in both modes. Recheck foreground contrast whenever you override a background. The [Desk example](../../examples/#desk) shows a complete switch across windows.
