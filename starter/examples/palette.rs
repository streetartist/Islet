use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Palette").size(400., 280.).run(view)?;
    Ok(())
}

fn view(_cx: &mut Scope<'_>) -> Widget {
    col![
        text("Cobalt").heading(),
        card().background(rgb(0x2864F0)).radius(12.).flex(1.),
        text("#2864F0").code(),
    ]
    .padding(22.)
    .gap(14.)
}
