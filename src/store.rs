//! Pure-Rust local settings, opt-in session storage, and UTF-8 BOM CSV export.
//! Camera images and landmark coordinates are never stored on disk.
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

pub const PRESET_RELAXED: [f32; 7] = [10.0, 12.0, 10.0, 6.5, 8.0, 8.0, 9.0];
pub const DEFAULT_LIMITS: [f32; 7] = [6.0, 7.5, 6.0, 4.0, 5.0, 5.0, 6.0];
pub const PRESET_STRICT: [f32; 7] = [4.5, 5.5, 4.5, 3.0, 4.0, 4.0, 4.5];

pub const AXIS_NAMES: [&str; 7] = [
    "머리 전방",
    "고개 숙임",
    "몸통 전방",
    "어깨 높이 차이",
    "머리 좌우 쏠림",
    "몸통 좌우 쏠림",
    "머리 옆 기울임",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub onboarding_done: bool,
    pub mirror: bool,
    pub show_outline: bool,
    pub quiet_motion: bool,
    pub dark_mode: bool,
    /// Keep camera posture tracking + 3D Nudge running in the system tray when minimized or closed.
    pub background_run: bool,
    /// 0 = 3D 넛지, 1 = 간단 알림, 2 = 알림 끄기
    pub nudge_mode: u8,
    /// 0 = 일반 10Hz, 1 = 절약 2Hz, 2 = 정밀 30Hz, 3 = 자동 2–10Hz
    pub speed_mode: u8,
    /// 0 = 오른쪽 아래, 1 = 왼쪽 아래, 2 = 오른쪽 위(기본), 3 = 왼쪽 위
    pub corner: u8,
    pub limits: [f32; 7],
    pub enabled: [bool; 7],
    pub save_sessions: bool,
    pub retention_days: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            onboarding_done: false,
            mirror: false,
            show_outline: true,
            quiet_motion: false,
            dark_mode: false,
            background_run: true,
            nudge_mode: 0,
            speed_mode: 3,
            corner: 2,
            limits: DEFAULT_LIMITS,
            enabled: [true; 7],
            save_sessions: false,
            retention_days: 30,
        }
    }
}

impl Settings {
    pub fn sanitize(&mut self) {
        self.nudge_mode = self.nudge_mode.min(2);
        self.speed_mode = self.speed_mode.min(3);
        self.corner = self.corner.min(3);
        self.retention_days = self.retention_days.clamp(1, 365);
        for v in &mut self.limits {
            *v = v.clamp(3.0, 35.0);
        }
    }

    /// 0 = 부드럽게, 1 = 보통(추천), 2 = 꼼꼼하게, 3 = 직접 설정
    pub fn sensitivity_preset(&self) -> usize {
        let eq = |p: &[f32; 7]| {
            self.enabled.iter().all(|&e| e)
                && self
                    .limits
                    .iter()
                    .zip(p.iter())
                    .all(|(a, b)| (a - b).abs() < 0.25)
        };
        if eq(&PRESET_RELAXED) {
            0
        } else if eq(&DEFAULT_LIMITS) {
            1
        } else if eq(&PRESET_STRICT) {
            2
        } else {
            3
        }
    }

    pub fn apply_sensitivity_preset(&mut self, preset: usize) {
        self.limits = match preset {
            0 => PRESET_RELAXED,
            2 => PRESET_STRICT,
            _ => DEFAULT_LIMITS,
        };
        self.enabled = [true; 7];
    }

    pub fn corner_label(corner: u8) -> &'static str {
        match corner {
            0 => "오른쪽 아래",
            1 => "왼쪽 아래",
            2 => "오른쪽 위",
            _ => "왼쪽 위",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionRecord {
    pub id: u64,
    pub started_unix: u64,
    pub duration_ms: u64,
    pub observed_ms: u64,
    pub side: bool,
    pub neck_only: bool,
    pub valid_ms: [u64; 7],
    pub over_ms: [u64; 7],
    pub peak_deg: [f32; 7],
    pub episodes: [u32; 7],
    pub nudges_shown: u32,
    pub nudges_recovered: u32,
    pub nudges_dismissed: u32,
    pub nudges_snoozed: u32,
    pub recovery_ms_total: u64,
}

impl SessionRecord {
    pub fn over_ratio(&self, i: usize) -> Option<f32> {
        (self.valid_ms[i] > 0).then(|| (self.over_ms[i] as f32 / self.valid_ms[i] as f32).clamp(0., 1.))
    }

    #[allow(dead_code)]
    pub fn worst_channel(&self) -> Option<usize> {
        (0..7)
            .filter(|&i| self.over_ms[i] > 0)
            .max_by_key(|&i| self.over_ms[i])
    }

    #[allow(dead_code)]
    pub fn recovery_rate(&self) -> Option<f32> {
        let total = self.nudges_shown;
        (total > 0).then(|| (self.nudges_recovered as f32 / total as f32).clamp(0., 1.))
    }
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub fn data_dir() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA").map(|v| PathBuf::from(v).join("Axis"))
}

pub fn load_settings() -> Settings {
    let Some(dir) = data_dir() else {
        return Settings::default();
    };
    let Ok(bytes) = fs::read(dir.join("settings.json")) else {
        return Settings::default();
    };
    let mut s: Settings = serde_json::from_slice(&bytes).unwrap_or_default();
    s.sanitize();
    s
}

pub fn save_settings(s: &Settings) -> bool {
    let Some(dir) = data_dir() else {
        return false;
    };
    let Ok(json) = serde_json::to_vec_pretty(s) else {
        return false;
    };
    fs::create_dir_all(&dir)
        .and_then(|_| fs::write(dir.join("settings.json"), json))
        .is_ok()
}

pub fn load_sessions(retention_days: u32) -> Vec<SessionRecord> {
    let Some(dir) = data_dir() else {
        return Vec::new();
    };
    let Ok(bytes) = fs::read(dir.join("sessions.json")) else {
        return Vec::new();
    };
    let mut list: Vec<SessionRecord> = serde_json::from_slice(&bytes).unwrap_or_default();
    let cutoff = now_unix().saturating_sub(retention_days as u64 * 86_400);
    let before = list.len();
    list.retain(|r| r.started_unix == 0 || r.started_unix >= cutoff);
    if list.len() != before {
        let _ = save_sessions(&list);
    }
    list
}

pub fn save_sessions(list: &[SessionRecord]) -> bool {
    let Some(dir) = data_dir() else {
        return false;
    };
    let Ok(json) = serde_json::to_vec_pretty(list) else {
        return false;
    };
    fs::create_dir_all(&dir)
        .and_then(|_| fs::write(dir.join("sessions.json"), json))
        .is_ok()
}

pub fn format_csv(records: &[SessionRecord]) -> String {
    let mut out = String::from("\u{FEFF}");
    out.push_str(
        "세션ID,시작시각(Unix초),모드,측정시간(초),관측시간(초),알림표시,복귀완료,닫기,미루기",
    );
    for name in AXIS_NAMES {
        out.push_str(&format!(",{name}_이탈률(%),{name}_최대각도(deg)"));
    }
    out.push('\n');
    for r in records {
        let mode = if r.side {
            "측면 2D"
        } else if r.neck_only {
            "목만 측정"
        } else {
            "정면·사선 3D"
        };
        out.push_str(&format!(
            "{},{},{},{:.1},{:.1},{},{},{},{}",
            r.id,
            r.started_unix,
            mode,
            r.duration_ms as f64 / 1000.,
            r.observed_ms as f64 / 1000.,
            r.nudges_shown,
            r.nudges_recovered,
            r.nudges_dismissed,
            r.nudges_snoozed,
        ));
        for i in 0..7 {
            let pct = r
                .over_ratio(i)
                .map_or(String::new(), |v| format!("{:.1}", v * 100.));
            let pk = if r.valid_ms[i] > 0 {
                format!("{:.1}", r.peak_deg[i])
            } else {
                String::new()
            };
            out.push_str(&format!(",{pct},{pk}"));
        }
        out.push('\n');
    }
    out
}

pub fn export_csv(records: &[SessionRecord]) -> Result<PathBuf, String> {
    let dir = data_dir().ok_or_else(|| "LOCALAPPDATA 경로를 찾을 수 없습니다.".to_owned())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("axis-report.csv");
    fs::write(&path, format_csv(records).as_bytes()).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn format_duration(ms: u64) -> String {
    let secs = ms / 1000;
    if secs >= 3600 {
        format!("{}시간 {}분", secs / 3600, (secs % 3600) / 60)
    } else if secs >= 60 {
        format!("{}분 {}초", secs / 60, secs % 60)
    } else {
        format!("{secs}초")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_sensitivity_presets_roundtrip() {
        let mut s = Settings::default();
        assert_eq!(s.corner, 2); // Top-right default
        assert_eq!(s.speed_mode, 3); // Smart Auto default
        assert!(s.background_run);
        assert_eq!(s.sensitivity_preset(), 1); // 보통 (추천)

        s.apply_sensitivity_preset(0);
        assert_eq!(s.sensitivity_preset(), 0);
        assert!(s.limits[0] > DEFAULT_LIMITS[0]);

        s.apply_sensitivity_preset(2);
        assert_eq!(s.sensitivity_preset(), 2);
        assert!(s.limits[0] < DEFAULT_LIMITS[0]);

        s.limits[0] = 18.0;
        assert_eq!(s.sensitivity_preset(), 3); // Custom
    }

    #[test]
    fn settings_sanitize_bounds_and_csv_format() {
        let mut s = Settings {
            nudge_mode: 9,
            speed_mode: 9,
            corner: 9,
            retention_days: 0,
            limits: [0.5, 99.0, 6.0, 4.0, 5.0, 5.0, 6.0],
            ..Default::default()
        };
        s.sanitize();
        assert_eq!(s.nudge_mode, 2);
        assert_eq!(s.speed_mode, 3);
        assert_eq!(s.corner, 3);
        assert_eq!(s.retention_days, 1);
        assert_eq!(s.limits[0], 3.0);
        assert_eq!(s.limits[1], 35.0);

        let rec = SessionRecord {
            id: 1,
            started_unix: 1_700_000_000,
            duration_ms: 120_000,
            observed_ms: 115_000,
            valid_ms: [100_000, 100_000, 0, 0, 0, 0, 0],
            over_ms: [25_000, 0, 0, 0, 0, 0, 0],
            peak_deg: [12.4, 3.1, 0., 0., 0., 0., 0.],
            nudges_shown: 2,
            nudges_recovered: 1,
            ..Default::default()
        };
        let csv = format_csv(&[rec]);
        assert!(csv.starts_with('\u{FEFF}'));
        assert!(csv.contains("머리 전방_이탈률(%)"));
        assert!(csv.contains(",25.0,12.4,"));
    }
}
