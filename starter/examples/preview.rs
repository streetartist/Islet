use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Palette").size(420., 456.).run(view)?;
    Ok(())
}

#[derive(Clone)]
struct Mixer {
    r: Signal<f32>,
    g: Signal<f32>,
    b: Signal<f32>,
}

impl Mixer {
    fn bind(cx: &mut Scope<'_>) -> Self {
        Self {
            r: cx.state("red", || 40.0),
            g: cx.state("green", || 100.0),
            b: cx.state("blue", || 240.0),
        }
    }

    fn color(&self) -> Color {
        Color(
            self.r.get() as u8,
            self.g.get() as u8,
            self.b.get() as u8,
            255,
        )
    }

    fn hex(&self) -> String {
        let Color(r, g, b, _) = self.color();
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

fn view(cx: &mut Scope<'_>) -> Widget {
    let m = Mixer::bind(cx);
    col![
        cx.selectable("hex", m.hex()).heading(),
        card().background(m.color()).radius(12.).flex(1.),
        channel(cx, "Red", &m.r),
        channel(cx, "Green", &m.g),
        channel(cx, "Blue", &m.b),
        preview(cx, m),
    ]
    .padding(22.)
    .gap(12.)
}

fn channel(cx: &Scope<'_>, label: &str, value: &Signal<f32>) -> Widget {
    row![
        text(label).width(62.),
        cx.slider(label, value, 0.0..=255.0, 1.).flex(1.),
        text(format!("{:3.0}", value.get())).code().width(38.),
    ]
    .gap(10.)
    .align(Cross::Center)
}

fn preview(cx: &Scope<'_>, mixer: Mixer) -> Widget {
    let windows = cx.window();
    cx.button("Preview", move || {
        let live = mixer.clone();
        windows.open_once("proof", window("Proof").size(340., 245.), move |cx| {
            col![
                card().flex(1.).background(live.color()),
                cx.selectable("hex", live.hex()).code(),
            ]
            .padding(18.)
            .gap(12.)
        });
    })
}
