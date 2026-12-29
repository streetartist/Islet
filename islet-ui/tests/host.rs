#![cfg(windows)]
use islet_ui::{win::*, *};
use std::{
    ptr::null,
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
#[derive(Clone, PartialEq)]
enum A {
    Field,
    Button,
}
struct App {
    end: Instant,
    clicks: u8,
    text: String,
    submitted: String,
    hardware: bool,
}
impl Application for App {
    type Action = A;
    type Message = ();
    fn started(&mut self, _: Proxy<()>, gpu: bool) {
        self.hardware = gpu;
    }
    fn event(&mut self, event: Event<A, ()>, c: &mut Commands<A>) {
        match event {
            Event::Click(_, A::Button) => self.clicks += 1,
            Event::Change(_, A::Field, v) => self.text = v,
            Event::Submit(_, A::Field, v) => self.submitted = v,
            Event::Close(_) | Event::Tick(_) => c.quit(),
            _ => {}
        }
    }
    fn next_wakeup(&self) -> Option<Instant> {
        Some(self.end)
    }
    fn view(&mut self, _: usize, _: Display, i: Input<A>) -> Option<View<A>> {
        let mut s = Scene::new(220., 130., i);
        s.fill(s.bounds, 14., rgb(0x1e202a));
        s.field(
            A::Field,
            rect(16., 12., 188., 44.),
            &self.text,
            "名称",
            FieldStyle {
                bg: rgb(0x303040),
                border: rgb(0x777777),
                ink: rgb(0xffffff),
                hint: rgb(0xb9bbcc),
                radius: 10.,
                font: font(14.),
            },
        );
        s.button(
            A::Button,
            rect(16., 72., 188., 42.),
            &format!("确定 · {}", self.clicks),
            ButtonStyle::pill(rgb(0xb9bcff), rgb(0x171731)),
        );
        Some(View::new(s, Anchor::Center))
    }
}
#[test]
fn os_window_dispatches_text_and_click_then_quits() {
    for hardware in [true, false] {
        let name = if hardware {
            "IsletTestHardware"
        } else {
            "IsletTestSoftware"
        };
        let mut opts = Options::new(name, vec![WindowSpec::popup("Islet input test")]);
        opts.hardware = hardware;
        let worker = std::thread::spawn(move || unsafe {
            let wait = || std::thread::sleep(Duration::from_millis(24));
            let class: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
            for _ in 0..120 {
                wait();
                let wnd = FindWindowW(class.as_ptr(), null());
                if wnd.is_null() || IsWindowVisible(wnd) == 0 {
                    continue;
                }
                let mut pid = 0;
                GetWindowThreadProcessId(wnd, &mut pid);
                if pid != std::process::id() {
                    continue;
                }
                let edit = GetWindow(wnd, GW_CHILD);
                let mut bounds = std::mem::zeroed();
                GetWindowRect(wnd, &mut bounds);
                let pos = |y: i32| {
                    ((bounds.right - bounds.left) / 2
                        + (((bounds.bottom - bounds.top) * y / 130) << 16))
                        as isize
                };
                let click = |y| {
                    PostMessageW(wnd, WM_LBUTTONDOWN, 1, pos(y));
                    PostMessageW(wnd, WM_LBUTTONUP, 0, pos(y));
                };
                click(90);
                wait();
                click(30);
                wait();
                for u in "小屿A".encode_utf16() {
                    PostMessageW(edit, WM_CHAR, u as usize, 0);
                }
                wait();
                PostMessageW(edit, WM_KEYDOWN, 13, 0);
                wait();
                let ex = GetWindowLongW(wnd, GWL_EXSTYLE) as u32;
                PostMessageW(wnd, WM_CLOSE, 0, 0);
                return ex & WS_EX_NOREDIRECTIONBITMAP != 0;
            }
            panic!("window did not appear")
        });
        let mut app = App {
            end: Instant::now() + Duration::from_secs(5),
            clicks: 0,
            text: String::new(),
            submitted: String::new(),
            hardware: false,
        };
        run(&mut app, opts).unwrap();
        let composed = worker.join().unwrap();
        eprintln!(
            "hardware requested {hardware}, device {}, DirectComposition {composed}",
            app.hardware
        );
        assert_eq!(app.hardware, composed);
        assert_eq!(app.clicks, 1);
        assert_eq!(app.text, "小屿A");
        assert_eq!(app.submitted, app.text);
    }
}
