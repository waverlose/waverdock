use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
const WIDTH: i32 = 346;
const LEFT: i32 = 34;
const RIGHT: i32 = 312;
const TOP: i32 = 132;
const ROW: i32 = 40;
const LIMIT: usize = 6;
const BORDER: RGB = [58, 58, 58, 255];
const PRIMARY: RGB = [248, 248, 248, 255];
const SECONDARY: RGB = [183, 183, 183, 255];
#[derive(Clone, Copy, PartialEq, Debug)]
enum Target {
    Track,
    Mute,
    Device(usize),
    Settings,
}
fn percent(x: i32) -> i32 {
    ((x - LEFT).clamp(0, RIGHT - LEFT) * 100 + (RIGHT - LEFT) / 2) / (RIGHT - LEFT)
}
fn pos(value: u32) -> i32 {
    LEFT + ((RIGHT - LEFT) * value.min(100) as i32 + 50) / 100
}
unsafe extern "system" fn handler(h: HWND, m: u32, a: usize, b: isize) -> isize {
    match m {
        WM_KILLFOCUS | WM_CLOSE | WM_CANCELMODE => {
            ShowWindow(h, SW_HIDE);
            0
        }
        WM_ERASEBKGND => 1,
        _ => DefWindowProcW(h, m, a, b),
    }
}
pub struct VolumePanel {
    pub h: HWND,
    style: Style,
    s: f32,
    anchor: POINT,
    work: RECT,
    state: audio::State,
    devices: Vec<audio::Output>,
    first: usize,
    hot: Option<Target>,
    down: Option<Target>,
    error: bool,
    wheel: i32,
}
impl Drop for VolumePanel {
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
impl VolumePanel {
    fn model(style: Style, s: f32, anchor: POINT, work: RECT) -> Self {
        let state = audio::state();
        let devices = audio::outputs().unwrap_or_default();
        let first = devices
            .iter()
            .position(|d| d.id == state.device.id)
            .unwrap_or(0)
            .saturating_sub(LIMIT - 1);
        Self {
            h: null_mut(),
            style,
            s,
            anchor,
            work,
            state,
            devices,
            first,
            down: None,
            hot: None,
            error: false,
            wheel: 0,
        }
    }
    pub unsafe fn open(owner: HWND, anchor: POINT, work: RECT, style: Style) -> Option<Self> {
        let class = w("WaverDock.Audio");
        let mut wc: WNDCLASSW = zeroed();
        wc.hInstance = GetModuleHandleW(null());
        wc.lpfnWndProc = Some(handler);
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        let scale = (GetDpiForWindow(owner) as f32 / 96.)
            .min((work.bottom - work.top) as f32 / 450.)
            .min((work.right - work.left) as f32 / 360.);
        let mut panel = Self::model(style, scale, anchor, work);
        panel.h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TOPMOST,
            class.as_ptr(),
            w("WaverDock · 音量与设备").as_ptr(),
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
        if panel.h.is_null() || !panel.draw(false) {
            return None;
        }
        ShowWindow(panel.h, SW_SHOW);
        SetForegroundWindow(panel.h);
        SetFocus(panel.h);
        Some(panel)
    }
    fn height(&self) -> i32 {
        TOP + self.devices.len().clamp(1, LIMIT) as i32 * ROW + 24
    }
    fn origin(&self, size: SIZE) -> POINT {
        let gap = (36. * self.s) as i32;
        let above = self.anchor.y - gap - size.cy;
        let y = if above >= self.work.top {
            above
        } else {
            self.anchor.y + gap
        };
        POINT {
            x: (self.anchor.x - size.cx / 2).clamp(self.work.left, self.work.right - size.cx),
            y: y.clamp(self.work.top, self.work.bottom - size.cy),
        }
    }
    fn hit(&self, x: i32, y: i32) -> Option<Target> {
        if !(20..WIDTH - 20).contains(&x) {
            return None;
        }
        if (20..55).contains(&y) && x >= 258 && !self.state.device.id.is_empty() {
            return Some(Target::Mute);
        }
        if (56..92).contains(&y) && !self.state.device.id.is_empty() {
            return Some(Target::Track);
        }
        if (97..TOP).contains(&y) && x >= 245 {
            return Some(Target::Settings);
        }
        if y >= TOP {
            let row = ((y - TOP) / ROW) as usize;
            if row < LIMIT && self.first + row < self.devices.len() {
                return Some(Target::Device(self.first + row));
            }
        }
        None
    }
    unsafe fn draw(&self, preview: bool) -> bool {
        let height = self.height();
        let s = self.s;
        let size = SIZE {
            cx: (s * WIDTH as f32).ceil() as _,
            cy: (s * height as f32).ceil() as _,
        };
        let mut c = Canvas {
            style: self.style,
            s,
            p: Pixmap::new(size.cx as _, size.cy as _).unwrap(),
            zones: vec![],
            labels: vec![],
            hot: None,
            down: None,
        };
        for i in (1..=8).rev() {
            c.raw_rect(
                10 - i,
                12 - i,
                WIDTH - 20 + 2 * i,
                height - 22 + 2 * i,
                19 + i,
                [0, 0, 0, 6],
            );
        }
        c.rect(10, 9, WIDTH - 20, height - 21, 19, BORDER);
        c.rect(11, 10, WIDTH - 22, height - 23, 18, widgets::AUDIO_BASE);
        c.text(30, 38, 54, 16, PRIMARY, true, "音量");
        let available = !self.state.device.id.is_empty();
        let value = self.state.volume.min(100);
        c.text(
            78,
            38,
            80,
            14,
            SECONDARY,
            false,
            &if available {
                format!("{value}%")
            } else {
                "—".into()
            },
        );
        let mute = Target::Mute;
        let muted = self.state.muted;
        let tint = |id| {
            if self.down == Some(id) {
                52
            } else if self.hot == Some(id) {
                32
            } else {
                16
            }
        };
        c.rect(259, 25, 58, 26, 10, [255, 255, 255, tint(mute)]);
        c.text(
            275,
            38,
            40,
            13,
            if available { PRIMARY } else { SECONDARY },
            false,
            if muted { "恢复" } else { "静音" },
        );
        let knob = pos(value);
        c.rect(LEFT, 70, RIGHT - LEFT, 6, 3, widgets::AUDIO_TRACK);
        if available {
            if knob > LEFT {
                c.rect(
                    LEFT,
                    70,
                    knob - LEFT,
                    6,
                    3.min((knob - LEFT) / 2),
                    if muted { SECONDARY } else { WHITE },
                );
            }
            if self.hot == Some(Target::Track) || self.down == Some(Target::Track) {
                c.rect(knob - 15, 58, 30, 30, 15, [255, 255, 255, 32]);
            }
            c.raw_rect(knob - 10, 64, 20, 21, 10, [0, 0, 0, 36]);
            c.rect(knob - 10, 63, 20, 20, 10, BORDER);
            c.rect(knob - 9, 64, 18, 18, 9, WHITE);
        }
        c.rect(29, 94, 288, 1, 0, BORDER);
        c.text(
            30,
            114,
            212,
            13,
            if self.error { PRIMARY } else { SECONDARY },
            true,
            if self.error {
                "操作失败，请检查设备"
            } else {
                "输出设备"
            },
        );
        c.text(
            258,
            114,
            64,
            12,
            if self.hot == Some(Target::Settings) {
                PRIMARY
            } else {
                SECONDARY
            },
            false,
            "声音设置",
        );
        if self.devices.is_empty() {
            c.text(
                30,
                TOP + 20,
                260,
                13,
                SECONDARY,
                false,
                "未检测到可用的输出设备",
            );
        }
        for (row, d) in self.devices.iter().skip(self.first).take(LIMIT).enumerate() {
            let y = TOP + row as i32 * ROW;
            let id = Target::Device(self.first + row);
            let active = d.id == self.state.device.id;
            if active || self.hot == Some(id) {
                c.rect(
                    21,
                    y + 1,
                    WIDTH - 42,
                    ROW - 2,
                    10,
                    [255, 255, 255, if active { tint(id) + 10 } else { tint(id) }],
                );
            }
            c.text(33, y + 20, 249, 13, PRIMARY, active, &d.name);
            if active {
                c.stroke(&[(294, y + 20), (298, y + 24), (306, y + 15)], 2., WHITE);
            }
        }
        if self.devices.len() > LIMIT {
            let n = self.devices.len() as i32;
            let span = ROW * LIMIT as i32;
            c.rect(
                327,
                TOP + span * self.first as i32 / n,
                3,
                (span * LIMIT as i32 / n).max(5),
                1,
                SECONDARY,
            );
        }
        let b = c.finish();
        if preview {
            copy_nonoverlapping(b.data, c.p.data_mut().as_mut_ptr(), c.p.data().len());
            for px in c.p.data_mut().chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            return c.p.save_png("audio.png").is_ok();
        }
        UpdateLayeredWindow(
            self.h,
            null_mut(),
            &self.origin(size),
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
    pub unsafe fn preview(style: Style) {
        Self::model(style, 1.25, zeroed(), zeroed()).draw(true);
    }
    pub unsafe fn refresh(&mut self) {
        if self.down.is_some() {
            return;
        }
        let state = audio::state();
        let list = audio::outputs().unwrap_or_default();
        if self.state != state || self.devices != list {
            self.state = state;
            self.devices = list;
            self.hot = None;
            self.first = self.first.min(self.devices.len().saturating_sub(LIMIT));
            self.draw(false);
        }
    }
    fn change(&mut self, result: windows::core::Result<()>) {
        self.error = result.is_err();
        self.state = audio::state();
    }
    fn volume(&mut self, x: i32) {
        let v = percent(x);
        if v as u32 != self.state.volume || self.state.muted {
            self.change(audio::set(v));
        }
    }
    pub unsafe fn event(&mut self, msg: &MSG) {
        let x = (msg.lParam as i16 as f32 / self.s) as i32;
        let y = ((msg.lParam >> 16) as i16 as f32 / self.s) as i32;
        let hit = self.hit(x, y);
        match msg.message {
            WM_MOUSEMOVE => {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                    dwFlags: TME_LEAVE,
                    hwndTrack: self.h,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut track);
                SetCursor(LoadCursorW(
                    null_mut(),
                    if hit.is_some() { IDC_HAND } else { IDC_ARROW },
                ));
                if self.down == Some(Target::Track) && GetCapture() == self.h {
                    self.volume(x);
                } else if self.hot == hit {
                    return;
                }
                self.hot = hit;
            }
            0x02a3 => self.hot = None,
            WM_LBUTTONDOWN => {
                self.down = hit;
                if hit.is_some() {
                    SetCapture(self.h);
                }
                if hit == Some(Target::Track) {
                    self.volume(x);
                }
            }
            WM_LBUTTONUP => {
                let down = self.down.take();
                if GetCapture() == self.h {
                    ReleaseCapture();
                }
                if down == Some(Target::Track) {
                    self.volume(x);
                } else if down == hit {
                    match hit {
                        Some(Target::Mute) => self.change(audio::mute()),
                        Some(Target::Device(i)) => {
                            let id = &self.devices[i].id;
                            if self.state.device.id != *id {
                                self.change(audio::select(id));
                            }
                        }
                        Some(Target::Settings) => {
                            ShowWindow(self.h, SW_HIDE);
                            shortcuts::open(self.h, "ms-settings:sound");
                            return;
                        }
                        _ => {}
                    }
                }
            }
            WM_MOUSEWHEEL => {
                self.wheel += (msg.wParam >> 16) as i16 as i32;
                let steps = self.wheel / 120;
                self.wheel %= 120;
                if steps == 0 {
                    return;
                }
                let mut pt = POINT {
                    x: msg.lParam as i16 as i32,
                    y: (msg.lParam >> 16) as i16 as i32,
                };
                ScreenToClient(self.h, &mut pt);
                if pt.y >= (TOP as f32 * self.s) as i32 && self.devices.len() > LIMIT {
                    self.first = (self.first as i32 - steps)
                        .clamp(0, (self.devices.len() - LIMIT) as i32)
                        as usize;
                    self.hot = None;
                } else {
                    self.change(audio::adjust(steps * 2));
                }
            }
            WM_KEYDOWN if msg.wParam == 27 => {
                ShowWindow(self.h, SW_HIDE);
                return;
            }
            WM_KEYDOWN if matches!(msg.wParam, 37..=40) => {
                self.change(audio::adjust(if matches!(msg.wParam, 37 | 40) {
                    -2
                } else {
                    2
                }))
            }
            _ => return,
        }
        self.draw(false);
    }
}
#[test]
fn track_bounds() {
    assert_eq!(percent(-100), 0);
    assert_eq!(percent(900), 100);
    for v in 0..=100 {
        assert_eq!(percent(pos(v)), v as i32);
    }
}
