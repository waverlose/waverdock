use super::*;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use windows_sys::Win32::System::{Performance::*, SystemInformation::*, Threading::GetSystemTimes};
pub type Values = [Option<u32>; 3];
pub type Feed = Arc<Mutex<Values>>;
fn cpu() -> Option<(u64, u64)> {
    unsafe {
        let (mut idle, mut kernel, mut user) = (zeroed(), zeroed(), zeroed());
        if GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0 {
            return None;
        }
        let ticks = |v: FILETIME| (v.dwHighDateTime as u64) << 32 | v.dwLowDateTime as u64;
        Some((ticks(idle), ticks(kernel) + ticks(user)))
    }
}
fn load(a: (u64, u64), b: (u64, u64)) -> Option<u32> {
    let total = b.1.checked_sub(a.1)?;
    let idle = b.0.checked_sub(a.0)?;
    if total == 0 {
        return None;
    }
    Some((100. * total.saturating_sub(idle) as f64 / total as f64).round() as u32)
}
fn memory() -> Option<u32> {
    unsafe {
        let mut m: MEMORYSTATUSEX = zeroed();
        m.dwLength = size_of_val(&m) as _;
        (GlobalMemoryStatusEx(&mut m) != 0).then_some(m.dwMemoryLoad)
    }
}
struct Gpu(PDH_HQUERY, PDH_HCOUNTER);
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.0);
        }
    }
}
impl Gpu {
    fn open() -> Option<Self> {
        unsafe {
            let mut q = null_mut();
            if PdhOpenQueryW(null(), 0, &mut q) != 0 {
                return None;
            }
            let mut g = Self(q, null_mut());
            if PdhAddEnglishCounterW(
                q,
                w(r"\GPU Engine(*)\Utilization Percentage").as_ptr(),
                0,
                &mut g.1,
            ) != 0
            {
                return None;
            }
            PdhCollectQueryData(q);
            Some(g)
        }
    }
    fn read(&self) -> Option<u32> {
        unsafe {
            if PdhCollectQueryData(self.0) != 0 {
                return None;
            }
            let (mut bytes, mut count) = (0, 0);
            PdhGetFormattedCounterArrayW(
                self.1,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                null_mut(),
            );
            if bytes == 0 || bytes > 16 * 1024 * 1024 {
                return None;
            }
            let mut data = vec![0u64; (bytes as usize).div_ceil(8)];
            let ptr = data.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if PdhGetFormattedCounterArrayW(self.1, PDH_FMT_DOUBLE, &mut bytes, &mut count, ptr)
                != 0
                || count as usize > data.len() * 8 / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()
            {
                return None;
            }
            // Sum processes sharing a physical engine, then use the busiest engine.
            let mut engines = HashMap::new();
            for row in std::slice::from_raw_parts(ptr, count as usize) {
                if row.FmtValue.CStatus > 1 || row.szName.is_null() {
                    continue;
                }
                let name = windows::core::PCWSTR(row.szName).to_string().ok()?;
                if let Some((_, id)) = name.split_once("_luid_") {
                    *engines.entry(id.to_owned()).or_insert(0f64) +=
                        row.FmtValue.Anonymous.doubleValue;
                }
            }
            engines
                .into_values()
                .reduce(f64::max)
                .map(|x| x.clamp(0., 100.).round() as u32)
        }
    }
}
pub fn start() -> Feed {
    static SHARED: Mutex<std::sync::Weak<Mutex<Values>>> = Mutex::new(std::sync::Weak::new());
    let mut cached = SHARED.lock().unwrap();
    if let Some(existing) = cached.upgrade() {
        return existing;
    }
    let feed = Arc::new(Mutex::new([None, None, memory()]));
    let weak = Arc::downgrade(&feed);
    *cached = weak.clone();
    let _ = std::thread::Builder::new()
        .name("monitor".into())
        .spawn(move || {
            let mut prev = cpu();
            let gpu = Gpu::open();
            loop {
                std::thread::sleep(Duration::from_secs(1));
                let Some(out) = weak.upgrade() else {
                    break;
                };
                let now = cpu();
                let usage = prev.zip(now).and_then(|(a, b)| load(a, b));
                prev = now;
                let values = [usage, gpu.as_ref().and_then(Gpu::read), memory()];
                *out.lock().unwrap() = values;
            }
        });
    feed
}
#[test]
fn cpu_delta() {
    assert_eq!(load((10, 40), (30, 120)), Some(75));
    assert_eq!(load((1, 1), (1, 1)), None);
}
#[derive(Default)]
pub struct Network {
    previous: Option<(Instant, HashMap<u32, [u64; 2]>)>,
    pub rate: Option<[f64; 2]>,
    pub history: [[f64; 2]; 32],
}
impl Network {
    pub fn sample(&mut self) {
        use windows_sys::Win32::NetworkManagement::IpHelper::*;
        let now = Instant::now();
        if self
            .previous
            .as_ref()
            .is_some_and(|(t, _)| now.duration_since(*t).as_millis() < 800)
        {
            return;
        }
        let mut counters = HashMap::new();
        unsafe {
            let mut table = null_mut();
            if GetIfTable2(&mut table) != 0 || table.is_null() {
                self.rate = None;
                self.previous = None;
                return;
            }
            let rows =
                std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
            for row in rows.iter().filter(|r| {
                r.OperStatus == 1
                    && matches!(r.Type, 6 | 71 | 243 | 244)
                    && r.InterfaceAndOperStatusFlags._bitfield & 1 != 0
            }) {
                counters.insert(row.InterfaceIndex, [row.InOctets, row.OutOctets]);
            }
            FreeMibTable(table.cast());
        }
        if let Some((t, prev)) = &self.previous {
            let dt = now.duration_since(*t).as_secs_f64();
            let mut v = [0.; 2];
            for (id, bytes) in &counters {
                if let Some(old) = prev.get(id) {
                    for i in 0..2 {
                        v[i] += bytes[i].saturating_sub(old[i]) as f64 / dt;
                    }
                }
            }
            self.history.rotate_left(1);
            self.history[31] = v;
            self.rate = Some(v);
        }
        self.previous = Some((now, counters));
    }
    pub fn speed(&self, i: usize) -> String {
        self.rate.map_or_else(|| "—".into(), |v| speed(v[i]))
    }
}
fn speed(b: f64) -> String {
    if b >= 1048576. {
        format!("{:.1} MB/s", b / 1048576.)
    } else if b >= 1024. {
        format!("{:.0} KB/s", b / 1024.)
    } else {
        format!("{:.0} B/s", b)
    }
}
pub fn power() -> (Option<u8>, bool, bool) {
    use windows_sys::Win32::System::Power::*;
    unsafe {
        let mut s = zeroed::<SYSTEM_POWER_STATUS>();
        if GetSystemPowerStatus(&mut s) == 0 {
            return (None, false, false);
        }
        let battery =
            (s.BatteryFlag != 128 && s.BatteryLifePercent <= 100).then_some(s.BatteryLifePercent);
        (
            battery,
            s.ACLineStatus == 1,
            s.BatteryFlag != 255 && s.BatteryFlag & 8 != 0,
        )
    }
}
#[test]
fn units() {
    assert_eq!(speed(2048.), "2 KB/s");
    assert_eq!(speed(1572864.), "1.5 MB/s");
}
