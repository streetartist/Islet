---
title: "控件与输入"
description: "把输入框、按钮、选择器与弹窗接到数据上。给重复的动作稳定身份，并让用户可以用键盘完成同一件事。"
keywords: "button checkbox toggle input IME edit keyboard handler select segment dialog popup 键盘 焦点 输入法 弹窗"
---

## 先选合适的控件

| 任务 | 入口 | 数据 |
| --- | --- | --- |
| 输入单行文字 | `cx.input` | `Signal<String>` |
| 输入并按 Enter 确认 | `cx.entry` | 字符串信号与提交函数 |
| 开关一项设置 | `cx.toggle`、`cx.checkbox` | `Signal<bool>` |
| 选择一项 | `cx.segments`、`cx.select` | `Signal<usize>`，从 0 开始 |
| 调一个连续数值 | `cx.slider` | `Signal<f32>`、范围与步长 |
| 选择并复制静态文本 | `cx.selectable` | 稳定键与显示文本 |

单行编辑使用宿主的原生编辑能力。多行段落支持显示和选择。做文档编辑器时，还要自行设计文档模型、光标编辑和撤销栈。

## 把草稿和已提交值分开

下面的预览只在用户提交后变化。输入时可以自由修改草稿，空白内容不会覆盖已经保存的标题。

```rust
use islet_ui::*;

fn title_editor(cx: &mut Scope<'_>) -> Widget {
    let draft = cx.state("draft", String::new);
    let saved = cx.state("saved", || "Untitled".to_owned());
    let label = saved.get();
    col![
        text(label).heading(),
        cx.entry("Title", &draft, move |value| {
            let next = value.trim();
            if !next.is_empty() {
                saved.set(next.to_owned());
            }
        }),
        text("Press Enter to apply").caption(),
    ].gap(12.).padding(20.)
}
```

用中文输入法测试时，先选词再确认最终内容。不要把每个原始按键都当成提交事件。`entry` 把提交与字符编辑分开。

## 列表里的按钮要有身份

`cx.button` 的便捷身份来自构建位置。在同一行代码循环创建按钮时，用 `cx.action` 指定动作键，再用 `.key` 标识布局里的元素。两种键各自解决一个问题。

```rust
use islet_ui::*;

fn choices(cx: &mut Scope<'_>) -> Widget {
    let choice = cx.state("chosen", || 0u64);
    let buttons = [4u64, 9, 12].into_iter().map(|id| {
        let value = choice.clone();
        cx.action(("choose", id), format!("Page {id}"), move || {
            value.set(id);
        }).key(id)
    });
    column().child(text(format!("Page {}", choice.get())))
        .children(buttons).gap(10.)
}
```

## 关闭一个对话框

点击按钮设置状态，再由视图决定是否挂载浮层。让取消按钮和系统的关闭动作共用一个处理器，才能保证按 Esc 与点击关闭得到同样结果。

```rust
use islet_ui::*;

fn help(cx: &mut Scope<'_>) -> Widget {
    let visible = cx.state("help", || false);
    let open = visible.clone();
    let trigger = cx.button("Help", move || { open.set(true); });
    if !visible.get() { return trigger; }

    let dismiss = Handler::click("dismiss-help", move || { visible.set(false); });
    let body = card()
        .child(text("Tab moves focus. Space activates a button.").wrap())
        .child(button(dismiss.clone(), "Close"))
        .padding(20.).gap(16.);
    trigger.popup(Popup::dialog(dismiss, body))
}
```

确认弹窗打开时焦点不会落到背景，关闭后能继续使用原控件。需要让整行可点击、支持自绘图形或读屏时，参阅[无障碍与焦点](../access/)。
