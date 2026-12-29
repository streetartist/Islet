//! cargo run --release -p islet-ui --example counter
#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use islet_ui::{win::window, *};
    window("Islet")
        .size(380., 265.)
        .theme(Theme::dark())
        .run(|cx| {
            let name = cx.state("name", String::new);
            let count = cx.state("count", || 0);
            let greeting = name.with(|s| {
                if s.is_empty() {
                    "你好，Islet".to_owned()
                } else {
                    format!("你好，{s}")
                }
            });
            col![
                text(greeting).heading(),
                cx.input("输入名称", &name),
                cx.button(format!("计数  ·  {}", count.get()), move || count
                    .update(|n| *n += 1))
            ]
            .padding(22.)
            .gap(14.)
        })
}
#[cfg(not(windows))]
fn main() {}
