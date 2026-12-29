---
title: "复制、重置与键盘操作"
description: "把练习变成可用的小工具。添加剪贴板反馈和重置操作，在更窄的窗口里保持可用，再用键盘完成一次调色。"
keywords: "copy keyboard reset theme RGB"
---

## 运行完整工具

```powershell
cargo run --locked --release -p islet-starter --example polish
```

<figure><img src="../../../examples/polish.webp" alt="Copy 是主操作。Reset 和 Preview 使用次要样式，底部一行说明当前操作结果。" width="454" height="480" loading="lazy" /><figcaption>Copy 是主操作。Reset 和 Preview 使用次要样式，底部一行说明当前操作结果。</figcaption></figure>

如果想在自己的版本上继续，保留 `Mixer`、`channel` 和 `preview`，只替换 `main` 与 `view`，再增加 `secondary`。下面给出了完整文件。

[在 GitHub 打开 `starter/examples/polish.rs`](https://github.com/streetartist/Islet/blob/main/starter/examples/polish.rs)

<details>
<summary>展开完整的 main.rs</summary>

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Palette")
        .size(454., 480.)
        .resizable(350., 440.)
        .run(view)?;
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
    let hex = m.hex();
    let result = cx.state("copy-result", || None::<(String, bool)>);
    let title = cx.selectable("hex", hex.clone()).heading();
    let message = match result.get() {
        Some((value, true)) if value == hex => format!("Copied {hex}"),
        Some((value, false)) if value == hex => "Select the value and press Ctrl+C".into(),
        _ => "Drag a slider or use the arrow keys.".into(),
    };
    let copy = cx.button("Copy", move || {
        result.set(Some((hex.clone(), win::copy_text(&hex))));
    });
    let reset = m.clone();
    let reset_button = cx.button("Reset", move || {
        reset.r.set(40.);
        reset.g.set(100.);
        reset.b.set(240.);
    });
    let inset = if cx.below(390.) { 14. } else { 22. };

    col![
        title,
        card().background(m.color()).radius(12.).flex(1.),
        channel(cx, "Red", &m.r),
        channel(cx, "Green", &m.g),
        channel(cx, "Blue", &m.b),
        row![
            copy.flex(1.),
            secondary(reset_button),
            secondary(preview(cx, m)),
        ]
        .gap(8.),
        text(message).caption().secondary(),
    ]
    .padding(inset)
    .gap(10.)
}

fn secondary(button: Widget) -> Widget {
    button.flex(1.).background(rgb(0xE3E8F5)).ink(rgb(0x233250))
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

## 让反馈对应正确的颜色

`win::copy_text` 返回布尔值。只有返回 `true` 时才显示成功。失败时，用户仍然可以在色号上选择文字并按 Ctrl+C。把平台相关的剪贴板调用放在一个按钮回调里，便于后续换成其他平台的实现。

试着只存一个 `copied: bool`，就会发现一个问题。点击 Copy 后立刻拖动滑杆，新的色号旁边仍会显示「已复制」。我们的版本记录上一次尝试的色号和结果，当前颜色与记录相符时才显示反馈。数值来自当前视图，写入发生在点击时。

## 分清主操作和次要操作

三个按钮都使用 `cx.button`。`secondary` 只改外观，复用默认的焦点、键盘和点击处理。给每个按钮相同的 `flex(1.)`，按钮行把剩余空间三等分。若换成深色主题，记得把浅色常量换成[主题色板](../../guide/themes/)。

窗口允许缩放到 350 × 440。`cx.below(390.)` 在窄布局把外边距从 22 收到 14，留出 16 个逻辑像素给内容。色块始终使用剩余高度。

## 自己验收一次

1. 窗口变窄后，拖到最小尺寸。确认三条滑杆的值仍能完整读出。
2. 用 Tab 找到 Red，用左右键微调。每按一次增减 1。当前色号与预览同时改变。
3. 用键盘激活 Copy，在一个临时文本框中粘贴。内容必须与刚才显示的色号一致。
4. 再调一个通道，旧的成功提示应该消失。点 Reset，检查 `#2864F0`。
5. 打开 Preview，关闭主窗口。预览持有信号的克隆，最后一个窗口关闭后进程退出。

## 练习与解法

增加一项「交换红蓝」。先想一想，直接连续执行 `r.set(b.get())` 和 `b.set(r.get())` 会发生什么。

<details>
<summary>查看参考解法</summary>

第一次赋值已经覆盖红色。先保存原值，再进行两次写入。下面的函数可以放在 `view` 外，用 `swap(cx, m.r.clone(), m.b.clone())` 加到菜单或额外一行里。

```rust
use islet_ui::*;

fn swap(cx: &Scope<'_>, r: Signal<f32>, b: Signal<f32>) -> Widget {
    cx.button("Swap red and blue", move || {
        let old_red = r.get();
        r.set(b.get());
        b.set(old_red);
    })
}
```

初始颜色应该变成 `#F06428`，再交换一次恢复 `#2864F0`。

</details>

继续读[组件与状态](../../guide/state/)了解状态清理，或用[列表](../../guide/lists/)为调色台添加历史颜色。
