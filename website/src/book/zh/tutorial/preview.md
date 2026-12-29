---
title: "打开实时预览"
description: "给调色台加第二个窗口。两个窗口有独立的布局和焦点，却能看到同一个实时变化的颜色。"
keywords: "window open_once clone Signal 窗口"
---

## 先试着打开两次

```powershell
cargo run --locked --release -p islet-starter --example preview
```

<figure><img src="../../../examples/preview.webp" alt="调色台增加了 Preview 按钮。打开预览后，继续在主窗口操作滑杆。" width="420" height="456" loading="lazy" /><figcaption>调色台增加了 Preview 按钮。打开预览后，继续在主窗口操作滑杆。</figcaption></figure>

点一下 Preview，拖动 Red。第二个窗口会跟着变色。再点一下 Preview，已有预览会回到前台。关掉预览，改变绿色通道，再打开它，看到的应该是新的颜色。

## 把通道收进一个模型

上一课有三个独立变量。现在希望在回调里一次传递它们，用一个能克隆的 `Mixer` 把三个句柄组合起来。

```rust
use islet_ui::*;

#[derive(Clone)]
struct Mixer {
    r: Signal<f32>,
    g: Signal<f32>,
    b: Signal<f32>,
}

impl Mixer {
    fn bind(cx: &mut Scope<'_>) -> Self {
        Self {
            r: cx.state("red", || 40.0),
            g: cx.state("green", || 100.0),
            b: cx.state("blue", || 240.0),
        }
    }

    fn color(&self) -> Color {
        Color(self.r.get() as u8, self.g.get() as u8, self.b.get() as u8, 255)
    }

    fn hex(&self) -> String {
        let Color(r, g, b, _) = self.color();
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}
```

`bind` 可以在每次构建主视图时调用。`cx.state` 仍用原来的三个键，真正的值保存在主窗口的组件作用域里。克隆 `Mixer` 时，克隆的是 `Signal` 句柄。两个窗口都通过 `color()` 读取当前值。

> 在点击时把 `let value = mixer.color();` 交给预览，你会得到一张静态色卡。把 `mixer.clone()` 交给预览，在它的视图函数里调用 `live.color()`，才能保留对信号的订阅。

## 处理窗口的生命周期

在主窗口构建时拿到 `cx.window()`。按钮回调执行时，先克隆一份模型给这次新开的窗口，再调用 `open_once`。这里需要两层 `move`。

- 外层闭包属于按钮。它保留窗口句柄和模型，下次点击时还要用到。
- 内层闭包属于预览。它在自己的 `Scope` 中创建可选中的色号，独立处理焦点。

`"proof"` 是这类窗口的稳定标识。如果想同时比较几种静态颜色，可以改用 `open` 并传入点击那一刻的 `Color`。不要让两种用途共用一个标识。

[在 GitHub 打开 `starter/examples/preview.rs`](https://github.com/streetartist/Islet/blob/main/starter/examples/preview.rs)

<details>
<summary>展开完整的 main.rs</summary>

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Palette").size(420., 456.).run(view)?;
    Ok(())
}

#[derive(Clone)]
struct Mixer {
    r: Signal<f32>,
    g: Signal<f32>,
    b: Signal<f32>,
}

impl Mixer {
    fn bind(cx: &mut Scope<'_>) -> Self {
        Self {
            r: cx.state("red", || 40.0),
            g: cx.state("green", || 100.0),
            b: cx.state("blue", || 240.0),
        }
    }

    fn color(&self) -> Color {
        Color(
            self.r.get() as u8,
            self.g.get() as u8,
            self.b.get() as u8,
            255,
        )
    }

    fn hex(&self) -> String {
        let Color(r, g, b, _) = self.color();
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

fn view(cx: &mut Scope<'_>) -> Widget {
    let m = Mixer::bind(cx);
    col![
        cx.selectable("hex", m.hex()).heading(),
        card().background(m.color()).radius(12.).flex(1.),
        channel(cx, "Red", &m.r),
        channel(cx, "Green", &m.g),
        channel(cx, "Blue", &m.b),
        preview(cx, m),
    ]
    .padding(22.)
    .gap(12.)
}

fn channel(cx: &Scope<'_>, label: &str, value: &Signal<f32>) -> Widget {
    row![
        text(label).width(62.),
        cx.slider(label, value, 0.0..=255.0, 1.).flex(1.),
        text(format!("{:3.0}", value.get())).code().width(38.),
    ]
    .gap(10.)
    .align(Cross::Center)
}

fn preview(cx: &Scope<'_>, mixer: Mixer) -> Widget {
    let windows = cx.window();
    cx.button("Preview", move || {
        let live = mixer.clone();
        windows.open_once("proof", window("Proof").size(340., 245.), move |cx| {
            col![
                card().flex(1.).background(live.color()),
                cx.selectable("hex", live.hex()).code(),
            ]
            .padding(18.)
            .gap(12.)
        });
    })
}
```

</details>

## 验证共享与独立

| 操作 | 应看到的结果 |
| --- | --- |
| 主窗口拖动蓝色滑杆 | 预览色块和色号同时更新 |
| 选中预览窗口的色号 | 主窗口的选区不跟着变化 |
| 连点 Preview 三次 | 仍然只有一个预览窗口 |
| 关闭预览再打开 | 新窗口显示当前数值 |

若编译器提示不能从 `Fn` 闭包里移走 `mixer`，把 `clone()` 放回点击回调的内部。若预览永远显示初始色，检查是否在预览的作用域里又调用了一次 `Mixer::bind`。相同的键只在同一个作用域里共享状态。
