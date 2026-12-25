use crate::{
    brand,
    calibration::Stage,
    glass::GlassStyle,
    graphics::Camera,
    pose::{direction, lever_gain, lever_ratio, Number, Pose, PARTS},
    verdict::{self, Level},
    App, Tab,
};
use eframe::egui::{self, *};
const L: Align2 = Align2::LEFT_CENTER;
const R: Align2 = Align2::RIGHT_CENTER;
const C: Align2 = Align2::CENTER_CENTER;
use glam::Vec3 as V;
use serde_json::json;
use std::{env, fs};
#[path = "onboarding.rs"]
mod onboarding;
pub(crate) use onboarding::TourRects;
#[path = "panel.rs"]
mod panel;
#[path = "report_ui.rs"]
mod report_ui;
#[path = "review.rs"]
mod review;
#[path = "stage.rs"]
mod stage;

// Reactive Apple macOS Tahoe Light & Dark palette (zero hardcoded stale light boxes!).
#[derive(Clone, Copy)]
pub(super) struct Theme {
    pub dark: bool,
    pub ink: Color32,
    pub dim: Color32,
    pub mute: Color32,
    pub teal: Color32,
    pub teal_hover: Color32,
    pub teal_soft: Color32,
    pub blue: Color32,
    pub blue_soft: Color32,
    pub indigo: Color32,
    pub indigo_soft: Color32,
    pub amber: Color32,
    pub amber_soft: Color32,
    pub warm: Color32,
    pub warm_soft: Color32,
    pub cloud: Color32,
    pub surface: Color32,
    pub bg: Color32,
    pub card: Color32,
    pub btn_idle: Color32,
    pub btn_hover: Color32,
    pub btn_disabled: Color32,
    pub seg_track: Color32,
    pub seg_pill: Color32,
    pub divider: Color32,
}

impl Theme {
    const LIGHT: Self = Self {
        dark: false,
        ink: Color32::from_rgb(15, 23, 42),
        dim: Color32::from_rgb(91, 107, 130),
        mute: Color32::from_rgb(148, 163, 184),
        teal: Color32::from_rgb(13, 148, 136),
        teal_hover: Color32::from_rgb(10, 124, 114),
        teal_soft: Color32::from_rgb(230, 250, 247),
        blue: Color32::from_rgb(37, 99, 235),
        blue_soft: Color32::from_rgb(235, 243, 255),
        indigo: Color32::from_rgb(99, 102, 241),
        indigo_soft: Color32::from_rgb(238, 242, 255),
        amber: Color32::from_rgb(245, 158, 11),
        amber_soft: Color32::from_rgb(254, 247, 230),
        warm: Color32::from_rgb(240, 82, 82),
        warm_soft: Color32::from_rgb(255, 240, 238),
        cloud: Color32::from_rgb(237, 242, 248),
        surface: Color32::from_rgb(244, 247, 252),
        bg: Color32::from_rgb(244, 247, 252),
        card: Color32::WHITE,
        btn_idle: Color32::from_rgb(238, 243, 248),
        btn_hover: Color32::from_rgb(225, 234, 244),
        btn_disabled: Color32::from_rgb(241, 245, 249),
        seg_track: Color32::from_rgb(227, 235, 244),
        seg_pill: Color32::WHITE,
        divider: Color32::from_rgb(231, 239, 236),
    };

    const DARK: Self = Self {
        dark: true,
        ink: Color32::from_rgb(241, 245, 249),
        dim: Color32::from_rgb(148, 163, 184),
        mute: Color32::from_rgb(100, 116, 139),
        teal: Color32::from_rgb(20, 184, 166),
        teal_hover: Color32::from_rgb(45, 212, 191),
        teal_soft: Color32::from_rgb(16, 52, 56),
        blue: Color32::from_rgb(96, 165, 250),
        blue_soft: Color32::from_rgb(22, 41, 74),
        indigo: Color32::from_rgb(129, 140, 248),
        indigo_soft: Color32::from_rgb(32, 36, 74),
        amber: Color32::from_rgb(251, 191, 36),
        amber_soft: Color32::from_rgb(54, 42, 18),
        warm: Color32::from_rgb(248, 113, 113),
        warm_soft: Color32::from_rgb(59, 29, 36),
        cloud: Color32::from_rgb(39, 51, 74),
        surface: Color32::from_rgb(28, 37, 56),
        bg: Color32::from_rgb(11, 15, 25),
        card: Color32::from_rgb(20, 27, 41),
        btn_idle: Color32::from_rgb(34, 45, 66),
        btn_hover: Color32::from_rgb(45, 60, 86),
        btn_disabled: Color32::from_rgb(26, 34, 50),
        seg_track: Color32::from_rgb(30, 40, 60),
        seg_pill: Color32::from_rgb(46, 61, 88),
        divider: Color32::from_rgb(36, 48, 70),
    };
}

thread_local! {
    static CURRENT_THEME: std::cell::Cell<Theme> = const { std::cell::Cell::new(Theme::LIGHT) };
}

pub(super) fn set_theme(dark: bool) {
    CURRENT_THEME.with(|c| c.set(if dark { Theme::DARK } else { Theme::LIGHT }));
}

#[inline]
pub(super) fn th() -> Theme {
    CURRENT_THEME.with(|c| c.get())
}

const WHITE: Color32 = Color32::WHITE;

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

fn level_colors(level: Level) -> (Color32, Color32) {
    let t = th();
    match level {
        Level::Good => (t.teal, t.teal_soft),
        Level::Caution => (t.amber, t.amber_soft),
        Level::Alert => (t.warm, t.warm_soft),
        Level::Unknown => (t.dim, t.cloud),
    }
}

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
fn card(p: &Painter, r: Rect, radius: f32) {
    let t = th();
    if t.dark {
        p.rect_filled(
            r.translate(vec2(0., 3.)),
            radius,
            Color32::from_rgba_unmultiplied(0, 0, 0, 62),
        );
        p.rect_filled(r, radius, t.card);
        p.rect_stroke(
            r,
            radius,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 26)),
            StrokeKind::Inside,
        );
    } else {
        p.rect_filled(
            r.translate(vec2(0., 2.)),
            radius,
            Color32::from_rgba_unmultiplied(15, 23, 42, 11),
        );
        p.rect_filled(r, radius, t.card);
    }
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
fn close_btn(ui: &mut Ui, id: impl std::hash::Hash, b: Rect) -> bool {
    let key = ui.make_persistent_id(id);
    let r = ui
        .interact(b, key, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let hover = ui.ctx().animate_bool_with_time(key.with("h"), r.hovered(), 0.14);
    let p = ui.painter();
    let t = th();
    let rad = b.height() * 0.5;
    fill(p, b, rad, t.btn_idle.lerp_to_gamma(t.btn_hover, hover));
    let c = b.center();
    for d in [1., -1.] {
        line(p, c - vec2(4.6, d * 4.6), c + vec2(4.6, d * 4.6), 1.65, t.ink);
    }
    r.clicked()
}

/// Paint a silky horizontal multi-stop gradient rounded pill with true circular end caps.
fn gradient_pill(p: &Painter, r: Rect, radius: f32, stops: &[Color32]) {
    if stops.is_empty() || r.width() <= 1. || r.height() <= 1. {
        return;
    }
    let rad = radius.min(r.height() * 0.5).min(r.width() * 0.5);
    let sample = |x: f32| -> Color32 {
        let u = ((x - r.left()) / r.width().max(1.)).clamp(0., 1.);
        if stops.len() == 1 {
            return stops[0];
        }
        let scaled = u * (stops.len() - 1) as f32;
        let i = (scaled.floor() as usize).min(stops.len() - 2);
        let t = scaled - i as f32;
        stops[i].lerp_to_gamma(stops[i + 1], t)
    };
    let mut mesh = Mesh::default();
    let center = r.center();
    mesh.colored_vertex(center, sample(center.x));
    let inner = r.shrink(rad);
    let corners = [
        inner.right_bottom(),
        inner.left_bottom(),
        inner.left_top(),
        inner.right_top(),
    ];
    let segs = 12usize;
    let mut ring = Vec::with_capacity(4 * (segs + 1) + 24);
    for (j, cc) in corners.into_iter().enumerate() {
        for i in 0..=segs {
            let a = (j as f32 + i as f32 / segs as f32) * std::f32::consts::FRAC_PI_2;
            ring.push(cc + vec2(a.cos(), a.sin()) * rad);
        }
        // Add intermediate gradient sample vertices along top & bottom straight spans
        if j == 0 || j == 2 {
            let y = if j == 0 { r.bottom() } else { r.top() };
            let (x0, x1) = if j == 0 {
                (inner.right(), inner.left())
            } else {
                (inner.left(), inner.right())
            };
            for k in 1..12 {
                let t = k as f32 / 12.;
                ring.push(pos2(x0 + (x1 - x0) * t, y));
            }
        }
    }
    let total = ring.len() as u32;
    for pt in ring {
        mesh.colored_vertex(pt, sample(pt.x));
    }
    for i in 1..=total {
        mesh.add_triangle(0, i, if i == total { 1 } else { i + 1 });
    }
    p.add(Shape::mesh(mesh));
}

/// Primary CTA full-pill button: clean solid Axis Teal with zero shiny stripes or double rings!
fn hero_cta(ui: &mut Ui, id: impl std::hash::Hash, b: Rect, title: &str, enabled: bool) -> bool {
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
    let over = r.hovered() && enabled;
    let hover = ui.ctx().animate_bool_with_time(key.with("h"), over, 0.14);
    let press = ui.ctx().animate_bool_with_time(
        key.with("d"),
        r.is_pointer_button_down_on() && enabled,
        0.08,
    );
    let rect = b.shrink(press * 1.3);
    let rad = rect.height() * 0.5;
    let p = ui.painter();

    let t = th();
    let bg = if !enabled {
        if t.dark { rgb(0x1f393c) } else { rgb(0xa8c7c4) }
    } else {
        t.teal.lerp_to_gamma(t.teal_hover, hover)
    };
    fill(p, rect, rad, bg);

    // Crisp vector play triangle + label
    let g = p.layout_no_wrap(
        title.to_owned(),
        FontId::new(15., FontFamily::Name("Bold".into())),
        WHITE,
    );
    let total_w = g.size().x + 19.;
    let sx = rect.center().x - total_w * 0.5;
    let cy = rect.center().y;
    p.add(Shape::convex_polygon(
        vec![
            pos2(sx + 1., cy - 5.2),
            pos2(sx + 10.5, cy),
            pos2(sx + 1., cy + 5.2),
        ],
        WHITE,
        Stroke::NONE,
    ));
    p.galley(pos2(sx + 19., cy - g.size().y * 0.5), g, WHITE);

    if enabled {
        r.on_hover_cursor(CursorIcon::PointingHand).clicked()
    } else {
        false
    }
}

/// Clean unified Apple full-pill button: pure solid fill, smooth hover/press motion, ZERO shiny white rings!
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
            .animate_bool_with_time(key.with("down"), r.is_pointer_button_down_on(), 0.08);
    let rect = b.shrink(press * 1.1);
    let rad = rect.height() * 0.5;
    let p = ui.painter();

    let t = th();
    if selected && enabled {
        fill(p, rect, rad, t.teal.lerp_to_gamma(t.teal_hover, amount));
    } else if enabled {
        let base = t.btn_idle.lerp_to_gamma(t.btn_hover, amount);
        fill(p, rect, rad, base);
    } else {
        fill(p, rect, rad, t.btn_disabled);
    }

    text(
        p,
        rect.center(),
        C,
        s,
        size,
        if selected {
            WHITE
        } else if !enabled {
            t.mute
        } else {
            t.ink
        },
        true,
    );
    if enabled {
        r.on_hover_cursor(CursorIcon::PointingHand).clicked()
    } else {
        false
    }
}

/// Genuine OpenGL Liquid Glass segmented pill switcher (used over the 3D Stage!).
fn glass_segment(
    ui: &mut Ui,
    glass: &std::sync::Arc<crate::glass::GlassRenderer>,
    b: Rect,
    id: &str,
    items: &[&str],
    selected: usize,
    on: bool,
) -> Option<usize> {
    let t = th();
    let rad = b.height() * 0.5;
    glass.paint_glass(ui.painter(), b, GlassStyle::floating_bar(rad, t.dark));
    let width = (b.width() - 6.) / items.len() as f32;
    let mut result = None;

    if on {
        let track = ui.interact(b, ui.id().with((id, "gslide")), Sense::click_and_drag());
        if (track.clicked() || track.dragged()) && track.interact_pointer_pos().is_some() {
            let px = track.interact_pointer_pos().unwrap().x;
            let idx = (((px - (b.left() + 3.)) / width).floor() as isize)
                .clamp(0, items.len() as isize - 1) as usize;
            if idx != selected {
                result = Some(idx);
            }
        }
    }

    let shown = result.unwrap_or(selected);
    let mut g_morph = 0.;
    let mut g_pill = Rect::NOTHING;
    if shown < items.len() {
        let location =
            ui.ctx()
                .animate_value_with_time(Id::new((id, "gpill")), shown as f32, 0.22);
        let moving = (location - shown as f32).abs() > 0.015
            || (on && ui.interact(b, ui.id().with((id, "gslide")), Sense::click_and_drag()).is_pointer_button_down_on());
        g_morph = ui
            .ctx()
            .animate_bool_with_time(Id::new((id, "g_liq")), moving, 0.13);
        let stretch = (location - shown as f32).abs().min(1.) * 6.;
        g_pill = area(
            b.left() + 3. + location * width,
            b.top() + 3.,
            width,
            b.height() - 6.,
        )
        .expand2(vec2(stretch + g_morph * 4., g_morph * 3.));
        if g_morph <= 0.015 {
            let pr = g_pill.height() * 0.5;
            fill(ui.painter(), g_pill.intersect(b.shrink(2.)), pr, t.teal);
        }
    }
    for (i, &s) in items.iter().enumerate() {
        let r = area(
            b.left() + 3. + i as f32 * width,
            b.top() + 3.,
            width,
            b.height() - 6.,
        );
        let hit = ui.interact(
            r,
            ui.id().with((id, "gitem", i)),
            if on { Sense::click() } else { Sense::hover() },
        );
        if i != shown && on && hit.hovered() {
            fill(
                ui.painter(),
                r,
                r.height() * 0.5,
                if t.dark {
                    Color32::from_white_alpha(20)
                } else {
                    Color32::from_white_alpha(120)
                },
            );
        }
        text(
            ui.painter(),
            r.center(),
            C,
            s,
            12.5,
            if i == shown && g_morph <= 0.015 {
                WHITE
            } else if i == shown {
                t.teal
            } else {
                t.ink
            },
            true,
        );
        if on && hit.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            result = Some(i);
        }
    }
    if g_morph > 0.015 && g_pill.width() > 2. {
        glass.paint_glass(
            ui.painter(),
            g_pill,
            GlassStyle::moving_droplet(g_pill.height() * 0.5, g_morph, t.dark),
        );
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
    }
    result
}
fn segment(
    ui: &mut Ui,
    b: Rect,
    id: &str,
    items: &[&str],
    selected: usize,
    on: bool,
) -> Option<usize> {
    let t = th();
    let rad = b.height() * 0.5;
    fill(ui.painter(), b, rad, t.seg_track);
    let width = (b.width() - 6.) / items.len() as f32;
    let mut result = None;

    if on {
        let track = ui.interact(b, ui.id().with((id, "slide")), Sense::click_and_drag());
        if (track.clicked() || track.dragged()) && track.interact_pointer_pos().is_some() {
            let px = track.interact_pointer_pos().unwrap().x;
            let idx = (((px - (b.left() + 3.)) / width).floor() as isize)
                .clamp(0, items.len() as isize - 1) as usize;
            if idx != selected {
                result = Some(idx);
            }
        }
    }

    let shown = result.unwrap_or(selected);
    if shown < items.len() {
        let location =
            ui.ctx()
                .animate_value_with_time(Id::new((id, "pill")), shown as f32, 0.20);
        let stretch = (location - shown as f32).abs().min(1.) * 5.;
        let pill = area(
            b.left() + 3. + location * width,
            b.top() + 3.,
            width,
            b.height() - 6.,
        )
        .expand2(vec2(stretch, 0.))
        .intersect(b.shrink(2.));
        let pr = pill.height() * 0.5;
        fill(ui.painter(), pill, pr, t.seg_pill);
    }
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
        if i != shown && on && hit.hovered() {
            fill(
                ui.painter(),
                r,
                r.height() * 0.5,
                if t.dark {
                    Color32::from_white_alpha(18)
                } else {
                    Color32::from_white_alpha(120)
                },
            );
        }
        text(
            ui.painter(),
            r.center(),
            C,
            s,
            12.5,
            if i == shown { t.teal } else { t.dim },
            i == shown,
        );
        if on && hit.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            result = Some(i);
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
fn apply_visuals(ctx: &Context, dark: bool) {
    let t = if dark { Theme::DARK } else { Theme::LIGHT };
    ctx.set_visuals(if dark { Visuals::dark() } else { Visuals::light() });
    ctx.style_mut(|s| {
        s.visuals.selection.bg_fill = t.teal;
        s.visuals.panel_fill = t.bg;
        s.visuals.window_fill = t.bg;
        s.visuals.override_text_color = Some(t.ink);
        s.visuals.widgets.inactive.bg_fill = t.cloud;
        s.visuals.widgets.hovered.bg_fill = t.teal_soft;
        s.visuals.widgets.active.bg_fill = t.teal;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
    });
}

pub fn fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let mut bold = fonts.families[&FontFamily::Proportional].clone();

    // Load SIL OFL Pretendard (Apple SF-Pro-inspired Korean/Latin tech font) as primary!
    fonts.font_data.insert(
        "pretendard_reg".into(),
        FontData::from_static(include_bytes!("../assets/fonts/Pretendard-Regular.ttf")).into(),
    );
    fonts.font_data.insert(
        "pretendard_semi".into(),
        FontData::from_static(include_bytes!("../assets/fonts/Pretendard-SemiBold.ttf")).into(),
    );
    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, "pretendard_reg".into());
    bold.insert(0, "pretendard_semi".into());

    // Keep Windows Malgun Gothic as quiet fallback behind Pretendard for rare symbols
    let win = env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into());
    for (key, file) in [("body_fb", "malgun.ttf"), ("bold_fb", "malgunbd.ttf")] {
        if let Ok(b) = fs::read(std::path::Path::new(&win).join("Fonts").join(file)) {
            fonts
                .font_data
                .insert(key.into(), FontData::from_owned(b).into());
            if key == "body_fb" {
                fonts
                    .families
                    .get_mut(&FontFamily::Proportional)
                    .unwrap()
                    .insert(1, key.into());
            } else {
                bold.insert(1, key.into());
            }
        }
    }
    fonts.families.insert(FontFamily::Name("Bold".into()), bold);
    ctx.set_fonts(fonts);
    apply_visuals(ctx, false);
}

impl App {
    pub fn draw(&mut self, ctx: &Context) {
        // Step 2 of circular Liquid-Glass theme wipe: flip to the NEW theme right after the OLD snapshot was captured!
        if let Some(crate::ThemeWipe::Armed {
            origin,
            to_dark,
            captured: true,
        }) = self.theme_wipe
        {
            self.settings.dark_mode = to_dark;
            self.persist_settings();
            self.theme_wipe = Some(crate::ThemeWipe::Active {
                origin,
                started: std::time::Instant::now(),
                to_dark,
            });
        }

        let dark = self.settings.dark_mode;
        set_theme(dark);
        if ctx.style().visuals.dark_mode != dark {
            apply_visuals(ctx, dark);
        }

        // Keep native Windows 11 rounded outer corners + theme border synchronized whenever windowed!
        let max_or_full = ctx.input(|i| {
            i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)
        });
        crate::tray::sync_window_corners(!max_or_full, dark);

        let modal_open = self.help || self.settings_open || self.splash.is_active();
        if !modal_open {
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
            if self.tab == Tab::Examples {
                for (key, d) in [(Key::ArrowLeft, 8), (Key::ArrowRight, 1)] {
                    if ctx.input(|i| i.key_pressed(key)) {
                        self.choose((self.index + d) % 9)
                    }
                }
            }
        }

        // Subtle 140ms upward settle on tab transitions (Gestalt micro-motion)
        let enter_offset = if self.settings.quiet_motion || self.capture.is_some() {
            0.
        } else {
            let t = (self.tab_switched_at.elapsed().as_secs_f32() / 0.16).clamp(0., 1.);
            if t < 1. {
                ctx.request_repaint();
            }
            (1. - (1. - t).powi(3)) * 0. + (1. - t).powi(3) * 8.
        };

        let t_now = th();
        CentralPanel::default()
            .frame(Frame::NONE.fill(t_now.bg))
            .show(ctx, |ui| {
                let screen = ui.max_rect();
                // Luminous Apple studio ambient canvas wash (Daylight Pearl OR Deep Midnight Obsidian!)
                {
                    let bp = ui.painter();
                    let mut bg_mesh = Mesh::default();
                    if t_now.dark {
                        bg_mesh.colored_vertex(screen.center(), rgb(0x0b0f19));
                        bg_mesh.colored_vertex(screen.left_top(), rgb(0x0b1822));
                        bg_mesh.colored_vertex(screen.right_top(), rgb(0x0e1528));
                        bg_mesh.colored_vertex(screen.right_bottom(), rgb(0x131126));
                        bg_mesh.colored_vertex(screen.left_bottom(), rgb(0x0a171e));
                    } else {
                        bg_mesh.colored_vertex(screen.center(), rgb(0xf4f7fc));
                        bg_mesh.colored_vertex(screen.left_top(), rgb(0xedf7f8));
                        bg_mesh.colored_vertex(screen.right_top(), rgb(0xedf2fd));
                        bg_mesh.colored_vertex(screen.right_bottom(), rgb(0xf1effb));
                        bg_mesh.colored_vertex(screen.left_bottom(), rgb(0xebf6f6));
                    }
                    bg_mesh.add_triangle(0, 1, 2);
                    bg_mesh.add_triangle(0, 2, 3);
                    bg_mesh.add_triangle(0, 3, 4);
                    bg_mesh.add_triangle(0, 4, 1);
                    bp.add(Shape::mesh(bg_mesh));
                }
                let w = screen.width();
                let h = screen.height();
                let compact = h < 790. || w < 1040.;
                let pad = if compact { 20. } else { 32. };
                let gutter = if compact { 16. } else { 24. };
                self.header(ui, w, pad);

                let idle_home = !self.settings_open
                    && self.tab == Tab::Camera
                    && !self.feed.running
                    && !self.feed.paused;
                let title_y = if compact { 92. } else { 106. };
                let top = if idle_home {
                    if compact { 74. } else { 82. }
                } else {
                    title_y + if compact { 32. } else { 40. }
                } + enter_offset;

                // Page header row (unified across Live, Reports, Examples, AND Full-Workspace Settings!)
                if !idle_home {
                    if self.settings_open {
                        if btn(
                            ui,
                            "set_page_wiz",
                            area(w - pad - 152., title_y - 18., 152., 36.),
                            "초기 설정 다시 하기",
                            false,
                            true,
                            12.5,
                        ) {
                            self.settings_open = false;
                            self.guide_tab = 0;
                            self.guide_step = 0;
                            self.help = true;
                        }
                    } else {
                        match self.tab {
                        Tab::Camera => {
                            if (self.feed.running || self.feed.paused)
                                && btn(
                                    ui,
                                    "start",
                                    area(w - pad - 116., title_y - 18., 116., 36.),
                                    "측정 종료",
                                    false,
                                    true,
                                    13.5,
                                )
                            {
                                self.stop()
                            }
                            if self.feed.paused
                                && btn(
                                    ui,
                                    "resume_cam",
                                    area(w - pad - 240., title_y - 18., 116., 36.),
                                    "이어서 측정",
                                    true,
                                    true,
                                    13.5,
                                )
                            {
                                self.resume_capture();
                            } else if self.feed.running && self.feed.cal.ready().is_some() {
                                if btn(
                                    ui,
                                    "review",
                                    area(w - pad - 240., title_y - 18., 116., 36.),
                                    if self.feed.history.open {
                                        "자세 요약"
                                    } else {
                                        "60초 기록"
                                    },
                                    self.feed.history.open,
                                    true,
                                    13.5,
                                ) {
                                    self.feed.history.toggle();
                                }
                                if btn(
                                    ui,
                                    "pause_cam",
                                    area(w - pad - 340., title_y - 18., 92., 36.),
                                    "일시 중지",
                                    false,
                                    true,
                                    13.,
                                ) {
                                    self.pause();
                                }
                                if btn(
                                    ui,
                                    "recal_top",
                                    area(w - pad - 440., title_y - 18., 92., 36.),
                                    "다시 보정",
                                    false,
                                    true,
                                    13.,
                                ) {
                                    self.reset(None);
                                }
                            }
                        }
                        Tab::Examples => {
                            let pair = self.comparison.is_some();
                            if btn(
                                ui,
                                "compare",
                                area(w - pad - 124., title_y - 18., 124., 36.),
                                if pair { "비교 닫기" } else { "나란히 비교" },
                                pair,
                                true,
                                13.5,
                            ) {
                                self.compare();
                            }
                            if self.comparison.is_some()
                                && btn(
                                    ui,
                                    "pin_demo",
                                    area(w - pad - 280., title_y - 18., 148., 36.),
                                    "왼쪽에 고정",
                                    false,
                                    true,
                                    13.,
                                )
                            {
                                self.comparison = Some((self.index, self.current()));
                            }
                        }
                        Tab::Reports => {
                            if btn(
                                ui,
                                "rep_open_settings",
                                area(w - pad - 116., title_y - 18., 116., 36.),
                                "알림 · 설정",
                                false,
                                true,
                                13.5,
                            ) {
                                self.settings_open = true;
                            }
                        }
                        }
                    }

                    let title = if self.settings_open {
                        "엑시스 설정"
                    } else {
                        match self.tab {
                            Tab::Examples => self.examples[self.index].0.as_str(),
                            Tab::Reports => "자세 리포트",
                            Tab::Camera => {
                                if self.feed.paused {
                                    "측정 일시 중지"
                                } else {
                                    match self.feed.cal.stage {
                                        Stage::Frame => "구도 확인",
                                        Stage::Still => "기준 자세 잡는 중",
                                        Stage::Nod(_) => "고개 보정",
                                        Stage::Ready => {
                                            if self.feed.history.chosen().is_some() {
                                                "기록 다시 보기"
                                            } else if self.feed.cal.only {
                                                "실시간 목 측정"
                                            } else if self.feed.side {
                                                "측면 자세 측정"
                                            } else {
                                                "실시간 자세 측정"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    };
                    let p = ui.painter().clone();
                    let title_size = if compact { 22. } else { 26. };
                    let title_galley = p.layout_no_wrap(
                        title.to_owned(),
                        FontId::new(title_size, FontFamily::Name("Bold".into())),
                        t_now.ink,
                    );
                    let title_w = title_galley.size().x;
                    p.galley(
                        pos2(pad, title_y - title_galley.size().y * 0.5),
                        title_galley,
                        t_now.ink,
                    );
                    let meta = if self.settings_open {
                        "로컬 저장 · 즉시 반영".into()
                    } else {
                        match self.tab {
                            Tab::Examples => format!("자세 체험  {:02} / 09", self.index + 1),
                            Tab::Reports => "로컬 요약 · 영상 미저장".into(),
                            Tab::Camera => {
                                if self.feed.side {
                                    "측면 2D".into()
                                } else {
                                    "정면 · 사선 3D".into()
                                }
                            }
                        }
                    };
                    let meta_galley = p.layout_no_wrap(meta, FontId::proportional(12.), t_now.blue);
                    let pill_w = meta_galley.size().x + 18.;
                    let pill = area(pad + title_w + 12., title_y - 12., pill_w, 24.);
                    fill(&p, pill, 12., t_now.blue_soft);
                    p.galley(
                        pos2(
                            pill.center().x - meta_galley.size().x * 0.5,
                            pill.center().y - meta_galley.size().y * 0.5,
                        ),
                        meta_galley,
                        t_now.blue,
                    );
                }

                let content = w - 2. * pad;
                if self.settings_open {
                    self.settings_page(ui, area(pad, top, content, h - top - pad));
                } else if self.tab == Tab::Reports {
                    self.reports_page(ui, area(pad, top, content, h - top - pad));
                } else if idle_home {
                    // Gestalt M3 Supporting Pane: 64% Living 3D Stage + 36% Calm Launch Hero
                    let height = (h - top - pad).max(400.);
                    let right = (content * 0.35).clamp(320., 432.);
                    let stage_r = area(pad, top, content - right - gutter, height);
                    let hero_r = area(w - pad - right, top, right, height);
                    self.tour_rects.stage = Some(stage_r);
                    self.tour_rects.panel = Some(hero_r);
                    let preview_pose = self.idle_hero_pose(ctx);
                    self.idle_stage(ui, stage_r, &preview_pose);
                    self.idle_launch_panel(ui, hero_r);
                } else {
                    // Active Live Camera OR Examples: Clean 2-Pane Supporting Layout!
                    // Keep optional compact left sidebar ONLY when Astra depth sensor is actively on.
                    let astra_rail = self.live
                        && self.feed.running
                        && self.feed.depth
                        && self.feed.devices.get(self.feed.device).is_some_and(|d| d.astra);
                    let rail_w = if astra_rail {
                        (content * 0.21).clamp(208., 280.)
                    } else {
                        0.
                    };
                    let left_off = if astra_rail { rail_w + gutter } else { 0. };
                    let right = (content * 0.31).clamp(300., 400.);
                    let picker_h = if self.tab == Tab::Examples {
                        if compact { 80. } else { 96. }
                    } else {
                        0.
                    };
                    let bottom_pad = if self.tab == Tab::Examples {
                        picker_h + if compact { 16. } else { 20. } + pad
                    } else {
                        pad
                    };
                    let height = (h - top - bottom_pad).max(320.);
                    let stage_r = area(pad + left_off, top, content - left_off - right - gutter, height);
                    let panel_r = area(w - pad - right, top, right, height);
                    self.tour_rects.stage = Some(stage_r);
                    self.tour_rects.panel = Some(panel_r);

                    if astra_rail {
                        self.sidebar(ui, area(pad, top, rail_w, height));
                    }
                    if let Some((start, _)) = &self.blend {
                        if start.elapsed().as_secs_f32() < 0.38 {
                            ctx.request_repaint()
                        } else {
                            self.blend = None
                        }
                    }
                    if let Some((_, ref reference)) = self.comparison {
                        panel::compare_metrics(ui, panel_r, reference, &self.displayed());
                    } else if self.live && self.feed.cal.stage != Stage::Ready {
                        self.guide(ui, panel_r);
                    } else if self.live && self.feed.history.open {
                        self.review(ui, panel_r);
                    } else {
                        self.metrics(ui, panel_r, &self.displayed());
                    }
                    let pose = self.displayed();
                    self.stage(ui, stage_r, &pose);
                    if self.tab == Tab::Examples {
                        self.picker(
                            ui,
                            area(
                                pad,
                                stage_r.bottom() + if compact { 16. } else { 20. },
                                content,
                                picker_h,
                            ),
                        )
                    }
                }
                if !ctx.input(|i| {
                    i.viewport().maximized.unwrap_or(false)
                        || i.viewport().fullscreen.unwrap_or(false)
                }) {
                    resize(ui, screen);
                }
            });

        // Onboarding Guide & Keynote Boot Splash
        if self.help {
            self.guide_modal(ctx);
        }
        if self.splash.show(ctx, &self.glass, self.settings.dark_mode) && self.pending_onboarding {
            self.pending_onboarding = false;
            self.guide_tab = 0;
            self.guide_step = 0;
            self.help = true;
        }

        // === HARDWARE CIRCULAR LIQUID-GLASS WAVEFRONT THEME WIPE ===
        if let Some(wipe) = self.theme_wipe {
            let screen = ctx.screen_rect();
            let fg = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("axis_theme_wipe_layer")));
            match wipe {
                crate::ThemeWipe::Armed {
                    origin,
                    to_dark,
                    captured: false,
                } => {
                    self.glass.capture_theme_snapshot(&fg, screen);
                    self.theme_wipe = Some(crate::ThemeWipe::Armed {
                        origin,
                        to_dark,
                        captured: true,
                    });
                    ctx.request_repaint();
                }
                crate::ThemeWipe::Armed { captured: true, .. } => {
                    ctx.request_repaint();
                }
                crate::ThemeWipe::Active {
                    origin,
                    started,
                    to_dark,
                } => {
                    let dur = 0.62;
                    let raw = (started.elapsed().as_secs_f32() / dur).clamp(0., 1.);
                    if raw >= 1. {
                        self.theme_wipe = None;
                    } else {
                        let eased = 1. - (1. - raw).powi(3);
                        self.glass
                            .paint_theme_wipe(&fg, screen, origin, eased, to_dark);
                        ctx.request_repaint_after(std::time::Duration::from_millis(8));
                    }
                }
            }
        }
    }

    fn header(&mut self, ui: &mut Ui, w: f32, pad: f32) {
        let p = ui.painter().clone();
        let ctx = ui.ctx().clone();
        let t = th();

        self.tour_rects.header = Some(area(pad * 0.5, 8., w - pad, 56.));

        // Subtle luminous studio aurora ribbon behind floating Liquid Glass header bars
        {
            let ribbon = area(0., 0., w, 74.);
            let mut rm = Mesh::default();
            if t.dark {
                rm.colored_vertex(pos2(w * 0.5, 24.), Color32::from_rgba_unmultiplied(20, 74, 96, 110));
                rm.colored_vertex(ribbon.left_top(), Color32::from_rgba_unmultiplied(16, 80, 78, 110));
                rm.colored_vertex(ribbon.right_top(), Color32::from_rgba_unmultiplied(36, 48, 112, 120));
                rm.colored_vertex(ribbon.right_bottom(), Color32::from_rgba_unmultiplied(11, 15, 25, 0));
                rm.colored_vertex(ribbon.left_bottom(), Color32::from_rgba_unmultiplied(11, 15, 25, 0));
            } else {
                rm.colored_vertex(pos2(w * 0.5, 24.), Color32::from_rgba_unmultiplied(178, 226, 244, 128));
                rm.colored_vertex(ribbon.left_top(), Color32::from_rgba_unmultiplied(194, 242, 236, 128));
                rm.colored_vertex(ribbon.right_top(), Color32::from_rgba_unmultiplied(200, 214, 255, 132));
                rm.colored_vertex(ribbon.right_bottom(), Color32::from_rgba_unmultiplied(244, 247, 252, 0));
                rm.colored_vertex(ribbon.left_bottom(), Color32::from_rgba_unmultiplied(244, 247, 252, 0));
            }
            rm.add_triangle(0, 1, 2);
            rm.add_triangle(0, 2, 3);
            rm.add_triangle(0, 3, 4);
            rm.add_triangle(0, 4, 1);
            p.add(Shape::mesh(rm));
        }

        // Left: Architectural Brand Lockup — [3D Logo] 엑시스 | A X I S (vertical balance axis connecting Korean & English!)
        let brand_r = area(pad - 6., 14., 184., 42.);
        let brand_hit = ui
            .interact(brand_r, Id::new("axis_brand_replay"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("엑시스 · AXIS 로고 인트로 다시 보기");
        let bh = ctx.animate_bool_with_time(Id::new("brand_h"), brand_hit.hovered(), 0.14);
        if bh > 0.01 {
            fill(
                &p,
                brand_r,
                21.,
                if t.dark {
                    Color32::from_white_alpha((20. * bh) as u8)
                } else {
                    Color32::from_white_alpha((170. * bh) as u8)
                },
            );
        }
        brand::paint_mark(&self.glass, &p, area(pad, 18., 34., 34.));
        label(&p, pad + 42., 35., "엑시스", 19., t.ink);
        // Precision vertical Axis line uniting Korean & English identity
        line(
            &p,
            pos2(pad + 106., 27.),
            pos2(pad + 106., 43.),
            1.4,
            t.teal.gamma_multiply(0.85),
        );
        text(&p, pos2(pad + 116., 35.5), L, "A X I S", 11.2, t.teal, true);
        if brand_hit.clicked() {
            self.splash.replay();
        }

        // Center: REAL Native OpenGL Liquid Glass Floating Navigation Capsule (`실시간 측정 | 자세 리포트 | 설정`)
        let nav_w = 318_f32.min((w - 460.).max(256.));
        let nav_x = (w * 0.5 - nav_w * 0.5).max(brand_r.right() + 10.);
        let nav_r = area(nav_x, 14., nav_w, 42.);
        let nav_drag = ui.interact(nav_r, Id::new("nav_capsule_slide"), Sense::click_and_drag());
        let nav_press = ctx.animate_bool_with_time(
            Id::new("nav_glass_press"),
            nav_drag.is_pointer_button_down_on(),
            0.12,
        );
        let nav_uv = nav_drag
            .interact_pointer_pos()
            .map(|pt| [
                ((pt.x - nav_r.left()) / nav_r.width()).clamp(0., 1.),
                ((pt.y - nav_r.top()) / nav_r.height()).clamp(0., 1.),
            ])
            .unwrap_or([0.5, 0.5]);
        let mut nav_style = GlassStyle::floating_bar(21., t.dark);
        nav_style.press_uv = nav_uv;
        nav_style.press_depth = nav_press * 0.7;
        self.glass.paint_glass(&p, nav_r, nav_style);

        let nav_labels = ["실시간 측정", "자세 리포트", "설정"];
        let active_idx: Option<usize> = if self.settings_open {
            Some(2)
        } else {
            match self.tab {
                Tab::Camera => Some(0),
                Tab::Reports => Some(1),
                Tab::Examples => None,
            }
        };
        let slot_w = (nav_r.width() - 8.) / 3.;

        let pick_nav = |this: &mut Self, idx: usize| match idx {
            0 => {
                if this.settings_open {
                    this.settings_open = false;
                    this.tab_switched_at = std::time::Instant::now();
                }
                this.select_tab(&ctx, Tab::Camera);
            }
            1 => {
                if this.settings_open {
                    this.settings_open = false;
                    this.tab_switched_at = std::time::Instant::now();
                }
                this.select_tab(&ctx, Tab::Reports);
            }
            _ => {
                if !this.settings_open {
                    this.settings_open = true;
                    this.tab_switched_at = std::time::Instant::now();
                }
            }
        };

        if nav_drag.dragged() {
            if let Some(pos) = nav_drag.interact_pointer_pos() {
                let idx = (((pos.x - (nav_r.left() + 4.)) / slot_w).floor() as isize).clamp(0, 2) as usize;
                if active_idx != Some(idx) {
                    pick_nav(self, idx);
                }
            }
        }

        let target_glide = active_idx.unwrap_or(0) as f32;
        let glide = ctx.animate_value_with_time(Id::new("nav-glide-v6"), target_glide, 0.24);
        let nav_moving = active_idx.is_some()
            && (nav_drag.is_pointer_button_down_on()
                || nav_drag.dragged()
                || (glide - target_glide).abs() > 0.015);
        let nav_morph = ctx.animate_bool_with_time(Id::new("nav_pill_liq"), nav_moving, 0.13);
        let stretch = (glide - target_glide).abs().min(1.) * 12.;
        let pill = area(
            nav_r.left() + 4. + glide * slot_w,
            nav_r.top() + 4.,
            slot_w,
            nav_r.height() - 8.,
        )
        .expand2(vec2(stretch * 0.5 + nav_morph * 5., nav_morph * 3.5));

        if active_idx.is_some() && nav_morph <= 0.015 {
            let static_pill = pill.intersect(nav_r.shrink(3.));
            fill(&p, static_pill, 17., t.teal);
        }

        for (i, title) in nav_labels.into_iter().enumerate() {
            let r = area(nav_r.left() + 4. + i as f32 * slot_w, nav_r.top() + 4., slot_w, nav_r.height() - 8.);
            let hit = ui
                .interact(r, Id::new(("nav", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let active = active_idx == Some(i);
            if hit.hovered() && !active {
                fill(
                    &p,
                    r,
                    17.,
                    if t.dark {
                        Color32::from_white_alpha(18)
                    } else {
                        Color32::from_rgba_unmultiplied(15, 23, 42, 12)
                    },
                );
            }
            text(
                &p,
                r.center(),
                C,
                title,
                13.5,
                if active && nav_morph <= 0.015 {
                    WHITE
                } else if active {
                    t.teal
                } else {
                    t.ink
                },
                true,
            );
            if hit.clicked() {
                pick_nav(self, i);
            }
        }

        if active_idx.is_some() && nav_morph > 0.015 {
            self.glass.paint_glass(
                &p,
                pill,
                GlassStyle::moving_droplet(pill.height() * 0.5, nav_morph, t.dark),
            );
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }

        // Window drag zones (both left and right of floating nav capsule!)
        // Exact concentric pill geometry: height=38 (R=19), hover circle r=15.5 -> uniform 3.5px margin
        // around BOTH leftmost (center=left+19) and rightmost close button (center=right-19)!
        let right_pill = area(w - pad - 228., 16., 228., 38.);
        let maximize = || {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(
                !ctx.input(|i| i.viewport().maximized.unwrap_or(false)),
            ))
        };
        for (did, x0, x1) in [
            ("drag_l", brand_r.right() + 6., nav_r.left() - 6.),
            ("drag_r", nav_r.right() + 6., right_pill.left() - 6.),
        ] {
            if x1 - x0 > 14. {
                let drag = ui.interact(area(x0, 0., x1 - x0, 64.), Id::new(did), Sense::click_and_drag());
                if drag.double_clicked() {
                    maximize();
                } else if drag.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
            }
        }

        // Right: REAL Native OpenGL Liquid Glass Utility & Window Control Pill (6 clean concentric icons!)
        self.glass
            .paint_glass(&p, right_pill, GlassStyle::floating_bar(19., t.dark));

        let moon_t = ctx.animate_bool_with_time(Id::new("axis_moon_morph"), t.dark, 0.34);

        for i in 0..6 {
            let extra_gap = if i >= 3 { 10. } else { 0. };
            let cx = right_pill.left() + 19. + i as f32 * 36. + extra_gap;
            let r = box_at(pos2(cx, right_pill.center().y), 32., 32.);
            let hit = ui
                .interact(r, Id::new(("window", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let c = r.center();
            let is_close = i == 5;
            let active_util = i == 1 && self.help;
            let hov = ctx.animate_bool_with_time(Id::new(("win_h", i)), hit.hovered(), 0.12);
            let col = if is_close && hit.hovered() {
                WHITE
            } else if i == 0 {
                if t.dark {
                    t.amber
                } else {
                    t.indigo.lerp_to_gamma(t.amber, hov)
                }
            } else if active_util {
                t.teal
            } else {
                t.dim.lerp_to_gamma(t.ink, hov)
            };
            if hov > 0.01 || active_util {
                let bg = if is_close {
                    t.warm.gamma_multiply(hov)
                } else if active_util {
                    t.teal_soft
                } else {
                    t.cloud.gamma_multiply(hov)
                };
                dot(&p, c, 15.5, bg);
            }
            if i == 2 {
                let div_x = right_pill.left() + 114.;
                line(
                    &p,
                    pos2(div_x, c.y - 7.),
                    pos2(div_x, c.y + 7.),
                    1.,
                    t.divider,
                );
            }
            let st = Stroke::new(1.5_f32, col);
            match i {
                // 0: Smoothly rotating & morphing Sun <-> Crescent Moon Theme Switch!
                0 => {
                    let rot = moon_t * std::f32::consts::PI;
                    if moon_t < 0.5 {
                        let sun_f = 1. - moon_t * 2.;
                        p.circle_stroke(c, 3.6 + sun_f * 0.4, st);
                        for k in 0..8 {
                            let a = rot + k as f32 * std::f32::consts::TAU / 8.;
                            let dir = vec2(a.cos(), a.sin());
                            line(&p, c + dir * 5.6, c + dir * (5.6 + 2.3 * sun_f), 1.45, col);
                        }
                    } else {
                        let mf = (moon_t - 0.5) * 2.;
                        // Exact analytical two-circle SF-Symbols crescent moon (zero mismatched seams!)
                        let big_r = 6.7_f32;
                        let cut_r = 5.35_f32;
                        let off_d = 3.15_f32;
                        let dist = off_d * std::f32::consts::SQRT_2;
                        let phi = -std::f32::consts::FRAC_PI_4 + (1. - mf) * 0.45;
                        let cut_c = c + vec2(phi.cos(), phi.sin()) * dist;
                        let alpha = ((big_r * big_r + dist * dist - cut_r * cut_r)
                            / (2. * big_r * dist))
                            .clamp(-1., 1.)
                            .acos();
                        let beta = ((cut_r * cut_r + dist * dist - big_r * big_r)
                            / (2. * cut_r * dist))
                            .clamp(-1., 1.)
                            .acos();

                        let mut pts = Vec::with_capacity(38);
                        // Outer arc clockwise from right tip to top tip
                        let a0 = phi + alpha;
                        let a1 = phi + std::f32::consts::TAU - alpha;
                        for k in 0..=20 {
                            let a = a0 + (a1 - a0) * (k as f32 / 20.);
                            pts.push(c + vec2(a.cos(), a.sin()) * big_r);
                        }
                        // Inner concave arc returning cleanly from top tip back to right tip
                        let b0 = phi + std::f32::consts::PI + beta;
                        let b1 = phi + std::f32::consts::PI - beta;
                        for k in 1..16 {
                            let a = b0 + (b1 - b0) * (k as f32 / 16.);
                            pts.push(cut_c + vec2(a.cos(), a.sin()) * cut_r);
                        }
                        p.add(Shape::Path(egui::epaint::PathShape::closed_line(
                            pts,
                            Stroke::new(1.55_f32, col),
                        )));
                    }
                }
                1 => {
                    p.circle_stroke(c, 7.5, st);
                    text(&p, c, C, "?", 12., col, true);
                }
                2 => {
                    for x in [-1., 1.] {
                        for y in [-1., 1.] {
                            stroke(
                                &p,
                                vec![
                                    c + vec2(x * 2., y * 6.5),
                                    c + vec2(x * 6.5, y * 6.5),
                                    c + vec2(x * 6.5, y * 2.),
                                ],
                                1.5,
                                col,
                            )
                        }
                    }
                }
                3 => line(&p, c - vec2(5.5, 0.), c + vec2(5.5, 0.), 1.5, col),
                4 => {
                    p.rect_stroke(box_at(c, 10., 10.), 2.5, st, StrokeKind::Inside);
                }
                _ => {
                    for d in [1., -1.] {
                        line(&p, c - vec2(4.8, d * 4.8), c + vec2(4.8, d * 4.8), 1.55, col)
                    }
                }
            }
            let close_tip = if self.settings.background_run && self.feed.running && !self.isolated() {
                "트레이로 숨기기 (백그라운드 측정 유지)"
            } else {
                "닫기"
            };
            let theme_tip = if t.dark {
                "라이트 모드로 전환"
            } else {
                "다크 모드로 전환"
            };
            if hit
                .on_hover_text(
                    [
                        theme_tip,
                        "초기 설정 · 사용 가이드",
                        "전체 화면",
                        "최소화",
                        "창 크기 전환",
                        close_tip,
                    ][i],
                )
                .clicked()
            {
                match i {
                    0 => self.toggle_theme(&ctx, c),
                    1 => {
                        self.guide_tab = 0;
                        self.guide_step = 0;
                        self.help = true;
                    }
                    2 => ctx.send_viewport_cmd(ViewportCommand::Fullscreen(
                        !ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)),
                    )),
                    3 => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                    4 => maximize(),
                    _ => {
                        if self.settings.background_run && self.feed.running && !self.isolated() {
                            self.enter_background(true);
                        } else {
                            self.force_quit = true;
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                    }
                }
            }
        }
    }

    fn picker(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let t = th();
        let gap = 8.;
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
                .animate_bool_with_time(id.with("hover"), response.hovered(), 0.16);
            let active = ui
                .ctx()
                .animate_bool_with_time(id.with("select"), selected, 0.22);
            let press = ui.ctx().animate_bool_with_time(
                id.with("press"),
                response.is_pointer_button_down_on(),
                0.09,
            );
            let b = rect
                .translate(vec2(0., -hover * 3.5 - active * 2. + press * 3.5))
                .shrink(press * 2.5);
            let bg = t
                .card
                .lerp_to_gamma(t.blue_soft, hover)
                .lerp_to_gamma(t.teal, active);
            fill(
                &p,
                b.translate(vec2(0., 3.)).shrink2(vec2(3., 1.)),
                16.,
                Color32::from_rgba_unmultiplied(0, 0, 0, if t.dark { 46 } else { (11. + active * 12.) as u8 }),
            );
            fill(&p, b, 16., bg);
            let color = if t.dark { rgb(0x88b4bd) } else { rgb(0x527572) }.lerp_to_gamma(WHITE, active);
            let u = b.height() / 94. * (1. + hover * 0.07);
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
                if w < 104. { 11.5 } else { 13. },
                t.ink.lerp_to_gamma(WHITE, active),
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
