use super::*;
use rgb::FromSlice;
use std::cell::RefCell;
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
};

// Request icons only (not document thumbnails). Keep the returned pixel size;
// the Shell may return a smaller resource for older applications.
pub(crate) unsafe fn from_shell(path: &str) -> Option<Pixmap> {
    let factory: IShellItemImageFactory =
        SHCreateItemFromParsingName(windows::core::PCWSTR(w(path).as_ptr()), None).ok()?;
    let bitmap = factory
        .GetImage(
            windows::Win32::Foundation::SIZE { cx: 256, cy: 256 },
            SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
        )
        .ok()?
        .0;
    let mut info: BITMAP = zeroed();
    let ok = GetObjectW(
        bitmap,
        size_of::<BITMAP>() as _,
        (&mut info as *mut BITMAP).cast(),
    ) != 0;
    let size = info.bmWidth;
    let mut out = None;
    if ok && (32..=1024).contains(&size) && info.bmHeight == size {
        let mut pix = Pixmap::new(size as _, size as _).unwrap();
        let mut hdr: BITMAPINFO = zeroed();
        hdr.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as _;
        hdr.bmiHeader.biWidth = size;
        hdr.bmiHeader.biHeight = -size;
        hdr.bmiHeader.biPlanes = 1;
        hdr.bmiHeader.biBitCount = 32;
        let dc = CreateCompatibleDC(null_mut());
        let copied = GetDIBits(
            dc,
            bitmap,
            0,
            size as _,
            pix.data_mut().as_mut_ptr().cast(),
            &mut hdr,
            DIB_RGB_COLORS,
        );
        DeleteDC(dc);
        if copied == size {
            for c in pix.data_mut().chunks_exact_mut(4) {
                c.swap(0, 2);
                for j in 0..3 {
                    c[j] = c[j].min(c[3])
                }
            }
            // A few legacy shell handlers return a small icon in a large
            // transparent corner. Reject that instead of displaying a speck.
            let mid = pix.data().chunks_exact(4).enumerate().any(|(i, c)| {
                c[3] > 20
                    && i % size as usize > size as usize / 3
                    && i / size as usize > size as usize / 3
            });
            if mid {
                out = Some(pix)
            }
        }
    }
    DeleteObject(bitmap);
    out
}
pub(crate) fn scale(src: &Pixmap, size: u32) -> Pixmap {
    if size == src.width() {
        return src.clone();
    }
    let mut result = Pixmap::new(size, size).unwrap();
    let mut filter = resize::new(
        src.width() as _,
        src.height() as _,
        size as _,
        size as _,
        resize::Pixel::RGBA8,
        resize::Type::Lanczos3,
    )
    .unwrap();
    filter
        .resize(src.data().as_rgba(), result.data_mut().as_rgba_mut())
        .unwrap();
    for c in result.data_mut().chunks_exact_mut(4) {
        for j in 0..3 {
            c[j] = c[j].min(c[3]);
        }
    }
    result
}
#[derive(Clone)]
pub struct AppIcon {
    pub custom: bool,
    src: Pixmap,
    shade: Pixmap,
    cache: RefCell<Vec<Pixmap>>,
}
impl AppIcon {
    pub fn new(src: Pixmap) -> Self {
        let shade = shadow(&scale(&src, 48));
        Self {
            custom: false,
            src,
            shade,
            cache: RefCell::new(vec![]),
        }
    }
    pub fn paint(&self, dst: &mut Pixmap, x: f32, y: f32, side: f32, opacity: i32) {
        let side = side.round().clamp(1., 768.) as u32;
        let (x, y) = (x.round() as i32, y.round() as i32);
        if opacity > 0 {
            // Use the cached silhouette for a soft outer shadow and a short contact
            // shadow. Scale and displacement change with the slider, not just opacity.
            let t = opacity.clamp(0, 100) as f32 / 100.;
            let unit = side as f32 / 48.;
            for (spread, dy, alpha) in [
                (1. + 0.26 * t, 2. + 5. * t, 0.82 * t),
                (1. + 0.04 * t, 1. + 2.5 * t, 0.74 * t),
            ] {
                let k = unit * spread;
                let pad = (64. * k - side as f32) / 2.;
                let style = PixmapPaint {
                    opacity: alpha,
                    quality: FilterQuality::Bilinear,
                    ..Default::default()
                };
                dst.draw_pixmap(
                    0,
                    0,
                    self.shade.as_ref(),
                    &style,
                    Transform::from_row(k, 0., 0., k, x as f32 - pad, y as f32 - pad + dy * unit),
                    None,
                );
            }
        }
        let mut cache = self.cache.borrow_mut();
        let pos = cache
            .iter()
            .position(|p| p.width() == side)
            .unwrap_or_else(|| {
                let max = (1_048_576 / (4 * side * side)).clamp(1, 24) as usize;
                if cache.len() >= max {
                    let last = cache.len() - max;
                    cache.drain(..=last);
                }
                cache.push(scale(&self.src, side));
                cache.len() - 1
            });
        dst.draw_pixmap(
            x,
            y,
            cache[pos].as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
}
pub unsafe fn icon(path: &str) -> AppIcon {
    if let Some(pix) = custom_icon::load(path) {
        let mut image = AppIcon::new(pix);
        image.custom = true;
        return image;
    }
    let pix = match from_shell(path) {
        Some(src) if src.width() >= 48 => src,
        _ => legacy_icon(path),
    };
    AppIcon::new(pix)
}
#[test]
fn scale_preserves_alpha() {
    let mut p = Pixmap::new(256, 256).unwrap();
    panel(&mut p, 16., 20., 220., 216., 50., [255, 30, 30, 215]);
    let icon = AppIcon::new(p);
    let mut dst = Pixmap::new(112, 112).unwrap();
    for side in [50., 72., 50.] {
        icon.paint(&mut dst, 3., 4., side, 0);
    }
    assert_eq!(icon.cache.borrow().len(), 2);
    assert!(dst
        .data()
        .chunks_exact(4)
        .all(|c| c[..3].iter().all(|v| *v <= c[3])));
}

#[test]
fn shadow_slider_changes_cached_icon() {
    let mut src = Pixmap::new(48, 48).unwrap();
    panel(&mut src, 4., 4., 40., 40., 6., [255; 4]);
    let icon = AppIcon::new(src);
    let strength = |n| {
        let mut dst = Pixmap::new(96, 96).unwrap();
        icon.paint(&mut dst, 24., 24., 48., n);
        dst.data()
            .chunks_exact(4)
            .skip(68 * 96)
            .map(|px| px[3] as u32)
            .sum::<u32>()
    };
    assert_eq!(strength(0), 0);
    assert!(strength(50) > 0);
    assert!(strength(100) > strength(50) * 2);
    assert_eq!(strength(0), 0);
}
