//! 발판, 벽, 경사, 사다리 위의 움직임. 걷는 속도와 밀린 속도를 따로 적분해 더한다.
use crate::{
    Button, Content, Input,
    content::Line,
    geom::{px, vel},
    state::Player,
};

/// x에서 발판의 높이.
pub fn height(l: &Line, x: i32) -> i32 {
    let (a, b) = l.ends();
    let run = (px(b.0) - px(a.0)) as i64;
    let rise = (px(b.1) - px(a.1)) as i64;
    px(a.1) + (rise * (x - px(a.0)) as i64).div_euclid(run.max(1)) as i32
}

fn covers(l: &Line, x: i32) -> bool {
    let (a, b) = l.ends();
    !l.is_wall() && (px(a.0)..=px(b.0)).contains(&x)
}

/// 발판 방향의 가로, 세로 성분(천분율). 오른쪽으로 갈 때 오르면 세로가 양수.
fn tilt(l: &Line) -> (i64, i64) {
    let (a, b) = l.ends();
    let (dx, dy) = ((b.0 - a.0) as i64, (b.1 - a.1) as i64);
    let len = ((dx * dx + dy * dy) as u64 * 1_000_000).isqrt() as i64;
    (dx * 1_000_000 / len, dy * 1_000_000 / len)
}

fn toward(v: i32, want: i32, by: i32) -> i32 {
    v + (want - v).clamp(-by, by)
}

/// 바로 아래의 발판에 세운다. 처음 놓일 때 쓴다.
pub fn place(c: &Content, p: &mut Player) {
    let best = below(c, p.x, p.y + px(1), None);
    if let Some((i, y)) = best {
        p.y = y;
        p.ground = Some(i);
        p.last_ground = Some(i);
    }
}

/// x에서 y 아래(같은 높이 포함)의 가장 높은 발판
fn below(c: &Content, x: i32, y: i32, skip: Option<u8>) -> Option<(u8, i32)> {
    c.stage
        .lines
        .iter()
        .enumerate()
        .filter(|(i, l)| covers(l, x) && skip != Some(*i as u8))
        .map(|(i, l)| (i as u8, height(l, x)))
        .filter(|(_, h)| *h <= y)
        .max_by_key(|(_, h)| *h)
}

fn above(c: &Content, x: i32, y: i32) -> Option<(u8, i32)> {
    c.stage
        .lines
        .iter()
        .enumerate()
        .filter(|(_, l)| covers(l, x))
        .map(|(i, l)| (i as u8, height(l, x)))
        .filter(|(_, h)| *h > y)
        .min_by_key(|(_, h)| *h)
}

/// y 높이에서 from부터 to까지 가다가 만나는 벽 앞에서 멈춘 자리
fn until_wall(c: &Content, from: i32, to: i32, y: i32) -> i32 {
    let half = px(c.job.w) / 2;
    let mut to = to.clamp(half, px(c.stage.width) - half);
    for l in c.stage.lines.iter().filter(|l| l.is_wall()) {
        let x = px(l.a.0);
        let (lo, hi) = (px(l.a.1.min(l.b.1)), px(l.a.1.max(l.b.1)));
        if y < lo || y >= hi {
            continue;
        }
        if from < x && to >= x {
            to = x - 1;
        } else if from > x && to <= x {
            to = x + 1;
        }
    }
    to
}

/// 이어진 발판을 따라 to까지 간다. 엇갈린 발판은 무시하고 딛던 발판을 지킨다.
fn follow(c: &Content, p: &mut Player, to: i32) {
    let Some(mut i) = p.ground else { return };
    let dir = (to - p.x).signum();
    for _ in 0..=c.stage.lines.len() {
        let l = &c.stage.lines[i as usize];
        if covers(l, to) {
            p.x = to;
            p.y = height(l, to);
            p.ground = Some(i);
            p.last_ground = p.ground;
            return;
        }
        let (a, b) = l.ends();
        let end = if dir > 0 { b } else { a };
        let next = c.stage.lines.iter().position(|n| {
            let (na, nb) = n.ends();
            !n.is_wall() && if dir > 0 { na == end } else { nb == end }
        });
        match next {
            Some(n) => i = n as u8,
            None => {
                // 이어진 발판이 없으면 끝에서 떨어진다.
                p.x = to;
                p.y = px(end.1);
                p.ground = None;
                return;
            }
        }
    }
}

/// 이동 속도 x%일 때 기준 속도의 (x + 20)%로 움직인다. 걷기와 사다리가 같은 식을 쓴다.
fn paced(c: &Content, base: i32) -> i64 {
    vel(base) as i64 * (c.spec.speed + 200) as i64 / 1000
}

/// 밀리는 쪽으로 걸어도 빨라지지 않는다. 걷기는 상한에 모자란 만큼만 보탠다.
fn spare(limit: i32, push: i32, dir: i32) -> i32 {
    (limit - (push * dir).max(0)).max(0)
}

pub fn walk_limit(c: &Content, p: &Player) -> i32 {
    let base = paced(c, c.physics.walk_speed);
    let slow = match p.casting(c) {
        Some((s, _)) if p.grounded() => s.move_permille as i64,
        _ => 1000,
    };
    (base * slow / 1000) as i32
}

pub fn jump_speed(c: &Content) -> i32 {
    (vel(c.physics.jump_speed) as i64 * c.spec.jump as i64 / 1000) as i32
}

/// 밖에서 힘을 받는다. 걷기 상한에 걸리지 않는다.
pub fn shove(p: &mut Player, x: i32, y: i32) {
    if p.climb.is_some() {
        return;
    }
    p.push = x;
    if y > 0 {
        p.vy = y;
        p.ground = None;
        p.pass = None;
    }
}

/// 한 틱 움직인다. 입력은 이미 상태이상이 반영된 것이다.
pub fn advance(c: &Content, p: &mut Player, input: Input) {
    let f = &c.physics;
    if p.climb.is_some() {
        climb(c, p, input);
        return;
    }
    if p.dash == 0 && p.can_cancel(c) && grab(c, p, input) {
        return;
    }

    let drag = if p.grounded() {
        f.push_drag
    } else {
        f.push_air_drag
    };
    p.push = toward(p.push, 0, drag);

    if p.dash > 0 {
        let speed = c.job.moves.dash.map_or(0, |d| vel(d.speed));
        let to = until_wall(c, p.x, p.x + p.dash_dir * speed, p.y);
        if p.grounded() {
            follow(c, p, to)
        } else {
            p.x = to
        }
        p.vx = p.dash_dir * walk_limit(c, p);
        p.vy = 0;
        return;
    }

    if let Some(i) = p.ground {
        let (cos, sin) = tilt(&c.stage.lines[i as usize]);
        let dir = input.dir();
        // 오르막에서는 느리고 내리막에서는 빠르다.
        let slant = 1000 - f.walk_slant as i64 * sin * dir as i64 / 1000;
        let limit = spare((walk_limit(c, p) as i64 * slant / 1000) as i32, p.push, dir);
        p.vx = if dir == 0 {
            toward(p.vx, 0, f.walk_drag)
        } else if p.vx * dir > limit {
            toward(p.vx, dir * limit, f.walk_drag)
        } else {
            toward(p.vx, dir * limit, f.walk_accel)
        };
        let dx = ((p.vx + p.push) as i64 * cos / 1000) as i32;
        let to = until_wall(c, p.x, p.x + dx, p.y);
        if to != p.x + dx {
            p.vx = 0;
            p.push = 0;
        }
        p.vy = 0;
        if to != p.x {
            follow(c, p, to);
        }
        return;
    }

    let dir = input.dir();
    p.vx = if dir == 0 {
        toward(p.vx, 0, f.air_drag)
    } else {
        let room = spare(walk_limit(c, p), p.push, dir);
        toward(p.vx, dir * room, f.air_accel)
    };
    let (x0, y0) = (p.x, p.y);
    let dx = p.vx + p.push;
    p.x = until_wall(c, x0, x0 + dx, y0);
    if p.x != x0 + dx {
        p.vx = 0;
        p.push = 0;
    }
    // 처음 속도와 나중 속도의 가운데로 움직여, 최고 높이가 식과 정확히 맞는다.
    let fall = -vel(f.fall_speed);
    let dy = (p.vy - f.gravity / 2).max(fall);
    p.vy = (p.vy - f.gravity).max(fall);
    p.y += dy;
    if dy <= 0 {
        land(c, p, x0, y0);
    }
    let top = px(c.stage.ceiling - c.job.h);
    if p.y > top {
        p.y = top;
        p.vy = p.vy.min(0);
    }
}

/// 떨어지는 동안 위에서 아래로 넘은 발판 가운데 가장 높은 곳에 선다.
fn land(c: &Content, p: &mut Player, x0: i32, y0: i32) {
    let mut best: Option<(i32, bool, u8)> = None;
    for (i, l) in c.stage.lines.iter().enumerate() {
        let i = i as u8;
        if p.pass == Some(i) || !covers(l, p.x) {
            continue;
        }
        let (a, b) = l.ends();
        let before = height(l, x0.clamp(px(a.0), px(b.0)));
        let now = height(l, p.x);
        if y0 >= before && p.y <= now {
            // 높이가 같으면 딛고 있던 발판이 아닌 쪽으로 옮겨 탄다.
            let key = (now, p.last_ground != Some(i), i);
            if best.is_none_or(|b| (key.0, key.1) > (b.0, b.1)) {
                best = Some(key);
            }
        }
    }
    if let Some((y, _, i)) = best {
        p.y = y;
        p.vy = 0;
        p.ground = Some(i);
        p.last_ground = Some(i);
        p.pass = None;
    } else if let Some(i) = p.pass {
        let l = &c.stage.lines[i as usize];
        if !covers(l, p.x) || p.y < height(l, p.x) {
            p.pass = None;
        }
    }
}

const GRAB: i32 = px(12);

fn grab(c: &Content, p: &mut Player, input: Input) -> bool {
    let v = input.updown();
    if v == 0 {
        return false;
    }
    let left = (p.climb_lock > 0).then_some(p.climb_from).flatten();
    let found = c.stage.climbs.iter().enumerate().position(|(i, k)| {
        // 방금 놓은 줄은 잠깐 잡지 않지만, 옆의 다른 줄은 바로 잡는다.
        if left == Some(i as u8) {
            return false;
        }
        let near = (p.x - px(k.x)).abs() <= GRAB;
        let inside = if v > 0 {
            p.y >= px(k.bottom) && p.y < px(k.top)
        } else {
            // 꼭대기에 서서 아래를 누르면 매달린다.
            p.grounded() && (p.y - px(k.top)).abs() <= px(3)
        };
        near && inside
    });
    let Some(i) = found else { return false };
    let k = &c.stage.climbs[i];
    p.climb = Some(i as u8);
    p.climb_from = p.climb;
    p.x = px(k.x);
    p.y = p.y.min(px(k.top) - 1);
    (p.vx, p.vy, p.push) = (0, 0, 0);
    p.ground = None;
    p.pass = None;
    p.air_double = false;
    p.air_up = false;
    p.cast = None;
    true
}

fn climb(c: &Content, p: &mut Player, input: Input) {
    let Some(i) = p.climb else { return };
    let k = &c.stage.climbs[i as usize];
    p.y += input.updown() * paced(c, c.physics.climb_speed) as i32;
    if p.y >= px(k.top) {
        p.y = px(k.top);
        let here = below(c, p.x, p.y, None).filter(|(_, h)| *h == p.y);
        if let Some((l, _)) = here {
            p.climb = None;
            p.climb_lock = 12;
            p.ground = Some(l);
            p.last_ground = Some(l);
        }
    } else if p.y <= px(k.bottom) {
        p.y = px(k.bottom);
        p.climb = None;
        p.climb_lock = 12;
        place_if_touching(c, p);
    }
}

fn place_if_touching(c: &Content, p: &mut Player) {
    if let Some((i, h)) = below(c, p.x, p.y, None)
        && h == p.y
    {
        p.ground = Some(i);
        p.last_ground = Some(i);
    }
}

/// 사다리에서 옆으로 뛰어내린다. 방향을 누르지 않으면 매달려 있는다.
pub fn leap_off(c: &Content, p: &mut Player, input: Input) -> bool {
    if p.climb.is_none() || (input.dir() == 0 && !input.has(Button::Down)) {
        return false;
    }
    p.climb = None;
    p.climb_lock = 15;
    if input.dir() != 0 {
        p.facing = input.dir();
        p.vx = p.facing * walk_limit(c, p);
        p.vy = (jump_speed(c) as i64 * c.physics.climb_jump as i64 / 1000) as i32;
    }
    true
}

/// 아래 점프를 할 수 있으면 서 있던 발판을 지나치게 한다.
pub fn down_jump(c: &Content, p: &mut Player, hop: i32, reach: i32) -> bool {
    let Some(i) = p.ground else { return false };
    if c.stage.lines[i as usize].solid {
        return false;
    }
    let Some((_, h)) = below(c, p.x, p.y - 1, Some(i)) else {
        return false;
    };
    if p.y - h > px(reach) {
        return false;
    }
    p.ground = None;
    p.pass = Some(i);
    p.vy = vel(hop);
    true
}

/// 순간 이동. 갈 수 없으면 false.
pub fn teleport(c: &Content, p: &mut Player, input: Input, side: i32, vertical: i32) -> bool {
    let (x0, y0) = (p.x, p.y);
    if input.dir() == 0 && input.updown() != 0 {
        let to = if input.updown() > 0 {
            above(c, p.x, p.y).filter(|(_, h)| h - p.y <= px(vertical))
        } else {
            let solid = p.ground.is_some_and(|i| c.stage.lines[i as usize].solid);
            below(c, p.x, p.y - 1, p.ground).filter(|(_, h)| !solid && p.y - h <= px(vertical))
        };
        let Some((i, h)) = to else { return false };
        p.y = h;
        p.ground = Some(i);
        p.last_ground = Some(i);
    } else {
        if input.dir() != 0 {
            p.facing = input.dir();
        }
        let to = until_wall(c, p.x, p.x + p.facing * px(side), p.y);
        if p.grounded() {
            follow(c, p, to)
        } else {
            p.x = to
        }
    }
    p.vy = 0;
    p.push = 0;
    p.pass = None;
    p.jumped_by = (p.x - x0, p.y - y0);
    p.jumped_by != (0, 0)
}
