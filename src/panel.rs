//! Gestalt Supporting Pane components:
//! - Animated 0-100 posture balance ring (`draw_score_ring`)
//! - Camera-First calm Launch Hero (`idle_launch_panel`)
//! - 1-second intuitive Verdict + 3 Traffic-Light Zone Bars + Progressive-Disclosure Details (`metrics`)
//! - Side-by-side Comparison panel, Calibration guide, Webcam preview & optional Astra depth sidebar.
use super::*;
use crate::store::AXIS_NAMES;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Animated circular balance score ring (0–100) with semantic traffic-light color
/// and subtle breathing alert halo when posture needs correction.
pub(super) fn draw_score_ring(
    ui: &mut Ui,
    id: &str,
    center: Pos2,
    radius: f32,
    score: Option<u8>,
    level: Level,
    quiet: bool,
) {
    let p = ui.painter();
    let t = th();
    let (accent, soft) = level_colors(level);
    let target = score.map_or(0., |s| s as f32 / 100.);
    let frac = if quiet {
        target
    } else {
        ui.ctx()
            .animate_value_with_time(Id::new((id, "ring_frac")), target, 0.34)
    };

    // Subtle breathing alert aura when level == Alert (communicates urgency calmly without flashing)
    if level == Level::Alert && !quiet {
        let tm = ui.input(|i| i.time) as f32;
        let pulse = 0.5 + 0.5 * (tm * 2.6).sin();
        dot(
            p,
            center,
            radius + 4. + pulse * 4.5,
            t.warm.gamma_multiply(0.08 + 0.08 * pulse),
        );
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(32));
    }

    dot(p, center, radius + 2., soft.gamma_multiply(0.65));

    // Track ring (64 segments)
    let track: Vec<Pos2> = (0..=64)
        .map(|i| {
            let a = i as f32 * TAU / 64.;
            center + vec2(a.cos(), a.sin()) * radius
        })
        .collect();
    stroke(p, track, 6.2, t.cloud);

    // Active progress arc starting from 12 o'clock clockwise
    if frac > 0.005 {
        let segs = ((frac * 64.).ceil() as usize).max(2);
        let arc: Vec<Pos2> = (0..=segs)
            .map(|i| {
                let a = -FRAC_PI_2 + (i as f32 / segs as f32) * frac * TAU;
                center + vec2(a.cos(), a.sin()) * radius
            })
            .collect();
        let end_pt = arc.last().copied();
        stroke(p, arc, 6.5, accent);
        if let Some(end_pt) = end_pt {
            dot(p, end_pt, 3.3, accent);
        }
        dot(p, center + vec2(0., -radius), 3.3, accent);
    }

    if let Some(s) = score {
        text(
            p,
            center - vec2(0., 4.),
            C,
            format!("{s}"),
            radius * 0.62,
            t.ink,
            true,
        );
        text(
            p,
            center + vec2(0., radius * 0.42),
            C,
            "균형",
            (radius * 0.27).clamp(9.5, 11.5),
            t.dim,
            true,
        );
    } else {
        text(p, center, C, "—", radius * 0.58, t.dim, true);
    }
}

pub(super) fn signed(v: Number, plus: &str, minus: &str) -> String {
    match v {
        None => "—".into(),
        Some(v) if v.abs() < 0.05 => "0.0°".into(),
        Some(v) => format!(
            "{} {:.1}°",
            if v > 0. { plus } else { minus },
            v.abs()
        ),
    }
}

/// Paint a texture clipped cleanly to a smooth rounded rectangle (zero sharp 90° video corners!).
pub(super) fn rounded_texture(p: &Painter, r: Rect, radius: f32, tex_id: TextureId, uv: Rect) {
    let rad = radius.min(r.width() * 0.5).min(r.height() * 0.5);
    let mut mesh = Mesh::with_texture(tex_id);
    let sample_uv = |pt: Pos2| {
        let tx = ((pt.x - r.left()) / r.width().max(1.)).clamp(0., 1.);
        let ty = ((pt.y - r.top()) / r.height().max(1.)).clamp(0., 1.);
        pos2(
            egui::lerp(uv.min.x..=uv.max.x, tx),
            egui::lerp(uv.min.y..=uv.max.y, ty),
        )
    };
    let center = r.center();
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: sample_uv(center),
        color: WHITE,
    });
    let inner = r.shrink(rad);
    let corners = [
        inner.right_bottom(),
        inner.left_bottom(),
        inner.left_top(),
        inner.right_top(),
    ];
    let segs = 14usize;
    let mut count = 0u32;
    for (j, cc) in corners.into_iter().enumerate() {
        for i in 0..=segs {
            let a = (j as f32 + i as f32 / segs as f32) * std::f32::consts::FRAC_PI_2;
            let pt = cc + vec2(a.cos(), a.sin()) * rad;
            mesh.vertices.push(egui::epaint::Vertex {
                pos: pt,
                uv: sample_uv(pt),
                color: WHITE,
            });
            count += 1;
        }
    }
    for i in 1..=count {
        mesh.add_triangle(0, i, if i == count { 1 } else { i + 1 });
    }
    p.add(Shape::mesh(mesh));
}

pub(super) fn color_preview(p: &Painter, r: Rect, radius: f32, f: &crate::Feed, mirror: bool) {
    fill(
        p,
        r.translate(vec2(0., 3.)),
        radius,
        Color32::from_rgba_unmultiplied(15, 23, 42, 20),
    );
    fill(p, r, radius, rgb(0x162628));
    let Some(tex) = &f.rgb else {
        text(p, r.center(), C, "영상 대기 중", 12., WHITE, false);
        return;
    };
    let uv = if mirror {
        Rect::from_min_max(pos2(1., 0.), pos2(0., 1.))
    } else {
        Rect::from_min_max(pos2(0., 0.), pos2(1., 1.))
    };
    rounded_texture(p, r, radius, tex.id(), uv);
    if let Some(points) = f.packet["uv"].as_object() {
        for (k, v) in points {
            let (Some(mut u), Some(w)) = (v[0].as_f64(), v[1].as_f64()) else {
                continue;
            };
            if mirror {
                u = 1. - u;
            }
            let at = pos2(r.left() + u as f32 * r.width(), r.top() + w as f32 * r.height());
            let col = if k.starts_with("ear") {
                rgb(0x4ef0d4)
            } else if k.starts_with("shoulder") {
                WHITE
            } else {
                rgb(0x95c8ff)
            };
            dot(p, at, 3.2, col);
        }
    }
}

pub(super) fn compare_metrics(ui: &mut Ui, b: Rect, reference: &Pose, pose: &Pose) {
    let p = ui.painter().clone();
    let t = th();
    card(&p, b, 20.);
    let x = b.left() + 22.;
    let w = b.width() - 44.;
    let mut y = b.top() + 26.;
    label(&p, x, y, "두 자세 나란히 비교", 17., t.ink);
    y += 22.;
    text(
        &p,
        pos2(x, y),
        L,
        "왼쪽 고정 자세 대비 오른쪽 변화량",
        12.,
        t.dim,
        false,
    );
    y += 26.;

    let left_a = reference.angles();
    let right_a = pose.angles();
    let rows = [
        ("목 기울기", left_a[0], right_a[0]),
        ("상체 기울기", left_a[1], right_a[1]),
        ("어깨 높이 차", reference.tilt, pose.tilt),
        ("고개 상하", reference.pitch, pose.pitch),
    ];
    for (name, a, c) in rows {
        let rr = area(x, y, w, 58.);
        fill(&p, rr, 16., t.surface);
        label(&p, rr.left() + 14., rr.top() + 19., name, 13., t.ink);
        let delta = a.zip(c).map(|(u, v)| v - u);
        let (d_txt, d_col) = match delta {
            Some(d) if d.abs() < 0.5 => ("변화 없음".into(), t.teal),
            Some(d) if d > 0. => (format!("+{d:.1}° 증가"), t.warm),
            Some(d) => (format!("{d:.1}° 감소"), t.blue),
            None => ("—".into(), t.dim),
        };
        text(&p, pos2(rr.right() - 14., rr.top() + 19.), R, d_txt, 12.5, d_col, true);
        text(
            &p,
            pos2(rr.left() + 14., rr.top() + 41.),
            L,
            format!("고정 {}   →   선택 {}", angle(a, false), angle(c, false)),
            12.,
            t.dim,
            false,
        );
        y += 66.;
    }

    // Lever gain comparison summary
    if let (Some(l0), Some(l1)) = (left_a[0].map(lever_ratio), right_a[0].map(lever_ratio)) {
        y += 6.;
        let lr = area(x, y, w, 72.);
        fill(&p, lr, 14., t.teal_soft.gamma_multiply(if t.dark { 0.85 } else { 0.6 }));
        label(&p, lr.left() + 14., lr.top() + 20., "목 부담 지레팔 변화 (d/L)", 12.5, t.teal);
        let pct = ((l1 - l0) * 100.).round();
        let diff_txt = if pct.abs() < 1. {
            "거의 같음".into()
        } else if pct > 0. {
            format!("+{pct:.0}%p 증가")
        } else {
            format!("{pct:.0}%p 완화")
        };
        label(&p, lr.left() + 14., lr.top() + 46., diff_txt, 15.5, t.ink);
        text(
            &p,
            pos2(lr.right() - 14., lr.top() + 46.),
            R,
            format!("{:.2} → {:.2}", l0, l1),
            12.,
            t.dim,
            false,
        );
    }
}

impl App {
    /// Gestalt Camera-First Launch Hero (right-hand 35% Supporting Pane on Home screen).
    pub(super) fn idle_launch_panel(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let t = th();
        card(&p, b, 22.);
        let x = b.left() + 24.;
        let w = b.width() - 48.;
        let mut y = b.top() + 28.;
        let compact = b.height() < 560.;

        // Live ready status pill
        let ready = !self.feed.devices.is_empty();
        let pill_col = if !self.feed.error.is_empty() {
            t.warm
        } else if self.feed.scanning {
            t.amber
        } else if ready {
            t.teal
        } else {
            t.dim
        };
        let pill_bg = if !self.feed.error.is_empty() {
            t.warm_soft
        } else if self.feed.scanning {
            t.amber_soft
        } else if ready {
            t.teal_soft
        } else {
            t.cloud
        };
        let pill_txt = if !self.feed.error.is_empty() {
            "카메라 확인 필요"
        } else if self.feed.scanning {
            "카메라 확인 중..."
        } else if ready {
            "웹캠 준비 완료"
        } else {
            "로컬 전용 · 영상 미저장"
        };
        let pg = p.layout_no_wrap(
            pill_txt.into(),
            FontId::new(11.5, FontFamily::Name("Bold".into())),
            pill_col,
        );
        let pr = area(x, y, pg.size().x + 28., 26.);
        fill(&p, pr, 13., pill_bg);
        dot(&p, pos2(pr.left() + 12., pr.center().y), 3.8, pill_col);
        p.galley(pos2(pr.left() + 22., pr.center().y - pg.size().y * 0.5), pg, pill_col);
        y += if compact { 38. } else { 46. };

        // Editorial hero heading
        let head = p.layout(
            "몰입은 그대로,\n자세는 자연스럽게".into(),
            FontId::new(if compact { 21. } else { 24.5 }, FontFamily::Name("Bold".into())),
            t.ink,
            w,
        );
        let head_h = head.size().y;
        p.galley(pos2(x, y), head, t.ink);
        y += head_h + 10.;

        let sub = p.layout(
            "내 편안한 자세를 2초간 기준 삼아 3D로 비교하고,\n흐트러짐이 지속될 때만 부드럽게 알려 드립니다.".into(),
            FontId::proportional(13.),
            t.dim,
            w,
        );
        let sub_h = sub.size().y;
        p.galley(pos2(x, y), sub, t.dim);
        y += sub_h + if compact { 18. } else { 24. };

        // Primary 1-Click Hero CTA
        let cta_label = if self.feed.scanning {
            "카메라 연결 중..."
        } else {
            "실시간 자세 측정 시작"
        };
        if hero_cta(
            ui,
            "home_start_cta",
            area(x, y, w, 48.),
            cta_label,
            !self.feed.scanning,
        ) {
            self.start_or_scan(ui.ctx());
        }
        y += 58.;

        if !self.feed.error.is_empty() {
            let eb = area(x, y, w, 34.);
            fill(&p, eb, 10., t.warm_soft);
            text(&p, pos2(eb.left() + 12., eb.center().y), L, &self.feed.error, 12., t.warm, true);
            y += 42.;
        }

        // Camera & Angle setup group (borderless airy tonal surface)
        let box_h = if compact { 126. } else { 142. };
        let setup_r = area(x, y, w, box_h);
        fill(&p, setup_r, 18., t.surface);

        let sx = setup_r.left() + 14.;
        let sw = setup_r.width() - 28.;
        let mut sy = setup_r.top() + 14.;

        // Camera picker row
        label(&p, sx, sy + 12., "카메라", 12., t.dim);
        let cam_name = self
            .feed
            .devices
            .get(self.feed.device)
            .map(|d| d.name.as_str())
            .unwrap_or(if self.feed.scanning {
                "검색 중..."
            } else {
                "자동 검색"
            });
        let cam_btn_r = area(sx + 54., sy, sw - 122., 28.);
        let cam_hit = ui
            .interact(cam_btn_r, Id::new("home_cam_cycle"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        fill(&p, cam_btn_r, 8., if cam_hit.hovered() { t.btn_hover } else { t.card });
        let truncated = if cam_name.chars().count() > 16 {
            format!("{}…", cam_name.chars().take(15).collect::<String>())
        } else {
            cam_name.to_owned()
        };
        text(&p, pos2(cam_btn_r.left() + 10., cam_btn_r.center().y), L, truncated, 12., t.ink, true);
        if cam_hit.clicked() && self.feed.devices.len() > 1 {
            self.feed.device = (self.feed.device + 1) % self.feed.devices.len();
            self.feed.depth = self.feed.devices[self.feed.device].astra;
        }
        if btn(
            ui,
            "home_rescan",
            area(setup_r.right() - 78., sy, 64., 28.),
            "다시 찾기",
            false,
            !self.feed.scanning,
            11.5,
        ) {
            self.scan(ui.ctx());
        }
        sy += 38.;

        // Angle selector (정면 · 사선 3D | 측면 2D)
        if let Some(sel) = segment(
            ui,
            area(sx, sy, sw, 32.),
            "home_angle",
            &["정면 · 사선 3D", "측면 2D"],
            usize::from(self.feed.side),
            true,
        ) {
            self.feed.side = sel == 1;
            self.home();
        }
        sy += 42.;

        // Quick 2-pill toggles: 좌우 반전 + 3D 넛지 미리보기
        let half_w = (sw - 8.) * 0.5;
        if btn(
            ui,
            "home_mirror",
            area(sx, sy, half_w, 32.),
            if self.settings.mirror { "좌우 반전 켜짐" } else { "좌우 반전" },
            self.settings.mirror,
            true,
            12.,
        ) {
            self.settings.mirror = !self.settings.mirror;
            self.persist_settings();
        }
        let nudge_btn_r = area(sx + half_w + 8., sy, half_w, 32.);
        self.tour_rects.nudge_btn = Some(nudge_btn_r);
        if btn(
            ui,
            "home_nudge_preview",
            nudge_btn_r,
            "3D 넛지 미리보기",
            false,
            true,
            12.,
        ) {
            self.trigger_nudge_preview();
            self.tour_done[2] = true;
        }
        y = setup_r.bottom() + if compact { 14. } else { 18. };

        // Compact 3-bullet privacy & non-intrusive assurance (multi-accent!)
        if b.bottom() - y > 102. {
            for (col, tag, desc) in [
                (t.blue, "실시간 3D 비교", "파란 기준 윤곽으로 1초 만에 자세 파악"),
                (t.warm, "30초 지속 판별", "잠깐 고개를 숙여도 불필요한 알림 없음"),
                (t.indigo, "100% 로컬 처리", "카메라 영상은 메모리에서만 분석 후 폐기"),
            ] {
                dot(&p, pos2(x + 5., y + 8.), 3.5, col);
                label(&p, x + 16., y + 8., tag, 12.2, t.ink);
                text(&p, pos2(x + 114., y + 8.), L, desc, 11.8, t.dim, false);
                y += 23.;
            }
        }

        // Bottom quiet link to Examples / Comparison demo (de-emphasized per user feedback)
        let foot_y = b.bottom() - 40.;
        line(&p, pos2(x, foot_y - 10.), pos2(x + w, foot_y - 10.), 1., t.divider);
        text(
            &p,
            pos2(x, foot_y + 10.),
            L,
            "카메라 없이 예시를 보고 싶나요?",
            12.,
            t.dim,
            false,
        );
        let link_r = area(x + w - 92., foot_y - 3., 92., 26.);
        let link_hit = ui
            .interact(link_r, Id::new("home_go_examples"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if link_hit.hovered() {
            fill(&p, link_r, 8., t.teal_soft);
        }
        text(&p, link_r.center(), C, "체험 · 비교 →", 12., t.teal, true);
        if link_hit.clicked() {
            self.select_tab(ui.ctx(), Tab::Examples);
        }
    }

    /// Gestalt 3-Band Intuitive Posture Panel (used in both Live Mode and Examples).
    /// Band 1: Hero Verdict (animated score ring + semantic badge + plain-Korean headline & advice)
    /// Band 2: 3 Visual Traffic-Light Zone Bars (목·고개 / 어깨 균형 / 상체·허리)
    /// Band 3: Progressive-Disclosure Accordion (exact degrees, d/L lever model, keypoint dots)
    pub(super) fn metrics(&mut self, ui: &mut Ui, b: Rect, pose: &Pose) {
        let p = ui.painter().clone();
        let t = th();
        card(&p, b, 22.);
        let quiet = self.settings.quiet_motion || self.capture.is_some();
        let inner = b.shrink2(vec2(20., 18.));
        let v = verdict::evaluate(pose, &self.settings, self.live, self.live && self.feed.cal.only);
        let (accent, soft) = level_colors(v.level);

        ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
            ScrollArea::vertical()
                .id_salt("axis_metrics_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let w = ui.available_width();

                    // === BAND 1: HERO VERDICT ===
                    let (hero_r, _) = ui.allocate_exact_size(vec2(w, 108.), Sense::hover());
                    let hp = ui.painter().clone();
                    let ring_c = pos2(hero_r.left() + 46., hero_r.center().y);
                    draw_score_ring(ui, "live_score_ring", ring_c, 39., v.score, v.level, quiet);

                    let tx = ring_c.x + 54.;
                    let tw = (hero_r.right() - tx).max(120.);

                    // Semantic traffic-light badge pill
                    let pill = area(tx, hero_r.top() + 8., 54., 22.);
                    fill(&hp, pill, 11., soft);
                    text(&hp, pill.center(), C, v.level.label(), 11.5, accent, true);

                    let mode_tag = if self.live {
                        if self.relative { "개인 기준 대비" } else { "수직 기준" }
                    } else {
                        "자세 예시"
                    };
                    text(
                        &hp,
                        pos2(pill.right() + 8., pill.center().y),
                        L,
                        mode_tag,
                        11.5,
                        t.mute,
                        false,
                    );

                    // Plain-Korean 1-second headline
                    let hl = hp.layout(
                        v.headline.clone(),
                        FontId::new(17., FontFamily::Name("Bold".into())),
                        t.ink,
                        tw,
                    );
                    let hl_h = hl.size().y;
                    hp.galley(pos2(tx, pill.bottom() + 6.), hl, t.ink);

                    // Plain-Korean actionable advice
                    let adv = hp.layout(v.advice.clone(), FontId::proportional(12.2), t.dim, tw);
                    hp.galley(pos2(tx, pill.bottom() + 10. + hl_h), adv, t.dim);

                    // Conditional Live Sustained-Nudge Progress Banner (only when accumulating or active!)
                    if self.live {
                        let mon = &self.feed.monitor;
                        let bar_track = if t.dark {
                            Color32::from_rgba_unmultiplied(15, 23, 42, 160)
                        } else {
                            WHITE.gamma_multiply(0.8)
                        };
                        if let Some(alert) = &mon.active {
                            ui.add_space(6.);
                            let (nr, _) = ui.allocate_exact_size(vec2(w, 54.), Sense::hover());
                            let np = ui.painter();
                            let rec = (alert.back_ms as f32 / crate::nudge::RETURN_MS as f32).clamp(0., 1.);
                            let bg = if rec > 0. { t.teal_soft } else { t.warm_soft };
                            let col = if rec > 0. { t.teal } else { t.warm };
                            fill(np, nr, 14., bg);
                            label(
                                np,
                                nr.left() + 14.,
                                nr.top() + 18.,
                                if rec > 0. {
                                    "좋아요! 바른 자세로 돌아오고 있어요"
                                } else {
                                    "3D 넛지 안내 중 · 바른 자세로 복귀해 보세요"
                                },
                                12.2,
                                col,
                            );
                            let bar = area(nr.left() + 14., nr.top() + 36., w - 28., 6.);
                            fill(np, bar, 3., bar_track);
                            let prog = if rec > 0. { rec } else { 1. };
                            fill(np, area(bar.left(), bar.top(), bar.width() * prog, 6.), 3., col);
                        } else if mon.is_snoozed() {
                            ui.add_space(6.);
                            let (nr, _) = ui.allocate_exact_size(vec2(w, 34.), Sense::hover());
                            let np = ui.painter();
                            fill(np, nr, 12., t.cloud);
                            let mins = (mon.snooze_remaining_secs() + 59) / 60;
                            label(
                                np,
                                nr.left() + 14.,
                                nr.center().y,
                                format!("알림 미루기 중  ·  약 {mins}분 남음"),
                                12.,
                                t.dim,
                            );
                        } else if let Some((axis_idx, ratio)) = mon.max_sustained(&self.settings) {
                            if ratio > 0.12 {
                                ui.add_space(6.);
                                let (nr, _) = ui.allocate_exact_size(vec2(w, 48.), Sense::hover());
                                let np = ui.painter();
                                fill(np, nr, 14., t.amber_soft);
                                let secs = (ratio * 30.).round() as u32;
                                label(
                                    np,
                                    nr.left() + 14.,
                                    nr.top() + 17.,
                                    format!("{} 지속 중 · {}초 / 30초", AXIS_NAMES[axis_idx], secs),
                                    12.,
                                    t.amber,
                                );
                                let bar = area(nr.left() + 14., nr.top() + 34., w - 28., 5.5);
                                fill(np, bar, 3., bar_track);
                                fill(
                                    np,
                                    area(bar.left(), bar.top(), bar.width() * ratio.clamp(0., 1.), 5.5),
                                    3.,
                                    t.amber,
                                );
                            }
                        }
                    }

                    ui.add_space(12.);
                    let (div1, _) = ui.allocate_exact_size(vec2(w, 1.), Sense::hover());
                    line(ui.painter(), div1.left_center(), div1.right_center(), 1., t.divider);
                    ui.add_space(14.);

                    // === BAND 2: 3 INTUITIVE ZONE BARS ===
                    let (zh, _) = ui.allocate_exact_size(vec2(w, 18.), Sense::hover());
                    label(ui.painter(), zh.left(), zh.center().y, "부위별 균형 상태", 13., t.dim);
                    ui.add_space(8.);

                    for (idx, zone) in v.zones.iter().enumerate() {
                        let (zr, _) = ui.allocate_exact_size(vec2(w, 56.), Sense::hover());
                        let zp = ui.painter();
                        let (zc, zsoft) = level_colors(zone.level);
                        fill(zp, zr, 16., t.surface);

                        // Top row: zone name + summary text + semantic status pill
                        label(zp, zr.left() + 14., zr.top() + 19., zone.name, 13.5, t.ink);
                        let zpill = area(zr.right() - 52., zr.top() + 9., 40., 20.);
                        fill(zp, zpill, 10., zsoft);
                        text(zp, zpill.center(), C, zone.level.label(), 11., zc, true);
                        text(
                            zp,
                            pos2(zpill.left() - 10., zr.top() + 19.),
                            R,
                            &zone.summary,
                            12.,
                            if zone.level == Level::Good || !zone.available { t.dim } else { zc },
                            zone.available,
                        );

                        // Bottom visual gauge bar
                        let bar = area(zr.left() + 14., zr.top() + 38., zr.width() - 28., 6.5);
                        fill(zp, bar, 3.2, t.cloud);
                        if zone.available {
                            if idx == 1 {
                                // Shoulder balance: centered horizontal level indicator!
                                line(
                                    zp,
                                    pos2(bar.center().x, bar.top() - 2.),
                                    pos2(bar.center().x, bar.bottom() + 2.),
                                    1.2,
                                    if t.dark { t.mute } else { rgb(0xb8cbc7) },
                                );
                                let offset = zone.signed * (bar.width() * 0.44);
                                let a = bar.center().x.min(bar.center().x + offset);
                                let bw = offset.abs().max(6.);
                                fill(zp, area(a - if offset.abs() < 3. { 3. } else { 0. }, bar.top(), bw, 6.5), 3.2, zc);
                            } else {
                                let anim = if quiet {
                                    zone.fill
                                } else {
                                    ui.ctx().animate_value_with_time(
                                        Id::new(("zone_bar", idx)),
                                        zone.fill,
                                        0.26,
                                    )
                                };
                                let fill_w = (bar.width() * anim.max(0.08)).min(bar.width());
                                fill(zp, area(bar.left(), bar.top(), fill_w, 6.5), 3.2, zc);
                            }
                        }
                        ui.add_space(8.);
                    }

                    // Quick action pills (live baseline toggle OR 3D nudge preview)
                    ui.add_space(4.);
                    let (qr, _) = ui.allocate_exact_size(vec2(w, 34.), Sense::hover());
                    if self.live {
                        let half = (w - 8.) * 0.5;
                        if btn(
                            ui,
                            "live_rel_toggle",
                            area(qr.left(), qr.top(), half, 32.),
                            if self.relative { "개인 기준 보기" } else { "수직 기준 보기" },
                            self.relative,
                            true,
                            12.,
                        ) {
                            self.relative = !self.relative;
                        }
                        let nb = area(qr.left() + half + 8., qr.top(), half, 32.);
                        self.tour_rects.nudge_btn = Some(nb);
                        if btn(ui, "live_nudge_btn", nb, "3D 넛지 미리보기", false, true, 12.) {
                            self.trigger_nudge_preview();
                            self.tour_done[2] = true;
                        }
                    } else {
                        let nb = area(qr.left(), qr.top(), w, 32.);
                        self.tour_rects.nudge_btn = Some(nb);
                        if btn(ui, "ex_nudge_btn", nb, "이 자세로 3D 넛지 미리보기", false, true, 12.) {
                            self.trigger_nudge_preview();
                            self.tour_done[2] = true;
                        }
                    }

                    ui.add_space(10.);

                    // === BAND 3: PROGRESSIVE DISCLOSURE (Detailed Numbers & Neck Lever Model) ===
                    let (acc_r, _) = ui.allocate_exact_size(vec2(w, 34.), Sense::hover());
                    let acc_hit = ui
                        .interact(acc_r, Id::new("details_accordion"), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    let ap = ui.painter();
                    fill(
                        ap,
                        acc_r,
                        12.,
                        if acc_hit.hovered() { t.cloud } else { t.surface },
                    );
                    label(
                        ap,
                        acc_r.left() + 14.,
                        acc_r.center().y,
                        if self.details_open {
                            "상세 수치 · 목 부담 모델 접기"
                        } else {
                            "상세 수치 · 목 부담 모델 보기"
                        },
                        12.2,
                        t.dim,
                    );
                    text(
                        ap,
                        pos2(acc_r.right() - 14., acc_r.center().y),
                        R,
                        if self.details_open { "▲" } else { "▼" },
                        11.,
                        t.dim,
                        true,
                    );
                    if acc_hit.clicked() {
                        self.details_open = !self.details_open;
                    }

                    if self.details_open {
                        ui.add_space(8.);
                        let angles = pose.angles();
                        let dl = angles[0].map(lever_ratio);
                        let gain = pose.neck.map(lever_gain);
                        let (dr, _) = ui.allocate_exact_size(vec2(w, 168.), Sense::hover());
                        let dp = ui.painter();
                        fill(dp, dr, 16., t.surface);

                        let items = [
                            (
                                "어깨–귀 기울기",
                                angle(angles[0], self.live),
                                pose.neck.map_or("", direction),
                            ),
                            (
                                "골반–어깨 기울기",
                                angle(angles[1], self.live),
                                pose.trunk.map_or("", direction),
                            ),
                            ("어깨 높이 차", signed(pose.tilt, "오른쪽↑", "왼쪽↑"), ""),
                            ("고개 상하 각도", signed(pose.pitch, "들기", "숙임"), ""),
                            (
                                "목 지레팔 (d/L)",
                                dl.map_or("—".into(), |r| format!("{r:.2}")),
                                gain.map_or("", |_| "시각화 지표"),
                            ),
                        ];
                        let mut dy = dr.top() + 18.;
                        for (k, val, note) in items {
                            text(dp, pos2(dr.left() + 14., dy), L, k, 12., t.dim, false);
                            let right_txt = if note.is_empty() {
                                val
                            } else {
                                format!("{val}  ·  {note}")
                            };
                            text(dp, pos2(dr.right() - 14., dy), R, right_txt, 12., t.ink, true);
                            dy += 25.;
                        }

                        // Keypoint visibility dots row
                        let ky = dr.bottom() - 20.;
                        text(dp, pos2(dr.left() + 14., ky), L, "인식 특징점", 11.5, t.dim, false);
                        let mut kx = dr.right() - 14.;
                        for i in (0..6).rev() {
                            let seen = pose.visible[i];
                            let name = PARTS[i];
                            let tw = dp
                                .layout_no_wrap(name.into(), FontId::proportional(10.5), t.dim)
                                .size()
                                .x;
                            text(
                                dp,
                                pos2(kx, ky),
                                R,
                                name,
                                10.5,
                                if seen { t.ink } else { t.mute },
                                seen,
                            );
                            dot(
                                dp,
                                pos2(kx - tw - 6., ky),
                                3.,
                                if seen {
                                    t.teal
                                } else if t.dark {
                                    t.cloud
                                } else {
                                    rgb(0xd0dcd8)
                                },
                            );
                            kx -= tw + 16.;
                        }
                    }
                });
        });
    }

    /// Calibration phase supporting guide card (shown on right pane while framing/calibrating).
    pub(super) fn guide(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let t = th();
        card(&p, b, 22.);
        let x = b.left() + 24.;
        let w = b.width() - 48.;
        let mut y = b.top() + 28.;

        let step_idx = match self.feed.cal.stage {
            Stage::Frame => 0,
            Stage::Still => 1,
            Stage::Nod(_) => 2,
            Stage::Ready => 3,
        };
        label(&p, x, y, "개인 기준 자세 설정", 17., t.ink);
        y += 22.;
        text(
            &p,
            pos2(x, y),
            L,
            "내 체형과 카메라 각도에 맞춰 기준선을 잡아요",
            12.,
            t.dim,
            false,
        );
        y += 28.;

        for (i, (title, desc)) in [
            ("1. 구도 확인", "귀·어깨(가능하면 골반까지)가 화면에 들어오게 앉아요"),
            ("2. 기준 자세 (2초)", "평소 편안한 바른 자세로 정면을 바라봐요"),
            ("3. 고개 각도 보정", "살짝 숙였다 들며 고개 기준을 맞춰요 (건너뛰기 가능)"),
        ]
        .into_iter()
        .enumerate()
        {
            let active = i == step_idx;
            let done = i < step_idx;
            let sr = area(x, y, w, 64.);
            fill(
                &p,
                sr,
                16.,
                if active {
                    t.blue_soft
                } else if done {
                    t.teal_soft
                } else {
                    t.surface
                },
            );
            label(
                &p,
                sr.left() + 14.,
                sr.top() + 20.,
                if done { format!("✓ {title}") } else { title.into() },
                13.,
                if active || done { t.teal } else { t.ink },
            );
            let dg = p.layout(desc.into(), FontId::proportional(11.5), t.dim, w - 28.);
            p.galley(pos2(sr.left() + 14., sr.top() + 34.), dg, t.dim);
            y += 72.;
        }

        // Keypoint readiness indicators
        y += 8.;
        label(&p, x, y, "현재 인식 상태", 12.5, t.dim);
        y += 18.;
        let vis = self.feed.sample.as_ref().map_or([false; 6], |s| s.visible);
        let labels_kr = ["왼쪽 귀", "오른쪽 귀", "왼쪽 어깨", "오른쪽 어깨", "왼쪽 골반", "오른쪽 골반"];
        let cw = (w - 12.) / 3.;
        for (i, &part) in labels_kr.iter().enumerate() {
            let col = i % 3;
            let row = i / 3;
            let pr = area(x + col as f32 * (cw + 6.), y + row as f32 * 32., cw, 26.);
            fill(&p, pr, 8., if vis[i] { t.teal_soft } else { t.surface });
            dot(
                &p,
                pos2(pr.left() + 11., pr.center().y),
                3.5,
                if vis[i] {
                    t.teal
                } else if t.dark {
                    t.mute
                } else {
                    rgb(0xc7d6d2)
                },
            );
            text(
                &p,
                pos2(pr.left() + 20., pr.center().y),
                L,
                part,
                11.5,
                if vis[i] { t.ink } else { t.mute },
                vis[i],
            );
        }

        if self.feed.fps > 0. {
            text(
                &p,
                pos2(x, b.bottom() - 22.),
                L,
                format!("카메라 입력 {:.0} fps  ·  로컬 분석 중", self.feed.fps),
                11.5,
                t.mute,
                false,
            );
        }
    }

    /// Optional compact left sidebar shown ONLY when an Astra 3D depth camera is actively running.
    pub(super) fn sidebar(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let t = th();
        card(&p, b, 20.);
        let x = b.left() + 16.;
        let w = b.width() - 32.;
        let mut y = b.top() + 20.;

        label(&p, x, y, "Astra 깊이 카메라", 14.5, t.ink);
        y += 22.;

        let ph = w * 0.75;
        let rgb_r = area(x, y, w, ph);
        color_preview(&p, rgb_r, 14., &self.feed, self.settings.mirror);
        y += ph + 12.;

        // Depth preview with interactive 2-pin depth distance target selection
        let z_r = area(x, y, w, ph);
        fill(&p, z_r, 14., rgb(0x162628));
        if let Some(tex) = &self.feed.z {
            rounded_texture(
                &p,
                z_r,
                14.,
                tex.id(),
                Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            );
        } else {
            text(&p, z_r.center(), C, "깊이 영상 대기", 12., WHITE, false);
        }
        for (i, &[u, v]) in self.feed.pins.iter().enumerate() {
            let at = pos2(z_r.left() + u * z_r.width(), z_r.top() + v * z_r.height());
            dot(&p, at, 6., WHITE);
            dot(&p, at, 4., if i == 0 { t.teal } else { t.warm });
        }
        let z_hit = ui
            .interact(z_r, Id::new("depth_pins"), Sense::click())
            .on_hover_cursor(CursorIcon::Crosshair);
        if z_hit.clicked() {
            if let Some(pos) = z_hit.interact_pointer_pos() {
                let u = ((pos.x - z_r.left()) / z_r.width()).clamp(0., 1.);
                let v = ((pos.y - z_r.top()) / z_r.height()).clamp(0., 1.);
                self.pin(Some([u, v]));
            }
        }
        y += ph + 12.;

        if !self.feed.pins.is_empty()
            && btn(ui, "clear_pins", area(x, y, w, 30.), "깊이 지점 초기화", false, true, 12.)
        {
            self.pin(None);
        }
    }
}
