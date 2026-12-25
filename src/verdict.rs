//! Human-readable posture balance score (0-100), semantic traffic-light levels,
//! and actionable one-line guidance derived from raw 3D pose measurements.
//! Purely a visual balance summary against baseline/vertical — never a medical diagnosis.
use crate::{
    pose::Pose,
    store::Settings,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Unknown,
    Good,
    Caution,
    Alert,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "대기",
            Self::Good => "좋음",
            Self::Caution => "주의",
            Self::Alert => "교정",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ZoneStatus {
    pub name: &'static str,
    pub level: Level,
    pub summary: String,
    /// Normalized severity in `0.0..=1.0` for progress bars.
    pub fill: f32,
    /// Signed balance in `-1.0..=+1.0` for centered balance bars (shoulder).
    pub signed: f32,
    pub available: bool,
}

#[derive(Clone, Debug)]
pub struct Verdict {
    pub score: Option<u8>,
    pub level: Level,
    pub headline: String,
    pub advice: String,
    pub zones: [ZoneStatus; 3],
}

fn classify(mag: f32, caution: f32, alert: f32) -> (Level, f32) {
    let norm = (mag / (alert * 1.45).max(1.)).clamp(0., 1.);
    let level = if mag >= alert {
        Level::Alert
    } else if mag >= caution {
        Level::Caution
    } else {
        Level::Good
    };
    (level, norm)
}

fn penalty(mag: f32, caution: f32, alert: f32, weight: f32) -> f32 {
    if mag <= caution * 0.55 {
        return 0.;
    }
    let t = ((mag - caution * 0.55) / (alert * 1.55 - caution * 0.55).max(1.)).clamp(0., 1.);
    t.powf(1.15) * weight
}

/// Evaluate a 3D pose into an intuitive 1-second posture verdict.
/// - `live`: when true, uses personal-baseline relative deltas & user thresholds.
/// - `neck_only`: when true, marks the trunk zone cleanly as excluded rather than missing.
pub fn evaluate(pose: &Pose, settings: &Settings, live: bool, neck_only: bool) -> Verdict {
    let angles = pose.angles();
    let has_any = pose.neck.is_some() || pose.trunk.is_some();

    // 1. Neck & Head zone
    let neck_zone = if pose.neck.is_some() {
        let (fwd, lat, pitch) = if live {
            (
                pose.change[0].unwrap_or(0.),
                pose.lean[0].unwrap_or(0.),
                pose.pitch.unwrap_or(0.),
            )
        } else {
            // Examples show raw angle against vertical + optional head pitch slider
            let v = pose.neck.unwrap();
            let fwd_deg = v.z.atan2(v.y).to_degrees();
            let lat_deg = (-v.x).atan2(v.y).to_degrees();
            (fwd_deg, lat_deg, pose.pitch.unwrap_or(0.))
        };
        let lim_n = if live { settings.limits[0] } else { 10.0 };
        let lim_p = if live { settings.limits[1] } else { 14.0 };
        let lim_l = if live { settings.limits[4] } else { 10.0 };

        let fwd_mag = fwd.max(0.);
        let back_mag = (-fwd).max(0.);
        let nod_mag = (-pitch).max(0.);
        let lat_mag = lat.abs();

        // Pick dominant neck issue normalized by each limit
        let candidates = [
            (fwd_mag / lim_n, fwd_mag, 0u8),
            (nod_mag / lim_p, nod_mag, 1u8),
            (lat_mag / lim_l, lat_mag, 2u8),
            (back_mag / (lim_n * 1.3), back_mag, 3u8),
        ];
        let (ratio, dom_deg, kind) = candidates
            .into_iter()
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap();
        let overall = angles[0].unwrap_or(dom_deg);
        let eff_lim = match kind {
            1 => lim_p,
            2 => lim_l,
            _ => lim_n,
        };
        let (level, fill) = classify(dom_deg, eff_lim, eff_lim * 1.9);
        let summary = if level == Level::Good {
            if overall < 1.5 {
                "바른 정렬".into()
            } else {
                format!("안정 · {:.0}°", overall)
            }
        } else {
            match kind {
                0 => format!("앞으로 {:.0}°", dom_deg),
                1 => format!("고개 숙임 {:.0}°", dom_deg),
                2 => format!(
                    "{} {:.0}°",
                    if lat > 0. { "오른쪽" } else { "왼쪽" },
                    dom_deg
                ),
                _ => format!("뒤로 {:.0}°", dom_deg),
            }
        };
        let _ = ratio;
        (
            ZoneStatus {
                name: "목 · 고개",
                level,
                summary,
                fill,
                signed: 0.,
                available: true,
            },
            penalty(dom_deg, eff_lim, eff_lim * 1.9, 52.),
            kind,
            lat,
        )
    } else {
        (
            ZoneStatus {
                name: "목 · 고개",
                level: Level::Unknown,
                summary: "귀·어깨 미인식".into(),
                fill: 0.,
                signed: 0.,
                available: false,
            },
            0.,
            0,
            0.,
        )
    };

    // 2. Shoulder balance zone
    let shoulder_zone = if let Some(tilt) = pose.tilt {
        let lim_s = if live { settings.limits[3] } else { 5.0 };
        let mag = tilt.abs();
        let (level, fill) = classify(mag, lim_s, lim_s * 2.0);
        let signed = (tilt / (lim_s * 2.5).max(1.)).clamp(-1., 1.);
        let summary = if level == Level::Good {
            "좌우 균형".into()
        } else if tilt > 0. {
            format!("오른쪽 ↑ {:.0}°", mag)
        } else {
            format!("왼쪽 ↑ {:.0}°", mag)
        };
        (
            ZoneStatus {
                name: "어깨 균형",
                level,
                summary,
                fill,
                signed,
                available: true,
            },
            penalty(mag, lim_s, lim_s * 2.0, 22.),
            tilt,
        )
    } else {
        (
            ZoneStatus {
                name: "어깨 균형",
                level: Level::Unknown,
                summary: "측정 불가".into(),
                fill: 0.,
                signed: 0.,
                available: false,
            },
            0.,
            0.,
        )
    };

    // 3. Trunk / Upper body zone
    let trunk_zone = if pose.trunk.is_some() {
        let (fwd, lat) = if live {
            (pose.change[1].unwrap_or(0.), pose.lean[1].unwrap_or(0.))
        } else {
            let v = pose.trunk.unwrap();
            (
                v.z.atan2(v.y).to_degrees(),
                (-v.x).atan2(v.y).to_degrees(),
            )
        };
        let lim_t = if live { settings.limits[2] } else { 10.0 };
        let lim_b = if live { settings.limits[5] } else { 10.0 };
        let fwd_mag = fwd.abs();
        let lat_mag = lat.abs();
        let use_lat = (lat_mag / lim_b) > (fwd_mag / lim_t);
        let (dom_deg, eff_lim) = if use_lat {
            (lat_mag, lim_b)
        } else {
            (fwd_mag, lim_t)
        };
        let (level, fill) = classify(dom_deg, eff_lim, eff_lim * 1.9);
        let summary = if level == Level::Good {
            "안정적".into()
        } else if use_lat {
            format!(
                "{} {:.0}°",
                if lat > 0. { "오른쪽" } else { "왼쪽" },
                dom_deg
            )
        } else if fwd >= 0. {
            format!("앞으로 {:.0}°", dom_deg)
        } else {
            format!("뒤로 {:.0}°", dom_deg)
        };
        (
            ZoneStatus {
                name: "상체 · 허리",
                level,
                summary,
                fill,
                signed: 0.,
                available: true,
            },
            penalty(dom_deg, eff_lim, eff_lim * 1.9, 36.),
            use_lat,
            fwd,
        )
    } else {
        (
            ZoneStatus {
                name: "상체 · 허리",
                level: Level::Unknown,
                summary: if neck_only {
                    "목만 측정 중".into()
                } else {
                    "골반 미인식".into()
                },
                fill: 0.,
                signed: 0.,
                available: false,
            },
            0.,
            false,
            0.,
        )
    };

    if !has_any {
        return Verdict {
            score: None,
            level: Level::Unknown,
            headline: "상반신을 찾고 있어요".into(),
            advice: "카메라 화면에 귀와 어깨가 보이도록 앉아 주세요".into(),
            zones: [neck_zone.0, shoulder_zone.0, trunk_zone.0],
        };
    }

    let raw_score = (100. - neck_zone.1 - shoulder_zone.1 - trunk_zone.1).clamp(15., 100.);
    let score = raw_score.round() as u8;
    let worst_zone = [neck_zone.0.level, shoulder_zone.0.level, trunk_zone.0.level]
        .into_iter()
        .max_by_key(|l| match l {
            Level::Unknown => 0,
            Level::Good => 1,
            Level::Caution => 2,
            Level::Alert => 3,
        })
        .unwrap_or(Level::Good);

    let level = if worst_zone == Level::Alert || score < 62 {
        Level::Alert
    } else if worst_zone == Level::Caution || score < 84 {
        Level::Caution
    } else {
        Level::Good
    };

    let (headline, advice) = if level == Level::Good {
        (
            "바른 자세예요".to_owned(),
            "지금의 편안한 균형을 그대로 유지해 보세요".to_owned(),
        )
    } else if neck_zone.1 >= trunk_zone.1 && neck_zone.1 >= shoulder_zone.1 {
        match neck_zone.2 {
            0 => (
                "머리가 앞으로 나왔어요".to_owned(),
                "턱을 가볍게 당겨 귀와 어깨를 일직선으로 맞춰 보세요".to_owned(),
            ),
            1 => (
                "고개가 아래로 숙여졌어요".to_owned(),
                "시선을 화면 높이로 천천히 들어 올려 보세요".to_owned(),
            ),
            2 => (
                if neck_zone.3 > 0. {
                    "머리가 오른쪽으로 쏠렸어요".to_owned()
                } else {
                    "머리가 왼쪽으로 쏠렸어요".to_owned()
                },
                "머리 중심을 어깨 가운데로 부드럽게 맞춰 보세요".to_owned(),
            ),
            _ => (
                "목이 뒤로 젖혀졌어요".to_owned(),
                "턱에 힘을 빼고 정면을 편안하게 바라보세요".to_owned(),
            ),
        }
    } else if trunk_zone.1 >= shoulder_zone.1 {
        if trunk_zone.2 {
            (
                "상체가 한쪽으로 기울었어요".to_owned(),
                "양쪽 엉덩이에 체중을 고르게 실어 세워 보세요".to_owned(),
            )
        } else if trunk_zone.3 >= 0. {
            (
                "상체가 앞으로 숙여졌어요".to_owned(),
                "허리를 세우고 등받이에 편하게 기대어 보세요".to_owned(),
            )
        } else {
            (
                "상체가 뒤로 기대어졌어요".to_owned(),
                "상체 중심을 골반 위로 가볍게 세워 보세요".to_owned(),
            )
        }
    } else {
        (
            if shoulder_zone.2 > 0. {
                "오른쪽 어깨가 올라갔어요".to_owned()
            } else {
                "왼쪽 어깨가 올라갔어요".to_owned()
            },
            "양쪽 어깨에 힘을 빼고 수평을 맞춰 보세요".to_owned(),
        )
    };

    Verdict {
        score: Some(score),
        level,
        headline,
        advice,
        zones: [neck_zone.0, shoulder_zone.0, trunk_zone.0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pose::Pose;

    #[test]
    fn vertical_is_good_and_forward_head_is_alert() {
        let all = crate::examples();
        let settings = Settings::default();
        let upright = evaluate(&Pose::make(&all[0].1, None, false, 0.), &settings, false, false);
        assert_eq!(upright.level, Level::Good);
        assert!(upright.score.unwrap() >= 95);

        let forward = evaluate(&Pose::make(&all[1].1, None, false, 0.), &settings, false, false);
        assert_eq!(forward.level, Level::Alert);
        assert!(forward.score.unwrap() <= 60);
        assert!(forward.headline.contains("머리"));

        let lost = evaluate(&Pose::make(&all[7].1, None, false, 0.), &settings, false, false);
        assert_eq!(lost.level, Level::Unknown);
        assert!(lost.score.is_none());
    }
}
