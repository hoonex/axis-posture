use crate::pose::{Number, Pose};
use std::collections::VecDeque;

pub const WINDOW: u64 = 60_000;
const STEP: u64 = 100;

pub fn gap(hz: u64) -> u64 {
    if hz <= 2 {
        750
    } else {
        300
    }
}

// Store only the computed relative pose. Frames, JPEGs and camera packets
// must never enter the review buffer.
pub struct Point {
    pub t: u64,
    pub gap: u64,
    pub pose: Pose,
    pub breaks: [bool; 3],
}
pub fn channels(p: &Pose) -> [Number; 3] {
    [p.pitch, p.change[0], p.change[1]]
}
#[derive(Default)]
pub struct History {
    pub points: VecDeque<Point>,
    pub open: bool,
    selected: Option<u64>,
    last: Option<u64>,
    breaks: [bool; 3],
}
impl History {
    #[allow(dead_code)]
    pub fn push(&mut self, t: u64, pose: Pose) {
        self.push_at(t, pose, 10);
    }
    pub fn push_at(&mut self, t: u64, pose: Pose, hz: u64) {
        if self.last.is_some_and(|last| last >= t) {
            return;
        }
        self.last = Some(t);
        while self.points.front().is_some_and(|a| t - a.t > WINDOW) {
            self.points.pop_front();
        }
        if self.selected.is_some_and(|s| t - s > WINDOW) {
            self.resume();
        }
        for (i, value) in channels(&pose).iter().enumerate() {
            self.breaks[i] |= value.is_none();
        }
        let g = gap(hz);
        if let Some(prev) = self.points.back() {
            if t - prev.t < STEP {
                return;
            }
            if t - prev.t > prev.gap.max(g) {
                self.breaks = [true; 3]
            }
        }
        self.points.push_back(Point {
            t,
            gap: g,
            pose,
            breaks: std::mem::take(&mut self.breaks),
        });
    }
    pub fn end(&self) -> u64 {
        self.last.unwrap_or(0)
    }
    pub fn span(&self) -> u64 {
        // Give short recordings enough space to pick an individual movement.
        let duration = self.points.front().map_or(0, |p| self.end() - p.t);
        match duration {
            0..=10_000 => 10_000,
            10_001..=30_000 => 30_000,
            _ => WINDOW,
        }
    }
    pub fn select(&mut self, ms_ago: u64) {
        self.resume();
        if !self.open || ms_ago > self.end() {
            return;
        }
        let t = self.end() - ms_ago;
        if let Some(p) = self.points.iter().min_by_key(|p| p.t.abs_diff(t)) {
            // An empty part of the graph must not jump to a distant pose.
            if p.t.abs_diff(t) <= p.gap / 2 {
                self.selected = Some(p.t);
            }
        }
    }
    pub fn chosen(&self) -> Option<&Point> {
        let t = self.selected?;
        self.points.iter().find(|a| a.t == t)
    }
    pub fn resume(&mut self) {
        self.selected = None
    }
    pub fn toggle(&mut self) {
        self.resume();
        self.open = !self.open
    }
}
