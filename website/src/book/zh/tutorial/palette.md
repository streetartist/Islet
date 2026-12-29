---
title: "第一块色板"
description: "从一个颜色和一行文字开始。四节课后，你会得到一个能调 RGB、复制色值、打开实时预览窗口的原生小工具。"
keywords: "col! flex padding radius color"
---

## 准备工作

跟着[快速开始](../../guide/start/)把 Islet 源码放到本地。全程只需要在 `starter/src/main.rs` 里写 Rust。准备好一份自己能修改的副本，保留仓库里的 `starter/examples` 作为对照。

每节课都可以先运行成品，再自己动手。这个命令从仓库根目录运行，直接打开第一课的参考版本。

```powershell
cargo run --locked --release -p islet-starter --example palette
```

<figure><img src="../../../examples/palette.webp" alt="一个固定大小的窗口，蓝色色块占满标题和色号之间的空间。" width="400" height="280" loading="lazy" /><figcaption>一个固定大小的窗口，蓝色色块占满标题和色号之间的空间。</figcaption></figure>

## 把画面分成三行

先决定哪些东西有自然高度。标题取决于字体，色号只占一行，剩下的高度都可以给色块。恰好对应一个 `col!` 的三个子项。

- 用 `text("Cobalt").heading()` 取主题的标题样式。以后换主题不必重算字体。
- `card()` 提供可绘制的背景，`rgb(0x2864F0)` 指定不透明色。`flex(1.)` 让它占用纵向剩余空间。
- `text("#2864F0").code()` 用等宽字体显示色号。这里先写死数值，下一课再由 RGB 生成。

在 `col!` 上设置 `padding(22.)`，让窗口内容整体离边缘 22 个逻辑像素。`gap(14.)` 只处理相邻项目之间的距离。这样不用在每行手算位置。

## 运行你写的版本

[在 GitHub 打开 `starter/examples/palette.rs`](https://github.com/streetartist/Islet/blob/main/starter/examples/palette.rs)

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Palette").size(400., 280.).run(view)?;
    Ok(())
}

fn view(_cx: &mut Scope<'_>) -> Widget {
    col![
        text("Cobalt").heading(),
        card().background(rgb(0x2864F0)).radius(12.).flex(1.),
        text("#2864F0").code(),
    ]
    .padding(22.)
    .gap(14.)
}
```

将代码放进 `starter/src/main.rs`，执行下面的命令。后面三课也用这个命令运行自己的实现。

```powershell
cargo run --locked --release -p islet-starter
```

窗口的创建和事件循环只出现在 `main`。`view` 返回一棵 `Widget` 树。暂时还没有交互，所以传入的上下文叫 `_cx`。

## 检查布局

把 `size(400., 280.)` 的第二个参数改成 `380.`。先预测哪一行会变高，再重新运行。标题和色号保持原高，色块多出 100 个逻辑像素。把 `radius(12.)` 改成 `radius(0.)`，可以看到只有色块变成直角。

如果代码改了而窗口没变，检查命令中是否仍有 `--example palette`。它始终运行参考文件。若色块消失，检查空的 `card` 是否还带有 `flex(1.)` 或确定的高度。

下一课要解决一个容易犯的错误。用户调了红色通道，屏幕上的色号却停在旧值。我们将让它们都从同一组数值生成。
