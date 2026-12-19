use super::*;
use crate::graphics::skeleton::Chain;
impl App {
    pub(super) fn stage(&mut self, ui: &mut Ui, r: Rect, pose: &Pose) {
        let p = ui.painter().with_clip_rect(r);
        // Soft four-corner gradient clipped by a rounded silhouette.
        let mut mesh = Mesh::default();
        mesh.colored_vertex(r.center(), rgb(0xe6efef));
        let radius = 27.;
        let inner = r.shrink(radius);
        for (j, (center, c)) in [
            (inner.right_bottom(), 0xd1dceb),
            (inner.left_bottom(), 0xb9d2d3),
            (inner.left_top(), 0xddece6),
            (inner.right_top(), 0xd1e0e8),
        ]
        .into_iter()
        .enumerate()
        {
            for i in 0..=12 {
                let t = (j as f32 + i as f32 / 12.) * std::f32::consts::FRAC_PI_2;
                mesh.colored_vertex(center + vec2(t.cos(), t.sin()) * radius, rgb(c))
            }
        }
        for i in 1..=52 {
            mesh.add_triangle(0, i, if i == 52 { 1 } else { i + 1 })
        }
        p.add(mesh);
        let f = &self.feed;
        let setup = self.live && f.cal.stage != Stage::Ready;
        let c = r.center();
        let review = f.history.chosen();
        let status = if review.is_some() {
            if self.bones {
                "기록 · 구조 예시"
            } else {
                "기록 보기"
            }
        } else if setup {
            if !f.running {
                "대기"
            } else if f.sample.is_none() {
                "연결 중"
            } else if f.cal.stage == Stage::Frame {
                "구도 확인"
            } else {
                "보정 중"
            }
        } else {
            match (pose.neck, pose.trunk) {
                (None, None) => "인식 중단",
                (Some(_), Some(_)) => "전체 인식",
                _ => "일부 인식",
            }
        };
        let status_pos = r.left_top() + vec2(24., 32.);
        let sc = if review.is_some() {
            rgb(0x365e99)
        } else if setup || status == "전체 인식" {
            TEAL
        } else {
            rgb(0xcf773c)
        };
        dot(&p, status_pos, 8., sc.gamma_multiply(0.11));
        dot(&p, status_pos, 4., sc);
        label(
            &p,
            status_pos.x + 14.,
            status_pos.y,
            if self.bones && !setup && review.is_none() {
                "구조 예시"
            } else {
                status
            },
            13.,
            DIM,
        );
        if setup {
            self.setup(ui, r);
            return;
        }
        let fixed = self.live && self.feed.side;
        if !fixed {
            let drag = ui.interact(r.shrink2(vec2(0., 58.)), Id::new("orbit"), Sense::drag());
            if drag.dragged() {
                let d = drag.drag_delta();
                self.yaw += d.x * 0.55;
                self.target = self.yaw;
                self.tilt = (self.tilt - d.y * 0.32).clamp(-24., 35.);
            }
            drag.on_hover_cursor(CursorIcon::Grab);
        }
        if (self.target - self.yaw).abs() > 0.1 {
            self.yaw += (self.target - self.yaw) * (1. - (-ui.input(|i| i.stable_dt) * 14.).exp());
            ui.ctx().request_repaint()
        } else {
            self.yaw = self.target
        }
        let body = pose;
        let show_lines = if self.bones {
            self.bone_lines
        } else {
            self.lines
        };
        let fade = ui
            .ctx()
            .animate_bool_with_time(Id::new("xray"), self.bones, 0.27);
        if let Some((index, ref base)) = self.comparison {
            let half = r.width() / 2.;
            let frame = |i: f32| area(r.left() + half * i, r.top() + 85., half, r.height() - 139.);
            let mut left = Camera::new(frame(0.), self.yaw, self.tilt, base);
            let mut right = Camera::new(frame(1.), self.yaw, self.tilt, body);
            left.match_scale(&mut right);
            line(
                &p,
                pos2(c.x, r.top() + 64.),
                pos2(c.x, r.bottom() - 70.),
                1.3,
                Color32::from_white_alpha(180),
            );
            for (i, (pose, cam, name)) in [(base, left, index), (body, right, self.index)]
                .into_iter()
                .enumerate()
            {
                let title = if i == 0 { "고정" } else { "선택" };
                let center = pos2(cam.rect.center().x, r.top() + 71.);
                fill(
                    &p,
                    box_at(center, 168., 28.),
                    10.,
                    if i == 0 {
                        Color32::from_white_alpha(190)
                    } else {
                        TEAL
                    },
                );
                text(
                    &p,
                    center,
                    C,
                    format!("{title}   ·   {}", LABELS[name]),
                    13.,
                    if i == 0 { INK } else { WHITE },
                    true,
                );
                self.paint_pose(&p, pose, cam, fade, show_lines)
            }
        } else {
            self.paint_pose(
                &p,
                body,
                Camera::new(r, self.yaw, self.tilt, body),
                fade,
                show_lines,
            );
        }
        self.controls(ui, r, pose, fixed);
    }
    fn paint_pose(&self, p: &Painter, body: &Pose, cam: Camera, fade: f32, show_lines: bool) {
        let r = cam.rect;
        let p = p.with_clip_rect(r);
        if body.neck.is_some() || body.trunk.is_some() {
            if let Some(b) = body.trunk {
                let base = -b - V::Y * 0.035;
                for j in (1..=18).rev() {
                    let f = j as f32 / 18.;
                    let w = f * (r.width() * 0.29).min(r.height() * 0.32);
                    p.add(Shape::ellipse_filled(
                        cam.screen(base),
                        vec2(w, w * 0.115),
                        Color32::from_rgba_premultiplied(2, 3, 4, 7),
                    ));
                }
                for radius in if self.tilt.abs() > 2. {
                    &[0.24, 0.34, 0.44][..]
                } else {
                    &[]
                } {
                    let ring = (0..=100)
                        .map(|i| {
                            let t = i as f32 * std::f32::consts::TAU / 100.;
                            cam.screen(base + V::new(radius * t.sin(), 0., radius * t.cos()))
                        })
                        .collect();
                    stroke(
                        &p,
                        ring,
                        1.,
                        Color32::from_rgba_premultiplied(11, 18, 19, 38),
                    );
                }
            }
            let chain = (fade > 0.).then(|| Chain::new(body));
            self.render.paint(&p, body, &cam, chain.as_ref(), fade);
            if let Some(ref chain) = chain {
                let mut labels = p.clone();
                labels.multiply_opacity(fade);
                anatomy_labels(&labels, &cam, chain)
            }
            if show_lines {
                overlay(&p, &cam, body, !self.bones)
            }
        } else {
            text(
                &p,
                r.center(),
                C,
                if self.feed.history.chosen().is_some() {
                    "이 시점에 인식된 자세가 없습니다"
                } else {
                    "상반신을 인식할 수 없습니다"
                },
                if r.width() < 360. { 14. } else { 18. },
                DIM,
                true,
            )
        }
    }
    fn controls(&mut self, ui: &mut Ui, r: Rect, pose: &Pose, fixed: bool) {
        let p = ui.painter().with_clip_rect(r);
        let c = r.center();
        if !fixed {
            let width = (r.width() - 125.).clamp(164., 242.);
            let angles = [0., 63., 90., 180.];
            let current = angles
                .iter()
                .position(|a| ((self.target - *a + 180.).rem_euclid(360.) - 180.).abs() < 0.5)
                .unwrap_or(4);
            if let Some(i) = segment(
                ui,
                area(r.right() - width - 16., r.top() + 15., width, 36.),
                "view",
                &["정면", "사선", "측면", "후면"],
                current,
                true,
            ) {
                self.target = angles[i];
                self.tilt = if i == 1 { 7. } else { 0. };
                self.yaw += 360. * ((self.target - self.yaw) / 360.).round();
                ui.ctx().request_repaint();
            }
            if btn(
                ui,
                "reset_view",
                area(r.left() + 16., r.bottom() - 50., 85., 34.),
                "시점 초기화",
                false,
                true,
                12.,
            ) {
                self.home()
            }
        }
        if btn(
            ui,
            "anatomy",
            area(r.right() - 200., r.bottom() - 50., 102., 34.),
            if self.bones {
                "겉모습 보기"
            } else {
                "구조 보기"
            },
            self.bones,
            true,
            12.,
        ) {
            self.bones = !self.bones;
            ui.ctx().request_repaint();
        }
        let lines = if self.bones {
            &mut self.bone_lines
        } else {
            &mut self.lines
        };
        if btn(
            ui,
            "lines",
            area(r.right() - 90., r.bottom() - 50., 74., 34.),
            "분석선",
            *lines,
            true,
            12.,
        ) {
            *lines = !*lines
        }
        if !self.live && pose.neck.is_some() {
            let bar = nod_bar(r);
            fill(&p, bar, 20., Color32::from_white_alpha(190));
            let y = bar.center().y;
            let track = area(bar.left() + 49., y - 12., bar.width() - 148., 24.);
            let hit = ui
                .interact(track, Id::new("nod"), Sense::click_and_drag())
                .on_hover_cursor(CursorIcon::PointingHand);
            if let Some(pointer) = hit.interact_pointer_pos() {
                self.nod = (((pointer.x - track.left()) / track.width() - 0.5) * 100.)
                    .round()
                    .clamp(-50., 50.);
                self.blend = None
            }
            label(&p, bar.left() + 13., y, "숙임", 12., DIM);
            label(&p, track.right() + 12., y, "들기", 12., DIM);
            line(
                &p,
                track.left_center(),
                track.right_center(),
                4.,
                rgb(0xc7d9d4),
            );
            let thumb = pos2(track.center().x + track.width() * self.nod / 100., y);
            line(&p, track.center(), thumb, 4., TEAL);
            dot(&p, thumb, 8., WHITE);
            dot(&p, thumb, 6., TEAL);
            if btn(
                ui,
                "level",
                area(bar.right() - 54., y - 15., 49., 30.),
                &format!("{:.0}°", self.nod),
                false,
                true,
                12.,
            ) {
                self.nod = 0.
            }
        }
        if self.live && self.feed.history.chosen().is_none() {
            let msg = if !self.feed.error.is_empty() {
                self.feed.error.as_str()
            } else if self.feed.sample.as_ref().is_some_and(|s| s.dark) {
                "조명과 렌즈 가림막을 확인하세요"
            } else if pose.neck.is_none() {
                "귀와 어깨가 보이도록 앉아 주세요"
            } else if pose.trunk.is_none() && !self.feed.cal.only {
                "골반이 보이도록 앉아 주세요"
            } else if pose.pitch.is_none()
                && self
                    .feed
                    .cal
                    .ready()
                    .is_some_and(|r| r.values[12].is_none() && r.values[13].is_none())
            {
                "고개 각도는 얼굴을 보이며 다시 보정하세요"
            } else if pose.pitch.is_none() {
                "얼굴 방향을 확인할 수 없습니다"
            } else if !fixed
                && self
                    .feed
                    .sample
                    .as_ref()
                    .and_then(|s| s.heading)
                    .is_some_and(|a| a.abs() > 55.)
            {
                "정면이나 사선으로 앉아 주세요"
            } else {
                ""
            };
            if !msg.is_empty() {
                let b = box_at(
                    pos2(c.x, r.bottom() - 79.),
                    (r.width() - 22.).min(295.),
                    32.,
                );
                fill(&p, b, 16., rgb(0xfff4e5));
                text(&p, b.center(), C, msg, 12., WARM, true)
            }
        }
    }
    fn setup(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let center = r.center();
        let f = &self.feed;
        let c = center.x;
        let y = center.y;
        if !f.running || f.sample.is_none() {
            let waiting = f.scanning || f.running;
            let error = !f.error.is_empty();
            let title = if error {
                "연결을 확인해 주세요"
            } else if f.scanning {
                "카메라 찾는 중"
            } else if !f.running {
                "촬영 준비"
            } else {
                "카메라 연결 중"
            };
            let at = center - vec2(0., 75.);
            dot(&p, at, 52., Color32::from_white_alpha(180));
            let col = if error { WARM } else { TEAL };
            p.rect_stroke(
                box_at(at, 54., 38.),
                10.,
                Stroke::new(3_f32, col),
                StrokeKind::Inside,
            );
            p.circle_stroke(at, 10., Stroke::new(3_f32, col));
            dot(&p, at + vec2(18., -10.), 2., col);
            if waiting {
                ui.put(
                    box_at(at + vec2(0., 157.), 34., 34.),
                    Spinner::new().size(26.).color(TEAL),
                );
            }
            text(&p, center + vec2(0., 8.), C, title, 21., INK, true);
            let hint = if error {
                &f.error
            } else if waiting {
                "장치가 준비되면 구도를 확인할 수 있어요"
            } else {
                "왼쪽에서 카메라와 촬영 방향을 선택하세요"
            };
            let message = p.layout(
                hint.to_string(),
                FontId::proportional(13.),
                if error { WARM } else { DIM },
                r.width() - 52.,
            );
            let bottom = y + 37. + message.size().y;
            p.galley(pos2(c - message.size().x / 2., y + 37.), message, DIM);
            if !waiting {
                let retry = f.devices.is_empty();
                let at = pos2(c, (bottom + 43.).min(r.bottom() - 38.));
                if btn(
                    ui,
                    "center_start",
                    box_at(at, 160., 43.),
                    if retry {
                        "다시 찾기"
                    } else {
                        "카메라 켜기"
                    },
                    true,
                    true,
                    14.,
                ) {
                    if retry {
                        self.scan(ui.ctx())
                    } else {
                        self.start()
                    }
                }
            }
            return;
        }
        let s = f.sample.as_ref().unwrap();
        let small = r.width() < 485.;
        let size = if small { 18. } else { 23. };
        let (heading, subtitle, description) = match f.cal.stage {
            Stage::Frame => {
                let neck_only = !f.side && s.neck.is_some() && s.trunk.is_none();
                let (title, hint) = if s.dark {
                    ("화면이 어둡습니다", "카메라 가림막과 조명을 확인하세요")
                } else if f.blocked() {
                    (
                        "두 지점의 거리를 확인하세요",
                        "깊이 영상에서 다시 지정할 수 있습니다",
                    )
                } else if f.side && !s.aligned {
                    ("옆모습을 보여 주세요", "카메라를 몸 옆에 수평으로 놓으세요")
                } else if !f.side && !s.aligned {
                    (
                        "귀와 어깨를 확인하고 있어요",
                        "양쪽 귀와 어깨가 보여야 해요",
                    )
                } else if !f.side && s.neck.is_none() {
                    ("양쪽 귀가 보여야 해요", "정면이나 사선으로 앉아 주세요")
                } else if neck_only {
                    (
                        "골반까지 보이게 앉아 주세요",
                        "목만 측정해도 고개를 보정할 수 있어요",
                    )
                } else if s.trunk.is_none() {
                    (
                        "어깨와 골반을 담아 주세요",
                        "책상이나 팔이 가리지 않게 해 주세요",
                    )
                } else {
                    (
                        "편안하게 앞을 보세요",
                        "기준을 잡은 뒤 고개를 살짝 움직여 볼게요",
                    )
                };
                let ready = f.ready(false);
                let only = neck_only && f.ready(true);
                let y = if !f.hidden && f.rgb.is_some() {
                    let h = (r.height() - 237.).min((r.width() - 48.) * 0.75).min(420.);
                    let top = r.top() + (r.height() - h - 170.) * 0.5 + 20.;
                    let rect = box_at(pos2(c, top + h / 2.), h * 4. / 3., h);
                    panel::color_preview(&p, rect, f);
                    rect.bottom() + 77.
                } else {
                    y
                };
                let clicked = btn(
                    ui,
                    "calibrate",
                    box_at(
                        pos2(c - if only { 64. } else { 0. }, y + 49.),
                        if only { 150. } else { 171. },
                        44.,
                    ),
                    "기준 자세 잡기",
                    !only,
                    ready,
                    15.,
                );
                let neck = only
                    && btn(
                        ui,
                        "only",
                        box_at(pos2(c + 82., y + 49.), 122., 44.),
                        "목만 측정",
                        true,
                        true,
                        14.,
                    );
                if clicked || neck {
                    self.reset(Some(neck))
                }
                text(&p, pos2(c, y - 44.), C, title, size, INK, true);
                text(
                    &p,
                    pos2(c, y - 4.),
                    C,
                    hint,
                    if small { 12. } else { 14. },
                    DIM,
                    false,
                );
                return;
            }
            Stage::Still => ("기준 자세".to_string(), "자세를 유지하세요", f.cal.hint),
            Stage::Nod(i) => {
                let action = [
                    "고개를 살짝 숙여 보세요",
                    "다시 앞을 보세요",
                    "고개를 살짝 들어 보세요",
                    "처음 자세로 돌아오세요",
                ][i];
                let desc = if f.cal.hint.is_empty() {
                    if i % 2 == 0 {
                        "몸통은 그대로, 편안한 만큼만 움직이세요"
                    } else {
                        "처음처럼 앞을 보고 잠시 멈춰 주세요"
                    }
                } else {
                    f.cal.hint
                };
                (format!("고개 보정    {} / 4", i + 1), action, desc)
            }
            Stage::Ready => return,
        };
        let nod = matches!(f.cal.stage, Stage::Nod(_));
        let offset = if nod { 32. } else { -12. };
        text(
            &p,
            pos2(c, y + if nod { -158. } else { -65. }),
            C,
            heading,
            14.,
            TEAL,
            true,
        );
        if let Stage::Nod(i) = f.cal.stage {
            let goal = [1., 0., -1., 0.][i];
            let turn = ui
                .ctx()
                .animate_value_with_time(Id::new("head_turn"), goal, 0.39);
            gesture(&p, pos2(c, y - 70.), turn);
        }
        text(&p, pos2(c, y + offset), C, subtitle, size, INK, true);
        text(
            &p,
            pos2(c, y + offset + 36.),
            C,
            description,
            if small { 12. } else { 14. },
            DIM,
            false,
        );
        let b = box_at(pos2(c, y + offset + 74.), (r.width() * 0.6).min(250.), 7.);
        fill(&p, b, 5., Color32::from_white_alpha(165));
        fill(
            &p,
            area(b.left(), b.top(), b.width() * f.cal.progress, 7.),
            5.,
            TEAL,
        );
        if nod
            && btn(
                ui,
                "skip",
                box_at(pos2(c, y + offset + 124.), 166., 36.),
                "고개 보정 건너뛰기",
                false,
                true,
                13.,
            )
        {
            self.feed.cal.skip()
        }
    }
}
pub(crate) fn nod_bar(r: Rect) -> Rect {
    let room = r.width() - 325.;
    box_at(
        pos2(r.center().x - 49.5, r.bottom() - 33.),
        room.clamp(216., 333.),
        39.,
    )
}
fn gesture(p: &Painter, c: Pos2, turn: f32) {
    dot(p, c, 62., Color32::from_white_alpha(165));
    fill(p, box_at(c + vec2(-4., 20.), 22., 40.), 9., rgb(0x84c6b7));
    p.add(Shape::ellipse_filled(
        c + vec2(-4., 38.),
        vec2(29., 9.),
        rgb(0x84c6b7),
    ));
    let pivot = c + vec2(-7., -4.);
    let rot = egui::emath::Rot2::from_angle(turn * 0.38);
    let point = |x, y| pivot + rot * vec2(x, y);
    let col = rgb(0x1e6961);
    dot(p, point(0., -10.), 25., col);
    let jaw = [
        (-16., -10.),
        (24., -14.),
        (31., -1.),
        (25., 1.),
        (23., 14.),
        (7., 16.),
        (-11., 10.),
    ]
    .map(|(x, y)| point(x, y));
    p.add(Shape::convex_polygon(jaw.to_vec(), col, Stroke::NONE));
    dot(p, pivot, 4.5, rgb(0x96e1d0));
    line(p, point(16., -11.), point(20., -11.), 2.8, WHITE);
    if turn.abs() > 0.25 {
        p.arrow(
            c + vec2(37., -17. * turn),
            vec2(0., 31. * turn),
            Stroke::new(3_f32, TEAL),
        )
    }
}
fn dashed(p: &Painter, a: Pos2, b: Pos2, color: Color32, w: f32) {
    let count = (a.distance(b) / 8.).ceil().max(1.) as usize;
    for i in 0..count {
        line(
            p,
            a.lerp(b, i as f32 / count as f32),
            a.lerp(b, (i as f32 + 0.54) / count as f32),
            w,
            color,
        )
    }
}
fn anatomy_labels(p: &Painter, cam: &Camera, chain: &Chain) {
    let r = cam.rect;
    let compact = r.width() < 600.;
    let left = cam.screen(chain.at(0.49)).x >= r.center().x - 10.;
    let sign = if left { -1. } else { 1. };
    let bottom = r.bottom() - if r.height() < 425. { 16. } else { 65. };
    let mut last = r.top() + if r.height() < 425. { 0. } else { 50. };
    for (i, (u, title, short, col)) in [
        (0.59, "목뼈   C1–C7", "목뼈", 0x006659),
        (0.35, "등뼈   T1–T12", "등뼈", 0x275c83),
        (0.145, "허리뼈   L1–L5", "허리뼈", 0x985216),
        (0.047, "골반 · 엉치뼈", "골반", 0x685645),
    ]
    .into_iter()
    .enumerate()
    {
        if (u > 0.51 && !chain.neck) || (u < 0.51 && !chain.trunk) {
            continue;
        }
        let mut point = cam.screen(chain.at(u));
        point.x += sign * 8.;
        let margin = if compact { 64. } else { 115. };
        let x = (point.x + sign * (r.width() * 0.22).min(165.))
            .clamp(r.left() + margin, r.right() - margin);
        let y = point.y.max(last + 25.).min(bottom - (3 - i) as f32 * 25.);
        last = y;
        let color = rgb(col);
        stroke(
            p,
            vec![point, pos2(point.x + sign * 18., y), pos2(x, y)],
            1.15,
            color,
        );
        dot(p, point, 3.8, WHITE);
        dot(p, point, 2.7, color);
        text(
            p,
            pos2(x + sign * 9., y),
            if left { R } else { L },
            if compact { short } else { title },
            13.,
            color,
            true,
        );
    }
}
fn overlay(p: &Painter, cam: &Camera, pose: &Pose, titles: bool) {
    let o = cam.screen(V::ZERO);
    let dark = rgb(0x314c5a);
    if let Some(b) = pose.trunk {
        dashed(
            p,
            cam.screen(-b - V::Y * 0.04),
            cam.screen(-b + V::Y * (b.length() + 0.04)),
            Color32::from_black_alpha(80),
            1.2,
        );
    }
    if pose.neck.is_some() {
        dashed(
            p,
            cam.screen(V::Y * 0.35),
            o,
            Color32::from_black_alpha(80),
            1.2,
        );
    }
    for &pair in pose.pins.as_chunks::<2>().0 {
        if let [Some(a), Some(b)] = pair {
            let a = cam.screen(a);
            let b = cam.screen(b);
            dashed(p, a, b, Color32::from_black_alpha(78), 1.3);
            for v in [a, b] {
                dot(p, v, 4., WHITE);
                dot(p, v, 2.8, dark)
            }
        }
    }
    let tag = |point: Pos2, s: &str, side: f32, col| {
        let r = cam.rect;
        if !titles {
            dot(p, point, 5.5, WHITE);
            dot(p, point, 4., col);
            return;
        }
        let margin = if side < 0. { 43. } else { 86. };
        let reach = (r.width() * 0.20).min(116.);
        let sign = if (side > 0. && point.x + margin + reach > r.right())
            || (side < 0. && point.x - margin - reach < r.left())
        {
            -side
        } else {
            side
        };
        let x = (point.x + sign * reach).clamp(r.left() + margin, r.right() - margin);
        let padding = if r.height() < 425. { 17. } else { 73. };
        let y = (point.y - side * 19.).clamp(r.top() + padding, r.bottom() - padding);
        stroke(
            p,
            vec![point, pos2(point.x + sign * 17., y), pos2(x, y)],
            1.1,
            col,
        );
        dot(p, point, 6.3, WHITE);
        dot(p, point, 4.8, col);
        text(
            p,
            pos2(x + sign * 6., y),
            if sign > 0. { L } else { R },
            s,
            13.,
            col,
            true,
        )
    };
    let [neck, trunk, _] = pose.angles();
    if let Some(e) = pose.neck {
        let q = cam.screen(e);
        line(p, o, q, 3., TEAL);
        if let Some(pitch) = pose.pitch.filter(|n| n.abs() > 2.) {
            let tip = cam.screen(e + crate::pose::head_rotation(pose.eyes, pitch) * V::Z * 0.16);
            dashed(p, q, tip, rgb(0x315f96), 2.4);
            dot(p, tip, 5., WHITE);
            dot(p, tip, 3.6, rgb(0x315f96));
        }
        tag(q, &format!("귀  {}", angle(neck, true)), 1., TEAL);
    }
    if let Some(b) = pose.trunk {
        let q = cam.screen(-b);
        line(p, o, q, 3., dark);
        tag(q, &format!("골반  {}", angle(trunk, true)), 1., dark)
    }
    tag(o, "어깨", -1., dark);
}
