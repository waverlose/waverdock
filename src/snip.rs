use super::*;
use windows_sys::Win32::{
    System::DataExchange::*,
    UI::Input::KeyboardAndMouse::{GetKeyState, RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT},
};

pub const HOT: i32 = 0x5a21;

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Config {
    pub enabled: bool,
    pub history: bool,
    pub key: u32,
    pub mods: u32,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: false,
            history: false,
            key: 83,
            mods: 3,
        }
    }
}
impl Config {
    pub fn valid(&self) -> bool {
        self.mods <= 7
            && (self.key == 44
                || (112..=122).contains(&self.key)
                || (self.mods & 3 != 0
                    && ((48..=57).contains(&self.key) || (65..=90).contains(&self.key))))
    }
    pub fn label(&self) -> String {
        if self.key == 0 {
            return "未设置".into();
        }
        let mut v = String::new();
        for (bit, name) in [(2, "Ctrl + "), (1, "Alt + "), (4, "Shift + ")] {
            if self.mods & bit != 0 {
                v.push_str(name);
            }
        }
        v.push_str(&match self.key {
            44 => "PrtSc".into(),
            112..=122 => format!("F{}", self.key - 111),
            _ => char::from_u32(self.key).unwrap_or('?').to_string(),
        });
        v
    }
}
pub unsafe fn mods() -> u32 {
    let mut m = 0;
    for (vk, b) in [(18, 1), (17, 2), (16, 4)] {
        if GetKeyState(vk) < 0 {
            m |= b;
        }
    }
    m
}
pub unsafe fn bind(h: HWND, c: &Config) -> bool {
    UnregisterHotKey(h, HOT);
    !c.enabled
        || c.key == 0
        || (c.valid() && RegisterHotKey(h, HOT, MOD_NOREPEAT | c.mods, c.key) != 0)
}
pub unsafe fn unbind(h: HWND) {
    UnregisterHotKey(h, HOT);
}

#[derive(Clone, Copy, Default)]
struct Pt {
    i: i32,
    j: i32,
}
impl Pt {
    fn at(l: isize) -> Self {
        Self {
            i: l as i16 as _,
            j: (l >> 16) as i16 as _,
        }
    }
    fn clip(self, r: RECT) -> Self {
        Self {
            i: self.i.clamp(r.left, r.right - 1),
            j: self.j.clamp(r.top, r.bottom - 1),
        }
    }
}
fn bounds(a: Pt, b: Pt) -> RECT {
    RECT {
        left: a.i.min(b.i),
        top: a.j.min(b.j),
        right: a.i.max(b.i) + 1,
        bottom: a.j.max(b.j) + 1,
    }
}
fn contains(r: RECT, p: Pt) -> bool {
    p.i >= r.left && p.i < r.right && p.j >= r.top && p.j < r.bottom
}
fn width(r: RECT) -> i32 {
    r.right - r.left
}
fn height(r: RECT) -> i32 {
    r.bottom - r.top
}
#[path = "snip_ui.rs"]
mod ui;
const COLORS: [u32; 8] = [
    0x4143f7, 0x00a5ff, 0x00d7ff, 0x71b33c, 0xffbf00, 0xdb7093, 0xffffff, 0,
];
const TOOLS: [&str; 12] = [
    "矩形",
    "椭圆",
    "箭头",
    "画笔",
    "马赛克",
    "文字",
    "颜色",
    "撤销  Ctrl+Z",
    "贴到屏幕 · 右键关闭",
    "保存  Ctrl+S",
    "取消  Esc",
    "复制  Enter",
];
unsafe fn rounded(dc: HDC, r: RECT, radius: i32, color: u32) {
    let region = CreateRoundRectRgn(
        r.left,
        r.top,
        r.right + 1,
        r.bottom + 1,
        radius * 2,
        radius * 2,
    );
    let brush = CreateSolidBrush(color);
    FillRgn(dc, region, brush);
    DeleteObject(region);
    DeleteObject(brush);
}

struct Mark {
    px: i32,
    kind: usize,
    points: Vec<Pt>,
    color: u32,
    text: Vec<u16>,
}
unsafe fn label(dc: HDC, r: RECT, s: &str, sz: i32, color: u32, align: u32) {
    let font = CreateFontW(
        -sz,
        0,
        0,
        0,
        500,
        0,
        0,
        0,
        1,
        0,
        0,
        4,
        0,
        w("Microsoft YaHei UI").as_ptr(),
    );
    let old = SelectObject(dc, font);
    SetBkMode(dc, 1);
    SetTextColor(dc, color);
    let mut r = r;
    DrawTextW(
        dc,
        w(s).as_ptr(),
        -1,
        &mut r,
        align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    SelectObject(dc, old);
    DeleteObject(font);
}
unsafe fn fill(dc: HDC, r: RECT, c: u32) {
    let brush = CreateSolidBrush(c);
    FillRect(dc, &r, brush);
    DeleteObject(brush);
}
unsafe fn draw_mark(dc: HDC, source: HDC, m: &Mark, px: i32) {
    let a = m.points[0];
    let b = *m.points.last().unwrap();
    let r = bounds(a, b);
    let pen = CreatePen(PS_SOLID, px, m.color);
    let old = SelectObject(dc, pen);
    let brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
    match m.kind {
        0 => {
            Rectangle(dc, r.left, r.top, r.right, r.bottom);
        }
        1 => {
            Ellipse(dc, r.left, r.top, r.right, r.bottom);
        }
        2 => {
            MoveToEx(dc, a.i, a.j, null_mut());
            LineTo(dc, b.i, b.j);
            let angle = ((a.j - b.j) as f32).atan2((a.i - b.i) as f32);
            for t in [angle - 0.48, angle + 0.48] {
                MoveToEx(dc, b.i, b.j, null_mut());
                LineTo(
                    dc,
                    b.i + (t.cos() * px as f32 * 5.) as i32,
                    b.j + (t.sin() * px as f32 * 5.) as i32,
                );
            }
        }
        3 => {
            MoveToEx(dc, a.i, a.j, null_mut());
            for pt in &m.points {
                LineTo(dc, pt.i, pt.j);
            }
        }
        4 => {
            let size = px * 4;
            for p in &m.points {
                let x = p.i / size * size;
                let y = p.j / size * size;
                fill(
                    dc,
                    RECT {
                        left: x,
                        top: y,
                        right: x + size,
                        bottom: y + size,
                    },
                    GetPixel(source, x, y),
                );
            }
        }
        5 => {
            label(
                dc,
                RECT {
                    left: a.i,
                    top: a.j,
                    right: a.i + 8192,
                    bottom: a.j + 18 + px * 2,
                },
                &String::from_utf16_lossy(&m.text),
                14 + px * 2,
                m.color,
                DT_LEFT,
            );
        }
        _ => {}
    }
    SelectObject(dc, brush);
    SelectObject(dc, old);
    DeleteObject(pen);
}
struct Editor {
    src: Bitmap,
    dim: Bitmap,
    view: Bitmap,
    screen: RECT,
    area: RECT,
    selection: Option<RECT>,
    origin: Option<Pt>,
    marks: Vec<Mark>,
    drawing: bool,
    typing: bool,
    expanded: bool,
    moving: Option<(Pt, RECT)>,
    tool: usize,
    color: usize,
    unit: i32,
    weight: usize,
    resize: Option<(usize, RECT)>,
    mouse: Pt,
    window: Option<RECT>,
    show_tip: bool,
    hover: Option<usize>,
}
impl Editor {
    unsafe fn new(src: Bitmap, area: RECT, unit: i32) -> Self {
        let (cx, cy) = (width(area), height(area));
        let dim = Bitmap::new(cx, cy);
        let view = Bitmap::new(cx, cy);
        GdiFlush();
        let len = cx as usize * cy as usize * 4;
        for (a, b) in std::slice::from_raw_parts_mut(dim.data, len)
            .iter_mut()
            .zip(std::slice::from_raw_parts(src.data, len))
        {
            *a = (*b as u16 * 5 / 9) as u8;
        }
        Self {
            src,
            dim,
            view,
            screen: RECT {
                left: 0,
                top: 0,
                right: cx,
                bottom: cy,
            },
            area,
            selection: None,
            origin: None,
            marks: vec![],
            drawing: false,
            typing: false,
            expanded: false,
            moving: None,
            tool: 0,
            color: 0,
            unit: unit.min(cx / 11).max(1),
            weight: 1,
            resize: None,
            mouse: Pt::default(),
            window: None,
            show_tip: false,
            hover: None,
        }
    }
    unsafe fn compose(&self, clean: bool) {
        let dc = self.view.dc;
        BitBlt(
            dc,
            0,
            0,
            width(self.screen),
            height(self.screen),
            if clean { self.src.dc } else { self.dim.dc },
            0,
            0,
            SRCCOPY,
        );
        let Some(r) = self.selection.or(self.window) else {
            return;
        };
        if !clean {
            BitBlt(
                dc,
                r.left,
                r.top,
                width(r),
                height(r),
                self.src.dc,
                r.left,
                r.top,
                SRCCOPY,
            );
        }
        let state = SaveDC(dc);
        IntersectClipRect(dc, r.left, r.top, r.right, r.bottom);
        for m in &self.marks {
            draw_mark(dc, self.src.dc, m, m.px);
        }
        RestoreDC(dc, state);
        if clean {
            return;
        }
        self.chrome(dc, r);
    }
    fn begin(&mut self, p: Pt) {
        self.typing = false;
        if let Some(handle) = self.handle(p) {
            self.resize = Some((handle, self.selection.unwrap()));
            return;
        }
        if self.selection.is_some_and(|r| contains(r, p)) {
            if !self.expanded {
                self.moving = Some((p, self.selection.unwrap()));
                return;
            }
            self.marks.push(Mark {
                px: self.stroke_width(),
                kind: self.tool,
                points: vec![p],
                color: COLORS[self.color],
                text: vec![],
            });
            self.drawing = self.tool != 5;
            self.typing = self.tool == 5;
        } else {
            self.selection = None;
            self.marks.clear();
            self.expanded = false;
            self.origin = Some(p);
        }
    }
    fn motion(&mut self, p: Pt) {
        self.mouse = p.clip(self.screen);
        if let Some((id, mut r)) = self.resize {
            let p = self.mouse;
            if matches!(id, 0 | 6 | 7) {
                r.left = p.i.min(r.right - 1);
            }
            if matches!(id, 2 | 3 | 4) {
                r.right = (p.i + 1).max(r.left + 1);
            }
            if id <= 2 {
                r.top = p.j.min(r.bottom - 1);
            }
            if matches!(id, 4..=6) {
                r.bottom = (p.j + 1).max(r.top + 1);
            }
            self.selection = Some(r);
        } else if let Some((start, r)) = self.moving {
            let dx = (p.i - start.i).clamp(-r.left, self.screen.right - r.right);
            let dy = (p.j - start.j).clamp(-r.top, self.screen.bottom - r.bottom);
            let prior = self.selection.unwrap();
            let next = RECT {
                left: r.left + dx,
                top: r.top + dy,
                right: r.right + dx,
                bottom: r.bottom + dy,
            };
            for m in &mut self.marks {
                for q in &mut m.points {
                    q.i += next.left - prior.left;
                    q.j += next.top - prior.top;
                }
            }
            self.selection = Some(next);
        } else if let Some(a) = self.origin {
            self.selection = Some(bounds(a, p.clip(self.screen)));
        } else if self.drawing {
            let p = p.clip(self.selection.unwrap());
            let m = self.marks.last_mut().unwrap();
            if m.kind == 4 {
                let a = *m.points.last().unwrap();
                let n = (a.i - p.i).abs().max((a.j - p.j).abs()) / m.px;
                for t in 1..n {
                    m.points.push(Pt {
                        i: a.i + (p.i - a.i) * t / n,
                        j: a.j + (p.j - a.j) * t / n,
                    });
                }
            } else if m.kind != 3 {
                m.points.truncate(1);
            }
            m.points.push(p);
        }
    }
    fn end(&mut self, p: Pt) {
        self.motion(p);
        self.moving = None;
        self.resize = None;
        if self.origin.take().is_some()
            && self
                .selection
                .is_some_and(|r| width(r) < 2 || height(r) < 2)
        {
            self.selection = self.window;
        }
        self.drawing = false;
    }
}

unsafe fn copy_image(h: HWND, src: HDC, r: RECT) -> bool {
    let screen = GetDC(null_mut());
    let b = CreateCompatibleBitmap(screen, width(r), height(r));
    ReleaseDC(null_mut(), screen);
    if b.is_null() {
        return false;
    }
    let dc = CreateCompatibleDC(null_mut());
    let old = SelectObject(dc, b);
    let ok = BitBlt(dc, 0, 0, width(r), height(r), src, r.left, r.top, SRCCOPY) != 0;
    SelectObject(dc, old);
    DeleteDC(dc);
    if ok && OpenClipboard(h) != 0 {
        let sent = EmptyClipboard() != 0 && !SetClipboardData(2, b).is_null();
        CloseClipboard();
        if sent {
            return true;
        }
    }
    DeleteObject(b);
    false
}
unsafe fn jpeg(image: &Bitmap, cx: i32, cy: i32, path: &[u16]) -> Result<bool, String> {
    use windows_sys::Win32::Graphics::GdiPlus::{
        GdipCreateBitmapFromScan0, GdipDisposeImage, GdipSaveImageToFile, GdiplusShutdown,
        GdiplusStartup, GdiplusStartupInput,
    };
    let mut token = 0;
    let config = GdiplusStartupInput {
        GdiplusVersion: 1,
        SuppressExternalCodecs: 1,
        ..zeroed()
    };
    if GdiplusStartup(&mut token, &config, null_mut()) != 0 {
        return Err("无法启动 JPEG 编码器".into());
    }
    let mut bitmap = null_mut();
    let encoder = windows_sys::core::GUID::from_u128(0x557cf401_1a04_11d3_9a73_0000f81ef32e);
    let mut saved = false;
    // PixelFormat32bppRGB, bottom-up conversion is unnecessary for our top-down DIB.
    if GdipCreateBitmapFromScan0(cx, cy, cx * 4, 0x22009, image.data, &mut bitmap) == 0 {
        saved = GdipSaveImageToFile(bitmap.cast(), path.as_ptr(), &encoder, null()) == 0;
        GdipDisposeImage(bitmap.cast());
    }
    GdiplusShutdown(token);
    if saved {
        Ok(true)
    } else {
        Err("JPEG 保存失败".into())
    }
}
unsafe fn save_image(h: HWND, src: HDC, r: RECT) -> Result<bool, String> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut buf = [0u16; 32768];
    let mut dialog: OPENFILENAMEW = zeroed();
    let filter = w("PNG 图片\0*.png\0JPEG 图片\0*.jpg\0");
    let ext = w("png");
    let file = w(&format!(
        "WaverDock-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    ));
    buf[..file.len()].copy_from_slice(&file);
    dialog.lStructSize = size_of::<OPENFILENAMEW>() as _;
    dialog.hwndOwner = h;
    dialog.lpstrFile = buf.as_mut_ptr();
    dialog.nMaxFile = buf.len() as _;
    dialog.lpstrFilter = filter.as_ptr();
    dialog.nFilterIndex = 1;
    dialog.lpstrDefExt = ext.as_ptr();
    dialog.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    if GetSaveFileNameW(&mut dialog) == 0 {
        return Ok(false);
    }
    let path = std::ffi::OsString::from_wide(&buf[..buf.iter().position(|v| *v == 0).unwrap()]);
    let (cx, cy) = (width(r), height(r));
    let image = Bitmap::new(cx, cy);
    BitBlt(image.dc, 0, 0, cx, cy, src, r.left, r.top, SRCCOPY);
    GdiFlush();
    let ext = std::path::Path::new(&path)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if matches!(ext.as_str(), "jpg" | "jpeg") || (dialog.nFilterIndex == 2 && ext != "png") {
        return jpeg(&image, cx, cy, &buf);
    }
    bitmap_png(&image, cx, cy)?
        .save_png(path)
        .map_err(|e| e.to_string())?;
    Ok(true)
}
unsafe fn bitmap_png(image: &Bitmap, cx: i32, cy: i32) -> Result<Pixmap, String> {
    let mut out = Pixmap::new(cx as _, cy as _).ok_or("无法创建图片")?;
    copy_nonoverlapping(image.data, out.data_mut().as_mut_ptr(), out.data().len());
    for p in out.data_mut().chunks_exact_mut(4) {
        p.swap(0, 2);
        p[3] = 255;
    }
    Ok(out)
}
unsafe extern "system" fn pin_proc(h: HWND, m: u32, a: usize, b: isize) -> isize {
    match m {
        WM_LBUTTONDOWN => {
            ReleaseCapture();
            SendMessageW(
                h,
                WM_NCLBUTTONDOWN,
                HTCAPTION as _,
                GetMessagePos() as isize,
            );
            0
        }
        WM_RBUTTONUP => {
            DestroyWindow(h);
            0
        }
        WM_KEYDOWN if a == 27 => {
            DestroyWindow(h);
            0
        }
        _ => DefWindowProcW(h, m, a, b),
    }
}
pub(super) unsafe fn pin(src: HDC, r: RECT, area: RECT) -> bool {
    let class = w("WaverDock.Pin");
    let mut wc: WNDCLASSW = zeroed();
    wc.lpfnWndProc = Some(pin_proc);
    wc.lpszClassName = class.as_ptr();
    wc.hInstance = GetModuleHandleW(null());
    wc.hCursor = LoadCursorW(null_mut(), IDC_SIZEALL);
    RegisterClassW(&wc);
    let h = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        class.as_ptr(),
        w("WaverDock 贴图").as_ptr(),
        WS_POPUP,
        0,
        0,
        1,
        1,
        null_mut(),
        null_mut(),
        wc.hInstance,
        null(),
    );
    if h.is_null() {
        return false;
    }
    if UpdateLayeredWindow(
        h,
        null_mut(),
        &POINT {
            x: area.left + r.left,
            y: area.top + r.top,
        },
        &SIZE {
            cx: width(r),
            cy: height(r),
        },
        src,
        &POINT {
            x: r.left,
            y: r.top,
        },
        0,
        null(),
        ULW_OPAQUE,
    ) == 0
    {
        DestroyWindow(h);
        return false;
    }
    ShowWindow(h, SW_SHOW);
    true
}
unsafe extern "system" fn overlay_proc(h: HWND, m: u32, a: usize, b: isize) -> isize {
    if m == WM_CTLCOLOREDIT {
        let color = GetWindowLongPtrW(b as HWND, GWLP_USERDATA) as u32;
        let bg = if matches!(color, 0xffffff | 0x00d7ff) {
            0x484848
        } else {
            0xffffff
        };
        SetTextColor(a as HDC, color);
        SetBkColor(a as HDC, bg);
        SetDCBrushColor(a as HDC, bg);
        return GetStockObject(DC_BRUSH) as isize;
    }
    if m == WM_ERASEBKGND {
        return 1;
    }
    if m == WM_PAINT {
        let mut ps: PAINTSTRUCT = zeroed();
        let dc = BeginPaint(h, &mut ps);
        let source = GetWindowLongPtrW(h, GWLP_USERDATA) as HDC;
        let r = ps.rcPaint;
        if !source.is_null() {
            BitBlt(
                dc,
                r.left,
                r.top,
                width(r),
                height(r),
                source,
                r.left,
                r.top,
                SRCCOPY,
            );
        }
        EndPaint(h, &ps);
        return 0;
    }
    DefWindowProcW(h, m, a, b)
}
struct TextEntry {
    h: HWND,
    font: HFONT,
}
impl TextEntry {
    unsafe fn start(owner: HWND, editor: &Editor, p: Pt) -> Option<Self> {
        let mark = editor.marks.last()?;
        let size = 14 + mark.px * 2;
        let h = CreateWindowExW(
            0,
            w("EDIT").as_ptr(),
            null(),
            WS_CHILD | WS_BORDER | ES_AUTOHSCROLL as u32,
            p.i,
            p.j,
            (editor.selection?.right - p.i).clamp(40, 380),
            size + 10,
            owner,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if h.is_null() {
            return None;
        }
        let font = CreateFontW(
            -size,
            0,
            0,
            0,
            500,
            0,
            0,
            0,
            1,
            0,
            0,
            4,
            0,
            w("Microsoft YaHei UI").as_ptr(),
        );
        SetWindowLongPtrW(h, GWLP_USERDATA, mark.color as isize);
        SendMessageW(h, WM_SETFONT, font as usize, 0);
        SendMessageW(h, windows_sys::Win32::UI::Controls::EM_SETLIMITTEXT, 512, 0);
        ShowWindow(h, SW_SHOW);
        windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(h);
        Some(Self { h, font })
    }
    unsafe fn commit(self, editor: &mut Editor, discard: bool) {
        let mut buf = [0u16; 513];
        let n = GetWindowTextW(self.h, buf.as_mut_ptr(), 513) as usize;
        if discard || String::from_utf16_lossy(&buf[..n]).trim().is_empty() {
            editor.marks.pop();
        } else if let Some(m) = editor.marks.last_mut() {
            m.text = buf[..n].to_vec();
        }
        editor.typing = false;
        windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(GetParent(self.h));
    }
}
impl Drop for TextEntry {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.h);
            DeleteObject(self.font);
        }
    }
}
unsafe fn overlay(editor: &mut Editor) -> Result<Option<RECT>, String> {
    let class = w("WaverDock.Selection");
    let mut wc: WNDCLASSW = zeroed();
    wc.lpfnWndProc = Some(overlay_proc);
    wc.lpszClassName = class.as_ptr();
    wc.hInstance = GetModuleHandleW(null());
    wc.hCursor = LoadCursorW(null_mut(), IDC_CROSS);
    wc.style = CS_DBLCLKS;
    RegisterClassW(&wc);
    let r = editor.area;
    let h = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        class.as_ptr(),
        w("WaverDock 截图").as_ptr(),
        WS_POPUP | WS_CLIPCHILDREN,
        r.left,
        r.top,
        width(r),
        height(r),
        null_mut(),
        null_mut(),
        wc.hInstance,
        null(),
    );
    if h.is_null() {
        return Err("无法打开选区".into());
    }
    SetWindowLongPtrW(h, GWLP_USERDATA, editor.view.dc as isize);
    let mut cur = POINT::default();
    GetCursorPos(&mut cur);
    editor.mouse = Pt {
        i: cur.x - r.left,
        j: cur.y - r.top,
    }
    .clip(editor.screen);
    editor.window = Some(editor.window_at(h, editor.mouse));
    editor.compose(false);
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
    UpdateWindow(h);
    let mut msg: MSG = zeroed();
    let mut result = Ok(None);
    let mut entry: Option<TextEntry> = None;
    #[cfg(test)]
    {
        // Drive a synthetic selection and cancel without reading the desktop.
        for (m, a, x, y) in [
            (WM_LBUTTONDOWN, 1, 35, 30),
            (WM_MOUSEMOVE, 1, 569, 219),
            (WM_LBUTTONUP, 0, 569, 219),
            // Select the rectangle tool before drawing.
            (WM_LBUTTONDOWN, 1, 185, 242),
            (WM_LBUTTONUP, 0, 185, 242),
            (WM_LBUTTONDOWN, 1, 61, 65),
            (WM_LBUTTONUP, 0, 285, 128),
            (WM_KEYDOWN, 27, 0, 0),
        ] {
            PostMessageW(h, m, a, (y << 16) | x);
        }
    }
    while IsWindow(h) != 0 {
        let status = GetMessageW(&mut msg, null_mut(), 0, 0);
        if status <= 0 {
            if status == 0 {
                PostQuitMessage(msg.wParam as _);
            }
            break;
        }
        if entry.as_ref().is_some_and(|e| e.h == msg.hwnd)
            && msg.message == WM_KEYDOWN
            && matches!(msg.wParam, 13 | 27)
        {
            entry.take().unwrap().commit(editor, msg.wParam == 27);
            editor.compose(false);
            InvalidateRect(h, null(), 0);
            continue;
        }
        if msg.hwnd != h {
            if msg.message == WM_HOTKEY {
                continue;
            }
            if msg.message == WM_CLOSE {
                PostMessageW(msg.hwnd, msg.message, msg.wParam, msg.lParam);
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            continue;
        }
        if matches!(
            msg.message,
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN
        ) {
            if let Some(t) = entry.take() {
                t.commit(editor, msg.message == WM_RBUTTONDOWN);
            }
        }
        let pt = Pt::at(msg.lParam);
        let mut cmd = None;
        if matches!(
            msg.message,
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_LBUTTONDBLCLK
        ) {
            editor.mouse = pt.clip(editor.screen);
        }
        match msg.message {
            WM_TIMER if msg.wParam == ui::TIP => {
                KillTimer(h, ui::TIP);
                editor.show_tip = true;
            }
            WM_CLOSE | WM_DISPLAYCHANGE | WM_CANCELMODE => break,
            WM_RBUTTONDOWN => {
                if editor.selection.is_none() {
                    break;
                }
                ReleaseCapture();
                editor.selection = None;
                editor.resize = None;
                editor.window = Some(editor.window_at(h, pt));
                editor.moving = None;
                editor.expanded = false;
                editor.hover = None;
                editor.origin = None;
                editor.marks.clear();
                editor.typing = false;
                editor.drawing = false;
            }
            WM_LBUTTONDBLCLK
                if editor.selection.is_some_and(|r| contains(r, pt))
                    && editor.button(pt).is_none() =>
            {
                cmd = Some(11)
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                editor.show_tip = false;
                KillTimer(h, ui::TIP);
                if let Some(id) = editor.button(pt) {
                    cmd = Some(id);
                } else {
                    if !editor.selection.is_some_and(|r| contains(r, pt)) {
                        editor.window = Some(editor.window_at(h, pt));
                    }
                    editor.begin(pt);
                    if editor.typing {
                        entry = TextEntry::start(h, editor, pt);
                    } else {
                        SetCapture(h);
                    }
                }
            }
            WM_MOUSEMOVE => {
                let hover = editor.button(pt);
                let cursor = if hover.is_some() {
                    IDC_HAND
                } else if let Some(i) = editor.handle(pt) {
                    [IDC_SIZENWSE, IDC_SIZENS, IDC_SIZENESW, IDC_SIZEWE][i % 4]
                } else if editor.selection.is_some_and(|r| contains(r, pt)) && !editor.expanded {
                    IDC_SIZEALL
                } else if editor.expanded && editor.tool == 5 {
                    IDC_IBEAM
                } else {
                    IDC_CROSS
                };
                SetCursor(LoadCursorW(null_mut(), cursor));
                if editor.selection.is_none() && editor.origin.is_none() {
                    editor.window = Some(editor.window_at(h, editor.mouse));
                } else if editor.resize.is_none()
                    && editor.moving.is_none()
                    && !editor.drawing
                    && editor.origin.is_none()
                    && hover == editor.hover
                {
                    continue;
                }
                if hover != editor.hover {
                    editor.show_tip = false;
                    KillTimer(h, ui::TIP);
                    if hover.is_some_and(|id| id < 12) {
                        SetTimer(h, ui::TIP, 330, None);
                    }
                }
                editor.hover = hover;
                editor.motion(pt);
            }
            WM_LBUTTONUP => {
                if GetCapture() != h {
                    continue;
                }
                editor.end(pt);
                ReleaseCapture();
            }
            WM_KEYDOWN => {
                let k = msg.wParam;
                if k == 27 {
                    if editor.typing {
                        editor.typing = false;
                        editor.marks.pop();
                        editor.compose(false);
                        InvalidateRect(h, null(), 0);
                        continue;
                    }
                    break;
                }
                if k == 67
                    && editor.selection.is_none()
                    && editor.origin.is_none()
                    && GetKeyState(17) >= 0
                {
                    let p = editor.mouse;
                    if !ui::copy_color(h, GetPixel(editor.src.dc, p.i, p.j)) {
                        result = Err("复制颜色失败".into());
                    }
                    break;
                }
                if editor.resize.is_some()
                    || editor.drawing
                    || editor.origin.is_some()
                    || editor.moving.is_some()
                {
                    continue;
                }
                if GetKeyState(17) < 0 {
                    match k {
                        65 => {
                            editor.selection = Some(editor.screen);
                            editor.marks.clear();
                            editor.typing = false;
                        }
                        90 => cmd = Some(7),
                        83 => cmd = Some(9),
                        67 => cmd = Some(11),
                        _ => continue,
                    }
                } else if k == 13 {
                    if editor.typing {
                        editor.typing = false;
                    } else {
                        cmd = Some(11);
                    }
                } else if editor.typing {
                    TranslateMessage(&msg);
                    continue;
                } else {
                    continue;
                }
            }
            WM_CHAR if editor.typing => {
                if let Some(m) = editor.marks.last_mut() {
                    if msg.wParam == 8 {
                        m.text.pop();
                    } else if msg.wParam >= 32 && m.text.len() < 512 {
                        m.text.push(msg.wParam as u16);
                    }
                }
            }
            _ => {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
                continue;
            }
        }
        if let (Some(i), Some(sel)) = (cmd, editor.selection) {
            editor.typing = false;
            match i {
                0..=5 => {
                    editor.expanded = !editor.expanded || editor.tool != i;
                    editor.tool = i;
                }
                12..=14 => editor.weight = i - 12,
                15..=22 => editor.color = i - 15,
                7 => {
                    editor.marks.pop();
                }
                10 => break,
                8 | 9 | 11 => {
                    editor.compose(true);
                    match i {
                        8 => {
                            if !pin(editor.view.dc, sel, r) {
                                result = Err("贴图失败".into());
                            }
                            break;
                        }
                        9 => match save_image(h, editor.view.dc, sel) {
                            Ok(true) => {
                                result = Ok(Some(sel));
                                break;
                            }
                            Ok(false) => {}
                            Err(e) => {
                                result = Err(e);
                                break;
                            }
                        },
                        _ => {
                            if !copy_image(h, editor.view.dc, sel) {
                                result = Err("剪贴板正忙，复制失败".into());
                            } else {
                                result = Ok(Some(sel));
                            }
                            break;
                        }
                    }
                }
                _ => {}
            }
        }
        editor.compose(false);
        InvalidateRect(h, null(), 0);
        UpdateWindow(h);
    }
    drop(entry);
    if GetCapture() == h {
        ReleaseCapture();
    }
    if IsWindow(h) != 0 {
        DestroyWindow(h);
    }
    result
}
unsafe fn crop(src: HDC, r: RECT) -> Result<Pixmap, String> {
    let (cx, cy) = (width(r), height(r));
    let image = Bitmap::new(cx, cy);
    if BitBlt(image.dc, 0, 0, cx, cy, src, r.left, r.top, SRCCOPY) == 0 {
        return Err("无法读取截图".into());
    }
    GdiFlush();
    bitmap_png(&image, cx, cy)
}
unsafe fn capture(record: bool) -> Result<Option<Pixmap>, String> {
    let (x, y) = (
        GetSystemMetrics(SM_XVIRTUALSCREEN),
        GetSystemMetrics(SM_YVIRTUALSCREEN),
    );
    let (cx, cy) = (
        GetSystemMetrics(SM_CXVIRTUALSCREEN),
        GetSystemMetrics(SM_CYVIRTUALSCREEN),
    );
    if cx <= 0 || cy <= 0 || cx as i64 * cy as i64 > 48_000_000 {
        return Err("当前屏幕尺寸无法截图".into());
    }
    let image = Bitmap::new(cx, cy);
    let dc = GetDC(null_mut());
    let ok = BitBlt(image.dc, 0, 0, cx, cy, dc, x, y, SRCCOPY | CAPTUREBLT);
    ReleaseDC(null_mut(), dc);
    if ok == 0 {
        return Err("无法读取屏幕".into());
    }
    let mut e = Editor::new(
        image,
        RECT {
            left: x,
            top: y,
            right: x + cx,
            bottom: y + cy,
        },
        (GetDpiForSystem() * 36 / 96) as i32,
    );
    match overlay(&mut e)? {
        Some(r) if record => crop(e.view.dc, r).map(Some),
        _ => Ok(None),
    }
}
pub unsafe fn run(dock: HWND, gui: HWND, record: bool) -> bool {
    let show = IsWindowVisible(gui) != 0 && IsIconic(gui) == 0;
    if show {
        ShowWindow(gui, SW_HIDE);
    }
    ShowWindow(dock, SW_HIDE);
    std::thread::sleep(Duration::from_millis(175));
    let result = capture(record);
    ShowWindow(dock, SW_SHOWNOACTIVATE);
    if show {
        ShowWindow(gui, SW_SHOWNOACTIVATE);
    }
    match result {
        Ok(Some(image)) => {
            if let Err(e) = history::add(&image) {
                alert(&format!("截图已完成，但历史记录写入失败：{e}"));
            }
            true
        }
        Ok(None) => false,
        Err(e) => {
            alert(&e);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_pin_is_ignored() {
        let c: Config =
            serde_json::from_str(r#"{"enabled":true,"key":90,"mods":1,"pinned":3}"#).unwrap();
        assert!(c.enabled && c.valid() && !c.history);
        let enabled = Config { history: true, ..c };
        assert!(
            serde_json::from_str::<Config>(&serde_json::to_string(&enabled).unwrap())
                .unwrap()
                .history
        );
        assert_eq!(c.label(), "Alt + Z");
        assert!(!serde_json::to_string(&c).unwrap().contains("pinned"));
    }

    #[test]
    fn release_shortcut() {
        unsafe {
            let mut c = Config {
                enabled: true,
                history: false,
                mods: 7,
                key: 120,
            };
            let h = CreateWindowExW(
                0,
                w("STATIC").as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!h.is_null());
            assert!(bind(h, &c));
            assert_eq!(RegisterHotKey(h, HOT + 1, MOD_NOREPEAT | c.mods, c.key), 0);
            c.enabled = false;
            assert!(bind(h, &c));
            assert_ne!(RegisterHotKey(h, HOT + 1, MOD_NOREPEAT | c.mods, c.key), 0);
            UnregisterHotKey(h, HOT + 1);
            DestroyWindow(h);
        }
    }
    #[test]
    fn synthetic_selection() {
        unsafe {
            let src = Bitmap::new(800, 450);
            let area = RECT {
                left: 0,
                top: 0,
                right: 800,
                bottom: 450,
            };
            fill(src.dc, area, 0x7e5040);
            let mut e = Editor::new(src, area, 36);
            e.begin(Pt { i: 735, j: 344 });
            e.end(Pt { i: 55, j: 46 });
            let r = e.selection.unwrap();
            assert_eq!(width(r), 681);
            assert_eq!(height(r), 299);
            e.begin(Pt {
                i: r.left,
                j: r.top,
            });
            e.end(Pt { i: 20, j: 21 });
            assert_eq!(e.selection.unwrap().left, 20);
            assert_eq!(e.selection.unwrap().top, 21);
            e.selection = Some(r);
            e.window = Some(r);
            e.selection = None;
            let click = Pt { i: 150, j: 90 };
            e.begin(click);
            e.end(click);
            assert_eq!(width(e.selection.unwrap()), 681);
            let quick = e.toolbar().unwrap();
            assert_eq!(width(quick), e.unit * 11);
            assert_eq!(
                e.button(Pt {
                    i: quick.left + 5,
                    j: quick.top + 5
                }),
                Some(0)
            );
            e.begin(Pt { i: 120, j: 120 });
            e.end(Pt { i: 130, j: 126 });
            assert_eq!(e.selection.unwrap().left, r.left + 10);
            e.selection = Some(r);
            e.expanded = true;
            e.tool = 0;
            e.begin(Pt { i: 120, j: 105 });
            e.end(Pt { i: 320, j: 220 });
            e.compose(true);
            assert_eq!(GetPixel(e.view.dc, 120, 160), COLORS[0]);
            e.marks.pop();
            e.compose(true);
            assert_eq!(GetPixel(e.view.dc, 120, 160), 0x7e5040);
            for id in 0..6 {
                e.tool = id;
                e.begin(Pt {
                    i: 100 + id as i32 * 90,
                    j: 110,
                });
                e.end(Pt {
                    i: 170 + id as i32 * 90,
                    j: 220,
                });
                if id == 5 {
                    e.marks.last_mut().unwrap().text = "文字".encode_utf16().collect();
                }
            }
            e.expanded = true;
            e.tool = 0;
            e.compose(false);
            let bar = e.toolbar().unwrap();
            assert_eq!(
                e.button(Pt {
                    i: bar.right - 1,
                    j: bar.top + 8
                }),
                Some(11)
            );
            for i in 0..11 {
                assert_eq!(
                    e.button(Pt {
                        i: bar.left + i * e.unit + e.unit / 2,
                        j: bar.bottom + 10
                    }),
                    Some(12 + i as usize)
                );
            }
            if let Ok(path) = std::env::var("WAVER_SYNTHETIC") {
                GdiFlush();
                let mut p = Pixmap::new(800, 450).unwrap();
                copy_nonoverlapping(e.view.data, p.data_mut().as_mut_ptr(), p.data().len());
                for c in p.data_mut().chunks_exact_mut(4) {
                    c.swap(0, 2);
                    c[3] = 255;
                }
                p.save_png(path).unwrap();
            }
            e.compose(true);
            assert_eq!(GetPixel(e.view.dc, r.left, r.top), 0x7e5040);
            let image = crop(e.view.dc, r).unwrap();
            assert_eq!((image.width(), image.height()), (681, 299));
            assert_eq!(&image.data()[..4], &[0x40, 0x50, 0x7e, 255]);
            let offset = ((160 - r.top) * width(r) + 100 - r.left) as usize * 4;
            assert_eq!(&image.data()[offset..offset + 4], &[247, 67, 65, 255]);
            assert_eq!(GetPixel(e.view.dc, bar.left + 5, bar.top + 5), 0x7e5040);
        }
    }
}

#[cfg(test)]
#[test]
fn selection_window_cancel() {
    unsafe {
        let bounds = RECT {
            left: 60,
            top: 60,
            right: 700,
            bottom: 380,
        };
        let src = Bitmap::new(640, 320);
        fill(
            src.dc,
            RECT {
                left: 0,
                top: 0,
                right: 640,
                bottom: 320,
            },
            0x443833,
        );
        let mut e = Editor::new(src, bounds, 48);
        assert!(overlay(&mut e).unwrap().is_none());
        assert_eq!(e.marks.len(), 1);
        assert_eq!(width(e.selection.unwrap()), 535);
    }
}

#[test]
fn save_jpeg_sample() {
    unsafe {
        let b = Bitmap::new(32, 32);
        fill(
            b.dc,
            RECT {
                left: 0,
                top: 0,
                right: 32,
                bottom: 32,
            },
            0x773366,
        );
        GdiFlush();
        let file =
            std::env::temp_dir().join(format!("waverdock-{}-sample.jpg", std::process::id()));
        jpeg(&b, 32, 32, &w(&file.to_string_lossy())).unwrap();
        assert!(std::fs::read(&file).unwrap().starts_with(&[255, 216, 255]));
        std::fs::remove_file(file).unwrap();
    }
}
