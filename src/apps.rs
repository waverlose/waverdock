use super::*;
use std::collections::HashSet;
use windows_sys::Win32::{
    Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
    System::Threading::*,
};

const PREFIX: &str = "waverdock://group/";
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Folder {
    pub name: String,
    pub apps: Vec<String>,
}
impl Folder {
    pub fn parse(s: &str) -> Option<Self> {
        let f: Self = serde_json::from_str(s.strip_prefix(PREFIX)?).ok()?;
        (f.apps.len() >= 2 && f.apps.iter().all(|p| !p.starts_with(PREFIX))).then_some(f)
    }
    pub fn encode(&self) -> String {
        format!("{PREFIX}{}", serde_json::to_string(self).unwrap())
    }
    pub fn merge(pins: &mut Vec<String>, from: usize, to: usize) -> bool {
        if from == to
            || from >= pins.len()
            || to >= pins.len()
            || Self::parse(&pins[from]).is_some()
        {
            return false;
        }
        let mut f = Self::parse(&pins[to]).unwrap_or_else(|| Self {
            name: "应用文件夹".into(),
            apps: vec![pins[to].clone()],
        });
        f.apps.push(pins[from].clone());
        pins[to] = f.encode();
        pins.remove(from);
        true
    }
    pub fn take_out(pins: &mut Vec<String>, index: usize, member: usize, remove: bool) -> bool {
        let Some(mut f) = pins.get(index).and_then(|p| Self::parse(p)) else {
            return false;
        };
        if member >= f.apps.len() || (!remove && pins.len() >= 16) {
            return false;
        }
        let p = f.apps.remove(member);
        pins[index] = if f.apps.len() == 1 {
            f.apps.pop().unwrap()
        } else {
            f.encode()
        };
        if !remove {
            pins.insert(index + 1, p);
        }
        true
    }
}
pub fn title(path: &str) -> String {
    Folder::parse(path).map_or_else(|| shortcuts::title(path).to_string(), |f| f.name)
}
pub fn flattened(pins: &[String]) -> Vec<String> {
    pins.iter()
        .flat_map(|p| Folder::parse(p).map_or_else(|| vec![p.clone()], |f| f.apps))
        .collect()
}
pub unsafe fn artwork(path: &str) -> AppIcon {
    let Some(f) = Folder::parse(path) else {
        return icon(path);
    };
    let mut p = Pixmap::new(192, 192).unwrap();
    panel(&mut p, 2., 2., 188., 188., 46., [239, 240, 248, 205]);
    panel(&mut p, 5., 5., 182., 182., 43., [52, 54, 64, 172]);
    for (i, s) in f.apps.iter().take(4).enumerate() {
        icon(s).paint(
            &mut p,
            21. + 82. * (i % 2) as f32,
            21. + 82. * (i / 2) as f32,
            68.,
            0,
        );
    }
    AppIcon::new(p)
}

#[derive(Default)]
pub struct Merge {
    candidate: Option<(usize, Instant)>,
}
impl Merge {
    pub fn track(&mut self, target: Option<usize>) {
        if target != self.candidate.map(|v| v.0) {
            self.candidate = target.map(|i| (i, Instant::now()));
        }
    }
    pub fn ready(&self) -> Option<usize> {
        self.candidate
            .filter(|v| v.1.elapsed() >= Duration::from_millis(420))
            .map(|v| v.0)
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Preferences {
    pub enabled: bool,
    pub limit: usize,
    pub hidden: Vec<String>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: false,
            limit: 3,
            hidden: vec![],
        }
    }
}
impl Preferences {
    pub fn hidden(&self, path: &str) -> bool {
        self.hidden.iter().any(|p| p.eq_ignore_ascii_case(path))
    }
    pub fn toggle(&mut self, path: &str) {
        if self.hidden(path) {
            self.hidden.retain(|p| !p.eq_ignore_ascii_case(path));
        } else {
            self.hidden.push(path.to_owned());
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct App {
    pub path: String,
    pub windows: Vec<(HWND, u32)>,
}
impl App {
    pub unsafe fn activate(&self) -> bool {
        for &(h, pid) in &self.windows {
            let mut actual = 0;
            GetWindowThreadProcessId(h, &mut actual);
            if actual != pid || IsWindowVisible(h) == 0 {
                continue;
            }
            if IsIconic(h) != 0 {
                ShowWindowAsync(h, SW_RESTORE);
            }
            if SetForegroundWindow(h) != 0 {
                return true;
            }
        }
        false
    }
}
unsafe fn link_target(path: &str) -> Option<String> {
    use windows::{
        core::{Interface, PCWSTR},
        Win32::{
            System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ},
            UI::Shell::{IShellLinkW, ShellLink},
        },
    };
    let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
    let file: IPersistFile = link.cast().ok()?;
    file.Load(PCWSTR(w(path).as_ptr()), STGM_READ).ok()?;
    let mut buf = [0u16; 4096];
    link.GetPath(&mut buf, null_mut(), 0).ok()?;
    let end = buf.iter().position(|c| *c == 0)?;
    (end > 0).then(|| String::from_utf16_lossy(&buf[..end]))
}
fn key(path: &str) -> String {
    let lower = path.to_lowercase();
    let name = lower.rsplit(['\\', '/']).next().unwrap_or_default();
    match name {
        "calc.exe" | "calculatorapp.exe" | "calculator.exe" => "@calculator".into(),
        "notepad.exe" | "mspaint.exe" | "explorer.exe" => name.into(),
        _ => lower,
    }
}
unsafe extern "system" fn collect(h: HWND, data: LPARAM) -> i32 {
    let style = GetWindowLongW(h, GWL_EXSTYLE) as u32;
    if IsWindowVisible(h) == 0
        || h == GetShellWindow()
        || style & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0
        || (style & WS_EX_APPWINDOW == 0 && !GetWindow(h, GW_OWNER).is_null())
        || GetWindowTextLengthW(h) == 0
    {
        return 1;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    if pid == 0 || pid == GetCurrentProcessId() {
        return 1;
    }
    let mut cloaked = 0u32;
    if DwmGetWindowAttribute(h, DWMWA_CLOAKED as _, (&mut cloaked as *mut u32).cast(), 4) == 0
        && cloaked != 0
    {
        return 1;
    }
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if process.is_null() {
        return 1;
    }
    let mut buf = [0u16; 4096];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len);
    CloseHandle(process);
    if ok == 0 {
        return 1;
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    let apps = &mut *(data as *mut Vec<App>);
    if let Some(a) = apps.iter_mut().find(|a| a.path.eq_ignore_ascii_case(&path)) {
        a.windows.push((h, pid));
    } else {
        apps.push(App {
            path,
            windows: vec![(h, pid)],
        });
    }
    1
}

#[derive(Default)]
pub struct Live {
    pub all: Vec<App>,
    pub visible: Vec<App>,
    pub icons: Vec<AppIcon>,
    pub labels: Vec<String>,
    pinned: HashSet<String>,
    pub stale: bool,
    pub direct: usize,
}
impl Live {
    pub unsafe fn invalidate(&mut self, pins: &[String], enabled: bool) {
        self.stale = true;
        self.pinned.clear();
        if enabled {
            for path in flattened(pins) {
                let exe = if path.to_lowercase().ends_with(".lnk") {
                    link_target(&path).unwrap_or(path)
                } else {
                    path
                };
                self.pinned.insert(key(&exe));
            }
        }
    }
    pub fn eligible(&self) -> impl Iterator<Item = &App> {
        self.all
            .iter()
            .filter(|a| !self.pinned.contains(&key(&a.path)))
    }
    pub fn split(&self, pref: &Preferences) -> (Vec<App>, usize) {
        let active: Vec<_> = self
            .eligible()
            .filter(|a| !pref.hidden(&a.path))
            .cloned()
            .collect();
        let direct = active.len().min(pref.limit.clamp(1, 5));
        (active, direct)
    }
    pub unsafe fn refresh(&mut self, pref: &Preferences) -> bool {
        self.stale = false;
        self.all.clear();
        if pref.enabled {
            EnumWindows(Some(collect), &mut self.all as *mut _ as isize);
            let foreground = GetForegroundWindow();
            if let Some(i) = self
                .all
                .iter()
                .position(|a| a.windows.iter().any(|v| v.0 == foreground))
            {
                self.all[..=i].rotate_right(1);
            }
        }
        let (apps, direct) = self.split(pref);
        let more = apps.len() - direct;
        let unchanged = direct == self.direct
            && self.visible.len() == apps.len()
            && self
                .visible
                .iter()
                .zip(&apps)
                .take(direct)
                .all(|(a, b)| a.path == b.path);
        self.visible = apps;
        self.direct = direct;
        if unchanged {
            return false;
        }
        self.icons.clear();
        self.labels.clear();
        for a in &self.visible[..direct] {
            self.icons.push(icon(&a.path));
            self.labels.push(title(&a.path));
        }
        if more != 0 {
            self.icons.push(manager::overflow_icon(more));
            self.labels.push(format!("另有 {more} 个应用"));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_round_trip() {
        let mut p = vec!["A".into(), "B".into(), "C".into()];
        assert!(Folder::merge(&mut p, 0, 1));
        assert!(Folder::merge(&mut p, 1, 0));
        assert_eq!(flattened(&p), ["B", "A", "C"]);
        assert!(Folder::take_out(&mut p, 0, 1, false));
        assert!(Folder::take_out(&mut p, 0, 0, true));
        assert_eq!(p, ["C", "A"]);
    }
    #[test]
    fn dwell_resets_when_target_changes() {
        let mut state = Merge::default();
        state.track(Some(1));
        assert_eq!(state.ready(), None);
        state.candidate = Some((1, Instant::now() - Duration::from_millis(500)));
        assert_eq!(state.ready(), Some(1));
        state.track(Some(0));
        assert_eq!(state.ready(), None);
        state.track(None);
        assert!(state.candidate.is_none());
    }
    #[test]
    fn disabled_and_folder_filter() {
        let mut state = Live::default();
        let mut pins = vec!["one.exe".to_owned(), "two.exe".to_owned()];
        Folder::merge(&mut pins, 0, 1);
        unsafe {
            state.invalidate(&pins, true);
        }
        state.all = vec![
            App {
                path: "ONE.EXE".into(),
                windows: vec![],
            },
            App {
                path: "two.exe".into(),
                windows: vec![],
            },
        ];
        assert_eq!(state.eligible().count(), 0);
        unsafe {
            state.refresh(&Preferences::default());
        }
        assert!(state.all.is_empty() && state.icons.is_empty());
        let prefs: Options = serde_json::from_str("{}").unwrap();
        assert!(!prefs.running.enabled);
    }
    #[test]
    fn live_limit_and_exclusions() {
        let mut state = Live::default();
        state.all = (0..12)
            .map(|i| App {
                path: format!("{i}.exe"),
                windows: vec![],
            })
            .collect();
        state.pinned.insert("0.exe".into());
        let mut prefs = Preferences::default();
        assert!(!prefs.enabled);
        prefs.toggle("1.EXE");
        let (list, n) = state.split(&prefs);
        assert_eq!((list.len(), n), (10, 3));
        assert_eq!(list[0].path, "2.exe");
        prefs.toggle("1.exe");
        assert_eq!(state.split(&prefs).0.len(), 11);
        for n in [1, 3, 5] {
            prefs.limit = n;
            let (list, shown) = state.split(&prefs);
            assert_eq!(shown, n);
            assert_eq!(list.len() - shown, 11 - n);
        }
    }
}
