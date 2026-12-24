use super::*;
use windows_sys::Win32::{Graphics::Dwm::*, System::Memory::*};

const ACCENT: u32 = 0xe05179;
const PAPER: u32 = 0xfffcfc;
const INK: u32 = 0x443c38;
pub(super) const BUTTONS: [usize; 11] = [0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11];
pub(super) const TIP: usize = 39;
fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
fn handles(r: RECT) -> [(i32, i32); 8] {
    let (l, t, u, b) = (r.left, r.top, r.right - 1, r.bottom - 1);
    let (x, y) = ((l + u) / 2, (t + b) / 2);
    [
        (l, t),
        (x, t),
        (u, t),
        (u, y),
        (u, b),
        (x, b),
        (l, b),
        (l, y),
    ]
}
fn hex(c: u32) -> String {
    format!("#{:02X}{:02X}{:02X}", c & 255, c >> 8 & 255, c >> 16 & 255)
}
pub(super) unsafe fn copy_color(h: HWND, c: u32) -> bool {
    let text = w(&hex(c));
    let mem = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
    if mem.is_null() {
        return false;
    }
    let ptr = GlobalLock(mem);
    if !ptr.is_null() {
        copy_nonoverlapping(text.as_ptr(), ptr.cast(), text.len());
        GlobalUnlock(mem);
        if OpenClipboard(h) != 0 {
            let ok = EmptyClipboard() != 0 && !SetClipboardData(13, mem).is_null();
            CloseClipboard();
            if ok {
                return true;
            }
        }
    }
    GlobalFree(mem);
    false
}

impl Editor {
    fn local(&self, r: RECT) -> RECT {
        RECT {
            left: (r.left - self.area.left).max(0),
            top: (r.top - self.area.top).max(0),
            right: (r.right - self.area.left).min(self.screen.right),
            bottom: (r.bottom - self.area.top).min(self.screen.bottom),
        }
    }
    fn monitor(&self, p: Pt) -> RECT {
        unsafe {
            let h = MonitorFromPoint(
                POINT {
                    x: p.i + self.area.left,
                    y: p.j + self.area.top,
                },
                MONITOR_DEFAULTTONEAREST,
            );
            let mut info: MONITORINFO = zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(h, &mut info) != 0 {
                let r = self.local(info.rcMonitor);
                if width(r) > 0 && height(r) > 0 {
                    return r;
                }
            }
            self.screen
        }
    }
    pub(super) unsafe fn window_at(&self, overlay: HWND, p: Pt) -> RECT {
        let mut h = overlay;
        for _ in 0..2048 {
            h = GetWindow(h, GW_HWNDNEXT);
            if h.is_null() {
                break;
            }
            if IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
                continue;
            }
            let mut cloak = 0u32;
            let mut r = RECT::default();
            if DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, (&mut cloak as *mut u32).cast(), 4)
                == 0
                && cloak != 0
            {
                continue;
            }
            if DwmGetWindowAttribute(
                h,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                (&mut r as *mut RECT).cast(),
                size_of::<RECT>() as u32,
            ) != 0
            {
                continue;
            }
            let r = self.local(r);
            if width(r) > 12 && height(r) > 12 && contains(r, p) {
                return r;
            }
        }
        self.monitor(p)
    }
    pub(super) fn handle(&self, p: Pt) -> Option<usize> {
        handles(self.selection?)
            .iter()
            .position(|&(x, y)| (p.i - x).abs() <= 6 && (p.j - y).abs() <= 6)
    }
    pub(super) fn toolbar(&self) -> Option<RECT> {
        let r = self.selection?;
        if self.origin.is_some() || self.resize.is_some() || self.moving.is_some() || self.drawing {
            return None;
        }
        let s = self.monitor(Pt {
            i: r.right - 1,
            j: r.bottom - 1,
        });
        let u = self.unit;
        let len = u * 11;
        let h = if self.expanded { u * 2 + 5 } else { u };
        let x = (r.right - len)
            .clamp(s.left, (s.right - len).max(s.left))
            .min(self.screen.right - len);
        let y = if r.bottom + 9 + h <= s.bottom {
            r.bottom + 9
        } else if r.top - h - 9 >= s.top {
            r.top - h - 9
        } else {
            (r.bottom.min(s.bottom) - h - 10).max(s.top)
        };
        Some(rect(x, y, len, u))
    }
    pub(super) fn button(&self, p: Pt) -> Option<usize> {
        let r = self.toolbar()?;
        if contains(r, p) {
            return Some(BUTTONS[((p.i - r.left) / self.unit) as usize]);
        }
        if self.expanded && contains(rect(r.left, r.bottom + 5, width(r), self.unit), p) {
            return Some(12 + ((p.i - r.left) / self.unit) as usize);
        }
        None
    }
    pub(super) fn stroke_width(&self) -> i32 {
        ([2, 4, 7][self.weight] * self.unit / 36).max(1)
    }
    pub(super) unsafe fn chrome(&self, dc: HDC, r: RECT) {
        let u = self.unit;
        let brush = CreateSolidBrush(ACCENT);
        FrameRect(dc, &r, brush);
        if width(r) > 3 && height(r) > 3 {
            FrameRect(
                dc,
                &rect(r.left + 1, r.top + 1, width(r) - 2, height(r) - 2),
                brush,
            );
        }
        DeleteObject(brush);
        let selecting = self.selection.is_none() || self.origin.is_some();
        if !selecting {
            for (x, y) in handles(r) {
                fill(dc, rect(x - 4, y - 4, 9, 9), 0xffffff);
                fill(dc, rect(x - 3, y - 3, 7, 7), ACCENT);
            }
        }
        let text = if self.selection.is_none() {
            format!(
                "{} × {}    {}",
                width(r),
                height(r),
                crate::lang::pick(
                    "单击截窗口 · 拖动框选 · Esc 退出",
                    "Click window · Drag area · Esc"
                )
            )
        } else {
            format!("{} × {}", width(r), height(r))
        };
        let sw = (if self.selection.is_none() {
            u * 10
        } else {
            u * 3
        })
        .min(self.screen.right);
        let sh = u * 3 / 4;
        let x = r.left.min(self.screen.right - sw);
        let y = if r.top > sh + 5 {
            r.top - sh - 4
        } else {
            r.top + 8
        };
        let q = rect(x, y, sw, sh);
        fill(dc, q, 0x242020);
        label(dc, q, &text, u * 36 / 100, 0xffffff, DT_CENTER);
        if selecting || self.resize.is_some() {
            let p = self.mouse.clip(self.screen);
            let s = self.monitor(p);
            let (w, h) = (4 * u, 2 * u);
            let x = if p.i + w + 22 > s.right {
                p.i - w - 22
            } else {
                p.i + 22
            }
            .max(s.left);
            let y = if p.j + h + u + 23 > s.bottom {
                p.j - h - u - 24
            } else {
                p.j + 23
            }
            .max(s.top);
            fill(dc, rect(x - 1, y - 1, w + 2, h + u + 2), 0x242020);
            SetStretchBltMode(dc, COLORONCOLOR);
            StretchBlt(
                dc,
                x,
                y,
                w,
                h,
                self.src.dc,
                p.i - 16,
                p.j - 8,
                33,
                17,
                SRCCOPY,
            );
            fill(dc, rect(x + w / 2, y, 1, h), ACCENT);
            fill(dc, rect(x, y + h / 2, w, 1), ACCENT);
            let c = GetPixel(self.src.dc, p.i, p.j);
            fill(dc, rect(x + 8, y + h + u / 4, u / 2, u / 2), c);
            label(
                dc,
                rect(x + u, y + h, w - u, u),
                &format!("{}   C", hex(c)),
                u * 36 / 100,
                0xffffff,
                DT_LEFT,
            );
        }
        if let Some(bar) = self.toolbar() {
            self.paint_bar(dc, bar);
        }
    }

    unsafe fn paint_bar(&self, dc: HDC, bar: RECT) {
        // Draw at 3x design resolution, then downsample for the monitor DPI.
        let u = self.unit;
        let layer = Bitmap::new(1188, 108);
        let d = layer.dc;
        let old = SelectObject(d, GetStockObject(NULL_BRUSH));
        let mode = SetStretchBltMode(dc, HALFTONE);
        for row in 0..=self.expanded as i32 {
            let y = bar.top + (u + 5) * row;
            fill(
                dc,
                rect(bar.left - 1, y - 1, width(bar) + 2, u + 2),
                0xdad6d4,
            );
            fill(d, rect(0, 0, 1188, 108), PAPER);
            for (i, &id) in BUTTONS.iter().enumerate() {
                let x = i as i32 * 108;
                if row == 1 {
                    let color = if i < 3 { 0x666261 } else { COLORS[i - 3] };
                    let radius = if i < 3 { 6 + i as i32 * 6 } else { 27 };
                    let cx = x + 54;
                    if i == self.weight || i == self.color + 3 {
                        rounded(d, rect(cx - 39, 15, 78, 78), 39, ACCENT);
                        rounded(d, rect(cx - 33, 21, 66, 66), 33, PAPER);
                    }
                    if i == 9 {
                        rounded(d, rect(cx - 29, 25, 58, 58), 29, 0xcccccc);
                    }
                    rounded(
                        d,
                        rect(cx - radius, 54 - radius, radius * 2, radius * 2),
                        radius,
                        color,
                    );
                    continue;
                }
                let selected = self.expanded && self.tool == id;
                if selected || self.hover == Some(id) {
                    fill(
                        d,
                        rect(x + 3, 3, 102, 102),
                        if selected { 0xffeaf1 } else { 0xf4f1f1 },
                    );
                }
                let color = match id {
                    11 => ACCENT,
                    10 => 0x5552dc,
                    7 if self.marks.is_empty() => 0xc6c1bf,
                    _ if selected => ACCENT,
                    _ => INK,
                };
                let pen = CreatePen(PS_SOLID, if id == 11 { 9 } else { 6 }, color);
                let prev = SelectObject(d, pen);
                let point = |(a, b): (i32, i32)| POINT {
                    x: x + a * 3,
                    y: b * 3,
                };
                let line = |pts: &[(i32, i32)]| {
                    let pts: Vec<_> = pts.iter().copied().map(point).collect();
                    Polyline(d, pts.as_ptr(), pts.len() as i32);
                };
                let curve = |pts: [(i32, i32); 4]| {
                    PolyBezier(d, pts.map(point).as_ptr(), 4);
                };
                match id {
                    0 => {
                        Rectangle(d, x + 27, 33, x + 81, 75);
                    }
                    1 => {
                        Ellipse(d, x + 27, 30, x + 81, 78);
                    }
                    2 => {
                        line(&[(10, 26), (26, 10), (17, 10)]);
                        line(&[(26, 10), (26, 19)]);
                    }
                    3 => curve([(8, 23), (25, -9), (9, 42), (28, 14)]),
                    4 => {
                        for j in 0..9 {
                            fill(
                                d,
                                rect(x + 27 + j % 3 * 18, 27 + j / 3 * 18, 18, 18),
                                if j % 2 == 0 { 0x686665 } else { 0xdad7d5 },
                            );
                        }
                    }
                    5 => {
                        line(&[(10, 10), (26, 10)]);
                        line(&[(18, 10), (18, 26)]);
                        line(&[(15, 26), (21, 26)]);
                    }
                    7 => {
                        curve([(10, 14), (26, 11), (30, 19), (24, 26)]);
                        line(&[(15, 9), (10, 14), (15, 19)]);
                    }
                    8 => {
                        line(&[
                            (13, 9),
                            (23, 9),
                            (22, 17),
                            (26, 21),
                            (10, 21),
                            (14, 17),
                            (13, 9),
                        ]);
                        line(&[(18, 21), (18, 28)]);
                    }
                    9 => {
                        line(&[(18, 8), (18, 22)]);
                        line(&[(12, 16), (18, 22), (24, 16)]);
                        line(&[(9, 26), (27, 26)]);
                    }
                    10 => {
                        line(&[(11, 11), (25, 25)]);
                        line(&[(25, 11), (11, 25)]);
                    }
                    11 => line(&[(9, 18), (15, 24), (28, 11)]),
                    _ => {}
                }
                SelectObject(d, prev);
                DeleteObject(pen);
            }
            StretchBlt(dc, bar.left, y, width(bar), u, d, 0, 0, 1188, 108, SRCCOPY);
        }
        SetStretchBltMode(dc, mode);
        SelectObject(d, old);
        if let Some(id) = self.hover.filter(|&i| self.show_tip && i < 12) {
            let slot = BUTTONS.iter().position(|&t| t == id).unwrap_or(0) as i32;
            let len = if id < 6 { u * 2 } else { u * 4 };
            let x = (bar.left + slot * u + u / 2 - len / 2).clamp(0, self.screen.right - len);
            let y = if bar.top > u {
                bar.top - u
            } else {
                bar.bottom + 6 + if self.expanded { u + 5 } else { 0 }
            };
            let q = rect(x, y, len, u * 3 / 4);
            rounded(dc, q, 4, 0x292626);
            label(
                dc,
                q,
                crate::lang::tr(TOOLS[id]),
                u * 35 / 100,
                0xffffff,
                DT_CENTER,
            );
        }
    }
}
