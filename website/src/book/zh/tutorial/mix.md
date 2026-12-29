---
title: "让颜色跟着滑杆变化"
description: "让三条滑杆共享一套布局。只保存红、绿、蓝三个数，色块和十六进制色值都从这三个数产生。"
keywords: "slider state Signal RGB"
---

## 看看这一课的成品

```powershell
cargo run --locked --release -p islet-starter --example mix
```

<figure><img src="../../../examples/mix.webp" alt="红、绿、蓝分别从 40、100、240 开始。标题显示同一个颜色的十六进制写法。" width="420" height="408" loading="lazy" /><figcaption>红、绿、蓝分别从 40、100、240 开始。标题显示同一个颜色的十六进制写法。</figcaption></figure>

## 把常量换成信号

将 `_cx` 改成 `cx`，把窗口加高到 408。每个通道用一个独立的键，滑杆和旁边的数字持有同一个信号。这里用 `f32`，因为滑杆接受连续的范围。步长设为 1，让最终值总是落在整数上。

```rust
use islet_ui::*;

fn red_channel(cx: &mut Scope<'_>) -> Widget {
    let red = cx.state("red", || 40.0f32);
    cx.slider("Red", &red, 0.0..=255.0, 1.)
}
```

把这个函数放在 `view` 外面，暂时用 `red_channel(cx)` 替换原来的色号。拖动后再松手，滑块应该停在新的位置。完成实验后移除这一行，下面改用一个通用的行组件。

## 复用同一行控件

```rust
use islet_ui::*;

fn channel(cx: &Scope<'_>, label: &str, value: &Signal<f32>) -> Widget {
    row![
        text(label).width(62.),
        cx.slider(label, value, 0.0..=255.0, 1.).flex(1.),
        text(format!("{:3.0}", value.get())).code().width(38.),
    ]
    .gap(10.)
    .align(Cross::Center)
}
```

函数只借用上下文与已有信号。它不负责创建信号，也没有新的局部状态，因此普通函数就够用。名称和数值有固定宽度，其余空间留给滑杆。即使从 9 改到 100，轨道也不会左右跳。

## 计算色号

在 `view` 里调用三次 `cx.state`。用三次 `get` 得到当前值，转成 `u8`，最后加上不透明的 Alpha 通道 255。`{:02X}` 会把每个通道写成两位大写十六进制数。这里没有第四个用来保存十六进制字符串的信号。

[在 GitHub 打开 `starter/examples/mix.rs`](https://github.com/streetartist/Islet/blob/main/starter/examples/mix.rs)

<details>
<summary>展开完整的 main.rs</summary>

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Palette").size(420., 408.).run(view)?;
    Ok(())
}

fn view(cx: &mut Scope<'_>) -> Widget {
    let r = cx.state("red", || 40.0f32);
    let g = cx.state("green", || 100.0f32);
    let b = cx.state("blue", || 240.0f32);
    let color = Color(r.get() as u8, g.get() as u8, b.get() as u8, 255);
    let hex = format!("#{:02X}{:02X}{:02X}", color.0, color.1, color.2);

    col![
        cx.selectable("hex", hex).heading(),
        card().background(color).radius(12.).flex(1.),
        channel(cx, "Red", &r),
        channel(cx, "Green", &g),
        channel(cx, "Blue", &b),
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
```

</details>

用 `cargo run --locked --release -p islet-starter` 运行。先把红调到 0，再把蓝调到 255。保持绿为 100，标题应该是 `#0064FF`。点选标题可以选择并复制文本。

## 排查两个常见问题

**三条滑杆会一起移动。** 检查三个 `cx.state` 调用的键。它们要分别用 `"red"`、`"green"` 和 `"blue"`。相同上下文里的同名键会取回同一个状态。

**色号一直少一位。** 把三个通道都拖到 0。若看到 `#000`，说明用了 `{:X}`。恢复 `{:02X}` 后应为 `#000000`。

试着把 `.gap(10.)` 改成 `.gap(16.)`，三行会一起变化。下一课沿用这个思路，让两扇窗口也观察同一组信号。
