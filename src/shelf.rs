use super::*;
use Choice::*;

const PAGE: usize = 12;
const CELL: i32 = 86;
const LEFT: i32 = 24;
const TOP: i32 = 62;
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Folder,
    More,
    Filter,
}
pub struct Shelf {
    pub mode: Mode,
    pub paths: Vec<String>,
    pub name: String,
    pub hidden: Vec<bool>,
    page: usize,
    icons: Vec<AppIcon>,
    selected: Option<usize>,
    draft: Option<String>,
}
impl Shelf {
    pub unsafe fn new(
        mode: Mode,
        name: String,
        paths: Vec<String>,
        prefs: &apps::Preferences,
    ) -> Self {
        let hidden = paths.iter().map(|p| prefs.hidden(p)).collect();
        let mut g = Self {
            mode,
            name,
            paths,
            hidden,
            page: 0,
            icons: vec![],
            selected: None,
            draft: None,
        };
        g.load();
        g
    }
    unsafe fn load(&mut self) {
        self.icons = self
            .paths
            .iter()
            .skip(self.page * PAGE)
            .take(PAGE)
            .map(|p| icon(p))
            .collect();
    }
    fn cols(&self) -> i32 {
        self.paths.len().clamp(3, 4) as i32
    }
    pub(super) fn size(&self) -> (i32, i32) {
        (
            LEFT * 2 + self.cols() * CELL,
            TOP + CELL * ((self.paths.len().clamp(1, PAGE) as i32 + 3) / 4) + 50,
        )
    }
    fn hit(&self, x: i32, y: i32) -> Option<Choice> {
        let (w, h) = self.size();
        if self.mode == Mode::Folder && (20..w - 20).contains(&x) && (16..56).contains(&y) {
            if self.draft.is_none() && (w - 132..w - 84).contains(&x) {
                return Some(AddMember);
            }
            return Some(EditName);
        }
        if self.selected.is_some() && (h - 48..h - 14).contains(&y) {
            let i = self.selected?;
            if (LEFT..LEFT + 112).contains(&x) {
                return Some(Extract(i));
            }
            if (w - LEFT - 112..w - LEFT).contains(&x) {
                return Some(Unpin(i));
            }
        }
        if self.selected.is_none() && (h - 48..h - 14).contains(&y) {
            if self.page > 0 && (w - 106..w - 68).contains(&x) {
                return Some(Prev);
            }
            if (self.page + 1) * PAGE < self.paths.len() && (w - 66..w - 20).contains(&x) {
                return Some(Next);
            }
        }
        if x < LEFT || x >= w - LEFT || y < TOP || y >= h - 50 {
            return None;
        }
        let i = ((y - TOP) / CELL * self.cols() + (x - LEFT) / CELL) as usize + self.page * PAGE;
        (i < self.paths.len()).then_some(Pick(i))
    }
    pub(super) fn draw(&self, c: &mut Canvas, hot: Option<Choice>, down: Option<Choice>) {
        let (w, h) = self.size();
        for d in 1..9 {
            c.raw_rect(
                10 - d,
                12 - d,
                w - 20 + 2 * d,
                h - 20 + 2 * d,
                18 + d,
                [0, 0, 0, 7],
            );
        }
        c.rect(9, 9, w - 18, h - 18, 18, EDGE);
        c.rect(10, 10, w - 20, h - 20, 17, [246, 246, 248, 255]);
        let editing = self.draft.is_some();
        let title = if let Some(value) = &self.draft {
            format!("{value}│")
        } else {
            self.name.clone()
        };
        c.text(
            LEFT + 6,
            37,
            if editing { w - 120 } else { w - 166 },
            16,
            INK,
            true,
            &title,
        );
        if self.mode == Mode::Folder && !editing {
            c.text(
                w - 120,
                37,
                38,
                12,
                if hot == Some(AddMember) { INK } else { SUB },
                false,
                "添加",
            );
        }
        if self.mode == Mode::Folder {
            c.text(
                w - 77,
                37,
                60,
                12,
                if hot == Some(EditName) { INK } else { SUB },
                false,
                if editing { "完成" } else { "重命名" },
            );
        } else {
            c.text(
                w - 74,
                37,
                60,
                12,
                SUB,
                false,
                &format!("{}{}", self.paths.len(), lang::pick(" 个", "")),
            );
        }
        if self.paths.is_empty() {
            c.text(w / 2 - 55, TOP + 37, 160, 13, SUB, false, "暂无可筛选应用");
        }
        for (j, image) in self.icons.iter().enumerate() {
            let i = self.page * PAGE + j;
            let x = LEFT + (j as i32 % self.cols()) * CELL;
            let y = TOP + (j as i32 / self.cols()) * CELL;
            if hot == Some(Pick(i)) || self.selected == Some(i) {
                c.rect(
                    x + 2,
                    y,
                    82,
                    82,
                    12,
                    [128, 128, 140, if down == Some(Pick(i)) { 68 } else { 36 }],
                );
            }
            image.paint(
                &mut c.p,
                (x + 21) as f32 * c.s,
                (y + 9) as f32 * c.s,
                44. * c.s,
                0,
            );
            let title = apps::title(&self.paths[i]);
            let len = title
                .chars()
                .map(|t| if t.is_ascii() { 7 } else { 12 })
                .sum::<i32>()
                .min(76);
            let pad = (CELL - len) / 2;
            c.text(x + pad, y + 68, CELL - pad - 3, 12, INK, false, &title);
            if self.mode == Mode::Filter {
                c.rect(
                    x + 56,
                    y + 5,
                    17,
                    17,
                    8,
                    if self.hidden[i] {
                        EDGE
                    } else {
                        [0, 122, 255, 255]
                    },
                );
                if !self.hidden[i] {
                    c.stroke(
                        &[(x + 60, y + 13), (x + 63, y + 16), (x + 69, y + 10)],
                        1.6,
                        c.style.theme.selected_text(),
                    );
                }
            }
        }
        if let Some(i) = self.selected {
            for (x, id, label) in [
                (LEFT, Extract(i), "移到程序坞"),
                (w - LEFT - 112, Unpin(i), "取消固定"),
            ] {
                c.rect(
                    x,
                    h - 46,
                    112,
                    28,
                    8,
                    [130, 130, 140, if hot == Some(id) { 60 } else { 30 }],
                );
                c.text(
                    x + 56 - label.chars().count() as i32 * 6,
                    h - 32,
                    90,
                    12,
                    if id == Unpin(i) {
                        [208, 51, 48, 255]
                    } else {
                        INK
                    },
                    false,
                    label,
                );
            }
        } else {
            let text = match self.mode {
                Mode::Folder => "拖动排序 · 右键管理",
                Mode::Filter => "勾选要显示的应用",
                Mode::More => "点击切换窗口",
            };
            c.text(LEFT + 5, h - 32, w - 145, 12, SUB, false, text);
            if self.paths.len() > PAGE {
                c.text(
                    w - 139,
                    h - 32,
                    50,
                    12,
                    SUB,
                    false,
                    &format!("{}/{}", self.page + 1, self.paths.len().div_ceil(PAGE)),
                );
                for (x, id, label) in [(w - 90, Prev, "‹"), (w - 50, Next, "›")] {
                    c.text(
                        x,
                        h - 33,
                        28,
                        20,
                        if hot == Some(id) { INK } else { SUB },
                        false,
                        label,
                    );
                }
            }
        }
    }
}

impl DockMenu {
    pub(super) unsafe fn grid_event(&mut self, msg: &MSG, x: i32, y: i32) -> Option<Choice> {
        let grid = self.grid.as_mut()?;
        let target = grid.hit(x, y);
        let mut result = None;
        let mut page = None;
        match msg.message {
            WM_MOUSEMOVE => {
                TrackMouseEvent(&mut TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                    dwFlags: TME_LEAVE,
                    hwndTrack: self.h,
                    dwHoverTime: 0,
                });
                if self.hot == target {
                    return None;
                }
                self.hot = target;
            }
            0x02a3 => self.hot = None,
            WM_LBUTTONDOWN => {
                self.down = target;
                SetCapture(self.h);
            }
            WM_LBUTTONUP => {
                let down = self.down.take();
                if GetCapture() != self.h {
                    return None;
                }
                ReleaseCapture();
                if down == target {
                    result = target;
                } else if let (Some(Pick(i)), Some(Pick(j))) = (down, target) {
                    if grid.mode == Mode::Folder {
                        result = Some(Swap(i, j));
                    }
                }
                if result.is_none() {
                    grid.selected = None;
                }
            }
            WM_RBUTTONUP if grid.mode == Mode::Folder => {
                grid.selected = match target {
                    Some(Pick(i)) => Some(i),
                    _ => None,
                };
                grid.draft = None;
            }
            WM_MOUSEWHEEL if self.down.is_none() => page = Some(((msg.wParam >> 16) as i16) < 0),
            WM_KEYDOWN if msg.wParam == 27 => {
                if grid.draft.take().is_none() && grid.selected.take().is_none() {
                    ShowWindow(self.h, SW_HIDE);
                }
            }
            WM_KEYDOWN
                if msg.wParam == 65
                    && grid.draft.is_some()
                    && windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(17) < 0 =>
            {
                grid.draft = Some(String::new());
            }
            WM_CHAR if grid.draft.is_some() => {
                let draft = grid.draft.as_mut().unwrap();
                match msg.wParam {
                    13 => result = Some(Rename),
                    8 => {
                        draft.pop();
                    }
                    32..=65535 if draft.chars().count() < 16 => {
                        if let Some(ch) = char::from_u32(msg.wParam as u32) {
                            draft.push(ch);
                        }
                    }
                    _ => return None,
                }
            }
            _ => return None,
        }
        match result {
            Some(EditName) if grid.draft.is_none() => {
                grid.selected = None;
                grid.draft = Some(grid.name.clone());
                result = None;
            }
            Some(EditName | Rename) => {
                let value = grid.draft.take().unwrap_or_default();
                if value.trim().is_empty() {
                    result = None;
                } else {
                    grid.name = value.trim().to_owned();
                    result = Some(Rename);
                }
            }
            Some(Prev | Next) => {
                page = Some(result == Some(Next));
                result = None;
            }
            Some(Pick(i)) if grid.mode == Mode::Filter => grid.hidden[i] = !grid.hidden[i],
            _ => {}
        }
        if let Some(forward) = page {
            if forward && (grid.page + 1) * PAGE < grid.paths.len() {
                grid.page += 1;
            }
            if !forward {
                grid.page = grid.page.saturating_sub(1);
            }
            grid.selected = None;
            grid.load();
            self.hot = None;
        }
        self.draw();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn popup_grid() {
        unsafe {
            let base = std::env::var("WINDIR").unwrap();
            let samples: Vec<_> = ["notepad", "calc", "mspaint", "control"]
                .iter()
                .map(|v| format!("{base}\\System32\\{v}.exe"))
                .collect();
            let mut g = Shelf::new(
                Mode::Folder,
                "常用工具".into(),
                samples,
                &apps::Preferences::default(),
            );
            assert!(g.hit(58, 98) == Some(Pick(0)));
            assert!(g.hit(340, 98) == Some(Pick(3)));
            assert!(g.hit(340, 29) == Some(EditName));
            assert!(g.hit(280, 29) == Some(AddMember));
            let (w, h) = g.size();
            let mut c = Canvas {
                style: Style {
                    theme: Theme::Black,
                    ..Default::default()
                },
                s: 1.,
                p: Pixmap::new(w as _, h as _).unwrap(),
                hot: None,
                down: None,
                labels: vec![],
                zones: vec![],
            };
            g.draw(&mut c, Some(Pick(1)), None);
            let b = c.finish();
            if let Some(dir) = std::env::var_os("WAVER_SHELF_PREVIEW") {
                copy_nonoverlapping(b.data, c.p.data_mut().as_mut_ptr(), c.p.data().len());
                for p in c.p.data_mut().chunks_exact_mut(4) {
                    p.swap(0, 2);
                }
                c.p.save_png(PathBuf::from(dir).join("folder.png")).unwrap();
            }
            g.selected = Some(1);
            assert!(g.hit(68, h - 33) == Some(Extract(1)));
            assert!(g.hit(w - 68, h - 33) == Some(Unpin(1)));
            g.paths.resize(28, "demo".to_string());
            g.page = 2;
            assert!(g.hit(58, 98) == Some(Pick(24)));
            assert!(g.hit(58, 189).is_none());
            let _ = overflow_icon(27);
        }
    }
}
