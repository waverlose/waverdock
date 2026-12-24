use std::{env, fs, path::PathBuf, process::Command};
use tiny_skia::*;
fn main() {
    let root = env::current_dir().unwrap();
    let src = "素材/海浪笔触 WaverDock 标志.png";
    for file in ["app.manifest", src] {
        println!("cargo:rerun-if-changed={file}");
    }
    println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg=/MANIFESTINPUT:{}",
        root.join("app.manifest").display()
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // Pack the original leading W at multiple Windows icon sizes.
    let logo = Pixmap::load_png(src).unwrap();
    let mut mask = vec![false; 704 * 704];
    let mut stack = vec![(352usize, 215usize)];
    while let Some((x, y)) = stack.pop() {
        if x >= 704
            || y >= 704
            || mask[y * 704 + x]
            || logo.pixel((x + 86) as _, (y + 26) as _).unwrap().alpha() < 32
        {
            continue;
        }
        mask[y * 704 + x] = true;
        stack.extend([
            (x + 1, y),
            (x.wrapping_sub(1), y),
            (x, y + 1),
            (x, y.wrapping_sub(1)),
        ]);
    }
    let mut tile = Pixmap::new(704, 704).unwrap();
    for (i, p) in tile.pixels_mut().iter_mut().enumerate() {
        let x = i % 704;
        let y = i / 704;
        let d = (x.abs_diff(352).saturating_sub(192) as f32)
            .hypot(y.abs_diff(352).saturating_sub(192) as f32);
        if d > 160. {
            continue;
        }
        let sx = x + 86;
        let sy = y + 26;
        let a = if mask[i] {
            logo.pixel(sx as _, sy as _).unwrap().alpha() as u16
        } else {
            0
        };
        let channel = |base: u16, ink: u16| ((base * (255 - a) + ink * a) / 255) as u8;
        *p = PremultipliedColorU8::from_rgba(
            channel(248, 11),
            channel(250, 26),
            channel(255, 48),
            255,
        )
        .unwrap();
    }
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = Vec::new();
    for n in sizes {
        let mut img = Pixmap::new(n, n).unwrap();
        let k = n as f32 / 704.;
        img.draw_pixmap(
            0,
            0,
            tile.as_ref(),
            &PixmapPaint {
                quality: FilterQuality::Bicubic,
                ..Default::default()
            },
            Transform::from_scale(k, k),
            None,
        );
        let bytes = img.encode_png().unwrap();
        ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((bytes.len() as u32).to_le_bytes());
        ico.extend(((6 + sizes.len() * 16 + data.len()) as u32).to_le_bytes());
        data.extend(bytes);
    }
    ico.extend(data);
    fs::write(out.join("WaverDock.ico"), ico).unwrap();
    fs::write(
        out.join("app.rc"),
        r#"1 ICON "WaverDock.ico"
1 VERSIONINFO
FILEVERSION 0,16,7,0
PRODUCTVERSION 0,16,7,0
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904b0"
  BEGIN
   VALUE "FileDescription", "WaverDock\0"
   VALUE "ProductName", "WaverDock\0"
   VALUE "OriginalFilename", "WaverDock.exe\0"
   VALUE "FileVersion", "0.16.7\0"
   VALUE "ProductVersion", "0.16.7\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#,
    )
    .unwrap();
    let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join(r"Windows Kits\10\bin");
    let rc = fs::read_dir(sdk)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join("x64/rc.exe"))
        .filter(|p| p.exists())
        .max()
        .unwrap_or_else(|| "rc.exe".into());
    assert!(Command::new(rc)
        .current_dir(&out)
        .args(["/nologo", "app.rc"])
        .status()
        .unwrap()
        .success());
    println!("cargo:rustc-link-arg={}", out.join("app.res").display());
}
