# 参与 Islet

[English](CONTRIBUTING.md) · 简体中文

从最接近问题的示例开始。尽量让每次改动都能独立复现、验证和评审。运行原生示例前，按 [README](README.zh-CN.md) 准备当前后端的工具链。修改官网只需 Node.js 和 npm，步骤见[站点指南](website/README.zh-CN.md)。

## 反馈问题

1. 提供 Islet 提交号、`rustc -Vv` 的输出、操作系统与版本、显示缩放和能复现问题的最小程序。
2. 写清操作步骤、预期结果和实际结果。文字问题请附可公开的短样本与字体。渲染问题请附驱动版本、截图和根窗口使用 `.hardware(false)` 后的现象。
3. 上传前请移除私人路径、对话、用户数据、密钥和无关的桌面内容。

## 提交改动

请在独立分支开发，分开提交框架改动、自动生成的文件和无关的格式调整。行为变化请补充测试。修改界面后，请检查键盘操作、两种主题和至少两档显示缩放。

```powershell
cargo build --locked --release --workspace --all-targets
cargo test --locked --release --workspace --all-targets
node scripts/check-snippets.mjs
cargo doc --locked --no-deps -p islet-ui
```

性能改动需要在同一台电脑上对比前后两次 `cargo run --release --locked -p islet-ui --example performance`。请记录样本量与计时范围，区分 CPU 工作、提交用时和帧间隔。

修改公开 API 时，一起更新示例和中英文指南。提交时说明运行过的命令和未验证的部分。新增依赖和素材请保留第三方声明。
