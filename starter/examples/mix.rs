use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Palette").size(420., 408.).run(view)?;
    Ok(())
}

fn view(cx: &mut Scope<'_>) -> Widget {
    let r = cx.state("red", || 40.0f32);
    let g = cx.state("green", || 100.0f32);
    let b = cx.state("blue", || 240.0f32);
    let color = Color(r.get() as u8, g.get() as u8, b.get() as u8, 255);
    let hex = format!("#{:02X}{:02X}{:02X}", color.0, color.1, color.2);

    col![
        cx.selectable("hex", hex).heading(),
        card().background(color).radius(12.).flex(1.),
        channel(cx, "Red", &r),
        channel(cx, "Green", &g),
        channel(cx, "Blue", &b),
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
