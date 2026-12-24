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
        if selected || view.hot == Some(action) {
            self.rect(
                x,
                y - 13,
                width,
                26,
                9,
                if selected {
                    [0, 122, 255, 255]
                } else {
                    [130, 130, 145, 48]
                },
            );
        }
        self.centered(
            x,
            y,
            width,
            13,
            if selected {
                self.style.theme.selected_text()
            } else if matches!(action, Hit::Delete(_) | Hit::Remove(_)) {
                [208, 51, 48, 255]
            } else {
                INK
            },
            selected,
            label,
        );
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
        view.list,
    );
    c.note_button(
        &mut zones,
        view,
        (68, 25, 50),
        New,
        pick("新建", "New"),
        false,
    );
    c.note_button(
        &mut zones,
        view,
        (w - 152, 25, 82),
        Top,
        match book.top {
            true => pick("窗口置顶", "On top"),
            false => pick("窗口置顶", "On top"),
        },
        book.top,
    );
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
            if book.current == i || view.hot == Some(Open(i)) {
                c.rect(12, y - 16, w - 24, 32, 9, [128, 128, 145, 42]);
            }
            zones.push((16, y - 16, w - 152, 32, Open(i)));
            c.user_text(22, y, w - 192, n.title(), false);
            c.centered(w - 168, y, 42, 12, SUB, false, &n.progress());
            c.note_button(
                &mut zones,
                view,
                (w - 124, y, 57),
                Pin(i),
                if n.pinned {
                    pick("已置顶", "Unpin")
                } else {
                    pick("置顶", "Pin")
                },
                n.pinned,
            );
            c.note_button(
                &mut zones,
                view,
                (w - 66, y, 52),
                Delete(i),
                pick("删除", "Delete"),
                false,
            );
        }
        c.text(
            22,
            h - 21,
            w - 60,
            12,
            SUB,
            false,
            &format!(
                "{}  ·  {} / {}",
                pick("备忘录", "Notes"),
                (offset + view.rows()).min(book.notes.len()),
                book.notes.len()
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
                if view.editing == Some(i) || matches!(view.hot,Some(Edit(j)|Check(j)) if i==j) {
                    c.rect(12, y - 16, w - 24, 32, 9, [128, 128, 145, 46]);
                }
                zones.push((12, y - 16, 34, 32, Check(i)));
                zones.push((46, y - 16, w - 112, 32, Edit(i)));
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
                c.user_text(49, y, w - 120, &task.text, task.done);
                c.note_button(
                    &mut zones,
                    view,
                    (w - 66, y, 52),
                    Remove(i),
                    pick("删除", "Delete"),
                    false,
                );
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
                true,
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
            (84, h - 24, 120),
            Tasks,
            tasks.trim(),
            note.checklist,
        );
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
    let tint = style
        .theme
        .palette(if view.hot == Some(Resize) { INK } else { SUB });
    for d in [5, 10] {
        c.stroke(&[(w - 11 - d, h - 11), (w - 11, h - 11 - d)], 1.4, tint);
    }
    zones.push((w - 31, h - 31, 31, 31, Resize));
    (c.finish(), zones)
}
