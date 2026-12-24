use super::*;
use tiny_skia::{LineCap, LineJoin, Stroke};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Clock,
    Monitor,
    Capture,
    Battery,
    Network,
    Volume,
    Memo,
    Pomodoro,
}
pub const ALL: [Kind; 8] = [
    Kind::Clock,
    Kind::Monitor,
    Kind::Capture,
    Kind::Battery,
    Kind::Network,
    Kind::Volume,
    Kind::Memo,
    Kind::Pomodoro,
];
impl Kind {
    pub fn title(self) -> &'static str {
        match self {
            Self::Clock => "数字时钟",
            Self::Monitor => "性能监控",
            Self::Capture => "截图",
            Self::Battery => "电池状态",
            Self::Network => "网络速度",
            Self::Volume => "音量与设备",
            Self::Memo => "备忘录",
            Self::Pomodoro => "番茄钟",
        }
    }
    pub fn width(self) -> f32 {
        match self {
            Self::Clock => 92.,
            Self::Monitor => 130.,
            Self::Capture | Self::Memo => 56.,
            Self::Battery => 90.,
            Self::Network => 112.,
            Self::Volume => 96.,
            Self::Pomodoro => 106.,
        }
    }
}
enum Face {
    Tile(Pixmap),
    Button(AppIcon),
}
pub struct Widget {
    pub kind: Kind,
    face: Face,
    pub label: String,
    network: Option<Box<metrics::Network>>,
    feed: Option<metrics::Feed>,
    theme: manager::Theme,
}
pub fn list(flags: [bool; ALL.len()], theme: manager::Theme) -> Vec<Widget> {
    ALL.into_iter()
        .zip(flags)
        .filter(|(_, on)| *on)
        .map(|(kind, _)| {
            let mut item = Widget {
                kind,
                face: if kind == Kind::Memo {
                    Face::Button(memo_icon(theme))
                } else if kind == Kind::Capture {
                    Face::Button(capture())
                } else {
                    Face::Tile(Pixmap::new(1, 1).unwrap())
                },
                label: String::new(),
                network: (kind == Kind::Network).then(Default::default),
                feed: (kind == Kind::Monitor).then(metrics::start),
                theme,
            };
            if kind == Kind::Pomodoro {
                item.tomato("25:00", 1., false, false);
            } else {
                item.refresh();
            }
            item
        })
        .collect()
}
fn percent(v: Option<u32>) -> String {
    v.map_or_else(|| "—".into(), |n| format!("{n}%"))
}
impl Widget {
    pub fn tomato(&mut self, time: &str, ratio: f32, running: bool, rest: bool) {
        self.label = if rest { "休息" } else { "专注" }.into();
        self.face = Face::Tile(timer_tile(self.theme, time, ratio, running, rest));
    }
    pub fn refresh(&mut self) -> bool {
        let values = self
            .feed
            .as_ref()
            .map(|f| *f.lock().unwrap())
            .unwrap_or_default();
        let label = match self.kind {
            Kind::Volume => audio::state().text(),
            Kind::Pomodoro => return false,
            Kind::Clock => unsafe {
                let mut t = zeroed();
                GetLocalTime(&mut t);
                format!("{:02}:{:02}", t.wHour, t.wMinute)
            },
            Kind::Monitor => format!(
                "CPU {}   GPU {}   RAM {}",
                percent(values[0]),
                percent(values[1]),
                percent(values[2])
            ),
            Kind::Battery => {
                let (charge, ac, _) = metrics::power();
                match charge {
                    Some(n) => format!("{}{}%", if ac { "⚡" } else { "" }, n),
                    None if ac => "AC".into(),
                    _ => "—".into(),
                }
            }
            Kind::Network => {
                let net = self.network.as_mut().unwrap();
                net.sample();
                format!("↓ {}\n↑ {}", net.speed(0), net.speed(1))
            }
            Kind::Capture | Kind::Memo => {
                self.label = self.kind.title().into();
                return false;
            }
        };
        if label == self.label {
            return false;
        }
        self.label = label;
        self.face = Face::Tile(tile(self.kind, self.theme, &self.label, values));
        true
    }
    pub fn paint(&self, p: &mut Pixmap, x: f32, y: f32, side: f32, s: f32, shadow: i32) {
        match &self.face {
            Face::Button(icon) => icon.paint(p, x - side / 2., y - side / 2., side, shadow),
            Face::Tile(img) => {
                let k = (s + 0.18 * (side / 37. - s)) / 4.;
                let left = x - img.width() as f32 * k / 2.;
                let top = y - img.height() as f32 * k / 2.;
                if shadow > 0 {
                    let t = shadow.clamp(0, 100) as f32 / 100.;
                    for layer in 1..=5 {
                        let d = layer as f32 * s * t;
                        panel(
                            p,
                            left - d,
                            top + 6. * s * t - d,
                            img.width() as f32 * k + 2. * d,
                            img.height() as f32 * k + 2. * d,
                            12. * s + d,
                            [0, 0, 0, ((6 - layer) as f32 * 15. * t) as u8],
                        );
                    }
                }
                p.draw_pixmap(
                    0,
                    0,
                    img.as_ref(),
                    &PixmapPaint {
                        quality: FilterQuality::Bicubic,
                        ..Default::default()
                    },
                    Transform::from_scale(k, k).post_translate(left, top),
                    None,
                );
            }
        }
    }
}
pub const AUDIO_BASE: [u8; 4] = [28, 28, 28, 255];
pub const AUDIO_TRACK: [u8; 4] = [77, 77, 77, 255];
fn tile(kind: Kind, theme: manager::Theme, label: &str, values: metrics::Values) -> Pixmap {
    use manager::Theme::*;
    let (bg, fg, track, accent) = if kind == Kind::Volume {
        (AUDIO_BASE, [250, 250, 250], AUDIO_TRACK, [255; 4])
    } else {
        match theme {
            White => (
                [249, 250, 252, 255],
                [24, 29, 39],
                [220, 225, 232, 255],
                [40, 108, 226, 255],
            ),
            Purple => (
                [244, 240, 255, 255],
                [50, 33, 85],
                [220, 210, 244, 255],
                [124, 79, 224, 255],
            ),
            Black => (
                [32, 33, 38, 255],
                [249, 250, 255],
                [68, 70, 78, 255],
                [145, 200, 255, 255],
            ),
        }
    };
    let width = (kind.width() as i32 - 12) * 4;
    let mut p = Pixmap::new(width as _, 160).unwrap();
    panel(&mut p, 0., 0., width as f32, 160., 45., bg);
    unsafe {
        let b = Bitmap::new(width, 160);
        write_bytes(b.data, 0, width as usize * 160 * 4);
        let font = CreateFontW(
            match kind {
                Kind::Clock => -92,
                Kind::Volume => -64,
                Kind::Pomodoro => -75,
                Kind::Battery => -68,
                Kind::Network => -46,
                _ => -38,
            },
            0,
            0,
            0,
            600,
            0,
            0,
            0,
            1,
            0,
            0,
            4,
            0,
            w("Segoe UI").as_ptr(),
        );
        let old = SelectObject(b.dc, font);
        SetTextColor(b.dc, 0xffffff);
        SetBkMode(b.dc, 1);
        let text = |t: &str, left, right, mid, align| {
            let mut r = RECT {
                left,
                right,
                top: mid - 60,
                bottom: mid + 60,
            };
            DrawTextW(
                b.dc,
                w(lang::tr(t)).as_ptr(),
                -1,
                &mut r,
                DT_SINGLELINE | DT_VCENTER | align,
            );
        };
        if kind == Kind::Pomodoro {
            text(label, 108, width - 12, 78, DT_CENTER);
        } else if kind == Kind::Volume {
            text(label, 0, width, 63, DT_CENTER);
            panel(&mut p, 44., 116., width as f32 - 88., 12., 6., track);
            if let Ok(pct) = label.trim_end_matches('%').parse::<f32>() {
                let len = (width as f32 - 88.) * pct / 100.;
                if len > 0. {
                    panel(&mut p, 44., 116., len, 12., 6f32.min(len / 2.), accent);
                }
            }
        } else if kind == Kind::Network {
            for (i, t) in label.lines().enumerate() {
                text(t, 0, width, 50 + i as i32 * 60, DT_CENTER);
            }
        } else if matches!(kind, Kind::Clock | Kind::Battery) {
            text(label, 0, width, 80, DT_CENTER);
        } else {
            for (i, name) in ["CPU", "GPU", "RAM"].iter().enumerate() {
                let y = 34 + i as i32 * 46;
                text(name, 35, 131, y, DT_LEFT);
                text(&percent(values[i]), 328, width - 35, y, DT_RIGHT);
                panel(&mut p, 140., y as f32 - 8., 184., 16., 8., track);
                if let Some(v) = values[i].filter(|v| *v > 0) {
                    let len = 1.84 * v as f32;
                    panel(
                        &mut p,
                        140.,
                        y as f32 - 8.,
                        len,
                        16.,
                        8f32.min(len / 2.),
                        accent,
                    );
                }
            }
        }
        GdiFlush();
        SelectObject(b.dc, old);
        DeleteObject(font);
        for (px, mask) in p
            .data_mut()
            .chunks_exact_mut(4)
            .zip(std::slice::from_raw_parts(b.data, width as usize * 160 * 4).chunks_exact(4))
        {
            let a = mask[1] as u32;
            if a != 0 {
                for i in 0..3 {
                    px[i] = ((fg[i] as u32 * a + px[i] as u32 * (255 - a)) / 255) as u8;
                }
            }
        }
    }
    p
}
#[test]
fn independent_capture() {
    let w = list(
        [false, false, true, false, false, false, false, false],
        manager::Theme::Black,
    );
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].kind, Kind::Capture);
    assert_eq!(percent(None), "—");
}
fn capture() -> AppIcon {
    let mut p = Pixmap::new(160, 160).unwrap();
    let white = [250, 251, 255, 255];

    let line = |p: &mut Pixmap, points: &[(f32, f32)], width, color: [u8; 4]| {
        let mut b = PathBuilder::new();
        b.move_to(points[0].0, points[0].1);
        for &(x, y) in &points[1..] {
            b.line_to(x, y);
        }
        let mut paint = Paint::default();
        paint.set_color_rgba8(color[0], color[1], color[2], color[3]);
        if let Some(path) = b.finish() {
            p.stroke_path(
                &path,
                &paint,
                &Stroke {
                    width,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..Default::default()
                },
                Transform::identity(),
                None,
            );
        }
    };

    panel(&mut p, 3., 3., 154., 154., 39., [57, 110, 235, 255]);
    for sx in [-1., 1.] {
        for sy in [-1., 1.] {
            let x = 80. + sx * 44.;
            let y = 80. + sy * 37.;
            line(
                &mut p,
                &[(x - 21. * sx, y), (x, y), (x, y - 19. * sy)],
                10.,
                white,
            );
        }
    }
    panel(&mut p, 62., 62., 36., 36., 18., white);
    panel(&mut p, 71., 71., 18., 18., 9., [57, 110, 235, 255]);
    AppIcon::new(p)
}

#[test]
fn volume_is_monochrome() {
    for theme in [
        manager::Theme::Black,
        manager::Theme::White,
        manager::Theme::Purple,
    ] {
        let image = tile(Kind::Volume, theme, "50%", [None; 3]);
        assert!(image
            .data()
            .chunks_exact(4)
            .all(|p| p[0] == p[1] && p[1] == p[2]));
        assert_eq!(image.pixel(70, 122).unwrap().red(), 255);
        assert_eq!(image.pixel(250, 122).unwrap().red(), AUDIO_TRACK[0]);
    }
}

fn memo_icon(theme: manager::Theme) -> AppIcon {
    let mut p = Pixmap::new(160, 160).unwrap();
    let (bg, ink) = match theme {
        manager::Theme::Black => ([37, 37, 41, 255], [248, 248, 250, 255]),
        manager::Theme::White => ([250, 250, 252, 255], [38, 38, 42, 255]),
        manager::Theme::Purple => ([241, 237, 255, 255], [107, 67, 209, 255]),
    };
    panel(&mut p, 3., 3., 154., 154., 39., bg);
    panel(&mut p, 34., 29., 92., 102., 15., ink);
    panel(&mut p, 42., 37., 76., 86., 9., bg);
    for (i, len) in [48., 48., 29.].into_iter().enumerate() {
        panel(&mut p, 56., 56. + 20. * i as f32, len, 7., 3.5, ink);
    }
    AppIcon::new(p)
}

pub fn timer_tile(
    theme: manager::Theme,
    time: &str,
    ratio: f32,
    running: bool,
    rest: bool,
) -> Pixmap {
    let mut p = tile(Kind::Pomodoro, theme, time, [None; 3]);
    let fg = match theme {
        manager::Theme::Black => [247, 247, 250, 255],
        manager::Theme::White => [38, 39, 44, 255],
        manager::Theme::Purple => [118, 72, 211, 255],
    };
    let mut line = |pts: &[(f32, f32)], width: f32, alpha: u8| {
        let mut path = PathBuilder::new();
        path.move_to(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            path.line_to(x, y);
        }
        let mut ink = Paint::default();
        ink.set_color_rgba8(fg[0], fg[1], fg[2], alpha);
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        p.stroke_path(
            &path.finish().unwrap(),
            &ink,
            &stroke,
            Transform::identity(),
            None,
        );
    };
    for (amount, alpha) in [(1., 48), (ratio, 255)] {
        let pts: Vec<_> = (0..=96)
            .map(|n| {
                let t = std::f32::consts::TAU * amount * n as f32 / 96.;
                (66. + 39. * t.sin(), 80. - 39. * t.cos())
            })
            .collect();
        line(&pts, 8., alpha);
    }
    if rest {
        line(
            &[
                (48., 75.),
                (51., 89.),
                (57., 94.),
                (73., 94.),
                (79., 89.),
                (81., 75.),
                (48., 75.),
            ],
            5.,
            255,
        );
        line(&[(80., 76.), (89., 77.), (88., 85.), (80., 86.)], 5., 255);
        for x in [59., 70.] {
            line(&[(x, 60.), (x, 66.)], 4., 255);
        }
    } else if running {
        for x in [59., 73.] {
            line(&[(x, 68.), (x, 92.)], 7., 255);
        }
    } else {
        line(&[(57., 65.), (80., 80.), (57., 95.), (57., 65.)], 6., 255);
    }
    p
}
