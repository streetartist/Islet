---
title: "测试、快照与交付"
description: "从一次可以重复的操作开始，分别验证逻辑、像素和真实输入，最后在干净环境运行发布构建。"
keywords: "test CI delivery release debug screenshot inspector 快照 测试 发布 调试 检查器 导出"
---

## 先测试状态变化

在 `starter/src/main.rs` 的末尾加入这个测试。它把点击时的状态更新从窗口中拿出来，验证克隆句柄仍指向原来的值。

```rust
#[test]
fn reset_updates_the_view_model() {
    let count = islet_ui::Signal::new(0u32);
    let reset = count.clone();
    count.update(|n| *n += 1);
    assert_eq!(reset.get(), 1);
    reset.set(0);
    assert_eq!(count.get(), 0);
}
```

```powershell
cargo test --locked --release -p islet-starter reset_updates_the_view_model
```

把 `count.clone()` 临时换成 `islet_ui::Signal::new(0u32)`，第一条断言就会失败。恢复后，再把真实业务逻辑收进函数，直接测试这个函数。

## 保存离屏快照

把下面的程序存到 `starter/examples/receipt.rs`，从仓库根目录运行。它用软件渲染生成同一张卡片的两个版本。固定输入、字体环境、主题和缩放才能比较不同构建。

```rust
use islet_ui::{win::window, *};

fn receipt(_: &mut Scope<'_>) -> Widget {
    col![
        text("Receipt").heading(),
        text("Prints  ·  3"),
        text("Total  ·  $24").bold(),
    ].gap(12.).padding(24.)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    for (file, theme) in [("day.png", Theme::light()), ("night.png", Theme::dark())] {
        window("Receipt").size(340., 210.)
            .hardware(false)
            .theme(theme)
            .snapshot(file, 1.5, receipt)?;
    }
    Ok(())
}
```

```powershell
cargo run --locked --release -p islet-starter --example receipt
```

检查 `day.png` 和 `night.png` 中的文字、边距、颜色与裁剪。再把 `1.5` 换成 `1.0`。快照捕获一次渲染，不会等网络、后台任务或输入法。提供已加载的数据，避免将系统时钟和随机值带进图像。

官网的[截图生成器](https://github.com/streetartist/Islet/blob/main/web-demo/examples/render-guides.rs)直接引用各课的视图函数，避免展示代码与截图用两套实现。

## 验证原生交互

1. 运行 `cargo run --locked --release -p islet-ui --example gallery`。按 Ctrl+Shift+F12 打开检查器，移动指针查看命中区域，再按一次退出。
2. 参照[键盘检查清单](../access/)测试焦点、弹出菜单与读屏名称。把窗口拖到另一块缩放不同的显示器，验证点击位置。
3. 运行完整测试。宿主与 GPU 测试需要可用的桌面环境。用 [material.rs](https://github.com/streetartist/Islet/blob/main/web-demo/tests/material.rs) 对照同一材质的运行时编译和预编译结果。

```powershell
cargo test --locked --release --workspace --all-targets
cargo run --locked --release -p islet-web-demo --example render-guides -- target/guide-images
```

## 准备发布构建

先用 `cargo build --locked --release -p islet-starter` 编译。默认程序在 `target/release/islet-starter.exe`。设置过 `CARGO_TARGET_DIR` 时改用对应目录。额外使用的字体、图片和外部文件都要在发布清单中有明确位置。

换到没装开发工具的测试机，从不同工作目录启动程序。确认资源定位、权限、DPI、显卡回退与退出行为。核对 [MIT 许可证](https://github.com/streetartist/Islet/blob/main/LICENSE)、[第三方声明](https://github.com/streetartist/Islet/blob/main/islet-ui/NOTICES.txt)和自带资源的分发条件。
