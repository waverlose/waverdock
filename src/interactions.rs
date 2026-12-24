use super::*;
use crate::dock::Shape;

impl Options {
    pub(super) fn number(&self, i: usize) -> i32 {
        match i {
            0..=3 => self.layout.values()[i],
            4 if self.style.frost => self.style.transparency,
            4 => 0,
            5 => self.look.peak as i32,
            6 => self.look.gap,
            7 => self.radius(),
            8 => self.look.reflection_level,
            _ => unreachable!(),
        }
        .clamp(MIN[i], MAX[i])
    }

    fn set_number(&mut self, i: usize, value: i32) {
        let v = value.clamp(MIN[i], MAX[i]);
        match i {
            0 => self.layout.scale = v,
            1 => self.layout.x = v,
            2 => self.layout.y = v,
            3 => self.layout.shadow = v,
            4 => {
                self.style.frost = true;
                self.style.transparency = v;
            }
            5 => self.look.peak = v as u32,
            6 => self.look.gap = v,
            8 => self.look.reflection_level = v,
            7 => {
                self.backdrop = true;
                self.look.radius = Some(v);
                if self.look.shape != Shape::Glass {
                    self.look.shape = if v == 31 { Shape::Pill } else { Shape::Round };
                }
            }
            _ => unreachable!(),
        }
    }

    pub fn slide_dock(&mut self, i: usize, x: i32) {
        let mut value = MIN[i] + ((x - TRACK).clamp(0, SPAN) * (MAX[i] - MIN[i]) + SPAN / 2) / SPAN;
        if self.look.snap && matches!(i, 1 | 2) {
            if let Some(p) = [0, 50, 100].into_iter().find(|p| (*p - value).abs() <= 3) {
                value = p;
            }
        }
        self.set_number(i, value);
    }
}

pub(super) struct NumberEdit {
    pub id: usize,
    pub text: String,
    pub selected: bool,
    changed: bool,
}
impl Manager {
    pub fn editing(&self) -> bool {
        self.edit.is_some()
    }
    pub fn begin_number(&mut self, id: usize, opt: &Options) {
        self.edit = Some(NumberEdit {
            id,
            text: opt.number(id).to_string(),
            selected: true,
            changed: false,
        });
    }
    pub fn commit_number(&mut self, opt: &mut Options) -> bool {
        let Some(e) = self.edit.take().filter(|e| e.changed) else {
            return false;
        };
        let Ok(v) = e.text.parse::<i32>() else {
            return false;
        };
        opt.set_number(e.id, v);
        true
    }
    pub fn number_key(&mut self, key: usize, opt: &mut Options) -> bool {
        let Some(e) = self.edit.as_mut() else {
            return false;
        };
        match key {
            27 => {
                self.edit = None;
                return false;
            }
            13 | 9 => return self.commit_number(opt),
            65 if unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(17) }
                < 0 =>
            {
                e.selected = true;
                return false;
            }
            8 | 46 => {
                if e.selected || key == 46 {
                    e.text.clear();
                } else {
                    e.text.pop();
                }
            }
            38 | 40 => {
                let v = e.text.parse::<i32>().unwrap_or_else(|_| opt.number(e.id));
                e.text = (v + if key == 38 { 1 } else { -1 })
                    .clamp(MIN[e.id], MAX[e.id])
                    .to_string();
            }
            48..=57 | 96..=105 => {
                if e.selected {
                    e.text.clear();
                }
                if e.text.len() < 3 {
                    e.text
                        .push((b'0' + (if key >= 96 { key - 96 } else { key - 48 }) as u8) as char);
                }
            }
            _ => return false,
        }
        e.changed = true;
        e.selected = false;
        false
    }
}

pub const NAV_FRAME: u32 = WM_APP + 64;
#[link(name = "dwmapi")]
extern "system" {
    fn DwmFlush() -> i32;
}

// One outstanding compositor wait at most. Never block the input thread.
pub(super) struct FrameClock {
    tx: std::sync::mpsc::SyncSender<()>,
    pending: bool,
}
impl FrameClock {
    fn new(h: HWND) -> Option<Self> {
        let window = h as usize;
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("navigation".into())
            .spawn(move || {
                while rx.recv().is_ok() {
                    let start = Instant::now();
                    let ok = unsafe { DwmFlush() >= 0 };
                    if !ok || start.elapsed() < Duration::from_micros(300) {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    if unsafe { PostMessageW(window as HWND, NAV_FRAME, 0, 0) } == 0 {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self { tx, pending: false })
    }
}
pub(super) const TABS: [(usize, &str, i32, i32); 4] = [
    (0, "位置与大小", 227, 98),
    (5, "动效与行为", 325, 98),
    (4, "组件", 423, 62),
    (1, "应用管理", 485, 88),
];
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Indicator {
    pub top: f32,
    pub height: f32,
    pub left: f32,
    pub width: f32,
}
impl Indicator {
    pub(super) fn target(tab: usize) -> Self {
        let top = match tab {
            3 => 126,
            2 => 169,
            6 | 7 => 212,
            _ => 83,
        };
        let (_, _, left, width) = TABS.iter().copied().find(|t| t.0 == tab).unwrap_or(TABS[0]);
        Self {
            top: top as f32,
            height: 36.,
            left: left as f32,
            width: width as f32,
        }
    }
}
pub(super) struct Glide {
    from: Indicator,
    side: bool,
    start: Option<Instant>,
}
impl Glide {
    // The leading edge moves first, the trailing edge catches up at rest.
    fn frame(&self, to: Indicator, t: f32) -> Indicator {
        let t = t.clamp(0., 1.);
        let ease = t * t * (3. - 2. * t);
        let segment = |a: f32, w: f32, b: f32, v: f32| {
            let mix = |x: f32, y: f32| x + (y - x) * ease;
            let stretch = ((a - b).abs() * 0.14).min(13.) * 4. * ease * (1. - ease);
            let left = mix(a, b) - stretch;
            let right = mix(a + w, b + v) + stretch;
            (left, right - left)
        };
        let a = self.from;
        let (top, height) = segment(a.top, a.height, to.top, to.height);
        let (left, width) = segment(a.left, a.width, to.left, to.width);
        Indicator {
            top,
            height,
            left,
            width,
        }
    }
}
#[derive(Default)]
pub(crate) struct NoteMotion {
    clock: Option<FrameClock>,
    glide: Option<Glide>,
}
impl NoteMotion {
    fn target(tasks: bool) -> Indicator {
        Indicator {
            left: if tasks { 83. } else { 17. },
            width: 66.,
            top: 12.,
            height: 27.,
        }
    }
    pub fn mark(&self, tasks: bool) -> (f32, f32) {
        let to = Self::target(tasks);
        let m = self.glide.as_ref().map_or(to, |g| {
            g.frame(to, g.start.unwrap().elapsed().as_secs_f32() / 0.275)
        });
        (m.left, m.width)
    }
    pub fn switch(&mut self, h: HWND, from_tasks: bool, effects: bool) {
        let (left, width) = self.mark(from_tasks);
        self.glide = None;
        if !effects {
            return;
        }
        if self.clock.is_none() {
            self.clock = FrameClock::new(h);
        }
        if let Some(clock) = &mut self.clock {
            if clock.pending || clock.tx.try_send(()).is_ok() {
                clock.pending = true;
                self.glide = Some(Glide {
                    from: Indicator {
                        left,
                        width,
                        ..Self::target(from_tasks)
                    },
                    side: false,
                    start: Some(Instant::now()),
                });
            }
        }
    }
    pub fn tick(&mut self, effects: bool) {
        if let Some(clock) = &mut self.clock {
            clock.pending = effects
                && self
                    .glide
                    .as_ref()
                    .is_some_and(|g| g.start.unwrap().elapsed() < Duration::from_millis(275))
                && clock.tx.try_send(()).is_ok();
            if !clock.pending {
                self.glide = None;
            }
        }
    }
}
impl Manager {
    pub unsafe fn navigate(&mut self, tab: usize, effects: bool) {
        if tab == self.tab {
            return;
        }
        let mut from = self.indicator(effects);
        if matches!(self.tab, 2 | 3 | 6 | 7) || from.top != Indicator::target(tab).top {
            let dest = Indicator::target(tab);
            from.left = dest.left;
            from.width = dest.width;
        }
        self.demo = Default::default();
        KillTimer(self.h, 81);
        self.tab = tab;
        let side = from.top != Indicator::target(tab).top;
        self.glide = None;
        if effects {
            if self.clock.is_none() {
                self.clock = FrameClock::new(self.h);
            }
            if self.clock.is_some() {
                self.glide = Some(Glide {
                    from,
                    side,
                    start: None,
                });
            }
        }
    }
    pub(super) fn request_frame(&mut self) {
        if let Some(g) = &mut self.glide {
            g.start.get_or_insert_with(Instant::now);
        }
        if let Some(clock) = &mut self.clock {
            if !clock.pending {
                clock.pending = clock.tx.try_send(()).is_ok();
            }
        }
    }
    pub unsafe fn animate_navigation(&mut self, style: Style) {
        if let Some(clock) = &mut self.clock {
            clock.pending = false;
        }
        let Some(g) = &self.glide else {
            return;
        };
        let side = g.side;
        let mark = self.indicator(style.effects && IsWindowVisible(self.h) != 0);
        self.draw_strip(style, mark, side);
        if self.glide.is_some() {
            self.request_frame();
        }
    }
    pub unsafe fn press_tab(&mut self, style: Style, side: bool) {
        let mark = self.indicator(style.effects);
        self.draw_strip(style, mark, side);
    }
    pub(super) unsafe fn draw_strip(&mut self, style: Style, mark: Indicator, side: bool) {
        let s = self.s;
        // Keep the same physical pixel origin as the full window at fractional DPI.
        let [x, y, right, bottom] = if side {
            [19, 80, 191, 252]
        } else {
            [221, 23, 579, 62]
        };
        let px = |n: i32| (n as f32 * s).round() as usize;
        let width = px(right + 2);
        let mut c = Canvas {
            style,
            s,
            hot: self.hot,
            down: self.down,
            labels: vec![],
            zones: vec![],
            p: Pixmap::new(width as u32, px(bottom + 2) as u32).unwrap(),
        };
        let bg = if side {
            [232, 234, 240, 255]
        } else {
            [246, 246, 248, 255]
        };
        c.p.fill(color(style.theme.palette(bg)));
        c.apply_glass();
        if side {
            c.side_strip(mark);
        } else {
            c.top_strip(self.tab, mark);
        }
        let b = c.finish();
        self.motion
            .patch(self.layer, &b, width, [px(x), px(y), px(right), px(bottom)]);
    }
    pub(super) unsafe fn indicator(&mut self, effects: bool) -> Indicator {
        let to = Indicator::target(self.tab);
        if let Some(glide) = &self.glide {
            let t = glide
                .start
                .map_or(0., |start| start.elapsed().as_secs_f32() / 0.275);
            if effects && t < 1. {
                return glide.frame(to, t);
            }

            self.glide = None;
        }
        to
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn precise_values_bypass_snap() {
        let mut opt = Options::default();
        opt.look.snap = true;
        for i in 0..8 {
            for v in MIN[i]..=MAX[i] {
                opt.set_number(i, v);
                assert_eq!(opt.number(i), v);
            }
            opt.set_number(i, 999);
            assert_eq!(opt.number(i), MAX[i]);
        }
        opt.set_number(1, 49);
        assert_eq!(opt.layout.x, 49);
        opt.slide_dock(1, TRACK + SPAN * 49 / 100);
        assert_eq!(opt.layout.x, 50);
    }
    #[test]
    fn flowing_indicator() {
        let from = Indicator::target(0);
        let to = Indicator::target(1);
        let g = Glide {
            from,
            side: false,
            start: None,
        };
        assert_eq!(g.frame(to, 0.), from);
        assert_eq!(g.frame(to, 1.), to);
        let mid = g.frame(to, 0.5);
        assert!(mid.width > from.width && mid.left > from.left && mid.left < to.left);
        assert!(g.frame(Indicator::target(2), 0.5).height > 36.);
    }
}
