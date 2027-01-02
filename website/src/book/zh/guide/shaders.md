---
title: "给控件添加着色器"
description: "为按钮写一个跟随指针的高光。保留内置控件的点击、焦点和键盘行为，再验证运行时与预编译两种材质。"
keywords: "GPU HLSL shade effect shader fxc runtime precompile D3D11 光效 着色器 材质"
---

## 运行高光按钮

从仓库根目录运行。移动指针时光点跟随，指针离开后高光消失。单击或用键盘激活，颜色和文字一起切换。这个效果只在输入更新时重绘，不需要持续计时。对比[实时日落](../../#tab-lagoon)，即使指针停住，水波也会随时间变化。

```powershell
cargo run --locked --release -p islet-starter --example highlight
```

<figure><img width="400" height="245" loading="lazy" src="../../../examples/highlight.webp" alt="带有蓝色渐变材质的 Follow 按钮" /><figcaption>指针移入前的按钮。文字和焦点仍由控件绘制。</figcaption></figure>

## 理解着色器输入

材质实现 `float4 shade(float2 uv)`。输入坐标左上为 `(0, 0)`，右下为 `(1, 1)`。返回直通 Alpha 的 sRGB 颜色。宿主会做预乘与圆角裁切。

| 输入 | 含义 |
| --- | --- |
| `size` | 控件的逻辑宽高，单位为 DIP |
| `resolution` | 当前渲染表面的像素宽高 |
| `pointer` | 控件内部的逻辑坐标，离开后为 `(-1, -1)` |
| `time` | 材质时间，单位为秒 |
| `scale` | 逻辑尺寸与像素间的比例 |
| `params[0..3]` | 由应用传入的四组 `float4` |

`uv * size` 把归一化坐标还原到逻辑空间。这样高光在宽按钮上仍保持圆形。`step` 在指针离开时把高光强度归零。

```hlsl
float4 shade(float2 uv) {
    float2 v = uv * size - pointer;
    float glow = exp(-dot(v, v) / 3400.0) * step(0.0, pointer.x);
    float3 ink = params[0].rgb * (0.78 + 0.22 * uv.x);
    ink += float3(0.16, 0.26, 0.35) * glow;
    return float4(ink, 1.0);
}
```

## 挂到现有按钮

把下面的完整程序复制到 `starter/src/main.rs`，或对照[分文件版本](https://github.com/streetartist/Islet/blob/main/starter/examples/highlight.rs)。`interactive()` 开启局部指针输入，`uniform(0, ink)` 传入配色。材质在背景和子内容之间绘制。

```rust
use islet_ui::{win::window, *};

const SPOT: &str = r#"
float4 shade(float2 uv) {
    float2 v = uv * size - pointer;
    float glow = exp(-dot(v, v) / 3400.0) * step(0.0, pointer.x);
    float3 ink = params[0].rgb * (0.78 + 0.22 * uv.x);
    ink += float3(0.16, 0.26, 0.35) * glow;
    return float4(ink, 1.0);
}
"#;

fn view(cx: &mut Scope<'_>) -> Widget {
    let active = cx.state("active", || false);
    let on = active.get();
    let ink = if on { [0.03, 0.38, 0.34, 1.] } else { [0.15, 0.29, 0.9, 1.] };
    let effect = Shader::new(SPOT)
        .uniform(0, ink)
        .interactive()
        .fallback(rgb(0x244BC5));
    let label = if on { "Following" } else { "Follow" };
    col![
        text("Islet Studio").heading(),
        text("Move the pointer over the button.").secondary(),
        cx.button(label, move || active.toggle())
            .height(50.)
            .radius(14.)
            .material(effect),
    ]
    .gap(13.)
    .padding(22.)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Material").size(400., 245.).run(view)?;
    Ok(())
}
```

把 `3400.0` 调小，高光范围会收紧。若想让光随时间变化，使用 `.live(60)` 请求定时刷新，着色器中读取 `time`。指针效果本身无需常驻循环。`fallback` 应提供与前景文字有足够对比度的颜色。

## 预编译与回退

把 HLSL 单独保存为 `starter/src/highlight.hlsl`。在 `starter/build.rs` 添加以下内容。若已有构建脚本，把调用合并进原来的 `main`。

```rust
#[path = "../islet-ui/support/islet_build.rs"]
mod islet_build;

fn main() {
    islet_build::material("highlight", "src/highlight.hlsl");
}
```

在视图中把 `Shader::new(SPOT)` 换成 `islet_ui::material!("highlight", "highlight.hlsl")`，删除原有内嵌的 `SPOT`。注意两个路径的基准不同，构建脚本相对于包目录，宏相对于调用它的 Rust 文件。

当前后端的目标是 D3D11 功能级别 11_0 和 Shader Model 5。构建工具寻找 Windows SDK 的 `fxc.exe`，也可设置 `ISLET_FXC` 指定位置。编译脚本缺少编译器时会保留源码路径，驱动拒绝字节码时后端可尝试用内嵌源码重新编译。不要把未经信任的外部输入直接当作着色器编译。

发布时可设置 `ISLET_REQUIRE_PRECOMPILED_SHADERS=1`，确保构建产出预编译字节码。测试源码回退时单独设置 `ISLET_RUNTIME_SHADERS=1`。预加载和绘制使用相同的源码与字节码时，即使内存地址不同，管线也会复用程序。可通过 `FrameInfo::resources.runtime_compilations` 确认首次绘制没有新增编译。

## 验证材质

运行下面的测试。它比较光点内外的像素，检查两种编译路径，并分别请求硬件和软件设备。看输出中的 `baked` 判断是否实际使用了预编译结果。

```powershell
cargo test --release --locked -p islet-web-demo --test material -- --nocapture
```

遇到黑块或颜色异常，先检查是否错误地预乘了 Alpha，再查看 `FrameInfo::shader_failures`。用 `.hardware(false)` 对照软件后端。完整场景可以从 [Gallery 的湖面着色器](https://github.com/streetartist/Islet/blob/main/islet-ui/examples/gallery/lagoon.hlsl)继续。
