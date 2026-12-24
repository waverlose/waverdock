use super::*;
use std::result::Result::Ok;
use std::{fs, path::Path};
use windows_sys::Win32::Graphics::GdiPlus::*;

// A stable filename per launch target keeps artwork separate from pins and shortcuts.
fn target(path: &str) -> Option<PathBuf> {
    let key = path
        .replace('/', std::path::MAIN_SEPARATOR_STR)
        .to_lowercase();
    let hash = key.bytes().fold(0xcbf29ce484222325u64, |v, b| {
        (v ^ b as u64).wrapping_mul(0x100000001b3)
    });
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("WaverDock")
            .join("icons")
            .join(format!("{hash:016x}.png")),
    )
}

pub fn load(path: &str) -> Option<Pixmap> {
    let file = target(path)?;
    if fs::metadata(&file).ok()?.len() > 2_000_000 {
        return None;
    }
    let bytes = fs::read(file).ok()?;
    if bytes.get(16..24)? != [0, 0, 1, 0, 0, 0, 1, 0] {
        return None;
    }
    Pixmap::decode_png(&bytes).ok()
}

fn store(file: &Path, pix: Option<&Pixmap>) -> std::io::Result<()> {
    if let Some(pix) = pix {
        fs::create_dir_all(file.parent().unwrap())?;
        let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, pix.encode_png().map_err(std::io::Error::other)?)?;
        fs::rename(tmp, file)
    } else {
        match fs::remove_file(file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }
}

struct Session(usize);
struct Image(*mut GpBitmap);
struct Graphics(*mut GpGraphics);
impl Drop for Session {
    fn drop(&mut self) {
        unsafe { GdiplusShutdown(self.0) }
    }
}
impl Drop for Image {
    fn drop(&mut self) {
        unsafe {
            GdipDisposeImage(self.0.cast());
        }
    }
}
impl Drop for Graphics {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteGraphics(self.0);
        }
    }
}

// Decode once when the user chooses an image. Fit into transparent padding,
// retaining premultiplied alpha for the existing dock shadow and zoom renderer.
unsafe fn read_image(path: &str) -> Option<Pixmap> {
    if fs::metadata(path).ok()?.len() > 32 * 1024 * 1024 {
        return None;
    }
    let ext = Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "bmp" | "ico") {
        return None;
    }
    if ext == "ico" {
        if let Some(src) = icons::from_shell(path) {
            return Some(icons::scale(&src, 256));
        }
    }
    let mut token = 0;
    let config = GdiplusStartupInput {
        GdiplusVersion: 1,
        ..zeroed()
    };
    if GdiplusStartup(&mut token, &config, null_mut()) != 0 {
        return None;
    }
    let _session = Session(token);
    let mut src = null_mut();
    if GdipCreateBitmapFromFile(w(path).as_ptr(), &mut src) != 0 {
        return None;
    }
    let src = Image(src);
    let (mut width, mut height) = (0, 0);
    if GdipGetImageWidth(src.0.cast(), &mut width) != 0
        || GdipGetImageHeight(src.0.cast(), &mut height) != 0
        || width == 0
        || height == 0
        || width.max(height) > 8192
        || width * height > 32_000_000
    {
        return None;
    }
    let side = width.max(height);
    let fit = |size: u32| ((size * 256 + side / 2) / side).max(1) as i32;
    let (a, b) = (fit(width), fit(height));
    let mut pix = Pixmap::new(256, 256)?;
    {
        let mut dst = null_mut();
        if GdipCreateBitmapFromScan0(
            256,
            256,
            1024,
            0xE200B,
            pix.data_mut().as_mut_ptr(),
            &mut dst,
        ) != 0
        {
            return None;
        }
        let dst = Image(dst);
        let mut g = null_mut();
        if GdipGetImageGraphicsContext(dst.0.cast(), &mut g) != 0 {
            return None;
        }
        let g = Graphics(g);
        GdipSetInterpolationMode(g.0, InterpolationModeHighQualityBicubic);
        GdipSetPixelOffsetMode(g.0, PixelOffsetModeHalf);
        if GdipDrawImageRectI(g.0, src.0.cast(), (256 - a) / 2, (256 - b) / 2, a, b) != 0 {
            return None;
        }
    }
    for px in pix.data_mut().chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    pix.data().chunks_exact(4).any(|p| p[3] > 0).then_some(pix)
}

pub unsafe fn change(owner: HWND, path: &str, reset: bool) -> Option<AppIcon> {
    let error = || {
        alert(lang::pick(
            "无法保存自定义图标。",
            "Could not save the custom icon.",
        ))
    };
    let Some(file) = target(path) else {
        error();
        return None;
    };
    let pix = if reset {
        None
    } else {
        let source = match shortcuts::browse_icon(owner) {
            Ok(path) => path,
            Err(e) if e.code().0 as u32 == 0x800704c7 => return None,
            Err(_) => {
                alert(lang::pick(
                    "无法打开选择窗口。",
                    "Cannot open the file picker.",
                ));
                return None;
            }
        };
        let Some(pic) = read_image(&source) else {
            alert(lang::pick(
                "图片无效或过大。请选择 PNG、ICO、JPG 或 BMP 图片。",
                "Invalid or oversized image. Choose a PNG, ICO, JPG or BMP file.",
            ));
            return None;
        };
        Some(pic)
    };
    if store(&file, pix.as_ref()).is_err() {
        error();
        return None;
    }
    Some(apps::artwork(path))
}

#[test]
fn icon_round_trip() {
    let dir = std::env::temp_dir().join(format!("wd-icon-test-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("测试.png");
    let mut pic = Pixmap::new(80, 40).unwrap();
    pic.fill(tiny_skia::Color::from_rgba8(240, 30, 10, 128));
    pic.save_png(&src).unwrap();
    let key = format!("WaverDock-Test-{}", std::process::id());
    let dest = target(&key).unwrap();
    let decoded = unsafe { read_image(src.to_str().unwrap()) }.unwrap();
    assert_eq!(decoded.pixel(10, 10).unwrap().alpha(), 0);
    let mid = decoded.pixel(128, 128).unwrap();
    assert_eq!(mid.alpha(), 128);
    assert!(mid.red() > mid.blue() && mid.red() <= 128);
    store(&dest, Some(&decoded)).unwrap();
    fs::remove_file(&src).unwrap();
    assert!(load(&key.to_uppercase()).is_some());
    store(&dest, None).unwrap();
    assert!(load(&key).is_none());
    fs::remove_dir(dir).unwrap();
}
