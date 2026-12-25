use super::*;
use crate::history::channels;

impl App {
    pub(super) fn review(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let theme = th();
        let x = b.left();
        let y = b.top();
        let history = &mut self.feed.history;
        let end = history.end();
        let span = history.span();
        let count = if self.feed.cal.only { 2 } else { 3 };
        let gap = if b.height() < 600. { 9. } else { 14. };
        let height = ((b.height() - 143. + gap) / count as f32 - gap).min(205.);
        let card_r = |i: usize| area(x, y + 78. + i as f32 * (height + gap), b.width(), height);
        let plot = |i| {
            let c = card_r(i);
            area(x + 17., c.top() + 39., b.width() - 34., height - 68.)
        };
        // Pick against the same time axis on all three charts before drawing any.
        let mut cursor = None;
        for i in 0..count {
            let rect = plot(i);
            let hit = ui
                .interact(
                    rect.expand(5.),
                    Id::new(("graph", i)),
                    Sense::click_and_drag(),
                )
                .on_hover_cursor(CursorIcon::Crosshair);
            if hit.hovered() || hit.dragged() {
                if let Some(at) = ui.input(|i| i.pointer.latest_pos()) {
                    let u = ((at.x - rect.left()) / rect.width()).clamp(0., 1.);
                    cursor = Some(rect.left() + u * rect.width());
                    if hit.clicked() || hit.is_pointer_button_down_on() {
                        history.select(((1. - u) * span as f32).round() as u64);
                    }
                }
            }
        }
        let selected = history.chosen().is_some();
        label(&p, x, y + 16., format!("최근 {}초", span / 1000), 17., theme.ink);
        if btn(
            ui,
            "resume",
            area(b.right() - 112., y, 112., 33.),
            if selected {
                "실시간 복귀"
            } else {
                "실시간"
            },
            selected,
            selected,
            13.,
        ) {
            history.resume();
        }
        let history = &self.feed.history;
        let selected = history.chosen();
        let age = |t: u64| (end - t) as f32 / 1000.;
        let caption = selected.map_or_else(
            || "기준 자세에서 달라진 각도".to_owned(),
            |a| format!("{:.1}초 전  ·  카메라 측정 중", age(a.t)),
        );
        text(
            &p,
            pos2(x, y + 53.),
            L,
            caption,
            13.,
            if selected.is_some() { theme.blue } else { theme.dim },
            true,
        );
        let current = self.feed.current(true);
        let values = channels(&current);
        // Use one vertical scale so the same angular change has the same height.
        let bound = history
            .points
            .iter()
            .flat_map(|p| channels(&p.pose))
            .chain(values)
            .flatten()
            .map(f32::abs)
            .fold(10_f32, f32::max);
        let bound = (bound / 10.).ceil() * 10.;
        for (i, (title, col)) in [
            ("고개 각도", theme.blue),
            ("목 앞뒤", theme.teal),
            ("몸통 앞뒤", theme.warm),
        ]
        .into_iter()
        .take(count)
        .enumerate()
        {
            let c = card_r(i);
            let a = plot(i);
            let at = |t| a.right() - (end - t) as f32 * a.width() / span as f32;
            let point = |t, v: f32| pos2(at(t), a.center().y - a.height() * 0.48 * v / bound);
            card(&p, c, 16.);
            dot(&p, pos2(x + 18., c.top() + 20.), 4., col);
            label(&p, x + 29., c.top() + 20., title, 13., theme.ink);
            let (plus, minus) = if i == 0 {
                ("들기", "숙임")
            } else {
                ("앞", "뒤")
            };
            text(
                &p,
                pos2(c.right() - 15., c.top() + 20.),
                R,
                panel::signed(values[i], plus, minus),
                15.,
                col,
                true,
            );
            for j in 0..=4 {
                let u = a.left() + a.width() * j as f32 / 4.;
                line(&p, pos2(u, a.top()), pos2(u, a.bottom()), 1., theme.divider);
            }
            line(
                &p,
                a.left_center(),
                a.right_center(),
                1.2,
                if theme.dark { theme.mute } else { rgb(0xb8cbc7) },
            );
            let mut path = Vec::new();
            let flush = |path: &mut Vec<Pos2>| {
                if path.len() == 1 {
                    dot(&p, path[0], 1.6, col)
                }
                if path.len() > 1 {
                    stroke(&p, std::mem::take(path), 2., col)
                }
                path.clear();
            };
            let mut any = false;
            for entry in &history.points {
                let value = channels(&entry.pose)[i];
                if entry.breaks[i] || value.is_none() {
                    flush(&mut path)
                }
                if let Some(v) = value {
                    path.push(point(entry.t, v));
                    any = true
                }
            }
            flush(&mut path);
            if !any {
                fill(&p, box_at(a.center(), 135., 24.), 9., theme.card);
                text(&p, a.center(), C, "인식된 값 없음", 12., theme.dim, false);
            }
            if let Some(u) = cursor {
                line(&p, pos2(u, a.top()), pos2(u, a.bottom()), 1., theme.dim)
            }
            let t = selected.map_or(end, |a| a.t);
            if selected.is_some() {
                line(&p, pos2(at(t), a.top()), pos2(at(t), a.bottom()), 1.4, col)
            }
            if let Some(v) = values[i] {
                let pos = point(t, v.clamp(-bound, bound));
                dot(&p, pos, 5.5, theme.card);
                dot(&p, pos, 3.8, col)
            }
            let low = c.bottom() - 15.;
            text(
                &p,
                pos2(a.left(), low),
                L,
                format!("{}초 전", span / 1000),
                11.,
                theme.dim,
                false,
            );
            text(
                &p,
                pos2(a.center().x, low),
                C,
                format!("±{bound:.0}°"),
                11.,
                theme.dim,
                false,
            );
            text(&p, pos2(a.right(), low), R, "지금", 11., theme.dim, false);
        }
        let y = card_r(count - 1).bottom();
        text(
            &p,
            pos2(x, y + 21.),
            L,
            "그래프를 눌러 당시 자세를 확인하세요",
            12.,
            theme.ink,
            true,
        );
        text(
            &p,
            pos2(x, y + 43.),
            L,
            "중지하거나 다시 보정하면 기록이 지워집니다",
            11.5,
            theme.dim,
            false,
        );
    }
}
