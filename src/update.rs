use super::*;
use crate::lang::pick;
use windows_sys::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows_sys::Win32::UI::Controls::Dialogs::*;
fn version(s: &str) -> Option<[u32; 3]> {
    s.trim()
        .split('.')
        .map(str::parse)
        .collect::<Result<Vec<_>, _>>()
        .ok()?
        .try_into()
        .ok()
}
// Only inspect resources as data. Metadata identifies the product, not its publisher.
unsafe fn inspect(file: &[u16]) -> Option<[u32; 3]> {
    let size = GetFileVersionInfoSizeW(file.as_ptr(), null_mut());
    if size == 0 || size > 4_194_304 {
        return None;
    }
    let mut data = vec![0u32; size.div_ceil(4) as usize];
    let block = data.as_mut_ptr().cast();
    if GetFileVersionInfoW(file.as_ptr(), 0, size, block) == 0 {
        return None;
    }
    let query = |key: &str| {
        let mut p = null_mut();
        let mut n = 0;
        if VerQueryValueW(block, w(key).as_ptr(), &mut p, &mut n) == 0 || p.is_null() {
            return None;
        }
        Some((p.cast::<u16>(), n as usize))
    };
    let (codes, len) = query(r"\VarFileInfo\Translation")?;
    if len < 4 {
        return None;
    }
    let field = |key: &str| {
        let (p, n) = query(&format!(
            r"\StringFileInfo\{:04x}{:04x}\{}",
            *codes,
            *codes.add(1),
            key
        ))?;
        Some(
            String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
                .trim_end_matches('\0')
                .trim()
                .to_owned(),
        )
    };
    if field("ProductName")? != "WaverDock" || field("FileDescription")? != "WaverDock Setup" {
        return None;
    }
    version(&field("ProductVersion")?)
}
pub unsafe fn select(h: HWND) -> bool {
    let mut buf = vec![0u16; 32768];
    let filter = w("WaverDock Setup (*.exe)\0*.exe\0");
    let title = w(pick("选择本地安装包", "Choose local installer"));
    let mut dlg: OPENFILENAMEW = zeroed();
    dlg.lStructSize = size_of::<OPENFILENAMEW>() as _;
    dlg.hwndOwner = h;
    dlg.lpstrFilter = filter.as_ptr();
    dlg.lpstrTitle = title.as_ptr();
    dlg.lpstrFile = buf.as_mut_ptr();
    dlg.nMaxFile = buf.len() as u32;
    dlg.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER;
    if GetOpenFileNameW(&mut dlg) == 0 {
        return false;
    }
    let path =
        String::from_utf16_lossy(&buf[..buf.iter().position(|x| *x == 0).unwrap_or(buf.len())]);
    if !path.to_ascii_lowercase().ends_with(".exe") || path.starts_with(r"\\") {
        alert(pick(
            "请选择本机上的 EXE 安装包。",
            "Choose a local EXE installer.",
        ));
        return false;
    }
    let Some(v) = inspect(&buf) else {
        alert(pick(
            "无法识别此 WaverDock 安装包。",
            "Not a recognized WaverDock installer.",
        ));
        return false;
    };
    if v <= version(env!("CARGO_PKG_VERSION")).unwrap() {
        alert(pick(
            "所选版本不高于当前版本。",
            "This installer is not newer.",
        ));
        return false;
    }
    let msg = format!(
        "WaverDock {} → {}.{}.{}\n\n{}\n\n{}",
        env!("CARGO_PKG_VERSION"),
        v[0],
        v[1],
        v[2],
        path,
        pick(
            "未验证发布者。仅在信任来源时继续。退出并启动安装包？",
            "Publisher not verified. Continue only if you trust this source. Exit and run setup?"
        )
    );
    if MessageBoxW(
        h,
        w(&msg).as_ptr(),
        w("WaverDock").as_ptr(),
        MB_YESNO | MB_DEFBUTTON2,
    ) != IDYES
    {
        return false;
    }
    // Keep upgrades in the current installation, including custom paths.
    // Pass one argument directly, without shell parsing.
    let mut setup = std::process::Command::new(&path);
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let mut arg = std::ffi::OsString::from("/DIR=");
            arg.push(dir);
            setup.arg(arg);
        }
    }
    if setup.spawn().is_err() {
        alert(pick("安装包启动失败。", "Could not launch setup."));
        return false;
    }
    true
}
#[test]
fn compare_versions() {
    assert!(version("0.16.0") > version("0.9.12"));
    assert!(version("1.0").is_none());
    if let Ok(p) = std::env::var("WAVER_TEST_SETUP") {
        unsafe {
            assert_eq!(inspect(&w(&p)), version(env!("CARGO_PKG_VERSION")));
        }
    }
}
