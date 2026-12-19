//! Camera-free illustrations for automated window checks only.
use super::*;

impl App {
    pub(super) fn verify_fixture(&self, name: &str) {
        assert!(
            self.engine.is_none(),
            "capture mode may not open the camera"
        );
        match name {
            "--capture-end" | "--capture-motion" => assert_eq!(self.index, 2),
            "--capture-bones" | "--capture-bend" => assert!(self.bones),
            "--capture-return" => assert!(!self.bones && !self.lines && self.click_state == 4),
            "--capture-pair" | "--capture-compare" => {
                assert!(matches!(self.comparison, Some((0, _))) && self.index == 2)
            }
            "--capture-pin" => assert!(matches!(self.comparison, Some((1, _))) && self.index == 2),
            "--capture-review" => assert_eq!(self.feed.history.chosen().map(|p| p.t), Some(32_000)),
            "--capture-resume" => {
                assert!(self.feed.history.chosen().is_none() && self.click_state == 4)
            }
            "--capture-frame" => assert!(self.feed.ready(true) && !self.feed.ready(false)),
            _ => (),
        }
    }
    pub(super) fn fixture(&mut self, name: &str) {
        match name {
            "--capture-compare" | "--capture-pair" => {
                self.index = 2;
                self.tilt = 0.;
                self.yaw = 90.;
                self.target = 90.;
                self.bones = name == "--capture-compare";
            }
            "--capture-idle" | "--capture-frame" | "--capture-review" | "--capture-resume" => {
                self.live = true;
                let f = &mut self.feed;
                f.devices.push(Device {
                    index: 0,
                    name: "합성 입력".into(),
                    astra: false,
                });
                if name == "--capture-idle" {
                    return;
                }
                f.running = true;
                let mut s = self.examples[0].1.clone();
                s.aligned = true;
                s.values[pose::MESH] = Some(0.);
                if name == "--capture-frame" {
                    s.trunk = None;
                    s.visible[4..].fill(false);
                    f.sample = Some(s);
                    f.packet = json!({"uv":{"ear_l":[0.62,0.28],"ear_r":[0.38,0.28],
                                     "shoulder_l":[0.76,0.59],"shoulder_r":[0.24,0.59]}});
                    return;
                }
                f.cal = Calibration::start(false);
                for i in 0..=16 {
                    s.t = i * 100;
                    f.cal.push(&s, false)
                }
                f.cal.skip();
                f.hidden = true;
                // Include a short occlusion and distinct movements of each joint.
                for i in 0..=600 {
                    let t = i as f32 * 0.1;
                    let mut s = s.clone();
                    s.t = 2000 + i * 100;
                    let theta = t * 0.34;
                    let n = (t * 0.62).sin() * 9. + 6.;
                    let b = (theta.cos() + 1.) * 8.;
                    s.values[pose::MESH] = Some((t * 0.76).sin() * 17.);
                    s.values[0] = Some(n);
                    s.values[2] = Some(b);
                    let lean = |a: f32| glam::Quat::from_rotation_x(a.to_radians()) * glam::Vec3::Y;
                    s.neck = Some(lean(n) * 0.2);
                    s.trunk = Some(lean(b) * 0.5);
                    if (135..170).contains(&i) {
                        s.neck = None;
                        s.values[0] = None;
                    }
                    f.ingest(s);
                }
                f.history.toggle();
            }
            _ => (),
        }
    }
}
