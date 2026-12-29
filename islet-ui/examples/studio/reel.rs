use super::*;
pub(super) const SILK: Shader = material!("silk", "silk.hlsl");
const WHITE: Color = rgb(0xfaf8ff);
fn title(size: f32) -> Font {
    font(size)
        .family("Segoe UI")
        .bold()
        .center()
        .letter_spacing(-size * 0.044)
}
pub(super) fn paint(s: &mut Art, t: f32, quality: f32) {
    let time = Cue(t);
    let r = rect(0., 0., W, H);
    let lens = Clip::new([0.26, 0.54, 0.])
        .to(1.36, [1.05, 0.1, 0.], Ease::Bezier(0.24, 0.72, 0.15, 1.))
        .to(0.85, [1.12, 0.25, 0.], Ease::Smooth)
        .to(1.14, [1.45, 1.07, 0.31], Ease::Smoother)
        .to(1.12, [1.57, 1.33, 0.31], Ease::Smooth)
        .to(1.24, [1.36, 2.54, 0.], Ease::Smoother)
        .to(0.85, [1.25, 2.92, 0.], Ease::Smooth)
        .to(1.12, [0.025, 3.84, 0.], Ease::Smoother);
    let [zoom, yaw, x] = lens.at(t);
    let life = time.envelope(0.69, 5.95, 1.05);
    if life > 0. {
        s.shader(
            r,
            SILK.time(t)
                .resolution(quality)
                .uniform(0, [life, zoom, yaw, x])
                .fallback(rgb(0x171736)),
        );
    }
    let show = |s: &mut Art, label: &str, sub: &str, c: Cue, size: f32, center: Point| {
        if c.0 < 0. || c.0 > 2.64 {
            return;
        }
        let transfer = c.envelope(0.40, 1.39, 0.52);
        let bounds = rect(center.x - 500., center.y - 134., 1000., 228.);
        let p = Paragraph::prepare(label, title(size));
        let f = Fill::Linear(
            pt(center.x - 80., center.y - 96.),
            pt(center.x + 108., center.y + 90.),
            WHITE,
            rgb(0xc2c9ff),
        );
        s.glow(
            bounds.center(640., 335.),
            rgb(0x060613).alpha(0.8 * transfer),
        );
        s.kinetic_text(bounds, &p, f, |g| {
            let enter = c
                .stagger(g.index, 0.064)
                .progress(0.78, Ease::Bezier(0.2, 0.85, 0.07, 1.));
            let leave = c
                .after(1.78)
                .stagger(g.index, 0.035)
                .progress(0.42, Ease::In);
            let scale = 1. + 0.45 * (1. - enter) - 0.23 * leave;
            Pose {
                offset: pt(-32. * (1. - enter), 115. * (1. - enter) - 82. * leave),
                scale: pt(scale, scale),
                rotation: -0.17 * (1. - enter) + leave * 0.16,
                opacity: enter * (1. - leave),
            }
        });
        let a = c.after(0.38).envelope(0.5, 0.93, 0.44);
        s.text(
            rect(center.x - 380., center.y + 70. + 15. * (1. - a), 760., 58.),
            sub,
            font(18.).medium().center().letter_spacing(4.),
            WHITE.alpha(a),
        );
    };
    show(s, "Form.", "形态", time.after(0.03), 137., pt(640., 346.));
    show(s, "Flow.", "节奏", time.after(2.37), 163., pt(347., 353.));
    show(s, "Light.", "光影", time.after(4.70), 144., pt(640., 346.));
    let c = time.after(7.02);
    if c.0 > 0. {
        let a = c.progress(0.84, Ease::Out);
        let mut camera = Camera::new(pt(640., 360.));
        camera.zoom = 1. + 0.32 * (1. - a);
        s.opacity(a, |s| {
            s.transform(camera.matrix(r, 0.).unwrap(), |s| {
                let mark = Paragraph::prepare("Islet", title(146.));
                s.kinetic_text(r.center(920., 200.).offset(0., -35.), &mark, WHITE, |g| {
                    let amount = c.stagger(g.index, 0.042).progress(0.74, Ease::Out);
                    Pose {
                        offset: pt(0., 40. * (1. - amount)),
                        opacity: amount,
                        ..Default::default()
                    }
                });
                s.text(
                    r.center(870., 44.).offset(0., 91.),
                    "NATIVE    UI    ENGINE",
                    font(15.)
                        .family("Segoe UI")
                        .medium()
                        .center()
                        .letter_spacing(6.),
                    WHITE.alpha(0.76),
                );
            })
        });
    }
}
