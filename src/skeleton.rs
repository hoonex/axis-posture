//! Illustrative linked spine in the same shoulder-relative frame as the skin.
//! Positions and sizes below are model proportions, not inferred joint angles.
use super::*;
use glam::Mat3;
use std::sync::OnceLock;

#[derive(Clone, Copy)]
struct Knot {
    u: f32,
    p: V,
}
pub struct Chain {
    points: Vec<Knot>,
    shoulder: V,
    head: V,
    pub trunk: bool,
    pub neck: bool,
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
impl Chain {
    pub fn new(p: &Pose) -> Self {
        let trunk = p.trunk.unwrap_or(V::Y * 0.5);
        let spine = Spine::new(trunk);
        let rotation = head_rotation(p.eyes, p.pitch.unwrap_or_default());
        let neck = p.neck.unwrap_or(V::Y * 0.20);
        let mut points = Vec::new();
        // The sacrum stays seated. The lumbar and thoracic offsets provide
        // an illustrative resting S curve in each bent torso cross-section.
        for (u, z) in [
            (0.0, -0.045),
            (0.070, -0.023),
            (0.150, -0.003),
            (0.222, -0.010),
            (0.330, -0.032),
            (0.420, -0.034),
            (0.507, -0.022),
        ] {
            points.push(Knot {
                u,
                p: spine.transform(V::new(0., u - 0.50, z)),
            });
        }
        // Blend from the last thoracic attachment to the base of the head.
        // A shared tangent at the junction avoids independent swivelling.
        if p.neck.is_some() {
            let a = points.last().unwrap().p;
            let b = neck + rotation * V::new(0., -0.035, -0.008);
            let tip = if p.pitch.is_some() {
                rotation * V::Y
            } else {
                neck.normalize_or(V::Y)
            };
            let root = (a - points[5].p).normalize_or(V::Y);
            let span = a.distance(b);
            for t in [0.33_f32, 0.70, 1.] {
                let s = 1. - t;
                let center = a.lerp(b, t * t * (3. - 2. * t))
                    + (root * (s * s * t) - tip * (s * t * t)) * span;
                points.push(Knot {
                    u: 0.507 + t * 0.16,
                    p: center,
                });
            }
        }
        Self {
            points,
            shoulder: p.shoulders,
            head: p.eyes,
            trunk: p.trunk.is_some(),
            neck: p.neck.is_some(),
        }
    }
    pub fn at(&self, u: f32) -> V {
        let len = self.points.len();
        let i = self.points.partition_point(|a| a.u < u).clamp(1, len - 1);
        let [a, b, c, d] = [
            self.points[i.saturating_sub(2)],
            self.points[i - 1],
            self.points[i],
            self.points[(i + 1).min(len - 1)],
        ];
        let h = c.u - b.u;
        let t = ((u - b.u) / h).clamp(0., 1.);
        let s = 1. - t;
        b.p.lerp(c.p, t * t * (3. - 2. * t)) + (c.p - a.p) * (s * s * t * h / (c.u - a.u))
            - (d.p - b.p) * (s * t * t * h / (d.u - b.u))
    }
    fn frame(&self, u: f32) -> Quat {
        let up = (self.at(u + 0.001) - self.at(u - 0.001)).normalize_or(V::Y);
        let right = V::X
            .lerp(self.shoulder, smooth(u, 0.065, 0.51))
            .lerp(self.head, smooth(u, 0.51, 0.667));
        let front = right.cross(up).normalize_or(V::Z);
        let x = up.cross(front).normalize_or(V::X);
        Quat::from_mat3(&Mat3::from_cols(x, up, x.cross(up))).normalize()
    }
    pub fn segments(&self) -> Vec<(u8, f32, f32)> {
        let mut out = Vec::new();
        for (kind, n, start, end) in [
            (3, 5, 0.070, 0.218),
            (2, 12, 0.218, 0.507),
            (1, 7, 0.507, 0.667),
        ] {
            if (kind == 1 && !self.neck) || (kind != 1 && !self.trunk) {
                continue;
            }
            // Evenly distribute each connected group by arc length.
            let mut length = [0_f32; 49];
            let mut prev = self.at(start);
            for i in 1..=48 {
                let v = self.at(mix(start, end, i as f32 / 48.));
                length[i] = length[i - 1] + prev.distance(v);
                prev = v
            }
            let spacing = length[48] / n as f32;
            for i in 0..n {
                let distance = (i as f32 + 0.5) * spacing;
                let j = length.partition_point(|v| *v < distance).clamp(1, 48);
                let local = (distance - length[j - 1]) / (length[j] - length[j - 1]).max(1e-7);
                out.push((
                    kind,
                    mix(start, end, (j as f32 - 1. + local) / 48.),
                    spacing,
                ));
            }
        }
        out
    }
}

#[derive(Default)]
pub struct Bones {
    pub vertices: Vec<[f32; 8]>,
    pub indices: Vec<u32>,
}
struct Shape {
    v: Vec<(V, V)>,
    idx: Vec<u32>,
}
fn sphere(block: bool) -> &'static Shape {
    static ROUNDED: OnceLock<Shape> = OnceLock::new();
    static BODY: OnceLock<Shape> = OnceLock::new();
    let cache = if block { &BODY } else { &ROUNDED };
    cache.get_or_init(|| {
        let mut v = vec![];
        let mut idx = vec![];
        let pow = |x: f32, e: f32| x.signum() * x.abs().powf(e);
        let e = if block { 0.49 } else { 1. };
        for j in 0..=10 {
            let (a, b) = (std::f32::consts::PI * (j as f32 / 10. - 0.5)).sin_cos();
            for i in 0..16 {
                let (s, c) = (i as f32 * std::f32::consts::TAU / 16.).sin_cos();
                let shape = |e| V::new(s * pow(b.max(0.), e), pow(a, e), c * pow(b.max(0.), e));
                v.push((shape(e), shape(2. - e)));
                if j > 0 {
                    let k = j * 16 + i;
                    let l = j * 16 + (i + 1) % 16;
                    idx.extend([k - 16, l - 16, k, k, l - 16, l])
                }
            }
        }
        Shape { v, idx }
    })
}
impl Bones {
    fn wing(&mut self, cam: &Camera, anchor: V, side: f32) {
        // Taper from the rim of the pelvis toward the hip joint, with a
        // concave inner surface and raised outer crest.
        let shape = sphere(false);
        let base = self.vertices.len() as u32;
        let project = |v: V| {
            let t = v.y * 0.5 + 0.5;
            let z = v.z * (0.045 + 0.031 * t) - 0.014;
            let x = 0.067 + 0.027 * t + v.z * 0.034 - 0.019 * v.z * v.z + v.x * (0.020 - 0.009 * t);
            anchor
                + V::new(
                    side * x,
                    0.003 + 0.092 * t - 0.022 * v.z * v.z - 0.014 * v.z,
                    z,
                )
        };
        for &(v, _) in &shape.v {
            let [x, y, z] = cam.clip(cam.view(project(v)));
            let dx = project(v + V::X * 0.01) - project(v);
            let dy = project(v + V::Y * 0.01) - project(v);
            let dz = project(v + V::Z * 0.01) - project(v);
            let n =
                (cam.rot * (dy.cross(dz) * v.x + dz.cross(dx) * v.y + dx.cross(dy) * v.z) * side)
                    .normalize_or(V::Y);
            self.vertices.push([x, y, z, n.x, n.y, n.z, -4., 1.]);
        }
        self.indices.extend(shape.idx.iter().map(|i| i + base));
    }
    fn part(&mut self, cam: &Camera, center: V, rot: Quat, radii: V, kind: u8, block: bool) {
        let shape = sphere(block);
        let base = self.vertices.len() as u32;
        let rot = cam.rot * rot;
        let center = cam.view(center);
        for &(v, n) in &shape.v {
            let [x, y, z] = cam.clip(center + rot * (radii * v));
            let normal = (rot * (n / radii)).normalize_or(V::Y);
            self.vertices
                .push([x, y, z, normal.x, normal.y, normal.z, -(kind as f32), 1.]);
        }
        self.indices.extend(shape.idx.iter().map(|i| i + base));
    }
    pub fn build(p: &Pose, cam: &Camera, chain: &Chain) -> Self {
        let mut mesh = Self::default();
        let mut prev = None;
        for (kind, u, spacing) in chain.segments() {
            let center = chain.at(u);
            let frame = chain.frame(u);
            let w = match kind {
                1 => 0.016,
                2 => 0.019 + (0.507 - u) * 0.025,
                _ => 0.029,
            };
            let h = (spacing * 0.39).clamp(0.004, 0.016);
            if let Some(last) = prev {
                if u < 0.64 {
                    let mid = (last + u) * 0.5;
                    mesh.part(
                        cam,
                        chain.at(mid),
                        chain.frame(mid),
                        V::new(w * 0.86, h * 0.52, 0.65 * w),
                        5,
                        true,
                    );
                }
            }
            prev = Some(u);
            // Vertebral body, connected posterior arch and paired processes.
            mesh.part(cam, center, frame, V::new(w, h, w * 0.77), kind, true);
            mesh.part(
                cam,
                center - frame * V::Z * w,
                frame,
                V::new(0.75 * w, h * 0.68, 0.62 * w),
                kind,
                false,
            );
            for side in [-1., 1.] {
                mesh.part(
                    cam,
                    center + frame * V::new(side * w, 0., -w * 0.83),
                    frame * Quat::from_rotation_y(side * 0.28),
                    V::new(0.63 * w, h * 0.49, 0.28 * w),
                    kind,
                    false,
                );
            }
            mesh.part(
                cam,
                center + frame * V::new(0., -0.32 * h, -w * 1.44),
                frame * Quat::from_rotation_x(-0.26),
                V::new(0.20 * w, 0.48 * h, 0.59 * w),
                kind,
                false,
            );
        }
        if let Some(trunk) = p.trunk {
            let anchor = -trunk;
            // Sacrum taper and paired iliac wings in the fixed pelvic frame.
            for i in 0..5 {
                let t = i as f32 / 4.;
                mesh.part(
                    cam,
                    anchor + V::new(0., 0.062 - 0.058 * t, -0.034 - 0.020 * t),
                    Quat::from_rotation_x(0.27),
                    V::new(0.046 - 0.029 * t, 0.013, 0.023 - 0.010 * t),
                    4,
                    true,
                );
            }
            for side in [-1., 1.] {
                mesh.wing(cam, anchor, side);
                mesh.part(
                    cam,
                    anchor + V::new(side * 0.060, 0.024, -0.011),
                    Quat::from_rotation_y(-side * 0.45),
                    V::new(0.023, 0.032, 0.039),
                    4,
                    false,
                );
                mesh.part(
                    cam,
                    anchor + V::new(side * 0.037, 0.006, 0.033),
                    Quat::from_rotation_y(side * 0.56),
                    V::new(0.049, 0.010, 0.013),
                    4,
                    false,
                );
                mesh.part(
                    cam,
                    anchor + V::new(side * 0.046, -0.005, 0.005),
                    Quat::from_rotation_y(side * 0.86),
                    V::new(0.038, 0.010, 0.012),
                    4,
                    false,
                );
            }
        }
        mesh
    }
}
