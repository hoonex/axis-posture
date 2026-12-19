use crate::{
    calibration::Stage,
    graphics::Camera,
    pose::{direction, lever_gain, Number, Pose, PARTS},
    App,
};
use eframe::egui::{self, *};
const L: Align2 = Align2::LEFT_CENTER;
const R: Align2 = Align2::RIGHT_CENTER;
const C: Align2 = Align2::CENTER_CENTER;
use glam::Vec3 as V;
use serde_json::json;
use std::{env, fs};
#[path = "panel.rs"]
mod panel;
#[path = "review.rs"]
mod review;
#[path = "stage.rs"]
mod stage;
const INK: Color32 = Color32::from_rgb(26, 52, 55);
const DIM: Color32 = Color32::from_rgb(82, 106, 108);
const TEAL: Color32 = Color32::from_rgb(0, 119, 105);
const CLOUD: Color32 = Color32::from_rgb(230, 237, 234);
const BG: Color32 = Color32::from_rgb(249, 250, 247);
const WHITE: Color32 = Color32::WHITE;
const WARM: Color32 = Color32::from_rgb(170, 78, 51);
const LABELS: [&str; 9] = [
    "수직 기준",
    "머리만 앞쪽",
    "몸통과 함께",
    "오른쪽 앞",
    "왼쪽 뒤",
    "골반 가림",
    "귀 가림",
    "인식 중단",
    "복귀",
];
fn rgb(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
fn area(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn box_at(center: Pos2, w: f32, h: f32) -> Rect {
    Rect::from_center_size(center, vec2(w, h))
}
fn fill(p: &Painter, r: Rect, radius: f32, c: Color32) {
    p.rect_filled(r, radius, c);
}
fn line(p: &Painter, a: Pos2, b: Pos2, width: f32, c: Color32) {
    p.line_segment([a, b], Stroke::new(width, c));
}
fn dot(p: &Painter, a: Pos2, r: f32, c: Color32) {
    p.circle_filled(a, r, c);
}
fn text(p: &Painter, at: Pos2, align: Align2, s: impl ToString, size: f32, c: Color32, bold: bool) {
    let family = if bold {
        FontFamily::Name("Bold".into())
    } else {
        FontFamily::Proportional
    };
    p.text(at, align, s.to_string(), FontId::new(size, family), c);
}
fn stroke(p: &Painter, path: Vec<Pos2>, width: f32, c: Color32) {
    p.add(Shape::line(path, Stroke::new(width, c)));
}
fn label(p: &Painter, x: f32, y: f32, s: impl ToString, size: f32, c: Color32) {
    text(p, pos2(x, y), L, s, size, c, true)
}
fn btn(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    b: Rect,
    s: &str,
    selected: bool,
    enabled: bool,
    size: f32,
) -> bool {
    let key = ui.make_persistent_id(id);
    let r = ui.interact(
        b,
        key,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let amount = ui
        .ctx()
        .animate_bool_with_time(key.with("hover"), r.hovered() && enabled, 0.14);
    let press =
        ui.ctx()
            .animate_bool_with_time(key.with("down"), r.is_pointer_button_down_on(), 0.11);
    let rect = b
        .shrink(press * 2.5)
        .translate(vec2(0., -amount * 2. + press * 3.));
    let color = if selected {
        if !enabled {
            rgb(0x9ab9b4)
        } else if r.hovered() {
            rgb(0x006358)
        } else {
            TEAL
        }
    } else if enabled && r.hovered() {
        rgb(0xd7e7e1)
    } else {
        CLOUD
    };
    fill(ui.painter(), rect, 10., color);
    text(
        ui.painter(),
        rect.center(),
        C,
        s,
        size,
        if selected {
            WHITE
        } else if !enabled {
            rgb(0x98a9a7)
        } else {
            INK
        },
        true,
    );
    if enabled {
        r.on_hover_cursor(CursorIcon::PointingHand).clicked()
    } else {
        false
    }
}
fn segment(
    ui: &mut Ui,
    b: Rect,
    id: &str,
    items: &[&str],
    selected: usize,
    on: bool,
) -> Option<usize> {
    fill(ui.painter(), b, 12., rgb(0xe3ece9));
    let width = (b.width() - 6.) / items.len() as f32;
    if selected < items.len() {
        let location =
            ui.ctx()
                .animate_value_with_time(Id::new((id, "pill")), selected as f32, 0.24);
        let stretch = (location - selected as f32).abs().min(1.) * 5.;
        let pill = area(
            b.left() + 3. + location * width,
            b.top() + 3.,
            width,
            b.height() - 6.,
        )
        .expand2(vec2(stretch, 0.))
        .intersect(b);
        fill(ui.painter(), pill, 9., WHITE);
    }
    let mut result = None;
    for (i, &s) in items.iter().enumerate() {
        let r = area(
            b.left() + 3. + i as f32 * width,
            b.top() + 3.,
            width,
            b.height() - 6.,
        );
        let hit = ui.interact(
            r,
            ui.id().with((id, i)),
            if on { Sense::click() } else { Sense::hover() },
        );
        if i != selected && on && hit.hovered() {
            fill(ui.painter(), r, 9., Color32::from_white_alpha(95))
        }
        text(
            ui.painter(),
            r.center(),
            C,
            s,
            12.5,
            if i == selected { TEAL } else { DIM },
            i == selected,
        );
        if on && hit.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            result = Some(i)
        }
    }
    result
}
fn angle(v: Number, live: bool) -> String {
    v.map_or("—".to_string(), |v| {
        if live {
            format!("{v:.1}°")
        } else {
            format!("{v:.2}°")
        }
    })
}
pub fn fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let win = env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into());
    let mut bold = fonts.families[&FontFamily::Proportional].clone();
    for (key, file) in [("body", "malgun.ttf"), ("bold", "malgunbd.ttf")] {
        if let Ok(b) = fs::read(std::path::Path::new(&win).join("Fonts").join(file)) {
            fonts
                .font_data
                .insert(key.into(), FontData::from_owned(b).into());
            if key == "body" {
                fonts
                    .families
                    .get_mut(&FontFamily::Proportional)
                    .unwrap()
                    .insert(0, key.into());
            } else {
                bold.insert(0, key.into());
            }
        }
    }
    fonts.families.insert(FontFamily::Name("Bold".into()), bold);
    ctx.set_fonts(fonts);
    ctx.set_visuals(Visuals::light());
    ctx.style_mut(|s| {
        s.visuals.selection.bg_fill = TEAL;
        s.visuals.panel_fill = BG;
        s.visuals.window_fill = BG;
        s.visuals.override_text_color = Some(INK);
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
    });
}
impl App {
    pub fn draw(&mut self, ctx: &Context) {
        if !self.help {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                if self.feed.running {
                    self.stop()
                } else {
                    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false))
                }
            }
            if ctx.input(|i| i.key_pressed(Key::F11)) {
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(
                    !ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)),
                ))
            }
            if !self.live {
                for (key, d) in [(Key::ArrowLeft, 8), (Key::ArrowRight, 1)] {
                    if ctx.input(|i| i.key_pressed(key)) {
                        self.choose((self.index + d) % 9)
                    }
                }
            }
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG))
            .show(ctx, |ui| {
                let screen = ui.max_rect();
                let w = screen.width();
                let h = screen.height();
                let pad = (w * 0.032).clamp(20., 68.);
                let compact = h < 790.;
                self.header(ui, w, pad);
                let title_y = if compact { 78. } else { 100. };
                let top = title_y + if compact { 33. } else { 46. };
                if self.live {
                    if self.feed.running
                        && btn(
                            ui,
                            "start",
                            area(w - pad - 125., title_y - 19., 125., 38.),
                            "측정 중지",
                            false,
                            true,
                            14.,
                        )
                    {
                        self.stop()
                    }
                    if self.feed.cal.ready().is_some()
                        && btn(
                            ui,
                            "review",
                            area(w - pad - 257., title_y - 19., 122., 38.),
                            if self.feed.history.open {
                                "각도 분석"
                            } else {
                                "변화 기록"
                            },
                            self.feed.history.open,
                            true,
                            14.,
                        )
                    {
                        self.feed.history.toggle();
                    }
                } else {
                    let pair = self.comparison.is_some();
                    if btn(
                        ui,
                        "compare",
                        area(w - pad - 128., title_y - 19., 128., 38.),
                        if pair {
                            "비교 닫기"
                        } else {
                            "나란히 비교"
                        },
                        pair,
                        true,
                        14.,
                    ) {
                        self.compare();
                    }
                    if self.comparison.is_some()
                        && btn(
                            ui,
                            "pin_demo",
                            area(w - pad - 295., title_y - 19., 157., 38.),
                            "왼쪽에 고정",
                            false,
                            true,
                            13.,
                        )
                    {
                        self.comparison = Some((self.index, self.current()));
                    }
                }
                let title = if !self.live {
                    self.examples[self.index].0.as_str()
                } else if !self.feed.running {
                    "카메라 준비"
                } else {
                    match self.feed.cal.stage {
                        Stage::Frame => "구도 확인",
                        Stage::Still => "기준 자세",
                        Stage::Nod(_) => "고개 보정",
                        Stage::Ready => {
                            if self.feed.history.chosen().is_some() {
                                "기록 다시 보기"
                            } else if self.feed.cal.only {
                                "목 측정"
                            } else if self.feed.side {
                                "측면 자세"
                            } else {
                                "실시간 자세"
                            }
                        }
                    }
                };
                let p = ui.painter().clone();
                let title_size = if compact { 23. } else { 28. };
                label(&p, pad, title_y, title, title_size, INK);
                let meta = if !self.live {
                    format!("합성 예시    {:02}  /  09", self.index + 1)
                } else if self.feed.side {
                    "측면 2D".into()
                } else {
                    "정면 · 사선 3D".into()
                };
                text(
                    &p,
                    pos2(
                        pad + title
                            .chars()
                            .map(|c| if c == ' ' { 0.35 } else { 1. })
                            .sum::<f32>()
                            * title_size
                            + 18.,
                        title_y + 3.,
                    ),
                    L,
                    meta,
                    13.,
                    DIM,
                    false,
                );
                let content = w - 2. * pad;
                let gap = (w * 0.020).clamp(15., 40.);
                let right = (content * if self.live { 0.24 } else { 0.25 }).clamp(248., 365.);
                let glide = ctx.animate_bool_with_time(Id::new("layout"), self.live, 0.32);
                let rail = (content * 0.215).clamp(210., 350.);
                let left = (rail + gap) * glide;
                let bottom = if compact { 113. } else { 149. };
                let height = h - top - bottom + (bottom - 24.) * glide;
                let stage = area(pad + left, top, content - left - right - gap, height);
                if self.live {
                    let clip = ui.clip_rect();
                    ui.set_clip_rect(clip.intersect(area(0., top, pad + left, h - top)));
                    self.sidebar(ui, area(pad + left - rail - gap, top, rail, height));
                    ui.set_clip_rect(clip);
                }
                if let Some((start, _)) = &self.blend {
                    if start.elapsed().as_secs_f32() < 0.38 {
                        ctx.request_repaint()
                    } else {
                        self.blend = None
                    }
                }
                let panel = area(w - pad - right, top, right, height);
                if let Some((_, ref reference)) = self.comparison {
                    panel::compare_metrics(ui, panel, reference, &self.displayed());
                } else if self.live && self.feed.cal.stage != Stage::Ready {
                    self.guide(ui, panel);
                } else if self.feed.history.open {
                    self.review(ui, panel);
                } else {
                    self.metrics(ui, panel, &self.displayed());
                }
                let pose = self.displayed();
                self.stage(ui, stage, &pose);
                if !self.live {
                    self.picker(
                        ui,
                        area(
                            pad,
                            stage.bottom() + if compact { 14. } else { 20. },
                            content,
                            if compact { 80. } else { 100. },
                        ),
                    )
                }
                if !ctx.input(|i| {
                    i.viewport().maximized.unwrap_or(false)
                        || i.viewport().fullscreen.unwrap_or(false)
                }) {
                    resize(ui, screen);
                }
            });
        if self.help {
            self.help_window(ctx)
        }
    }
    fn header(&mut self, ui: &mut Ui, w: f32, pad: f32) {
        let p = ui.painter().clone();
        let ctx = ui.ctx().clone();
        p.image(
            self.logo.id(),
            area(pad - 2., 9., 36., 36.),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            WHITE,
        );
        label(&p, pad + 41., 26., "엑시스", 20., INK);
        let shift = ctx.animate_bool_with_time(Id::new("nav-glide"), self.live, 0.28);
        let stretch = shift * (1. - shift) * 56.;
        fill(
            &p,
            area(
                pad + 158. + shift * 101. - stretch,
                46.,
                65. + stretch * 2.,
                2.8,
            ),
            2.,
            TEAL,
        );
        for (i, title) in ["자세 예시", "카메라"].iter().enumerate() {
            let r = area(pad + 145. + i as f32 * 101., 6., 91., 42.);
            let hit = ui
                .interact(r, Id::new(("nav", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let active = self.live == (i == 1);
            if hit.hovered() {
                fill(&p, r.shrink(2.), 14., CLOUD)
            }
            text(
                &p,
                r.center(),
                C,
                title,
                15.,
                if active { TEAL } else { DIM },
                true,
            );
            if hit.clicked() {
                self.mode(&ctx, i == 1)
            }
        }
        let drag = ui.interact(
            area(pad + 350., 0., w - pad - 590., 52.),
            Id::new("drag"),
            Sense::click_and_drag(),
        );
        let maximize = || {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(
                !ctx.input(|i| i.viewport().maximized.unwrap_or(false)),
            ))
        };
        if drag.double_clicked() {
            maximize()
        } else if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag)
        }
        for i in 0..5 {
            let r = area(w - 43. * (5 - i) as f32 - 7., 5., 42., 39.);
            let hit = ui
                .interact(r, Id::new(("window", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let c = r.center();
            let col = if i == 4 && hit.hovered() { WHITE } else { INK };
            if hit.hovered() {
                fill(&p, r, 9., if i == 4 { rgb(0xc3493f) } else { CLOUD })
            }
            let st = Stroke::new(1.45_f32, col);
            match i {
                0 => {
                    p.circle_stroke(c, 8., st);
                    text(&p, c, C, "?", 12.5, col, true);
                }
                1 => {
                    for x in [-1., 1.] {
                        for y in [-1., 1.] {
                            stroke(
                                &p,
                                vec![
                                    c + vec2(x * 2., y * 7.),
                                    c + vec2(x * 7., y * 7.),
                                    c + vec2(x * 7., y * 2.),
                                ],
                                1.5,
                                col,
                            )
                        }
                    }
                }
                2 => line(&p, c - vec2(6., 0.), c + vec2(6., 0.), 1.3, col),
                3 => {
                    p.rect_stroke(box_at(c, 11., 11.), 1., st, StrokeKind::Inside);
                }
                _ => {
                    for d in [1., -1.] {
                        line(&p, c - vec2(5.5, d * 5.5), c + vec2(5.5, d * 5.5), 1.4, col)
                    }
                }
            }
            if hit
                .on_hover_text(["사용 안내", "전체 화면", "최소화", "창 크기 전환", "닫기"][i])
                .clicked()
            {
                match i {
                    0 => self.help = true,
                    1 => ctx.send_viewport_cmd(ViewportCommand::Fullscreen(
                        !ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)),
                    )),
                    2 => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                    3 => maximize(),
                    _ => ctx.send_viewport_cmd(ViewportCommand::Close),
                }
            }
        }
    }
    fn picker(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let gap = (r.width() * 0.007).min(14.);
        let w = (r.width() - 8. * gap) / 9.;
        for (i, title) in LABELS.iter().enumerate() {
            let rect = area(r.left() + i as f32 * (w + gap), r.top(), w, r.height());
            let id = Id::new(("picker", i));
            let response = ui
                .interact(rect, id, Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let selected = self.index == i;
            let hover = ui
                .ctx()
                .animate_bool_with_time(id.with("hover"), response.hovered(), 0.17);
            let active = ui
                .ctx()
                .animate_bool_with_time(id.with("select"), selected, 0.23);
            let press = ui.ctx().animate_bool_with_time(
                id.with("press"),
                response.is_pointer_button_down_on(),
                0.1,
            );
            let b = rect
                .translate(vec2(0., -hover * 4. - active * 2. + press * 4.))
                .shrink(press * 3.);
            let bg = rgb(0xe6ede9)
                .lerp_to_gamma(rgb(0xd7e8e2), hover)
                .lerp_to_gamma(TEAL, active);
            fill(&p, b, 15., bg);
            let color = rgb(0x597b77).lerp_to_gamma(WHITE, active);
            let u = b.height() / 94. * (1. + hover * 0.08);
            let c = pos2(b.center().x, b.center().y - 10.);
            let a = c + vec2(0., -3.) * u;
            let hip = c + vec2(if i == 2 { -12. } else { 0. }, 16.) * u;
            let e = c + vec2([0., 9., 9., 8., -8., 9., 9., 0., 0.][i], -17.) * u;
            let faded = color.gamma_multiply(0.2);
            let chest = if i == 5 || i == 7 { faded } else { color };
            let head = if i == 6 || i == 7 { faded } else { color };
            line(&p, a, hip, 16. * u, chest);
            dot(&p, a, 8. * u, chest);
            dot(&p, hip, 8. * u, chest);
            line(&p, a, e, 6.5 * u, head);
            dot(&p, e, 8. * u, head);
            dot(&p, e + vec2(7., 2.) * u, 2. * u, head);
            line(
                &p,
                a - vec2(2., 0.),
                hip - vec2(2., 1.),
                1.8,
                bg.gamma_multiply(0.65),
            );
            if i == 3 || i == 4 {
                let d = if i == 3 { 1. } else { -1. };
                p.arrow(
                    c + vec2(d * 13., 0.),
                    vec2(9. * d, -10.),
                    Stroke::new(1.8_f32, color),
                )
            }
            if i == 8 {
                stroke(
                    &p,
                    vec![c + vec2(10., -12.), c + vec2(14., -8.), c + vec2(22., -17.)],
                    2.,
                    color,
                )
            }
            if i == 7 {
                line(&p, c + vec2(-16., 16.), c + vec2(16., -22.), 2., color)
            }
            text(
                &p,
                pos2(c.x, b.bottom() - b.height() * 0.205),
                C,
                title,
                if w < 104. { 12. } else { 14. },
                INK.lerp_to_gamma(WHITE, active),
                true,
            );
            if response.clicked() {
                self.choose(i)
            }
        }
    }
}
fn resize(ui: &mut Ui, r: Rect) {
    use egui::ResizeDirection::*;
    let Some(p) = ui.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let dir = match (
        p.x < 6.,
        p.x > r.right() - 6.,
        p.y < 6.,
        p.y > r.bottom() - 6.,
    ) {
        (true, _, true, _) => NorthWest,
        (true, _, _, true) => SouthWest,
        (_, true, true, _) => NorthEast,
        (_, true, _, true) => SouthEast,
        (true, ..) => West,
        (_, true, ..) => East,
        (_, _, true, _) => North,
        (_, _, _, true) => South,
        _ => return,
    };
    ui.ctx().set_cursor_icon(match dir {
        NorthWest | SouthEast => CursorIcon::ResizeNwSe,
        NorthEast | SouthWest => CursorIcon::ResizeNeSw,
        North | South => CursorIcon::ResizeVertical,
        _ => CursorIcon::ResizeHorizontal,
    });
    if ui.input(|i| i.pointer.primary_pressed()) {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::BeginResize(dir))
    }
}
