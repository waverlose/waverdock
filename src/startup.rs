// Register only when the user flips the switch. Do not mirror the switch
// into portable settings.json: another account or copy may differ.
use super::w;
use std::{io, os::windows::ffi::OsStrExt, path::Path, ptr::null_mut};
use windows_sys::Win32::{Foundation::*, System::Registry::*};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE: &str = "WaverDock";
pub const ARG: &str = "--background";

fn command(path: &Path) -> Vec<u16> {
    let mut cmd = vec![b'"' as u16];
    cmd.extend(path.as_os_str().encode_wide());
    cmd.extend(w(&format!("\" {ARG}")));
    cmd
}

fn read(key: &str) -> io::Result<Option<Vec<u16>>> {
    let mut buf = [0u16; 1024];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w(key).as_ptr(),
            w(VALUE).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    match status {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
        ERROR_SUCCESS => Ok(Some(buf[..size as usize / 2].to_vec())),
        _ => Err(io::Error::from_raw_os_error(status as i32)),
    }
}
pub fn enabled() -> io::Result<bool> {
    Ok(read(KEY)?.as_ref() == Some(&command(&std::env::current_exe()?)))
}

fn update(key: &str, path: &Path, enable: bool) -> io::Result<()> {
    let cmd = command(path);
    let before = read(key)?;
    if before.as_ref().is_some_and(|s| s != &cmd) {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "已有其他位置的 WaverDock 启动项，未覆盖。",
        ));
    }
    if before.is_some() == enable {
        return Ok(());
    }
    let status = if enable {
        if cmd.len() > 260 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "程序路径过长，请移到较短路径。",
            ));
        }
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                w(key).as_ptr(),
                w(VALUE).as_ptr(),
                REG_SZ,
                cmd.as_ptr().cast(),
                (cmd.len() * 2) as u32,
            )
        }
    } else {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, w(key).as_ptr(), w(VALUE).as_ptr()) }
    };
    if status != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    if (read(key)?.as_ref() == Some(&cmd)) != enable {
        return Err(io::Error::other("Windows 未保存启动项。"));
    }
    Ok(())
}
pub fn set(enable: bool) -> io::Result<()> {
    update(KEY, &std::env::current_exe()?, enable)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_round_trip() {
        // Never test against the real login key.
        let k = format!(
            r"Software\WaverDockTest-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let p = Path::new(r"C:\桌面 软件\DriftDock.exe");
        assert_eq!(
            String::from_utf16_lossy(&command(p)),
            "\"C:\\桌面 软件\\DriftDock.exe\" --background\0"
        );
        assert!(read(&k).unwrap().is_none());
        update(&k, p, true).unwrap();
        assert!(update(&k, Path::new(r"C:\other.exe"), false).is_err());
        assert_eq!(read(&k).unwrap(), Some(command(p)));
        update(&k, p, false).unwrap();
        assert!(read(&k).unwrap().is_none());
        assert_eq!(
            unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, w(&k).as_ptr()) },
            ERROR_SUCCESS
        );
    }
}
