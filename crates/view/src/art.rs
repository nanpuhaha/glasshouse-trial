use std::f32::consts::{PI, TAU};

use gt_core::{
    Content, State,
    content::PatternKind,
    state::{BossMode, Hazard, SwingKind},
};

use crate::{FLOOR, HEIGHT, LEFT, WIDTH, shape::Color, shape::Scene, sx, sy, to_px};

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

fn lerp(a: i32, b: i32, t: f32) -> f32 {
    let (a, b) = (to_px(a), to_px(b));
    a + (b - a) * t
}

pub fn background(s: &mut Scene) {
    s.rect(0.0, 0.0, WIDTH, HEIGHT, Color::hex(0x0d_1b_22));
    for i in 0..6 {
        let f = i as f32;
        s.rect(
            0.0,
            300.0 + f * 52.0,
            WIDTH,
            52.0,
            Color::hex(0x2c_5a_52).a(0.05 + f * 0.035),
        );
    }
    // 유리 너머의 달
    s.circle(930.0, 170.0, 96.0, GLASS.a(0.05));
    s.circle(930.0, 170.0, 62.0, GLASS.a(0.13));
    // 둥근 지붕의 살대
    let rib = PATINA.a(0.30);
    for k in 0..4 {
        let r = 700.0 - k as f32 * 150.0;
        let p: Vec<_> = (0..=28)
            .map(|i| {
                let a = PI * i as f32 / 28.0;
                [640.0 - r * a.cos(), 620.0 - r * 0.86 * a.sin()]
            })
            .collect();
        for w in p.windows(2) {
            s.line(w[0], w[1], if k == 0 { 5.0 } else { 2.0 }, rib);
        }
    }
    for i in 1..8 {
        let a = PI * i as f32 / 8.0;
        s.line(
            [640.0 - 250.0 * a.cos(), 620.0 - 215.0 * a.sin()],
            [640.0 - 700.0 * a.cos(), 620.0 - 602.0 * a.sin()],
            2.0,
            rib,
        );
    }
    // 뒤쪽 화단의 잎 그림자
    for i in 0..22 {
        let x = i as f32 * 61.0;
        let h = 50.0 + ((i * 37) % 60) as f32;
        let leaf = PATINA_DARK.a(0.45);
        s.poly(
            &[[x, FLOOR], [x + 14.0, FLOOR - h], [x + 30.0, FLOOR]],
            leaf,
        );
        s.poly(
            &[
                [x + 18.0, FLOOR],
                [x + 46.0, FLOOR - h * 0.7],
                [x + 44.0, FLOOR],
            ],
            leaf,
        );
    }
}

pub fn stage(s: &mut Scene, c: &Content) {
    s.rect(0.0, FLOOR, WIDTH, HEIGHT - FLOOR, Color::hex(0x1a_2c_30));
    s.rect(0.0, FLOOR, WIDTH, 6.0, PATINA);
    for i in 0..17 {
        s.rect(i as f32 * 80.0, FLOOR + 6.0, 2.0, 16.0, PATINA_DARK);
    }
    let w = c.stage.width as f32;
    for x in [LEFT - 6.0, sx(w)] {
        s.rect(x, 0.0, 6.0, FLOOR, PATINA_DARK);
    }
    for p in &c.stage.platforms {
        let (x, y, w) = (sx(p.x as f32), sy(p.y as f32), p.w as f32);
        for lx in [x + 14.0, x + w - 20.0] {
            s.rect(lx, y + 10.0, 6.0, FLOOR - y - 10.0, COPPER_DARK.a(0.55));
        }
        s.rect(x, y, w, 12.0, COPPER_DARK);
        s.rect(x, y, w, 4.0, COPPER);
    }
}

fn hazard_xy(h: &Hazard, alpha: f32) -> (f32, f32, f32, f32) {
    let back = if h.delay == 0 { 1.0 - alpha } else { 0.0 };
    let x = to_px(h.rect.x) - to_px(h.vx) * back;
    let y = to_px(h.rect.y) - to_px(h.vy) * back;
    (x, y, to_px(h.rect.w), to_px(h.rect.h))
}

/// 예고는 색만이 아니라 모양으로도 구분한다. 차오르는 정도가 남은 시간이다.
pub fn telegraphs(s: &mut Scene, c: &Content, st: &State, alpha: f32) {
    let width = c.stage.width as f32;
    for h in st.hazards.iter().filter(|h| h.delay > 0) {
        let t = (1.0 - (h.delay as f32 - alpha) / h.delay_max as f32).clamp(0.0, 1.0);
        let (x, y, w, ht) = hazard_xy(h, alpha);
        match &c.boss.patterns[h.pattern as usize].kind {
            PatternKind::Wave { .. } => {
                let (from, to) = if h.vx > 0 { (x, width) } else { (x + w, 0.0) };
                let edge = from + (to - from) * t;
                let (a, b) = (from.min(to), from.max(to));
                s.rect(sx(a), sy(ht), b - a, ht, WATER.a(0.13));
                let (a, b) = (from.min(edge), from.max(edge));
                s.rect(sx(a), sy(ht), b - a, ht, WATER.a(0.25));
                s.rect(
                    sx(from.min(to)),
                    sy(ht) - 2.0,
                    (to - from).abs(),
                    2.0,
                    WATER.a(0.8),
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
                        WATER.a(0.8),
                    );
                    s.line(
                        [cx - dir * 6.0, cy + 8.0],
                        [cx + dir * 4.0, cy],
                        3.0,
                        WATER.a(0.8),
                    );
                }
            }
            PatternKind::Drops { .. } => {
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
            PatternKind::Wall { .. } => {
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
        }
    }
}

pub fn hazards(s: &mut Scene, c: &Content, st: &State, alpha: f32) {
    for h in st.hazards.iter().filter(|h| h.delay == 0) {
        let (x, y, w, ht) = hazard_xy(h, alpha);
        match &c.boss.patterns[h.pattern as usize].kind {
            PatternKind::Wave { .. } => {
                let d = h.vx.signum() as f32;
                let (front, back) = if d > 0.0 { (x + w, x) } else { (x, x + w) };
                for i in 1..5 {
                    s.circle(
                        sx(back - d * i as f32 * 20.0),
                        sy(6.0),
                        12.0 - i as f32 * 2.0,
                        WATER.a(0.35 - i as f32 * 0.06),
                    );
                }
                s.poly(
                    &[
                        [sx(back), sy(0.0)],
                        [sx(back + d * w * 0.4), sy(ht * 0.8)],
                        [sx(front), sy(ht)],
                        [sx(front), sy(0.0)],
                    ],
                    WATER,
                );
                s.circle(sx(front - d * 9.0), sy(ht - 9.0), 9.0, GLASS);
                s.circle(sx(front - d * 24.0), sy(ht - 14.0), 6.0, GLASS.a(0.8));
                s.rect(sx(x), sy(6.0), w, 6.0, GLASS.a(0.5));
            }
            PatternKind::Drops { .. } => {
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
            PatternKind::Wall { .. } => {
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
        BossMode::Cast { pattern, .. } => match c.boss.patterns[pattern as usize].kind {
            PatternKind::Wave { .. } => WATER,
            PatternKind::Drops { .. } => CLAY,
            PatternKind::Wall { .. } => VINE,
        },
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

pub fn player(s: &mut Scene, c: &Content, prev: &State, cur: &State, alpha: f32, flash: f32) {
    let p = &cur.player;
    let (w, h) = (c.job.w as f32, c.job.h as f32);
    // 순간 이동한 틱은 사이를 잇지 않고 나온 자리에 그린다.
    let from = if p.jumped_by != 0 { p.x } else { prev.player.x };
    let x = sx(lerp(from, p.x, alpha));
    let foot = sy(lerp(prev.player.y, p.y, alpha));
    let d = p.facing as f32;
    let mid = x + w / 2.0;
    let time = cur.tick as f32 + alpha;
    // 맞은 뒤 잠깐은 깜박여서 무적임을 알린다.
    let ghost = p.invuln > 0 && (cur.tick / 4).is_multiple_of(2);
    let fade = if ghost { 0.45 } else { 1.0 };
    let body = |k: Color| k.mix(WHITE, flash * 0.8).a(fade);

    // 텔레포트 직후 잠깐 떠난 자리와 나온 자리에 불티가 남는다.
    let since = c.job.teleport.cooldown - p.teleport_cd;
    if p.teleport_cd > 0 && since < 14 {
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

    let stride = if p.grounded && p.vx.abs() > 60 {
        (time * 0.42).sin() * 6.0
    } else {
        0.0
    };
    let boots = body(Color::hex(0x3a_2c_3c));
    s.rect(mid - 9.0 + stride, foot - 9.0, 7.0, 9.0, boots);
    s.rect(mid + 2.0 - stride, foot - 9.0, 7.0, 9.0, boots);
    let sway = -to_px(p.vx) * 1.6;
    s.poly(
        &[
            [mid - 8.0, foot - 36.0],
            [mid + 8.0, foot - 36.0],
            [mid + 13.0 + sway.min(0.0) * 0.3, foot - 6.0],
            [mid - 13.0 + sway, foot - 6.0],
        ],
        body(Color::hex(0x8a_4f_7d)),
    );
    s.poly(
        &[
            [mid - 3.0, foot - 34.0],
            [mid + 4.0, foot - 34.0],
            [mid + 5.0, foot - 6.0],
            [mid - 4.0, foot - 6.0],
        ],
        body(Color::hex(0xb7_74_9c)),
    );
    // 목도리와 뾰족한 두건
    s.rect(mid - 9.0, foot - 38.0, 18.0, 6.0, body(FLAME));
    s.poly(
        &[
            [mid - d * 7.0, foot - 37.0],
            [mid - d * 7.0, foot - 32.0],
            [mid - d * 22.0 + sway, foot - 29.0],
        ],
        body(FLAME),
    );
    s.circle(mid, foot - 44.0, 8.5, body(Color::hex(0xf2_d3_b8)));
    s.poly(
        &[
            [mid - 9.5, foot - 44.0],
            [mid + 9.5, foot - 44.0],
            [mid - d * 4.0, foot - h - 6.0],
        ],
        body(Color::hex(0x5b_35_5e)),
    );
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
    let mut power = 0.0;
    if let Some(sw) = p.swing {
        let k = match sw.kind {
            SwingKind::Attack => &c.job.attack,
            SwingKind::Strong => &c.job.strong,
        };
        let t = sw.t as f32 + alpha;
        let (su, ac) = (k.startup as f32, k.active as f32);
        let reach = k.reach as f32;
        if t < su {
            ang = -0.75 - 1.5 * (t / su);
        } else {
            let q = ((t - su) / (ac + 3.0)).min(1.0);
            ang = -2.2 + 2.6 * q;
            len = 34.0 + 44.0 * (1.0 - (q * 2.0 - 1.0).abs());
            power = (1.0 - (t - su - ac).max(0.0) / k.recovery as f32).clamp(0.0, 1.0);
            // 판정 길이만큼 빛이 닿는다.
            let cy = foot - k.y as f32 - k.h as f32 / 2.0;
            let half = k.h as f32 / 2.0;
            let strong = sw.kind == SwingKind::Strong;
            let col = if strong {
                Color::hex(0xff_8a_3c)
            } else {
                FLAME
            };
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
}
