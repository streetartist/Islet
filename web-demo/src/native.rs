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

pub fn article(body: &str, wing: &Path, art: Image) -> Widget {
    let figure = Exclusion::new(Align::Center, 28., 210., 156.)
        .path(wing)
        .gap(8.);

    RichText::new(font(16.))
        .line_height(28.)
        .min_lane(46.)
        .text(body)
        .float(figure, move |s, r| s.image(r, &art))
        .into_element()
}

pub fn palettes(cx: &mut Scope<'_>) -> Widget {
    cx.list("palettes", 100_000, 50., |i| {
        let title = format!("Palette {:06}", i + 1);

        row![swatch(i), text(title)].key(i).gap(12.).padding(8.)
    })
    .flex(1.)
}

const LAGOON: &str = include_str!("../../islet-ui/examples/gallery/lagoon.hlsl");

fn swatch(index: usize) -> Widget {
    let color = super::PALETTES[index % 4][0];
    card().size(32., 32.).radius(6.).background(rgb(color))
}
