use super::*;
// A tiny, non-activating overlay carries just the widget, never a desktop snapshot.
pub struct Flight {
    window: HWND,
    owner: HWND,
    from: POINT,
    to: POINT,
    started: Instant,
    adding: bool,
    image: Pixmap,
}
impl Drop for Flight {
    fn drop(&mut self) {
        unsafe {
            KillTimer(self.owner, 80);
            DestroyWindow(self.window);
        }
    }
}
impl Flight {
    pub unsafe fn new(
        owner: HWND,
        widget: &widgets::Widget,
        from: POINT,
        to: POINT,
        scale: f32,
        adding: bool,
    ) -> Option<Self> {
        let size = (188. * scale).ceil() as u32;
        let mut image = Pixmap::new(size, size)?;
        widget.paint(
            &mut image,
            size as f32 / 2.,
            size as f32 / 2.,
            48. * scale,
            1.3 * scale,
            24,
        );
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST,
            w("STATIC").as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if window.is_null() {
            return None;
        }
        let f = Self {
            window,
            owner,
            from,
            to,
            started: Instant::now(),
            adding,
            image,
        };
        if SetTimer(owner, 80, 16, None) == 0 {
            return None;
        }
        f.frame();
        ShowWindow(window, SW_SHOWNOACTIVATE);
        Some(f)
    }
    pub unsafe fn frame(&self) -> bool {
        let t = self.started.elapsed().as_secs_f32() / if self.adding { 0.34 } else { 0.2 };
        if t >= 1. {
            return false;
        }
        let u = t * t * (3. - 2. * t);
        let k = if self.adding {
            1. - 0.23 * u
        } else {
            0.77 - 0.54 * u
        };
        let d = (self.image.width() as f32 * k).ceil() as i32;
        let mut p = Pixmap::new(d as _, d as _).unwrap();
        p.draw_pixmap(
            0,
            0,
            self.image.as_ref(),
            &PixmapPaint {
                quality: FilterQuality::Bilinear,
                ..Default::default()
            },
            Transform::from_scale(k, k),
            None,
        );
        let mut pos = POINT {
            x: self.from.x - d / 2,
            y: self.from.y - d / 2,
        };
        if self.adding {
            pos.x += ((self.to.x - self.from.x) as f32 * u) as i32;
            pos.y += ((self.to.y - self.from.y) as f32 * u - 112. * u * (1. - u)) as i32;
        }
        for px in p.data_mut().chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        let bitmap = Bitmap::new(d, d);
        copy_nonoverlapping(p.data().as_ptr(), bitmap.data, p.data().len());
        let alpha = if self.adding { 1. } else { 1. - u };
        let blend = BLENDFUNCTION {
            BlendOp: 0,
            BlendFlags: 0,
            SourceConstantAlpha: (alpha * 255.) as u8,
            AlphaFormat: 1,
        };
        UpdateLayeredWindow(
            self.window,
            null_mut(),
            &pos,
            &SIZE { cx: d, cy: d },
            bitmap.dc,
            &POINT { x: 0, y: 0 },
            0,
            &blend,
            ULW_ALPHA,
        ) != 0
    }
}
