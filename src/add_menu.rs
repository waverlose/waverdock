use super::*;
#[derive(Clone, Copy, PartialEq)]
pub enum AddMenu {
    Root,
    System,
    Path,
}

impl Manager {
    pub fn set_menu(&mut self, next: Option<AddMenu>) {
        self.menu = next;
        self.hot = None;
        self.down = None;
    }
    pub fn back(&mut self) {
        self.set_menu(match self.menu {
            Some(AddMenu::System | AddMenu::Path) => Some(AddMenu::Root),
            _ => None,
        });
    }
}
impl Canvas {
    // Render above the clipped list, not inside its scrolling viewport.
    pub(super) unsafe fn menu_layer(
        &mut self,
        b: Bitmap,
        page: AddMenu,
        paths: &[String],
    ) -> Bitmap {
        let len = self.p.data().len();
        copy_nonoverlapping(b.data, self.p.data_mut().as_mut_ptr(), len);
        for px in self.p.data_mut().chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        self.zones
            .retain(|z| matches!(z.4, Add | Tab(_) | Minimize));
        let count = match page {
            AddMenu::Root => 2,
            AddMenu::Path => 3,
            AddMenu::System => 1 + shortcuts::SYSTEM.len(),
        };
        let (x, y, w) = (520, 63, 206);
        let h = 12 + count as i32 * 38;
        for i in (1..=7).rev() {
            self.raw_rect(x - i, y + 3 - i, w + 2 * i, h + 2 * i, 13 + i, [0, 0, 0, 6]);
        }
        self.rect(x, y, w, h, 13, EDGE);
        self.rect(x + 1, y + 1, w - 2, h - 2, 12, [252, 252, 253, 255]);
        let ink = self.style.theme.palette(SUB);
        for i in 0..count {
            let cy = y + 25 + 38 * i as i32;
            let (text, action, selected) = match (page, i) {
                (AddMenu::Root, 0) => ("添加系统快捷方式", Menu(AddMenu::System), false),
                (AddMenu::Root, _) => ("从路径中添加", Menu(AddMenu::Path), false),
                (AddMenu::System, 0) => ("系统快捷方式", Menu(AddMenu::Root), false),
                (AddMenu::Path, 0) => ("从路径中添加", Menu(AddMenu::Root), false),
                (AddMenu::Path, 1) => ("选择文件或快捷方式", Browse(false), false),
                (AddMenu::Path, _) => ("选择文件夹", Browse(true), false),
                (AddMenu::System, j) => {
                    let (label, id) = shortcuts::SYSTEM[j - 1];
                    (
                        label,
                        Pin(j - 1),
                        paths.iter().any(|p| p.eq_ignore_ascii_case(id)),
                    )
                }
            };
            let back = action == Menu(AddMenu::Root);
            if !selected {
                if self.hot == Some(action) {
                    self.rect(
                        x + 6,
                        cy - 17,
                        w - 12,
                        34,
                        8,
                        [
                            128,
                            128,
                            138,
                            if self.down == Some(action) { 58 } else { 32 },
                        ],
                    );
                }
                self.zone(x + 6, cy - 19, w - 12, 38, action);
            }
            self.text(
                x + if back { 37 } else { 18 },
                cy,
                165,
                if back { 13 } else { 14 },
                if selected || back { SUB } else { INK },
                back,
                text,
            );
            if back {
                self.stroke(
                    &[(x + 24, cy - 4), (x + 20, cy), (x + 24, cy + 4)],
                    1.6,
                    ink,
                );
                self.rect(x + 14, cy + 18, w - 28, 1, 0, EDGE);
            } else if page == AddMenu::Root {
                self.stroke(
                    &[(x + w - 23, cy - 4), (x + w - 19, cy), (x + w - 23, cy + 4)],
                    1.6,
                    ink,
                );
            } else if selected {
                self.stroke(
                    &[(x + w - 28, cy), (x + w - 24, cy + 4), (x + w - 17, cy - 4)],
                    1.7,
                    ink,
                );
            }
        }
        self.finish()
    }
}
