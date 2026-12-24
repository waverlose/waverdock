use super::*;
#[derive(Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Theme {
    #[default]
    White,
    Black,
    Purple,
}
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Style {
    pub effects: bool,
    pub tilt: bool,
    pub theme: Theme,
    pub frost: bool,
    pub transparency: i32,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            theme: Theme::White,
            effects: true,
            tilt: true,
            frost: false,
            transparency: 25,
        }
    }
}
impl Style {
    pub(crate) fn opacity(self) -> i32 {
        if self.frost {
            100 - self.transparency.clamp(0, 60)
        } else {
            100
        }
    }
}
impl Theme {
    pub(super) fn palette(self, c: RGB) -> RGB {
        use Theme::*;
        let swatch = |w: RGB, b: RGB, p: RGB| match self {
            White => w,
            Black => b,
            Purple => p,
        };
        match c {
            INK => swatch(INK, [242, 242, 246, 255], [41, 31, 68, 255]),
            SUB => swatch(SUB, [187, 187, 196, 255], [102, 87, 130, 255]),
            [246, 246, 248, 255] => swatch(c, [29, 29, 32, 255], [246, 244, 253, 255]),
            [232, 234, 240, 255] => swatch(c, [21, 21, 24, 255], [234, 228, 250, 255]),
            [252, 252, 253, 255] => swatch(c, [41, 41, 45, 255], [253, 251, 255, 255]),
            [230, 230, 233, 255] | [211, 213, 220, 255] | [209, 210, 217, 255] | EDGE => {
                swatch(c, [62, 62, 67, 255], [222, 214, 238, 255])
            }
            [212, 212, 217, 255] | [197, 197, 202, 255] | [193, 193, 197, 255] => {
                swatch(c, [87, 87, 93, 255], [208, 200, 223, 255])
            }
            [169, 169, 175, 255] => swatch(c, [76, 76, 81, 255], [176, 167, 194, 255]),
            [208, 51, 48, 255] => swatch(c, [255, 118, 114, 255], c),
            [0, 122, 255, a] | [0, 115, 245, a] | [23, 65, 134, a] => {
                swatch([38, 39, 44, a], [230, 230, 237, a], [121, 77, 225, a])
            }
            [0, 103, 232, 255] | [0, 80, 200, 255] => {
                swatch([76, 76, 81, 255], [200, 200, 210, 255], [101, 58, 198, 255])
            }
            _ => c,
        }
    }
    pub(super) fn selected_text(self) -> RGB {
        if self == Theme::Black {
            [24, 24, 27, 255]
        } else {
            WHITE
        }
    }
}
impl Canvas {
    pub(super) fn inactive_switch(&mut self, left: i32, right: i32, y: i32, title: &str) {
        self.text(left, y, right - left - 12, 14, SUB, false, title);
        self.rect(right, y - 10, 34, 20, 10, [140, 140, 150, 68]);
        self.rect(right + 1, y - 9, 18, 18, 9, [255, 255, 255, 160]);
    }
    pub(super) fn settings(&mut self, opt: &Options, startup: bool, edit: Option<&NumberEdit>) {
        self.text(225, 95, 230, 15, INK, true, "窗口主题");
        for (i, (theme, name)) in [
            (Theme::White, "白色"),
            (Theme::Black, "黑色"),
            (Theme::Purple, "紫色"),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 224 + i as i32 * 176;
            let y = 119;
            let chosen = self.style.theme == theme;
            let hover = self.hot == Some(Choose(theme));
            let edge = if chosen {
                self.style.theme.palette([0, 122, 255, 255])
            } else if hover {
                self.style.theme.palette(SUB)
            } else {
                self.style.theme.palette(EDGE)
            };
            self.raw_rect(x, y, 156, 108, 13, edge);
            let pad = if chosen { 3 } else { 1 };
            self.raw_rect(
                x + pad,
                y + pad,
                156 - pad * 2,
                108 - pad * 2,
                13 - pad,
                theme.palette([246, 246, 248, 255]),
            );
            self.raw_rect(x + 6, y + 6, 44, 96, 8, theme.palette([232, 234, 240, 255]));
            let accent = theme.palette([0, 122, 255, 255]);
            self.raw_rect(x + 11, y + 27, 34, 9, 3, accent);
            for j in 0..2 {
                self.raw_rect(
                    x + 14,
                    y + 45 + j * 12,
                    23 - j * 5,
                    3,
                    1,
                    theme.palette([197, 197, 202, 255]),
                );
            }
            self.raw_rect(x + 60, y + 21, 35, 5, 2, theme.palette(INK));
            self.raw_rect(x + 59, y + 36, 80, 49, 6, theme.palette(EDGE));
            self.raw_rect(
                x + 60,
                y + 37,
                78,
                47,
                5,
                theme.palette([252, 252, 253, 255]),
            );
            for k in 0..2 {
                let line = y + 49 + 22 * k;
                self.raw_rect(x + 67, line, 23, 3, 1, theme.palette([197, 197, 202, 255]));
                self.raw_rect(
                    x + 113,
                    line - 3,
                    17,
                    10,
                    5,
                    if k == 0 {
                        accent
                    } else {
                        theme.palette([197, 197, 202, 255])
                    },
                );
                self.raw_rect(
                    x + 114 + 7 * (1 - k),
                    line - 2,
                    8,
                    8,
                    4,
                    theme.selected_text(),
                );
            }
            self.text(
                x + 64,
                250,
                46,
                14,
                if chosen { INK } else { SUB },
                chosen,
                name,
            );
            self.zone(x, y, 156, 148, Choose(theme));
        }
        self.text(225, 289, 224, 15, INK, true, "材质与动效");
        self.group(310, 144);
        self.toggle(334, 6, "磨砂玻璃", opt.style.frost);
        self.rule(358);
        self.slider(382, 4, opt, edit);
        self.rule(406);
        self.switch(241, 425, 430, 15, "界面动效", opt.style.effects);
        if opt.style.effects {
            self.switch(496, 682, 430, 7, "字标 3D 倾斜", opt.style.tilt);
        } else {
            self.inactive_switch(496, 682, 430, "字标 3D 倾斜");
        }
        self.group(468, 50);
        self.switch(241, 425, 493, 8, "开机自启", startup);
        self.switch(496, 682, 493, 30, "显示运行中的应用", opt.running.enabled);
    }
    pub(super) fn apply_glass(&mut self) {
        if !self.style.frost {
            return;
        }
        let opacity = self.style.opacity();
        for v in self.p.data_mut() {
            *v = ((*v as i32 * opacity + 50) / 100) as u8;
        }
    }
}
// Optional native background blur. If unavailable, per-pixel translucency
// still works without changing the opacity of content or taking screenshots.
pub(super) unsafe fn blur(h: HWND, enabled: bool) -> bool {
    #[repr(C)]
    struct Accent {
        state: i32,
        flags: u32,
        color: u32,
        animation: u32,
    }
    #[repr(C)]
    struct Attribute {
        kind: i32,
        value: *mut Accent,
        len: usize,
    }
    type SetAccent = unsafe extern "system" fn(HWND, *mut Attribute) -> i32;
    let user = GetModuleHandleW(w("user32.dll").as_ptr());
    let Some(proc) = GetProcAddress(user, c"SetWindowCompositionAttribute".as_ptr().cast()) else {
        return false;
    };
    let call: SetAccent = std::mem::transmute(proc);
    let mut accent = Accent {
        state: if enabled { 3 } else { 0 },
        flags: 0,
        color: 0,
        animation: 0,
    };
    let mut attr = Attribute {
        kind: 19,
        value: &mut accent,
        len: size_of::<Accent>(),
    };
    call(h, &mut attr) != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn theme_round_trip() {
        let mut opt = Options::default();
        opt.style.theme = Theme::Purple;
        opt.slide_dock(4, TRACK + SPAN + 40);
        let loaded: Options = serde_json::from_slice(&serde_json::to_vec(&opt).unwrap()).unwrap();
        assert!(loaded.style.theme == Theme::Purple && loaded.style.frost);
        assert_eq!(loaded.style.transparency, 60);
        assert_eq!(loaded.layout.values(), Layout::default().values());
    }
}

// Merge equal scanlines into bands. Only the corners need separate bands,
// and the coverage test tracks the exact DPI-scaled path used by tiny-skia.
pub(super) unsafe fn clip_frame(h: HWND, frame: &[u8], width: usize, transparency: i32) -> bool {
    let min_alpha = ((255 * (100 - transparency.clamp(0, 60)) + 100) / 200) as u8;
    let mut bands: Vec<RECT> = Vec::new();
    for (y, row) in frame.chunks_exact(4 * width).enumerate() {
        let inside = |p: &[u8]| p[3] >= min_alpha;
        let Some(left) = row.chunks_exact(4).position(inside) else {
            continue;
        };
        let right = row.chunks_exact(4).rposition(inside).unwrap() + 1;
        let y = y as i32;
        if let Some(prev) = bands.last_mut() {
            if prev.left == left as i32 && prev.right == right as i32 && prev.bottom == y {
                prev.bottom += 1;
                continue;
            }
        }
        bands.push(RECT {
            left: left as i32,
            top: y,
            right: right as i32,
            bottom: y + 1,
        });
    }
    if bands.is_empty() {
        return false;
    }
    let rgn = CreateRectRgn(0, 0, 0, 0);
    if rgn.is_null() {
        return false;
    }
    for r in bands {
        let band = CreateRectRgnIndirect(&r);
        if band.is_null() {
            DeleteObject(rgn);
            return false;
        }
        let ok = CombineRgn(rgn, rgn, band, RGN_OR) != 0;
        DeleteObject(band);
        if !ok {
            DeleteObject(rgn);
            return false;
        }
    }
    // Ownership transfers to USER32 only after SetWindowRgn succeeds.
    if SetWindowRgn(h, rgn, 1) == 0 {
        DeleteObject(rgn);
        return false;
    }
    true
}
