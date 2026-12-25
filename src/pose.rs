use glam::{Quat, Vec3};
use serde_json::Value;
use Vec3 as V;

// Display coordinates are in metres, +z forward, -x body right.
pub type Number = Option<f32>;
pub type Measures = [Number; 14];
pub const MESH: usize = 12;
pub const NOSE: usize = 13;
pub const PARTS: [&str; 6] = [
    "ear_l",
    "ear_r",
    "shoulder_l",
    "shoulder_r",
    "hip_l",
    "hip_r",
];
pub fn num(v: &Value) -> Number {
    v.as_f64().map(|x| x as f32).filter(|x| x.is_finite())
}
fn vec3(v: &Value) -> Option<V> {
    Some(V::new(num(&v[0])?, num(&v[1])?, num(&v[2])?))
}
fn angle(y: f32, x: f32) -> f32 {
    let a = y.atan2(x).to_degrees();
    let half = (a * 2.).round() * 0.5;
    if (a - half).abs() < 0.00001 {
        half
    } else {
        a
    }
}
pub fn wrap(x: f32) -> f32 {
    if (-180.0..180.0).contains(&x) {
        x
    } else {
        (x + 180.).rem_euclid(360.) - 180.
    }
}
pub fn lever_ratio(deg: f32) -> f32 {
    deg.to_radians().sin().abs()
}
fn across(l: V, r: V) -> V {
    (l - r).normalize_or_zero()
}
pub fn axis(yaw: f32, roll: f32) -> V {
    let (s, c) = yaw.to_radians().sin_cos();
    let (a, b) = roll.to_radians().sin_cos();
    V::new(c * b, -a, -s * b)
}
fn base(v: &Measures, i: usize) -> Option<V> {
    Some(V::new(-v[i + 1]?.to_radians().tan(), 1., v[i]?.to_radians().tan()).normalize())
}
#[derive(Clone, Default, Debug)]
pub struct Sample {
    pub t: u64,
    pub side: Option<char>,
    pub lateral: bool,
    pub dark: bool,
    pub aligned: bool,
    pub neck: Option<V>,
    pub trunk: Option<V>,
    pub eyes: Option<V>,
    pub shoulders: Option<V>,
    pub pins: [Option<V>; 6],
    pub visible: [bool; 6],
    pub values: Measures,
    pub heading: Number,
}
impl Sample {
    pub fn read(m: &Value) -> Self {
        let a = &m["analysis"];
        let p = &m["profile"];
        let lateral = p.is_object();
        let pts = &m["frame"]["points"];
        let pins = PARTS.map(|k| vec3(&pts[k]).map(|v| V::new(-v.x, v.y, v.z)));
        let mid = |i: usize| Some((pins[i]? + pins[i + 1]?) * 0.5);
        let pair = |i: usize| Some(across(pins[i]?, pins[i + 1]?));
        let shoulders = pair(2).filter(|v| v.length_squared() > 0.5);
        let eyes = pair(0).filter(|v| v.length_squared() > 0.5);
        let neck = if lateral {
            vec3(&p["neck"]).map(|v| v * 0.20)
        } else {
            mid(0).zip(mid(2)).map(|(e, s)| e - s)
        }
        .filter(|v| v.length() > 1e-5);
        let trunk = if lateral {
            vec3(&p["trunk"]).map(|v| v * 0.50)
        } else {
            mid(2).zip(mid(4)).map(|(s, h)| s - h)
        }
        .filter(|v| v.length() > 1e-5);
        let mut values = [None; 14];
        for (i, line) in [(0, neck), (2, trunk)] {
            if let Some(v) = line {
                values[i] = Some(angle(v.z, v.y));
                values[i + 1] = Some(angle(-v.x, v.y))
            }
        }
        for (i, line) in [(5, shoulders), (7, eyes)] {
            if let Some(v) = line {
                values[i] = Some(angle(-v.z, v.x));
                values[i + 1] = Some(angle(-v.y, v.x.hypot(v.z)))
            }
        }
        values[4] = num(&p["bow"]);
        for (i, k) in ["center", "upper", "lower"].iter().enumerate() {
            values[9 + i] = num(&m["depth"][k]);
        }
        values[MESH] = num(&m["pitch"]["mesh"]);
        values[NOSE] = num(&m["pitch"]["nose"]);
        let side = p["side"].as_str().and_then(|s| s.chars().next());
        let visible = if m["uv"].is_object() {
            PARTS.map(|k| m["uv"][k].is_array())
        } else {
            pins.map(|v| v.is_some())
        };
        Self {
            t: a["t_ms"].as_u64().unwrap_or_default(),
            lateral,
            side,
            dark: m["dark"] == true,
            aligned: if lateral {
                side.is_some()
            } else {
                m["progress"].as_u64().unwrap_or(0) >= 12
            },
            neck,
            trunk,
            eyes,
            shoulders,
            pins,
            visible,
            values,
            heading: num(&m["heading"]),
        }
    }
    pub fn can_start(&self, only: bool) -> bool {
        self.aligned
            && !self.dark
            && (self.lateral || self.neck.is_some())
            && (only || self.trunk.is_some())
    }
}

pub fn delta(now: &Measures, base: &Measures, i: usize) -> Number {
    Some(now[i]? - base[i]?)
}
#[derive(Clone, Debug)]
pub struct Reference {
    pub values: Measures,
    pub gain: [f32; 2],
    pub side: Option<char>,
    pub only: bool,
}
impl Reference {
    pub fn pitch_source(&self, s: &Sample) -> Option<usize> {
        if s.dark || s.neck.is_none() || self.side != s.side {
            return None;
        }
        [MESH, NOSE]
            .into_iter()
            .find(|&i| delta(&s.values, &self.values, i).is_some())
    }
    pub fn pitch(&self, s: &Sample) -> Number {
        let source = self.pitch_source(s)?;
        let mut value = delta(&s.values, &self.values, source)?;
        if source == NOSE {
            value *= self.gain[usize::from(value >= 0.)]
        }
        Some(value.clamp(-90., 90.))
    }
    pub fn depth_gap(&self, s: &Sample) -> Number {
        s.neck?;
        let a = delta(&s.values, &self.values, 10)?;
        let b = delta(&s.values, &self.values, 11)?;
        (a.abs() <= 350. && b.abs() <= 350. && (b - a).abs() <= 250.).then_some((b - a) / 10.)
    }
}
pub fn head_rotation(eyes: V, pitch: f32) -> Quat {
    Quat::from_rotation_arc(V::X, eyes.normalize_or(V::X))
        * Quat::from_rotation_x(-pitch.to_radians())
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Load {
    pub upper: V,
    pub lower: V,
}
pub fn lever_gain(v: V) -> f32 {
    1. - (-v.length() / 0.034).exp()
}
// Differences of horizontal vectors, not a force. Upper reference follows
// the skull; the shoulder reference also includes measured ear travel.
fn load(s: &Sample, r: Option<&Reference>, pitch: Number) -> Option<Load> {
    let baseline = if let Some(r) = r {
        base(&r.values, 0)?
    } else {
        V::Y
    };
    let rest = r
        .map(|r| axis(r.values[7].unwrap_or(0.), r.values[8].unwrap_or(0.)))
        .unwrap_or(V::X);
    let from = head_rotation(rest, 0.);
    let to = head_rotation(s.eyes.unwrap_or(V::X), pitch?);
    let center = V::new(0., 0.030, 0.008);
    let pivot = V::new(0., -0.030, -0.0038);
    let shift = |v: V| to * v - from * v;
    let horizontal = V::new(1., 0., 1.);
    let travel = (s.neck?.normalize() - baseline) * 0.20;
    Some(Load {
        upper: shift(center - pivot) * horizontal,
        lower: (travel + shift(center)) * horizontal,
    })
}
#[derive(Clone, Debug, Default)]
pub struct Pose {
    pub neck: Option<V>,
    pub trunk: Option<V>,
    pub eyes: V,
    pub shoulders: V,
    pub tilt: Number,
    pub tilt_delta: Number,
    pub ear_roll: Number,
    pub pitch: Number,
    pub change: [Number; 3],
    pub lean: [Number; 2],
    #[allow(dead_code)]
    pub raw: [Number; 4],
    #[allow(dead_code)]
    pub gap: Number,
    pub load: Option<Load>,
    pub pins: [Option<V>; 6],
    pub visible: [bool; 6],
}
impl Pose {
    pub fn make(s: &Sample, r: Option<&Reference>, relative: bool, demo_pitch: f32) -> Self {
        if s.dark || r.is_some_and(|r| s.side != r.side) {
            return Self::default();
        }
        let aligned = relative && !s.lateral && r.is_some();
        let change = |i| {
            r.and_then(|r| delta(&s.values, &r.values, i))
                .map(|d| if i == 4 { d } else { wrap(d) })
        };
        let orient = |i: usize, raw: Option<V>| {
            if aligned {
                if let (Some(y), Some(t)) = (change(i), change(i + 1)) {
                    return axis(y, t);
                }
            }
            raw.unwrap_or(V::X)
        };
        let align = |i: usize, line: Option<V>| {
            if relative && r.is_some() {
                Some(Quat::from_rotation_arc(base(&r?.values, i)?, V::Y) * line?)
            } else {
                line
            }
        };
        let neck = align(0, s.neck);
        let trunk = if r.is_some_and(|r| r.only) {
            None
        } else {
            align(2, s.trunk)
        };
        let eyes = orient(7, s.eyes);
        let shoulders = orient(5, s.shoulders);
        let pitch = if let Some(r) = r {
            r.pitch(s)
        } else {
            neck.map(|_| demo_pitch)
        };
        let mut pins = s.pins;
        for (i, mid, u) in [
            (0, neck, eyes),
            (2, Some(V::ZERO), shoulders),
            (4, trunk.map(|b| -b), V::X),
        ] {
            if let (Some(a), Some(b), Some(c)) = (pins[i], pins[i + 1], mid) {
                let half = if i == 4 {
                    (a - b) * 0.5
                } else {
                    u * a.distance(b) * 0.5
                };
                pins[i] = Some(c + half);
                pins[i + 1] = Some(c - half);
            } else {
                pins[i] = None;
                pins[i + 1] = None;
            }
        }
        let n = change(0).filter(|_| neck.is_some());
        let t = change(2).filter(|_| trunk.is_some());
        let tilt_delta = if s.lateral || s.shoulders.is_none() {
            None
        } else {
            change(6)
        };
        let ear_roll = if !s.lateral && s.eyes.is_some() {
            change(8).map(|a| if a == 0. { 0. } else { -a })
        } else {
            None
        };
        Self {
            neck,
            trunk,
            eyes,
            shoulders,
            tilt: if s.lateral || s.shoulders.is_none() {
                None
            } else if aligned {
                tilt_delta
            } else {
                s.values[6]
            },
            tilt_delta,
            ear_roll,
            pitch,
            change: [n, t, change(4).filter(|_| s.lateral && trunk.is_some())],
            lean: [
                change(1).filter(|_| neck.is_some() && !s.lateral),
                change(3).filter(|_| trunk.is_some() && !s.lateral),
            ],
            raw: [
                s.values[0].filter(|_| neck.is_some()),
                s.values[2].filter(|_| trunk.is_some()),
                s.values[1].filter(|_| neck.is_some() && !s.lateral),
                s.values[3].filter(|_| trunk.is_some() && !s.lateral),
            ],
            gap: r.and_then(|r| r.depth_gap(s)),
            load: load(s, r, pitch),
            pins,
            visible: s.visible,
        }
    }
    /// 7-axis relative posture deviations:
    /// [0]=머리 전방, [1]=고개 숙임, [2]=몸통 전방, [3]=어깨 높이 차이,
    /// [4]=머리 좌우 쏠림, [5]=몸통 좌우 쏠림, [6]=머리 옆 기울임.
    pub fn signals(&self) -> [Number; 7] {
        [
            self.change[0].filter(|_| self.neck.is_some()),
            self.pitch.filter(|_| self.neck.is_some()),
            self.change[1].filter(|_| self.trunk.is_some()),
            self.tilt_delta,
            self.lean[0].filter(|_| self.neck.is_some()),
            self.lean[1].filter(|_| self.trunk.is_some()),
            self.ear_roll,
        ]
        .map(|v| v.filter(|x| x.is_finite()))
    }
    pub fn angles(&self) -> [Number; 3] {
        let angle = |a: V, b: V| a.cross(b).length().atan2(a.dot(b)).to_degrees();
        [
            self.neck.map(|v| angle(v, V::Y)),
            self.trunk.map(|v| angle(v, V::Y)),
            self.neck.zip(self.trunk).map(|(n, t)| angle(n, t)),
        ]
    }
    pub fn blend(&self, to: &Pose, t: f32) -> Pose {
        let mut out = to.clone();
        let mix = |a: Option<V>, b: Option<V>| a.zip(b).map(|(a, b)| a.lerp(b, t));
        if self.neck.is_none() || self.trunk.is_none() || to.neck.is_none() || to.trunk.is_none() {
            return out;
        }
        out.neck = mix(self.neck, to.neck);
        out.trunk = mix(self.trunk, to.trunk);
        out.pitch = self.pitch.zip(to.pitch).map(|(a, b)| a + (b - a) * t);
        out.tilt = self.tilt.zip(to.tilt).map(|(a, b)| a + (b - a) * t);
        out.eyes = self.eyes.lerp(to.eyes, t).normalize_or(V::X);
        out.shoulders = self.shoulders.lerp(to.shoulders, t).normalize_or(V::X);
        out.pins = std::array::from_fn(|i| mix(self.pins[i], to.pins[i]));
        out.load = load(
            &Sample {
                neck: out.neck,
                eyes: Some(out.eyes),
                ..Default::default()
            },
            None,
            out.pitch,
        );
        out
    }
}
pub fn direction(v: V) -> &'static str {
    if v.x.hypot(v.z) < 0.0005 {
        return "중립";
    }
    [
        "앞",
        "오른쪽 앞",
        "오른쪽",
        "오른쪽 뒤",
        "뒤",
        "왼쪽 뒤",
        "왼쪽",
        "왼쪽 앞",
    ][((angle(-v.x, v.z) / 45.).round() as i32).rem_euclid(8) as usize]
}
