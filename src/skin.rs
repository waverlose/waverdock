use super::*;
use tiny_skia::{
    Color, GradientStop, LineCap, LineJoin, LinearGradient, Point, SpreadMode, Stroke,
};
pub const TRACK: i32 = 390;
pub const SPAN: i32 = 253;
const BLUE: RGB = [0, 122, 255, 255];

pub(super) const EDGE: RGB = [222, 222, 226, 255];
const PAPER: RGB = [252, 252, 253, 255];
pub(super) fn color(c: RGB) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], c[3])
}
impl Canvas {
    pub(super) fn stroke(&mut self, pts: &[(i32, i32)], width: f32, col: RGB) {
        let mut q = PathBuilder::new();
        for (i, &(x, y)) in pts.iter().enumerate() {
            if i == 0 {
                q.move_to(x as _, y as _)
            } else {
                q.line_to(x as _, y as _)
            }
        }
        let mut paint = Paint::default();
        paint.set_color(color(col));
        let pen = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        self.p.stroke_path(
            &q.finish().unwrap(),
            &paint,
            &pen,
            Transform::from_scale(self.s, self.s),
            None,
        );
    }
    pub(super) fn group(&mut self, y: i32, h: i32) {
        self.rect(224, y, 508, h, 11, EDGE);
        self.rect(225, y + 1, 506, h - 2, 10, PAPER);
    }
    pub(super) fn rule(&mut self, y: i32) {
        self.rect(240, y, 476, 1, 0, [230, 230, 233, 255]);
    }
    pub(super) fn small(&mut self, x: i32, y: i32, t: &str, id: Action, primary: bool) {
        let a = t.chars().count() as i32 * 13 + 24;
        let primary_color = if self.hot == Some(id) {
            if self.down == Some(id) {
                [0, 80, 200, 255]
            } else {
                [0, 103, 232, 255]
            }
        } else {
            BLUE
        };
        self.rect(x, y - 11, a, 25, 7, [0, 0, 0, 20]);
        self.rect(
            x,
            y - 12,
            a,
            25,
            7,
            if primary { primary_color } else { EDGE },
        );
        self.rect(
            x + 1,
            y - 11,
            a - 2,
            23,
            6,
            if primary {
                primary_color
            } else {
                [252, 252, 253, 255]
            },
        );
        self.text(
            x + 12,
            y,
            a - 14,
            13,
            if primary {
                self.style.theme.selected_text()
            } else {
                INK
            },
            false,
            t,
        );
        self.zone(x, y - 14, a, 28, id);
    }
    pub(super) fn toggle(&mut self, y: i32, i: usize, t: &str, on: bool) {
        self.switch(241, 682, y, i, t, on);
    }
    pub(super) fn switch(&mut self, left: i32, right: i32, y: i32, i: usize, t: &str, on: bool) {
        self.text(left, y, right - left - 12, 14, INK, false, t);
        if self.hot == Some(Toggle(i)) {
            self.rect(
                right - 4,
                y - 14,
                42,
                28,
                14,
                if self.down.is_some() {
                    [0, 122, 255, 73]
                } else {
                    [0, 122, 255, 36]
                },
            );
        }
        self.rect(
            right,
            y - 10,
            34,
            20,
            10,
            if on { BLUE } else { [197, 197, 202, 255] },
        );
        let x = right + if on { 15 } else { 1 };
        self.rect(x, y - 8, 18, 18, 9, [0, 0, 0, 28]);
        self.rect(
            x,
            y - 9,
            18,
            18,
            9,
            if on {
                self.style.theme.selected_text()
            } else {
                WHITE
            },
        );
        self.zone(right - 11, y - 15, 53, 30, Toggle(i));
    }
    pub(super) fn slider(&mut self, y: i32, i: usize, opt: &Options, edit: Option<&NumberEdit>) {
        let v = opt.number(i);
        let k = (v - MIN[i]) * SPAN / (MAX[i] - MIN[i]);
        let txt = match (i, v) {
            (6 | 7, _) => format!("{v} px"),
            (1, 0) if opt.layout.edge.side() => "顶部".into(),
            (1, 100) if opt.layout.edge.side() => "底部".into(),
            (2, 100) if opt.layout.edge.side() => "贴边".into(),
            (2, 0) if opt.layout.edge.side() => "居中".into(),
            (2, _) if opt.layout.edge.side() => format!("{v}%"),
            (1, 50) => "居中".into(),
            (1, 0) => "最左".into(),
            (1, 100) => "最右".into(),
            (2, 100) => "底部".into(),
            (2, 0) => "顶部".into(),
            (2, 50) => "居中".into(),
            (3, 0) => "关闭".into(),
            _ => format!("{}%", v),
        };
        self.text(
            241,
            y,
            132,
            14,
            INK,
            false,
            [
                "图标大小",
                if opt.layout.edge.side() {
                    "垂直位置"
                } else {
                    "水平位置"
                },
                if opt.layout.edge.side() {
                    "靠边程度"
                } else {
                    "垂直位置"
                },
                "图标阴影",
                "透明度",
                "悬停倍率",
                "图标间距",
                "底座圆角",
            ][i],
        );
        self.zone(658, y - 14, 62, 28, Number(i));
        if let Some(e) = edit.filter(|e| e.id == i) {
            self.rect(658, y - 13, 62, 26, 7, BLUE);
            self.rect(659, y - 12, 60, 24, 6, PAPER);
            if e.selected {
                self.rect(665, y - 9, 32, 18, 4, [128, 128, 140, 72]);
            } else {
                self.rect(668 + e.text.len() as i32 * 8, y - 7, 1, 14, 0, INK);
            }
            self.text(668, y, 32, 13, INK, false, &e.text);
            self.text(699, y, 20, 12, SUB, false, if i >= 6 { "px" } else { "%" });
        } else {
            let hover = self.hot == Some(Number(i));
            self.rect(
                658,
                y - 12,
                62,
                24,
                7,
                [128, 128, 140, if hover { 55 } else { 19 }],
            );
            self.text(668, y, 51, 13, if hover { INK } else { SUB }, false, &txt);
        }
        self.rect(TRACK, y - 2, SPAN, 4, 2, [212, 212, 217, 255]);
        if k > 3 {
            self.rect(TRACK, y - 2, k, 4, 2, BLUE);
        }
        let x = TRACK + k;
        if self.hot == Some(Slide(i)) {
            self.rect(x - 15, y - 15, 30, 30, 15, [0, 122, 255, 40]);
        }
        for d in 1..4 {
            self.rect(
                x - 9 - d,
                y - 8 - d,
                18 + 2 * d,
                18 + 2 * d,
                9 + d,
                [0, 0, 0, 9],
            );
        }
        self.rect(
            x - 10,
            y - 10,
            20,
            20,
            10,
            if self.hot == Some(Slide(i)) {
                BLUE
            } else {
                [193, 193, 197, 255]
            },
        );
        self.rect(x - 9, y - 9, 18, 18, 9, WHITE);
        self.zone(TRACK - 13, y - 14, SPAN + 26, 28, Slide(i));
    }
    pub(super) fn sidebar(&mut self, tab: usize, mark: Indicator) {
        // Keep the shadow gutter completely empty when the compositor supplies blur.
        if !self.style.frost {
            for d in 1..10 {
                self.rect(
                    11 - d,
                    13 - d,
                    W - 22 + d * 2,
                    H - 22 + d * 2,
                    16 + d,
                    [0, 0, 0, 5],
                );
            }
        }
        self.rect(
            FRAME_INSET,
            FRAME_INSET,
            W - 2 * FRAME_INSET,
            H - 2 * FRAME_INSET,
            FRAME_RADIUS,
            [169, 169, 175, 255],
        );
        self.rect(11, 11, W - 22, H - 22, 14, [246, 246, 248, 255]);
        self.rect(11, 11, 190, H - 22, 14, [232, 234, 240, 255]);
        self.rect(170, 11, 30, H - 22, 0, [232, 234, 240, 255]);
        self.rect(199, 11, 1, H - 22, 0, [209, 210, 217, 255]);
        self.apply_glass();

        self.side_strip(mark);
        self.rect(
            29,
            H - 59,
            152,
            32,
            16,
            if self.style.theme == Theme::Black {
                [255, 255, 255, 20]
            } else {
                [64, 66, 90, 15]
            },
        );
        self.text(
            if lang::english() { 75 } else { 85 },
            H - 43,
            70,
            13,
            SUB,
            false,
            "最小化",
        );
        self.zone(29, H - 59, 152, 32, Minimize);
        if matches!(tab, 2 | 3 | 6 | 7) {
            self.text(
                225,
                42,
                243,
                19,
                INK,
                true,
                match tab {
                    2 => "设置",
                    6 => "关于",
                    7 => lang::pick("快速开始", "Quick start"),
                    _ => "截图",
                },
            );
        } else {
            self.top_strip(tab, mark);
        }
    }
    pub(super) fn side_strip(&mut self, mark: Indicator) {
        panel(
            &mut self.p,
            22. * self.s,
            mark.top * self.s,
            166. * self.s,
            mark.height * self.s,
            9. * self.s,
            self.style.theme.palette(BLUE),
        );
        for (i, t) in ["外观", "截图", "设置", "关于"].iter().enumerate() {
            let y = 101 + i as i32 * 43;
            let page = [0, 3, 2, 6][i];
            let active = (mark.top..mark.top + mark.height).contains(&(y as f32));
            self.zone(22, y - 18, 166, 36, Tab(page));
            self.text(
                38,
                y,
                140,
                15,
                if active {
                    self.style.theme.selected_text()
                } else {
                    INK
                },
                active,
                t,
            );
        }
    }
    pub(super) fn top_strip(&mut self, tab: usize, mark: Indicator) {
        self.rect(224, 26, 352, 33, 11, [135, 135, 147, 38]);
        panel(
            &mut self.p,
            mark.left * self.s,
            29. * self.s,
            mark.width * self.s,
            27. * self.s,
            8. * self.s,
            self.style.theme.palette(PAPER),
        );
        for (id, title, x, width) in TABS {
            let active = tab == id;
            self.zone(x, 29, width, 27, Tab(id));
            let inset = (width
                - if lang::english() {
                    lang::tr(title).len() as i32 * 7
                } else {
                    title.chars().count() as i32 * 13
                })
                / 2;
            self.text(
                x + inset,
                42,
                width - inset,
                13,
                if active { INK } else { SUB },
                active,
                title,
            );
        }
    }
    pub(super) fn wallpaper(&mut self, opt: &Options, icons: &[AppIcon], only_bg: bool) {
        let mut bg = Pixmap::new(508, 146).unwrap();
        let mut path = PathBuilder::new();
        path.push_rect(tiny_skia::Rect::from_xywh(0., 0., 508., 146.).unwrap());
        let mut fill = |q: PathBuilder, start: (f32, f32), end: (f32, f32), colors: [RGB; 3]| {
            let mut ink = Paint::default();
            ink.shader = LinearGradient::new(
                Point::from_xy(start.0, start.1),
                Point::from_xy(end.0, end.1),
                colors
                    .into_iter()
                    .enumerate()
                    .map(|(i, c)| GradientStop::new(i as f32 / 2., color(c)))
                    .collect(),
                SpreadMode::Pad,
                Transform::identity(),
            )
            .unwrap();
            bg.fill_path(
                &q.finish().unwrap(),
                &ink,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        };
        fill(
            path,
            (0., 0.),
            (460., 140.),
            [
                [46, 84, 204, 255],
                [154, 183, 255, 255],
                [251, 222, 195, 255],
            ],
        );
        let mut wave = |y: f32, curve: [f32; 6], l: [RGB; 3], end: (f32, f32)| {
            let mut p = PathBuilder::new();
            p.move_to(0., y);
            p.cubic_to(curve[0], curve[1], curve[2], curve[3], curve[4], curve[5]);
            p.line_to(508., 160.);
            p.line_to(0., 160.);
            p.close();
            fill(p, (75., 152.), end, l);
        };
        wave(
            57.,
            [160., -81., 304., 188., 508., -12.],
            [
                [124, 141, 254, 255],
                [220, 182, 254, 255],
                [255, 175, 128, 255],
            ],
            (347., 10.),
        );
        wave(
            138.,
            [245., -39., 310., 173., 508., 13.],
            [
                [21, 73, 194, 255],
                [116, 86, 220, 255],
                [255, 128, 155, 255],
            ],
            (419., 45.),
        );
        wave(
            25.,
            [145., 217., 368., -7., 508., 64.],
            [[9, 34, 133, 255], [70, 53, 190, 255], [178, 113, 240, 255]],
            (388., 22.),
        );
        wave(
            80.,
            [139., 270., 396., -56., 508., 98.],
            [[25, 62, 190, 255], [37, 92, 227, 255], [90, 183, 255, 255]],
            (474., 79.),
        );
        let s = self.s;
        let mut mask = tiny_skia::Mask::new(self.p.width(), self.p.height()).unwrap();
        let mut p = PathBuilder::new();
        p.move_to(236., 73.);
        p.line_to(720., 73.);
        p.quad_to(732., 73., 732., 85.);
        p.line_to(732., 159.);
        p.quad_to(732., 171., 720., 171.);
        p.line_to(236., 171.);
        p.quad_to(224., 171., 224., 159.);
        p.line_to(224., 85.);
        p.quad_to(224., 73., 236., 73.);
        p.close();
        mask.fill_path(
            &p.finish().unwrap(),
            FillRule::Winding,
            true,
            Transform::from_scale(s, s),
        );
        self.p.draw_pixmap(
            0,
            0,
            bg.as_ref(),
            &PixmapPaint {
                quality: FilterQuality::Bilinear,
                ..Default::default()
            },
            Transform::from_row(s, 0., 0., s * 98. / 146., 224. * s, 73. * s),
            Some(&mask),
        );
        if only_bg {
            return;
        }
        let n = icons.len().min(8) as i32;
        if n == 0 {
            self.text(362, 122, 270, 14, WHITE, true, "在「固定应用」中添加项目");
            return;
        }
        let ratio = opt.pitch() / 37.;
        if opt.layout.edge.side() {
            let n = n.min(4);
            let a = (opt.layout.scale * 15 / 100)
                .clamp(9, 24)
                .min((74. / (n as f32 * ratio)) as i32);
            let pitch = (ratio * a as f32).round() as i32;
            let len = n * pitch + 8;
            let w = a + 12;
            let sign = if opt.layout.edge == dock::Edge::Left {
                -1
            } else {
                1
            };
            let x = 478 - w / 2 + sign * (242 - w / 2) * opt.layout.y / 100;
            let y = 79 + (86 - len) * opt.layout.x / 100;
            if opt.backdrop {
                let (r, col) = opt.base(w as f32);
                self.raw_rect(x, y, w, len, (r as i32).min(w / 2), col);
            }
            for (i, ic) in icons.iter().take(n as usize).enumerate() {
                ic.paint(
                    &mut self.p,
                    (x + 6) as f32 * s,
                    (y + 4 + (pitch - a) / 2 + pitch * i as i32) as f32 * s,
                    a as f32 * s,
                    opt.layout.shadow,
                );
            }
            return;
        }
        let a = (opt.layout.scale * 32 / 100).min((450. / (n as f32 * ratio)) as i32);
        let pitch = (a as f32 * ratio).round() as i32;
        let len = n * pitch + 12;
        let (x, y) = (
            236 + (484 - len) * opt.layout.x / 100,
            80 + (84 - a - 20) * opt.layout.y / 100,
        );
        if opt.backdrop {
            let bh = a + 20 + if opt.look.reflection { 5 } else { 0 };
            let (r, color) = opt.base(bh as f32);
            self.raw_rect(x, y, len, bh, r as i32, [255, 255, 255, 95]);
            self.raw_rect(x + 1, y + 1, len - 2, bh - 2, (r as i32 - 1).max(0), color);
        }
        for (i, ic) in icons.iter().take(n as usize).enumerate() {
            let left = (x + 6 + (pitch - a) / 2 + pitch * i as i32) as f32 * s;
            let extra = if self.down == Some(Slide(5))
                && i == n as usize / 2
                && opt.style.effects
                && !opt.still
            {
                (opt.peak() - 1.) * a as f32
            } else {
                0.
            };
            if opt.look.reflection {
                dock::reflect(
                    ic,
                    &mut self.p,
                    left,
                    (y + 11 + a) as f32 * s,
                    a as f32 * s,
                    13. * s,
                );
            }
            ic.paint(
                &mut self.p,
                left - extra * s / 2.,
                ((y + 10) as f32 - extra).max(74.) * s,
                (a as f32 + extra).min(94.) * s,
                opt.layout.shadow,
            );
        }
    }
}
