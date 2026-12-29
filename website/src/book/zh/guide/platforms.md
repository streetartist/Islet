---
title: "平台支持与路线图"
description: "Islet 以跨平台为设计目标。这里分开列出核心库能通过的编译检查、已有的原生后端和网页示例的运行范围。"
keywords: "platform roadmap windows macOS linux Android wasm 跨平台 兼容 原生"
---

## 当前支持

| 目标 | 1.0 的验证范围 |
| --- | --- |
| Windows 10 / 11 x64 | 提供原生窗口、输入、文本、无障碍、绘制和 GPU 材质。启动工程与原生示例使用这个后端。 |
| Linux x64 | 通过核心库的目标平台类型检查。尚未提供桌面窗口后端。 |
| Android arm64 | 通过核心库的目标平台类型检查。尚未提供原生应用宿主。 |
| WebAssembly | 官网将 Islet 的部分核心逻辑编译到浏览器。页面使用浏览器自己的输入和绘制。 |
| 其他目标 | 尚无发布的原生后端或兼容性承诺。 |

[API 索引](../../api/?scope=core)可以按核心库和[原生宿主](../../api/?scope=host)筛选。同一类型也可能横跨两层。例如，`Image::rgba` 可以直接接收像素，而 [`Image::decode`](../../api/struct-image/#method-decode) 由当前宿主提供。要让同一段界面代码接收多种来源的图片，可把解码留给平台入口，再把 `Image` 传给视图。

窗口、输入和图形设备需要平台适配。能够编译库，只说明对应目标可以检查这些 Rust 类型和实现。原生窗口还需要在真实设备上验证输入法、焦点、字体、无障碍和渲染。

## 复现核心库检查

在仓库根目录运行。指令选择 `islet-ui` 的库目标。它们不会生成可启动的 Linux 窗口或 Android 安装包。

```powershell
rustup target add x86_64-unknown-linux-gnu aarch64-linux-android wasm32-unknown-unknown
cargo check --locked -p islet-ui --lib --target x86_64-unknown-linux-gnu
cargo check --locked -p islet-ui --lib --target aarch64-linux-android
cargo check --locked -p islet-ui --lib --target wasm32-unknown-unknown
```

主页的实际演示见[浏览器如何运行 Islet](../browser/)。这里的 `wasm32-unknown-unknown` 构建没有启动桌面窗口。

## 准备可移植的应用

- 用普通 Rust 类型保存业务数据，让视图函数返回 `Widget`。把 `win::window` 限制在入口或宿主模块。
- 文件选择、剪贴板和通知等能力通过回调传入。测试时可以换成内存中的实现。
- 为自定义材质提供回退颜色。保留与具体着色语言无关的颜色、时间、位置参数。
- 使用逻辑尺寸和约束。文本测量、输入法和键盘行为要由每个后端分别验证。

## 后续方向

后续工作面向更多原生宿主，重点是复用组件、布局与交互逻辑，分别验证窗口生命周期、输入、文字塑形、读屏语义和渲染。暂未承诺具体平台的发布顺序与日期。若你有新平台用例，欢迎在 [GitHub Issues](https://github.com/streetartist/Islet/issues) 说明设备、输入方式和最需要运行的例子。
