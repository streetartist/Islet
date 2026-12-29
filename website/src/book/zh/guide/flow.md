---
title: "绕排、分栏与分页"
description: "让文字沿着插图的边缘排布。图形移动时复用准备过的文字，再把剩下的内容送到下一栏或下一页。"
keywords: "RichText InlineLayout Exclusion Silhouette page cursor 字形 重排 排版 蝴蝶"
---

## 在 Studio 里观察

先在[在线示例](../../#tab-flow)里把蝴蝶从中间移到页边，看看文字在什么位置从两边绕排变成单侧绕排。

运行 `cargo run --locked --release -p islet-ui --example studio`，点「轮廓」。拖动蓝闪蝶，或用方向键微调位置。观察靠近翅尖的短行如何变化。

<figure><img src="../../../examples/contour-148.webp" width="1280" height="720" loading="lazy" alt="Studio 双栏文字绕开一只蓝闪蝶的轮廓" /><figcaption>Studio 原生示例，右栏文字绕开蝴蝶形状。</figcaption></figure>

## 从最简单的轮廓开始

`float` 接受一份占位描述和一个绘制回调。描述决定文字避开的区域，回调决定在该区域画什么。先用一个圆检查两者是否重合。

```rust
use islet_ui::*;

fn chapter(body: &str) -> Widget {
    let disc = Exclusion::new(Align::Center, 24., 108., 108.)
        .ellipse()
        .gap(10.);
    RichText::new(font(17.))
        .line_height(27.)
        .min_lane(58.)
        .text(body)
        .float(disc, |s, r| {
            s.dot(r.cx(), r.cy(), r.w.min(r.h) * 0.5, rgb(0x225AE9));
        })
        .into_element()
}
```

`gap` 给图形留出呼吸空间。`min_lane` 跳过过窄的文字通道。默认的 `max_fraction` 会把图形宽度限制在列宽的一半。缩窄窗口时，注意用回调拿到的实际尺寸作画。

## 移动插图而不重复准备段落

为不规则插图准备闭合的矢量轮廓。`Silhouette` 会把每个水平带内的左右边界保留下来。一个带里的内部孔洞仍然排除文字。图片含透明外边距时，让轮廓和图像使用同一个坐标系。

```rust
use islet_ui::*;

fn illustration(text: &str, art: Image, outline: &Path) -> PreparedRich<'static, ()> {
    let bounds = Exclusion::new(Align::Start, 12., 160., 120.)
        .path(outline).gap(8.);
    RichText::new(font(16.))
        .text(text)
        .float(bounds, move |s, r| s.image(r, &art))
        .prepare()
}

fn drag(page: &mut PreparedRich<'_, ()>, x: f32, y: f32) {
    if let Some(figure) = page.figure_mut(0) {
        figure.offset = x;
        figure.top = y;
    }
}
```

在指针移动时调用 `drag`，下一次绘制使用 `PreparedRich::draw` 或 `draw_columns`。改变位置无需重复构建轮廓和塑形数据。正文或字体变化后重新准备。

## 让文本跨越页面

`columns` 按数组顺序消费区域。维护一个游标，直到 `finished`。换一页时复用游标。下面以返回的页数验证一个常被忽略的边界条件。

```rust
use islet_ui::*;

fn page_count(layout: &InlineLayout) -> Option<usize> {
    let frame = rect(0., 0., 620., 380.);
    let columns = [rect(0., 0., 300., 380.), rect(320., 0., 300., 380.)];
    let mut cursor = InlineCursor::default();
    let mut pages = 0;
    while !cursor.finished() {
        let before = cursor;
        layout.columns(&mut cursor, frame, &columns, |_| {});
        if cursor == before { return None; }
        pages += 1;
    }
    Some(pages)
}
```

如果一整页都放不下一行，继续循环也不会前进。返回 `None` 后可以提高行框、缩小过高的行内图片，或者给出明确提示。希望末页两栏大致等高时，在消费前把游标副本和可变的列数组交给 `balance_columns`。返回 `false` 时保留原布局。

对照[网页示例的实现](../browser/)和[原生轮廓源码](https://github.com/streetartist/Islet/blob/main/islet-ui/examples/studio/specimen.rs)。
