---
title: "动效与时间轴"
description: "为可中断的交互选择弹簧，为可定位的动画选择关键帧。把时间当成输入，支持暂停、拖动和减少动效。"
keywords: "Clip Ease Cue Timeline spring animation shader motion 动效 动画 弹簧"
---

## 先选时钟

| 目标 | 选择 | 原因 |
| --- | --- | --- |
| 切换选择、跟随目标位置 | `Timeline::spring` | 新目标能在运动过程中到来 |
| 预览、时间轴拖动、逐帧导出 | `Clip::at` | 相同时间输入得到相同值 |
| 连续运动、调速与暂停 | `Timeline::playback` | 每条轨道有独立累计时间 |
| 相邻项目错峰出现 | `Cue::stagger` | 由索引和间隔计算局部时间 |

先把“目标值”和“当前显示值”分开。用户完成操作时数据应该立刻生效，画面可以继续向目标靠近。

## 让指示器跟上选择

下面的标记根据布尔值横向移动。`animation_id` 把本地键限制在当前组件。若在同一作用域内创建多个指示器，还要把记录 ID 加进键里。

```rust
use islet_ui::*;

fn marker(cx: &Scope<'_>, selected: Signal<bool>) -> Widget {
    let key = cx.animation_id("marker");
    canvas(move |s, r, _| {
        let goal = if selected.read(Phase::Paint) { 1. } else { 0. };
        let t = s.input.timeline.spring(key, goal, 16.);
        s.fill(r, 12., rgb(0xDDE6FF));
        s.dot(r.x + 12. + t * (r.w - 24.), r.cy(), 9., rgb(0x2353DA));
    }).size(80., 24.)
}
```

把同一信号接到 `cx.toggle`，连续切换两次。标记会转向最新目标。控件的选中语义由布尔值决定，避免等动画结束才更新状态。

## 按时间定位

拖动时间轴时，把播放位置直接传给 `at`。用同一方法导出每一帧，无需等待真实时钟。

```rust
use islet_ui::*;

fn sample_frame(index: usize, fps: f32) -> Point {
    let path = Clip::new(pt(16., 60.))
        .to(0.36, pt(126., 60.), Ease::Smoother)
        .hold(0.20)
        .to(0.44, pt(126., 16.), Ease::Out);
    path.at(index as f32 / fps.max(1.))
}
```

这段运动共 1 秒。60 帧每秒时，第 24 帧落在停留段，位置应为 `(126, 60)`。`looped(time, true)` 可以往返播放。若关键帧在多帧间不变，将 `Clip` 存入模型或用 `cx.remember` 保留。

## 让一行标题依次出现

`kinetic_text` 为每个字形簇提供索引和边界。用索引偏移局部时间，再同时计算位移和透明度。

```rust
use islet_ui::*;

fn entrance(s: &mut Scene<Handler>, r: Rect, title: &Paragraph, time: f32) {
    s.kinetic_text(r, title, rgb(0x2460DB), |glyph| {
        let t = Cue(time).stagger(glyph.index, 0.025).progress(0.30, Ease::Out);
        Pose {
            offset: pt(0., (1. - t) * 12.),
            opacity: t,
            ..Pose::default()
        }
    });
}
```

对需要连写的文字，优先移动整个词或段落。为减少动效的用户直接采样完成状态，保证文字可读。暂停循环时把 `playback` 的速度设为 0，并停止不必要的主动刷新。
