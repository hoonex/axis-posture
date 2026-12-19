use super::*;
use crate::pose::num;
use serde_json::Value;
fn row(p: &Painter, b: Rect, l: &str, v: impl ToString, c: Color32) {
    text(p, b.left_center(), L, l, 13., DIM, false);
    text(p, b.right_center(), R, v, 13., c, true);
}
pub(super) fn signed(v: Number, plus: &str, minus: &str) -> String {
    v.map_or_else(
        || "—".into(),
        |x| {
            format!(
                "{} {:.1}°",
                if x.abs() < 0.05 {
                    ""
                } else if x > 0. {
                    plus
                } else {
                    minus
                },
                x.abs()
            )
        },
    )
}
fn size_cm(v: Number) -> String {
    v.map_or("—".into(), |x| format!("{:.1} cm", x / 10.))
}
pub(super) fn compare_metrics(ui: &Ui, b: Rect, base: &Pose, pose: &Pose) {
    let p = ui.painter();
    let x = b.left();
    let y = b.top();
    let w = b.width();
    let tight = b.height() < 540.;
    let step = ((b.height() - 141.) / 5.).clamp(55., 99.);
    label(p, x, y + 16., "자세 비교", 17., INK);
    text(p, pos2(b.right(), y + 16.), R, "합성 예시", 12., DIM, false);
    for (i, title) in ["왼쪽 고정", "오른쪽 선택", "차이"].iter().enumerate() {
        let c = pos2(x + w * (i as f32 + 0.5) / 3., y + 56.);
        fill(
            p,
            box_at(c, w / 3. - 4., 28.),
            9.,
            if i == 1 { TEAL } else { CLOUD },
        );
        text(p, c, C, title, 12., if i == 1 { WHITE } else { DIM }, true);
    }
    let a = base.angles();
    let d = pose.angles();
    for (i, (title, v, u)) in [
        ("어깨–귀 각도", a[0], d[0]),
        ("몸통 각도", a[1], d[1]),
        ("두 선의 사이각", a[2], d[2]),
        ("고개 각도", base.pitch, pose.pitch),
        ("어깨 기울기", base.tilt, pose.tilt),
    ]
    .into_iter()
    .enumerate()
    {
        let cy = y + 77. + step * i as f32;
        label(
            p,
            x + 4.,
            cy + step * 0.26,
            title,
            if tight { 12. } else { 14. },
            DIM,
        );
        let diff = v.zip(u).map(|(a, b)| b - a);
        for (j, num) in [v, u, diff].into_iter().enumerate() {
            let s = match num {
                None => "—".into(),
                Some(n) if n.abs() < 0.05 => "0.0°".into(),
                Some(n) if j == 2 || i >= 3 => format!("{n:+.1}°"),
                Some(n) => format!("{n:.1}°"),
            };
            text(
                p,
                pos2(x + w * (j as f32 + 0.5) / 3., cy + step * 0.68),
                C,
                s,
                (w * 0.057).clamp(14., 20.),
                [DIM, TEAL, INK][j],
                j > 0,
            );
        }
        line(
            p,
            pos2(x, cy + step),
            pos2(x + w, cy + step),
            1.,
            rgb(0xdbe5e1),
        );
    }
    let y = y + 77. + step * 5.;
    for (i, t) in [
        "아래 예시를 누르면 오른쪽 자세가 바뀝니다.",
        "차이는 오른쪽에서 왼쪽을 뺀 값입니다.",
    ]
    .iter()
    .enumerate()
    {
        text(p, pos2(x, y + 19. + 20. * i as f32), L, t, 11.5, DIM, false)
    }
}
impl App {
    pub(super) fn guide(&self, ui: &mut Ui, b: Rect) {
        let f = &self.feed;
        let p = ui.painter();
        let x = b.left();
        let y = b.top();
        let step = match f.cal.stage {
            Stage::Frame if !f.running => 0,
            Stage::Frame => 1,
            Stage::Still => 2,
            _ => 3,
        };
        let stride = ((b.height() - 268.) / 4.).clamp(49., 76.);
        label(p, x, y + 16., "측정 준비", 17., INK);
        text(
            p,
            pos2(b.right(), y + 16.),
            R,
            format!("{} / 4", step + 1),
            13.,
            TEAL,
            true,
        );
        let motion = if let Stage::Nod(i) = f.cal.stage {
            [
                "살짝 숙이기",
                "정면으로 돌아오기",
                "살짝 들기",
                "처음 자세로 돌아오기",
            ][i]
        } else {
            "숙이기와 들기 · 선택 사항"
        };
        for (i, (title, desc)) in [
            ("카메라 연결", "장치와 촬영 방향 선택"),
            (
                "구도 확인",
                if f.side {
                    "옆에서 어깨와 골반 확인"
                } else {
                    "귀와 어깨, 골반 확인"
                },
            ),
            (
                "기준 자세",
                if f.cal.only {
                    "목만 측정 · 잠시 멈추기"
                } else {
                    "편하게 앉아 잠시 멈추기"
                },
            ),
            ("고개 보정", motion),
        ]
        .into_iter()
        .enumerate()
        {
            let cy = y + 43. + stride * (i as f32 + 0.5);
            let c = pos2(x + 23., cy);
            if i < 3 {
                line(
                    p,
                    c,
                    c + vec2(0., stride),
                    1.5,
                    if i < step { rgb(0x75bdb0) } else { CLOUD },
                )
            }
            if i == step {
                fill(
                    p,
                    area(x, cy - stride / 2. + 1., b.width(), stride - 2.),
                    13.,
                    rgb(0xe2f1eb),
                )
            }
            dot(p, c, 13., if i <= step { TEAL } else { CLOUD });
            if i < step {
                stroke(
                    p,
                    vec![c + vec2(-5., 0.), c + vec2(-1., 4.), c + vec2(6., -4.)],
                    2.,
                    WHITE,
                )
            } else {
                text(
                    p,
                    c,
                    C,
                    i + 1,
                    13.,
                    if i == step { WHITE } else { DIM },
                    true,
                )
            }
            label(
                p,
                x + 48.,
                cy - 10.,
                title,
                14.,
                if i == step { TEAL } else { INK },
            );
            text(p, pos2(x + 48., cy + 10.), L, desc, 12., DIM, false);
        }
        let y = y + 4. * stride + 63.;
        let sample = f.sample.as_ref().filter(|s| !s.dark);
        let half = sample.and_then(|s| s.side);
        label(p, x, y + 8., "인식 상태", 14., INK);
        text(
            p,
            pos2(b.right(), y + 8.),
            R,
            if f.side {
                "가까운 쪽"
            } else {
                "신체 기준  ·  좌 / 우"
            },
            11.5,
            DIM,
            false,
        );
        for (i, title) in ["귀", "어깨", "골반"].iter().enumerate() {
            let cy = y + 39. + i as f32 * 29.;
            text(p, pos2(x, cy), L, title, 13., DIM, false);
            let seen = |j| sample.is_some_and(|s| s.visible[2 * i + j]);
            let ok = if f.side {
                half.is_some_and(|side| seen(usize::from(side == 'r')))
            } else {
                seen(0) && seen(1)
            };
            let optional = (f.side && i == 0) || (i == 2 && f.cal.only);
            let (msg, col) = if sample.is_none() {
                ("대기", DIM)
            } else if ok {
                ("확인", TEAL)
            } else if optional {
                ("선택", DIM)
            } else {
                ("확인 필요", WARM)
            };
            text(p, pos2(b.right() - 50., cy), R, msg, 12.5, col, true);
            for j in 0..if f.side { 1 } else { 2 } {
                let on = if f.side { ok } else { seen(j) };
                dot(
                    p,
                    pos2(b.right() - 10. - 17. * j as f32, cy),
                    5.,
                    if on { TEAL } else { rgb(0xd2dfdb) },
                );
            }
        }
        let info = if !f.running {
            [
                "카메라 영상은 이 PC에서 처리합니다.",
                "측정을 시작해도 영상은 저장하지 않습니다.",
            ]
        } else if f.cal.only {
            [
                "목과 고개만 측정합니다.",
                "몸통까지 보려면 다시 보정하세요.",
            ]
        } else if f.side {
            [
                "가까운 쪽 어깨와 골반을 사용합니다.",
                "귀가 보여야 목도 측정할 수 있습니다.",
            ]
        } else if f.depth {
            [
                "각도는 컬러 영상에서 추정합니다.",
                "깊이는 두 지점의 거리 비교에 씁니다.",
            ]
        } else {
            ["골반이 화면에 들어오지 않으면", "목만 측정할 수 있습니다."]
        };
        let y = y + 126.;
        line(p, pos2(x, y), pos2(b.right(), y), 1., rgb(0xd7e3de));
        for (i, t) in info.iter().enumerate() {
            text(p, pos2(x, y + 23. + 20. * i as f32), L, t, 12., DIM, false)
        }
    }
    pub(super) fn metrics(&mut self, ui: &mut Ui, b: Rect, pose: &Pose) {
        let p = ui.painter().clone();
        let x = b.left();
        let w = b.width();
        let h = b.height();
        let live = self.live;
        let side = live && self.feed.side;
        let depth = live && self.feed.pins.len() == 2;
        let mut y = b.top();
        label(&p, x, y + 16., "각도 분석", 17., INK);
        if live && !side {
            if let Some(i) = segment(
                ui,
                area(b.right() - 155., y, 155., 33.),
                "basis",
                &["기준 대비", "수직 기준"],
                usize::from(!self.relative),
                true,
            ) {
                self.relative = i == 0
            }
        } else {
            text(
                &p,
                pos2(b.right(), y + 16.),
                R,
                if side {
                    "측면 투영값"
                } else {
                    "합성값"
                },
                12.,
                DIM,
                false,
            )
        }
        let compact = h < 625.;
        let gap = if compact { 7. } else { 13. };
        let change_h = if live {
            if side {
                97.
            } else {
                78.
            }
        } else {
            0.
        };
        let lower = if depth { 30. } else { 0. };
        let factor =
            (h - 36. - if side { 0. } else { 31. } - change_h - lower - 6. * gap - 80. - 72. - 55.)
                / 3.;
        let space = factor.clamp(40., 86.);
        y += 36. + gap;
        let a = pose.angles();
        for (i, title) in ["어깨–귀 각도", "몸통 각도", "두 선의 사이각"]
            .iter()
            .enumerate()
        {
            let value = a[i].unwrap_or(0.);
            let cy = y + space * 0.38;
            text(
                &p,
                pos2(x, cy),
                L,
                title,
                if compact { 13.5 } else { 15. },
                DIM,
                i == 2,
            );
            text(
                &p,
                pos2(b.right(), cy),
                R,
                angle(a[i], live),
                (space * 0.54).clamp(21., 31.),
                if i == 2 { TEAL } else { INK },
                true,
            );
            fill(&p, area(x, y + space * 0.79, w, 3.5), 3., rgb(0xe5ebe9));
            if a[i].is_some() {
                fill(
                    &p,
                    area(x, y + space * 0.79, w * (value / 90.).clamp(0., 1.), 3.5),
                    3.,
                    if i == 2 { TEAL } else { rgb(0x778f98) },
                )
            }
            y += space;
        }
        if !side {
            row(
                &p,
                area(x, y, w, 29.),
                if live && self.relative {
                    "어깨 기울기 변화"
                } else {
                    "어깨 높이 차이"
                },
                signed(pose.tilt, "오른쪽 ↑", "왼쪽 ↑"),
                INK,
            );
            y += 30.
        }
        if live {
            y += gap;
            fill(&p, area(x, y, w, change_h), 16., rgb(0xe6f1eb));
            let at = |i: f32| area(x + 13., y + 6. + 21. * i, w - 26., 21.);
            row(
                &p,
                at(0.),
                "고개 각도 변화",
                signed(pose.pitch, "들기", "숙임"),
                TEAL,
            );
            row(
                &p,
                at(1.),
                "목 앞뒤 변화",
                signed(pose.change[0], "앞", "뒤"),
                TEAL,
            );
            row(
                &p,
                at(2.),
                "몸통 앞뒤 변화",
                signed(pose.change[1], "앞", "뒤"),
                TEAL,
            );
            if side {
                row(
                    &p,
                    at(3.),
                    "등 윤곽 변화 · 실험",
                    pose.change[2].map_or("—".into(), |x| format!("{x:+.1}%p")),
                    TEAL,
                )
            }
            y += change_h;
            if depth {
                row(
                    &p,
                    area(x, y + 3., w, lower),
                    "두 지점 거리 차이 변화",
                    pose.gap.map_or("—".into(), |x| format!("{x:+.1} cm")),
                    rgb(0x336797),
                );
                y += lower
            }
        }
        y += gap;
        let load_h = if compact { 81. } else { 99. };
        let load_box = area(x, y, w, load_h);
        fill(&p, load_box, 17., rgb(0xf5ede5));
        label(
            &p,
            x + 13.,
            y + load_h * 0.21,
            "목 부담 모델",
            14.,
            rgb(0x724432),
        );
        text(
            &p,
            pos2(b.right() - 14., y + load_h * 0.21),
            R,
            "지레팔 변화",
            12.,
            rgb(0x865c49),
            false,
        );
        ui.interact(load_box,Id::new("levers"),Sense::hover()).on_hover_text("기준 자세와 비교한 머리 무게중심의 수평 지레팔 변화입니다.\n모델 추정치이며 실제 근육 힘이나 압력은 측정하지 않습니다.");
        for (i, title) in ["위쪽", "아래쪽"].iter().enumerate() {
            let v = pose.load.map(|g| if i == 0 { g.upper } else { g.lower });
            let cy = y + load_h * (0.51 + i as f32 * 0.28);
            let value = v.map_or("—".into(), |v| {
                format!("{}  {:.1} cm", direction(v), v.length() * 100.)
            });
            row(
                &p,
                area(x + 13., cy - 10., w - 26., 20.),
                title,
                value,
                rgb(0x804431),
            );
            let span = w - 190.;
            let start = x + 62.;
            fill(&p, area(start, cy - 2., span, 5.), 3., rgb(0xe6d9d0));
            let gain = v.map_or(0., lever_gain);
            if v.is_some() {
                fill(&p, area(start, cy - 2., span * gain, 5.), 3., rgb(0xe67b56))
            }
        }
        y += load_h + gap;
        let dh = (b.bottom() - y - 54. - gap).clamp(62., 116.);
        fill(&p, area(x, y, w, dh), 17., rgb(0xeaf0ed));
        let neck = pose.neck.map(|v| v.normalize() * V::new(-1., 0., -1.));
        let size = if dh < 82. { 12. } else { 13. };
        label(&p, x + 13., y + dh * 0.23, "어깨–귀선 지지 방향", size, DIM);
        let dir = neck.map_or("측정 불가", |n| {
            if n.length() < 0.01745 {
                "중립"
            } else {
                direction(n)
            }
        });
        label(
            &p,
            x + 13.,
            y + dh * 0.51,
            dir,
            if compact { 16. } else { 20. },
            INK,
        );
        let ratio = |v: Option<V>| {
            v.map_or("—".into(), |v| {
                format!("{:.2}", v.normalize().cross(V::Y).length())
            })
        };
        text(
            &p,
            pos2(x + 13., y + dh * 0.79),
            L,
            format!("목  {}     몸통  {}", ratio(pose.neck), ratio(pose.trunk)),
            12.,
            DIM,
            false,
        );
        let center = pos2(b.right() - dh * 0.51 - 8., y + dh / 2.);
        let rad = dh * 0.275;
        dot(&p, center, rad, Color32::from_white_alpha(165));
        for (i, title) in ["앞", "오른쪽", "뒤", "왼쪽"].iter().enumerate() {
            let v = emath::Rot2::from_angle(i as f32 * std::f32::consts::FRAC_PI_2) * vec2(0., -1.);
            line(&p, center, center + v * rad, 1., rgb(0xc7d3d2));
            text(
                &p,
                center + v * (rad + 9.),
                C,
                if i == 1 {
                    "우"
                } else if i == 3 {
                    "좌"
                } else {
                    title
                },
                10.,
                DIM,
                false,
            )
        }
        if let Some(n) = neck.filter(|v| v.length() >= 0.01745) {
            p.arrow(
                center,
                vec2(-n.x, -n.z).normalized() * rad * 0.88,
                Stroke::new(2.6_f32, rgb(0xe36446)),
            )
        }
        dot(&p, center, 2.6, INK);
        y += dh + gap;
        label(&p, x, y + 10., "특징점", 13., INK);
        text(
            &p,
            pos2(b.right(), y + 10.),
            R,
            "신체 기준  ·  좌 / 우",
            11.5,
            DIM,
            false,
        );
        for (i, title) in ["귀", "어깨", "골반"].iter().enumerate() {
            let x = x + i as f32 * (w - 66.) / 2.;
            text(&p, pos2(x, y + 35.), L, title, 13., DIM, false);
            for j in 0..2 {
                dot(
                    &p,
                    pos2(x + 40. + j as f32 * 16., y + 35.),
                    5.,
                    if pose.visible[2 * i + j] {
                        rgb(0x0da78b)
                    } else {
                        rgb(0xd3dddd)
                    },
                )
            }
        }
    }
    pub(super) fn sidebar(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let x = b.left();
        let w = b.width();
        let mut y = b.top() + 1.;
        let active = self.feed.running;
        label(&p, x, y + 15., "카메라 입력", 17., INK);
        if btn(
            ui,
            "refresh",
            area(b.right() - 79., y, 79., 30.),
            "새로 고침",
            false,
            !active && !self.feed.scanning,
            12.,
        ) {
            self.scan(ui.ctx())
        }
        y += 39.;
        let f = &mut self.feed;
        let old = f.device;
        let name = |d: &crate::Device| {
            if d.astra {
                "오르벡 아스트라".to_owned()
            } else {
                d.name.clone()
            }
        };
        let selected = if f.scanning {
            "카메라 찾는 중…".to_owned()
        } else {
            f.devices.get(old).map_or("카메라 선택".into(), name)
        };
        ui.scope_builder(UiBuilder::new().max_rect(area(x, y, w, 32.)), |ui| {
            ui.spacing_mut().interact_size.y = 32.;
            ui.visuals_mut().widgets.inactive.bg_fill = CLOUD;
            ui.add_enabled_ui(!active && !f.scanning, |ui| {
                ComboBox::from_id_salt("devices")
                    .selected_text(selected)
                    .width(w)
                    .show_ui(ui, |ui| {
                        for (i, d) in f.devices.iter().enumerate() {
                            ui.selectable_value(&mut f.device, i, name(d));
                        }
                    });
            });
        });
        if old != f.device {
            f.depth = f.devices[f.device].astra
        }
        y += 41.;
        if let Some(i) = segment(
            ui,
            area(x, y, w, 35.),
            "orientation",
            &["정면·사선 3D", "측면 2D"],
            usize::from(f.side),
            !active,
        ) {
            self.feed.side = i == 1;
            self.home()
        }
        let f = &mut self.feed;
        y += 42.;
        let astra = f.devices.get(f.device).is_some_and(|d| d.astra);
        if astra {
            let depth = &f.packet["depth"];
            let status = if !f.depth {
                "꺼짐"
            } else if !active {
                "시작 시 켜짐"
            } else if depth["error"].is_string() {
                "신호 없음"
            } else if num(&depth["percent"]).unwrap_or(0.) > 0. {
                "거리 측정 중"
            } else {
                "연결 중"
            };
            if btn(
                ui,
                "depth",
                area(x, y, 107., 30.),
                "Astra 거리 측정",
                f.depth,
                !active,
                12.,
            ) {
                f.depth = !f.depth
            }
            text(
                &p,
                pos2(b.right(), y + 15.),
                R,
                status,
                12.,
                if f.z.is_some() { TEAL } else { DIM },
                true,
            );
            y += 38.;
        }
        if !active {
            for (i, t) in (if f.side {
                ["카메라를 몸 옆에 놓고", "가까운 어깨와 골반을 담으세요"]
            } else {
                ["정면 또는 약 30° 사선에서", "귀부터 골반까지 담으세요"]
            })
            .iter()
            .enumerate()
            {
                text(&p, pos2(x, y + 25. + i as f32 * 22.), L, t, 13., DIM, false)
            }
            return;
        }
        label(
            &p,
            x,
            y + 13.,
            if f.history.chosen().is_some() {
                "실시간 영상"
            } else {
                "컬러 영상"
            },
            13.,
            INK,
        );
        if btn(
            ui,
            "hide",
            area(b.right() - 102., y, 102., 27.),
            if f.hidden {
                "미리보기 표시"
            } else {
                "미리보기 숨김"
            },
            false,
            true,
            11.5,
        ) {
            f.hidden = !f.hidden;
            f.rgb = None;
            f.z = None;
            let show = !f.hidden;
            self.send(json!({"action":"preview","show":show}));
        }
        y += 33.;
        let f = &self.feed;
        let z_on = f.depth && astra;
        let rest = (b.bottom() - y - 68.).max(0.);
        let large = f.cal.stage == Stage::Frame;
        let depth_height = if z_on && large {
            (rest - 73.).clamp(49., w * 0.75)
        } else if z_on {
            ((rest - 73.) * 0.54).clamp(49., w * 0.75)
        } else {
            0.
        };
        if !f.hidden && !large {
            let height = if z_on {
                (rest - 73. - depth_height).clamp(45., w * 0.75)
            } else {
                rest.min(w * 0.75)
            };
            let rect = box_at(
                pos2(b.center().x, y + height / 2.),
                height * 4. / 3.,
                height,
            );
            color_preview(&p, rect, f);
            y += height + 5.;
        }
        if z_on {
            label(&p, x, y + 12., "깊이 영상", 13., INK);
            let pick = !f.side && f.cal.stage == Stage::Frame;
            let clear = pick
                && !f.pins.is_empty()
                && btn(
                    ui,
                    "clear",
                    area(b.right() - 86., y, 86., 25.),
                    "다시 지정",
                    false,
                    true,
                    11.5,
                );
            let mut point = None;
            y += 28.;
            if !f.hidden {
                let rect = box_at(
                    pos2(b.center().x, y + depth_height / 2.),
                    depth_height * 4. / 3.,
                    depth_height,
                );
                preview(&p, rect, &f.z);
                if pick && f.z.is_some() && f.pins.len() < 2 {
                    let resp = ui
                        .interact(rect, Id::new("pin"), Sense::click())
                        .on_hover_cursor(CursorIcon::Crosshair);
                    if resp.clicked() {
                        if let Some(at) = resp.interact_pointer_pos() {
                            let pos = (at - rect.min) / rect.size();
                            point = Some([pos.x, pos.y])
                        }
                    }
                }
                for (i, [u, v]) in f.pins.iter().enumerate() {
                    let center = rect.min + vec2(*u, *v) * rect.size();
                    dot(&p, center, 9., WHITE);
                    dot(
                        &p,
                        center,
                        8.,
                        if f.sample
                            .as_ref()
                            .is_some_and(|s| s.values[10 + i].is_some())
                        {
                            TEAL
                        } else {
                            WARM
                        },
                    );
                    text(&p, center, C, i + 1, 11., WHITE, true)
                }
                y += depth_height + 4.;
            }
            let z = |i: usize| size_cm(f.sample.as_ref().and_then(|s| s.values[i]));
            let msg = if f.packet["depth"]["error"].is_string() {
                "깊이 신호 없음 · 컬러 분석 중".to_owned()
            } else if f.pins.is_empty() {
                format!("중앙 {}  ·  각도는 컬러 추정", z(9))
            } else {
                format!("① {}     ② {}", z(10), z(11))
            };
            text(&p, pos2(x, y + 8.), L, msg, 12., DIM, false);
            if pick && !f.hidden && f.z.is_some() && f.pins.len() < 2 {
                text(
                    &p,
                    pos2(x, y + 26.),
                    L,
                    if f.pins.is_empty() {
                        "두 점 비교는 이마 → 가슴 순으로 클릭"
                    } else {
                        "가슴 중앙을 클릭하세요"
                    },
                    11.5,
                    TEAL,
                    false,
                )
            }
            if clear {
                self.pin(None)
            } else if point.is_some() {
                self.pin(point)
            }
            y += 51.;
        }
        let f = &self.feed;
        if b.bottom() - y >= 178. {
            let card = area(x, y + 9., w, 98.);
            fill(&p, card, 14., rgb(0xeaf0ed));
            label(&p, x + 12., y + 28., "실시간 입력", 13., INK);
            let source = if f.cal.stage == Stage::Ready {
                f.sample
                    .as_ref()
                    .and_then(|s| f.cal.ready()?.pitch_source(s))
            } else {
                f.sample
                    .as_ref()
                    .filter(|s| s.neck.is_some() && !s.dark)
                    .and_then(|s| {
                        [crate::pose::MESH, crate::pose::NOSE]
                            .into_iter()
                            .find(|&i| s.values[i].is_some())
                    })
            };
            row(
                &p,
                area(x + 12., y + 44., w - 24., 23.),
                "고개 방향",
                match source {
                    Some(crate::pose::MESH) => "얼굴 특징점",
                    Some(_) => "코와 귀",
                    None => "확인 중",
                },
                TEAL,
            );
            row(
                &p,
                area(x + 12., y + 70., w - 24., 23.),
                "관절 위치",
                if f.side {
                    "컬러 영상 · 2D"
                } else {
                    "컬러 영상 · 3D 추정"
                },
                TEAL,
            );
        }
        if let Some(s) = &f.sample {
            let source = if f.side {
                match s.side {
                    Some('l') => "왼쪽 측면".into(),
                    Some(_) => "오른쪽 측면".into(),
                    None => "측면 확인 중".into(),
                }
            } else {
                s.heading.map_or("방향 확인 중".to_string(), |v| {
                    format!("어깨 방향 약 {:.0}°", v.abs())
                })
            };
            text(
                &p,
                pos2(x, b.bottom() - 48.),
                L,
                format!("{}   ·   {:.0} fps", source, f.fps),
                12.,
                DIM,
                false,
            );
        }
        if f.cal.stage != Stage::Frame
            && btn(
                ui,
                "reset",
                area(x, b.bottom() - 33., w, 33.),
                "다시 보정",
                false,
                true,
                13.,
            )
        {
            self.reset(None)
        }
    }
    pub(super) fn help_window(&mut self, ctx: &Context) {
        let modal=Modal::new(Id::new("help")).frame(Frame::new().fill(BG).corner_radius(24.).inner_margin(26.)).show(ctx,|ui|{
   ui.set_width(465.);ui.heading("엑시스 사용 안내");ui.add_space(14.);
   ScrollArea::vertical().max_height(ctx.screen_rect().height()*0.59).show(ui,|ui|{
    for (title,body) in [
      ("나란히 비교","예시에서 두 자세를 같은 크기와 시점으로 봅니다. 왼쪽에 고정을 누르면 지금 선택한 예시와 고개 각도가 왼쪽에 남습니다. 다른 예시를 누르거나 슬라이더를 움직여 오른쪽을 바꾸세요. 고개 각도는 들기가 양수이고 어깨 기울기는 오른쪽이 더 높으면 양수입니다."),
      ("변화 기록","보정 후 고개 회전과 목·몸통의 앞뒤 변화를 최근 60초까지 메모리에 보관합니다. 그래프를 누르거나 끌어 당시 3D 자세를 확인하세요. 실시간 복귀를 누르면 지금 자세가 보입니다. 왼쪽 영상은 항상 실시간이며 영상은 저장하지 않습니다. 중지, 재보정, 영상 신호 중단 시 기록이 지워집니다."),
      ("기준 자세","카메라를 수평으로 놓고 편하게 앞을 본 채 기준을 잡으세요. 고개를 살짝 숙이고 앞을 본 뒤, 살짝 들고 다시 앞을 보세요. 불편하면 동작을 건너뛰어도 됩니다. 촬영 방향이 달라지면 다시 보정하세요."),
      ("카메라 위치","정면과 약 30° 사선에서는 양쪽 귀와 어깨, 골반을 담으세요. 골반이 가려지면 목만 측정할 수 있습니다. 측면에서는 가까운 어깨와 골반을 담고 등받이에서 떨어지세요. 노란 선은 등 외곽이며 옷과 의자에 영향을 받습니다. 등 윤곽 변화는 몸통 길이에 대한 돌출 비율의 차이입니다."),
      ("자세 비교","고개 각도는 처음 얼굴 방향에서 위아래로 회전한 정도입니다. 목과 몸통은 각각 어깨–귀, 골반–어깨 선의 기울기입니다. 기준 대비는 처음 두 선을 각각 수직에 맞춥니다. 수직 기준은 보정 전 각도를 보여 줍니다. 측면은 영상 평면에서 계산합니다."),
      ("구조 보기","골반을 고정한 뒤 어깨와 귀, 얼굴 방향을 따라 척추를 부드럽게 연결한 예시입니다. 목뼈·등뼈·허리뼈의 위치와 회전은 모델이 그린 값입니다. 개별 뼈의 실제 위치나 관절 각도는 알 수 없습니다. 분석선을 켜면 인식 기준점과 비교할 수 있습니다."),
      ("목 부담 모델","위쪽은 귀 아래의 가상 회전축, 아래쪽은 어깨 중심을 기준으로 머리 무게중심의 수평 지레팔이 얼마나 변했는지 보여 줍니다. 어깨–귀 길이는 모델에서 20 cm로 가정합니다. 붉은색은 변화에 맞서는 방향입니다. 힘이나 관절 압력, 통증 위험을 측정하지 않습니다."),
      ("방향과 색","방향판은 어깨–귀선만 사용합니다. 목·몸통 지표는 수평 거리와 선 길이의 비율입니다. 몸통의 색은 기울기의 반대편에 나타납니다. 자세 예시의 슬라이더로 귀 위치를 고정하고 고개를 돌릴 수 있습니다."),
      ("Astra 거리 측정","각도는 컬러 영상에서 추정합니다. 정면에서 보정 전에 이마와 가슴을 깊이 영상에 표시하면 두 거리의 차이를 기준과 비교합니다. 두 점은 고정되므로 다른 부위에 걸리면 다시 보정하세요. 미리보기 숨김은 측정을 유지하고 중지는 장치를 해제합니다.")
    ]{ui.label(RichText::new(title).size(16.).strong().color(TEAL));ui.add_space(3.);ui.label(body);ui.add_space(14.);}
   });
   if ui.add_sized([465.,36.],Button::new("닫기")).clicked(){self.help=false}
  });
        if modal.should_close() {
            self.help = false
        }
    }
}
pub(super) fn color_preview(p: &Painter, rect: Rect, f: &crate::Feed) {
    preview(p, rect, &f.rgb);
    if f.rgb.is_none() {
        return;
    }
    let p = &p.with_clip_rect(rect.intersect(p.clip_rect()));
    let uv = |v: &Value| Some(rect.min + vec2(num(&v[0])?, num(&v[1])?) * rect.size());
    let radius = (rect.width() * 0.013).clamp(3.6, 6.);
    for k in PARTS {
        if let Some(center) = uv(&f.packet["uv"][k]) {
            dot(p, center, radius, INK);
            dot(p, center, radius - 1.3, rgb(0x76ffdb))
        }
    }
    if let Some(points) = f.packet["profile"]["contour"].as_array() {
        stroke(
            p,
            points.iter().filter_map(uv).collect(),
            2.4,
            rgb(0xffdc64),
        )
    }
}
fn preview(p: &Painter, r: Rect, t: &Option<TextureHandle>) {
    fill(p, r, 10., rgb(0x203c40));
    if let Some(tex) = t {
        p.image(
            tex.id(),
            r,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            WHITE,
        );
    } else {
        text(p, r.center(), C, "영상 대기", 12., CLOUD, false)
    }
}
