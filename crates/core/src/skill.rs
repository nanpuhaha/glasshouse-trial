//! 등불잡이의 동작: 이동기, 스킬, 자원, 상태이상.
use crate::{
    Button, Content, Event, Input, State,
    content::{Effect, Hold, StatusKind},
    damage,
    geom::{px, vel},
    physics,
    state::{BossState, Cast, Placed, Player},
};

fn down(t: &mut i32) {
    *t = (*t - 1).max(0);
}

/// 시간이 흐르는 값들을 한 틱 줄인다.
fn timers(c: &Content, tick: u32, p: &mut Player) {
    let had = [StatusKind::Stun, StatusKind::Stone].map(|k| p.has(k));
    for t in [
        &mut p.invuln,
        &mut p.shield,
        &mut p.buff,
        &mut p.status_guard,
        &mut p.clean,
        &mut p.touch_guard,
        &mut p.climb_lock,
        &mut p.coyote,
        &mut p.dash,
        &mut p.cd.down_jump,
        &mut p.cd.double_jump,
        &mut p.cd.up_jump,
        &mut p.cd.teleport,
        &mut p.cd.dash,
        &mut p.cd.potion,
        &mut p.cd.cleanse,
    ]
    .into_iter()
    .chain(&mut p.status)
    .chain(&mut p.buffers)
    {
        down(t);
    }
    for (i, k) in c.job.skills.iter().enumerate() {
        if p.skill_cd[i] > 0 {
            p.skill_cd[i] -= 1;
            if p.skill_cd[i] == 0 {
                p.stock[i] += 1;
                if p.stock[i] < k.charges {
                    p.skill_cd[i] = c.spec.cooldown(k.cooldown);
                }
            }
        }
    }
    if p.buff == 0 {
        p.buff_damage = 0;
    }
    if had.into_iter().any(|x| x) && !p.has(StatusKind::Stun) && !p.has(StatusKind::Stone) {
        p.status_guard = c.rules.status_guard;
    }
    if tick.is_multiple_of(c.spec.mp_regen as u32) {
        p.mp = (p.mp + 1).min(c.spec.mp);
    }
    if p.grounded() {
        p.coyote = c.job.coyote;
        p.air_double = false;
        p.air_up = false;
    }
}

/// 상태이상을 반영한 입력
fn bend(c: &Content, p: &mut Player, raw: Input) -> Input {
    if p.has(StatusKind::Stone) {
        // 좌우를 번갈아 눌러야 줄어든다.
        let dir = raw.dir();
        if dir != 0 && dir != p.mash {
            p.mash = dir;
            let t = &mut p.status[StatusKind::Stone as usize];
            *t = (*t - c.rules.stone_mash).max(1);
        }
    }
    if !p.free() {
        return Input::NONE;
    }
    if p.has(StatusKind::Reverse) {
        raw.mirrored()
    } else {
        raw
    }
}

/// 이번 틱의 동작을 정하고 움직인다.
pub fn act(c: &Content, s: &mut State, raw: Input, ev: &mut Vec<Event>) {
    let tick = s.tick;
    let p = &mut s.player;
    p.jumped_by = (0, 0);
    if p.down > 0 {
        p.down -= 1;
        if p.down == 0 {
            let lives = p.lives;
            let (hits, potion, cleanse) = (p.hits_taken, p.cd.potion, p.cd.cleanse);
            let (cds, stock) = (p.skill_cd.clone(), p.stock.clone());
            *p = Player::spawn(c);
            p.lives = lives;
            p.hits_taken = hits;
            p.cd.potion = potion;
            p.cd.cleanse = cleanse;
            p.skill_cd = cds;
            p.stock = stock;
            p.gauge = 0;
            p.invuln = c.rules.respawn_invuln;
            ev.push(Event::Respawn);
        }
        return;
    }
    timers(c, tick, p);
    let input = bend(c, p, raw);
    // 기절해도 물약과 이슬병은 쓸 수 있다.
    let pressed = |b: Button| {
        let i = if matches!(b, Button::Potion | Button::Cleanse) {
            raw
        } else {
            input
        };
        i.has(b) && !p.prev.has(b)
    };
    let fresh: [bool; Button::COUNT] = std::array::from_fn(|i| pressed(Button::ALL[i]));
    for (t, f) in p.buffers.iter_mut().zip(fresh) {
        if f {
            *t = c.job.buffer;
        }
    }

    carry_on(c, p, input);

    if !p.has(StatusKind::Stone) {
        cleanse(c, p, ev);
        potion(c, p, ev);
    }
    if p.free() {
        moves(c, p, input, ev);
        skills(c, p, input, ev);
    }
    trigger(c, s, ev);
    physics::advance(c, &mut s.player, input);
}

/// 하던 스킬을 한 틱 이어 간다. 누르고 있는 스킬은 선딜이 끝난 자리에 머문다.
fn carry_on(c: &Content, p: &mut Player, input: Input) {
    let Some(k) = &mut p.cast else { return };
    let s = &c.job.skills[k.skill as usize];
    if let Some(h) = s.hold
        && k.t == s.startup
        && k.held < h.most()
        && input.has(s.button)
    {
        match h {
            Hold::Draw { .. } => {
                k.held += 1;
                return;
            }
            Hold::Stream { every, mp, .. } => {
                let beat = (k.held + 1) % every == 0;
                if !beat || p.mp >= mp {
                    k.held += 1;
                    if beat {
                        p.mp -= mp;
                        k.hit = false;
                    }
                    return;
                }
            }
        }
    }
    k.t += 1;
    if k.t >= s.total() {
        p.cast = None;
    }
}

fn wants(p: &Player, b: Button) -> bool {
    p.buffers[b as usize] > 0
}

fn potion(c: &Content, p: &mut Player, ev: &mut Vec<Event>) {
    if !wants(p, Button::Potion) || p.cd.potion > 0 || (p.hp == c.spec.hp && p.mp == c.spec.mp) {
        return;
    }
    p.buffers[Button::Potion as usize] = 0;
    p.hp = (p.hp + c.spec.hp * c.rules.potion.hp / 1000).min(c.spec.hp);
    p.mp = (p.mp + c.spec.mp * c.rules.potion.mp / 1000).min(c.spec.mp);
    p.cd.potion = c.rules.potion.cooldown;
    ev.push(Event::Potion);
}

fn cleanse(c: &Content, p: &mut Player, ev: &mut Vec<Event>) {
    if !wants(p, Button::Cleanse) || p.cd.cleanse > 0 || p.status.iter().all(|t| *t == 0) {
        return;
    }
    p.buffers[Button::Cleanse as usize] = 0;
    p.status = Default::default();
    p.clean = c.rules.cleanse.guard;
    p.cd.cleanse = c.rules.cleanse.cooldown;
    ev.push(Event::Cleanse);
}

fn moves(c: &Content, p: &mut Player, input: Input, ev: &mut Vec<Event>) {
    if p.dash > 0 || !p.can_cancel(c) {
        return;
    }
    let m = &c.job.moves;

    if wants(p, Button::Jump) {
        if p.climb.is_some() {
            if physics::leap_off(c, p, input) {
                p.buffers[Button::Jump as usize] = 0;
                ev.push(Event::Jump);
            }
        } else if input.has(Button::Down) {
            // 내려갈 수 없으면 그냥 버린다. 남겨 두면 아래를 떼는 순간 위로 뛴다.
            p.buffers[Button::Jump as usize] = 0;
            if let Some(d) = m.down_jump
                && p.grounded()
                && p.cd.down_jump == 0
                && physics::down_jump(c, p, d.hop, d.reach)
            {
                p.cd.down_jump = d.cooldown;
                p.coyote = 0;
                p.cast = None;
                ev.push(Event::Jump);
            }
        } else if p.grounded() || p.coyote > 0 {
            p.buffers[Button::Jump as usize] = 0;
            p.vy = physics::jump_speed(c);
            p.ground = None;
            p.coyote = 0;
            p.cast = None;
            ev.push(Event::Jump);
        } else {
            air_jump(c, p, input, ev);
        }
    }

    // 점프를 누르고 있으면 착지할 때마다 이어서 뛴다.
    if input.has(Button::Jump) && !input.has(Button::Down) && p.grounded() {
        p.vy = physics::jump_speed(c);
        p.ground = None;
        p.coyote = 0;
        p.cast = None;
        ev.push(Event::Jump);
    }

    if let Some(d) = m.dash
        && wants(p, Button::Dash)
        && p.cd.dash == 0
        && p.climb.is_none()
    {
        p.buffers[Button::Dash as usize] = 0;
        p.dash = d.ticks;
        p.cd.dash = d.cooldown;
        if input.dir() != 0 {
            p.facing = input.dir();
        }
        p.dash_dir = p.facing;
        p.cast = None;
        ev.push(Event::Dash);
    }

    if let Some(t) = m.teleport
        && wants(p, Button::Teleport)
        && p.cd.teleport == 0
        && p.climb.is_none()
    {
        p.buffers[Button::Teleport as usize] = 0;
        if physics::teleport(c, p, input, t.side, t.vertical) {
            p.cd.teleport = t.cooldown;
            p.dash = 0;
            p.cast = None;
            ev.push(Event::Teleport);
        }
    }
}

/// 위를 누르고 있으면 윗점프, 아니면 앞으로 더블 점프. 떠 있는 동안 서로 이어서 한 번씩 쓴다.
fn air_jump(c: &Content, p: &mut Player, input: Input, ev: &mut Vec<Event>) {
    // 윗점프를 이미 썼으면 위를 누르고 있어도 더블 점프가 이어진다.
    let up = input.has(Button::Up) && !p.air_up;
    if !up && p.air_double {
        return;
    }
    let (kind, cd) = if up {
        (c.job.moves.up_jump, &mut p.cd.up_jump)
    } else {
        (c.job.moves.double_jump, &mut p.cd.double_jump)
    };
    let Some(j) = kind else { return };
    if *cd > 0 {
        return;
    }
    *cd = j.cooldown;
    p.buffers[Button::Jump as usize] = 0;
    if up {
        p.air_up = true;
    } else {
        p.air_double = true;
    }
    if input.dir() != 0 {
        p.facing = input.dir();
    }
    p.push = p.facing * vel(j.forward);
    if j.forward > 0 {
        // 나아가는 거리는 걷는 속도와 상관없이 정해진다.
        p.vx = 0;
    }
    // 윗점프로 오르던 기세를 더블 점프가 꺾지 않는다.
    p.vy = p.vy.max(vel(j.up));
    p.pass = None;
    p.cast = None;
    ev.push(if up { Event::UpJump } else { Event::DoubleJump });
}

fn skills(c: &Content, p: &mut Player, input: Input, ev: &mut Vec<Event>) {
    let idle = p.dash == 0 && p.climb.is_none();
    if idle && p.cast.is_none() && input.dir() != 0 {
        p.facing = input.dir();
    }
    for (i, k) in c.job.skills.iter().enumerate() {
        // 봉인되어도 기본 공격은 할 수 있다.
        if p.has(StatusKind::Seal) && k.button != Button::Attack {
            continue;
        }
        let asked = wants(p, k.button) || ((k.repeat || k.hold.is_some()) && input.has(k.button));
        if !asked || !p.ready(c, i) {
            continue;
        }
        if !k.instant && (!idle || !p.can_cancel(c)) {
            continue;
        }
        p.buffers[k.button as usize] = 0;
        p.mp -= k.mp;
        p.gauge -= k.gauge;
        if k.cooldown > 0 {
            p.stock[i] -= 1;
            if p.skill_cd[i] == 0 {
                p.skill_cd[i] = c.spec.cooldown(k.cooldown);
            }
        }
        ev.push(Event::Skill { skill: i as u8 });
        if k.instant {
            for e in &k.effects {
                apply(c, p, e);
            }
        } else {
            if input.dir() != 0 {
                p.facing = input.dir();
            }
            p.cast = Some(Cast {
                skill: i as u8,
                t: 0,
                hit: false,
                held: 0,
            });
        }
    }
}

/// 보호막, 무적, 버프처럼 자신에게 거는 효과
fn apply(c: &Content, p: &mut Player, e: &Effect) {
    match e {
        Effect::Shield { ticks } => p.shield = *ticks,
        Effect::Invuln { ticks } => p.invuln = p.invuln.max(*ticks),
        Effect::Buff { ticks, damage } => {
            p.buff = (*ticks as i64 * (1000 + c.spec.buff_time) as i64 / 1000) as i32;
            p.buff_damage = *damage;
        }
        Effect::Hit { .. } | Effect::Bind { .. } | Effect::Place { .. } => {}
    }
}

/// 선딜이 끝난 틱에 효과를 내고, 판정이 있는 동안 보스에 닿는지 본다.
fn trigger(c: &Content, s: &mut State, ev: &mut Vec<Event>) {
    let Some(k) = s.player.cast else { return };
    let skill = &c.job.skills[k.skill as usize];
    if k.t == skill.startup {
        for e in &skill.effects {
            apply(c, &mut s.player, e);
            match e {
                Effect::Bind {
                    ticks,
                    resist,
                    stretch,
                } => {
                    let ok = s.boss.bind_resist == 0 && s.prep == 0;
                    if ok {
                        s.boss.bound = *ticks;
                        s.boss.bind_resist = *resist;
                        s.boss.bind_room = (*ticks as i64 * *stretch as i64 / 1000) as i32;
                        s.boss.bind_added = 0;
                        s.boss.bind_dealt = 0;
                    }
                    ev.push(Event::Bind { ok });
                }
                Effect::Place { ticks, .. } => {
                    let p = &s.player;
                    let edge = px(c.job.w) / 2;
                    s.placed = Some(Placed {
                        skill: k.skill,
                        x: (p.x + p.facing * px(36)).clamp(edge, px(c.stage.width) - edge),
                        y: p.y,
                        left: *ticks,
                    });
                }
                _ => {}
            }
        }
    }
    let Some(area) = s.swing_rect(c) else { return };
    if k.hit || !area.overlaps(&s.boss_rect(c)) {
        return;
    }
    // 오래 당긴 만큼 세진다.
    let power = match skill.hold {
        Some(Hold::Draw { most, weak }) => weak + (1000 - weak) * k.held / most,
        _ => 1000,
    };
    for e in &skill.effects {
        if let Effect::Hit {
            permille, lines, ..
        } = e
        {
            let permille = (*permille as i64 * power as i64 / 1000) as i32;
            strike(c, s, k.skill, permille.max(1), *lines, ev);
        }
    }
    let p = &mut s.player;
    p.gauge = (p.gauge + skill.gauge_gain).min(c.job.gauge_max);
    if let Some(k) = &mut p.cast {
        k.hit = true;
    }
}

/// 보스를 lines번 나눠 때린다. 준비 시간에는 유리 덮개에 막혀 아무 일도 없다.
fn strike(c: &Content, s: &mut State, skill: u8, permille: i32, lines: i32, ev: &mut Vec<Event>) {
    if s.prep > 0 || s.boss.hp == 0 {
        return;
    }
    let hot = s.overheated();
    let (mut sum, mut crits) = (0i64, 0u8);
    for _ in 0..lines {
        let buff = s.player.buff_damage;
        let (mut d, crit) = damage::roll(&c.spec, permille, buff, c.boss.defense, &mut s.dice);
        if hot {
            d = d * c.boss.overheat.damage as i64 / 1000;
        }
        sum += d;
        crits += crit as u8;
    }
    let damage = sum.min(s.boss.hp as i64) as i32;
    s.boss.hp -= damage;
    stretch(c, &mut s.boss, damage);
    ev.push(Event::BossHit {
        skill,
        damage: sum.min(i32::MAX as i64) as i32,
        crits,
    });
}

/// 세워 둔 것이 때가 되면 둘레의 보스를 때린다.
pub fn standing(c: &Content, s: &mut State, ev: &mut Vec<Event>) {
    let Some(k) = &mut s.placed else { return };
    k.left -= 1;
    let (left, skill) = (k.left, k.skill);
    if left <= 0 {
        s.placed = None;
        return;
    }
    let hit = s
        .placed_rect(c)
        .is_some_and(|r| r.overlaps(&s.boss_rect(c)));
    for e in &c.job.skills[skill as usize].effects {
        if let Effect::Place {
            every,
            permille,
            lines,
            ..
        } = e
            && hit
            && left % every == 0
        {
            strike(c, s, skill, *permille, *lines, ev);
        }
    }
}

/// 묶인 동안 넣은 피해에 비례해 묶임을 늘린다.
fn stretch(c: &Content, b: &mut BossState, damage: i32) {
    if b.bound == 0 {
        return;
    }
    let full = (c.boss.hp as i64 * c.rules.bind_full as i64 / 1000).max(1);
    b.bind_dealt += damage;
    let want = (b.bind_room as i64 * (b.bind_dealt as i64).min(full) / full) as i32;
    b.bound += want - b.bind_added;
    b.bind_added = want;
}

/// 상태이상을 건다. 같은 것은 더 긴 시간만 남고, 움직임을 막는 것은 잇달아 걸리지 않는다.
pub fn afflict(p: &mut Player, kind: StatusKind, ticks: i32) -> bool {
    if p.clean > 0 {
        return false;
    }
    let holds = matches!(kind, StatusKind::Stun | StatusKind::Stone);
    if holds && (p.status_guard > 0 || p.has(StatusKind::Stun) || p.has(StatusKind::Stone)) {
        return false;
    }
    let t = &mut p.status[kind as usize];
    *t = (*t).max(ticks);
    if holds {
        p.mash = 0;
        p.cast = None;
        p.dash = 0;
        p.climb = None;
    }
    true
}
