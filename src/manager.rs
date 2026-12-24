#[path = "pomodoro.rs"]
mod pomodoro;
pub use pomodoro::Pomodoro;
#[path = "intro.rs"]
mod intro;
use super::*;
#[path = "volume_panel.rs"]
mod volume_panel;
pub use volume_panel::VolumePanel;
#[path = "add_menu.rs"]
mod add_menu;
pub use add_menu::AddMenu;
#[path = "dock_menu.rs"]
mod dock_menu;
pub use dock_menu::overflow_icon;
pub use dock_menu::{Choice, DockMenu, Mode, Shelf};
pub const HIDDEN: u32 = WM_APP + 97;
pub const DISMISS: u32 = WM_APP + 63;
pub const OPEN: u32 = WM_APP + 7;
#[path = "gallery.rs"]
mod gallery;
#[path = "interactions.rs"]
mod interactions;
#[path = "skin.rs"]
mod skin;
pub(crate) use interactions::NoteMotion;
pub use interactions::NAV_FRAME;
use interactions::*;
pub(crate) use note_ui::patch_tabs;
use skin::*;
#[path = "theme.rs"]
mod theme;
#[path = "wordmark.rs"]
mod wordmark;
pub use theme::{Style, Theme};
#[path = "frost.rs"]
pub(crate) mod frost;
const FRAME_INSET: i32 = 10;
pub(crate) const FRAME_RADIUS: i32 = 15;
const W: i32 = 768;
const H: i32 = 554;
type RGB = [u8; 4];
const INK: RGB = [29, 29, 31, 255];
const SUB: RGB = [94, 94, 101, 255];
const WHITE: RGB = [255, 255, 255, 255];
#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    Tab(usize),
    Filter(bool),
    Choose(Theme),

    Minimize,
    Language,
    Start(bool),
    Guide,
    Signature,
    Update,

    RecordKey,
    LiveLimit(usize),
    LiveFilter,
    OpenFolder(usize),
    HistoryFolder,
    HistoryStep(bool),
    HistoryPin(usize),
    HistoryDelete(usize),
    HistoryClear,
    HistoryConfirm(bool),
    Reset,
    Add,
    Menu(AddMenu),
    Pin(usize),
    Browse(bool),
    Preset(usize),
    DockEdge(dock::Edge),
    Slide(usize),
    Number(usize),
    Toggle(usize),
    Widget(usize),
    Remove(usize),
    SetIcon(usize, bool),
    Move(usize, i32),
    Scroll,
}
use Action::*;
struct Canvas {
    style: Style,
    hot: Option<Action>,
    down: Option<Action>,
    p: Pixmap,
    s: f32,
    labels: Vec<(i32, i32, i32, i32, RGB, bool, String, bool)>,
    zones: Vec<(i32, i32, i32, i32, Action)>,
}
impl Canvas {
    fn rect(&mut self, x: i32, y: i32, a: i32, b: i32, r: i32, color: RGB) {
        self.raw_rect(x, y, a, b, r, self.style.theme.palette(color));
    }
    fn raw_rect(&mut self, x: i32, y: i32, a: i32, b: i32, r: i32, color: RGB) {
        let s = self.s;
        panel(
            &mut self.p,
            x as f32 * s,
            y as f32 * s,
            a as f32 * s,
            b as f32 * s,
            r as f32 * s,
            color,
        )
    }
    fn text(&mut self, x: i32, y: i32, a: i32, size: i32, color: RGB, bold: bool, t: &str) {
        self.labels.push((
            x,
            y,
            a,
            size,
            self.style.theme.palette(color),
            bold,
            lang::tr(t).to_string(),
            false,
        ))
    }
    fn zone(&mut self, x: i32, y: i32, a: i32, b: i32, id: Action) {
        if self.hot == Some(id) {
            let pressed = self.down == Some(id);
            let tint = match id {
                Remove(_) => [242, 54, 48, if pressed { 63 } else { 31 }],
                Tab(_) => [23, 65, 134, if pressed { 53 } else { 24 }],
                _ => [0, 115, 245, if pressed { 59 } else { 29 }],
            };
            match id {
                Tab(_) => self.rect(x, y, a, b, 9, tint),
                Move(_, _) | Remove(_) | SetIcon(_, _) => {
                    self.rect(x + 2, y + 3, a - 4, b - 6, 7, tint)
                }
                Minimize => self.rect(x, y, a, b, 15, tint),
                Reset | RecordKey => self.rect(x, y + 2, a, b - 3, 7, tint),
                _ => (),
            }
        }
        self.zones.push((x, y, a, b, id));
    }
    unsafe fn finish(&mut self) -> Bitmap {
        let s = self.s;
        let b = Bitmap::new(self.p.width() as _, self.p.height() as _);
        for c in self.p.data_mut().chunks_exact_mut(4) {
            c.swap(0, 2)
        }
        copy_nonoverlapping(self.p.data().as_ptr(), b.data, self.p.data().len());
        // Grayscale supersampling avoids ClearType fringing on layered windows.
        const AA: usize = 3;
        let px = |n: i32| (n as f32 * s).round() as usize;
        let width = self.p.width() as usize;
        let max_w = self.labels.iter().map(|t| px(t.2)).max().unwrap_or(1);
        let stride = max_w * AA;
        let height = px(32);
        let mask = Bitmap::new(stride as i32, (height * AA) as i32);
        SetBkMode(mask.dc, 1);
        SetTextColor(mask.dc, 0xffffff);
        let dst = std::slice::from_raw_parts_mut(b.data, self.p.data().len());
        let mut family = "HarmonyOS Sans SC";
        for (x, y, a, size, col, bold, t, center) in self.labels.drain(..) {
            let (left, top, span) = (px(x), px(y - 16), px(a));
            let mut r = RECT {
                left: 0,
                top: 0,
                right: (span * AA) as i32,
                bottom: (height * AA) as i32,
            };
            let create = |face: &str| {
                CreateFontW(
                    -(size as f32 * s * AA as f32).round() as i32,
                    0,
                    0,
                    0,
                    if bold { 700 } else { 400 },
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    4,
                    0,
                    w(face).as_ptr(),
                )
            };
            let mut font = create(family);
            let old = SelectObject(mask.dc, font);
            if family == "HarmonyOS Sans SC" {
                let mut face = [0u16; 64];
                GetTextFaceW(mask.dc, 64, face.as_mut_ptr());
                if !String::from_utf16_lossy(&face).starts_with(family) {
                    family = "Microsoft YaHei UI";
                    SelectObject(mask.dc, old);
                    DeleteObject(font);
                    font = create(family);
                    SelectObject(mask.dc, font);
                }
            }
            PatBlt(mask.dc, 0, 0, r.right, r.bottom, BLACKNESS);
            DrawTextW(
                mask.dc,
                w(&t).as_ptr(),
                -1,
                &mut r,
                DT_SINGLELINE
                    | DT_VCENTER
                    | DT_END_ELLIPSIS
                    | DT_NOPREFIX
                    | if center { DT_CENTER } else { 0 },
            );
            GdiFlush();
            SelectObject(mask.dc, old);
            DeleteObject(font);
            let data = std::slice::from_raw_parts(mask.data, stride * height * AA * 4);
            for j in 0..height {
                for i in 0..span {
                    let mut sum = 0u32;
                    for dy in 0..AA {
                        let off = ((j * AA + dy) * stride + i * AA) * 4;
                        for dx in 0..AA {
                            sum += data[off + dx * 4] as u32;
                        }
                    }
                    if sum == 0 {
                        continue;
                    }
                    let alpha = (sum + 4) / 9;
                    let k = ((top + j) * width + left + i) * 4;
                    dst[k + 3] = (alpha + (dst[k + 3] as u32 * (255 - alpha) + 127) / 255) as u8;
                    for channel in 0..3 {
                        dst[k + channel] = ((dst[k + channel] as u32 * (255 - alpha)
                            + col[2 - channel] as u32 * alpha
                            + 127)
                            / 255) as u8;
                    }
                }
            }
        }
        b
    }
}
unsafe extern "system" fn handler(h: HWND, m: u32, a: usize, b: isize) -> isize {
    if m == WM_SHOWWINDOW && a == 0 {
        PostMessageW(h, HIDDEN, 0, 0);
    }
    if m == WM_SHOWWINDOW && a != 0 || m == WM_SIZE && a == SIZE_RESTORED as usize {
        // The Win10 compositor must have presented a visible HWND before
        // it can supply pixels to a host backdrop brush.
        SetTimer(h, 78, 64, None);
    }
    if m == WM_KILLFOCUS || m == WM_CLOSE {
        PostMessageW(h, DISMISS, 0, 0);
    }
    if m == WM_CLOSE || (m == WM_SYSCOMMAND && a & 0xfff0 == SC_MINIMIZE as usize) {
        ShowWindow(h, SW_HIDE);
        return 0;
    }
    DefWindowProcW(h, m, a, b)
}
pub struct Manager {
    pub updater: update::Updater,
    pub demo: intro::Demo,
    pub menu: Option<AddMenu>,
    pub gallery: gallery::Gallery,
    pub history: history::History,
    pub pending_history: Option<Action>,
    pub startup: bool,
    pub running_icons: Vec<AppIcon>,
    pub recording: bool,
    pub conflict: bool,
    pub invalid: bool,
    motion: wordmark::Motion,
    signature: wordmark::SignatureArt,
    layer: HWND,
    direct_only: bool,
    pub(crate) glass: Option<frost::Frost>,
    surface_size: (i32, i32),
    glass_bounds: Option<(i32, i32, u32)>,
    pub hot: Option<Action>,
    pub down: Option<Action>,
    pub h: HWND,
    pub tab: usize,
    base: f32,
    scroll: f32,
    pub grip: Option<i32>,
    pub slide: Option<usize>,
    edit: Option<NumberEdit>,
    glide: Option<Glide>,
    clock: Option<FrameClock>,
    s: f32,
    zones: Vec<(i32, i32, i32, i32, Action)>,
}
impl Manager {
    pub unsafe fn new(work: RECT, smoke: bool) -> Self {
        let class = w(if smoke {
            "Drift.Settings.Test"
        } else {
            "Drift.Settings"
        });
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(handler);
        wc.lpszClassName = class.as_ptr();
        wc.hInstance = GetModuleHandleW(null());
        wc.hIcon = LoadIconW(wc.hInstance, 1usize as _);
        wc.hCursor = null_mut(); // pointer() selects the cursor for each active control.
        RegisterClassW(&wc);
        let s = (GetDpiForSystem() as f32 / 96.)
            .min((work.bottom - work.top) as f32 / (H + 20) as f32)
            .min((work.right - work.left) as f32 / (W + 20) as f32);
        let h = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_ACCEPTFILES | WS_EX_APPWINDOW,
            class.as_ptr(),
            w("WaverDock  ·  管理中心").as_ptr(),
            WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
            (work.left + work.right - (W as f32 * s) as i32) / 2,
            (work.top + work.bottom - (H as f32 * s) as i32) / 2,
            1,
            1,
            null_mut(),
            null_mut(),
            wc.hInstance,
            null(),
        );

        Self {
            updater: Default::default(),
            glass: None,
            layer: h,
            direct_only: false,
            surface_size: (0, 0),
            h,
            tab: 0,
            signature: Default::default(),
            demo: Default::default(),
            menu: None,
            startup: false,
            running_icons: Vec::new(),
            recording: false,
            conflict: false,
            invalid: false,
            glass_bounds: None,
            gallery: Default::default(),
            history: Default::default(),
            pending_history: None,
            motion: wordmark::Motion::default(),
            hot: None,
            down: None,
            base: s,
            scroll: 0.,
            grip: None,
            slide: None,
            edit: None,
            glide: None,
            clock: None,
            s,
            zones: vec![],
        }
    }
    pub unsafe fn point(&self, l: isize) -> (i32, i32) {
        (
            ((l as i16) as f32 / self.s) as i32,
            (((l >> 16) as i16) as f32 / self.s) as i32,
        )
    }
    pub fn hit(&self, x: i32, y: i32) -> Option<Action> {
        self.zones
            .iter()
            .find(|(l, t, a, b, _)| x >= *l && x < l + a && y >= *t && y < t + b)
            .map(|z| z.4)
    }
    pub unsafe fn widget_origin(&self, i: usize) -> POINT {
        let (x, y) = self.gallery.origin[i];
        let mut pt = POINT {
            x: (x as f32 * self.s) as _,
            y: (y as f32 * self.s) as _,
        };
        ClientToScreen(self.h, &mut pt);
        pt
    }
    pub unsafe fn zoom(&mut self) {
        let mut work: RECT = zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as _, 0);
        let (a, b) = (work.right - work.left, work.bottom - work.top);
        self.s = if self.s == self.base {
            (a as f32 / W as f32).min(b as f32 / H as f32)
        } else {
            self.base
        };
        SetWindowPos(
            self.h,
            null_mut(),
            work.left + (a - (W as f32 * self.s) as i32) / 2,
            work.top + (b - (H as f32 * self.s) as i32) / 2,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    // Normal windows present directly, like the dock. Only the native
    // backdrop needs a composition target under a separate layered child.
    unsafe fn set_surface(&self, native: bool) {
        let flags = GetWindowLongW(self.h, GWL_EXSTYLE) as u32;
        let flags = (flags & !(WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP))
            | if native {
                WS_EX_NOREDIRECTIONBITMAP
            } else {
                WS_EX_LAYERED
            };
        SetWindowLongW(self.h, GWL_EXSTYLE, flags as i32);
        SetWindowPos(
            self.h,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
    unsafe fn enable_backdrop(&mut self) {
        if self.direct_only || self.layer != self.h {
            return;
        }
        self.set_surface(true);
        let child = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
            w("STATIC").as_ptr(),
            null(),
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            1,
            1,
            self.h,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if !child.is_null() {
            self.layer = child;
            self.glass = frost::Frost::new(self.h).ok();
        }
        if self.glass.is_none() {
            self.compatible();
        }
    }
    pub unsafe fn compatible(&mut self) {
        self.direct_only = true;
        self.glass = None;
        if self.layer != self.h {
            if IsChild(self.h, self.layer) != 0 {
                DestroyWindow(self.layer);
            }
            self.layer = self.h;
        }
        self.glass_bounds = None;
        SetWindowRgn(self.h, null_mut(), 1);
        self.set_surface(false);
        self.motion.present(self.h);
    }
    pub unsafe fn refresh_backdrop(&mut self) {
        KillTimer(self.h, 78);
        if IsWindowVisible(self.h) == 0 || IsIconic(self.h) != 0 {
            return;
        }
        let failed = self.glass_bounds.is_some()
            && self
                .glass
                .as_ref()
                .is_some_and(|g| g.update(self.h, self.s, true).is_err());
        // Re-submit the cached pixels after the host actually becomes visible.
        if failed || (!self.motion.present(self.layer) && self.layer != self.h) {
            self.compatible();
        }
    }
    pub unsafe fn ensure_visible(&mut self, force: bool) {
        let mut r: RECT = zeroed();
        if GetWindowRect(self.h, &mut r) == 0 {
            return;
        }
        let title = RECT {
            left: r.left + 16,
            top: r.top + 12,
            right: r.right - 16,
            bottom: r.top + 48,
        };
        if !force && !MonitorFromRect(&title, MONITOR_DEFAULTTONULL).is_null() {
            return;
        }
        let mut work: RECT = zeroed();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as _, 0) == 0 {
            return;
        }
        let (w, h) = (work.right - work.left, work.bottom - work.top);
        if w < 1 || h < 1 {
            return;
        }
        self.base = (GetDpiForSystem() as f32 / 96.)
            .min(w as f32 / (W + 20) as f32)
            .min(h as f32 / (H + 20) as f32);
        self.s = self.base;
        SetWindowPos(
            self.h,
            null_mut(),
            work.left + (w - (W as f32 * self.s) as i32) / 2,
            work.top + (h - (H as f32 * self.s) as i32) / 2,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    pub unsafe fn show(&mut self) {
        ShowWindow(self.h, SW_RESTORE);
        if IsWindowVisible(self.h) == 0 {
            ShowWindow(self.h, SW_SHOW);
        }
        self.ensure_visible(false);
        SetForegroundWindow(self.h);
        SetTimer(self.h, 78, 64, None);
    }
    pub unsafe fn draw(
        &mut self,
        opt: &Options,
        paths: &[String],
        icons: &[AppIcon],
        preview: bool,
    ) {
        let s = self.s;
        let size = SIZE {
            cx: (W as f32 * s).ceil() as i32,
            cy: (H as f32 * s).ceil() as i32,
        };
        let mut c = Canvas {
            style: opt.style,
            p: Pixmap::new(size.cx as _, size.cy as _).unwrap(),
            s,
            hot: self.hot,
            down: self.down,
            labels: vec![],
            zones: vec![],
        };
        if self.tab != 3 || !opt.shot.history {
            self.pending_history = None;
        }
        let indicator =
            self.indicator(opt.style.effects && !preview && self.pending_history.is_none());
        c.sidebar(self.tab, indicator);
        if self.tab != 4 && self.gallery.last.is_some() {
            self.gallery.stop();
            KillTimer(self.h, 79);
        }
        if !matches!(self.tab, 5 | 7) {
            self.demo = Default::default();
            KillTimer(self.h, 81);
        }
        if matches!(self.tab, 0 | 5) {
            c.small(656, 42, "恢复默认", Reset, false);
            if self.tab == 5 {
                self.demo.reset_cache();
                c.wallpaper(opt, icons, true);
                if self.demo.draw(&mut c, opt, paths, icons) && !preview {
                    SetTimer(self.h, 81, self.demo.delay(), None);
                }
            } else {
                c.wallpaper(opt, icons, false);
            }
            if self.tab == 0 {
                c.group(184, 92);
                c.text(241, 210, 150, 14, INK, false, "底座样式");
                c.rect(439, 196, 276, 29, 10, [135, 135, 147, 38]);
                for (i, name) in ["透明", "圆角", "胶囊", "轻透"].iter().enumerate() {
                    let x = 442 + 68 * i as i32;
                    let active = opt.preset() == i;
                    if active {
                        c.rect(x, 199, 66, 23, 8, [252, 252, 253, 255]);
                    } else if c.hot == Some(Preset(i)) {
                        c.rect(x, 199, 66, 23, 8, [130, 130, 145, 35]);
                    }
                    c.text(
                        x + 20,
                        210,
                        45,
                        13,
                        if active { INK } else { SUB },
                        active,
                        name,
                    );
                    c.zone(x, 196, 67, 29, Preset(i));
                }
                c.rule(230);
                c.text(241, 252, 150, 14, INK, false, "停靠方向");
                c.rect(439, 238, 276, 29, 10, [135, 135, 147, 38]);
                for (i, (edge, name)) in [
                    (dock::Edge::Left, "左侧"),
                    (dock::Edge::Bottom, "底部"),
                    (dock::Edge::Right, "右侧"),
                ]
                .into_iter()
                .enumerate()
                {
                    let x = 442 + 90 * i as i32;
                    let active = opt.layout.edge == edge;
                    if active {
                        c.rect(x, 241, 89, 23, 8, [252, 252, 253, 255]);
                    } else if c.hot == Some(DockEdge(edge)) {
                        c.rect(x, 241, 89, 23, 8, [130, 130, 145, 35]);
                    }
                    c.text(
                        x + 31,
                        252,
                        48,
                        13,
                        if active { INK } else { SUB },
                        active,
                        name,
                    );
                    c.zone(x, 238, 90, 29, DockEdge(edge));
                }
                c.group(287, 238);
                for (row, i) in [0, 5, 6, 7, 1, 2, 3].into_iter().enumerate() {
                    let y = 304 + 34 * row as i32;
                    if row > 0 {
                        c.rule(y - 17);
                    }
                    c.slider(y, i, opt, self.edit.as_ref());
                }
            } else {
                c.text(229, 195, 200, 13, SUB, true, "图标交互");
                let reflect = opt.look.reflection;
                c.group(213, if reflect { 156 } else { 132 });
                for (row, (lt, li, lv, rt, ri, rv)) in [
                    ("悬停放大", 2, !opt.still, "图标倾斜", 16, opt.look.tilt),
                    (
                        "磁吸跟随",
                        17,
                        opt.look.magnetic,
                        "启动弹跳",
                        27,
                        opt.look.bounce,
                    ),
                    (
                        "图标倒影",
                        26,
                        opt.look.reflection,
                        "显示应用名称",
                        3,
                        !opt.no_labels,
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let gap = if reflect { 39 } else { 44 };
                    let y = 213 + gap / 2 + row as i32 * gap;
                    if row > 0 {
                        c.rule(y - gap / 2);
                    }
                    for (l, r, t, i, v) in [(241, 425, lt, li, lv), (496, 682, rt, ri, rv)] {
                        if matches!(i, 2 | 16 | 17 | 27) && !opt.style.effects {
                            c.inactive_switch(l, r, y, t);
                        } else {
                            c.switch(l, r, y, i, t, v);
                        }
                    }
                }
                if reflect {
                    c.rule(330);
                    c.slider(349, 8, opt, self.edit.as_ref());
                }
                let gap = if reflect { 38 } else { 44 };
                let top = 521 - 3 * gap;
                c.text(229, top - 18, 200, 13, SUB, true, "位置与窗口");
                c.group(top, 3 * gap);
                c.toggle(top + gap / 2, 18, "位置吸附", opt.look.snap);
                c.rule(top + gap);
                c.toggle(top + gap + gap / 2, 1, "自动隐藏", opt.hide);
                c.rule(top + gap * 2);
                c.toggle(top + gap * 2 + gap / 2, 5, "始终置顶", opt.topmost);
            }
        } else if self.tab == 4 {
            let delay = self.gallery.draw(&mut c, opt, preview);
            if !preview && delay != 0 {
                SetTimer(self.h, 79, delay, None);
            }
        } else if self.tab == 3 {
            let shot = opt.shot;

            c.group(76, 174);
            c.toggle(105, 9, "开启截图", shot.enabled);
            c.rule(134);
            c.text(241, 163, 250, 14, INK, false, "全局快捷键");
            let key = if self.invalid {
                "请按组合键".into()
            } else if self.recording {
                "请按快捷键…".into()
            } else if self.conflict {
                "快捷键已占用".into()
            } else {
                shot.label()
            };
            let key = lang::tr(&key).to_owned();
            let width = key
                .chars()
                .map(|ch| if ch.is_ascii() { 7 } else { 14 })
                .sum::<i32>()
                + 28;
            let x = 716 - width;
            c.rect(
                x,
                149,
                width,
                28,
                7,
                if self.recording {
                    [0, 122, 255, 36]
                } else {
                    [128, 128, 136, 32]
                },
            );
            c.text(
                x + 14,
                163,
                width - 16,
                13,
                if self.invalid || (self.conflict && !self.recording) {
                    [209, 52, 47, 255]
                } else {
                    INK
                },
                false,
                &key,
            );
            c.zone(x, 149, width, 28, RecordKey);
            c.rule(192);
            c.toggle(221, 10, "截图历史", shot.history);
            if shot.history {
                self.history.poll();
                self.draw_history(&mut c);
            }
        } else if self.tab == 2 {
            c.small(656, 42, "恢复默认", Reset, false);
            c.language();
            c.settings(opt, self.startup, self.edit.as_ref());
        } else if self.tab == 6 || self.tab == 7 {
            c.info(self.tab == 7, opt, icons, &self.updater);
            if self.tab == 7 {
                self.demo.reset_cache();
                self.demo.guide_draw(&mut c, opt, icons);
            }
        } else {
            self.scroll = self.scroll.clamp(0., Self::limit(paths.len()));
            c.small(656, 42, "添加项目", Add, true);
            c.rect(583, 31, 66, 23, 11, [222, 222, 226, 255]);
            c.text(
                if paths.len() < 10 { 598 } else { 594 },
                42,
                56,
                13,
                SUB,
                false,
                &format!("{} / 16", paths.len()),
            );
            c.group(TOP - 1, VIEW + 2);
            c.group(462, 62);
            if opt.running.enabled {
                c.text(241, 493, 76, 14, INK, false, "运行中");
                for (j, image) in self.running_icons.iter().take(6).enumerate() {
                    image.paint(&mut c.p, (301. + j as f32 * 26.) * s, 482. * s, 22. * s, 0);
                }
            } else {
                c.text(241, 493, 99, 14, INK, false, "运行中的应用");
                c.text(348, 493, 84, 12, SUB, false, "已关闭");
            }
            c.rect(468, 478, 145, 30, 9, [130, 130, 140, 36]);
            for (j, limit) in [1, 3, 5].into_iter().enumerate() {
                let x = 471 + 46 * j as i32;
                let id = LiveLimit(limit);
                if opt.running.limit == limit {
                    c.rect(x, 481, 46, 24, 7, [252, 252, 253, 255]);
                } else if c.hot == Some(id) {
                    c.rect(x, 481, 46, 24, 7, [130, 130, 145, 43]);
                }
                c.text(
                    x + 11,
                    493,
                    35,
                    12,
                    INK,
                    false,
                    &format!("{}{}", limit, lang::pick(" 个", "")),
                );
                c.zone(x, 478, 46, 30, id);
            }
            if opt.running.enabled {
                c.small(640, 493, "筛选应用", LiveFilter, false);
            } else {
                c.small(640, 493, "前往设置", Tab(2), false);
            }
            if paths.is_empty() {
                c.text(
                    315,
                    273,
                    345,
                    14,
                    SUB,
                    false,
                    "拖入文件或文件夹，或点按「添加项目」",
                );
            }
            if paths.len() > VISIBLE {
                let (top, len) = self.thumb(paths.len());
                c.rect(
                    740,
                    top,
                    5,
                    len,
                    2,
                    if self.grip.is_some() || self.hot == Some(Scroll) {
                        SUB
                    } else {
                        [172, 173, 180, 255]
                    },
                );
                c.zone(733, TOP, 20, VIEW, Scroll);
            }
        }
        let b = c.finish();
        if self.tab == 4 {
            self.gallery.project(&b, size, s);
        }
        if self.tab == 1 && !paths.is_empty() {
            // Clip both artwork and hit targets to the scrolling viewport.
            let mut rows = Canvas {
                style: opt.style,
                p: Pixmap::new(size.cx as _, size.cy as _).unwrap(),
                s,
                hot: self.hot,
                down: self.down,
                labels: vec![],
                zones: vec![],
            };
            rows.p
                .fill(color(opt.style.theme.palette([252, 252, 253, 255])));
            {
                let c = &mut rows;
                for (i, path) in paths.iter().enumerate() {
                    let start = TOP + i as i32 * ROW - self.scroll.round() as i32;
                    if start + ROW <= TOP || start >= TOP + VIEW {
                        continue;
                    }
                    let y = start + ROW / 2;
                    if i > 0 && start > TOP {
                        c.rule(start);
                    }
                    icons[i].paint(&mut c.p, 240. * s, (y - 18) as f32 * s, 35. * s, 0);
                    let folder = apps::Folder::parse(path);
                    let title = apps::title(path);
                    let summary = folder
                        .as_ref()
                        .map(|f| format!("{} · {}", lang::tr("应用文件夹"), f.apps.len()));
                    let title_width = if folder.is_none() { 204 } else { 272 };
                    c.text(289, y - 10, title_width, 14, INK, true, &title);
                    c.text(
                        289,
                        y + 11,
                        title_width,
                        12,
                        SUB,
                        false,
                        if let Some(text) = &summary {
                            text
                        } else if shortcuts::system(path).is_some() {
                            "Windows 系统位置"
                        } else {
                            path
                        },
                    );

                    for (x, step) in [(603, -1), (638, 1)] {
                        let valid = if step == 1 {
                            i + 1 < paths.len()
                        } else {
                            i > 0
                        };
                        c.stroke(
                            &[
                                (x - 5, y - 2 * step),
                                (x, y + 3 * step),
                                (x + 5, y - 2 * step),
                            ],
                            1.7,
                            opt.style.theme.palette(if valid { SUB } else { EDGE }),
                        );
                        if valid {
                            c.zone(x - 16, y - 18, 32, 36, Move(i, step));
                        }
                    }
                    if folder.is_some() {
                        c.text(678, y, 48, 13, INK, false, "管理");
                        c.zone(282, y - 22, 284, 44, OpenFolder(i));
                        c.zone(674, y - 17, 52, 34, OpenFolder(i));
                        continue;
                    }
                    let custom = icons[i].custom;
                    let cy = if custom { y - 11 } else { y };
                    c.centered(500, cy, 84, 13, INK, false, "更换图标");
                    c.zone(500, cy - 12, 84, 24, SetIcon(i, false));
                    c.zone(238, y - 20, 42, 40, SetIcon(i, false));
                    if custom {
                        c.centered(500, y + 11, 84, 12, SUB, false, "还原图标");
                        c.zone(500, y, 84, 23, SetIcon(i, true));
                    }
                    c.text(678, y, 48, 13, [208, 51, 48, 255], false, "移除");
                    c.zone(674, y - 17, 52, 34, Remove(i));
                }
            }
            for (x, y, w, h, id) in rows.zones.drain(..) {
                let t = y.max(TOP);
                let bottom = (y + h).min(TOP + VIEW);
                if bottom > t {
                    c.zone(x, t, w, bottom - t, id);
                }
            }
            let layer = rows.finish();
            let px = |v: i32| (v as f32 * s).round() as i32;
            let (x, y) = (px(238), px(TOP));
            BitBlt(
                b.dc,
                x,
                y,
                px(725) - x,
                px(TOP + VIEW) - y,
                layer.dc,
                x,
                y,
                SRCCOPY,
            );
            GdiFlush();
        }

        let b = if let Some(action) = self.pending_history {
            c.history_dialog(b, action == HistoryClear)
        } else if let Some(page) = self.menu.filter(|_| self.tab == 1) {
            c.menu_layer(b, page, paths)
        } else {
            b
        };
        if self.surface_size != (size.cx, size.cy) {
            SetWindowPos(
                self.h,
                null_mut(),
                0,
                0,
                size.cx,
                size.cy,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            self.surface_size = (size.cx, size.cy);
        }
        if opt.style.frost && !preview {
            self.enable_backdrop();
        }
        self.signature_frame(&b, size, s, opt.style, preview);
        let presented = self.motion.install(
            self.h,
            self.layer,
            b,
            size,
            s,
            Style {
                tilt: opt.style.effects && opt.style.tilt,
                ..opt.style
            },
        );
        if !presented {
            if self.layer != self.h {
                self.compatible();
            } else {
                // Reset a stale layered surface, e.g. after a display driver reset.
                let flags = GetWindowLongW(self.h, GWL_EXSTYLE);
                SetWindowLongW(self.h, GWL_EXSTYLE, flags & !(WS_EX_LAYERED as i32));
                self.set_surface(false);
                self.motion.present(self.h);
            }
        }
        let bounds = opt.style.frost.then_some((size.cx, size.cy, s.to_bits()));
        if bounds != self.glass_bounds {
            if bounds.is_some() {
                let length = size.cx as usize * size.cy as usize * 4;
                let frame = std::slice::from_raw_parts(self.motion.pixels(), length);
                theme::clip_frame(self.h, frame, size.cx as usize, opt.style.transparency);
            } else {
                SetWindowRgn(self.h, null_mut(), 1);
            }
            self.glass_bounds = bounds;
            if self
                .glass
                .as_ref()
                .is_some_and(|g| g.update(self.h, s, bounds.is_some()).is_err())
            {
                self.compatible();
            }
        }
        if self.glide.is_some() {
            self.request_frame();
        }
        if preview {
            copy_nonoverlapping(
                self.motion.pixels(),
                c.p.data_mut().as_mut_ptr(),
                c.p.data().len(),
            );
            for px in c.p.data_mut().chunks_exact_mut(4) {
                px.swap(0, 2)
            }
            let _ = c.p.save_png(match self.tab {
                4 => "widgets.png",
                5 => "behavior.png",
                6 => "about.png",
                7 => "guide.png",
                3 => "capture.png",
                2 => match opt.style.theme {
                    Theme::White => "settings.png",
                    Theme::Black => "black.png",
                    Theme::Purple => "purple.png",
                },
                1 => match self.menu {
                    None => "apps.png",
                    Some(AddMenu::Root) => "add.png",
                    Some(AddMenu::System) => "system.png",
                    Some(AddMenu::Path) => "path.png",
                },

                _ => "manager.png",
            });
        }
        self.zones = c.zones;
    }
}
pub const MIN: [i32; 9] = [60, 0, 0, 0, 0, 105, 6, 0, 0];
pub const MAX: [i32; 9] = [180, 100, 100, 100, 60, 175, 36, 31, 100];
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Layout {
    #[serde(default)]
    pub edge: dock::Edge,
    #[serde(default)]
    other_position: Option<[i32; 2]>,
    pub scale: i32,
    pub x: i32,
    pub y: i32,
    pub shadow: i32,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            edge: dock::Edge::Bottom,
            other_position: None,
            scale: 100,
            x: 50,
            y: 100,
            shadow: 20,
        }
    }
}
impl Layout {
    pub fn choose_edge(&mut self, edge: dock::Edge) {
        if self.edge.side() != edge.side() {
            let [x, y] = self
                .other_position
                .replace([self.x, self.y])
                .unwrap_or([50, 100]);
            self.x = x.clamp(0, 100);
            self.y = y.clamp(0, 100);
        }
        self.edge = edge;
    }
    pub fn values(self) -> [i32; 4] {
        [self.scale, self.x, self.y, self.shadow]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slider_limits_and_center() {
        let mut a = Options::default();
        for i in 0..4 {
            a.slide_dock(i, -500);
            assert_eq!(a.layout.values()[i], MIN[i]);
            a.slide_dock(i, 900);
            assert_eq!(a.layout.values()[i], MAX[i]);
        }
        a.slide_dock(1, TRACK + SPAN / 2);
        assert_eq!(a.layout.x, 50);
    }
    #[test]
    fn existing_config_gets_layout() {
        let opt: Options = serde_json::from_str(r#"{"light":true,"backdrop":false}"#).unwrap();
        assert!(!opt.backdrop && !opt.topmost);
        assert_eq!(opt.layout.values(), [100, 50, 100, 20]);
    }
    #[test]
    fn manager_recovers_after_hidden_frame_and_lost_child() {
        unsafe {
            let mut g = Manager::new(
                RECT {
                    left: 0,
                    top: 0,
                    right: 1280,
                    bottom: 800,
                },
                true,
            );
            let mut opt = Options::default();
            g.draw(&opt, &[], &[], false);
            assert_eq!(g.layer, g.h);
            assert!(g.motion.present(g.h));
            g.release_layers();
            assert!(!g.motion.present(g.h));
            g.draw(&opt, &[], &[], false);
            assert!(g.motion.present(g.h));
            opt.style.frost = true;
            g.draw(&opt, &[], &[], false);
            if g.layer != g.h {
                assert_ne!(DestroyWindow(g.layer), 0);
            }
            g.draw(&opt, &[], &[], false);
            assert_eq!(g.layer, g.h);
            assert!(g.direct_only && g.motion.present(g.h));
            assert_eq!(
                GetWindowLongW(g.h, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP,
                0
            );
            SetWindowPos(
                g.h,
                null_mut(),
                -31000,
                -31000,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            g.ensure_visible(false);
            assert!(!MonitorFromWindow(g.h, MONITOR_DEFAULTTONULL).is_null());
            DestroyWindow(g.h);
        }
    }
    #[test]
    #[ignore]
    fn navigation_cost() {
        unsafe {
            let mut g = Manager::new(
                RECT {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1080,
                },
                true,
            );
            let opt = Options::default();
            let icons = vec![AppIcon::new(Pixmap::new(48, 48).unwrap()); 7];
            let paths = vec!["test".to_owned(); 7];
            for tab in [5, 0, 1, 2] {
                g.tab = tab;
                g.draw(&opt, &paths, &icons, false);
                let start = Instant::now();
                for _ in 0..40 {
                    g.draw(&opt, &paths, &icons, false);
                }
                println!("tab {tab} full {:?}", start.elapsed() / 40);
                let size = (g.surface_size.0 * g.surface_size.1 * 4) as usize;
                let expected = std::slice::from_raw_parts(g.motion.pixels(), size).to_vec();
                let start = Instant::now();
                for _ in 0..40 {
                    g.draw_strip(opt.style, Indicator::target(tab), tab == 2);
                }
                println!("tab {tab} strip {:?}", start.elapsed() / 40);
                let actual = std::slice::from_raw_parts(g.motion.pixels(), size);
                assert_eq!(
                    expected.iter().zip(actual).filter(|(a, b)| a != b).count(),
                    0
                );
            }
            DestroyWindow(g.h);
        }
    }
    #[test]
    fn management_controls() {
        unsafe {
            let mut g = Manager::new(
                RECT {
                    left: 0,
                    top: 0,
                    right: 1366,
                    bottom: 768,
                },
                true,
            );
            assert!(!g.h.is_null());
            let icons = vec![AppIcon::new(Pixmap::new(48, 48).unwrap()); 7];
            let mut paths = vec!["test".to_string(); 7];
            g.draw(&Options::default(), &paths, &icons, false);
            let mut sample = Options::default();
            for english in [true, false] {
                lang::set(english);
                g.tab = 7;
                g.draw(&sample, &paths, &icons, false);
                assert!(g.hit(607, 42) == Some(Language));
                assert!(g.hit(675, 492) == Some(Start(true)));
                assert!(g.hit(577, 297) == Some(DockEdge(dock::Edge::Right)));
                g.tab = 6;
                g.draw(&sample, &paths, &icons, false);
                assert!(g.hit(478, 200) == Some(Signature));
                g.signature_pulse(sample.style);
                assert!(g.hit(400, 465) == Some(Update));
                assert!(g.hit(550, 465) == Some(Guide));
            }
            g.tab = 0;
            g.draw(&sample, &paths, &icons, false);
            g.begin_number(1, &sample);
            for key in [52, 105] {
                assert!(!g.number_key(key, &mut sample));
            }
            assert!(g.number_key(13, &mut sample));
            assert_eq!(sample.layout.x, 49);
            g.begin_number(1, &sample);
            g.number_key(38, &mut sample);
            g.number_key(27, &mut sample);
            assert!(!g.editing() && sample.layout.x == 49);
            g.begin_number(7, &sample);
            assert!(!g.commit_number(&mut sample));
            assert!(!sample.backdrop);
            g.navigate(5, false);
            assert!(g.glide.is_none());
            g.navigate(0, true);
            assert!(g.glide.is_some());
            g.indicator(false);
            assert!(g.glide.is_none());
            assert!(g.hit(90, 144) == Some(Tab(3)));
            assert!(g.hit(34, 35).is_none());
            g.down = Some(Tab(3));
            assert!(!g.release_button(g.hit(34, 35)));
            assert!(g.down.is_none());
            g.down = Some(Tab(3));
            assert!(g.release_button(g.hit(90, 144)));
            g.down = Some(Reset);
            assert!(!g.release_button(Some(Minimize)));
            assert!(g.hit(42, H - 82).is_none());
            assert!(g.hit(80, 187) == Some(Tab(2)));
            assert!(g.hit(80, 230) == Some(Tab(6)));
            for (x, id) in [(275, 0), (375, 5), (450, 4), (528, 1)] {
                assert!(g.hit(x, 42) == Some(Tab(id)));
            }
            for (row, i) in [0, 5, 6, 7, 1, 2, 3].into_iter().enumerate() {
                assert!(g.hit(680, 304 + 34 * row as i32) == Some(Number(i)));
                assert!(g.hit(440, 304 + 34 * row as i32) == Some(Slide(i)));
            }
            for (i, edge) in [dock::Edge::Left, dock::Edge::Bottom, dock::Edge::Right]
                .into_iter()
                .enumerate()
            {
                assert!(g.hit(480 + 90 * i as i32, 252) == Some(DockEdge(edge)));
            }
            for i in 0..4 {
                assert!(g.hit(470 + 68 * i, 210) == Some(Preset(i as usize)));
            }
            g.tab = 5;
            g.draw(&Options::default(), &paths, &icons, false);
            for (x, y, i) in [
                (446, 235, 2),
                (699, 235, 16),
                (446, 279, 17),
                (699, 279, 27),
                (446, 323, 26),
                (699, 323, 3),
                (699, 411, 18),
                (699, 455, 1),
                (699, 499, 5),
            ] {
                assert!(g.hit(x, y) == Some(Toggle(i)));
            }
            let mut reflect = Options::default();
            reflect.look.reflection = true;
            g.draw(&reflect, &paths, &icons, false);
            assert!(g.hit(450, 349) == Some(Slide(8)));
            assert!(g.hit(680, 349) == Some(Number(8)));
            g.begin_number(8, &reflect);
            for k in [55, 53, 13] {
                g.number_key(k, &mut reflect);
            }
            assert_eq!(reflect.look.reflection_level, 75);
            g.tab = 1;
            g.draw(&Options::default(), &paths, &icons, false);
            assert!(g.hit(690, 45) == Some(Add));
            assert!(g.hit(700, 493) == Some(Tab(2)));
            assert!(g.hit(534, 493) == Some(LiveLimit(3)));
            let mut enabled = Options::default();
            enabled.running.enabled = true;
            g.draw(&enabled, &paths, &icons, false);
            assert!(g.hit(534, 493) == Some(LiveLimit(3)));
            assert!(g.hit(690, 493) == Some(LiveFilter));
            assert!(g.hit(520, 42) == Some(Tab(1)));
            g.set_menu(Some(AddMenu::Root));
            g.draw(&Options::default(), &paths, &icons, false);
            assert!(g.hit(531, 88) == Some(Menu(AddMenu::System)));
            assert!(g.hit(531, 126) == Some(Menu(AddMenu::Path)));
            assert!(g.hit(696, 418).is_none());
            g.set_menu(Some(AddMenu::System));
            g.draw(&Options::default(), &paths, &icons, false);
            assert!(g.hit(531, 126) == Some(Pin(0)));
            g.set_menu(Some(AddMenu::Path));
            g.draw(&Options::default(), &paths, &icons, false);
            assert!(g.hit(531, 126) == Some(Browse(false)));
            assert!(g.hit(531, 164) == Some(Browse(true)));
            g.back();
            assert!(g.menu == Some(AddMenu::Root));
            g.back();
            assert!(g.menu.is_none());
            g.draw(&Options::default(), &paths, &icons, false);
            assert!(g.hit(638, TOP + ROW / 2) == Some(Move(0, 1)));
            assert!(g.hit(542, TOP + ROW / 2) == Some(SetIcon(0, false)));
            assert!(g.hit(252, TOP + ROW / 2) == Some(SetIcon(0, false)));
            assert!(g.hit(741, 200) == Some(Scroll));
            assert!(g.hit(696, 418) == Some(Remove(5)));
            g.wheel(-60, 7);
            assert_eq!(g.scroll, ROW as f32 / 2.);
            g.wheel(-120, 7);
            assert_eq!(g.scroll, ROW as f32);
            g.draw(&Options::default(), &paths, &icons, false);
            assert!(g.hit(696, TOP + ROW / 2) == Some(Remove(1)));
            assert!(g.hit(696, 418) == Some(Remove(6)));
            assert!(g.hit(696, TOP - 1).is_none());
            paths.pop();
            g.draw(&Options::default(), &paths, &icons, false);
            assert_eq!(g.scroll, 0.);
            assert!(g.hit(741, 200).is_none());
            g.tab = 2;
            let mut opt = Options::default();
            opt.slide_dock(4, TRACK + SPAN / 2);
            assert!(opt.style.frost && opt.style.transparency == 30);
            g.draw(&opt, &paths, &icons, false);
            assert!(g.hit(680, 382) == Some(Number(4)));
            assert!(g.hit(639, 382) == Some(Slide(4)));
            assert!(g.hit(692, 334) == Some(Toggle(6)));
            assert!(g.hit(692, 430) == Some(Toggle(7)));
            assert!(g.hit(445, 430) == Some(Toggle(15)));
            opt.style.effects = false;
            g.draw(&opt, &paths, &icons, false);
            assert!(g.hit(692, 430).is_none());
            assert!(opt.style.tilt);
            opt.style.effects = true;
            assert!(g.hit(610, 178) == Some(Choose(Theme::Purple)));
            assert!(g.hit(444, 493) == Some(Toggle(8)));
            assert!(g.hit(692, 493) == Some(Toggle(30)));
            assert!(g.hit(54, H - 42) == Some(Minimize));
            g.tab = 4;
            g.draw(&opt, &paths, &icons, false);
            for i in 0..widgets::ALL.len() as i32 {
                assert!(g.hit(280 + i % 3 * 154, 132 + i / 3 * 154) == Some(Widget(i as usize)));
            }
            assert!(g.hit(695, 42) == Some(Filter(true)));
            assert!(g.hit(401, 132).is_none());
            assert!(g
                .zones
                .iter()
                .filter(|z| matches!(z.4, Widget(_)))
                .all(|z| z.2 == z.3 && z.2 == 144));
            opt.style.effects = false;
            g.draw(&opt, &paths, &icons, false);
            assert!(!g.gallery.interactive);
            opt.style.effects = true;
            g.gallery.added = true;
            opt.widgets = [false, false, true, false, true, false, false, false];
            g.draw(&opt, &paths, &icons, false);
            assert!(g.hit(270, 123) == Some(Widget(2)));
            assert!(g.hit(470, 123) == Some(Widget(4)));
            g.tab = 3;
            g.draw(&opt, &paths, &icons, false);
            assert!(g.hit(690, 105) == Some(Toggle(9)));
            assert!(g.hit(690, 163) == Some(RecordKey));

            assert!(g.hit(693, 221) == Some(Toggle(10)));
            assert!(g.hit(689, 278).is_none());
            opt.shot.enabled = true;
            g.draw(&opt, &paths, &icons, false);
            assert!(g.hit(690, 163) == Some(RecordKey));
            assert!(g.hit(654, 42).is_none());
            assert!(g.hit(659, 282).is_none());
            opt.shot.history = true;
            g.draw(&opt, &paths, &icons, false);
            assert!(g.hit(689, 278) == Some(HistoryFolder));
            let image = Pixmap::new(320, 160).unwrap();
            for i in 0..7 {
                g.history.items.push(
                    history::preview(
                        PathBuf::from(format!("WaverDock_20261223_21300{i}_123_00.png")),
                        &image,
                    )
                    .unwrap(),
                );
            }
            g.draw(&opt, &paths, &icons, false);
            assert!(g.hit(520, 278) == Some(HistoryStep(true)));
            assert!(g.hit(600, 278) == Some(HistoryClear));
            assert!(g.hit(330, 344) == Some(HistoryDelete(0)));
            assert!(g.hit(300, 350) == Some(HistoryPin(0)));
            assert!(g.hit(640, 470) == Some(HistoryPin(5)));
            if let Some(dir) = std::env::var_os("WAVER_HISTORY_PREVIEW") {
                let dir = PathBuf::from(dir);
                for (i, name) in [
                    "manager", "widgets", "behavior", "purple", "snip131", "apps",
                ]
                .iter()
                .enumerate()
                {
                    let sample = Pixmap::load_png(dir.join(format!("{name}.png"))).unwrap();
                    g.history.items[i] = history::preview(
                        PathBuf::from(format!("WaverDock_20261223_21300{}_123_00.png", 6 - i)),
                        &sample,
                    )
                    .unwrap();
                }
                opt.style.theme = Theme::Black;
                g.hot = Some(HistoryPin(0));
                g.draw(&opt, &paths, &icons, false);
                let (w, h) = g.surface_size;
                let mut frame = Pixmap::new(w as _, h as _).unwrap();
                copy_nonoverlapping(
                    g.motion.pixels(),
                    frame.data_mut().as_mut_ptr(),
                    frame.data().len(),
                );
                for px in frame.data_mut().chunks_exact_mut(4) {
                    px.swap(0, 2);
                }
                frame.save_png(dir.join("history-preview.png")).unwrap();
                g.hot = None;
            }
            for request in [HistoryDelete(0), HistoryClear] {
                g.pending_history = Some(request);
                g.draw(&opt, &paths, &icons, false);
                assert!(g.hit(310, 310) == Some(HistoryConfirm(false)));
                assert!(g.hit(460, 310) == Some(HistoryConfirm(true)));
                assert!(g.hit(693, 221).is_none() && g.hit(70, 101).is_none());
                assert!(g.zones.len() == 2);
                if let Some(dir) = std::env::var_os("WAVER_HISTORY_PREVIEW") {
                    let (w, h) = g.surface_size;
                    let mut frame = Pixmap::new(w as _, h as _).unwrap();
                    copy_nonoverlapping(
                        g.motion.pixels(),
                        frame.data_mut().as_mut_ptr(),
                        frame.data().len(),
                    );
                    for px in frame.data_mut().chunks_exact_mut(4) {
                        px.swap(0, 2);
                    }
                    frame
                        .save_png(PathBuf::from(dir).join(if request == HistoryClear {
                            "clear-dialog.png"
                        } else {
                            "delete-dialog.png"
                        }))
                        .unwrap();
                }
            }
            g.pending_history = None;
            g.history.step(true);
            g.draw(&opt, &paths, &icons, false);
            assert!(g.hit(300, 350) == Some(HistoryPin(6)));
            assert!(g.hit(640, 470).is_none());

            g.tab = 2;
            verify_glass(&mut g, &mut opt, &paths, &icons);
            DestroyWindow(g.h);
        }
    }
}

const TOP: i32 = 77;
const ROW: i32 = 62;
const VISIBLE: usize = 6;
const VIEW: i32 = ROW * VISIBLE as i32;
impl Manager {
    fn limit(n: usize) -> f32 {
        n.saturating_sub(VISIBLE) as f32 * ROW as f32
    }
    fn thumb(&self, n: usize) -> (i32, i32) {
        let len = VIEW * VISIBLE as i32 / n.max(VISIBLE) as i32;
        let pos = (self.scroll * (VIEW - len) as f32 / Self::limit(n).max(1.)).round() as i32;
        (TOP + pos, len)
    }
    pub fn wheel(&mut self, delta: i16, n: usize) -> bool {
        let old = self.scroll;
        self.scroll = (old - delta as f32 * ROW as f32 / 120.).clamp(0., Self::limit(n));
        self.scroll.round() != old.round()
    }
    pub fn grab(&mut self, y: i32, n: usize) {
        let (top, len) = self.thumb(n);
        self.grip = Some(if (top..top + len).contains(&y) {
            y - top
        } else {
            len / 2
        });
        self.drag_scroll(y, n);
    }
    pub fn drag_scroll(&mut self, y: i32, n: usize) {
        let (_, len) = self.thumb(n);
        let track = (VIEW - len).max(1);
        let pos = (y - TOP - self.grip.unwrap_or(0)).clamp(0, track);
        self.scroll = pos as f32 * Self::limit(n) / track as f32;
    }
    pub fn reveal(&mut self, i: usize) {
        let y = (i as i32 * ROW) as f32;
        self.scroll = self.scroll.clamp((y + ROW as f32 - VIEW as f32).max(0.), y);
    }
}

impl Manager {
    pub unsafe fn pointer(&mut self, x: i32, y: i32) -> bool {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
        };
        let mut tracking = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: self.h,
            dwHoverTime: 0,
        };
        TrackMouseEvent(&mut tracking);
        let hit = if let Some(i) = self.slide {
            Some(Slide(i))
        } else if self.grip.is_some() {
            Some(Scroll)
        } else {
            self.hit(x, y)
        };
        let cursor = match hit {
            Some(Slide(_)) => IDC_SIZEWE,
            Some(Number(_)) => IDC_IBEAM,
            Some(Scroll) => IDC_SIZENS,
            Some(_) => IDC_HAND,
            None => IDC_ARROW,
        };
        SetCursor(LoadCursorW(null_mut(), cursor));
        // Signature hover is painted by its own animation, not a button tint.
        let next =
            hit.filter(|id| *id != Signature && (self.down.is_none() || self.down == Some(*id)));
        let changed = self.hot != next
            || (self.tab == 4
                && self.gallery.interactive
                && matches!(next, Some(Widget(_)))
                && self.gallery.mouse != (x, y));
        self.gallery.mouse = (x, y);
        self.hot = next;
        changed
    }
    pub fn release_button(&mut self, hit: Option<Action>) -> bool {
        self.down.take().is_some_and(|id| Some(id) == hit)
    }
}

#[cfg(test)]
unsafe fn verify_glass(g: &mut Manager, opt: &mut Options, paths: &[String], icons: &[AppIcon]) {
    let r = CreateRectRgn(0, 0, 0, 0);
    for scale in [1., 1.25, 1.5, 2., 1.] {
        g.s = scale;
        opt.style.frost = true;
        opt.style.transparency = 13;
        g.draw(opt, paths, icons, false);
        // A further layered-window update must not undo the OS clip.
        opt.style.transparency = 60;
        g.draw(opt, paths, icons, false);
        assert_ne!(GetWindowRgn(g.h, r), 0);
        let w = (W as f32 * scale).ceil() as i32;
        let h = (H as f32 * scale).ceil() as i32;
        let frame = std::slice::from_raw_parts(g.motion.pixels(), (w * h * 4) as usize);
        let inside = |x: i32, y: i32| PtInRegion(r, x, y) != 0;
        assert!(inside(w / 2, h / 2));
        for x in [0, w - 1, w / 2] {
            assert!(!inside(x, 0) && !inside(x, h - 1));
        }
        let edge = (10. * scale) as i32;
        assert!(!inside(w - edge - 1, edge));
        assert!(inside(w - edge - 1 - (18. * scale) as i32, edge + 2));
        let margin = (29. * scale) as i32;
        for y in 0..margin {
            for x in 0..margin {
                for (i, j) in [
                    (x, y),
                    (w - x - 1, y),
                    (x, h - y - 1),
                    (w - x - 1, h - y - 1),
                ] {
                    let a = frame[((j * w + i) * 4 + 3) as usize];
                    if x < edge || y < edge {
                        assert_eq!(a, 0, "shadow gutter at {i},{j}, {scale}x");
                    }
                    if a == 0 || a >= 95 {
                        assert_eq!(inside(i, j), a > 0, "corner {i},{j}, {scale}x");
                    }
                }
            }
        }
    }
    opt.style.frost = false;
    g.draw(opt, paths, icons, false);
    assert_eq!(GetWindowRgn(g.h, r), 0);
    DeleteObject(r);
}

impl Manager {
    fn draw_history(&self, c: &mut Canvas) {
        let h = &self.history;
        c.text(225, 278, 70, 14, INK, true, "最近截图");
        if !h.items.is_empty() {
            c.text(
                296,
                278,
                86,
                12,
                SUB,
                false,
                &format!("{} / {}", h.items.len(), history::LIMIT),
            );
            let hovered = c.hot == Some(HistoryClear);
            if hovered {
                c.rect(555, 266, 80, 25, 7, [245, 64, 68, 24]);
            }
            c.text(
                569,
                278,
                65,
                13,
                if hovered { [208, 51, 48, 255] } else { SUB },
                false,
                "全部清空",
            );
            c.zone(555, 264, 80, 28, HistoryClear);
        }
        c.small(643, 278, "打开文件夹", HistoryFolder, false);
        if h.items.is_empty() {
            let t = if h.error {
                "读取失败"
            } else if h.loading {
                "加载中…"
            } else {
                "暂无截图"
            };
            c.text(450, 398, 140, 14, SUB, false, t);
            return;
        }
        if h.items.len() > history::PAGE {
            c.text(
                426,
                278,
                54,
                13,
                SUB,
                false,
                &format!(
                    "{} / {}",
                    h.offset / history::PAGE + 1,
                    h.items.len().div_ceil(history::PAGE)
                ),
            );
            for (x, forward, enabled) in [
                (473, false, h.offset > 0),
                (509, true, h.offset + history::PAGE < h.items.len()),
            ] {
                let action = HistoryStep(forward);
                if enabled {
                    c.zone(x, 264, 32, 28, action);
                }
                if c.hot == Some(action) && enabled {
                    c.rect(x, 265, 32, 26, 6, EDGE);
                }
                let dx = if forward { 3 } else { -3 };
                c.stroke(
                    &[(x + 16 - dx, 273), (x + 16 + dx, 278), (x + 16 - dx, 283)],
                    1.7,
                    c.style.theme.palette(if enabled { INK } else { EDGE }),
                );
            }
        }
        for (slot, item) in h
            .items
            .iter()
            .skip(h.offset)
            .take(history::PAGE)
            .enumerate()
        {
            let x = 224 + 174 * (slot % 3) as i32;
            let y = 304 + 116 * (slot / 3) as i32;
            let index = h.offset + slot;
            let id = HistoryPin(index);
            let delete = HistoryDelete(index);
            let hot = c.hot == Some(id) || c.hot == Some(delete);
            c.raw_rect(x, y + 2, 160, 80, 10, [0, 0, 0, 18]);
            c.p.draw_pixmap(
                0,
                0,
                item.thumb.as_ref(),
                &PixmapPaint {
                    quality: FilterQuality::Bilinear,
                    ..Default::default()
                },
                Transform::from_scale(c.s / 3., c.s / 3.)
                    .post_translate(x as f32 * c.s, y as f32 * c.s),
                None,
            );
            if hot {
                c.raw_rect(x, y, 160, 80, 10, [12, 12, 16, 50]);
                c.raw_rect(x + 25, y + 25, 110, 30, 15, [22, 22, 26, 216]);
                c.raw_rect(x + 80, y + 33, 1, 14, 0, [255, 255, 255, 58]);
                if c.hot == Some(delete) {
                    c.raw_rect(x + 82, y + 27, 50, 26, 13, [245, 68, 68, 50]);
                }
                c.text(x + 41, y + 40, 35, 12, WHITE, false, "贴图");
                c.text(x + 94, y + 40, 35, 12, [255, 151, 148, 255], false, "删除");
            }
            c.text(x + 36, y + 95, 117, 12, SUB, false, &item.label);
            c.zone(x + 81, y + 25, 54, 30, delete);
            c.zone(x, y, 160, 106, id);
        }
    }
}

const HISTORY_DIALOG: (i32, i32, i32, i32) = (222, 201, 324, 152);
impl Manager {
    pub fn in_history_dialog(&self, x: i32, y: i32) -> bool {
        let (l, t, w, h) = HISTORY_DIALOG;
        (l..l + w).contains(&x) && (t..t + h).contains(&y)
    }
}
impl Canvas {
    unsafe fn history_dialog(&mut self, b: Bitmap, clear: bool) -> Bitmap {
        // The completed background already includes GDI text. Only the dialog is interactive.
        let len = self.p.data().len();
        copy_nonoverlapping(b.data, self.p.data_mut().as_mut_ptr(), len);
        for pixel in self.p.data_mut().chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        self.zones.clear();
        let (x, y, w, h) = HISTORY_DIALOG;
        let dark = self.style.theme == Theme::Black;
        self.raw_rect(
            11,
            11,
            W - 22,
            H - 22,
            14,
            [7, 7, 12, if dark { 103 } else { 65 }],
        );
        for d in 1..=12 {
            self.raw_rect(x - d, y + 5 - d, w + 2 * d, h + 2 * d, 18 + d, [0, 0, 0, 6]);
        }
        self.rect(x, y, w, h, 18, EDGE);
        self.rect(x + 1, y + 1, w - 2, h - 2, 17, [252, 252, 253, 255]);
        let (title, detail, ok) = if clear {
            ("清空截图历史？", "所有历史副本将被永久删除。", "全部清空")
        } else {
            ("删除这张截图？", "只删除历史副本，无法撤销。", "删除")
        };
        self.text(x + 24, y + 35, w - 48, 18, INK, true, title);
        self.text(x + 24, y + 65, w - 48, 13, SUB, false, detail);
        for (left, confirm, label) in [(x + 22, false, "取消"), (x + 167, true, ok)] {
            let action = HistoryConfirm(confirm);
            let hot = self.hot == Some(action);
            let pressed = hot && self.down == Some(action);
            let bg = if confirm {
                if pressed {
                    [178, 41, 45, 255]
                } else if hot {
                    [236, 68, 72, 255]
                } else {
                    [215, 53, 59, 255]
                }
            } else {
                [
                    133,
                    133,
                    145,
                    if pressed {
                        81
                    } else if hot {
                        62
                    } else {
                        39
                    },
                ]
            };
            self.raw_rect(left, y + 96, 135, 35, 10, bg);
            let pad = (135 - label.chars().count() as i32 * 14) / 2;
            self.text(
                left + pad,
                y + 113,
                135 - pad,
                14,
                if confirm { WHITE } else { INK },
                true,
                label,
            );
            self.zone(left, y + 96, 135, 35, action);
        }
        self.finish()
    }
}

#[path = "note_ui.rs"]
mod note_ui;
pub(crate) fn note_colors(theme: Theme) -> [u32; 2] {
    [[246, 246, 248, 255], INK].map(|c| {
        let [r, g, b, _] = theme.palette(c);
        u32::from_le_bytes([r, g, b, 0])
    })
}
pub(crate) unsafe fn note_frame(
    style: Style,
    size: SIZE,
    s: f32,
    view: &crate::memo::View,
) -> (Bitmap, Vec<crate::memo::Zone>) {
    note_ui::render(style, size, s, view)
}
