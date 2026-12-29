use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Palette")
        .size(454., 480.)
        .resizable(350., 440.)
        .run(view)?;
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
    let hex = m.hex();
    let result = cx.state("copy-result", || None::<(String, bool)>);
    let title = cx.selectable("hex", hex.clone()).heading();
    let message = match result.get() {
        Some((value, true)) if value == hex => format!("Copied {hex}"),
        Some((value, false)) if value == hex => "Select the value and press Ctrl+C".into(),
        _ => "Drag a slider or use the arrow keys.".into(),
    };
    let copy = cx.button("Copy", move || {
        result.set(Some((hex.clone(), win::copy_text(&hex))));
    });
    let reset = m.clone();
    let reset_button = cx.button("Reset", move || {
        reset.r.set(40.);
        reset.g.set(100.);
        reset.b.set(240.);
    });
    let inset = if cx.below(390.) { 14. } else { 22. };

    col![
        title,
        card().background(m.color()).radius(12.).flex(1.),
        channel(cx, "Red", &m.r),
        channel(cx, "Green", &m.g),
        channel(cx, "Blue", &m.b),
        row![
            copy.flex(1.),
            secondary(reset_button),
            secondary(preview(cx, m)),
        ]
        .gap(8.),
        text(message).caption().secondary(),
    ]
    .padding(inset)
    .gap(10.)
}

fn secondary(button: Widget) -> Widget {
    button.flex(1.).background(rgb(0xE3E8F5)).ink(rgb(0x233250))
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
