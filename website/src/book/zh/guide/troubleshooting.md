---
title: "故障排查"
description: "按看到的现象缩小范围。先用仓库里的最小例子重现，再改动一个变量进行对照。"
keywords: "troubleshooting errors blank crashes link.exe LNK1181 报错 故障 编译 无响应 错误 乱码 GPU"
---

## 链接失败或找不到 win

在仓库根目录运行以下命令。最后一行会编译并启动最小示例。

```powershell
rustc -vV
cargo -V
git rev-parse --short HEAD
cargo run --locked --release -p islet-starter --example notes
```

- **link.exe 或 LNK1181。** 先查看 `host`。原生示例使用 `x86_64-pc-windows-msvc`。检查 Visual Studio 的 C++ 桌面工作负载、x64 工具与 Windows SDK。重开开发者终端，再试一次。
- **could not find win。** 检查 `.cargo/config.toml` 的 `build.target` 和命令行中的 `--target`。当前只有原生宿主提供这个模块。其他目标可以单独检查核心库，参见[平台支持](../platforms/)。
- **找不到 islet-ui 或 support。** 核对应用 `Cargo.toml` 的相对路径，保留完整的 `islet-ui` 目录。使用 ZIP 时可以跳过 Git 命令。
- **锁文件需要更新。** 原仓库先确认分支和文件是否匹配。自己的应用新增依赖后先让 Cargo 生成自己的锁文件，检查改动后再使用 `--locked`。

## 点击无效或状态自己重置

1. 用 Ctrl+Shift+F12 检查指针处的命中区域。临时移除上层覆盖物。如果键盘能操作而点击无效，检查裁剪、变换和命中范围。
2. 在事件回调内记录一次 `signal.revision()`。值变了但画面没变，确认视图使用了 `get` 或 `with` 订阅。`peek` 不会订阅。
3. 调整窗口大小。如果连计数也回到初始值，检查是否每次调用视图都新建 `Signal`。把初始值交给 `cx.state`。
4. 排序后输入框串行，检查 `.key(id)` 和 `cx.action(id, ...)` 是否使用记录自身的稳定标识。滚出屏幕后依然要保留的草稿应放在父模型中。

## 文字溢出或绕排不动

先移除固定高度，给文本明确的可用宽度并开启 `.wrap()`。容器需要缩小时检查最小宽度。以较长的英文地址、中文标点和大字号一起测试。

绕排时确认图形和文字使用同一套逻辑坐标。若形状覆盖所有可用宽度，先缩小图形。分页循环中记录开始和结束游标。游标没有前进就停止循环，增加列宽或高度后再试。参见[轮廓绕排](../flow/)。

## 图片空白或材质只有纯色

- 先用固定色填充相同的矩形，确认它有面积且在裁剪区域内。
- `Resource::Failed` 要显示具体错误。核对工作目录、解码上限和 `image_resource` 的标识。离屏快照需要已经加载好的图片。
- 给材质加一个醒目的回退色，对照 `FrameInfo::shader_failures` 和 `.hardware(false)` 的表现。运行[指针高光测试](../shaders/)，确认编译器、入口函数、参数和 Alpha 都正确。
- 只有网页湖面效果较简单时，检查浏览器是否能创建 WebGL 上下文。参见[官网里的 Islet](../browser/)。

## 报告一个可复现的问题

在 [GitHub Issues](https://github.com/streetartist/Islet/issues) 提供最小源码、运行命令、预期结果和实际结果。附上源码版本、Rust 版本、系统、缩放和显卡信息。输入问题补充键盘布局及输入法。删除日志中的用户名、私有路径和密钥，截图只保留相关窗口。
