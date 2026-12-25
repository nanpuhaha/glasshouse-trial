use serde::{Deserialize, Serialize};

use crate::{
    Button, Content, Input, Outcome, Rect, State,
    content::PatternKind,
    geom::px,
    state::{BossMode, Buffers, Hazard, SwingKind, SwingState},
};

/// 한 틱에 일어난 일. 소리, 보상, 설명에 쓰며 상태에는 들어가지 않는다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    Jump,
    Dash,
    Teleport,
    Swing { kind: SwingKind },
    ShieldUp,
    ShieldBlock { pattern: u8 },
    PlayerHit { pattern: u8, damage: i32 },
    BossHit { damage: i32 },
    Telegraph { pattern: u8 },
    Overheat,
    End { outcome: Outcome },
}

/// 한 틱 진행한다. 사람, 봇, 학습, 리플레이가 모두 이 함수만 쓴다.
pub fn step(c: &Content, s: &mut State, input: Input) -> Vec<Event> {
    let mut ev = Vec::new();
    if s.outcome.is_some() {
        return ev;
    }
    s.tick += 1;
    player_act(c, s, input, &mut ev);
    player_move(c, s, input);
    boss_act(c, s, &mut ev);
    hazards_move(s);
    player_hits_boss(c, s, &mut ev);
    hazards_hit_player(c, s, &mut ev);
    s.player.prev = input;

    // 같은 틱에 서로 쓰러지면 이긴 것으로 한다.
    s.outcome = if s.boss.hp == 0 {
        Some(Outcome::Win)
    } else if s.player.hp == 0 {
        Some(Outcome::Dead)
    } else if s.tick >= c.stage.time_limit {
        Some(Outcome::Timeout)
    } else {
        None
    };
    if let Some(outcome) = s.outcome {
        ev.push(Event::End { outcome });
    }
    ev
}

fn down(t: &mut i32) {
    *t = (*t - 1).max(0);
}

fn player_act(c: &Content, s: &mut State, input: Input, ev: &mut Vec<Event>) {
    let j = &c.job;
    let p = &mut s.player;
    for t in [
        &mut p.dash_cd,
        &mut p.invuln,
        &mut p.shield,
        &mut p.shield_cd,
        &mut p.teleport_cd,
        &mut p.attack_cd,
        &mut p.strong_cd,
        &mut p.drop,
        &mut p.coyote,
        &mut p.dash,
    ] {
        down(t);
    }
    if p.grounded {
        p.coyote = j.coyote;
        p.air_dash = true;
    }

    let prev = p.prev;
    let Buffers {
        jump,
        dash,
        attack,
        strong,
        shield,
        teleport,
    } = &mut p.buffers;
    for (b, t) in [
        (Button::Jump, jump),
        (Button::Dash, dash),
        (Button::Attack, attack),
        (Button::Strong, strong),
        (Button::Shield, shield),
        (Button::Teleport, teleport),
    ] {
        down(t);
        if input.has(b) && !prev.has(b) {
            *t = j.buffer;
        }
    }

    if let Some(sw) = &mut p.swing {
        sw.t += 1;
        let d = sw.kind.data(c);
        if sw.t >= d.startup + d.active + d.recovery {
            p.swing = None;
        }
    }

    // 보호막은 다른 동작 중에도 켤 수 있다.
    if p.buffers.shield > 0 && p.shield_cd == 0 {
        p.buffers.shield = 0;
        p.shield = j.shield.ticks;
        p.shield_cd = j.shield.cooldown;
        ev.push(Event::ShieldUp);
    }

    // 대시는 공격을 끊고 나간다. 공중에서는 한 번만.
    if p.buffers.dash > 0 && p.dash_cd == 0 && p.dash == 0 && (p.grounded || p.air_dash) {
        p.buffers.dash = 0;
        p.dash = j.dash.ticks;
        p.dash_cd = j.dash.cooldown;
        p.dash_dir = if input.dir() != 0 {
            input.dir()
        } else {
            p.facing
        };
        p.facing = p.dash_dir;
        p.air_dash = false;
        p.swing = None;
        p.vy = 0;
        ev.push(Event::Dash);
    }

    // 텔레포트도 공격을 끊는다. 지나는 자리의 공격에는 닿지 않지만, 나온 자리에서는 맞을 수 있다.
    p.jumped_by = 0;
    if p.buffers.teleport > 0 && p.teleport_cd == 0 && p.dash == 0 {
        p.buffers.teleport = 0;
        p.teleport_cd = j.teleport.cooldown;
        if input.dir() != 0 {
            p.facing = input.dir();
        }
        p.swing = None;
        let to = (p.x + p.facing * px(j.teleport.distance)).clamp(0, px(c.stage.width - j.w));
        p.jumped_by = to - p.x;
        p.x = to;
        ev.push(Event::Teleport);
    }

    if p.dash == 0 && p.swing.is_none() {
        if input.dir() != 0 {
            p.facing = input.dir();
        }
        let kind = if p.buffers.strong > 0 && p.strong_cd == 0 {
            p.buffers.strong = 0;
            p.strong_cd = j.strong.cooldown;
            Some(SwingKind::Strong)
        } else if p.buffers.attack > 0 && p.attack_cd == 0 {
            p.buffers.attack = 0;
            p.attack_cd = j.attack.cooldown;
            Some(SwingKind::Attack)
        } else {
            None
        };
        if let Some(kind) = kind {
            p.swing = Some(SwingState {
                kind,
                t: 0,
                hit: false,
            });
            ev.push(Event::Swing { kind });
        }
    }

    if p.buffers.jump > 0 && p.dash == 0 {
        let on_platform = p.grounded && p.y > 0;
        if input.has(Button::Down) && on_platform {
            p.buffers.jump = 0;
            p.drop = 12;
            p.grounded = false;
            p.coyote = 0;
        } else if p.coyote > 0 {
            p.buffers.jump = 0;
            p.vy = j.jump_speed;
            p.grounded = false;
            p.coyote = 0;
            ev.push(Event::Jump);
        }
    }
}

fn player_move(c: &Content, s: &mut State, input: Input) {
    let j = &c.job;
    let p = &mut s.player;
    if p.dash > 0 {
        p.vx = p.dash_dir * j.dash.speed;
        p.vy = 0;
    } else {
        let limit = match p.swing {
            Some(sw) if p.grounded => j.run_speed * sw.kind.data(c).move_permille / 1000,
            _ => j.run_speed,
        };
        let accel = if p.grounded {
            j.ground_accel
        } else {
            j.air_accel
        };
        let want = input.dir() * limit;
        // 대시가 끝나면 미끄러지지 않고 달리기 속도로 돌아온다.
        p.vx = p.vx.clamp(-j.run_speed, j.run_speed);
        p.vx += (want - p.vx).clamp(-accel, accel);
        if !input.has(Button::Jump) && p.vy > j.jump_cut_speed {
            p.vy = j.jump_cut_speed;
        }
        p.vy = (p.vy - j.gravity).max(-j.max_fall);
    }

    let max_x = px(c.stage.width - j.w);
    p.x += p.vx;
    if p.x < 0 || p.x > max_x {
        p.x = p.x.clamp(0, max_x);
        p.vx = 0;
    }

    let old_y = p.y;
    p.y += p.vy;
    p.grounded = false;
    if p.vy <= 0 {
        let mut floor = 0;
        if p.drop == 0 {
            for f in &c.stage.platforms {
                let over = p.x < px(f.x + f.w) && p.x + px(j.w) > px(f.x);
                if over && old_y >= px(f.y) {
                    floor = floor.max(px(f.y));
                }
            }
        }
        if p.y <= floor {
            p.y = floor;
            // 대시 중에는 높이가 그대로라 서 있는지만 확인한다.
            p.vy = 0;
            p.grounded = true;
        }
    }
    let max_y = px(c.stage.ceiling - j.h);
    if p.y > max_y {
        p.y = max_y;
        p.vy = p.vy.min(0);
    }
}

fn boss_act(c: &Content, s: &mut State, ev: &mut Vec<Event>) {
    let b = &c.boss;
    match s.boss.mode {
        BossMode::Idle { left } if left > 1 => {
            let d = s.boss.target_x - s.boss.x;
            s.boss.x += d.clamp(-b.walk_speed, b.walk_speed);
            s.boss.mode = BossMode::Idle { left: left - 1 };
        }
        BossMode::Idle { .. } => cast(c, s, ev),
        BossMode::Cast { pattern, left } => {
            s.boss.mode = if left > 1 {
                BossMode::Cast {
                    pattern,
                    left: left - 1,
                }
            } else {
                BossMode::Recover {
                    left: b.patterns[pattern as usize].recover,
                }
            };
        }
        BossMode::Recover { left } => {
            if left > 1 {
                s.boss.mode = BossMode::Recover { left: left - 1 };
            } else if s.boss.casts >= b.overheat.every {
                s.boss.casts = 0;
                s.boss.mode = BossMode::Overheat {
                    left: b.overheat.ticks,
                };
                ev.push(Event::Overheat);
            } else {
                idle(c, s);
            }
        }
        BossMode::Overheat { left } => {
            if left > 1 {
                s.boss.mode = BossMode::Overheat { left: left - 1 };
            } else {
                idle(c, s);
            }
        }
    }
}

fn idle(c: &Content, s: &mut State) {
    let b = &c.boss;
    s.boss.target_x = s
        .rng
        .range(px(b.margin), px(c.stage.width - b.margin - b.w));
    s.boss.mode = BossMode::Idle {
        left: b.phases[s.phase(c)].gap,
    };
}

fn cast(c: &Content, s: &mut State, ev: &mut Vec<Event>) {
    let phase = &c.boss.phases[s.phase(c)];
    let pattern = match s.boss.forced.take() {
        Some(p) => p,
        None => pick(c, s),
    };
    let pat = &c.boss.patterns[pattern as usize];
    let delay = (pat.telegraph * phase.telegraph_permille / 1000).max(1);
    s.boss.last = Some(pattern);
    s.boss.casts += 1;
    s.boss.mode = BossMode::Cast {
        pattern,
        left: delay,
    };
    ev.push(Event::Telegraph { pattern });

    let width = px(c.stage.width);
    let mut add = |rect: Rect, vx: i32, vy: i32, active: i32| {
        s.hazards.push(Hazard {
            rect,
            vx,
            vy,
            delay,
            delay_max: delay,
            active,
            damage: pat.damage,
            pattern,
        });
    };
    match &pat.kind {
        PatternKind::Wave { w, h, speed } => {
            let mid = s.boss.x + px(c.boss.w) / 2;
            let (w, h) = (px(*w), px(*h));
            add(
                Rect::new(mid, 0, w, h),
                *speed,
                0,
                (width - mid) / speed + 1,
            );
            add(Rect::new(mid - w, 0, w, h), -speed, 0, mid / speed + 1);
        }
        PatternKind::Drops { count, w, h, speed } => {
            let slots = c.stage.width / w;
            let mine = ((s.player.x + px(c.job.w) / 2) / px(*w)).clamp(0, slots - 1);
            let mut free: Vec<i32> = (0..slots).filter(|i| *i != mine).collect();
            let mut chosen = vec![mine];
            while chosen.len() < *count as usize && !free.is_empty() {
                let i = s.rng.below(free.len() as u32) as usize;
                chosen.push(free.swap_remove(i));
            }
            let active = px(c.stage.ceiling) / speed + 1;
            for i in chosen {
                add(
                    Rect::new(px(i * w), px(c.stage.ceiling), px(*w), px(*h)),
                    0,
                    -speed,
                    active,
                );
            }
        }
        PatternKind::Wall { w, speed, gaps } => {
            let from_left = s.rng.below(2) == 0;
            let (gy, gh) = gaps[s.rng.below(gaps.len() as u32) as usize];
            let (x, vx) = if from_left {
                (px(-w), *speed)
            } else {
                (width, -speed)
            };
            let active = (width + px(*w)) / speed + 1;
            if gy > 0 {
                add(Rect::new(x, 0, px(*w), px(gy)), vx, 0, active);
            }
            if gy + gh < c.stage.ceiling {
                let top = c.stage.ceiling - gy - gh;
                add(Rect::new(x, px(gy + gh), px(*w), px(top)), vx, 0, active);
            }
        }
    }
}

/// 비중대로 뽑되, 다른 패턴이 있으면 같은 것을 잇달아 내지 않는다.
fn pick(c: &Content, s: &mut State) -> u8 {
    let phase = &c.boss.phases[s.phase(c)];
    let all: Vec<(u8, u32)> = phase
        .weights
        .iter()
        .filter_map(|(id, w)| c.pattern_index(id).map(|i| (i as u8, *w)))
        .collect();
    let mut pool: Vec<_> = all
        .iter()
        .copied()
        .filter(|(i, _)| Some(*i) != s.boss.last)
        .collect();
    if pool.iter().all(|(_, w)| *w == 0) {
        pool = all;
    }
    let mut roll = s.rng.below(pool.iter().map(|p| p.1).sum());
    for (i, w) in &pool {
        if roll < *w {
            return *i;
        }
        roll -= w;
    }
    pool[0].0
}

fn hazards_move(s: &mut State) {
    s.hazards.retain_mut(|h| {
        if h.delay > 0 {
            h.delay -= 1;
            return true;
        }
        h.rect.x += h.vx;
        h.rect.y += h.vy;
        h.active -= 1;
        h.active > 0
    });
}

fn player_hits_boss(c: &Content, s: &mut State, ev: &mut Vec<Event>) {
    let Some(hit) = s.swing_rect(c) else { return };
    let boss = s.boss_rect(c);
    let hot = s.overheated();
    let Some(sw) = s.player.swing.as_mut() else {
        return;
    };
    if sw.hit || !hit.overlaps(&boss) {
        return;
    }
    sw.hit = true;
    let mut damage = sw.kind.data(c).damage;
    if hot {
        damage = damage * c.boss.overheat.damage_permille / 1000;
    }
    s.boss.hp = (s.boss.hp - damage).max(0);
    ev.push(Event::BossHit { damage });
}

fn hazards_hit_player(c: &Content, s: &mut State, ev: &mut Vec<Event>) {
    if s.player.invuln > 0 {
        return;
    }
    let body = s.player_rect(c);
    let Some(h) = s
        .hazards
        .iter()
        .find(|h| h.delay == 0 && h.rect.overlaps(&body))
        .copied()
    else {
        return;
    };
    let p = &mut s.player;
    if p.shield > 0 {
        p.shield = 0;
        p.invuln = c.job.block_invuln;
        ev.push(Event::ShieldBlock { pattern: h.pattern });
        return;
    }
    p.hp = (p.hp - h.damage).max(0);
    p.hits_taken += 1;
    p.invuln = c.job.hurt_invuln;
    p.swing = None;
    let away = match h.vx.signum() {
        0 => -p.facing,
        d => d,
    };
    p.vx = away * c.job.knockback;
    ev.push(Event::PlayerHit {
        pattern: h.pattern,
        damage: h.damage,
    });
}
