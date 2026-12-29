---
title: "画布、路径与命中"
description: "在组件树里画图表、轨迹和不规则按钮，让可见形状、点击区域和焦点提示对齐。"
keywords: "Path measuredpath canvas svg kurbo scene role 命中 自绘 画布"
---

## 先拿到布局矩形

`canvas` 和文本、按钮一样参与布局。闭包收到本次绘制的 `Scene`、布局矩形和交互响应。先检查宽高，位置使用矩形的原点。

```rust
use islet_ui::*;

fn meter(value: f32) -> Widget {
    canvas(move |s, r, _| {
        s.fill(r, 6., rgb(0xDBE5FB));
        let w = r.w * value.clamp(0., 1.);
        if w > 0. {
            s.fill(rect(r.x, r.y, w, r.h), 6., rgb(0x2457EA));
        }
    }).height(12.).fill_width()
}
```

这个条形图只负责显示。要让用户调整数值，用带有范围、步长与键盘操作的 `cx.slider`。不要把每帧执行的绘制闭包当作状态修改回调。

## 同一条路径用于绘制与交互

下面的菱形按钮只接受形状内部的点击。先用 `Path::svg` 解析路径数据，再将它映射到实际布局框。`fit` 会分别缩放两条轴。需要保持原比例时，先计算一个等比例目标矩形。

```rust
use islet_ui::*;

fn diamond(action: Handler) -> Widget {
    let path = Path::svg("M50 0 L100 50 L50 100 L0 50 Z").unwrap();
    canvas(move |s: &mut Scene<Handler>, r, _| {
        let shape = path.fit(r);
        let response = s.interact_path(action.clone(), &shape, Role::Button, "Select");
        let ink = if response.hovered { rgb(0x1542BE) } else { rgb(0x285FFF) };
        s.path(r, shape, ink, 0.);
    }).size(64., 64.)
}
```

示例中的 `unwrap` 只用于固定的内置路径。导入用户文件时用 `Result` 报告解析错误。对绘制应用 `Scene::transform` 时，把 `interact_path` 放在同一个回调里。再给键盘用户补上[焦点提示](../access/)。

## 按长度而非参数取样

用同一条曲线画路线、计算进度点、判断指针离路线多远。`measure` 的结果可以保留到路径本身变化时。

```rust
use islet_ui::*;

fn track() {
    let path = Path::svg("M0 90 C50 0 120 0 180 90").unwrap();
    let guide = path.measure();
    let halfway = guide.sample(0.5);
    let visible = guide.trim(0.0, 0.5);
    if let Some((fraction, distance)) = guide.nearest(halfway) {
        assert!((fraction - 0.5).abs() < 0.01);
        assert!(distance < 0.1);
    }
    let _ = (visible, guide.pose(0.5));
}
```

`sample` 和 `trim` 使用 0 到 1 的弧长比例。`pose` 还给出切线方向，角度单位是弧度。`nearest` 返回比例和逻辑像素距离。需要精确的描边几何时，可使用 `stroke_outline` 或通过 `to_kurbo` 和 `from_kurbo` 操作曲线。

## 控制绘制范围

`clipped` 限制局部绘制，`opacity` 和 `transform` 在闭包结束后恢复原值。为描边、柔光和阴影保留足够大的包围盒。否则区域边缘看似随机消失，尤其是在滚动和局部更新时。自定义的裁切和命中也要在不同缩放比例下验证。
