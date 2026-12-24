#![windows_subsystem = "windows"]
mod apps;
mod audio;
mod custom_icon;
mod dock;
mod flight;
mod history;
mod icons;
mod lang;
mod memo;
mod metrics;
mod shell_drop;
mod shortcuts;
mod tray;
mod update;
mod widgets;
use apps::Folder;
use icons::{icon, AppIcon};
use manager::{Choice, DockMenu, Mode, Shelf};
mod manager;
mod snip;
mod startup;
use manager::{Action, AddMenu, Layout, Manager};
use std::{mem::*, path::PathBuf, ptr::*};
use tiny_skia::{FillRule, FilterQuality, Paint, PathBuilder, Pixmap, PixmapPaint, Transform};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::*,
    UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
};
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn alert(s: &str) {
    MessageBoxW(
        null_mut(),
        w(lang::tr(s)).as_ptr(),
        w("WaverDock").as_ptr(),
        MB_OK,
    );
}
struct Bitmap {
    dc: HDC,
    old: HGDIOBJ,
    bmp: HBITMAP,
    data: *mut u8,
}
impl Bitmap {
    unsafe fn new(x: i32, y: i32) -> Self {
        let dc = CreateCompatibleDC(null_mut());
        let mut info: BITMAPINFO = zeroed();
        let h = &mut info.bmiHeader;
        h.biSize = size_of::<BITMAPINFOHEADER>() as _;
        h.biWidth = x;
        h.biHeight = -y;
        h.biPlanes = 1;
        h.biBitCount = 32;
        let mut p = null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut p, null_mut(), 0);
        assert!(!p.is_null());
        let old = SelectObject(dc, bmp);
        Self {
            dc,
            old,
            bmp,
            data: p.cast(),
        }
    }
}
impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
unsafe fn legacy_icon(path: &str) -> Pixmap {
    let mut f: SHFILEINFOW = zeroed();
    let mut pix = Pixmap::new(48, 48).unwrap();
    let direct = path.to_ascii_lowercase().ends_with(".exe")
        && PrivateExtractIconsW(w(path).as_ptr(), 0, 48, 48, &mut f.hIcon, null_mut(), 1, 0) == 1
        && !f.hIcon.is_null();
    if !direct
        && SHGetFileInfoW(
            w(path).as_ptr(),
            0,
            &mut f,
            size_of::<SHFILEINFOW>() as _,
            SHGFI_ICON,
        ) == 0
    {
        SHGetFileInfoW(
            w("app.exe").as_ptr(),
            128,
            &mut f,
            size_of::<SHFILEINFOW>() as _,
            SHGFI_ICON | SHGFI_USEFILEATTRIBUTES,
        );
    }
    let b = Bitmap::new(48, 48);
    write_bytes(b.data, 0, 48 * 48 * 4);
    DrawIconEx(b.dc, 0, 0, f.hIcon, 48, 48, 0, null_mut(), DI_NORMAL);
    GdiFlush();
    DestroyIcon(f.hIcon);
    copy_nonoverlapping(b.data, pix.data_mut().as_mut_ptr(), 48 * 48 * 4);
    let legacy = pix.data().chunks_exact(4).all(|c| c[3] == 0);
    for c in pix.data_mut().chunks_exact_mut(4) {
        c.swap(0, 2);
        if legacy && c[..3] != [0, 0, 0] {
            c[3] = 255
        }
        for j in 0..3 {
            c[j] = c[j].min(c[3]);
        }
    }
    pix
}
fn panel(p: &mut Pixmap, x: f32, y: f32, a: f32, b: f32, r: f32, color: [u8; 4]) {
    let mut q = PathBuilder::new();
    let l = x + a;
    let t = y + b;
    let k = r * 0.45;
    q.move_to(x + r, y);
    q.line_to(l - r, y);
    q.cubic_to(l - k, y, l, y + k, l, y + r);
    q.line_to(l, t - r);
    q.cubic_to(l, t - k, l - k, t, l - r, t);
    q.line_to(x + r, t);
    q.cubic_to(x + k, t, x, t - k, x, t - r);
    q.line_to(x, y + r);
    q.cubic_to(x, y + k, x + k, y, x + r, y);
    q.close();
    let mut ink = Paint::default();
    ink.set_color_rgba8(color[0], color[1], color[2], color[3]);
    p.fill_path(
        &q.finish().unwrap(),
        &ink,
        FillRule::Winding,
        Transform::identity(),
        None,
    )
}
unsafe extern "system" fn proc_win(h: HWND, m: u32, a: usize, b: isize) -> isize {
    if tray::restarted(m) {
        PostMessageW(h, tray::REFRESH, 0, 0);
        return 0;
    }
    if m == tray::CALLBACK {
        match b as u32 {
            WM_LBUTTONUP => {
                PostMessageW(h, manager::OPEN, 0, 0);
            }
            WM_RBUTTONUP => {
                PostMessageW(h, tray::CALLBACK + 2, 0, 0);
            }
            _ => {}
        }
        return 0;
    }
    if m == WM_DROPFILES {
        PostMessageW(h, WM_APP + 1, a, b);
        return 0;
    }
    if matches!(m, WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED) {
        PostMessageW(h, WM_APP + 2, 0, 0);
    }
    if m == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    DefWindowProcW(h, m, a, b)
}
fn main() {
    unsafe { run() }
}
unsafe fn run() {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let ole = windows::Win32::System::Ole::OleInitialize(None).is_ok();
    let quick = std::env::args().any(|v| v == "--ui-preview");
    let name = w(if quick {
        "WaverDock.UiPreview"
    } else if std::env::args().any(|v| v == "--preview" || v == "--smoke") {
        "DriftDock.Test"
    } else {
        "DriftDock.v01"
    });
    let background = std::env::args_os().any(|a| a == startup::ARG);
    let safe_ui = std::env::args_os().any(|a| a == "--safe-ui");
    let previous = FindWindowW(name.as_ptr(), null());
    if !previous.is_null() {
        if !background {
            PostMessageW(previous, manager::OPEN, safe_ui as usize, 0);
        }
        return;
    }
    let mut wc: WNDCLASSW = zeroed();
    wc.lpfnWndProc = Some(proc_win);
    wc.lpszClassName = name.as_ptr();
    wc.hInstance = GetModuleHandleW(null());
    wc.hIcon = LoadIconW(wc.hInstance, 1usize as _);
    wc.hCursor = LoadCursorW(null_mut(), IDC_HAND);
    RegisterClassW(&wc);
    let h = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_ACCEPTFILES,
        name.as_ptr(),
        name.as_ptr(),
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
        alert("窗口创建失败");
        return;
    }
    let file = if quick {
        std::env::current_dir().unwrap().join("pins.json")
    } else {
        std::env::current_exe().unwrap().with_file_name("pins.json")
    };
    let mut paths: Vec<String> = std::fs::read(&file)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_else(|| {
            let root = PathBuf::from(std::env::var_os("WINDIR").unwrap());
            let mut v = vec![root.join("explorer.exe")];
            for env in ["ProgramFiles(x86)", "ProgramFiles"] {
                if let Some(dir) = std::env::var_os(env) {
                    let edge = PathBuf::from(dir).join("Microsoft/Edge/Application/msedge.exe");
                    if edge.exists() {
                        v.push(edge);
                        break;
                    }
                }
            }
            for s in ["notepad.exe", "calc.exe", "mspaint.exe", "control.exe"] {
                v.push(root.join("System32").join(s))
            }
            v.iter()
                .filter(|p| p.exists())
                .map(|p| p.to_string_lossy().into_owned())
                .collect()
        });
    paths.truncate(16);

    let settings = file.with_file_name("settings.json");
    let mut opt: Options = std::fs::read(&settings)
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok())
        .unwrap_or_default();
    lang::set(opt.english);
    paths.retain(|p| p != "waverdock://capture");
    let mut icons: Vec<_> = paths.iter().map(|s| apps::artwork(s)).collect();
    if opt.topmost && !set_topmost(h, true) {
        opt.topmost = false;
        alert("无法启用置顶模式");
    }
    let mut leave = Instant::now();
    let mut fold = 0f32;
    let mut press: Option<(usize, i32, i32)> = None;
    let mut dragging = false;
    let mut merge = apps::Merge::default();
    let mut live = apps::Live::default();
    let mut live_on = false;
    if !matches!(opt.running.limit, 1 | 3 | 5) {
        opt.running.limit = 3;
    }
    let mut hovered = None;
    let mut hover_time = Instant::now();
    let mut shown = None;
    let preview = std::env::args().any(|v| v == "--preview");
    let smoke = quick || preview || std::env::args().any(|v| v == "--smoke");
    let mut area: RECT = zeroed();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut area as *mut _ as _, 0);
    if opt.compact {
        opt.layout.scale = 82;
        opt.compact = false;
    }
    opt.layout.scale = opt.layout.scale.clamp(60, 180);
    opt.layout.x = opt.layout.x.clamp(0, 100);
    opt.layout.y = opt.layout.y.clamp(0, 100);
    opt.layout.shadow = opt.layout.shadow.clamp(0, 100);
    opt.look.peak = opt.look.peak.clamp(105, 175);
    let mut gui = Manager::new(area, smoke);
    if gui.h.is_null() {
        alert("管理窗口初始化失败");
        return;
    }
    if safe_ui {
        gui.compatible();
    }
    if quick {
        // Read-only layout preview: no singleton collision, real window scan, hotkeys or tray.
        if opt.running.enabled {
            gui.running_icons = icons.iter().take(opt.running.limit).cloned().collect();
            if icons.len() > opt.running.limit {
                gui.running_icons
                    .push(manager::overflow_icon(icons.len() - opt.running.limit));
            }
        }
        opt.shot.history = false;
        manager::Pomodoro::preview(opt.style);
        for page in [1, 2, 6, 7, 5, 0, 3, 4] {
            gui.tab = page;
            gui.draw(&opt, &paths, &icons, true);
        }
        DestroyWindow(gui.h);
        drop(gui);
        DestroyWindow(h);
        if ole {
            windows::Win32::System::Ole::OleUninitialize();
        }
        return;
    }
    let (tx_drop, rx_drop) = std::sync::mpsc::channel();
    let reg = if ole && !smoke {
        [
            shell_drop::register(h, h, tx_drop.clone()),
            shell_drop::register(gui.h, h, tx_drop),
        ]
    } else {
        [None, None]
    };
    let mut launched: Option<(usize, Instant)> = None;
    let tray_icon = (!smoke).then(|| tray::Tray::new(h));
    let mut memo: Option<memo::Memo> = None;
    let mut pomodoro = manager::Pomodoro::default();
    let mut audio_panel: Option<manager::VolumePanel> = None;
    let mut audio_scroll = 0i32;
    let mut external = None;
    let mut gui_dirty = false;
    let mut save = false;

    let mut frames = 0;
    let mut msg: MSG = zeroed();
    let mut flight: Option<flight::Flight> = None;
    let mut launch = None;
    let mut extras = Vec::<widgets::Widget>::new();
    let mut last_flags = None;
    let mut motion = Vec::<dock::Motion>::new();
    let mut drop_at = None;
    let mut right_down = None;
    let mut dock_menu: Option<manager::DockMenu> = None;
    let mut zoom = vec![0f32; paths.len()];
    let mut dirty = true;
    if !smoke {
        gui.startup = startup::enabled().unwrap_or(false);
    }
    if !smoke {
        gui.conflict = !snip::bind(h, &opt.shot);
    }
    if !smoke && !opt.guide_seen {
        gui.tab = 7;
    }
    gui.draw(&opt, &paths, &icons, preview);
    if !smoke && !background {
        gui.show();
    } else if preview {
        gui.tab = 5;
        gui.draw(&opt, &paths, &icons, true);
        manager::VolumePanel::preview(opt.style);
        manager::Pomodoro::preview(opt.style);
        gui.tab = 1;
        gui.draw(&opt, &paths, &icons, true);
        for page in [AddMenu::Root, AddMenu::System, AddMenu::Path] {
            gui.set_menu(Some(page));
            gui.draw(&opt, &paths, &icons, true);
        }
        gui.set_menu(None);
        gui.tab = 2;
        let mut sample = Options::default();
        sample.running = opt.running.clone();
        for t in [
            manager::Theme::White,
            manager::Theme::Black,
            manager::Theme::Purple,
        ] {
            sample.style.theme = t;
            gui.draw(&sample, &paths, &icons, true);
        }
        gui.tab = 3;
        sample.style = opt.style;
        sample.shot = opt.shot;
        gui.draw(&sample, &paths, &icons, true);
        gui.tab = 4;
        gui.draw(&opt, &paths, &icons, false);
        for _ in 0..4 {
            std::thread::sleep(Duration::from_millis(800));
            gui.draw(&opt, &paths, &icons, false);
        }
        gui.draw(&opt, &paths, &icons, true);
        gui.tab = 0;
    }
    loop {
        if save && gui.slide.is_none() {
            if std::fs::write(&settings, serde_json::to_vec_pretty(&opt).unwrap()).is_err() {
                alert("无法保存偏好设置")
            }
            save = false;
        }
        if audio_panel
            .as_ref()
            .is_some_and(|a| IsWindowVisible(a.h) == 0 || !opt.widgets[5])
        {
            audio_panel = None;
        }
        if dock_menu
            .as_ref()
            .is_some_and(|m| IsWindowVisible(m.h) == 0)
        {
            dock_menu = None;
        }
        if let Some(m) = memo.as_mut().filter(|m| !opt.widgets[6] || m.hidden()) {
            if m.can_close() {
                memo = None;
            } else if !opt.widgets[6] {
                opt.widgets[6] = true;
                save = true;
                gui_dirty = true;
            }
        }
        if let Some(note) = &mut memo {
            note.sync_style(opt.style);
        }
        let flags = (opt.widgets, opt.style.theme);
        let rebuild_widgets = last_flags != Some(flags);
        if last_flags != Some(flags) {
            dock_menu = None;
            right_down = None;
            last_flags = Some(flags);
            extras = widgets::list(flags.0, flags.1);
            if preview && (flags.0[1] || flags.0[4]) {
                std::thread::sleep(Duration::from_millis(1500));
                for item in &mut extras {
                    item.refresh();
                }
            }
            if flags.0[0] || flags.0[1] || flags.0[3] || flags.0[4] || flags.0[5] {
                SetTimer(h, 2, 1000, None);
            } else {
                KillTimer(h, 2);
            }
            dirty = true;
            hovered = None;
            shown = None;
            press = None;
            dragging = false;
        }
        if msg.hwnd == h && msg.message == WM_TIMER && msg.wParam == 2 {
            if let Some(panel) = audio_panel.as_mut() {
                panel.refresh();
            }
            for extra in &mut extras {
                dirty |= extra.refresh();
            }
        }
        dirty |= pomodoro.update(
            h,
            &msg,
            &mut extras,
            rebuild_widgets,
            opt.style,
            tray_icon.as_ref(),
        );
        let enabled = opt.running.enabled && !smoke;
        if enabled != live_on {
            live_on = enabled;
            if enabled {
                SetTimer(h, 90, 1400, None);
            } else {
                KillTimer(h, 90);
            }
            live.invalidate(&paths, enabled);
        }
        let tick = msg.hwnd == h && msg.message == WM_TIMER && msg.wParam == 90;
        if (live.stale || tick && hovered.is_none())
            && press.is_none()
            && right_down.is_none()
            && dock_menu.is_none()
            && external.is_none()
            && audio_panel.is_none()
            && flight.is_none()
        {
            if !smoke && live.refresh(&opt.running) {
                gui.running_icons = live.icons.clone();
                gui_dirty |= gui.tab == 1;
                zoom.clear();
                motion.clear();
                hovered = None;
                shown = None;
                dirty = true;
            }
        }
        if gui_dirty {
            if IsWindowVisible(gui.h) != 0 {
                gui.draw(&opt, &paths, &icons, false);
            }
            gui_dirty = false;
        }
        let app_count = paths.len() + live.icons.len();
        let n = app_count + extras.len();
        zoom.resize(n, 0.);
        motion.resize(n, Default::default());
        let mut work: RECT = zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as _, 0);

        let pitch = opt.pitch();
        let edge = opt.layout.edge;
        let side = edge.side();
        let axis = dock::Axis::new(edge, extras.iter().any(|item| item.kind.width() > 56.));
        let pad = axis.pad;
        let mut right = 19.;
        let slots: Vec<_> = (0..n)
            .map(|i| {
                if i == paths.len() && i > 0 && !live.icons.is_empty() {
                    right += 12.;
                }
                let span = if i < app_count || side {
                    pitch
                } else {
                    extras[i - app_count].kind.width() + (pitch - 56.).max(-5.)
                };
                right += span;
                (right - span / 2., right)
            })
            .collect();
        let width = if n == 0 { 94. } else { right + 19. };
        let (ww, wh) = (work.right - work.left, work.bottom - work.top);
        let (w, hg) = if side {
            (axis.depth, width)
        } else {
            (width, axis.depth)
        };
        let s = (GetDpiForWindow(h) as f32 / 96. * (opt.layout.scale as f32 / 100.))
            .min(ww as f32 / w)
            .min(wh as f32 / hg);
        let size = SIZE {
            cx: (w * s).ceil() as _,
            cy: (hg * s).ceil() as _,
        };
        let pos = if side {
            let center = (ww / 2 - (axis.point(0., 91.).0 * s).round() as i32)
                .clamp(0, (ww - size.cx).max(0));
            let gap = (6. * s) as i32;
            let outer = if edge == dock::Edge::Left {
                gap
            } else {
                ww - size.cx - gap
            };
            POINT {
                x: work.left + center + (outer - center) * opt.layout.y / 100,
                y: work.top + (wh - size.cy) * opt.layout.x / 100,
            }
        } else {
            POINT {
                x: work.left + (ww - size.cx) * opt.layout.x / 100,
                y: work.top + (wh - size.cy - (6. * s) as i32).max(0) * opt.layout.y / 100,
            }
        };
        // Reserve space on the inward side for menus, without covering the dock.
        let mut popup_work = work;
        if side {
            let mid = pos.x + (axis.point(0., 91.).0 * s) as i32;
            let inset = ((46. + pad) * s).ceil() as i32;
            if edge == dock::Edge::Left {
                popup_work.left = mid + inset;
            } else {
                popup_work.right = mid - inset;
            }
            if popup_work.right - popup_work.left < (380. * GetDpiForWindow(h) as f32 / 96.) as i32
            {
                popup_work = work;
            }
        }
        let pinned_count = app_count;
        let landing = |j: usize| {
            let (x, y) = axis.point(slots[pinned_count + j].0, 91.);
            POINT {
                x: pos.x + (x * s) as i32,
                y: pos.y + (y * s) as i32,
            }
        };
        if let Some((kind, origin)) = launch.take() {
            if let Some(j) = extras.iter().position(|e| e.kind == kind) {
                flight = flight::Flight::new(h, &extras[j], origin, landing(j), s, true);
            }
        }
        if msg.hwnd == h
            && msg.message == WM_TIMER
            && msg.wParam == 80
            && flight.as_ref().is_some_and(|f| !f.frame())
        {
            flight = None;
        }
        let mut pt: POINT = zeroed();
        GetCursorPos(&mut pt);
        // Use the coordinates at event time, not the possibly newer cursor position.
        if msg.hwnd == h
            && matches!(
                msg.message,
                WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MOUSEMOVE
            )
        {
            pt.x = pos.x + msg.lParam as i16 as i32;
            pt.y = pos.y + (msg.lParam >> 16) as i16 as i32;
        }
        let (along, depth) = axis.local((pt.x - pos.x) as f32 / s, (pt.y - pos.y) as f32 / s);
        let x = if smoke {
            slots
                .get(n.saturating_sub(1).min(2))
                .map_or(47., |slot| slot.0)
        } else {
            along
        };
        let y = if smoke { 55. } else { depth - 36. };
        let near = x >= 4.
            && x < width - 4.
            && y >= 2. - pad
            && y < 105. + pad + if side { 6. } else { 0. };
        let wake = (x - width / 2.).abs() < 55.
            && y >= 85. + pad
            && y < 105. + pad + if side { 6. } else { 0. };
        if press.is_some()
            && (GetCapture() != h
                || windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(27) < 0)
        {
            if GetCapture() == h {
                ReleaseCapture();
            }
            drop_at = None;
            press = None;
            dragging = false;
            dirty = true;
        }
        if audio_panel.is_some()
            || pomodoro.opened()
            || dock_menu.is_some()
            || gui.slide.is_some()
            || !opt.hide
            || (if fold > 0.92 { wake } else { near })
            || press.is_some()
        {
            leave = Instant::now();
        }
        let hide = opt.hide && leave.elapsed() >= Duration::from_millis(780);
        let mut anim = ease(
            &mut fold,
            if hide { 1. } else { 0. },
            if !opt.style.effects { 1. } else { 0.24 },
        );
        dirty |= anim;
        let hit = if n > 0
            && fold < 0.35
            && x >= 19.
            && x < width - 19.
            && (13. - pad..90. + pad).contains(&y)
        {
            slots.iter().position(|slot| x < slot.1)
        } else {
            None
        };
        let mut add = vec![];
        let mut insert_at = paths.len();
        let count = paths.len();
        let slot_for = |(px, py): (i32, i32)| {
            let (px, start) = if side { (py, pos.y) } else { (px, pos.x) };
            (((px - start) as f32 / s - 19.) / pitch)
                .round()
                .clamp(0., count as f32) as usize
        };
        let mut changed = false;
        if let Some(menu) = dock_menu.as_mut().filter(|m| msg.hwnd == m.h) {
            if let Some(choice) = menu.event(&msg) {
                let item = menu.item;
                if let Some(grid) = &menu.grid {
                    if let Choice::Pick(j) = choice {
                        if grid.mode == Mode::Filter {
                            opt.running.toggle(&grid.paths[j]);
                            live.stale = true;
                            save = true;
                            msg = zeroed();
                            continue;
                        }
                    }
                }
                let grid = menu.grid.take();
                dock_menu = None;
                match choice {
                    Choice::Pick(j) => {
                        if let Some(grid) = grid {
                            let p = &grid.paths[j];
                            if grid.mode == Mode::More {
                                if !live
                                    .visible
                                    .iter()
                                    .find(|a| a.path == *p)
                                    .is_some_and(|a| a.activate())
                                {
                                    live.stale = true;
                                }
                            } else if !shortcuts::open(h, p) {
                                alert("无法打开，请检查文件路径。");
                            }
                        }
                    }
                    Choice::AddMember => {
                        if let Some(i) = item.filter(|i| *i < paths.len()) {
                            if let Some(mut folder) = Folder::parse(&paths[i]) {
                                match shortcuts::browse(h, false) {
                                    Ok(path)
                                        if apps::flattened(&paths)
                                            .iter()
                                            .any(|s| s.eq_ignore_ascii_case(&path)) =>
                                    {
                                        alert("此项目已固定。")
                                    }
                                    Ok(path) => {
                                        folder.apps.push(path);
                                        paths[i] = folder.encode();
                                        changed = true;
                                    }
                                    Err(e) if e.code().0 as u32 == 0x800704c7 => {}
                                    Err(_) => alert("无法打开选择窗口。"),
                                }
                            }
                        }
                    }
                    Choice::Swap(_, _) | Choice::Rename | Choice::Extract(_) | Choice::Unpin(_) => {
                        if let Some(index) = item.filter(|i| *i < paths.len()) {
                            if let Some(mut f) = Folder::parse(&paths[index]) {
                                match choice {
                                    Choice::Extract(j) | Choice::Unpin(j) => {
                                        changed = Folder::take_out(
                                            &mut paths,
                                            index,
                                            j,
                                            choice == Choice::Unpin(j),
                                        );
                                        if !changed {
                                            alert("程序坞已满，请先腾出一个位置。");
                                        }
                                    }
                                    Choice::Rename => {
                                        if let Some(g) = grid {
                                            f.name = g.name;
                                            paths[index] = f.encode();
                                            changed = true;
                                        }
                                    }
                                    Choice::Swap(i, j) => {
                                        relocate(&mut f.apps, i, j);
                                        paths[index] = f.encode();
                                        changed = true;
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    Choice::HideLive | Choice::PinLive => {
                        if let Some(app) = item
                            .and_then(|i| i.checked_sub(paths.len()))
                            .and_then(|j| live.visible.get(j))
                        {
                            if choice == Choice::PinLive {
                                if paths.len() >= 16 {
                                    alert("最多固定 16 项");
                                } else {
                                    paths.push(app.path.clone());
                                    changed = true;
                                }
                            } else {
                                opt.running.toggle(&app.path);
                                save = true;
                                live.stale = true;
                            }
                        }
                    }
                    Choice::EditName | Choice::Prev | Choice::Next => {}
                    Choice::Icon(reset) => {
                        if let Some(i) = item.filter(|&i| i < paths.len()) {
                            if let Some(art) = custom_icon::change(h, &paths[i], reset) {
                                icons[i] = art;
                                gui_dirty = true;
                                dirty = true;
                            }
                        }
                    }
                    manager::Choice::Add => {
                        let widget = item.is_some_and(|i| i >= app_count);
                        gui.navigate(if widget { 4 } else { 1 }, opt.style.effects);
                        gui.set_menu(if widget || paths.len() >= 16 {
                            None
                        } else {
                            Some(AddMenu::Root)
                        });
                        gui.show();
                        gui_dirty = true;
                        if !widget && paths.len() >= 16 {
                            alert("最多固定 16 项");
                        }
                    }
                    manager::Choice::Delete => {
                        if let Some(i) = item {
                            if i < paths.len() {
                                paths.remove(i);
                                changed = true;
                            } else if let Some(extra) =
                                i.checked_sub(app_count).and_then(|j| extras.get(j))
                            {
                                if let Some(index) =
                                    widgets::ALL.iter().position(|k| *k == extra.kind)
                                {
                                    opt.widgets[index] = false;
                                    save = true;
                                    gui_dirty = true;
                                    dirty = true;
                                }
                            }
                        }
                    }
                }
                if !changed {
                    msg = zeroed();
                    continue;
                }
            }
        }
        if gui.slide.is_some() && GetCapture() != gui.h {
            gui.slide = None;
        }
        if gui.grip.is_some() && GetCapture() != gui.h {
            gui.grip = None;
            gui_dirty = true;
        }
        if gui.down.is_some() && GetCapture() != gui.h {
            gui.down = None;
            gui.hot = None;
            gui_dirty = true;
        }
        if gui.recording
            && (GetForegroundWindow() != gui.h
                || (msg.hwnd == gui.h && msg.message == WM_LBUTTONDOWN))
        {
            gui.recording = false;
            gui.invalid = false;
            gui.conflict = !snip::bind(h, &opt.shot);
            gui_dirty = true;
            if msg.hwnd == gui.h && msg.message == WM_LBUTTONDOWN {
                msg = zeroed();
                continue;
            }
        }
        if msg.hwnd == gui.h && gui.recording && matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
            let vk = msg.wParam as u32;
            if !matches!(vk,16..=18|91|92|160..=165) {
                let mut candidate = opt.shot;
                if vk == 46 {
                    candidate.key = 0;
                    candidate.mods = 0;
                } else if vk != 27 {
                    candidate.key = vk;
                    candidate.mods = snip::mods();
                }
                gui.invalid = vk != 27 && candidate.key != 0 && !candidate.valid();
                if !gui.invalid {
                    gui.recording = false;
                    gui.conflict = !snip::bind(h, &candidate);
                    if gui.conflict && vk != 27 {
                        // Keep the previous binding live while showing the conflict.
                        snip::bind(h, &opt.shot);
                    } else if vk != 27 {
                        opt.shot = candidate;
                        save = true;
                    }
                }
                gui_dirty = true;
            }
            msg = zeroed();
            continue;
        }
        if msg.hwnd == gui.h {
            if msg.message == manager::HIDDEN && IsWindowVisible(gui.h) == 0 {
                gui.release_layers();
                msg = zeroed();
                continue;
            }
            if msg.message == WM_TIMER && msg.wParam == update::POLL {
                gui_dirty |= gui.updater.poll(gui.h) && gui.tab == 6;
                msg = zeroed();
                continue;
            }
            if msg.message == history::READY {
                gui.history.poll();
                gui_dirty |= gui.tab == 3 && opt.shot.history;
                msg = zeroed();
                continue;
            }
            let (mx, my) = gui.point(msg.lParam);
            if msg.message == WM_TIMER && msg.wParam == 81 {
                KillTimer(gui.h, 81);
                gui.demo_frame(&opt, &paths, &icons);
            }
            if matches!(gui.tab, 5 | 7) && matches!(msg.message, WM_MOUSEMOVE | 0x02A3) {
                if gui
                    .demo
                    .pointer((msg.message == WM_MOUSEMOVE && opt.style.effects).then_some((mx, my)))
                {
                    gui.demo_frame(&opt, &paths, &icons);
                }
            }
            if msg.message == WM_TIMER && msg.wParam == 79 {
                KillTimer(gui.h, 79);
                if gui.tab == 4 && IsWindowVisible(gui.h) != 0 && IsIconic(gui.h) == 0 {
                    gui_dirty = true;
                } else {
                    gui.gallery.stop();
                }
            }
            if msg.message == WM_TIMER && msg.wParam == 78 && gui.tab == 4 {
                gui_dirty = true;
            }
            if msg.message == WM_TIMER && msg.wParam == 78 {
                gui.refresh_backdrop();
            }
            gui.motion_event(&msg, mx, my, opt.style.effects && opt.style.tilt);
            let mut edited = false;
            let mut event = msg.message;
            if event == manager::NAV_FRAME {
                gui.animate_navigation(opt.style);
                msg = zeroed();
                continue;
            }
            if gui.pending_history.is_some() {
                let cancel = event == manager::DISMISS
                    || event == WM_KEYDOWN && msg.wParam == 27
                    || event == WM_LBUTTONDOWN && !gui.in_history_dialog(mx, my);
                if cancel {
                    gui.pending_history = None;
                    gui.hot = None;
                    if gui.down.take().is_some() {
                        ReleaseCapture();
                    }
                    gui_dirty = true;
                }
                if cancel || matches!(event, WM_MOUSEWHEEL | WM_RBUTTONDOWN | WM_KEYDOWN) {
                    msg = zeroed();
                    continue;
                }
            }
            if gui.editing() {
                if event == WM_KEYDOWN && msg.wParam != 122 {
                    edited = gui.number_key(msg.wParam, &mut opt);
                    gui_dirty = true;
                    event = WM_NULL;
                } else if event == manager::DISMISS
                    || event == WM_LBUTTONDOWN
                    || event == WM_RBUTTONDOWN
                {
                    edited = gui.commit_number(&mut opt);
                    gui_dirty = true;
                }
            }
            if gui.menu.is_some()
                && (event == manager::DISMISS
                    || event == WM_MOUSEWHEEL
                    || event == WM_RBUTTONDOWN
                    || event == WM_LBUTTONDOWN && gui.hit(mx, my).is_none())
            {
                gui.set_menu(None);
                gui_dirty = true;
                msg = zeroed();
                continue;
            }
            if matches!(event, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP) {
                gui_dirty |= gui.pointer(mx, my);
            }
            if event == 0x02A3 {
                // WM_MOUSELEAVE
                gui_dirty |= gui.hot.take().is_some();
            }
            if event == WM_LBUTTONDOWN {
                if let Some(id) = gui.hit(mx, my) {
                    if !matches!(id, Action::Slide(_) | Action::Scroll) {
                        gui.down = Some(id);
                        SetCapture(gui.h);
                        if matches!(id, Action::Tab(_)) && !gui_dirty && gui.menu.is_none() {
                            gui.press_tab(opt.style, mx < 200);
                        } else if id != Action::Signature {
                            gui_dirty = true;
                        }
                        event = WM_NULL;
                    }
                }
            } else if event == WM_LBUTTONUP && gui.down.is_some() {
                let painted = gui.down != Some(Action::Signature);
                let clicked = gui.release_button(gui.hit(mx, my));
                ReleaseCapture();
                gui_dirty |= painted;
                event = if clicked { WM_LBUTTONDOWN } else { WM_NULL };
            }
            match event {
                WM_LBUTTONDOWN => {
                    if let Some(action) = gui.hit(mx, my) {
                        use Action::*;
                        if gui.menu.is_some() && !matches!(action, Add | Menu(_)) {
                            gui.set_menu(None);
                        }
                        match action {
                            Choose(t) => {
                                opt.style.theme = t;
                                edited = true;
                            }
                            Minimize => {
                                gui.hot = None;
                                SendMessageW(gui.h, WM_CLOSE, 0, 0);
                            }

                            RecordKey => {
                                gui.recording = true;
                                gui.invalid = false;
                                snip::unbind(h);
                            }
                            Filter(added) => {
                                gui.gallery.added = added;
                                gui.hot = None;
                            }
                            Widget(idx) => {
                                flight = None;
                                if opt.style.effects {
                                    let kind = widgets::ALL[idx];
                                    if !opt.widgets[idx] {
                                        launch = Some((kind, gui.widget_origin(idx)));
                                    } else if let Some(j) =
                                        extras.iter().position(|e| e.kind == kind)
                                    {
                                        flight = flight::Flight::new(
                                            h,
                                            &extras[j],
                                            landing(j),
                                            landing(j),
                                            s,
                                            false,
                                        );
                                    }
                                }
                                opt.widgets[idx] = !opt.widgets[idx];
                                edited = true;
                            }
                            OpenFolder(i) => {
                                if let Some(f) = paths.get(i).and_then(|p| Folder::parse(p)) {
                                    dock_menu = DockMenu::shelf(
                                        gui.h,
                                        Some(i),
                                        pt,
                                        work,
                                        opt.style,
                                        Shelf::new(Mode::Folder, f.name, f.apps, &opt.running),
                                    );
                                }
                            }
                            Toggle(30) => {
                                opt.running.enabled = !opt.running.enabled;
                                save = true;
                            }
                            LiveLimit(limit) => {
                                opt.running.limit = limit;
                                live.stale = true;
                                save = true;
                            }
                            LiveFilter => {
                                let mut list =
                                    live.eligible().map(|a| a.path.clone()).collect::<Vec<_>>();
                                for p in &opt.running.hidden {
                                    if !list.iter().any(|s| s.eq_ignore_ascii_case(p)) {
                                        list.push(p.clone());
                                    }
                                }
                                dock_menu = DockMenu::shelf(
                                    gui.h,
                                    None,
                                    pt,
                                    work,
                                    opt.style,
                                    Shelf::new(
                                        Mode::Filter,
                                        "运行中的应用".into(),
                                        list,
                                        &opt.running,
                                    ),
                                );
                            }
                            Toggle(10) => {
                                opt.shot.history = !opt.shot.history;
                                if opt.shot.history {
                                    gui.history.refresh(gui.h);
                                } else {
                                    gui.history = Default::default();
                                }
                                save = true;
                            }
                            HistoryFolder => {
                                if !history::directory()
                                    .is_ok_and(|p| shortcuts::open(gui.h, &p.to_string_lossy()))
                                {
                                    alert("无法打开截图历史文件夹。");
                                }
                            }
                            HistoryStep(next) => gui.history.step(next),
                            HistoryClear | HistoryDelete(_) => {
                                gui.pending_history = Some(action);
                                gui.hot = None;
                            }
                            HistoryConfirm(confirm) => {
                                let pending = gui.pending_history.take();
                                gui.hot = None;
                                if confirm {
                                    let result = match pending {
                                        Some(HistoryDelete(index)) => gui.history.delete(index),
                                        Some(HistoryClear) => gui.history.clear(),
                                        _ => Ok(()),
                                    };
                                    if let Err(e) = result {
                                        gui.history.refresh(gui.h);
                                        alert(&format!("未能删除截图：{e}"));
                                    }
                                }
                            }
                            HistoryPin(index) => {
                                if !gui.history.pin(index, work) {
                                    gui.history.refresh(gui.h);
                                    alert("截图已移动或无法读取。");
                                }
                            }
                            Toggle(9) => {
                                opt.shot.enabled = !opt.shot.enabled;
                                gui.conflict = !snip::bind(h, &opt.shot);

                                save = true;
                            }

                            Signature => gui.signature_pulse(opt.style),
                            Language => {
                                opt.english = !opt.english;
                                lang::set(opt.english);
                                if let Some(note) = memo.as_mut() {
                                    note.refresh_language(opt.style);
                                }
                                last_flags = None;
                                audio_panel = None;
                                edited = true;
                            }
                            Guide => {
                                gui.navigate(7, false);
                            }
                            Start(begin) => {
                                opt.guide_seen = true;
                                gui.navigate(if begin { 1 } else { 0 }, opt.style.effects);
                                edited = true;
                            }
                            Update => {
                                if (!gui.updater.ready()
                                    || memo.as_mut().is_none_or(|m| m.can_close()))
                                    && gui.updater.click(gui.h)
                                {
                                    break;
                                }
                            }
                            Tab(tab) => {
                                if gui.tab == 7 {
                                    opt.guide_seen = true;
                                    save = true;
                                }
                                if tab == 3 && opt.shot.history {
                                    gui.history.refresh(gui.h);
                                } else if tab != 3 {
                                    gui.history = Default::default();
                                }
                                gui.navigate(tab, opt.style.effects);
                                if tab == 2 {
                                    gui.startup = startup::enabled().unwrap_or(false);
                                }
                            }
                            Menu(page) => gui.set_menu(Some(page)),
                            Pin(index) => add.push(shortcuts::SYSTEM[index].1.into()),
                            Browse(folder) => {
                                gui.draw(&opt, &paths, &icons, false);
                                match shortcuts::browse(gui.h, folder) {
                                    Ok(path) => add.push(path),
                                    Err(e) if e.code().0 as u32 == 0x800704c7 => {}
                                    Err(_) => alert("无法打开选择窗口，请重试。"),
                                }
                            }
                            DockEdge(edge) => {
                                opt.layout.choose_edge(edge);
                                edited = true;
                                hovered = None;
                                shown = None;
                            }
                            Preset(index) => {
                                opt.set_preset(index);
                                edited = true;
                            }
                            Add => {
                                if paths.len() >= 16 {
                                    alert("最多固定 16 项");
                                } else {
                                    gui.set_menu(if gui.menu.is_some() {
                                        None
                                    } else {
                                        Some(AddMenu::Root)
                                    });
                                }
                            }
                            Reset => {
                                if gui.tab == 2 {
                                    opt.style = manager::Style::default();
                                } else if gui.tab == 0 {
                                    opt.layout = Layout::default();
                                    opt.backdrop = false;
                                    let defaults = dock::Look::default();
                                    opt.look.gap = defaults.gap;
                                    opt.look.shape = defaults.shape;
                                    opt.look.radius = defaults.radius;
                                    opt.look.peak = defaults.peak;
                                } else if gui.tab == 5 {
                                    gui.demo = Default::default();
                                    let defaults = dock::Look::default();
                                    opt.look.reflection = defaults.reflection;
                                    opt.look.reflection_level = defaults.reflection_level;
                                    opt.look.bounce = defaults.bounce;
                                    opt.look.tilt = defaults.tilt;
                                    opt.look.magnetic = defaults.magnetic;
                                    opt.look.snap = defaults.snap;
                                    opt.still = false;
                                    opt.hide = false;
                                    opt.no_labels = false;
                                    if opt.topmost && set_topmost(h, false) {
                                        opt.topmost = false;
                                    }
                                }
                                edited = true;
                            }
                            Number(i) => gui.begin_number(i, &opt),
                            Slide(i) => {
                                gui.slide = Some(i);
                                SetCapture(gui.h);
                                opt.slide_dock(i, mx);
                                edited = true;
                            }
                            Toggle(8) => match startup::set(!gui.startup) {
                                Ok(()) => gui.startup = !gui.startup,
                                Err(e) => {
                                    gui.startup = startup::enabled().unwrap_or(false);
                                    alert(&format!("开机自启未更改：{e}"))
                                }
                            },
                            Toggle(i) => {
                                match i {
                                    26 => {
                                        opt.look.reflection = !opt.look.reflection;
                                        if opt.look.reflection && opt.look.reflection_level == 0 {
                                            opt.look.reflection_level = 52;
                                        }
                                    }
                                    27 => opt.look.bounce = !opt.look.bounce,
                                    16 => opt.look.tilt = !opt.look.tilt,
                                    17 => opt.look.magnetic = !opt.look.magnetic,
                                    18 => opt.look.snap = !opt.look.snap,
                                    1 => opt.hide = !opt.hide,
                                    2 => opt.still = !opt.still,
                                    3 => opt.no_labels = !opt.no_labels,

                                    6 => opt.style.frost = !opt.style.frost,
                                    7 => opt.style.tilt = !opt.style.tilt,
                                    15 => {
                                        opt.style.effects = !opt.style.effects;
                                        if !opt.style.effects {
                                            flight = None;
                                            launch = None;
                                        }
                                    }
                                    5 => {
                                        if set_topmost(h, !opt.topmost) {
                                            opt.topmost = !opt.topmost;
                                        } else {
                                            alert("无法切换置顶模式");
                                        }
                                    }
                                    _ => (),
                                }
                                if gui.tab == 5 {
                                    gui.demo.play(i, &opt);
                                }
                                edited = true;
                            }
                            Scroll => {
                                SetCapture(gui.h);
                                gui.grab(my, paths.len());
                            }
                            SetIcon(i, reset) => {
                                if let Some(path) = paths.get(i) {
                                    if let Some(art) = custom_icon::change(gui.h, path, reset) {
                                        icons[i] = art;
                                        dirty = true;
                                    }
                                }
                            }
                            Remove(i) => {
                                if i < paths.len() {
                                    paths.remove(i);
                                    changed = true;
                                }
                            }
                            Move(i, d) => {
                                let j = i.saturating_add_signed(d as isize);
                                if i < paths.len() && j < paths.len() {
                                    paths.swap(i, j);
                                    gui.reveal(j);
                                    changed = true;
                                }
                            }
                        }
                        gui_dirty |= action != Signature;
                    } else if my < 70 || mx < 198 {
                        ReleaseCapture();
                        SendMessageW(
                            gui.h,
                            WM_NCLBUTTONDOWN,
                            HTCAPTION as usize,
                            ((pt.y as u16 as isize) << 16) | pt.x as u16 as isize,
                        );
                    }
                }
                WM_MOUSEWHEEL if gui.tab == 3 && opt.shot.history => {
                    gui.history.step(((msg.wParam >> 16) as i16) < 0);
                    gui.hot = None;
                    gui_dirty = true;
                }
                WM_MOUSEWHEEL if gui.tab == 1 && gui.grip.is_none() => {
                    gui_dirty |= gui.hot.take().is_some();
                    gui_dirty |= gui.wheel((msg.wParam >> 16) as i16, paths.len());
                }
                WM_MOUSEMOVE | WM_LBUTTONUP => {
                    if gui.grip.is_some() {
                        gui.drag_scroll(my, paths.len());
                        gui_dirty = true;
                        if msg.message == WM_LBUTTONUP {
                            gui.grip = None;
                            ReleaseCapture();
                            gui_dirty |= gui.pointer(mx, my);
                        }
                    }
                    if let Some(i) = gui.slide {
                        opt.slide_dock(i, mx);
                        edited = true;
                        if msg.message == WM_LBUTTONUP {
                            gui.slide = None;
                            ReleaseCapture();
                            gui_dirty |= gui.pointer(mx, my);
                        }
                    }
                }
                WM_KEYDOWN if msg.wParam == 122 => {
                    gui.zoom();
                    gui_dirty = true;
                }
                WM_KEYDOWN if msg.wParam == 27 && gui.menu.is_some() => {
                    gui.back();
                    gui_dirty = true;
                }
                WM_KEYDOWN if msg.wParam == 27 => {
                    gui.hot = None;
                    ShowWindow(gui.h, SW_HIDE);
                }
                _ => (),
            }
            if edited {
                save = true;
                dirty = true;
                gui_dirty = true;
                leave = Instant::now();
            }
            if !changed && add.is_empty() && gui_dirty {
                msg = zeroed();
                continue;
            }
        }
        if msg.hwnd == h {
            match msg.message {
                WM_HOTKEY if msg.wParam == snip::HOT as usize => {
                    if opt.shot.enabled
                        && !gui.recording
                        && press.is_none()
                        && gui.slide.is_none()
                        && gui.grip.is_none()
                        && gui.down.is_none()
                    {
                        KillTimer(h, 1);
                        gui.pending_history = None;
                        gui.hot = None;
                        gui_dirty = true;
                        audio_panel = None;
                        if let Some(m) = &memo {
                            m.visible(false);
                        }
                        if snip::run(h, gui.h, opt.shot.history) && gui.tab == 3 {
                            gui.history.refresh(gui.h);
                        }
                        if let Some(m) = &memo {
                            m.visible(true);
                        }
                        leave = Instant::now();
                        dirty = true;
                    }
                    msg = zeroed();
                    continue;
                }
                m if m == tray::REFRESH || (m == WM_TIMER && msg.wParam == 87) => {
                    if let Some(tray) = &tray_icon {
                        tray.register();
                    }
                }
                m if m == tray::CALLBACK + 2 => match tray::menu(h) {
                    1 => {
                        gui.show();
                        gui_dirty = true;
                    }
                    2 => break,
                    3 => {
                        gui.compatible();
                        gui.ensure_visible(true);
                        gui.show();
                        gui_dirty = true;
                    }
                    _ => {}
                },
                manager::OPEN => {
                    if msg.wParam == 1 {
                        gui.compatible();
                        gui.ensure_visible(true);
                    }
                    gui.show();
                    gui_dirty = true;
                    msg = zeroed();
                    continue;
                }
                WM_MOUSEWHEEL | WM_MBUTTONUP if press.is_none() => {
                    if let Some(widget) = hit
                        .and_then(|index| index.checked_sub(app_count))
                        .and_then(|j| extras.get_mut(j))
                        .filter(|w| w.kind == widgets::Kind::Volume)
                    {
                        if msg.message == WM_MBUTTONUP {
                            let _ = audio::mute();
                        } else {
                            audio_scroll += (msg.wParam >> 16) as i16 as i32;
                            let steps = audio_scroll / 120;
                            audio_scroll %= 120;
                            if steps != 0 {
                                let _ = audio::adjust(steps * 2);
                            }
                        }
                        widget.refresh();
                        dirty = true;
                    }
                }
                WM_RBUTTONDOWN if press.is_none() => {
                    right_down = Some(hit);
                }
                WM_RBUTTONUP => {
                    if right_down.take() == Some(hit) && press.is_none() {
                        audio_panel = None;
                        let run = hit.is_some_and(|i| i >= paths.len() && i < app_count);
                        dock_menu = if let Some(f) = hit
                            .and_then(|i| paths.get(i))
                            .and_then(|p| Folder::parse(p))
                        {
                            DockMenu::shelf(
                                h,
                                hit,
                                pt,
                                popup_work,
                                opt.style,
                                Shelf::new(Mode::Folder, f.name, f.apps, &opt.running),
                            )
                        } else if run
                            && hit == Some(app_count - 1)
                            && live.visible.len() > live.direct
                        {
                            DockMenu::shelf(
                                h,
                                None,
                                pt,
                                popup_work,
                                opt.style,
                                Shelf::new(
                                    Mode::More,
                                    "更多应用".into(),
                                    live.visible
                                        .iter()
                                        .skip(live.direct)
                                        .map(|a| a.path.clone())
                                        .collect(),
                                    &opt.running,
                                ),
                            )
                        } else {
                            DockMenu::open(
                                h,
                                hit,
                                pt,
                                popup_work,
                                opt.style,
                                run,
                                hit.and_then(|i| icons.get(i)).map(|a| a.custom),
                            )
                        };
                    }
                }
                WM_LBUTTONDOWN => {
                    right_down = None;
                    drop_at = None;
                    if let Some(i) = hit {
                        press = Some((i, pt.x, pt.y));
                        SetCapture(h);
                        dirty = true;
                    }
                }
                WM_MOUSEMOVE => {
                    if let Some((i, u, v)) = press {
                        if i < paths.len() && ((pt.x - u).abs() + (pt.y - v).abs()) as f32 > 5. * s
                        {
                            dragging = true;
                            dirty = true;
                        }
                    }
                }
                WM_LBUTTONUP => {
                    let down = press.take();
                    ReleaseCapture();
                    dirty = true;
                    if dragging {
                        dragging = false;
                        if let Some((i, _, _)) = down {
                            if let Some(j) = merge.ready().filter(|j| {
                                hit == Some(*j)
                                    && (slots[*j].0 - x).abs() <= pitch * 0.28
                                    && (y - 55.).abs() < 26.
                            }) {
                                changed = Folder::merge(&mut paths, i, j);
                            } else if let Some(to) =
                                dock::insertion(x, y, paths.len(), pitch, drop_at.take())
                            {
                                if to != i {
                                    relocate(&mut paths, i, to);
                                    changed = true;
                                }
                            }
                        }
                    } else if let Some(i) = hit.filter(|i| down.map(|d| d.0) == Some(*i)) {
                        if i >= paths.len() && i < app_count {
                            let j = i - paths.len();
                            if j >= live.direct {
                                dock_menu = DockMenu::shelf(
                                    h,
                                    None,
                                    pt,
                                    popup_work,
                                    opt.style,
                                    Shelf::new(
                                        Mode::More,
                                        "更多应用".into(),
                                        live.visible
                                            .iter()
                                            .skip(j)
                                            .map(|a| a.path.clone())
                                            .collect(),
                                        &opt.running,
                                    ),
                                );
                            } else if !live.visible[j].activate() {
                                live.stale = true;
                            }
                            msg = zeroed();
                            continue;
                        }
                        if i >= app_count {
                            if extras[i - app_count].kind == widgets::Kind::Volume {
                                if audio_panel.is_none() {
                                    audio_panel = manager::VolumePanel::open(
                                        h,
                                        landing(i - app_count),
                                        popup_work,
                                        opt.style,
                                    );
                                    if audio_panel.is_none() {
                                        alert("无法打开音量面板。");
                                    }
                                } else {
                                    audio_panel = None;
                                }
                                extras[i - app_count].refresh();
                                leave = Instant::now();
                                dirty = true;
                            } else if extras[i - app_count].kind == widgets::Kind::Pomodoro {
                                pomodoro.toggle(h, landing(i - app_count), popup_work, opt.style);
                            } else if extras[i - app_count].kind == widgets::Kind::Memo {
                                if let Some(m) = &memo {
                                    m.visible(false);
                                } else {
                                    match memo::Memo::open(
                                        h,
                                        landing(i - app_count),
                                        popup_work,
                                        opt.style,
                                        gui.glass.as_ref(),
                                    ) {
                                        Ok(m) => memo = Some(m),
                                        Err(e) => alert(&format!("无法打开备忘录：{e}")),
                                    }
                                }
                            } else if extras[i - app_count].kind == widgets::Kind::Capture {
                                if !opt.shot.enabled {
                                    opt.shot.enabled = true;
                                    gui.conflict = !snip::bind(h, &opt.shot);
                                    save = true;
                                    gui_dirty = true;
                                }
                                PostMessageW(h, WM_HOTKEY, snip::HOT as usize, 0);
                            }
                            msg = zeroed();
                            continue;
                        }
                        let target = &paths[i];
                        if let Some(f) = Folder::parse(target) {
                            dock_menu = DockMenu::shelf(
                                h,
                                Some(i),
                                pt,
                                popup_work,
                                opt.style,
                                Shelf::new(Mode::Folder, f.name, f.apps, &opt.running),
                            );
                        } else if !shortcuts::open(h, target) {
                            alert("无法打开，请检查文件路径。")
                        } else if opt.style.effects && opt.look.bounce {
                            launched = Some((i, Instant::now()));
                        }
                    }
                }
                shell_drop::EVENT => {
                    if let Ok(event) = rx_drop.try_recv() {
                        match event {
                            shell_drop::Event::Hover(px) => external = px.map(slot_for),
                            shell_drop::Event::Pin(px, files) => {
                                external = None;
                                insert_at = px.map(slot_for).unwrap_or(paths.len());
                                add = files;
                            }
                        }
                        dirty = true;
                    }
                }
                event if event == WM_APP + 1 => {
                    let d = msg.wParam as HDROP;
                    for i in 0..DragQueryFileW(d, u32::MAX, null_mut(), 0).min(16) {
                        let mut buf = [0u16; 32768];
                        let len = DragQueryFileW(d, i, buf.as_mut_ptr(), 32768);
                        if len > 0 {
                            add.push(String::from_utf16_lossy(&buf[..len as usize]))
                        }
                    }
                    DragFinish(d)
                }
                event if event == WM_APP + 2 => {
                    dirty = true;
                    if IsWindowVisible(gui.h) != 0 && IsIconic(gui.h) == 0 {
                        gui.ensure_visible(false);
                        gui_dirty = true;
                    }
                }
                _ => (),
            }
        }
        for path in add {
            if paths.len() >= 16 {
                alert("最多固定 16 项");
                break;
            }
            if !apps::flattened(&paths)
                .iter()
                .any(|s| s.eq_ignore_ascii_case(&path))
            {
                paths.insert(insert_at, path);
                gui.reveal(insert_at);
                insert_at += 1;
                changed = true
            }
        }
        if changed {
            dock_menu = None;
            gui.set_menu(None);
            right_down = None;
            drop_at = None;
            launched = None;
            motion.clear();
            if press.take().is_some() {
                ReleaseCapture();
            }
            dragging = false;
            hovered = None;
            shown = None;
            if std::fs::write(&file, serde_json::to_vec_pretty(&paths).unwrap()).is_err() {
                alert("未能保存 pins.json")
            }
            icons = paths.iter().map(|p| apps::artwork(p)).collect();
            merge.track(None);
            live.invalidate(&paths, live_on);
            gui_dirty = true;

            zoom = vec![0.; paths.len()];
            dirty = true;
            msg = zeroed();
            continue;
        }
        if hit != hovered {
            hovered = hit;
            hover_time = Instant::now();
        }
        let label = hit.filter(|i| {
            (*i < app_count
                || matches!(
                    extras[*i - app_count].kind,
                    widgets::Kind::Capture
                        | widgets::Kind::Volume
                        | widgets::Kind::Memo
                        | widgets::Kind::Pomodoro
                ))
                && !dragging
                && external.is_none()
                && !opt.no_labels
                && (smoke || hover_time.elapsed() >= Duration::from_millis(300))
        });
        if label != shown {
            dirty = true;
            shown = label;
        }
        for (i, z) in zoom.iter_mut().enumerate() {
            let goal = if !opt.style.effects || opt.still || dragging || external.is_some() {
                0.
            } else {
                if gui.slide == Some(5) {
                    wave(47. + 56. * (paths.len() / 2) as f32, i)
                } else if hit.is_some() {
                    wave((x - slots[i].0) * 56. / pitch + 47., 0)
                } else {
                    0.
                }
            };
            let moved = ease(
                z,
                goal,
                if !opt.style.effects || opt.still {
                    1.
                } else {
                    0.32
                },
            );
            dirty |= moved;
            anim |= moved;
        }
        let from = press.map(|p| p.0);
        if dragging {
            let target = hit.filter(|j| {
                *j < paths.len()
                    && Some(*j) != from
                    && (slots[*j].0 - x).abs() <= pitch * 0.28
                    && (y - 55.).abs() < 26.
                    && from.is_some_and(|i| Folder::parse(&paths[i]).is_none())
            });
            let old = merge.ready();
            merge.track(target);
            dirty |= old != merge.ready();
            let next = if merge.ready().is_some() {
                None
            } else {
                dock::insertion(x, y, paths.len(), pitch, drop_at)
            };
            dirty |= drop_at != next;
            drop_at = next;
        } else {
            drop_at = None;
            merge.track(None);
        }
        let focus = if gui.slide == Some(5) && !paths.is_empty() {
            Some(paths.len() / 2)
        } else {
            hit
        };
        for i in 0..app_count {
            let shift = match (from, drop_at) {
                _ if external == Some(i) => 6.,
                _ if external == Some(i + 1) => -6.,
                (Some(f), Some(t)) if f < i && i <= t => -pitch,
                (Some(f), Some(t)) if t <= i && i < f => pitch,
                _ if !dragging && external.is_none() => {
                    // Use the animated zoom value to let neighbours yield without snapping.
                    let l = if i > 0 { zoom[i - 1] } else { 0. };
                    let r = zoom.get(i + 1).copied().unwrap_or(0.);
                    (l - r) * ((opt.peak() - 1.32) * 26. + (56. - pitch).max(0.) * 0.85).max(0.)
                }
                _ => 0.,
            };
            let moved = motion[i].tick(
                &opt,
                !dragging && external.is_none() && hit == Some(i),
                x - slots[i].0,
                y - 55. + 12. * zoom[i],
                shift,
            );
            dirty |= moved;
            anim |= moved;
        }
        if let Some((_, start)) = launched {
            dirty = true;
            if !opt.style.effects
                || !opt.look.bounce
                || dragging
                || start.elapsed().as_secs_f32() >= 0.54
            {
                launched = None;
            } else {
                anim = true;
            }
        }
        if anim || smoke {
            SetTimer(h, 1, 16, None);
        } else if hit.is_some() || (opt.hide && fold < 1.) || press.is_some() {
            SetTimer(h, 1, 80, None);
        } else {
            KillTimer(h, 1);
        }
        if dirty {
            if smoke && frames == 0 && opt.style.effects && !opt.still {
                for (i, z) in zoom.iter_mut().enumerate() {
                    *z = wave((x - slots[i].0) * 56. / pitch + 47., 0);
                }
            }
            let mut p = Pixmap::new(size.cx as _, size.cy as _).unwrap();
            let offset = 36. + fold * (75. + pad);
            if fold < 1. {
                let mut rect = |x: f32, y: f32, a: f32, b: f32, r: f32, c| {
                    let (x, y, a, b) = axis.rect(x, y + offset, a, b);
                    panel(&mut p, x * s, y * s, a * s, b * s, r * s, c)
                };
                if opt.backdrop || n == 0 {
                    let height = 2. * pad
                        + if opt.look.reflection
                            && opt.look.reflection_level > 0
                            && !paths.is_empty()
                        {
                            72.
                        } else {
                            62.
                        };
                    let (_, color) = opt.base(height);
                    let radius = if opt.look.shape == dock::Shape::Pill {
                        height / 2.
                    } else {
                        opt.radius() as f32
                    };
                    for i in 1..9 {
                        let d = i as f32;
                        rect(
                            10. - d,
                            28. - pad - d,
                            width - 20. + 2. * d,
                            height - 2. + 2. * d,
                            radius + d,
                            [0, 0, 0, 6],
                        );
                    }

                    rect(
                        10.,
                        24. - pad,
                        width - 20.,
                        height,
                        radius,
                        [255, 255, 255, 90],
                    );
                    rect(
                        11.,
                        25. - pad,
                        width - 22.,
                        height - 2.,
                        (radius - 1.).max(0.),
                        color,
                    );
                }
                if n == 0 {
                    for x in [35., 47., 59.] {
                        rect(x - 2., 53., 4., 4., 2., [127, 143, 160, 255]);
                    }
                }
                if let Some(i) = external {
                    rect(
                        18. + pitch * i as f32,
                        33.,
                        2.5,
                        44.,
                        1.25,
                        [105, 175, 255, 245],
                    );
                }
                if !paths.is_empty() && !live.icons.is_empty() {
                    rect(
                        slots[paths.len() - 1].1 + 5.,
                        40.,
                        2.,
                        30.,
                        1.,
                        [175, 175, 185, 155],
                    );
                }
                if let Some(t) = merge.ready() {
                    rect(slots[t].0 - 26., 29., 52., 52., 14., [181, 185, 202, 190]);
                }
                if let Some(t) = drop_at {
                    rect(slots[t].0 - 21., 34., 42., 42., 13., [135, 183, 255, 70]);
                }
                let mut label_top = 0.;
                let top = if dragging {
                    from
                } else {
                    focus.filter(|i| *i < app_count)
                };
                for i in (0..n).filter(|i| Some(*i) != top).chain(top) {
                    let slot = i;
                    let held = from == Some(i);
                    let a = if held {
                        if dragging && merge.ready().is_some() {
                            25.
                        } else if dragging {
                            46.
                        } else {
                            34.
                        }
                    } else {
                        37. + 37. * (opt.peak() - 1.) * zoom[i]
                    };
                    let mid = if held && dragging {
                        x.clamp(27., width - 27.)
                    } else {
                        slots[slot].0 + motion[i].shift + motion[i].pull
                    };

                    let jump = launched
                        .filter(|(index, _)| *index == i)
                        .map_or(0., |(_, start)| dock::bounce(start.elapsed().as_secs_f32()));
                    let ty = (offset + 55. + motion[i].rise
                        - jump
                        - a / 2.
                        - if held && dragging { 12. } else { 12. * zoom[i] })
                        * s;
                    if label == Some(i) {
                        label_top = ty / s;
                    }
                    let (cx, cy) = axis.point(mid, ty / s + a / 2.);
                    let mut pose = motion[i];
                    if side {
                        let sign = if edge == dock::Edge::Left { -1. } else { 1. };
                        (pose.u, pose.v) = (sign * pose.v, pose.u);
                    }
                    let (tx, ty) = ((cx - a / 2.) * s, (cy - a / 2.) * s);
                    if i < app_count {
                        let image = if i < paths.len() {
                            &icons[i]
                        } else {
                            &live.icons[i - paths.len()]
                        };
                        if side && opt.look.reflection && !(held && dragging) {
                            dock::side_reflect(
                                image,
                                &mut p,
                                tx,
                                ty,
                                a * s,
                                edge,
                                17. * s,
                                opt.look.reflection_level,
                            );
                        } else if opt.look.reflection && !(held && dragging) {
                            dock::reflect(
                                image,
                                &mut p,
                                tx,
                                (offset + 75. + jump * 0.12) * s,
                                a * s,
                                17. * s,
                                opt.look.reflection_level,
                            );
                        }
                        dock::paint(image, &mut p, tx, ty, a * s, opt.layout.shadow, pose);
                    } else {
                        let widget = &extras[i - app_count];
                        let factor = if side {
                            (71. / (widget.kind.width() - 12.)).min(1.)
                        } else {
                            1.
                        };
                        widget.paint(
                            &mut p,
                            cx * s,
                            cy * s,
                            a * s * factor,
                            s * factor,
                            opt.layout.shadow,
                        );
                    }
                }
                if let Some(t) = merge.ready() {
                    dock_caption(
                        &axis,
                        &mut p,
                        if Folder::parse(&paths[t]).is_some() {
                            "加入文件夹"
                        } else {
                            "创建文件夹"
                        },
                        slots[t].0,
                        s,
                        true,
                    );
                }
                if let Some(i) = label {
                    let name;
                    let display = if i >= app_count {
                        if extras[i - app_count].kind == widgets::Kind::Volume {
                            "滚轮调音量 · 点击切换设备"
                        } else {
                            extras[i - app_count].label.as_str()
                        }
                    } else {
                        if i >= paths.len() {
                            &live.labels[i - paths.len()]
                        } else {
                            name = apps::title(&paths[i]);
                            &name
                        }
                    };
                    if side {
                        dock_caption(&axis, &mut p, display, slots[i].0, s, false);
                    } else {
                        name_text(
                            &mut p,
                            display,
                            slots[i].0,
                            (label_top - 19.).clamp(14., 43.),
                            s,
                        );
                    }
                }
                if fold > 0. {
                    for c in p.data_mut() {
                        *c = (*c as f32 * (1. - fold)) as u8;
                    }
                }
            }
            // Keep the wake zone generous; only the visual handle shrinks.
            if fold > 0.55 {
                let t = ((fold - 0.55) / 0.45).min(1.);
                let opacity = t * t * (3. - 2. * t);
                let w = ((56. - 8. * opacity) * s).round();
                let h = (3. * s).round().max(2.);
                let x = ((width * s - w) * 0.5).round();
                let y = ((129. + pad) * s - h * 0.5).round();
                let (x, y, w, h) = if side {
                    let (u, _) = axis.point(0., 129. + pad);
                    ((u * s - h / 2.).round(), x, h, w)
                } else {
                    (x, y, w, h)
                };
                let radius = h.min(w) * 0.5;
                // Soft contact shadow keeps the single stroke legible on white.
                for (spread, alpha) in [(2., 12.), (1., 22.), (0.5, 46.)] {
                    let d = spread * s;
                    panel(
                        &mut p,
                        x - d,
                        y - d + 0.45 * s,
                        w + 2. * d,
                        h + 2. * d,
                        radius + d,
                        [0, 0, 0, (alpha * opacity) as u8],
                    );
                }
                panel(
                    &mut p,
                    x,
                    y,
                    w,
                    h,
                    radius,
                    [255, 255, 255, (164. * opacity) as u8],
                );
            }
            if preview {
                p.save_png(if frames == 0 {
                    "expanded.png"
                } else {
                    "folded.png"
                })
                .unwrap();
            }
            // Win32 passes clicks through alpha-zero pixels. Keep the gaps draggable.
            if !opt.backdrop && fold < 0.35 {
                let stride = p.width() as usize;
                let (x0, y0, dx, dy) = axis.rect(12., 60. - pad, width - 24., 62. + 2. * pad);
                for row in p
                    .data_mut()
                    .chunks_exact_mut(4 * stride)
                    .skip((y0 * s) as usize)
                    .take((dy * s) as usize)
                {
                    for px in row
                        .chunks_exact_mut(4)
                        .skip((x0 * s) as usize)
                        .take((dx * s) as usize)
                    {
                        if px[3] == 0 {
                            px[3] = 1;
                        }
                    }
                }
            }
            for c in p.data_mut().chunks_exact_mut(4) {
                c.swap(0, 2)
            }
            let b = Bitmap::new(size.cx, size.cy);
            copy_nonoverlapping(p.data().as_ptr(), b.data, p.data().len());
            let blend = BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: 1,
            };
            if UpdateLayeredWindow(
                h,
                null_mut(),
                &pos,
                &size,
                b.dc,
                &POINT { x: 0, y: 0 },
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                alert("绘制失败");
                break;
            }
            if IsWindowVisible(h) == 0 {
                ShowWindow(h, SW_SHOWNOACTIVATE);
            }
            dirty = false;
            if smoke {
                frames += 1;
                if frames == 1 {
                    leave = Instant::now() - Duration::from_secs(2);
                    fold = 1.;
                    opt.hide = true;
                    dirty = true;
                } else {
                    break;
                }
            }
        }
        if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
            break;
        }
        if memo.as_mut().is_some_and(|m| m.event(&msg)) {
            msg = zeroed();
            continue;
        }
        if let Some(panel) = audio_panel.as_mut().filter(|panel| msg.hwnd == panel.h) {
            if matches!(
                msg.message,
                WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEWHEEL | WM_KEYDOWN | 0x02a3
            ) {
                panel.event(&msg);
                if matches!(
                    msg.message,
                    WM_LBUTTONDOWN | WM_LBUTTONUP | WM_KEYDOWN | WM_MOUSEWHEEL
                ) || msg.message == WM_MOUSEMOVE && GetCapture() == panel.h
                {
                    for w in extras
                        .iter_mut()
                        .filter(|w| w.kind == widgets::Kind::Volume)
                    {
                        dirty |= w.refresh();
                    }
                }
                msg = zeroed();
                continue;
            }
        }
        if msg.hwnd == gui.h && msg.message == WM_DROPFILES {
            PostMessageW(h, WM_APP + 1, msg.wParam, 0);
            msg = zeroed();
            continue;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    drop(memo);
    drop(dock_menu);
    drop(pomodoro);
    drop(audio_panel);
    drop(tray_icon);
    drop(reg);
    drop(flight);
    snip::unbind(h);
    DestroyWindow(gui.h);
    drop(gui);
    DestroyWindow(h);
    if ole {
        windows::Win32::System::Ole::OleUninitialize();
    }
}
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture};

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Options {
    english: bool,
    guide_seen: bool,
    running: apps::Preferences,
    look: dock::Look,
    #[serde(default, deserialize_with = "widget_flags")]
    widgets: [bool; widgets::ALL.len()],
    style: manager::Style,
    shot: snip::Config,
    topmost: bool,

    hide: bool,
    compact: bool,
    still: bool,
    no_labels: bool,
    backdrop: bool,
    layout: Layout,
}

fn widget_flags<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<[bool; widgets::ALL.len()], D::Error> {
    let v: Vec<bool> = serde::Deserialize::deserialize(d)?;
    let mut a = [false; widgets::ALL.len()];
    for (b, value) in a.iter_mut().zip(v) {
        *b = value;
    }
    Ok(a)
}
fn wave(x: f32, i: usize) -> f32 {
    let d = (x - 47. - 56. * i as f32) / 105.;
    (1. - d * d).max(0.).powi(2)
}
fn relocate<T>(items: &mut Vec<T>, from: usize, to: usize) {
    let item = items.remove(from);
    items.insert(to, item);
}
fn ease(v: &mut f32, goal: f32, k: f32) -> bool {
    if *v == goal {
        return false;
    }
    *v += (goal - *v) * k;
    if (goal - *v).abs() < 0.012 {
        *v = goal
    }
    true
}

unsafe fn dock_caption(
    axis: &dock::Axis,
    p: &mut Pixmap,
    label: &str,
    center: f32,
    s: f32,
    action: bool,
) {
    if !axis.edge.side() {
        return caption(p, label, center, s, action);
    }
    let w = (203. * s).floor() as u32;
    let h = (30. * s).ceil() as u32 + 2;
    if w < 8 {
        return;
    }
    let mut tip = Pixmap::new(w, h).unwrap();
    caption(&mut tip, label, 101.5, s, action);
    let x = if axis.edge == dock::Edge::Left {
        p.width() - w
    } else {
        0
    };
    let y = (center * s - h as f32 / 2.).clamp(0., p.height().saturating_sub(h) as f32);
    p.draw_pixmap(
        x as i32,
        y as i32,
        tip.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}
// Prefer system sans-serif faces; keep the handwritten artwork for branding only.
unsafe fn name_text(p: &mut Pixmap, label: &str, cx: f32, cy: f32, s: f32) {
    const AA: usize = 3;
    let text = lang::tr(label);
    let chinese = text.chars().any(|c| matches!(c,'一'..='鿿'|'㐀'..='䶿'));
    let faces = if chinese {
        ["PingFang SC", "HarmonyOS Sans SC", "Microsoft YaHei UI"]
    } else {
        ["SF Pro Text", "Segoe UI Variable Text", "Segoe UI"]
    };
    let width = p.width().min((280. * s).ceil() as u32) as usize;
    let height = (28. * s).ceil() as usize;
    if width < 10 || height < 1 {
        return;
    }
    let stride = width * AA;
    let b = Bitmap::new(stride as i32, (height * AA) as i32);
    write_bytes(b.data, 0, stride * height * AA * 4);
    let mut font = null_mut();
    let mut old = null_mut();
    for (i, face) in faces.iter().enumerate() {
        let size = 14.;
        font = CreateFontW(
            -(size * s * AA as f32).round() as i32,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1,
            0,
            0,
            4,
            0,
            w(face).as_ptr(),
        );
        old = SelectObject(b.dc, font);
        let mut actual = [0u16; 64];
        GetTextFaceW(b.dc, 64, actual.as_mut_ptr());
        let actual = String::from_utf16_lossy(&actual);
        if i == 2 || actual.starts_with(face) || actual.starts_with("苹方") {
            break;
        }
        SelectObject(b.dc, old);
        DeleteObject(font);
    }
    SetTextColor(b.dc, 0xffffff);
    SetBkMode(b.dc, 1);
    let mut r = RECT {
        left: 6,
        top: 0,
        right: stride as i32 - 6,
        bottom: (height * AA) as i32,
    };
    DrawTextW(
        b.dc,
        w(text).as_ptr(),
        -1,
        &mut r,
        DT_SINGLELINE | DT_VCENTER | DT_CENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
    );
    GdiFlush();
    SelectObject(b.dc, old);
    DeleteObject(font);
    let mask = std::slice::from_raw_parts(b.data, stride * height * AA * 4);
    let mut glyph = Pixmap::new(width as _, height as _).unwrap();
    let (mut lo, mut hi) = (width, 0usize);
    for (i, out) in glyph.data_mut().chunks_exact_mut(4).enumerate() {
        let (x, y) = (i % width, i / width);
        let mut sum = 0u32;
        for dy in 0..AA {
            let j = ((y * AA + dy) * stride + x * AA) * 4 + 1;
            sum += mask[j] as u32 + mask[j + 4] as u32 + mask[j + 8] as u32;
        }
        if sum > 0 {
            lo = lo.min(x);
            hi = hi.max(x);
            out.fill(((sum + 4) / 9) as u8);
        }
    }
    if hi < lo {
        return;
    }
    let margin = ((p.width() as usize - (hi - lo + 1)) / 2).min(2) as i32;
    let left = ((cx * s).round() as i32 - width as i32 / 2).clamp(
        margin - lo as i32,
        p.width() as i32 - 1 - margin - hi as i32,
    );
    p.draw_pixmap(
        left,
        (cy * s - height as f32 / 2.).round() as i32,
        glyph.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}
// Rasterize a single line into a luminance mask so ClearType does not
// leave colored edges on the per-pixel alpha surface.
unsafe fn caption(p: &mut Pixmap, label: &str, center: f32, s: f32, action: bool) {
    if !action {
        return name_text(p, label, center, 14., s);
    }
    let width = p.width() as i32;
    let height = (27. * s).ceil() as i32;
    let b = Bitmap::new(width, height);
    write_bytes(b.data, 0, (width * height * 4) as usize);
    let font = CreateFontW(
        -(13. * s).round() as i32,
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
    let old = SelectObject(b.dc, font);
    SetTextColor(b.dc, 0xffffff);
    SetBkMode(b.dc, 1);
    let t = w(lang::tr(label));
    let mut extent: SIZE = zeroed();
    GetTextExtentPoint32W(b.dc, t.as_ptr(), (t.len() - 1) as _, &mut extent);
    let pad = (10. * s) as i32;
    let a = (extent.cx + 2 * pad).min(width - 4).max(1);
    let left = ((center * s) as i32 - a / 2).clamp(2, width - a - 2);
    let mut r = RECT {
        left: left + pad,
        top: 0,
        right: left + a - pad,
        bottom: height,
    };
    DrawTextW(
        b.dc,
        t.as_ptr(),
        -1,
        &mut r,
        DT_SINGLELINE | DT_VCENTER | DT_CENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
    );
    GdiFlush();
    SelectObject(b.dc, old);
    DeleteObject(font);
    if action {
        panel(
            p,
            left as _,
            1.,
            a as _,
            height as f32,
            9. * s,
            [29, 33, 41, 255],
        );
    }
    let mask = std::slice::from_raw_parts(b.data, (width * height * 4) as usize);
    for (dst, src) in p.data_mut()[width as usize * 4..]
        .chunks_exact_mut(4)
        .zip(mask.chunks_exact(4))
    {
        let m = src[1] as u32;
        if m > 0 {
            for c in &mut dst[..3] {
                *c = (((*c as u32) * (255 - m) + m * 249) / 255) as u8;
            }
            dst[3] = (m + (dst[3] as u32 * (255 - m) + 127) / 255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plain_caption() {
        let mut p = Pixmap::new(240, 36).unwrap();
        unsafe {
            caption(&mut p, "WaverDock", 120., 1., false);
        }
        if let Ok(path) = std::env::var("WAVER_FONT_PREVIEW") {
            let mut sample = Pixmap::new(460, 100).unwrap();
            sample.fill(tiny_skia::Color::from_rgba8(28, 28, 31, 255));
            unsafe {
                name_text(&mut sample, "WaverDock", 115., 44., 1.5);
                name_text(&mut sample, "文件资源管理器", 115., 21., 1.5);
            }
            sample.save_png(path).unwrap();
        }
        assert!(p.pixels().iter().any(|v| v.alpha() > 0));
        assert!(p.pixels().iter().all(|v| v.red().abs_diff(v.alpha()) <= 6));
    }
    #[test]
    fn falloff() {
        assert_eq!(wave(103., 1), 1.);
        assert_eq!(wave(103., 0), wave(103., 2));
        assert!(wave(103., 0) > 0.);
        assert_eq!(wave(103., 3), 0.);
    }
    #[test]
    fn order() {
        let mut values = vec![0, 1, 2, 3];
        relocate(&mut values, 0, 3);
        assert_eq!(values, [1, 2, 3, 0]);
        relocate(&mut values, 3, 1);
        assert_eq!(values, [1, 0, 2, 3]);
    }
    #[test]
    fn settles() {
        let mut z = 0.;
        for goal in [1., 0.] {
            for _ in 0..35 {
                ease(&mut z, goal, 0.22);
            }
            assert_eq!(z, goal);
        }
    }
    #[test]
    fn defaults() {
        let opts: Options = serde_json::from_str(r#"{"light":true}"#).unwrap();
        assert!(!opts.hide);
        assert!(serde_json::to_value(opts).unwrap().get("light").is_none());
    }
}

fn shadow(icon: &Pixmap) -> Pixmap {
    let mut p = Pixmap::new(64, 64).unwrap();
    for (i, px) in icon.data().chunks_exact(4).enumerate() {
        p.data_mut()[((8 + i / 48) * 64 + 8 + i % 48) * 4 + 3] = px[3];
    }
    for step in [4, 256, 4, 256] {
        let prev = p.data().to_vec();
        for y in 4..60 {
            for x in 4..60 {
                let at = (y * 64 + x) * 4 + 3;
                let v = (0..7)
                    .map(|i| prev[at + i * step - 3 * step] as u32)
                    .sum::<u32>();
                p.data_mut()[at] = (v / 7) as u8;
            }
        }
    }
    p
}

unsafe fn set_topmost(h: HWND, enabled: bool) -> bool {
    SetWindowPos(
        h,
        if enabled {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        },
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
    ) != 0
}
#[test]
fn topmost_toggle() {
    unsafe {
        let h = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW,
            w("STATIC").as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            60,
            20,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!h.is_null());
        let pinned = || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
        assert!(!pinned());
        for on in [true, false] {
            assert!(set_topmost(h, on));
            assert_eq!(pinned(), on);
        }
        DestroyWindow(h);
    }
}
#[test]
fn migrate_gallery() {
    let opt: Options =
        serde_json::from_str(r#"{"widgets":[true,false,true],"topmost":true}"#).unwrap();
    assert_eq!(
        opt.widgets,
        [true, false, true, false, false, false, false, false]
    );
    assert!(opt.topmost);
}
