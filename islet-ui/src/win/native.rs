//! 原生窗口的同步消息处理。按句柄保存几何信息，实时绘制闭包仅在同步派发期间有效。
use super::{Caption, Display, NativeBounds, WindowMode, WindowSpec};
use crate::{pt, rect, Point};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    mem::{size_of, zeroed},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};

/// 只给可缩放的原生窗口声明系统缩放边框和最大化能力。
pub(super) fn style(spec: WindowSpec) -> u32 {
    match spec.mode {
        WindowMode::Native if spec.min_size.is_some() => WS_OVERLAPPEDWINDOW,
        WindowMode::Native => WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
        WindowMode::Custom if spec.taskbar => WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
        WindowMode::Custom => WS_POPUP,
    }
}

#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub min: Option<Point>,
    pub caption: Caption,
}

thread_local! {
    // 同一 UI 线程可同时托管多个原生窗口和悬浮窗；自管窗口不登记。
    static FRAMES: RefCell<HashMap<HWND, Frame>> = RefCell::new(HashMap::new());
    // 系统移动/缩放会在 DispatchMessageW 内运行嵌套消息循环，普通消息泵暂时停住。
    static LIVE: Cell<Option<LiveResize>> = const { Cell::new(None) };
}

/// 仅借用一次同步派发的闭包。回调期间取走入口，防止绘制触发递归 WM_SIZE。
#[derive(Clone, Copy)]
struct LiveResize {
    hwnd: HWND,
    data: *mut (),
    paint: unsafe fn(*mut ()),
}

/// 在原生缩放期间允许重绘当前窗口。回调不经消息参数传递，其他线程无法取得它。
pub(super) unsafe fn dispatch_resize<F: FnMut()>(msg: &MSG, mut draw: F) {
    /// 指针由下方的同一泛型实例生成，仅在当前函数栈帧内有效。
    unsafe fn paint<F: FnMut()>(ptr: *mut ()) {
        unsafe { (&mut *ptr.cast::<F>())() }
    }
    struct Restore(Option<LiveResize>);
    impl Drop for Restore {
        /// 栈帧退出前撤销回调，嵌套派发时恢复外层入口。
        fn drop(&mut self) {
            LIVE.set(self.0);
        }
    }
    // 禁止 panic 穿过 Win32 回调边界。返回 Rust 消息泵后再继续展开。
    let mut failure = None;
    let mut guarded = || {
        if failure.is_none() {
            failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(&mut draw)).err();
        }
    };
    /// 同时绑定数据地址和函数指针，保证擦除及恢复时使用相同的类型。
    fn bind<F: FnMut()>(hwnd: HWND, f: &mut F) -> LiveResize {
        LiveResize {
            hwnd,
            data: std::ptr::from_mut(f).cast(),
            paint: paint::<F>,
        }
    }
    {
        let _restore = Restore(LIVE.replace(Some(bind(msg.hwnd, &mut guarded))));
        DispatchMessageW(msg);
    }
    if let Some(payload) = failure {
        std::panic::resume_unwind(payload);
    }
}

/// 系统拖动时在新的客户区尺寸就绪后立即绘制，其他消息仍通过常规队列处理。
pub(super) fn resize_now(hwnd: HWND) {
    if let Some(live) = LIVE.take() {
        if live.hwnd == hwnd {
            // 安全性：仅 dispatch_resize 注册入口，当前线程独占闭包且尚未返回。
            unsafe { (live.paint)(live.data) };
        }
        LIVE.set(Some(live));
    }
}

/// 首次显示前重算非客户区，保留 Win32 样式但让自绘内容铺满窗口。
pub(super) unsafe fn install(hwnd: HWND, min: Option<Point>) {
    let frame = Frame {
        min,
        caption: Caption::default(),
    };
    FRAMES.with(|frames| frames.borrow_mut().insert(hwnd, frame));
    // 先释放线程局部借用，再调用可能同步触发窗口过程的系统函数。
    SetWindowPos(
        hwnd,
        null_mut(),
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
    );
}

/// 用本帧真实布局覆盖旧的标题栏区域，避免窗口缩放后按钮错位。
pub(super) fn update(hwnd: HWND, caption: Caption) {
    FRAMES.with(|frames| {
        if let Some(frame) = frames.borrow_mut().get_mut(&hwnd) {
            frame.caption = caption;
        }
    });
}

/// 返回值副本，避免在 Win32 嵌套调用期间持有 RefCell 借用。
pub(super) fn frame(hwnd: HWND) -> Option<Frame> {
    FRAMES.with(|frames| frames.borrow().get(&hwnd).copied())
}

/// 移除已销毁窗口的信息，防止系统复用句柄后误用旧命中区域。
pub(super) fn remove(hwnd: HWND) {
    FRAMES.with(|frames| frames.borrow_mut().remove(&hwnd));
}

/// 获取窗口所在显示器，工作区排除任务栏，也支持副屏负坐标。
unsafe fn monitor(hwnd: HWND) -> Option<MONITORINFO> {
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    let handle = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    (GetMonitorInfoW(handle, &mut info) != 0).then_some(info)
}

/// 读取系统最终确认的客户区，以便布局与 Win+方向键、贴靠、还原保持一致。
pub(super) unsafe fn measure(hwnd: HWND, display: &mut Display) -> Option<(i32, i32)> {
    if IsIconic(hwnd) != 0 {
        return None;
    }
    let mut client: RECT = zeroed();
    if GetClientRect(hwnd, &mut client) == 0 || client.right <= 0 || client.bottom <= 0 {
        return None;
    }
    let work = monitor(hwnd)?.rcWork;
    if display.origin != (work.left, work.top) {
        *display = super::platform::display((work.left, work.top));
    }
    let scale = dpi_scale(hwnd);
    display.scale = scale;
    display.work = rect(
        0.,
        0.,
        (work.right - work.left) as f32 / scale,
        (work.bottom - work.top) as f32 / scale,
    );
    display.native = Some(NativeBounds {
        client: rect(
            0.,
            0.,
            client.right as f32 / scale,
            client.bottom as f32 / scale,
        ),
        maximized: IsZoomed(hwnd) != 0,
    });
    Some(super::platform::origin(hwnd))
}

/// 窗口创建初期查询失败时按 96 DPI 计算，避免除零。
unsafe fn dpi_scale(hwnd: HWND) -> f32 {
    match GetDpiForWindow(hwnd) {
        0 => 1.,
        dpi => dpi as f32 / 96.,
    }
}

impl Frame {
    /// 最小尺寸为逻辑像素，最大化矩形为相对于当前显示器的物理像素。
    pub unsafe fn limits(self, hwnd: HWND, info: &mut MINMAXINFO) {
        if let Some(min) = self.min {
            let scale = dpi_scale(hwnd);
            info.ptMinTrackSize.x = (min.x * scale).ceil() as i32;
            info.ptMinTrackSize.y = (min.y * scale).ceil() as i32;
        }
        if let Some(m) = monitor(hwnd) {
            // 自绘边框已取消系统内边距，最大化时无需再向屏幕外延伸。
            info.ptMaxPosition.x = m.rcWork.left - m.rcMonitor.left;
            info.ptMaxPosition.y = m.rcWork.top - m.rcMonitor.top;
            info.ptMaxSize.x = m.rcWork.right - m.rcWork.left;
            info.ptMaxSize.y = m.rcWork.bottom - m.rcWork.top;
        }
    }

    /// 在当前 DPI 下判断八个缩放方向以及标题栏，返回系统命中测试代码。
    pub unsafe fn hit(self, hwnd: HWND, x: i32, y: i32) -> u32 {
        let mut client: RECT = zeroed();
        GetClientRect(hwnd, &mut client);
        let scale = dpi_scale(hwnd);
        let p = pt(x as f32 / scale, y as f32 / scale);
        let size = pt(client.right as f32 / scale, client.bottom as f32 / scale);
        self.region(p, size, IsZoomed(hwnd) != 0)
    }

    /// 缩放边优先于标题栏。最小化、关闭仍走组件事件，保留关闭拦截和按钮反馈。
    fn region(self, p: Point, size: Point, maximized: bool) -> u32 {
        if self.min.is_some() && !maximized {
            let (left, right) = (p.x < 6., p.x >= size.x - 6.);
            let (top, bottom) = (p.y < 6., p.y >= size.y - 6.);
            match (left, right, top, bottom) {
                (true, _, true, _) => return HTTOPLEFT,
                (_, true, true, _) => return HTTOPRIGHT,
                (true, _, _, true) => return HTBOTTOMLEFT,
                (_, true, _, true) => return HTBOTTOMRIGHT,
                (true, _, _, _) => return HTLEFT,
                (_, true, _, _) => return HTRIGHT,
                (_, _, true, _) => return HTTOP,
                (_, _, _, true) => return HTBOTTOM,
                _ => {}
            }
        }
        let c = self.caption;
        if self.min.is_some() && c.maximize.is_some_and(|r| r.contains(p)) {
            return HTMAXBUTTON;
        }
        if c.drag.is_some_and(|r| r.contains(p))
            && !c.minimize.is_some_and(|r| r.contains(p))
            && !c.close.is_some_and(|r| r.contains(p))
        {
            return HTCAPTION;
        }
        HTCLIENT
    }
}
