use islet_ui::{win::window, *};

const SPOT: &str = include_str!("highlight.hlsl");

fn view(cx: &mut Scope<'_>) -> Widget {
    let active = cx.state("active", || false);
    let on = active.get();
    let ink = if on {
        [0.03, 0.38, 0.34, 1.]
    } else {
        [0.15, 0.29, 0.9, 1.]
    };
    let effect = Shader::new(SPOT)
        .uniform(0, ink)
        .interactive()
        .fallback(rgb(0x244BC5));
    let label = if on { "Following" } else { "Follow" };
    col![
        text("Islet Studio").heading(),
        text("Move the pointer over the button.").secondary(),
        cx.button(label, move || active.toggle())
            .height(50.)
            .radius(14.)
            .material(effect),
    ]
    .gap(13.)
    .padding(22.)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Material").size(400., 245.).run(view)?;
    Ok(())
}
