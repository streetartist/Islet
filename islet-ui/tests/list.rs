use islet_ui::*;
use std::cell::Cell;

#[test]
fn measure_reorder_and_insert_above_the_anchor() {
    let mut rows = RowHeights::new(['a', 'b', 'c', 'd', 'e'], 40.);
    assert_eq!(rows.visible(40., 80., 0), 1..3);
    assert_eq!(rows.at(200.), 5);
    let mut scroll = 87.;
    rows.preserve(&mut scroll, 60., |index| {
        index.measure(0, 84.5);
        index.replace(['e', 'a', 'x', 'c', 'b', 'd']);
    });
    assert_eq!(rows.key(rows.at(scroll)), Some(&'c'));
    assert_eq!(scroll, 171.5);
    assert_eq!(rows.total(), 284.5);
    assert_eq!(rows.visible(scroll, 50., 1), 2..6);
    rows.preserve(&mut scroll, 60., |i| i.replace([]));
    assert_eq!(scroll, 0.);
}
#[test]
fn variable_height_matches_reference_for_ten_thousand_items() {
    let mut heights = RowHeights::new(0..10000, 20.);
    let mut sum = 0.;
    for i in 0..10000 {
        let h = (i * 41 % 135) as f32 + 0.5;
        heights.measure(i, h);
        assert_eq!(heights.top(i), sum);
        assert_eq!(heights.at(sum), i);
        assert_eq!(heights.at(sum + h - 0.125), i);
        sum += h;
    }
    assert_eq!(heights.total(), sum);
}
#[test]
fn only_current_rows_are_built_hit_and_reconciled() {
    let count = Cell::new(0);
    let list = VirtualList::new().overscan(1);
    let layout = LayoutTree::new();
    let render = |offset| {
        count.set(0);
        let v = list.fixed(100_000, 40., |i| {
            count.set(count.get() + 1);
            text(format!("Row {i}")).on_click(i, "Open")
        });
        let mut scene = Scene::new(320., 480., Input::default());
        let root = col![v].scroll(100_000, offset);
        let r = scene.bounds;
        layout.mount(&mut scene, r, root);
        assert_eq!(count.get(), 14);
        assert_eq!(scene.hits.len(), 12);
        assert_eq!(scene.hit(pt(12., 16.)).unwrap().id, (offset / 40.) as usize);
        assert_eq!(scene.scrolls[0].1.limit, 4_000_000. - 480.);
    };
    render(2_000_000.);
    render(2_000_040.);
    assert_eq!(list.stats().created, 1);
    assert_eq!(list.stats().removed, 1);
}
