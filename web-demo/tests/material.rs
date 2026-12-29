//! Check the shader used in the guide with both material creation paths.
#![cfg(windows)]
use islet_ui::{win::Renderer, *};

#[test]
fn pointer_light_matches_on_both_compilation_paths() {
    let baked = material!("highlight", "../../starter/examples/highlight.hlsl");
    let runtime = Shader::new(baked.source);
    for hardware in [false, true] {
        let render = |shader: Shader| {
            let mut renderer = Renderer::new(hardware).unwrap();
            let mut pixels = Vec::new();
            for pointer in [None, Some(pt(128., 24.))] {
                let mut scene = Scene::<()>::new(
                    256.,
                    48.,
                    Input {
                        pointer,
                        ..Default::default()
                    },
                );
                scene.shader(
                    scene.bounds,
                    shader
                        .clone()
                        .uniform(0, [0.15, 0.29, 0.90, 1.])
                        .interactive()
                        .rounded(12.),
                );
                let (_, _, frame) = renderer.rgba(&scene, 1.).unwrap();
                assert_eq!(renderer.shader_stats().1, 0);
                pixels.push(frame);
            }
            let stats = renderer.resources();
            eprintln!(
                "hardware requested={hardware}, WARP={}, baked={}, live={}",
                stats.software_shaders, stats.baked_shaders, stats.runtime_compilations
            );
            assert_eq!(stats.baked_shaders, u64::from(shader.has_bytecode()));
            let center = (24 * 256 + 128) * 4;
            assert!(pixels[1][center] > pixels[0][center] + 20);
            pixels
        };
        let a = render(baked.clone());
        let b = render(runtime.clone());
        for (left, right) in a.iter().flatten().zip(b.iter().flatten()) {
            assert!(left.abs_diff(*right) <= 2);
        }
    }
}
