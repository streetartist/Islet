---
title: "主题与自定义外观"
description: "从一套系统色板开始，定义按钮规则、局部样式与自己的设计变量。在多扇窗口中同步切换外观。"
keywords: "Theme Palette Style radius style provide design system dark light 圆角 主题"
---

## 设定应用默认值

一套主题包含色板、字体层级、圆角、动效以及控件规则。保留语义名称可以让同一份控件代码适应不同外观。下面保留浅色主题的大部分默认值，只换强调色、焦点色和圆角。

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

在 `window("Studio")` 上调用 `.theme(studio_theme())`。窗口外形由单独的 `Window::radius` 控制。应用窗口、卡片和按钮可以采用不同的圆角。

## 读懂覆盖顺序

同一属性从通用到具体依次应用主题默认值、控件种类、类名、实例显式设置。下面的按钮采用 `Button` 的最小高度，取 `Publish` 的绿色背景，最后由实例指定 3 个逻辑像素的圆角。

```rust
use islet_ui::*;

fn publish(cx: &Scope<'_>, save: impl Fn() + 'static) -> Widget {
    cx.button("Publish", save).class("Publish").radius(3.)
}
```

试着去掉 `.radius(3.)`。圆角会回到 6。再去掉 `Button` 规则，主题的默认值才生效。若想单独改变一块预览区域，可在它的根节点上设置 `.theme(Theme::dark())`。

## 加入自己的设计变量

框架色板没有业务里的「成功」和「警告」。把它们定义成一个结构，交给当前主题。组件只按类型读取，仍保留缺少变量时的回退。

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

## 运行时切换

若主题要在多扇窗口间同步，让它们绑定同一个 `Signal<Theme>`。在应用启动时创建一次，后续变更通过信号写入。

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

在明暗两种外观下分别检查悬停、按下、焦点、禁用和错误状态。只覆盖背景时要重新检查前景色。想看到完整的主题切换，可运行 [Desk 示例](../../examples/#desk)。
