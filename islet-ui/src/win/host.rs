use super::{
    access::{Access, Request},
    api::*,
    native,
    platform::*,
    surface::{Renderer, Target},
};
use crate::{pt, Input, Point, Role, Scene, Selection};
use std::{
    mem::zeroed,
    ptr::{null, null_mut},
    sync::mpsc,
    time::{Duration, Instant},
};
use windows::core::{Error, Result};
use windows_sys::Win32::{
    Foundation::*,
    System::{
        LibraryLoader::GetModuleHandleW,
        Threading::{
            CreateWaitableTimerExW, GetCurrentThreadId, SetWaitableTimer,
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS,
        },
    },
    UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

/// Per-loop high precision timer. Does not change the system timer interval
/// and never polls while the application is at rest.
struct WakeTimer(HANDLE);
impl Drop for WakeTimer {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}
impl WakeTimer {
    unsafe fn new() -> Self {
        Self(CreateWaitableTimerExW(
            null(),
            null(),
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
            TIMER_ALL_ACCESS,
        ))
    }
    unsafe fn wait(&self, until: Option<Instant>) -> Result<()> {
        let mut count = 0;
        let mut timeout = u32::MAX;
        if let Some(when) = until {
            let d = when.saturating_duration_since(Instant::now());
            if d.is_zero() {
                return Ok(());
            }
            let ticks = -(d.as_nanos().div_ceil(100).min(i64::MAX as u128) as i64);
            if !self.0.is_null() && SetWaitableTimer(self.0, &ticks, 0, None, null(), 0) != 0 {
                count = 1;
            } else {
                timeout = d.as_nanos().div_ceil(1_000_000).min(u32::MAX as u128 - 1) as u32;
            }
        }
        if MsgWaitForMultipleObjectsEx(count, &self.0, timeout, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
            == WAIT_FAILED
        {
            return Err(Error::from_thread());
        }
        Ok(())
    }
}

struct Window<A> {
    id: WindowId,
    title: String,
    cascade: usize,
    access: Option<Access<A>>,
    observer: crate::Observer,
    motion_due: Option<Instant>,
    inspect: bool,
    pointer: Point,
    click: Option<Point>,
    thumb: Option<(A, crate::Viewport, f32, crate::Transform)>,
    pending_tab: Option<crate::TabStep<A>>,
    restore_focus: Vec<Option<A>>,
    hwnd: HWND,
    spec: WindowSpec,
    editor: Editor,
    scene: Option<Scene<A>>,
    input: Input<A>,
    target: Option<Target>,
    display: Display,
    anchor: Option<Anchor>,
    position: Option<(i32, i32)>,
    start: Option<(i32, i32)>,
    sizing: Option<(crate::ResizeEdge, Point, (i32, i32), f32)>,
    dragged: bool,
    dirty: bool,
    drawn_scale: f32,
    margin: i32,
    gutter: Option<(i32, i32)>,
}
impl<A> Drop for Window<A> {
    fn drop(&mut self) {
        unsafe {
            self.access = None;
            mask(self.hwnd, None);
            self.target = None;
            DestroyWindow(self.hwnd);
            forget_window(self.hwnd);
        }
    }
}
impl<A: Clone + PartialEq> Window<A> {
    unsafe fn create(
        id: WindowId,
        class: &[u16],
        spec: WindowSpec,
        title: &str,
        renderer: &Renderer,
    ) -> Result<Self> {
        let mut ex = if spec.taskbar {
            WS_EX_APPWINDOW
        } else {
            WS_EX_TOOLWINDOW
        };
        if spec.topmost {
            ex |= WS_EX_TOPMOST
        }
        if spec.through {
            ex |= WS_EX_TRANSPARENT | WS_EX_NOACTIVATE
        }
        let gpu = renderer.accelerated() && !spec.through;
        ex |= if gpu {
            WS_EX_NOREDIRECTIONBITMAP
        } else {
            WS_EX_LAYERED
        };
        let style = native::style(spec);
        let hwnd = CreateWindowExW(
            ex,
            class.as_ptr(),
            wide(title).as_ptr(),
            style,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if hwnd.is_null() {
            return Err(Error::from_thread());
        }
        if spec.mode == WindowMode::Native {
            native::install(hwnd, spec.min_size);
        }
        let editor = Editor::new(hwnd);
        let target = if gpu {
            renderer.attach(hwnd).ok()
        } else {
            None
        };
        let mut window = Self {
            id,
            title: title.to_owned(),
            cascade: 0,
            access: (!spec.through).then(|| Access::attach(hwnd)),
            hwnd,
            spec,
            editor,
            scene: None,
            input: Input::default(),
            target,
            display: display((0, 0)),
            anchor: None,
            position: None,
            start: None,
            sizing: None,
            dragged: false,
            dirty: true,
            observer: crate::Observer::default(),
            motion_due: None,
            inspect: false,
            pointer: Point::default(),
            click: None,
            thumb: None,
            pending_tab: None,
            restore_focus: Vec::new(),
            drawn_scale: 0.,
            margin: 0,
            gutter: None,
        };
        if gpu && window.target.is_none() {
            window.software()
        }
        Ok(window)
    }
    unsafe fn software(&mut self) {
        self.target = None;
        let ex = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32;
        SetWindowLongW(
            self.hwnd,
            GWL_EXSTYLE,
            ((ex & !WS_EX_NOREDIRECTIONBITMAP) | WS_EX_LAYERED) as i32,
        );
    }
    unsafe fn focus(&mut self, id: Option<A>, keyboard: bool) {
        if self
            .input
            .selection
            .as_ref()
            .is_some_and(|v| Some(v.target()) != id.as_ref())
        {
            self.input.selection = None
        }
        let field = id
            .as_ref()
            .and_then(|a| self.scene.as_ref()?.control(a))
            .and_then(|v| {
                if let Role::Field { value, .. } = &v.role {
                    Some(value.clone())
                } else {
                    None
                }
            });
        if self
            .input
            .editing
            .as_ref()
            .is_some_and(|(v, _)| Some(v) != id.as_ref() || field.is_none())
        {
            self.editor.end();
            self.input.editing = None;
        }
        if let (Some(text), Some(action)) = (field, id.as_ref()) {
            // 被动窗口的隐藏 EDIT 控件也不能夺取键盘焦点。
            if GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE != 0 {
                return;
            }
            if self.input.editing.is_none() {
                self.editor.begin(&text);
                let (first, last) = self.editor.selection();
                self.input.editing = Some((
                    action.clone(),
                    Selection {
                        first,
                        last,
                        caret_visible: true,
                    },
                ));
            }
        }
        self.input.keyboard = keyboard;
        self.input.focus = id;
        self.dirty = true;
    }
    unsafe fn hide(&mut self) {
        if let Some(a) = &mut self.access {
            a.update(None, None, &self.title, self.display.scale, 0);
        }
        if self.scene.take().is_none() {
            return;
        }
        if GetCapture() == self.hwnd {
            ReleaseCapture();
        }
        self.editor.end();
        self.input = Input::default();
        self.position = None;
        self.anchor = None;
        self.display.native = None;
        self.start = None;
        self.sizing = None;
        self.dragged = false;
        self.drawn_scale = 0.;
        ShowWindow(self.hwnd, SW_HIDE);
    }
    unsafe fn move_by(&mut self, by: Point) {
        let Some(scene) = &self.scene else { return };
        let Some((x, y)) = self.position else { return };
        let s = self.display.scale;
        let nx = x + (by.x * s).round() as i32;
        let ny = y + (by.y * s).round() as i32;
        if self.spec.mode == WindowMode::Native {
            // 显式移动请求只提交一次，实际位置由后续系统消息确认。
            SetWindowPos(
                self.hwnd,
                null_mut(),
                nx,
                ny,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            return;
        }
        let d = display((nx + (scene.bounds.w * s * 0.5) as i32, ny + 16));
        if d.scale != s || d.origin != self.display.origin {
            self.display = d;
        }
        let (left, top) = d.origin;
        self.position = Some((
            nx.clamp(
                left - (scene.bounds.w * d.scale) as i32 + 64,
                left + (d.work.w * d.scale) as i32 - 64,
            ),
            ny.clamp(top, top + ((d.work.h - 45.).max(0.) * d.scale) as i32),
        ));
        self.dirty = true;
    }
    unsafe fn render<T: Application<Action = A>>(
        &mut self,
        id: usize,
        app: &mut T,
        renderer: &mut Renderer,
    ) -> Result<()> {
        self.dirty = false;
        let native = self.spec.mode == WindowMode::Native;
        // 原生窗口仅在首次挂载时使用场景尺寸。再次绘制时读取系统结果，
        // 避免贴靠、最大化或跨屏移动后用旧场景把窗口拉回原位。
        let place_native = native && self.anchor.is_none();
        if native && self.scene.is_some() {
            if let Some(origin) = native::measure(self.hwnd, &mut self.display) {
                // 显式 reposition() 会清空锚点，只有这时才重新计算位置。
                self.position = (!place_native).then_some(origin);
            }
        }
        if let Some((_, sel)) = &mut self.input.editing {
            (sel.first, sel.last) = self.editor.selection();
        }
        let now = Instant::now();
        self.input.timeline.begin(now, self.display.reduced_motion);
        let Some(mut view) = self
            .observer
            .observe(|| app.view(id, self.display, self.input.clone()))
        else {
            self.input.timeline.clear();
            self.motion_due = None;
            self.thumb = None;
            self.pending_tab = None;
            self.restore_focus.clear();
            self.hide();
            return Ok(());
        };
        let first = self.scene.is_none();
        let mut title_changed = false;
        if let Some(title) = app.window_title(id).filter(|title| *title != self.title) {
            self.title = title.to_owned();
            SetWindowTextW(self.hwnd, wide(title).as_ptr());
            title_changed = true;
        }
        if first || (!native && self.anchor != Some(view.anchor)) {
            let monitor = match view.anchor {
                Anchor::Pointer => cursor(),
                Anchor::Physical(x, y) => (x, y),
                _ => (0, 0),
            };
            let d = display(monitor);
            if self.display.origin != d.origin || d.scale != self.display.scale {
                self.display = d;
                if let Some(v) = self
                    .observer
                    .observe(|| app.view(id, d, self.input.clone()))
                {
                    view = v
                }
            }
            self.position = None;
        }
        self.anchor = Some(view.anchor);
        let mut scene = view.scene;
        if let Some(bounds) = self.display.native {
            // 低层 Application 即使仍按旧尺寸绘制，软件合成也不应改变 HWND 的尺寸。
            scene.bounds = bounds.client;
        }
        let old_depth = self.scene.as_ref().map_or(0, Scene::modal_depth);
        if scene.overlay.is_some() {
            if let Some(old) = self.scene.as_ref() {
                scene.retain_popups(old);
            }
            self.observer.include(|| app.finish_view(id, &mut scene));
        } else {
            app.finish_view(id, &mut scene);
        }
        let depth = scene.modal_depth();
        if native {
            // 模态弹层打开时禁止命中被遮挡的标题栏按钮。
            native::update(
                self.hwnd,
                if depth == 0 {
                    view.caption
                } else {
                    Caption::default()
                },
            );
        }
        if depth > old_depth {
            self.restore_focus.resize(depth, self.input.focus.clone());
        }
        if self.inspect {
            scene.debug_overlay(self.pointer);
        }
        self.input.timeline.finish();
        self.motion_due = self.input.timeline.next_wakeup();
        let scale = self.display.scale;
        let area = scene.bounds;
        let w = (area.w * scale).round().max(1.) as i32;
        let h = (area.h * scale).round().max(1.) as i32;
        let (x, y) = if native && !place_native {
            self.position.unwrap_or_else(|| origin(self.hwnd))
        } else if view.maximized {
            // Leave the restore rectangle untouched while occupying the
            // monitor's working area. This also preserves negative origins.
            self.display.origin
        } else if matches!(view.anchor, Anchor::Center | Anchor::Pointer) {
            *self.position.get_or_insert_with(|| {
                let d = self.display;
                let (x, y) = d.place(view.anchor, area, cursor());
                if view.anchor != Anchor::Center || self.cascade == 0 {
                    return (x, y);
                }
                let step = ((self.cascade % 8) as f32 * 26. * scale).round() as i32;
                let right = d.origin.0 + ((d.work.w - area.w).max(0.) * scale).round() as i32;
                let bottom = d.origin.1 + ((d.work.h - area.h).max(0.) * scale).round() as i32;
                ((x + step).min(right), (y + step).min(bottom))
            })
        } else {
            self.display.place(view.anchor, area, cursor())
        };
        let ex = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32;
        let next_ex = if view.no_activate || self.spec.through {
            ex | WS_EX_NOACTIVATE
        } else {
            ex & !WS_EX_NOACTIVATE
        };
        if next_ex != ex {
            SetWindowLongW(self.hwnd, GWL_EXSTYLE, next_ex as i32);
        }
        let stage = view
            .top_stage
            .filter(|_| !native && self.target.is_some())
            .map(|(max_width, goal)| {
                let stage_width = max_width.min(self.display.work.w).max(area.w);
                let frame = crate::rect(0., 0., stage_width, area.h);
                let width = (stage_width * scale).round().max(w as f32) as i32;
                let margin =
                    (x - self.display.place(view.anchor, frame, (0, 0)).0).clamp(0, width - w);
                (
                    margin,
                    width,
                    (goal.min(self.display.work.h) * scale).round().max(1.) as i32,
                )
            });
        let changes =
            if self.drawn_scale != scale || first || self.margin != stage.map_or(0, |s| s.0) {
                crate::Damage::full(area)
            } else {
                scene.changes(self.scene.as_ref().unwrap())
            };
        let damage = changes.bounds();
        let mut repaint = (0, 0);
        let mut actual = zeroed::<RECT>();
        let submitted = Instant::now();
        renderer.stages = Default::default();
        let previous_stats = renderer.shader_stats();
        GetWindowRect(self.hwnd, &mut actual);
        if IsIconic(self.hwnd) == 0 {
            if !changes.is_empty() {
                if let Some(target) = self.target.as_mut() {
                    match renderer.present(target, &scene, scale, &changes, stage) {
                        Ok(counts) => repaint = counts,
                        Err(_) => self.software(),
                    }
                }
                if self.target.is_none() {
                    let at = (!native || place_native).then_some(POINT { x, y });
                    renderer.layered(self.hwnd, &scene, scale, at)?;
                    repaint = (1, w as u64 * h as u64);
                }
            }
            let staged = stage.filter(|_| self.target.is_some());
            let (margin, outer_w, goal_h) = staged.unwrap_or((0, w, h));
            // Moving/resizing an HWND or replacing its HRGN on every draw
            // invalidates unrelated desktop regions. During a transition only
            // change the visual clip and the logical hit-test mask.
            let in_flight = h != goal_h;
            let outer_h = if in_flight {
                (actual.bottom - actual.top).max(h).max(goal_h)
            } else {
                h
            };
            let next = (outer_w != w && !in_flight).then_some((margin, margin + w));
            if self.gutter != next && gutter(self.hwnd, next) {
                self.gutter = next;
            }
            let shift = margin as f32 / scale;
            mask(
                self.hwnd,
                view.mask
                    .or_else(|| staged.map(|_| (area, 0.)))
                    .map(|(r, radius)| (r.offset(shift, 0.), radius, scale)),
            );
            if let Some(p) = self.input.pointer.as_mut() {
                p.x += (self.margin - margin) as f32 / scale;
            }
            self.margin = margin;
            let moved = (
                actual.left,
                actual.top,
                actual.right - actual.left,
                actual.bottom - actual.top,
            ) != (x - margin, y, outer_w, outer_h);
            if first || ((!native || place_native) && moved) {
                let flags = SWP_NOACTIVATE
                    | SWP_NOOWNERZORDER
                    | if self.spec.topmost { 0 } else { SWP_NOZORDER };
                SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    x - margin,
                    y,
                    outer_w,
                    outer_h,
                    flags,
                );
            }
            if first {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.drawn_scale = scale;
        } else {
            self.motion_due = None;
            self.drawn_scale = 0.
        }
        let (shaders, failures) = renderer.shader_stats();
        app.presented(FrameInfo {
            window: id,
            started: now,
            build: submitted.saturating_duration_since(now),
            submit: submitted.elapsed(),
            stages: renderer.stages,
            layers: scene.layers.len(),
            targets: scene.hits.len(),
            damage,
            gpu: self.target.is_some(),
            shader_draws: shaders - previous_stats.0,
            shader_failures: failures - previous_stats.1,
            resources: renderer.resources(),
            regions: repaint.0,
            repainted_pixels: repaint.1,
        });
        if let Some(a) = &mut self.access {
            a.update(
                Some(&scene),
                if title_changed {
                    None
                } else {
                    self.scene.as_ref()
                },
                &self.title,
                scale,
                self.margin,
            );
        }
        self.scene = Some(scene);
        if depth != old_depth {
            self.pending_tab = None;
            let scene = self.scene.as_ref().unwrap();
            let requested = if depth > old_depth {
                scene
                    .hits
                    .iter()
                    .find(|h| h.role == Role::Radio(true))
                    .map(|h| h.id.clone())
            } else {
                let old = self.restore_focus.get(depth).cloned().flatten();
                self.restore_focus.truncate(depth);
                old.and_then(|k| scene.control(&k).map(|h| h.id.clone()))
            };
            let focused = requested.or_else(|| scene.focus_next(false));
            self.focus(focused, self.input.keyboard);
        }
        if let Some(tab) = self.pending_tab.take() {
            let scene = self.scene.as_ref().unwrap();
            let focused = match tab {
                crate::TabStep::Reveal { target, .. } => {
                    scene.control(&target).map(|h| h.id.clone())
                }
                crate::TabStep::More {
                    scroll, reverse, ..
                } => scene.after_page(&scroll, reverse),
                crate::TabStep::Focus(action) => action,
            };
            self.focus(focused, true)
        }
        if let Some((act, sel)) = &self.input.editing {
            if let Some(hit) = self.scene.as_ref().unwrap().control(act) {
                if let Role::Field { value, font } = &hit.role {
                    if self.editor.text() != *value {
                        SetWindowTextW(self.editor.hwnd, wide(value).as_ptr());
                        let end = value.encode_utf16().count() as u32;
                        self.editor.select(end, end);
                    }
                    let caret =
                        renderer
                            .paint
                            .caret_x(value, *font, hit.local.pad(12., 0.), sel.last);
                    let caret = hit.transform.point(pt(caret, hit.local.cy()));
                    self.editor.position(
                        (caret.x * scale).round() as i32 + self.margin,
                        (caret.y * scale).round() as i32,
                    );
                }
            } else {
                self.focus(None, false);
            }
        }
        if self
            .input
            .focus
            .as_ref()
            .is_some_and(|id| self.scene.as_ref().unwrap().control(id).is_none())
        {
            self.focus(None, false);
        }
        Ok(())
    }
    unsafe fn key<M>(&mut self, id: usize, key: u16) -> Option<Event<A, M>> {
        let scene = self.scene.as_ref()?;
        let editing = self.input.editing.is_some();
        if let Some(hit) = self.input.focus.as_ref().and_then(|id| scene.control(id)) {
            if hit.role == Role::Selectable {
                use crate::TextMove::*;
                let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
                let shift = GetKeyState(VK_SHIFT as i32) < 0;
                let motion = match key {
                    VK_LEFT => Some(Previous),
                    VK_RIGHT => Some(Next),
                    VK_UP => Some(Up),
                    VK_DOWN => Some(Down),
                    VK_HOME => Some(if ctrl { Start } else { LineStart }),
                    VK_END => Some(if ctrl { End } else { LineEnd }),
                    _ => None,
                };
                if let Some(direction) = motion {
                    self.input.move_selection(hit, direction, shift);
                    self.input.keyboard = true;
                    self.dirty = true;
                    return None;
                }
                if ctrl && key == b'A' as u16 {
                    self.input.select_all(hit);
                    self.input.keyboard = true;
                    self.dirty = true;
                    return None;
                }
                if ctrl && key == b'C' as u16 {
                    if let Some(text) = self.input.selected_text(hit) {
                        super::copy_text(text);
                    }
                    return None;
                }
                if key == VK_ESCAPE && self.input.selection.take().is_some() {
                    self.dirty = true;
                    return None;
                }
                if key == VK_RETURN || key == VK_SPACE {
                    return None;
                }
            }
            if let Role::Slider(model) = hit.role {
                let value = match key {
                    VK_LEFT | VK_DOWN => Some(model.value - model.step),
                    VK_RIGHT | VK_UP => Some(model.value + model.step),
                    VK_HOME => Some(model.min),
                    VK_END => Some(model.max),
                    _ => None,
                };
                if let Some(value) = value {
                    self.input.keyboard = true;
                    self.dirty = true;
                    return Some(Event::Adjust(id, hit.id.clone(), model.snap(value)));
                }
            }
        }
        match key {
            VK_F12 if GetKeyState(VK_CONTROL as i32) < 0 && GetKeyState(VK_SHIFT as i32) < 0 => {
                self.inspect = !self.inspect;
                self.dirty = true;
                None
            }
            VK_ESCAPE if scene.dismiss_action().is_some() => {
                Some(Event::Click(id, scene.dismiss_action()?.clone()))
            }
            VK_TAB | VK_DOWN | VK_UP if key == VK_TAB || scene.is_menu() && !editing => {
                let step = scene
                    .tab_step(key == VK_UP || key == VK_TAB && GetKeyState(VK_SHIFT as i32) < 0);
                match &step {
                    crate::TabStep::Focus(id) => {
                        self.focus(id.clone(), true);
                        None
                    }
                    crate::TabStep::Reveal { scroll, offset, .. }
                    | crate::TabStep::More { scroll, offset, .. } => {
                        let follow = Some(Event::Scroll(id, scroll.clone(), *offset));
                        self.pending_tab = Some(step);
                        self.dirty = true;
                        follow
                    }
                }
            }
            VK_PRIOR | VK_NEXT if !editing => {
                let focused = self
                    .input
                    .focus
                    .as_ref()
                    .and_then(|k| scene.hits.iter().position(|h| &h.id == k));
                let index = scene
                    .regions
                    .iter()
                    .rposition(|v| focused.is_none_or(|i| v.hits.contains(&i)))
                    .unwrap_or(0);
                let r = scene.regions.get(index)?.local;
                let next = r.offset + if key == VK_PRIOR { -0.9 } else { 0.9 } * r.bounds.h;
                Some(Event::Scroll(
                    id,
                    scene.scrolls[index].0.clone(),
                    next.clamp(0., r.limit),
                ))
            }
            VK_RETURN if editing => {
                let action = scene.control(&self.input.editing.as_ref()?.0)?.id.clone();
                Some(Event::Submit(id, action, self.editor.text()))
            }
            VK_ESCAPE if editing => {
                self.focus(None, false);
                None
            }
            VK_RETURN | VK_SPACE if self.input.keyboard && self.input.focus.is_some() => Some(
                Event::Click(id, scene.control(self.input.focus.as_ref()?)?.id.clone()),
            ),
            _ => Some(Event::Key(
                id,
                match key {
                    VK_RETURN => Key::Enter,
                    VK_ESCAPE => Key::Escape,
                    VK_UP => Key::Up,
                    VK_DOWN => Key::Down,
                    VK_SPACE => Key::Space,
                    VK_LEFT => Key::Left,
                    VK_RIGHT => Key::Right,
                    VK_HOME => Key::Home,
                    VK_END => Key::End,
                    VK_DELETE => Key::Delete,
                    _ => Key::Other(key),
                },
            )),
        }
    }
    unsafe fn input<M>(
        &mut self,
        id: usize,
        raw: Raw,
        renderer: &mut Renderer,
    ) -> Option<Event<A, M>> {
        let (hwnd, msg, w, l) = raw;
        match msg {
            WM_MOVE | WM_SIZE if self.spec.mode == WindowMode::Native && IsIconic(hwnd) == 0 => {
                // WM_WINDOWPOSCHANGED 由 DefWindowProc 拆成这两条消息。
                // 只请求下一帧，避免在同步窗口回调中重入组件树。
                self.dirty |= self.scene.is_some();
                return None;
            }
            WM_HOTKEY => return Some(Event::Hotkey),
            TRAY if matches!(l as u32, WM_RBUTTONUP | WM_LBUTTONUP) => {
                return Some(Event::Tray {
                    right: l as u32 == WM_RBUTTONUP,
                })
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
                if self.start.is_none() {
                    self.display = display(if self.spec.taskbar {
                        self.position.unwrap_or((0, 0))
                    } else {
                        (0, 0)
                    });
                    self.position = None;
                    self.drawn_scale = 0.;
                    self.dirty = true;
                }
                return None;
            }
            WM_SIZE => {
                if w == SIZE_MINIMIZED as usize {
                    self.motion_due = None;
                    self.drawn_scale = 0.;
                } else if self.drawn_scale == 0. {
                    self.dirty = true
                }
                return None;
            }
            WM_CLOSE => return Some(Event::Close(id)),
            _ => {}
        }
        self.scene.as_ref()?;
        let scale = self.display.scale;
        let (mut x, mut y) = coords(l);
        let (left, top) = origin(hwnd);
        if msg == WM_MOUSEWHEEL || msg == WM_NCMOUSEMOVE {
            x -= left;
            y -= top;
        }
        let msg = if msg == WM_NCMOUSEMOVE {
            WM_MOUSEMOVE
        } else {
            msg
        };
        let point = pt((x - self.margin) as f32 / scale, y as f32 / scale);
        if matches!(
            msg,
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSELEAVE
        ) {
            let next = (msg != WM_MOUSELEAVE).then_some(point);
            if next != self.input.pointer {
                self.input.pointer = next;
                self.dirty |= self.scene.as_ref()?.tracks_pointer;
            }
        }
        let hit = self.scene.as_ref()?.hit(point).cloned();
        let action = hit.as_ref().map(|h| h.id.clone());
        match msg {
            WM_ACTIVATE => {
                if (w & 0xffff) == WA_INACTIVE as usize {
                    self.focus(None, false);
                    self.input.hover = None;
                    return Some(Event::Blur(id));
                }
                return Some(Event::Activated(id));
            }
            WM_MOUSEWHEEL => {
                let step = -((w >> 16) as i16 as f32) / 120. * 51.;
                if let Some((key, v)) = self
                    .scene
                    .as_ref()?
                    .scrolls
                    .iter()
                    .rev()
                    .find(|(_, v)| v.bounds.contains(point))
                {
                    return Some(Event::Scroll(
                        id,
                        key.clone(),
                        (v.offset + step).clamp(0., v.limit),
                    ));
                }
            }
            WM_RBUTTONUP => return Some(Event::Context(id, action)),
            WM_LBUTTONDOWN => {
                let scene = self.scene.as_ref()?;
                for ((action, screen), region) in scene.scrolls.iter().zip(&scene.regions).rev() {
                    if !screen.bounds.contains(point) {
                        continue;
                    }
                    let Some(inverse) = region.transform.inverse() else {
                        continue;
                    };
                    let local = inverse.point(point);
                    let v = region.local;
                    if v.thumb().is_some_and(|t| t.pad(-5., -1.).contains(local)) {
                        self.thumb = Some((action.clone(), v, local.y, inverse));
                        SetCapture(hwnd);
                        return None;
                    }
                }
                let initial = (x + left, y + top);
                self.start = Some(initial);
                self.sizing = match hit.as_ref().map(|h| &h.role) {
                    Some(Role::Resize(edge)) => {
                        Some((*edge, pt(scene.bounds.w, scene.bounds.h), initial, scale))
                    }
                    _ => None,
                };
                self.dragged = false;
                self.input.down = action.clone();
                if !hit
                    .as_ref()
                    .is_some_and(|h| matches!(h.role, Role::Resize(_)))
                {
                    self.focus(action, false);
                }
                SetCapture(hwnd);
                if let Some(h) = hit {
                    if h.role == Role::Selectable {
                        self.input
                            .select_at(&h, point, GetKeyState(VK_SHIFT as i32) < 0);
                        self.dirty = true;
                        return None;
                    }
                    if let Role::Slider(model) = h.role {
                        let local = h.transform.inverse()?.point(point);
                        return Some(Event::Adjust(id, h.id, model.at(h.local, local)));
                    }
                    if let Role::Field { value, font } = h.role {
                        let selection = self.editor.selection();
                        let i = renderer.paint.edit_hit(
                            &value,
                            font,
                            h.local.pad(12., 0.),
                            h.transform.inverse()?.point(point).x,
                            selection.1,
                        );
                        let anchor = if GetKeyState(VK_SHIFT as i32) < 0 {
                            selection.0
                        } else {
                            i
                        };
                        self.editor.anchor = Some(anchor);
                        self.editor.select(anchor, i);
                    }
                }
            }
            WM_MOUSELEAVE => {
                if self.input.hover.take().is_some() {
                    self.dirty = true
                }
            }
            WM_CAPTURECHANGED => {
                self.thumb = None;
                self.editor.anchor = None;
                self.start = None;
                self.sizing = None;
                if self.input.down.take().is_some() {
                    self.dirty = true;
                }
            }
            WM_MOUSEMOVE | WM_LBUTTONUP => {
                let finished = msg == WM_LBUTTONUP;
                // SetCapture can enqueue a move with the old cursor position
                // after a rapid click or a window move. It must not start a
                // drag unless the primary button is still held.
                if !finished && w & 1 == 0 && (self.start.is_some() || self.thumb.is_some()) {
                    return None;
                }
                if self.inspect && self.pointer != point {
                    self.pointer = point;
                    self.dirty = true;
                }
                if let Some((key, v, y, inverse)) = self.thumb.clone() {
                    if finished {
                        self.thumb = None;
                        ReleaseCapture();
                    }
                    let travel = (v.bounds.h - v.thumb()?.h).max(1.);
                    return Some(Event::Scroll(
                        id,
                        key,
                        (v.offset + (inverse.point(point).y - y) * v.limit / travel)
                            .clamp(0., v.limit),
                    ));
                }
                let resize = self
                    .input
                    .down
                    .as_ref()
                    .and_then(|a| self.scene.as_ref()?.control(a))
                    .filter(|h| matches!(h.role, Role::Resize(_)));
                let pointer = match resize.or(hit.as_ref()).map(|h| &h.role) {
                    Some(Role::Resize(edge)) => {
                        use crate::ResizeEdge::*;
                        match edge {
                            Left | Right => IDC_SIZEWE,
                            Top | Bottom => IDC_SIZENS,
                            TopLeft | BottomRight => IDC_SIZENWSE,
                            TopRight | BottomLeft => IDC_SIZENESW,
                        }
                    }
                    Some(Role::Field { .. } | Role::Selectable) => IDC_IBEAM,
                    Some(Role::Slider(_)) => IDC_SIZEWE,
                    Some(Role::Barrier) => IDC_ARROW,
                    Some(Role::Drag) if self.dragged => IDC_SIZEALL,
                    Some(_) => IDC_HAND,
                    None => IDC_ARROW,
                };
                SetCursor(LoadCursorW(null_mut(), pointer));
                if self.input.hover != action {
                    self.input.hover = action.clone();
                    self.dirty = true;
                }
                let Some((sx, sy)) = self.start else {
                    return None;
                };
                let delta = pt(
                    (x + left - sx) as f32 / scale,
                    (y + top - sy) as f32 / scale,
                );
                let down = self.input.down.clone();
                if finished {
                    self.start = None;
                    self.dirty = true;
                    ReleaseCapture();
                }
                if let Some(h) = down.as_ref().and_then(|a| self.scene.as_ref()?.control(a)) {
                    if h.role == Role::Selectable {
                        let prev = self.input.selection.as_ref().map(|s| s.head());
                        self.input.select_at(h, point, true);
                        self.dirty |= prev != self.input.selection.as_ref().map(|s| s.head());
                        if finished {
                            self.input.down = None
                        }
                        return None;
                    }
                    if let Role::Slider(model) = h.role {
                        if finished {
                            self.input.down = None
                        }
                        return Some(Event::Adjust(
                            id,
                            h.id.clone(),
                            model.at(h.local, h.transform.inverse()?.point(point)),
                        ));
                    }
                }
                if let Some(anchor) = self.editor.anchor {
                    if let Some(field) = down.as_ref().and_then(|d| self.scene.as_ref()?.control(d))
                    {
                        if let Role::Field { value, font } = &field.role {
                            let i = renderer.paint.edit_hit(
                                value,
                                *font,
                                field.local.pad(12., 0.),
                                field.transform.inverse()?.point(point).x,
                                self.editor.selection().1,
                            );
                            self.editor.select(anchor, i);
                            self.dirty = true;
                        }
                    }
                    if finished {
                        self.input.down = None;
                        self.editor.anchor = None
                    }
                    return None;
                }
                if let Some(ref drag) = down {
                    if self.scene.as_ref()?.control(drag).is_some_and(|h| {
                        matches!(h.role, Role::Resize(_))
                            || h.role == Role::Drag
                                && (self.dragged || delta.x.abs().max(delta.y.abs()) > 3.)
                    }) {
                        self.dragged = true;
                        if !finished {
                            self.start = Some((x + left, y + top));
                        } else {
                            self.input.down = None;
                        }
                        let resize = self.sizing.map(|(edge, start_size, (px, py), dpi)| {
                            crate::ResizeDrag {
                                edge,
                                start_size,
                                travel: pt(
                                    (x + left - px) as f32 / dpi,
                                    (y + top - py) as f32 / dpi,
                                ),
                            }
                        });
                        if finished {
                            self.sizing = None;
                        }
                        return Some(Event::Drag {
                            window: id,
                            resize,
                            action: drag.clone(),
                            delta,
                            point,
                            over: action,
                            finished,
                        });
                    }
                }
                if finished && !self.dragged {
                    if let Some(clicked) = self.input.release(action.as_ref()) {
                        self.click = Some(point);
                        return Some(Event::Click(
                            id,
                            self.scene.as_ref()?.control(&clicked)?.id.clone(),
                        ));
                    }
                }
            }
            WM_COMMAND if l == self.editor.hwnd as isize && (w >> 16) as u32 == EN_CHANGE => {
                if let Some((a, _)) = &self.input.editing {
                    let text = self.editor.text();
                    if self
                        .scene
                        .as_ref()?
                        .control(a)
                        .is_some_and(|h| matches!(&h.role,Role::Field{value,..} if *value!=text))
                    {
                        return Some(Event::Change(
                            id,
                            self.scene.as_ref()?.control(a)?.id.clone(),
                            text,
                        ));
                    }
                }
            }
            WM_KEYDOWN => return self.key(id, w as u16),
            _ => {}
        }
        None
    }
    unsafe fn process_editor(&mut self, m: &MSG) -> bool {
        if m.hwnd != self.editor.hwnd || self.input.editing.is_none() {
            return false;
        }
        let key = m.wParam as u16;
        if matches!(
            m.message,
            WM_KEYDOWN | WM_CHAR | WM_IME_COMPOSITION | WM_PASTE | WM_CUT | WM_CLEAR | WM_UNDO
        ) {
            self.dirty = true;
            self.editor.blink = Instant::now();
            self.input.editing.as_mut().unwrap().1.caret_visible = true;
        }
        if m.message == WM_KEYDOWN && !self.editor.composing() {
            if matches!(key, VK_TAB | VK_ESCAPE | VK_RETURN) {
                SendMessageW(self.hwnd, WM_KEYDOWN, m.wParam, m.lParam);
                return true;
            }
            if key == b'A' as u16 && GetKeyState(VK_CONTROL as i32) < 0 {
                self.editor.select(0, u32::MAX);
                return true;
            }
        }
        false
    }
}

struct System<'a, T: Application> {
    app: &'a mut T,
    window: Vec<Window<T::Action>>,
    next_id: WindowId,
    renderer: Renderer,
    options: Options,
    icon: HICON,
    revive: u32,
    quit: bool,
}
impl<T: Application> System<'_, T> {
    unsafe fn notify(&mut self, event: Event<T::Action, T::Message>) -> Result<()> {
        let mut cmd = Commands {
            next_id: self.next_id,
            ..Commands::default()
        };
        if let Event::Click(id, _) = &event {
            cmd.pointer = self
                .window
                .iter_mut()
                .find(|w| w.id == *id)
                .and_then(|w| w.click.take());
        }
        self.app.event(event, &mut cmd);
        if cmd.quit {
            self.quit = true;
            return Ok(());
        }
        self.next_id = cmd.next_id;
        for (id, spec) in cmd.opened {
            if cmd.closed.contains(&id) {
                continue;
            }
            let title = self.app.window_title(id).unwrap_or(spec.title);
            let mut w = Window::create(id, &wide(self.options.class), spec, title, &self.renderer)?;
            if spec.taskbar {
                w.cascade = id
            }
            self.window.push(w);
        }
        if !cmd.closed.is_empty() {
            if cmd.closed.contains(&0) {
                if let Some(w) = self.window.iter().find(|w| w.id == 0) {
                    if let Some(label) = self.options.tray.take() {
                        tray(w.hwnd, self.icon, label, false)
                    }
                    if self.options.hotkey.take().is_some() {
                        UnregisterHotKey(w.hwnd, 1);
                    }
                }
            }
            self.window.retain(|w| !cmd.closed.contains(&w.id));
            if self.window.is_empty() {
                self.quit = true;
                return Ok(());
            }
        }
        for w in &mut self.window {
            let id = w.id;
            if w.spec.mode == WindowMode::Native && w.spec.min_size.is_some() {
                for (_, state) in cmd.zoom.iter().filter(|(target, _)| *target == id) {
                    let zoom = state.unwrap_or_else(|| IsZoomed(w.hwnd) == 0);
                    ShowWindow(w.hwnd, if zoom { SW_MAXIMIZE } else { SW_RESTORE });
                }
            }
            if cmd.minimize == Some(id) {
                ShowWindow(w.hwnd, SW_MINIMIZE);
            }
            if cmd.refresh == Some(id) {
                w.anchor = None;
                w.position = None;
            }
            if let Some((_, delta)) = cmd.move_window.filter(|(target, _)| *target == id) {
                w.move_by(delta)
            }
            w.dirty |= !cmd.selective
                || cmd.redraw.contains(&id)
                || w.observer.dirty() != crate::Phase::Clean
                || cmd.activate == Some(id)
                || cmd.refresh == Some(id)
                || cmd.focus.as_ref().is_some_and(|(i, _)| *i == id);
        }
        if cmd.activate.is_some() || cmd.focus.is_some() {
            self.flush()?;
            if let Some(w) = cmd
                .activate
                .filter(|_| self.options.foreground)
                .and_then(|id| self.window.iter().find(|w| w.id == id))
            {
                if w.scene.is_some()
                    && GetWindowLongW(w.hwnd, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE == 0
                {
                    if IsIconic(w.hwnd) != 0 {
                        ShowWindow(w.hwnd, SW_RESTORE);
                    }
                    SetForegroundWindow(w.hwnd);
                    if w.input.editing.is_none() {
                        SetFocus(w.hwnd);
                    }
                }
            }
            if let Some((id, a)) = cmd.focus {
                if let Some(w) = self.window.iter_mut().find(|w| w.id == id) {
                    w.focus(a, false)
                }
            }
        }
        Ok(())
    }
    unsafe fn flush(&mut self) -> Result<()> {
        let mut hidden = false;
        for w in &mut self.window {
            if w.dirty {
                let was_visible = w.scene.is_some();
                w.render(w.id, self.app, &mut self.renderer)?;
                hidden |= was_visible && w.scene.is_none();
            }
        }
        // A closing popover must not evict another window's active resources.
        if hidden && self.window.iter().all(|w| w.scene.is_none()) {
            self.renderer.paint.purge();
        }
        Ok(())
    }
    unsafe fn dispatch(&mut self) -> Result<()> {
        while let Some(raw) = take_event() {
            if self.quit {
                break;
            }
            if raw.1 == self.revive && self.revive != 0 {
                if let Some(label) = self.options.tray {
                    tray(self.window[0].hwnd, self.icon, label, true);
                }
                continue;
            }
            let Some(w) = self.window.iter_mut().find(|v| v.hwnd == raw.0) else {
                continue;
            };
            if let Some(ev) = w.input(w.id, raw, &mut self.renderer) {
                self.notify(ev)?;
            }
        }
        Ok(())
    }
    unsafe fn pump(&mut self, rx: mpsc::Receiver<T::Message>) -> Result<()> {
        let timer = WakeTimer::new();
        let blink = Duration::from_millis(GetCaretBlinkTime().clamp(200, 1200) as u64);
        let mut msg: MSG = zeroed();
        self.flush()?;
        loop {
            self.dispatch()?;
            if self.quit {
                break;
            }
            for _ in 0..64 {
                if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) == 0 {
                    break;
                }
                if msg.message == WM_QUIT {
                    self.quit = true;
                    break;
                }
                if msg.message == WAKE {
                    continue;
                }
                if !self.window.iter_mut().any(|w| w.process_editor(&msg)) {
                    TranslateMessage(&msg);
                    // 原生尺寸调整期间 DefWindowProc 会接管消息泵，不能等松开鼠标才重排。
                    let sizing = msg.message == WM_NCLBUTTONDOWN
                        || (msg.message == WM_SYSCOMMAND && msg.wParam as u32 & 0xfff0 == SC_SIZE);
                    let resizing = sizing
                        .then(|| {
                            self.window
                                .iter_mut()
                                .find(|w| w.hwnd == msg.hwnd && w.spec.mode == WindowMode::Native)
                        })
                        .flatten();
                    if let Some(w) = resizing {
                        let mut result = Ok(());
                        native::dispatch_resize(&msg, || {
                            if result.is_ok() && w.scene.is_some() {
                                result = w.render(w.id, self.app, &mut self.renderer);
                            }
                        });
                        result?;
                    } else {
                        DispatchMessageW(&msg);
                    }
                }
                self.dispatch()?;
                if self.quit {
                    break;
                }
            }
            if self.quit {
                break;
            }
            for message in rx.try_iter().take(128) {
                self.notify(Event::Message(message))?;
                if self.quit {
                    break;
                }
            }
            let mut index = 0;
            let before = self.next_id;
            while index < self.window.len() && !self.quit {
                let w = &mut self.window[index];
                let id = w.id;
                if id >= before {
                    break;
                }
                while let Some(req) = w.access.as_mut().and_then(Access::poll) {
                    match req {
                        Request::Activate => w.dirty = true,
                        Request::Focus(a) | Request::Click(a) | Request::Adjust(a, _)
                            if w.scene.as_ref().is_none_or(|s| s.control(&a).is_none()) => {}
                        Request::Adjust(a, v) => {
                            // A retained accessibility node may have a new handler.
                            let Some(a) = w
                                .scene
                                .as_ref()
                                .and_then(|s| s.control(&a))
                                .map(|h| h.id.clone())
                            else {
                                continue;
                            };
                            w.focus(Some(a.clone()), true);
                            self.notify(Event::Adjust(id, a, v))?;
                            PostThreadMessageW(GetCurrentThreadId(), WAKE, 0, 0);
                            break;
                        }
                        Request::Focus(a) => {
                            w.focus(Some(a), true);
                        }
                        Request::Click(a) => {
                            // A retained accessibility node may have a new handler.
                            let Some(a) = w
                                .scene
                                .as_ref()
                                .and_then(|s| s.control(&a))
                                .map(|h| h.id.clone())
                            else {
                                continue;
                            };
                            w.focus(Some(a.clone()), true);
                            // Rebuild the tree before accepting another action.
                            self.notify(Event::Click(id, a))?;
                            PostThreadMessageW(GetCurrentThreadId(), WAKE, 0, 0);
                            break;
                        }
                    }
                }
                // AccessKit actions may have closed any window, including this one.
                if self.window.get(index).is_some_and(|w| w.id == id) {
                    index += 1
                } else {
                    index = self.window.partition_point(|w| w.id <= id)
                }
            }
            if self.quit {
                break;
            }
            let now = Instant::now();
            if self.app.next_wakeup().is_some_and(|t| t <= now) {
                self.notify(Event::Tick(now))?;
            }
            if self.quit {
                break;
            }
            let mut until = self.app.next_wakeup();
            for w in &mut self.window {
                if w.motion_due.is_some_and(|t| t <= now) {
                    w.dirty = true;
                }
                if IsIconic(w.hwnd) != 0 {
                    continue;
                }
                if let Some((_, sel)) = &mut w.input.editing {
                    if w.editor.blink + blink <= now {
                        sel.caret_visible = !sel.caret_visible;
                        w.editor.blink = now;
                        w.dirty = true;
                    }
                    let t = w.editor.blink + blink;
                    until = Some(until.map_or(t, |u| u.min(t)));
                }
            }
            self.flush()?;
            self.dispatch()?;
            until = self
                .window
                .iter()
                .filter_map(|w| w.motion_due)
                .chain(self.app.next_wakeup())
                .chain(until)
                .min();
            if self.quit {
                break;
            }
            if self.window.iter().any(|w| w.dirty) {
                continue;
            }
            if let Ok(m) = rx.try_recv() {
                self.notify(Event::Message(m))?;
                continue;
            }
            timer.wait(until)?;
        }
        Ok(())
    }
}

/// Runs the OS event loop on the calling thread. A proxy or timer wakes an
/// idle window. Only changes to visible drawing commands reach Direct2D.
pub fn run<T: Application>(app: &mut T, options: Options) -> Result<()> {
    assert!(!options.windows.is_empty());
    unsafe {
        clear();
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut renderer = Renderer::new(options.hardware)?;
        for source in app.preload_shaders() {
            let _ = renderer.paint.shaders.preload(&crate::Shader::new(source));
        }
        for material in app.preload_materials() {
            let _ = renderer.paint.shaders.preload(material);
        }
        let class = wide(options.class);
        let instance = GetModuleHandleW(null());
        let mut icon = LoadIconW(instance, 1usize as *const u16);
        if icon.is_null() {
            icon = LoadIconW(null_mut(), IDI_APPLICATION);
        }
        let wc = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance,
            hIcon: icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(Error::from_thread());
        }
        let windows = options
            .windows
            .iter()
            .enumerate()
            .map(|(id, &s)| {
                Window::create(
                    id,
                    &class,
                    s,
                    app.window_title(id).unwrap_or(s.title),
                    &renderer,
                )
            })
            .collect::<Result<Vec<_>>>()?;
        let root = windows[0].hwnd;
        let mut system = System {
            app,
            next_id: windows.len(),
            window: windows,
            renderer,
            options,
            icon,
            revive: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            quit: false,
        };
        if let Some(label) = system.options.tray {
            tray(root, icon, label, true)
        }
        if let Some((modifier, key)) = system.options.hotkey {
            RegisterHotKey(root, 1, modifier | MOD_NOREPEAT, key);
        }
        let (tx, rx) = mpsc::channel();
        system.app.started(
            Proxy {
                tx,
                thread: GetCurrentThreadId(),
            },
            system.renderer.accelerated(),
        );
        let res = system.pump(rx);
        system.app.closing();
        if let Some(label) = system.options.tray {
            tray(root, icon, label, false)
        }
        if system.options.hotkey.is_some() {
            UnregisterHotKey(root, 1);
        }
        drop(system);
        UnregisterClassW(class.as_ptr(), instance);
        clear();
        res
    }
}
