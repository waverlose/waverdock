use super::*;
use crate::lang::pick;
use std::{
    fs,
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    sync::mpsc,
};
use windows_sys::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows_sys::Win32::{Networking::WinHttp::*, Security::Cryptography::*};
fn version(s: &str) -> Option<[u32; 3]> {
    s.trim()
        .split('.')
        .map(str::parse)
        .collect::<std::result::Result<Vec<_>, _>>()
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
pub const POLL: usize = 96;
const ROOT: &str = "/waverlose/waverdock/releases";
const MAX_SETUP: usize = 64 * 1024 * 1024;
type Result<T> = std::result::Result<T, Failure>;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Failure {
    Network,
    Manifest,
    Verify,
    Storage,
    Launch,
}
#[derive(Debug, Clone)]
struct Release {
    number: [u32; 3],
    digest: String,
}
impl Release {
    fn name(&self) -> String {
        let [a, b, c] = self.number;
        format!("{a}.{b}.{c}")
    }
    fn file(&self) -> String {
        format!("WaverDock-Setup-{}-x64.exe", self.name())
    }
    fn path(&self) -> String {
        format!("{ROOT}/download/v{}/{}", self.name(), self.file())
    }
    fn parse(data: &[u8]) -> Result<Self> {
        let text = std::str::from_utf8(data).map_err(|_| Failure::Manifest)?;
        let mut found = None;
        for line in text.trim_start_matches('\u{feff}').lines() {
            let mut fields = line.split_whitespace();
            let (Some(sum), Some(file)) = (fields.next(), fields.next()) else {
                continue;
            };
            let Some(v) = file
                .trim_start_matches('*')
                .strip_prefix("WaverDock-Setup-")
                .and_then(|s| s.strip_suffix("-x64.exe"))
            else {
                continue;
            };
            if found.is_some()
                || fields.next().is_some()
                || sum.len() != 64
                || !sum.bytes().all(|x| x.is_ascii_hexdigit())
            {
                return Err(Failure::Manifest);
            }
            let release = Self {
                number: version(v).ok_or(Failure::Manifest)?,
                digest: sum.to_ascii_lowercase(),
            };
            if release.name() != v {
                return Err(Failure::Manifest);
            }
            found = Some(release);
        }
        found.ok_or(Failure::Manifest)
    }
}
struct Internet(*mut std::ffi::c_void);
impl Internet {
    fn new(h: *mut std::ffi::c_void) -> Result<Self> {
        if h.is_null() {
            Err(Failure::Network)
        } else {
            Ok(Self(h))
        }
    }
}
impl Drop for Internet {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
unsafe fn query(req: &Internet, key: u32) -> Option<u32> {
    let mut n = 0u32;
    let mut len = 4;
    (WinHttpQueryHeaders(
        req.0,
        key | WINHTTP_QUERY_FLAG_NUMBER,
        null(),
        (&mut n as *mut u32).cast(),
        &mut len,
        null_mut(),
    ) != 0)
        .then_some(n)
}
// Fixed origin; redirects to GitHub's asset CDN must stay on HTTPS.
fn get(path: &str, limit: usize, mut progress: impl FnMut(u8)) -> Result<Vec<u8>> {
    unsafe {
        let session = Internet::new(WinHttpOpen(
            w(concat!("WaverDock/", env!("CARGO_PKG_VERSION"))).as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        if WinHttpSetTimeouts(session.0, 8000, 12000, 15000, 25000) == 0 {
            return Err(Failure::Network);
        }
        let conn = Internet::new(WinHttpConnect(session.0, w("github.com").as_ptr(), 443, 0))?;
        let req = Internet::new(WinHttpOpenRequest(
            conn.0,
            w("GET").as_ptr(),
            w(path).as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE | WINHTTP_FLAG_REFRESH,
        ))?;
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
        if WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&policy as *const u32).cast(),
            4,
        ) == 0
            || WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
            || query(&req, WINHTTP_QUERY_STATUS_CODE) != Some(200)
        {
            return Err(Failure::Network);
        }
        let total = query(&req, WINHTTP_QUERY_CONTENT_LENGTH).map(|v| v as usize);
        if total.is_some_and(|n| n == 0 || n > limit) {
            return Err(Failure::Verify);
        }
        let mut data = Vec::with_capacity(total.unwrap_or(4096));
        let mut buf = [0u8; 32768];
        let mut last = 0;
        let started = Instant::now();
        loop {
            let mut n = 0;
            if started.elapsed() > Duration::from_secs(180)
                || WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) == 0
            {
                return Err(Failure::Network);
            }
            if n == 0 {
                break;
            }
            if data.len() + n as usize > limit {
                return Err(Failure::Verify);
            }
            data.extend_from_slice(&buf[..n as usize]);
            if let Some(size) = total {
                let percent = (data.len() as u64 * 100 / size as u64).min(99) as u8;
                if percent >= last + 2 {
                    last = percent;
                    progress(percent);
                }
            }
        }
        if data.is_empty() || total.is_some_and(|n| n != data.len()) {
            return Err(Failure::Network);
        }
        Ok(data)
    }
}
fn check() -> Result<Release> {
    // Use the existing checksum asset, not the rate-limited anonymous REST API.
    let manifest = get(
        &format!("{ROOT}/latest/download/SHA256SUMS.txt"),
        16 * 1024,
        |_| {},
    )?;
    Release::parse(&manifest)
}
fn validate(data: &[u8], release: &Release) -> Result<()> {
    if data.is_empty() || data.len() > MAX_SETUP {
        return Err(Failure::Verify);
    }
    let mut digest = [0u8; 32];
    if unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            null(),
            0,
            data.as_ptr(),
            data.len() as u32,
            digest.as_mut_ptr(),
            32,
        )
    } < 0
    {
        return Err(Failure::Verify);
    }
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    if hex != release.digest {
        return Err(Failure::Verify);
    }
    Ok(())
}
struct Package {
    release: Release,
    path: PathBuf,
    launched: bool,
}
impl Drop for Package {
    fn drop(&mut self) {
        if !self.launched {
            let _ = fs::remove_file(&self.path);
            if let Some(dir) = self.path.parent() {
                let _ = fs::remove_dir(dir);
            }
        }
    }
}
impl Package {
    fn download(release: Release, progress: impl FnMut(u8)) -> Result<Self> {
        let bytes = get(&release.path(), MAX_SETUP, progress)?;
        validate(&bytes, &release)?;
        let mut random = [0u8; 16];
        if unsafe {
            BCryptGenRandom(
                null_mut(),
                random.as_mut_ptr(),
                16,
                BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        } < 0
        {
            return Err(Failure::Storage);
        }
        let dir =
            std::env::temp_dir().join(format!("WaverDock-{:032x}", u128::from_le_bytes(random)));
        fs::create_dir(&dir).map_err(|_| Failure::Storage)?;
        let path = dir.join(release.file());
        let mut f = fs::File::create_new(&path).map_err(|_| Failure::Storage)?;
        let package = Self {
            release,
            path,
            launched: false,
        };
        f.write_all(&bytes)
            .and_then(|_| f.sync_all())
            .map_err(|_| Failure::Storage)?;
        drop(f);
        drop(bytes);
        package.lock_verified()?;
        Ok(package)
    }
    fn lock_verified(&self) -> Result<fs::File> {
        use std::os::windows::ffi::OsStrExt;
        let mut lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&self.path)
            .map_err(|_| Failure::Storage)?;
        let mut bytes = Vec::new();
        (&mut lock)
            .take(MAX_SETUP as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Failure::Storage)?;
        validate(&bytes, &self.release)?;
        let wide: Vec<_> = self.path.as_os_str().encode_wide().chain([0]).collect();
        if unsafe { inspect(&wide) } != Some(self.release.number) {
            return Err(Failure::Verify);
        }
        Ok(lock)
    }
    fn launch(&mut self) -> Result<()> {
        if !newer(&self.release) {
            return Err(Failure::Verify);
        }
        let _guard = self.lock_verified()?;
        let exe = std::env::current_exe().map_err(|_| Failure::Launch)?;
        let dir = exe.parent().ok_or(Failure::Launch)?;
        let mut arg = std::ffi::OsString::from("/DIR=");
        arg.push(dir);
        let mut cmd = std::process::Command::new(&self.path);
        cmd.args(["/SILENT", "/SP-", "/NORESTART", "/WDUPDATE=1"])
            .arg(arg);
        if !dir.join("unins000.dat").is_file() {
            cmd.arg("/WDPORTABLE=1");
        }
        cmd.spawn().map_err(|_| Failure::Launch)?;
        self.launched = true;
        Ok(())
    }
}
fn newer(r: &Release) -> bool {
    version(env!("CARGO_PKG_VERSION")).is_some_and(|v| r.number > v)
}

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Checking,
    Latest,
    Available(Release),
    Downloading(u8),
    Ready(Package),
    Error(Failure),
}
enum Event {
    Progress(u8),
    Finished(Result<State>),
}
#[derive(Default)]
pub struct Updater {
    state: State,
    rx: Option<mpsc::Receiver<Event>>,
}
impl Updater {
    pub fn text(&self) -> (&'static str, String) {
        use State::*;
        let check = pick("检查更新", "Check for updates");
        match &self.state {
            Idle => (check, String::new()),
            Checking => (pick("检查中…", "Checking…"), String::new()),
            Latest => (check, pick("已是最新版本", "You're up to date").into()),
            Available(r) => (
                pick("下载更新", "Download"),
                format!("{}  {}", pick("发现新版本", "New version"), r.name()),
            ),
            Downloading(n) => (
                pick("下载中…", "Downloading…"),
                if *n == 0 {
                    String::new()
                } else {
                    format!("{n}%")
                },
            ),
            Ready(p) => (
                pick("重启并更新", "Restart & update"),
                format!(
                    "{}  ·  {}",
                    p.release.name(),
                    pick(
                        "已校验，更新前请保存工作",
                        "Verified. Save your work before restarting."
                    )
                ),
            ),
            Error(e) => (
                pick("重新检查", "Retry"),
                match e {
                    Failure::Network => pick(
                        "无法连接 GitHub，请稍后重试",
                        "Can't reach GitHub. Please try again.",
                    ),
                    Failure::Manifest => {
                        pick("无法读取版本信息", "Release information unavailable")
                    }
                    Failure::Verify => pick(
                        "安装包校验失败，已停止更新",
                        "Verification failed. Update stopped.",
                    ),
                    Failure::Storage => pick(
                        "无法读写安装包，请检查磁盘空间",
                        "Can't access the download. Check disk space.",
                    ),
                    Failure::Launch => pick("安装程序启动失败", "Could not start setup"),
                }
                .into(),
            ),
        }
    }
    pub fn ready(&self) -> bool {
        matches!(self.state, State::Ready(_))
    }
    pub unsafe fn click(&mut self, h: HWND) -> bool {
        if self.rx.is_some() {
            return false;
        }
        if let State::Ready(pkg) = &mut self.state {
            match pkg.launch() {
                Ok(()) => return true,
                Err(e) => self.state = State::Error(e),
            }
            return false;
        }
        let download = if let State::Available(r) = &self.state {
            Some(r.clone())
        } else {
            None
        };
        self.state = if download.is_some() {
            State::Downloading(0)
        } else {
            State::Checking
        };
        let (tx, rx) = mpsc::channel();
        if SetTimer(h, POLL, 150, None) == 0 {
            self.state = State::Error(Failure::Launch);
            return false;
        }
        self.rx = Some(rx);
        let _ = std::thread::Builder::new()
            .name("release-check".into())
            .spawn(move || {
                let outcome = if let Some(r) = download {
                    Package::download(r, |n| {
                        let _ = tx.send(Event::Progress(n));
                    })
                    .map(State::Ready)
                } else {
                    check().map(|r| {
                        if newer(&r) {
                            State::Available(r)
                        } else {
                            State::Latest
                        }
                    })
                };
                let _ = tx.send(Event::Finished(outcome));
            });
        false
    }
    pub unsafe fn poll(&mut self, h: HWND) -> bool {
        let Some(rx) = &self.rx else { return false };
        let mut changed = false;
        loop {
            match rx.try_recv() {
                Ok(Event::Progress(n)) => {
                    self.state = State::Downloading(n);
                    changed = true;
                }
                Ok(Event::Finished(result)) => {
                    self.state = result.unwrap_or_else(State::Error);
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => return changed,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.state = State::Error(Failure::Network);
                    break;
                }
            }
        }
        KillTimer(h, POLL);
        self.rx = None;
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manifest_and_hash() {
        let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let r = Release::parse(
            format!("{hash}  WaverDock-Setup-0.99.0-x64.exe\r\n{hash}  WaverDock-0.99.0.zip")
                .as_bytes(),
        )
        .unwrap();
        assert!(newer(&r));
        assert!(validate(b"abc", &r).is_ok());
        assert_eq!(validate(b"abd", &r), Err(Failure::Verify));
        for v in ["../v1", "1.2", "1.0.0-beta", "1.2.03", "1.2.3/evil"] {
            assert!(
                Release::parse(format!("{hash}  WaverDock-Setup-{v}-x64.exe").as_bytes()).is_err()
            );
        }
        assert!(Release::parse(b"oops WaverDock-Setup-0.99.0-x64.exe").is_err());
        assert!(version("0.16.10") > version("0.16.9"));
    }
    #[test]
    fn live_release_if_requested() {
        if std::env::var_os("WAVER_LIVE_RELEASE").is_none() {
            return;
        }
        let r = check().unwrap();
        println!("GitHub stable {}", r.name());
        let p = Package::download(r, |_| {}).unwrap();
        assert!(p.lock_verified().is_ok());
        fs::write(&p.path, b"bad").unwrap();
        assert!(matches!(p.lock_verified(), Err(Failure::Verify)));
    }
}
