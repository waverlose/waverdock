use super::*;
pub const COMPUTER: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Look {
    pub gap: i32,
    pub radius: Option<i32>,
    pub reflection: bool,
    pub reflection_level: i32,
    pub bounce: bool,
    pub shape: Shape,
    pub tilt: bool,
    pub magnetic: bool,
    pub snap: bool,
    #[serde(default = "default_peak")]
    pub peak: u32,
}
impl Default for Look {
    fn default() -> Self {
        Self {
            shape: Shape::Round,
            gap: 19,
            radius: None,
            reflection: false,
            reflection_level: 52,
            bounce: true,
            tilt: true,
            magnetic: true,
            snap: true,
            peak: default_peak(),
        }
    }
}
pub fn default_peak() -> u32 {
    143
}
#[derive(Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Shape {
    #[default]
    Round,
    Pill,
    Glass,
}
impl Options {
    pub fn preset(&self) -> usize {
        if !self.backdrop {
            return 0;
        }
        match self.look.shape {
            Shape::Round => 1,
            Shape::Pill => 2,
            Shape::Glass => 3,
        }
    }
    pub fn set_preset(&mut self, n: usize) {
        self.backdrop = n != 0;
        self.look.radius = None;
        self.look.shape = match n {
            2 => Shape::Pill,
            3 => Shape::Glass,
            _ => Shape::Round,
        };
    }
    pub fn pitch(&self) -> f32 {
        37. + self.look.gap.clamp(6, 36) as f32
    }
    pub fn radius(&self) -> i32 {
        self.look
            .radius
            .unwrap_or(match self.look.shape {
                Shape::Round => 17,
                Shape::Pill => 31,
                Shape::Glass => 22,
            })
            .clamp(0, 31)
    }
    pub fn base(&self, height: f32) -> (f32, [u8; 4]) {
        let radius = height * self.radius() as f32 / 62.;
        let color = if self.look.shape == Shape::Glass {
            [19, 25, 39, 107]
        } else {
            [22, 25, 33, 239]
        };
        (radius, color)
    }
    pub fn peak(&self) -> f32 {
        self.look.peak.clamp(105, 175) as f32 / 100.
    }
}
// The pointer maps to a stable insertion slot; a small dead band prevents
// adjacent items from jittering as the pointer crosses a midpoint.
pub fn insertion(x: f32, y: f32, count: usize, pitch: f32, last: Option<usize>) -> Option<usize> {
    if count == 0 || !(4.0..=100.).contains(&y) || x < 6. || x > 32. + pitch * count as f32 {
        return None;
    }
    if let Some(i) = last.filter(|i| *i < count) {
        if (x - (19. + pitch * (i as f32 + 0.5))).abs() < pitch / 2. + 3. {
            return Some(i);
        }
    }
    Some((((x - 19.) / pitch) as usize).min(count - 1))
}
#[derive(Default, Clone, Copy)]
pub struct Motion {
    pub u: f32,
    pub v: f32,
    pub shift: f32,
    pub pull: f32,
    pub rise: f32,
}
impl Motion {
    pub fn tick(&mut self, opt: &Options, active: bool, dx: f32, dy: f32, shift: f32) -> bool {
        let k = if opt.style.effects { 0.28 } else { 1. };
        let u = (dx / 28.).clamp(-1., 1.);
        let v = (dy / 30.).clamp(-1., 1.);
        let tilt = active && opt.style.effects && opt.look.tilt;
        let magnet = active && opt.style.effects && opt.look.magnetic;
        let mut moved = ease(&mut self.u, if tilt { u } else { 0. }, k);
        moved |= ease(&mut self.v, if tilt { v } else { 0. }, k);
        moved |= ease(&mut self.pull, if magnet { 5. * u } else { 0. }, k);
        moved |= ease(&mut self.rise, if magnet { 6. * v } else { 0. }, k);
        moved |= ease(&mut self.shift, shift, k);
        moved
    }
}
// Inverse perspective on the hovered icon only. Sample premultiplied pixels
// so transparent edges remain clean on both light and dark wallpapers.
pub fn paint(icon: &AppIcon, p: &mut Pixmap, x: f32, y: f32, side: f32, shadow: i32, m: Motion) {
    if m.u.abs() + m.v.abs() < 0.025 {
        icon.paint(p, x, y, side, shadow);
        return;
    }
    let n = (side * 1.55).ceil().clamp(4., 1536.) as u32;
    let mut src = Pixmap::new(n, n).unwrap();
    let half = n as f32 * 0.5;
    let margin = half - side * 0.5;
    icon.paint(&mut src, margin, margin, side, shadow);
    let mut out = Pixmap::new(n, n).unwrap();
    let (sy, cy) = (m.u * 0.48).sin_cos();
    let (sp, cp) = (-m.v * 0.49).sin_cos();
    let (sr, cr) = (m.u * 0.09).sin_cos();
    let data = src.data();
    let stride = n as usize * 4;
    for (i, px) in out.data_mut().chunks_exact_mut(4).enumerate() {
        let dx = (i % n as usize) as f32 + 0.5 - half;
        let dy = (i / n as usize) as f32 + 0.5 - half;
        let b = (cr * dy - sr * dx) / cp;
        let a = (cr * dx + sr * dy - sy * sp * b) / cy;
        let d = 1. + (sy * a - cy * sp * b) / (3.1 * side);
        let u = a / d + half - 0.5;
        let v = b / d + half - 0.5;
        if u < 0. || v < 0. || u >= (n - 1) as f32 || v >= (n - 1) as f32 {
            continue;
        }
        let k = v as usize * stride + u as usize * 4;
        let (fu, fv) = (u.fract(), v.fract());
        for ch in 0..4 {
            let row = |j: usize| data[j + ch] as f32 * (1. - fu) + data[j + ch + 4] as f32 * fu;
            px[ch] = (row(k) * (1. - fv) + row(k + stride) * fv + 0.5) as u8;
        }
    }
    p.draw_pixmap(
        (x - margin).round() as _,
        (y - margin).round() as _,
        out.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}
#[test]
fn drag_slots() {
    assert_eq!(insertion(76., 55., 4, 56., Some(0)), Some(0));
    assert_eq!(insertion(80., 55., 4, 56., Some(0)), Some(1));
    assert_eq!(insertion(200., 55., 4, 56., None), Some(3));
    assert_eq!(insertion(200., -10., 4, 56., None), None);
    assert_eq!(insertion(200., 55., 2, 56., None), None);
    assert_eq!(insertion(20., 55., 0, 56., None), None);
}
#[test]
fn preferences() {
    let mut opt: Options = serde_json::from_str(r#"{"backdrop":true}"#).unwrap();
    assert_eq!(opt.preset(), 1);
    assert_eq!(opt.look.peak, 143);
    opt.slide_dock(5, 800);
    assert_eq!(opt.peak(), 1.75);
    opt.look.snap = true;
    opt.slide_dock(1, 511);
    assert_eq!(opt.layout.x, 50);
    opt.style.effects = false;
    let mut m = Motion::default();
    m.tick(&opt, true, 20., 20., 0.);
    assert_eq!((m.pull, m.u), (0., 0.));
}

#[test]
fn projected_alpha() {
    let mut tex = Pixmap::new(64, 64).unwrap();
    panel(&mut tex, 1., 1., 62., 62., 9., [95, 151, 253, 255]);
    let icon = AppIcon::new(tex);
    let mut dst = Pixmap::new(112, 112).unwrap();
    paint(
        &icon,
        &mut dst,
        24.,
        24.,
        64.,
        30,
        Motion {
            u: -0.9,
            v: 0.65,
            ..Default::default()
        },
    );
    assert!(dst
        .data()
        .chunks_exact(4)
        .all(|p| p[..3].iter().all(|v| *v <= p[3])));
    assert!(dst.pixel(56, 56).unwrap().alpha() > 240);
}

pub fn bounce(t: f32) -> f32 {
    if !(0.0..0.54).contains(&t) {
        return 0.;
    }
    let (phase, h) = if t < 0.33 {
        (t / 0.33, 16.)
    } else {
        ((t - 0.33) / 0.21, 5.)
    };
    4. * h * phase * (1. - phase)
}
pub fn reflect(
    icon: &AppIcon,
    dst: &mut Pixmap,
    left: f32,
    base: f32,
    side: f32,
    height: f32,
    level: i32,
) {
    let intensity = level.clamp(0, 100) as f32 / 100.;
    if intensity == 0. {
        return;
    }
    let height = height * (0.48 + intensity);
    let n = side.round().max(1.) as u32;
    let rows = height.round().max(1.) as u32;
    let mut image = Pixmap::new(n, n).unwrap();
    icon.paint(&mut image, 0., 0., side, 0);
    let mut strip = Pixmap::new(n, rows).unwrap();
    for y in 0..rows {
        let t = y as f32 / rows as f32;
        let source = n - 1 - (t * n as f32 * 0.75) as u32;
        let k = (source * n * 4) as usize;
        let off = (y * n * 4) as usize;
        let alpha = (1. - t).powi(2) * intensity;
        for (out, input) in strip.data_mut()[off..off + n as usize * 4]
            .iter_mut()
            .zip(&image.data()[k..])
        {
            *out = (*input as f32 * alpha).round() as u8;
        }
    }
    dst.draw_pixmap(
        left.round() as _,
        base.round() as _,
        strip.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}
#[test]
fn appearance_limits() {
    let mut o = Options::default();
    assert_eq!(o.pitch(), 56.);
    o.slide_dock(6, 0);
    assert_eq!(o.pitch(), 43.);
    assert_eq!(insertion(84., 55., 3, o.pitch(), None), Some(1));
    o.slide_dock(7, 999);
    assert_eq!(o.base(62.).0, 31.);
    assert!(o.backdrop);
    assert!(bounce(0.16) > bounce(0.44));
    assert_eq!(bounce(0.6), 0.);
}

#[test]
fn reflection_fades() {
    let mut tex = Pixmap::new(48, 48).unwrap();
    tex.fill(tiny_skia::Color::WHITE);
    let icon = AppIcon::new(tex);
    let mut dst = Pixmap::new(48, 24).unwrap();
    reflect(&icon, &mut dst, 0., 0., 48., 18., 52);
    assert!(dst.pixel(20, 0).unwrap().alpha() > dst.pixel(20, 9).unwrap().alpha());
    assert_eq!(dst.pixel(20, 19).unwrap().alpha(), 0);
    let mut strong = Pixmap::new(48, 32).unwrap();
    reflect(&icon, &mut strong, 0., 0., 48., 18., 100);
    assert!(strong.pixel(20, 0).unwrap().alpha() > dst.pixel(20, 0).unwrap().alpha());
    assert!(strong.pixel(20, 19).unwrap().alpha() > 0);
    assert_eq!(
        serde_json::from_str::<Look>(r#"{"reflection":true}"#)
            .unwrap()
            .reflection_level,
        52
    );
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Edge {
    Left,
    #[default]
    Bottom,
    Right,
}
impl Edge {
    pub fn side(self) -> bool {
        self != Self::Bottom
    }
}
// Along runs left-to-right or top-to-bottom. Depth increases toward the screen edge.
pub struct Axis {
    pub edge: Edge,
    pub pad: f32,
    pub depth: f32,
}
impl Axis {
    pub fn new(edge: Edge, wide: bool) -> Self {
        let pad = if edge.side() && wide { 15. } else { 0. };
        Self {
            edge,
            pad,
            depth: if edge.side() { 324. + pad * 2. } else { 134. },
        }
    }
    pub fn point(&self, u: f32, v: f32) -> (f32, f32) {
        match self.edge {
            Edge::Bottom => (u, v),
            Edge::Left => (134. + self.pad - v, u),
            Edge::Right => (self.depth - 134. - self.pad + v, u),
        }
    }
    pub fn local(&self, x: f32, y: f32) -> (f32, f32) {
        match self.edge {
            Edge::Bottom => (x, y),
            Edge::Left => (y, 134. + self.pad - x),
            Edge::Right => (y, x - self.depth + 134. + self.pad),
        }
    }
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32, f32) {
        let (a, b) = self.point(x, y);
        match self.edge {
            Edge::Bottom => (a, b, w, h),
            Edge::Left => (a - h, b, h, w),
            Edge::Right => (a, b, h, w),
        }
    }
}
#[test]
fn side_axes() {
    for edge in [Edge::Left, Edge::Bottom, Edge::Right] {
        let axis = Axis::new(edge, true);
        for (u, v) in [(47., 91.), (103., 129. + axis.pad)] {
            let (x, y) = axis.point(u, v);
            assert_eq!(axis.local(x, y), (u, v));
        }
    }
    let mut l: Layout = serde_json::from_str(r#"{"scale":100,"x":15,"y":90,"shadow":0}"#).unwrap();
    assert_eq!(l.edge, Edge::Bottom);
    l.choose_edge(Edge::Left);
    assert_eq!((l.x, l.y), (50, 100));
    l.x = 25;
    l.choose_edge(Edge::Right);
    assert_eq!(l.x, 25);
    l.choose_edge(Edge::Bottom);
    assert_eq!((l.x, l.y), (15, 90));
}

pub fn side_reflect(
    icon: &AppIcon,
    dst: &mut Pixmap,
    x: f32,
    y: f32,
    side: f32,
    edge: Edge,
    length: f32,
    level: i32,
) {
    let intensity = level.clamp(0, 100) as f32 / 100.;
    if intensity == 0. {
        return;
    }
    let length = length * (0.48 + intensity);
    let n = side.round().max(1.) as u32;
    let cols = length.round().max(1.) as u32;
    let mut img = Pixmap::new(n, n).unwrap();
    icon.paint(&mut img, 0., 0., side, 0);
    let mut strip = Pixmap::new(cols, n).unwrap();
    let left = edge == Edge::Left;
    for j in 0..cols {
        let t = j as f32 / cols as f32;
        let k = (t * n as f32 * 0.75) as u32;
        let src = if left { k } else { n - 1 - k };
        let dx = if left { cols - 1 - j } else { j };
        let alpha = (1. - t).powi(2) * intensity;
        for i in 0..n {
            let from = ((i * n + src) * 4) as usize;
            let to = ((i * cols + dx) * 4) as usize;
            for channel in 0..4 {
                strip.data_mut()[to + channel] = (img.data()[from + channel] as f32 * alpha) as u8;
            }
        }
    }
    let start = if left { x - length } else { x + side };
    dst.draw_pixmap(
        start.round() as _,
        y.round() as _,
        strip.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}
