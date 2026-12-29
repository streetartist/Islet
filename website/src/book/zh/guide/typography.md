---
title: "文字测量与重排"
description: "把字体塑形与断行分开。在宽度变化时重用排版数据，并用同一份布局处理选区、命中和光标位置。"
keywords: "paragraph typography reflow hit_test whitespace unicode text shaping 排版 文字 光标"
---

## 先确定需要哪一层

| 需要什么 | 可以从这里开始 |
| --- | --- |
| 标题、按钮说明、普通正文 | `text(value).wrap()` |
| 测量多种宽度、平衡标题行长 | `Paragraph` |
| 点到哪里、选中了什么 | `ParagraphLayout` |
| 混合字体、链接、行内对象、图形绕排 | [RichText 与 InlineLayout](../flow/) |

准备段落会计算字体相关的字形簇和可断行位置。拖动分隔线只改变可用宽度。把准备结果保存在视图外，或者用 `remember` 缓存，并在文本或字体变化时替换它。

## 只改变宽度时

下面的段落既有英文也有中文。`measure` 适合只取尺寸的场合。需要多次查询行信息时用 `layout`，之后在同一对象上 `reflow`。

```rust
use islet_ui::*;

fn widths() {
    let p = Paragraph::prepare(
        "Mountain mist · 山间晨雾。The light is changing.",
        font(17.).wrap(),
    );
    for w in [180., 270., 420.] {
        let metrics = p.measure(w);
        println!("{w}: {} lines, height {}", metrics.lines, metrics.height);
    }

    let mut page = p.layout(180.);
    page.reflow(420.);
    assert_eq!(page.rows().len(), p.measure(420.).lines);
}
```

`natural_width` 是自然排布所需的宽度。`min_width` 给出内在最小宽度。给短标题调用 `balanced_width(max)`，可以在不增加行数的前提下收窄文本块。请在目标系统和实际字体上测试，回退字体可能改变断点。

## 把坐标映射到文字

`hit_test` 接受相对于段落原点的坐标。用 `inside` 判断这次命中是否位于文字区域，保留 `row` 可以消除换行边界两边共用同一字节位置时的歧义。

```rust
use islet_ui::*;

fn inspect(page: &ParagraphLayout, point: Point) -> Option<(Rect, Vec<Rect>)> {
    let hit = page.hit_test(point);
    if !hit.inside { return None; }
    let caret = page.caret_in(hit.row, hit.byte);
    let mut highlight = Vec::new();
    page.selection(0..hit.byte, |r| highlight.push(r));
    Some((caret, highlight))
}
```

`byte` 是 `Paragraph::text()` 里的 UTF-8 字节偏移。汉字、带组合符的字母和表情序列都不能假定占一个字节。选区可能横跨多行，甚至同一行的多个矩形。保留 `selection` 返回的全部矩形。

## 保留空白与显示连字符

标签和文章常用 `WhiteSpace::Normal` 折叠空白。展示带缩进或制表符的内容时，显式选择 `PreWrap`。`KeepAll` 尽量减少东亚文字内部断行，空间过小时仍可能按簇紧急换行。

```rust
use islet_ui::*;

fn print_lines() {
    let p = Paragraph::with_options(
        "a\tb\nco\u{ad}operate", font(16.).wrap(),
        TextOptions { white_space: WhiteSpace::PreWrap, word_break: WordBreak::Normal },
    );
    for line in p.lines(62.) {
        if let Some(s) = p.display_line(&line) {
            println!("{s}");
        }
    }
}
```

`materialize` 返回原始字节范围。`display_line` 对软连字符和零宽空格做显示处理。复制和绘制可以需要不同的文本。测量与绘制应使用同一个字号、语言和行高。
