use islet_ui::*;
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc, Arc,
    },
    time::Duration,
};

const LIMIT: Duration = Duration::from_secs(5);

fn render(
    tree: &mut Retained<usize>,
    hub: &TaskHub,
    build: impl FnOnce() -> WidgetForTest,
) -> String {
    let mut s = Scene::new(200., 80., Input::default());
    let area = s.bounds;
    hub.enter(|| tree.mount(&mut s, area, build));
    s.layers
        .iter()
        .find_map(|layer| match &layer.paint {
            Paint::Text { value, .. } => Some(value.clone()),
            _ => None,
        })
        .unwrap_or_default()
}
type WidgetForTest = Element<'static, usize>;

#[test]
fn completion_wakes_only_subscribers_and_reuses_value() {
    let (tx, rx) = mpsc::channel();
    let hub = TaskHub::new(move || {
        tx.send(()).ok();
    });
    let mut tree = Retained::new();
    let runs = Arc::new(AtomicUsize::new(0));
    let draw = || {
        let runs = runs.clone();
        component(move |cx| {
            let runs = runs.clone();
            let job = cx.resource("double", 6, move |d, _| {
                runs.fetch_add(1, Ordering::Relaxed);
                Ok(d * 2)
            });
            text(match job {
                Resource::Pending => "pending".into(),
                Resource::Ready(i) => i.to_string(),
                _ => "error".into(),
            })
        })
    };
    let mut obs = Observer::default();
    assert_eq!(obs.observe(|| render(&mut tree, &hub, draw)), "pending");
    rx.recv_timeout(LIMIT).unwrap();
    assert_eq!(obs.dirty(), Phase::Clean);
    assert_eq!(hub.drain(), 1);
    assert_ne!(obs.dirty(), Phase::Clean);
    assert_eq!(render(&mut tree, &hub, draw), "12");
    tree.invalidate();
    assert_eq!(render(&mut tree, &hub, draw), "12");
    assert_eq!(runs.load(Ordering::Relaxed), 1);
    assert_eq!(hub.pending(), 0);
}

#[test]
fn replaced_and_unmounted_tasks_cannot_publish_stale_results() {
    let (tx, rx) = mpsc::channel();
    let hub = TaskHub::new(move || {
        tx.send(()).ok();
    });
    let mut tree = Retained::new();
    let (began, seen) = mpsc::channel();
    let (stop, wait) = mpsc::channel();
    let wait = Arc::new(std::sync::Mutex::new(wait));
    let (report, reported) = mpsc::channel();
    let draw = |i: i32| {
        let (began, wait, report) = (began.clone(), wait.clone(), report.clone());
        component(move |cx| {
            let (began, wait, report) = (began.clone(), wait.clone(), report.clone());
            let job = cx.resource("value", i, move |n, cancel| {
                if n != 2 {
                    began.send(n).unwrap();
                    wait.lock().unwrap().recv_timeout(LIMIT).unwrap();
                    report.send(cancel.is_cancelled()).unwrap();
                }
                Ok(n)
            });
            text(match job {
                Resource::Ready(i) => i.to_string(),
                _ => "...".into(),
            })
        })
    };
    assert_eq!(render(&mut tree, &hub, || draw(1)), "...");
    assert_eq!(seen.recv_timeout(LIMIT).unwrap(), 1);
    tree.invalidate();
    assert_eq!(render(&mut tree, &hub, || draw(2)), "...");
    rx.recv_timeout(LIMIT).unwrap();
    assert_eq!(hub.drain(), 1);
    assert_eq!(render(&mut tree, &hub, || draw(2)), "2");
    stop.send(()).unwrap();
    assert!(reported.recv_timeout(LIMIT).unwrap());
    tree.invalidate();
    render(&mut tree, &hub, || draw(3));
    assert_eq!(seen.recv_timeout(LIMIT).unwrap(), 3);
    tree.clear();
    assert_eq!(hub.pending(), 0);
    stop.send(()).unwrap();
    assert!(reported.recv_timeout(LIMIT).unwrap());
    assert_eq!(hub.drain(), 0);
}
#[test]
fn snapshots_do_not_start_async_work_and_failures_are_values() {
    let mut s = Scene::<u8>::new(300., 70., Input::default());
    let area = s.bounds;
    LayoutTree::new().mount(
        &mut s,
        area,
        component(|cx| {
            let state = cx.resource("off", (), |_, _| -> Result<(), String> {
                panic!("snapshot must stay offline")
            });
            assert!(matches!(state, Resource::Idle));
            text("snapshot")
        }),
    );
    let (tx, rx) = mpsc::channel();
    let hub = TaskHub::new(move || {
        let _ = tx.send(());
    });
    let mut tree = Retained::new();
    let draw = || {
        component(|cx| {
            let failed = cx.resource("attempt", (), |_, _| -> Result<(), String> {
                Err("missing input".to_string())
            });
            text(match failed {
                Resource::Failed(msg) => msg.to_string(),
                _ => "loading".to_string(),
            })
        })
    };
    render(&mut tree, &hub, draw);
    rx.recv_timeout(LIMIT).unwrap();
    assert_eq!(hub.drain(), 1);
    assert_eq!(render(&mut tree, &hub, draw), "missing input");
}
