---
title: "官网里的 Islet"
description: "拆开首页的三个演示，看看哪些计算来自 Rust、哪些工作交给浏览器，以及如何复现这份 WebAssembly 构建。"
keywords: "wasm WebAssembly WebGL HLSL demo browser"
---

## 数据怎样流动

选择[实时材质](../../#tab-lagoon)、[图文绕排](../../#tab-flow)或[虚拟列表](../../#tab-rows)。切换示例后复制地址，可以直接分享当前示例。浏览器只在示例靠近可见区域时加载 `islet.wasm`。模块与页面在本机交换数字和浮点数组。交互不需要远程渲染服务。

## 在原生窗口里运行

按[快速开始](../start/)准备环境，在仓库根目录运行下面的命令。

```powershell
cargo run --locked --release -p islet-web-demo --example lab -- --zh
```

<figure><img src="../../../examples/lab-zh-flow.webp" width="684" height="514" alt="Islet Lab 的中文图文绕排页，文字环绕蓝闪蝶，底部有图文间距滑杆" loading="lazy" /><figcaption>Islet Lab 原生示例。拉宽窗口或增加图文间距，观察左右两侧的换行位置。</figcaption></figure>

[窗口入口](https://github.com/streetartist/Islet/blob/main/web-demo/examples/lab.rs)把三个[原生视图函数](https://github.com/streetartist/Islet/blob/main/web-demo/src/native.rs)放进同一个窗口。首页的 Rust 代码就来自这三个函数。试着一次只改一个值，再运行同一条命令看结果。

- 在 `landscape` 里把 `radius(18.)` 改为 `radius(0.)`。湖面的轮廓变成直角，滑杆仍能控制太阳的位置。
- 在 `article` 里把 `.path(wing)` 改为 `.ellipse()`。插图保持不变，文字从沿翅膀边缘绕排改为沿椭圆绕排。
- 进入「虚拟列表」并点「末行」。末行编号为 `100000`。在 `palettes` 里改小 `100_000`，再次运行，检查新的末行。实际产品中应让按钮和列表共用行数常量。

切换到英文界面时，去掉命令末尾的 `-- --zh`。要导出三张原生快照，可在中文命令末尾添加 `--snapshot target/lab`。

## 图文绕排与分页

网页先用当前字体测量单词和中文标点组合的宽度。Rust 把每块测量值作为 `RichText::inline` 的输入，调用 `prepare`。蝴蝶轮廓由一条 SVG 路径生成 `Silhouette`。指针移动时，仅改变 `figure_mut(0)` 的位置和尺寸，再用 `InlineLayout::columns` 排版。

每当一页用完，就保留 `InlineCursor` 继续排下一页。Rust 把片段坐标和每页起点交还给 Canvas。页面负责绘制文字和移动图片。原生应用可以直接使用 `RichText::text` 和宿主的文字塑形。

## 十万行列表

`RowHeights` 存储行高与索引。滚动容器把偏移和视口高度交给 Rust。`visible(offset, height, 2)` 返回一个前闭后开的范围，向两侧多取最多两行。网页按差集增加或移除 DOM 节点。显示的“已构建”是当前实际保留的行元素数量。

跳到结尾时观察最后一项。它应该是 `100000`，滚动条也应到达底部。这个例子测不到原生控件绘制速度，相关数据见[性能测量](../performance/)。

## 实时材质

`Signal<Point>` 保存太阳的位置。`Ease::Smoother` 插值配色，`Shader::uniform` 把颜色和位置打包进四个向量。网页把 Gallery 的这一个 HLSL 文件适配为 GLSL 后交给 WebGL。禁用 WebGL 时，Canvas 2D 绘制简化的山水，继续响应拖动和切换配色。

这段适配仅服务于内置的湖面着色器。使用其他 HLSL 时请在原生后端验证。浏览器示例也没有模拟原生输入法、窗口和辅助技术。

## 在本地重建

从仓库根目录运行。脚本需要 Node.js 22 和 Rust。它会去掉编译机器路径，检查模块导入，并试跑一次文字排版和末页行号。

```powershell
rustup target add wasm32-unknown-unknown
node scripts/build-web-demo.mjs
cargo test --locked --release -p islet-web-demo
cd website
npm ci
npm run dev
```

对照阅读 [Rust 接口](https://github.com/streetartist/Islet/blob/main/web-demo/src/lib.rs)、[浏览器输入与绘制](https://github.com/streetartist/Islet/blob/main/website/src/lib/lab.ts)和[原生视图](https://github.com/streetartist/Islet/blob/main/web-demo/src/native.rs)。
