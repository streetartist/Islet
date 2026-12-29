use islet_ui::{win::window, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    window("Islet").size(360., 220.).run(view)?;
    Ok(())
}

fn view(cx: &mut Scope<'_>) -> Widget {
    let count = cx.state("count", || 0u32);

    col![
        text(format!("Notes · {}", count.get())).heading(),
        cx.button("Add a note", move || count.update(|n| *n += 1)),
    ]
    .gap(16.)
    .padding(24.)
}
