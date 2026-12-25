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
            "--capture-splash" | "--capture-splash-mid" => assert!(self.splash.is_active()),
            "--capture-onboarding" => assert!(self.help && self.guide_tab == 0 && self.guide_step == 0),
            "--capture-setup-nudge" => assert!(self.help && self.guide_tab == 0 && self.guide_step == 1),
            "--capture-setup-wizard" | "--capture-slider-active" => {
                assert!(self.help && self.guide_tab == 0 && self.guide_step == 2)
            }
            "--capture-tour" => assert!(self.help && self.guide_tab == 0 && self.guide_step == 3),
            "--capture-settings" => assert!(self.settings_open && self.settings_tab == 0),
            "--capture-settings-adv" => assert!(self.settings_open && self.settings_tab == 1),
            "--capture-report"
            | "--capture-report-today"
            | "--capture-report-month"
            | "--capture-report-dd" => {
                assert!(self.tab == Tab::Reports && !self.sessions.is_empty())
            }
            "--capture-dark-home" => assert!(self.settings.dark_mode && self.tab == Tab::Camera),
            "--capture-dark-settings" => assert!(self.settings.dark_mode && self.settings_open),
            "--capture-dark-report" => assert!(self.settings.dark_mode && self.tab == Tab::Reports),
            "--capture-dark-splash" => assert!(self.settings.dark_mode && self.splash.is_active()),
            "--capture-outline" => assert!(self.settings.show_outline && self.index == 1),
            "--capture-home" => assert!(self.tab == Tab::Camera && !self.feed.running),
            "--capture-live" => assert!(self.tab == Tab::Camera && self.feed.running && self.feed.cal.ready().is_some()),
            _ => (),
        }
    }

    pub(super) fn fixture(&mut self, name: &str) {
        match name {
            "--capture-splash" => {
                self.splash = Splash::frozen_at(1.75);
            }
            "--capture-splash-mid" => {
                self.splash = Splash::frozen_at(0.56);
            }
            "--capture-onboarding" => {
                self.tab = Tab::Camera;
                self.live = true;
                self.help = true;
                self.guide_tab = 0;
                self.guide_step = 0;
            }
            "--capture-setup-nudge" => {
                self.tab = Tab::Camera;
                self.live = true;
                self.help = true;
                self.guide_tab = 0;
                self.guide_step = 1;
            }
            "--capture-setup-wizard" | "--capture-slider-active" => {
                self.tab = Tab::Camera;
                self.live = true;
                self.help = true;
                self.guide_tab = 0;
                self.guide_step = 2;
                if name == "--capture-slider-active" {
                    self.settings.speed_mode = 2;
                    self.settings.apply_sensitivity_preset(2);
                }
            }
            "--capture-tour" => {
                self.tab = Tab::Camera;
                self.live = true;
                self.feed.devices.push(Device {
                    index: 0,
                    name: "내장 HD 웹캠".into(),
                    astra: false,
                });
                self.help = true;
                self.guide_tab = 0;
                self.guide_step = 3;
            }
            "--capture-settings" | "--capture-settings-adv" => {
                self.tab = Tab::Camera;
                self.live = true;
                self.feed.devices.push(Device {
                    index: 0,
                    name: "내장 HD 웹캠".into(),
                    astra: false,
                });
                self.settings_open = true;
                self.settings_tab = usize::from(name == "--capture-settings-adv");
            }
            "--capture-home" => {
                self.tab = Tab::Camera;
                self.live = true;
                self.feed.devices.push(Device {
                    index: 0,
                    name: "내장 HD 웹캠".into(),
                    astra: false,
                });
                self.view.snap(42., 6.);
            }
            "--capture-live" => {
                self.tab = Tab::Camera;
                self.live = true;
                self.settings.show_outline = true;
                self.view.snap(45., 6.);
                let f = &mut self.feed;
                f.devices.push(Device {
                    index: 0,
                    name: "내장 HD 웹캠".into(),
                    astra: false,
                });
                f.running = true;
                f.hidden = true;
                let mut upright = self.examples[0].1.clone();
                upright.aligned = true;
                upright.values[pose::MESH] = Some(0.);
                f.cal = Calibration::start(false);
                let defaults = Settings::default();
                for i in 0..=16 {
                    upright.t = i * 100;
                    f.cal.push(&upright, false);
                }
                f.cal.skip();
                // Feed 18s of moderate forward-head lean so the live verdict ring,
                // blue outline, zone bars, and sustained-nudge countdown are all visible!
                let mut leaned = self.examples[1].1.clone();
                leaned.aligned = true;
                leaned.values[pose::MESH] = Some(-6.);
                for i in 0..=180 {
                    let mut s = leaned.clone();
                    s.t = 2000 + i * 100;
                    f.ingest_with(s, &defaults, false);
                }
            }
            "--capture-dark-splash" => {
                self.settings.dark_mode = true;
                self.splash = Splash::frozen_at(1.75);
            }
            "--capture-dark-home" => {
                self.settings.dark_mode = true;
                self.tab = Tab::Camera;
                self.live = true;
                self.feed.devices.push(Device {
                    index: 0,
                    name: "내장 HD 웹캠".into(),
                    astra: false,
                });
                self.view.snap(42., 6.);
            }
            "--capture-dark-settings" => {
                self.settings.dark_mode = true;
                self.tab = Tab::Camera;
                self.live = true;
                self.feed.devices.push(Device {
                    index: 0,
                    name: "내장 HD 웹캠".into(),
                    astra: false,
                });
                self.settings_open = true;
                self.settings_tab = 0;
            }
            "--capture-dark-report" => {
                self.settings.dark_mode = true;
                self.fixture("--capture-report");
            }
            "--capture-outline" => {
                self.tab = Tab::Examples;
                self.live = false;
                self.index = 1;
                self.settings.show_outline = true;
                self.view.snap(63., 7.);
            }
            "--capture-report"
            | "--capture-report-today"
            | "--capture-report-month"
            | "--capture-report-dd" => {
                self.tab = Tab::Reports;
                self.live = false;
                self.report_period = match name {
                    "--capture-report-today" => 0,
                    "--capture-report-month" => 2,
                    "--capture-report-dd" => 3,
                    _ => 1,
                };
                if name == "--capture-report-dd" {
                    let today = ((store::now_unix() + 9 * 3600) / 86_400) as i64;
                    self.report_cal_all_time = false;
                    self.report_cal_start_day = Some(today - 13);
                    self.report_cal_end_day = Some(today);
                    self.report_cal_draft_start = Some(today - 13);
                    self.report_cal_draft_end = Some(today);
                    self.report_custom_open = true;
                }
                self.settings.save_sessions = true;
                let now = store::now_unix();
                let day = 86_400u64;
                let make_sess = |id: u64, days_ago: u64, mins: u64, over_neck_pct: f32, shown: u32, rec: u32| {
                    let obs = mins * 60_000;
                    let on = (obs as f32 * over_neck_pct) as u64;
                    SessionRecord {
                        id,
                        started_unix: now.saturating_sub(days_ago * day + 3600),
                        duration_ms: obs + 40_000,
                        observed_ms: obs,
                        valid_ms: [obs, obs, obs, obs, obs, obs, obs],
                        over_ms: [
                            on,
                            (on as f32 * 0.65) as u64,
                            (on as f32 * 0.35) as u64,
                            (on as f32 * 0.18) as u64,
                            (on as f32 * 0.30) as u64,
                            (on as f32 * 0.14) as u64,
                            (on as f32 * 0.22) as u64,
                        ],
                        peak_deg: [12. + over_neck_pct * 38., 10. + over_neck_pct * 24., 8.5, 4.7, 7.6, 5.1, 6.9],
                        episodes: [shown, shown / 2, 1, 0, 1, 0, 0],
                        nudges_shown: shown,
                        nudges_recovered: rec,
                        nudges_dismissed: shown.saturating_sub(rec),
                        nudges_snoozed: 0,
                        recovery_ms_total: rec as u64 * 4_500,
                        ..Default::default()
                    }
                };
                self.sessions = vec![
                    make_sess(1, 18, 35, 0.24, 5, 4),
                    make_sess(2, 11, 42, 0.19, 4, 3),
                    make_sess(3, 6, 38, 0.22, 4, 3),
                    make_sess(4, 5, 50, 0.16, 3, 3),
                    make_sess(5, 3, 44, 0.14, 3, 3),
                    make_sess(6, 2, 32, 0.11, 2, 2),
                    make_sess(7, 1, 48, 0.09, 2, 2),
                    make_sess(8, 0, 36, 0.08, 1, 1),
                ];
            }
            "--capture-compare" | "--capture-pair" | "--capture-pin" => {
                self.tab = Tab::Examples;
                self.live = false;
                self.index = if name == "--capture-pin" { 1 } else { 2 };
                self.view.snap(90., 0.);
                self.bones = name == "--capture-compare";
            }
            "--capture-idle" | "--capture-frame" | "--capture-review" | "--capture-resume" => {
                self.tab = Tab::Camera;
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
                let defaults = Settings::default();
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
                    f.ingest_with(s, &defaults, false);
                }
                f.history.toggle();
            }
            _ => (),
        }
    }
}
