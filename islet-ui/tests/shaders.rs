#![cfg(windows)]
use islet_ui::{win::*, *};
const SAMPLE: &str = r#"
float4 shade(float2 uv){return float4(uv.x,params[0].y,time,1.0);}
"#;
#[test]
fn same_baked_lake_runs_on_hardware_and_warp() {
    let shader = material!("lagoon", "../examples/gallery/lagoon.hlsl")
        .time(1.25)
        .uniform(0, [0.09, 0.14, 0.29, 0.68])
        .uniform(1, [1., 0.66, 0.45, 0.39])
        .uniform(2, [0.67, 0.53, 0.73, 3.81])
        .uniform(3, [0.08, 0.10, 0.2, 0.94]);
    let mut scene = Scene::<()>::new(336., 224., Input::default());
    scene.shader(scene.bounds, shader.clone());
    let draw = |hardware| {
        let mut renderer = Renderer::new(hardware).unwrap();
        let start = std::time::Instant::now();
        let (_, _, rgba) = renderer.rgba(&scene, 1.).unwrap();
        let info = renderer.resources();
        eprintln!("Hardware requested {hardware}, WARP {}, vs baked {}, ps baked {}, runtime {}, first render {:.2} ms",
            info.software_shaders,info.vertex_baked,info.baked_shaders,info.runtime_compilations,start.elapsed().as_secs_f64()*1000.);
        assert_eq!(renderer.shader_stats(), (1, 0));
        assert_eq!(info.baked_shaders, shader.has_bytecode() as u64);
        assert_eq!(info.vertex_baked, shader.has_bytecode());
        assert_eq!(
            info.runtime_compilations,
            if shader.has_bytecode() { 0 } else { 2 }
        );
        if !hardware {
            assert!(info.software_shaders)
        }
        assert!(rgba.chunks_exact(4).all(|v| v[3] == 255));
        assert!(rgba.chunks_exact(4).any(|v| v[0] > 235 && v[1] > 195));
        assert!(rgba.chunks_exact(4).any(|v| v[0] < 35 && v[1] < 50));
        rgba
    };
    let a = draw(true);
    let b = draw(false);
    let sum: u64 = a.iter().zip(&b).map(|(x, y)| x.abs_diff(*y) as u64).sum();
    let diff = sum as f64 / (a.len() / 4 * 3) as f64;
    eprintln!("Average difference per RGB channel on a 0..255 scale = {diff:.4}");
    assert!(diff < 10.);
}
#[test]
fn shader_diagnostics_and_uniforms() {
    assert!(validate_shader("float4 shade(float2 uv){bogus;}").is_err());
    validate_shader(SAMPLE).unwrap();
    for hardware in [false, true] {
        let mut renderer = Renderer::new(hardware).unwrap();
        for &time in &[0.25, 0.25, 0.75, 0.75] {
            let mut s = Scene::<u8>::new(64., 32., Input::default());
            s.shader(
                s.bounds,
                Shader::new(SAMPLE).time(time).uniform(0, [0., 0.5, 0., 0.]),
            );
            let (_, _, rgba) = renderer.rgba(&s, 1.).unwrap();
            let i = (16 * 64 + 48) * 4;
            assert_eq!(renderer.shader_stats().1, 0);
            assert!(rgba[i].abs_diff(193) < 3);
            assert!(rgba[i + 1].abs_diff(128) < 2);
            assert!(rgba[i + 2].abs_diff((time * 255.) as u8) < 2);
            assert_eq!(rgba[i + 3], 255);
        }
        assert_eq!(renderer.resources().shader_hits, 2);
        assert_eq!(renderer.resources().shader_allocations, 1);
        assert_eq!(renderer.shader_stats().0, 2);
    }
}
#[test]
fn wrong_stage_bytecode_recompiles_the_embedded_source_once() {
    let vertex = include_bytes!(concat!(env!("OUT_DIR"), "/islet-vs.cso"));
    for accelerated in [true, false] {
        let mut renderer = Renderer::new(accelerated).unwrap();
        let mut s = Scene::<()>::new(80., 50., Input::default());
        let shader = Shader::baked(SAMPLE, vertex)
            .time(0.5)
            .uniform(0, [0., 1., 0., 0.]);
        s.shader(s.bounds, shader);
        for _ in 0..2 {
            let (_, _, bytes) = renderer.rgba(&s, 1.).unwrap();
            assert_eq!(bytes[1], 255);
        }
        let counters = renderer.resources();
        assert_eq!(counters.baked_shaders, 0);
        assert_eq!(
            counters.runtime_compilations,
            1 + u64::from(!counters.vertex_baked)
        );
        assert_eq!(counters.shader_hits, 1);
        assert_eq!(renderer.shader_stats().1, 0);
    }
}

#[test]
fn alternating_sizes_and_layer_order_reuse_bounded_targets() {
    for hw in [false, true] {
        let mut renderer = Renderer::new(hw).unwrap();
        let frame = |w: f32, t: f32| {
            let mut s = Scene::<()>::new(w, 23., Input::default());
            s.shader(s.bounds, Shader::new(SAMPLE).time(t));
            s
        };
        for _ in 0..6 {
            for (w, t) in [(90., 0.25), (115., 0.75)] {
                let (_, _, rgba) = renderer.rgba(&frame(w, t), 1.).unwrap();
                assert!(rgba[2].abs_diff((255. * t) as u8) < 2);
            }
        }
        let stats = renderer.resources();
        assert_eq!(stats.shader_allocations, 2);
        assert_eq!(stats.shader_hits, 10);
        for n in 0..8 {
            let mut s = Scene::<()>::new(205., 23., Input::default());
            let (a, b) = if n % 2 == 0 { (90., 115.) } else { (115., 90.) };
            for (x, w) in [(0., a), (a, b)] {
                s.shader(
                    rect(x, 0., w, 23.),
                    Shader::new(SAMPLE).time(if w == 90. { 0.25 } else { 0.75 }),
                );
            }
            let (_, _, rgba) = renderer.rgba(&s, 1.).unwrap();
            assert_eq!(rgba[2] < 128, n % 2 == 0);
            assert_eq!(rgba[204 * 4 + 2] > 128, n % 2 == 0);
        }
        assert_eq!(renderer.resources().shader_allocations, 2);
        for width in 10..55 {
            renderer.rgba(&frame(width as f32, 0.5), 1.).unwrap();
        }
        let stats = renderer.resources();
        assert!(stats.shader_targets <= 32 && stats.shader_evictions > 0);
        assert!(stats.shader_bytes <= 128 * 1024 * 1024);
        assert_eq!(renderer.shader_stats().1, 0);
    }
}
