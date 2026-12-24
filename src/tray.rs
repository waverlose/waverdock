use super::*;
use std::sync::atomic::{AtomicU32, Ordering};
pub const CALLBACK: u32 = WM_APP + 87;
pub const REFRESH: u32 = WM_APP + 88;
static TASKBAR: AtomicU32 = AtomicU32::new(0);
pub fn restarted(m: u32) -> bool {
    m != 0 && m == TASKBAR.load(Ordering::Relaxed)
}
pub struct Tray(NOTIFYICONDATAW);
impl Tray {
    pub unsafe fn new(owner: HWND) -> Self {
        TASKBAR.store(
            RegisterWindowMessageW(w("TaskbarCreated").as_ptr()),
            Ordering::Relaxed,
        );
        let mut data: NOTIFYICONDATAW = zeroed();
        data.cbSize = size_of_val(&data) as u32;
        data.hWnd = owner;
        data.uID = 1;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = CALLBACK;
        data.hIcon = LoadIconW(GetModuleHandleW(null()), 1usize as _);
        let tip = w("WaverDock");
        data.szTip[..tip.len()].copy_from_slice(&tip);
        let tray = Self(data);
        tray.register();
        tray
    }
    pub unsafe fn notify(&self, body: &str) {
        let mut data = self.0;
        data.uFlags = NIF_INFO;
        let title = w(lang::pick("WaverDock · 番茄钟", "WaverDock · Pomodoro"));
        data.szInfoTitle[..title.len()].copy_from_slice(&title);
        let msg = w(body);
        if msg.len() <= data.szInfo.len() {
            data.szInfo[..msg.len()].copy_from_slice(&msg);
            data.dwInfoFlags = NIIF_NOSOUND;
            Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }
    pub unsafe fn register(&self) {
        if Shell_NotifyIconW(NIM_ADD, &self.0) == 0 && Shell_NotifyIconW(NIM_MODIFY, &self.0) == 0 {
            SetTimer(self.0.hWnd, 87, 5000, None);
        } else {
            KillTimer(self.0.hWnd, 87);
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            KillTimer(self.0.hWnd, 87);
            Shell_NotifyIconW(NIM_DELETE, &self.0);
        }
    }
}
pub unsafe fn menu(h: HWND) -> i32 {
    let m = CreatePopupMenu();
    if m.is_null() {
        return 0;
    }
    AppendMenuW(m, MF_STRING, 1, w(lang::tr("打开 WaverDock")).as_ptr());
    AppendMenuW(
        m,
        MF_STRING,
        3,
        w(lang::pick("兼容模式打开界面", "Open in compatibility mode")).as_ptr(),
    );
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    AppendMenuW(m, MF_STRING, 2, w(lang::tr("退出 WaverDock")).as_ptr());
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    SetForegroundWindow(h);
    let id = TrackPopupMenu(
        m,
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RIGHTALIGN,
        pt.x,
        pt.y,
        0,
        h,
        null(),
    );
    DestroyMenu(m);
    PostMessageW(h, WM_NULL, 0, 0);
    id
}
