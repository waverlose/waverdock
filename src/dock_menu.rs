use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};

#[path = "shelf.rs"]
mod shelf;
pub use shelf::{Mode, Shelf};
const WIDTH: i32 = 172;
const ROW: i32 = 35;
const PAD: i32 = 14;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Choice {
    Add,
    Delete,
    Icon(bool),
    PinLive,
    HideLive,
    Pick(usize),
    Extract(usize),
    Unpin(usize),
    Swap(usize, usize),
    Rename,
    EditName,
    AddMember,
    Prev,
    Next,
}

type Entry = (Choice, &'static str);
fn entries(item: bool, live: bool, custom: Option<bool>) -> &'static [Entry] {
    use Choice::*;
    if live {
        return &[(PinLive, "固定到程序坞"), (HideLive, "不再显示")];
    }
    if !item {
        return &[(Add, "添加新的")];
    }
    match custom {
        None => &[(Add, "添加新的"), (Delete, "删除")],
        Some(false) => &[
            (Add, "添加新的"),
            (Icon(false), "更换图标"),
            (Delete, "删除"),
        ],
        Some(true) => &[
            (Add, "添加新的"),
            (Icon(false), "更换图标"),
            (Icon(true), "恢复默认图标"),
            (Delete, "删除"),
        ],
    }
}
fn hit(x: i32, y: i32, rows: &[Entry]) -> Option<Choice> {
    if !(PAD..WIDTH - PAD).contains(&x) || y < PAD {
        return None;
    }
    rows.get(((y - PAD) / ROW) as usize).map(|e| e.0)
}

unsafe extern "system" fn handler(h: HWND, m: u32, a: usize, b: isize) -> isize {
    match m {
        WM_KILLFOCUS | WM_CLOSE | WM_CANCELMODE => {
            ShowWindow(h, SW_HIDE);
            0
        }
        WM_IME_CHAR => {
            PostMessageW(h, WM_CHAR, a, b);
            0
        }
        WM_ERASEBKGND => 1,
        _ => DefWindowProcW(h, m, a, b),
    }
}

pub struct DockMenu {
    pub h: HWND,
    pub item: Option<usize>,
    style: Style,
    s: f32,
    origin: POINT,
    size: SIZE,
    hot: Option<Choice>,
    down: Option<Choice>,
    pub grid: Option<Shelf>,
    rows: &'static [Entry],
}
impl Drop for DockMenu {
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
impl DockMenu {
    pub unsafe fn open(
        owner: HWND,
        item: Option<usize>,
        pt: POINT,
        work: RECT,
        style: Style,
        live: bool,
        custom: Option<bool>,
    ) -> Option<Self> {
        Self::create(
            owner,
            item,
            pt,
            work,
            style,
            entries(item.is_some(), live, custom),
            None,
        )
    }
    pub unsafe fn shelf(
        owner: HWND,
        item: Option<usize>,
        pt: POINT,
        work: RECT,
        style: Style,
        grid: Shelf,
    ) -> Option<Self> {
        Self::create(owner, item, pt, work, style, &[], Some(grid))
    }
    unsafe fn create(
        owner: HWND,
        item: Option<usize>,
        pt: POINT,
        work: RECT,
        style: Style,
        rows: &'static [Entry],
        grid: Option<Shelf>,
    ) -> Option<Self> {
        let class = w("WaverDock.ItemMenu");
        let mut wc: WNDCLASSW = zeroed();
        wc.hInstance = GetModuleHandleW(null());
        wc.lpszClassName = class.as_ptr();
        wc.lpfnWndProc = Some(handler);
        wc.hCursor = LoadCursorW(null_mut(), IDC_HAND);
        RegisterClassW(&wc);
        let mut s = GetDpiForWindow(owner) as f32 / 96.;
        let height = 2 * PAD + rows.len() as i32 * ROW;
        let (width, height) = grid.as_ref().map_or((WIDTH, height), |g| g.size());
        s = s
            .min((work.bottom - work.top) as f32 / height as f32)
            .min((work.right - work.left) as f32 / width as f32);
        let size = SIZE {
            cx: (width as f32 * s).ceil() as i32,
            cy: (height as f32 * s).ceil() as i32,
        };
        let y = if pt.y - size.cy >= work.top {
            pt.y - size.cy
        } else {
            pt.y
        };
        let y = if grid.is_some() {
            if y == pt.y {
                y + 20
            } else {
                y - 20
            }
        } else {
            y
        };
        let origin = POINT {
            x: (pt.x - size.cx / 2).clamp(work.left, (work.right - size.cx).max(work.left)),
            y: y.clamp(work.top, (work.bottom - size.cy).max(work.top)),
        };
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TOPMOST,
            class.as_ptr(),
            w("WaverDock").as_ptr(),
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
        let menu = Self {
            h,
            item,
            style,
            s,
            origin,
            size,
            hot: None,
            down: None,
            grid,
            rows,
        };
        if h.is_null() || !menu.draw() {
            return None;
        }
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
        SetFocus(h);
        Some(menu)
    }

    unsafe fn draw(&self) -> bool {
        let mut c = Canvas {
            style: self.style,
            s: self.s,
            p: Pixmap::new(self.size.cx as _, self.size.cy as _).unwrap(),
            hot: None,
            down: None,
            labels: vec![],
            zones: vec![],
        };
        if let Some(g) = &self.grid {
            g.draw(&mut c, self.hot, self.down);
        } else {
            let count = self.rows.len() as i32;
            let height = 2 * PAD + count * ROW;
            for d in 1..9 {
                c.rect(
                    9 - d,
                    11 - d,
                    WIDTH - 18 + 2 * d,
                    height - 18 + 2 * d,
                    12 + d,
                    [0, 0, 0, 6],
                );
            }
            c.rect(8, 8, WIDTH - 16, height - 16, 13, EDGE);
            c.rect(9, 9, WIDTH - 18, height - 18, 12, [252, 252, 253, 255]);
            for (i, &(id, label)) in self.rows.iter().enumerate() {
                let y = PAD + i as i32 * ROW;
                if i > 0 {
                    c.rect(PAD + 8, y, WIDTH - 2 * PAD - 16, 1, 0, EDGE);
                }
                if self.hot == Some(id) {
                    let alpha = if self.down == Some(id) { 61 } else { 34 };
                    c.rect(
                        PAD,
                        y + 2,
                        WIDTH - 2 * PAD,
                        ROW - 4,
                        8,
                        if id == Choice::Delete {
                            [244, 55, 52, alpha]
                        } else {
                            [130, 130, 145, alpha]
                        },
                    );
                }
                c.text(
                    PAD + 12,
                    y + ROW / 2,
                    WIDTH - 2 * PAD - 24,
                    14,
                    if id == Choice::Delete {
                        [208, 51, 48, 255]
                    } else {
                        INK
                    },
                    false,
                    label,
                );
            }
        }
        let b = c.finish();
        UpdateLayeredWindow(
            self.h,
            null_mut(),
            &self.origin,
            &self.size,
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

    pub unsafe fn event(&mut self, msg: &MSG) -> Option<Choice> {
        let x = (msg.lParam as i16 as f32 / self.s).floor() as i32;
        let y = ((msg.lParam >> 16) as i16 as f32 / self.s).floor() as i32;
        if self.grid.is_some() {
            return self.grid_event(msg, x, y);
        }
        let target = hit(x, y, self.rows);
        match msg.message {
            WM_MOUSEMOVE => {
                TrackMouseEvent(&mut TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: self.h,
                    dwHoverTime: 0,
                });
                if self.hot == target {
                    return None;
                }
                self.hot = target;
            }
            0x02a3 => self.hot = None,
            WM_LBUTTONDOWN => {
                self.down = target;
                SetCapture(self.h);
            }
            WM_LBUTTONUP => {
                let clicked = self
                    .down
                    .take()
                    .filter(|id| Some(*id) == target && GetCapture() == self.h);
                ReleaseCapture();
                ShowWindow(self.h, SW_HIDE);
                return clicked;
            }
            WM_KEYDOWN if msg.wParam == 27 => {
                ShowWindow(self.h, SW_HIDE);
                return None;
            }
            WM_RBUTTONDOWN => {
                ShowWindow(self.h, SW_HIDE);
                return None;
            }
            _ => return None,
        }
        self.draw();
        None
    }
}
#[test]
fn pinned_item_menu() {
    let normal = entries(true, false, Some(false));
    assert_eq!(hit(40, 65, normal), Some(Choice::Icon(false)));
    assert_eq!(hit(40, 100, normal), Some(Choice::Delete));
    assert_eq!(
        hit(40, 100, entries(true, false, Some(true))),
        Some(Choice::Icon(true))
    );
    assert_eq!(
        hit(40, 65, entries(true, false, None)),
        Some(Choice::Delete)
    );
    assert_eq!(
        hit(40, 65, entries(true, true, None)),
        Some(Choice::HideLive)
    );
    assert_eq!(hit(40, 65, entries(false, false, None)), None);
    assert_eq!(hit(-1, 65, normal), None);
    assert_eq!(hit(40, 0, normal), None);
}
pub unsafe fn overflow_icon(n: usize) -> AppIcon {
    let mut c = Canvas {
        style: Style::default(),
        p: Pixmap::new(160, 160).unwrap(),
        s: 4.,
        hot: None,
        down: None,
        labels: vec![],
        zones: vec![],
    };
    c.raw_rect(1, 1, 38, 38, 11, [37, 37, 42, 231]);
    let (x, size) = if n < 10 {
        (9, 18)
    } else if n < 100 {
        (7, 14)
    } else {
        (5, 12)
    };
    c.text(x, 20, 39 - x, size, WHITE, true, &format!("+{n}"));
    let b = c.finish();
    copy_nonoverlapping(b.data, c.p.data_mut().as_mut_ptr(), 160 * 160 * 4);
    for p in c.p.data_mut().chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    AppIcon::new(c.p)
}
