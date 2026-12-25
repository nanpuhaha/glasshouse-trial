use gt_core::{Button, Content, State, TICKS_PER_SEC, content::StatusKind};

use crate::{
    FLOOR, WIDTH,
    shape::{Align, Color, Scene},
    sx, sy, to_px,
};

const INK: Color = Color::hex(0x10_18_1c);
const PAPER: Color = Color::hex(0xe9_f3_ee);
const FLAME: Color = Color::hex(0xff_c4_5e);
const DIM: Color = Color::hex(0x9d_b5_af);

fn frame_of(s: &mut Scene, r: &gt_core::Rect, c: Color) {
    let (x, y, w, h) = (to_px(r.x), to_px(r.y), to_px(r.w), to_px(r.h));
    s.frame(sx(x), sy(y + h), w, h, 2.0, c);
}

pub fn boxes(s: &mut Scene, c: &Content, st: &State) {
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
            (x + w / 2.0).clamp(60.0, WIDTH - 60.0),
            (y + tall / 2.0).clamp(110.0, FLOOR - 14.0),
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
        let cd = p.skill_cd[i];
        cell(
            s,
            i,
            0,
            &k.name,
            &keys[k.button as usize],
            cd,
            k.cooldown,
            poor || sealed,
        );
    }
    let m = &c.job.moves;
    let potion = c.rules.potion.cooldown;
    let moves = [
        ("물약", Button::Potion, p.cd.potion, Some(potion)),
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

#[allow(clippy::too_many_arguments)]
fn cell(s: &mut Scene, i: usize, row: usize, name: &str, key: &str, cd: i32, max: i32, off: bool) {
    let (w, h) = (128.0, 42.0);
    let x = 336.0 + i as f32 * (w + 5.0);
    let y = FLOOR + 14.0 + row as f32 * (h + 6.0);
    let on = Color::hex(0x35_61_58);
    let ready = cd == 0 && !off;
    s.rect(x, y, w, h, if ready { on } else { INK });
    if cd > 0 {
        let f = 1.0 - cd as f32 / max.max(1) as f32;
        s.rect(x, y, w * f, h, on.a(0.45));
    }
    let col = if ready { PAPER } else { DIM };
    s.text(x + w / 2.0, y + 13.0, 14.0, Align::Center, col, name);
    let under = if cd > 0 {
        format!("{:.1}", cd as f32 / TICKS_PER_SEC as f32)
    } else {
        key.to_string()
    };
    s.text(x + w / 2.0, y + 31.0, 13.0, Align::Center, DIM, under);
}
