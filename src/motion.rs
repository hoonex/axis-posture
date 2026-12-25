//! Display-only 3D camera orbit, zoom, and exponential pose smoothing.
//! Never alters raw measurement angles, history samples, or sustained-deviation timers.
use crate::pose::Pose;
use eframe::egui::{Context, CursorIcon, Id, Rect, Sense, Ui, Vec2};
use std::time::{Duration, Instant};

fn step(dt: f32, tau: f32) -> f32 {
    1. - (-dt.max(0.) / tau).exp()
}

pub fn nearest(yaw: f32, preset: f32) -> f32 {
    preset + 360. * ((yaw - preset) / 360.).round()
}

fn rotate(yaw: &mut f32, tilt: &mut f32, d: Vec2, mirror: bool) {
    *yaw += d.x * if mirror { -0.55 } else { 0.55 };
    *tilt = (*tilt + d.y * 0.36).clamp(-26., 35.);
}

pub struct View {
    pub yaw: f32,
    pub target: f32,
    pub tilt: f32,
    pub elevation: f32,
    pub dragging: bool,
    pub zoom: f32,
    pub pan: Vec2,
}

impl View {
    pub fn new(yaw: f32, tilt: f32) -> Self {
        Self {
            yaw,
            target: yaw,
            tilt,
            elevation: tilt,
            dragging: false,
            zoom: 1.,
            pan: Vec2::ZERO,
        }
    }

    pub fn moving(&self) -> bool {
        self.dragging || self.yaw != self.target || self.tilt != self.elevation
    }

    pub fn set(&mut self, yaw: f32, tilt: f32) {
        self.target = nearest(self.yaw, yaw);
        self.elevation = tilt;
    }

    pub fn reset_view(&mut self, yaw: f32, tilt: f32) {
        self.set(yaw, tilt);
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
    }

    pub fn snap(&mut self, yaw: f32, tilt: f32) {
        self.yaw = yaw;
        self.target = yaw;
        self.tilt = tilt;
        self.elevation = tilt;
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
    }

    pub fn selected(&self, angles: &[f32]) -> usize {
        angles
            .iter()
            .position(|a| (self.target - nearest(self.target, *a)).abs() < 0.5)
            .unwrap_or(angles.len())
    }
}

pub fn orbit(
    ui: &mut Ui,
    r: Rect,
    id: Id,
    view: &mut View,
    mirror: bool,
    quiet: bool,
    reset_yaw: f32,
    reset_tilt: f32,
    allow_zoom: bool,
    comparison: bool,
) {
    if allow_zoom {
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let zoom_delta = ui.input(|i| i.smooth_scroll_delta.y);
        if let Some(at) = pointer
            .filter(|p| r.contains(*p))
            .filter(|_| zoom_delta != 0.)
        {
            let old = view.zoom;
            view.zoom = (old * (zoom_delta * 0.0032).exp()).clamp(1., 2.4);
            let focus = if comparison {
                eframe::egui::pos2(
                    if at.x < r.center().x {
                        r.left() + r.width() * 0.25
                    } else {
                        r.right() - r.width() * 0.25
                    },
                    r.center().y + 15.5,
                )
            } else {
                r.center()
            };
            let mut relative = at - focus;
            if mirror {
                relative.x = -relative.x;
            }
            let ratio = view.zoom / old;
            view.pan = if (view.zoom - 1.).abs() < 0.005 {
                view.zoom = 1.;
                Vec2::ZERO
            } else {
                view.pan * ratio + relative * (1. - ratio)
            };
        }
    }

    let hit = ui.interact(r, id, Sense::click_and_drag());
    let held = hit.dragged_by(eframe::egui::PointerButton::Primary);
    if hit.double_clicked_by(eframe::egui::PointerButton::Primary) {
        view.reset_view(reset_yaw, reset_tilt);
    } else if held {
        let delta = hit.drag_delta();
        if delta != Vec2::ZERO {
            if !view.dragging {
                view.target = view.yaw;
                view.elevation = view.tilt;
            }
            rotate(&mut view.target, &mut view.elevation, delta, mirror);
        }
    }
    view.dragging = held;
    hit.on_hover_cursor(CursorIcon::Grab)
        .on_hover_and_drag_cursor(if held {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        });

    let dt = ui.input(|i| i.stable_dt.clamp(0.001, 0.065));
    let k = if quiet {
        1.
    } else {
        step(dt, if held { 0.012 } else { 0.053 })
    };
    view.yaw += (view.target - view.yaw) * k;
    view.tilt += (view.elevation - view.tilt) * k;
    if (view.yaw - view.target).abs() + (view.tilt - view.elevation).abs() < 0.06 {
        view.yaw = view.target;
        view.tilt = view.elevation;
    } else {
        ui.ctx().request_repaint();
    }
}

#[derive(Default)]
pub struct Follow(Option<(Instant, Pose)>);

impl Follow {
    pub fn clear(&mut self) {
        self.0 = None;
    }

    pub fn draw(&mut self, ctx: &Context, raw: &Pose, eco: bool) -> Pose {
        let now = Instant::now();
        let (next, active) = match self.0.as_ref() {
            Some((at, prev)) if now.duration_since(*at) < Duration::from_millis(300) => {
                smooth(prev, raw, now.duration_since(*at).as_secs_f32())
            }
            _ => (raw.clone(), false),
        };
        if active {
            ctx.request_repaint_after(Duration::from_millis(if eco { 33 } else { 16 }));
        }
        self.0 = Some((now, next.clone()));
        next
    }
}

fn smooth(prev: &Pose, raw: &Pose, dt: f32) -> (Pose, bool) {
    let mut p = raw.clone();
    if prev.neck.is_some() != raw.neck.is_some()
        || prev.trunk.is_some() != raw.trunk.is_some()
        || (raw.neck.is_none() && raw.trunk.is_none())
    {
        return (p, false);
    }
    let k = step(dt, 0.054);
    let mut moving = false;
    let mut vector = |a: glam::Vec3, b: glam::Vec3, eps: f32| {
        let delta = b - a;
        if delta.length_squared() * (1. - k).powi(2) < eps * eps {
            b
        } else {
            moving = true;
            a + delta * k
        }
    };
    if let (Some(a), Some(b)) = (prev.neck, raw.neck) {
        p.neck = Some(vector(a, b, 0.00042));
    }
    if let (Some(a), Some(b)) = (prev.trunk, raw.trunk) {
        p.trunk = Some(vector(a, b, 0.00055));
    }
    p.eyes = vector(prev.eyes, raw.eyes, 0.002).normalize_or(raw.eyes);
    p.shoulders = vector(prev.shoulders, raw.shoulders, 0.002).normalize_or(raw.shoulders);
    for (i, v) in p.pins.iter_mut().enumerate() {
        if let (Some(a), Some(b)) = (prev.pins[i], *v) {
            *v = Some(vector(a, b, 0.0005));
        }
    }
    if let (Some(a), Some(b)) = (prev.load, p.load.as_mut()) {
        b.upper = vector(a.upper, b.upper, 0.0005);
        b.lower = vector(a.lower, b.lower, 0.0005);
    }
    if let (Some(a), Some(b)) = (prev.pitch, p.pitch) {
        if (b - a).abs() * (1. - k) > 0.1 {
            p.pitch = Some(a + (b - a) * k);
            moving = true;
        }
    }
    (p, moving)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::Camera;
    use eframe::egui::{pos2, vec2};
    use glam::Vec3 as V;

    #[test]
    fn projected_nose_follows_cursor_in_both_mirror_modes() {
        for mirror in [false, true] {
            let r = Rect::from_min_size(pos2(0., 0.), vec2(600., 480.));
            let at = |x, y| {
                Camera::new(r, x, y, &Pose::default())
                    .mirrored(mirror)
                    .screen(V::Z * 0.1)
            };
            for dir in [1., -1.] {
                let (mut x, mut y) = (0., 0.);
                rotate(&mut x, &mut y, vec2(dir * 16., dir * 12.), mirror);
                let d = at(x, y) - at(0., 0.);
                assert!(dir * d.x > 0. && dir * d.y > 0.);
            }
        }
    }

    #[test]
    fn display_never_fills_in_lost_measurements() {
        let old = Pose {
            neck: Some(V::Y * 0.2),
            trunk: Some(V::Y * 0.5),
            ..Default::default()
        };
        let mut new = old.clone();
        new.trunk = None;
        assert!(smooth(&old, &new, 0.03).0.trunk.is_none());
        let mut b = new.clone();
        b.neck = Some(V::new(0.1, 0.2, 0.));
        b.pitch = Some(15.);
        let (shown, moving) = smooth(&new, &b, 0.03);
        assert!(moving && shown.neck.unwrap().x > 0. && shown.neck.unwrap().x < 0.1);
        assert!(shown.trunk.is_none());
        assert_eq!(shown.pitch, Some(15.));
        assert!(!smooth(&b, &b, 0.03).1);
    }

    #[test]
    fn shortest_angle_preset() {
        assert_eq!(nearest(355., 0.), 360.);
        assert_eq!(nearest(-265., 90.), -270.);
    }
}
