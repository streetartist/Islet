---
title: "布局与窗口缩放"
description: "从一行紧凑的工具栏到可变列数的网格，学会表达固定尺寸、剩余空间和窄窗口策略。"
keywords: "layout flex grid taffy responsive constraints row col stack pin gap padding 约束 网格"
---

## 先分配剩余空间

工具栏里，搜索框应该比按钮更愿意改变宽度。给输入框设 `flex(1.)`，给按钮指定宽度并禁止缩小。下面的函数可以直接作为启动工程的 `view`。

```rust
use islet_ui::*;

fn view(cx: &mut Scope<'_>) -> Widget {
    let query = cx.state("query", String::new);
    let field = cx.input("Find a page", &query).flex(1.);
    let clear = cx.button("Clear", move || {
        query.set(String::new());
    });
    row![field, clear.width(96.).shrink(0.)]
        .align(Cross::Center)
        .padding(16.)
        .gap(10.)
}
```

若实际内容区域宽度是 480，去掉两边各 16、间距 10 和按钮 96，输入框还剩 342。最小尺寸或额外边框会改变结果，调试时以求解后的矩形为准。

## 读懂主轴与交叉轴

| 调用 | 在 `row` 内 | 在 `column` 内 |
| --- | --- | --- |
| `justify(Pack::Center)` | 水平居中 | 垂直居中 |
| `align(Cross::Center)` | 垂直居中 | 水平居中 |
| `center()` | 两个方向都居中 | 两个方向都居中 |
| `flex(1.)` 放在子项上 | 参与分配宽度 | 参与分配高度 |

`flex(n)` 使用零基准、增长权重 `n` 和收缩系数 1。`grow(n)` 只改增长权重，原来的基准尺寸仍参与计算。希望两个面板等宽时，给两者相同的 `flex` 并检查最小宽度。

## 让网格响应窗口宽度

这个布局在 560 个逻辑像素以下使用一列，较宽时使用两列。标题始终横跨所有列。窗口必须通过 `resizable` 允许变化，运行时才能拖动边缘验证。

```rust
use islet_ui::*;

fn board(cx: &mut Scope<'_>) -> Widget {
    let n = if cx.below(560.) { 1 } else { 2 };
    grid(n)
        .child(text("Workspace").heading().span(n, 1))
        .children(["Drafts", "Shared", "Archive", "Trash"]
            .into_iter()
            .map(|name| card().key(name).padding(16.).child(text(name))))
        .gap(12.)
        .padding(18.)
}
```

`cx.constraints()` 给出当前根容器的可用约束。没有指定宽度时，`below` 返回 `false`。`cx.previous_bounds()` 返回上一次布局的矩形，首帧可能为 `None`。按上一次宽度不停切换两种布局，有可能在断点附近来回振荡。

## 遇到裁切时

1. 给容器临时加 `.border(rgb(0x2764FF), 1.)`，确认问题发生在哪一层。
2. 水平不够时检查固定宽、`min_width`、`gap` 和 `padding` 的总和。长段落需要 `.wrap()`。
3. 垂直不够时先确定谁应该滚动。让滚动容器得到确定的视口高度，再把完整内容放进去。
4. 叠放使用 `stack!`，需要绝对定位时再用 `pin`。离开正常布局流的元素不会帮父容器撑开空间。

进一步阅读[虚拟列表](../lists/)和[文字测量](../typography/)。
