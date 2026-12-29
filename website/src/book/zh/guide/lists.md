---
title: "虚拟列表与滚动"
description: "让十万行数据只构建视口附近的内容。先选固定行高，再处理可变高度、排序和滚动位置。"
keywords: "list virtual scroll overscan RowHeights visible 10万 性能 列表"
---

## 固定行高的起点

如果每行结构相同，使用 `cx.list`。它内部保存滚动偏移和可复用的列表实例。把字符串格式化和控件创建放在行构造函数内。

```rust
use islet_ui::*;

fn inbox(cx: &mut Scope<'_>) -> Widget {
    cx.list("inbox", 100_000, 48., |i| {
        row![
            text(format!("Message {}", i + 1)),
            spacer(),
            text("Saved").secondary(),
        ].key(i).padding(10.).align(Cross::Center)
    })
    .flex(1.)
}
```

这里的数据不会重排，所以索引可以当键。真实的收件箱会插入和删除消息，应改用消息 ID。列表需要有界的视口高度。放到一个无限展开的父容器里会破坏按需构建的前提。

## 实现跳转

用 `cx.list_at` 把偏移交给自己的信号。第 50,001 行的索引是 50,000。固定行高为 48 时，顶部位置是 `50_000 × 48` 个逻辑像素。

```rust
use islet_ui::*;

fn browse(cx: &mut Scope<'_>) -> Widget {
    let offset = cx.state("offset", || 0.0f32);
    let rows = cx.list_at("data", &offset, 100_000, 48., |i| {
        text(format!("Record {}", i + 1)).key(i).padding(10.)
    });
    col![
        cx.button("Jump to 50,001", move || { offset.set(50_000. * 48.); }),
        rows.flex(1.),
    ].gap(10.)
}
```

`VirtualList::fixed` 还允许直接配置 `overscan`。多保留几行可以减少视口边缘的变化，代价是额外构建和测量。先试试[虚拟列表示例](../../#tab-rows)，再按真实行复杂度测量。

## 行高变化时保住阅读位置

假设正在读第 21 行，列表顶部一张图片完成加载，第一行高了 40 像素。保持旧偏移会让正在读的文字往下跳。`preserve` 记录锚点，执行修改，再按同一行及行内距离恢复。

```rust
use islet_ui::*;

fn check_anchor() {
    let mut rows = RowHeights::new(0u64..1000, 48.);
    let mut scroll = rows.top(20) + 6.;
    rows.preserve(&mut scroll, 320., |index| {
        index.measure(0, 88.);
    });
    assert_eq!(scroll, rows.top(20) + 6.);
    let visible = rows.visible(scroll, 320., 2);
    assert!(visible.contains(&20));
}
```

把 `RowHeights` 与 `VirtualList::indexed` 配对。消息重排时用 `replace` 更新键顺序，原有测量可以按键复用。行高估计要接近实际值，测量更新可以集中在一次 `preserve` 内。

## 列表慢时先查哪里

- 打开列表前已经把所有行拼成字符串了。把格式化移入行构造闭包。
- 文本输入滚出视口后丢失。把草稿按业务 ID 保存在外层模型。
- 滚动每次都重新解码图片。把缩略图缓存和异步加载移到可复用的资源层。
- 同时打开几个列表却一起跳转。检查列表键与滚动信号是否意外复用。

[列表测试](https://github.com/streetartist/Islet/blob/main/islet-ui/tests/list.rs)里有行高变化、查找与滚动锚点的复现用例。
