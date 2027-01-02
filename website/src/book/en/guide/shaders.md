---
title: "Add a shader to a control"
description: "Add a pointer highlight to a button while keeping its built-in click, focus and keyboard behavior. Verify both runtime and precompiled materials."
keywords: "GPU HLSL shade effect shader fxc runtime precompile D3D11 光效 着色器 材质"
---

## Run the spotlight button

Run from the repository root. The light follows the pointer and disappears on exit. Activate the button with a click or keyboard to change the label and color together. This effect needs input updates but no continuous clock. Compare it with the [live sunset](../../#tab-lagoon), where ripples keep moving after you release the pointer.

```powershell
cargo run --locked --release -p islet-starter --example highlight
```

<figure><img width="400" height="245" loading="lazy" src="../../../examples/highlight.webp" alt="A Follow button with a blue gradient" /><figcaption>Before pointer entry. The widget still draws its label and focus state.</figcaption></figure>

## Understand the inputs

Implement `float4 shade(float2 uv)`. The top left is `(0, 0)` and the bottom right is `(1, 1)`. Return sRGB with straight alpha. The host premultiplies the result and clips rounded corners.

| Input | Meaning |
| --- | --- |
| `size` | Logical dimensions in DIPs |
| `resolution` | Render target dimensions in pixels |
| `pointer` | Local logical coordinates or `(-1, -1)` outside |
| `time` | Material time in seconds |
| `scale` | Logical-to-pixel scaling |
| `params[0..3]` | Four application-supplied `float4` vectors |

Multiplying `uv` by `size` puts the sample in logical space, so the glow stays round on a wide button. The `step` term turns it off when the pointer leaves.

```hlsl
float4 shade(float2 uv) {
    float2 v = uv * size - pointer;
    float glow = exp(-dot(v, v) / 3400.0) * step(0.0, pointer.x);
    float3 ink = params[0].rgb * (0.78 + 0.22 * uv.x);
    ink += float3(0.16, 0.26, 0.35) * glow;
    return float4(ink, 1.0);
}
```

## Attach it to a button

Paste this whole program into `starter/src/main.rs` or see the [separate-file version](https://github.com/streetartist/Islet/blob/main/starter/examples/highlight.rs). `interactive()` enables local pointer input. `uniform(0, ink)` supplies the color. The material draws between the background and child content.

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

Reduce `3400.0` for a tighter light. For time-based motion, request updates with `.live(60)` and read `time` in the shader. A pointer effect alone needs no permanent animation loop. Choose a `fallback` that preserves label contrast.

## Precompile and fall back

Save the HLSL as `starter/src/highlight.hlsl`. Add the following to `starter/build.rs`. If you already have a build script, merge the call into your existing `main`.

```rust
#[path = "../islet-ui/support/islet_build.rs"]
mod islet_build;

fn main() {
    islet_build::material("highlight", "src/highlight.hlsl");
}
```

Replace `Shader::new(SPOT)` with `islet_ui::material!("highlight", "highlight.hlsl")` and remove the inline `SPOT` constant. The build script resolves its path from the package directory. The macro resolves its path from the calling Rust file.

The current backend targets D3D11 feature level 11_0 and Shader Model 5. The build helper looks for the Windows SDK’s `fxc.exe`. Set `ISLET_FXC` to choose its path. When the compiler is missing the build retains source for runtime compilation. If the driver rejects bytecode the backend can retry with embedded source. Compile only trusted, application-authored shaders.

Set `ISLET_REQUIRE_PRECOMPILED_SHADERS=1` to require bytecode in release builds. Set `ISLET_RUNTIME_SHADERS=1` separately to test the source path. A pipeline reuses preloaded programs when the source and bytecode match, even at different addresses. Check that `FrameInfo::resources.runtime_compilations` stays unchanged on the first draw.

## Verify the result

Run this test to compare pixels with and without the highlight, exercise both material creation paths and request hardware and software devices. Look at `baked` in the output to see whether precompiled code was actually used.

```powershell
cargo test --release --locked -p islet-web-demo --test material -- --nocapture
```

For black rectangles or incorrect colors, check for accidental alpha premultiplication and read `FrameInfo::shader_failures`. Compare against `.hardware(false)`. For a larger scene, explore the [Gallery lake shader](https://github.com/streetartist/Islet/blob/main/islet-ui/examples/gallery/lagoon.hlsl).
