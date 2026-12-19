use super::*;
#[test]
fn seated_pivot_survives_blend_and_view_changes() {
    use crate::graphics::{Camera, Spine};
    let list = examples();
    let from = Pose::make(&list[1].1, None, false, 0.);
    let to = Pose::make(&list[2].1, None, false, 0.);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(830., 625.));
    let expected = Camera::new(rect, 0., 0., &from).screen(-from.trunk.unwrap());
    for i in 0..=20 {
        let p = from.blend(&to, i as f32 / 20.);
        let b = p.trunk.unwrap();
        let spine = Spine::new(b);
        assert!(spine.transform(-V::Y * 0.5).distance(-b) < 1e-5);
        assert!(spine.transform(V::ZERO).length() < 1e-6);
        let pelvis = spine.transform(V::new(0., -0.5, 0.055)) + b;
        assert!(pelvis.distance(V::Z * 0.055) < 1e-5);
        for yaw in [0., 63., 90., 180.] {
            let c = Camera::new(rect, yaw, 7., &p);
            assert!(c.screen(-b).distance(expected) < 0.01);
            let hip_mid = (p.pins[4].unwrap() + p.pins[5].unwrap()) * 0.5;
            assert!(c.screen(hip_mid).distance(expected) < 0.01);
        }
    }
    assert!(Camera::new(rect, 90., 0., &to).screen(V::ZERO).x > expected.x + 120.);
}
#[test]
fn skeleton_chain_continuity_and_occlusion() {
    use crate::graphics::skeleton::Chain;
    let list = examples();
    let pose = |i: usize, a| Pose::make(&list[i].1, None, false, a);
    let rest = Chain::new(&pose(0, 0.));
    let nod = Chain::new(&pose(0, -25.));
    assert_eq!(rest.at(0.15), nod.at(0.15));
    assert!(rest.at(0.64).distance(nod.at(0.64)) > 0.002);
    for i in 0..9 {
        let p = pose(i, 20.);
        let chain = Chain::new(&p);
        let parts = chain.segments();
        for (kind, n) in [(1, 7), (2, 12), (3, 5)] {
            let visible = if kind == 1 {
                p.neck.is_some()
            } else {
                p.trunk.is_some()
            };
            assert_eq!(
                parts.iter().filter(|v| v.0 == kind).count(),
                if visible { n } else { 0 }
            );
        }
        for pair in parts.windows(2) {
            let distance = chain.at(pair[0].1).distance(chain.at(pair[1].1));
            assert!((0.004..0.055).contains(&distance), "{i} {distance}");
        }
        if p.trunk.is_some() && p.neck.is_some() {
            let u = 0.507;
            let current = chain.at(u);
            assert!(
                (current - chain.at(u - 0.0001))
                    .normalize()
                    .dot((chain.at(u + 0.0001) - current).normalize())
                    > 0.99
            );
        }
    }
}
use crate::{
    graphics::bend,
    pose::{Reference, MESH, NOSE},
};
use glam::Vec3 as V;
fn head(t: u64, delta: f32) -> Sample {
    let mut s = examples().remove(0).1;
    s.aligned = true;
    s.t = t;
    s.values[MESH] = Some(7. + delta);
    s.values[NOSE] = Some(-4. + delta * 0.8);
    s.values[10] = Some(800.);
    s.values[11] = Some(910.);
    s
}
fn neutral() -> Calibration {
    let mut c = Calibration::start(false);
    for i in 0..=16 {
        c.push(&head(i * 100, 0.), false);
    }
    assert_eq!(c.stage, Stage::Nod(0));
    assert!(c.ready().is_none());
    c
}
#[test]
fn history_is_gated_and_cleared_with_the_feed() {
    let mut feed = Feed::default();
    feed.ingest(head(0, 8.));
    feed.cal = Calibration::start(false);
    for i in 1..=17 {
        feed.ingest(head(i * 100, 0.))
    }
    assert_eq!(feed.cal.stage, Stage::Nod(0));
    assert!(feed.history.points.is_empty());
    feed.cal.skip();
    feed.ingest(head(2000, -10.));
    feed.ingest(head(2100, 19.));
    feed.history.toggle();
    feed.history.select(100);
    assert_eq!(feed.current(false).pitch, Some(-10.));
    feed.ingest(head(2200, 23.));
    assert_eq!(feed.current(true).pitch, Some(-10.));
    feed.history.resume();
    assert_eq!(feed.current(true).pitch, Some(23.));
    feed.history.select(100);
    feed.history.toggle();
    assert!(feed.history.chosen().is_none());
    feed.packet = json!({"jpg":"temporary"});
    feed.blank();
    assert!(feed.history.points.is_empty() && !feed.history.open && feed.packet.is_null());
    assert_eq!(feed.current(true).pitch, None);
}
#[test]
fn short_recordings_fit_the_time_axis() {
    let mut h = history::History::default();
    for (t, span) in [
        (100_000, 10_000),
        (110_000, 10_000),
        (110_001, 30_000),
        (130_000, 30_000),
        (130_001, 60_000),
    ] {
        h.push(t, Pose::default());
        assert_eq!(h.span(), span);
    }
}
#[test]
fn history_retains_at_most_one_minute_and_expires_selection() {
    let mut h = history::History::default();
    h.toggle();
    h.push(1300, Pose::default());
    h.select(0);
    for t in (1310..=61300).step_by(10) {
        h.push(t, Pose::default())
    }
    assert_eq!(h.chosen().unwrap().t, 1300);
    assert_eq!(h.points.len(), 601);
    h.push(61301, Pose::default());
    assert!(h.chosen().is_none());
    h.push(100, Pose::default());
    assert_eq!(h.end(), 61301);
    h.select(60000);
    assert_ne!(h.chosen().map(|p| p.t), Some(1300));
}
#[test]
fn missing_channels_and_stream_gaps_do_not_interpolate() {
    let mut h = history::History::default();
    let p = Pose {
        pitch: Some(12.),
        change: [Some(4.), Some(5.), None],
        ..Default::default()
    };
    h.toggle();
    h.push(0, p.clone());
    h.push(
        50,
        Pose {
            pitch: None,
            ..p.clone()
        },
    );
    h.push(100, p.clone());
    assert_eq!(h.points.back().unwrap().breaks, [true, false, false]);
    h.push(200, Pose::default());
    h.select(0);
    assert_eq!(history::channels(&h.chosen().unwrap().pose), [None; 3]);
    h.push(900, p);
    assert_eq!(h.points.back().unwrap().breaks, [true; 3]);
    h.select(350);
    assert!(h.chosen().is_none());
}
#[test]
fn device_refresh_preserves_choice_and_does_not_replace_active_camera() {
    let mut f = Feed::default();
    let devices = |index| {
        vec![
            Device {
                index,
                name: "webcam".into(),
                astra: false,
            },
            Device {
                index: 1,
                name: "astra".into(),
                astra: true,
            },
        ]
    };
    f.catalog(devices(0));
    assert!(f.devices[f.device].astra && f.depth);
    f.depth = false;
    f.catalog(devices(0));
    assert!(!f.depth);
    f.device = 1;
    f.catalog(devices(2));
    assert_eq!(f.devices[f.device].index, 2);
    f.running = true;
    f.catalog(Vec::new());
    assert_eq!(f.devices[f.device].index, 2);
    f.running = false;
    f.catalog(Vec::new());
    assert!(!f.error.is_empty() && f.devices.is_empty());
}
#[test]
fn camera_pitch_source_matches_the_displayed_number() {
    let mut c = neutral();
    c.skip();
    let r = c.ready().unwrap();
    let mut s = head(2100, 20.);
    assert_eq!(r.pitch_source(&s), Some(MESH));
    s.values[MESH] = None;
    assert_eq!(r.pitch_source(&s), Some(NOSE));
    assert_eq!(r.pitch(&s), Some(16.));
    s.dark = true;
    assert_eq!(r.pitch_source(&s), None);
    assert_eq!(r.pitch(&s), None);
}
#[test]
fn comparison_uses_the_same_projection_for_both_bodies() {
    use crate::graphics::Camera;
    let list = examples();
    let r = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(315., 620.));
    let a = Pose::make(&list[0].1, None, false, 0.);
    let b = Pose::make(&list[2].1, None, false, 0.);
    for yaw in [0., 63., 90., 180.] {
        let mut left = Camera::new(r, yaw, 0., &a);
        let mut right = Camera::new(r, yaw, 0., &b);
        left.match_scale(&mut right);
        for v in [V::ZERO, V::Y * 0.3, V::X * 0.14] {
            assert!(
                left.screen(v - a.trunk.unwrap())
                    .distance(right.screen(v - b.trunk.unwrap()))
                    < 0.001
            );
        }
    }
}
fn hold(c: &mut Calibration, start: u64, pitch: f32) {
    for i in 0..6 {
        c.push(&head(start + 100 * i, pitch), true)
    }
}
#[test]
fn nine_original_cases() {
    let json: Value =
        serde_json::from_str(include_str!("../contracts/pose-cases-v1.json")).unwrap();
    let all = examples();
    assert_eq!(all.len(), 9);
    for (j, (title, s)) in all.iter().enumerate() {
        let view = Pose::make(s, None, false, 0.);
        let a = view.angles();
        for (i, k) in ["neck_deg", "trunk_deg", "relative_deg"].iter().enumerate() {
            let expected = &json[j]["expected"][k];
            assert_eq!(a[i].is_none(), expected.is_null(), "{title} {k}");
            if let Some(n) = a[i] {
                assert!(
                    (n - expected.as_f64().unwrap() as f32).abs() < 0.01,
                    "{title} {k} {n}"
                )
            }
        }
        assert_eq!(view.load.is_some(), s.neck.is_some())
    }
}
#[test]
fn holds_need_time_frames_and_continuity() {
    let mut c = Calibration::start(false);
    for i in 0..10 {
        c.push(&head(200 * i, 0.), false)
    }
    assert_eq!(c.stage, Stage::Still);
    c.push(&head(1950, 9.), false);
    assert_eq!(c.progress, 0.);
    c.push(&head(2050, 9.), true);
    assert_eq!(c.progress, 0.);
    c.push(&head(2100, 9.), false);
    c.push(&head(2500, 9.), false);
    assert_eq!(c.progress, 0.);
}
#[test]
fn guided_pitch_refines_center_and_fallback() {
    let mut c = neutral();
    for (i, pitch) in [-14., 1., 16., 2.].into_iter().enumerate() {
        assert_eq!(c.stage, Stage::Nod(i));
        assert!(c.ready().is_none());
        hold(&mut c, 1700 + i as u64 * 600, pitch);
    }
    let r = c.ready().unwrap();
    assert_eq!(r.values[MESH], Some(8.));
    for d in [-20., 0., 20.] {
        let mut s = head(5000, 1. + d);
        assert_eq!(r.pitch(&s), Some(d));
        s.values[MESH] = None;
        assert!((r.pitch(&s).unwrap() - d).abs() < 0.01);
        s.values[NOSE] = None;
        assert_eq!(r.pitch(&s), None);
        assert!(Pose::make(&s, Some(r), true, 0.).load.is_none());
    }
}
#[test]
fn reject_wrong_direction_body_turn_signal_loss_and_skip() {
    let mut c = neutral();
    hold(&mut c, 1700, 15.);
    assert_eq!(c.stage, Stage::Nod(0));
    for i in 0..5 {
        c.push(&head(2300 + i * 100, -12.), false)
    }
    let mut bad = head(2800, -12.);
    bad.trunk = None;
    c.push(&bad, false);
    assert_eq!(c.progress, 0.);
    let mut dark = head(2900, -12.);
    dark.dark = true;
    c.push(&dark, false);
    assert_eq!(c.progress, 0.);
    let mut yaw = head(3000, -12.);
    yaw.values[7] = Some(20.);
    c.push(&yaw, false);
    assert_eq!(c.progress, 0.);
    let mut no = head(3100, -12.);
    no.values[MESH] = None;
    no.values[NOSE] = None;
    c.push(&no, false);
    assert_eq!(c.stage, Stage::Nod(0));
    hold(&mut c, 3200, -14.);
    assert_eq!(c.stage, Stage::Nod(1));
    c.skip();
    assert_eq!(c.ready().unwrap().gain, [1., 1.]);
    assert_eq!(c.ready().unwrap().values[MESH], Some(7.));
}
#[test]
fn no_source_blending_or_time_jump() {
    let mut c = neutral();
    for i in 17..37 {
        let mut s = head(i * 100, -12.);
        if i % 2 == 0 {
            s.values[MESH] = None
        }
        c.push(&s, false)
    }
    assert_eq!(c.stage, Stage::Nod(0));
    c.push(&head(4100, -12.), false);
    assert_eq!(c.progress, 0.);
}
#[test]
fn side_view_and_trunk_only() {
    let mut c = Calibration::start(false);
    let mut s = Sample::read(
        &json!({"profile":{"side":"r","trunk":[0,1,0],"neck":[0,1,0],"bow":3},"pitch":{"nose":8}}),
    );
    for i in 0..=16 {
        s.t = 100 * i;
        c.push(&s, false)
    }
    for (i, off) in [-12., 0., 12., 0.].iter().enumerate() {
        s.values[NOSE] = Some(8. + off);
        for _ in 0..6 {
            s.t += 100;
            c.push(&s, false)
        }
        if i < 3 {
            assert_eq!(c.stage, Stage::Nod(i + 1))
        }
    }
    s.values[NOSE] = Some(-12.);
    let r = c.ready().unwrap();
    assert_eq!(r.pitch(&s), Some(-20.));
    s.side = Some('l');
    assert!(r.pitch(&s).is_none());
    let mut c = Calibration::start(false);
    let mut s = Sample::read(&json!({"profile":{"side":"l","trunk":[0,1,0]}}));
    for i in 0..=16 {
        s.t = 100 * i;
        c.push(&s, false)
    }
    let p = Pose::make(&s, c.ready(), true, 0.);
    assert!(c.ready().is_some() && p.neck.is_none() && p.trunk.is_some() && p.pitch.is_none());
}
#[test]
fn neck_only_depth_dropout_and_no_stale_values() {
    let mut c = Calibration::start(true);
    for i in 0..=16 {
        let mut s = head(i * 100, 0.);
        s.trunk = None;
        c.push(&s, false)
    }
    c.skip();
    let mut s = head(2100, 30.);
    s.values[10] = Some(770.);
    let p = Pose::make(&s, c.ready(), true, 0.);
    assert!(p.trunk.is_none() && p.change[1].is_none());
    assert_eq!(p.gap, Some(3.));
    s.values[10] = None;
    assert!(c.ready().unwrap().depth_gap(&s).is_none());
    s.neck = None;
    let p = Pose::make(&s, c.ready(), true, 0.);
    assert!(p.load.is_none() && p.pitch.is_none() && p.neck.is_none())
}
#[test]
fn matched_load_between_modes_and_bent_centerline() {
    let mut s = head(0, 0.);
    s.neck = Some(V::new(0., 0.20, 0.04));
    s.values[0] = Some(0.2_f32.atan().to_degrees());
    let r = Reference {
        side: None,
        only: false,
        gain: [1., 1.],
        values: s.values,
    };
    let p = Pose::make(&s, Some(&r), true, 0.);
    assert!(p.angles()[0].unwrap() < 0.001);
    assert!(p.load.unwrap().lower.length() < 1e-6);
    for a in [-25., 25.] {
        s.values[MESH] = Some(7. + a);
        let rel = Pose::make(&s, Some(&r), true, 0.);
        let raw = Pose::make(&s, Some(&r), false, 0.);
        let load = rel.load.unwrap();
        assert_eq!(load.lower, raw.load.unwrap().lower);
        assert!(
            load.upper.z * a < 0.
                && load.lower.z * a < 0.
                && load.upper.length() > load.lower.length()
        );
        let tip = crate::pose::head_rotation(V::X, a) * V::Y;
        assert!(tip.z * a < 0.);
        for u in [0., 1.] {
            assert_eq!(bend(V::ZERO, tip, u, 0.20).0, V::ZERO)
        }
        assert!(bend(V::ZERO, tip, 0.5, 0.20).0.z * a > 0.);
    }
}
