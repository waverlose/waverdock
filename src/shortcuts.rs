use super::*;
pub const SYSTEM: [(&str, &str); 6] = [
    ("此电脑", dock::COMPUTER),
    ("回收站", "::{645FF040-5081-101B-9F08-00AA002F954E}"),
    ("控制面板", "::{26EE0668-A00A-44D7-9371-BEB064C98683}"),
    ("网络", "::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}"),
    ("用户文件夹", "::{59031A47-3F72-44A7-89C5-5595FE6B30EE}"),
    ("库", "::{031E4825-7B94-4DC3-B131-E946B44C8DD5}"),
];
pub fn system(path: &str) -> Option<(&'static str, &'static str)> {
    SYSTEM
        .iter()
        .copied()
        .find(|(_, id)| id.eq_ignore_ascii_case(path))
}
pub fn title(path: &str) -> &str {
    if let Some((name, _)) = system(path) {
        return name;
    }
    let name = std::path::Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(path);
    match name {
        "explorer" => "文件资源管理器",
        "notepad" => "记事本",
        "calc" => "计算器",
        "mspaint" => "画图",
        "control" => "控制面板",
        "msedge" => "Microsoft Edge",
        _ => name,
    }
}
pub unsafe fn open(h: HWND, path: &str) -> bool {
    let (exe, args) = if let Some((_, id)) = system(path) {
        let mut sys = [0u16; 512];
        let len = windows_sys::Win32::System::SystemInformation::GetWindowsDirectoryW(
            sys.as_mut_ptr(),
            sys.len() as _,
        ) as usize;
        if len == 0 || len >= sys.len() {
            return false;
        }
        (
            w(&format!(
                r"{}\explorer.exe",
                String::from_utf16_lossy(&sys[..len])
            )),
            Some(w(&format!("shell:{id}"))),
        )
    } else {
        (w(path), None)
    };
    ShellExecuteW(
        h,
        null(),
        exe.as_ptr(),
        args.as_ref().map_or(null(), |a| a.as_ptr()),
        null(),
        SW_SHOWNORMAL,
    ) as usize
        > 32
}
pub unsafe fn browse(parent: HWND, folder: bool) -> windows::core::Result<String> {
    picker(parent, folder, false)
}
pub unsafe fn browse_icon(parent: HWND) -> windows::core::Result<String> {
    picker(parent, false, true)
}
unsafe fn picker(parent: HWND, folder: bool, art: bool) -> windows::core::Result<String> {
    use windows::{
        core::PCWSTR,
        Win32::{
            System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER},
            UI::Shell::{
                FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
                FOS_NOCHANGEDIR, FOS_NODEREFERENCELINKS, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
            },
        },
    };
    let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
    dlg.SetOptions(
        dlg.GetOptions()?
            | FOS_FORCEFILESYSTEM
            | FOS_NOCHANGEDIR
            | FOS_NODEREFERENCELINKS
            | if folder {
                FOS_PICKFOLDERS
            } else {
                FOS_FILEMUSTEXIST
            },
    )?;
    let label = w(lang::pick("图标与图片", "Icons and images"));
    let pattern = w("*.png;*.ico;*.jpg;*.jpeg;*.bmp");
    if art {
        dlg.SetFileTypes(&[windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC {
            pszName: PCWSTR(label.as_ptr()),
            pszSpec: PCWSTR(pattern.as_ptr()),
        }])?;
        dlg.SetTitle(PCWSTR(w(lang::tr("更换图标")).as_ptr()))?;
    } else {
        dlg.SetTitle(PCWSTR(
            w(lang::tr(if folder {
                "选择文件夹"
            } else {
                "选择文件或快捷方式"
            }))
            .as_ptr(),
        ))?;
        dlg.SetOkButtonLabel(PCWSTR(w(lang::tr("添加")).as_ptr()))?;
    }
    dlg.Show(Some(windows::Win32::Foundation::HWND(parent)))?;
    let raw = dlg.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
    let path = raw.to_string();
    CoTaskMemFree(Some(raw.0.cast()));
    Ok(path?)
}
#[test]
fn locations_resolve() {
    use windows::Win32::{
        System::Ole::{OleInitialize, OleUninitialize},
        UI::Shell::{IShellItem, SHCreateItemFromParsingName},
    };
    unsafe {
        OleInitialize(None).unwrap();
        for (name, id) in SYSTEM {
            let _item: IShellItem =
                SHCreateItemFromParsingName(windows::core::PCWSTR(w(id).as_ptr()), None)
                    .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(title(id), name);
        }
        OleUninitialize();
    }
    assert!(system("::{unlisted}").is_none());
}
