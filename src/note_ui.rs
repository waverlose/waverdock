use super::*;
use crate::{
    lang::pick,
    memo::{Hit, View, Zone},
};
impl Canvas {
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
            } else if delete || (!selected && !hover && matches!(action, Hit::Tasks | Hit::Body)) {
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
    fn user_text(&mut self, x: i32, y: i32, width: i32, text: &str, dim: bool) {
        // User content must not be run through the UI translation table.
        self.labels.push((
            x,
            y,
            width,
            14,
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
    let note = book.note();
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
    c.rect(0, 0, w, h, FRAME_RADIUS, [169, 169, 175, 255]);
    c.rect(1, 1, w - 2, h - 2, FRAME_RADIUS - 1, [246, 246, 248, 255]);
    c.apply_glass();
    c.note_button(
        &mut zones,
        view,
        (12, 25, 54),
        List,
        if view.list {
            pick("返回", "Back")
        } else {
            pick("列表", "Notes")
        },
        false,
    );
    c.note_button(
        &mut zones,
        view,
        (68, 25, 50),
        New,
        pick("新建", "New"),
        false,
    );
    c.note_pin(&mut zones, view, Top, w - 84, 25, book.top);
    c.note_button(
        &mut zones,
        view,
        (w - 66, 25, 54),
        Close,
        pick("完成", "Done"),
        false,
    );
    c.raw_rect(16, 48, w - 32, 1, 0, [128, 128, 145, 55]);
    let offset = view.offset.min(view.max_scroll());
    if view.list {
        for (row, &i) in book
            .order()
            .iter()
            .skip(offset)
            .take(view.rows())
            .enumerate()
        {
            let n = &book.notes[i];
            let y = 70 + row as i32 * 36;
            let hover = matches!(view.hot,Some(Open(j)|Pin(j)|Delete(j)) if j==i);
            if book.current == i || hover {
                c.raw_rect(
                    12,
                    y - 16,
                    w - 24,
                    32,
                    9,
                    [128, 128, 145, if hover { 42 } else { 24 }],
                );
            }
            zones.push((12, y - 16, w - 24, 32, Open(i)));
            let reserve = if hover {
                124
            } else {
                34 + if n.pinned { 34 } else { 0 } + if n.tasks.is_empty() { 0 } else { 52 }
            };
            c.user_text(22, y, w - reserve, n.title(), false);
            if hover {
                c.note_button(
                    &mut zones,
                    view,
                    (w - 104, y, 56),
                    Delete(i),
                    pick("删除", "Delete"),
                    false,
                );
            } else if !n.tasks.is_empty() {
                c.centered(
                    w - if n.pinned { 102 } else { 70 },
                    y,
                    52,
                    12,
                    SUB,
                    false,
                    &n.progress(),
                );
            }
            if hover || n.pinned {
                c.note_pin(&mut zones, view, Pin(i), w - 30, y, n.pinned);
            }
        }
        c.text(
            22,
            h - 21,
            w - 60,
            12,
            SUB,
            false,
            &format!(
                "{} {}",
                book.notes.len(),
                pick(
                    "篇笔记",
                    if book.notes.len() == 1 {
                        "note"
                    } else {
                        "notes"
                    }
                )
            ),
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
            for (row, (i, task)) in note
                .tasks
                .iter()
                .enumerate()
                .skip(offset)
                .take(view.rows())
                .enumerate()
            {
                let y = 70 + row as i32 * 36;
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
            c.raw_rect(18, h - 98, w - 36, 1, 0, [128, 128, 145, 56]);
            c.note_button(
                &mut zones,
                view,
                (w - 76, h - 73, 60),
                Submit,
                if view.editing.is_some() {
                    pick("完成", "Done")
                } else {
                    pick("添加", "Add")
                },
                false,
            );
        }
        c.raw_rect(16, h - 48, w - 32, 1, 0, [128, 128, 145, 55]);
        c.note_button(
            &mut zones,
            view,
            (16, h - 24, 64),
            Body,
            pick("正文", "Text"),
            !note.checklist,
        );
        let tasks = format!("{} {}", pick("清单", "Tasks"), note.progress());
        c.note_button(
            &mut zones,
            view,
            (84, h - 24, if note.tasks.is_empty() { 64 } else { 94 }),
            Tasks,
            tasks.trim(),
            note.checklist,
        );
        if book.notes.len() > 1 {
            c.centered(
                w - 108,
                h - 24,
                68,
                12,
                SUB,
                false,
                &format!("{} / {}", book.current + 1, book.notes.len()),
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
