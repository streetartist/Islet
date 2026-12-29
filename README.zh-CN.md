<div align="center">
  <img src="docs/assets/islet.svg" width="108" alt="" />
  <h1>Islet</h1>
  <p><strong>用 Rust 构建原生界面。控件、排版和着色器共用一棵组件树。</strong></p>
  <p><a href="README.md">English</a> · 简体中文</p>
  <p><a href="https://streetartist.github.io/Islet/zh/">官网</a> · <a href="https://streetartist.github.io/Islet/zh/guide/">文档</a> · <a href="https://streetartist.github.io/Islet/zh/tutorial/">动手教程</a> · <a href="https://streetartist.github.io/Islet/zh/examples/">示例库</a> · <a href="https://streetartist.github.io/Islet/zh/api/">API 参考</a></p>
</div>

Islet 是一套为跨平台应用设计的 Rust 原生 UI 框架。你可以先放一个普通按钮，再让光线跟着指针移动。按钮依然保留键盘焦点和点击行为。在同一个窗口里，段落能绕着曲线路径重新排版，列表也可以只构建目前看得见的部分。

![Gallery 的日落场景和实时主题控件](docs/assets/gallery.png)

*Gallery 实际窗口。拖动太阳、切换主题或跳到第十万组色板，观察预览和控件如何一起变化。*

可以先试[在线示例](https://streetartist.github.io/Islet/zh/#lab)。拖动太阳，让文字沿蝶翼的轮廓排版，或跳到第十万组色板。示例把 Islet 核心中的部分算法编译成 WebAssembly，由浏览器绘制。详见[实现原理](https://streetartist.github.io/Islet/zh/guide/browser/)。

## 运行第一个窗口

**1.0 的平台支持**　首个原生后端支持 Windows 10 / 11 x64。核心库的跨平台检查结果和后续方向见[平台支持](https://streetartist.github.io/Islet/zh/guide/platforms/)。

安装 [Rust stable MSVC](https://rustup.rs/)、[Visual Studio C++ 桌面开发工具](https://visualstudio.microsoft.com/visual-cpp-build-tools/) 和 Windows SDK。在 PowerShell 中运行

```powershell
git clone https://github.com/streetartist/Islet.git
cd Islet
cargo run --locked --release -p islet-starter
```

点击「打开预览」，再回到主窗口修改标题。两个窗口会同步更新。反复点按钮会聚焦同一扇预览窗口。首次构建会下载锁定的依赖。

想从空白开始？把 [starter/src/main.rs](starter/src/main.rs) 的内容替换为下面的代码，再运行最后一条命令。

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Islet").size(360., 220.).run(|cx| {
        let count = cx.state("count", || 0u32);
        col![
            text(format!("已记录 {} 次", count.get())).heading(),
            cx.button("再记一次", move || count.update(|n| *n += 1)),
        ].gap(16.).padding(24.)
    })?;
    Ok(())
}
```

`cx.state` 通过组件内的键保留数值。`get` 让视图订阅变化，按钮闭包里的 `update` 修改数值并请求更新。在同一父组件中重排多行数据时，给每一行指定稳定的 `.key(id)`。

## 做一个调色台

[四节动手课](https://streetartist.github.io/Islet/zh/tutorial/)从一个色块开始，逐步做出带实时预览窗口的 RGB 调色台。每一步都可以独立运行。下面两条命令分别打开第一课和最终版本。

```sh
cargo run --locked --release -p islet-starter --example palette
cargo run --locked --release -p islet-starter --example polish
```

[第一块色板](starter/examples/palette.rs) · [接入滑杆](starter/examples/mix.rs) · [实时预览](starter/examples/preview.rs) · [复制和重置](starter/examples/polish.rs)

## 从一个问题开始

| 要做的事 | 可以运行的示例 | 建议先试的改动 |
| --- | --- | --- |
| 学习输入与状态 | [counter](islet-ui/examples/counter.rs) | 输入一个名字，再点计数按钮。把 `Theme::dark()` 换成 `Theme::light()`。 |
| 自定义控件和材质 | [gallery](islet-ui/examples/gallery/view.rs) | 在「色板」里跳到末项。查看 [HLSL](islet-ui/examples/gallery/lagoon.hlsl) 如何读取参数。 |
| 处理多窗口 | [desk](islet-ui/examples/desk.rs) | 打开两扇校样窗口，改一次主题，再按不同顺序关闭窗口。 |
| 图文环绕与动画 | [studio](islet-ui/examples/studio/specimen.rs) | 拖动轮廓，看相邻文字逐行重排。 |
| 本机测量 | [performance](islet-ui/examples/performance.rs) | 改变行高，比较实际构建的行数与 CPU 用时。 |

例如，要看排版和动画，运行

```powershell
cargo run --locked --release -p islet-ui --example studio
```

把 `studio` 替换成表里的任意示例名即可。应用内的示例文案目前主要为中文。

### 在本机运行首页示例

[Islet Lab](web-demo/examples/lab.rs) 把首页的三个 [Rust 视图](web-demo/src/native.rs)放进同一扇可调大小的窗口。可以先在网页上试试[图文绕排](https://streetartist.github.io/Islet/zh/#tab-flow)，再运行原生版本，拖动滑杆改变蝴蝶与文字的间距。

```powershell
cargo run --locked --release -p islet-web-demo --example lab -- --zh
```

去掉 `-- --zh` 可以切换到英文。修改绕排轮廓、导出快照的具体步骤见[示例指南](https://streetartist.github.io/Islet/zh/guide/browser/)。

## 接入已有工程

当前以源码方式分发。让应用目录与 `islet-ui` 目录同级，在应用的 `Cargo.toml` 里加入本地依赖。

```toml
[dependencies]
islet-ui = { path = "../islet-ui" }
```

- **组件**。`Scope`、`Signal` 和普通 Rust 函数管理状态。Taffy 处理 Flex 与 Grid，主题可以在任意子树覆盖。
- **排版**。准备一次段落，改变宽度时重复使用字形簇。`RichText` 支持混排、链接、内嵌对象和路径绕排。
- **绘制**。`Scene` 记录绘制和命中。Windows 后端使用 DirectWrite、Direct2D、DirectComposition，HLSL 材质使用 D3D11。
- **输入**。Windows EDIT 处理单行输入，AccessKit 发布辅助功能语义。自绘控件需要显式提供角色、标签和操作。

## 测量与验证

一次 Release 测量中，准备过的 2,072 个 Unicode 标量值在宽度变化时重排中位数为 5.5 µs。十万行列表示例最后一次只构建 19 行。测试平台为 Core Ultra 9 285H，统计 CPU 端工作，未计入 GPU 和屏幕显示。查看 [原始数据](docs/benchmarks.txt) 或自行复测。

```powershell
cargo run --locked --release -p islet-ui --example performance
cargo test --locked --release -p islet-ui --all-targets
cargo doc --locked --no-deps -p islet-ui --open
```

继续阅读[框架指南](islet-ui/README.zh-CN.md)、[性能测量方法](https://streetartist.github.io/Islet/zh/guide/performance/)和[官网源码](website/README.zh-CN.md)。在[可搜索的 API 参考](https://streetartist.github.io/Islet/zh/api/)里，每个声明都可以跳到实现它的代码。

## 支持范围与贡献

建议将状态、布局和视图函数与窗口入口分开。当前平台的窗口接口集中在 `islet_ui::win`。富文本引擎提供显示与布局，完整的文档编辑、持久化和撤销历史由应用负责。

欢迎提交问题和小范围改动。请附最小示例、系统版本、显示缩放和预期结果。渲染问题请附截图并标明是否启用硬件加速。详见[贡献指南](CONTRIBUTING.zh-CN.md)。

依据 [MIT](LICENSE) 许可分发。请保留原有许可与[第三方声明](islet-ui/NOTICES.txt)。
