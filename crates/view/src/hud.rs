use gt_core::{
    Button, Content, State, TICKS_PER_SEC,
    content::{Effect, StatusKind},
    state::BossMode,
};

use crate::{
    FLOOR, WIDTH,
    shape::{Align, Color, Scene},
    sx, sy, to_px,
};

pub const INK: Color = Color::hex(0x10_18_1c);
pub const PAPER: Color = Color::hex(0xe9_f3_ee);
const FLAME: Color = Color::hex(0xff_c4_5e);
const DIM: Color = Color::hex(0x9d_b5_af);

fn frame_of(s: &mut Scene, r: &gt_core::Rect, c: Color) {
    let (x, y, w, h) = (to_px(r.x), to_px(r.y), to_px(r.w), to_px(r.h));
    s.frame(sx(x), sy(y + h), w, h, 2.0, c);
}

pub fn boxes(s: &mut Scene, c: &Content, st: &State, cam: [f32; 2]) {
    frame_of(s, &st.player_rect(c), Color::hex(0x5c_f0_9a));
    frame_of(s, &st.boss_rect(c), Color::hex(0xff_f0_5c));
    // 전조는 노란 얇은 테두리와 남은 틱, 판정은 붉은 굵은 테두리로 가른다.
    for h in st.hazards.iter().filter(|h| h.seen()) {
        let (x, y) = (sx(to_px(h.rect.x)), sy(to_px(h.rect.y + h.rect.h)));
        let (w, tall) = (to_px(h.rect.w), to_px(h.rect.h));
        let (left, thick, col) = if h.live() {
            (h.active, 4.0, Color::hex(0xff_3c_5a))
        } else {
            (h.delay, 1.5, Color::hex(0xff_d8_4a))
        };
        s.frame(x, y, w, tall, thick, col);
        if h.live() {
            s.rect(x, y, w, tall, col.a(0.25));
        }
        s.text(
            (x + w / 2.0).clamp(cam[0] + 60.0, cam[0] + WIDTH - 60.0),
            (y + tall / 2.0).clamp(110.0 - cam[1], FLOOR - 14.0 - cam[1]),
            14.0,
            Align::Center,
            col,
            format!("{} {left}", if h.live() { "판정" } else { "전조" }),
        );
    }
    if let Some(r) = st.swing_rect(c) {
        frame_of(s, &r, Color::hex(0xff_ff_ff));
    }
}

/// 화면 밖의 보스와 다가오는 공격을 가장자리에 알린다.
pub fn markers(s: &mut Scene, c: &Content, st: &State, cam: [f32; 2]) {
    let mut arrow = |x: f32, y: f32, dir: [f32; 2], size: f32, col: Color| {
        let n = [-dir[1], dir[0]];
        let at = |f: f32, g: f32| {
            [
                x + dir[0] * f * size + n[0] * g * size,
                y + dir[1] * f * size + n[1] * g * size,
            ]
        };
        s.poly(&[at(1.0, 0.0), at(-0.6, 0.8), at(-0.6, -0.8)], col);
    };
    let b = st.boss_rect(c);
    let (l, r) = (to_px(b.x) - cam[0], to_px(b.right()) - cam[0]);
    let low = to_px(b.top()) - cam[1] < 0.0;
    let mid = (l + r) / 2.0;
    let boss = Color::hex(0xf3_a6_c8);
    let mut label = None;
    if low {
        arrow(
            mid.clamp(40.0, WIDTH - 40.0),
            FLOOR - 22.0,
            [0.0, 1.0],
            16.0,
            boss,
        );
        label = Some((mid.clamp(60.0, WIDTH - 60.0), FLOOR - 50.0));
    } else if r < 0.0 {
        arrow(26.0, FLOOR - 90.0, [-1.0, 0.0], 18.0, boss);
        label = Some((60.0, FLOOR - 122.0));
    } else if l > WIDTH {
        arrow(WIDTH - 26.0, FLOOR - 90.0, [1.0, 0.0], 18.0, boss);
        label = Some((WIDTH - 60.0, FLOOR - 122.0));
    }
    // 화면 밖에서 이쪽으로 오고 있는 공격. 가까울수록 크게 보인다.
    let pulse = 0.6 + 0.4 * ((st.tick as f32) * 0.25).sin().abs();
    for h in st.hazards.iter().filter(|h| h.live() && h.vx != 0) {
        let (x, w) = (to_px(h.rect.x) - cam[0], to_px(h.rect.w));
        let y = (FLOOR - (to_px(h.rect.y) - cam[1]) - 18.0).clamp(120.0, FLOOR - 18.0);
        let (side, gap) = if x > WIDTH && h.vx < 0 {
            (1.0, x - WIDTH)
        } else if x + w < 0.0 && h.vx > 0 {
            (-1.0, -(x + w))
        } else {
            continue;
        };
        let size = 12.0 + 12.0 * (1.0 - (gap / 900.0).min(1.0));
        let ex = if side > 0.0 { WIDTH - 24.0 } else { 24.0 };
        arrow(ex, y, [-side, 0.0], size, Color::hex(0xff_5a_4a).a(pulse));
    }
    if let Some((x, y)) = label {
        let far = (to_px(b.center_x()) - to_px(st.player.x)).abs() as i32;
        s.text(x, y, 14.0, Align::Center, boss, format!("보스 {far}"));
    }
}

/// 맵 전체와 지금 보이는 자리. 맵이 화면보다 넓을 때만 그린다.
pub fn map(s: &mut Scene, c: &Content, st: &State, cam: [f32; 2]) {
    if c.stage.width <= WIDTH as i32 {
        return;
    }
    let (w, x, top) = (250.0, 1010.0, 152.0);
    let k = w / c.stage.width as f32;
    let h = c.stage.ceiling as f32 * k;
    let (mx, my) = (|v: f32| x + v * k, |v: f32| top + h - v * k);
    s.rect(x - 4.0, top - 4.0, w + 8.0, h + 8.0, INK.a(0.72));
    s.rect(
        mx(cam[0]),
        my(cam[1] + FLOOR),
        WIDTH * k,
        FLOOR * k,
        PAPER.a(0.10),
    );
    for l in c.stage.lines.iter().filter(|l| !l.is_wall()) {
        let (a, b) = l.ends();
        s.line(
            [mx(a.0 as f32), my(a.1 as f32)],
            [mx(b.0 as f32), my(b.1 as f32)],
            1.5,
            DIM.a(0.8),
        );
    }
    let bx = to_px(st.boss_rect(c).center_x());
    s.circle(mx(bx), my(30.0), 5.0, Color::hex(0xf3_a6_c8));
    let p = &st.player;
    s.circle(mx(to_px(p.x)), my(to_px(p.y) + 20.0), 4.0, FLAME);
}

pub fn hud(s: &mut Scene, c: &Content, st: &State, keys: &[String; Button::COUNT]) {
    // 보스 체력
    let (x, y, w) = (240.0, 26.0, 800.0);
    s.rect(x - 3.0, y - 3.0, w + 6.0, 20.0, INK.a(0.85));
    let f = st.boss.hp as f32 / c.boss.hp as f32;
    s.rect(x, y, w * f, 14.0, Color::hex(0xe0_6a_52));
    for ph in c.boss.phases.iter().skip(1) {
        s.rect(
            x + w * ph.hp as f32 / 1000.0 - 1.0,
            y - 3.0,
            2.0,
            20.0,
            PAPER.a(0.8),
        );
    }
    s.text(x, y + 32.0, 19.0, Align::Left, PAPER, &c.boss.name);
    s.text(
        x + w,
        y + 32.0,
        17.0,
        Align::Right,
        DIM,
        format!("{} / {}", st.boss.hp, c.boss.hp),
    );
    let left = c.stage.time_limit.saturating_sub(st.tick) / TICKS_PER_SEC;
    s.text(
        WIDTH / 2.0,
        y + 32.0,
        19.0,
        Align::Center,
        if left < 20 {
            Color::hex(0xff_8a_6a)
        } else {
            PAPER
        },
        format!("{}:{:02}", left / 60, left % 60),
    );

    timers(s, c, st);
    if st.prep > 0 {
        let left = (st.prep as u32).div_ceil(TICKS_PER_SEC);
        s.text(WIDTH / 2.0, 150.0, 22.0, Align::Center, PAPER, "준비하세요");
        s.text(
            WIDTH / 2.0,
            200.0,
            54.0,
            Align::Center,
            FLAME,
            left.to_string(),
        );
    }

    s.rect(0.0, FLOOR + 6.0, WIDTH, 110.0, Color::hex(0x14_22_27));
    s.rect(0.0, FLOOR + 6.0, WIDTH, 2.0, Color::hex(0x2f_5c_55));

    // 등불잡이: 데스카운트, 체력, MP, 불씨
    let (x, y, w) = (24.0, FLOOR + 16.0, 290.0);
    let p = &st.player;
    s.text(x, y + 6.0, 17.0, Align::Left, PAPER, &c.job.name);
    for i in 0..c.rules.lives {
        let on = i < p.lives;
        let cx = x + w - 8.0 - i as f32 * 20.0;
        s.circle(cx, y + 6.0, 7.0, if on { FLAME } else { INK });
        if on {
            s.circle(cx, y + 6.0, 3.0, PAPER);
        }
    }
    let low = p.hp * 100 < c.spec.hp * 35;
    let bars = [
        (
            "체력",
            p.hp,
            c.spec.hp,
            if low {
                Color::hex(0xff_7a_5c)
            } else {
                Color::hex(0x5f_b8_7a)
            },
        ),
        ("MP", p.mp, c.spec.mp, Color::hex(0x5a_94_d8)),
        (
            c.job.gauge_name.as_str(),
            p.gauge,
            c.job.gauge_max,
            Color::hex(0xe8_9a_3c),
        ),
    ];
    let mut by = y + 18.0;
    for (n, (name, v, max, col)) in bars.into_iter().enumerate() {
        let h = if n == 0 { 22.0 } else { 17.0 };
        s.rect(x - 2.0, by - 2.0, w + 4.0, h + 4.0, INK.a(0.85));
        s.rect(x, by, w * v as f32 / max.max(1) as f32, h, col);
        s.text(x + 6.0, by + h / 2.0, 13.0, Align::Left, PAPER, name);
        s.text(
            x + w - 6.0,
            by + h / 2.0,
            13.0,
            Align::Right,
            PAPER,
            format!("{v} / {max}"),
        );
        by += h + 5.0;
    }

    // 스킬 칸 두 줄: 위는 스킬, 아래는 이동기와 물약
    let sealed = p.has(StatusKind::Seal);
    for (i, k) in c.job.skills.iter().enumerate() {
        let poor = p.mp < k.mp || p.gauge < k.gauge;
        // 하나라도 모아 두었으면 쓸 수 있다.
        let cd = if p.stock[i] > 0 { 0 } else { p.skill_cd[i] };
        cell(
            s,
            i,
            0,
            &k.name,
            &keys[k.button as usize],
            cd,
            k.cooldown,
            poor || (sealed && k.button != Button::Attack),
        );
        if k.charges > 1 {
            let (x, y) = spot(i, 0);
            for n in 0..k.charges {
                let col = if n < p.stock[i] { FLAME } else { INK.a(0.9) };
                s.circle(x + CELL - 7.0 - n as f32 * 9.0, y + 32.0, 3.2, col);
            }
        }
    }
    let m = &c.job.moves;
    let potion = c.rules.potion.cooldown;
    let moves = [
        ("물약", Button::Potion, p.cd.potion, Some(potion)),
        (
            "이슬병",
            Button::Cleanse,
            p.cd.cleanse,
            Some(c.rules.cleanse.cooldown),
        ),
        (
            "텔레포트",
            Button::Teleport,
            p.cd.teleport,
            m.teleport.map(|t| t.cooldown),
        ),
        ("대시", Button::Dash, p.cd.dash, m.dash.map(|t| t.cooldown)),
        (
            "윗점프",
            Button::Up,
            p.cd.up_jump,
            m.up_jump.map(|t| t.cooldown),
        ),
        (
            "더블 점프",
            Button::Jump,
            p.cd.double_jump,
            m.double_jump.map(|t| t.cooldown),
        ),
        (
            "아래 점프",
            Button::Down,
            p.cd.down_jump,
            m.down_jump.map(|t| t.cooldown),
        ),
    ];
    let have = moves
        .into_iter()
        .filter_map(|(n, b, cd, max)| Some((n, b, cd, max?)));
    for (i, (name, b, cd, max)) in have.enumerate() {
        let jump = &keys[Button::Jump as usize];
        let key = match b {
            Button::Up | Button::Down => format!("{}+{jump}", keys[b as usize]),
            Button::Jump => format!("{jump} 두 번"),
            _ => keys[b as usize].clone(),
        };
        cell(s, i, 1, name, &key, cd, max, false);
    }
}

/// 남은 시간 이름표. 보스의 것은 체력 아래, 내 것은 체력 칸 바로 위에 놓는다.
fn timers(s: &mut Scene, c: &Content, st: &State) {
    let violet = Color::hex(0xb4_9f_e8);
    let mut boss = Vec::new();
    if let BossMode::Overheat { left } = st.boss.mode {
        boss.push(("과열", left, c.boss.overheat.ticks, Color::hex(0xff_8a_6a)));
    }
    let bind = c.job.skills.iter().find_map(|k| {
        k.effects.iter().find_map(|e| match e {
            Effect::Bind {
                ticks,
                resist,
                stretch,
            } => Some((ticks * (1000 + stretch) / 1000, *resist)),
            _ => None,
        })
    });
    if let Some((ticks, resist)) = bind {
        if st.boss.bound > 0 {
            boss.push(("묶임", st.boss.bound, ticks, violet));
        } else if st.boss.bind_resist > 0 {
            boss.push(("묶기 저항", st.boss.bind_resist, resist, DIM));
        }
    }
    let wide = boss.len() as f32 * 128.0 - 8.0;
    for (i, (name, left, max, col)) in boss.into_iter().enumerate() {
        chip(
            s,
            WIDTH / 2.0 - wide / 2.0 + i as f32 * 128.0,
            70.0,
            name,
            left,
            max,
            col,
        );
    }
    let p = &st.player;
    let mut mine = Vec::new();
    if p.buff > 0 {
        let k = c.job.skills.iter().find_map(|k| {
            k.effects.iter().find_map(|e| match e {
                Effect::Buff { ticks, .. } => {
                    let full = *ticks as i64 * (1000 + c.spec.buff_time) as i64 / 1000;
                    Some((k.name.as_str(), full as i32))
                }
                _ => None,
            })
        });
        if let Some((name, full)) = k {
            mine.push((name, p.buff, full, FLAME));
        }
    }
    if p.shield > 0 {
        mine.push(("보호", p.shield, p.shield.max(45), Color::hex(0xbf_e8_e0)));
    }
    if p.clean > 0 {
        let full = c.rules.cleanse.guard;
        mine.push(("맑음", p.clean, full, Color::hex(0x8f_d8_f0)));
    }
    if p.invuln > 60 {
        mine.push(("무적", p.invuln, p.invuln.max(150), PAPER));
    }
    for (i, (name, left, max, col)) in mine.into_iter().enumerate() {
        chip(
            s,
            22.0 + i as f32 * 128.0,
            FLOOR - 26.0,
            name,
            left,
            max,
            col,
        );
    }
}

fn chip(s: &mut Scene, x: f32, y: f32, name: &str, left: i32, max: i32, col: Color) {
    let w = 120.0;
    s.rect(x, y, w, 22.0, INK.a(0.85));
    s.rect(
        x,
        y + 19.0,
        w * (left as f32 / max.max(1) as f32).min(1.0),
        3.0,
        col,
    );
    s.text(x + 7.0, y + 10.0, 13.0, Align::Left, col, name);
    let sec = format!("{:.1}", left as f32 / TICKS_PER_SEC as f32);
    s.text(x + w - 7.0, y + 10.0, 14.0, Align::Right, PAPER, sec);
}

const CELL: f32 = 88.0;

fn spot(i: usize, row: usize) -> (f32, f32) {
    (
        336.0 + i as f32 * (CELL + 5.0),
        FLOOR + 14.0 + row as f32 * 48.0,
    )
}

#[allow(clippy::too_many_arguments)]
fn cell(s: &mut Scene, i: usize, row: usize, name: &str, key: &str, cd: i32, max: i32, off: bool) {
    let (w, h) = (CELL, 42.0);
    let (x, y) = spot(i, row);
    let on = Color::hex(0x35_61_58);
    let ready = cd == 0 && !off;
    s.rect(x, y, w, h, if ready { on } else { INK });
    if cd > 0 {
        let f = 1.0 - cd as f32 / max.max(1) as f32;
        s.rect(x, y, w * f, h, on.a(0.45));
    }
    let col = if ready { PAPER } else { DIM };
    s.text(x + w / 2.0, y + 13.0, 12.5, Align::Center, col, name);
    let under = if cd > 0 {
        format!("{:.1}", cd as f32 / TICKS_PER_SEC as f32)
    } else {
        key.to_string()
    };
    s.text(x + w / 2.0, y + 31.0, 12.0, Align::Center, DIM, under);
}
