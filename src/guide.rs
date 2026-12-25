//! Reference posture silhouette tracing for the main 3D stage and
//! 2x supersampled CPU 3D renderer for the Axis 3D Nudge desktop popup.
use crate::{
    graphics::{Camera, Model},
    pose::Pose,
};
use eframe::egui::{vec2, Color32, Painter, Pos2, Rect, Shape, Stroke};
use glam::Vec3 as V;
use std::{cell::RefCell, collections::BTreeMap};

/// Axis studio stage tints for the 3D Nudge popup preview (Light & Dark modes).
pub const POPUP_STAGE_BG: u32 = 0xedf4fc;
pub const POPUP_STAGE_BG_DARK: u32 = 0x101724;
pub const OUTLINE_BLUE: u32 = 0x2563eb;
pub const OUTLINE_BLUE_DARK: u32 = 0x60b2ff;
pub const ARROW_TEAL: u32 = 0x0d9488;
pub const ARROW_TEAL_DARK: u32 = 0x2dd4bf;
pub const DOT_CORAL: u32 = 0xf05252;

fn triangles(
    model: &Model,
    p: &Pose,
    c: &Camera,
    w: usize,
    h: usize,
    mask_only: bool,
    stage_bg: u32,
    dark: bool,
) -> Vec<u32> {
    let mut verts = model.vertices(p, c);
    for v in &mut verts {
        v[0] = (v[0] + 1.) * w as f32 * 0.5;
        v[1] = (1. - v[1]) * h as f32 * 0.5;
    }
    let mut z = if mask_only {
        Vec::new()
    } else {
        vec![f32::INFINITY; w * h]
    };
    let mut img = vec![stage_bg; w * h];
    let count = if p.neck.is_some() {
        model.indices.len()
    } else {
        model.body_count
    };
    for t in model.indices[..count].as_chunks::<3>().0 {
        let [a, b, c] = t.map(|n| verts[n as usize]);
        if a[7].max(b[7]).max(c[7]) < 0.2 {
            continue;
        }
        let (u, v, s, r) = (b[0] - a[0], b[1] - a[1], c[0] - a[0], c[1] - a[1]);
        let det = u * r - v * s;
        if det.abs() < 0.0001 {
            continue;
        }
        let left = a[0].min(b[0]).min(c[0]).max(0.) as usize;
        let top = a[1].min(b[1]).min(c[1]).max(0.) as usize;
        let right = (a[0].max(b[0]).max(c[0]).ceil().max(0.) as usize).min(w);
        let bottom = (a[1].max(b[1]).max(c[1]).ceil().max(0.) as usize).min(h);
        for y in top..bottom {
            for x in left..right {
                let (dx, dy) = (x as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]);
                let j = (dx * r - dy * s) / det;
                let k = (dy * u - dx * v) / det;
                if j < 0. || k < 0. || j + k > 1. {
                    continue;
                }
                let mix = |i: usize| a[i] * (1. - j - k) + b[i] * j + c[i] * k;
                let n = y * w + x;
                if mask_only {
                    if mix(7) >= 0.24 {
                        img[n] = 0;
                    }
                    continue;
                }
                let depth = mix(2);
                if depth >= z[n] || mix(7) < 0.24 {
                    continue;
                }
                z[n] = depth;
                let key = (mix(5) * 0.64 + mix(4) * 0.85 - mix(3) * 0.58).clamp(-1., 1.);
                let t_light = ((key + 0.86) / 1.84).clamp(0., 1.);
                let smooth_l = t_light * t_light * (3. - 2. * t_light);
                let rim = (1. - mix(5).abs()).clamp(0., 1.).powi(2);
                let heat = mix(6).clamp(0., 1.);
                let (sr, sg, sb) = if dark {
                    (
                        (64. + 158. * smooth_l + 30. * rim).min(255.),
                        (78. + 154. * smooth_l + 68. * rim).min(255.),
                        (104. + 144. * smooth_l + 84. * rim).min(255.),
                    )
                } else {
                    (
                        (122. + 130. * smooth_l + 15. * rim).min(255.),
                        (140. + 114. * smooth_l + 24. * rim).min(255.),
                        (158. + 97. * smooth_l + 26. * rim).min(255.),
                    )
                };
                let wr = (242. * (0.9 + 0.1 * key)).clamp(0., 255.);
                let wg = (78. * (0.9 + 0.1 * key)).clamp(0., 255.);
                let wb = (54. * (0.9 + 0.1 * key)).clamp(0., 255.);
                let cr = (sr * (1. - heat) + wr * heat) as u32;
                let cg = (sg * (1. - heat) + wg * heat) as u32;
                let cb = (sb * (1. - heat) + wb * heat) as u32;
                img[n] = (cr << 16) | (cg << 8) | cb;
            }
        }
    }
    img
}

pub fn reference_pose(current: &Pose) -> Pose {
    Pose {
        neck: current.neck.map(|v| V::Y * v.length()),
        trunk: current.trunk.map(|v| V::Y * v.length()),
        shoulders: V::X,
        eyes: V::X,
        pitch: Some(0.),
        ..Default::default()
    }
}

/// 2x supersampled CPU 3D mannequin render for the Axis 3D Nudge popup (Light & Dark modes).
pub fn render_nudge(
    model: &Model,
    pose: &Pose,
    channel: usize,
    w: usize,
    h: usize,
    mirror: bool,
    dark: bool,
) -> Vec<u32> {
    let stage_bg = if dark { POPUP_STAGE_BG_DARK } else { POPUP_STAGE_BG };
    let outline_col = if dark { OUTLINE_BLUE_DARK } else { OUTLINE_BLUE };
    let arrow_col = if dark { ARROW_TEAL_DARK } else { ARROW_TEAL };
    let sw = w * 2;
    let sh = h * 2;
    let mut current = pose.clone();
    if channel == 6 && current.ear_roll.is_some() && current.neck.is_none() {
        current.neck = Some(V::Y * 0.2);
    }
    if channel != 2 && channel != 5 {
        current.trunk = None;
    }
    let base = reference_pose(&current);
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(sw as f32, sh as f32));
    let yaw = if channel >= 3 { 0. } else { 78. };
    let mut cam = Camera::new(rect, yaw, 4., &base);
    cam.for_guide(current.trunk.is_some());
    let mut img = triangles(model, &current, &cam, sw, sh, false, stage_bg, dark);
    let reference = triangles(model, &base, &cam, sw, sh, true, stage_bg, dark);
    let radius = (sh / 84).max(2);
    for y in radius..sh - radius {
        for x in radius..sw - radius {
            let i = y * sw + x;
            if reference[i] != stage_bg
                && [i - radius, i + radius, i - sw * radius, i + sw * radius]
                    .iter()
                    .any(|&n| reference[n] == stage_bg)
            {
                img[i] = outline_col;
            }
        }
    }

    let point = |p: &Pose| match channel {
        1 => Some(p.neck? + crate::pose::head_rotation(p.eyes, p.pitch.unwrap_or(0.)) * V::Z * 0.1),
        2 => Some(-p.trunk?),
        5 => Some(-p.trunk? * 0.72),
        3 => Some(-p.shoulders * 0.18),
        4 => p.neck,
        6 => Some(p.neck? + p.eyes * 0.09),
        _ => p.neck,
    };

    if let (Some(from), Some(to)) = (point(&current), point(&base)) {
        let start = cam.screen(from);
        let d = cam.screen(to) - start;
        for dx in -8i32..=8 {
            for dy in -8i32..=8 {
                let (x, y) = (start.x as i32 + dx, start.y as i32 + dy);
                if (24..=64).contains(&(dx * dx + dy * dy))
                    && (0..sw as i32).contains(&x)
                    && (0..sh as i32).contains(&y)
                {
                    img[y as usize * sw + x as usize] = DOT_CORAL;
                }
            }
        }
        if d.length() > 0.25 || channel == 6 {
            let length = d.length().clamp(28., sh as f32 * 0.24);
            let mut tip = start + d.normalized() * length;
            let mut stem = d.normalized() * 11.;
            let mut draw_seg = |a: Pos2, b: Pos2| {
                let steps = ((b - a).length() * 2.) as usize + 1;
                for i in 0..=steps {
                    let pt = a.lerp(b, i as f32 / steps as f32);
                    for py in pt.y as i32 - 2..=pt.y as i32 + 2 {
                        for px in pt.x as i32 - 2..=pt.x as i32 + 2 {
                            if (0..sw as i32).contains(&px) && (0..sh as i32).contains(&py) {
                                img[py as usize * sw + px as usize] = arrow_col;
                            }
                        }
                    }
                }
            };
            if channel == 6 {
                if let Some(neck) = current.neck {
                    let turn = current.ear_roll.unwrap_or(0.);
                    if turn.abs() >= 0.25 {
                        let center = cam.screen(neck);
                        let rad = sh as f32 * 0.205;
                        let angle = turn.to_radians().abs().clamp(0.68, 1.25) * turn.signum();
                        let arc =
                            |t: f32| center + vec2((angle * t).sin(), -(angle * t).cos()) * rad;
                        for j in 0..22 {
                            draw_seg(arc(-(j as f32) / 22.), arc(-(j as f32 + 1.) / 22.));
                        }
                        tip = arc(0.);
                        stem = (tip - arc(-0.1)).normalized() * 12.;
                    }
                }
            } else {
                draw_seg(start, tip);
            }
            for k in [-0.7, 0.7] {
                draw_seg(tip, tip - stem + vec2(-stem.y, stem.x) * k);
            }
        }
    }

    let mut reduced = Vec::with_capacity(w * h);
    for y in (0..sh).step_by(2) {
        for x in (0..sw).step_by(2) {
            let i = y * sw + x;
            let set = [img[i], img[i + 1], img[i + sw], img[i + sw + 1]];
            let avg = |k: u32| ((set.iter().map(|v| (v >> k) & 255).sum::<u32>() + 2) / 4) << k;
            reduced.push(avg(16) | avg(8) | avg(0));
        }
    }
    if mirror {
        for row in reduced.chunks_exact_mut(w) {
            row.reverse();
        }
    }
    reduced
}

// Marching-squares boundary tracer with Laplacian smoothing for clean baseline contours.
fn trace(img: &[u32], w: usize, h: usize, r: Rect) -> Vec<Vec<Pos2>> {
    let mut link = BTreeMap::<usize, Vec<usize>>::new();
    for y in 0..h - 1 {
        for x in 0..w - 1 {
            let i = y * w + x;
            let inside = [i, i + 1, i + w + 1, i + w].map(|q| img[q] != POPUP_STAGE_BG);
            if inside == [inside[0]; 4] {
                continue;
            }
            let edges = [2 * i, 2 * i + 3, 2 * (i + w), 2 * i + 1];
            let mut pending = None;
            for j in 0..4 {
                if inside[j] == inside[(j + 1) % 4] {
                    continue;
                }
                let b = edges[j];
                if let Some(a) = pending.take() {
                    link.entry(a).or_default().push(b);
                    link.entry(b).or_default().push(a);
                } else {
                    pending = Some(b);
                }
            }
        }
    }
    let mut ends: Vec<usize> = link
        .iter()
        .filter_map(|(&i, v)| (v.len() == 1).then_some(i))
        .collect();
    let step = r.size() / vec2(w as f32, h as f32);
    let mut paths = Vec::new();
    while let Some((&first, _)) = link.first_key_value() {
        let mut k = ends.pop().unwrap_or(first);
        let mut pts = Vec::new();
        while let Some(neighbors) = link.remove(&k) {
            let i = k / 2;
            let offset = if k % 2 == 0 {
                vec2(1., 0.5)
            } else {
                vec2(0.5, 1.)
            };
            pts.push(r.min + step * (vec2((i % w) as f32, (i / w) as f32) + offset));
            if let Some(next) = neighbors.into_iter().find(|t| link.contains_key(t)) {
                k = next;
            } else {
                break;
            }
        }
        let n = pts.len();
        if n < 6 {
            continue;
        }
        let closed = pts[0].distance(pts[n - 1]) <= step.length() * 1.2;
        let mut tmp = pts.clone();
        for _ in 0..5 {
            for i in 0..n {
                if !closed && (i == 0 || i + 1 == n) {
                    continue;
                }
                tmp[i] = pts[i].lerp(pts[(i + n - 1) % n].lerp(pts[(i + 1) % n], 0.5), 0.54);
            }
            std::mem::swap(&mut pts, &mut tmp);
        }
        if closed {
            pts.push(pts[0]);
        }
        paths.push(pts);
    }
    paths
}

type OutlineCache = Vec<(Vec<i32>, Vec<Vec<Pos2>>)>;
thread_local! {
    static OUTLINES: RefCell<OutlineCache> = const { RefCell::new(Vec::new()) };
}

/// Draw the smooth baseline posture silhouette (cobalt in light mode, glowing sky-cyan in dark mode!).
pub fn outline(model: &Model, pose: &Pose, cam: &Camera, painter: &Painter, moving: bool, dark: bool) {
    let r = cam.rect;
    if r.width() < 10. || r.height() < 10. {
        return;
    }
    let base = reference_pose(pose);
    let scale = painter.ctx().pixels_per_point();
    let h = (r.height() * scale * 0.72).clamp(132., if moving { 164. } else { 360. }) as usize;
    let w = (h as f32 * r.aspect_ratio()).clamp(90., if moving { 256. } else { 540. }) as usize;
    let mut key = vec![
        w as i32,
        h as i32,
        base.neck.is_some() as i32,
        base.trunk.is_some() as i32,
    ];
    for pt in [
        r.min,
        r.max,
        cam.screen(V::ZERO),
        cam.screen(V::X),
        cam.screen(V::Z),
        cam.screen(base.neck.unwrap_or_default()),
        cam.screen(-base.trunk.unwrap_or_default()),
    ] {
        key.extend([pt.x.round() as i32, pt.y.round() as i32]);
    }
    OUTLINES.with(|cell| {
        let mut cache = cell.borrow_mut();
        let idx = if let Some(i) = cache.iter().position(|q| q.0 == key) {
            i
        } else {
            if cache.len() >= 8 {
                cache.remove(0);
            }
            cache.push((
                key,
                trace(&triangles(model, &base, cam, w, h, true, POPUP_STAGE_BG, false), w, h, r),
            ));
            cache.len() - 1
        };
        let col = if dark {
            Color32::from_rgba_unmultiplied(96, 178, 255, 205)
        } else {
            Color32::from_rgba_unmultiplied(38, 105, 184, 185)
        };
        for path in &cache[idx].1 {
            painter.add(Shape::line(path.clone(), Stroke::new(1.85_f32, col)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nudge_render_contains_baseline_and_mannequin() {
        let model = Model::new();
        let list = crate::examples();
        let img = render_nudge(
            &model,
            &Pose::make(&list[1].1, None, false, 0.),
            0,
            240,
            132,
            false,
            false,
        );
        assert_eq!(img.len(), 240 * 132);
        assert!(img.iter().filter(|&&v| v != POPUP_STAGE_BG).count() > 500);
    }

    #[test]
    fn mask_only_matches_shaded_coverage() {
        let model = Model::new();
        let body = Pose::make(&crate::examples()[1].1, None, false, 0.);
        let r = Rect::from_min_size(Pos2::ZERO, vec2(260., 220.));
        let cam = Camera::new(r, 63., 7., &body);
        let shaded = triangles(&model, &body, &cam, 260, 220, false, POPUP_STAGE_BG, false);
        let mask = triangles(&model, &body, &cam, 260, 220, true, POPUP_STAGE_BG, false);
        assert!(mask.iter().any(|&c| c != POPUP_STAGE_BG));
        assert!(shaded
            .iter()
            .zip(&mask)
            .all(|(&a, &b)| (a == POPUP_STAGE_BG) == (b == POPUP_STAGE_BG)));
    }
}
