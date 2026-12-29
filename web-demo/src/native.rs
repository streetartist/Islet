//! Short native view functions shown next to the browser demonstrations.
use islet_ui::*;

pub fn landscape(sun: Point) -> Widget {
    let sky = Shader::new(LAGOON)
        .uniform(0, [0.57, 0.22, 0.33, sun.x])
        .uniform(1, [1.00, 0.78, 0.43, sun.y])
        .uniform(2, [0.95, 0.52, 0.47, 3.81])
        .uniform(3, [0.26, 0.12, 0.24, 0.85])
        .fallback(rgb(0x913953))
        .live(60);

    card().material(sky).radius(18.).flex(1.)
}

pub fn article(body: &str, wing: &Path, art: Image, area: Exclusion) -> Widget {
    let figure = area.path(wing);
    RichText::new(font(16.))
        .line_height(28.)
        .min_lane(90.)
        .text(body)
        .float(figure, move |s, r| s.image(frame(r), &art))
        .into_element()
}

pub fn palettes(cx: &mut Scope<'_>, y: &Signal<f32>) -> Widget {
    cx.list_at("palettes", y, 100_000, 50., |i| {
        let hue = (i as f64 * 137.50776405 % 360.) as f32;
        row![
            swatch(hue),
            text(format!("{:06}", i + 1)).code(),
            spacer(),
            text(format!("{hue:.0}°")).secondary()
        ]
        .align(Cross::Center)
        .key(i)
        .gap(16.)
        .padding(8.)
    })
    .flex(1.)
}

const LAGOON: &str = include_str!("../../islet-ui/examples/gallery/lagoon.hlsl");

// The outline bounds exclude the transparent margins of the image.
fn frame(r: Rect) -> Rect {
    let (w, h) = (r.w / 0.86, r.h / 0.977);
    rect(r.x - w * 0.094, r.y - h * 0.012, w, h)
}

fn swatch(hue: f32) -> Widget {
    let color = |angle: f32, lightness: f32| {
        let channel = |n: f32| {
            let k = (n + (hue + angle) / 30.).rem_euclid(12.);
            let a = 0.68 * lightness.min(1. - lightness);
            let v = lightness - a * (k - 3.).min(9. - k).clamp(-1., 1.);
            (v * 255.).round() as u8
        };
        let fill = Color(channel(0.), channel(8.), channel(4.), 255);
        card()
            .padding(0.)
            .size(21., 32.)
            .radius(5.)
            .background(fill)
    };
    row![
        color(0., 0.22),
        color(102., 0.72),
        color(49., 0.59),
        color(-28., 0.18),
    ]
    .gap(4.)
}
