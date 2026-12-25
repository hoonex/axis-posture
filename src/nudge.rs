//! Sustained vs. momentary posture deviation engine for Axis 3D Nudge.
//!
//! Distinguishes brief movements (e.g., glancing at keyboard) from sustained posture drift:
//! - Accumulates same-direction deviation within a rolling 35s window.
//! - Triggers a 3D Nudge once 30s of sustained deviation has accumulated.
//! - Ignores brief <3s returns or <1s occlusion without resetting; >=3s back in range,
//!   >=1s occlusion, or switching sides resets the counter.
//! - Automatically completes when posture returns within 60% of the threshold for 3s.
use crate::{
    history::gap,
    pose::Pose,
    store::{now_unix, SessionRecord, Settings},
};
use std::collections::VecDeque;

pub const WINDOW_MS: u64 = 35_000;
pub const HOLD_MS: u64 = 30_000;
pub const RETURN_MS: u64 = 3_000;
pub const OCCLUSION_RESET_MS: u64 = 1_000;
pub const TIMEOUT_MS: u64 = 15_000;
pub const COOLDOWN_MS: u64 = 300_000;
pub const GLOBAL_COOLDOWN_MS: u64 = 60_000;
pub const SNOOZE_MS: u64 = 600_000;
pub const RECOVER_RATIO: f32 = 0.6;

pub const HEADLINES: [&str; 7] = [
    "머리가 앞으로 나왔어요",
    "고개가 아래로 숙여졌어요",
    "몸통이 앞으로 기울었어요",
    "양쪽 어깨 높이가 달라졌어요",
    "머리가 한쪽으로 쏠렸어요",
    "몸통이 한쪽으로 쏠렸어요",
    "머리가 옆으로 기울었어요",
];

pub const HINTS: [&str; 7] = [
    "턱을 가볍게 당겨 보세요",
    "시선을 천천히 들어 보세요",
    "등받이에 편하게 기대 보세요",
    "양쪽 어깨에 힘을 빼 보세요",
    "머리를 가운데로 옮겨 보세요",
    "상체 중심을 천천히 맞춰 보세요",
    "고개를 천천히 바로 세워 보세요",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NudgeEnd {
    Recovered,
    Expired,
    Dismissed,
    Snoozed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActiveNudge {
    pub channel: usize,
    pub start_ms: u64,
    pub back_ms: u64,
    pub preview: bool,
}

#[derive(Default, Clone, Debug)]
struct ChannelTracker {
    spans: VecDeque<(u64, u64)>,
    dir: i8,
    calm_ms: u64,
    lost_ms: u64,
    cooldown_until: u64,
    in_episode: bool,
}

impl ChannelTracker {
    fn reset(&mut self) {
        self.spans.clear();
        self.dir = 0;
        self.calm_ms = 0;
        self.lost_ms = 0;
        self.in_episode = false;
    }

    fn trim(&mut self, now: u64) {
        let cutoff = now.saturating_sub(WINDOW_MS);
        while let Some(&mut (ref mut a, b)) = self.spans.front_mut() {
            if b <= cutoff {
                self.spans.pop_front();
            } else {
                if *a < cutoff {
                    *a = cutoff;
                }
                break;
            }
        }
    }

    fn accumulated(&self) -> u64 {
        self.spans.iter().map(|(a, b)| b.saturating_sub(*a)).sum()
    }
}

/// Signed deviation magnitude & direction for each of the 7 channels:
/// 0=머리 전방 (+), 1=고개 숙임 (-pitch), 2=몸통 전방 (+),
/// 3..=6=좌우 양방향 (±).
pub fn channel_excess(i: usize, val: f32) -> (f32, i8) {
    match i {
        1 => ((-val).max(0.), if val < 0. { -1 } else { 0 }),
        3..=6 => (val.abs(), if val > 0. { 1 } else if val < 0. { -1 } else { 0 }),
        _ => (val.max(0.), if val > 0. { 1 } else { 0 }),
    }
}

pub struct Monitor {
    channels: [ChannelTracker; 7],
    pub active: Option<ActiveNudge>,
    pub last_end: Option<(NudgeEnd, usize, u64)>,
    pub last_pose: Option<Pose>,
    pub last_t: Option<u64>,
    pub start_t: Option<u64>,
    pub started_unix: u64,
    pub steady_since: Option<u64>,
    snooze_until: u64,
    global_cooldown_until: u64,
    pub record: SessionRecord,
}

impl Default for Monitor {
    fn default() -> Self {
        Self {
            channels: Default::default(),
            active: None,
            last_end: None,
            last_pose: None,
            last_t: None,
            start_t: None,
            started_unix: 0,
            steady_since: None,
            snooze_until: 0,
            global_cooldown_until: 0,
            record: SessionRecord::default(),
        }
    }
}

impl Monitor {
    pub fn reset(&mut self, side: bool, neck_only: bool) {
        *self = Self::default();
        self.started_unix = now_unix();
        self.record.started_unix = self.started_unix;
        self.record.side = side;
        self.record.neck_only = neck_only;
    }

    /// Trigger a live 3D Nudge preview (for demos & testing without waiting 30s).
    pub fn trigger_preview(&mut self, pose: Pose, channel: usize) {
        let now = self.last_t.unwrap_or(0);
        self.last_pose = Some(pose);
        self.last_end = None;
        self.active = Some(ActiveNudge {
            channel: channel.min(6),
            start_ms: now,
            back_ms: 0,
            preview: true,
        });
    }

    pub fn dismiss(&mut self, snooze: bool) {
        let Some(active) = self.active.take() else {
            return;
        };
        let now = self.last_t.unwrap_or(active.start_ms);
        if !active.preview {
            if snooze {
                self.snooze_until = now.saturating_add(SNOOZE_MS);
                self.record.nudges_snoozed += 1;
                self.last_end = Some((NudgeEnd::Snoozed, active.channel, now));
            } else {
                self.channels[active.channel].cooldown_until = now.saturating_add(COOLDOWN_MS);
                self.global_cooldown_until = now.saturating_add(GLOBAL_COOLDOWN_MS);
                self.record.nudges_dismissed += 1;
                self.last_end = Some((NudgeEnd::Dismissed, active.channel, now));
            }
            for ch in &mut self.channels {
                ch.reset();
            }
        } else {
            self.last_end = None;
        }
    }

    /// True if posture has been calm inside thresholds for >= 6 seconds (for Auto 2–10Hz mode).
    pub fn is_steady(&self) -> bool {
        self.active.is_none()
            && self
                .steady_since
                .zip(self.last_t)
                .is_some_and(|(s, now)| now.saturating_sub(s) >= 6_000)
    }

    /// Return the most urgent channel (active nudge or highest accumulated deviation).
    pub fn highlight(&self, settings: &Settings) -> Option<(usize, u64)> {
        if let Some(a) = self.active {
            return Some((a.channel, HOLD_MS));
        }
        (0..7)
            .filter(|&i| settings.enabled[i])
            .filter_map(|i| {
                let acc = self.channels[i].accumulated();
                (acc > 0).then_some((i, acc))
            })
            .max_by_key(|&(_, acc)| acc)
    }

    /// Return the highest sustained-deviation channel and its 0..=1 progress toward `HOLD_MS`.
    pub fn max_sustained(&self, settings: &Settings) -> Option<(usize, f32)> {
        self.highlight(settings)
            .map(|(ch, ms)| (ch, (ms as f32 / HOLD_MS as f32).clamp(0., 1.)))
    }

    pub fn is_snoozed(&self) -> bool {
        self.last_t.is_some_and(|t| t < self.snooze_until)
    }

    pub fn snooze_remaining_secs(&self) -> u64 {
        self.last_t
            .map_or(0, |t| self.snooze_until.saturating_sub(t) / 1000)
    }

    pub fn push(&mut self, t: u64, pose: &Pose, settings: &Settings, hz: u64) {
        if self.start_t.is_none() {
            self.start_t = Some(t);
            if self.started_unix == 0 {
                self.started_unix = now_unix();
                self.record.started_unix = self.started_unix;
            }
        }
        let prev_t = self.last_t;
        if prev_t.is_some_and(|p| t <= p) {
            return;
        }
        self.last_t = Some(t);
        self.last_pose = Some(pose.clone());
        self.record.duration_ms = t.saturating_sub(self.start_t.unwrap_or(t));

        let dt = prev_t.map_or(0, |p| t.saturating_sub(p));
        let max_gap = gap(hz).max(1_000);
        if dt == 0 || dt > max_gap {
            // Stream gap >= 1s resets transient trackers cleanly.
            for ch in &mut self.channels {
                ch.reset();
            }
            self.steady_since = None;
            return;
        }

        let signals = pose.signals();
        let any_valid = signals.iter().any(|v| v.is_some());
        if any_valid {
            self.record.observed_ms += dt;
        }

        let mut any_over = false;
        let muted = settings.nudge_mode == 2 || t < self.snooze_until;

        for i in 0..7 {
            let ch = &mut self.channels[i];
            ch.trim(t);
            let Some(raw) = signals[i] else {
                ch.lost_ms += dt;
                if ch.lost_ms >= OCCLUSION_RESET_MS {
                    ch.reset();
                }
                continue;
            };
            ch.lost_ms = 0;
            self.record.valid_ms[i] += dt;
            let (mag, dir) = channel_excess(i, raw);
            if mag > self.record.peak_deg[i] {
                self.record.peak_deg[i] = mag;
            }

            if !settings.enabled[i] {
                ch.reset();
                continue;
            }

            let limit = settings.limits[i];
            if mag >= limit && dir != 0 {
                any_over = true;
                self.record.over_ms[i] += dt;
                if ch.dir != 0 && ch.dir != dir {
                    ch.reset();
                }
                ch.dir = dir;
                ch.calm_ms = 0;
                let start = t.saturating_sub(dt);
                if let Some(last) = ch.spans.back_mut() {
                    if last.1 == start {
                        last.1 = t;
                    } else {
                        ch.spans.push_back((start, t));
                    }
                } else {
                    ch.spans.push_back((start, t));
                }
                ch.trim(t);
                if ch.accumulated() >= HOLD_MS && !ch.in_episode {
                    ch.in_episode = true;
                    self.record.episodes[i] += 1;
                }
            } else {
                ch.calm_ms += dt;
                if ch.calm_ms >= RETURN_MS {
                    ch.reset();
                }
            }
        }

        if any_over || !any_valid {
            self.steady_since = None;
        } else if self.steady_since.is_none() {
            self.steady_since = Some(t);
        }

        // Update active nudge lifecycle (skip timers for manual preview).
        if let Some(mut active) = self.active {
            if !active.preview {
                if muted {
                    self.active = None;
                    return;
                }
                let i = active.channel;
                if let Some(raw) = signals[i] {
                    let (mag, _) = channel_excess(i, raw);
                    if mag <= settings.limits[i] * RECOVER_RATIO {
                        active.back_ms += dt;
                        if active.back_ms >= RETURN_MS {
                            self.active = None;
                            self.record.nudges_recovered += 1;
                            self.record.recovery_ms_total += t.saturating_sub(active.start_ms);
                            self.channels[i].cooldown_until = t.saturating_add(COOLDOWN_MS);
                            self.global_cooldown_until = t.saturating_add(GLOBAL_COOLDOWN_MS);
                            self.channels[i].reset();
                            self.last_end = Some((NudgeEnd::Recovered, i, t));
                            return;
                        }
                    } else {
                        active.back_ms = 0;
                    }
                }
                if t.saturating_sub(active.start_ms) >= TIMEOUT_MS {
                    self.active = None;
                    self.channels[i].cooldown_until = t.saturating_add(COOLDOWN_MS);
                    self.global_cooldown_until = t.saturating_add(GLOBAL_COOLDOWN_MS);
                    self.channels[i].reset();
                    self.last_end = Some((NudgeEnd::Expired, i, t));
                } else {
                    self.active = Some(active);
                }
            }
            return;
        }

        if muted || t < self.global_cooldown_until {
            return;
        }

        // Trigger a new 3D Nudge for the channel with highest sustained deviation >= HOLD_MS.
        let candidate = (0..7)
            .filter(|&i| {
                settings.enabled[i]
                    && t >= self.channels[i].cooldown_until
                    && self.channels[i].accumulated() >= HOLD_MS
            })
            .max_by_key(|&i| self.channels[i].accumulated());

        if let Some(i) = candidate {
            self.record.nudges_shown += 1;
            self.last_end = None;
            self.active = Some(ActiveNudge {
                channel: i,
                start_ms: t,
                back_ms: 0,
                preview: false,
            });
        }
    }

    pub fn finalize(&self, next_id: u64) -> Option<SessionRecord> {
        if self.record.observed_ms < 5_000 {
            return None;
        }
        let mut r = self.record.clone();
        r.id = next_id;
        Some(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3 as V;

    fn sample_pose(neck_fwd: f32) -> Pose {
        Pose {
            neck: Some(V::Y * 0.2),
            trunk: Some(V::Y * 0.5),
            change: [Some(neck_fwd), Some(0.), None],
            ..Default::default()
        }
    }

    #[test]
    fn ignores_brief_movement_triggers_on_30s_sustained_and_recovers() {
        let mut mon = Monitor::default();
        let settings = Settings::default();
        // 10s brief forward movement -> no nudge
        for i in 0..=100 {
            mon.push(i * 100, &sample_pose(12.0), &settings, 10);
        }
        assert!(mon.active.is_none());
        // 3s return resets counter
        for i in 101..=135 {
            mon.push(i * 100, &sample_pose(0.0), &settings, 10);
        }
        assert!(mon.highlight(&settings).is_none());
        // 30s sustained deviation triggers nudge
        for i in 136..=440 {
            mon.push(i * 100, &sample_pose(12.0), &settings, 10);
        }
        assert_eq!(mon.active.map(|a| a.channel), Some(0));
        assert_eq!(mon.record.nudges_shown, 1);
        // 3s back within 60% of 6.0° (<=3.6°) completes recovery
        for i in 441..=475 {
            mon.push(i * 100, &sample_pose(1.5), &settings, 10);
        }
        assert!(mon.active.is_none());
        assert_eq!(mon.record.nudges_recovered, 1);
        assert!(matches!(mon.last_end, Some((NudgeEnd::Recovered, 0, _))));
    }

    #[test]
    fn direction_flip_resets_lateral_accumulation() {
        let mut mon = Monitor::default();
        let settings = Settings::default();
        let lean = |deg: f32| Pose {
            neck: Some(V::Y * 0.2),
            trunk: Some(V::Y * 0.5),
            lean: [Some(deg), Some(0.)],
            ..Default::default()
        };
        for i in 0..=200 {
            mon.push(i * 100, &lean(8.0), &settings, 10);
        }
        assert!(mon.highlight(&settings).is_some_and(|(ch, acc)| ch == 4 && acc >= 19_000));
        // Switch side -> resets instead of continuing toward 30s
        mon.push(20_100, &lean(-8.0), &settings, 10);
        assert!(mon.highlight(&settings).is_some_and(|(ch, acc)| ch == 4 && acc <= 200));
    }
}
