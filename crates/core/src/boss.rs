//! 데이터로 적은 패턴을 전조와 판정으로 펼치는 보스 엔진.
use crate::{
    Content, Event, Rect, State,
    content::{Damage, Push, Shape},
    geom::{px, vel},
    skill,
    state::{BossMode, Hazard},
    view,
};

pub fn act(c: &Content, s: &mut State, ev: &mut Vec<Event>) {
    let b = &c.boss;
    if s.prep > 0 {
        s.prep -= 1;
        return;
    }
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
    if s.boss.bound > 0 {
        s.boss.bound -= 1;
        if s.boss.bound == 0 {
            s.player.touch_guard = s.player.touch_guard.max(b.touch.grace);
        }
        // 묶여 있어도 과열은 식는다. 그래야 두 배 피해 시간이 늘어나지 않는다.
        if let BossMode::Overheat { left } = &mut s.boss.mode {
            *left = (*left - 1).max(1);
        }
        return;
    }
    s.boss.bind_resist = (s.boss.bind_resist - 1).max(0);
    match s.boss.mode {
        BossMode::Idle { left } if left > 1 => {
            let d = s.boss.target_x - s.boss.x;
            let far = (s.boss.x + px(b.w) / 2 - s.player.x).abs() > px(b.chase_from);
            let hurry = far || room_at(c, s, s.boss.x) < px(b.corner);
            let v = vel(if hurry { b.chase_speed } else { b.walk_speed });
            let to = s.boss.x + d.clamp(-v, v);
            // 제 발로 걸어와 몸으로 밀치지는 않는다. 등불잡이 앞에서 멈춘다.
            let me = s.player_rect(c).grow(px(6));
            let gap = |x: i32| (x + px(b.w) / 2 - s.player.x).abs();
            // 이미 맞닿아 있으면 멀어지는 걸음만 뗀다.
            if !State::body(c, to).overlaps(&me) || gap(to) > gap(s.boss.x) {
                s.boss.x = to;
            }
            s.boss.mode = BossMode::Idle { left: left - 1 };
        }
        // 화면 밖에서 공격을 시작하지 않게, 멀면 먼저 다가온다. 구석을 막고 있으면 먼저 물러난다.
        BossMode::Idle { .. }
            if (s.boss.x + px(b.w) / 2 - s.player.x).abs() > px(b.cast_within)
                || room_at(c, s, s.boss.x) < px(b.corner) =>
        {
            idle(c, s)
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
        BossMode::Overheat { .. } => {
            s.player.touch_guard = s.player.touch_guard.max(b.touch.grace);
            idle(c, s)
        }
        BossMode::Recover { .. } => idle(c, s),
    }
}

/// 보스가 x에 있을 때, 등불잡이가 있는 쪽 벽과 보스 몸 사이의 너비
fn room_at(c: &Content, s: &State, x: i32) -> i32 {
    if s.player.x < x + px(c.boss.w) / 2 {
        x
    } else {
        px(c.stage.width) - x - px(c.boss.w)
    }
}

fn idle(c: &Content, s: &mut State) {
    let b = &c.boss;
    // 등불잡이 곁의 아무 데나. 넓은 맵에서도 싸움이 이어지게 한다.
    let near = s.player.x - px(b.w) / 2 + s.rng.range(-px(b.chase_from), px(b.chase_from));
    let mut to = near;
    if room_at(c, s, s.boss.x) < px(b.corner) || room_at(c, s, to) < px(b.corner) {
        // 등불잡이가 있는 쪽에 자리를 비워 준다.
        to = if s.player.x < s.boss.x + px(b.w) / 2 {
            to.max(px(b.corner))
        } else {
            to.min(px(c.stage.width - b.corner - b.w))
        };
    }
    s.boss.target_x = to.clamp(px(b.margin), px(c.stage.width - b.margin - b.w));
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

/// 안전한 자리 하나는 이 거리(픽셀) 안에 있다
const NEAR: i32 = 300;

/// 공격 모양을 사각형들로 편다: (자리, 가로 속도, 세로 속도, 판정 시간)
fn lay_out(c: &Content, s: &mut State, shape: &Shape) -> Vec<(Rect, i32, i32, i32)> {
    let width = px(c.stage.width);
    let eye = view::window(c, s.player.x, s.player.y);
    let top = c.stage.ceiling;
    let far = px(c.boss.arena);
    let mut out = Vec::new();
    match shape {
        Shape::Wave { w, h, speed } => {
            let mid = s.boss.x + px(c.boss.w) / 2;
            let (w, h, v) = (px(*w), px(*h), vel(*speed));
            out.push((
                Rect::new(mid, 0, w, h),
                v,
                0,
                (width - mid).min(far) / v + 1,
            ));
            out.push((Rect::new(mid - w, 0, w, h), -v, 0, mid.min(far) / v + 1));
        }
        Shape::Drops {
            count,
            w,
            h,
            speed,
            aim,
        } => {
            let v = vel(*speed);
            // 화면 위쪽 끝에서 떨어진다.
            let sky = eye.top().min(px(top));
            for i in slots(c, s, *count, *w, *aim) {
                out.push((Rect::new(px(i), sky, px(*w), px(*h)), 0, -v, sky / v + 1));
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
                out.push((Rect::new(px(i), px(*y), px(*w), px(*h)), 0, 0, *active));
            }
        }
        Shape::Wall { w, speed, gaps } => {
            let from_left = s.rng.below(2) == 0;
            let (gy, gh) = gaps[s.rng.below(gaps.len() as u32) as usize];
            let v = vel(*speed);
            // 화면 끝에서 나와 반대쪽 화면 끝까지 간다. 보이지 않는 데서 갑자기 오지 않는다.
            let (l, r) = (eye.x.max(0), eye.right().min(width));
            let (x, vx) = if from_left { (l - px(*w), v) } else { (r, -v) };
            let active = (r - l + px(*w)) / v + 1;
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
            // 하나는 늘 뛰어갈 수 있는 거리에 내려온다.
            let mut safe = slots(c, s, *count, *w, false);
            let me = s.player.x / px(1);
            let away = |x: i32| (x + w / 2 - me).abs();
            if safe.iter().all(|x| away(*x) > NEAR) {
                let base = safe[0].rem_euclid(*w);
                let close: Vec<i32> = (0..=(c.stage.width - w - base) / w)
                    .map(|i| base + i * w)
                    .filter(|x| (60..=NEAR).contains(&away(*x)))
                    .collect();
                if !close.is_empty() {
                    safe[0] = close[s.rng.below(close.len() as u32) as usize];
                }
            }
            safe.sort_unstable();
            let mut x = 0;
            for i in safe {
                if i > x {
                    out.push((Rect::new(px(x), 0, px(i - x), px(top)), 0, 0, *active));
                }
                x = i + w;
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

/// 공격이 퍼질 자리를 w 너비로 나눈 칸 가운데 서로 다른 count개의 왼쪽 끝(픽셀)
fn slots(c: &Content, s: &mut State, count: u32, w: i32, aim: bool) -> Vec<i32> {
    /// 칸의 시작을 이 간격에 맞춘다. 늘 칸 한가운데나 끝에 서 있게 되지 않는다.
    const GRID: i32 = 300;
    let arena = c.boss.arena.min(c.stage.width);
    let me = s.player.x / px(1);
    let from =
        ((me - arena / 2 + GRID / 2).div_euclid(GRID) * GRID).clamp(0, c.stage.width - arena);
    let n = arena / w;
    let mut free: Vec<i32> = (0..n).collect();
    let mut chosen = Vec::new();
    if aim {
        let mine = ((me - from) / w).clamp(0, n - 1);
        free.retain(|i| *i != mine);
        chosen.push(from + mine * w);
    }
    while chosen.len() < count as usize && !free.is_empty() {
        let i = s.rng.below(free.len() as u32) as usize;
        chosen.push(from + free.swap_remove(i) * w);
    }
    chosen
}

/// 상태이상 내성만큼 짧아진 시간
fn shorter(c: &Content, ticks: i32) -> i32 {
    ((ticks as i64 * (1000 - c.spec.status_resist) as i64 / 1000) as i32).max(1)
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
    hurt(c, s, damage, (a.push, a.heavy), dir, ev);
    if let Some((kind, ticks)) = a.status
        && s.player.down == 0
        && skill::afflict(&mut s.player, kind, shorter(c, ticks))
    {
        ev.push(Event::Status { kind });
    }
}

/// 체력을 깎고 밀어낸다. 다 떨어지면 쓰러진다.
fn hurt(
    c: &Content,
    s: &mut State,
    damage: i32,
    (push, heavy): (Push, bool),
    dir: i32,
    ev: &mut Vec<Event>,
) {
    let p = &mut s.player;
    p.hp -= damage;
    p.hits_taken += 1;
    if push.x != 0 || push.y != 0 {
        p.cast = None;
        p.dash = 0;
        // 버티면 하던 동작은 끊겨도 제자리에 선다.
        if heavy || (s.dice.below(1000) as i32) >= c.spec.stance {
            let x = vel(push.x) * (1000 - c.spec.grip) / 1000;
            crate::physics::shove(p, dir * x, vel(push.y));
        }
    }
    if p.hp == 0 {
        p.lives -= 1;
        p.down = c.rules.respawn;
        p.cast = None;
        p.dash = 0;
        ev.push(Event::Down { lives: p.lives });
    }
}

/// 보스의 몸에 닿으면 조금 아프고 밀려난다. 이것으로는 다른 공격을 넘길 무적이 생기지 않는다.
pub fn touch(c: &Content, s: &mut State, ev: &mut Vec<Event>) {
    let p = &s.player;
    if p.invuln > 0 || p.shield > 0 || p.touch_guard > 0 || p.down > 0 {
        return;
    }
    let Some(body) = s.touch_rect(c) else { return };
    if !body.overlaps(&s.player_rect(c)) {
        return;
    }
    let t = c.boss.touch;
    let damage = t.damage.amount(c.spec.hp).min(p.hp);
    let dir = if p.x < body.center_x() { -1 } else { 1 };
    s.player.touch_guard = t.every;
    ev.push(Event::Touch { damage });
    hurt(c, s, damage, (t.push, false), dir, ev);
}
