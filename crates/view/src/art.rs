use std::f32::consts::{PI, TAU};

use gt_core::{
    Button, Content, State,
    content::{ClimbKind, Effect, Hold, Look, Shape as Form, StatusKind},
    state::{BossMode, Hazard},
};

use crate::{
    FLOOR, HEIGHT, WIDTH,
    hud::{INK, PAPER},
    shape::{Align, Color, Scene},
    sx, sy, to_px,
};

const COPPER: Color = Color::hex(0xb9_7a_4b);
const COPPER_DARK: Color = Color::hex(0x7c_4b_33);
const PATINA: Color = Color::hex(0x4d_8c_7a);
const PATINA_DARK: Color = Color::hex(0x2f_5c_55);
const GLASS: Color = Color::hex(0xcf_ee_e6);
const FLAME: Color = Color::hex(0xff_c4_5e);
const WATER: Color = Color::hex(0x5c_c3_f0);
const CLAY: Color = Color::hex(0xe0_85_4f);
const VINE: Color = Color::hex(0x7f_c8_4e);
const WHITE: Color = Color::hex(0xff_ff_ff);
const DANGER: Color = Color::hex(0xff_5a_4a);

/// 상태이상마다 정해 둔 색과 이름. 장판, 머리 위 표시, 상태 칸이 함께 쓴다.
pub fn status_look(k: StatusKind) -> (Color, &'static str) {
    match k {
        StatusKind::Stun => (Color::hex(0xc8_94_5a), "기절"),
        StatusKind::Dark => (Color::hex(0x9a_86_c8), "암흑"),
        StatusKind::Reverse => (Color::hex(0xf0_dc_5a), "반전"),
        StatusKind::Seal => (Color::hex(0xf0_9a_3c), "봉인"),
        StatusKind::Stone => (Color::hex(0x8f_b8_8a), "석화"),
    }
}

/// 공격의 색: 상태이상을 거는 것은 그 색, 아니면 모양마다 다른 색
fn tone(c: &Content, h: &Hazard) -> Color {
    let a = h.data(c);
    if let Some((k, _)) = a.status {
        return status_look(k).0;
    }
    match a.shape {
        Form::Wave { .. } => WATER,
        Form::Drops { .. } => CLAY,
        Form::Wall { .. } => VINE,
        Form::Zones { .. } => Color::hex(0xff_e0_7a),
        Form::Safe { .. } => DANGER,
    }
}

fn lerp(a: i32, b: i32, t: f32) -> f32 {
    let (a, b) = (to_px(a), to_px(b));
    a + (b - a) * t
}

/// 멀리 있는 것일수록 카메라를 천천히 따라간다.
pub fn background(s: &mut Scene, cam: [f32; 2]) {
    s.rect(0.0, 0.0, WIDTH, HEIGHT, Color::hex(0x0d_1b_22));
    for i in 0..6 {
        let f = i as f32;
        s.rect(
            0.0,
            300.0 + f * 52.0 + cam[1] * 0.1,
            WIDTH,
            52.0,
            Color::hex(0x2c_5a_52).a(0.05 + f * 0.035),
        );
    }
    // 유리 너머의 달
    let (mx, my) = (930.0 - cam[0] * 0.05, 170.0 + cam[1] * 0.08);
    s.circle(mx, my, 96.0, GLASS.a(0.05));
    s.circle(mx, my, 62.0, GLASS.a(0.13));

    // 둥근 지붕이 옆으로 이어진다
    let rib = PATINA.a(0.30);
    let (dx, base) = (cam[0] * 0.35, 620.0 + cam[1] * 0.3);
    let span = 1100.0;
    let first = ((dx - 700.0) / span).floor() as i32;
    for n in first..first + 4 {
        let mid = 640.0 + n as f32 * span - dx;
        for k in 0..4 {
            let r = 560.0 - k as f32 * 120.0;
            let p: Vec<_> = (0..=24)
                .map(|i| {
                    let a = PI * i as f32 / 24.0;
                    [mid - r * a.cos(), base - r * 0.95 * a.sin()]
                })
                .collect();
            for w in p.windows(2) {
                s.line(w[0], w[1], if k == 0 { 5.0 } else { 2.0 }, rib);
            }
        }
        for i in 1..8 {
            let a = PI * i as f32 / 8.0;
            s.line(
                [mid - 200.0 * a.cos(), base - 190.0 * a.sin()],
                [mid - 560.0 * a.cos(), base - 532.0 * a.sin()],
                2.0,
                rib,
            );
        }
    }
    // 뒤쪽 화단의 잎 그림자
    let (dx, base) = (cam[0] * 0.65, FLOOR + cam[1] * 0.65);
    let first = (dx / 61.0).floor() as i32 - 1;
    for i in first..first + 24 {
        let x = i as f32 * 61.0 - dx;
        let h = 50.0 + ((i * 37).rem_euclid(60)) as f32;
        let leaf = PATINA_DARK.a(0.45);
        s.poly(&[[x, base], [x + 14.0, base - h], [x + 30.0, base]], leaf);
        s.poly(
            &[
                [x + 18.0, base],
                [x + 46.0, base - h * 0.7],
                [x + 44.0, base],
            ],
            leaf,
        );
    }
}

pub fn stage(s: &mut Scene, c: &Content) {
    let w = c.stage.width as f32;
    s.rect(-200.0, FLOOR, w + 400.0, HEIGHT, Color::hex(0x1a_2c_30));
    s.rect(-200.0, FLOOR, w + 400.0, 6.0, PATINA);
    for i in 0..c.stage.width / 80 + 1 {
        s.rect(i as f32 * 80.0, FLOOR + 6.0, 2.0, 16.0, PATINA_DARK);
    }
    // 온실의 양쪽 끝 벽
    let tall = c.stage.ceiling as f32;
    for (x, out) in [(-200.0, 200.0), (w, 200.0)] {
        s.rect(x, sy(tall), out, tall, Color::hex(0x12_22_28));
    }
    for x in [-6.0, w] {
        s.rect(x, sy(tall), 6.0, tall, PATINA_DARK);
    }
    // 구역 이름표
    for (i, name) in [
        "모종실",
        "왼쪽 작업장",
        "가운데 홀",
        "오른쪽 작업장",
        "물탱크실",
    ]
    .into_iter()
    .enumerate()
    .filter(|_| c.stage.width > WIDTH as i32)
    {
        let x = w * (i as f32 + 0.5) / 5.0;
        s.text(x, FLOOR - 184.0, 15.0, Align::Center, PATINA.a(0.7), name);
    }
    for k in &c.stage.climbs {
        let (x, top, bot) = (sx(k.x as f32), sy(k.top as f32), sy(k.bottom as f32));
        match k.kind {
            ClimbKind::Ladder => {
                for ox in [-9.0, 6.0] {
                    s.rect(x + ox, top - 6.0, 3.0, bot - top + 6.0, COPPER);
                }
                let mut y = top + 4.0;
                while y < bot {
                    s.rect(x - 7.0, y, 14.0, 3.0, COPPER_DARK);
                    y += 12.0;
                }
            }
            ClimbKind::Rope => {
                s.rect(
                    x - 1.5,
                    top - 4.0,
                    3.0,
                    bot - top + 4.0,
                    Color::hex(0xc9_b0_7a),
                );
                let mut y = top + 6.0;
                while y < bot {
                    s.circle(x, y, 3.0, Color::hex(0xa8_8c_58));
                    y += 22.0;
                }
            }
        }
    }
    for l in c.stage.lines.iter().filter(|l| !l.solid) {
        let (a, b) = l.ends();
        let (p, q) = (
            [sx(a.0 as f32), sy(a.1 as f32)],
            [sx(b.0 as f32), sy(b.1 as f32)],
        );
        if l.is_wall() {
            let (top, bot) = (p[1].min(q[1]), p[1].max(q[1]));
            s.rect(p[0] - 2.0, top, 4.0, bot - top, COPPER);
            continue;
        }
        // 다리는 평평한 발판에만 세운다.
        if a.1 == b.1 {
            let high = a.1 > 150;
            for lx in [p[0] + 10.0, q[0] - 16.0] {
                if high {
                    // 높은 선반은 지붕에서 사슬로 매단다.
                    s.rect(
                        lx + 2.0,
                        sy(c.stage.ceiling as f32),
                        2.0,
                        p[1] - sy(c.stage.ceiling as f32),
                        COPPER_DARK.a(0.35),
                    );
                } else {
                    s.rect(
                        lx,
                        p[1] + 10.0,
                        6.0,
                        FLOOR - p[1] - 10.0,
                        COPPER_DARK.a(0.45),
                    );
                }
            }
        }
        for (dy, h, col) in [(0.0, 11.0, COPPER_DARK), (0.0, 4.0, COPPER)] {
            s.poly(
                &[
                    [p[0], p[1] + dy],
                    [q[0], q[1] + dy],
                    [q[0], q[1] + h],
                    [p[0], p[1] + h],
                ],
                col,
            );
        }
    }
}

fn hazard_xy(h: &Hazard, alpha: f32) -> (f32, f32, f32, f32) {
    let back = if h.live() { 1.0 - alpha } else { 0.0 };
    let x = to_px(h.rect.x) - to_px(h.vx) * back;
    let y = to_px(h.rect.y) - to_px(h.vy) * back;
    (x, y, to_px(h.rect.w), to_px(h.rect.h))
}

/// 예고는 색만이 아니라 모양으로도 구분한다. 차오르는 정도가 남은 시간이다.
pub fn telegraphs(s: &mut Scene, c: &Content, st: &State, alpha: f32) {
    let width = c.stage.width as f32;
    for h in st.hazards.iter().filter(|h| h.seen() && !h.live()) {
        let t = (1.0 - (h.delay as f32 - alpha) / h.delay_max as f32).clamp(0.0, 1.0);
        let (x, y, w, ht) = hazard_xy(h, alpha);
        let col = tone(c, h);
        match h.shape(c) {
            Form::Wave { .. } => {
                let (from, to) = if h.vx > 0 { (x, width) } else { (x + w, 0.0) };
                let edge = from + (to - from) * t;
                let (a, b) = (from.min(to), from.max(to));
                s.rect(sx(a), sy(ht), b - a, ht, col.a(0.13));
                let (a, b) = (from.min(edge), from.max(edge));
                s.rect(sx(a), sy(ht), b - a, ht, col.a(0.25));
                s.rect(
                    sx(from.min(to)),
                    sy(ht) - 2.0,
                    (to - from).abs(),
                    2.0,
                    col.a(0.8),
                );
                let dir = h.vx.signum() as f32;
                let n = ((to - from).abs() / 90.0) as i32;
                for i in 0..n {
                    let cx = sx(from + dir * (45.0 + i as f32 * 90.0));
                    let cy = sy(ht / 2.0);
                    s.line(
                        [cx - dir * 6.0, cy - 8.0],
                        [cx + dir * 4.0, cy],
                        3.0,
                        col.a(0.8),
                    );
                    s.line(
                        [cx - dir * 6.0, cy + 8.0],
                        [cx + dir * 4.0, cy],
                        3.0,
                        col.a(0.8),
                    );
                }
            }
            Form::Drops { .. } => {
                let top = y;
                s.rect(sx(x) + 2.0, sy(top), w - 4.0, top, CLAY.a(0.10 + 0.10 * t));
                s.rect(sx(x) + 2.0, sy(top * t), w - 4.0, top * t, CLAY.a(0.10));
                s.rect(sx(x) + 2.0, sy(0.0) - 8.0, w - 4.0, 8.0, CLAY.a(0.35));
                s.rect(sx(x) + 2.0, sy(0.0) - 8.0, (w - 4.0) * t, 8.0, CLAY);
                let (cx, cy) = (sx(x + w / 2.0), sy(0.0) - 30.0);
                s.poly(
                    &[[cx - 11.0, cy - 9.0], [cx + 11.0, cy - 9.0], [cx, cy + 9.0]],
                    CLAY.a(0.9),
                );
            }
            Form::Wall { .. } => {
                let dir = h.vx.signum() as f32;
                let reach = width * t;
                let left = if dir > 0.0 { 0.0 } else { width - reach };
                s.rect(sx(0.0), sy(y + ht), width, ht, VINE.a(0.07));
                s.rect(sx(left), sy(y + ht), reach, ht, VINE.a(0.10));
                // 벽이 나올 쪽의 가시 표시
                let ex = if dir > 0.0 { 0.0 } else { width };
                let mut yy = y + 12.0;
                while yy < y + ht {
                    let (px, py) = (sx(ex), sy(yy));
                    s.poly(
                        &[[px, py - 11.0], [px + dir * 26.0, py], [px, py + 11.0]],
                        VINE.a(0.9),
                    );
                    yy += 26.0;
                }
                // 틈의 경계선
                for edge in [y, y + ht] {
                    if edge > 0.0 && edge < c.stage.ceiling as f32 {
                        let mut x = 0.0;
                        while x < width {
                            s.rect(sx(x), sy(edge) - 2.0, 26.0, 4.0, GLASS.a(0.85));
                            x += 44.0;
                        }
                    }
                }
            }
            Form::Zones { .. } => {
                let tall = ht > 300.0;
                s.rect(sx(x) + 1.0, sy(y + ht), w - 2.0, ht, col.a(0.07 + 0.10 * t));
                s.rect(sx(x) + 1.0, sy(y + ht * t), w - 2.0, ht * t, col.a(0.13));
                if !tall {
                    s.rect(sx(x) + 1.0, sy(y + ht) - 2.0, w - 2.0, 3.0, col.a(0.85));
                }
                s.rect(sx(x) + 2.0, sy(y) - 8.0, w - 4.0, 8.0, col.a(0.35));
                s.rect(sx(x) + 2.0, sy(y) - 8.0, (w - 4.0) * t, 8.0, col);
                // 빗금으로 떨어지는 공격과 구분한다.
                let mut ox = 14.0;
                while ox < w - 10.0 {
                    let (bx, by) = (sx(x + ox), sy(y) - 12.0);
                    s.line([bx - 5.0, by], [bx + 5.0, by - 12.0], 2.5, col.a(0.8));
                    ox += 22.0;
                }
            }
            Form::Safe { .. } => {
                let pulse = if t > 0.6 {
                    (h.delay as f32 * 0.35).sin() * 0.05
                } else {
                    0.0
                };
                s.rect(sx(x), sy(ht), w, ht, col.a(0.08 + 0.14 * t + pulse));
                s.rect(sx(x), sy(0.0) - 8.0, w, 8.0, col.a(0.3));
                s.rect(sx(x), sy(0.0) - 8.0, w * t, 8.0, col);
            }
        }
    }
}

pub fn hazards(s: &mut Scene, c: &Content, st: &State, alpha: f32) {
    for h in st.hazards.iter().filter(|h| h.live()) {
        let (x, y, w, ht) = hazard_xy(h, alpha);
        let col = tone(c, h);
        match h.shape(c) {
            Form::Wave { .. } => {
                let d = h.vx.signum() as f32;
                let (front, back) = if d > 0.0 { (x + w, x) } else { (x, x + w) };
                for i in 1..5 {
                    s.circle(
                        sx(back - d * i as f32 * 20.0),
                        sy(6.0),
                        12.0 - i as f32 * 2.0,
                        col.a(0.35 - i as f32 * 0.06),
                    );
                }
                s.poly(
                    &[
                        [sx(back), sy(0.0)],
                        [sx(back + d * w * 0.4), sy(ht * 0.8)],
                        [sx(front), sy(ht)],
                        [sx(front), sy(0.0)],
                    ],
                    col,
                );
                s.circle(sx(front - d * 9.0), sy(ht - 9.0), 9.0, GLASS);
                s.circle(sx(front - d * 24.0), sy(ht - 14.0), 6.0, GLASS.a(0.8));
                s.rect(sx(x), sy(6.0), w, 6.0, GLASS.a(0.5));
            }
            Form::Drops { .. } => {
                for i in 0..3 {
                    let pw = w / 3.0;
                    let (px, top) = (sx(x + pw * i as f32), sy(y + ht * 0.72));
                    let bot = sy(y);
                    s.line(
                        [px + pw / 2.0, top],
                        [px + pw / 2.0 - 7.0, top - ht * 0.24],
                        4.0,
                        VINE,
                    );
                    s.line(
                        [px + pw / 2.0, top],
                        [px + pw / 2.0 + 8.0, top - ht * 0.26],
                        4.0,
                        VINE,
                    );
                    s.poly(
                        &[
                            [px + 3.0, top],
                            [px + pw - 3.0, top],
                            [px + pw - 8.0, bot],
                            [px + 8.0, bot],
                        ],
                        CLAY,
                    );
                    s.rect(px + 1.0, top, pw - 2.0, 9.0, CLAY.mix(COPPER_DARK, 0.4));
                }
            }
            Form::Wall { .. } => {
                s.rect(sx(x), sy(y + ht), w, ht, Color::hex(0x2f_6b_35));
                for i in 0..3 {
                    s.rect(
                        sx(x + 5.0 + i as f32 * 12.0),
                        sy(y + ht),
                        5.0,
                        ht,
                        VINE.a(0.55),
                    );
                }
                let d = h.vx.signum() as f32;
                let front = if d > 0.0 { x + w } else { x };
                let mut yy = 10.0;
                while yy < ht - 4.0 {
                    let py = sy(y + yy);
                    s.poly(
                        &[
                            [sx(front), py - 8.0],
                            [sx(front + d * 9.0), py],
                            [sx(front), py + 8.0],
                        ],
                        VINE,
                    );
                    yy += 24.0;
                }
                for edge in [y, y + ht] {
                    if edge > 0.0 && edge < c.stage.ceiling as f32 {
                        s.rect(sx(x) - 5.0, sy(edge) - 3.0, w + 10.0, 6.0, GLASS);
                    }
                }
            }
            Form::Zones { w: zone, .. } => {
                let tall = ht > 300.0;
                s.rect(
                    sx(x),
                    sy(y + ht),
                    w,
                    ht,
                    col.a(if tall { 0.55 } else { 0.42 }),
                );
                s.rect(sx(x + w * 0.25), sy(y + ht), w * 0.5, ht, WHITE.a(0.28));
                if !tall {
                    let n = (*zone / 18).max(1);
                    for i in 0..n {
                        let f = i as f32 / n as f32;
                        let sway = (st.tick as f32 * 0.12 + i as f32 * 1.7).sin();
                        let cx = sx(x + 9.0 + f * w);
                        s.circle(
                            cx,
                            sy(y + ht * (0.45 + 0.35 * sway)),
                            6.0 + (i % 3) as f32 * 2.0,
                            col,
                        );
                    }
                }
            }
            Form::Safe { .. } => {
                s.rect(sx(x), sy(ht), w, ht, col.a(0.75));
                s.rect(sx(x), sy(ht), w, ht, WHITE.a(0.25));
            }
        }
    }
}

/// 태엽 종이 울리기 전에 안전한 칸에 유리 덮개를 내린다.
pub fn covers(s: &mut Scene, c: &Content, st: &State) {
    let unsafe_now: Vec<&Hazard> = st
        .hazards
        .iter()
        .filter(|h| h.seen() && matches!(h.shape(c), Form::Safe { .. }))
        .collect();
    let Some(h) = unsafe_now.first() else { return };
    let Form::Safe { w, .. } = h.shape(c) else {
        return;
    };
    let t = (1.0 - h.delay as f32 / h.delay_max as f32).clamp(0.0, 1.0);
    let drop = (1.0 - (t * 4.0).min(1.0)) * 120.0;
    for i in 0..c.stage.width / w {
        let mid = gt_core::px(i * w + w / 2);
        if unsafe_now
            .iter()
            .any(|h| h.rect.x < mid && h.rect.right() > mid)
        {
            continue;
        }
        let (x, w) = (sx((i * w) as f32), *w as f32);
        let top = 240.0 + drop;
        s.rect(x + 3.0, sy(top - 60.0), w - 6.0, top - 60.0, GLASS.a(0.14));
        s.poly(
            &[
                [x + 3.0, sy(top - 60.0)],
                [x + w * 0.25, sy(top - 15.0)],
                [x + w * 0.5, sy(top)],
                [x + w * 0.75, sy(top - 15.0)],
                [x + w - 3.0, sy(top - 60.0)],
            ],
            GLASS.a(0.22),
        );
        for lx in [x + 3.0, x + w - 6.0] {
            s.rect(lx, sy(top - 60.0), 3.0, top - 60.0, GLASS.a(0.9));
        }
        s.circle(x + w * 0.5, sy(top) - 6.0, 7.0, COPPER);
        s.text(
            x + w / 2.0,
            sy(top - 80.0),
            18.0,
            Align::Center,
            WHITE,
            "안전",
        );
    }
}

/// 암흑에 걸리면 가까운 곳만 보인다. 봇이 보는 범위와 같다.
pub fn dark(s: &mut Scene, c: &Content, st: &State, cam: [f32; 2]) {
    if !st.player.has(StatusKind::Dark) {
        return;
    }
    let r = c.rules.dark_radius as f32;
    let x = to_px(st.player.x) - cam[0];
    let night = Color::hex(0x05_09_0c);
    for (k, a) in [(0.0, 0.94), (-40.0, 0.55), (-80.0, 0.30)] {
        let (l, q) = (x - r - k, x + r + k);
        if k == 0.0 {
            s.rect(0.0, 80.0, l.max(0.0), HEIGHT - 80.0, night.a(a));
            s.rect(
                q.min(WIDTH),
                80.0,
                (WIDTH - q).max(0.0),
                HEIGHT - 80.0,
                night.a(a),
            );
        } else {
            s.rect(l - 40.0, 80.0, 40.0, HEIGHT - 80.0, night.a(a));
            s.rect(q, 80.0, 40.0, HEIGHT - 80.0, night.a(a));
        }
    }
}

fn gear(s: &mut Scene, x: f32, y: f32, r: f32, turn: f32, c: Color) {
    for i in 0..8 {
        let a = turn + TAU * i as f32 / 8.0;
        s.line(
            [x, y],
            [x + a.cos() * r * 1.25, y + a.sin() * r * 1.25],
            r * 0.42,
            c,
        );
    }
    s.circle(x, y, r, c);
    s.circle(x, y, r * 0.42, COPPER_DARK);
}

pub fn boss(s: &mut Scene, c: &Content, prev: &State, cur: &State, alpha: f32, flash: f32) {
    let w = c.boss.w as f32;
    let h = c.boss.h as f32;
    let x = sx(lerp(prev.boss.x, cur.boss.x, alpha));
    let time = cur.tick as f32 + alpha;
    let hot = cur.overheated();
    let casting = matches!(cur.boss.mode, BossMode::Cast { .. });
    let lit = |k: Color| k.mix(WHITE, flash * 0.7);
    let tint = |k: Color| {
        lit(if hot {
            k.mix(Color::hex(0xff_5a_3c), 0.35)
        } else {
            k
        })
    };
    let mid = x + w / 2.0;
    let bob = if hot { 6.0 } else { (time * 0.06).sin() * 2.0 };
    let top = FLOOR - h + bob;

    // 덮개 꼭대기의 태엽 열쇠. 과열되면 느려진다.
    let spin = time * if hot { 0.015 } else { 0.06 };
    let k = 5.0 + 11.0 * spin.cos().abs();
    s.rect(mid - 3.0, top + 2.0, 6.0, 14.0, tint(COPPER_DARK));
    s.poly(
        &[
            [mid - k, top - 14.0],
            [mid + k, top - 14.0],
            [mid + k * 0.6, top + 4.0],
            [mid - k * 0.6, top + 4.0],
        ],
        tint(COPPER),
    );
    s.poly(
        &[
            [mid - k * 0.5, top - 10.0],
            [mid + k * 0.5, top - 10.0],
            [mid + k * 0.25, top],
            [mid - k * 0.25, top],
        ],
        tint(COPPER_DARK),
    );

    // 바퀴와 치마 모양 몸통
    let roll = lerp(prev.boss.x, cur.boss.x, alpha) / 14.0;
    for wx in [x + 20.0, x + w - 20.0] {
        gear(s, wx, FLOOR - 13.0, 11.0, roll, tint(PATINA_DARK));
    }
    s.poly(
        &[
            [x + 16.0, top + 66.0],
            [x + w - 16.0, top + 66.0],
            [x + w, FLOOR - 14.0],
            [x, FLOOR - 14.0],
        ],
        tint(PATINA),
    );
    s.poly(
        &[
            [x + 16.0, top + 66.0],
            [x + 30.0, top + 66.0],
            [x + 18.0, FLOOR - 14.0],
            [x, FLOOR - 14.0],
        ],
        tint(PATINA_DARK),
    );
    s.rect(x, FLOOR - 20.0, w, 7.0, tint(COPPER));
    s.rect(x + 12.0, top + 60.0, w - 24.0, 8.0, tint(COPPER));

    // 가슴의 유리창과 톱니
    s.circle(mid, top + 94.0, 20.0, tint(COPPER_DARK));
    let turn = time * if casting { 0.16 } else { 0.03 };
    gear(s, mid - 4.0, top + 95.0, 9.0, turn, tint(COPPER));
    s.circle(mid - 6.0, top + 87.0, 5.0, GLASS.a(0.35));

    // 전정 가위와 물뿌리개 팔
    let lift = if casting {
        -26.0
    } else if hot {
        18.0
    } else {
        (time * 0.05).sin() * 4.0
    };
    let (ax, ay) = (x + 2.0, top + 84.0 + lift);
    s.line([x + 18.0, top + 74.0], [ax - 8.0, ay], 8.0, tint(COPPER));
    s.poly(
        &[
            [ax - 14.0, ay + 4.0],
            [ax - 4.0, ay],
            [ax - 20.0, ay + 34.0],
        ],
        lit(GLASS.mix(PATINA_DARK, 0.3)),
    );
    s.poly(
        &[[ax - 6.0, ay], [ax + 2.0, ay + 6.0], [ax - 4.0, ay + 36.0]],
        lit(GLASS.mix(PATINA_DARK, 0.45)),
    );
    let (bx, by) = (x + w + 6.0, top + 84.0 + lift);
    s.line([x + w - 18.0, top + 74.0], [bx, by], 8.0, tint(COPPER));
    s.poly(
        &[
            [bx - 6.0, by - 8.0],
            [bx + 16.0, by - 14.0],
            [bx + 16.0, by + 14.0],
            [bx - 6.0, by + 8.0],
        ],
        tint(COPPER),
    );

    // 유리 덮개 속 꽃봉오리가 눈처럼 빛난다
    let glow = match cur.boss.mode {
        BossMode::Cast { pattern, .. } => cur
            .hazards
            .iter()
            .find(|h| h.pattern == pattern)
            .map_or(DANGER, |h| tone(c, h)),
        BossMode::Overheat { .. } => Color::hex(0xff_6b_4a),
        _ => Color::hex(0xf3_a6_c8),
    };
    let hy = top + 38.0;
    s.circle(
        mid,
        hy,
        30.0,
        glow.a(if casting || hot { 0.28 } else { 0.10 }),
    );
    s.line([mid, top + 60.0], [mid, hy + 4.0], 4.0, VINE);
    for i in -1..=1 {
        let a = i as f32 * 0.7;
        s.circle(mid + a.sin() * 9.0, hy - a.cos() * 7.0, 8.0, lit(glow));
    }
    s.circle(mid, hy, 6.0, WHITE.a(0.8));
    s.circle(mid, hy, 25.0, GLASS.a(0.16));
    s.rect(mid - 25.0, hy, 50.0, 22.0, GLASS.a(0.16));
    s.line(
        [mid - 15.0, hy - 13.0],
        [mid - 18.0, hy + 12.0],
        3.0,
        GLASS.a(0.7),
    );

    if cur.boss.bound > 0 {
        // 그림자 못이 꽂힌 동안
        let night = Color::hex(0x2a_1e_3e);
        for i in 0..5 {
            let px = x + 6.0 + i as f32 * (w - 12.0) / 4.0;
            let up = 46.0 + ((i * 23) % 30) as f32;
            s.poly(
                &[[px - 6.0, FLOOR], [px + 6.0, FLOOR], [px + 2.0, FLOOR - up]],
                night,
            );
            s.line([px, FLOOR - 4.0], [px + 2.0, FLOOR - up], 2.0, FLAME.a(0.8));
        }
        let f = (cur.boss.bound as f32 / 300.0).min(1.0);
        s.rect(mid - 52.0, top - 52.0, 104.0, 10.0, Color::hex(0x10_18_1c));
        s.rect(
            mid - 50.0,
            top - 50.0,
            100.0 * f,
            6.0,
            Color::hex(0x9a_86_c8),
        );
    }

    if let BossMode::Overheat { left } = cur.boss.mode {
        for i in 0..6 {
            let p = (time * 0.02 + i as f32 / 6.0).fract();
            let ox = ((i * 29) % 70) as f32 - 35.0;
            s.circle(
                mid + ox,
                top + 40.0 - p * 80.0,
                6.0 + p * 12.0,
                WHITE.a(0.30 * (1.0 - p)),
            );
        }
        let f = left as f32 / c.boss.overheat.ticks as f32;
        s.rect(mid - 52.0, top - 36.0, 104.0, 10.0, Color::hex(0x10_18_1c));
        s.rect(
            mid - 50.0,
            top - 34.0,
            100.0 * f,
            6.0,
            Color::hex(0xff_6b_4a),
        );
    }
}

/// 새총에서 날아가는 씨앗 셋. 판정 끝까지 가서 흩어진다.
fn seeds(s: &mut Scene, from: [f32; 2], to: [f32; 2], half: f32, q: f32, strong: bool) {
    let fade = (1.6 - q).clamp(0.0, 1.0);
    let (r, col) = if strong {
        (7.0, Color::hex(0xb5_e0_5a))
    } else {
        (4.5, Color::hex(0xf0_d8_8a))
    };
    for i in -1..=1 {
        let g = (q - i as f32 * 0.12).clamp(0.0, 1.0);
        let spread = i as f32 * half * 0.6 * g;
        let at = |g: f32| {
            [
                from[0] + (to[0] - from[0]) * g,
                from[1] + (to[1] - from[1]) * g + spread,
            ]
        };
        s.line(at((g - 0.16).max(0.0)), at(g), r, col.a(0.35 * fade));
        let p = at(g);
        s.circle(p[0], p[1], r, col.a(fade));
    }
}

/// 바닥에 세워 둔 촛대나 바람개비. 닿는 자리는 옅은 테두리로 보인다.
pub fn placed(s: &mut Scene, c: &Content, cur: &State) {
    let (Some(k), Some(r)) = (cur.placed, cur.placed_rect(c)) else {
        return;
    };
    let time = cur.tick as f32;
    let fade = (k.left as f32 / 30.0).min(1.0);
    let (x, y) = (sx(to_px(k.x)), sy(to_px(k.y)));
    let (w, h) = (to_px(r.w), to_px(r.h));
    s.rect(x - w / 2.0, y - h, w, h, FLAME.a(0.05 * fade));
    for side in [-1.0, 1.0] {
        let ex = x + side * w / 2.0;
        s.line([ex, y], [ex, y - h * 0.35], 2.0, FLAME.a(0.4 * fade));
    }
    if c.job.moves.teleport.is_none() {
        // 바람개비
        s.line([x, y], [x, y - 58.0], 4.0, COPPER_DARK.a(fade));
        for n in 0..4 {
            let a = time * 0.13 + n as f32 * TAU / 4.0;
            let at = |a: f32, r: f32| [x + a.cos() * r, y - 58.0 + a.sin() * r];
            let col = if n % 2 == 0 { FLAME } else { GLASS };
            s.poly(&[at(a, 0.0), at(a, 24.0), at(a + 0.7, 15.0)], col.a(fade));
        }
        s.circle(x, y - 58.0, 3.5, PAPER.a(fade));
        for n in 0..6 {
            let q = (time * 0.011 + n as f32 / 6.0).fract();
            let up = (time * 0.05 + n as f32 * 1.7).sin();
            s.circle(
                x + (q - 0.5) * w,
                y - h * 0.45 + up * h * 0.3,
                2.6,
                PAPER.a(0.7 * fade),
            );
        }
    } else {
        // 세 갈래 촛대
        s.rect(x - 13.0, y - 5.0, 26.0, 5.0, COPPER_DARK.a(fade));
        s.line([x, y - 4.0], [x, y - 46.0], 4.0, COPPER.a(fade));
        s.line(
            [x - 17.0, y - 34.0],
            [x + 17.0, y - 34.0],
            3.0,
            COPPER.a(fade),
        );
        for (dx, up) in [(-17.0, 34.0), (0.0, 46.0), (17.0, 34.0)] {
            let sway = (time * 0.17 + dx).sin();
            s.rect(x + dx - 3.0, y - up - 11.0, 6.0, 11.0, PAPER.a(fade));
            s.circle(x + dx, y - up - 16.0, 13.0 + sway, FLAME.a(0.2 * fade));
            s.poly(
                &[
                    [x + dx - 3.5, y - up - 12.0],
                    [x + dx + sway * 1.5, y - up - 25.0],
                    [x + dx + 3.5, y - up - 12.0],
                ],
                FLAME.a(fade),
            );
        }
    }
}

pub fn player(s: &mut Scene, c: &Content, prev: &State, cur: &State, alpha: f32, flash: f32) {
    let p = &cur.player;
    if p.down > 0 {
        // 쓰러진 자리에 꺼진 등불만 남는다.
        let (x, y) = (sx(to_px(p.x)), sy(to_px(p.y)));
        s.rect(x - 7.0, y - 14.0, 14.0, 14.0, COPPER_DARK);
        s.circle(x, y - 20.0 - (cur.tick % 40) as f32, 5.0, WHITE.a(0.2));
        return;
    }
    let h = c.job.h as f32;
    // 순간 이동한 틱은 사이를 잇지 않고 나온 자리에 그린다.
    let from = if p.jumped_by != (0, 0) || prev.player.down > 0 {
        p
    } else {
        &prev.player
    };
    let mid = sx(lerp(from.x, p.x, alpha));
    let foot = sy(lerp(from.y, p.y, alpha));
    let d = p.facing as f32;
    let time = cur.tick as f32 + alpha;
    // 맞은 뒤 잠깐은 깜박여서 무적임을 알린다.
    let ghost = p.invuln > 0 && (cur.tick / 4).is_multiple_of(2);
    let fade = if ghost { 0.45 } else { 1.0 };
    let stone = if p.has(StatusKind::Stone) { 0.75 } else { 0.0 };
    let moss = status_look(StatusKind::Stone).0;
    let body = |k: Color| k.mix(moss, stone).mix(WHITE, flash * 0.8).a(fade);

    if p.buff > 0 {
        for i in 0..5 {
            let q = (time * 0.025 + i as f32 / 5.0).fract();
            let ox = (i as f32 * 2.4).sin() * 16.0;
            s.circle(
                mid + ox,
                foot - q * 70.0,
                5.0 * (1.0 - q),
                FLAME.a(0.8 * (1.0 - q)),
            );
        }
    }

    // 텔레포트 직후 잠깐 떠난 자리와 나온 자리에 불티가 남는다.
    let since = c.job.moves.teleport.map_or(0, |t| t.cooldown) - p.cd.teleport;
    if p.cd.teleport > 0 && since < 14 {
        let k = 1.0 - (since as f32 + alpha) / 15.0;
        for i in 0..8 {
            let a = TAU * i as f32 / 8.0;
            let r = 14.0 + (1.0 - k) * 34.0;
            s.circle(
                mid + a.cos() * r,
                foot - h / 2.0 + a.sin() * r,
                5.0 * k,
                FLAME.a(0.9 * k),
            );
        }
        s.circle(mid, foot - h / 2.0, 34.0 * k, FLAME.a(0.35 * k));
    }

    if p.dash > 0 {
        for i in 1..4 {
            let ox = mid - p.dash_dir as f32 * i as f32 * 20.0;
            s.poly(
                &[
                    [ox - 8.0, foot - h + 8.0],
                    [ox + 8.0, foot - h + 8.0],
                    [ox + 13.0, foot],
                    [ox - 13.0, foot],
                ],
                FLAME.a(0.30 - i as f32 * 0.07),
            );
        }
    }

    let stride = if p.grounded() && p.vx.abs() > gt_core::vel(20) {
        (time * 0.42).sin() * 6.0
    } else {
        0.0
    };
    let sling = c.job.look == Look::Sling;
    // 외투 바깥, 외투 안쪽, 목도리, 두건
    let [coat, lining, scarf, hood] = if sling {
        [0x5d_7a_3e, 0x8f_a8_5a, 0xf0_7f_5a, 0x7a_5a_34]
    } else {
        [0x8a_4f_7d, 0xb7_74_9c, 0xff_c4_5e, 0x5b_35_5e]
    }
    .map(Color::hex);
    let boots = body(Color::hex(0x3a_2c_3c));
    s.rect(mid - 9.0 + stride, foot - 9.0, 7.0, 9.0, boots);
    s.rect(mid + 2.0 - stride, foot - 9.0, 7.0, 9.0, boots);
    let sway = (-to_px(p.vx + p.push) * 2.5).clamp(-14.0, 14.0);
    s.poly(
        &[
            [mid - 8.0, foot - 36.0],
            [mid + 8.0, foot - 36.0],
            [mid + 13.0 + sway.min(0.0) * 0.3, foot - 6.0],
            [mid - 13.0 + sway, foot - 6.0],
        ],
        body(coat),
    );
    s.poly(
        &[
            [mid - 3.0, foot - 34.0],
            [mid + 4.0, foot - 34.0],
            [mid + 5.0, foot - 6.0],
            [mid - 4.0, foot - 6.0],
        ],
        body(lining),
    );
    // 목도리와 뾰족한 두건
    s.rect(mid - 9.0, foot - 38.0, 18.0, 6.0, body(scarf));
    s.poly(
        &[
            [mid - d * 7.0, foot - 37.0],
            [mid - d * 7.0, foot - 32.0],
            [mid - d * 22.0 + sway, foot - 29.0],
        ],
        body(scarf),
    );
    s.circle(mid, foot - 44.0, 8.5, body(Color::hex(0xf2_d3_b8)));
    if sling {
        // 챙 넓은 밀짚모자
        s.rect(mid - 16.0, foot - 51.0, 32.0, 4.0, body(hood));
        s.rect(mid - 8.0, foot - 60.0, 16.0, 10.0, body(hood));
    } else {
        s.poly(
            &[
                [mid - 9.5, foot - 44.0],
                [mid + 9.5, foot - 44.0],
                [mid - d * 4.0, foot - h - 6.0],
            ],
            body(hood),
        );
    }
    s.circle(
        mid + d * 4.0,
        foot - 42.0,
        1.6,
        body(Color::hex(0x2a_1c_2c)),
    );

    // 장대 끝의 등불. 공격하면 호를 그리며 앞으로 나간다.
    let hand = [mid + d * 6.0, foot - 24.0];
    let mut ang: f32 = -0.75;
    let mut len = 34.0;
    let mut power: f32 = 0.0;
    let holding = p.holding(c);
    let blowing = matches!(holding, Some((k, _)) if matches!(k.hold, Some(Hold::Stream { .. })));
    let hit = p.casting(c).and_then(|(k, t)| {
        k.effects.iter().find_map(|e| match e {
            Effect::Hit { reach, y, h, .. } => Some((k, t, *reach, *y, *h)),
            _ => None,
        })
    });
    if let Some((k, t, _)) = p
        .casting(c)
        .map(|(k, t)| (k, t, ()))
        .filter(|_| hit.is_none())
    {
        // 때리지 않는 스킬은 등불을 치켜든다.
        ang = -1.5;
        power = (t as f32 / k.startup.max(1) as f32).min(1.0);
    }
    if let Some((k, t, reach, y, tall)) = hit {
        // 누르고 있는 동안에는 선딜이 끝난 자세로 머문다.
        let wait = holding.is_some();
        let t = t as f32 + if wait { 0.0 } else { alpha };
        let (su, ac) = (k.startup as f32, k.active as f32);
        let reach = reach as f32;
        let drawn = wait && !blowing;
        if t < su || drawn {
            ang = -0.75 - 1.5 * (t / su).min(1.0);
        } else if blowing {
            // 풀무질: 앞으로 넓어지며 일렁이는 불길
            ang = -0.15 + (time * 0.5).sin() * 0.06;
            len = 44.0;
            power = 1.0;
            let cy = foot - y as f32 - tall as f32 / 2.0;
            for n in 0..9 {
                let q = ((n as f32 / 9.0) + time * 0.045).fract();
                let up = (time * 0.31 + n as f32 * 2.1).sin();
                s.circle(
                    mid + d * (34.0 + (reach - 44.0) * q),
                    cy + up * tall as f32 * 0.34 * q,
                    5.0 + 13.0 * q,
                    FLAME.mix(Color::hex(0xff_6a_3c), q).a(0.62 * (1.15 - q)),
                );
            }
        } else if k.button == Button::Flick {
            // 가볍게 던지는 것: 작은 알갱이 하나가 날아간다
            let q = ((t - su) / (ac + 3.0)).min(1.0);
            ang = -0.5;
            let cy = foot - y as f32 - tall as f32 / 2.0;
            let at = [
                mid + d * (24.0 + (reach - 24.0) * q),
                cy - (q * 3.1).sin() * 9.0,
            ];
            let fade = 1.0 - (q - 0.8).max(0.0) * 4.0;
            if sling {
                s.circle(at[0], at[1], 6.0, Color::hex(0xa8_70_3a).a(fade));
                s.rect(
                    at[0] - 6.0,
                    at[1] - 7.0,
                    12.0,
                    4.0,
                    Color::hex(0x5d_3d_24).a(fade),
                );
            } else {
                s.line([at[0] - d * 13.0, at[1] + 2.0], at, 2.5, PAPER.a(fade));
                s.circle(at[0], at[1], 5.0, Color::hex(0xff_8a_3c).a(fade));
                s.circle(at[0], at[1], 10.0, FLAME.a(0.3 * fade));
            }
        } else {
            let q = ((t - su) / (ac + 3.0)).min(1.0);
            ang = -2.2 + 2.6 * q;
            len = 34.0 + 44.0 * (1.0 - (q * 2.0 - 1.0).abs());
            power = (1.0 - (t - su - ac).max(0.0) / k.recovery as f32).clamp(0.0, 1.0);
            // 판정 길이만큼 빛이 닿는다.
            let cy = foot - y as f32 - tall as f32 / 2.0;
            let half = tall as f32 / 2.0;
            let strong = !k.repeat;
            let col = if strong {
                Color::hex(0xff_8a_3c)
            } else {
                FLAME
            };
            if sling {
                seeds(
                    s,
                    [mid + d * 20.0, foot - 30.0],
                    [mid + d * reach, cy],
                    half,
                    (t - su) / (ac + 5.0),
                    strong,
                );
            } else {
                s.poly(
                    &[
                        [mid + d * 14.0, cy - half * 0.5],
                        [mid + d * reach * 0.7, cy - half],
                        [mid + d * reach, cy],
                        [mid + d * reach * 0.7, cy + half],
                        [mid + d * 14.0, cy + half * 0.5],
                    ],
                    col.a(0.55 * power * power),
                );
                s.poly(
                    &[
                        [mid + d * 30.0, cy - half * 0.2],
                        [mid + d * reach * 0.75, cy - half * 0.5],
                        [mid + d * reach * 0.96, cy],
                        [mid + d * reach * 0.75, cy + half * 0.5],
                        [mid + d * 30.0, cy + half * 0.2],
                    ],
                    WHITE.a(0.6 * power * power),
                );
            }
        }
    }
    if sling {
        // 갈라진 가지와 고무줄. 쏘기 전에 뒤로 당긴다.
        let pull = match holding {
            Some((k, n)) => {
                let most = k.hold.map_or(1, |h| h.most());
                12.0 + 16.0 * n as f32 / most as f32
            }
            None if ang < -0.8 && power < 0.2 => 12.0,
            None => 0.0,
        };
        let (hx, hy) = (mid + d * 15.0, foot - 27.0);
        s.line([hx, hy + 9.0], [hx, hy - 2.0], 4.0, body(hood));
        for up in [-1.0, 1.0] {
            let end = [hx + d * 4.0, hy - 2.0 + up * 8.0];
            s.line([hx, hy - 2.0], end, 3.0, body(hood));
            s.line(end, [hx - d * (4.0 + pull), hy - 2.0], 1.5, body(scarf));
        }
        s.circle(hx - d * (4.0 + pull), hy - 2.0, 3.0, body(lining));
    } else {
        let tip = [hand[0] + d * ang.cos() * len, hand[1] + ang.sin() * len];
        s.line(
            [hand[0] - d * ang.cos() * 14.0, hand[1] - ang.sin() * 14.0],
            tip,
            3.0,
            body(COPPER),
        );
        let lamp = [tip[0], tip[1] + 9.0];
        let pulse = 1.0 + (time * 0.11).sin() * 0.06;
        s.circle(
            lamp[0],
            lamp[1],
            (30.0 + 26.0 * power) * pulse,
            FLAME.a(0.10),
        );
        s.circle(
            lamp[0],
            lamp[1],
            (17.0 + 10.0 * power) * pulse,
            FLAME.a(0.22),
        );
        s.rect(lamp[0] - 5.0, lamp[1] - 6.0, 10.0, 12.0, body(COPPER_DARK));
        s.circle(lamp[0], lamp[1], 4.2, body(Color::hex(0xff_ee_b0)));
    }

    if let Some((k, n)) = holding {
        // 머리 위 막대: 얼마나 오래 눌렀는지
        let f = n as f32 / k.hold.map_or(1, |h| h.most()) as f32;
        let top = foot - h - 14.0;
        s.rect(mid - 23.0, top - 1.0, 46.0, 7.0, INK.a(0.8));
        s.rect(
            mid - 22.0,
            top,
            44.0 * f,
            5.0,
            if f >= 1.0 { WHITE } else { FLAME },
        );
    }

    if p.shield > 0 {
        let blink = if p.shield < 12 && (p.shield / 3) % 2 == 0 {
            0.4
        } else {
            1.0
        };
        let (cx, cy, r) = (mid, foot - h / 2.0, 39.0);
        let ring: Vec<[f32; 2]> = (0..8)
            .map(|i| {
                let a = TAU * i as f32 / 8.0 + time * 0.02;
                [cx + r * a.cos(), cy + r * a.sin()]
            })
            .collect();
        s.poly(&ring, GLASS.a(0.16 * blink));
        for i in 0..8 {
            s.line(ring[i], ring[(i + 1) % 8], 3.0, GLASS.a(0.9 * blink));
        }
    }

    // 머리 위의 상태이상: 이름과 남은 시간
    let mut y = foot - h - 22.0;
    for k in StatusKind::ALL.into_iter().filter(|k| p.has(*k)) {
        let (col, name) = status_look(k);
        let left = p.status[k as usize] as f32 / 60.0;
        s.text(
            mid,
            y,
            14.0,
            Align::Center,
            col,
            format!("{name} {left:.1}"),
        );
        y -= 17.0;
    }
    if p.has(StatusKind::Stone) {
        let on = (cur.tick / 8).is_multiple_of(2);
        for (dir, lit) in [(-1.0, on), (1.0, !on)] {
            let cx = mid + dir * 40.0;
            s.poly(
                &[
                    [cx + dir * 12.0, foot - 28.0],
                    [cx, foot - 38.0],
                    [cx, foot - 18.0],
                ],
                WHITE.a(if lit { 0.95 } else { 0.35 }),
            );
        }
    }
}
