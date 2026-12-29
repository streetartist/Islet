---
title: "版本记录"
description: "查看 1.0.0 的能力范围、当前限制和升级前需要保留的基线。"
keywords: "release notes 1.0.0 version download changelog 版本更新 下载 日志 源码 限制"
---

## Islet 1.0.0

首个开源版本以 Rust 源码分发。框架包为 `islet-ui`，`islet-starter` 提供启动工程，`islet-web-demo` 连接官网演示和原生示例。请用[快速开始](../start/)里的克隆或 ZIP 方式运行。

| 范围 | 从哪里开始 |
| --- | --- |
| 组件 | [信号、派生值和清理](../state/)、[后台任务](../jobs/) |
| 布局 | [Flex 与 Grid](../layout/)、[变高虚拟列表](../lists/) |
| 文字 | [段落准备与命中](../typography/)、[轮廓绕排与分页](../flow/) |
| 绘制 | [矢量路径](../drawing/)、[动画](../motion/)、[控件材质](../shaders/) |
| 应用 | [多窗口](../windows/)、[自定义主题](../themes/)、[无障碍](../access/) |

## 使用边界

Islet 以跨平台为目标。当前原生后端的支持范围见[平台支持](../platforms/)。网站上的 WebAssembly 演示复用了框架核心中的部分计算。原生输入控件提供单行编辑。复杂文档编辑需要应用处理文档模型、撤销和跨段落选择。

[示例库](../../examples/)提供运行命令与对应源文件。API 中的签名按本站所用源码版本生成，开发分支后续可能变化。

## 固定版本与升级

记录当前提交及 `Cargo.lock`。维护自己的应用时，把依赖固定到已验证的源码修订。Git 用户可用下面的命令记录版本。使用 ZIP 时保留对应提交的下载地址。

```powershell
git rev-parse HEAD
cargo test --locked --release --workspace --all-targets
cargo run --locked --release -p islet-ui --example performance
```

升级前后在同一环境运行[测试与快照](../testing/)。检查输入、布局、字体和材质。用[性能指南](../performance/)区分工作量变化与计时波动。完整改动见[提交历史](https://github.com/streetartist/Islet/commits/main/)。
