# Islet 框架指南

[English](README.md) · 简体中文 · [仓库首页](../README.zh-CN.md)

用 Rust 构建原生应用。可以从一棵组件树开始，在同一棵树里放原生输入、虚拟列表、自绘图形和 HLSL 材质。Windows 后端使用 DirectWrite、Direct2D 和 DirectComposition。没有 WebView 依赖。

## 先跑一个窗口

本版的原生后端支持 Windows 10 / 11 x64。开发环境使用 Rust stable MSVC、Visual Studio 的 C++ 桌面开发工具与 Windows SDK。在 Islet 仓库或独立 SDK 的根目录运行下面的命令。

```powershell
cargo run --locked --release -p islet-ui --example counter
```

[计数器](examples/counter.rs) 的核心可以写成下面这样。独立包里的 `starter` 还演示了第二个窗口。

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("计数器").size(380., 240.).run(|cx| {
        let count = cx.state("count", || 0u32);
        col![
            text(format!("已记录 {} 次", count.get())).heading(),
            cx.button("再记一次", move || count.update(|n| *n += 1)),
        ].gap(16.).padding(24.)
    })?;
    Ok(())
}
```

将现有项目接入 SDK 时，在应用的 `Cargo.toml` 中添加 `islet-ui = { path = "../islet-ui" }`。按应用与框架的实际相对位置调整路径。本版按源码和锁文件交付，示例及启动项目均使用本地依赖。

| 要做的事 | 从这里看起 |
| --- | --- |
| 学习组件和事件 | [计数器](examples/counter.rs) |
| 主题、下拉菜单、模态框、滑杆、十万条色板 | [Gallery](examples/gallery/view.rs) |
| 共享状态、多个校样窗口、一个设置窗口 | [Desk](examples/desk.rs) |
| 图文流动、贝塞尔路径、光影和播放控制 | [Studio](examples/studio/mod.rs) |
| 只测排版、构建和绘制列表的 CPU 时间 | [Performance](examples/performance.rs) |
| 后台工作取消和错误恢复 | [任务测试](tests/jobs.rs) |

## 组件与状态

- `window(...).run(view)` 自动管理事件循环、局部状态、后台任务、键盘焦点和按需重绘。`view` 收到 `&mut Scope`，返回 `Widget`。普通 Rust 函数就是组件。需要独立状态作用域时用 `component(...)`，需要重复或重排时为兄弟节点提供稳定的 `.key(业务标识)`。
- `row!`、`col!` 和 `stack!` 返回普通 `Element`。可以直接使用 `row().child(...)`、`.children(iter)`、`.maybe(...)`、`.when(...)` 或可选的 `ui!` 宏。Flex 和 Grid 使用 Taffy，尺寸采用逻辑像素。`cx.constraints()` 与 `cx.below(width)` 读取根布局约束。局部自绘用 `canvas` 拿实际内容矩形。
- `cx.state(key, init)` 返回可克隆的 `Signal<T>`。用 `get` 读取小值，用 `with` 就地读取大对象。`set` 会跳过相等的值，`update` 适合就地修改。`peek` 读取时不订阅。`Memo` 缓存依赖计算。`cx.remember` 可保留非响应式对象。
- `cx.effect` 在依赖变化或组件卸载时执行清理。状态键在当前组件和类型内唯一，条件分支消失后会释放。列表项要把编辑内容等长期数据放到业务模型，虚拟列表的屏幕外组件可被回收。
- `cx.button` 适合固定调用点。循环中优先使用 `cx.action(稳定键, 文本, 回调)`，避免同一行代码产生多个相同操作标识。`cx.handler` 可以接收拖动、滚动、上下文操作等 `Interaction`。

对于集中式状态机，可用 `Element<'a, Action>` 绑定自定义操作枚举并实现 `win::Application`。这一层可以在构建时借用数据。`Commands::tracked` 配合信号和 `invalidate(id)` 按窗口刷新。`Retained` 保留布局结果，使用未被跟踪的数据时调用 `invalidate`。`Scene` 用于自绘和直接命中测试。自定义宿主绘制浮层时应在 `finish` 前从上一帧调用 `retain_popups`，再完成一次 `finish`。默认宿主已处理。

## 主题和形状

```rust
use islet_ui::*;
let theme = Theme::light()
    .corner_radius(0.)
    .style("Button", Style::new().radius(6.).min_height(40.))
    .style("Primary", Style::new().background(rgb(0x20543e)))
    .type_scale(1.05);
let submit = button(1u8, "保存").class("Primary").radius(3.).theme(theme);
```

默认圆角可以全局关闭。优先顺序从高到低依次为实例、样式类、控件类型、主题默认值。`Window::radius` 控制外框，`title_bar(false)` 允许自绘标题栏。`Theme::provide` 存放类型化的设计参数，子树可以覆盖。主题可通过 `Signal<Theme>` 和 `Window::bind_theme` 共享。路径和自定义画布保留作者给出的形状。

## 窗口管理模式

每扇窗口独立选择管理方式。运行 [双模式示例](examples/window_modes.rs)，点击「显示悬浮条」，再拖动主窗口到屏幕边缘。顶部悬浮条保持居中，主窗输入的文字会同步到悬浮条。

```powershell
cargo run --locked -p islet-ui --example window_modes
```

| 入口 | 窗口行为 |
| --- | --- |
| `window("主窗口")` | 默认 `WindowMode::Native`。首次显示按锚点定位，之后跟随 Windows 给出的客户区。加上 `.resizable(320., 240.)` 启用系统缩放与最大化，保留自绘标题栏。 |
| `window("面板").mode(WindowMode::Custom)` | 框架按场景管理几何，保留框架拖动、调整大小和最大化逻辑。 |
| `popup("悬浮条")` | 自管模式预设，无标题栏、置顶、隐藏任务栏入口。可加 `.anchor(Anchor::Top)`。 |

`.mode(...)` 只选择谁管理位置和尺寸。`.title_bar(false)` 隐藏内置标题栏，也会移除内置拖动区和最大化按钮。`.taskbar(false)` 隐藏任务栏入口。`.passive(true)` 保留点击且不主动激活窗口，`.click_through(true)` 则让鼠标穿透整个窗口。固定尺寸窗口默认没有系统缩放和最大化能力。

实现 `win::Application` 时，原生窗口通过 `WindowSpec::min_size` 声明缩放能力。首次布局自行选择尺寸，之后按 `Display::native` 中的 `client` 和 `maximized` 绘制。自绘标题栏通过 `View::caption` 提供逻辑坐标。动态顶部浮层用 `WindowSpec::popup` 和 `View::stable_top` 保持展开和收起时的中心位置。

## 多窗口

在视图构建时取 `let windows = cx.window()`，把这个轻量句柄移入回调。`windows.open` 每次创建一个原生窗口，`windows.open_once("settings", spec, view)` 复用指定键的窗口。关闭后再开会得到新身份。不同窗口的焦点、输入、动画和组件树独立。需要同步的内容显式克隆同一个 `Signal`。详情见 [Desk](examples/desk.rs)。

| 场景 | 用法 |
| --- | --- |
| 限定最小尺寸 | `window("校样").size(624., 398.).resizable(410., 300.)` |
| 定位和置顶 | `.anchor(Anchor::Center)`、`.always_on_top(true)` |
| 未保存时暂缓关闭 | `.on_close_requested(move || ...)` 返回 `false`，确认后再调 `windows.close()` |
| 关闭收尾 | `.on_closed(...)` 每个已挂载窗口清理一次 |
| 修改标题和窗口状态 | `set_title`、`maximize`、`restore`、`toggle_maximize`、`minimize`、`focus` |
| 退出策略 | 默认最后一扇窗口关闭时退出。`close_on_escape(false)` 可关闭 Esc 退窗行为。显式 `quit()` 直接结束应用 |

同一工作区共用渲染设备和后台工作队列。`Window::hardware(false)` 在启动根窗口时选择软件路径。`Window::snapshot` 可离屏输出 PNG。离屏快照没有可操控的真实窗口，也不会主动启动后台任务。

## 输入、滚动和可访问性

`cx.input` 和 `cx.entry` 用于单行输入，Windows EDIT 处理输入法与编辑，DirectWrite 负责显示。`cx.selectable` 或 `text(...).wrap().selectable(...)` 支持多行静态文本的鼠标选择、方向键、Shift 扩选、Ctrl+A 和 Ctrl+C。输入框内容不会作为普通标签镜像给 UI Automation。

内置控件包括按钮、开关、复选框、分段选择器、滑杆、进度、选单、提示和模态框。`Popup::menu` 与 `Popup::dialog` 提供浮层，Esc 优先退出浮层。Tab 和 Shift+Tab 遍历焦点，焦点滚出视口时会尝试显示目标。Windows 后端借助 AccessKit 发布可见控件和文本，并接收点击、焦点与滑杆值操作。自绘内容要提供语义角色、操作和标签。几何图形自身无法表达业务语义。

- 固定行高用 `cx.list`，需要共享滚动位置时用 `cx.list_at`。自定义状态机可用 `VirtualList::fixed`。
- 变高列表用 `RowHeights` 和 `VirtualList::indexed`，插入、排序或测量后用稳定业务键恢复滚动锚点。参考 [列表测试](tests/list.rs)。
- 自绘区可用 `Scene::interact` 或 `interact_path`。`Element::indicator` 在当前解算出的子项矩形间移动，适合分段选择器。`matched` 适合需要跨位置连续变形的图元。

## 后台任务与图像

`cx.resource(key, deps, work)` 根据依赖启动工作，结果是 `Resource::Idle`、`Pending`、`Ready` 或 `Failed`。工作闭包需要可跨线程发送，参数只带普通数据。长操作可检查取消令牌。依赖更换或组件卸载后，晚到的结果会被丢弃。需要自管线程时，由 `Proxy::send` 唤醒 UI。不要在绘制回调里做磁盘或网络 I/O。

```rust
use islet_ui::*;
fn photo(cx: &mut Scope<'_>) -> Widget {
    match cx.image_resource("cover", "cover.png", 1024) {
        Resource::Ready(img) => picture(&img)
            .size(340., 210.).image_fit(ImageFit::Cover)
            .image_position(0.5, 0.3).radius(14.),
        Resource::Failed(_) => text("无法读取封面"),
        _ => text("正在加载封面"),
    }
}
```

Windows 使用 WIC 读取第一帧。`Image::decode` 和 `load` 保留尺寸，`decode_thumbnail` 和 `load_thumbnail` 限制最长边。输入上限 64 MiB，解码结果最多 33,554,432 像素。`Image::rgba` 接收未预乘的 RGBA。画布与组件都支持等比包含、裁切铺满、仅缩小和拉伸。二维码、像素图可选 `.nearest()`。

## 排版与图文绕排

同一个 `Paragraph` 可以反复测量。测量和换行读取已准备好的字形簇与断行点。需要绘制时才创建行字符串。有性能要求的视图可把准备结果保存在 `cx.remember` 或模型中，文本或字体变化时更新。

```rust
use islet_ui::*;
let p = Paragraph::prepare("山海之间，风吹过树梢。", font(17.).wrap());
let mut layout = p.layout(260.);
let hit = layout.hit_test(pt(42., 10.));
let caret = layout.caret_in(hit.row, hit.byte);
layout.reflow(420.);
```

| 工作 | 接口 |
| --- | --- |
| 测量和选宽 | `natural_width`、`min_width`、`measure`、`balanced_width` |
| 获取字形簇 | `segments`，含 UTF-8 区间、类型、推进宽度、双向层级与换行机会 |
| 改变每行宽度 | `flow` 或 `next_line`，用 `LineCursor` 保存断点 |
| 分页、分栏 | `Paragraph::columns`，富文本用 `InlineLayout::columns`、`balance_columns` 和 `InlineCursor` |
| 取文本 | `materialize` 返回原区间，`display_line` 和 `display_fragment` 处理零宽空格和断行时才显示的软连字符 |
| 命中与选区 | `ParagraphLayout::hit_test`、`caret_in`、`selection`、`draw` |
| 多种字体、内嵌图像、交互链接 | `RichText`、`TextSpan`、`inline`、`image`、`link`、`action` |
| 轮廓绕排 | `Exclusion` 支持矩形、椭圆和路径，`figure_mut` 调整浮动对象，`min_lane` 跳过狭窄区域 |

偏移量以 `Paragraph::text()` 的 UTF-8 字节为单位。`WhiteSpace::Normal` 折叠空白，`PreWrap` 保留换行和制表符。`WordBreak::KeepAll` 减少东亚文字之间的常规断行，容器太窄时仍允许按簇紧急换行。手动分页时应确保区域至少容纳一整行，超高的内嵌对象应先缩放，避免始终无法推进游标。

[轮廓示例](examples/studio/specimen.rs) 演示如何让两栏文字围绕可拖动的矢量图流动。[混排测试](tests/typography.rs) 覆盖软连字符、跨列游标和大图与文字共行。

## 路径、动效和材质

`Path::svg` 接受 SVG 路径数据。`Path` 可与 Kurbo 的 `BezPath` 互转，支持轮廓、命中、合适的路径间插值和弧长测量。`MeasuredPath` 提供采样、切线方向、最近点和局部截取。`Scene::text_on_path` 沿路径放置装饰字，`kinetic_text` 对字形簇应用位置、旋转、缩放与透明度。需要上下文连接的文字优先整体变换段落。

- `Timeline::spring` 适用于可中断状态变化。`playback` 控制播放速率，零速率暂停。`Clip`、`Cue`、`Ease`、`Playhead` 组合关键帧、分段时间和错峰入场。
- `Shader::new` 接受应用自带的可信 HLSL 源码。`.uniform(0, [1., 0., 0., 1.])` 为第一个向量槽赋值，索引可选 0 至 3。`.live(60)` 申请动画刷新，`.interactive()` 让指针随画布更新。静态材质无需申请持续刷新。
- 自定义材质写 `float4 shade(float2 uv)`，返回未预乘的 sRGB 颜色和透明度。框架提供 `time`、`pointer`、`size`、`resolution`、`scale` 与 `params[4]`。具体约定见 [材质接口](support/material_contract.rs) 和 [示例着色器](examples/gallery/lagoon.hlsl)。

在独立包的 `starter/build.rs` 中可以这样预编译应用的材质。

```rust
#[path = "../islet-ui/support/islet_build.rs"]
mod islet_build;

fn main() {
    islet_build::material("cloud", "src/cloud.hlsl");
}
```

在 `starter/src/main.rs` 里用 `islet_ui::material!("cloud", "cloud.hlsl")` 取回材质，传给 `.material(...)` 或 `Scene::shader`。构建脚本从 Windows SDK 查找 `fxc.exe`，也可以用 `ISLET_FXC` 指定。框架预编译公共顶点程序。自带材质示例与上述做法会同时嵌入像素程序和原始 HLSL。没有可用编译器或驱动不接受预编译程序时会尝试运行时编译。`ISLET_RUNTIME_SHADERS=1` 用于测试源码路径。

Windows 材质后端以 D3D11 功能级别 11_0 和 Shader Model 5 为目标。硬件不能运行材质时可尝试 WARP。软件绘制可能更慢。编译或绘制失败时可以设置 `Shader::fallback`，并用 `FrameInfo::shader_failures` 监测失败。GPU 纹理缓存按窗口和尺寸复用，每次提交之后最多保留 32 张、共 128 MiB。普通图像缓存另有 32 MiB 上限。

## 诊断和验证

```powershell
cargo test --locked --release -p islet-ui --all-targets
cargo test --locked --release -p islet-ui --doc
cargo run --locked --release -p islet-ui --example performance
cargo run --locked --release -p islet-ui --example gallery -- --export previews
cargo run --locked --release -p islet-ui --example desk -- --square
cargo run --locked --release -p islet-ui --example studio -- --contour
cargo run --locked --release -p islet-ui --example studio -- --reel --export previews --movie
```

`--movie` 需要 PATH 上提供 FFmpeg 和 libx264，生成 1280 × 720、60 fps 的无声演示。只导出静态 PNG 可以省去 `--movie`。Gallery 的 `--trace 文件名.csv` 和 Studio 的 `--profile 文件名.csv` 可记录本机渲染阶段。`Ctrl+Shift+F12` 切换控件调试层。`Window::on_frame` 可以观察构建、提交、更新区域、材质与缓存统计。提交耗时只覆盖应用提交过程，不能直接当作显示器帧率。

原生回归脚本均以新启动的示例为目标。构建完示例后，在工作区根目录执行。若设置了 `CARGO_TARGET_DIR`，请把示例路径改为对应的输出目录。

```powershell
cargo build --locked --release -p islet-ui --examples
./scripts/islet-access.ps1 -Exe ./target/release/examples/counter.exe
./scripts/islet-gallery.ps1 -Exe ./target/release/examples/gallery.exe
./scripts/islet-windows.ps1 -Exe ./target/release/examples/desk.exe
./scripts/islet-resize.ps1 -Exe ./target/release/examples/desk.exe
```

## 第一版边界

原生窗口仅覆盖 Windows。其他系统没有同等的窗口、读屏或 DirectWrite 排版后端。富文本支持显示、内嵌对象、链接和分页布局。跨段落富文本编辑、完整文档格式读写及其历史管理仍需应用层实现。复杂双向文字、字体回退、输入法和辅助技术应使用目标语言与设备复核。读屏组件接口测试无法覆盖全部真实读屏软件。

[第三方声明](NOTICES.txt) 包含框架使用的主要库和许可。
