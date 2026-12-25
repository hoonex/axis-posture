#![windows_subsystem = "windows"]
mod brand;
mod calibration;
mod engine;
mod fixtures;
mod glass;
mod graphics;
mod guide;
mod history;
mod motion;
mod nudge;
mod popup;
mod pose;
mod store;
#[cfg(test)]
mod tests;
mod tray;
mod ui;
mod verdict;
use crate::{
    brand::Splash,
    calibration::{Calibration, Stage},
    engine::Engine,
    glass::GlassRenderer,
    graphics::Renderer,
    motion::{Follow, View},
    nudge::Monitor,
    popup::{NudgePopup, PopupAction},
    pose::{Pose, Sample},
    store::{SessionRecord, Settings},
    tray::{BgSession, TrayCommand, TrayHost},
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use eframe::{
    egui::{self, ColorImage, Context, TextureHandle, ViewportCommand},
    glow,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    env, fs,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Camera,
    Reports,
    Examples,
}

fn root() -> PathBuf {
    let mut p = env::current_exe().unwrap().parent().unwrap().to_owned();
    if p.ends_with("target/release") || p.ends_with("target/debug") {
        p = p.parent().unwrap().parent().unwrap().to_owned()
    }
    p
}
fn examples() -> Vec<(String, Sample)> {
    let data: Value =
        serde_json::from_str(include_str!("../contracts/pose-cases-v1.json")).unwrap();
    data.as_array()
        .unwrap()
        .iter()
        .map(|m| (m["name"].as_str().unwrap().to_string(), Sample::read(m)))
        .collect()
}
#[derive(Deserialize, PartialEq)]
struct Device {
    index: u32,
    name: String,
    astra: bool,
}
fn texture(ctx: &Context, dest: &mut Option<TextureHandle>, field: &Value) {
    let image = field
        .as_str()
        .and_then(|s| STANDARD.decode(s).ok())
        .and_then(|b| image::load_from_memory_with_format(&b, image::ImageFormat::Jpeg).ok());
    if let Some(im) = image {
        let rgb = im.to_rgb8();
        let data = ColorImage::from_rgb([im.width() as usize, im.height() as usize], &rgb);
        if let Some(t) = dest {
            t.set(data, Default::default())
        } else {
            *dest = Some(ctx.load_texture("preview", data, Default::default()))
        }
    } else {
        *dest = None
    }
}
#[derive(Default)]
pub(crate) struct Feed {
    pub(crate) devices: Vec<Device>,
    pub(crate) device: usize,
    pub(crate) scanning: bool,
    pub(crate) autostart: bool,
    pub(crate) history: history::History,
    pub(crate) monitor: Monitor,
    pub(crate) depth: bool,
    pub(crate) side: bool,
    pub(crate) running: bool,
    pub(crate) paused: bool,
    pub(crate) hidden: bool,
    pub(crate) epoch: u64,
    pub(crate) revision: u64,
    pub(crate) sequence: u64,
    pub(crate) sent_hz: u64,
    pub(crate) pins: Vec<[f32; 2]>,
    pub(crate) cal: Calibration,
    pub(crate) sample: Option<Sample>,
    pub(crate) packet: Value,
    pub(crate) rgb: Option<TextureHandle>,
    pub(crate) z: Option<TextureHandle>,
    pub(crate) last: Option<Instant>,
    pub(crate) fps: f32,
    pub(crate) error: String,
}
impl Feed {
    fn catalog(&mut self, mut devices: Vec<Device>) {
        if self.running {
            return;
        }
        self.scanning = false;
        devices.sort_by_key(|d| !d.astra);
        // Keep an explicit camera choice and the depth toggle on refresh.
        // DirectShow can reassign device indices when another camera is unplugged.
        let previous = self.devices.get(self.device).and_then(|old| {
            devices.iter().position(|d| d == old).or_else(|| {
                devices
                    .iter()
                    .position(|d| d.name == old.name && d.astra == old.astra)
            })
        });
        self.device = previous.unwrap_or_default();
        if previous.is_none() {
            self.depth = devices.first().is_some_and(|d| d.astra);
        }
        self.devices = devices;
        self.error = if self.devices.is_empty() {
            "연결된 카메라가 없습니다".into()
        } else {
            String::new()
        };
    }
    pub(crate) fn blank(&mut self) {
        self.history = Default::default();
        self.rgb = None;
        self.z = None;
        self.packet = Value::Null;
        self.sample = None;
        self.last = None;
        self.fps = 0.;
    }
    pub(crate) fn target_hz(&self, settings: &Settings, background: bool) -> u64 {
        if self.cal.stage != Stage::Ready {
            return if settings.speed_mode == 1 { 10 } else { 30 };
        }
        match settings.speed_mode {
            1 => 2,
            2 => 30,
            // Smart Auto: silky 30Hz while actively adjusting in foreground, 10Hz steady foreground,
            // and 2Hz ultra-low-power only while parked in the background tray!
            3 => {
                if background {
                    if self.monitor.is_steady() { 2 } else { 10 }
                } else if self.monitor.is_steady() {
                    10
                } else {
                    30
                }
            }
            _ => 10,
        }
    }
    #[cfg(test)]
    fn ingest(&mut self, s: Sample) {
        self.ingest_with(s, &Settings::default(), false);
    }
    pub(crate) fn ingest_with(&mut self, s: Sample, settings: &Settings, background: bool) {
        let blocked = self.pins.len() == 2 && (s.values[10].is_none() || s.values[11].is_none());
        let was_ready = self.cal.ready().is_some();
        self.cal.push(&s, blocked);
        if let Some(reference) = self.cal.ready() {
            if !was_ready && self.monitor.started_unix == 0 {
                self.monitor.reset(self.side, self.cal.only);
            }
            let rel_pose = Pose::make(&s, Some(reference), true, 0.);
            let hz = self.target_hz(settings, background);
            self.history.push_at(s.t, rel_pose.clone(), hz);
            self.monitor.push(s.t, &rel_pose, settings, hz);
        }
        self.sample = Some(s);
    }
    fn blocked(&self) -> bool {
        self.pins.len() == 2
            && self
                .sample
                .as_ref()
                .is_none_or(|s| s.values[10].is_none() || s.values[11].is_none())
    }
    fn ready(&self, only: bool) -> bool {
        !self.blocked() && self.sample.as_ref().is_some_and(|s| s.can_start(only))
    }
    pub(crate) fn current(&self, relative: bool) -> Pose {
        if let Some(p) = self.history.chosen() {
            return p.pose.clone();
        }
        if let (Some(s), Some(r)) = (&self.sample, self.cal.ready()) {
            Pose::make(s, Some(r), relative || self.history.open, 0.)
        } else {
            Pose {
                visible: self.sample.as_ref().map_or([false; 6], |s| s.visible),
                ..Default::default()
            }
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub(crate) enum ThemeWipe {
    Armed {
        origin: egui::Pos2,
        to_dark: bool,
        captured: bool,
    },
    Active {
        origin: egui::Pos2,
        started: Instant,
        to_dark: bool,
    },
}

struct App {
    render: Arc<Renderer>,
    glass: Arc<GlassRenderer>,
    popup: Option<NudgePopup>,
    tray: Option<TrayHost>,
    engine: Option<Engine>,
    feed: Feed,
    tab: Tab,
    live: bool,
    relative: bool,
    examples: Vec<(String, Sample)>,
    index: usize,
    nod: f32,
    comparison: Option<(usize, Pose)>,
    blend: Option<(Instant, Pose)>,
    view: View,
    welcome_view: View,
    follow: Follow,
    lines: bool,
    bones: bool,
    bone_lines: bool,
    details_open: bool,
    settings: Settings,
    sessions: Vec<SessionRecord>,
    report_notice: String,
    report_period: usize,
    report_custom_open: bool,
    report_cal_year: i32,
    report_cal_month: u32,
    report_cal_ym_mode: bool,
    report_cal_all_time: bool,
    report_cal_start_day: Option<i64>,
    report_cal_end_day: Option<i64>,
    report_cal_draft_start: Option<i64>,
    report_cal_draft_end: Option<i64>,
    splash: Splash,
    pending_onboarding: bool,
    help: bool,
    guide_tab: usize,
    guide_step: usize,
    tour_rects: ui::TourRects,
    tour_done: [bool; 4],
    settings_open: bool,
    settings_tab: usize,
    theme_wipe: Option<ThemeWipe>,
    hidden_to_tray: bool,
    force_quit: bool,
    testing: bool,
    capture: Option<String>,
    started: Instant,
    tab_switched_at: Instant,
    requested: bool,
    smoke_frames: usize,
    click_state: u8,
}
impl App {
    fn new(cc: &eframe::CreationContext) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let ctx = &cc.egui_ctx;
        ui::fonts(ctx);
        let gl = cc.gl.as_ref().ok_or("OpenGL unavailable")?;
        let render = Arc::new(Renderer::new(gl)?);
        let glass = Arc::new(GlassRenderer::new(gl)?);
        let capture = env::args().find(|a| {
            matches!(
                a.as_str(),
                "--capture-demo"
                    | "--capture-nod"
                    | "--capture-setup"
                    | "--capture-motion"
                    | "--capture-end"
                    | "--capture-small"
                    | "--capture-bones"
                    | "--capture-bend"
                    | "--capture-return"
                    | "--capture-review"
                    | "--capture-resume"
                    | "--capture-compare"
                    | "--capture-pin"
                    | "--capture-pair"
                    | "--capture-frame"
                    | "--capture-idle"
                    | "--capture-splash"
                    | "--capture-splash-mid"
                    | "--capture-onboarding"
                    | "--capture-setup-nudge"
                    | "--capture-setup-wizard"
                    | "--capture-slider-active"
                    | "--capture-tour"
                    | "--capture-settings"
                    | "--capture-settings-adv"
                    | "--capture-report"
                    | "--capture-report-today"
                    | "--capture-report-month"
                    | "--capture-report-dd"
                    | "--capture-dark-home"
                    | "--capture-dark-settings"
                    | "--capture-dark-report"
                    | "--capture-dark-splash"
                    | "--capture-outline"
                    | "--capture-home"
                    | "--capture-live"
            )
        });
        let testing = capture.is_none() && env::args().any(|a| a == "--self-test");
        let isolated = capture.is_some() || testing;
        let no_splash = env::args().any(|a| a == "--no-splash");
        let settings = if isolated {
            Settings {
                onboarding_done: true,
                show_outline: false,
                ..Default::default()
            }
        } else {
            store::load_settings()
        };
        let sessions = if isolated {
            Vec::new()
        } else {
            store::load_sessions(settings.retention_days)
        };
        let show_splash = !isolated && !no_splash && !settings.quiet_motion;
        let pending_onboarding = !isolated && !settings.onboarding_done;
        let popup = (!isolated).then(|| NudgePopup::new(ctx));
        let tray = (!isolated).then(|| TrayHost::new(ctx));

        // Normal launch opens directly on the clean Camera-First Live workspace.
        let mut app = Self {
            render,
            glass,
            popup,
            tray,
            engine: None,
            feed: Feed::default(),
            tab: Tab::Camera,
            live: true,
            relative: true,
            examples: examples(),
            index: 1,
            nod: 0.,
            comparison: None,
            blend: None,
            view: View::new(42., 6.),
            welcome_view: View::new(48., 6.),
            follow: Follow::default(),
            lines: false,
            bones: false,
            bone_lines: false,
            details_open: false,
            settings,
            sessions,
            report_notice: String::new(),
            report_period: 1,
            report_custom_open: false,
            report_cal_year: 0,
            report_cal_month: 0,
            report_cal_ym_mode: false,
            report_cal_all_time: false,
            report_cal_start_day: None,
            report_cal_end_day: None,
            report_cal_draft_start: None,
            report_cal_draft_end: None,
            splash: Splash::start(show_splash),
            pending_onboarding,
            help: pending_onboarding && !show_splash,
            guide_tab: 0,
            guide_step: 0,
            tour_rects: Default::default(),
            tour_done: [false; 4],
            settings_open: false,
            settings_tab: 0,
            theme_wipe: None,
            hidden_to_tray: false,
            force_quit: false,
            testing,
            capture,
            started: Instant::now(),
            tab_switched_at: Instant::now(),
            requested: false,
            smoke_frames: 0,
            click_state: 0,
        };
        if !isolated {
            // Pre-scan connected cameras asynchronously so 1-click Start is instant.
            app.scan(ctx);
        }
        if app.testing {
            app.scan(ctx);
        }
        if let Some(name) = app.capture.clone() {
            app.fixture(&name);
            if name == "--capture-frame" {
                app.feed.rgb = Some(ctx.load_texture(
                    "synthetic",
                    ColorImage::new([4, 3], egui::Color32::from_rgb(38, 63, 66)),
                    Default::default(),
                ));
            }
        }
        if matches!(
            app.capture.as_deref(),
            Some("--capture-setup" | "--capture-small")
        ) {
            app.tab = Tab::Camera;
            app.live = true;
            app.feed.running = true;
            app.feed.cal.stage = Stage::Nod(0);
            app.feed.sample = Some(app.examples[0].1.clone());
            app.feed.cal.progress = 0.47;
            if app.capture.as_deref() == Some("--capture-small") {
                app.feed.devices.push(Device {
                    index: 0,
                    name: String::new(),
                    astra: true,
                });
                app.feed.depth = true;
                app.feed.pins = vec![[0.5, 0.3], [0.5, 0.7]];
            }
        } else if matches!(
            app.capture.as_deref(),
            Some("--capture-bones" | "--capture-bend" | "--capture-return")
        ) {
            app.tab = Tab::Examples;
            app.live = false;
            app.lines = app.capture.as_deref() != Some("--capture-return");
            app.index = if app.capture.as_deref() == Some("--capture-bend") {
                2
            } else {
                0
            };
            let yaw = if app.index == 2 { 90. } else { 142. };
            app.view.snap(yaw, 0.);
        } else if app.capture.as_deref() == Some("--capture-nod") {
            app.tab = Tab::Examples;
            app.live = false;
            app.lines = true;
            app.index = 0;
            app.nod = -25.;
            app.view.snap(90., 0.);
        } else if matches!(
            app.capture.as_deref(),
            Some("--capture-demo" | "--capture-end" | "--capture-motion")
        ) {
            app.tab = Tab::Examples;
            app.live = false;
            app.lines = true;
            app.view.snap(63., 7.);
        }
        Ok(app)
    }
    fn isolated(&self) -> bool {
        self.capture.is_some() || self.testing
    }
    fn persist_settings(&self) {
        if !self.isolated() {
            let _ = store::save_settings(&self.settings);
        }
    }
    pub(crate) fn toggle_theme(&mut self, ctx: &Context, origin: egui::Pos2) {
        let to_dark = !self.settings.dark_mode;
        if self.settings.quiet_motion || self.capture.is_some() {
            self.settings.dark_mode = to_dark;
            self.persist_settings();
            ctx.request_repaint();
            return;
        }
        self.theme_wipe = Some(ThemeWipe::Armed {
            origin,
            to_dark,
            captured: false,
        });
        ctx.request_repaint();
    }
    fn persist_sessions(&self) {
        if !self.isolated() {
            let _ = store::save_sessions(&self.sessions);
        }
    }
    fn trigger_nudge_preview(&mut self) {
        let pose = if self.live && self.feed.cal.ready().is_some() {
            self.feed.current(true)
        } else {
            let mut p = Pose::make(&self.examples[1].1, None, false, 0.);
            p.change[0] = Some(14.5);
            p
        };
        self.feed.monitor.trigger_preview(pose, 0);
    }
    fn sync_rate(&mut self) {
        if !self.feed.running {
            return;
        }
        let hz = self.feed.target_hz(&self.settings, self.hidden_to_tray);
        if hz != self.feed.sent_hz {
            self.feed.sent_hz = hz;
            let epoch = self.feed.epoch;
            self.send(json!({"action":"rate","epoch":epoch,"hz":hz}));
        }
    }
    fn send(&mut self, m: Value) {
        if let Some(e) = self.engine.as_mut() {
            e.send(m)
        }
    }
    fn pause(&mut self) {
        if !self.feed.running {
            return;
        }
        self.feed.epoch += 1;
        self.send(json!({"action":"stop","epoch":self.feed.epoch}));
        if let Some(popup) = self.popup.as_mut() {
            popup.hide();
        }
        let f = &mut self.feed;
        f.running = false;
        f.paused = true;
        f.sent_hz = 0;
        f.rgb = None;
        f.z = None;
        f.packet = Value::Null;
        f.sample = None;
        f.last = None;
        f.fps = 0.;
        f.cal = Calibration::default();
        self.follow.clear();
    }
    fn resume_capture(&mut self) {
        self.feed.paused = false;
        self.start();
    }
    fn stop(&mut self) {
        if self.feed.running || self.feed.paused {
            if self.settings.save_sessions && !self.isolated() {
                let next_id = self.sessions.iter().map(|s| s.id).max().unwrap_or(0) + 1;
                if let Some(rec) = self.feed.monitor.finalize(next_id) {
                    self.sessions.push(rec);
                    self.persist_sessions();
                }
            }
            if self.feed.running {
                self.feed.epoch += 1;
                self.send(json!({"action":"stop","epoch":self.feed.epoch}))
            }
        }
        if let Some(popup) = self.popup.as_mut() {
            popup.hide();
        }
        let f = &mut self.feed;
        f.running = false;
        f.paused = false;
        f.autostart = false;
        f.sent_hz = 0;
        f.blank();
        f.cal = Calibration::default();
        f.monitor = Monitor::default();
        f.pins.clear();
        f.error.clear();
        self.follow.clear();
    }
    fn select_tab(&mut self, ctx: &Context, tab: Tab) {
        if tab == self.tab {
            return;
        }
        if self.tab == Tab::Camera && (self.feed.running || self.feed.paused) {
            self.stop();
        }
        self.tab = tab;
        self.live = tab == Tab::Camera;
        self.tab_switched_at = Instant::now();
        self.comparison = None;
        self.blend = None;
        self.follow.clear();
        self.home();
        if tab == Tab::Camera && self.feed.devices.is_empty() && !self.isolated() {
            self.scan(ctx);
        }
    }
    fn scan(&mut self, ctx: &Context) {
        if self.feed.scanning || self.feed.running {
            return;
        }
        if self.engine.is_none() {
            match Engine::open(&root(), ctx.clone()) {
                Ok(e) => self.engine = Some(e),
                Err(_) => {
                    self.feed.error =
                        "인식 엔진을 열 수 없습니다. 앱과 engine 폴더를 확인하세요.".into();
                    return;
                }
            }
        }
        self.feed.scanning = true;
        self.feed.error.clear();
        self.send(json!({"action":"devices"}))
    }
    fn start_or_scan(&mut self, ctx: &Context) {
        if !self.feed.devices.is_empty() && self.engine.is_some() {
            self.start();
        } else {
            self.feed.autostart = true;
            self.scan(ctx);
        }
    }
    fn home(&mut self) {
        let (yaw, tilt) = self.home_angles();
        self.view.reset_view(yaw, tilt);
    }
    fn home_angles(&self) -> (f32, f32) {
        if !self.live {
            (63., 7.)
        } else if !self.feed.running && !self.feed.paused {
            (42., 6.)
        } else if self.feed.side {
            (90., 0.)
        } else {
            (0., 0.)
        }
    }
    /// Living gentle preview pose shown on the Camera-First Idle Hero screen
    /// so the app communicates 3D posture tracking the instant it opens.
    fn idle_hero_pose(&self, ctx: &Context) -> Pose {
        let upright = Pose::make(&self.examples[0].1, None, false, 0.);
        if self.settings.quiet_motion
            || matches!(
                self.capture.as_deref(),
                Some("--capture-home" | "--capture-dark-home")
            )
        {
            let leaned = Pose::make(&self.examples[1].1, None, false, 0.);
            return upright.blend(&leaned, 0.42);
        }
        // Pause idle background animation when a full-screen wizard, modal, or splash covers the home screen!
        let covered = self.settings_open || self.splash.is_active() || (self.help && self.guide_step <= 2);
        if covered {
            let leaned = Pose::make(&self.examples[1].1, None, false, -6.);
            return upright.blend(&leaned, 0.36);
        }
        let t = self.started.elapsed().as_secs_f32();
        let wave = (0.5 - 0.5 * (t * 0.65).cos()).powf(1.6) * 0.48;
        let leaned = Pose::make(&self.examples[1].1, None, false, -6.);
        ctx.request_repaint_after(Duration::from_millis(33));
        upright.blend(&leaned, wave)
    }
    fn choose(&mut self, i: usize) {
        let from = self.displayed();
        self.index = i;
        self.nod = 0.;
        self.blend = Some((Instant::now(), from))
    }
    fn compare(&mut self) {
        if self.comparison.take().is_none() {
            // Start with a vertical reference and let the user pin any example.
            let i = usize::from(self.index == 0 && self.nod == 0.);
            self.comparison = Some((i, Pose::make(&self.examples[i].1, None, false, 0.)));
        }
    }
    fn displayed(&self) -> Pose {
        let pose = self.current();
        if let Some((start, from)) = &self.blend {
            let t = start.elapsed().as_secs_f32() / 0.38;
            if t < 1. {
                return from.blend(&pose, t * t * (3. - 2. * t));
            }
        }
        pose
    }
    fn current(&self) -> Pose {
        if self.live {
            return self.feed.current(self.relative);
        }
        Pose::make(&self.examples[self.index].1, None, false, self.nod)
    }
    fn start(&mut self) {
        let f = &mut self.feed;
        if f.scanning || f.running || self.engine.is_none() {
            return;
        }
        let Some(dev) = f.devices.get(f.device) else {
            return;
        };
        f.autostart = false;
        f.paused = false;
        f.epoch += 1;
        f.revision = 0;
        f.sent_hz = 10;
        f.running = true;
        f.error.clear();
        self.relative = true;
        let m = json!({"action":"start","epoch":f.epoch,"index":dev.index,"depth":f.depth&&dev.astra,"preview":!f.hidden,"profile":f.side});
        self.send(m);
        self.home();
    }
    fn reset(&mut self, only: Option<bool>) {
        let f = &mut self.feed;
        f.revision += 1;
        f.error.clear();
        if only.is_none() || f.pins.len() != 2 {
            f.pins.clear();
            f.sequence += 1
        }
        f.cal = only.map(Calibration::start).unwrap_or_default();
        f.monitor = Monitor::default();
        f.blank();
        self.follow.clear();
        let revision = f.revision;
        self.send(json!({"action":"reset","revision":revision}));
        self.sync_rate();
    }
    fn pin(&mut self, point: Option<[f32; 2]>) {
        let f = &mut self.feed;
        if let Some([x, y]) = point {
            if !(0.02..=0.98).contains(&x)
                || !(0.02..=0.98).contains(&y)
                || f.pins.len() >= 2
                || f.pins.first().is_some_and(|p| y < p[1] + 0.05)
            {
                return;
            }
            f.pins.push([x, y]);
        } else {
            f.pins.clear()
        }
        f.sequence += 1;
        if let Some(s) = &mut f.sample {
            s.values[10] = None;
            s.values[11] = None;
        }
        let [x, y] = f.pins.first().copied().unwrap_or_default();
        let [u, v] = f.pins.get(1).copied().unwrap_or_default();
        let m = json!({"action":"targets","sequence":f.sequence,"epoch":f.epoch,"pins":[x,y,u,v]});
        self.send(m)
    }
    fn receive(&mut self, ctx: &Context, m: Value) {
        if m["epoch"].as_u64().is_some_and(|e| e != self.feed.epoch) {
            return;
        }
        if let Some(msg) = m["error"].as_str() {
            if m["disconnected"] == true {
                self.engine = None;
                self.feed.scanning = false;
                self.feed.autostart = false;
                self.feed.devices.clear();
            }
            self.stop();
            self.feed.error = msg.to_owned();
            return;
        }
        let f = &mut self.feed;
        if m["devices"].is_array() {
            f.catalog(serde_json::from_value(m["devices"].clone()).unwrap_or_default());
            if f.autostart && !f.devices.is_empty() {
                self.start();
            } else {
                self.feed.autostart = false;
            }
            return;
        }
        if f.running
            && m["preview_only"] == true
            && m["revision"].as_u64() == Some(f.revision)
        {
            if !f.hidden {
                texture(ctx, &mut f.rgb, &m["jpg"]);
            }
            f.last = Some(Instant::now());
            return;
        }
        if !f.running || m["revision"].as_u64() != Some(f.revision) || !m["analysis"].is_object() {
            return;
        }
        let mut s = Sample::read(&m);
        if f.sample.as_ref().is_some_and(|p| s.t <= p.t) {
            return;
        }
        if f.side && s.side.is_some() && f.cal.side().is_some() && f.cal.side() != s.side {
            self.reset(None);
            return;
        }
        if f.pins.is_empty() || m["depth"]["sequence"].as_u64() != Some(f.sequence) {
            s.values[10] = None;
            s.values[11] = None
        }
        if let Some(prev) = &f.sample {
            if s.t > prev.t {
                let interval = (s.t - prev.t) as f32;
                f.fps = if f.fps == 0. {
                    1000. / interval
                } else {
                    1000. / (0.88 * 1000. / f.fps + 0.12 * interval)
                }
            }
        }
        if !f.hidden {
            texture(ctx, &mut f.rgb, &m["jpg"]);
            texture(ctx, &mut f.z, &m["depth"]["jpg"])
        }
        f.ingest_with(s, &self.settings, false);
        f.packet = m;
        f.last = Some(Instant::now());
        f.error.clear();
        if self.testing && f.rgb.is_some() && f.z.is_some() {
            self.smoke_frames += 1
        }
        self.sync_rate();
    }
    fn enter_background(&mut self, hide_window: bool) {
        if self.isolated() || !self.feed.running || self.tray.is_none() {
            return;
        }
        let parked = self.tray.as_ref().is_some_and(|t| t.is_parked());
        if !parked {
            // Stop JPEG preview encoding while hidden/minimized to save CPU & memory.
            if !self.feed.hidden {
                if let Some(e) = self.engine.as_mut() {
                    e.send(json!({"action":"preview","show":false}));
                }
            }
            let mut preview_pose = Pose::make(&self.examples[1].1, None, false, 0.);
            preview_pose.change[0] = Some(14.5);
            let session = BgSession {
                engine: self.engine.take(),
                feed: std::mem::take(&mut self.feed),
                settings: self.settings.clone(),
                popup: self.popup.take(),
                render: self.render.clone(),
                preview_pose,
                sessions: self.sessions.clone(),
                sessions_dirty: false,
            };
            if let Some(tray) = self.tray.as_ref() {
                tray.park_background(session);
            }
        }
        if let Some(tray) = self.tray.as_mut() {
            tray.update_status(true, false);
            if hide_window && tray.hide_main_to_tray() {
                self.hidden_to_tray = true;
            }
        }
    }
    fn exit_background(&mut self) {
        let Some(bg) = self.tray.as_ref().and_then(|t| t.take_background()) else {
            return;
        };
        self.engine = bg.engine;
        self.feed = bg.feed;
        self.popup = bg.popup;
        if bg.sessions_dirty {
            self.sessions = bg.sessions;
        }
        self.hidden_to_tray = false;
        if self.feed.running && !self.feed.hidden {
            self.send(json!({"action":"preview","show":true}));
        }
    }
    fn poll(&mut self, ctx: &Context) {
        if let Some(cmd) = self.tray.as_ref().and_then(|t| t.take_command()) {
            match cmd {
                TrayCommand::Open => {
                    self.hidden_to_tray = false;
                    self.exit_background();
                }
                TrayCommand::PreviewNudge => {
                    self.exit_background();
                    self.trigger_nudge_preview();
                }
                TrayCommand::TogglePause => {
                    self.hidden_to_tray = false;
                    self.exit_background();
                    if self.feed.running {
                        self.pause();
                    } else if self.feed.paused {
                        self.resume_capture();
                    }
                }
                TrayCommand::Quit => {
                    self.force_quit = true;
                    self.hidden_to_tray = false;
                    self.exit_background();
                    self.stop();
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
        }

        // Intercept OS close button / Alt+F4 when background measurement is active.
        if ctx.input(|i| i.viewport().close_requested())
            && !self.force_quit
            && self.settings.background_run
            && self.feed.running
            && !self.isolated()
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.enter_background(true);
            return;
        }

        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if minimized && self.settings.background_run && self.feed.running && !self.isolated() {
            self.enter_background(false);
            return;
        }
        if !minimized && !self.hidden_to_tray && self.tray.as_ref().is_some_and(|t| t.is_parked()) {
            self.exit_background();
        }
        if let Some(tray) = self.tray.as_mut() {
            tray.update_status(self.feed.running, self.feed.paused);
        }

        if let Some(action) = self.popup.as_ref().and_then(|p| p.take_action()) {
            match action {
                PopupAction::Dismiss => self.feed.monitor.dismiss(false),
                PopupAction::Snooze => self.feed.monitor.dismiss(true),
            }
        }
        let events: Vec<_> = self
            .engine
            .as_ref()
            .map(|e| e.rx.try_iter().collect())
            .unwrap_or_default();
        for (arrived, m) in events {
            let droppable = m.get("analysis").is_some() || m.get("preview_only").is_some();
            if !droppable || arrived.elapsed() < Duration::from_millis(250) {
                self.receive(ctx, m)
            }
        }
        let f = &mut self.feed;
        if f.running {
            let timeout = if f.sent_hz <= 2 { 1900 } else { 1100 };
            if f.last
                .is_some_and(|t| t.elapsed() > Duration::from_millis(timeout))
            {
                f.blank();
                f.cal.interrupt("");
                f.error = "영상 신호 대기 중".into()
            }
            ctx.request_repaint_after(Duration::from_millis(180));
        }
        if let Some(popup) = self.popup.as_mut() {
            popup.update(&self.render.model, &self.feed.monitor, &self.settings);
        }
    }
    fn checks(&mut self, ctx: &Context) {
        if let Some(name) = &self.capture {
            ctx.request_repaint();
            let after = match name.as_str() {
                "--capture-motion" => 730,
                "--capture-pin" => 2450,
                "--capture-end" | "--capture-bones" | "--capture-bend" => 1250,
                "--capture-return" | "--capture-resume" => 1900,
                "--capture-review" | "--capture-compare" | "--capture-pair" => 1350,
                _ => 900,
            };
            if !self.requested && self.started.elapsed() > Duration::from_millis(after) {
                self.requested = true;
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            if let Some(im) = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let egui::Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            }) {
                let dir = root().join("test-artifacts");
                fs::create_dir_all(&dir).expect("capture directory");
                self.verify_fixture(name);
                let data: Vec<u8> = im.pixels.iter().flat_map(|c| c.to_array()).collect();
                image::save_buffer(
                    dir.join(format!("{}.png", &name[2..])),
                    &data,
                    im.width() as u32,
                    im.height() as u32,
                    image::ColorType::Rgba8,
                )
                .expect("save capture");
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        if !self.testing {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(80));
        if !self.feed.running && !self.feed.devices.is_empty() && self.feed.error.is_empty() {
            self.start()
        }
        if self.smoke_frames >= 30
            || self.started.elapsed() > Duration::from_secs(35)
            || !self.feed.error.is_empty()
        {
            self.testing = false;
            let log = if self.smoke_frames >= 30
                && self.feed.cal.stage == Stage::Frame
                && self.feed.fps > 0.
            {
                format!("PASS Rust OpenGL, {} examples, {} RGB + depth frames, calibration gate, {:.1} fps",self.examples.len(),self.smoke_frames,self.feed.fps)
            } else {
                format!(
                    "FAIL {} {}",
                    self.feed.error, self.feed.packet["depth"]["error"]
                )
            };
            self.stop();
            let _ = fs::write(root().join("self-test.log"), log);
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
}
impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        if self.capture.is_none() {
            return;
        }
        // In capture mode only use built-in scenes. No live camera or desktop input.
        raw.events
            .retain(|e| matches!(e, egui::Event::Screenshot { .. }));
        let anatomy = matches!(
            self.capture.as_deref(),
            Some("--capture-bones" | "--capture-bend" | "--capture-return")
        );
        if !anatomy
            && !matches!(
                self.capture.as_deref(),
                Some(
                    "--capture-motion"
                        | "--capture-end"
                        | "--capture-compare"
                        | "--capture-pair"
                        | "--capture-review"
                        | "--capture-pin"
                        | "--capture-resume"
                )
            )
        {
            return;
        }
        let screen = ctx.screen_rect();
        let compact = screen.height() < 790. || screen.width() < 1040.;
        let pad = if compact { 20. } else { 32. };
        let content = screen.width() - 2. * pad;
        let gap = if compact { 16. } else { 24. };
        let title_y = if compact { 92. } else { 106. };
        let top = title_y + if compact { 32. } else { 40. };
        let right = (content * 0.31).clamp(300., 400.);

        let at = if matches!(
            self.capture.as_deref(),
            Some("--capture-review" | "--capture-resume")
        ) {
            if self.click_state >= 2 && self.capture.as_deref() == Some("--capture-resume") {
                egui::pos2(screen.right() - pad - 56., top + 16.)
            } else {
                egui::pos2(screen.right() - pad - right / 2., top + 147.)
            }
        } else if matches!(
            self.capture.as_deref(),
            Some("--capture-compare" | "--capture-pair" | "--capture-pin")
        ) {
            let offset =
                if self.capture.as_deref() == Some("--capture-pin") && self.click_state >= 2 {
                    216.
                } else {
                    64.
                };
            egui::pos2(screen.right() - pad - offset, title_y)
        } else if anatomy {
            egui::pos2(
                screen.right() - pad - right - gap - 149.,
                screen.bottom() - if compact { 149. } else { 181. },
            )
        } else {
            let pgap = 8.;
            egui::pos2(
                pad + (content + pgap) * 2.5 / 9. - pgap / 2.,
                screen.bottom() - if compact { 60. } else { 80. },
            )
        };
        let times = if matches!(
            self.capture.as_deref(),
            Some("--capture-return" | "--capture-resume" | "--capture-pin")
        ) {
            &[400, 575, 1100, 1275][..]
        } else {
            &[400, 575][..]
        };
        raw.events.push(egui::Event::PointerMoved(at));
        if self.capture.as_deref() == Some("--capture-pin")
            && self.click_state == 4
            && self.started.elapsed().as_millis() > 1625
        {
            raw.events.push(egui::Event::Key {
                key: egui::Key::ArrowRight,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            });
            self.click_state += 1;
        }
        if self.capture.as_deref() == Some("--capture-resume")
            && self.click_state == 2
            && self.started.elapsed().as_millis() > 900
        {
            assert!(
                self.feed.history.chosen().is_some(),
                "expected a historical pose before returning to live"
            );
        }
        if (self.click_state as usize) < times.len()
            && self.started.elapsed().as_millis() > times[self.click_state as usize]
        {
            raw.events.push(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: self.click_state.is_multiple_of(2),
                modifiers: Default::default(),
            });
            self.click_state += 1;
        }
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        self.draw(ctx);
        self.checks(ctx)
    }
    fn on_exit(&mut self, gl: Option<&glow::Context>) {
        self.exit_background();
        self.stop();
        self.popup = None;
        self.tray = None;
        self.engine = None;
        if let Some(gl) = gl {
            self.render.destroy(gl);
            self.glass.destroy(gl);
        }
    }
}
fn icon() -> egui::IconData {
    let im = image::load_from_memory_with_format(
        include_bytes!("../assets/axis.ico"),
        image::ImageFormat::Ico,
    )
    .unwrap()
    .into_rgba8();
    egui::IconData {
        width: im.width(),
        height: im.height(),
        rgba: im.into_raw(),
    }
}
fn main() {
    let compact = env::args().any(|a| {
        matches!(
            a.as_str(),
            "--capture-small" | "--capture-pair" | "--capture-resume" | "--capture-frame"
        )
    });
    let low_gpu = env::args().any(|a| a == "--low-gpu");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(if compact { [960., 650.] } else { [1360., 880.] })
            .with_min_inner_size([940., 650.])
            .with_maximized(!compact)
            .with_decorations(false)
            .with_icon(icon()),
        depth_buffer: 24,
        multisampling: if low_gpu { 0 } else { 4 },
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(
        "엑시스 · 상반신 자세 분석",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)?))),
    ) {
        let _ = fs::write(root().join("startup-error.log"), e.to_string());
    }
}
