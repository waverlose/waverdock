use super::*;
use crate::{
    lang::pick,
    memo::{Hit, View, Zone},
};
impl Canvas {
    fn memo_tabs(&mut self, view: &View) {
        self.rect(14, 9, 138, 33, 11, [135, 135, 147, 38]);
        let (left, width) = view.mark;
        panel(
            &mut self.p,
            left * self.s,
            12. * self.s,
            width * self.s,
            27. * self.s,
            8. * self.s,
            if self.style.theme == Theme::Black {
                [68, 68, 74, 255]
            } else {
                self.style.theme.palette([252, 252, 253, 255])
            },
        );
        for (x, id, title) in [
            (17, Hit::Body, pick("备忘", "Notes")),
            (83, Hit::Tasks, pick("待办", "Tasks")),
        ] {
            let selected = view.book.todo.checklist == (id == Hit::Tasks);
            self.centered(
                x,
                25,
                66,
                13,
                if selected || view.hot == Some(id) {
                    INK
                } else {
                    SUB
                },
                selected,
                title,
            );
        }
    }
    fn note_button(
        &mut self,
        zones: &mut Vec<Zone>,
        view: &View,
        rect: (i32, i32, i32),
        action: Hit,
        label: &str,
        selected: bool,
    ) {
        let (x, y, width) = rect;
        zones.push((x, y - 14, width, 28, action));
        let hover = view.hot == Some(action);
        let delete = matches!(action, Hit::Delete(_) | Hit::Remove(_));
        if delete && view.confirming == Some(action) {
            self.raw_rect(x, y - 13, width, 26, 9, [193, 47, 49, 255]);
            self.centered(x, y, width, 13, WHITE, true, pick("确认", "Confirm"));
            return;
        }
        if hover || selected {
            self.raw_rect(
                x,
                y - 13,
                width,
                26,
                9,
                if delete {
                    [224, 65, 65, 26]
                } else {
                    [130, 130, 145, if hover { 49 } else { 32 }]
                },
            );
        }
        self.centered(
            x,
            y,
            width,
            13,
            if delete && hover {
                [208, 51, 48, 255]
            } else if delete {
                SUB
            } else {
                INK
            },
            selected,
            label,
        );
    }
    fn note_pin(
        &mut self,
        zones: &mut Vec<Zone>,
        view: &View,
        action: Hit,
        x: i32,
        y: i32,
        on: bool,
    ) {
        zones.push((x - 16, y - 15, 32, 30, action));
        let hot = view.hot == Some(action);
        if hot {
            self.raw_rect(x - 14, y - 14, 28, 28, 9, [130, 130, 145, 48]);
        }
        let mut paint = Paint::default();
        paint.set_color(color(self.style.theme.palette(if on {
            [0, 122, 255, 255]
        } else if hot {
            INK
        } else {
            SUB
        })));
        let mut pin = PathBuilder::new();
        pin.move_to(-4., -7.);
        pin.line_to(4., -7.);
        pin.line_to(3., -5.);
        pin.line_to(3., -1.);
        pin.quad_to(5.5, 0., 5.5, 2.);
        pin.line_to(-5.5, 2.);
        pin.quad_to(-5.5, 0., -3., -1.);
        pin.line_to(-3., -5.);
        pin.close();
        let path = pin.finish().unwrap();
        let scale = self.s * if action == Hit::Top { 1.05 } else { 0.9 };
        let (sin, cos) = 0.62f32.sin_cos();
        let t = Transform::from_row(
            cos * scale,
            sin * scale,
            -sin * scale,
            cos * scale,
            x as f32 * self.s,
            y as f32 * self.s,
        );
        let stroke = tiny_skia::Stroke {
            width: 1.45,
            line_cap: tiny_skia::LineCap::Round,
            line_join: tiny_skia::LineJoin::Round,
            ..Default::default()
        };
        if on {
            self.p.fill_path(&path, &paint, FillRule::Winding, t, None);
        }
        self.p.stroke_path(&path, &paint, &stroke, t, None);
        let mut stem = PathBuilder::new();
        stem.move_to(0., 2.);
        stem.line_to(0., 8.);
        self.p
            .stroke_path(&stem.finish().unwrap(), &paint, &stroke, t, None);
    }
    fn memo_action(&mut self, zones: &mut Vec<Zone>, view: &View, id: Hit, x: i32, y: i32) {
        zones.push((x - 15, y - 15, 30, 30, id));
        let hot = view.hot == Some(id);
        let selected = matches!(id,Hit::Grid(g) if g==view.book.grid);
        if hot || selected {
            self.raw_rect(
                x - 14,
                y - 13,
                28,
                26,
                8,
                [136, 136, 148, if selected { 46 } else { 33 }],
            );
        }
        let ink = self
            .style
            .theme
            .palette(if hot && matches!(id, Hit::Delete(_)) {
                [208, 51, 48, 255]
            } else if hot || selected {
                INK
            } else {
                SUB
            });
        match id {
            Hit::Grid(true) => {
                for dx in [-7, 1] {
                    for dy in [-7, 1] {
                        self.raw_rect(x + dx, y + dy, 6, 6, 2, ink);
                    }
                }
            }
            Hit::Grid(false) => {
                for dy in [-5, 0, 5] {
                    self.raw_rect(x - 7, y + dy - 1, 2, 2, 1, ink);
                    self.stroke(&[(x - 2, y + dy), (x + 7, y + dy)], 1.6, ink);
                }
            }
            Hit::Delete(_) => {
                self.stroke(&[(x - 6, y - 4), (x + 6, y - 4)], 1.5, ink);
                self.stroke(&[(x - 2, y - 6), (x + 2, y - 6)], 1.5, ink);
                self.stroke(
                    &[
                        (x - 5, y - 3),
                        (x - 4, y + 6),
                        (x + 4, y + 6),
                        (x + 5, y - 3),
                    ],
                    1.4,
                    ink,
                );
                for dx in [-1, 1] {
                    self.stroke(&[(x + dx, y - 1), (x + dx, y + 3)], 1.1, ink);
                }
            }
            Hit::Rename(_) => {
                self.stroke(
                    &[
                        (x - 6, y + 6),
                        (x - 5, y + 2),
                        (x + 4, y - 7),
                        (x + 7, y - 4),
                        (x - 2, y + 5),
                        (x - 6, y + 6),
                    ],
                    1.5,
                    ink,
                );
                self.stroke(&[(x + 2, y - 5), (x + 5, y - 2)], 1.4, ink);
            }
            _ => unreachable!(),
        }
    }
    fn user_text(&mut self, x: i32, y: i32, width: i32, text: &str, dim: bool) {
        // User content must not be run through the UI translation table.
        self.labels.push((
            x,
            y,
            width,
            if dim { 13 } else { 14 },
            self.style.theme.palette(if dim { SUB } else { INK }),
            false,
            text.chars().take(256).collect(),
            false,
        ));
    }
}
pub(super) unsafe fn render(style: Style, size: SIZE, s: f32, view: &View) -> (Bitmap, Vec<Zone>) {
    use Hit::*;
    let book = view.book;
    let (w, h) = (book.width, book.height);
    let note = &book.todo;
    let mut c = Canvas {
        style,
        hot: None,
        down: None,
        p: Pixmap::new(size.cx as _, size.cy as _).unwrap(),
        s,
        labels: vec![],
        zones: vec![],
    };
    let mut zones = Vec::new();
    memo_surface(&mut c);
    c.apply_glass();
    c.memo_tabs(view);
    zones.push((14, 9, 69, 33, Body));
    zones.push((83, 9, 69, 33, Tasks));
    if note.checklist {
        c.centered(w - 161, 25, 58, 12, SUB, false, &note.progress());
    } else {
        c.note_button(
            &mut zones,
            view,
            (w - 159, 25, 56),
            New,
            pick("新建", "New"),
            false,
        );
    }
    c.note_pin(&mut zones, view, Top, w - 84, 25, book.top);
    c.note_button(
        &mut zones,
        view,
        (w - 66, 25, 54),
        Close,
        pick("完成", "Done"),
        false,
    );
    if !view.list {
        c.raw_rect(16, 48, w - 32, 1, 0, [128, 128, 145, 45]);
    }
    let offset = view.offset.min(view.max_scroll());
    if let Some((i, tint)) = view.renaming {
        c.raw_rect(15, 55, w - 30, 32, 10, [128, 128, 145, 30]);
        c.text(25, 71, 55, 13, SUB, false, pick("标题", "Title"));
        zones.push((15, 55, w - 30, 32, Search));
        c.text(22, 110, 90, 13, SUB, false, pick("颜色", "Color"));
        for (k, value) in [
            None,
            Some(0xe68a73),
            Some(0xe7b74c),
            Some(0x62bf94),
            Some(0x65a6e6),
            Some(0xa38ae3),
            Some(0xe591b6),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 20 + k as i32 * 32;
            let action = Shade(value);
            if tint == value || view.hot == Some(action) {
                c.raw_rect(
                    x,
                    131,
                    26,
                    26,
                    13,
                    style.theme.palette(if tint == value { INK } else { SUB }),
                );
            }
            let [_, r, g, b] = value.unwrap_or(0x92929a_u32).to_be_bytes();
            c.raw_rect(x + 3, 134, 20, 20, 10, [r, g, b, 255]);
            if value.is_none() {
                c.stroke(&[(x + 7, 150), (x + 19, 138)], 1.8, [255, 255, 255, 255]);
            }
            zones.push((x - 2, 129, 30, 30, action));
        }
        c.note_button(
            &mut zones,
            view,
            (244, 144, 80),
            Custom,
            pick("自定义", "Custom"),
            false,
        );
        let [_, r, g, b] = tint.unwrap_or(0x868696).to_be_bytes();
        c.raw_rect(16, 171, w - 32, 44, 12, [r, g, b, 22]);
        c.raw_rect(24, 189, 8, 8, 4, [r, g, b, 255]);
        c.user_text(40, 193, w - 68, book.notes[i].title(), false);
        c.note_button(
            &mut zones,
            view,
            (w - 165, h - 27, 60),
            Cancel,
            pick("取消", "Cancel"),
            false,
        );
        c.note_button(
            &mut zones,
            view,
            (w - 100, h - 27, 60),
            Accept,
            pick("保存", "Save"),
            true,
        );
    } else if view.list {
        c.raw_rect(15, 55, w - 30, 32, 10, [128, 128, 145, 30]);
        let ink = style.theme.palette(SUB);
        let mut lens = Paint::default();
        lens.set_color(color(ink));
        c.p.stroke_path(
            &PathBuilder::from_circle(30., 69., 5.).unwrap(),
            &lens,
            &tiny_skia::Stroke {
                width: 1.6,
                ..Default::default()
            },
            Transform::from_scale(s, s),
            None,
        );
        c.stroke(&[(34, 73), (38, 77)], 1.7, ink);
        if view.results.is_none() {
            c.text(48, 71, w - 104, 13, SUB, false, pick("搜索", "Search"));
        }
        zones.push((15, 55, w - 30, 32, Search));
        if view.results.is_some() {
            c.note_button(&mut zones, view, (w - 49, 71, 30), Clear, "×", false);
        }
        let order;
        let ids = match view.results {
            Some(ids) => ids,
            None => {
                order = book.order();
                &order
            }
        };
        if ids.is_empty() {
            c.centered(
                16,
                130,
                w - 32,
                13,
                SUB,
                false,
                pick("未找到备忘", "No notes found"),
            );
        }
        let cols = view.columns();
        let grid = book.grid;
        for (slot, &i) in ids
            .iter()
            .skip(offset * cols)
            .take(view.rows() * cols)
            .enumerate()
        {
            let n = &book.notes[i];
            let row = slot / cols;
            let stride = (w - 20) / cols as i32;
            let width = if grid { stride - 10 } else { w - 28 };
            let x = if grid {
                15 + (slot % cols) as i32 * stride
            } else {
                14
            };
            let y = 100 + row as i32 * if grid { 100 } else { 62 };
            let height = if grid { 90 } else { 60 };
            let right = x + width;
            let hover = matches!(view.hot,Some(Open(j)|Pin(j)|Delete(j)|Rename(j)) if j==i);
            let dot = n.tint.map(|v| {
                let [_, r, g, b] = v.to_be_bytes();
                [r, g, b, 255]
            });
            if grid {
                let dark = style.theme == Theme::Black;
                let paper = if dark {
                    [255, 255, 255, if hover { 26 } else { 15 }]
                } else {
                    [255, 255, 255, if hover { 250 } else { 196 }]
                };
                c.raw_rect(x, y, width, height, 14, paper);
                if let Some([r, g, b, _]) = dot {
                    c.raw_rect(x, y, width, height, 14, [r, g, b, 19]);
                }
            } else if hover {
                c.raw_rect(x, y, width, height, 11, [128, 128, 145, 26]);
            } else if row + 1 < view.rows() && row + offset + 1 < ids.len() {
                c.raw_rect(x + 11, y + height, width - 22, 1, 0, [128, 128, 145, 36]);
            }
            zones.push((x, y, width, height, Open(i)));
            let inset = if grid { 14 } else { 11 };
            let preview = n.preview();
            let confirmed = view.confirming == Some(Delete(i));
            let reserve = if grid {
                14
            } else if hover {
                if confirmed {
                    110
                } else {
                    102
                }
            } else if n.pinned {
                42
            } else {
                14
            };
            let tw = width - inset - reserve;
            let ty = y + if grid {
                22
            } else if preview.is_empty() {
                30
            } else {
                19
            };
            let lead = if !grid && dot.is_some() { 14 } else { 0 };
            if let Some(rgb) = dot {
                let (cx, cy) = if grid {
                    (x + 18, y + 71)
                } else {
                    (x + inset + 4, ty)
                };
                c.raw_rect(cx - 4, cy - 4, 8, 8, 4, rgb);
            }
            c.labels.push((
                x + inset + lead,
                ty,
                tw - lead,
                15,
                style.theme.palette(INK),
                true,
                n.title().chars().take(256).collect(),
                false,
            ));
            if !preview.is_empty() {
                c.user_text(x + inset, y + if grid { 44 } else { 41 }, tw, preview, true);
            }
            let cy = y + if grid { 71 } else { 30 };
            if hover {
                if confirmed {
                    c.note_button(
                        &mut zones,
                        view,
                        (right - 96, cy, 60),
                        Delete(i),
                        pick("删除", "Delete"),
                        false,
                    );
                } else {
                    c.memo_action(&mut zones, view, Rename(i), right - 80, cy);
                    c.memo_action(&mut zones, view, Delete(i), right - 50, cy);
                }
            }
            if hover || n.pinned {
                c.note_pin(&mut zones, view, Pin(i), right - 18, cy, n.pinned);
            }
        }
        c.memo_action(&mut zones, view, Grid(false), w - 90, h - 23);
        c.memo_action(&mut zones, view, Grid(true), w - 55, h - 23);
        let hint = match view.hot {
            Some(Rename(_)) => pick("重命名", "Rename"),
            Some(Delete(_)) => pick("删除", "Delete"),
            Some(Pin(i)) if book.notes.get(i).is_some_and(|n| n.pinned) => {
                pick("取消置顶", "Unpin")
            }
            Some(Pin(_)) => pick("置顶", "Pin"),
            Some(Grid(true)) => pick("网格", "Grid"),
            Some(Grid(false)) => pick("列表", "List"),
            _ => "",
        };
        let count = format!(
            "{} {}",
            ids.len(),
            pick("篇笔记", if ids.len() == 1 { "note" } else { "notes" })
        );
        c.text(
            23,
            h - 23,
            w - 150,
            12,
            SUB,
            false,
            if hint.is_empty() { &count } else { hint },
        );
    } else {
        if note.checklist {
            if note.tasks.is_empty() {
                c.centered(
                    16,
                    79,
                    w - 32,
                    13,
                    SUB,
                    false,
                    pick(
                        "在下方输入待办，回车添加",
                        "Type a task below and press Enter",
                    ),
                );
            }
            for (row, item) in book.task_rows().skip(offset).take(view.rows()).enumerate() {
                let y = 70 + row as i32 * 36;
                let Some(i) = item else {
                    zones.push((12, y - 16, w - 24, 32, Fold));
                    if view.hot == Some(Fold) {
                        c.raw_rect(12, y - 16, w - 24, 32, 9, [128, 128, 145, 32]);
                    }
                    let tint = style.theme.palette(SUB);
                    let arrow = if book.collapsed {
                        [(27, y - 4), (31, y), (27, y + 4)]
                    } else {
                        [(25, y - 2), (29, y + 2), (33, y - 2)]
                    };
                    c.stroke(&arrow, 1.6, tint);
                    let count = note.tasks.iter().filter(|t| t.done).count();
                    c.text(
                        46,
                        y,
                        w - 68,
                        13,
                        SUB,
                        true,
                        &format!("{}  {}", pick("已完成", "Completed"), count),
                    );
                    continue;
                };
                let task = &note.tasks[i];
                let hover = matches!(view.hot,Some(Edit(j)|Check(j)|Remove(j)) if i==j);
                if view.editing == Some(i) || hover {
                    c.rect(12, y - 16, w - 24, 32, 9, [128, 128, 145, 46]);
                }
                zones.push((12, y - 16, 34, 32, Check(i)));
                zones.push((46, y - 16, w - 58, 32, Edit(i)));
                c.rect(
                    20,
                    y - 9,
                    18,
                    18,
                    9,
                    if task.done { [0, 122, 255, 255] } else { SUB },
                );
                if task.done {
                    c.stroke(
                        &[(25, y), (28, y + 3), (34, y - 4)],
                        1.7,
                        style.theme.selected_text(),
                    );
                } else {
                    c.rect(22, y - 7, 14, 14, 7, [246, 246, 248, 255]);
                }
                c.user_text(
                    49,
                    y,
                    w - if hover { 124 } else { 72 },
                    &task.text,
                    task.done,
                );
                if hover {
                    c.note_button(
                        &mut zones,
                        view,
                        (w - 66, y, 52),
                        Remove(i),
                        pick("删除", "Delete"),
                        false,
                    );
                }
            }
            c.raw_rect(18, h - 58, w - 36, 1, 0, [128, 128, 145, 56]);
            c.note_button(
                &mut zones,
                view,
                (w - 76, h - 31, 60),
                Submit,
                if view.editing.is_some() {
                    pick("完成", "Done")
                } else {
                    pick("添加", "Add")
                },
                false,
            );
        } else {
            c.raw_rect(16, h - 48, w - 32, 1, 0, [128, 128, 145, 55]);
            c.note_button(
                &mut zones,
                view,
                (12, h - 24, 64),
                List,
                pick("返回", "Back"),
                false,
            );
        }
    }
    let tint = style
        .theme
        .palette(if view.hot == Some(Resize) { INK } else { SUB });
    for d in [5, 10] {
        c.stroke(&[(w - 11 - d, h - 11), (w - 11, h - 11 - d)], 1.4, tint);
    }
    zones.push((w - 31, h - 31, 31, 31, Resize));
    (c.finish(), zones)
}

// The native editor and the rest of the memo remain untouched during a glide.
pub(crate) unsafe fn patch_tabs(style: Style, s: f32, view: &View, dst: &Bitmap, size: SIZE) {
    let px = |v: i32| (v as f32 * s).round() as usize;
    let stride = px(160);
    let mut c = Canvas {
        style,
        s,
        hot: None,
        down: None,
        p: Pixmap::new(stride as _, px(50) as _).unwrap(),
        labels: vec![],
        zones: vec![],
    };
    c.p.fill(color(style.theme.palette([246, 246, 248, 255])));
    c.apply_glass();
    c.memo_tabs(view);
    let b = c.finish();
    let (l, r) = (px(13), px(154));
    if size.cx < r as i32 || size.cy < px(44) as i32 {
        return;
    }
    for y in px(8)..px(44) {
        copy_nonoverlapping(
            b.data.add((y * stride + l) * 4),
            dst.data.add((y * size.cx as usize + l) * 4),
            (r - l) * 4,
        );
    }
}

// Use exact physical dimensions at fractional DPI. Only sample the four small
// corners, preserving the original solid border thickness and premultiplied alpha.
fn memo_surface(c: &mut Canvas) {
    let (w, h) = (c.p.width() as usize, c.p.height() as usize);
    let border = c.style.theme.palette([169, 169, 175, 255]);
    let fill = c.style.theme.palette([246, 246, 248, 255]);
    let radius = FRAME_RADIUS as f32 * c.s;
    let edge = c.s.round().max(1.) as usize;
    c.p.fill(color(border));
    let rect = tiny_skia::Rect::from_xywh(
        edge as _,
        edge as _,
        (w - 2 * edge) as _,
        (h - 2 * edge) as _,
    )
    .unwrap();
    let mut paint = Paint::default();
    paint.set_color(color(fill));
    c.p.fill_rect(rect, &paint, Transform::identity(), None);
    let pixels = c.p.data_mut();
    let n = (radius.ceil() as usize).min(w / 2).min(h / 2);
    for y in 0..n {
        for x in 0..n {
            let dx = radius - x as f32 - 0.5;
            let dy = radius - y as f32 - 0.5;
            let d = radius - (dx * dx + dy * dy).sqrt() + 0.5;
            let outer = d.clamp(0., 1.);
            let inner = (d - edge as f32).clamp(0., 1.);
            let rgba: [u8; 4] = std::array::from_fn(|i| {
                (border[i] as f32 * (outer - inner) + fill[i] as f32 * inner).round() as u8
            });
            for pos in [
                y * w + x,
                y * w + w - 1 - x,
                (h - 1 - y) * w + x,
                (h - y) * w - 1 - x,
            ] {
                pixels[4 * pos..4 * pos + 4].copy_from_slice(&rgba);
            }
        }
    }
}
#[test]
fn rounded_memo_has_symmetric_alpha_edges() {
    for s in [1., 1.25, 1.5, 2.] {
        let mut c = Canvas {
            style: Style::default(),
            hot: None,
            down: None,
            p: Pixmap::new(441, 341).unwrap(),
            s,
            labels: vec![],
            zones: vec![],
        };
        memo_surface(&mut c);
        let pixel = |x: usize, y: usize| c.p.data()[(y * 441 + x) * 4 + 3];
        assert_eq!(pixel(0, 0), 0);
        assert_eq!(pixel(50, 50), 255);
        assert!((0..32).any(|x| (1..255).contains(&pixel(x, 0))));
        for y in 0..32 {
            for x in 0..32 {
                assert_eq!(pixel(x, y), pixel(440 - x, 340 - y));
            }
        }
    }
}
