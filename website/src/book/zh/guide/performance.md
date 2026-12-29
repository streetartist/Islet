---
title: "测量与优化"
description: "先分清一帧里哪些工作变慢了，再用可复现的小实验决定是否优化。包含 1.0 的测试条件、原始记录和复现命令。"
keywords: "benchmark profiling 性能 测量 优化 缓存 帧率 fps p50 p95 Retained FrameInfo"
---

## 复现实验

在仓库根目录运行[性能示例](https://github.com/streetartist/Islet/blob/main/islet-ui/examples/performance.rs)。固定电源模式和编译配置，关闭高负载程序。先让机器稳定下来，再重复几次，保留完整输出。

```powershell
cargo run --locked --release -p islet-ui --example performance
```

下表摘自 [1.0.0 原始记录](https://github.com/streetartist/Islet/blob/main/docs/benchmarks.txt)。测试机为 Core Ultra 9 285H，使用 x64 原生后端和 Release 构建。所有耗时均为 CPU 工作时间，包含列表绘制指令的记录，未计入 GPU 执行或屏幕呈现。p50 是中位数，p95 反映较慢的一端。

| 场景 | 次数 | p50 | p95 |
| --- | ---: | ---: | ---: |
| 预处理段落，改变宽度 | 2,000 | 5.5 µs | 7.0 µs |
| 富文本，移动椭圆 | 1,000 | 4.4 µs | 5.5 µs |
| 10 万行列表，构建与记录绘制 | 1,300 | 43.3 µs | 93.4 µs |
| 变高列表，更新与查找 | 10,000 | 0.2 µs | 0.3 µs |
| 15 个控件，切换主题 | 1,000 | 20.3 µs | 24.0 µs |
| 移动指针，重建控件 | 2,000 | 20.8 µs | 28.3 µs |
| 移动指针，复用布局 | 2,000 | 7.2 µs | 11.1 µs |

## 读懂数字背后的工作量

段落含 2,072 个 Unicode 标量值，首次准备耗时 6.095 ms。之后两千次调整宽度没有增加塑形次数。输入文本、字体或字号变化后，要单独统计准备成本。详见[文字排版](../typography/)。

列表的视口高 672 逻辑像素，行高 48，前后各预留两行。最终一次构建了 19 行。视口上下边界都可能有一行只露出一部分。下面把偏移增加一个像素，观察范围如何变化。

```rust
use islet_ui::RowHeights;

let rows = RowHeights::new(0..100_000, 48.);
let top = 500. * 48.;
assert_eq!(rows.visible(top, 672., 2), 498..516);
assert_eq!(rows.visible(top + 1., 672., 2), 498..517);
```

## 在自己的窗口里采样

下面每 120 帧输出一次当帧采样。它不会持续请求新帧。在静止窗口里试着来回缩放。要计算百分位数，应先把所有帧的时长收集到内存，停止交互后再排序。

```rust
use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut frames = 0usize;
    window("Profile")
        .size(480., 320.)
        .resizable(300., 200.)
        .on_frame(move |f| {
            frames += 1;
            if frames % 120 == 0 {
                eprintln!("build {:?}, submit {:?}, {} pixels, {} regions",
                    f.build, f.submit, f.repainted_pixels, f.regions);
            }
        })
        .run(|_| text("Resize this window").padding(24.))?;
    Ok(())
}
```

## 从最明显的现象开始

- 滚动时 `build` 增长。记录实际构建的行数，检查是否提前给全部数据构建了控件。参见[长列表](../lists/)。
- 改变宽度时 `text_cache_stats().shaped` 不断增加。检查是否每次都重新创建了段落，字体参数是否持续变化。
- 仅移动指针就出现大量布局。检查键、父容器约束与依赖。固定几何的区域可以考虑 `Retained`，对照保留前后的布局次数。
- `submit` 增长。查看 [FrameInfo](../../api/win-struct-frameinfo/) 的分段耗时、重绘像素和材质失败数。GPU 或呈现瓶颈还需要平台工具测量。

每次只改一项。在同一个视口回放同样的操作，比较尾部延迟、输入体验与图像。不要把微秒数的倒数当作帧率。
