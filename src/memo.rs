use super::*;
#[path = "notebook.rs"]
mod notebook;

use notebook::{Book, Task};
pub(crate) use notebook::{Hit, View, Zone};
use std::{fs, io, path::Path};
use windows_sys::Win32::UI::{
    Controls::{EM_GETMODIFY, EM_SCROLLCARET, EM_SETLIMITTEXT, EM_SETMODIFY, EM_SETSEL},
    Input::KeyboardAndMouse::{GetKeyState, SetFocus},
};

const SAVE: usize = 1;
const SEARCH: usize = 3;
const CONFIRM: usize = 2;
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
        // A binary window region cuts through the alpha fringe of the layered frame.
        // Keep the backdrop's own clip and reject only the transparent corner hits.
        WM_NCHITTEST if data != 0 && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CHILD == 0 => {
            let mut rect = RECT::default();
            GetWindowRect(h, &mut rect);
            let x = b as i16 as i32;
            let y = (b >> 16) as i16 as i32;
            let radius = px(manager::FRAME_RADIUS);
            let dx = (radius - (x - rect.left).min(rect.right - 1 - x)).max(0);
            let dy = (radius - (y - rect.top).min(rect.bottom - 1 - y)).max(0);
            if dx * dx + dy * dy > radius * radius {
                HTTRANSPARENT as isize
            } else {
                HTCLIENT as isize
            }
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
            if a & 0xffff == SEARCH {
                SetTimer(GetParent(h), SEARCH, 40, None);
            } else {
                SetTimer(GetParent(h), SAVE, 350, None);
            }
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
    search: HWND,
    results: Option<Vec<usize>>,
    renaming: Option<(usize, Option<u32>)>,
    saved_query: String,
    font: HFONT,
    file: PathBuf,
    book: Book,
    style: Style,
    s: f32,
    list: bool,
    offset: usize,
    editing: Option<usize>,
    hot: Option<Hit>,
    confirming: Option<Hit>,
    zones: Vec<Zone>,
    resizing: Option<(i32, i32, i32, i32)>,
    dirty: bool,
    motion: manager::NoteMotion,
    frame: Option<(Bitmap, SIZE)>,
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
        let list = !book.todo.checklist
            && book
                .notes
                .iter()
                .any(|n| !n.body.is_empty() || !n.name.is_empty());
        let text = if book.todo.checklist {
            book.todo.draft.clone()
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
        let search = CreateWindowExW(
            0,
            w("EDIT").as_ptr(),
            null(),
            WS_CHILD | ES_AUTOHSCROLL as u32,
            0,
            0,
            1,
            1,
            card,
            SEARCH as HMENU,
            wc.hInstance,
            null(),
        );
        if search.is_null() {
            let e = io::Error::last_os_error();
            DestroyWindow(h);
            return Err(e);
        }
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
            search,
            results: None,
            renaming: None,
            saved_query: String::new(),
            font,
            file,
            book,
            style,
            s,
            list,
            motion: Default::default(),
            frame: None,
            offset: 0,
            editing: None,
            hot: None,
            confirming: None,
            zones: vec![],
            resizing: None,
            dirty: false,
        };
        SendMessageW(search, WM_SETFONT, font as usize, 0);
        SendMessageW(search, EM_SETLIMITTEXT, 256, 0);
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
            SetFocus(if list { search } else { edit });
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
                let radius = manager::FRAME_RADIUS as f32 * self.s;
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
        SetLayeredWindowAttributes(
            GetParent(self.edit),
            manager::note_colors(style.theme)[0],
            255,
            LWA_COLORKEY | LWA_ALPHA,
        );
        self.paint(style);
        InvalidateRect(if self.list { self.search } else { self.edit }, null(), 1);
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
        self.frame = Some((bitmap, size));
        self.present();
    }
    unsafe fn present(&self) {
        let Some((bitmap, size)) = &self.frame else {
            return;
        };
        let blend = BLENDFUNCTION {
            BlendOp: 0,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: 1,
        };
        UpdateLayeredWindow(
            self.layer,
            null_mut(),
            null(),
            size,
            bitmap.dc,
            &POINT { x: 0, y: 0 },
            0,
            &blend,
            ULW_ALPHA,
        );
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
            mark: self.motion.mark(self.book.todo.checklist),
            list: self.list,
            renaming: self.renaming,
            results: self.results.as_deref(),
            editing: self.editing,
            offset: self.offset,
            hot: self.hot,
            confirming: self.confirming,
        }
    }
    unsafe fn redraw(&mut self) {
        self.offset = self.offset.min(self.view().max_scroll());
        self.paint(self.style);
    }
    unsafe fn layout(&self) {
        let card = GetParent(self.edit);
        let (w, h) = (self.book.width, self.book.height);
        let (x, y, width, height) = if self.list {
            if self.renaming.is_some() {
                (80, 60, w - 132, 23)
            } else {
                (46, 60, w - 98, 23)
            }
        } else if self.book.todo.checklist {
            (20, h - 43, w - 106, 26)
        } else {
            (20, 60, w - 40, h - 118)
        };
        let (active, other) = if self.list {
            (self.search, self.edit)
        } else {
            (self.edit, self.search)
        };
        SetWindowLongPtrW(self.h, GWLP_USERDATA, active as isize);
        ShowWindow(other, SW_HIDE);
        let px = |v: i32| (v as f32 * self.s).round() as i32;
        SetWindowPos(
            card,
            HWND_TOP,
            px(x),
            px(y),
            px(width),
            px(height),
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        SetWindowPos(
            active,
            null_mut(),
            0,
            0,
            px(width),
            px(height),
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
    unsafe fn field_text(&self) -> String {
        let mut buf = [0u16; 257];
        let n = GetWindowTextW(self.search, buf.as_mut_ptr(), 257);
        String::from_utf16_lossy(&buf[..n as usize])
    }
    unsafe fn filter_notes(&mut self) {
        KillTimer(self.h, SEARCH);
        let text = self.field_text();
        self.results = (!text.is_empty()).then(|| self.book.search(&text));
    }
    unsafe fn load_editor(&mut self) {
        self.layout();
        if self.list {
            self.filter_notes();
            SetFocus(self.search);
            return;
        }
        let note = if self.book.todo.checklist {
            &self.book.todo
        } else {
            self.book.note()
        };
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
    unsafe fn capture(&mut self) -> io::Result<()> {
        if !self.list && SendMessageW(self.edit, EM_GETMODIFY, 0, 0) != 0 {
            let len = GetWindowTextLengthW(self.edit);
            let mut buf = vec![0u16; len as usize + 1];
            let n = GetWindowTextW(self.edit, buf.as_mut_ptr(), len + 1);
            if n != len {
                return Err(io::Error::other("读取失败"));
            }
            let value = String::from_utf16_lossy(&buf[..n as usize]);
            if !self.book.todo.checklist {
                let n = self.book.active();
                n.body = value;
                n.modified = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64;
            } else if let Some(i) = self.editing {
                self.book.todo.tasks[i].text = value;
            } else {
                self.book.todo.draft = value;
            }
            self.dirty = true;
            SendMessageW(self.edit, EM_SETMODIFY, 0, 0);
        }
        Ok(())
    }
    unsafe fn save(&mut self) -> io::Result<()> {
        KillTimer(self.h, SAVE);
        self.capture()?;
        if self.dirty {
            self.book.store(&self.file)?;
            self.dirty = false;
            SendMessageW(self.edit, EM_SETMODIFY, 0, 0);
        }
        Ok(())
    }
    unsafe fn cancel_confirm(&mut self) -> bool {
        if self.confirming.take().is_none() {
            return false;
        }
        KillTimer(self.h, CONFIRM);
        true
    }
    unsafe fn action(&mut self, id: Hit) {
        use Hit::*;
        if self.renaming.is_some()
            && !matches!(
                id,
                Search | Shade(_) | Custom | Accept | Cancel | Resize | Top
            )
        {
            self.action(Accept);
            if id == Body {
                return;
            }
        }
        let confirmed = self.confirming == Some(id);
        self.cancel_confirm();
        if matches!(id, Delete(_) | Remove(_)) && !confirmed {
            self.hot = Some(id);
            self.confirming = Some(id);
            SetTimer(self.h, CONFIRM, 3000, None);
            self.redraw();
            return;
        }
        if self.capture().is_err() {
            alert("读取失败");
            return;
        }
        let was_tasks = self.book.todo.checklist;
        let mut reload = true;
        match id {
            Close => {
                if self.can_close() {
                    self.visible(false);
                }
                return;
            }
            Resize => return,
            Grid(grid) => {
                let first = self.offset * self.view().columns();
                self.book.grid = grid;
                self.offset = first / self.view().columns();
                reload = false;
            }
            Rename(i) => {
                self.saved_query = self.field_text();
                let note = &self.book.notes[i];
                self.renaming = Some((i, note.tint));
                self.layout();
                let name = if note.name.is_empty() && !note.body.trim().is_empty() {
                    note.title()
                } else {
                    &note.name
                };
                SetWindowTextW(self.search, w(name).as_ptr());
                SetFocus(self.search);
                SendMessageW(self.search, EM_SETSEL, 0, -1);
                self.hot = None;
                self.redraw();
                return;
            }
            Shade(tint) => {
                if let Some((_, color)) = &mut self.renaming {
                    *color = tint;
                }
                self.redraw();
                return;
            }
            Custom => {
                use windows_sys::Win32::UI::Controls::Dialogs::*;
                let Some((_, tint)) = self.renaming else {
                    return;
                };
                let mut colors = [0xffffffu32; 16];
                let mut dialog: CHOOSECOLORW = zeroed();
                dialog.lStructSize = size_of::<CHOOSECOLORW>() as _;
                dialog.hwndOwner = self.h;
                dialog.lpCustColors = colors.as_mut_ptr();
                dialog.Flags = CC_RGBINIT | CC_FULLOPEN;
                dialog.rgbResult = tint.unwrap_or(0x65a6e6).swap_bytes() >> 8;
                if ChooseColorW(&mut dialog) != 0 {
                    self.action(Shade(Some(dialog.rgbResult.swap_bytes() >> 8)));
                }
                return;
            }
            Accept | Cancel => {
                let Some((i, tint)) = self.renaming.take() else {
                    return;
                };
                if id == Accept {
                    let name = self.field_text();
                    self.book.notes[i].name = name.trim().to_owned();
                    self.book.notes[i].tint = tint;
                    self.dirty = true;
                    SetTimer(self.h, SAVE, 350, None);
                }
                self.layout();
                SetWindowTextW(self.search, w(&self.saved_query).as_ptr());
                self.filter_notes();
                self.hot = None;
                self.redraw();
                return;
            }
            Search | Clear => {
                if id == Clear {
                    SetWindowTextW(self.search, w("").as_ptr());
                    self.filter_notes();
                    self.offset = 0;
                    self.redraw();
                }
                SetFocus(self.search);
                return;
            }
            Fold => {
                self.book.collapsed = !self.book.collapsed;
                if self.book.collapsed && self.editing.is_some_and(|i| self.book.todo.tasks[i].done)
                {
                    self.editing = None;
                } else {
                    reload = false;
                }
            }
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
                self.book.todo.checklist = false;
                self.offset = 0;
                self.editing = None;
            }
            New => {
                SetWindowTextW(self.search, w("").as_ptr());
                self.results = None;
                self.book.todo.checklist = false;
                if !self.book.note().body.is_empty() || !self.book.note().name.is_empty() {
                    self.book.insert();
                }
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
                if matches!(id, Delete(_)) {
                    self.book.delete(i);
                } else {
                    self.book.todo.tasks.remove(i);
                    self.editing = None;
                }
            }
            Body | Tasks => {
                if (id == Tasks && was_tasks) || (id == Body && self.list) {
                    return;
                }
                self.list = id == Body;
                self.book.todo.checklist = id == Tasks;
                self.offset = 0;
                self.editing = None;
            }
            Check(i) => {
                let task = &mut self.book.todo.tasks[i];
                task.done = !task.done;
                if task.done && self.book.collapsed && self.editing == Some(i) {
                    self.editing = None;
                } else {
                    reload = false;
                }
                if !task.done {
                    if let Some(pos) = self.book.task_rows().position(|item| item == Some(i)) {
                        self.offset = self.offset.min(pos);
                    }
                }
            }
            Edit(i) => {
                self.editing = Some(i);
            }
            Submit => {
                if self.editing.take().is_none() {
                    let note = &mut self.book.todo;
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
                    self.offset = note
                        .tasks
                        .iter()
                        .filter(|t| !t.done)
                        .count()
                        .saturating_sub(self.view().rows());
                }
            }
        }
        if was_tasks != self.book.todo.checklist {
            self.motion
                .switch(self.h, was_tasks, self.style.effects && !self.hidden());
        }
        self.hot = None;
        if reload {
            self.load_editor();
        }
        self.dirty = true;
        SetTimer(self.h, SAVE, 350, None);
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
        self.layout();
        self.applied = None;
        self.sync_style(self.style);
        self.dirty = true;
        SetTimer(self.h, SAVE, 350, None);
    }
    unsafe fn handle_ui(&mut self, msg: &MSG) -> bool {
        if msg.hwnd != self.h
            && msg.hwnd != self.edit
            && msg.hwnd != self.search
            && msg.hwnd != GetParent(self.edit)
        {
            return false;
        }
        if msg.hwnd == self.h && msg.message == WM_TIMER && msg.wParam == SEARCH {
            KillTimer(self.h, SEARCH);
            if self.list && self.renaming.is_none() {
                self.cancel_confirm();
                self.hot = None;
                self.offset = 0;
                self.filter_notes();
                self.redraw();
            }
            return true;
        }
        if msg.hwnd == self.h && msg.message == manager::NAV_FRAME {
            self.motion.tick(self.style.effects && !self.hidden());
            if let Some((bitmap, size)) = &self.frame {
                manager::patch_tabs(self.style, self.s, &self.view(), bitmap, *size);
                self.present();
            }
            return true;
        }
        if msg.hwnd == self.h && msg.message == WM_TIMER && msg.wParam == CONFIRM {
            if self.cancel_confirm() {
                self.redraw();
            }
            return true;
        }
        if self.confirming.is_some()
            && (matches!(msg.message, WM_KEYDOWN | WM_MOUSEWHEEL | WM_RBUTTONDOWN)
                || (msg.hwnd != self.h && matches!(msg.message, WM_MOUSEMOVE | WM_LBUTTONDOWN)))
        {
            self.cancel_confirm();
            self.redraw();
            if msg.message == WM_KEYDOWN && msg.wParam == 27 {
                return true;
            }
        }
        if msg.message == WM_KEYDOWN {
            if self.renaming.is_some() {
                if matches!(msg.wParam, 13 | 27) || (msg.wParam == 83 && GetKeyState(17) < 0) {
                    self.action(if msg.wParam == 27 {
                        Hit::Cancel
                    } else {
                        Hit::Accept
                    });
                    return true;
                }
                if msg.wParam == 70 && GetKeyState(17) < 0 {
                    self.action(Hit::Accept);
                }
            }
            if GetKeyState(17) < 0 {
                match msg.wParam {
                    70 => {
                        if !self.list {
                            self.action(Hit::Body);
                        }
                        if self.list {
                            SetFocus(self.search);
                            SendMessageW(self.search, EM_SETSEL, 0, -1);
                        }
                        return true;
                    }
                    65 if self.list => {
                        SendMessageW(self.search, EM_SETSEL, 0, -1);
                        return true;
                    }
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
            if msg.wParam == 13 && self.list {
                self.filter_notes();
                let first = match &self.results {
                    Some(ids) => ids.first().copied(),
                    None => self.book.order().first().copied(),
                };
                if let Some(i) = first {
                    self.action(Hit::Open(i));
                } else {
                    self.redraw();
                }
                return true;
            }
            if msg.wParam == 27 && self.list {
                self.action(if GetWindowTextLengthW(self.search) > 0 {
                    Hit::Clear
                } else {
                    Hit::Close
                });
                return true;
            }
            if msg.wParam == 13 && !self.list && self.book.todo.checklist {
                self.action(Hit::Submit);
                return true;
            }
        }
        if msg.message == WM_MOUSEWHEEL && (self.list || self.book.todo.checklist) {
            if self.renaming.is_some() {
                return true;
            }
            let old = self.offset;
            let steps = (msg.wParam >> 16) as i16;
            let step = if self.list { 1 } else { 2 };
            self.offset = if steps > 0 {
                old.saturating_sub(step)
            } else {
                (old + step).min(self.view().max_scroll())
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
            self.cancel_confirm();
            self.redraw();
            return true;
        }
        if !matches!(
            msg.message,
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_MOUSEMOVE | WM_LBUTTONUP
        ) {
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
        let mut hit = hit_at(&self.zones);
        // Resolve a newly revealed control on the first pass, before painting.
        if msg.message == WM_MOUSEMOVE {
            if let Some(row @ (Hit::Open(_) | Hit::Edit(_))) = hit {
                if let Some(&(left, top, width, height, _)) = self.zones.iter().find(|z| z.4 == row)
                {
                    let dx = left + width + 12 - x;
                    let dy = y
                        - top
                        - if self.list && self.book.grid {
                            71
                        } else {
                            height / 2
                        };
                    hit = Some(match row {
                        Hit::Open(i) if (15..=46).contains(&dx) && (-15..15).contains(&dy) => {
                            Hit::Pin(i)
                        }
                        Hit::Open(i) if (48..=77).contains(&dx) && (-15..15).contains(&dy) => {
                            Hit::Delete(i)
                        }
                        Hit::Open(i) if (78..=107).contains(&dx) && (-15..15).contains(&dy) => {
                            Hit::Rename(i)
                        }
                        Hit::Edit(i) if (15..=66).contains(&dx) && (-14..14).contains(&dy) => {
                            Hit::Remove(i)
                        }
                        _ => row,
                    });
                }
            }
        }
        if msg.message == WM_MOUSEMOVE {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
                TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
            };
            if hit != self.hot {
                self.cancel_confirm();
                self.hot = hit;
                self.redraw();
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
        if msg.message == WM_LBUTTONDBLCLK && self.confirming.is_some() {
            if hit == self.confirming {
                self.action(hit.unwrap());
            }
            return true;
        }
        if msg.message == WM_LBUTTONDOWN {
            if self.confirming.is_some() && self.confirming != hit {
                self.cancel_confirm();
                self.redraw();
            }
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
                        manager::FRAME_RADIUS as f32 * self.s,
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
            assert_eq!(alpha_at(168, 25), if style.frost { 102 } else { 255 });
            assert_eq!(alpha_at(141, 80), alpha_at(168, 25));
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
        assert!(reopened.list);
        SetWindowTextW(reopened.search, w("电脑").as_ptr());
        reopened.filter_notes();
        assert_eq!(reopened.results.as_deref(), Some(&[0usize][..]));
        reopened.action(Hit::Clear);
        assert!(reopened.results.is_none());
        reopened.action(Hit::Rename(0));
        SetWindowTextW(reopened.search, w("出行安排").as_ptr());
        reopened.action(Hit::Shade(Some(0x65a6e6)));
        reopened.action(Hit::Accept);
        assert_eq!(reopened.book.search("出行"), vec![0]);
        assert_eq!(reopened.book.note().body, sample);
        reopened.action(Hit::Rename(0));
        reopened.action(Hit::Shade(None));
        reopened.action(Hit::Cancel);
        assert_eq!(reopened.book.note().tint, Some(0x65a6e6));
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
        reopened.action(Hit::Fold);
        assert!(!reopened.zones.iter().any(|z| z.4 == Hit::Check(0)));
        reopened.action(Hit::Fold);
        assert!(reopened.zones.iter().any(|z| z.4 == Hit::Check(0)));
        let (bitmap, size) = reopened.frame.as_ref().unwrap();
        let pixels =
            || std::slice::from_raw_parts(bitmap.data, (size.cx * size.cy * 4) as usize).to_vec();
        let before = pixels();
        let mut view = reopened.view();
        view.mark = (47., 80.);
        manager::patch_tabs(reopened.style, reopened.s, &view, bitmap, *size);
        assert_ne!(pixels() == before, true);
        manager::patch_tabs(reopened.style, reopened.s, &reopened.view(), bitmap, *size);
        assert!(pixels() == before);
        assert_eq!(reopened.book.todo.progress(), "1/3");
        reopened.action(Hit::Body);
        assert!(reopened.list);
        assert_eq!(reopened.book.notes[1].preview(), "明天见 🌊");
        reopened.action(Hit::Open(1));
        reopened.action(Hit::Tasks);
        assert_eq!(reopened.book.todo.progress(), "1/3");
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
            reopened.book.todo.checklist = !list;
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
            let saved_body = std::mem::take(&mut reopened.book.notes[0].body);
            reopened.book.notes[0].body = "周末计划\r\n去书店，顺路买咖啡豆".into();
            for (list, hot, file) in [
                (false, None, "tasks.png"),
                (true, None, "notes.png"),
                (true, None, "grid.png"),
                (true, Some(Hit::Rename(0)), "grid-hover.png"),
                (false, Some(Hit::Remove(1)), "tasks-hover.png"),
                (true, Some(Hit::Open(0)), "notes-hover.png"),
            ] {
                reopened.list = list;
                reopened.book.todo.checklist = !list;
                reopened.hot = hot;
                reopened.book.grid = file.starts_with("grid");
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
            reopened.book.notes[0].body = saved_body;
        }
        reopened.action(Hit::Grid(true));
        reopened.list = false;
        reopened.book.todo.checklist = true;
        drop(reopened);
        let again = open();
        assert!(again.book.grid);
        assert_eq!(again.book.notes[1].name, "出行安排");
        assert_eq!(again.book.width, 432);
        assert_eq!(again.book.height, 344);
        assert_eq!(again.book.todo.progress(), "1/3");
        assert_eq!(again.book.notes[1].body, sample);
        let mut again = again;
        again.action(Hit::Remove(1));
        assert_eq!(again.book.todo.tasks.len(), 3);
        let mut msg: MSG = zeroed();
        msg.hwnd = again.h;
        msg.message = WM_KEYDOWN;
        msg.wParam = 27;
        assert!(again.event(&msg));
        assert_eq!(again.confirming, None);
        again.action(Hit::Remove(1));
        again.action(Hit::Remove(1));
        assert_eq!(again.book.todo.tasks.len(), 2);
        again.action(Hit::List);
        again.action(Hit::Delete(0));
        assert_eq!(again.book.notes.len(), 2);
        msg.message = WM_TIMER;
        msg.wParam = CONFIRM;
        assert!(again.event(&msg));
        assert_eq!(again.confirming, None);
        again.action(Hit::Delete(0));
        msg.message = 0x02a3;
        assert!(again.event(&msg));
        assert_eq!(again.confirming, None);
        again.action(Hit::Delete(0));
        again.action(Hit::Delete(0));
        assert_eq!(again.book.notes.len(), 1);
        assert_eq!(again.book.note().body, sample);
        drop(again);
        fs::remove_file(path.with_extension("json")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
