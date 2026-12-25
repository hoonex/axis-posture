//! Exact vector geometry of the Axis mark (`assets/mark.svg`),
//! pre-baked CNC satin-silver 3D metallic rendering (zero back shadow/extrusion),
//! and a refined Apple Keynote / visionOS minimal boot reveal:
//!   1. Precision hairline contour trace (instantly recognizable silhouette, zero particle noise)
//!   2. Disciplined spatial 3D convergence with exponential inertia (zero chaotic flinging/bounce)
//!   3. Single silky studio strip-light sheen sweep across the standalone CNC silver logo
//!   4. Clean hold on ONLY the pure logo -> effortless dissolve into the app.
use crate::glass::{GlassRenderer, LogoPieceDraw};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, Context, FontId, Key, Mesh, Painter, Pos2, Rect, Shape,
    Stroke, Vec2,
};
use std::{
    f32::consts::TAU,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

const BRAND_MUTE: Color32 = Color32::from_rgb(148, 163, 184);
const BRAND_BG_LIGHT: Color32 = Color32::from_rgb(252, 253, 254);
const BRAND_BG_DARK: Color32 = Color32::from_rgb(9, 13, 22);

pub const SPLASH_TOTAL_SECS: f32 = 2.65;

#[cfg(test)]
struct PolyMesh {
    outline: Vec<Vec2>,
    tris: Vec<[usize; 3]>,
}

struct MarkGeometry {
    #[cfg(test)]
    left_wing: PolyMesh,
    #[cfg(test)]
    right_axis: PolyMesh,
    /// Compact <=64-vertex outlines passed directly to the GPU CNC satin-silver baker & hairline tracer.
    left_gpu: Vec<Vec2>,
    right_gpu: Vec<Vec2>,
}

fn cubic(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, steps: usize, out: &mut Vec<Vec2>) {
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let u = 1. - t;
        let p = p0 * (u * u * u)
            + p1 * (3. * u * u * t)
            + p2 * (3. * u * t * t)
            + p3 * (t * t * t);
        out.push(p);
    }
}

#[cfg(test)]
fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

#[cfg(test)]
fn signed_area(pts: &[Vec2]) -> f32 {
    let n = pts.len();
    let mut sum = 0.;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        sum += a.x * b.y - b.x * a.y;
    }
    sum * 0.5
}

#[cfg(test)]
fn point_in_tri(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let c1 = cross(b - a, p - a);
    let c2 = cross(c - b, p - b);
    let c3 = cross(a - c, p - c);
    c1 >= -1e-5 && c2 >= -1e-5 && c3 >= -1e-5
}

#[cfg(test)]
fn triangulate(mut pts: Vec<Vec2>) -> PolyMesh {
    pts.dedup_by(|a, b| (*a - *b).length_sq() < 1e-6);
    if pts.len() > 2 && (pts[0] - *pts.last().unwrap()).length_sq() < 1e-6 {
        pts.pop();
    }
    if signed_area(&pts) < 0. {
        pts.reverse();
    }
    let mut idx: Vec<usize> = (0..pts.len()).collect();
    let mut tris = Vec::with_capacity(pts.len().saturating_sub(2));
    let mut guard = pts.len() * pts.len() + 16;
    while idx.len() > 3 && guard > 0 {
        guard -= 1;
        let m = idx.len();
        let mut clipped = false;
        for i in 0..m {
            let a = idx[(i + m - 1) % m];
            let b = idx[i];
            let c = idx[(i + 1) % m];
            if cross(pts[b] - pts[a], pts[c] - pts[a]) <= 1e-6 {
                continue;
            }
            let any_inside = idx.iter().any(|&k| {
                k != a && k != b && k != c && point_in_tri(pts[k], pts[a], pts[b], pts[c])
            });
            if !any_inside {
                tris.push([a, b, c]);
                idx.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            for i in 0..m {
                let a = idx[(i + m - 1) % m];
                let b = idx[i];
                let c = idx[(i + 1) % m];
                if cross(pts[b] - pts[a], pts[c] - pts[a]) >= -1e-5 {
                    tris.push([a, b, c]);
                    idx.remove(i);
                    clipped = true;
                    break;
                }
            }
            if !clipped {
                break;
            }
        }
    }
    if idx.len() == 3 {
        tris.push([idx[0], idx[1], idx[2]]);
    }
    PolyMesh { outline: pts, tris }
}

fn build_left(steps: usize) -> Vec<Vec2> {
    let mut left = vec![vec2(1.3, 9.45), vec2(11.0, 11.6)];
    cubic(
        vec2(11.0, 11.6),
        vec2(14.55, 12.37),
        vec2(17.03, 13.65),
        vec2(18.82, 15.94),
        steps,
        &mut left,
    );
    cubic(
        vec2(18.82, 15.94),
        vec2(17.4, 18.15),
        vec2(16.47, 21.36),
        vec2(15.87, 24.58),
        steps,
        &mut left,
    );
    cubic(
        vec2(15.87, 24.58),
        vec2(14.84, 20.23),
        vec2(12.46, 19.72),
        vec2(7.64, 18.43),
        steps,
        &mut left,
    );
    cubic(
        vec2(7.64, 18.43),
        vec2(3.06, 17.2),
        vec2(0.83, 14.68),
        vec2(1.3, 9.45),
        steps,
        &mut left,
    );
    left.dedup_by(|a, b| (*a - *b).length_sq() < 1e-6);
    if left.len() > 2 && (left[0] - *left.last().unwrap()).length_sq() < 1e-6 {
        left.pop();
    }
    left
}

fn build_right(steps: usize) -> Vec<Vec2> {
    let mut right = vec![vec2(16.98, 39.96)];
    cubic(
        vec2(16.98, 39.96),
        vec2(17.08, 29.74),
        vec2(17.04, 21.39),
        vec2(21.22, 16.31),
        steps,
        &mut right,
    );
    cubic(
        vec2(21.22, 16.31),
        vec2(23.38, 13.68),
        vec2(25.79, 12.45),
        vec2(29.7, 11.54),
        steps,
        &mut right,
    );
    right.push(vec2(38.67, 9.45));
    cubic(
        vec2(38.67, 9.45),
        vec2(39.17, 14.96),
        vec2(36.88, 17.45),
        vec2(32.81, 18.4),
        steps,
        &mut right,
    );
    cubic(
        vec2(32.81, 18.4),
        vec2(27.3, 19.69),
        vec2(25.14, 20.47),
        vec2(24.22, 25.46),
        steps,
        &mut right,
    );
    cubic(
        vec2(24.22, 25.46),
        vec2(23.33, 30.27),
        vec2(23.18, 35.19),
        vec2(23.01, 39.96),
        steps,
        &mut right,
    );
    right.dedup_by(|a, b| (*a - *b).length_sq() < 1e-6);
    if right.len() > 2 && (right[0] - *right.last().unwrap()).length_sq() < 1e-6 {
        right.pop();
    }
    right
}

fn geometry() -> &'static MarkGeometry {
    static CACHE: OnceLock<MarkGeometry> = OnceLock::new();
    CACHE.get_or_init(|| MarkGeometry {
        #[cfg(test)]
        left_wing: triangulate(build_left(16)),
        #[cfg(test)]
        right_axis: triangulate(build_right(16)),
        left_gpu: build_left(11),
        right_gpu: build_right(10),
    })
}

/// Render the pre-baked CNC satin-silver 3D Axis mark (`0.005ms` textured quads, zero lag!).
pub fn paint_mark(glass: &Arc<GlassRenderer>, p: &Painter, rect: Rect) {
    let g = geometry();
    let size = rect.width().min(rect.height());
    let origin = rect.center() - vec2(size, size) * 0.5;
    let clip = rect.expand(2.);
    for piece in 0..3 {
        glass.paint_logo_piece(
            p,
            clip,
            &g.left_gpu,
            &g.right_gpu,
            LogoPieceDraw {
                piece,
                origin,
                size,
                pivot_svg: vec2(20., 20.),
                scale: 1.,
                rot_z: 0.,
                yaw_3d: 0.,
                offset: Vec2::ZERO,
                alpha: 1.0,
                sheen: -1.0,
            },
        );
    }
}

fn ease_out_expo(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    if x >= 1. {
        1.
    } else {
        1. - 2_f32.powf(-9.5 * x)
    }
}

fn ease_out_quart(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    1. - (1. - x).powi(4)
}

fn ease_in_out_cubic(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    if x < 0.5 {
        4. * x * x * x
    } else {
        1. - (-2. * x + 2.).powi(3) * 0.5
    }
}

fn span(t: f32, start: f32, end: f32) -> f32 {
    ((t - start) / (end - start)).clamp(0., 1.)
}

/// Draw a silky precision hairline trim-path along a closed SVG polygon with a luminous leading tip.
fn paint_contour_trace(
    p: &Painter,
    pts_svg: &[Vec2],
    origin: Pos2,
    size: f32,
    progress: f32,
    alpha: f32,
) {
    if pts_svg.len() < 2 || progress <= 0.002 || alpha <= 0.002 {
        return;
    }
    let scale = size / 40.;
    let screen_pts: Vec<Pos2> = pts_svg
        .iter()
        .chain(std::iter::once(&pts_svg[0]))
        .map(|v| origin + *v * scale)
        .collect();
    let total_len: f32 = screen_pts
        .windows(2)
        .map(|w| w[0].distance(w[1]))
        .sum();
    if total_len <= 1. {
        return;
    }
    let target = total_len * progress.clamp(0., 1.);
    let mut drawn = Vec::with_capacity(screen_pts.len());
    drawn.push(screen_pts[0]);
    let mut acc = 0.;
    let mut tip = screen_pts[0];
    for w in screen_pts.windows(2) {
        let seg = w[0].distance(w[1]);
        if acc + seg >= target {
            let frac = if seg > 1e-4 { (target - acc) / seg } else { 0. };
            tip = w[0].lerp(w[1], frac);
            drawn.push(tip);
            break;
        }
        acc += seg;
        tip = w[1];
        drawn.push(tip);
    }
    if drawn.len() >= 2 {
        p.add(Shape::line(
            drawn,
            Stroke::new(
                1.5_f32,
                Color32::from_rgb(132, 146, 162).gamma_multiply(0.82 * alpha),
            ),
        ));
        if progress < 0.98 {
            p.circle_filled(
                tip,
                5.5,
                Color32::from_rgba_unmultiplied(13, 148, 136, (44. * alpha) as u8),
            );
            p.circle_filled(
                tip,
                2.2,
                Color32::from_rgba_unmultiplied(255, 255, 255, (235. * alpha) as u8),
            );
        }
    }
}

/// Minimal, refined Apple Keynote / visionOS 3D metallic logo reveal:
/// Precision contour trace -> effortless spatial 3D convergence -> liquid-chrome light sweep ->
/// pure standalone CNC satin-silver Axis logo.
pub struct Splash {
    started: Option<Instant>,
    frozen_time: Option<f32>,
    done: bool,
}

impl Splash {
    pub fn start(enabled: bool) -> Self {
        Self {
            started: enabled.then(Instant::now),
            frozen_time: None,
            done: !enabled,
        }
    }

    pub fn frozen_at(seconds: f32) -> Self {
        Self {
            started: None,
            frozen_time: Some(seconds),
            done: false,
        }
    }

    pub fn replay(&mut self) {
        self.started = Some(Instant::now());
        self.frozen_time = None;
        self.done = false;
    }

    pub fn is_active(&self) -> bool {
        !self.done
    }

    pub fn show(&mut self, ctx: &Context, glass: &Arc<GlassRenderer>, dark: bool) -> bool {
        if self.done {
            return false;
        }
        let elapsed = if let Some(t) = self.frozen_time {
            t
        } else {
            let start = *self.started.get_or_insert_with(Instant::now);
            let skip = ctx.input(|i| {
                i.pointer.any_click()
                    || i.key_pressed(Key::Escape)
                    || i.key_pressed(Key::Space)
                    || i.key_pressed(Key::Enter)
            });
            let t = start.elapsed().as_secs_f32();
            if skip || t >= SPLASH_TOTAL_SECS {
                self.done = true;
                ctx.request_repaint();
                return true;
            }
            ctx.request_repaint_after(Duration::from_millis(16));
            t
        };

        let exit_t = span(elapsed, 2.22, SPLASH_TOTAL_SECS);
        let master_alpha = 1. - ease_in_out_cubic(exit_t);
        let breath_scale = 1.0 + 0.022 * ease_in_out_cubic(exit_t);

        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("axis_brand_splash"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                let p = ui.painter_at(rect);
                let focus = rect.center() - vec2(0., 22.);

                // Pristine Apple studio backdrop (Luminous Pearl Light OR Deep Obsidian Dark)
                let bg = if dark { BRAND_BG_DARK } else { BRAND_BG_LIGHT };
                p.rect_filled(rect, 0., bg.gamma_multiply(master_alpha));

                // Volumetric studio halo behind the logo
                let mat_lift = ease_out_quart(span(elapsed, 0.35, 1.25));
                let glow_r = rect.height().min(rect.width()) * (0.30 + 0.14 * mat_lift) * breath_scale;
                let mut glow_mesh = Mesh::default();
                let center_col = if dark {
                    Color32::from_rgba_unmultiplied(
                        24,
                        78,
                        96,
                        ((0.28 + 0.20 * mat_lift) * master_alpha * 255.) as u8,
                    )
                } else {
                    Color32::from_rgba_unmultiplied(
                        224,
                        242,
                        246,
                        ((0.32 + 0.24 * mat_lift) * master_alpha * 255.) as u8,
                    )
                };
                let edge_col = Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), 0);
                glow_mesh.colored_vertex(focus, center_col);
                for i in 0..=64u32 {
                    let ang = i as f32 * TAU / 64.;
                    glow_mesh.colored_vertex(focus + vec2(ang.cos(), ang.sin()) * glow_r, edge_col);
                }
                for i in 1..=64u32 {
                    glow_mesh.add_triangle(0, i, i + 1);
                }
                p.add(Shape::mesh(glow_mesh));

                let logo_size = (rect.height() * 0.205).clamp(138., 190.) * breath_scale;
                let logo_origin = focus - vec2(logo_size, logo_size) * 0.5;
                let g = geometry();

                // === SYMBOLIC VERTICAL ALIGNMENT AXIS LINE (`중심축`) ===
                // Draws down the exact vertical center before unfolding into the Axis mark, then settles cleanly!
                let axis_in = ease_out_quart(span(elapsed, 0.0, 0.45));
                let axis_out = 1. - ease_in_out_cubic(span(elapsed, 0.72, 1.18));
                let axis_a = axis_in * axis_out * master_alpha;
                if axis_a > 0.005 {
                    let half_h = logo_size * 0.72 * axis_in;
                    let col = if dark {
                        Color32::from_rgba_unmultiplied(94, 234, 212, (115. * axis_a) as u8)
                    } else {
                        Color32::from_rgba_unmultiplied(13, 148, 136, (95. * axis_a) as u8)
                    };
                    p.line_segment(
                        [pos2(focus.x, focus.y - half_h), pos2(focus.x, focus.y + half_h)],
                        Stroke::new(1.2_f32, col),
                    );
                    p.circle_filled(focus, 2.4, col);
                }

                // === PHASE 1 (0.04..1.05s): Precision Hairline Contour Trace ===
                let trace_fade = (1. - ease_out_quart(span(elapsed, 0.68, 1.06))) * master_alpha;
                if trace_fade > 0.005 {
                    let p_right = ease_in_out_cubic(span(elapsed, 0.04, 0.68));
                    let p_left = ease_in_out_cubic(span(elapsed, 0.10, 0.72));
                    let p_orb = ease_in_out_cubic(span(elapsed, 0.18, 0.76));
                    paint_contour_trace(&p, &g.right_gpu, logo_origin, logo_size, p_right, trace_fade);
                    paint_contour_trace(&p, &g.left_gpu, logo_origin, logo_size, p_left, trace_fade);
                    if p_orb > 0.01 {
                        let orb_pts: Vec<Vec2> = (0..32)
                            .map(|k| {
                                let a = -std::f32::consts::FRAC_PI_2 + k as f32 * TAU / 32.;
                                vec2(20.0 + a.cos() * 4.94, 5.0 + a.sin() * 4.94)
                            })
                            .collect();
                        paint_contour_trace(&p, &orb_pts, logo_origin, logo_size, p_orb, trace_fade);
                    }
                }

                // === PHASE 2 & 3 (0.40..2.22s): Spatial 3D CNC Satin-Silver Convergence & Sheen Sweep ===
                let sheen = if (1.06..=1.84).contains(&elapsed) {
                    -0.25 + ease_in_out_cubic(span(elapsed, 1.06, 1.84)) * 1.65
                } else {
                    -1.0
                };

                let pieces: [(usize, Vec2, f32, f32, Vec2, f32); 3] = [
                    (1, vec2(23., 24.), 0.40, 1.24, vec2(12., 18.), -0.44),
                    (0, vec2(11., 16.), 0.48, 1.30, vec2(-18., 8.), 0.44),
                    (2, vec2(20., 5.), 0.56, 1.34, vec2(0., -16.), 0.26),
                ];

                for (piece_id, pivot_svg, t0, t1, off0, yaw0) in pieces {
                    let u = span(elapsed, t0, t1);
                    if u <= 0.001 {
                        continue;
                    }
                    let ease = ease_out_expo(u);
                    let rem = 1. - ease;
                    let alpha = ease_out_quart(span(elapsed, t0, t0 + 0.34)) * master_alpha;
                    let offset = off0 * rem;
                    let scale = 0.92 + 0.08 * ease;
                    let yaw_3d = yaw0 * rem;
                    let rot_z = if piece_id == 0 { -0.09 } else if piece_id == 1 { 0.06 } else { 0. } * rem;

                    let clip_box = Rect::from_center_size(
                        focus + offset,
                        vec2(logo_size * 1.35, logo_size * 1.35),
                    )
                    .intersect(rect);
                    glass.paint_logo_piece(
                        &p,
                        clip_box,
                        &g.left_gpu,
                        &g.right_gpu,
                        LogoPieceDraw {
                            piece: piece_id,
                            origin: logo_origin,
                            size: logo_size,
                            pivot_svg,
                            scale,
                            rot_z,
                            yaw_3d,
                            offset,
                            alpha,
                            sheen,
                        },
                    );
                }

                // === SYMBOLIC ARCHITECTURAL WORDMARK: [엑시스  |  A X I S] UNITED BY PRECISION BALANCE LINE ===
                let lock_u = ease_out_quart(span(elapsed, 0.96, 1.62));
                if lock_u > 0.01 {
                    let la = lock_u * master_alpha;
                    let lift = (1. - lock_u) * 10.;
                    let word_y = focus.y + logo_size * 0.5 + 34. + lift;
                    let line_y = word_y + 18.;

                    let primary = if dark {
                        Color32::from_rgba_unmultiplied(241, 245, 249, (240. * la) as u8)
                    } else {
                        Color32::from_rgba_unmultiplied(15, 23, 42, (235. * la) as u8)
                    };
                    let accent = if dark {
                        Color32::from_rgba_unmultiplied(45, 212, 191, (220. * la) as u8)
                    } else {
                        Color32::from_rgba_unmultiplied(13, 148, 136, (220. * la) as u8)
                    };
                    let sub_col = if dark {
                        Color32::from_rgba_unmultiplied(148, 163, 184, (205. * la) as u8)
                    } else {
                        Color32::from_rgba_unmultiplied(91, 107, 130, (205. * la) as u8)
                    };

                    // Vertical center axis tick uniting Korean "엑시스" (left) & English "A X I S" (right)
                    p.line_segment(
                        [pos2(focus.x, word_y - 9.5), pos2(focus.x, word_y + 9.5)],
                        Stroke::new(1.6_f32, accent),
                    );
                    p.text(
                        pos2(focus.x - 16., word_y),
                        Align2::RIGHT_CENTER,
                        "엑시스",
                        FontId::new(22.0, egui::FontFamily::Name("Bold".into())),
                        primary,
                    );
                    p.text(
                        pos2(focus.x + 16., word_y + 0.5),
                        Align2::LEFT_CENTER,
                        "A X I S",
                        FontId::new(15.5, egui::FontFamily::Name("Bold".into())),
                        accent,
                    );

                    // Sleek precision horizontal balance line drawing symmetrically outward from the center axis
                    let half_w = 104. * ease_out_expo(span(elapsed, 1.04, 1.66));
                    let rule_col = if dark {
                        Color32::from_rgba_unmultiplied(148, 163, 184, (118. * la) as u8)
                    } else {
                        Color32::from_rgba_unmultiplied(15, 23, 42, (64. * la) as u8)
                    };
                    p.line_segment(
                        [pos2(focus.x - half_w, line_y), pos2(focus.x + half_w, line_y)],
                        Stroke::new(1.1_f32, rule_col),
                    );
                    let teal_span = half_w * 0.28;
                    p.line_segment(
                        [pos2(focus.x - teal_span, line_y), pos2(focus.x + teal_span, line_y)],
                        Stroke::new(1.4_f32, accent.gamma_multiply(0.85)),
                    );
                    p.circle_filled(pos2(focus.x, line_y), 2.4, accent);

                    // Core value line below the balance rule
                    let val_u = ease_out_quart(span(elapsed, 1.18, 1.72));
                    if val_u > 0.01 {
                        p.text(
                            pos2(focus.x, line_y + 18.),
                            Align2::CENTER_CENTER,
                            "균형의 중심, 바른 자세의 축",
                            FontId::proportional(12.2),
                            sub_col.gamma_multiply(val_u),
                        );
                    }
                }

                if self.frozen_time.is_none() {
                    let hint_t = span(elapsed, 0.35, 0.78) * (1. - span(elapsed, 1.85, 2.20));
                    if hint_t > 0.01 {
                        p.text(
                            pos2(focus.x, rect.bottom() - 28.),
                            Align2::CENTER_CENTER,
                            "클릭하여 건너뛰기",
                            FontId::proportional(11.5),
                            BRAND_MUTE.gamma_multiply(0.55 * hint_t),
                        );
                    }
                }
            });

        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axis_mark_triangulation_preserves_exact_polygon_area() {
        let g = geometry();
        for poly in [&g.left_wing, &g.right_axis] {
            assert_eq!(poly.tris.len(), poly.outline.len() - 2);
            let expected = signed_area(&poly.outline).abs();
            let tri_sum: f32 = poly
                .tris
                .iter()
                .map(|&[a, b, c]| {
                    0.5 * cross(
                        poly.outline[b] - poly.outline[a],
                        poly.outline[c] - poly.outline[a],
                    )
                    .abs()
                })
                .sum();
            assert!(
                (expected - tri_sum).abs() < 0.05,
                "expected {expected}, got {tri_sum}"
            );
        }
        assert!(g.left_gpu.len() <= 64);
        assert!(g.right_gpu.len() <= 64);
    }
}
