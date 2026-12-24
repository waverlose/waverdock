use super::*;
use crate::lang::pick;
impl Canvas {
    fn pill(&mut self, x: i32, y: i32, w: i32, t: &str, id: Action, primary: bool) {
        let active = self.hot == Some(id);
        self.rect(
            x,
            y - 16,
            w,
            32,
            10,
            if primary {
                if active {
                    [0, 103, 232, 255]
                } else {
                    [0, 122, 255, 255]
                }
            } else if active {
                EDGE
            } else {
                [128, 128, 145, 30]
            },
        );
        self.text(
            x + 14,
            y,
            w - 20,
            13,
            if primary {
                self.style.theme.selected_text()
            } else {
                INK
            },
            true,
            t,
        );
        self.zone(x, y - 16, w, 32, id);
    }
    pub(super) fn language(&mut self) {
        self.pill(540, 42, 103, pick("English", "简体中文"), Language, false);
    }
    pub(super) fn info(&mut self, guide: bool, opt: &Options, icons: &[AppIcon]) {
        self.language();
        if guide {
            self.pill(654, 42, 78, pick("跳过", "Skip"), Start(false), false);
            self.wallpaper(opt, icons, false);
            self.text(
                225,
                207,
                505,
                23,
                INK,
                true,
                pick("欢迎使用 WaverDock", "Welcome to WaverDock"),
            );
            self.text(
                225,
                241,
                505,
                14,
                SUB,
                false,
                pick(
                    "先选个位置，以后可以在「外观」中调整。",
                    "Choose a position. You can change it in Appearance.",
                ),
            );
            self.group(269, 56);
            for (i, (e, t)) in [
                (dock::Edge::Left, "左侧"),
                (dock::Edge::Bottom, "底部"),
                (dock::Edge::Right, "右侧"),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 232 + i as i32 * 164;
                let on = e == opt.layout.edge;
                if on || self.hot == Some(DockEdge(e)) {
                    self.rect(
                        x,
                        277,
                        163,
                        40,
                        10,
                        if on { [0, 122, 255, 255] } else { EDGE },
                    );
                }
                self.text(
                    x + 60,
                    297,
                    96,
                    15,
                    if on {
                        self.style.theme.selected_text()
                    } else {
                        INK
                    },
                    on,
                    t,
                );
                self.zone(x, 277, 163, 40, DockEdge(e));
            }
            for (i, t) in [
                pick(
                    "拖入应用即可固定，拖到另一个图标上停留可创建文件夹。",
                    "Drop apps to pin them. Hold one over another to group.",
                ),
                pick(
                    "打开「组件」，添加时钟、截图或备忘录。",
                    "Open Tools to add a clock, screenshots or notes.",
                ),
                pick(
                    "最小化后，点击系统托盘中的 WaverDock 即可回来。",
                    "Click WaverDock in the system tray to return.",
                ),
            ]
            .iter()
            .enumerate()
            {
                let y = 359 + i as i32 * 36;
                self.rect(228, y - 3, 6, 6, 3, SUB);
                self.text(248, y, 480, 14, INK, false, t);
            }
            self.pill(
                600,
                492,
                132,
                pick("开始使用  →", "Get started  →"),
                Start(true),
                true,
            );
        } else {
            self.text(225, 120, 490, 27, INK, true, "WaverDock");
            self.text(
                226,
                161,
                480,
                15,
                SUB,
                false,
                pick("由 waverlose 开发", "Developed by waverlose"),
            );
            self.group(209, 136);
            self.text(242, 243, 210, 15, INK, false, pick("当前版本", "Version"));
            self.text(
                556,
                243,
                164,
                14,
                SUB,
                false,
                concat!("v", env!("CARGO_PKG_VERSION"), "   /   Windows x64"),
            );
            self.rule(277);
            self.text(
                242,
                311,
                200,
                15,
                INK,
                false,
                pick("软件更新", "Software update"),
            );
            self.pill(
                558,
                311,
                157,
                pick("选择本地安装包", "Select installer"),
                Update,
                false,
            );
            self.text(
                226,
                373,
                505,
                13,
                SUB,
                false,
                pick(
                    "仅检查本地安装包的版本，不联网。",
                    "Offline only. Select a trusted WaverDock setup file.",
                ),
            );
            self.group(437, 68);
            self.text(
                242,
                471,
                270,
                15,
                INK,
                false,
                pick("首次使用引导", "Getting started"),
            );
            self.pill(594, 471, 121, pick("重新查看", "View guide"), Guide, false);
        }
    }
}

#[derive(Default)]
pub struct Demo {
    start: Option<(usize, Instant)>,
    pointer: Option<(i32, i32)>,
    samples: Vec<AppIcon>,
    backdrop: Option<Pixmap>,
}
impl Demo {
    pub fn reset_cache(&mut self) {
        self.backdrop = None;
    }
    pub fn play(&mut self, i: usize, o: &Options) {
        self.start = (o.style.effects
            && match i {
                2 => !o.still,
                16 => o.look.tilt,
                17 => o.look.magnetic,
                27 => o.look.bounce,
                1 => o.hide,
                18 => o.look.snap,
                3 => !o.no_labels,
                26 => o.look.reflection,
                _ => false,
            })
        .then(|| (i, Instant::now()));
    }
    pub fn pointer(&mut self, pt: Option<(i32, i32)>) -> bool {
        let p = pt.filter(|(x, y)| (224..732).contains(x) && (73..171).contains(y));
        if self.pointer == p {
            return false;
        }
        self.pointer = p;
        if p.is_some() {
            self.start = None;
        }
        true
    }
    pub(super) unsafe fn draw(
        &mut self,
        c: &mut Canvas,
        opt: &Options,
        paths: &[String],
        icons: &[AppIcon],
    ) -> bool {
        if self.backdrop.is_none() {
            let height = (176. * c.s).ceil() as u32;
            self.backdrop =
                c.p.clone_rect(tiny_skia::IntRect::from_xywh(0, 0, c.p.width(), height).unwrap());
        }
        let (kind, t) = self
            .start
            .map(|(id, at)| (id, at.elapsed().as_secs_f32() / 1.32))
            .unwrap_or((0, 1.));
        if t >= 1. || !opt.style.effects {
            self.start = None;
        }
        let playing = self.start.is_some();
        let k = if playing { kind } else { 0 };
        let amp = if playing {
            (t * std::f32::consts::PI).sin().powi(2)
        } else {
            0.
        };
        let swing = (t * std::f32::consts::TAU).sin();
        let n = icons.len().clamp(3, 7);
        if icons.len() < n && self.samples.is_empty() {
            self.samples = ["explorer.exe", "notepad.exe", "calc.exe"]
                .map(|p| apps::artwork(p))
                .into();
        }
        let pitch = 54.;
        let mid = 478. + if k == 18 { (1. - t) * swing * 58. } else { 0. };
        let width = n as f32 * pitch + 22.;
        let s = c.s;
        let shrink = if k == 1 { (amp * 1.6).min(1.) } else { 0. };
        if shrink > 0.96 {
            c.raw_rect(454, 154, 48, 3, 1, [255, 255, 255, 210]);
            return true;
        }
        let y = 125. + shrink * 12.;
        let (r, col) = opt.base(58.);
        if opt.backdrop {
            c.raw_rect(
                (mid - width / 2.) as i32,
                (y - 29.) as i32,
                width as i32,
                58,
                r.min(29.) as i32,
                col,
            );
        }
        let target = n / 2;
        let centre = mid + (target as f32 - (n - 1) as f32 / 2.) * pitch;
        let mut focus = self.pointer.map(|(x, y)| (x as f32, y as f32));
        if !opt.style.effects {
            focus = None;
        }
        if matches!(k, 2 | 16 | 17 | 3) {
            focus = Some((centre + 24. * swing, y - 16. * amp));
        }
        for i in 0..n {
            let img = icons.get(i).unwrap_or_else(|| &self.samples[i]);
            let x = mid + (i as f32 - (n - 1) as f32 / 2.) * pitch;
            let mut pose = dock::Motion::default();
            let mut z = 0.;
            if let Some((px, py)) = focus {
                let dx = px - x;
                let dy = py - y;
                let weight = if playing { amp } else { 1. };
                if !opt.still && (k == 0 || k == 2) {
                    z = wave(dx + 47., 0) * weight;
                }
                if dx.abs() < 29. {
                    if opt.look.tilt && (k == 0 || k == 16) {
                        pose.u = (dx / 20.).clamp(-1., 1.) * weight;
                        pose.v = (dy / 16.).clamp(-1., 1.) * weight;
                    }
                    if opt.look.magnetic && (k == 0 || k == 17) {
                        pose.pull = dx * 0.44 * weight;
                        pose.rise = dy.clamp(-22., 22.) * 0.42 * weight;
                    }
                }
            }
            let size = 35. * (1. + z * (opt.peak() - 1.));
            let jump = if k == 27 && i == target {
                dock::bounce(t * 0.65).min(21.)
            } else {
                0.
            };
            let left = x + pose.pull - size / 2.;
            if opt.look.reflection && shrink < 0.2 {
                dock::reflect(img, &mut c.p, left * s, (y + 20.) * s, size * s, 12. * s);
            }
            dock::paint(
                img,
                &mut c.p,
                left * s,
                (y - size / 2. - z * 8. + pose.rise - jump) * s,
                size * s,
                opt.layout.shadow,
                pose,
            );
        }
        if let Some((x, y)) = focus {
            if k == 3 {
                let name = paths
                    .get(target)
                    .map(|p| apps::title(p))
                    .unwrap_or_else(|| "WaverDock".to_string());
                c.raw_rect(centre as i32 - 63, 77, 126, 24, 8, [22, 22, 24, 220]);
                c.text(centre as i32 - 53, 89, 110, 12, WHITE, false, &name);
            } else if playing {
                c.raw_rect(x as i32 - 5, y as i32 - 5, 10, 10, 5, [255, 255, 255, 215]);
            }
        }
        if shrink > 0. || k == 26 {
            if let Some(bg) = &self.backdrop {
                let weight = if k == 1 { shrink } else { 0. };
                let width = c.p.width() as usize;
                let start = ((if k == 1 { 84. } else { 145. }) * s) as usize * width * 4;
                let end = (170. * s) as usize * width * 4;
                for (out, base) in c.p.data_mut()[start..end]
                    .iter_mut()
                    .zip(&bg.data()[start..end])
                {
                    let a = if k == 26 {
                        1. - (t * 3.).min(1.)
                    } else {
                        weight
                    };
                    *out = (*out as f32 * (1. - a) + *base as f32 * a) as u8;
                }
            }
        }
        playing
    }
}

impl Manager {
    // Repaint only the preview strip; keep the rest of the settings window cached.
    pub unsafe fn demo_frame(&mut self, opt: &Options, paths: &[String], icons: &[AppIcon]) {
        if self.tab != 5 || IsWindowVisible(self.h) == 0 {
            return;
        }
        let Some(p) = self.demo.backdrop.clone() else {
            return;
        };
        let s = self.s;
        let width = p.width() as usize;
        let mut c = Canvas {
            style: opt.style,
            s,
            p,
            hot: None,
            down: None,
            labels: vec![],
            zones: vec![],
        };
        if self.demo.draw(&mut c, opt, paths, icons) {
            SetTimer(self.h, 81, 16, None);
        }
        let b = c.finish();
        let px = |n: f32| (n * s).round() as usize;
        self.motion.patch(
            self.layer,
            &b,
            width,
            [px(225.), px(74.), px(731.), px(170.)],
        );
    }
}

#[test]
fn preview_switches() {
    let mut opt = Options::default();
    let mut d = Demo::default();
    opt.look.tilt = true;
    d.play(16, &opt);
    assert!(d.start.is_some());
    assert!(d.pointer(Some((400, 105))));
    assert!(d.start.is_none());
    opt.style.effects = false;
    d.play(16, &opt);
    assert!(d.start.is_none());
    assert!(d.pointer(None));
}

#[test]
fn demo_pixels_and_language() {
    unsafe {
        let mut opt = Options::default();
        opt.look.tilt = true;
        let paths = vec![String::from("notepad.exe"); 3];
        let icons = vec![apps::artwork(&paths[0]); 3];
        let mut g = Manager::new(
            RECT {
                left: 0,
                top: 0,
                right: 1280,
                bottom: 800,
            },
            true,
        );
        g.tab = 5;
        g.draw(&opt, &paths, &icons, false);
        let snapshot = |gui: &Manager| {
            std::slice::from_raw_parts(
                gui.motion.pixels(),
                (gui.surface_size.0 * gui.surface_size.1 * 4) as usize,
            )
            .to_vec()
        };
        let idle = snapshot(&g);
        g.demo.start = Some((16, Instant::now() - Duration::from_millis(550)));
        g.draw(&opt, &paths, &icons, false);
        assert!(idle != snapshot(&g));
        g.demo.start = None;
        g.draw(&opt, &paths, &icons, false);
        assert!(idle == snapshot(&g));
        opt.english = true;
        opt.guide_seen = true;
        let saved: Options = serde_json::from_slice(&serde_json::to_vec(&opt).unwrap()).unwrap();
        assert!(saved.english && saved.guide_seen);
        DestroyWindow(g.h);
    }
}
