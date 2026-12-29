---
title: "无障碍与焦点"
description: "设计可以用鼠标、键盘和辅助技术操作的界面。为自绘内容补上明确的名称、角色、状态与动作。"
keywords: "accessibility a11y focus keyboard accesskit ui automation tab 无障碍 键盘 读屏"
---

## 复用已有语义

按钮、开关和滑杆已经有交互语义。要改变形状、颜色或添加材质，优先从这些控件开始。使用准确的动作名称。下面的按钮可由键盘触发，选项还会报告当前值。

```rust
use islet_ui::*;

fn options(cx: &mut Scope<'_>) -> Widget {
    let enabled = cx.state("high-contrast", || false);
    col![
        cx.checkbox("High contrast", &enabled),
        cx.button("Restore defaults", move || { enabled.set(false); })
            .radius(6.)
            .tooltip("Turn off high contrast"),
    ]
    .gap(12.)
}
```

颜色用于增强提示。错误要有可以读出的文本，选中状态不能只靠背景深浅。工具提示只能提供补充信息，因为部分用户不会将指针停在控件上。

## 为自绘形状提供动作

若普通控件无法表达形状，使用同一个几何区域画图和注册交互。下面用 `Role::Button` 和明确的动词标记按钮，收到焦点时加一圈边。

```rust
use islet_ui::*;

fn next_page(cx: &Scope<'_>, page: Signal<u32>) -> Widget {
    let action = Handler::click(("next", cx.id()), move || {
        page.update(|n| *n += 1);
    });
    canvas(move |s: &mut Scene<Handler>, r, _| {
        let response = s.interact(action.clone(), r, 10., Role::Button, "Next page");
        let p = s.palette();
        s.fill(r, 10., p.accent);
        s.text(r, "Next", font(16.).center(), p.on_accent);
        if response.focused {
            s.outline(r.inset(3.), 8., 2., p.on_accent);
        }
    }).size(120., 46.)
}
```

若同一作用域里需要多个下一页按钮，给每个动作再加一层记录 ID。多边形按钮可使用 `interact_path`，详见[画布与命中](../drawing/)。

## 走完一次键盘路径

1. 暂时放开鼠标。用 Tab 与 Shift+Tab 在控件间来回移动，观察顺序和焦点指示。
2. 使用空格或 Enter 激活按钮，方向键调节滑杆。检查数值变化与可见刻度是否一致。
3. 打开对话框，Tab 不应进入后面的界面。按 Esc 后重新找到触发该对话框的按钮。
4. 窗口变窄后重复操作。检查滚动区域能否让当前焦点保持可见。
5. 使用目标系统的输入法输入中文，确认候选词提交后不会重复发送。

## 检查辅助技术实际读到的内容

当前原生后端用 AccessKit 向 UI Automation 发布语义。用系统辅助功能工具检查控件的名称、角色和值，再用真实读屏软件听一次。自绘路径不会自动获得业务名称。自动化测试能检查节点，无法替代实际阅读体验。

```powershell
cargo test --locked --release -p islet-ui --test widgets
cargo test --locked --release -p islet-ui --test host
```

测试前后也检查减少动效模式。连续动画停下时要保留必要的状态和提示。
