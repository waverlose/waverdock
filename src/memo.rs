use super::*;
#[path = "notebook.rs"]
mod notebook;
use crate::lang::pick;
use notebook::{Book, Task};
pub(crate) use notebook::{Hit, View, Zone};
use std::{fs, io, path::Path};
use windows_sys::Win32::UI::{
    Controls::{EM_GETMODIFY, EM_SCROLLCARET, EM_SETLIMITTEXT, EM_SETMODIFY, EM_SETSEL},
    Input::KeyboardAndMouse::{GetKeyState, SetFocus},
};

const SAVE: usize = 1;
pub(crate) const WIDTH: i32 = 352;
pub(crate) const HEIGHT: i32 = 272;
fn write_note(file: &Path, text: &str) -> io::Result<()> {
    let temp = file.with_extension("tmp");
    fs::write(&temp, text)?;
    fs::rename(temp, file)
}
use manager::{frost::Frost, Style, Theme};
unsafe extern "system" fn proc(h: HWND, m: u32, a: usize, b: isize) -> isize {
    let data = GetWindowLongPtrW(h, GWLP_USERDATA);
    // The color key makes blank editor pixels hit the host. Keep native
    // selection, capture, IME and context-menu handling in the EDIT control.
    if data != 0 && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CHILD == 0 {
        let edit = data as HWND;
        if matches!(
            m,
            WM_LBUTTONDOWN
                | WM_LBUTTONUP
                | WM_LBUTTONDBLCLK
                | WM_RBUTTONDOWN
                | WM_RBUTTONUP
                | WM_MOUSEMOVE
                | WM_SETCURSOR
                | WM_MOUSEWHEEL
        ) {
            let mut pt = POINT {
                x: b as i16 as i32,
                y: (b >> 16) as i16 as i32,
            };
            if m == WM_SETCURSOR {
                GetCursorPos(&mut pt);
            } else if m != WM_MOUSEWHEEL {
                ClientToScreen(h, &mut pt);
            }
            let mut rect = RECT::default();
            if IsWindowVisible(edit) != 0
                && GetWindowRect(edit, &mut rect) != 0
                && PtInRect(&rect, pt) != 0
            {
                if m == WM_SETCURSOR {
                    SetCursor(LoadCursorW(null_mut(), IDC_IBEAM));
                    return 1;
                }
                if m == WM_MOUSEWHEEL {
                    return SendMessageW(edit, m, a, b);
                }
                ScreenToClient(edit, &mut pt);
                return SendMessageW(edit, m, a, ((pt.y << 16) | (pt.x & 0xffff)) as isize);
            }
        }
    }
    let theme = match data {
        1 => Theme::Black,
        2 => Theme::Purple,
        _ => Theme::White,
    };
    let [bg, ink] = manager::note_colors(theme);
    let px = |v: i32| (v as f32 * GetDpiForWindow(h) as f32 / 96.).round() as i32;
    match m {
        WM_SHOWWINDOW if a != 0 && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CHILD == 0 => {
            SetTimer(h, 78, 64, None);
            DefWindowProcW(h, m, a, b)
        }
        WM_ERASEBKGND => 1,
        WM_CTLCOLOREDIT => {
            let dc = a as HDC;
            SetTextColor(dc, ink);
            SetBkColor(dc, bg);
            SetDCBrushColor(dc, bg);
            GetStockObject(DC_BRUSH) as isize
        }
        WM_COMMAND if (a >> 16) as u32 == EN_CHANGE => {
            SetTimer(GetParent(h), SAVE, 350, None);
            0
        }
        WM_LBUTTONDOWN => {
            let y = (b >> 16) as i16 as i32;
            if y < px(48) && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CHILD == 0 {
                ReleaseCapture();
                SendMessageW(
                    h,
                    WM_NCLBUTTONDOWN,
                    HTCAPTION as usize,
                    GetMessagePos() as isize,
                );
            }
            0
        }
        WM_CLOSE => {
            ShowWindow(h, SW_HIDE);
            0
        }
        _ => DefWindowProcW(h, m, a, b),
    }
}

pub struct Memo {
    h: HWND,
    layer: HWND,
    glass: Option<Frost>,
    applied: Option<(Theme, bool, i32)>,
    edit: HWND,
    font: HFONT,
    file: PathBuf,
    book: Book,
    style: Style,
    s: f32,
    list: bool,
    offset: usize,
    editing: Option<usize>,
    hot: Option<Hit>,
    zones: Vec<Zone>,
    resizing: Option<(i32, i32, i32, i32)>,
    dirty: bool,
}
impl Memo {
    pub unsafe fn open(
        owner: HWND,
        anchor: POINT,
        work: RECT,
        style: Style,
        source: Option<&Frost>,
    ) -> io::Result<Self> {
        let dir = PathBuf::from(
            std::env::var_os("LOCALAPPDATA")
                .ok_or_else(|| io::Error::other("找不到本地数据目录"))?,
        )
        .join("WaverDock");
        fs::create_dir_all(&dir)?;
        Self::create(owner, anchor, work, style, source, dir.join("memo.txt"))
    }
    unsafe fn create(
        _owner: HWND,
        anchor: POINT,
        work: RECT,
        style: Style,
        source: Option<&Frost>,
        file: PathBuf,
    ) -> io::Result<Self> {
        let mut book = Book::load(&file)?;
        let text = if book.note().checklist {
            book.note().draft.clone()
        } else {
            book.note().body.clone()
        };
        let mut wc: WNDCLASSW = zeroed();
        wc.style = CS_DBLCLKS;
        wc.lpfnWndProc = Some(proc);
        wc.hInstance = GetModuleHandleW(null());
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        let host = w("WaverDock.Memo.Host");
        wc.lpszClassName = host.as_ptr();
        RegisterClassW(&wc);
        let s = GetDpiForSystem() as f32 / 96.;
        let px = |v: i32| (v as f32 * s).round() as i32;
        book.width = book.width.clamp(
            WIDTH,
            (((work.right - work.left) as f32 / s) as i32).max(WIDTH),
        );
        book.height = book.height.clamp(
            HEIGHT,
            (((work.bottom - work.top) as f32 / s) as i32).max(HEIGHT),
        );
        let (width, height) = (px(book.width), px(book.height));
        let x = (anchor.x - width / 2).clamp(work.left, work.left.max(work.right - width));
        let above = anchor.y - height - px(46);
        let y = if above >= work.top {
            above
        } else {
            anchor.y + px(46)
        }
        .clamp(work.top, work.top.max(work.bottom - height));
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW
                | (if book.top { WS_EX_TOPMOST } else { 0 })
                | WS_EX_NOREDIRECTIONBITMAP,
            host.as_ptr(),
            w("WaverDock · 备忘录").as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            x,
            y,
            width,
            height,
            null_mut(),
            null_mut(),
            wc.hInstance,
            null(),
        );
        if h.is_null() {
            return Err(io::Error::last_os_error());
        }
        let layer = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
            w("STATIC").as_ptr(),
            null(),
            WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
            0,
            0,
            width,
            height,
            h,
            null_mut(),
            wc.hInstance,
            null(),
        );
        if layer.is_null() {
            let e = io::Error::last_os_error();
            DestroyWindow(h);
            return Err(e);
        }
        let r = CreateRoundRectRgn(0, 0, width + 1, height + 1, px(30), px(30));
        if SetWindowRgn(h, r, 0) == 0 {
            DeleteObject(r);
        }
        let card = CreateWindowExW(
            WS_EX_LAYERED,
            host.as_ptr(),
            null(),
            WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
            px(20),
            px(54),
            px(WIDTH - 40),
            px(HEIGHT - 74),
            h,
            null_mut(),
            wc.hInstance,
            null(),
        );
        if card.is_null() || SetLayeredWindowAttributes(card, 0, 255, LWA_ALPHA) == 0 {
            let e = io::Error::last_os_error();
            DestroyWindow(h);
            return Err(e);
        }
        let edit = CreateWindowExW(
            0,
            w("EDIT").as_ptr(),
            null(),
            WS_CHILD | WS_VISIBLE | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32,
            0,
            0,
            px(WIDTH - 40),
            px(HEIGHT - 74),
            card,
            null_mut(),
            wc.hInstance,
            null(),
        );
        if edit.is_null() {
            let e = io::Error::last_os_error();
            DestroyWindow(h);
            return Err(e);
        }
        SetWindowPos(
            card,
            HWND_TOP,
            0,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,
        );
        SetWindowLongPtrW(h, GWLP_USERDATA, edit as isize);
        let font = CreateFontW(
            -px(16),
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
        let mut result = Self {
            h,
            layer,
            glass: source.and_then(|g| g.sibling(h).ok()),
            applied: None,
            edit,
            font,
            file,
            book,
            style,
            s,
            list: false,
            offset: 0,
            editing: None,
            hot: None,
            zones: vec![],
            resizing: None,
            dirty: false,
        };
        result.layout();
        result.sync_style(style);
        SendMessageW(edit, WM_SETFONT, font as usize, 0);
        SendMessageW(edit, EM_SETLIMITTEXT, 1_000_000, 0);
        if SetWindowTextW(edit, w(&text).as_ptr()) == 0 {
            return Err(io::Error::other("无法载入内容"));
        }
        SendMessageW(edit, EM_SETMODIFY, 0, 0);
        let end = GetWindowTextLengthW(edit);
        SendMessageW(edit, EM_SETSEL, end as usize, end as isize);
        if !cfg!(test) {
            ShowWindow(h, SW_SHOW);
            SetForegroundWindow(h);
            SetFocus(edit);
            SendMessageW(edit, EM_SCROLLCARET, 0, 0);
            InvalidateRect(edit, null(), 1);
            UpdateWindow(edit);
        }
        Ok(result)
    }
    pub unsafe fn refresh_language(&mut self, style: Style) {
        self.applied = None;
        self.sync_style(style);
    }
    pub unsafe fn sync_style(&mut self, style: Style) {
        self.style = style;
        let key = (style.theme, style.frost, style.opacity());
        if self.applied == Some(key) {
            return;
        }
        if self.applied.map(|k| k.1) != Some(style.frost) {
            if let Some(glass) = &self.glass {
                let mut r = RECT::default();
                GetClientRect(self.h, &mut r);
                let radius = 15. * GetDpiForWindow(self.h) as f32 / 96.;
                if glass
                    .frame(
                        self.h,
                        style.frost,
                        r.right as f32,
                        r.bottom as f32,
                        0.,
                        radius,
                    )
                    .is_err()
                {
                    self.glass = None;
                }
            }
        }
        SetWindowLongPtrW(
            GetParent(self.edit),
            GWLP_USERDATA,
            match style.theme {
                Theme::White => 0,
                Theme::Black => 1,
                Theme::Purple => 2,
            },
        );
        self.paint(style);
        self.applied = Some(key);
    }
    unsafe fn paint(&mut self, style: Style) {
        let mut r = RECT::default();
        GetClientRect(self.h, &mut r);
        let size = SIZE {
            cx: r.right,
            cy: r.bottom,
        };
        let (bitmap, zones) = manager::note_frame(style, size, self.s, &self.view());
        self.zones = zones;
        SetLayeredWindowAttributes(
            GetParent(self.edit),
            manager::note_colors(style.theme)[0],
            255,
            LWA_COLORKEY | LWA_ALPHA,
        );
        let blend = BLENDFUNCTION {
            BlendOp: 0,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: 1,
        };
        if UpdateLayeredWindow(
            self.layer,
            null_mut(),
            null(),
            &size,
            bitmap.dc,
            &POINT { x: 0, y: 0 },
            0,
            &blend,
            ULW_ALPHA,
        ) == 0
        {
            return;
        }
        SetWindowPos(
            GetParent(self.edit),
            HWND_TOP,
            0,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,
        );
        InvalidateRect(self.edit, null(), 1);
    }
    pub unsafe fn visible(&self, on: bool) {
        ShowWindow(self.h, if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
    }
    pub unsafe fn can_close(&mut self) -> bool {
        if self.save().is_ok() {
            return true;
        }
        self.visible(true);
        alert("备忘录保存失败，已保留编辑窗口。请复制内容后再退出。");
        false
    }
    pub unsafe fn hidden(&self) -> bool {
        IsWindowVisible(self.h) == 0
    }
    fn view(&self) -> View<'_> {
        View {
            book: &self.book,
            list: self.list,
            editing: self.editing,
            offset: self.offset,
            hot: self.hot,
        }
    }
    unsafe fn redraw(&mut self) {
        self.offset = self.offset.min(self.view().max_scroll());
        self.paint(self.style);
    }
    unsafe fn layout(&self) {
        let card = GetParent(self.edit);
        if self.list {
            ShowWindow(card, SW_HIDE);
            return;
        }
        let (w, h) = (self.book.width, self.book.height);
        let (y, width, height) = if self.book.note().checklist {
            (h - 85, w - 106, 26)
        } else {
            (60, w - 40, h - 118)
        };
        let px = |v: i32| (v as f32 * self.s).round() as i32;
        SetWindowPos(
            card,
            HWND_TOP,
            px(20),
            px(y),
            px(width),
            px(height),
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        SetWindowPos(
            self.edit,
            null_mut(),
            0,
            0,
            px(width),
            px(height),
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    unsafe fn load_editor(&mut self) {
        self.layout();
        if self.list {
            SetFocus(self.h);
            return;
        }
        let note = self.book.note();
        let text = if note.checklist {
            self.editing
                .map_or(note.draft.as_str(), |i| note.tasks[i].text.as_str())
        } else {
            &note.body
        };
        if SetWindowTextW(self.edit, w(text).as_ptr()) == 0 {
            alert("无法载入内容");
            return;
        }
        SendMessageW(self.edit, EM_SETMODIFY, 0, 0);
        let end = GetWindowTextLengthW(self.edit);
        SendMessageW(self.edit, EM_SETSEL, end as usize, end as isize);
        SetFocus(self.edit);
        SendMessageW(self.edit, EM_SCROLLCARET, 0, 0);
    }
    unsafe fn save(&mut self) -> io::Result<()> {
        KillTimer(self.h, SAVE);
        if !self.list && SendMessageW(self.edit, EM_GETMODIFY, 0, 0) != 0 {
            let len = GetWindowTextLengthW(self.edit);
            let mut buf = vec![0u16; len as usize + 1];
            let n = GetWindowTextW(self.edit, buf.as_mut_ptr(), len + 1);
            if n != len {
                return Err(io::Error::other("读取失败"));
            }
            let value = String::from_utf16_lossy(&buf[..n as usize]);
            let note = self.book.active();
            if !note.checklist {
                note.body = value;
            } else if let Some(i) = self.editing {
                note.tasks[i].text = value;
            } else {
                note.draft = value;
            }
            self.dirty = true;
        }
        if self.dirty {
            self.book.store(&self.file)?;
            self.dirty = false;
            SendMessageW(self.edit, EM_SETMODIFY, 0, 0);
        }
        Ok(())
    }
    unsafe fn action(&mut self, id: Hit) {
        use Hit::*;
        if !self.can_close() {
            return;
        }
        let mut reload = true;
        match id {
            Close => {
                self.visible(false);
                return;
            }
            Resize => return,
            Top => {
                let pin = !self.book.top;
                if SetWindowPos(
                    self.h,
                    if pin { HWND_TOPMOST } else { HWND_NOTOPMOST },
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                ) == 0
                {
                    return;
                }
                self.book.top = pin;
                reload = false;
            }
            List => {
                self.list = !self.list;
                self.offset = 0;
                self.editing = None;
            }
            New => {
                self.book.insert();
                self.list = false;
                self.offset = 0;
                self.editing = None;
            }
            Open(i) => {
                self.book.current = i;
                self.list = false;
                self.offset = 0;
                self.editing = None;
            }
            Pin(i) => {
                self.book.notes[i].pinned = !self.book.notes[i].pinned;
                self.offset = 0;
            }
            Delete(i) | Remove(i) => {
                let prompt = if matches!(id, Delete(_)) {
                    pick(
                        "删除这篇笔记和它的清单？",
                        "Delete this note and its tasks?",
                    )
                } else {
                    pick("删除这条待办？", "Delete this task?")
                };
                if MessageBoxW(
                    self.h,
                    w(prompt).as_ptr(),
                    w("WaverDock").as_ptr(),
                    MB_YESNO | MB_DEFBUTTON2,
                ) != IDYES
                {
                    return;
                }
                if matches!(id, Delete(_)) {
                    self.book.delete(i);
                } else {
                    self.book.active().tasks.remove(i);
                    self.editing = None;
                }
            }
            Body | Tasks => {
                self.book.active().checklist = id == Tasks;
                self.offset = 0;
                self.editing = None;
            }
            Check(i) => {
                let task = &mut self.book.active().tasks[i];
                task.done = !task.done;
                reload = false;
            }
            Edit(i) => {
                self.editing = Some(i);
            }
            Submit => {
                if self.editing.take().is_none() {
                    let note = self.book.active();
                    if note.draft.trim().is_empty() {
                        SetFocus(self.edit);
                        return;
                    }
                    let draft = std::mem::take(&mut note.draft);
                    note.tasks
                        .extend(
                            draft
                                .lines()
                                .map(str::trim)
                                .filter(|t| !t.is_empty())
                                .map(|t| Task {
                                    text: t.to_owned(),
                                    done: false,
                                }),
                        );
                    self.offset = self.view().max_scroll();
                }
            }
        }
        self.hot = None;
        if reload {
            self.load_editor();
        }
        self.dirty = true;
        self.can_close();
        self.redraw();
    }
    unsafe fn resize(&mut self, width: i32, height: i32) {
        let (width, height) = (width.clamp(WIDTH, 1600), height.clamp(HEIGHT, 1200));
        if (self.book.width, self.book.height) == (width, height) {
            return;
        }
        let px = |v: i32| (v as f32 * self.s).round() as i32;
        if SetWindowPos(
            self.h,
            null_mut(),
            0,
            0,
            px(width),
            px(height),
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        ) == 0
        {
            return;
        }
        self.book.width = width;
        self.book.height = height;
        let region = CreateRoundRectRgn(0, 0, px(width) + 1, px(height) + 1, px(30), px(30));
        if SetWindowRgn(self.h, region, 1) == 0 {
            DeleteObject(region);
        }
        self.layout();
        self.applied = None;
        self.sync_style(self.style);
        self.dirty = true;
        SetTimer(self.h, SAVE, 350, None);
    }
    unsafe fn handle_ui(&mut self, msg: &MSG) -> bool {
        if msg.hwnd != self.h && msg.hwnd != self.edit && msg.hwnd != GetParent(self.edit) {
            return false;
        }
        if msg.message == WM_KEYDOWN {
            if GetKeyState(17) < 0 {
                match msg.wParam {
                    78 => {
                        self.action(Hit::New);
                        return true;
                    }
                    76 => {
                        self.action(Hit::List);
                        return true;
                    }
                    _ => {}
                }
            }
            if msg.wParam == 27 && self.editing.is_some() {
                self.action(Hit::Submit);
                return true;
            }
            if msg.wParam == 27 && self.list {
                self.action(Hit::List);
                return true;
            }
            if msg.wParam == 13 && !self.list && self.book.note().checklist {
                self.action(Hit::Submit);
                return true;
            }
        }
        if msg.message == WM_MOUSEWHEEL && (self.list || self.book.note().checklist) {
            let old = self.offset;
            let steps = (msg.wParam >> 16) as i16;
            self.offset = if steps > 0 {
                old.saturating_sub(2)
            } else {
                (old + 2).min(self.view().max_scroll())
            };
            if old != self.offset {
                self.hot = None;
                self.redraw();
            }
            return true;
        }
        if msg.hwnd != self.h {
            return false;
        }
        if msg.message == 0x02a3 && self.hot.take().is_some() {
            self.redraw();
            return true;
        }
        if !matches!(msg.message, WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP) {
            return false;
        }
        let x = (msg.lParam as i16 as f32 / self.s).round() as i32;
        let y = ((msg.lParam >> 16) as i16 as f32 / self.s).round() as i32;
        if let Some((sx, sy, w, h)) = self.resizing {
            if GetCapture() != self.h {
                self.resizing = None;
            } else {
                self.resize(w + x - sx, h + y - sy);
                if msg.message == WM_LBUTTONUP {
                    self.resizing = None;
                    ReleaseCapture();
                }
                SetCursor(LoadCursorW(null_mut(), IDC_SIZENWSE));
                return true;
            }
        }
        let hit_at = |zones: &[Zone]| {
            zones
                .iter()
                .rev()
                .find(|&&(l, t, w, h, _)| x >= l && x < l + w && y >= t && y < t + h)
                .map(|z| z.4)
        };
        let hit = hit_at(&self.zones);
        if msg.message == WM_MOUSEMOVE {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
                TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
            };
            if hit != self.hot {
                self.hot = hit;
                self.redraw();
                // A pointer may enter directly over a newly revealed row action.
                let revealed = hit_at(&self.zones);
                if revealed != hit {
                    self.hot = revealed;
                    self.redraw();
                }
                let mut args = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: self.h,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut args);
            }
            if let Some(id) = hit {
                SetCursor(LoadCursorW(
                    null_mut(),
                    if id == Hit::Resize {
                        IDC_SIZENWSE
                    } else {
                        IDC_HAND
                    },
                ));
                return true;
            }
        }
        if msg.message == WM_LBUTTONDOWN {
            if let Some(id) = hit {
                if id == Hit::Resize {
                    self.resizing = Some((x, y, self.book.width, self.book.height));
                    SetCapture(self.h);
                } else {
                    self.action(id);
                }
                return true;
            }
        }
        false
    }

    pub unsafe fn event(&mut self, msg: &MSG) -> bool {
        if self.handle_ui(msg) {
            return true;
        }
        if msg.hwnd == self.h && msg.message == WM_TIMER && msg.wParam == 78 {
            KillTimer(self.h, 78);
            if self.applied.is_some_and(|k| k.1) && !self.hidden() {
                if let Some(glass) = &self.glass {
                    let mut r = RECT::default();
                    GetClientRect(self.h, &mut r);
                    let _ = glass.frame(
                        self.h,
                        true,
                        r.right as f32,
                        r.bottom as f32,
                        0.,
                        15. * GetDpiForWindow(self.h) as f32 / 96.,
                    );
                }
            }
            return true;
        }
        if msg.hwnd == self.h && msg.message == WM_TIMER && msg.wParam == SAVE {
            if self.save().is_err() {
                alert("备忘录保存失败，请复制内容后再关闭。");
            }
            return true;
        }
        if msg.hwnd == self.edit && msg.message == WM_KEYDOWN {
            match msg.wParam {
                27 => {
                    ShowWindow(self.h, SW_HIDE);
                    return true;
                }
                65 if GetKeyState(17) < 0 => {
                    SendMessageW(self.edit, EM_SETSEL, 0, -1);
                    return true;
                }
                83 if GetKeyState(17) < 0 => {
                    if self.save().is_err() {
                        alert("备忘录保存失败。");
                    }
                    return true;
                }
                _ => {}
            }
        }
        false
    }
}
impl Drop for Memo {
    fn drop(&mut self) {
        unsafe {
            if self.save().is_err() {
                alert("备忘录未能保存，请检查本地存储空间。");
            }
            self.glass.take();
            DestroyWindow(self.h);
            DeleteObject(self.font);
        }
    }
}

#[test]
fn memo_persistence() {
    let path = std::env::temp_dir().join(format!("waverdock-memo-{}.txt", std::process::id()));
    write_note(&path, "第一行").unwrap();
    write_note(&path, "中文\r\n第二行 🌊").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "中文\r\n第二行 🌊");
    fs::remove_file(path).unwrap();
}

#[test]
fn memo_editor_reopens() {
    unsafe {
        let dir = std::env::temp_dir().join(format!("memo-edit-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("memo.txt");
        let gui = Manager::new(
            RECT {
                left: 0,
                top: 0,
                right: 1200,
                bottom: 850,
            },
            true,
        );
        let open = || {
            Memo::create(
                null_mut(),
                POINT { x: 400, y: 500 },
                RECT {
                    left: 0,
                    top: 0,
                    right: 1200,
                    bottom: 850,
                },
                Style {
                    theme: Theme::Black,
                    ..Default::default()
                },
                gui.glass.as_ref(),
                path.clone(),
            )
            .unwrap()
        };
        let mut note = open();
        let sample = "明天见 🌊\r\n带上电脑";
        SendMessageW(
            note.edit,
            windows_sys::Win32::UI::Controls::EM_REPLACESEL,
            1,
            w(sample).as_ptr() as isize,
        );
        for theme in [Theme::Purple, Theme::White, Theme::Black] {
            let style = Style {
                theme,
                frost: theme != Theme::White,
                transparency: 60,
                ..Default::default()
            };
            note.sync_style(style);
            assert_eq!(note.glass.is_some(), gui.glass.is_some());
            let mut alpha = 0;
            let mut key = 0;
            let mut flags = 0;
            assert_ne!(
                GetLayeredWindowAttributes(GetParent(note.edit), &mut key, &mut alpha, &mut flags),
                0
            );
            assert_eq!(alpha, 255);
            assert_ne!(flags & LWA_COLORKEY, 0);
            assert_eq!(key, manager::note_colors(theme)[0]);
            assert!(note.applied == Some((theme, style.frost, style.opacity())));
            let b = manager::note_frame(
                style,
                SIZE {
                    cx: WIDTH,
                    cy: HEIGHT,
                },
                1.,
                &note.view(),
            )
            .0;
            let alpha_at = |x: usize, y: usize| *b.data.add((y * WIDTH as usize + x) * 4 + 3);
            assert_eq!(alpha_at(141, 25), if style.frost { 102 } else { 255 });
            assert_eq!(alpha_at(141, 80), alpha_at(141, 25));
            // Label glyphs are antialiased. Inspect the title band, not one scanline.
            assert!((16..35).any(|y| (20..112).any(|x| alpha_at(x, y) > 220)));
            assert_ne!(SendMessageW(note.edit, EM_GETMODIFY, 0, 0), 0);
        }
        assert!(note.can_close());
        drop(note);
        let reopened = open();
        let mut buf = [0u16; 100];
        let count = GetWindowTextW(reopened.edit, buf.as_mut_ptr(), 100);
        assert_eq!(String::from_utf16_lossy(&buf[..count as usize]), sample);
        let mut reopened = reopened;
        reopened.action(Hit::List);
        reopened.action(Hit::Pin(0));
        reopened.action(Hit::New);
        reopened.action(Hit::Tasks);
        SendMessageW(
            reopened.edit,
            windows_sys::Win32::UI::Controls::EM_REPLACESEL,
            1,
            w("整理应用文件夹\r\n测试截图快捷键\r\n准备更新说明").as_ptr() as isize,
        );
        reopened.action(Hit::Submit);
        reopened.action(Hit::Check(0));
        assert_eq!(reopened.book.note().progress(), "1/3");
        reopened.action(Hit::Top);
        reopened.resize(432, 344);
        assert!(!reopened.book.top);
        assert_eq!(reopened.book.order(), vec![1, 0]);
        for (list, hot, expected) in [
            (false, None, None),
            (true, None, None),
            (false, Some(Hit::Check(1)), Some(Hit::Remove(1))),
            (false, Some(Hit::Remove(1)), Some(Hit::Remove(1))),
            (true, Some(Hit::Open(0)), Some(Hit::Delete(0))),
            (true, Some(Hit::Pin(1)), Some(Hit::Delete(1))),
        ] {
            reopened.list = list;
            reopened.hot = hot;
            reopened.redraw();
            let deletes: Vec<_> = reopened
                .zones
                .iter()
                .map(|z| z.4)
                .filter(|id| matches!(id, Hit::Delete(_) | Hit::Remove(_)))
                .collect();
            assert_eq!(deletes, expected.into_iter().collect::<Vec<_>>());
            assert!(reopened.zones.iter().any(|z| z.4 == Hit::Top));
        }
        if let Some(root) = std::env::var_os("WAVER_NOTE_PREVIEW") {
            for (list, hot, file) in [
                (false, None, "tasks.png"),
                (true, None, "notes.png"),
                (false, Some(Hit::Remove(1)), "tasks-hover.png"),
                (true, Some(Hit::Open(0)), "notes-hover.png"),
            ] {
                reopened.list = list;
                reopened.hot = hot;
                reopened.book.top = hot.is_some();
                let size = SIZE { cx: 432, cy: 344 };
                let b = manager::note_frame(reopened.style, size, 1., &reopened.view()).0;
                let mut p = Pixmap::new(432, 344).unwrap();
                copy_nonoverlapping(b.data, p.data_mut().as_mut_ptr(), 432 * 344 * 4);
                for px in p.data_mut().chunks_exact_mut(4) {
                    px.swap(0, 2);
                }
                p.save_png(PathBuf::from(&root).join(file)).unwrap();
            }
        }
        drop(reopened);
        let again = open();
        assert_eq!(again.book.width, 432);
        assert_eq!(again.book.height, 344);
        assert_eq!(again.book.note().progress(), "1/3");
        assert_eq!(again.book.notes[1].body, sample);
        drop(again);
        fs::remove_file(path.with_extension("json")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
