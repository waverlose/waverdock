use super::*;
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
            if GetWindowRect(edit, &mut rect) != 0 && PtInRect(&rect, pt) != 0 {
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
            let x = b as i16 as i32;
            let y = (b >> 16) as i16 as i32;
            if y < px(48) && x >= px(WIDTH - 68) {
                ShowWindow(h, SW_HIDE);
            } else if y < px(48) {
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
        owner: HWND,
        anchor: POINT,
        work: RECT,
        style: Style,
        source: Option<&Frost>,
        file: PathBuf,
    ) -> io::Result<Self> {
        let text = match fs::read_to_string(&file) {
            Ok(s) => s,
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e),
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
        let (width, height) = (px(WIDTH), px(HEIGHT));
        let x = (anchor.x - width / 2).clamp(work.left, work.left.max(work.right - width));
        let above = anchor.y - height - px(46);
        let y = if above >= work.top {
            above
        } else {
            anchor.y + px(46)
        }
        .clamp(work.top, work.top.max(work.bottom - height));
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
            host.as_ptr(),
            w("WaverDock · 备忘录").as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            x,
            y,
            width,
            height,
            owner,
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
        };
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
        let mut r = RECT::default();
        GetClientRect(self.h, &mut r);
        let size = SIZE {
            cx: r.right,
            cy: r.bottom,
        };
        let bitmap = manager::note_frame(style, size, r.right as f32 / WIDTH as f32);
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
        self.applied = Some(key);
    }
    pub unsafe fn visible(&self, on: bool) {
        ShowWindow(self.h, if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
    }
    pub unsafe fn can_close(&self) -> bool {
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
    unsafe fn save(&self) -> io::Result<()> {
        KillTimer(self.h, SAVE);
        if SendMessageW(self.edit, EM_GETMODIFY, 0, 0) == 0 {
            return Ok(());
        }
        let len = GetWindowTextLengthW(self.edit);
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(self.edit, buf.as_mut_ptr(), len + 1);
        if n == 0 && len != 0 {
            return Err(io::Error::other("读取失败"));
        }
        write_note(&self.file, &String::from_utf16_lossy(&buf[..n as usize]))?;
        SendMessageW(self.edit, EM_SETMODIFY, 0, 0);
        Ok(())
    }
    pub unsafe fn event(&self, msg: &MSG) -> bool {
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
            );
            let alpha_at = |x: usize, y: usize| *b.data.add((y * WIDTH as usize + x) * 4 + 3);
            assert_eq!(alpha_at(172, 25), if style.frost { 102 } else { 255 });
            assert_eq!(alpha_at(172, 80), alpha_at(172, 25));
            assert!((20..82).any(|x| alpha_at(x, 26) == 255));
            assert_ne!(SendMessageW(note.edit, EM_GETMODIFY, 0, 0), 0);
        }
        assert!(note.can_close());
        drop(note);
        let reopened = open();
        let mut buf = [0u16; 100];
        let count = GetWindowTextW(reopened.edit, buf.as_mut_ptr(), 100);
        assert_eq!(String::from_utf16_lossy(&buf[..count as usize]), sample);
        drop(reopened);
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
