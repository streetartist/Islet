# Islet 官网

[English](README.md) · 简体中文 · [项目主页](../README.zh-CN.md)

网站使用 Astro 生成静态文件。中英文指南、示例、站内搜索和按 Rust 签名生成的 API 页面都随站点发布。三个交互示例从同一站点按需加载 WebAssembly 模块。

## 本地开发

使用 Node.js 22.19 或更新的 22.x 版本以及 npm。在仓库根目录执行。

```sh
cd website
npm ci
npm run dev
```

打开 Astro 打印的本地地址。`/zh/` 和 `/en/` 可以直接进入对应语言。访问根路径时优先使用上一次选择的语言，其次使用浏览器语言。

```sh
npm run check
npm run build
npm test
npm run test:browser
```

- `check` 检查 Astro 组件与 TypeScript。`build` 输出到 `dist/`。
- `test` 检查生成的 HTML、资源、语言配对、锚点、搜索结果、API 条目、分享图，并实际调用 WebAssembly。完整仓库中还会检查指向源码的链接。
- `test:browser` 用本地 Chrome 访问静态文件，测试语言切换、键盘、主题保留、代码复制、交互示例、图片查看与部分 axe 规则。需要时用 `ISLET_CHROME` 指定 Chromium 程序路径。真实设备和读屏体验仍需单独检查。
- `npm run make:cards` 从正在运行的开发服务器生成两张 1200 × 630 分享图。若端口不同，将 `ISLET_SITE` 设为以斜杠结尾的本地地址。

## 修改一篇指南

成对的 Markdown 放在 [src/book](src/book)。两种语言使用相同的路径，二级标题按内容一一对应。切换语言时按标题顺序定位。新增章节需要在 [book.ts](src/lib/book.ts) 中登记，并在文件顶部填写标题、简介和搜索关键词。Rust 代码块应可独立编译，依赖上下文的片段使用 `text`。

语言列表和链接助手在 [site.ts](src/lib/site.ts)。文件名、方法 ID、源码路径与代码示例在不同语言中保持一致。各语言的搜索索引从章节、示例和 API 数据自动生成。

## 更新框架相关内容

回到仓库根目录，按[项目说明](../README.zh-CN.md)准备当前原生后端的开发环境。

```sh
node scripts/check-snippets.mjs
rustup target add wasm32-unknown-unknown
node scripts/build-web-demo.mjs
cargo test --release --locked -p islet-web-demo
```

第一个脚本编译两套 README 及两种语言指南中的 Rust 示例，并运行带断言的测试。构建脚本更新 `website/public/islet.wasm`。Rust 负责文字绕排、行高索引和材质参数，浏览器负责绘制，详见[官网里的 Islet](src/book/zh/guide/browser.md)。

[网页代码片段](src/examples/native.rs)应与[测试过的原生视图](../web-demo/src/native.rs)同步。HLSL 示例和 [Gallery](../islet-ui/examples/gallery/lagoon.hlsl) 保持一致。用 `cargo run --locked --release -p islet-web-demo --example render-guides -- target/guide-images` 重新导出教程截图，然后将无损 WebP 文件写入 `public/examples`。

[原生演示程序](../web-demo/examples/lab.rs)直接调用首页展示的三个函数。在支持的原生宿主上，从仓库根目录导出六张截图。

```sh
cargo run --locked --release -p islet-web-demo --example lab -- --snapshot target/lab-en
cargo run --locked --release -p islet-web-demo --example lab -- --zh --snapshot target/lab-zh
```

把它们转成无损 WebP，保存为 `public/examples/lab-{en,zh}-{shaders,flow,rows}.webp`。程序内嵌的 `web-demo/examples/morpho.png` 是首页蝴蝶插画的 PNG 版本。修改 Rust 示例时，记得核对[示例链接](src/lib/usage.ts)。每条记录包含章节名、能唯一定位代码块的一小段代码和涉及的 API。找不到对应代码块时，构建会报错。

公开 API 变化后，在当前支持的原生宿主上运行 rustdoc。提取脚本需要 Python 3.10 以上版本和 `beautifulsoup4`。

```sh
cargo doc --release --locked --no-deps -p islet-ui
python scripts/api-index.py
```

检查 `src/data/api.json` 的差异。在同目录的 `guide-map.json` 和 `member-notes.json` 同步更新双语说明。本站索引列出库根和 `win` 的声明、固有方法及 trait 声明项。完整实现列表可通过 `cargo doc --open` 查看。

在指南中用行内代码写出 `cx.state` 或 `Image::decode`，每节首次提及时会自动链接到对应的参考页。手写的 Markdown 链接优先。在 `member-notes.json` 里也可以用反引号标出 `Signal::with` 等名字。构建时会对照 API 索引检查带类型名的引用。

## 自行部署

构建时通过 `SITE_ORIGIN` 指定 HTTPS 源站，`BASE_PATH` 指定路径前缀。例如项目主页使用 `https://streetartist.github.io` 和 `/Islet`。默认部署到根目录。只需发布 `dist/` 下的文件。用 GitHub Pages 分支部署时保留 `.nojekyll`。为 WebAssembly 设置 `application/wasm`，并允许目录索引。

## 资源与许可

扁平蝴蝶是 Islet 的标志。玻璃蝴蝶是为本站生成的原创 AI 插画。应用截图来自 Islet 视图。随站点分发的西文字体 [Inter](public/fonts/inter.txt)、[Manrope](public/fonts/manrope.txt) 和 [JetBrains Mono](public/fonts/jetbrains-mono.txt) 使用 SIL 开源字体许可。中文使用系统字体。源码遵循[项目许可](../LICENSE)。
