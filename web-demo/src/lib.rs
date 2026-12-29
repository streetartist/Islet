//! Small browser adapters for the examples on the Islet home page.
//! The browser measures text, listens for input and draws the output. Islet
//! owns the flow, the row index, animation curves and shader parameters.
pub mod native;
use islet_ui::*;
use std::cell::RefCell;

const WING: &str = include_str!("wing.svgpath");
const LAGOON: &str = include_str!("../../islet-ui/examples/gallery/lagoon.hlsl");
const PALETTES: [[u32; 4]; 4] = [
    [0x15224b, 0xffaa72, 0xab88bb, 0x141932],
    [0x09162f, 0x81dfce, 0x396f99, 0x081c2a],
    [0x913953, 0xffc86e, 0xf28578, 0x421e3d],
    [0x162377, 0x9cd5ff, 0x6378ce, 0x0d1738],
];

// Each fragment's item is the index of a browser-measured word or CJK token.
type Article = PreparedRich<'static, ()>;

#[derive(Default)]
struct Page {
    widths: Vec<f32>,
    article: Option<Article>,
    positions: Vec<[f32; 2]>,
    breaks: Vec<usize>,
}

thread_local! {
    static PAGE: RefCell<Page> = RefCell::default();
    static ROWS: RowHeights<usize> = RowHeights::new(0..100_000, 50.);
    static SUN: Signal<Point> = Signal::new(pt(0.68, 0.36));
    static PARAMS: RefCell<[[f32; 4]; 4]> = RefCell::default();
}

#[no_mangle]
pub extern "C" fn start_article() {
    PAGE.with(|page| page.borrow_mut().widths.clear())
}

#[no_mangle]
pub extern "C" fn add_word(advance: f32) {
    PAGE.with(|page| {
        let mut p = page.borrow_mut();
        if p.widths.len() < 4096 && advance.is_finite() {
            p.widths.push(advance.clamp(0.1, 512.));
        }
    })
}

fn prepare(widths: &[f32], height: f32) -> Article {
    let path = Path::svg(WING).expect("the embedded wing path is valid");
    let shape = Exclusion::new(Align::Start, 0., 0., 0.)
        .path(&path)
        .gap(8.)
        .max_fraction(1.);
    let mut flow = RichText::new(font(16.)).line_height(height).min_lane(46.);
    for &width in widths {
        flow = flow.inline(width, height, |_, _| {});
    }
    flow.float(shape, |_, _| {}).prepare()
}

#[no_mangle]
pub extern "C" fn prepare_article(line_height: f32) {
    PAGE.with(|page| {
        let mut p = page.borrow_mut();
        p.article = Some(prepare(&p.widths, line_height.clamp(12., 80.)));
    })
}

fn place(
    article: &mut Article,
    area: Rect,
    image: Rect,
    out: &mut Vec<[f32; 2]>,
    breaks: &mut Vec<usize>,
) {
    let figure = article.figure_mut(0).unwrap();
    figure.top = image.y;
    figure.offset = image.x;
    figure.size = pt(image.w, image.h);
    let layout = article.layout();
    let mut cursor = InlineCursor::default();
    out.clear();
    breaks.clear();
    breaks.push(0);
    while !cursor.finished() {
        let before = cursor;
        layout.columns(&mut cursor, area, &[area], |line| {
            layout.fragments(line, |f| out.push([f.bounds.x, f.bounds.y]))
        });
        if before == cursor {
            break;
        }
        breaks.push(out.len());
    }
}

#[no_mangle]
pub extern "C" fn reflow(w: f32, h: f32, x: f32, y: f32, iw: f32, ih: f32) -> usize {
    PAGE.with(|page| {
        let Page {
            article,
            positions,
            breaks,
            ..
        } = &mut *page.borrow_mut();
        if let Some(article) = article {
            place(
                article,
                rect(0., 0., w, h),
                rect(x, y, iw, ih),
                positions,
                breaks,
            );
        }
        positions.len()
    })
}

#[no_mangle]
pub extern "C" fn page_count() -> usize {
    PAGE.with(|page| page.borrow().breaks.len().saturating_sub(1))
}

#[no_mangle]
pub extern "C" fn start_of(index: usize) -> usize {
    PAGE.with(|page| page.borrow().breaks.get(index).copied().unwrap_or(0))
}

// The browser reads 2 * reflow(...) floats synchronously, before the next mutation.
#[no_mangle]
pub extern "C" fn coordinates() -> *const [f32; 2] {
    PAGE.with(|page| page.borrow().positions.as_ptr())
}

#[no_mangle]
pub extern "C" fn first_row(offset: f32, height: f32) -> usize {
    ROWS.with(|rows| rows.visible(offset, height, 2).start)
}

#[no_mangle]
pub extern "C" fn end_row(offset: f32, height: f32) -> usize {
    ROWS.with(|rows| rows.visible(offset, height, 2).end)
}

#[no_mangle]
pub extern "C" fn move_sun(x: f32, y: f32) {
    SUN.with(|position| {
        position.set(pt(x.clamp(0.08, 0.92), y.clamp(0.13, 0.51)));
    })
}

fn material(sun: Point, from: usize, to: usize, t: f32) -> Shader {
    let controls = [sun.x, sun.y, 3.81, 0.85];
    let mut lake = Shader::new(LAGOON);
    let blend = Ease::Smoother.sample(t);
    for (i, value) in controls.into_iter().enumerate() {
        let a = rgb(PALETTES[from % 4][i]);
        let b = rgb(PALETTES[to % 4][i]);
        let Color(r, g, b, _) = a.blend(b, blend);
        lake = lake.uniform(
            i,
            [r as f32 / 255., g as f32 / 255., b as f32 / 255., value],
        );
    }
    lake
}

// The four vec4 slots use the exact same contract as the native shader.
#[no_mangle]
pub extern "C" fn uniforms(from: usize, to: usize, t: f32) -> *const [f32; 4] {
    let lake = SUN.with(|sun| material(sun.get(), from, to, t));
    PARAMS.with(|p| {
        *p.borrow_mut() = lake.params;
        p.borrow().as_ptr()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_keeps_the_input_and_changes_the_first_lane() {
        let mut article = prepare(&[14.; 300], 24.);
        let mut points = vec![];
        let mut breaks = vec![];
        let area = rect(0., 0., 400., 240.);
        place(
            &mut article,
            area,
            rect(0., 0., 170., 130.),
            &mut points,
            &mut breaks,
        );
        assert!(points[0][0] > 0.);
        assert_eq!(points[0][1], 0.);
        place(
            &mut article,
            area,
            rect(220., 85., 170., 130.),
            &mut points,
            &mut breaks,
        );
        assert_eq!(points[0], [0., 0.]);
        assert_eq!(points.len(), 300);
        assert!(breaks[1] > 60 && breaks[1] < 300);
        assert_eq!(breaks.last(), Some(&300));
        assert!(breaks.windows(2).all(|p| p[0] < p[1]));
    }

    #[test]
    fn last_page_stays_inside_the_list() {
        assert_eq!(first_row(0., 250.), 0);
        assert_eq!(end_row(0., 250.), 7);
        assert_eq!(first_row(4_999_750., 250.), 99_993);
        assert_eq!(end_row(4_999_750., 250.), 100_000);
    }

    #[test]
    fn uniforms_keep_control_values_during_transitions() {
        let sun = pt(0.25, 0.49);
        for t in [0., 0.31, 1.] {
            let m = material(sun, 2, 1, t);
            assert_eq!(m.params[0][3], sun.x);
            assert_eq!(m.params[1][3], sun.y);
        }
    }
}
