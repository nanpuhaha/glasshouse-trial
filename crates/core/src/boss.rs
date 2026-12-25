//! 데이터로 적은 패턴을 전조와 판정으로 펼치는 보스 엔진.
use crate::{
    Content, Event, Rect, State,
    content::{Damage, Shape},
    geom::{px, vel},
    skill,
    state::{BossMode, Hazard},
};

pub fn act(c: &Content, s: &mut State, ev: &mut Vec<Event>) {
    let b = &c.boss;
    let phase = s.phase_by_hp(c) as u8;
    if phase > s.boss.phase {
        s.boss.phase = phase;
        s.boss.queued = b.phases[phase as usize]
            .enter
            .as_ref()
            .and_then(|id| c.pattern_index(id))
            .map(|i| i as u8);
        ev.push(Event::Phase { phase });
    }
    s.boss.bind_resist = (s.boss.bind_resist - 1).max(0);
    if s.boss.bound > 0 {
        s.boss.bound -= 1;
        // 묶여 있어도 과열은 식는다. 그래야 두 배 피해 시간이 늘어나지 않는다.
        if let BossMode::Overheat { left } = &mut s.boss.mode {
            *left = (*left - 1).max(1);
        }
        return;
    }
    match s.boss.mode {
        BossMode::Idle { left } if left > 1 => {
            let d = s.boss.target_x - s.boss.x;
            s.boss.x += d.clamp(-vel(b.walk_speed), vel(b.walk_speed));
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
        BossMode::Recover { left } if left > 1 => {
            s.boss.mode = BossMode::Recover { left: left - 1 }
        }
        BossMode::Recover { .. } if s.boss.casts >= b.overheat.every => {
            s.boss.casts = 0;
            s.boss.mode = BossMode::Overheat {
                left: b.overheat.ticks,
            };
            ev.push(Event::Overheat);
        }
        BossMode::Overheat { left } if left > 1 => {
            s.boss.mode = BossMode::Overheat { left: left - 1 }
        }
        BossMode::Recover { .. } | BossMode::Overheat { .. } => idle(c, s),
    }
}

fn idle(c: &Content, s: &mut State) {
    let b = &c.boss;
    s.boss.target_x = s
        .rng
        .range(px(b.margin), px(c.stage.width - b.margin - b.w));
    s.boss.mode = BossMode::Idle {
        left: b.phases[s.boss.phase as usize].gap,
    };
}

fn cast(c: &Content, s: &mut State, ev: &mut Vec<Event>) {
    let phase = &c.boss.phases[s.boss.phase as usize];
    let pattern = match s.boss.queued.take() {
        Some(p) => p,
        None => pick(c, s),
    };
    let pat = &c.boss.patterns[pattern as usize];
    let quick = |t: i32| (t * phase.telegraph / 1000).max(1);
    s.boss.last = Some(pattern);
    s.boss.casts = (s.boss.casts + 1).min(c.boss.overheat.every);
    s.boss.mode = BossMode::Cast {
        pattern,
        left: quick(pat.cast),
    };
    ev.push(Event::Telegraph { pattern });
    for (i, a) in pat.attacks.iter().enumerate() {
        for (rect, vx, vy, active) in lay_out(c, s, &a.shape) {
            let delay = quick(a.telegraph);
            s.hazards.push(Hazard {
                rect,
                vx,
                vy,
                wait: quick(a.at) * (a.at > 0) as i32,
                delay,
                delay_max: delay,
                active,
                pattern,
                attack: i as u8,
            });
        }
    }
}

/// 공격 모양을 사각형들로 편다: (자리, 가로 속도, 세로 속도, 판정 시간)
fn lay_out(c: &Content, s: &mut State, shape: &Shape) -> Vec<(Rect, i32, i32, i32)> {
    let width = px(c.stage.width);
    let top = c.stage.ceiling;
    let mut out = Vec::new();
    match shape {
        Shape::Wave { w, h, speed } => {
            let mid = s.boss.x + px(c.boss.w) / 2;
            let (w, h, v) = (px(*w), px(*h), vel(*speed));
            out.push((Rect::new(mid, 0, w, h), v, 0, (width - mid) / v + 1));
            out.push((Rect::new(mid - w, 0, w, h), -v, 0, mid / v + 1));
        }
        Shape::Drops {
            count,
            w,
            h,
            speed,
            aim,
        } => {
            let v = vel(*speed);
            for i in slots(c, s, *count, *w, *aim) {
                out.push((
                    Rect::new(px(i * w), px(top), px(*w), px(*h)),
                    0,
                    -v,
                    px(top) / v + 1,
                ));
            }
        }
        Shape::Zones {
            count,
            w,
            y,
            h,
            active,
            aim,
        } => {
            for i in slots(c, s, *count, *w, *aim) {
                out.push((Rect::new(px(i * w), px(*y), px(*w), px(*h)), 0, 0, *active));
            }
        }
        Shape::Wall { w, speed, gaps } => {
            let from_left = s.rng.below(2) == 0;
            let (gy, gh) = gaps[s.rng.below(gaps.len() as u32) as usize];
            let v = vel(*speed);
            let (x, vx) = if from_left { (px(-w), v) } else { (width, -v) };
            let active = (width + px(*w)) / v + 1;
            if gy > 0 {
                out.push((Rect::new(x, 0, px(*w), px(gy)), vx, 0, active));
            }
            if gy + gh < top {
                out.push((
                    Rect::new(x, px(gy + gh), px(*w), px(top - gy - gh)),
                    vx,
                    0,
                    active,
                ));
            }
        }
        Shape::Safe { count, w, active } => {
            let mut safe = slots(c, s, *count, *w, false);
            safe.sort_unstable();
            let mut x = 0;
            for i in safe {
                if i * w > x {
                    out.push((Rect::new(px(x), 0, px(i * w - x), px(top)), 0, 0, *active));
                }
                x = (i + 1) * w;
            }
            if x < c.stage.width {
                out.push((
                    Rect::new(px(x), 0, px(c.stage.width - x), px(top)),
                    0,
                    0,
                    *active,
                ));
            }
        }
    }
    out
}

/// 스테이지를 w 너비로 나눈 칸 가운데 서로 다른 count개
fn slots(c: &Content, s: &mut State, count: u32, w: i32, aim: bool) -> Vec<i32> {
    let n = c.stage.width / w;
    let mut free: Vec<i32> = (0..n).collect();
    let mut chosen = Vec::new();
    if aim {
        let mine = (s.player.x / px(w)).clamp(0, n - 1);
        free.retain(|i| *i != mine);
        chosen.push(mine);
    }
    while chosen.len() < count as usize && !free.is_empty() {
        let i = s.rng.below(free.len() as u32) as usize;
        chosen.push(free.swap_remove(i));
    }
    chosen
}

/// 비중대로 뽑되, 다른 패턴이 있으면 같은 것을 잇달아 내지 않는다.
fn pick(c: &Content, s: &mut State) -> u8 {
    let phase = &c.boss.phases[s.boss.phase as usize];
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

pub fn hazards_move(s: &mut State) {
    s.hazards.retain_mut(|h| {
        if h.wait > 0 {
            h.wait -= 1;
            return true;
        }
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

pub fn hazards_hit(c: &Content, s: &mut State, ev: &mut Vec<Event>) {
    if s.player.invuln > 0 || s.player.down > 0 {
        return;
    }
    let body = s.player_rect(c);
    let Some(h) = s
        .hazards
        .iter()
        .find(|h| h.live() && h.rect.overlaps(&body))
        .copied()
    else {
        return;
    };
    let a = h.data(c);
    let p = &mut s.player;
    if p.shield > 0 && a.damage != Damage::Kill {
        p.shield = 0;
        p.invuln = c.rules.block_invuln;
        ev.push(Event::ShieldBlock { pattern: h.pattern });
        return;
    }
    let damage = a.damage.amount(c.spec.hp).min(p.hp);
    p.hp -= damage;
    p.hits_taken += 1;
    p.invuln = c.rules.hurt_invuln;
    ev.push(Event::PlayerHit {
        pattern: h.pattern,
        damage,
    });
    let dir = match h.vx.signum() {
        0 if p.x < h.rect.center_x() => -1,
        0 => 1,
        d => d,
    };
    if a.push.x != 0 || a.push.y != 0 {
        p.cast = None;
        p.dash = 0;
        crate::physics::shove(p, dir * vel(a.push.x), vel(a.push.y));
    }
    if let Some((kind, ticks)) = a.status
        && skill::afflict(p, kind, ticks)
    {
        ev.push(Event::Status { kind });
    }
    if p.hp == 0 {
        p.lives -= 1;
        p.down = c.rules.respawn;
        p.cast = None;
        p.dash = 0;
        ev.push(Event::Down { lives: p.lives });
    }
}
