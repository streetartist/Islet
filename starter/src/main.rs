#![cfg_attr(windows, windows_subsystem = "windows")]
use islet_ui::{win::window, *};

fn main() {
    let app = window("我的应用")
        .size(460., 310.)
        .resizable(320., 260.)
        .theme(Theme::light().corner_radius(10.));
    if let Err(error) = app.run(home) {
        win::alert("启动失败", &error.to_string());
    }
}

fn home(cx: &mut Scope<'_>) -> Widget {
    let title = cx.state("title", || "海上日出".to_owned());
    let windows = cx.window();
    let shared = title.clone();
    col![
        text("我的第一份校样").heading(),
        cx.input("输入标题", &title),
        text(title.get()).secondary(),
        spacer(),
        cx.button("打开预览", move || {
            let value = shared.clone();
            windows.open_once(
                "preview",
                window("实时预览").size(460., 290.).resizable(285., 190.),
                move |cx| {
                    card()
                        .child(cx.selectable("title", value.get()).heading())
                        .center()
                        .padding(24.)
                },
            )
        }),
    ]
    .gap(14.)
    .padding(22.)
}
