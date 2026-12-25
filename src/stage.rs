use super::*;
use crate::graphics::skeleton::Chain;

fn paint_stage_backdrop(p: &Painter, r: Rect) {
    let t = th();
    // Borderless radiant Apple Studio Aurora backdrop (daylight glacial mint/sky OR obsidian twilight)
    let radius = 26.;
    let mut mesh = Mesh::default();
    let (center_col, corners) = if t.dark {
        (
            0x111929,
            [
                (r.shrink(radius).right_bottom(), 0x161730), // deep twilight indigo
                (r.shrink(radius).left_bottom(), 0x0d2128),  // deep ocean-teal glow
                (r.shrink(radius).left_top(), 0x0e2329),     // soft dark glacier teal
                (r.shrink(radius).right_top(), 0x101c33),    // midnight sapphire
            ],
        )
    } else {
        (
            0xf9fbff,
            [
                (r.shrink(radius).right_bottom(), 0xe6ecff), // airy pastel indigo-mist
                (r.shrink(radius).left_bottom(), 0xdbf3f2),  // luminous fresh mint-aqua
                (r.shrink(radius).left_top(), 0xe4f7f5),     // soft glacier mint
                (r.shrink(radius).right_top(), 0xdfeeff),    // crisp pastel sky-blue
            ],
        )
    };
    mesh.colored_vertex(r.center(), rgb(center_col));
    for (j, (center, c)) in corners.into_iter().enumerate() {
        for i in 0..=12 {
            let a = (j as f32 + i as f32 / 12.) * std::f32::consts::FRAC_PI_2;
            mesh.colored_vertex(center + vec2(a.cos(), a.sin()) * radius, rgb(c))
        }
    }
    for i in 1..=52 {
        mesh.add_triangle(0, i, if i == 52 { 1 } else { i + 1 })
    }
    p.add(mesh);
    if t.dark {
        p.rect_stroke(
            r,
            radius,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 24)),
            StrokeKind::Inside,
        );
    }
}

impl App {
    /// Luminous, interactive 3D hero stage shown on the Camera-First Home screen before starting.
    pub(super) fn idle_stage(&mut self, ui: &mut Ui, r: Rect, preview_pose: &Pose) {
        let p = ui.painter().with_clip_rect(r);
        let t = th();
        paint_stage_backdrop(&p, r);

        // Allow rotating/inspecting the preview mannequin right on the home screen!
        crate::motion::orbit(
            ui,
            r.shrink2(vec2(0., 56.)),
            Id::new("home_orbit"),
            &mut self.view,
            self.settings.mirror,
            self.settings.quiet_motion,
            42.,
            6.,
            true,
            false,
        );

        // CRITICAL PERF FIX: Compute Camera from the FIXED upright reference pose so cam.scale stays
        // constant while preview_pose gently breathes -> 100% cache hit in guide::outline (0.00ms CPU!).
        let upright = Pose::make(&self.examples[0].1, None, false, 0.);
        let cam = Camera::new(r, self.view.yaw, self.view.tilt, &upright)
            .mirrored(self.settings.mirror)
            .zoomed(self.view.zoom, self.view.pan);
        self.paint_pose(&p, preview_pose, cam, 0., false, true);

        // Paint floating Liquid Glass HUD AFTER the 3D mannequin so glass genuinely refracts
        // the 3D aurora stage AND mannequin/contour behind it!
        let badge = area(r.left() + 20., r.top() + 20., 224., 34.);
        self.glass
            .paint_glass(&p, badge, GlassStyle::floating_bar(17., t.dark));
        dot(&p, pos2(badge.left() + 16., badge.center().y), 4.5, t.blue);
        label(&p, badge.left() + 28., badge.center().y, "파란 윤곽", 12., t.blue);
        text(&p, pos2(badge.left() + 86., badge.center().y), L, "기준 자세  ·", 12., t.dim, false);
        dot(&p, pos2(badge.left() + 160., badge.center().y), 4.5, t.warm);
        label(&p, badge.left() + 172., badge.center().y, "변화", 12., t.warm);

        // Top-right Liquid Glass view angle switcher (정면 | 사선 | 측면)
        let angles = [0., 42., 90.];
        let current = self.view.selected(&angles);
        let sw_r = area(r.right() - 196., r.top() + 20., 176., 34.);
        if let Some(i) = glass_segment(
            ui,
            &self.glass,
            sw_r,
            "home_view",
            &["정면", "사선", "측면"],
            current,
            true,
        ) {
            self.view.set(angles[i], if i == 1 { 6. } else { 0. });
            ui.ctx().request_repaint();
        }

        // Quiet bottom-right interaction hint
        text(
            &p,
            pos2(r.right() - 24., r.bottom() - 22.),
            R,
            "드래그 회전  ·  휠 확대  ·  더블클릭 초기화",
            11.5,
            t.dim,
            false,
        );
    }

    pub(super) fn stage(&mut self, ui: &mut Ui, r: Rect, pose: &Pose) {
        let p = ui.painter().with_clip_rect(r);
        let t = th();
        paint_stage_backdrop(&p, r);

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
            if f.paused {
                "일시 중지"
            } else if !f.running {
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
                (None, None) => "인식 대기",
                (Some(_), Some(_)) => "전체 인식",
                _ => "일부 인식",
            }
        };
        let status_pos = r.left_top() + vec2(24., 32.);
        let sc = if review.is_some() {
            t.blue
        } else if setup || status == "전체 인식" {
            t.teal
        } else {
            t.amber
        };
        dot(&p, status_pos, 8., sc.gamma_multiply(0.18));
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
            t.ink,
        );
        if setup {
            self.follow.clear();
            self.setup(ui, r);
            return;
        }
        let fixed = self.live && self.feed.side;
        let mirror = self.settings.mirror;
        let (reset_yaw, reset_tilt) = self.home_angles();
        if !fixed {
            crate::motion::orbit(
                ui,
                r.shrink2(vec2(0., 58.)),
                Id::new("orbit"),
                &mut self.view,
                mirror,
                self.settings.quiet_motion,
                reset_yaw,
                reset_tilt,
                true,
                self.comparison.is_some(),
            );
        }

        // Display-only exponential smoothing for live 3D poses.
        let smoothed;
        let body = if self.live
            && review.is_none()
            && self.feed.running
            && !self.settings.quiet_motion
            && self.capture.is_none()
        {
            smoothed = self
                .follow
                .draw(ui.ctx(), pose, self.settings.speed_mode == 1);
            &smoothed
        } else {
            self.follow.clear();
            pose
        };

        let show_lines = if self.bones {
            self.bone_lines
        } else {
            self.lines
        };
        let show_outline = self.settings.show_outline && !self.bones && self.comparison.is_none();
        if show_outline && (body.neck.is_some() || body.trunk.is_some()) {
            let legend_pos = status_pos + vec2(96., 0.);
            dot(&p, legend_pos, 4., t.blue);
            text(
                &p,
                legend_pos + vec2(10., 0.),
                L,
                "기준 윤곽",
                12.,
                t.blue,
                true,
            );
        }

        let fade = ui.ctx().animate_bool_with_time(
            Id::new("xray"),
            self.bones,
            if self.settings.quiet_motion { 0. } else { 0.27 },
        );
        if let Some((index, ref base)) = self.comparison {
            let half = r.width() / 2.;
            let frame = |i: f32| area(r.left() + half * i, r.top() + 85., half, r.height() - 139.);
            let mut left =
                Camera::new(frame(0.), self.view.yaw, self.view.tilt, base).mirrored(mirror);
            let mut right =
                Camera::new(frame(1.), self.view.yaw, self.view.tilt, body).mirrored(mirror);
            left.match_scale(&mut right);
            let left = left.zoomed(self.view.zoom, self.view.pan);
            let right = right.zoomed(self.view.zoom, self.view.pan);
            line(
                &p,
                pos2(c.x, r.top() + 64.),
                pos2(c.x, r.bottom() - 70.),
                1.3,
                if t.dark {
                    Color32::from_rgba_unmultiplied(148, 163, 184, 72)
                } else {
                    Color32::from_white_alpha(190)
                },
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
                        if t.dark {
                            t.card.gamma_multiply(0.92)
                        } else {
                            Color32::from_white_alpha(205)
                        }
                    } else {
                        t.teal
                    },
                );
                text(
                    &p,
                    center,
                    C,
                    format!("{title}   ·   {}", LABELS[name]),
                    13.,
                    if i == 0 { t.ink } else { WHITE },
                    true,
                );
                self.paint_pose(&p, pose, cam, fade, show_lines, false)
            }
        } else {
            // Stabilize live Camera scale from the upright reference pose when baseline outline is on
            // so `guide::outline` hits its cache 99%+ of frames (0ms CPU instead of per-frame rasterizing!).
            let cam_pose = if self.live && show_outline {
                crate::guide::reference_pose(body)
            } else {
                body.clone()
            };
            let cam = Camera::new(r, self.view.yaw, self.view.tilt, &cam_pose)
                .mirrored(mirror)
                .zoomed(self.view.zoom, self.view.pan);
            self.paint_pose(&p, body, cam, fade, show_lines, show_outline);
        }

        // Compact floating webcam PiP in live mode (TRUE rounded-corner video mesh — zero square corners!)
        if self.live && self.feed.running && !self.feed.hidden && self.feed.rgb.is_some() {
            let pip_w = (r.width() * 0.22).clamp(144., 196.);
            let pip_h = pip_w * 0.75;
            let pip_r = area(r.left() + 16., r.top() + 56., pip_w, pip_h);
            panel::color_preview(&p, pip_r, 16., &self.feed, self.settings.mirror);
            p.rect_stroke(
                pip_r,
                16.,
                Stroke::new(
                    1.5_f32,
                    if t.dark {
                        Color32::from_rgba_unmultiplied(148, 163, 184, 72)
                    } else {
                        Color32::from_white_alpha(210)
                    },
                ),
                StrokeKind::Inside,
            );
        }

        self.controls(ui, r, pose, fixed);
    }

    fn paint_pose(
        &self,
        p: &Painter,
        body: &Pose,
        cam: Camera,
        fade: f32,
        show_lines: bool,
        show_outline: bool,
    ) {
        let r = cam.rect;
        let p = p.with_clip_rect(r);
        let t = th();
        if body.neck.is_some() || body.trunk.is_some() {
            if let Some(b) = body.trunk {
                let base = -b - V::Y * 0.035;
                let shadow_col = if t.dark {
                    Color32::from_rgba_premultiplied(0, 0, 0, 14)
                } else {
                    Color32::from_rgba_premultiplied(2, 3, 4, 7)
                };
                for j in (1..=18).rev() {
                    let f = j as f32 / 18.;
                    let w = f * (r.width() * 0.29).min(r.height() * 0.32);
                    p.add(Shape::ellipse_filled(
                        cam.screen(base),
                        vec2(w, w * 0.115),
                        shadow_col,
                    ));
                }
                for radius in if self.view.tilt.abs() > 2. {
                    &[0.24, 0.34, 0.44][..]
                } else {
                    &[]
                } {
                    let ring = (0..=100)
                        .map(|i| {
                            let a = i as f32 * std::f32::consts::TAU / 100.;
                            cam.screen(base + V::new(radius * a.sin(), 0., radius * a.cos()))
                        })
                        .collect();
                    stroke(
                        &p,
                        ring,
                        1.,
                        if t.dark {
                            Color32::from_rgba_unmultiplied(148, 163, 184, 48)
                        } else {
                            Color32::from_rgba_premultiplied(11, 18, 19, 38)
                        },
                    );
                }
            }
            let chain = (fade > 0.).then(|| Chain::new(body));
            self.render.paint(&p, body, &cam, chain.as_ref(), fade, t.dark);
            if show_outline {
                crate::guide::outline(
                    &self.render.model,
                    body,
                    &cam,
                    &p,
                    self.view.moving(),
                    t.dark,
                );
            }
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
                t.dim,
                true,
            )
        }
    }

    fn controls(&mut self, ui: &mut Ui, r: Rect, pose: &Pose, fixed: bool) {
        let p = ui.painter().with_clip_rect(r);
        let c = r.center();
        if !fixed {
            let width = (r.width() - 125.).clamp(164., 240.);
            let angles = [0., 63., 90., 180.];
            let current = self.view.selected(&angles);
            if let Some(i) = glass_segment(
                ui,
                &self.glass,
                area(r.right() - width - 16., r.top() + 16., width, 36.),
                "view",
                &["정면", "사선", "측면", "후면"],
                current,
                true,
            ) {
                self.view.set(angles[i], if i == 1 { 7. } else { 0. });
                ui.ctx().request_repaint();
            }
            if btn(
                ui,
                "reset_view",
                area(r.left() + 16., r.bottom() - 50., 84., 34.),
                "시점 초기화",
                false,
                true,
                12.,
            ) {
                self.home()
            }
            if self.comparison.is_none()
                && btn(
                    ui,
                    "outline_toggle",
                    area(r.left() + 108., r.bottom() - 50., 76., 34.),
                    "기준 윤곽",
                    self.settings.show_outline && !self.bones,
                    !self.bones,
                    12.,
                )
            {
                self.settings.show_outline = !self.settings.show_outline;
                self.persist_settings();
            }
            if self.live
                && self.feed.running
                && btn(
                    ui,
                    "stage_pip",
                    area(r.left() + 192., r.bottom() - 50., 76., 34.),
                    if self.feed.hidden { "영상 보기" } else { "영상 숨김" },
                    !self.feed.hidden,
                    true,
                    12.,
                )
            {
                self.feed.hidden = !self.feed.hidden;
                if self.feed.hidden {
                    self.feed.rgb = None;
                    self.feed.z = None;
                }
                let show = !self.feed.hidden;
                self.send(json!({"action":"preview","show":show}));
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
        let t = th();
        if !self.live && pose.neck.is_some() {
            let bar = nod_bar(r, self.comparison.is_none());
            fill(
                &p,
                bar,
                18.,
                if t.dark {
                    t.card.gamma_multiply(0.92)
                } else {
                    Color32::from_white_alpha(232)
                },
            );
            let y = bar.center().y;
            let track = area(bar.left() + 44., y - 12., (bar.width() - 136.).max(64.), 24.);
            let hit = ui
                .interact(track, Id::new("nod"), Sense::click_and_drag())
                .on_hover_cursor(CursorIcon::PointingHand);
            if let Some(pointer) = hit.interact_pointer_pos() {
                self.nod = (((pointer.x - track.left()) / track.width() - 0.5) * 100.)
                    .round()
                    .clamp(-50., 50.);
                self.blend = None
            }
            label(&p, bar.left() + 12., y, "숙임", 11.5, t.dim);
            label(&p, track.right() + 10., y, "들기", 11.5, t.dim);
            line(
                &p,
                track.left_center(),
                track.right_center(),
                4.,
                if t.dark { t.cloud } else { rgb(0xc7d9d4) },
            );
            let thumb = pos2(track.center().x + track.width() * self.nod / 100., y);
            line(&p, track.center(), thumb, 4., t.teal);
            dot(&p, thumb, 8., WHITE);
            dot(&p, thumb, 6., t.teal);
            if btn(
                ui,
                "level",
                area(bar.right() - 50., y - 14., 46., 28.),
                &format!("{:.0}°", self.nod),
                false,
                true,
                11.5,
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
                    pos2(c.x, r.bottom() - 80.),
                    (r.width() - 24.).min(300.),
                    32.,
                );
                fill(&p, b, 16., t.amber_soft);
                text(&p, b.center(), C, msg, 12., t.amber, true)
            }
        }
    }

    fn setup(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let t = th();
        let center = r.center();
        let f = &self.feed;
        let c = center.x;
        let y = center.y;
        if !f.running || f.sample.is_none() {
            let waiting = f.scanning || f.running;
            let error = !f.error.is_empty();
            let title = if error {
                "연결을 확인해 주세요"
            } else if f.paused {
                "측정이 잠시 멈춰 있어요"
            } else if f.scanning {
                "카메라 찾는 중"
            } else {
                "카메라 연결 중"
            };
            let at = center - vec2(0., 72.);
            dot(
                &p,
                at,
                52.,
                if t.dark {
                    t.card
                } else {
                    Color32::from_white_alpha(205)
                },
            );
            let col = if error { t.warm } else { t.teal };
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
                    box_at(at + vec2(0., 156.), 34., 34.),
                    Spinner::new().size(26.).color(t.teal),
                );
            }
            text(&p, center + vec2(0., 8.), C, title, 21., t.ink, true);
            let hint = if error {
                &f.error
            } else if f.paused {
                "카메라가 꺼져 있습니다. 돌아오시면 이어서 측정하세요."
            } else {
                "카메라가 준비되면 구도를 바로 확인할 수 있어요"
            };
            let message = p.layout(
                hint.to_string(),
                FontId::proportional(13.5),
                if error { t.warm } else { t.dim },
                r.width() - 56.,
            );
            let bottom = y + 36. + message.size().y;
            p.galley(pos2(c - message.size().x / 2., y + 36.), message, t.dim);
            if !waiting {
                let at = pos2(c, (bottom + 44.).min(r.bottom() - 40.));
                if hero_cta(
                    ui,
                    "center_resume",
                    box_at(at, 184., 44.),
                    if f.paused { "이어서 측정" } else { "다시 찾기" },
                    true,
                ) {
                    if f.paused {
                        self.resume_capture();
                    } else {
                        self.scan(ui.ctx());
                    }
                }
            }
            return;
        }
        let s = f.sample.as_ref().unwrap();
        let small = r.width() < 485.;
        let size = if small { 18. } else { 22. };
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
                        "양쪽 귀와 어깨가 보이도록 앉아 주세요",
                    )
                } else if !f.side && s.neck.is_none() {
                    ("양쪽 귀가 보여야 해요", "정면이나 사선으로 앉아 주세요")
                } else if neck_only {
                    (
                        "골반까지 보이게 앉아 주세요",
                        "골반이 안 보이면 '목만 측정'으로도 바로 시작할 수 있어요",
                    )
                } else if s.trunk.is_none() {
                    (
                        "어깨와 골반을 담아 주세요",
                        "책상이나 팔이 가리지 않게 해 주세요",
                    )
                } else {
                    (
                        "편안하게 앞을 보세요",
                        "버튼을 누르고 2초간 멈추면 내 기준 자세가 저장돼요",
                    )
                };
                let ready = f.ready(false);
                let only = neck_only && f.ready(true);
                let y = if !f.hidden && f.rgb.is_some() {
                    let h = (r.height() - 236.).min((r.width() - 48.) * 0.75).min(420.);
                    let top = r.top() + (r.height() - h - 168.) * 0.5 + 20.;
                    let rect = box_at(pos2(c, top + h / 2.), h * 4. / 3., h);
                    panel::color_preview(&p, rect, 22., f, self.settings.mirror);
                    rect.bottom() + 76.
                } else {
                    y
                };
                let clicked = btn(
                    ui,
                    "calibrate",
                    box_at(
                        pos2(c - if only { 68. } else { 0. }, y + 48.),
                        if only { 152. } else { 176. },
                        44.,
                    ),
                    "기준 자세 잡기",
                    !only,
                    ready,
                    14.5,
                );
                let neck = only
                    && btn(
                        ui,
                        "only",
                        box_at(pos2(c + 80., y + 48.), 124., 44.),
                        "목만 측정",
                        true,
                        true,
                        14.,
                    );
                if clicked || neck {
                    self.reset(Some(neck))
                }
                text(&p, pos2(c, y - 44.), C, title, size, t.ink, true);
                text(
                    &p,
                    pos2(c, y - 4.),
                    C,
                    hint,
                    if small { 12. } else { 13.5 },
                    t.dim,
                    false,
                );
                return;
            }
            Stage::Still => ("기준 자세".to_string(), "잠시 그대로 계세요", f.cal.hint),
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
                (format!("고개 보정  {} / 4", i + 1), action, desc)
            }
            Stage::Ready => return,
        };
        let nod = matches!(f.cal.stage, Stage::Nod(_));
        let offset = if nod { 32. } else { -12. };
        text(
            &p,
            pos2(c, y + if nod { -156. } else { -64. }),
            C,
            heading,
            14.,
            t.teal,
            true,
        );
        if let Stage::Nod(i) = f.cal.stage {
            let goal = [1., 0., -1., 0.][i];
            let turn = ui
                .ctx()
                .animate_value_with_time(Id::new("head_turn"), goal, 0.39);
            gesture(&p, pos2(c, y - 68.), turn);
        }
        text(&p, pos2(c, y + offset), C, subtitle, size, t.ink, true);
        text(
            &p,
            pos2(c, y + offset + 36.),
            C,
            description,
            if small { 12. } else { 13.5 },
            t.dim,
            false,
        );
        let b = box_at(pos2(c, y + offset + 76.), (r.width() * 0.6).min(256.), 8.);
        fill(
            &p,
            b,
            4.,
            if t.dark {
                t.cloud
            } else {
                Color32::from_white_alpha(180)
            },
        );
        fill(
            &p,
            area(b.left(), b.top(), b.width() * f.cal.progress, 8.),
            4.,
            t.teal,
        );
        if nod
            && btn(
                ui,
                "skip",
                box_at(pos2(c, y + offset + 124.), 168., 36.),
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
pub(crate) fn nod_bar(r: Rect, has_outline_btn: bool) -> Rect {
    let left_margin = if has_outline_btn { 196. } else { 112. };
    let right_margin = 208.;
    let avail = (r.width() - left_margin - right_margin).max(196.);
    let center_x = (r.left() + left_margin + r.right() - right_margin) * 0.5;
    box_at(
        pos2(center_x, r.bottom() - 33.),
        avail.clamp(196., 320.),
        36.,
    )
}
fn gesture(p: &Painter, c: Pos2, turn: f32) {
    let t = th();
    dot(
        p,
        c,
        62.,
        if t.dark {
            t.card
        } else {
            Color32::from_white_alpha(185)
        },
    );
    let body_col = if t.dark { rgb(0x1f6d6a) } else { rgb(0x84c6b7) };
    fill(p, box_at(c + vec2(-4., 20.), 22., 40.), 9., body_col);
    p.add(Shape::ellipse_filled(
        c + vec2(-4., 38.),
        vec2(29., 9.),
        body_col,
    ));
    let pivot = c + vec2(-7., -4.);
    let rot = egui::emath::Rot2::from_angle(turn * 0.38);
    let point = |x, y| pivot + rot * vec2(x, y);
    let col = if t.dark { rgb(0x5eead4) } else { rgb(0x1e6961) };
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
            Stroke::new(3_f32, t.teal),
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
    let t = th();
    let r = cam.rect;
    let compact = r.width() < 600.;
    let left = cam.screen(chain.at(0.49)).x >= r.center().x - 10.;
    let sign = if left { -1. } else { 1. };
    let bottom = r.bottom() - if r.height() < 425. { 16. } else { 65. };
    let mut last = r.top() + if r.height() < 425. { 0. } else { 50. };
    let cols = if t.dark {
        [0x2dd4bf, 0x60a5fa, 0xfbbf24, 0xcbd5e1]
    } else {
        [0x006659, 0x275c83, 0x985216, 0x685645]
    };
    for (i, (u, title, short, col)) in [
        (0.59, "목뼈   C1–C7", "목뼈", cols[0]),
        (0.35, "등뼈   T1–T12", "등뼈", cols[1]),
        (0.145, "허리뼈   L1–L5", "허리뼈", cols[2]),
        (0.047, "골반 · 엉치뼈", "골반", cols[3]),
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
    let t = th();
    let o = cam.screen(V::ZERO);
    let dark_line = if t.dark { rgb(0x94a3b8) } else { rgb(0x314c5a) };
    let dash_col = if t.dark {
        Color32::from_rgba_unmultiplied(226, 232, 240, 95)
    } else {
        Color32::from_black_alpha(80)
    };
    if let Some(b) = pose.trunk {
        dashed(
            p,
            cam.screen(-b - V::Y * 0.04),
            cam.screen(-b + V::Y * (b.length() + 0.04)),
            dash_col,
            1.2,
        );
    }
    if pose.neck.is_some() {
        dashed(p, cam.screen(V::Y * 0.35), o, dash_col, 1.2);
    }
    for &pair in pose.pins.as_chunks::<2>().0 {
        if let [Some(a), Some(b)] = pair {
            let a = cam.screen(a);
            let b = cam.screen(b);
            dashed(p, a, b, dash_col, 1.3);
            for v in [a, b] {
                dot(p, v, 4., WHITE);
                dot(p, v, 2.8, dark_line)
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
        line(p, o, q, 3., t.teal);
        if let Some(pitch) = pose.pitch.filter(|n| n.abs() > 2.) {
            let tip = cam.screen(e + crate::pose::head_rotation(pose.eyes, pitch) * V::Z * 0.16);
            dashed(p, q, tip, t.blue, 2.4);
            dot(p, tip, 5., WHITE);
            dot(p, tip, 3.6, t.blue);
        }
        tag(q, &format!("귀  {}", angle(neck, true)), 1., t.teal);
    }
    if let Some(b) = pose.trunk {
        let q = cam.screen(-b);
        line(p, o, q, 3., dark_line);
        tag(q, &format!("골반  {}", angle(trunk, true)), 1., dark_line)
    }
    tag(o, "어깨", -1., dark_line);
}
