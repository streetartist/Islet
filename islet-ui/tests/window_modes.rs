#![cfg(windows)]
//! 在独立的 UI 线程中验证两种窗口共存。仅向本进程的测试窗口发送消息。
use islet_ui::{win::*, *};
use std::{
    cell::Cell,
    ptr::null_mut,
    rc::Rc,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    System::Threading::GetCurrentThreadId,
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};

/// 查找本测试创建的可见窗口，避免同名应用或旧进程收到消息。
unsafe fn find(title: &str) -> HWND {
    let name: Vec<_> = title.encode_utf16().chain(Some(0)).collect();
    let hwnd = FindWindowW(std::ptr::null(), name.as_ptr());
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == std::process::id() && IsWindowVisible(hwnd) != 0 {
        hwnd
    } else {
        null_mut()
    }
}

/// 使用物理像素记录外框，验证系统放置结果没有在下一帧被覆盖。
unsafe fn bounds(hwnd: HWND) -> (i32, i32, i32, i32) {
    let mut r: RECT = std::mem::zeroed();
    assert_ne!(GetWindowRect(hwnd, &mut r), 0);
    (r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// 模拟系统按屏幕坐标查询自绘区域，保留负坐标的有符号低 16 位。
unsafe fn hit(hwnd: HWND, x: i32, y: i32) -> u32 {
    let (left, top, _, _) = bounds(hwnd);
    let l = ((top + y) << 16) | ((left + x) & 0xffff);
    SendMessageW(hwnd, WM_NCHITTEST, 0, l as isize) as u32
}

/// 等待异步消息循环完成一次状态转换，超时后由清理守卫结束测试线程。
fn wait_for(mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(6);
    while !ready() {
        assert!(Instant::now() < deadline, "等待窗口更新超时");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// 失败路径也唤醒消息泵，不让断言失败导致测试永久等待。
struct Quit(u32);
impl Drop for Quit {
    fn drop(&mut self) {
        unsafe {
            PostThreadMessageW(self.0, WM_QUIT, 0, 0);
        }
    }
}

/// 同一工作区先打开原生主窗，再动态创建不激活的顶部悬浮窗。
#[test]
fn native_geometry_and_custom_popup_are_independent() {
    const MAIN: &str = "Islet native geometry probe";
    const ISLAND: &str = "Islet custom island probe";
    for hardware in [true, false] {
        let thread = unsafe { GetCurrentThreadId() };
        let worker = std::thread::spawn(move || unsafe {
            let _quit = Quit(thread);
            wait_for(|| !find(MAIN).is_null() && !find(ISLAND).is_null());
            let main = find(MAIN);
            let island = find(ISLAND);
            let scale = GetDpiForWindow(main) as f32 / 96.;
            let px = |v: f32| (v * scale).round() as i32;
            let initial = bounds(island);
            assert_eq!(initial.3, px(42.));
            assert_eq!(GetWindowLongW(island, GWL_STYLE) as u32 & WS_THICKFRAME, 0);
            let ex = GetWindowLongW(island, GWL_EXSTYLE) as u32;
            let flags = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
            assert_eq!(ex & flags, flags);
            assert_eq!(hit(island, initial.2 / 2, 2), HTCLIENT);
            assert_eq!(
                SendMessageW(island, WM_MOUSEACTIVATE, 0, 0),
                MA_NOACTIVATE as isize
            );
            let mask = WS_MAXIMIZEBOX | WS_THICKFRAME;
            assert_eq!(GetWindowLongW(main, GWL_STYLE) as u32 & mask, mask);
            assert_eq!(hit(main, 2, 2), HTTOPLEFT);
            assert_eq!(hit(main, px(60.), px(24.)), HTCAPTION);
            assert_eq!(hit(main, bounds(main).2 - px(63.), px(25.)), HTMAXBUTTON);
            assert_eq!(hit(main, bounds(main).2 - px(26.), px(25.)), HTCLIENT);
            // 验证缩放约束也按系统当前 DPI 传递，不能只在组件端限制布局。
            let mut limits: MINMAXINFO = std::mem::zeroed();
            SendMessageW(
                main,
                WM_GETMINMAXINFO,
                0,
                std::ptr::from_mut(&mut limits) as isize,
            );
            assert_eq!(limits.ptMinTrackSize.x, (280. * scale).ceil() as i32);
            assert_eq!(limits.ptMinTrackSize.y, (160. * scale).ceil() as i32);

            // 用系统接口放置非初始尺寸，随后通过命中位置检查布局也已更新。
            let (x, y, _, _) = bounds(main);
            let target = (x + 4, y + 4, px(363.), px(211.));
            assert_ne!(
                SetWindowPos(
                    main,
                    null_mut(),
                    target.0,
                    target.1,
                    target.2,
                    target.3,
                    SWP_NOZORDER | SWP_NOACTIVATE
                ),
                0
            );
            wait_for(|| hit(main, target.2 - px(63.), px(25.)) == HTMAXBUTTON);
            assert_eq!(bounds(main), target);
            PostMessageW(main, WM_SYSCOMMAND, SC_MAXIMIZE as usize, 0);
            wait_for(|| {
                IsZoomed(main) != 0 && hit(main, bounds(main).2 - px(63.), px(25.)) == HTMAXBUTTON
            });
            assert_eq!(hit(main, 2, 2), HTCAPTION);
            PostMessageW(main, WM_SYSCOMMAND, SC_RESTORE as usize, 0);
            wait_for(|| IsZoomed(main) == 0 && bounds(main) == target);
            // 按下最大化按钮走非客户区，捕获后松开走客户区，必须只切换一次。
            let bx = target.2 - px(63.);
            let by = px(25.);
            wait_for(|| hit(main, bx, by) == HTMAXBUTTON);
            let screen = ((target.1 + by) << 16) | ((target.0 + bx) & 0xffff);
            PostMessageW(
                main,
                WM_NCLBUTTONDOWN,
                HTMAXBUTTON as usize,
                screen as isize,
            );
            PostMessageW(main, WM_LBUTTONUP, 0, ((by << 16) | bx) as isize);
            wait_for(|| IsZoomed(main) != 0);
            PostMessageW(
                main,
                WM_NCLBUTTONDBLCLK,
                HTCAPTION as usize,
                screen as isize,
            );
            wait_for(|| IsZoomed(main) == 0 && bounds(main) == target);
            assert_eq!(bounds(island), initial);
        });
        let opened = Rc::new(Cell::new(false));
        let result = window(MAIN)
            .size(460., 310.)
            .resizable(280., 160.)
            .hardware(hardware)
            .run(move |cx| {
                // 组件重建不能重复打开悬浮窗，否则会掩盖句柄或尺寸错误。
                if !opened.replace(true) {
                    cx.window().open(
                        popup(ISLAND)
                            .anchor(Anchor::Top)
                            .passive(true)
                            .size(200., 42.),
                        |_| text("悬浮窗"),
                    );
                }
                text("原生窗口")
            });
        worker.join().unwrap();
        result.unwrap();
    }
}
