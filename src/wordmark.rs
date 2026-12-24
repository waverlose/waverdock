use super::*;

const WIDTH: f32 = 154.;
const CX: f32 = 105.;
const CY: f32 = 48.;
pub(super) const TIMER: usize = 77;
type Pose = [f32; 3]; // Horizontal, vertical and lift.
fn target(x: i32, y: i32) -> Pose {
    let u = (x as f32 - CX) / 74.;
    let v = (y as f32 - CY) / 25.;
    if u.abs() <= 1. && v.abs() <= 1. {
        [u, v, 1.]
    } else {
        [0.; 3]
    }
}
fn follow(p: &mut Pose, goal: Pose, dt: f32) -> bool {
    let factor = 1. - (-dt * if goal[2] > 0. { 19. } else { 15. }).exp();
    for (a, b) in p.iter_mut().zip(goal) {
        *a += (b - *a) * factor;
        if (b - *a).abs() < 0.002 {
            *a = b;
        }
    }
    *p != goal
}
struct View {
    yaw: (f32, f32),
    pitch: (f32, f32),
    roll: (f32, f32),
    dx: f32,
    dy: f32,
    scale: f32,
}
impl View {
    fn new([u, v, lift]: Pose) -> Self {
        Self {
            yaw: (0.46 * u).sin_cos(),
            pitch: (-0.54 * v).sin_cos(),
            roll: (0.078 * u).sin_cos(),
            dx: 2.5 * u,
            dy: 3. * v,
            scale: 1. + 0.035 * lift,
        }
    }
    // Project nonempty texture tiles to conservative scanline bounds. The
    // inverse sampler still computes the exact same bilinear weights.
    fn ink_rows(&self, rows: &mut Vec<(usize, usize)>, s: f32, ratio: f32) {
        static TILES: std::sync::OnceLock<Vec<[f32; 4]>> = std::sync::OnceLock::new();
        let tiles = TILES.get_or_init(|| {
            let p = texture();
            let w = p.width() as usize;
            let h = p.height() as usize;
            let mut tiles = vec![];
            for y in (0..h).step_by(8) {
                for x in (0..w).step_by(16) {
                    let end = (x + 16).min(w);
                    if (y..(y + 8).min(h)).any(|j| {
                        p.data()[(j * w + x) * 4..(j * w + end) * 4]
                            .chunks_exact(4)
                            .any(|px| px[3] != 0)
                    }) {
                        tiles.push([x as f32 - 1., y as f32 - 1., end as f32, (y + 8) as f32]);
                    }
                }
            }
            tiles
        });
        let (sr, cr) = self.roll;
        let (sy, cy) = self.yaw;
        let (sp, cp) = self.pitch;
        rows.clear();
        rows.resize((312. * s) as usize, (usize::MAX, 0));
        for &[x0, y0, x1, y1] in tiles {
            let (mut l, mut r, mut t, mut b) = (f32::MAX, 0f32, f32::MAX, 0f32);
            for (x, y) in [(x0, y0), (x0, y1), (x1, y0), (x1, y1)] {
                let u = x / ratio - CX + 26.;
                let v = y / ratio - CY + 19.;
                let d = self.scale / (1. - (sy * u - cy * sp * v) / 168.);
                let a = (cy * u + sy * sp * v) * d;
                let k = cp * v * d;
                let xx = (478. + 2.9 * (cr * a - sr * k + self.dx)) * s;
                let yy = (200. + 2.9 * (sr * a + cr * k + self.dy)) * s;
                l = l.min(xx);
                r = r.max(xx);
                t = t.min(yy);
                b = b.max(yy);
            }
            let top = ((t - 1.) as usize).max((92. * s) as usize);
            let bottom = ((b + 1.).ceil() as usize).min(rows.len());
            if top >= bottom {
                continue;
            }
            let left = ((l - 1.) as usize).max((205. * s) as usize);
            let right = ((r + 1.).ceil() as usize).min((750. * s) as usize);
            for row in &mut rows[top..bottom] {
                row.0 = row.0.min(left);
                row.1 = row.1.max(right);
            }
        }
    }
    // Inverse project the screen onto the rotated logo plane, avoiding
    // holes from forward mapping or seams from two transformed triangles.
    fn uv(&self, x: f32, y: f32) -> (f32, f32) {
        let (sr, cr) = self.roll;
        let (sy, cy) = self.yaw;
        let (sp, cp) = self.pitch;
        let x = x - CX - self.dx;
        let y = y - CY - self.dy;
        let b = (cr * y - sr * x) / cp;
        let a = (cr * x + sr * y - sy * sp * b) / cy;
        let d = self.scale + (sy * a - cy * sp * b) / 168.;
        (a / d + CX - 26., b / d + CY - 19.)
    }
}

// Pre-filter the original transparent PNG once, keeping enough resolution
// for high DPI and for sub-pixel perspective sampling during motion.
fn texture() -> &'static Pixmap {
    static TEXTURE: std::sync::OnceLock<Pixmap> = std::sync::OnceLock::new();
    TEXTURE.get_or_init(|| {
        let src = Pixmap::decode_png(include_bytes!("../素材/海浪笔触 WaverDock 标志.png"))
            .expect("embedded WaverDock PNG");
        let (w, h) = (src.width(), src.height());
        let mut out = Pixmap::new(w.div_ceil(4), h.div_ceil(4)).unwrap();
        let stride = out.width();
        for y in 0..out.height() {
            for x in 0..stride {
                let mut rgba = [0u32; 4];
                let mut n = 0;
                for j in y * 4..h.min(y * 4 + 4) {
                    for i in x * 4..w.min(x * 4 + 4) {
                        let k = ((w * j + i) * 4) as usize;
                        for c in 0..4 {
                            rgba[c] += src.data()[k + c] as u32;
                        }
                        n += 1;
                    }
                }
                let k = ((y * stride + x) * 4) as usize;
                for c in 0..4 {
                    out.data_mut()[k + c] = ((rgba[c] + n / 2) / n) as u8;
                }
            }
        }
        out
    })
}
struct Frame {
    bmp: Bitmap,
    size: SIZE,
    scale: f32,
    base: Vec<u8>,
    dark: bool,
}
impl Frame {
    unsafe fn new(bmp: Bitmap, size: SIZE, scale: f32, dark: bool) -> Self {
        let lines = ((83. * scale) as usize).min(size.cy as usize);
        let base = std::slice::from_raw_parts(bmp.data, lines * size.cx as usize * 4).to_vec();
        Self {
            bmp,
            size,
            scale,
            base,
            dark,
        }
    }
    unsafe fn paint(&mut self, pose: Pose) {
        let tex = texture();
        let view = View::new(pose);
        let s = self.scale;
        let dst = std::slice::from_raw_parts_mut(self.bmp.data, self.base.len());
        dst.copy_from_slice(&self.base);
        let stride = self.size.cx as usize;
        let ratio = tex.width() as f32 / WIDTH;
        let count = (ratio / s).ceil().clamp(1., 4.) as usize;
        let samples = (count * count) as u32;
        let inv = 1. / (s * count as f32);
        for j in (14. * s) as usize..dst.len() / (4 * stride) {
            for i in (14. * s) as usize..(197. * s) as usize {
                let mut rgba = [0u32; 4];
                for dy in 0..count {
                    let y = ((j * count + dy) as f32 + 0.5) * inv;
                    for dx in 0..count {
                        let x = ((i * count + dx) as f32 + 0.5) * inv;
                        let (u, v) = view.uv(x, y);
                        let (u, v) = ((u * ratio) as u32, (v * ratio) as u32);
                        if u >= tex.width() || v >= tex.height() {
                            continue;
                        }
                        let k = ((v * tex.width() + u) * 4) as usize;
                        for c in 0..4 {
                            rgba[c] += tex.data()[k + c] as u32;
                        }
                    }
                }
                if rgba[3] == 0 {
                    continue;
                }
                let k = (j * stride + i) * 4;
                let a = (rgba[3] + samples / 2) / samples;
                for c in 0..4 {
                    let fg = if self.dark || c == 3 {
                        a
                    } else {
                        (rgba[2 - c] + samples / 2) / samples
                    };
                    dst[k + c] = (fg + (dst[k + c] as u32 * (255 - a) + 127) / 255).min(255) as u8;
                }
            }
        }
    }
    unsafe fn present(&self, h: HWND) -> bool {
        let blend = BLENDFUNCTION {
            BlendOp: 0,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: 1,
        };
        UpdateLayeredWindow(
            h,
            null_mut(),
            null(),
            &self.size,
            self.bmp.dc,
            &POINT { x: 0, y: 0 },
            0,
            &blend,
            ULW_ALPHA,
        ) != 0
    }
}

#[derive(Default)]
pub(super) struct Motion {
    current: Pose,
    goal: Pose,
    clock: Option<Instant>,
    frame: Option<Frame>,
}
impl Motion {
    pub(super) unsafe fn install(
        &mut self,
        h: HWND,
        layer: HWND,
        b: Bitmap,
        size: SIZE,
        s: f32,
        style: Style,
    ) -> bool {
        if !style.tilt {
            self.stop(h);
        }
        let mut frame = Frame::new(b, size, s, style.theme == Theme::Black);
        frame.paint(self.current);
        self.frame = Some(frame);
        self.present(layer)
    }
    pub(super) unsafe fn present(&self, layer: HWND) -> bool {
        self.frame.as_ref().is_some_and(|f| f.present(layer))
    }
    // Keep the logo's restore buffer in sync with the navigation above it.
    pub(super) unsafe fn patch(
        &mut self,
        layer: HWND,
        src: &Bitmap,
        stride: usize,
        rect: [usize; 4],
    ) {
        self.patch_bytes(layer, src.data, stride, rect);
    }
    pub(super) unsafe fn patch_preview(&mut self, layer: HWND, p: &mut Pixmap, rect: [usize; 4]) {
        let stride = p.width() as usize;
        let [x, y, right, bottom] = rect;
        for row in y..bottom {
            for px in
                p.data_mut()[(row * stride + x) * 4..(row * stride + right) * 4].chunks_exact_mut(4)
            {
                px.swap(0, 2);
            }
        }
        self.patch_bytes(layer, p.data().as_ptr(), stride, rect);
    }
    unsafe fn patch_bytes(&mut self, layer: HWND, src: *const u8, stride: usize, rect: [usize; 4]) {
        let Some(frame) = self.frame.as_mut() else {
            return;
        };
        let [x, y, right, bottom] = rect;
        let width = frame.size.cx as usize;
        assert!(right <= width && bottom <= frame.size.cy as usize && right <= stride);
        for row in y..bottom {
            let off = (row * width + x) * 4;
            let len = (right - x) * 4;
            let data = src.add((row * stride + x) * 4);
            copy_nonoverlapping(data, frame.bmp.data.add(off), len);
            if off + len <= frame.base.len() {
                copy_nonoverlapping(data, frame.base.as_mut_ptr().add(off), len);
            }
        }
        frame.present(layer);
    }
    pub(super) fn pixels(&self) -> *mut u8 {
        self.frame.as_ref().unwrap().bmp.data
    }
    unsafe fn stop(&mut self, h: HWND) {
        KillTimer(h, TIMER);
        self.clock = None;
        self.goal = [0.; 3];
        self.current = self.goal;
    }
    unsafe fn aim(&mut self, h: HWND, next: Pose) {
        self.goal = next;
        if self.clock.is_none() && self.current != next {
            self.clock = Some(Instant::now());
            SetTimer(h, TIMER, 16, None);
        }
    }
    unsafe fn tick(&mut self, h: HWND, layer: HWND) {
        let Some(last) = self.clock else { return };
        let now = Instant::now();
        let running = follow(
            &mut self.current,
            self.goal,
            now.duration_since(last).as_secs_f32(),
        );
        self.clock = running.then_some(now);
        if !running {
            KillTimer(h, TIMER);
        }
        if let Some(f) = self.frame.as_mut() {
            f.paint(self.current);
            f.present(layer);
        }
    }
}
impl Manager {
    pub unsafe fn motion_event(&mut self, msg: &MSG, x: i32, y: i32, enabled: bool) {
        self.signature_event(msg, x, y, enabled);
        match msg.message {
            WM_TIMER if msg.wParam == TIMER => self.motion.tick(self.h, self.layer),
            WM_MOUSEMOVE | WM_LBUTTONUP
                if enabled
                    && self.down.is_none()
                    && self.grip.is_none()
                    && self.slide.is_none() =>
            {
                self.motion.aim(self.h, target(x, y))
            }
            WM_LBUTTONDOWN | 0x02a3 | WM_KEYDOWN => self.motion.aim(self.h, [0.; 3]),
            _ => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tilt_and_rest() {
        let left = target(33, 34);
        let right = target(177, 62);
        assert!(left[0] < 0. && left[1] < 0. && right[0] > 0. && right[1] > 0.);
        assert_eq!(target(105, 48), [0., 0., 1.]);
        assert_eq!(target(130, 99), [0.; 3]);
        let mut p = [0.; 3];
        assert!(follow(&mut p, left, 0.016));
        assert!(p[0] > left[0] && p[0] < 0.);
        for _ in 0..40 {
            follow(&mut p, [0.; 3], 0.016);
        }
        assert_eq!(p, [0.; 3]);
    }
    #[test]
    fn plane_is_perspective() {
        let f = View::new([1., 0., 1.]);
        let l = f.uv(50., 58.).1 - f.uv(50., 38.).1;
        let r = f.uv(160., 58.).1 - f.uv(160., 38.).1;
        assert!(l > r);
    }
}

#[cfg(test)]
#[test]
fn motion_round_trip() {
    unsafe {
        let s = 2.;
        let size = SIZE { cx: 420, cy: 192 };
        let b = Bitmap::new(size.cx, size.cy);
        let len = (size.cx * size.cy * 4) as usize;
        for p in std::slice::from_raw_parts_mut(b.data, len).chunks_exact_mut(4) {
            p.copy_from_slice(&[240, 234, 232, 255]);
        }
        let mut frame = Frame::new(b, size, s, false);
        let mut pose = [0.; 3];
        frame.paint(pose);
        let before = std::slice::from_raw_parts(frame.bmp.data, len).to_vec();
        let mut output =
            std::env::var_os("WAVER_PREVIEW_BGRA").map(|p| std::fs::File::create(p).unwrap());
        for i in 0..120 {
            let goal = if (9..96).contains(&i) {
                let angle = (i - 9) as f32 * std::f32::consts::TAU / 86.;
                target(
                    105 + (72. * angle.cos()) as i32,
                    48 + (23. * angle.sin()) as i32,
                )
            } else {
                [0.; 3]
            };
            follow(&mut pose, goal, 1. / 30.);
            if output.is_some() || i == 30 || i == 119 {
                frame.paint(pose);
                let data = std::slice::from_raw_parts(frame.bmp.data, len);
                if i == 30 {
                    assert!(before != data);
                }
                if i == 119 {
                    assert!(before == data);
                }
                if let Some(f) = &mut output {
                    use std::io::Write;
                    f.write_all(data).unwrap();
                }
            }
        }
    }
}

// The larger About signature reuses the small wordmark's perspective projection.
// Only this horizontal strip is restored and repainted while it moves.
const ART_TIMER: usize = 85;
#[derive(Default)]
pub(super) struct SignatureArt {
    wave: Vec<WaveColumn>,
    invalidated: bool,
    lit: Vec<u8>,
    rows: Vec<(usize, usize)>,
    last_head: Option<f32>,
    base: Vec<u8>,
    pose: Pose,
    goal: Pose,
    last: Option<Instant>,
    pulse: Option<Instant>,
    style: Style,
    running: bool,
}
// Samples refer only to pixels inside the ribbon, never the navigation strip.
struct WaveColumn {
    x: f32,
    first: usize,
    samples: Vec<([u8; 4], f32)>,
}
fn tint(px: &mut [u8], col: [u32; 3], alpha: f32) {
    let a = (alpha.clamp(0., 1.) * 255.).round() as u32;
    for i in 0..3 {
        px[i] = ((col[i] * a + px[i] as u32 * (255 - a) + 127) / 255) as u8;
    }
    px[3] = (a + (px[3] as u32 * (255 - a) + 127) / 255) as u8;
}
impl SignatureArt {
    // Store only the content pane, never the independently animated sidebar.
    fn snapshot(out: &mut Vec<u8>, data: &[u8], size: SIZE, s: f32) {
        let left = (204. * s) as usize * 4;
        let right = (751. * s) as usize * 4;
        out.clear();
        for row in data[Self::span(size, s)].chunks_exact(size.cx as usize * 4) {
            out.extend_from_slice(&row[left..right]);
        }
    }

    fn span(size: SIZE, s: f32) -> std::ops::Range<usize> {
        let stride = size.cx as usize * 4;
        (85. * s) as usize * stride..(321. * s) as usize * stride
    }
    unsafe fn paint(&mut self, b: &Bitmap, size: SIZE, s: f32) -> bool {
        let now = Instant::now();
        let dt = self
            .last
            .replace(now)
            .map_or(0.016, |t| (now - t).as_secs_f32().min(0.05));
        let old = self.pose;
        let moving = follow(&mut self.pose, self.goal, dt);
        let t = self
            .pulse
            .map_or(1., |at| (now - at).as_secs_f32() / 1.32)
            .min(1.);
        if t >= 1. {
            self.pulse = None;
        }
        let stride = size.cx as usize;
        let dst = std::slice::from_raw_parts_mut(b.data, stride * size.cy as usize * 4);
        let redraw = self.invalidated || self.wave.is_empty() || old != self.pose;
        if redraw {
            let rebuild = self.invalidated || self.wave.is_empty();
            self.invalidated = false;
            self.paint_logo(dst, size, s);
            if rebuild {
                self.cache_wave(dst, stride, s);
            } else {
                // The curve geometry is independent of the perspective transform.
                for col in &mut self.wave {
                    let mut i = col.first;
                    for (base, _) in &mut col.samples {
                        base.copy_from_slice(&dst[i..i + 4]);
                        i += stride * 4;
                    }
                }
            }
        }
        let ribbon = match self.style.theme {
            Theme::Black => [255, 237, 225],
            Theme::Purple => [218, 85, 138],
            Theme::White => [98, 72, 53],
        };
        // A single soft highlight travels along a fixed curve on entry.
        let head = -1.42 + 2.84 * t;
        let previous = self.last_head.replace(head);
        for col in &self.wave {
            if !redraw
                && (col.x - head).abs() > 0.42
                && previous.is_some_and(|h| (col.x - h).abs() > 0.42)
            {
                continue;
            }
            let d = (col.x - head) / 0.42;
            let light = (1. - d * d).max(0.).powi(3);
            let mut i = col.first;
            for (base, coverage) in &col.samples {
                let px = &mut dst[i..i + 4];
                px.copy_from_slice(base);
                tint(px, ribbon, *coverage * (0.24 + 0.72 * light));
                i += stride * 4;
            }
        }
        moving || self.pulse.is_some()
    }
    fn cache_wave(&mut self, dst: &[u8], stride: usize, s: f32) {
        let left = (211. * s) as usize;
        self.wave
            .resize_with((745. * s) as usize - left, || WaveColumn {
                x: 0.,
                first: 0,
                samples: vec![],
            });
        for (ix, col) in self.wave.iter_mut().enumerate() {
            let x = ix + left;
            let q = ((x as f32 + 0.5) / s - 478.) / 267.;
            let edge = (1. - q * q).max(0.);
            let phase = q * 3.8 + 0.35;
            let y = (276. + phase.sin() * 13.) * s;
            let top = (y - 12. * s).floor() as usize;
            col.x = q;
            col.first = (top * stride + x) * 4;
            col.samples.clear();
            for row in top..(y + 12. * s).ceil() as usize {
                let dist = (row as f32 + 0.5 - y).abs();
                // Analytic pixel coverage plus a continuous soft halo.
                let core = (0.5 + 0.64 * s - dist).clamp(0., 1.);
                let halo = (1. - dist / (12. * s)).max(0.).powi(3);
                let j = (row * stride + x) * 4;
                col.samples.push((
                    dst[j..j + 4].try_into().unwrap(),
                    edge * (0.83 * core + 0.17 * halo),
                ));
            }
        }
    }
    fn paint_logo(&mut self, dst: &mut [u8], size: SIZE, s: f32) {
        let [u, v, lift] = self.pose;
        let view = View::new([u * 0.86, v * 0.82, lift * 1.7]);
        let tex = texture();
        let ratio = tex.width() as f32 / WIDTH;
        let stride = size.cx as usize;
        let x0 = (204. * s) as usize * 4;
        let x1 = (751. * s) as usize * 4;
        let row_len = x1 - x0;
        let cached = lift == 1. && !self.lit.is_empty();
        let background = if cached { &self.lit } else { &self.base };
        for (row, raw) in dst[Self::span(size, s)]
            .chunks_exact_mut(stride * 4)
            .zip(background.chunks_exact(row_len))
        {
            row[x0..x1].copy_from_slice(raw);
        }
        let dark = self.style.theme == Theme::Black;
        let purple = self.style.theme == Theme::Purple;
        let ink: [u32; 3] = if dark {
            [255, 251, 249]
        } else if purple {
            [98, 36, 56]
        } else {
            [50, 28, 13]
        };
        let ribbon = if dark {
            [255, 215, 188]
        } else {
            [150, 108, 87]
        };
        // Once lift settles the glow no longer depends on cursor position.
        if !cached {
            for iy in (92. * s) as usize..(312. * s) as usize {
                let y = (iy as f32 + 0.5) / s;
                let fy = (1. - ((y - 202.) / 110.).powi(2)).max(0.).powi(2);
                for ix in (205. * s) as usize..(750. * s) as usize {
                    let x = (ix as f32 + 0.5) / s;
                    let q = (x - 478.) / 270.;
                    let glow = fy * (1. - q * q).max(0.).powi(2) * (0.07 + 0.08 * lift);
                    if glow > 0.002 {
                        let j = (iy * stride + ix) * 4;
                        tint(&mut dst[j..j + 4], ribbon, glow);
                    }
                }
            }
            if lift == 1. {
                Self::snapshot(&mut self.lit, dst, size, s);
            }
        }
        view.ink_rows(&mut self.rows, s, ratio);
        for (iy, &(left, right)) in self.rows.iter().enumerate() {
            let y = (iy as f32 + 0.5) / s;
            for ix in left..right {
                let x = (ix as f32 + 0.5) / s;
                let j = (iy * stride + ix) * 4;
                let px = &mut dst[j..j + 4];
                let (tx, ty) = view.uv((x - 478.) / 2.9 + CX, (y - 200.) / 2.9 + CY);
                let (tx, ty) = (tx * ratio, ty * ratio);
                if tx < 0.
                    || ty < 0.
                    || tx >= tex.width() as f32 - 1.
                    || ty >= tex.height() as f32 - 1.
                {
                    continue;
                }
                let idx = (ty as usize * tex.width() as usize + tx as usize) * 4 + 3;
                let (fx, fy) = (tx.fract(), ty.fract());
                let sample =
                    |i: usize| tex.data()[i] as f32 * (1. - fx) + tex.data()[i + 4] as f32 * fx;
                let alpha =
                    (sample(idx) * (1. - fy) + sample(idx + 4 * tex.width() as usize) * fy) / 255.;
                if alpha > 0. {
                    tint(px, ink, alpha);
                }
            }
        }
    }
}
impl Manager {
    // The layered window retains its presented pixels. A reopen always
    // rebuilds the CPU-side bitmap from the current settings.
    pub unsafe fn release_layers(&mut self) {
        self.motion.stop(self.h);
        self.motion.frame = None;
        self.glide = None;
        self.signature = Default::default();
        self.demo.release_buffers();
        for timer in [ART_TIMER, 81, 79] {
            KillTimer(self.h, timer);
        }
    }
    pub(super) unsafe fn signature_frame(
        &mut self,
        b: &Bitmap,
        size: SIZE,
        s: f32,
        style: Style,
        preview: bool,
    ) {
        if self.tab != 6 {
            self.signature = Default::default();
            KillTimer(self.h, ART_TIMER);
            return;
        }
        let art = &mut self.signature;
        let span = SignatureArt::span(size, s);
        if art.base.is_empty() && style.effects && !preview {
            art.pulse = Some(Instant::now());
        }
        let data = std::slice::from_raw_parts(b.data, span.end);
        SignatureArt::snapshot(&mut art.base, data, size, s);
        art.lit.clear();
        art.invalidated = true;
        art.style = style;
        if art.paint(b, size, s) && !preview && !art.running {
            art.running = SetTimer(self.h, ART_TIMER, 16, None) != 0;
        }
    }
    pub unsafe fn signature_pulse(&mut self, style: Style) {
        if self.tab == 6 && style.effects {
            self.signature.pulse = Some(Instant::now());
            self.signature.running = SetTimer(self.h, ART_TIMER, 16, None) != 0;
        }
    }
    unsafe fn signature_event(&mut self, msg: &MSG, x: i32, y: i32, enabled: bool) {
        if self.tab != 6 {
            return;
        }
        let art = &mut self.signature;
        if msg.message == WM_TIMER && msg.wParam == ART_TIMER {
            if let Some(frame) = self.motion.frame.as_ref() {
                if IsWindowVisible(self.h) != 0 && !art.base.is_empty() && art.running {
                    let again = art.paint(&frame.bmp, frame.size, frame.scale);
                    frame.present(self.layer);
                    if again {
                        return;
                    }
                }
            }
            KillTimer(self.h, ART_TIMER);
            art.running = false;
        } else if matches!(msg.message, WM_MOUSEMOVE | 0x02a3 | WM_KILLFOCUS) {
            let on = msg.message == WM_MOUSEMOVE
                && enabled
                && (247..709).contains(&x)
                && (130..290).contains(&y);
            let next = if on {
                [
                    (x - 478) as f32 / 231.,
                    ((y - 201) as f32 / 73.).clamp(-1., 1.),
                    1.,
                ]
            } else {
                [0.; 3]
            };
            if art.goal != next {
                art.goal = next;
                if !art.running {
                    art.running = SetTimer(self.h, ART_TIMER, 16, None) != 0;
                }
            }
        }
    }
}

#[test]
fn about_flow_preserves_sidebar_and_logo() {
    unsafe {
        let size = SIZE { cx: 768, cy: 554 };
        let b = Bitmap::new(size.cx, size.cy);
        std::ptr::write_bytes(b.data, 0, 768 * 554 * 4);
        let mut art = SignatureArt {
            base: vec![0; (751 - 204) * 236 * 4],
            ..Default::default()
        };
        let sidebar = (190 * 768 + 50) * 4;
        *b.data.add(sidebar) = 93;
        assert!(!art.paint(&b, size, 1.));
        assert_eq!(*b.data.add(sidebar), 93);
        let pixels = || std::slice::from_raw_parts(b.data, 768 * 554 * 4).to_vec();
        let before = pixels();
        art.pulse = Some(Instant::now() - std::time::Duration::from_millis(660));
        assert!(art.paint(&b, size, 1.));
        let during = pixels();
        assert_eq!(before[..250 * 768 * 4], during[..250 * 768 * 4]);
        assert!(before != during);
        art.pulse = Some(Instant::now() - std::time::Duration::from_secs(2));
        assert!(!art.paint(&b, size, 1.));
        assert!(before == pixels());
    }
}

#[test]
fn ink_bounds_cover_all_bilinear_samples() {
    let tex = texture();
    let ratio = tex.width() as f32 / WIDTH;
    let w = tex.width() as usize;
    let mut rows = vec![];
    for s in [1., 1.25, 1.5, 2.] {
        for u in [-0.86, 0., 0.86] {
            for v in [-0.82, 0., 0.82] {
                let view = View::new([u, v, 1.7]);
                view.ink_rows(&mut rows, s, ratio);
                for (iy, &(left, right)) in rows.iter().enumerate().skip((92. * s) as usize) {
                    for ix in (205. * s) as usize..(750. * s) as usize {
                        if (left..right).contains(&ix) {
                            continue;
                        }
                        let x = (ix as f32 + 0.5) / s;
                        let y = (iy as f32 + 0.5) / s;
                        let (a, b) = view.uv((x - 478.) / 2.9 + CX, (y - 200.) / 2.9 + CY);
                        let (a, b) = (a * ratio, b * ratio);
                        if a < 0. || b < 0. || a >= w as f32 - 1. || b >= tex.height() as f32 - 1. {
                            continue;
                        }
                        let i = b as usize * w + a as usize;
                        for j in [i, i + 1, i + w, i + w + 1] {
                            assert_eq!(tex.data()[j * 4 + 3], 0);
                        }
                    }
                }
            }
        }
    }
}
