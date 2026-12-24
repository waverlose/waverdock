use super::*;
use widgets::Kind;
#[derive(Default)]
pub struct Gallery {
    audio: Option<(Instant, audio::State)>,
    pub added: bool,
    pub interactive: bool,
    pub mouse: (i32, i32),
    feed: Option<metrics::Feed>,
    net: metrics::Network,
    bars: [f32; 3],
    lift: [f32; widgets::ALL.len()],
    pub last: Option<Instant>,
    tilt: Option<(i32, i32, i32, f32, f32)>,
    pub origin: [(i32, i32); widgets::ALL.len()],
}
impl Gallery {
    pub fn stop(&mut self) {
        self.audio = None;
        self.feed = None;
        self.last = None;
        self.lift = [0.; widgets::ALL.len()];
        self.net = Default::default();
    }
    pub(super) fn draw(&mut self, c: &mut Canvas, opt: &Options, preview: bool) -> u32 {
        self.tilt = None;
        self.interactive = opt.style.effects;
        let now = Instant::now();
        let dt = self
            .last
            .replace(now)
            .map_or(1., |t| now.duration_since(t).as_secs_f32());
        let k = if !opt.style.effects || preview {
            1.
        } else {
            1. - (-dt.min(0.04) * 14.).exp()
        };
        let accent = c.style.theme.palette(INK);
        let secondary = c.style.theme.palette(SUB);
        let paper = [252, 252, 253, 255];
        let track = [secondary[0], secondary[1], secondary[2], 52];
        let mut moving = false;
        c.rect(592, 28, 140, 29, 10, track);
        for (i, t) in ["全部", "已添加"].iter().enumerate() {
            let x = 595 + 67 * i as i32;
            let active = self.added == (i == 1);
            let id = Filter(i == 1);
            if active {
                c.rect(x, 31, 67, 23, 8, paper);
            } else if c.hot == Some(id) {
                c.rect(x, 31, 67, 23, 8, track);
            }
            c.text(
                x + if i == 0 { 21 } else { 15 },
                42,
                51,
                12,
                if active { INK } else { SUB },
                active,
                t,
            );
            c.zone(x, 28, 67, 29, id);
        }
        let items: Vec<_> = widgets::ALL
            .iter()
            .copied()
            .enumerate()
            .filter(|(i, _)| !self.added || opt.widgets[*i])
            .collect();
        if items.is_empty() {
            c.text(417, 268, 210, 15, SUB, false, "还没有添加组件");
        }
        if self.added && !opt.widgets[1] {
            self.feed = None;
        }
        if self.added && !opt.widgets[4] {
            self.net = Default::default();
        }
        for (slot, &(i, kind)) in items.iter().enumerate() {
            let w = 144;
            let x = 252 + 154 * (slot as i32 % 3);
            let y = 77 + 154 * (slot as i32 / 3);
            let id = Widget(i);
            let hot = c.hot == Some(id);
            let on = opt.widgets[i];
            c.zone(x, y, w, w, id);
            let goal = if !hot || !opt.style.effects {
                0.
            } else if c.down == Some(id) {
                -0.45
            } else {
                1.
            };
            moving |= ease(&mut self.lift[i], goal, k);
            let lift = self.lift[i];
            let y = y - (3. * lift).round() as i32;
            let dx = ((self.mouse.0 - x - w / 2) as f32 / (w / 2) as f32).clamp(-1., 1.) * lift;
            let dy = ((self.mouse.1 - y - 72) as f32 / 72.).clamp(-1., 1.) * lift;
            let cx = x + w / 2 + (dx * 5.) as i32;
            let cy = y + 51 + (dy * 4.) as i32;
            self.origin[i] = (cx, cy);
            if hot && lift > 0.01 && opt.style.effects {
                self.tilt = Some((x, y, w, dx, dy));
            }
            c.raw_rect(
                x,
                y + 2 + (lift * 3.) as i32,
                w,
                w,
                16,
                [0, 0, 0, (10. + lift * 14.) as u8],
            );
            c.rect(x, y, w, w, 16, if on { [0, 122, 255, 118] } else { EDGE });
            c.rect(x + 1, y + 1, w - 2, w - 2, 15, paper);
            c.text(x + 14, y + 119, w - 52, 13, INK, true, kind.title());
            let bx = x + w - 24;
            let by = y + 119;
            c.rect(
                bx - 11,
                by - 11,
                22,
                22,
                11,
                if on { [0, 122, 255, 255] } else { track },
            );
            if on {
                c.stroke(
                    &[(bx - 5, by), (bx - 1, by + 4), (bx + 5, by - 4)],
                    1.9,
                    c.style.theme.selected_text(),
                );
            } else {
                for (a, b) in [(5, 0), (0, 5)] {
                    c.stroke(
                        &[(bx - a, by - b), (bx + a, by + b)],
                        1.7,
                        c.style.theme.palette(INK),
                    );
                }
            }
            match kind {
                Kind::Volume => {
                    if self
                        .audio
                        .as_ref()
                        .is_none_or(|(t, _)| t.elapsed() >= Duration::from_millis(950))
                    {
                        self.audio = Some((now, audio::state()));
                    }
                    let state = &self.audio.as_ref().unwrap().1;
                    let txt = state.text();
                    let off = if state.muted {
                        25
                    } else if state.device.id.is_empty() {
                        36
                    } else {
                        txt.len() as i32 * 7
                    };
                    c.text(cx - off, cy - 22, 94, 24, INK, true, &txt);
                    c.rect(cx - 53, cy, 106, 6, 3, track);
                    let len = if state.muted {
                        0
                    } else {
                        state.volume as i32 * 106 / 100
                    };
                    if len > 0 {
                        c.raw_rect(cx - 53, cy, len, 6, 3.min(len / 2), accent);
                    }
                    c.text(cx - 57, cy + 24, 114, 11, SUB, false, &state.device.name);
                }
                Kind::Clock => {
                    let mut t = unsafe { zeroed() };
                    unsafe {
                        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
                    }
                    let ink = c.style.theme.palette(INK);
                    c.text(cx - 48, cy, 46, 31, INK, true, &format!("{:02}", t.wHour));
                    c.text(cx + 7, cy, 48, 31, INK, true, &format!("{:02}", t.wMinute));
                    let alpha = 255;
                    for d in [-6, 6] {
                        c.raw_rect(cx - 2, cy + d - 2, 4, 4, 2, [ink[0], ink[1], ink[2], alpha]);
                    }
                }
                Kind::Monitor => {
                    let values = *self.feed.get_or_insert_with(metrics::start).lock().unwrap();
                    for (j, name) in ["CPU", "GPU", "RAM"].iter().enumerate() {
                        let yy = cy - 22 + j as i32 * 22;
                        c.text(cx - 60, yy, 32, 11, SUB, true, name);
                        c.rect(cx - 31, yy - 3, 55, 6, 3, track);
                        let v = values[j];
                        let goal = v.unwrap_or(0) as f32;
                        if (self.bars[j] - goal).abs() < 0.5 {
                            self.bars[j] = goal;
                        } else {
                            self.bars[j] += (goal - self.bars[j]) * k.min(1.);
                            moving |= k < 1.;
                        }
                        let len = (self.bars[j] * 0.55).round() as i32;
                        if len > 0 {
                            c.raw_rect(cx - 31, yy - 3, len, 6, 3.min(len / 2), accent);
                        }
                        c.text(
                            cx + 30,
                            yy,
                            44,
                            12,
                            INK,
                            false,
                            &v.map_or("—".into(), |n| format!("{n}%")),
                        );
                    }
                }
                Kind::Pomodoro => {
                    let tile = widgets::timer_tile(c.style.theme, "25:00", 1., false, false);
                    c.p.draw_pixmap(
                        0,
                        0,
                        tile.as_ref(),
                        &PixmapPaint {
                            quality: FilterQuality::Bicubic,
                            ..Default::default()
                        },
                        Transform::from_scale(c.s * 0.28, c.s * 0.28)
                            .post_translate((cx as f32 - 52.64) * c.s, (cy as f32 - 22.4) * c.s),
                        None,
                    );
                }
                Kind::Memo => {
                    c.raw_rect(cx - 22, cy - 26, 44, 52, 8, accent);
                    c.rect(cx - 19, cy - 23, 38, 46, 5, paper);
                    for (n, len) in [24, 24, 15].into_iter().enumerate() {
                        c.raw_rect(cx - 12, cy - 11 + n as i32 * 10, len, 3, 1, accent);
                    }
                }
                Kind::Capture => {
                    let d = 0;
                    for sx in [-1, 1] {
                        for sy in [-1, 1] {
                            let a = cx + sx * (31 + d);
                            let b = cy + sy * (23 + d);
                            c.stroke(&[(a - 13 * sx, b), (a, b), (a, b - 13 * sy)], 3., accent);
                        }
                    }
                    c.raw_rect(
                        cx - 12,
                        cy - 12,
                        24,
                        24,
                        12,
                        [accent[0], accent[1], accent[2], 50],
                    );
                    c.raw_rect(cx - 6, cy - 6, 12, 12, 6, accent);
                }
                Kind::Battery => {
                    let (v, ac, _) = metrics::power();
                    let ink = c.style.theme.palette(SUB);
                    c.raw_rect(cx - 54, cy - 14, 49, 28, 7, ink);
                    c.rect(cx - 52, cy - 12, 45, 24, 5, paper);
                    c.raw_rect(cx - 3, cy - 5, 3, 10, 1, ink);
                    if let Some(level) = v {
                        let len = (41 * level as i32) / 100;
                        if len > 0 {
                            c.raw_rect(cx - 50, cy - 10, len, 20, 4.min(len / 2), accent);
                        }
                    } else if ac {
                        c.stroke(
                            &[
                                (cx - 27, cy - 8),
                                (cx - 34, cy + 1),
                                (cx - 26, cy + 1),
                                (cx - 32, cy + 9),
                            ],
                            2.5,
                            accent,
                        );
                    }
                    let t = v.map_or_else(
                        || {
                            if ac {
                                "交流电源".into()
                            } else {
                                "无电池".into()
                            }
                        },
                        |n| format!("{n}%"),
                    );
                    c.text(
                        cx + 6,
                        cy,
                        64,
                        if v.is_some() { 21 } else { 14 },
                        INK,
                        true,
                        &t,
                    );
                }
                Kind::Network => {
                    self.net.sample();
                    for j in 0..2 {
                        let yy = cy - 28 + j as i32 * 24;
                        let col = [accent, secondary][j];
                        let ax = cx - 51;
                        let sign = if j == 0 { 1 } else { -1 };
                        c.stroke(&[(ax, yy - sign * 6), (ax, yy + sign * 6)], 1.8, col);
                        c.stroke(
                            &[
                                (ax - 4, yy + sign * 2),
                                (ax, yy + sign * 6),
                                (ax + 4, yy + sign * 2),
                            ],
                            1.8,
                            col,
                        );
                        c.text(ax + 15, yy, 111, 14, INK, true, &self.net.speed(j));
                        let peak = self.net.history.iter().map(|a| a[j]).fold(1f64, f64::max);
                        let points: Vec<_> = self
                            .net
                            .history
                            .iter()
                            .enumerate()
                            .map(|(n, v)| {
                                (
                                    cx - 59 + 118 * n as i32 / 31,
                                    cy + 34 - (v[j] / peak * 19.) as i32 - j as i32 * 4,
                                )
                            })
                            .collect();
                        c.stroke(&points, 1.8, col);
                    }
                }
            }
        }
        if moving && opt.style.effects {
            32
        } else if items
            .iter()
            .all(|(_, kind)| matches!(kind, Kind::Memo | Kind::Capture | Kind::Pomodoro))
        {
            0
        } else {
            1000
        }
    }
}
// Inverse-map a single lifted card; the rest of the surface stays pixel aligned.
impl Gallery {
    pub(super) unsafe fn project(&self, b: &Bitmap, size: SIZE, s: f32) {
        let Some((x, y, w, u, v)) = self.tilt else {
            return;
        };
        let left = ((x - 5) as f32 * s) as usize;
        let top = ((y - 5) as f32 * s) as usize;
        let width = ((w + 10) as f32 * s) as usize;
        let height = ((w + 11) as f32 * s) as usize;
        let stride = size.cx as usize;
        if width < 4 || height < 4 || left + width > stride || top + height > size.cy as usize {
            return;
        }
        let pix = std::slice::from_raw_parts_mut(b.data, 4 * stride * size.cy as usize);
        let mut src = Vec::with_capacity(width * height * 4);
        for row in top..top + height {
            let off = (row * stride + left) * 4;
            src.extend_from_slice(&pix[off..off + width * 4]);
        }
        let (mx, my) = (width as f32 / 2., height as f32 / 2.);
        for j in 1..height - 1 {
            let dy = j as f32 - my;
            for i in 1..width - 1 {
                let dx = i as f32 - mx;
                let factor = 1. - (dx / mx * u + dy / my * v) * 0.009;
                let a = (mx + dx * factor).clamp(0., (width - 2) as f32);
                let b = (my + dy * factor).clamp(0., (height - 2) as f32);
                let off = (b as usize * width + a as usize) * 4;
                let dest = ((top + j) * stride + left + i) * 4;
                let (fx, fy) = (a.fract(), b.fract());
                for ch in 0..4 {
                    let interpolate =
                        |n: usize| src[n + ch] as f32 * (1. - fx) + src[n + ch + 4] as f32 * fx;
                    pix[dest + ch] = (interpolate(off) * (1. - fy)
                        + interpolate(off + 4 * width) * fy
                        + 0.5) as u8;
                }
            }
        }
    }
}
