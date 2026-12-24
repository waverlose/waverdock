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
    unsafe fn present(&self, h: HWND) {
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
        );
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
    ) {
        if !style.tilt {
            self.stop(h);
        }
        let mut frame = Frame::new(b, size, s, style.theme == Theme::Black);
        frame.paint(self.current);
        frame.present(layer);
        self.frame = Some(frame);
    }
    // Keep the logo's restore buffer in sync with the navigation above it.
    pub(super) unsafe fn patch(
        &mut self,
        layer: HWND,
        src: &Bitmap,
        stride: usize,
        rect: [usize; 4],
    ) {
        let Some(frame) = self.frame.as_mut() else {
            return;
        };
        let [x, y, right, bottom] = rect;
        let width = frame.size.cx as usize;
        assert!(right <= width && bottom <= frame.size.cy as usize && right <= stride);
        for row in y..bottom {
            let off = (row * width + x) * 4;
            let len = (right - x) * 4;
            let data = src.data.add((row * stride + x) * 4);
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
