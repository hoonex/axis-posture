//! Period-Tailored Apple Health-style Posture Reports (`오늘` / `최근 7일` / `최근 30일` + `기간 설정`)
//! and Unified Full-Workspace Settings Page (16:9 Studio Display + iOS-26 Sliders + Custom Generous Advanced Controls).
use super::*;
use crate::store::{self, SessionRecord, AXIS_NAMES, DEFAULT_LIMITS};

/// Exact Gregorian calendar conversion (Howard Hinnant algorithm, days since 1970-01-01).
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let y = (y + i64::from(m <= 2)) as i32;
    (y, m, d)
}

fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = m as u64;
    let d = d as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

/// Day of week for `days` since 1970-01-01 (0 = Sunday .. 6 = Saturday).
fn weekday_sun0(days: i64) -> i64 {
    (days + 4).rem_euclid(7)
}

fn local_day_kst(unix_secs: u64) -> i64 {
    ((unix_secs + 9 * 3600) / 86_400) as i64
}

fn fmt_short_day(days: i64) -> String {
    let (y, m, d) = civil_from_days(days);
    format!("{y}.{m:02}.{d:02}")
}

fn fmt_tiny_day(days: i64) -> String {
    let (_, m, d) = civil_from_days(days);
    format!("{m}.{d:02}")
}

/// Crisp vector calendar glyph (clean outline + binding rings + header rule — zero emoji boxes!).
fn paint_calendar_icon(p: &Painter, center: Pos2, col: Color32) {
    let b = box_at(center + vec2(0., 0.8), 13.0, 11.4);
    p.rect_stroke(b, 2.6, Stroke::new(1.35_f32, col), StrokeKind::Inside);
    line(p, pos2(b.left() + 1., b.top() + 3.8), pos2(b.right() - 1., b.top() + 3.8), 1.2, col);
    line(p, pos2(b.left() + 3.4, b.top() - 1.7), pos2(b.left() + 3.4, b.top() + 1.4), 1.35, col);
    line(p, pos2(b.right() - 3.4, b.top() - 1.7), pos2(b.right() - 3.4, b.top() + 1.4), 1.35, col);
    dot(p, pos2(b.center().x - 2.3, b.bottom() - 3.3), 1.0, col);
    dot(p, pos2(b.center().x + 2.3, b.bottom() - 3.3), 1.0, col);
}

fn session_score(s: &SessionRecord) -> u8 {
    let max_ratio = (0..7)
        .filter(|&i| s.valid_ms[i] > 0)
        .map(|i| s.over_ms[i] as f32 / s.valid_ms[i] as f32)
        .fold(0_f32, f32::max);
    ((1. - max_ratio * 1.15).clamp(0.25, 1.0) * 100.).round() as u8
}

fn score_level(score: Option<u8>) -> Level {
    match score {
        None => Level::Unknown,
        Some(s) if s >= 85 => Level::Good,
        Some(s) if s >= 65 => Level::Caution,
        Some(_) => Level::Alert,
    }
}

/// Custom spacious Apple threshold slider row (replaces tiny default egui checkboxes/sliders!).
fn advanced_limit_row(
    ui: &mut Ui,
    r: Rect,
    idx: usize,
    name: &str,
    enabled: &mut bool,
    limit: &mut f32,
) -> bool {
    let p = ui.painter().clone();
    let t = th();
    let mut changed = false;
    let disabled_bg = if t.dark { rgb(0x141b2a) } else { rgb(0xf6f8fb) };
    fill(&p, r, 14., if *enabled { t.surface } else { disabled_bg });

    // Clean pill toggle on left
    let tog_r = area(r.left() + 14., r.center().y - 11., 38., 22.);
    let tog_key = ui.id().with(("adv_en", idx));
    let tog_hit = ui
        .interact(tog_r.expand(4.), tog_key, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let anim = ui.ctx().animate_bool_with_time(tog_key.with("a"), *enabled, 0.16);
    let off_col = if t.dark { rgb(0x334155) } else { rgb(0xcbd5e1) };
    fill(&p, tog_r, 11., off_col.lerp_to_gamma(t.teal, anim));
    dot(&p, pos2(tog_r.center().x - 8. + anim * 16., tog_r.center().y), 8., WHITE);
    if tog_hit.clicked() {
        *enabled = !*enabled;
        changed = true;
    }

    // Readable axis name
    label(
        &p,
        tog_r.right() + 14.,
        r.center().y,
        name,
        13.5,
        if *enabled { t.ink } else { t.mute },
    );

    // Right readouts: crisp degree pill + recovery angle
    let rec_r = area(r.right() - 78., r.center().y - 11., 66., 22.);
    text(
        &p,
        pos2(rec_r.right(), r.center().y),
        R,
        format!("복귀 {:.1}°", *limit * 0.6),
        11.8,
        t.dim,
        false,
    );
    let val_r = area(rec_r.left() - 62., r.center().y - 13., 54., 26.);
    fill(&p, val_r, 13., if *enabled { t.blue_soft } else { t.cloud });
    text(
        &p,
        val_r.center(),
        C,
        format!("{:.1}°", *limit),
        12.5,
        if *enabled { t.blue } else { t.mute },
        true,
    );

    // Wide crisp custom slider track in the middle
    let tr_l = r.left() + 162.;
    let tr_r = (val_r.left() - 18.).max(tr_l + 60.);
    let track = area(tr_l, r.center().y - 3., tr_r - tr_l, 6.);
    let hit = ui
        .interact(track.expand2(vec2(10., 14.)), ui.id().with(("adv_sl", idx)), Sense::click_and_drag())
        .on_hover_cursor(if *enabled { CursorIcon::Grab } else { CursorIcon::Default });
    if *enabled && (hit.clicked() || hit.dragged()) {
        if let Some(pt) = hit.interact_pointer_pos() {
            let u = ((pt.x - track.left()) / track.width().max(1.)).clamp(0., 1.);
            let next = 3.0 + u * 32.0;
            let snapped = (next * 2.0).round() * 0.5;
            if (snapped - *limit).abs() > 0.01 {
                *limit = snapped.clamp(3.0, 35.0);
                changed = true;
            }
        }
    }
    let u = ((*limit - 3.0) / 32.0).clamp(0., 1.);
    fill(&p, track, 3., if t.dark { t.cloud } else { rgb(0xdde5ef) });
    let active_col = if *enabled { t.blue } else { t.mute };
    fill(&p, area(track.left(), track.top(), (track.width() * u).max(6.), 6.), 3., active_col);
    let kx = track.left() + track.width() * u;
    dot(
        &p,
        pos2(kx, track.center().y + 1.),
        10.,
        Color32::from_rgba_unmultiplied(0, 0, 0, if t.dark { 75 } else { 22 }),
    );
    dot(&p, pos2(kx, track.center().y), 10., if t.dark { rgb(0xf1f5f9) } else { WHITE });
    p.circle_stroke(pos2(kx, track.center().y), 10., Stroke::new(1.0_f32, active_col.gamma_multiply(0.45)));

    changed
}

impl App {
    pub(super) fn reports_page(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let t = th();
        let x = b.left();
        let w = b.width();
        let mut y = b.top();
        let quiet = self.settings.quiet_motion || self.capture.is_some();

        // Ensure calendar default month/year is initialized to today (KST)
        let now = store::now_unix();
        let day = 86_400u64;
        let today_day = local_day_kst(now);
        let (today_y, today_m, _) = civil_from_days(today_day);
        if self.report_cal_year == 0 {
            self.report_cal_year = today_y;
            self.report_cal_month = today_m;
            self.report_cal_start_day = Some(today_day - 13);
            self.report_cal_end_day = Some(today_day);
            self.report_cal_draft_start = Some(today_day - 13);
            self.report_cal_draft_end = Some(today_day);
        }

        // === TOP PERIOD BAR: [오늘 | 최근 7일 | 최근 30일]  +  [📅 기간 설정] ===
        let seg_sel = if self.report_period < 3 {
            self.report_period
        } else {
            3 // none highlighted inside the 3-tab pill when custom calendar range is active
        };
        if let Some(sel) = segment(
            ui,
            area(x, y, 286., 36.),
            "rep_period",
            &["오늘", "최근 7일", "최근 30일"],
            seg_sel,
            true,
        ) {
            self.report_period = sel;
            self.report_custom_open = false;
        }

        let custom_active = self.report_period == 3;
        let custom_label = if custom_active {
            if self.report_cal_all_time {
                "전체 기간".to_owned()
            } else if let (Some(a), Some(b)) = (self.report_cal_start_day, self.report_cal_end_day) {
                let (lo, hi) = (a.min(b), a.max(b));
                format!("{}–{}", fmt_tiny_day(lo), fmt_tiny_day(hi))
            } else {
                "기간 설정".to_owned()
            }
        } else {
            "기간 설정".to_owned()
        };
        // Match the neighboring `[오늘 | 최근 7일 | 최근 30일]` segmented pill track & inset active pill + crisp Calendar Icon!
        let custom_w = if custom_active && !self.report_cal_all_time { 142. } else { 118. };
        let custom_r = area(x + 298., y, custom_w, 36.);
        let custom_key = ui.id().with("rep_custom_toggle");
        let custom_hit = ui
            .interact(custom_r, custom_key, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let custom_hover = ui
            .ctx()
            .animate_bool_with_time(custom_key.with("h"), custom_hit.hovered(), 0.14);
        let custom_on = custom_active || self.report_custom_open;
        fill(&p, custom_r, 18., t.seg_track);
        let inner_r = custom_r.shrink(3.);
        if custom_on {
            fill(&p, inner_r, inner_r.height() * 0.5, t.seg_pill);
        } else if custom_hover > 0.01 {
            let hcol = if t.dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, (18. * custom_hover) as u8)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, (130. * custom_hover) as u8)
            };
            fill(&p, inner_r, inner_r.height() * 0.5, hcol);
        }
        let custom_fg = if custom_on {
            t.teal
        } else {
            t.dim.lerp_to_gamma(t.ink, custom_hover)
        };
        let lbl_g = p.layout_no_wrap(
            custom_label,
            FontId::new(
                12.5,
                if custom_on {
                    FontFamily::Name("Bold".into())
                } else {
                    FontFamily::Proportional
                },
            ),
            custom_fg,
        );
        let content_w = 18. + lbl_g.size().x;
        let sx = custom_r.center().x - content_w * 0.5;
        paint_calendar_icon(&p, pos2(sx + 6.5, custom_r.center().y), custom_fg);
        p.galley(
            pos2(sx + 18., custom_r.center().y - lbl_g.size().y * 0.5),
            lbl_g,
            custom_fg,
        );
        if custom_hit.clicked() {
            self.report_custom_open = !self.report_custom_open;
            if self.report_custom_open {
                self.report_cal_ym_mode = false;
                self.report_cal_draft_start = self.report_cal_start_day;
                self.report_cal_draft_end = self.report_cal_end_day;
            }
        }

        let filtered: Vec<SessionRecord> = self
            .sessions
            .iter()
            .filter(|s| match self.report_period {
                0 => s.started_unix == 0 || s.started_unix >= now.saturating_sub(day),
                1 => s.started_unix == 0 || s.started_unix >= now.saturating_sub(7 * day),
                2 => s.started_unix == 0 || s.started_unix >= now.saturating_sub(30 * day),
                _ => {
                    if self.report_cal_all_time {
                        true
                    } else if let (Some(a), Some(b)) =
                        (self.report_cal_start_day, self.report_cal_end_day)
                    {
                        let sd = local_day_kst(s.started_unix);
                        sd >= a.min(b) && sd <= a.max(b)
                    } else {
                        true
                    }
                }
            })
            .cloned()
            .collect();
        let period_caption = match self.report_period {
            0 => "오늘 (최근 24시간)".to_owned(),
            1 => "최근 7일 주간 추세".to_owned(),
            2 => "최근 30일 월간 습관".to_owned(),
            _ => {
                if self.report_cal_all_time {
                    "전체 누적 기록".to_owned()
                } else if let (Some(a), Some(b)) =
                    (self.report_cal_start_day, self.report_cal_end_day)
                {
                    format!("{} ~ {}", fmt_short_day(a.min(b)), fmt_short_day(a.max(b)))
                } else {
                    "달력 지정 기간".to_owned()
                }
            }
        };
        text(
            &p,
            pos2(custom_r.right() + 14., y + 18.),
            L,
            format!("{period_caption}  ·  세션 {}건", filtered.len()),
            12.5,
            t.dim,
            false,
        );
        y += 46.;

        // === SPRING-UNFOLDING INTERACTIVE CALENDAR DATE-RANGE PICKER (YEAR / MONTH / RANGE) ===
        if self.report_custom_open && ui.ctx().input(|i| i.key_pressed(Key::Escape)) {
            self.report_custom_open = false;
        }
        let dd_t = if quiet {
            if self.report_custom_open { 1. } else { 0. }
        } else {
            ui.ctx()
                .animate_bool_with_time(Id::new("rep_cal_spring"), self.report_custom_open, 0.24)
        };
        if dd_t > 0.01 {
            let spring = if self.report_custom_open {
                let inv = 1. - dd_t;
                let c1 = 1.50_f32;
                let c3 = c1 + 1.;
                (1. + c3 * (-inv).powi(3) + c1 * inv * inv).clamp(0.08, 1.035)
            } else {
                dd_t * dd_t * (3. - 2. * dd_t)
            };
            let full_w = 304.;
            let full_h = 316.;
            let cur_h = (full_h * spring).max(20.);
            let dd_r = area(custom_r.left(), custom_r.bottom() + 7., full_w, cur_h);

            let mut clicked_inside_dd = false;
            let mut apply_range = false;
            let mut pick_all_time = false;
            let mut session_days = std::collections::HashSet::new();
            for s in &self.sessions {
                session_days.insert(local_day_kst(s.started_unix));
            }

            Area::new(Id::new("rep_custom_calendar_popover"))
                .order(Order::Foreground)
                .fixed_pos(dd_r.min)
                .interactable(self.report_custom_open)
                .show(ui.ctx(), |ui| {
                    let (mr, _) = ui.allocate_exact_size(dd_r.size(), Sense::hover());
                    let dp = ui.painter().with_clip_rect(mr.expand(10.));
                    fill(
                        &dp,
                        mr.translate(vec2(0., 7.)),
                        20.,
                        Color32::from_rgba_unmultiplied(0, 0, 0, if t.dark { 118 } else { 30 }),
                    );
                    self.glass
                        .paint_glass(&dp, mr, GlassStyle::floating_bar(20., t.dark));
                    fill(
                        &dp,
                        mr,
                        20.,
                        t.card.gamma_multiply(if t.dark { 0.90 } else { 0.93 }),
                    );
                    dp.rect_stroke(
                        mr,
                        20.,
                        Stroke::new(
                            1.0_f32,
                            if t.dark {
                                Color32::from_rgba_unmultiplied(148, 163, 184, 52)
                            } else {
                                Color32::from_rgba_unmultiplied(15, 23, 42, 24)
                            },
                        ),
                        StrokeKind::Inside,
                    );

                    let cp = ui.painter().with_clip_rect(mr.shrink(2.));
                    let ix = mr.left() + 14.;
                    let iw = mr.width() - 28.;
                    let hy = mr.top() + 26.;

                    // Header: [«] [‹]  [2026년 12월]  [›] [»]
                    for (id_s, bx, lbl, act) in [
                        ("cal_py", ix, "«", 0u8),
                        ("cal_pm", ix + 30., "‹", 1),
                        ("cal_nm", mr.right() - 14. - 56., "›", 2),
                        ("cal_ny", mr.right() - 14. - 26., "»", 3),
                    ] {
                        let br = area(bx, hy - 13., 26., 26.);
                        let h = ui
                            .interact(br, Id::new(id_s), Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand);
                        fill(&cp, br, 13., if h.hovered() { t.btn_hover } else { t.btn_idle });
                        text(&cp, br.center(), C, lbl, 13.5, t.ink, true);
                        if h.clicked() {
                            clicked_inside_dd = true;
                            match act {
                                0 => self.report_cal_year -= 1,
                                1 => {
                                    if self.report_cal_month == 1 {
                                        self.report_cal_month = 12;
                                        self.report_cal_year -= 1;
                                    } else {
                                        self.report_cal_month -= 1;
                                    }
                                }
                                2 => {
                                    if self.report_cal_month == 12 {
                                        self.report_cal_month = 1;
                                        self.report_cal_year += 1;
                                    } else {
                                        self.report_cal_month += 1;
                                    }
                                }
                                _ => self.report_cal_year += 1,
                            }
                        }
                    }

                    let ym_r = box_at(pos2(mr.center().x, hy), 118., 28.);
                    let ym_hit = ui
                        .interact(ym_r, Id::new("cal_ym_toggle"), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    if ym_hit.hovered() || self.report_cal_ym_mode {
                        fill(&cp, ym_r, 14., if self.report_cal_ym_mode { t.teal_soft } else { t.surface });
                    }
                    text(
                        &cp,
                        ym_r.center(),
                        C,
                        format!("{}년 {}월", self.report_cal_year, self.report_cal_month),
                        13.5,
                        if self.report_cal_ym_mode || ym_hit.hovered() { t.teal } else { t.ink },
                        true,
                    );
                    if ym_hit.clicked() {
                        clicked_inside_dd = true;
                        self.report_cal_ym_mode = !self.report_cal_ym_mode;
                    }

                    let grid_top = hy + 24.;
                    if self.report_cal_ym_mode {
                        // Year + 12-Month Quick Picker Grid
                        let yr_y = grid_top + 14.;
                        text(
                            &cp,
                            pos2(mr.center().x, yr_y),
                            C,
                            format!("{}년 — 월 선택", self.report_cal_year),
                            12.5,
                            t.dim,
                            true,
                        );
                        let mg_top = yr_y + 22.;
                        let cw = (iw - 18.) / 4.;
                        let ch = 40.;
                        for m in 1..=12u32 {
                            let col_i = ((m - 1) % 4) as f32;
                            let row_i = ((m - 1) / 4) as f32;
                            let cr = area(ix + col_i * (cw + 6.), mg_top + row_i * (ch + 8.), cw, ch);
                            let h = ui
                                .interact(cr, Id::new(("cal_m_btn", m)), Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand);
                            let cur = m == self.report_cal_month;
                            fill(
                                &cp,
                                cr,
                                11.,
                                if cur {
                                    t.teal
                                } else if h.hovered() {
                                    t.blue_soft
                                } else {
                                    t.surface
                                },
                            );
                            text(
                                &cp,
                                cr.center(),
                                C,
                                format!("{m}월"),
                                12.5,
                                if cur { WHITE } else if h.hovered() { t.blue } else { t.ink },
                                true,
                            );
                            if h.clicked() {
                                clicked_inside_dd = true;
                                self.report_cal_month = m;
                                self.report_cal_ym_mode = false;
                            }
                        }
                    } else {
                        // 7-Column Weekday Header + 6x7 Day Range Grid
                        let cell_w = iw / 7.;
                        let wdays = ["일", "월", "화", "수", "목", "금", "토"];
                        for (wi, &wd) in wdays.iter().enumerate() {
                            text(
                                &cp,
                                pos2(ix + wi as f32 * cell_w + cell_w * 0.5, grid_top + 6.),
                                C,
                                wd,
                                11.,
                                if wi == 0 { t.warm.gamma_multiply(0.85) } else { t.mute },
                                true,
                            );
                        }

                        let first_day = days_from_civil(self.report_cal_year, self.report_cal_month, 1);
                        let start_day = first_day - weekday_sun0(first_day);
                        let (lo, hi) = match (self.report_cal_draft_start, self.report_cal_draft_end) {
                            (Some(a), Some(b)) => (Some(a.min(b)), Some(a.max(b))),
                            (Some(a), None) => (Some(a), Some(a)),
                            _ => (None, None),
                        };
                        let rows_top = grid_top + 20.;
                        let cell_h = 32.;
                        for idx in 0..42i64 {
                            let d = start_day + idx;
                            let (_, cm, cd) = civil_from_days(d);
                            let col_i = (idx % 7) as f32;
                            let row_i = (idx / 7) as f32;
                            let cr = area(ix + col_i * cell_w, rows_top + row_i * cell_h, cell_w, cell_h);
                            let is_edge = lo == Some(d) || hi == Some(d);
                            let in_range = lo.zip(hi).is_some_and(|(a, b)| d > a && d < b);
                            let is_out = cm != self.report_cal_month;
                            let is_today = d == today_day;

                            if in_range {
                                fill(&cp, area(cr.left(), cr.top() + 2., cr.width(), cr.height() - 4.), 0., t.teal_soft);
                            }
                            let h = ui
                                .interact(cr, Id::new(("cal_d", d)), Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand);
                            if is_edge {
                                dot(&cp, cr.center(), 14., t.teal);
                            } else if h.hovered() {
                                dot(&cp, cr.center(), 14., t.surface);
                            }
                            if is_today && !is_edge {
                                cp.circle_stroke(cr.center(), 13.5, Stroke::new(1.3_f32, t.blue));
                            }
                            let fg = if is_edge {
                                WHITE
                            } else if in_range {
                                t.teal
                            } else if is_today {
                                t.blue
                            } else if is_out {
                                t.mute.gamma_multiply(0.55)
                            } else {
                                t.ink
                            };
                            text(&cp, cr.center() - vec2(0., 1.), C, format!("{cd}"), 11.8, fg, is_edge || is_today || in_range);
                            if session_days.contains(&d) {
                                dot(
                                    &cp,
                                    pos2(cr.center().x, cr.bottom() - 4.5),
                                    2.0,
                                    if is_edge { WHITE } else { t.blue },
                                );
                            }
                            if h.clicked() {
                                clicked_inside_dd = true;
                                match (self.report_cal_draft_start, self.report_cal_draft_end) {
                                    (Some(_), Some(_)) | (None, _) => {
                                        self.report_cal_draft_start = Some(d);
                                        self.report_cal_draft_end = None;
                                    }
                                    (Some(a), None) => {
                                        self.report_cal_draft_start = Some(a.min(d));
                                        self.report_cal_draft_end = Some(a.max(d));
                                    }
                                }
                            }
                        }
                    }

                    // Footer divider + [전체 기간] + Range label + [적용]
                    let foot_y = mr.top() + full_h - 46.;
                    line(&cp, pos2(ix, foot_y), pos2(mr.right() - 14., foot_y), 1., t.divider);
                    if btn(ui, "cal_all_btn", area(ix, foot_y + 9., 68., 28.), "전체 기간", self.report_cal_all_time && self.report_period == 3, true, 11.2) {
                        clicked_inside_dd = true;
                        pick_all_time = true;
                    }
                    let range_txt = match (self.report_cal_draft_start, self.report_cal_draft_end) {
                        (Some(a), Some(b)) => format!("{}–{}", fmt_tiny_day(a.min(b)), fmt_tiny_day(a.max(b))),
                        (Some(a), None) => format!("{} ~ 종료일", fmt_tiny_day(a)),
                        _ => "날짜 선택".into(),
                    };
                    text(&cp, pos2(ix + 76., foot_y + 23.), L, range_txt, 11.2, t.dim, false);
                    if btn(ui, "cal_apply_btn", area(mr.right() - 14. - 56., foot_y + 9., 56., 28.), "적용", true, self.report_cal_draft_start.is_some(), 11.8) {
                        clicked_inside_dd = true;
                        apply_range = true;
                    }
                    if mr.contains(ui.input(|i| i.pointer.interact_pos()).unwrap_or_default())
                        && ui.input(|i| i.pointer.any_click())
                    {
                        clicked_inside_dd = true;
                    }
                });

            if pick_all_time {
                self.report_cal_all_time = true;
                self.report_period = 3;
                self.report_custom_open = false;
            } else if apply_range {
                if let Some(a) = self.report_cal_draft_start {
                    let b = self.report_cal_draft_end.unwrap_or(a);
                    self.report_cal_all_time = false;
                    self.report_cal_start_day = Some(a.min(b));
                    self.report_cal_end_day = Some(a.max(b));
                    self.report_period = 3;
                    self.report_custom_open = false;
                }
            } else if self.report_custom_open
                && !custom_hit.clicked()
                && !clicked_inside_dd
                && ui.ctx().input(|i| i.pointer.any_pressed())
            {
                if let Some(pos) = ui.ctx().input(|i| i.pointer.interact_pos()) {
                    if !dd_r.contains(pos) && !custom_r.contains(pos) {
                        self.report_custom_open = false;
                    }
                }
            }

            if dd_t > 0.01 && dd_t < 0.99 && !quiet {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(16));
            }
        }

        // Aggregate statistics for the selected period
        let total_obs: u64 = filtered.iter().map(|s| s.observed_ms).sum();
        let total_shown: u32 = filtered.iter().map(|s| s.nudges_shown).sum();
        let total_rec: u32 = filtered.iter().map(|s| s.nudges_recovered).sum();
        let mut axis_valid = [0u64; 7];
        let mut axis_over = [0u64; 7];
        let mut axis_peak = [0f32; 7];
        for s in &filtered {
            for i in 0..7 {
                axis_valid[i] += s.valid_ms[i];
                axis_over[i] += s.over_ms[i];
                axis_peak[i] = axis_peak[i].max(s.peak_deg[i]);
            }
        }
        let top_axis = (0..7)
            .filter(|&i| axis_over[i] > 0)
            .max_by_key(|&i| axis_over[i]);

        let period_score: Option<u8> = if total_obs > 0 {
            let max_ratio = (0..7)
                .filter(|&i| axis_valid[i] > 0)
                .map(|i| axis_over[i] as f32 / axis_valid[i] as f32)
                .fold(0_f32, f32::max);
            Some(((1. - max_ratio * 1.15).clamp(0.25, 1.0) * 100.).round() as u8)
        } else {
            None
        };
        let period_level = score_level(period_score);

        // === HERO INSIGHT BANNER (adapts copy & tag to Today / 7d / 30d / Custom) ===
        let hero_h = 112.;
        let hero_r = area(x, y, w, hero_h);
        card(&p, hero_r, 22.);
        let ring_c = pos2(hero_r.left() + 68., hero_r.center().y);
        panel::draw_score_ring(ui, "report_ring", ring_c, 38., period_score, period_level, quiet);

        let tx = ring_c.x + 58.;
        let headline = match (self.report_period, period_score, top_axis) {
            (_, None, _) => format!("{period_caption}에 측정된 기록이 아직 없어요"),
            (0, Some(s), _) if s >= 85 => "오늘 자세 균형이 아주 훌륭해요".to_owned(),
            (0, Some(_), Some(i)) => format!("오늘은 {} 자세를 한 번 더 신경 써 보세요", AXIS_NAMES[i]),
            (1, Some(s), _) if s >= 85 => "최근 7일간 바른 자세 습관이 잘 유지되고 있어요".to_owned(),
            (1, Some(_), Some(i)) => format!("최근 7일간 {} 이탈이 가장 자주 나타났어요", AXIS_NAMES[i]),
            (2, Some(s), _) if s >= 85 => "한 달 동안 꾸준하고 안정적인 자세를 지켰어요".to_owned(),
            (2, Some(_), Some(i)) => format!("한 달 기록에서 {} 습관 개선 효과가 가장 클 거예요", AXIS_NAMES[i]),
            (_, Some(_), Some(i)) => format!("선택 기간에서 {} 이탈 비중이 가장 높았어요", AXIS_NAMES[i]),
            (_, Some(_), None) => "기준 범위 안에서 아주 안정적으로 유지했어요".to_owned(),
        };
        label(&p, tx, hero_r.top() + 36., headline, 17.5, t.ink);
        let summary_line = if total_obs > 0 {
            let rec_txt = if total_shown > 0 {
                format!(
                    "3D 넛지 복귀율 {:.0}% ({total_rec}/{total_shown})",
                    total_rec as f32 / total_shown as f32 * 100.
                )
            } else {
                "3D 넛지 발생 0회".into()
            };
            format!(
                "총 관측 {}   ·   {}   ·   세션 {}건",
                store::format_duration(total_obs),
                rec_txt,
                filtered.len()
            )
        } else {
            "실시간 측정을 마치면 기간별 타임라인, 주간 그래프, 월간 히트맵이 여기에 자동 정리됩니다.".into()
        };
        text(&p, pos2(tx, hero_r.top() + 68.), L, summary_line, 13., t.dim, false);

        if btn(
            ui,
            "rep_nudge_preview",
            area(hero_r.right() - 284., hero_r.center().y - 18., 140., 36.),
            "알림 미리보기",
            true,
            self.settings.nudge_mode != 2,
            12.5,
        ) {
            self.trigger_nudge_preview();
        }
        if btn(
            ui,
            "rep_csv",
            area(hero_r.right() - 134., hero_r.center().y - 18., 114., 36.),
            "CSV 내보내기",
            false,
            !filtered.is_empty(),
            12.5,
        ) {
            match store::export_csv(&filtered) {
                Ok(path) => {
                    self.report_notice = format!("CSV 저장 완료: {}", path.display());
                }
                Err(e) => {
                    self.report_notice = format!("내보내기 실패: {e}");
                }
            }
        }

        y += hero_h + 20.;
        let body_h = (b.bottom() - y).max(240.);
        let gutter = 20.;
        let left_w = (w * 0.59).clamp(400., 800.);
        let right_w = (w - left_w - gutter).max(260.);

        // === LEFT MAIN CARD: PERIOD-SPECIFIC VISUALIZATION! ===
        let left_r = area(x, y, left_w, body_h);
        card(&p, left_r, 22.);
        let lx = left_r.left() + 24.;
        let lw = left_r.width() - 48.;

        match self.report_period {
            // --- VIEW 0: 오늘 (Hourly Activity Timeline + 3 Core Zone Cards) ---
            0 => {
                label(&p, lx, left_r.top() + 28., "오늘의 시간대별 자세 흐름", 16., t.ink);
                text(&p, pos2(left_r.right() - 24., left_r.top() + 28.), R, "6개 시간대 집중도", 11.8, t.dim, false);

                let chart_r = area(lx, left_r.top() + 52., lw, (body_h * 0.36).clamp(112., 168.));
                fill(&p, chart_r, 16., t.surface);
                let slots = ["새벽", "오전", "점심", "오후", "저녁", "밤"];
                let mut bucket_obs = [0u64; 6];
                let mut bucket_score_sum = [0u64; 6];
                let mut bucket_cnt = [0u64; 6];
                for s in &filtered {
                    // Local KST-ish (+9h) hour bucket from unix timestamp
                    let hour = ((s.started_unix + 9 * 3600) % 86_400) / 3600;
                    let bi = ((hour / 4) as usize).min(5);
                    bucket_obs[bi] += s.observed_ms;
                    bucket_score_sum[bi] += session_score(s) as u64;
                    bucket_cnt[bi] += 1;
                }
                let max_obs = bucket_obs.iter().copied().max().unwrap_or(0).max(1);
                let col_w = (chart_r.width() - 32.) / 6.;
                for i in 0..6 {
                    let cx = chart_r.left() + 16. + i as f32 * col_w + col_w * 0.5;
                    let bar_w = (col_w * 0.44).clamp(18., 38.);
                    let base_y = chart_r.bottom() - 28.;
                    let max_h = (chart_r.height() - 56.).max(24.);
                    if bucket_cnt[i] > 0 {
                        let avg_sc = (bucket_score_sum[i] / bucket_cnt[i]) as u8;
                        let (col, _) = level_colors(score_level(Some(avg_sc)));
                        let bh = ((bucket_obs[i] as f32 / max_obs as f32) * max_h).max(14.);
                        let br = area(cx - bar_w * 0.5, base_y - bh, bar_w, bh);
                        fill(&p, br, 8., col);
                        text(&p, pos2(cx, br.top() - 10.), C, format!("{avg_sc}점"), 11., col, true);
                    } else {
                        fill(&p, area(cx - bar_w * 0.5, base_y - 6., bar_w, 6.), 3., t.cloud);
                    }
                    text(&p, pos2(cx, chart_r.bottom() - 13.), C, slots[i], 11.5, t.dim, bucket_cnt[i] > 0);
                }

                // Bottom half: 3 Core Intuitive Zone Cards (목·고개 / 어깨 균형 / 상체·허리)
                let z_top = chart_r.bottom() + 20.;
                label(&p, lx, z_top, "오늘의 핵심 3부위 체크", 14.5, t.ink);
                let zones: [(&str, &[usize], &str); 3] = [
                    ("목 · 고개", &[0, 1, 4, 6], "턱을 가볍게 당겨 모니터를 정면으로 보세요"),
                    ("어깨 균형", &[3], "양쪽 어깨에 힘을 빼고 수평을 유지해 보세요"),
                    ("상체 · 허리", &[2, 5], "등받이에 허리를 가볍게 기대어 중심을 잡으세요"),
                ];
                let z_avail = (left_r.bottom() - (z_top + 22.) - 26.).max(150.);
                let card_h = ((z_avail - 20.) / 3.).clamp(48., 74.);
                for (zi, (zname, idxs, tip)) in zones.iter().enumerate() {
                    let zy = z_top + 20. + zi as f32 * (card_h + 10.);
                    let zr = area(lx, zy, lw, card_h);
                    fill(&p, zr, 16., t.surface);
                    let mut best_ratio = 0_f32;
                    let mut any_valid = false;
                    let mut peak = 0_f32;
                    for &ai in *idxs {
                        if axis_valid[ai] > 0 {
                            any_valid = true;
                            best_ratio = best_ratio.max(axis_over[ai] as f32 / axis_valid[ai] as f32);
                            peak = peak.max(axis_peak[ai]);
                        }
                    }
                    let lvl = if !any_valid {
                        Level::Unknown
                    } else if best_ratio >= 0.20 {
                        Level::Alert
                    } else if best_ratio >= 0.10 {
                        Level::Caution
                    } else {
                        Level::Good
                    };
                    let (col, soft) = level_colors(lvl);
                    label(&p, zr.left() + 16., zr.top() + card_h * 0.34, *zname, 14., t.ink);
                    text(&p, pos2(zr.left() + 16., zr.top() + card_h * 0.68), L, *tip, 11.5, t.dim, false);
                    let pill = area(zr.right() - 62., zr.center().y - 11., 48., 22.);
                    fill(&p, pill, 11., soft);
                    text(&p, pill.center(), C, lvl.label(), 11.2, col, true);
                    if any_valid {
                        text(
                            &p,
                            pos2(pill.left() - 12., zr.center().y),
                            R,
                            format!("이탈 {:.1}% · 최대 {:.0}°", best_ratio * 100., peak),
                            12.,
                            if lvl == Level::Good { t.dim } else { col },
                            true,
                        );
                    }
                }
            }

            // --- VIEW 1: 최근 7일 (7-Day Daily Column Chart + Top 4 Focus Ranking) ---
            1 => {
                label(&p, lx, left_r.top() + 28., "최근 7일 일별 균형 점수", 16., t.ink);
                text(&p, pos2(left_r.right() - 24., left_r.top() + 28.), R, "점선: 권장 목표 80점", 11.8, t.blue, false);

                let chart_r = area(lx, left_r.top() + 52., lw, (body_h * 0.44).clamp(138., 210.));
                fill(&p, chart_r, 18., t.surface);

                // Aggregate 7 daily buckets (0 = 6 days ago ... 6 = today)
                let mut day_sum = [0u64; 7];
                let mut day_cnt = [0u64; 7];
                for s in &filtered {
                    let age_days = now.saturating_sub(s.started_unix) / day;
                    if age_days < 7 {
                        let idx = 6 - age_days as usize;
                        day_sum[idx] += session_score(s) as u64;
                        day_cnt[idx] += 1;
                    }
                }
                let base_y = chart_r.bottom() - 30.;
                let top_y = chart_r.top() + 24.;
                let max_h = (base_y - top_y).max(40.);
                // Dashed 80-point goal reference line
                let ref_y = base_y - max_h * 0.80;
                let mut gx = chart_r.left() + 18.;
                while gx < chart_r.right() - 24. {
                    line(&p, pos2(gx, ref_y), pos2((gx + 6.).min(chart_r.right() - 18.), ref_y), 1.1, t.blue.gamma_multiply(0.36));
                    gx += 11.;
                }
                let col_w = (chart_r.width() - 36.) / 7.;
                for i in 0..7 {
                    let cx = chart_r.left() + 18. + i as f32 * col_w + col_w * 0.5;
                    let bar_w = (col_w * 0.44).clamp(20., 36.);
                    if day_cnt[i] > 0 {
                        let sc = (day_sum[i] / day_cnt[i]) as u8;
                        let (col, _) = level_colors(score_level(Some(sc)));
                        let bh = (sc as f32 / 100. * max_h).max(16.);
                        let br = area(cx - bar_w * 0.5, base_y - bh, bar_w, bh);
                        fill(&p, br, 9., col);
                        text(&p, pos2(cx, br.top() - 10.), C, format!("{sc}"), 11.5, col, true);
                    } else {
                        fill(&p, area(cx - bar_w * 0.5, base_y - 7., bar_w, 7.), 3.5, t.cloud);
                    }
                    let lbl = match i {
                        6 => "오늘".to_owned(),
                        5 => "어제".to_owned(),
                        k => format!("{}일 전", 6 - k),
                    };
                    text(&p, pos2(cx, chart_r.bottom() - 14.), C, lbl, 11.2, if i == 6 { t.ink } else { t.dim }, i == 6);
                }

                // Bottom half: Weekly Top 4 Deviation Ranking
                let rank_top = chart_r.bottom() + 20.;
                label(&p, lx, rank_top, "이번 주 자주 이탈한 부위 Top 4", 14.5, t.ink);
                let mut order: Vec<usize> = (0..7).collect();
                order.sort_by(|&a, &b| {
                    let ra = if axis_valid[a] > 0 { axis_over[a] as f32 / axis_valid[a] as f32 } else { -1. };
                    let rb = if axis_valid[b] > 0 { axis_over[b] as f32 / axis_valid[b] as f32 } else { -1. };
                    rb.partial_cmp(&ra).unwrap_or(std::cmp::Ordering::Equal)
                });
                let avail = (left_r.bottom() - (rank_top + 22.) - 26.).max(140.);
                let row_h = (avail / 4.).clamp(32., 48.);
                for (rank, &ai) in order.iter().take(4).enumerate() {
                    let ry = rank_top + 20. + rank as f32 * row_h;
                    let valid = axis_valid[ai] > 0;
                    let ratio = if valid { (axis_over[ai] as f32 / axis_valid[ai] as f32).clamp(0., 1.) } else { 0. };
                    let lvl = if !valid { Level::Unknown } else if ratio >= 0.20 { Level::Alert } else if ratio >= 0.10 { Level::Caution } else { Level::Good };
                    let (col, soft) = level_colors(lvl);
                    let num_r = area(lx, ry + row_h * 0.34 - 9., 20., 18.);
                    fill(&p, num_r, 9., soft);
                    text(&p, num_r.center(), C, format!("{}", rank + 1), 10.5, col, true);
                    label(&p, num_r.right() + 10., ry + row_h * 0.34, AXIS_NAMES[ai], 13., t.ink);
                    let pill = area(left_r.right() - 64., ry + row_h * 0.34 - 10., 40., 20.);
                    fill(&p, pill, 10., soft);
                    text(&p, pill.center(), C, lvl.label(), 11., col, true);
                    text(
                        &p,
                        pos2(pill.left() - 10., ry + row_h * 0.34),
                        R,
                        if valid { format!("{:.1}%  ·  최대 {:.0}°", ratio * 100., axis_peak[ai]) } else { "기록 없음".into() },
                        11.8,
                        if valid && lvl != Level::Good { col } else { t.dim },
                        valid,
                    );
                    let bar = area(lx, ry + row_h * 0.72, lw, 6.5);
                    fill(&p, bar, 3.2, t.cloud);
                    if valid {
                        fill(&p, area(bar.left(), bar.top(), (bar.width() * ratio.max(0.03)).min(bar.width()), 6.5), 3.2, col);
                    }
                }
            }

            // --- VIEW 2: 최근 30일 (30-Day Activity Heatmap Grid + Monthly 7-Axis Summary) ---
            2 => {
                // Count active days across last 30 days
                let mut day_sum = [0u64; 30];
                let mut day_cnt = [0u64; 30];
                for s in &filtered {
                    let age_days = now.saturating_sub(s.started_unix) / day;
                    if age_days < 30 {
                        let idx = 29 - age_days as usize;
                        day_sum[idx] += session_score(s) as u64;
                        day_cnt[idx] += 1;
                    }
                }
                let active_days = day_cnt.iter().filter(|&&c| c > 0).count();
                label(&p, lx, left_r.top() + 28., format!("최근 30일 자세 습관 히트맵 ({active_days}일 측정)"), 15.5, t.ink);

                // Compact color legend on top right
                let mut leg_x = left_r.right() - 24.;
                for (lbl, col) in [("교정", t.warm), ("주의", t.amber), ("좋음", t.teal), ("미측정", t.cloud)] {
                    let tw = p.layout_no_wrap(lbl.into(), FontId::proportional(11.), t.dim).size().x;
                    text(&p, pos2(leg_x, left_r.top() + 28.), R, lbl, 11., t.dim, false);
                    fill(&p, area(leg_x - tw - 14., left_r.top() + 23., 10., 10.), 3., col);
                    leg_x -= tw + 24.;
                }

                // 10 columns x 3 rows = 30 clean rounded daily habit tiles!
                let hm_r = area(lx, left_r.top() + 52., lw, (body_h * 0.36).clamp(116., 154.));
                fill(&p, hm_r, 18., t.surface);
                let pad_i = 16.;
                let gap = 7.;
                let cell_w = ((hm_r.width() - pad_i * 2. - gap * 9.) / 10.).max(18.);
                let cell_h = ((hm_r.height() - pad_i * 2. - gap * 2.) / 3.).clamp(20., 36.);
                for d in 0..30 {
                    let col_i = d % 10;
                    let row_i = d / 10;
                    let tx = hm_r.left() + pad_i + col_i as f32 * (cell_w + gap);
                    let ty = hm_r.top() + pad_i + row_i as f32 * (cell_h + gap);
                    let tr = area(tx, ty, cell_w, cell_h);
                    if day_cnt[d] > 0 {
                        let sc = (day_sum[d] / day_cnt[d]) as u8;
                        let (col, _) = level_colors(score_level(Some(sc)));
                        fill(&p, tr, 8., col);
                        text(&p, tr.center(), C, format!("{sc}"), 10.5, WHITE, true);
                    } else {
                        fill(&p, tr, 8., t.cloud);
                        let lbl = if d == 29 { "오늘".to_owned() } else { format!("-{}", 29 - d) };
                        text(&p, tr.center(), C, lbl, 9.8, t.mute, false);
                    }
                }

                // Bottom half: Full 7-Axis Monthly Stability Breakdown
                let bar_top = hm_r.bottom() + 22.;
                label(&p, lx, bar_top, "한 달 부위별 안정도 요약", 14.5, t.ink);
                let bar_area_h = (left_r.bottom() - (bar_top + 22.) - 26.).max(150.);
                let row_h = (bar_area_h / 7.).clamp(24., 36.);
                for (i, name) in AXIS_NAMES.iter().enumerate() {
                    let ry = bar_top + 18. + i as f32 * row_h;
                    let valid = axis_valid[i] > 0;
                    let ratio = if valid { (axis_over[i] as f32 / axis_valid[i] as f32).clamp(0., 1.) } else { 0. };
                    let lvl = if !valid { Level::Unknown } else if ratio >= 0.20 { Level::Alert } else if ratio >= 0.10 { Level::Caution } else { Level::Good };
                    let (col, soft) = level_colors(lvl);
                    label(&p, lx, ry + row_h * 0.5, *name, 12.2, t.ink);
                    let bar = area(lx + 110., ry + row_h * 0.5 - 3.5, (lw - 230.).max(80.), 7.0);
                    fill(&p, bar, 3.5, t.cloud);
                    if valid {
                        fill(&p, area(bar.left(), bar.top(), (bar.width() * ratio.max(0.03)).min(bar.width()), 7.0), 3.5, col);
                    }
                    let pill = area(left_r.right() - 62., ry + row_h * 0.5 - 9.5, 38., 19.);
                    fill(&p, pill, 9.5, soft);
                    text(&p, pill.center(), C, lvl.label(), 10.5, col, true);
                    text(
                        &p,
                        pos2(pill.left() - 8., ry + row_h * 0.5),
                        R,
                        if valid { format!("{:.1}%", ratio * 100.) } else { "—".into() },
                        11.5,
                        if valid && lvl != Level::Good { col } else { t.dim },
                        valid,
                    );
                }
            }

            // --- VIEW 3: 기간 설정 (Custom Range / All-Time Trend Sparkline + Detailed 7-Axis Table) ---
            _ => {
                label(&p, lx, left_r.top() + 28., format!("{period_caption} · 세션 추이"), 16., t.ink);
                text(&p, pos2(left_r.right() - 24., left_r.top() + 28.), R, "오래된 세션 → 최근 세션", 11.5, t.dim, false);

                let chart_r = area(lx, left_r.top() + 52., lw, (body_h * 0.34).clamp(108., 150.));
                fill(&p, chart_r, 18., t.surface);
                if filtered.len() >= 2 {
                    let pts: Vec<Pos2> = filtered
                        .iter()
                        .enumerate()
                        .map(|(i, s)| {
                            let u = i as f32 / (filtered.len() - 1) as f32;
                            let sc = session_score(s) as f32 / 100.;
                            pos2(
                                chart_r.left() + 26. + u * (chart_r.width() - 52.),
                                chart_r.bottom() - 22. - sc * (chart_r.height() - 46.),
                            )
                        })
                        .collect();
                    stroke(&p, pts.clone(), 2.8, t.blue);
                    for (i, pt) in pts.iter().enumerate() {
                        let sc = session_score(&filtered[i]);
                        let (col, _) = level_colors(score_level(Some(sc)));
                        dot(&p, *pt, 5.0, t.card);
                        dot(&p, *pt, 3.6, col);
                        if i == 0 || i + 1 == pts.len() || filtered.len() <= 8 {
                            text(&p, *pt - vec2(0., 13.), C, format!("{sc}"), 10.5, col, true);
                        }
                    }
                } else {
                    text(&p, chart_r.center(), C, "세션이 2건 이상 쌓이면 추이 그래프가 표시됩니다", 12.5, t.dim, false);
                }

                // Bottom half: Detailed 7-Axis Breakdown with ratio, peak angle, and threshold
                let bar_top = chart_r.bottom() + 20.;
                label(&p, lx, bar_top, "전체 7축 상세 안정도 분석", 14.5, t.ink);
                let bar_area_h = (left_r.bottom() - (bar_top + 22.) - 26.).max(150.);
                let row_h = (bar_area_h / 7.).clamp(24., 38.);
                for (i, name) in AXIS_NAMES.iter().enumerate() {
                    let ry = bar_top + 18. + i as f32 * row_h;
                    let valid = axis_valid[i] > 0;
                    let ratio = if valid { (axis_over[i] as f32 / axis_valid[i] as f32).clamp(0., 1.) } else { 0. };
                    let lvl = if !valid { Level::Unknown } else if ratio >= 0.20 { Level::Alert } else if ratio >= 0.10 { Level::Caution } else { Level::Good };
                    let (col, soft) = level_colors(lvl);
                    label(&p, lx, ry + row_h * 0.5, *name, 12.2, t.ink);
                    let bar = area(lx + 106., ry + row_h * 0.5 - 3.5, (lw - 300.).max(60.), 7.0);
                    fill(&p, bar, 3.5, t.cloud);
                    if valid {
                        fill(&p, area(bar.left(), bar.top(), (bar.width() * ratio.max(0.03)).min(bar.width()), 7.0), 3.5, col);
                    }
                    let pill = area(left_r.right() - 62., ry + row_h * 0.5 - 9.5, 38., 19.);
                    fill(&p, pill, 9.5, soft);
                    text(&p, pill.center(), C, lvl.label(), 10.5, col, true);
                    let detail = if valid {
                        format!("{:.1}% · 최대 {:.0}° (기준 {:.0}°)", ratio * 100., axis_peak[i], self.settings.limits[i])
                    } else {
                        format!("기준 {:.0}°", self.settings.limits[i])
                    };
                    text(&p, pos2(pill.left() - 8., ry + row_h * 0.5), R, detail, 11.2, if valid && lvl != Level::Good { col } else { t.dim }, valid);
                }
            }
        }

        if !self.report_notice.is_empty() {
            text(
                &p,
                pos2(lx, left_r.bottom() - 16.),
                L,
                &self.report_notice,
                11.8,
                t.teal,
                true,
            );
        }

        // === RIGHT COLUMN: Local Privacy Toggle + Recent Sessions List ===
        let priv_h = 104.;
        let priv_r = area(left_r.right() + gutter, y, right_w, priv_h);
        card(&p, priv_r, 20.);
        label(&p, priv_r.left() + 20., priv_r.top() + 26., "로컬 기록 보관", 15., t.ink);
        let save_on = self.settings.save_sessions;
        if btn(
            ui,
            "rep_save_toggle",
            area(priv_r.right() - 122., priv_r.top() + 12., 102., 28.),
            if save_on { "자동 저장 켜짐" } else { "저장 꺼짐" },
            save_on,
            true,
            11.5,
        ) {
            self.settings.save_sessions = !self.settings.save_sessions;
            self.persist_settings();
        }
        let priv_txt = format!(
            "영상과 관절 좌표는 절대 저장하지 않으며,\n세션 요약 수치만 이 PC에 {}일간 보관합니다.",
            self.settings.retention_days
        );
        let g = p.layout(priv_txt, FontId::proportional(12.), t.dim, right_w - 40.);
        p.galley(pos2(priv_r.left() + 20., priv_r.top() + 48.), g, t.dim);

        let list_r = area(
            left_r.right() + gutter,
            priv_r.bottom() + 16.,
            right_w,
            (body_h - priv_h - 16.).max(140.),
        );
        card(&p, list_r, 20.);
        label(&p, list_r.left() + 20., list_r.top() + 26., "최근 측정 세션", 15., t.ink);
        if !self.sessions.is_empty()
            && btn(
                ui,
                "rep_clear_all",
                area(list_r.right() - 88., list_r.top() + 12., 68., 26.),
                "전체 삭제",
                false,
                true,
                11.5,
            )
        {
            self.sessions.clear();
            self.persist_sessions();
            self.report_notice = "저장된 기록을 모두 삭제했습니다.".into();
        }

        let inner = area(
            list_r.left() + 18.,
            list_r.top() + 48.,
            list_r.width() - 36.,
            (list_r.height() - 64.).max(40.),
        );
        let mut remove_id = None;
        let mut go_cam = false;
        ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
            if filtered.is_empty() {
                ui.add_space(20.);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("선택한 기간에 저장된 세션이 없어요")
                            .size(14.)
                            .strong()
                            .color(t.ink),
                    );
                    ui.add_space(6.);
                    ui.label(
                        RichText::new("위에서 자동 저장을 켜고 측정을 마치면\n세션 요약과 기간별 차트가 쌓입니다.")
                            .size(12.)
                            .color(t.dim),
                    );
                    ui.add_space(16.);
                    let (br, _) = ui.allocate_exact_size(vec2(160., 38.), Sense::hover());
                    if btn(ui, "rep_empty_go_cam", br, "실시간 측정 열기", true, true, 13.) {
                        go_cam = true;
                    }
                });
            } else {
                ScrollArea::vertical()
                    .id_salt("axis_session_list")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for rec in filtered.iter().rev() {
                            let (rr, _) =
                                ui.allocate_exact_size(vec2(ui.available_width(), 64.), Sense::hover());
                            let rp = ui.painter();
                            fill(rp, rr, 14., t.surface);
                            let sc = session_score(rec);
                            let (col, soft) = level_colors(score_level(Some(sc)));
                            let sbadge = area(rr.left() + 12., rr.center().y - 16., 38., 32.);
                            fill(rp, sbadge, 10., soft);
                            text(rp, sbadge.center(), C, format!("{sc}"), 13., col, true);
                            let mode = if rec.side {
                                "측면 2D"
                            } else if rec.neck_only {
                                "목만 측정"
                            } else {
                                "정면·사선 3D"
                            };
                            label(
                                rp,
                                sbadge.right() + 12.,
                                rr.top() + 20.,
                                format!("세션 #{}  ·  {}", rec.id, mode),
                                13.,
                                t.ink,
                            );
                            let detail = format!(
                                "관측 {}  ·  넛지 {}회 (복귀 {})",
                                store::format_duration(rec.observed_ms),
                                rec.nudges_shown,
                                rec.nudges_recovered
                            );
                            text(rp, pos2(sbadge.right() + 12., rr.top() + 43.), L, detail, 11.5, t.dim, false);
                            if btn(
                                ui,
                                ("del_sess", rec.id),
                                area(rr.right() - 56., rr.center().y - 13., 44., 26.),
                                "삭제",
                                false,
                                true,
                                11.,
                            ) {
                                remove_id = Some(rec.id);
                            }
                            ui.add_space(8.);
                        }
                    });
            }
        });
        if let Some(id) = remove_id {
            self.sessions.retain(|s| s.id != id);
            self.persist_sessions();
        }
        if go_cam {
            self.select_tab(ui.ctx(), Tab::Camera);
        }
    }

    /// Unified Full-Workspace Settings Page (same Apple daylight canvas, 22px cards, and rhythm as
    /// Home & Reports — NO cramped dark-dimmed popup modal & NO tiny default egui widgets!).
    pub(super) fn settings_page(&mut self, ui: &mut Ui, b: Rect) {
        if ui.ctx().input(|i| i.key_pressed(Key::Escape)) {
            self.settings_open = false;
            return;
        }
        let mut changed = false;
        let mut preview_nudge = false;
        let mut open_wizard = false;
        let mut open_tour = false;
        let mut replay_intro = false;
        let mut toggle_dark_origin: Option<Pos2> = None;

        let p = ui.painter().clone();
        let t = th();
        let quiet = self.settings.quiet_motion || self.capture.is_some();
        let x = b.left();
        let w = b.width();
        let mut y = b.top();

        if let Some(tab) = segment(
            ui,
            area(x, y, 316., 36.),
            "settings_tabs",
            &["간편 설정", "고급 · 각도 세부 조정"],
            self.settings_tab.min(1),
            true,
        ) {
            self.settings_tab = tab;
        }
        text(
            &p,
            pos2(x + 332., y + 18.),
            L,
            if self.settings_tab == 0 {
                "바꾼 설정은 즉시 저장되며 백그라운드 측정에도 바로 반영됩니다"
            } else {
                "부위별 30초 이탈 임계 각도와 기록 보관 기간을 세부 조정합니다"
            },
            12.5,
            t.dim,
            false,
        );
        y += 50.;

        let body_h = (b.bottom() - y).max(400.);
        let gutter = 22.;
        let s = &mut self.settings;

        if self.settings_tab == 0 {
            let left_w = (w * 0.45).clamp(400., 610.);
            let right_w = (w - left_w - gutter).max(380.);

            // === LEFT CARD: REALISTIC 16:9 STUDIO DISPLAY & 3D NUDGE MODE ===
            let left_r = area(x, y, left_w, body_h);
            card(&p, left_r, 22.);
            let lx = left_r.left() + 24.;
            let lw = left_r.width() - 48.;
            let mut ly = left_r.top() + 26.;

            label(&p, lx, ly, "3D 넛지 위치와 알림 방식", 16., t.ink);
            let pos_badge = format!("선택: {}", store::Settings::corner_label(s.corner));
            let pbg = p.layout_no_wrap(
                pos_badge,
                FontId::new(11.5, FontFamily::Name("Bold".into())),
                t.blue,
            );
            let pbr = area(
                left_r.right() - 24. - (pbg.size().x + 20.),
                ly - 11.,
                pbg.size().x + 20.,
                23.,
            );
            fill(&p, pbr, 11.5, t.blue_soft);
            p.galley(pbr.center() - pbg.size() * 0.5, pbg, t.blue);
            ly += 24.;

            text(
                &p,
                pos2(lx, ly),
                L,
                "실제 16:9 모니터에서 3D 넛지가 뜰 모서리를 직접 클릭하세요",
                12.2,
                t.dim,
                false,
            );
            ly += 20.;

            let mon_h = (left_r.bottom() - ly - 156.).clamp(200., 340.);
            let mon_r = area(lx, ly, lw, mon_h);
            if onboarding::corner_picker(ui, mon_r, "set_corner", &mut s.corner) {
                changed = true;
            }
            ly = mon_r.bottom() + 20.;

            if let Some(m) = segment(
                ui,
                area(lx, ly, lw, 38.),
                "set_nudge_mode",
                &["3D 넛지 팝업", "간단 텍스트 알림", "알림 끄기"],
                s.nudge_mode as usize,
                true,
            ) {
                s.nudge_mode = m as u8;
                changed = true;
            }
            ly += 48.;

            let mode_desc = [
                "작업 창의 포커스를 뺏지 않고 선택한 모서리에 3D 모델과 복귀 화살표를 띄워요.",
                "3D 모델 없이 짧은 한 줄 안내 배너로 조용히 알려 드려요.",
                "화면 팝업 없이 실시간 측정과 리포트 기록만 조용히 유지합니다.",
            ][s.nudge_mode as usize];
            let mg = p.layout(mode_desc.into(), FontId::proportional(12.2), t.dim, lw);
            p.galley(pos2(lx, ly), mg, t.dim);

            let btn_y = (left_r.bottom() - 62.).max(ly + 32.);
            let nudge_on = s.nudge_mode != 2;
            let test_lbl = match s.nudge_mode {
                1 => "간단 텍스트 알림 지금 띄워보기",
                2 => "알림이 꺼져 있어요 (방식을 선택하세요)",
                _ => "3D 넛지 선택한 모서리에 띄워보기",
            };
            if btn(
                ui,
                "set_preview_nudge",
                area(lx, btn_y, lw, 42.),
                test_lbl,
                nudge_on,
                nudge_on,
                13.2,
            ) {
                preview_nudge = true;
            }

            // === RIGHT COLUMN: RESPONSIVE SIDE-BY-SIDE SLIDERS ON WIDE SCREENS + TOGGLES ===
            let rx = left_r.right() + gutter;
            let mut ry = y;
            if right_w >= 620. {
                let sgap = 16.;
                let sw = (right_w - sgap) * 0.5;
                let slider_h = 152.;
                if onboarding::power_liquid_slider(
                    ui,
                    &self.glass,
                    area(rx, ry, sw, slider_h),
                    "set_pow_slider",
                    &mut s.speed_mode,
                    quiet,
                    false,
                    false,
                ) {
                    changed = true;
                }
                if onboarding::sensitivity_liquid_slider(
                    ui,
                    &self.glass,
                    area(rx + sw + sgap, ry, sw, slider_h),
                    "set_sens_slider",
                    s,
                    quiet,
                    false,
                    false,
                ) {
                    changed = true;
                }
                ry += slider_h + 18.;
            } else {
                let slider_h = 134.;
                if onboarding::power_liquid_slider(
                    ui,
                    &self.glass,
                    area(rx, ry, right_w, slider_h),
                    "set_pow_slider",
                    &mut s.speed_mode,
                    quiet,
                    false,
                    false,
                ) {
                    changed = true;
                }
                ry += slider_h + 16.;
                if onboarding::sensitivity_liquid_slider(
                    ui,
                    &self.glass,
                    area(rx, ry, right_w, slider_h),
                    "set_sens_slider",
                    s,
                    quiet,
                    false,
                    false,
                ) {
                    changed = true;
                }
                ry += slider_h + 16.;
            }

            let tg_h = (b.bottom() - ry).max(204.);
            let tg_card = area(rx, ry, right_w, tg_h);
            card(&p, tg_card, 22.);
            let tx = tg_card.left() + 20.;
            let tw = tg_card.width() - 40.;
            label(&p, tx, tg_card.top() + 24., "백그라운드 · 화면 · 다크 모드", 14.5, t.ink);
            let mut ty = tg_card.top() + 44.;
            let row_h = ((tg_card.bottom() - ty - 18. - 16.) / 3.).clamp(48., 62.);

            if onboarding::toggle_card(
                ui,
                &self.glass,
                area(tx, ty, tw, row_h),
                "set_bg_run",
                "창을 닫거나 최소화해도 백그라운드에서 계속 측정",
                "다른 프로그램을 쓰는 동안 시스템 트레이에서 자세를 지켜봅니다",
                &mut s.background_run,
            ) {
                changed = true;
            }
            ty += row_h + 8.;

            let hw = (tw - 10.) * 0.5;
            if onboarding::toggle_card(
                ui,
                &self.glass,
                area(tx, ty, hw, row_h),
                "set_outline",
                "파란 기준 윤곽 표시",
                "기준 자세를 3D로 겹쳐 보기",
                &mut s.show_outline,
            ) {
                changed = true;
            }
            if onboarding::toggle_card(
                ui,
                &self.glass,
                area(tx + hw + 10., ty, hw, row_h),
                "set_mirror",
                "좌우 반전 (거울 모드)",
                "웹캠과 3D를 거울처럼 보기",
                &mut s.mirror,
            ) {
                changed = true;
            }
            ty += row_h + 8.;

            if onboarding::toggle_card(
                ui,
                &self.glass,
                area(tx, ty, hw, row_h),
                "set_save_sess",
                "측정 요약 기록 저장",
                "로컬 전용 · 영상 미저장",
                &mut s.save_sessions,
            ) {
                changed = true;
            }
            let dark_r = area(tx + hw + 10., ty, hw, row_h);
            let mut dark_preview = s.dark_mode;
            if onboarding::toggle_card(
                ui,
                &self.glass,
                dark_r,
                "set_dark_mode",
                "다크 모드",
                "어두운 화면과 리퀴드 글래스",
                &mut dark_preview,
            ) {
                // Fire the circular Liquid-Glass wavefront from this toggle knob!
                toggle_dark_origin = Some(pos2(dark_r.right() - 36., dark_r.center().y));
            }
        } else {
            // === TAB 1: GENEROUS CUSTOM APPLE ADVANCED SETTINGS (ZERO TINY DEFAULT EGUI WIDGETS!) ===
            let left_w = (w * 0.58).clamp(480., 800.);
            let right_w = (w - left_w - gutter).max(320.);
            let left_r = area(x, y, left_w, body_h);
            let right_r = area(left_r.right() + gutter, y, right_w, body_h);

            card(&p, left_r, 22.);
            let lx = left_r.left() + 24.;
            let lw = left_r.width() - 48.;
            label(&p, lx, left_r.top() + 28., "부위별 이탈 임계 각도 (30초 지속 시 알림)", 16., t.ink);
            text(
                &p,
                pos2(lx, left_r.top() + 50.),
                L,
                "기준 각도의 60% 이내로 3초 돌아오면 알림이 자동으로 종료됩니다.",
                12.2,
                t.dim,
                false,
            );
            if btn(
                ui,
                "adv_reset_defaults",
                area(left_r.right() - 24. - 148., left_r.top() + 14., 148., 34.),
                "보통 기본값 복원",
                false,
                true,
                12.2,
            ) {
                s.limits = DEFAULT_LIMITS;
                s.enabled = [true; 7];
                changed = true;
            }

            let rows_top = left_r.top() + 72.;
            let avail_h = (left_r.bottom() - rows_top - 22.).max(320.);
            let gap_y = 8.;
            let row_h = ((avail_h - gap_y * 6.) / 7.).clamp(40., 62.);
            for i in 0..7 {
                let rr = area(lx, rows_top + i as f32 * (row_h + gap_y), lw, row_h);
                if advanced_limit_row(ui, rr, i, AXIS_NAMES[i], &mut s.enabled[i], &mut s.limits[i]) {
                    changed = true;
                }
            }

            card(&p, right_r, 22.);
            let rx = right_r.left() + 24.;
            let rw = right_r.width() - 48.;
            let mut ry = right_r.top() + 28.;
            label(&p, rx, ry, "기록 보관 · 접근성 · 가이드", 16., t.ink);
            ry += 30.;
            text(&p, pos2(rx, ry), L, "요약 기록 로컬 보관 기간", 13., t.ink, true);
            ry += 20.;
            let ret_idx = match s.retention_days {
                7 => 0,
                30 => 1,
                90 => 2,
                _ => 3,
            };
            if let Some(sel) = segment(
                ui,
                area(rx, ry, rw, 42.),
                "adv_retention",
                &["7일", "30일", "90일", "1년"],
                ret_idx,
                true,
            ) {
                s.retention_days = [7, 30, 90, 365][sel];
                changed = true;
            }
            ry += 62.;

            if onboarding::toggle_card(
                ui,
                &self.glass,
                area(rx, ry, rw, 62.),
                "adv_quiet_motion",
                "동작 줄이기 (애니메이션 최소화)",
                "3D 보간과 슬라이더·팝업 애니메이션을 최소화합니다",
                &mut s.quiet_motion,
            ) {
                changed = true;
            }
            ry += 86.;

            label(&p, rx, ry, "시작 가이드 & 인트로", 15., t.ink);
            ry += 26.;
            if btn(
                ui,
                "adv_open_wiz",
                area(rx, ry, rw, 44.),
                "5단계 초기 설정 · 화면 체험 처음부터 보기",
                true,
                true,
                13.2,
            ) {
                open_wizard = true;
            }
            ry += 54.;
            let hw = (rw - 12.) * 0.5;
            if btn(
                ui,
                "adv_open_tour",
                area(rx, ry, hw, 42.),
                "실제 화면 체험만 보기",
                false,
                true,
                12.8,
            ) {
                open_tour = true;
            }
            if btn(
                ui,
                "adv_replay_intro",
                area(rx + hw + 12., ry, hw, 42.),
                "3D 로고 인트로 보기",
                false,
                true,
                12.8,
            ) {
                replay_intro = true;
            }
        }

        if let Some(origin) = toggle_dark_origin {
            self.toggle_theme(ui.ctx(), origin);
        }
        if changed {
            self.settings.sanitize();
            self.persist_settings();
            self.sync_rate();
        }
        if preview_nudge {
            self.trigger_nudge_preview();
        }
        if open_wizard {
            self.settings_open = false;
            self.guide_tab = 0;
            self.guide_step = 0;
            self.help = true;
        }
        if open_tour {
            self.settings_open = false;
            self.guide_tab = 0;
            self.guide_step = 3;
            self.help = true;
        }
        if replay_intro {
            self.settings_open = false;
            self.splash.replay();
        }
    }
}
