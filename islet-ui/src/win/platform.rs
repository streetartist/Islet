use super::{api::Display, native};
use crate::{pt, rect, Color, Rect};
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{DataExchange::*, Memory::*, Ole::CF_UNICODETEXT},
    UI::{
        Controls::{EM_GETSEL, EM_SETLIMITTEXT, EM_SETSEL, WM_MOUSELEAVE},
        HiDpi::*,
        Input::{Ime::*, KeyboardAndMouse::*},
        Shell::*,
        WindowsAndMessaging::*,
    },
};

pub(super) const WAKE: u32 = WM_APP + 0x32;
pub(super) const TRAY: u32 = WM_APP + 0x33;
pub(super) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub(super) fn coords(l: isize) -> (i32, i32) {
    (l as i16 as i32, (l >> 16) as i16 as i32)
}
pub(super) unsafe fn cursor() -> (i32, i32) {
    let mut p: POINT = zeroed();
    GetCursorPos(&mut p);
    (p.x, p.y)
}
pub(super) unsafe fn origin(hwnd: HWND) -> (i32, i32) {
    let mut r: RECT = zeroed();
    GetWindowRect(hwnd, &mut r);
    (r.left, r.top)
}
pub(super) unsafe fn display(at: (i32, i32)) -> Display {
    let monitor = MonitorFromPoint(POINT { x: at.0, y: at.1 }, MONITOR_DEFAULTTONEAREST);
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(monitor, &mut info);
    let mut dpi = 96;
    let mut y = 96;
    GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut y);
    let s = (dpi as f32 / 96.).max(0.5);
    let r = info.rcWork;
    let mut animate = 1i32;
    SystemParametersInfoW(
        SPI_GETCLIENTAREAANIMATION,
        0,
        (&mut animate as *mut i32).cast(),
        0,
    );
    Display {
        native: None,
        origin: (r.left, r.top),
        scale: s,
        work: rect(
            0.,
            0.,
            (r.right - r.left) as f32 / s,
            (r.bottom - r.top) as f32 / s,
        ),
        reduced_motion: animate == 0,
    }
}
pub(super) type Raw = (HWND, u32, WPARAM, LPARAM);
type Mask = (Rect, f32, f32);
thread_local! {
    static EVENTS:RefCell<VecDeque<Raw>>=const{RefCell::new(VecDeque::new())};
    static MASKS:RefCell<HashMap<HWND,Mask>>=RefCell::new(HashMap::new());
}
pub(super) fn take_event() -> Option<Raw> {
    EVENTS.with(|q| q.borrow_mut().pop_front())
}
pub(super) fn mask(hwnd: HWND, m: Option<Mask>) {
    MASKS.with(|list| {
        let mut all = list.borrow_mut();
        if let Some(m) = m {
            all.insert(hwnd, m);
        } else {
            all.remove(&hwnd);
        }
    });
}
/// A native region also excludes the transparent gutters for windows
/// owned by other processes. The normal precise rounded hit test still
/// handles anti-aliased corners within this region.
pub(super) unsafe fn gutter(hwnd: HWND, region: Option<(i32, i32)>) -> bool {
    let Some((left, right)) = region else {
        return SetWindowRgn(hwnd, null_mut(), 1) != 0;
    };
    let r = CreateRectRgn(left, 0, right, 0x00ff_ffff);
    if r.is_null() {
        return false;
    }
    if SetWindowRgn(hwnd, r, 1) == 0 {
        DeleteObject(r);
        return false;
    }
    true
}
pub(super) fn forget_window(hwnd: HWND) {
    native::remove(hwnd);
    EVENTS.with(|events| events.borrow_mut().retain(|raw| raw.0 != hwnd));
}
pub(super) fn clear() {
    EVENTS.with(|q| q.borrow_mut().clear());
    MASKS.with(|m| m.borrow_mut().clear())
}
unsafe fn push(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) {
    EVENTS.with(|q| {
        let mut q = q.borrow_mut();
        if msg == WM_MOUSEMOVE && q.back().is_some_and(|v| v.0 == hwnd && v.1 == msg) {
            q.pop_back();
        }
        q.push_back((hwnd, msg, w, l));
    });
}
/// 激活与捕获会同步重入窗口过程。常规事件只排队，原生缩放另有受限的同步绘制入口。
pub(super) unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    if let Some(frame) = native::frame(hwnd) {
        match msg {
            // 保留可贴靠的原生样式，但不让系统再绘制一层标题栏。
            WM_NCCALCSIZE | WM_NCPAINT => return 0,
            WM_NCACTIVATE => return DefWindowProcW(hwnd, msg, w, -1),
            WM_GETMINMAXINFO if l != 0 => {
                // 消息参数指向系统借出的结构，只在本次回调内修改。
                frame.limits(hwnd, &mut *(l as *mut MINMAXINFO));
                return 0;
            }
            WM_DPICHANGED if l != 0 => {
                // 建议矩形的指针不能排队到下一帧，必须在返回前消费。
                let r = *(l as *const RECT);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
                push(hwnd, msg, w, 0);
                return 0;
            }
            WM_MOVE => push(hwnd, msg, w, 0),
            WM_SIZE if w != SIZE_MINIMIZED as usize => native::resize_now(hwnd),
            WM_NCMOUSEMOVE if w as u32 == HTMAXBUTTON => {
                // 让系统继续处理贴靠悬停，同时给自绘按钮同步悬停颜色。
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE | TME_NONCLIENT,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut track);
                push(hwnd, msg, w, l);
            }
            WM_NCMOUSELEAVE => push(hwnd, WM_MOUSELEAVE, 0, 0),
            WM_NCMOUSEMOVE => push(hwnd, WM_MOUSELEAVE, 0, 0),
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if w as u32 == HTMAXBUTTON => {
                // 复用客户区捕获和松开检测，避免系统与自绘按钮各切换一次。
                let (x, y) = coords(l);
                let (left, top) = origin(hwnd);
                let client = ((y - top) << 16) | ((x - left) & 0xffff);
                push(hwnd, WM_LBUTTONDOWN, 1, client as isize);
                return 0;
            }
            _ => {}
        }
    }
    match msg {
        // 被动悬浮层仍可处理点击，但不切走用户正在输入的前台窗口。
        WM_MOUSEACTIVATE if GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE != 0 => {
            return MA_NOACTIVATE as isize;
        }
        // CS_DBLCLKS 让 Windows 处理标题栏双击；客户区仍需要完整的第二次按下。
        WM_LBUTTONDBLCLK => {
            push(hwnd, WM_LBUTTONDOWN, w, l);
            return 0;
        }
        WM_CLOSE | WM_HOTKEY | TRAY | WM_RBUTTONUP | WM_LBUTTONDOWN | WM_LBUTTONUP
        | WM_MOUSEWHEEL | WM_MOUSELEAVE | WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE
        | WM_CAPTURECHANGED | WM_KEYDOWN | WM_COMMAND => {
            push(hwnd, msg, w, l);
            return 0;
        }
        WM_MOUSEMOVE => {
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut track);
            push(hwnd, msg, w, l);
            return 0;
        }
        WM_ACTIVATE | WM_SIZE => push(hwnd, msg, w, 0),
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            ValidateRect(hwnd, null());
            return 0;
        }
        WM_NCHITTEST => {
            let (x, y) = coords(l);
            let (left, top) = origin(hwnd);
            if let Some(frame) = native::frame(hwnd) {
                let hit = frame.hit(hwnd, x - left, y - top);
                if hit != HTCLIENT {
                    return hit as isize;
                }
            }
            let ok = MASKS.with(|list| {
                list.borrow().get(&hwnd).is_none_or(|(r, radius, scale)| {
                    r.inside_rounded(
                        pt((x - left) as f32 / scale, (y - top) as f32 / scale),
                        *radius,
                    )
                })
            });
            return if ok {
                HTCLIENT as isize
            } else {
                HTTRANSPARENT as isize
            };
        }
        WM_SETCURSOR if l as u16 == HTCLIENT as u16 => return 1,
        _ if msg >= 0xc000 => push(hwnd, msg, w, l),
        _ => {}
    }
    DefWindowProcW(hwnd, msg, w, l)
}

pub(super) unsafe fn tray(hwnd: HWND, icon: HICON, label: &str, add: bool) {
    let mut info: NOTIFYICONDATAW = zeroed();
    info.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    info.hWnd = hwnd;
    info.uID = 1;
    info.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    info.uCallbackMessage = TRAY;
    info.hIcon = icon;
    for (slot, c) in info.szTip.iter_mut().take(127).zip(label.encode_utf16()) {
        *slot = c
    }
    Shell_NotifyIconW(if add { NIM_ADD } else { NIM_DELETE }, &info);
}
pub fn alert(title: &str, message: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(message).as_ptr(),
            wide(title).as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}
pub fn copy_text(text: &str) -> bool {
    let units = wide(text);
    unsafe {
        let owner = GetActiveWindow();
        if owner.is_null() || OpenClipboard(owner) == 0 {
            return false;
        }
        let block = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2);
        let mut ok = false;
        if !block.is_null() {
            let dst = GlobalLock(block);
            if !dst.is_null() {
                std::ptr::copy_nonoverlapping(units.as_ptr(), dst.cast(), units.len());
                GlobalUnlock(block);
                ok = EmptyClipboard() != 0
                    && !SetClipboardData(CF_UNICODETEXT.into(), block).is_null();
            }
            if !ok {
                GlobalFree(block);
            }
        }
        CloseClipboard();
        ok
    }
}
/// Returns a robust local color sample without storing a screen buffer.
pub fn screen_sample(points: &[(i32, i32)]) -> Option<Color> {
    unsafe {
        let dc = GetDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let mut samples: Vec<_> = points
            .iter()
            .filter_map(|&(x, y)| {
                let c = GetPixel(dc, x, y);
                (c != u32::MAX).then_some(Color(c as u8, (c >> 8) as u8, (c >> 16) as u8, 255))
            })
            .collect();
        ReleaseDC(null_mut(), dc);
        if samples.len() < 2 {
            return None;
        }
        samples.sort_unstable_by_key(|c| c.0 as u32 * 21 + c.1 as u32 * 72 + c.2 as u32 * 7);
        let mid = samples.len() / 2;
        Some(samples[(samples.len() - 1) / 2].blend(samples[mid], 0.5))
    }
}

pub(super) struct Editor {
    pub hwnd: HWND,
    pub anchor: Option<u32>,
    pub blink: std::time::Instant,
}
impl Editor {
    /// A focusable EDIT owns the IME, undo stack and clipboard. Its native
    /// pixels are clipped to an empty region. DirectWrite presents the text.
    pub unsafe fn new(parent: HWND) -> Self {
        let hwnd = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            null(),
            WS_CHILD | ES_AUTOHSCROLL as u32,
            0,
            0,
            2,
            2,
            parent,
            null_mut(),
            null_mut(),
            null(),
        );
        if !hwnd.is_null() {
            let region = CreateRectRgn(0, 0, 0, 0);
            if SetWindowRgn(hwnd, region, 0) == 0 {
                DeleteObject(region);
            }
            SendMessageW(hwnd, EM_SETLIMITTEXT, 4096, 0);
        }
        Self {
            hwnd,
            anchor: None,
            blink: std::time::Instant::now(),
        }
    }
    pub unsafe fn begin(&mut self, value: &str) {
        SetWindowTextW(self.hwnd, wide(value).as_ptr());
        ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        SetFocus(self.hwnd);
        self.select(
            value.encode_utf16().count() as u32,
            value.encode_utf16().count() as u32,
        );
    }
    pub unsafe fn end(&mut self) {
        self.anchor = None;
        if GetFocus() == self.hwnd {
            SetFocus(GetParent(self.hwnd));
        }
        ShowWindow(self.hwnd, SW_HIDE);
        SetWindowTextW(self.hwnd, wide("").as_ptr());
    }
    pub unsafe fn text(&self) -> String {
        let mut v = vec![0u16; GetWindowTextLengthW(self.hwnd).clamp(0, 4096) as usize + 1];
        let len = GetWindowTextW(self.hwnd, v.as_mut_ptr(), v.len() as i32);
        String::from_utf16_lossy(&v[..len.max(0) as usize])
    }
    pub unsafe fn selection(&self) -> (u32, u32) {
        let mut first = 0u32;
        let mut last = 0u32;
        SendMessageW(
            self.hwnd,
            EM_GETSEL,
            (&mut first as *mut u32) as usize,
            (&mut last as *mut u32) as isize,
        );
        (first, last)
    }
    pub unsafe fn select(&mut self, first: u32, last: u32) {
        SendMessageW(self.hwnd, EM_SETSEL, first as usize, last as isize);
        self.blink = std::time::Instant::now();
    }
    pub unsafe fn position(&self, x: i32, y: i32) {
        SetWindowPos(
            self.hwnd,
            null_mut(),
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
    pub unsafe fn composing(&self) -> bool {
        let im = ImmGetContext(self.hwnd);
        if im.is_null() {
            return false;
        }
        let len = ImmGetCompositionStringW(im, GCS_COMPSTR, null_mut(), 0);
        ImmReleaseContext(self.hwnd, im);
        len > 0
    }
}
