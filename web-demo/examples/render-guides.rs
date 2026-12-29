//! Render the exact views from the tutorial at 150% without opening windows.
#[cfg(windows)]
macro_rules! screenshot {
    ($name:ident, $file:literal, $title:literal, $w:expr, $h:expr) => {
        #[allow(dead_code)]
        mod $name {
            include!(concat!("../../starter/examples/", $file, ".rs"));

            pub fn render(dir: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
                let frame = window($title).size($w, $h).hardware(false);
                let frame = if $file == "polish" {
                    frame.resizable(350., 440.)
                } else {
                    frame
                };
                frame.snapshot(dir.join(concat!(stringify!($name), ".png")), 1.5, view)
            }
        }
    };
}

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    screenshot!(highlight, "highlight", "Material", 400., 245.);
    screenshot!(counter, "notes", "Islet", 360., 220.);
    screenshot!(palette, "palette", "Palette", 400., 280.);
    screenshot!(mix, "mix", "Palette", 420., 408.);
    screenshot!(preview, "preview", "Palette", 420., 456.);
    screenshot!(polish, "polish", "Palette", 454., 480.);

    let dir = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .expect("output directory");
    std::fs::create_dir_all(&dir)?;
    highlight::render(&dir)?;
    counter::render(&dir)?;
    palette::render(&dir)?;
    mix::render(&dir)?;
    preview::render(&dir)?;
    polish::render(&dir)
}
#[cfg(not(windows))]
fn main() {}
