---
title: "多窗口与生命周期"
description: "打开任意数量的文档窗口，复用唯一的设置窗口。选择共享哪些数据，以及何时可以关闭窗口。"
keywords: "Window WindowHandle open_once lifecycle preview closing on_close_requested"
---

## 每种窗口应该有几个

- `windows.open` 每次创建一个窗口，适合独立文档、快照和并排对比。
- `windows.open_once` 用键查找已有窗口。找到后把它带到前台，适合设置、检查器和单份实时预览。关闭后再调用会创建新的窗口。
- `cx.window()` 返回当前窗口的句柄。在视图里取得它，在事件回调里使用。

## 让预览一直跟着主窗口

这个例子里，两个窗口共享标题，每扇窗口保留自己的焦点和选择状态。把它放进启动工程就可以运行。

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Editor").size(450., 260.).run(|cx| {
        let host = cx.window();
        let title = cx.state("title", || "January".to_owned());
        col![
            cx.input("Title", &title),
            cx.button("Preview", move || {
                let shared = title.clone();
                host.open_once("preview", window("Preview").size(360., 210.), move |cx| {
                    cx.selectable("title", shared.get()).heading().padding(24.)
                });
            }),
        ].gap(14.).padding(20.)
    })?;
    Ok(())
}
```

把标题读操作移到 `open_once` 外面，会捕获当时的字符串。把读取留在预览视图中，可以持续接收更新。若要把两扇窗口的主题也联系起来，参阅[主题共享](../themes/)。

## 防止误关未保存的文档

关闭请求到达时，用外部信号判断能否离开。允许关闭返回 `true`。需要用户确认时返回 `false`，同时把确认界面置为可见。下面用选择行代替弹窗，以便观察状态。

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dirty = Signal::new(true);
    let asking = Signal::new(false);
    let (check, prompt) = (dirty.clone(), asking.clone());

    window("Draft").size(390., 260.)
        .on_close_requested(move || {
            if !check.get() { return true; }
            prompt.set(true);
            false
        })
        .run(move |cx| {
            if !asking.get() {
                return text("Try closing this window.").padding(20.);
            }
            let host = cx.window();
            let (discard, cancel) = (dirty.clone(), asking.clone());
            col![
                text("Discard this draft?"),
                cx.button("Keep editing", move || { cancel.set(false); }),
                cx.button("Discard", move || {
                    discard.set(false);
                    host.close();
                }),
            ].padding(20.).gap(10.)
        })?;
    Ok(())
}
```

选择丢弃时先清除脏标记。若要“保存并关闭”，先等保存成功，再执行同样两步。把注销外部订阅、统计窗口数等一次性操作放到 `on_closed`。

## 宿主边界

每个窗口都有自己的根视图、焦点和动画状态。根窗口决定设备选项，如 `hardware(false)`。同一工作区的窗口共享渲染设备与任务队列。默认关闭最后一扇窗口时退出。`close` 只关闭目标窗口，`quit` 用于结束应用。

不要在 `view` 内再次调用 `run`。如果只需要导出图像，使用 [Window::snapshot](../../api/win-struct-window/#method-snapshot)，不必打开可见窗口。
