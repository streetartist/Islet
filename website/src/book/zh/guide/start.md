---
title: "快速开始"
description: "先运行一个有两个窗口的小应用，再用十几行 Rust 写一个可用键盘操作的计数器。"
keywords: "install start hello world 安装 开始 入门 下载 cargo counter rustup"
---

## 准备开发环境

Islet 用 Rust 函数描述界面。1.0 提供的原生后端支持 Windows 10 / 11 x64。使用其他系统时，可以先试[浏览器示例](../../#lab)，或查看[平台支持](../platforms/)。

在本机准备三样东西。

- [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)，勾选「使用 C++ 的桌面开发」和 Windows SDK。
- 用 [rustup](https://rustup.rs/) 安装 Rust stable，使用 MSVC 工具链。
- [Git](https://git-scm.com/downloads)。也可以[下载源码 ZIP](https://github.com/streetartist/Islet/archive/refs/heads/main.zip)，解压后在含有 `Cargo.lock` 的目录打开 PowerShell。

新开一个终端检查工具链。

```powershell
rustc -vV
cargo -V
```

`host` 一行应为 `x86_64-pc-windows-msvc`。如果装了多个工具链，可给下面的 Cargo 命令加上 `+stable-x86_64-pc-windows-msvc`，例如 `cargo +stable-x86_64-pc-windows-msvc -V`。

## 运行启动工程

使用 Git 时，先取回源码。用 ZIP 的读者可以跳过这两行。

```powershell
git clone https://github.com/streetartist/Islet.git
cd Islet
```

从仓库根目录运行。第一次要下载依赖并编译，请等到终端出现 `Running`。

```powershell
cargo run --locked --release -p islet-starter
```

主窗口里有「海上日出」和一个「打开预览」按钮。点开预览，再把主窗口的标题改成「山间小径」。两个窗口应同时更新。再次点「打开预览」，已打开的窗口会回到前台。

<figure><img src="../../../examples/starter.webp" width="460" height="310" loading="lazy" alt="启动工程的标题输入框显示海上日出，下面是打开预览按钮" /><figcaption>启动工程的主窗口。在标题栏下面输入文字即可修改这份校样。</figcaption></figure>

> 想先看更完整的应用？关掉两个窗口，再运行 `cargo run --release --locked -p islet-ui --example gallery`。拖动天空，切换主题，然后跳到色板末尾。

## 写自己的第一个视图

保存好对启动工程的改动。用下面这份完整程序替换 `starter/src/main.rs`，不用改依赖。

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Islet").size(360., 220.).run(view)?;
    Ok(())
}

fn view(cx: &mut Scope<'_>) -> Widget {
    let count = cx.state("count", || 0u32);

    col![
        text(format!("Notes · {}", count.get())).heading(),
        cx.button("Add a note", move || count.update(|n| *n += 1)),
    ]
    .gap(16.)
    .padding(24.)
}
```

再次运行 `cargo run --locked --release -p islet-starter`。窗口里应该显示 `Notes · 0`。单击按钮，数字变成 1。再用 Tab 把焦点移到按钮上，按空格，数字继续增加。

<figure><img src="../../../examples/counter.webp" alt="Islet 原生窗口，标题 Notes · 0 下有 Add a note 按钮" width="360" height="220" loading="lazy" /><figcaption>示例的首帧，由同一个视图函数离屏绘制。</figcaption></figure>

## 一次点击发生了什么

1. `window` 创建窗口配置。`run` 接管事件循环，在需要刷新时调用 `view`。
2. `cx.state` 用当前组件和键 `"count"` 定位状态。初始化函数只在需要创建状态时执行。这里若换成普通的 `let mut count = 0`，每次重新构建视图都会丢掉上次的值。
3. `count.get()` 读取数字并记录依赖。`move` 把信号句柄交给回调，按钮因此能在 `view` 返回后继续修改原来的值。
4. `update` 在原值上加一。依赖它的视图重新求值，新的 `text` 就有了新的内容。原生事件循环继续管理焦点和输入。

## 试一试

加一个「清零」按钮。两个回调都要持有同一个状态，先在 `col!` 之前用 `let reset = count.clone();` 复制句柄。再把下面这一项放在第一个按钮后面。

```text
cx.button("Reset", move || { reset.set(0); }),
```

若出现 `use of moved value`，检查 `clone` 是否发生在第一个 `move` 闭包之前。这里克隆的是信号句柄，两个按钮看见同一份计数。

接下来可以[跟着教程做一个调色台](../../tutorial/palette/)，也可以[接入已有 Cargo 工程](../integrate/)。遇到链接器、字体或窗口问题，按现象查[故障排查](../troubleshooting/)。
