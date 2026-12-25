//! Unified Linear 5-Step Apple-Style First-Time Onboarding & Original Axis iOS-26 Liquid Glass Sliders:
//! - Step 1 / 5: Full-screen Welcome with REAL interactive 3D mannequin (zero-lag cached outline + Liquid Glass HUD)
//! - Step 2 / 5: Dedicated Visual Studio-Display Mini-Monitor for 3D Nudge corner & mode + live test trigger
//! - Step 3 / 5: Spacious Crystal-Clear OpenGL Liquid Glass Sliders (Power/Speed + Sensitivity) & Background toggles
//! - Step 4 / 5: Live-UI Rounded Spotlight Tour — 3D Stage interactive experience (zero corner bleed!)
//! - Step 5 / 5: Live-UI Rounded Spotlight Tour — Launch Panel & Header experience -> Finish!
//!
//! Every step moves strictly linearly (`1 -> 2 -> 3 -> 4 -> 5`) with per-step `건너뛰기` (skip current step)
//! and top-right `×` to exit anytime — no confusing tab jumping or premature exit traps.
use super::*;
use crate::{
    brand,
    glass::{GlassRenderer, GlassStyle},
    store::Settings,
};
use std::sync::Arc;

#[derive(Default, Clone, Copy)]
pub(crate) struct TourRects {
    pub stage: Option<Rect>,
    pub panel: Option<Rect>,
    pub nudge_btn: Option<Rect>,
    pub header: Option<Rect>,
}

/// Original Axis iOS-26 Liquid Glass Slider:
/// Crisp 6px rounded track + enlarged discrete stop dots + plump solid-white capsule at rest,
/// blooming larger into a crystal-clear refractive Liquid Glass droplet ONLY while grabbed or moving!
fn apple_liquid_slider(
    ui: &mut Ui,
    glass: &Arc<GlassRenderer>,
    r: Rect,
    id: &str,
    stops: &[&str],
    selected: usize,
    accent: Color32,
    halo_bg: Color32,
    quiet: bool,
    force_moving: bool,
) -> (Option<usize>, bool) {
    let p = ui.painter().clone();
    let t = th();
    let count = stops.len().max(2);
    let track_h = 6.;
    // Inset track so resting (44px) and moving Liquid Glass (60-70px) thumbs sit dead-center on BOTH end dots!
    let pad_x = 30.;
    let track_y = r.top() + 18.;
    let track_r = area(
        r.left() + pad_x,
        track_y - track_h * 0.5,
        (r.width() - pad_x * 2.).max(60.),
        track_h,
    );
    let hit_r = area(r.left(), r.top(), r.width(), 40.);

    let key = ui.id().with((id, "liq_slider"));
    let hit = ui
        .interact(hit_r, key, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::Grab);

    let mut next_choice = None;
    let active = hit.is_pointer_button_down_on() || hit.dragged();
    let mut live_u: Option<f32> = None;

    if active || hit.clicked() {
        if let Some(pt) = hit
            .interact_pointer_pos()
            .or_else(|| ui.input(|i| i.pointer.latest_pos()))
        {
            let u = ((pt.x - track_r.left()) / track_r.width().max(1.)).clamp(0., 1.);
            live_u = Some(u);
            let idx = (u * (count - 1) as f32).round() as usize;
            if idx != selected {
                next_choice = Some(idx);
            }
        }
    }

    // Velocity-aware iOS 26 capsule stretch & directional inertia.
    // Always sync `key.with("u")` (with 0s duration while dragging) so releasing mid-track
    // glides smoothly from the exact release point instead of jumping back to the prior dot!
    let shown_idx = next_choice.unwrap_or(selected).min(count - 1);
    let target_u = live_u.unwrap_or(shown_idx as f32 / (count - 1) as f32);
    let anim_u = ui.ctx().animate_value_with_time(
        key.with("u"),
        target_u,
        if quiet || active { 0.0 } else { 0.22 },
    );

    let prev_u: f32 = ui
        .ctx()
        .data_mut(|d| *d.get_temp_mut_or_insert_with(key.with("prev_u"), || anim_u));
    let vel = ((anim_u - prev_u) * track_r.width()).clamp(-28., 28.);
    ui.ctx().data_mut(|d| d.insert_temp(key.with("prev_u"), anim_u));

    let moving = active || (anim_u - target_u).abs() > 0.008 || vel.abs() > 0.15 || force_moving;
    let morph = if force_moving {
        1.0
    } else if quiet {
        0.0
    } else {
        ui.ctx()
            .animate_bool_with_time(key.with("liq_morph"), moving, 0.14)
    };

    let target_stretch = if quiet {
        0.
    } else if active || force_moving {
        (4. + vel.abs() * 0.55).min(12.)
    } else {
        0.
    };
    let stretch = if force_moving {
        4.
    } else {
        ui.ctx()
            .animate_value_with_time(key.with("str"), target_stretch, 0.14)
    };
    let target_shift = if active && !quiet {
        vel.signum() * (stretch * 0.22).min(4.5)
    } else {
        0.
    };
    let shift = ui
        .ctx()
        .animate_value_with_time(key.with("shf"), target_shift, 0.14);

    // 1. Crisp 6px rounded track + enlarged clearly visible stop dots (`r = 5.5px`!)
    fill(
        &p,
        track_r,
        3.,
        if t.dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 34)
        } else {
            Color32::from_rgba_unmultiplied(15, 23, 42, 24)
        },
    );
    if anim_u > 0.002 {
        let fill_w = track_r.width() * anim_u;
        fill(
            &p,
            area(track_r.left(), track_r.top(), fill_w, track_h),
            3.,
            accent,
        );
    }

    for i in 0..count {
        let su = i as f32 / (count - 1) as f32;
        let sx = track_r.left() + su * track_r.width();
        let passed = su <= anim_u + 0.01;
        dot(&p, pos2(sx, track_y), 6.2, halo_bg);
        dot(
            &p,
            pos2(sx, track_y),
            4.8,
            if passed {
                accent
            } else if t.dark {
                rgb(0x64748b)
            } else {
                rgb(0xb8c7da)
            },
        );
    }

    // 2. Clickable stop labels centered directly under every stop dot (including both endpoints!)
    let label_y = track_y + 32.;
    for (i, &lbl) in stops.iter().enumerate() {
        let su = i as f32 / (count - 1) as f32;
        let sx = track_r.left() + su * track_r.width();
        let is_sel = i == shown_idx;
        text(
            &p,
            pos2(sx, label_y),
            C,
            lbl,
            11.4,
            if is_sel { accent } else { t.dim },
            is_sel,
        );
        let lhit = ui
            .interact(
                box_at(pos2(sx, label_y), 64., 22.),
                key.with(("lbl", i)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        if lhit.clicked() && i != selected {
            next_choice = Some(i);
        }
    }

    // 3. Authentic iOS 26 Thumb Behavior:
    //    - At rest (`morph <= 0.015`): plump solid capsule (`44x24`), zero Liquid Glass!
    //    - While grabbed/moving (`morph > 0.015`): blooms larger (`44x24 -> 60..72 x 32`) and morphs
    //      smoothly into crystal-clear magnifying Liquid Glass refracting the track & enlarged dots!
    //    - Clamped strictly to `track_r.left()..=track_r.right()` so the thumb reaches dead-center on BOTH end dots!
    let thumb_w = 44. + morph * 16. + stretch;
    let thumb_h = 24. + morph * 8.;
    let thumb_x = (track_r.left() + anim_u * track_r.width() + shift)
        .clamp(track_r.left(), track_r.right());
    let thumb_r = box_at(pos2(thumb_x, track_y), thumb_w, thumb_h);

    if morph <= 0.015 {
        let rad = thumb_h * 0.5;
        fill(
            &p,
            thumb_r.translate(vec2(0., 2.)),
            rad,
            if t.dark {
                Color32::from_rgba_unmultiplied(0, 0, 0, 88)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 24)
            },
        );
        fill(&p, thumb_r, rad, if t.dark { rgb(0xf1f5f9) } else { WHITE });
        p.rect_stroke(
            thumb_r,
            rad,
            Stroke::new(
                0.8_f32,
                if t.dark {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 110)
                } else {
                    Color32::from_rgba_unmultiplied(15, 23, 42, 24)
                },
            ),
            StrokeKind::Inside,
        );
    } else {
        glass.paint_glass(
            &p,
            thumb_r,
            GlassStyle::moving_droplet(thumb_h * 0.5, morph, t.dark),
        );
    }

    if (moving || (morph > 0.015 && morph < 0.995)) && !quiet && !force_moving {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
    }
    (next_choice, hit.hovered() || active)
}

/// Clean original Axis Power / Analysis Speed card with iOS-26 Liquid Glass slider.
pub(super) fn power_liquid_slider(
    ui: &mut Ui,
    glass: &Arc<GlassRenderer>,
    r: Rect,
    id: &str,
    speed_mode: &mut u8,
    quiet: bool,
    tinted_surface: bool,
    force_moving: bool,
) -> bool {
    let p = ui.painter().clone();
    let t = th();
    let halo_bg = if tinted_surface {
        fill(&p, r, 20., t.surface);
        t.surface
    } else {
        card(&p, r, 20.);
        t.card
    };

    // Map speed_mode to 4 intuitive stops: 0=절전(1), 1=스마트 자동(3), 2=균형(0), 3=부드럽게(2)
    let stop_idx = match *speed_mode {
        1 => 0,
        3 => 1,
        0 => 2,
        _ => 3,
    };
    let (badge, accent, desc, tech) = match stop_idx {
        0 => (
            "배터리 절약",
            t.teal,
            "CPU와 배터리 부담을 최소로 줄여 조용히 작동해요",
            "절약 2Hz",
        ),
        1 => (
            "스마트 자동 · 추천",
            t.blue,
            "안정 시 절전하고 움직일 때만 정밀하게 전환해요",
            "자동 2–10Hz",
        ),
        2 => (
            "균형 표준",
            t.teal,
            "일상 작업에 알맞은 속도로 매끄럽게 측정해요",
            "표준 10Hz",
        ),
        _ => (
            "부드럽게",
            t.indigo,
            "발표·데모처럼 3D 움직임을 최고 수준으로 보여줘요",
            "정밀 30Hz",
        ),
    };

    let ix = r.left() + 20.;
    let iw = r.width() - 40.;
    label(&p, ix, r.top() + 23., "분석 속도 · 전력", 14., t.ink);

    let bg = p.layout_no_wrap(
        badge.into(),
        FontId::new(11.4, FontFamily::Name("Bold".into())),
        accent,
    );
    let pill = area(
        r.right() - 20. - (bg.size().x + 20.),
        r.top() + 12.,
        bg.size().x + 20.,
        23.,
    );
    fill(&p, pill, 11.5, accent.gamma_multiply(if t.dark { 0.22 } else { 0.12 }));
    p.galley(pill.center() - bg.size() * 0.5, bg, accent);

    let (choice, hovering) = apple_liquid_slider(
        ui,
        glass,
        area(ix - 8., r.top() + 42., iw + 16., 54.),
        id,
        &["절전", "스마트 자동", "균형", "부드럽게"],
        stop_idx,
        accent,
        halo_bg,
        quiet,
        force_moving,
    );

    let sub = if hovering {
        format!("{desc}  ({tech})")
    } else {
        desc.to_owned()
    };
    text(&p, pos2(ix, r.bottom() - 14.), L, sub, 11.4, t.dim, false);

    if let Some(next) = choice {
        *speed_mode = match next {
            0 => 1,
            1 => 3,
            2 => 0,
            _ => 2,
        };
        true
    } else {
        false
    }
}

/// Clean original Axis Sensitivity card with iOS-26 Liquid Glass slider.
pub(super) fn sensitivity_liquid_slider(
    ui: &mut Ui,
    glass: &Arc<GlassRenderer>,
    r: Rect,
    id: &str,
    settings: &mut Settings,
    quiet: bool,
    tinted_surface: bool,
    force_moving: bool,
) -> bool {
    let p = ui.painter().clone();
    let t = th();
    let halo_bg = if tinted_surface {
        fill(&p, r, 20., t.surface);
        t.surface
    } else {
        card(&p, r, 20.);
        t.card
    };

    let cur = settings.sensitivity_preset();
    let stop_idx = match cur {
        0 => 0,
        2 => 2,
        _ => 1,
    };
    let (badge, accent, desc, tech) = match cur {
        0 => (
            "여유롭게",
            t.teal,
            "많이 구부정할 때만 느긋하게 알려 드려요",
            "목 10° · 상체 10°",
        ),
        2 => (
            "꼼꼼하게",
            t.warm,
            "조금만 흐트러져도 빠르게 바로잡아 줘요",
            "목 4.5° · 상체 4.5°",
        ),
        3 => (
            "직접 설정됨",
            t.indigo,
            "고급 탭에서 맞춘 사용자 각도를 사용 중이에요",
            "사용자 지정",
        ),
        _ => (
            "보통 · 추천",
            t.blue,
            "일상 작업에 가장 자연스럽고 균형 잡힌 기준이에요",
            "목 6° · 상체 6°",
        ),
    };

    let ix = r.left() + 20.;
    let iw = r.width() - 40.;
    label(&p, ix, r.top() + 23., "알림 민감도", 14., t.ink);

    let bg = p.layout_no_wrap(
        badge.into(),
        FontId::new(11.4, FontFamily::Name("Bold".into())),
        accent,
    );
    let pill = area(
        r.right() - 20. - (bg.size().x + 20.),
        r.top() + 12.,
        bg.size().x + 20.,
        23.,
    );
    fill(&p, pill, 11.5, accent.gamma_multiply(if t.dark { 0.22 } else { 0.12 }));
    p.galley(pill.center() - bg.size() * 0.5, bg, accent);

    let (choice, hovering) = apple_liquid_slider(
        ui,
        glass,
        area(ix - 8., r.top() + 42., iw + 16., 54.),
        id,
        &["여유롭게", "보통", "꼼꼼하게"],
        stop_idx,
        accent,
        halo_bg,
        quiet,
        force_moving,
    );

    let sub = if hovering {
        format!("{desc}  ({tech})")
    } else {
        desc.to_owned()
    };
    text(&p, pos2(ix, r.bottom() - 14.), L, sub, 11.4, t.dim, false);

    if let Some(next) = choice {
        settings.apply_sensitivity_preset(next);
        true
    } else {
        false
    }
}

/// Realistic 16:9 Studio-Display Mini-Monitor for selecting 3D Nudge corner (default Top-Right).
pub(super) fn corner_picker(ui: &mut Ui, r: Rect, id: &str, corner: &mut u8) -> bool {
    let p = ui.painter().clone();
    let t = th();
    let mut changed = false;

    // Enforce true 16:9 widescreen display proportion regardless of container width/height!
    let stand_h = 26.;
    let max_w = r.width().max(180.);
    let max_h = (r.height() - stand_h).max(110.);
    let aspect = 16.0 / 9.35;
    let (mon_w, mon_h) = if max_w / max_h > aspect {
        (max_h * aspect, max_h)
    } else {
        (max_w, max_w / aspect)
    };
    let mon = area(
        r.center().x - mon_w * 0.5,
        r.center().y - (mon_h + stand_h) * 0.5,
        mon_w,
        mon_h,
    );

    // Sleek aluminum Studio Display neck & tapered foot (Space Gray in dark, Silver in light)
    let neck_w = (mon_w * 0.13).clamp(28., 54.);
    fill(
        &p,
        area(mon.center().x - neck_w * 0.5, mon.bottom() - 2., neck_w, 20.),
        2.,
        if t.dark { rgb(0x3b475c) } else { rgb(0xcbd5e1) },
    );
    fill(
        &p,
        area(mon.center().x - neck_w * 0.5, mon.bottom() - 2., neck_w, 5.),
        0.,
        if t.dark { rgb(0x283244) } else { rgb(0xb0bece) },
    );
    fill(
        &p,
        area(mon.center().x - neck_w * 1.15, mon.bottom() + 17., neck_w * 2.3, 6.5),
        3.2,
        if t.dark { rgb(0x475569) } else { rgb(0xbdc9d8) },
    );

    // Concentric smooth outer aluminum shell + dark bezel + rounded 16:9 screen (ZERO square corners!)
    let bezel = (mon_w * 0.017).clamp(5.5, 8.5);
    let outer_r = 16.0_f32;
    let screen_r = (outer_r - bezel).max(8.5);
    let screen_ru = screen_r.round() as u8;
    fill(
        &p,
        mon.expand(1.5),
        outer_r + 1.5,
        if t.dark { rgb(0x475569) } else { rgb(0xc8d4e3) },
    );
    fill(&p, mon, outer_r, if t.dark { rgb(0x0b101b) } else { rgb(0x18212f) });
    let screen = mon.shrink(bezel);
    dot(&p, pos2(mon.center().x, mon.top() + bezel * 0.50), 1.5, rgb(0x475569));

    // Distinct, layered desktop wallpaper (clearly separates wallpaper -> app window -> corner slots!)
    if t.dark {
        gradient_pill(&p, screen, screen_r, &[rgb(0x0f323a), rgb(0x15284a), rgb(0x241f48)]);
    } else {
        gradient_pill(&p, screen, screen_r, &[rgb(0xb8e3e2), rgb(0xbfd8fa), rgb(0xd4cdf7)]);
    }

    // Realistic slim top OS menu bar with TOP-ONLY rounded corners matching `screen`!
    let menu_h = (screen.height() * 0.070).clamp(12., 16.);
    let menu_r = area(screen.left(), screen.top(), screen.width(), menu_h);
    p.rect_filled(
        menu_r,
        CornerRadius {
            nw: screen_ru,
            ne: screen_ru,
            sw: 0,
            se: 0,
        },
        if t.dark {
            Color32::from_rgba_unmultiplied(15, 23, 42, 200)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 196)
        },
    );
    dot(&p, pos2(menu_r.left() + 12., menu_r.center().y), 2.1, rgb(0x64748b));
    fill(
        &p,
        area(menu_r.right() - 30., menu_r.center().y - 1.8, 18., 3.6),
        1.8,
        rgb(0x94a3b8),
    );

    // Realistic centered desktop app window with soft drop shadow & crisp separation from wallpaper
    let doc = area(
        screen.left() + screen.width() * 0.23,
        screen.top() + menu_h + screen.height() * 0.14,
        screen.width() * 0.54,
        screen.height() * 0.61,
    );
    fill(
        &p,
        doc.translate(vec2(0., 3.)),
        8.,
        Color32::from_rgba_unmultiplied(15, 23, 42, if t.dark { 96 } else { 28 }),
    );
    fill(
        &p,
        doc,
        8.,
        if t.dark {
            Color32::from_rgba_unmultiplied(24, 34, 52, 240)
        } else {
            Color32::from_rgba_unmultiplied(250, 252, 255, 246)
        },
    );
    let side_w = (doc.width() * 0.25).clamp(24., 54.);
    p.rect_filled(
        area(doc.left(), doc.top(), side_w, doc.height()),
        CornerRadius {
            nw: 8,
            ne: 0,
            sw: 8,
            se: 0,
        },
        if t.dark {
            Color32::from_rgba_unmultiplied(16, 23, 37, 235)
        } else {
            rgb(0xe4edf7)
        },
    );
    p.rect_stroke(
        doc,
        8.,
        Stroke::new(
            1.0_f32,
            if t.dark {
                Color32::from_rgba_unmultiplied(148, 163, 184, 42)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 26)
            },
        ),
        StrokeKind::Inside,
    );
    for (k, c) in [t.warm, t.amber, t.teal].into_iter().enumerate() {
        dot(
            &p,
            pos2(doc.left() + 9. + k as f32 * 7.2, doc.top() + 8.5),
            2.1,
            c.gamma_multiply(0.9),
        );
    }
    if doc.height() > 70. {
        let cx = doc.left() + side_w + 12.;
        let cw = (doc.right() - 12. - cx).max(20.);
        let bar_a = if t.dark { rgb(0x3b4d68) } else { rgb(0xcbd9ea) };
        let bar_b = if t.dark { rgb(0x28364d) } else { rgb(0xdee7f3) };
        fill(&p, area(cx, doc.top() + 16., cw * 0.48, 6.5), 3.2, bar_a);
        fill(&p, area(cx, doc.top() + 30., cw * 0.86, 4.5), 2.2, bar_b);
        fill(&p, area(cx, doc.top() + 40., cw * 0.72, 4.5), 2.2, bar_b);
        fill(&p, area(cx, doc.top() + 50., cw * 0.58, 4.5), 2.2, bar_b);
    }

    // Floating desktop dock at bottom
    let dock_w = (screen.width() * 0.24).clamp(62., 104.);
    let dock = area(screen.center().x - dock_w * 0.5, screen.bottom() - 13., dock_w, 9.5);
    fill(
        &p,
        dock,
        4.75,
        if t.dark {
            Color32::from_rgba_unmultiplied(30, 41, 59, 235)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 235)
        },
    );
    for (k, c) in [t.teal, t.blue, t.indigo, t.warm].into_iter().enumerate() {
        let step = (dock_w - 22.) / 3.;
        dot(&p, pos2(dock.left() + 11. + k as f32 * step, dock.center().y), 2.4, c);
    }

    // 4 realistically proportioned corner notification zones (never overlapping menu bar or dock!)
    let pad = (screen.width() * 0.028).clamp(8., 13.);
    let slot_w = (screen.width() * 0.35).clamp(88., 154.);
    let slot_h = (screen.height() * 0.27).clamp(38., 66.);
    let top_y = screen.top() + menu_h + pad * 0.75;
    let bot_y = screen.bottom() - 15. - pad * 0.6 - slot_h;
    let slots: [(u8, &str, Rect); 4] = [
        (3, "왼쪽 위", area(screen.left() + pad, top_y, slot_w, slot_h)),
        (2, "오른쪽 위", area(screen.right() - pad - slot_w, top_y, slot_w, slot_h)),
        (1, "왼쪽 아래", area(screen.left() + pad, bot_y, slot_w, slot_h)),
        (0, "오른쪽 아래", area(screen.right() - pad - slot_w, bot_y, slot_w, slot_h)),
    ];

    for (code, name, sr) in slots {
        let selected = *corner == code;
        let hit = ui
            .interact(sr, ui.id().with((id, code)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if selected {
            fill(
                &p,
                sr.translate(vec2(0., 2.5)),
                11.,
                Color32::from_rgba_unmultiplied(15, 23, 42, if t.dark { 85 } else { 32 }),
            );
            fill(&p, sr, 11., t.card);
            p.rect_stroke(sr, 11., Stroke::new(1.9_f32, t.teal), StrokeKind::Inside);
            let show_mini = sr.height() >= 48.;
            let ty = if show_mini { sr.top() + 17. } else { sr.center().y };
            dot(&p, pos2(sr.left() + 14., ty), 5.0, t.teal_soft);
            dot(&p, pos2(sr.left() + 14., ty), 2.8, t.teal);
            let lbl = if code == 2 && sr.width() >= 112. {
                "오른쪽 위 · 추천"
            } else {
                name
            };
            text(
                &p,
                pos2(sr.left() + 24., ty),
                L,
                lbl,
                if sr.width() < 112. { 10.6 } else { 11.4 },
                t.teal,
                true,
            );
            if show_mini {
                // Miniature 3D Nudge accent preview line inside selected corner card
                fill(
                    &p,
                    area(sr.left() + 12., sr.bottom() - 18., sr.width() - 24., 6.),
                    3.,
                    t.teal_soft,
                );
                fill(
                    &p,
                    area(sr.left() + 12., sr.bottom() - 18., (sr.width() - 24.) * 0.58, 6.),
                    3.,
                    t.teal,
                );
            }
        } else {
            let bg = if t.dark {
                if hit.hovered() {
                    Color32::from_rgba_unmultiplied(36, 51, 76, 232)
                } else {
                    Color32::from_rgba_unmultiplied(20, 30, 48, 196)
                }
            } else if hit.hovered() {
                Color32::from_rgba_unmultiplied(255, 255, 255, 244)
            } else {
                Color32::from_rgba_unmultiplied(240, 246, 254, 212)
            };
            fill(&p, sr, 11., bg);
            p.rect_stroke(
                sr,
                11.,
                Stroke::new(
                    1.0_f32,
                    if hit.hovered() {
                        t.blue.gamma_multiply(0.7)
                    } else if t.dark {
                        Color32::from_rgba_unmultiplied(148, 163, 184, 58)
                    } else {
                        Color32::from_rgba_unmultiplied(100, 116, 139, 76)
                    },
                ),
                StrokeKind::Inside,
            );
            text(
                &p,
                sr.center(),
                C,
                name,
                11.2,
                if hit.hovered() { t.blue } else { t.dim },
                hit.hovered(),
            );
        }
        if hit.clicked() && !selected {
            *corner = code;
            changed = true;
        }
    }

    changed
}

/// Clean Apple iOS-26 toggle row: solid white knob at rest, blooming into a crystal-clear
/// Liquid Glass droplet ONLY while sliding between OFF <-> ON!
pub(super) fn toggle_card(
    ui: &mut Ui,
    glass: &Arc<GlassRenderer>,
    r: Rect,
    id: &str,
    title: &str,
    subtitle: &str,
    value: &mut bool,
) -> bool {
    let p = ui.painter().clone();
    let t = th();
    let key = ui.id().with(id);
    let hit = ui
        .interact(r, key, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let target = if *value { 1. } else { 0. };
    let anim = ui.ctx().animate_bool_with_time(key.with("sw"), *value, 0.20);
    let moving = hit.is_pointer_button_down_on() || (anim - target).abs() > 0.015;
    let morph = ui
        .ctx()
        .animate_bool_with_time(key.with("sw_liq"), moving, 0.13);

    let bg = t.surface.lerp_to_gamma(
        t.teal_soft.gamma_multiply(if t.dark { 0.86 } else { 0.68 }),
        anim,
    );
    fill(
        &p,
        r,
        16.,
        if hit.hovered() {
            bg.lerp_to_gamma(t.blue_soft, 0.22)
        } else {
            bg
        },
    );
    label(&p, r.left() + 16., r.top() + r.height() * 0.35, title, 13.2, t.ink);
    text(
        &p,
        pos2(r.left() + 16., r.top() + r.height() * 0.70),
        L,
        subtitle,
        11.3,
        t.dim,
        false,
    );
    let track = box_at(pos2(r.right() - 36., r.center().y), 48., 26.);
    let off_col = if t.dark { rgb(0x334155) } else { rgb(0xcbd5e1) };
    let track_col = off_col.lerp_to_gamma(t.teal, anim);
    fill(&p, track, 13., track_col);

    let thumb_x = track.center().x + (-11. + anim * 22.);
    if morph <= 0.015 {
        dot(
            &p,
            pos2(thumb_x, track.center().y + 1.),
            10.,
            Color32::from_rgba_unmultiplied(0, 0, 0, if t.dark { 70 } else { 22 }),
        );
        dot(&p, pos2(thumb_x, track.center().y), 10., WHITE);
    } else {
        let tw = 20. + morph * 14.;
        let th_px = 20. + morph * 6.;
        let tr = box_at(pos2(thumb_x, track.center().y), tw, th_px);
        glass.paint_glass(&p, tr, GlassStyle::moving_droplet(th_px * 0.5, morph, t.dark));
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
    }
    if hit.clicked() {
        *value = !*value;
        true
    } else {
        false
    }
}

/// Fill the 4 concave corner pockets between `hole`'s square bounding box and its rounded `rad`
/// arcs so the spotlight scrim hugs the rounded contour with ZERO 90-degree white corner bleed!
fn paint_rounded_corner_pockets(p: &Painter, hole: Rect, rad: f32, scrim: Color32) {
    let r = rad.min(hole.width() * 0.5).min(hole.height() * 0.5);
    if r <= 0.5 {
        return;
    }
    let segs = 16usize;
    let corners = [
        // (outer_corner, arc_center, start_angle, end_angle) in screen Y-down coords
        (
            hole.left_top(),
            pos2(hole.left() + r, hole.top() + r),
            std::f32::consts::PI,
            std::f32::consts::PI * 1.5,
        ),
        (
            hole.right_top(),
            pos2(hole.right() - r, hole.top() + r),
            -std::f32::consts::FRAC_PI_2,
            0.0,
        ),
        (
            hole.right_bottom(),
            pos2(hole.right() - r, hole.bottom() - r),
            0.0,
            std::f32::consts::FRAC_PI_2,
        ),
        (
            hole.left_bottom(),
            pos2(hole.left() + r, hole.bottom() - r),
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
        ),
    ];
    for (outer, center, a0, a1) in corners {
        let mut mesh = Mesh::default();
        mesh.colored_vertex(outer, scrim);
        for i in 0..=segs {
            let a = a0 + (a1 - a0) * (i as f32 / segs as f32);
            mesh.colored_vertex(center + vec2(a.cos(), a.sin()) * r, scrim);
        }
        for i in 1..=segs as u32 {
            mesh.add_triangle(0, i, i + 1);
        }
        p.add(Shape::mesh(mesh));
    }
}

enum TourAction {
    None,
    Close,
    ReplayIntro,
    PreviewNudge,
}

impl App {
    pub(super) fn guide_modal(&mut self, ctx: &Context) {
        if !self.help {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.finish_onboarding();
            return;
        }
        if self.guide_tab == 1 {
            self.reference_modal(ctx);
            return;
        }
        if self.guide_step <= 2 {
            self.fullscreen_setup_wizard(ctx);
            return;
        }
        self.spotlight_tour(ctx);
    }

    /// Unified Linear Full-Screen Setup Wizard (Steps 1, 2, 3 of 5).
    fn fullscreen_setup_wizard(&mut self, ctx: &Context) {
        if ctx.input(|i| i.key_pressed(Key::ArrowRight)) && self.guide_step < 4 {
            self.guide_step += 1;
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowLeft)) && self.guide_step > 0 {
            self.guide_step -= 1;
            return;
        }

        let screen = ctx.screen_rect();
        let quiet = self.settings.quiet_motion || self.capture.is_some();
        let mut action = TourAction::None;
        let mut settings_changed = false;

        Area::new(Id::new("axis_fullscreen_welcome"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::hover());
                let p = ui.painter_at(rect);
                let t = th();

                // Luminous multi-tone Apple studio ambient backdrop (Light & Dark!)
                p.rect_filled(rect, 0., t.bg);
                let glow_r = rect.height().min(rect.width()) * 0.58;
                let mut gm = Mesh::default();
                gm.colored_vertex(
                    rect.center() - vec2(140., 70.),
                    if t.dark {
                        Color32::from_rgba_unmultiplied(20, 184, 166, 36)
                    } else {
                        Color32::from_rgba_unmultiplied(210, 242, 240, 140)
                    },
                );
                let edge_col = if t.dark {
                    Color32::from_rgba_unmultiplied(11, 15, 25, 0)
                } else {
                    Color32::from_rgba_unmultiplied(244, 247, 252, 0)
                };
                for i in 0..=48u32 {
                    let a = i as f32 * std::f32::consts::TAU / 48.;
                    gm.colored_vertex(
                        rect.center() + vec2(a.cos(), a.sin()) * glow_r,
                        edge_col,
                    );
                }
                for i in 1..=48u32 {
                    gm.add_triangle(0, i, i + 1);
                }
                p.add(Shape::mesh(gm));

                let card_w = (rect.width() - 64.).clamp(860., 1060.);
                let card_h = (rect.height() - 56.).clamp(600., 712.);
                let card_r = Rect::from_center_size(rect.center(), vec2(card_w, card_h));
                card(&p, card_r, 28.);

                let pad = 30.;
                let inner = card_r.shrink(pad);

                // === UNIFIED LINEAR 5-STEP TOP STEPPER HEADER ===
                let top_h = 42.;
                let top_r = area(inner.left(), inner.top(), inner.width(), top_h);
                brand::paint_mark(&self.glass, &p, area(top_r.left(), top_r.top() + 4., 32., 32.));
                label(&p, top_r.left() + 42., top_r.center().y - 6., "엑시스 시작 가이드", 16.5, t.ink);
                let step_sub = [
                    "1 / 5  ·  라이브 3D 동작 이해하기",
                    "2 / 5  ·  3D 넛지 위치와 알림 방식 정하기",
                    "3 / 5  ·  분석 속도와 민감도 맞추기",
                ][self.guide_step.min(2)];
                text(&p, pos2(top_r.left() + 42., top_r.center().y + 11.), L, step_sub, 11.8, t.dim, false);

                // Clean linear 5-step progress indicator pills (clickable, strictly sequential visual!)
                let step_names = ["1 소개", "2 위치", "3 속도", "4 3D체험", "5 시작"];
                let pill_w = 72.;
                let pill_gap = 6.;
                let pills_total = pill_w * 5. + pill_gap * 4.;
                let pills_x = (top_r.right() - 44. - pills_total).max(top_r.left() + 250.);
                for (i, &lbl) in step_names.iter().enumerate() {
                    let pr = area(
                        pills_x + i as f32 * (pill_w + pill_gap),
                        top_r.center().y - 13.,
                        pill_w,
                        26.,
                    );
                    let cur = i == self.guide_step;
                    let done = i < self.guide_step;
                    let bg = if cur {
                        t.teal
                    } else if done {
                        t.teal_soft
                    } else {
                        t.surface
                    };
                    let fg = if cur {
                        WHITE
                    } else if done {
                        t.teal
                    } else {
                        t.dim
                    };
                    fill(&p, pr, 13., bg);
                    text(&p, pr.center(), C, lbl, 11.2, fg, cur || done);
                    let hit = ui
                        .interact(pr, Id::new(("wiz_step_pill", i)), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    if hit.clicked() {
                        self.guide_step = i;
                    }
                }
                if close_btn(ui, "wiz_x", area(top_r.right() - 32., top_r.top() + 5., 32., 32.)) {
                    action = TourAction::Close;
                }

                let body_top = top_r.bottom() + 22.;
                let foot_h = 46.;
                let body_h = (inner.bottom() - foot_h - 18. - body_top).max(370.);
                let body_r = area(inner.left(), body_top, inner.width(), body_h);

                match self.guide_step {
                    // === STEP 1 / 5: LIVE 3D INTRODUCTION ===
                    0 => {
                        let gutter = 28.;
                        let stage_w = body_r.width() * 0.51;
                        let stage_r = area(body_r.left(), body_r.top(), stage_w, body_h);
                        let copy_r = area(
                            stage_r.right() + gutter,
                            body_r.top(),
                            body_r.width() - stage_w - gutter,
                            body_h,
                        );

                        self.welcome_live_3d_stage(ui, stage_r);

                        let rx = copy_r.left();
                        let rw = copy_r.width();
                        let mut ry = copy_r.top() + 10.;

                        let pill = area(rx, ry, 134., 26.);
                        fill(&p, pill, 13., t.blue_soft);
                        dot(&p, pos2(pill.left() + 12., pill.center().y), 3.6, t.blue);
                        text(&p, pos2(pill.left() + 22., pill.center().y), L, "처음 오셨나요?", 11.8, t.blue, true);
                        ry += 40.;

                        let hl = p.layout(
                            "몰입은 그대로,\n자세는 한눈에 자연스럽게".into(),
                            FontId::new(26., FontFamily::Name("Bold".into())),
                            t.ink,
                            rw,
                        );
                        let hl_h = hl.size().y;
                        p.galley(pos2(rx, ry), hl, t.ink);
                        ry += hl_h + 12.;

                        let sub = p.layout(
                            "복잡한 각도 표 대신 3D 모델과 색상으로 내 자세를 바로 파악해요.\n왼쪽 3D 모델을 마우스로 돌려보며 어떻게 작동하는지 느껴 보세요.".into(),
                            FontId::proportional(13.2),
                            t.dim,
                            rw,
                        );
                        let sub_h = sub.size().y;
                        p.galley(pos2(rx, ry), sub, t.dim);
                        ry += sub_h + 24.;

                        for (badge, col, soft, title, desc) in [
                            ("3D", t.blue, t.blue_soft, "파란 기준 윤곽 & 0–100 균형 점수", "내 바른 자세와 현재 자세의 차이를 1초 만에 비교해요"),
                            ("30s", t.warm, t.warm_soft, "잠깐 숙일 땐 조용, 30초 지속 시 3D 넛지", "작업 흐름을 끊지 않고 복귀하면 자동으로 사라져요"),
                            ("BG", t.indigo, t.indigo_soft, "백그라운드 자동 측정 & 100% 로컬 보호", "창을 닫아도 트레이에서 계속 작동하며 영상은 저장하지 않아요"),
                        ] {
                            let row = area(rx, ry, rw, 60.);
                            fill(&p, row, 16., t.surface);
                            let b_r = area(row.left() + 12., row.center().y - 16., 38., 32.);
                            fill(&p, b_r, 10., soft);
                            text(&p, b_r.center(), C, badge, 11.5, col, true);
                            label(&p, row.left() + 60., row.top() + 21., title, 13.4, t.ink);
                            text(&p, pos2(row.left() + 60., row.top() + 41.), L, desc, 11.5, t.dim, false);
                            ry += 68.;
                        }
                    }

                    // === STEP 2 / 5: DEDICATED 3D NUDGE CORNER & MODE SETUP ===
                    1 => {
                        let gutter = 30.;
                        let left_w = body_r.width() * 0.54;
                        let left_r = area(body_r.left(), body_r.top(), left_w, body_h);
                        let right_r = area(
                            left_r.right() + gutter,
                            body_r.top(),
                            body_r.width() - left_w - gutter,
                            body_h,
                        );

                        // Left: Large Interactive Studio-Display Mini-Monitor
                        let lx = left_r.left();
                        let lw = left_r.width();
                        label(&p, lx, left_r.top() + 10., "3D 넛지가 나타날 화면 모서리", 16.5, t.ink);
                        text(
                            &p,
                            pos2(lx, left_r.top() + 34.),
                            L,
                            format!(
                                "다른 앱 위에서 시선이 편한 모서리를 클릭하세요  ·  선택: {}",
                                Settings::corner_label(self.settings.corner)
                            ),
                            12.4,
                            t.dim,
                            false,
                        );

                        let mon_r = area(lx, left_r.top() + 56., lw, (body_h - 92.).clamp(260., 350.));
                        if corner_picker(ui, mon_r, "wiz_corner", &mut self.settings.corner) {
                            settings_changed = true;
                        }
                        text(
                            &p,
                            pos2(lx, mon_r.bottom() + 16.),
                            L,
                            "기본 추천 위치는 '오른쪽 위'이며, 작업 창 포커스를 뺏지 않고 부드럽게 떠올라요.",
                            11.8,
                            t.dim,
                            false,
                        );

                        // Right: Nudge Style Selection & Instant Live Test
                        let rx = right_r.left();
                        let rw = right_r.width();
                        let mut ry = right_r.top() + 10.;
                        label(&p, rx, ry, "작업 중 안내 방식", 16.5, t.ink);
                        ry += 28.;
                        text(
                            &p,
                            pos2(rx, ry),
                            L,
                            "원하는 방식의 카드를 눌러 선택하세요",
                            12.2,
                            t.dim,
                            false,
                        );
                        ry += 24.;

                        for (code, tag, title, desc, accent) in [
                            (0u8, "추천", "3D 넛지 팝업", "파란 기준 윤곽과 복귀 방향 화살표로 직관적으로 안내해요", t.teal),
                            (1u8, "심플", "간단 텍스트 알림", "3D 모델 없이 짧은 한 줄 문구로 조용히 알려 드려요", t.blue),
                            (2u8, "무음", "알림 끄기", "화면 팝업 없이 리포트 기록과 측정만 조용히 유지해요", t.dim),
                        ] {
                            let sel = self.settings.nudge_mode == code;
                            let cr = area(rx, ry, rw, 74.);
                            let hit = ui
                                .interact(cr, Id::new(("wiz_mode_card", code)), Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand);
                            let bg = if sel {
                                accent.gamma_multiply(if t.dark { 0.18 } else { 0.10 })
                            } else if hit.hovered() {
                                t.cloud
                            } else {
                                t.surface
                            };
                            fill(&p, cr, 18., bg);
                            if sel {
                                p.rect_stroke(cr, 18., Stroke::new(1.6_f32, accent), StrokeKind::Inside);
                            }
                            let dot_c = pos2(cr.left() + 20., cr.center().y);
                            if sel {
                                dot(&p, dot_c, 7.5, accent);
                                dot(&p, dot_c, 3.0, WHITE);
                            } else {
                                p.circle_stroke(dot_c, 7., Stroke::new(1.5_f32, t.mute));
                            }
                            label(&p, cr.left() + 38., cr.top() + 24., title, 14., t.ink);
                            let tb = area(cr.right() - 56., cr.top() + 13., 44., 21.);
                            fill(&p, tb, 10.5, accent.gamma_multiply(if t.dark { 0.24 } else { 0.14 }));
                            text(&p, tb.center(), C, tag, 10.8, accent, true);
                            let dg = p.layout(desc.into(), FontId::proportional(11.6), t.dim, rw - 52.);
                            p.galley(pos2(cr.left() + 38., cr.top() + 40.), dg, t.dim);
                            if hit.clicked() && !sel {
                                self.settings.nudge_mode = code;
                                settings_changed = true;
                            }
                            ry += 84.;
                        }

                        ry += 10.;
                        let nudge_enabled = self.settings.nudge_mode != 2;
                        let test_lbl = match self.settings.nudge_mode {
                            1 => "간단 텍스트 알림 지금 띄워보기",
                            2 => "알림이 꺼져 있어요 (방식을 먼저 선택하세요)",
                            _ => "3D 넛지 선택한 모서리에 띄워보기",
                        };
                        if btn(
                            ui,
                            "wiz_test_nudge",
                            area(rx, ry, rw, 44.),
                            test_lbl,
                            nudge_enabled,
                            nudge_enabled,
                            13.2,
                        ) {
                            action = TourAction::PreviewNudge;
                        }
                        text(
                            &p,
                            pos2(rx + rw * 0.5, ry + 60.),
                            C,
                            "실제 모니터 모서리에 3D 넛지가 어떻게 뜨는지 바로 확인할 수 있어요",
                            11.5,
                            t.mute,
                            false,
                        );
                    }

                    // === STEP 3 / 5: SIDE-BY-SIDE LIQUID GLASS SLIDERS & BACKGROUND TOGGLES ===
                    _ => {
                        let x = body_r.left();
                        let w = body_r.width();
                        let mut y = body_r.top() + 8.;

                        label(&p, x, y + 6., "속도 · 민감도 · 백그라운드 맞춤 설정", 16.5, t.ink);
                        text(
                            &p,
                            pos2(x, y + 30.),
                            L,
                            "슬라이더를 끌어 원하는 감각으로 맞춰 보세요. 이동하는 동안 리퀴드 글래스로 부드럽게 커집니다.",
                            12.4,
                            t.dim,
                            false,
                        );
                        y += 56.;

                        // Side-by-side balanced slider cards (no overly stretched wide tracks!)
                        let demo_active = self.capture.as_deref() == Some("--capture-slider-active");
                        let gap = 18.;
                        let half = (w - gap) * 0.5;
                        let slider_h = 148.;
                        if power_liquid_slider(
                            ui,
                            &self.glass,
                            area(x, y, half, slider_h),
                            "wiz_pow_slider",
                            &mut self.settings.speed_mode,
                            quiet,
                            true,
                            false,
                        ) {
                            settings_changed = true;
                        }
                        if sensitivity_liquid_slider(
                            ui,
                            &self.glass,
                            area(x + half + gap, y, half, slider_h),
                            "wiz_sens_slider",
                            &mut self.settings,
                            quiet,
                            true,
                            demo_active,
                        ) {
                            settings_changed = true;
                        }
                        y += slider_h + 20.;

                        // Two roomy side-by-side Apple sliding toggles
                        if toggle_card(
                            ui,
                            &self.glass,
                            area(x, y, half, 76.),
                            "wiz_bg_run",
                            "창을 닫아도 백그라운드에서 계속 측정",
                            "시스템 트레이에서 조용히 자세를 지켜봅니다",
                            &mut self.settings.background_run,
                        ) {
                            settings_changed = true;
                        }
                        if toggle_card(
                            ui,
                            &self.glass,
                            area(x + half + gap, y, half, 76.),
                            "wiz_save",
                            "측정 요약 기록 자동 저장 (영상 미저장)",
                            "리포트 그래프와 CSV 내보내기에 활용해요",
                            &mut self.settings.save_sessions,
                        ) {
                            settings_changed = true;
                        }
                        y += 96.;

                        // Clean reassurance note card filling out visual balance
                        let note_h = (body_r.bottom() - y).clamp(58., 82.);
                        let note_r = area(x, y, w, note_h);
                        fill(&p, note_r, 18., t.blue_soft.gamma_multiply(if t.dark { 0.8 } else { 0.55 }));
                        dot(&p, pos2(note_r.left() + 20., note_r.center().y), 4.5, t.blue);
                        label(
                            &p,
                            note_r.left() + 34.,
                            note_r.center().y - 9.,
                            "모든 설정은 언제든 상단 '설정' 탭에서 바로 바꿀 수 있어요",
                            13.,
                            t.ink,
                        );
                        text(
                            &p,
                            pos2(note_r.left() + 34., note_r.center().y + 11.),
                            L,
                            "카메라 영상은 100% 이 PC 메모리에서만 처리되며 외부 전송이나 파일 저장을 하지 않습니다.",
                            11.6,
                            t.dim,
                            false,
                        );
                    }
                }

                // === UNIFIED LINEAR FOOTER (Step dots + 이전 + 이번 단계 건너뛰기 + 다음 →) ===
                let foot_r = area(inner.left(), inner.bottom() - foot_h, inner.width(), foot_h);
                let mut dx = foot_r.left();
                for i in 0..5usize {
                    let active = i == self.guide_step;
                    let w_dot = if active { 26. } else { 8. };
                    let pr = area(dx, foot_r.center().y - 4., w_dot, 8.);
                    fill(
                        &p,
                        pr,
                        4.,
                        if active {
                            t.teal
                        } else if i < self.guide_step {
                            t.teal.gamma_multiply(0.38)
                        } else {
                            t.cloud
                        },
                    );
                    let hit = ui
                        .interact(pr.expand(5.), Id::new(("wiz_dot", i)), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    if hit.clicked() {
                        self.guide_step = i;
                    }
                    dx += w_dot + 6.;
                }
                if btn(
                    ui,
                    "wiz_replay_intro",
                    area(dx + 14., foot_r.center().y - 16., 116., 32.),
                    "로고 인트로 보기",
                    false,
                    true,
                    12.,
                ) {
                    action = TourAction::ReplayIntro;
                }

                // Right-aligned linear controls: [이전]  [건너뛰기]  [다음 →]
                let next_w = 152.;
                let skip_w = 96.;
                let prev_w = 78.;
                let next_label = match self.guide_step {
                    0 => "다음: 알림 위치 →",
                    1 => "다음: 속도 · 민감도 →",
                    _ => "다음: 실제 화면 체험 →",
                };
                if btn(
                    ui,
                    "wiz_next_seq",
                    area(foot_r.right() - next_w - 22., foot_r.center().y - 20., next_w + 22., 40.),
                    next_label,
                    true,
                    true,
                    13.2,
                ) {
                    self.guide_step += 1;
                }
                if btn(
                    ui,
                    "wiz_skip_step",
                    area(foot_r.right() - next_w - 22. - 10. - skip_w, foot_r.center().y - 20., skip_w, 40.),
                    "건너뛰기",
                    false,
                    true,
                    12.8,
                ) {
                    self.guide_step += 1;
                }
                if self.guide_step > 0
                    && btn(
                        ui,
                        "wiz_prev_seq",
                        area(
                            foot_r.right() - next_w - 22. - 10. - skip_w - 10. - prev_w,
                            foot_r.center().y - 20.,
                            prev_w,
                            40.,
                        ),
                        "이전",
                        false,
                        true,
                        12.8,
                    )
                {
                    self.guide_step -= 1;
                }
            });

        if settings_changed {
            self.settings.sanitize();
            self.persist_settings();
            self.sync_rate();
        }
        match action {
            TourAction::None => {}
            TourAction::Close => self.finish_onboarding(),
            TourAction::ReplayIntro => {
                self.finish_onboarding();
                self.splash.replay();
            }
            TourAction::PreviewNudge => self.trigger_nudge_preview(),
        }
    }

    fn welcome_live_3d_stage(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().with_clip_rect(r);
        let t = th();
        let radius = 22.;
        let mut mesh = Mesh::default();
        let inner = r.shrink(radius);
        let (center_col, corners) = if t.dark {
            (
                0x111929,
                [
                    (inner.right_bottom(), 0x161730),
                    (inner.left_bottom(), 0x0d2128),
                    (inner.left_top(), 0x0e2329),
                    (inner.right_top(), 0x101c33),
                ],
            )
        } else {
            (
                0xf9fbff,
                [
                    (inner.right_bottom(), 0xe6ecff),
                    (inner.left_bottom(), 0xdbf3f2),
                    (inner.left_top(), 0xe4f7f5),
                    (inner.right_top(), 0xdfeeff),
                ],
            )
        };
        mesh.colored_vertex(r.center(), rgb(center_col));
        for (j, (center, c)) in corners.into_iter().enumerate() {
            for i in 0..=12 {
                let a = (j as f32 + i as f32 / 12.) * std::f32::consts::FRAC_PI_2;
                mesh.colored_vertex(center + vec2(a.cos(), a.sin()) * radius, rgb(c));
            }
        }
        for i in 1..=52 {
            mesh.add_triangle(0, i, if i == 52 { 1 } else { i + 1 });
        }
        p.add(mesh);

        let upright = Pose::make(&self.examples[0].1, None, false, 0.);
        let leaned = Pose::make(&self.examples[1].1, None, false, -8.);
        let blend = if self.settings.quiet_motion || self.capture.is_some() {
            0.55
        } else {
            let tm = self.started.elapsed().as_secs_f32();
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
            (0.5 - 0.5 * (tm * 0.85).cos()).powf(1.4) * 0.88
        };
        let demo_pose = upright.blend(&leaned, blend);

        crate::motion::orbit(
            ui,
            r,
            Id::new("welcome_3d_orbit"),
            &mut self.welcome_view,
            false,
            self.settings.quiet_motion,
            48.,
            6.,
            true,
            false,
        );

        // CRITICAL PERF FIX: Pass FIXED `&upright` pose to Camera::new so cam.scale stays constant
        // while the mannequin gently animates -> 100% cache hit in guide::outline (0.00ms CPU!).
        let cam = Camera::new(r, self.welcome_view.yaw, self.welcome_view.tilt, &upright)
            .zoomed(self.welcome_view.zoom, self.welcome_view.pan);
        self.render.paint(&p, &demo_pose, &cam, None, 0., t.dark);
        crate::guide::outline(
            &self.render.model,
            &demo_pose,
            &cam,
            &p,
            self.welcome_view.moving(),
            t.dark,
        );

        let v = verdict::evaluate(&demo_pose, &self.settings, false, false);
        let (col, soft) = level_colors(v.level);
        let pill = area(r.left() + 16., r.top() + 16., 188., 34.);
        self.glass
            .paint_glass(&p, pill, GlassStyle::floating_bar(17., t.dark));
        let tag = area(pill.left() + 6., pill.top() + 6., 42., 22.);
        fill(&p, tag, 11., soft);
        text(&p, tag.center(), C, v.level.label(), 11., col, true);
        let sc = v.score.unwrap_or(95);
        text(
            &p,
            pos2(tag.right() + 10., pill.center().y),
            L,
            format!(
                "균형 {sc}점 · {}",
                if blend < 0.25 { "바른 정렬" } else { "머리 전방" }
            ),
            11.8,
            t.ink,
            true,
        );

        let foot = area(r.left() + 16., r.bottom() - 44., r.width() - 32., 30.);
        self.glass
            .paint_glass(&p, foot, GlassStyle::floating_bar(15., t.dark));
        dot(&p, pos2(foot.left() + 14., foot.center().y), 4., t.blue);
        label(&p, foot.left() + 24., foot.center().y, "파란 기준 윤곽", 11.2, t.blue);
        text(
            &p,
            pos2(foot.right() - 12., foot.center().y),
            R,
            "드래그해서 360° 돌려 보세요",
            11.2,
            t.dim,
            false,
        );
    }

    /// Unified Live-UI Rounded Spotlight Tour (Steps 4 & 5 of 5).
    fn spotlight_tour(&mut self, ctx: &Context) {
        if self.tab != Tab::Camera && self.capture.is_none() {
            self.select_tab(ctx, Tab::Camera);
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowRight)) {
            if self.guide_step < 4 {
                self.guide_step += 1;
            } else {
                self.finish_onboarding();
                return;
            }
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowLeft)) && self.guide_step > 0 {
            self.guide_step -= 1;
            return;
        }

        // tour_idx 0 => Step 4/5 (Live 3D Stage), tour_idx 1 => Step 5/5 (Launch Panel + Finish)
        let tour_idx = self.guide_step.saturating_sub(3).min(1);
        let screen = ctx.screen_rect();
        let quiet = self.settings.quiet_motion || self.capture.is_some();

        let raw_target = match tour_idx {
            0 => self
                .tour_rects
                .stage
                .unwrap_or_else(|| area(32., 82., screen.width() * 0.58, screen.height() - 114.)),
            _ => self
                .tour_rects
                .panel
                .unwrap_or_else(|| {
                    area(
                        screen.width() * 0.63,
                        82.,
                        screen.width() * 0.34,
                        screen.height() - 114.,
                    )
                }),
        };
        let target = raw_target.intersect(screen);

        let dur = if quiet { 0. } else { 0.28 };
        let l = ctx.animate_value_with_time(Id::new("spot_l"), target.min.x, dur);
        let t = ctx.animate_value_with_time(Id::new("spot_t"), target.min.y, dur);
        let r = ctx.animate_value_with_time(Id::new("spot_r"), target.max.x, dur);
        let b = ctx.animate_value_with_time(Id::new("spot_b"), target.max.y, dur);
        let hole = Rect::from_min_max(pos2(l, t), pos2(r.max(l + 12.), b.max(t + 12.)))
            .intersect(screen);

        let pointer_in_hole = ctx.input(|i| {
            i.pointer.interact_pos().is_some_and(|pt| {
                hole.contains(pt) && (i.pointer.primary_down() || i.pointer.any_click())
            })
        });
        if pointer_in_hole {
            self.tour_done[tour_idx] = true;
        }

        let theme = th();
        let scrim = if theme.dark {
            Color32::from_rgba_unmultiplied(4, 7, 14, 198)
        } else {
            Color32::from_rgba_unmultiplied(15, 23, 42, 162)
        };
        let rad = if tour_idx == 0 { 26. } else { 22. };

        // 4 outer click-blocking dimmed scrim regions (leaves `hole` 100% live & interactive!)
        for (id, rect) in [
            ("spot_scrim_top", Rect::from_min_max(screen.min, pos2(screen.max.x, hole.min.y))),
            ("spot_scrim_bot", Rect::from_min_max(pos2(screen.min.x, hole.max.y), screen.max)),
            ("spot_scrim_left", Rect::from_min_max(pos2(screen.min.x, hole.min.y), pos2(hole.min.x, hole.max.y))),
            ("spot_scrim_right", Rect::from_min_max(pos2(hole.max.x, hole.min.y), pos2(screen.max.x, hole.max.y))),
        ] {
            if rect.width() > 0.5 && rect.height() > 0.5 {
                Area::new(Id::new(id))
                    .order(Order::Middle)
                    .fixed_pos(rect.min)
                    .interactable(true)
                    .show(ctx, |ui| {
                        let (ar, _) = ui.allocate_exact_size(rect.size(), Sense::click());
                        ui.painter().rect_filled(ar, 0., scrim);
                    });
            }
        }

        let pulse = if quiet {
            0.5
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
            0.5 + 0.5 * (ctx.input(|i| i.time) as f32 * 3.0).sin()
        };
        Area::new(Id::new("spot_beacon"))
            .order(Order::Middle)
            .fixed_pos(screen.min)
            .interactable(false)
            .show(ctx, |ui| {
                let p = ui.painter();
                // CRITICAL VISUAL FIX: Fill the 4 concave corner pockets between `hole`'s square
                // outer corners and its rounded `rad` arc so ZERO white 90° triangles poke out!
                paint_rounded_corner_pockets(p, hole, rad, scrim);

                // Soft glowing rounded spotlight ring hugging the exact rounded contour!
                p.rect_stroke(
                    hole.expand(3. + pulse * 2.5),
                    rad + 3.,
                    Stroke::new(
                        2.8_f32,
                        Color32::from_rgba_unmultiplied(56, 189, 248, (64. + pulse * 52.) as u8),
                    ),
                    StrokeKind::Outside,
                );
                p.rect_stroke(
                    hole,
                    rad,
                    Stroke::new(2.0_f32, Color32::from_rgb(94, 234, 212)),
                    StrokeKind::Outside,
                );

                let done_now = self.tour_done[tour_idx];
                let badge_txt = match tour_idx {
                    0 => {
                        if done_now {
                            "✓ 3D 무대 조작 완료!"
                        } else {
                            "여기를 직접 드래그·클릭해 보세요"
                        }
                    }
                    _ => {
                        if done_now {
                            "✓ 시작 패널 체험 완료!"
                        } else {
                            "이 안의 버튼을 직접 눌러볼 수 있어요"
                        }
                    }
                };
                let tg = p.layout_no_wrap(
                    badge_txt.into(),
                    FontId::new(12., FontFamily::Name("Bold".into())),
                    WHITE,
                );
                let bw = tg.size().x + 28.;
                let bx = hole
                    .center()
                    .x
                    .clamp(screen.left() + bw * 0.5 + 16., screen.right() - bw * 0.5 - 16.);
                let by = if hole.top() > 96. {
                    hole.top() - 24.
                } else {
                    hole.top() + 34.
                };
                let br = box_at(pos2(bx, by), bw, 28.);
                fill(
                    p,
                    br,
                    14.,
                    if done_now {
                        theme.teal
                    } else if theme.dark {
                        rgb(0x1e293b)
                    } else {
                        theme.ink
                    },
                );
                p.galley(br.center() - tg.size() * 0.5, tg, WHITE);
            });

        let card_w = 392_f32.min(screen.width() - 48.);
        let card_h = 304.;
        let margin = 24.;
        let card_pos = match tour_idx {
            0 => pos2(
                (hole.right() + margin).min(screen.right() - card_w - margin),
                (hole.center().y - card_h * 0.5).clamp(76., screen.bottom() - card_h - margin),
            ),
            _ => pos2(
                (hole.left() - card_w - margin).max(screen.left() + margin),
                (hole.center().y - card_h * 0.5).clamp(76., screen.bottom() - card_h - margin),
            ),
        };

        let mut action = TourAction::None;
        Area::new(Id::new("spot_coachmark_card"))
            .order(Order::Foreground)
            .fixed_pos(card_pos)
            .interactable(true)
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(theme.card)
                    .stroke(if theme.dark {
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 34))
                    } else {
                        Stroke::NONE
                    })
                    .shadow(Shadow {
                        offset: [0, 12],
                        blur: 32,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(
                            0,
                            0,
                            0,
                            if theme.dark { 120 } else { 42 },
                        ),
                    })
                    .corner_radius(24.)
                    .inner_margin(24.)
                    .show(ui, |ui| {
                        ui.set_width(card_w - 48.);
                        ui.set_min_height(card_h - 48.);
                        let iw = ui.available_width();

                        let (tr, _) = ui.allocate_exact_size(vec2(iw, 30.), Sense::hover());
                        let tp = ui.painter().clone();
                        brand::paint_mark(&self.glass, &tp, area(tr.left(), tr.top() + 2., 24., 24.));
                        let badge = area(tr.left() + 32., tr.top() + 4., 106., 22.);
                        fill(&tp, badge, 11., theme.blue_soft);
                        text(
                            &tp,
                            badge.center(),
                            C,
                            format!("{} / 5 · 화면 체험", self.guide_step + 1),
                            11.2,
                            theme.blue,
                            true,
                        );
                        if close_btn(
                            ui,
                            "tour_close_x",
                            area(tr.right() - 28., tr.top() + 1., 28., 28.),
                        ) {
                            action = TourAction::Close;
                        }

                        ui.add_space(16.);

                        let (title, body, tip) = match tour_idx {
                            0 => (
                                "실제 3D 무대를 직접 돌려 보세요",
                                "왼쪽에 켜진 3D 무대에서 마우스로 드래그하거나 휠로 확대해 보세요.\n우측 상단 리퀴드 글래스 바에서 정면 · 사선 · 측면도 전환할 수 있어요.",
                                "더블클릭하면 언제든 기본 시점으로 돌아옵니다",
                            ),
                            _ => (
                                "이제 측정 시작과 3D 넛지까지 준비 완료!",
                                "오른쪽 패널에서 카메라 측정 시작, 좌우 반전, 3D 넛지 미리보기를 바로 눌러볼 수 있어요.\n상단 리퀴드 글래스 바에서 리포트와 설정을 언제든 오갈 수 있습니다.",
                                "지금 '3D 넛지 미리보기' 버튼을 직접 눌러 확인해 보세요!",
                            ),
                        };

                        ui.label(RichText::new(title).size(16.5).strong().color(theme.ink));
                        ui.add_space(8.);
                        ui.label(RichText::new(body).size(12.6).color(theme.dim));
                        ui.add_space(14.);

                        let done_step = self.tour_done[tour_idx];
                        let (tip_r, _) = ui.allocate_exact_size(vec2(iw, 36.), Sense::hover());
                        let tip_p = ui.painter();
                        fill(
                            tip_p,
                            tip_r,
                            12.,
                            if done_step {
                                theme.teal_soft
                            } else {
                                theme.surface
                            },
                        );
                        dot(
                            tip_p,
                            pos2(tip_r.left() + 14., tip_r.center().y),
                            3.6,
                            if done_step { theme.teal } else { theme.blue },
                        );
                        let show_tip = if done_step {
                            if tour_idx == 0 {
                                "직접 조작해 보셨어요! 마지막 단계로 넘어가 볼까요?"
                            } else {
                                "모든 초기 설정과 체험을 마쳤어요! 엑시스를 시작해 보세요."
                            }
                        } else {
                            tip
                        };
                        text(
                            tip_p,
                            pos2(tip_r.left() + 26., tip_r.center().y),
                            L,
                            show_tip,
                            11.4,
                            if done_step { theme.teal } else { theme.dim },
                            done_step,
                        );

                        ui.add_space(16.);

                        let (fr, _) = ui.allocate_exact_size(vec2(iw, 38.), Sense::hover());
                        let fp = ui.painter().clone();
                        let mut dx = fr.left();
                        for i in 0..5usize {
                            let active = i == self.guide_step;
                            let dw = if active { 20. } else { 7. };
                            let pill = area(dx, fr.center().y - 3.5, dw, 7.);
                            fill(
                                &fp,
                                pill,
                                3.5,
                                if active {
                                    theme.teal
                                } else if i < self.guide_step {
                                    theme.teal.gamma_multiply(0.38)
                                } else {
                                    theme.cloud
                                },
                            );
                            let hit = ui
                                .interact(pill.expand(4.), Id::new(("tour_dot", i)), Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand);
                            if hit.clicked() {
                                self.guide_step = i;
                            }
                            dx += dw + 5.;
                        }

                        if btn(
                            ui,
                            "tour_prev",
                            area(fr.right() - 252., fr.top() + 1., 64., 36.),
                            "이전",
                            false,
                            true,
                            12.5,
                        ) {
                            self.guide_step = self.guide_step.saturating_sub(1);
                        }
                        if tour_idx == 0 {
                            if btn(
                                ui,
                                "tour_skip_step",
                                area(fr.right() - 180., fr.top() + 1., 76., 36.),
                                "건너뛰기",
                                false,
                                true,
                                12.2,
                            ) {
                                self.guide_step = 4;
                            }
                            if btn(
                                ui,
                                "tour_next",
                                area(fr.right() - 96., fr.top() + 1., 96., 36.),
                                "다음 →",
                                true,
                                true,
                                13.,
                            ) {
                                self.guide_step = 4;
                            }
                        } else {
                            if btn(
                                ui,
                                "tour_try_nudge",
                                area(fr.right() - 180., fr.top() + 1., 74., 36.),
                                "넛지 테스트",
                                false,
                                true,
                                11.8,
                            ) {
                                action = TourAction::PreviewNudge;
                            }
                            if btn(
                                ui,
                                "tour_finish",
                                area(fr.right() - 98., fr.top() + 1., 98., 36.),
                                "시작하기",
                                true,
                                true,
                                13.,
                            ) {
                                action = TourAction::Close;
                            }
                        }
                    });
            });

        match action {
            TourAction::None => {}
            TourAction::Close => self.finish_onboarding(),
            TourAction::ReplayIntro => {
                self.finish_onboarding();
                self.splash.replay();
            }
            TourAction::PreviewNudge => {
                self.trigger_nudge_preview();
                self.tour_done[1] = true;
            }
        }
    }

    fn reference_modal(&mut self, ctx: &Context) {
        let mut action = TourAction::None;
        let t = th();
        let screen = ctx.screen_rect();
        let card_w = (screen.width() - 64.).clamp(560., 700.);
        let card_h = (screen.height() - 72.).clamp(460., 560.);

        let modal = Modal::new(Id::new("axis_ref_modal"))
            .backdrop_color(Color32::from_rgba_unmultiplied(
                4,
                7,
                14,
                if t.dark { 176 } else { 118 },
            ))
            .frame(
                Frame::NONE
                    .fill(t.card)
                    .stroke(if t.dark {
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 34))
                    } else {
                        Stroke::NONE
                    })
                    .shadow(Shadow {
                        offset: [0, 14],
                        blur: 36,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, if t.dark { 128 } else { 38 }),
                    })
                    .corner_radius(26.)
                    .inner_margin(28.),
            )
            .show(ctx, |ui| {
                ui.set_width(card_w - 56.);
                ui.set_min_height(card_h - 56.);
                let iw = ui.available_width();

                let (top_r, _) = ui.allocate_exact_size(vec2(iw, 38.), Sense::hover());
                let p = ui.painter().clone();
                brand::paint_mark(&self.glass, &p, area(top_r.left(), top_r.top() + 3., 30., 30.));
                label(&p, top_r.left() + 39., top_r.center().y - 6., "엑시스 상세 안내", 17., t.ink);
                text(
                    &p,
                    pos2(top_r.left() + 39., top_r.center().y + 11.),
                    L,
                    "측정 원리 · 백그라운드 3D 넛지 · 개인정보 보호",
                    11.5,
                    t.dim,
                    false,
                );
                if close_btn(ui, "ref_x", area(top_r.right() - 34., top_r.top() + 3., 32., 32.)) {
                    action = TourAction::Close;
                }

                ui.add_space(16.);

                let ref_h = (card_h - 190.).max(280.);
                ScrollArea::vertical()
                    .max_height(ref_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (title, body) in [
                            (
                                "1초 자세 판단과 균형 점수",
                                "어려운 각도 표 대신 0–100 균형 점수와 '좋음 · 주의 · 교정' 색상 신호등, 한 줄 조언으로 현재 자세를 바로 알려 드립니다. 상세 각도와 목 부담 지레팔(d/L) 모델은 필요할 때 펼쳐 볼 수 있습니다.",
                            ),
                            (
                                "백그라운드 측정 & 시스템 트레이",
                                "측정 중 창을 최소화하거나 닫아도 백그라운드에서 계속 자세를 분석하고 선택한 모서리에 3D 넛지를 띄웁니다. Windows 작업표시줄 오른쪽 트레이 아이콘을 클릭하면 언제든 다시 열거나 완전 종료할 수 있습니다.",
                            ),
                            (
                                "순간 움직임과 지속 변화 구분",
                                "잠깐 키보드를 보거나 물건을 집는 짧은 움직임은 알림을 보류합니다. 최근 35초 중 같은 방향으로 30초 이상 이탈이 누적될 때만 화면 모서리에 3D 넛지를 띄우며, 기준 범위(60% 이내)로 3초 돌아오면 자동 종료됩니다.",
                            ),
                            (
                                "파란 기준 윤곽과 척추 구조 보기",
                                "처음 편안하게 앉아 2초간 기록한 개인 기준 자세가 파란 실루엣으로 겹쳐 보입니다. '구조 보기'로 골반·허리뼈·등뼈·목뼈의 연결 예시를 함께 확인할 수 있습니다.",
                            ),
                            (
                                "개인정보 보호와 스마트 자동 절전",
                                "모든 카메라 분석은 이 PC 메모리에서만 처리되며 영상과 좌표는 저장하거나 외부로 전송하지 않습니다. 스마트 자동 모드는 자세가 안정되면 연산을 자동으로 줄여 배터리와 CPU를 아낍니다.",
                            ),
                        ] {
                            Frame::NONE
                                .fill(t.surface)
                                .corner_radius(16.)
                                .inner_margin(15.)
                                .show(ui, |ui| {
                                    ui.set_width(iw - 40.);
                                    ui.label(RichText::new(title).size(14.5).strong().color(t.blue));
                                    ui.add_space(4.);
                                    ui.label(RichText::new(body).size(13.).color(t.ink));
                                });
                            ui.add_space(10.);
                        }
                    });
                ui.add_space(14.);
                let (foot_r, _) = ui.allocate_exact_size(vec2(iw, 38.), Sense::hover());
                if btn(
                    ui,
                    "ref_intro",
                    area(foot_r.left(), foot_r.top() + 2., 146., 34.),
                    "로고 인트로 보기",
                    false,
                    true,
                    12.5,
                ) {
                    action = TourAction::ReplayIntro;
                }
                if btn(
                    ui,
                    "ref_close",
                    area(foot_r.right() - 110., foot_r.top() + 1., 110., 36.),
                    "닫기",
                    true,
                    true,
                    13.5,
                ) {
                    action = TourAction::Close;
                }
            });

        if modal.should_close() {
            self.finish_onboarding();
            return;
        }
        match action {
            TourAction::None => {}
            TourAction::Close => self.finish_onboarding(),
            TourAction::ReplayIntro => {
                self.finish_onboarding();
                self.splash.replay();
            }
            TourAction::PreviewNudge => self.trigger_nudge_preview(),
        }
    }

    fn finish_onboarding(&mut self) {
        self.help = false;
        if !self.settings.onboarding_done {
            self.settings.onboarding_done = true;
            self.persist_settings();
        }
    }
}
