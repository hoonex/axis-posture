#![windows_subsystem = "windows"]
mod calibration;
mod engine;
mod fixtures;
mod graphics;
mod history;
mod pose;
#[cfg(test)]
mod tests;
mod ui;
use crate::{
    calibration::{Calibration, Stage},
    engine::Engine,
    graphics::Renderer,
    pose::{Pose, Sample},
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
struct Feed {
    devices: Vec<Device>,
    device: usize,
    scanning: bool,
    history: history::History,
    depth: bool,
    side: bool,
    running: bool,
    hidden: bool,
    epoch: u64,
    revision: u64,
    sequence: u64,
    pins: Vec<[f32; 2]>,
    cal: Calibration,
    sample: Option<Sample>,
    packet: Value,
    rgb: Option<TextureHandle>,
    z: Option<TextureHandle>,
    last: Option<Instant>,
    fps: f32,
    error: String,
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
    fn blank(&mut self) {
        self.history = Default::default();
        self.rgb = None;
        self.z = None;
        self.packet = Value::Null;
        self.sample = None;
        self.last = None;
        self.fps = 0.;
    }
    fn ingest(&mut self, s: Sample) {
        let blocked = self.pins.len() == 2 && (s.values[10].is_none() || s.values[11].is_none());
        self.cal.push(&s, blocked);
        if let Some(reference) = self.cal.ready() {
            self.history
                .push(s.t, Pose::make(&s, Some(reference), true, 0.));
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
    fn current(&self, relative: bool) -> Pose {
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
struct App {
    render: Arc<Renderer>,
    logo: TextureHandle,
    engine: Option<Engine>,
    feed: Feed,
    live: bool,
    relative: bool,
    examples: Vec<(String, Sample)>,
    index: usize,
    nod: f32,
    comparison: Option<(usize, Pose)>,
    blend: Option<(Instant, Pose)>,
    yaw: f32,
    target: f32,
    tilt: f32,
    lines: bool,
    bones: bool,
    bone_lines: bool,
    help: bool,
    testing: bool,
    capture: Option<String>,
    started: Instant,
    requested: bool,
    smoke_frames: usize,
    click_state: u8,
}
impl App {
    fn new(cc: &eframe::CreationContext) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let ctx = &cc.egui_ctx;
        ui::fonts(ctx);
        let icon = icon();
        let logo = ctx.load_texture(
            "엑시스",
            ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            ),
            Default::default(),
        );
        let render = Arc::new(Renderer::new(cc.gl.as_ref().ok_or("OpenGL unavailable")?)?);
        let mut app = Self {
            render,
            logo,
            engine: None,
            feed: Feed::default(),
            live: false,
            relative: true,
            examples: examples(),
            index: 1,
            nod: 0.,
            comparison: None,
            blend: None,
            yaw: 63.,
            target: 63.,
            tilt: 7.,
            lines: true,
            bones: false,
            bone_lines: false,
            help: false,
            testing: env::args().any(|a| a == "--self-test"),
            capture: env::args().find(|a| {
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
                )
            }),
            started: Instant::now(),
            requested: false,
            smoke_frames: 0,
            click_state: 0,
        };
        if app.capture.is_some() {
            app.testing = false
        }
        if app.testing {
            app.mode(ctx, true)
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
            app.index = if app.capture.as_deref() == Some("--capture-bend") {
                2
            } else {
                0
            };
            app.yaw = if app.index == 2 { 90. } else { 142. };
            app.target = app.yaw;
            app.tilt = 0.;
            app.lines = app.capture.as_deref() != Some("--capture-return");
        } else if app.capture.as_deref() == Some("--capture-nod") {
            app.index = 0;
            app.nod = -25.;
            app.yaw = 90.;
            app.target = 90.;
            app.tilt = 0.;
        }
        Ok(app)
    }
    fn send(&mut self, m: Value) {
        if let Some(e) = self.engine.as_mut() {
            e.send(m)
        }
    }
    fn stop(&mut self) {
        if self.feed.running {
            self.feed.epoch += 1;
            self.send(json!({"action":"stop","epoch":self.feed.epoch}))
        }
        let f = &mut self.feed;
        f.running = false;
        f.blank();
        f.cal = Calibration::default();
        f.pins.clear();
        f.error.clear();
    }
    fn mode(&mut self, ctx: &Context, live: bool) {
        if live == self.live {
            return;
        }
        self.stop();
        self.live = live;
        self.comparison = None;
        self.blend = None;
        self.home();
        if live {
            self.scan(ctx)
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
    fn home(&mut self) {
        self.target = if !self.live {
            63.
        } else if self.feed.side {
            90.
        } else {
            0.
        };
        self.tilt = if self.live { 0. } else { 7. };
        self.yaw += 360. * ((self.target - self.yaw) / 360.).round()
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
        f.epoch += 1;
        f.revision = 0;
        f.running = true;
        f.error.clear();
        self.relative = true;
        let m = json!({"action":"start","epoch":f.epoch,"index":dev.index,"depth":f.depth&&dev.astra,"preview":!f.hidden,"profile":f.side});
        self.send(m)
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
        f.blank();
        let revision = f.revision;
        self.send(json!({"action":"reset","revision":revision}))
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
                self.feed.devices.clear();
            }
            self.stop();
            self.feed.error = msg.to_owned();
            return;
        }
        let f = &mut self.feed;
        if m["devices"].is_array() {
            f.catalog(serde_json::from_value(m["devices"].clone()).unwrap_or_default());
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
        f.ingest(s);
        f.packet = m;
        f.last = Some(Instant::now());
        f.error.clear();
        if self.testing && f.rgb.is_some() && f.z.is_some() {
            self.smoke_frames += 1
        }
    }
    fn poll(&mut self, ctx: &Context) {
        let events: Vec<_> = self
            .engine
            .as_ref()
            .map(|e| e.rx.try_iter().collect())
            .unwrap_or_default();
        for (arrived, m) in events {
            if m.get("analysis").is_none() || arrived.elapsed() < Duration::from_millis(350) {
                self.receive(ctx, m)
            }
        }
        let f = &mut self.feed;
        if f.running {
            if f.last
                .is_some_and(|t| t.elapsed() > Duration::from_millis(1100))
            {
                f.blank();
                f.cal.interrupt("");
                f.error = "영상 신호 대기 중".into()
            }
            ctx.request_repaint_after(Duration::from_millis(180));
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
        let pad = (screen.width() * 0.032).clamp(20., 68.);
        let content = screen.width() - 2. * pad;
        let gap = (content * 0.007).min(14.);
        let compact = screen.height() < 790.;
        let at = if matches!(
            self.capture.as_deref(),
            Some("--capture-review" | "--capture-resume")
        ) {
            let right = (content * 0.24).clamp(248., 365.);
            let top = if compact { 111. } else { 146. };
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
            egui::pos2(
                screen.right() - pad - offset,
                if compact { 78. } else { 100. },
            )
        } else if anatomy {
            let right = (content * 0.25).clamp(248., 365.);
            let margin = (screen.width() * 0.020).clamp(15., 40.);
            egui::pos2(
                screen.right() - pad - right - margin - 149.,
                screen.bottom() - if compact { 146. } else { 182. },
            )
        } else {
            egui::pos2(
                pad + (content + gap) * 2.5 / 9. - gap / 2.,
                screen.bottom() - if compact { 59. } else { 79. },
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
        self.stop();
        self.engine = None;
        if let Some(gl) = gl {
            self.render.destroy(gl)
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
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(if compact { [960., 650.] } else { [1360., 880.] })
            .with_min_inner_size([940., 650.])
            .with_maximized(!compact)
            .with_decorations(false)
            .with_icon(icon()),
        depth_buffer: 24,
        multisampling: 4,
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
