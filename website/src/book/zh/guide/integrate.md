---
title: "接入已有工程"
description: "从现有 Cargo 项目打开第一个 Islet 窗口。让窗口、业务状态和可移植的视图各自有清楚的边界。"
keywords: "install Cargo.toml dependencies 依赖 Git integration"
---

## 确定目录结构

假设你在维护 `sketch`，现在要给它加一个预览窗口。从项目的父目录克隆 Islet，让两个仓库并列。这个例子不要求把现有应用移入框架的工作区。

```text
dev/
  Islet/
    islet-ui/
      Cargo.toml
      src/
      support/
      examples/
  sketch/
    Cargo.toml
    src/main.rs
```

还没有项目时可以从空目录复现。已有 `sketch` 的读者略过 `cargo new`。

```powershell
git clone https://github.com/streetartist/Islet.git
cargo new sketch
cd sketch
cargo add islet-ui --path ../Islet/islet-ui
```

检查应用的 `Cargo.toml`。路径相对于这份清单解析。若已经有 `[dependencies]`，把依赖加到原有小节里。

```toml
[dependencies]
islet-ui = { path = "../Islet/islet-ui" }
```

保留完整的 `islet-ui` 目录。它的 `build.rs` 还会读取 `support` 和示例材质文件。单独复制 `src` 会漏掉构建输入。

## 把启动和视图分开

这是最小的单文件接入。放到新工程的 `src/main.rs`。已有事件循环的应用，可以先把下面的程序作为独立的 `src/bin/preview.rs` 运行，用它验证视图。

```rust
use islet_ui::*;

fn view(cx: &mut Scope<'_>) -> Widget {
    let title = cx.state("title", || String::from("Sketch"));
    col![
        text(title.get()).heading(),
        cx.input("Title", &title),
    ]
    .padding(20.)
    .gap(12.)
}

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    win::window("Preview").size(420., 240.).run(view)?;
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This example needs a native window backend.");
}
```

在新工程目录执行 `cargo run`。如果用了独立二进制，执行 `cargo run --bin preview`。修改输入框时，顶部标题会跟着变化。`run` 会在当前线程启动事件循环，不能把它当作每帧执行的渲染函数。

## 为团队固定依赖

新工程首次执行 `cargo check` 后，提交应用自己的 `Cargo.lock`。路径依赖的源码可以由团队约定检出的提交或 Git 子模块固定。也可以用 Git 依赖，给 `rev` 指定经过验证的提交。下面这条可以替换路径依赖。

```toml
[dependencies]
islet-ui = { git = "https://github.com/streetartist/Islet.git", rev = "e7d3162e4fa75fd50f9bdcffe1e1c7ce7188f485" }
```

`e7d3162` 是本指南能使用的 1.0.0 提交。升级时更新引用、重新检查锁文件，然后执行自己的窗口冒烟测试。若要自定义 HLSL 预编译，需要访问 `support/islet_build.rs`，使用完整本地检出最方便。

## 确认链接的是哪一份

在应用根目录执行以下命令。`tree` 应只列出你想用的那份 `islet-ui`。出现“同名类型不相等”时，先排查多个来源。

```powershell
cargo tree -i islet-ui
cargo check --locked
cargo run --locked
```
