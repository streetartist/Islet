//! Run all three homepage snippets in one resizable native window.
//! cargo run --release --locked -p islet-web-demo --example lab
//! Append -- --zh for Chinese, or -- --snapshot DIR for offscreen images.
#[cfg(windows)]
use islet_ui::{win::window, *};
#[cfg(windows)]
use islet_web_demo::native;

#[cfg(windows)]
fn view(cx: &mut Scope<'_>, initial: usize, zh: bool, wing: &Path, art: &Image) -> Widget {
    let tab = cx.state("tab", || initial);
    let tabs = if zh {
        ["实时材质", "图文绕排", "虚拟列表"]
    } else {
        ["Live shaders", "Text flow", "Virtual lists"]
    };
    let content = match tab.get() {
        0 => {
            let sun = cx.state("sun", || 0.68);
            let label = if zh { "太阳位置" } else { "Sun position" };
            col![
                native::landscape(pt(sun.get(), 0.36)),
                control(cx, label, &sun, 0.08..=0.92, 0.01),
            ]
        }
        1 => {
            let gap = cx.state("gap", || 10.);
            let label = if zh { "图文间距" } else { "Text gap" };
            let copy = if zh { ZH } else { EN };
            let offset = cx.state("article", || 0.);
            let area = if cx.below(554.) {
                Exclusion::new(Align::End, 8., 145., 108.).offset(10.)
            } else {
                Exclusion::new(Align::Center, 28., 210., 156.)
            };
            let page = native::article(copy, wing, art.clone(), area.gap(gap.get()));
            col![
                cx.scroll(page, &offset).flex(1.),
                control(cx, label, &gap, 6.0..=30.0, 1.),
            ]
        }
        _ => {
            let offset = cx.state("offset", || 0.);
            let first = offset.clone();
            let last = offset.clone();
            col![
                native::palettes(cx, &offset),
                row![
                    text(if zh {
                        "100,000 组色板"
                    } else {
                        "100,000 palettes"
                    })
                    .medium(),
                    spacer(),
                    cx.button(if zh { "首行" } else { "First" }, move || {
                        first.set(0.);
                    }),
                    cx.button(if zh { "末行" } else { "Last" }, move || {
                        last.set(100_000. * 50.);
                    }),
                ]
                .gap(10.)
                .align(Cross::Center),
            ]
        }
    };
    col![cx.segments(tabs, &tab), content.flex(1.).gap(16.),]
        .gap(18.)
        .padding(22.)
}

#[cfg(windows)]
fn control(
    cx: &Scope<'_>,
    label: &str,
    value: &Signal<f32>,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
) -> Widget {
    row![
        text(label).medium(),
        cx.slider(label, value, range, step).flex(1.),
        text(format!("{:.2}", value.get())).code().width(54.),
    ]
    .gap(12.)
    .align(Cross::Center)
}

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let zh = std::env::args().any(|arg| arg == "--zh");
    let wing = Path::svg(include_str!("../src/wing.svgpath"))?;
    let art = Image::decode(include_bytes!("morpho.png"))?;
    let frame = || window("Islet Lab").size(684., 514.).resizable(432., 390.);

    if let Some(dir) = std::env::args_os().skip_while(|v| v != "--snapshot").nth(1) {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir)?;
        for (i, name) in ["shaders", "flow", "rows"].iter().enumerate() {
            let (wing, art) = (wing.clone(), art.clone());
            frame().snapshot(dir.join(format!("{name}.png")), 1., move |cx| {
                view(cx, i, zh, &wing, &art)
            })?;
        }
        return Ok(());
    }
    frame().run(move |cx| view(cx, 0, zh, &wing, &art))?;
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!(
        "This example needs Islet's native window backend. Try the homepage demos in a browser."
    );
}

#[cfg(windows)]
const ZH: &str = "午后的林间，阳光从叶片的缝隙里穿过。一只蓝闪蝶沿着溪水缓缓飞来，翅膀合拢时，几乎和树皮一样暗。它轻轻一振，深蓝色的光就闪了出来。顺着小路去看，那一抹蓝又变成了青绿。把翅膀放到显微镜下，可以看到一排排细密的鳞片，像屋瓦一样铺开。每片鳞片上都有许多细小的脊，脊的两边伸出一层层薄片。光线在这些薄片之间来回反射，有些波长的光彼此加强。只要变换观察的角度，就能看到翅面上不断变化的颜色。林间的风慢下来，蝴蝶在一片叶子上停住。等到它再次张开翅膀，蓝光似乎又从水面升起。";

#[cfg(windows)]
const EN: &str = "Afternoon light falls between the leaves. A blue morpho coasts along the stream, its folded wings as dark as bark. With a single beat it sends a flash of blue across the water. A few steps down the path the same blue turns to turquoise. Look closer and the wing becomes a field of tiny scales, set like shingles on a roof. Each carries fine ridges, with shelves on either side. Light reflects between these layers. Some waves reinforce each other, giving the wing its vivid color. Move your head a little and the color changes. The wind drops. A butterfly settles on a leaf in the shade. When its wings open again, blue light seems to rise from the river.";
