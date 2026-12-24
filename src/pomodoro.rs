use super::*;
use crate::lang::pick;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};

const TIMER: usize = 88;
const WIDE: i32 = 284;
const HIGH: i32 = 210;
const BUTTONS: [(i32, i32, i32, i32); 4] = [
    (29, 27, 113, 30),
    (142, 27, 113, 30),
    (29, 142, 142, 36),
    (179, 142, 76, 36),
];

#[derive(Clone, Copy, PartialEq)]
enum Command {
    Focus,
    Break,
    Toggle,
    Reset,
}
#[derive(Clone, Copy)]
struct Session {
    rest: bool,
    remaining: Duration,
    deadline: Option<Instant>,
}
impl Default for Session {
    fn default() -> Self {
        Self::new(false)
    }
}
impl Session {
    fn new(rest: bool) -> Self {
        Self {
            rest,
            remaining: Self::total(rest),
            deadline: None,
        }
    }
    fn total(rest: bool) -> Duration {
        Duration::from_secs(if rest { 300 } else { 1500 })
    }
    fn left(&self, now: Instant) -> Duration {
        self.deadline
            .map_or(self.remaining, |end| end.saturating_duration_since(now))
    }
    fn seconds(&self, now: Instant) -> u64 {
        self.left(now).as_nanos().div_ceil(1_000_000_000).max(1) as u64
    }
    fn time(&self, now: Instant) -> String {
        let n = self.seconds(now);
        format!("{:02}:{:02}", n / 60, n % 60)
    }
    fn progress(&self, now: Instant) -> f32 {
        self.left(now).as_secs_f32() / Self::total(self.rest).as_secs_f32()
    }
    fn finish(&mut self, now: Instant) -> bool {
        if self.deadline.is_some_and(|d| now >= d) {
            *self = Self::new(!self.rest);
            true
        } else {
            false
        }
    }
    fn apply(&mut self, cmd: Command, now: Instant) {
        match cmd {
            Command::Toggle => {
                if let Some(end) = self.deadline.take() {
                    self.remaining = end.saturating_duration_since(now);
                } else {
                    self.deadline = Some(now + self.remaining);
                }
            }
            Command::Reset => *self = Self::new(self.rest),
            Command::Focus | Command::Break => {
                let rest = cmd == Command::Break;
                if rest != self.rest {
                    *self = Self::new(rest);
                }
            }
        }
    }
}

unsafe extern "system" fn handler(h: HWND, m: u32, a: usize, b: isize) -> isize {
    match m {
        WM_KILLFOCUS | WM_CANCELMODE | WM_CLOSE => {
            ShowWindow(h, SW_HIDE);
            0
        }
        WM_ERASEBKGND => 1,
        _ => DefWindowProcW(h, m, a, b),
    }
}
struct Popup {
    h: HWND,
    s: f32,
    pos: POINT,
    hot: Option<usize>,
    down: Option<usize>,
}
impl Drop for Popup {
    fn drop(&mut self) {
        unsafe {
            if !self.h.is_null() {
                if GetCapture() == self.h {
                    ReleaseCapture();
                }
                DestroyWindow(self.h);
            }
        }
    }
}
impl Popup {
    fn size(&self) -> SIZE {
        SIZE {
            cx: (WIDE as f32 * self.s).ceil() as i32,
            cy: (HIGH as f32 * self.s).ceil() as i32,
        }
    }
    unsafe fn draw(&self, style: Style, session: Session, now: Instant) -> bool {
        let size = self.size();
        let mut c = Canvas {
            p: Pixmap::new(size.cx as _, size.cy as _).unwrap(),
            style,
            s: self.s,
            hot: None,
            down: None,
            labels: vec![],
            zones: vec![],
        };
        for i in (1..=8).rev() {
            c.raw_rect(
                10 - i,
                12 - i,
                WIDE - 20 + 2 * i,
                HIGH - 24 + 2 * i,
                20 + i,
                [0, 0, 0, 6],
            );
        }
        c.rect(10, 9, WIDE - 20, HIGH - 22, 19, EDGE);
        c.rect(11, 10, WIDE - 22, HIGH - 24, 18, [246, 246, 248, 255]);
        c.rect(29, 27, 226, 30, 10, [128, 128, 145, 29]);
        c.centered(26, 90, 232, 30, INK, true, &session.time(now));
        c.rect(39, 118, 206, 4, 2, EDGE);
        let fill = (session.progress(now) * 206.).round() as i32;
        if fill > 0 {
            c.rect(39, 118, fill, 4, 2.min(fill / 2), [0, 122, 255, 255]);
        }
        let action = if session.deadline.is_some() {
            pick("暂停", "Pause")
        } else if session.remaining != Session::total(session.rest) {
            pick("继续", "Resume")
        } else {
            pick("开始", "Start")
        };
        for (i, (x, y, w, h)) in BUTTONS.into_iter().enumerate() {
            let hover = self.hot == Some(i);
            let pressed = hover && self.down == Some(i);
            let selected = i == session.rest as usize;
            let col = if i == 2 {
                c.rect(
                    x,
                    y,
                    w,
                    h,
                    11,
                    if pressed {
                        [0, 80, 200, 255]
                    } else if hover {
                        [0, 103, 232, 255]
                    } else {
                        [0, 122, 255, 255]
                    },
                );
                style.theme.selected_text()
            } else {
                if selected {
                    let surface = if style.theme == Theme::Black {
                        [65, 65, 71, 255]
                    } else {
                        [252, 252, 253, 255]
                    };
                    c.raw_rect(x + 3, y + 3, w - 6, h - 6, 8, surface);
                }
                if i == 3 || hover {
                    c.raw_rect(
                        x,
                        y,
                        w,
                        h,
                        10,
                        [
                            128,
                            128,
                            145,
                            if pressed {
                                75
                            } else if hover {
                                49
                            } else {
                                30
                            },
                        ],
                    );
                }
                if i < 2 && !selected {
                    SUB
                } else {
                    INK
                }
            };
            c.centered(
                x,
                y + h / 2,
                w,
                if i < 2 { 13 } else { 14 },
                col,
                selected || i == 2,
                ["专注", "休息", action, pick("重置", "Reset")][i],
            );
        }
        let b = c.finish();
        if self.h.is_null() {
            copy_nonoverlapping(b.data, c.p.data_mut().as_mut_ptr(), c.p.data().len());
            for px in c.p.data_mut().chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            return c.p.save_png("pomodoro.png").is_ok();
        }
        UpdateLayeredWindow(
            self.h,
            null_mut(),
            &self.pos,
            &size,
            b.dc,
            &POINT { x: 0, y: 0 },
            0,
            &BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: 1,
            },
            ULW_ALPHA,
        ) != 0
    }
    unsafe fn input(&mut self, msg: &MSG) -> (Option<Command>, bool) {
        if msg.message == WM_KEYDOWN {
            if msg.wParam == 27 {
                ShowWindow(self.h, SW_HIDE);
            }
            if msg.wParam == 32 && msg.lParam & (1 << 30) == 0 {
                return (Some(Command::Toggle), true);
            }
        }
        if msg.message == 0x02a3 {
            return (None, self.hot.take().is_some());
        }
        if !matches!(msg.message, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP) {
            return (None, false);
        }
        let x = (msg.lParam as i16 as f32 / self.s).floor() as i32;
        let y = ((msg.lParam >> 16) as i16 as f32 / self.s).floor() as i32;
        let hit = BUTTONS
            .iter()
            .position(|&(l, t, w, h)| x >= l && x < l + w && y >= t && y < t + h);
        SetCursor(LoadCursorW(
            null_mut(),
            if hit.is_some() { IDC_HAND } else { IDC_ARROW },
        ));
        let changed = self.hot != hit;
        self.hot = hit;
        if msg.message == WM_LBUTTONDOWN {
            self.down = hit;
            if hit.is_some() {
                SetCapture(self.h);
            }
        } else if msg.message == WM_LBUTTONUP {
            let prev = self.down.take();
            if GetCapture() == self.h {
                ReleaseCapture();
            }
            if hit == prev {
                return (
                    hit.map(|i| {
                        [
                            Command::Focus,
                            Command::Break,
                            Command::Toggle,
                            Command::Reset,
                        ][i]
                    }),
                    true,
                );
            }
        } else {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.h,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut t);
        }
        (None, changed || msg.message != WM_MOUSEMOVE)
    }
}
#[derive(Default)]
pub struct Pomodoro {
    session: Session,
    popup: Option<Popup>,
    active: bool,
}
impl Pomodoro {
    pub fn opened(&self) -> bool {
        self.popup.is_some()
    }
    pub unsafe fn preview(style: Style) {
        Popup {
            h: null_mut(),
            s: 1.5,
            pos: zeroed(),
            hot: None,
            down: None,
        }
        .draw(style, Session::default(), Instant::now());
    }
    pub unsafe fn toggle(&mut self, owner: HWND, anchor: POINT, work: RECT, style: Style) {
        if self.popup.take().is_some() {
            return;
        }
        let class = w("WaverDock.Pomodoro");
        let mut wc: WNDCLASSW = zeroed();
        wc.hInstance = GetModuleHandleW(null());
        wc.lpfnWndProc = Some(handler);
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TOPMOST,
            class.as_ptr(),
            w("WaverDock · Pomodoro").as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            owner,
            null_mut(),
            wc.hInstance,
            null(),
        );
        if h.is_null() {
            return;
        }
        let s = (GetDpiForWindow(owner) as f32 / 96.)
            .min((work.right - work.left) as f32 / (WIDE + 1) as f32)
            .min((work.bottom - work.top) as f32 / (HIGH + 1) as f32);
        let mut popup = Popup {
            h,
            s,
            pos: zeroed(),
            hot: None,
            down: None,
        };
        let size = popup.size();
        let gap = (38. * s) as i32;
        let above = anchor.y - gap - size.cy;
        popup.pos = POINT {
            x: (anchor.x - size.cx / 2).clamp(work.left, work.right - size.cx),
            y: (if above >= work.top {
                above
            } else {
                anchor.y + gap
            })
            .clamp(work.top, work.bottom - size.cy),
        };
        if popup.draw(style, self.session, Instant::now()) {
            ShowWindow(h, SW_SHOW);
            SetForegroundWindow(h);
            SetFocus(h);
            self.popup = Some(popup);
        }
    }
    pub unsafe fn update(
        &mut self,
        owner: HWND,
        msg: &MSG,
        extras: &mut [widgets::Widget],
        rebuild: bool,
        style: Style,
        tray: Option<&tray::Tray>,
    ) -> bool {
        if rebuild {
            self.active = extras.iter().any(|w| w.kind == widgets::Kind::Pomodoro);
            if !self.active {
                KillTimer(owner, TIMER);
                *self = Self::default();
            }
        }
        if !self.active {
            return false;
        }
        if self
            .popup
            .as_ref()
            .is_some_and(|p| IsWindowVisible(p.h) == 0)
        {
            self.popup = None;
        }
        let tick = msg.hwnd == owner && msg.message == WM_TIMER && msg.wParam == TIMER;
        let (cmd, paint) = self
            .popup
            .as_mut()
            .filter(|p| p.h == msg.hwnd)
            .map_or((None, false), |p| p.input(msg));
        if !tick && !paint && !rebuild {
            return false;
        }
        let now = Instant::now();
        let finished = self.session.finish(now);
        if finished {
            if let Some(tray) = tray {
                tray.notify(if self.session.rest {
                    pick(
                        "专注完成，休息 5 分钟吧。",
                        "Focus complete. Take a 5-minute break.",
                    )
                } else {
                    pick(
                        "休息结束，可以开始下一轮专注了。",
                        "Break complete. Ready to focus?",
                    )
                });
            }
        } else if let Some(cmd) = cmd {
            self.session.apply(cmd, now);
        }
        let refresh = finished || cmd.is_some() || tick || rebuild;
        if refresh {
            if self.session.deadline.is_some() {
                // Align refreshes to the deadline, not the number of WM_TIMER messages.
                let ms = self.session.left(now).as_millis() as u32;
                SetTimer(owner, TIMER, (ms.saturating_sub(1) % 1000) + 2, None);
            } else {
                KillTimer(owner, TIMER);
            }
            if let Some(item) = extras
                .iter_mut()
                .find(|w| w.kind == widgets::Kind::Pomodoro)
            {
                item.tomato(
                    &self.session.time(now),
                    self.session.progress(now),
                    self.session.deadline.is_some(),
                    self.session.rest,
                );
            }
        }
        if let Some(panel) = &self.popup {
            panel.draw(style, self.session, now);
        }
        refresh
    }
}
#[test]
fn pomodoro_transitions() {
    let mut s = Session::default();
    let now = Instant::now();
    let at = |n| now + Duration::from_secs(n);
    assert_eq!(s.time(now), "25:00");
    s.apply(Command::Toggle, now);
    s.apply(Command::Toggle, at(61));
    assert_eq!(s.time(at(200)), "23:59");
    s.apply(Command::Toggle, at(200));
    assert!(!s.finish(at(1638)));
    assert!(s.finish(at(1639)));
    assert!(s.rest && !s.finish(at(2000)));
    assert_eq!(s.time(at(2000)), "05:00");
    s.apply(Command::Toggle, at(2000));
    assert!(s.finish(at(2301)));
    assert!(!s.rest);
    s.apply(Command::Toggle, at(2302));
    s.apply(Command::Reset, at(2500));
    assert_eq!(s.time(at(2500)), "25:00");
    assert!(s.deadline.is_none());
}

#[test]
fn timer_widget_survives_theme_change_and_stops_on_removal() {
    unsafe {
        let owner = CreateWindowExW(
            0,
            w("STATIC").as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!owner.is_null());
        let mut widget = Pomodoro::default();
        let mut flags = [false; widgets::ALL.len()];
        flags[7] = true;
        let style = Style::default();
        let mut extras = widgets::list(flags, style.theme);
        let mut msg: MSG = zeroed();
        msg.hwnd = owner;
        assert!(widget.update(owner, &msg, &mut extras, true, style, None));
        widget.session.apply(Command::Toggle, Instant::now());
        let end = widget.session.deadline;
        let purple = Style {
            theme: Theme::Purple,
            ..style
        };
        let mut extras = widgets::list(flags, purple.theme);
        widget.update(owner, &msg, &mut extras, true, purple, None);
        assert_eq!(widget.session.deadline, end);
        widget.session.deadline = Some(Instant::now());
        msg.message = WM_TIMER;
        msg.wParam = TIMER;
        widget.update(owner, &msg, &mut extras, false, purple, None);
        assert_eq!(extras[0].label, "休息");
        assert!(widget.session.deadline.is_none());
        widget.session.apply(Command::Toggle, Instant::now());
        widget.update(owner, &msg, &mut [], true, purple, None);
        assert!(!widget.active && widget.session.deadline.is_none());
        DestroyWindow(owner);
    }
}
