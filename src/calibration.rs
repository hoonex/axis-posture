use crate::pose::{delta, Measures, Number, Reference, Sample, MESH, NOSE};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Stage {
    #[default]
    Frame,
    Still,
    Nod(usize),
    Ready,
}
#[derive(Default)]
pub struct Calibration {
    pub stage: Stage,
    pub progress: f32,
    pub hint: &'static str,
    pub only: bool,
    history: Vec<Sample>,
    reference: Option<Reference>,
    holds: Vec<Measures>,
    source: Option<usize>,
}
fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}
fn summary(samples: &[Sample]) -> Measures {
    std::array::from_fn(|i| {
        let v: Vec<_> = samples.iter().filter_map(|s| s.values[i]).collect();
        (v.len() * 5 >= samples.len() * 4).then(|| median(v))
    })
}
fn changed(v: Number, limit: f32) -> bool {
    v.is_some_and(|x| x.abs() > limit)
}
impl Calibration {
    pub fn start(only: bool) -> Self {
        Self {
            only,
            stage: Stage::Still,
            ..Default::default()
        }
    }
    pub fn ready(&self) -> Option<&Reference> {
        if self.stage == Stage::Ready {
            self.reference.as_ref()
        } else {
            None
        }
    }
    pub fn side(&self) -> Option<char> {
        self.reference.as_ref().and_then(|r| r.side)
    }
    pub fn interrupt(&mut self, hint: &'static str) {
        self.hint = hint;
        self.history.clear();
        self.progress = 0.;
        self.source = None;
    }
    pub fn skip(&mut self) {
        if matches!(self.stage, Stage::Nod(_)) {
            self.holds.clear();
            self.interrupt("");
            self.stage = Stage::Ready;
        }
    }
    pub fn push(&mut self, s: &Sample, blocked: bool) {
        if self
            .history
            .last()
            .is_some_and(|p| s.t <= p.t || s.t - p.t > 300)
        {
            self.interrupt("")
        }
        if s.dark {
            return self.interrupt("렌즈 가림막과 조명을 확인하세요");
        }
        match self.stage {
            Stage::Frame | Stage::Ready => (),
            Stage::Still if blocked => self.interrupt("두 지점의 깊이 신호를 확인하세요"),
            Stage::Still => self.neutral(s),
            Stage::Nod(n) => self.motion(s, n),
        }
    }
    fn hold(&mut self, s: &Sample, ms: f32, frames: f32) -> bool {
        self.history.push(s.clone());
        self.progress = ((s.t - self.history[0].t) as f32 / ms)
            .min(self.history.len() as f32 / frames)
            .min(1.);
        self.progress >= 1.
    }
    fn neutral(&mut self, s: &Sample) {
        if !s.can_start(self.only) {
            return self.interrupt(if !s.aligned {
                "방향을 확인하고 있어요"
            } else if !self.only && s.trunk.is_none() {
                "어깨와 골반이 보이도록 앉아 주세요"
            } else {
                "귀와 어깨가 보여야 해요"
            });
        }
        let moved = self.history.first().is_some_and(|first| {
            let d = |i| delta(&s.values, &first.values, i);
            first.side != s.side
                || [0, 1, 5, 6]
                    .iter()
                    .any(|&i| changed(d(i), if i == 5 { 8. } else { 6. }))
                || (!self.only && (changed(d(2), 6.) || changed(d(3), 6.)))
                || changed(d(MESH).or_else(|| d(NOSE)), 6.)
        });
        if moved {
            self.interrupt("움직임이 감지되어 다시 기준을 잡습니다")
        } else {
            self.hint = "편안하게 앞을 보고 잠시 멈춰 주세요"
        }
        if self.hold(s, 1600., 12.) {
            let mut values = summary(&self.history);
            if self.only {
                values[2] = None;
                values[3] = None
            }
            self.reference = Some(Reference {
                values,
                gain: [1., 1.],
                side: s.side,
                only: self.only,
            });
            self.interrupt("");
            self.stage =
                if values[0].is_some() && (values[MESH].is_some() || values[NOSE].is_some()) {
                    Stage::Nod(0)
                } else {
                    Stage::Ready
                };
        }
    }
    fn motion(&mut self, s: &Sample, n: usize) {
        let r = self.reference.as_ref().unwrap();
        let d = |i| delta(&s.values, &r.values, i);
        if s.side != r.side || s.neck.is_none() || !s.aligned {
            return self.interrupt("귀와 어깨가 다시 보이도록 해 주세요");
        }
        if !self.only && (s.trunk.is_none() || changed(d(2), 6.) || changed(d(3), 6.)) {
            return self.interrupt("몸통은 처음 자세에 그대로 두세요");
        }
        if changed(d(5), 10.) || changed(d(6), 7.) || changed(d(7), 15.) || changed(d(8), 10.) {
            return self.interrupt("어깨와 얼굴은 처음 방향을 유지해 주세요");
        }
        let Some((source, pitch)) = [MESH, NOSE].into_iter().find_map(|i| d(i).map(|x| (i, x)))
        else {
            return self.interrupt("얼굴이 보이도록 해 주세요");
        };
        let sign = [-1., 0., 1., 0.][n];
        if (sign == 0. && pitch.abs() > 4.) || (sign != 0. && sign * pitch < 7.) {
            return self.interrupt(if sign * pitch < -5. {
                "그림과 같은 방향으로 움직여 주세요"
            } else {
                ""
            });
        }
        if self.source != Some(source)
            || self
                .history
                .first()
                .is_some_and(|first| changed(delta(&s.values, &first.values, source), 4.))
        {
            self.interrupt("");
        }
        self.source = Some(source);
        self.hint = "좋아요, 잠깐 그대로 계세요";
        if self.hold(s, 450., 5.) {
            self.holds.push(summary(&self.history));
            self.interrupt("");
            if n == 3 {
                self.finish()
            } else {
                self.stage = Stage::Nod(n + 1)
            }
        }
    }
    fn finish(&mut self) {
        // Weight the three neutral holds equally, regardless of frame rate.
        let r = self.reference.as_mut().unwrap();
        for i in [MESH, NOSE] {
            if let (Some(a), Some(b), Some(c)) = (r.values[i], self.holds[1][i], self.holds[3][i]) {
                if (a - b).abs() <= 4. && (a - c).abs() <= 4. {
                    r.values[i] = Some(median(vec![a, b, c]))
                }
            }
        }
        // Pair estimates only if both captured the same small movement. A nod
        // supplies no known physical angle, so never scale the primary signal.
        for (j, sign) in [-1., 1.].into_iter().enumerate() {
            let d = |i| delta(&self.holds[j * 2], &r.values, i).map(|x| sign * x);
            if let (Some(a), Some(b)) = (d(MESH), d(NOSE)) {
                if a >= 5. && b >= 5. && (0.67..=1.5).contains(&(a / b)) {
                    r.gain[j] = a / b;
                }
            }
        }
        self.holds.clear();
        self.stage = Stage::Ready;
    }
}
