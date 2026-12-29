//! Deterministic, silent capture of real scenes. No window or desktop access.
use super::*;
use std::{
    io::Write,
    os::windows::process::CommandExt,
    process::{Command, Stdio},
    time::Duration,
};
pub(super) fn render(app: &mut Studio, out: PathBuf, movie: bool) -> AnyResult<()> {
    std::fs::create_dir_all(&out)?;
    let mut renderer = Renderer::new(true)?;
    let reel = app.page.get() == Page::Reel;
    let contour = app.page.get() == Page::Specimen;
    if reel && !reel::SILK.has_bytecode() {
        if let Err(e) = validate_shader(include_str!("silk.hlsl")) {
            std::fs::write(out.join("material-error.txt"), &e)?;
            return Err(e.into());
        }
    }
    let name = if reel {
        "Motion"
    } else if contour {
        "Contour"
    } else {
        "Flow"
    };
    let fps = 60;
    let len = if reel { LENGTH } else { 7.5 };
    let first = Instant::now();
    let timeline = Timeline::default();
    let mut writer = if movie {
        Some(
            Command::new("ffmpeg")
                .creation_flags(0x08000000)
                .args([
                    "-loglevel",
                    "error",
                    "-y",
                    "-f",
                    "rawvideo",
                    "-pixel_format",
                    "rgba",
                    "-s",
                    "1280x720",
                    "-r",
                    "60",
                    "-i",
                    "-",
                    "-an",
                    "-c:v",
                    "libx264",
                    "-threads",
                    "3",
                    "-crf",
                    "16",
                    "-pix_fmt",
                    "yuv420p",
                    "-preset",
                    "fast",
                    "-movflags",
                    "+faststart",
                ])
                .arg(out.join(format!("{name}.mp4")))
                .stdin(Stdio::piped())
                .spawn()?,
        )
    } else {
        None
    };
    let mut timings = Vec::new();
    for n in 0..(len * fps as f32) as u32 {
        let time = n as f32 / fps as f32;
        let mut input = Input {
            timeline: timeline.clone(),
            ..Default::default()
        };
        if !reel && !contour {
            input.hover = match time {
                0.75..2.5 => Some(Action::Island),
                3.05..5.2 => Some(Action::Peak),
                5.75..6.95 => Some(Action::Island),
                _ => None,
            };
            app.pin[1].set((4.7..7.05).contains(&time));
        }
        timeline.begin(first + Duration::from_secs_f32(time), false);
        let at = Instant::now();
        let mut scene = Scene::new(W, H, input);
        app.draw(&mut scene, time, Some(time));
        scene.finish();
        timeline.finish();
        timings.push(at.elapsed().as_micros());
        let save = if reel {
            [45, 112, 194, 270, 330, 394, 470, 532].contains(&n)
        } else if contour {
            [0, 148, 225, 302].contains(&n)
        } else {
            [0, 111, 224, 386].contains(&n)
        };
        if save {
            renderer.save_png(&scene, 1., out.join(format!("{name}-{n:03}.png")))?
        }
        if let Some(w) = writer.as_mut() {
            let (_, _, bytes) = renderer.rgba(&scene, 1.)?;
            w.stdin.as_mut().unwrap().write_all(&bytes)?;
        }
    }
    if let Some(mut w) = writer {
        drop(w.stdin.take());
        if !w.wait()?.success() {
            return Err("ffmpeg failed".into());
        }
    }
    timings.sort_unstable();
    let (draws, failures) = renderer.shader_stats();
    if reel && (failures != 0 || draws == 0) {
        return Err("Shader rendering unavailable".into());
    }
    let body=format!("{} frames, build only, no raster/encode. Median {} us, p95 {} us. Shaping cache {:?}. Shader draws {} / failures {}. Hardware {}.",timings.len(),timings[timings.len()/2],timings[timings.len()*95/100],text_cache_stats(),draws,failures,renderer.accelerated());
    std::fs::write(out.join(format!("{name}-timing.txt")), body)?;
    Ok(())
}
