---
title: "一帧是怎样产生的"
description: "从点一次按钮开始，沿着事件、状态、布局和绘制走一遍。理解这些阶段，可以判断一段代码该写在哪里。"
keywords: "Scope Widget Element Signal Paint Layout lifecycle 架构 原理"
---

## 先认清三个对象

| 对象 | 生命周期 | 适合做什么 |
| --- | --- | --- |
| [Scope](../../api/struct-scope/) | 这次构建期间借用 | 获取组件状态、注册回调、读取约束 |
| [Signal](../../api/struct-signal/) | 任一持有者仍保留句柄时 | 引用可变的数据，跟踪读取关系 |
| [Widget](../../api/type-widget/) | 当前描述的视图树 | 声明子节点、风格、布局和动作 |

`Widget` 是 `Element<'static, Handler>` 的别名。它所持有的回调可能在函数返回很久之后才执行。因此把拥有所有权的值、信号的克隆或窗口句柄移进闭包。`&mut Scope` 只用于构建。

## 跟踪一个开关

把下面的函数作为启动工程的根视图。开关启用时出现说明文字，关闭时这行文字从树里移除。

```rust
use islet_ui::*;

fn view(cx: &mut Scope<'_>) -> Widget {
    let details = cx.state("details", || false);
    column()
        .child(cx.toggle("Details", &details))
        .maybe(details.get().then(|| text("Saved locally").secondary()))
        .gap(12.)
        .padding(20.)
}
```

1. 初次构建时，`details` 是 `false`。`get` 记录了一次依赖读取，`maybe` 收到 `None`。
2. 用户用鼠标或键盘切换。内置控件通过处理器更新同一个 `Signal<bool>`。
3. 观察者检测到版本变化。重新求值时，`maybe` 得到一行文字。布局求解器根据约束分配位置。
4. 绘制阶段把文本、背景和命中区域记录到 `Scene`。宿主把画面提交给渲染后端。

改变大小或主题也可能重新构建视图。在构建阶段写文件、发送请求或开启窗口，可能导致相同操作重复发生。把这些动作放在明确的回调中。

## 选择合适的更新成本

普通的 `get` 和 `with` 会记录 `Phase::Layout`。内容、可见性或文字大小发生变化时用它们。只读绘制参数时，可以在绘制闭包内部用 `read(Phase::Paint)`。下面的圆角色块即使换色也保持相同的大小。

```rust
use islet_ui::*;

fn chip(color: Signal<Color>) -> Widget {
    canvas(move |scene, bounds, _| {
        let ink = color.read(Phase::Paint);
        scene.fill(bounds, 8., ink);
    })
    .size(60., 36.)
}
```

不要把决定 `.width`、行数或换行的值标成只重绘。若读取发生在绘制闭包外，闭包可能捕获过期的快照。

## 应该把代码放在哪

| 任务 | 入口 |
| --- | --- |
| 从数据生成控件树 | 普通视图函数或 `component` |
| 保存本地草稿 | `cx.state` |
| 启动并清理订阅 | `cx.effect` |
| 读取缩略图 | `cx.image_resource` |
| 点击后打开窗口 | `cx.button` 的闭包与 `cx.window()` |
| 精确绘制像素 | `canvas` 的回调或 `Shader` |

进一步阅读[状态与生命周期](../state/)、[后台任务](../jobs/)和[性能测量](../performance/)。
