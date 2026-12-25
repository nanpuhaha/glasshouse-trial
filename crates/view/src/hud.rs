use gt_core::{Content, State, TICKS_PER_SEC};

use crate::{
    FLOOR, WIDTH,
    shape::{Align, Color, Scene},
    sx, sy, to_px,
};

const INK: Color = Color::hex(0x10_18_1c);
const PAPER: Color = Color::hex(0xe9_f3_ee);
const DIM: Color = Color::hex(0x9d_b5_af);

fn frame_of(s: &mut Scene, r: &gt_core::Rect, c: Color) {
    let (x, y, w, h) = (to_px(r.x), to_px(r.y), to_px(r.w), to_px(r.h));
    s.frame(sx(x), sy(y + h), w, h, 2.0, c);
}

pub fn boxes(s: &mut Scene, c: &Content, st: &State) {
    frame_of(s, &st.player_rect(c), Color::hex(0x5c_f0_9a));
    frame_of(s, &st.boss_rect(c), Color::hex(0xff_f0_5c));
    for h in &st.hazards {
        frame_of(
            s,
            &h.rect,
            if h.delay == 0 {
                Color::hex(0xff_3c_5a)
            } else {
                Color::hex(0xff_3c_5a).a(0.4)
            },
        );
    }
    if let Some(r) = st.swing_rect(c) {
        frame_of(s, &r, Color::hex(0xff_ff_ff));
    }
}

pub fn hud(s: &mut Scene, c: &Content, st: &State, keys: &[String; 5]) {
    // 보스 체력
    let (x, y, w) = (240.0, 26.0, 800.0);
    s.rect(x - 3.0, y - 3.0, w + 6.0, 20.0, INK.a(0.85));
    let f = st.boss.hp as f32 / c.boss.hp as f32;
    s.rect(x, y, w * f, 14.0, Color::hex(0xe0_6a_52));
    for ph in c.boss.phases.iter().skip(1) {
        s.rect(
            x + w * ph.hp_permille as f32 / 1000.0 - 1.0,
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

    // 등불잡이 체력
    let (x, y) = (60.0, FLOOR + 44.0);
    let p = &st.player;
    s.text(x, y - 8.0, 18.0, Align::Left, PAPER, &c.job.name);
    s.text(
        x + 280.0,
        y - 8.0,
        16.0,
        Align::Right,
        DIM,
        format!("{} / {}", p.hp, c.job.hp),
    );
    s.rect(x - 3.0, y + 5.0, 286.0, 24.0, INK.a(0.85));
    let f = p.hp as f32 / c.job.hp as f32;
    let col = if f > 0.35 {
        Color::hex(0x6f_d0_8c)
    } else {
        Color::hex(0xff_7a_5c)
    };
    s.rect(x, y + 8.0, 280.0 * f, 18.0, col);

    // 스킬 칸
    let j = &c.job;
    let cells = [
        ("공격", p.attack_cd, j.attack.cooldown),
        ("강공격", p.strong_cd, j.strong.cooldown),
        ("대시", p.dash_cd, j.dash.cooldown),
        ("텔레포트", p.teleport_cd, j.teleport.cooldown),
        ("보호막", p.shield_cd, j.shield.cooldown),
    ];
    for (i, ((name, cd, max), key)) in cells.iter().zip(keys).enumerate() {
        let x = 370.0 + i as f32 * 90.0;
        let y = FLOOR + 32.0;
        let ready = *cd == 0;
        s.rect(
            x,
            y,
            84.0,
            44.0,
            if ready { Color::hex(0x35_61_58) } else { INK },
        );
        if !ready {
            let f = 1.0 - *cd as f32 / (*max).max(1) as f32;
            s.rect(x, y, 84.0 * f, 44.0, Color::hex(0x35_61_58).a(0.45));
        }
        s.text(
            x + 42.0,
            y + 14.0,
            15.0,
            Align::Center,
            if ready { PAPER } else { DIM },
            *name,
        );
        let under = if ready {
            key.clone()
        } else {
            format!("{:.1}", *cd as f32 / TICKS_PER_SEC as f32)
        };
        s.text(x + 42.0, y + 33.0, 14.0, Align::Center, DIM, under);
    }
}
