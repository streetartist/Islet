//! 同时运行可贴靠的主窗口和顶部自管悬浮条，两个窗口共享输入内容。

/// 创建普通桌面窗口，允许系统在最小尺寸范围内调整布局。
#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use islet_ui::{
        win::{popup, window, Anchor, WindowMode},
        *,
    };

    window("Islet · 双模式窗口")
        .mode(WindowMode::Native)
        .size(480., 280.)
        .resizable(320., 240.)
        .run(|cx| {
            let message = cx.state("message", || "正在播放".to_owned());
            let main = cx.window();
            col![
                text("顶部悬浮条").heading(),
                cx.input("要显示的文字", &message),
                cx.button("显示悬浮条", move || {
                    // 只共享信号，两个窗口各自维护位置、布局与焦点。
                    let value = message.clone();
                    main.open_once(
                        "island",
                        popup("Islet · 悬浮条")
                            .anchor(Anchor::Top)
                            .size(300., 48.)
                            .radius(24.)
                            .passive(true),
                        move |cx| {
                            let island = cx.window();
                            // 不激活的窗口仍可点击关闭，输入焦点留在主窗口。
                            row![
                                text(value.get()).flex(1.),
                                cx.button("收起", move || island.close())
                            ]
                            .padding((14., 6.))
                            .gap(8.)
                        },
                    );
                }),
                text("试试拖动主窗口到屏幕边缘，再修改文字。")
                    .secondary()
                    .wrap()
            ]
            .padding(20.)
            .gap(12.)
        })
}

/// 非 Windows 构建只检查示例入口，不创建桌面窗口。
#[cfg(not(windows))]
fn main() {}
