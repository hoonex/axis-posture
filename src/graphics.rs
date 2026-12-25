use crate::pose::{head_rotation, lever_gain, Pose};
use base64::{engine::general_purpose::STANDARD, Engine};
use eframe::{
    egui::{self, vec2, Pos2, Rect},
    egui_glow,
    glow::{self, HasContext},
};
use glam::{Quat, Vec3 as V};
use std::sync::Arc;
#[path = "skeleton.rs"]
pub mod skeleton;

#[derive(Clone)]
pub struct Camera {
    pub rect: Rect,
    rot: Quat,
    scale: f32,
    origin: V,
    offset: f32,
    mirror: bool,
    pan: egui::Vec2,
}
impl Camera {
    pub fn match_scale(&mut self, other: &mut Self) {
        let scale = self.scale.min(other.scale);
        self.scale = scale;
        other.scale = scale;
    }
    pub fn new(rect: Rect, yaw: f32, elevation: f32, pose: &Pose) -> Self {
        let rot =
            Quat::from_rotation_x(elevation.to_radians()) * Quat::from_rotation_y(yaw.to_radians());
        // Sensor coordinates are shoulder-relative. Rebase both the mesh and
        // its overlays at the pelvis before rotation, zoom and projection.
        let origin = pose.trunk.unwrap_or_default();
        let offset = if pose.trunk.is_some() { 0.32 } else { 0.08 };
        let head = rot * (origin + pose.neck.unwrap_or_default());
        let mut scale = (rect.height() * 0.845).min(rect.width() / 0.84);
        scale = scale
            .min(rect.width() * 0.47 / (head.x.abs() + 0.125))
            .min(rect.height() * (0.39 + offset) / (head.y.max(0.) + 0.13));
        Self {
            rect,
            rot,
            scale,
            origin,
            offset,
            mirror: false,
            pan: egui::Vec2::ZERO,
        }
    }
    pub fn mirrored(mut self, mirror: bool) -> Self {
        self.mirror = mirror;
        self
    }
    pub fn zoomed(mut self, zoom: f32, pan: egui::Vec2) -> Self {
        self.scale *= zoom;
        self.offset *= zoom;
        self.pan = vec2(pan.x * self.horizontal(), pan.y);
        self
    }
    pub fn horizontal(&self) -> f32 {
        if self.mirror {
            -1.
        } else {
            1.
        }
    }
    pub(crate) fn for_guide(&mut self, full: bool) {
        self.origin = V::ZERO;
        self.offset = if full { -0.095 } else { 0.235 };
        self.scale = self.rect.height() * if full { 1.035 } else { 2.09 };
    }
    fn view(&self, v: V) -> V {
        self.rot * (v + self.origin)
    }
    pub fn screen(&self, v: V) -> Pos2 {
        let p = self.view(v);
        self.rect.center()
            + vec2(p.x * self.horizontal(), -p.y) * self.scale
            + vec2(0., self.offset * self.rect.height())
            + self.pan
    }
    fn clip(&self, q: V) -> [f32; 3] {
        [
            (q.x * self.horizontal() * self.scale + self.pan.x) * 2. / self.rect.width(),
            (q.y * self.scale - self.pan.y) * 2. / self.rect.height() - 2. * self.offset,
            -q.z,
        ]
    }
}
fn smooth(x: f32, a: f32, b: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// Cubic Hermite offset with zero displacement at the two observed endpoints.
pub fn bend(root: V, tip: V, u: f32, len: f32) -> (V, Quat) {
    let t = u.clamp(0., 1.);
    let s = 1. - t;
    let offset = (root * (t * s * s) - tip * (t * t * s)) * len;
    let slope = root * (s * (1. - 3. * t)) + tip * (t * (3. * t - 2.));
    (
        offset,
        Quat::from_rotation_arc(V::Y, (V::Y + slope).normalize()),
    )
}
// The pelvis is level at the bottom. The upper section follows the measured
// trunk direction. Both attachments are exact, the interior is illustrative.
pub struct Spine {
    rotation: Quat,
    slope: V,
    length: f32,
}
impl Spine {
    pub fn new(trunk: V) -> Self {
        let rotation = Quat::from_rotation_arc(V::Y, trunk.normalize_or(V::Y));
        let up = rotation.inverse() * V::Y;
        let slope = (V::new(up.x, 0., up.z) / up.y.max(0.4)).clamp_length_max(0.85);
        Self {
            rotation,
            slope,
            length: trunk.length(),
        }
    }
    pub fn transform(&self, v: V) -> V {
        let (offset, q) = bend(self.slope, V::ZERO, 1. + v.y * 2., self.length);
        self.rotation * (offset + V::Y * (v.y * 2. * self.length) + q * V::new(v.x, 0., v.z))
    }
}
pub struct Model {
    points: Vec<V>,
    pub(crate) indices: Vec<u32>,
    neck_end: usize,
    head_normals: Vec<V>,
    pub(crate) body_count: usize,
}
impl Model {
    pub fn new() -> Self {
        let o: serde_json::Value =
            serde_json::from_str(include_str!("../assets/upper.json")).unwrap();
        let decode = |key: &str| STANDARD.decode(o[key].as_str().unwrap()).unwrap();
        let mut points: Vec<V> = decode("positions")
            .as_chunks::<6>()
            .0
            .iter()
            .map(|p| {
                let v = |i: usize| i16::from_le_bytes([p[i], p[i + 1]]) as f32 / 50000.;
                V::new(v(0), v(2), v(4))
            })
            .collect();
        let mut indices: Vec<_> = decode("indices")
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&p| u16::from_le_bytes(p) as u32)
            .collect();
        let neck_end = points.len();
        let body_count = indices.len();
        // Neutral sculpted mannequin head with precomputed local-space normals.
        let data = include_bytes!("../assets/mannequin.bin");
        let count = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
        let (mesh, triangles) = data[4..].split_at(count * 24);
        let mut head_normals = Vec::with_capacity(count);
        for row in mesh.chunks_exact(24) {
            let f = |i: usize| f32::from_le_bytes(row[i..i + 4].try_into().unwrap());
            points.push(V::new(f(0), f(4), f(8)));
            head_normals.push(V::new(f(12), f(16), f(20)));
        }
        indices.extend(
            triangles
                .chunks_exact(2)
                .map(|pair| neck_end as u32 + u16::from_le_bytes([pair[0], pair[1]]) as u32),
        );
        Self {
            points,
            indices,
            neck_end,
            head_normals,
            body_count,
        }
    }
    pub(crate) fn vertices(&self, p: &Pose, camera: &Camera) -> Vec<[f32; 8]> {
        let trunk = p.trunk.unwrap_or(V::Y * 0.5);
        let axis = trunk.normalize_or(V::Y);
        let torso = Quat::from_rotation_arc(V::Y, axis);
        let spine = Spine::new(trunk);
        let shrug =
            Quat::from_rotation_arc(V::X, (torso.inverse() * p.shoulders).normalize_or(V::X));
        let neck = p.neck.unwrap_or(V::Y * 0.05);
        let neck_rot = Quat::from_rotation_arc(V::Y, neck.normalize_or(V::Y));
        let inv = neck_rot.inverse();
        let head = head_rotation(p.eyes, p.pitch.unwrap_or(0.));
        let tangent =
            |v: V, weight: f32| ((inv * v) * V::new(weight, 0., weight)).clamp_length_max(0.60);
        let root = if p.trunk.is_some() {
            tangent(axis, 0.48)
        } else {
            V::ZERO
        };
        let tip = if p.pitch.is_some() {
            tangent(head * V::Y, 0.72)
        } else {
            V::ZERO
        };
        let back = torso.inverse() * V::new(-axis.x, 0., -axis.z).normalize_or_zero();
        let load = p.load.unwrap_or_default();
        let lower = inv * (-load.lower).normalize_or_zero();
        let upper = inv * (-load.upper).normalize_or_zero();
        let low = lever_gain(load.lower);
        let high = lever_gain(load.upper);
        let mut positions = Vec::with_capacity(self.neck_end);
        let mut out = Vec::with_capacity(self.points.len());
        for &v in &self.points[..self.neck_end] {
            let mut heat = 0.;
            let mut alpha = 1.;
            let y = v.y;
            let x = v.x.abs();
            if y > 0.005 && x < 0.112 && p.load.is_some() {
                let radial = V::new(v.x, 0., v.z + 0.009).normalize_or_zero();
                let facing = |dir| radial.dot(dir).max(0.).powf(1.35);
                let base = low * facing(lower) * (-((y - 0.063) / 0.047).powi(2)).exp();
                let top = high * facing(upper) * (-((y - 0.122) / 0.040).powi(2)).exp();
                heat = (base + top) * (1. - smooth(x, 0.045, 0.112)) * smooth(y, 0.005, 0.038);
            } else if y <= 0.005 && p.trunk.is_some() {
                let radial = V::new(v.x, 0., v.z).normalize_or_zero();
                heat = 2.1
                    * axis.x.hypot(axis.z)
                    * (-((y + 0.32) / 0.13).powi(2)).exp()
                    * radial.dot(back).max(0.).powf(1.4);
            }
            if p.trunk.is_none() {
                alpha = smooth(y, -0.145, -0.018);
            }
            let mut body = spine.transform(v.lerp(shrug * v, smooth(y, -0.30, -0.025)));
            let weight = smooth(y, -0.012, 0.107) * (1. - smooth(x, 0.058, 0.145));
            if weight > 0. {
                let (offset, q) = bend(root, tip, y / 0.2, neck.length());
                let pos = q * V::new(v.x, 0., v.z + 0.009)
                    + offset
                    + V::new(0., y * neck.length() / 0.2, -0.009);
                body = body.lerp(neck_rot * pos, weight);
            }
            let q = camera.view(body);
            positions.push(q);
            let [cx, cy, cz] = camera.clip(q);
            out.push([cx, cy, cz, 0., 0., 0., heat.min(1.), alpha]);
        }
        let mut normals = vec![V::ZERO; self.neck_end];
        for t in self.indices[..self.body_count].as_chunks::<3>().0 {
            let [a, b, c] = t.map(|index| index as usize);
            let n = (positions[b] - positions[a]).cross(positions[c] - positions[a]);
            normals[a] += n;
            normals[b] += n;
            normals[c] += n;
        }
        for (v, n) in out.iter_mut().zip(normals) {
            v[3..6].copy_from_slice(&n.normalize_or(V::Z).to_array())
        }
        if p.neck.is_some() {
            let rot = camera.rot * head;
            let center = camera.view(neck);
            for (&v, &normal) in self.points[self.neck_end..].iter().zip(&self.head_normals) {
                let [cx, cy, cz] = camera.clip(center + rot * v);
                let n = rot * normal;
                out.push([cx, cy, cz, n.x, n.y, n.z, 0., 1.]);
            }
        }
        out
    }
}

// GL objects are created and used only on eframe's render thread.
pub struct Renderer {
    program: glow::Program,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    indices: glow::Buffer,
    bone_indices: glow::Buffer,
    pub(crate) model: Model,
}
impl Renderer {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        let model = Model::new();
        unsafe {
            let program = gl.create_program()?;
            for (kind, code) in [
                (
                    glow::VERTEX_SHADER,
                    r#"#version 330 core
   layout(location=0) in vec3 pos; layout(location=1) in vec3 normal; layout(location=2) in vec2 tint;
   out vec3 n; out vec2 k;
   void main(){n=normal;k=tint;gl_Position=vec4(pos,1.);}"#,
                ),
                (
                    glow::FRAGMENT_SHADER,
                    r#"#version 330 core
   in vec3 n; in vec2 k; out vec4 result;
   uniform float u_dark;
   void main(){
     if(k.y<.01) discard;
     vec3 N=normalize(n);
     float key=dot(N,normalize(vec3(-.58,.85,.64)));
     float rim=pow(1.-abs(N.z),2.);
     vec3 lightShade=mix(vec3(.48,.55,.63),vec3(.99,.995,1.),smoothstep(-.86,.98,key))
                    +vec3(.06,.11,.12)*rim+.04*N.y;
     vec3 darkShade=mix(vec3(.24,.30,.40),vec3(.88,.92,.98),smoothstep(-.82,.96,key))
                   +vec3(.12,.30,.38)*rim+.05*N.y;
     vec3 shade=mix(lightShade,darkShade,u_dark);
     // Skin heat is [0,1]. Edge samples can extrapolate a little below zero.
     if(k.x< -0.5){
        vec3 bone=k.x> -1.5 ? vec3(.25,.77,.67) :
                 k.x> -2.5 ? vec3(.42,.66,.84) :
                 k.x> -3.5 ? vec3(.99,.66,.30) : k.x> -4.5 ? vec3(.77,.71,.62) : vec3(.84,.91,.93);
        result=vec4((bone*(.72+.33*key)+.18*rim+.07*max(0.,N.y))*k.y,k.y);
        return;
     }
     vec3 warm=vec3(1.,.27,.18)*(.9+.14*key);
     result=vec4(mix(shade,warm,clamp(k.x,0.,1.))*k.y,k.y);
   }"#,
                ),
            ] {
                let shader = gl.create_shader(kind)?;
                gl.shader_source(shader, code);
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    return Err(gl.get_shader_info_log(shader));
                }
                gl.attach_shader(program, shader);
                gl.delete_shader(shader);
            }
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                return Err(gl.get_program_info_log(program));
            }
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let vertices = gl.create_buffer()?;
            let bone_indices = gl.create_buffer()?;
            let indices = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            for (i, size, offset) in [(0, 3, 0), (1, 3, 12), (2, 2, 24)] {
                gl.enable_vertex_attrib_array(i);
                gl.vertex_attrib_pointer_f32(i, size, glow::FLOAT, false, 32, offset);
            }
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(indices));
            gl.buffer_data_u8_slice(
                glow::ELEMENT_ARRAY_BUFFER,
                bytemuck::cast_slice(&model.indices),
                glow::STATIC_DRAW,
            );
            gl.bind_vertex_array(None);
            Ok(Self {
                program,
                vao,
                vertices,
                indices,
                bone_indices,
                model,
            })
        }
    }
    pub fn paint(
        self: &Arc<Self>,
        painter: &egui::Painter,
        pose: &Pose,
        cam: &Camera,
        chain: Option<&skeleton::Chain>,
        fade: f32,
        dark: bool,
    ) {
        let render = self.clone();
        let mut data = self.model.vertices(pose, cam);
        if fade > 0. {
            for v in &mut data {
                // Keep the silhouette while opening a clearer view at the warmest areas.
                v[7] *= 1. - fade * (0.68 + 0.15 * v[6]);
            }
        }
        let bones = chain.map(|chain| {
            let mut mesh = skeleton::Bones::build(pose, cam, chain);
            for v in &mut mesh.vertices {
                v[7] = fade;
            }
            mesh
        });
        let count = if pose.neck.is_some() {
            self.model.indices.len()
        } else {
            self.model.body_count
        };
        let callback = egui_glow::CallbackFn::new(move |_, painter| {
            let gl = painter.gl();
            unsafe {
                gl.enable(glow::DEPTH_TEST);
                gl.depth_mask(true);
                gl.depth_func(glow::LESS);
                gl.clear(glow::DEPTH_BUFFER_BIT);
                gl.use_program(Some(render.program));
                let u_dark = gl.get_uniform_location(render.program, "u_dark");
                gl.uniform_1_f32(u_dark.as_ref(), if dark { 1.0 } else { 0.0 });
                gl.bind_vertex_array(Some(render.vao));
                gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(render.indices));
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(render.vertices));
                gl.buffer_data_u8_slice(
                    glow::ARRAY_BUFFER,
                    bytemuck::cast_slice(&data),
                    glow::STREAM_DRAW,
                );
                gl.disable(glow::CULL_FACE);
                // Blend only the nearest surface of each transparent layer.
                // Otherwise the head/neck and the back of each bone show through twice.
                let draw = |count: usize, transparent: bool| {
                    if transparent {
                        gl.color_mask(false, false, false, false);
                        gl.draw_elements(glow::TRIANGLES, count as i32, glow::UNSIGNED_INT, 0);
                        gl.color_mask(true, true, true, true);
                        gl.depth_func(glow::EQUAL);
                    }
                    gl.draw_elements(glow::TRIANGLES, count as i32, glow::UNSIGNED_INT, 0);
                    gl.depth_func(glow::LESS);
                };
                draw(count, fade > 0.);
                if let Some(ref b) = bones {
                    gl.clear(glow::DEPTH_BUFFER_BIT);
                    gl.buffer_data_u8_slice(
                        glow::ARRAY_BUFFER,
                        bytemuck::cast_slice(&b.vertices),
                        glow::STREAM_DRAW,
                    );
                    gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(render.bone_indices));
                    gl.buffer_data_u8_slice(
                        glow::ELEMENT_ARRAY_BUFFER,
                        bytemuck::cast_slice(&b.indices),
                        glow::STREAM_DRAW,
                    );
                    draw(b.indices.len(), fade < 1.);
                }
                gl.bind_vertex_array(None);
                gl.disable(glow::DEPTH_TEST);
            }
        });
        painter.add(egui::PaintCallback {
            rect: cam.rect,
            callback: Arc::new(callback),
        });
    }
    pub fn destroy(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_buffer(self.vertices);
            gl.delete_buffer(self.indices);
            gl.delete_buffer(self.bone_indices);
            gl.delete_vertex_array(self.vao);
            gl.delete_program(self.program);
        }
    }
}
