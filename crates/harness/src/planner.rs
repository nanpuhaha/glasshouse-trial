//! 피하는 길이 정말 있는지 찾아보는 탐색. 등갓과 깜박임은 쓰지 않는다.
use std::collections::BTreeSet;

use gt_core::{
    Button, Content, Input, State,
    geom::px,
    state::{BossMode, Player},
    step,
};

/// 한 동작을 이어 가는 틱
const SEGMENT: i32 = 8;
const WIDTH: usize = 260;

fn choices() -> Vec<Input> {
    let mut v = Vec::new();
    for d in [&[][..], &[Button::Left], &[Button::Right]] {
        for k in [
            &[][..],
            &[Button::Jump],
            &[Button::Up, Button::Jump],
            &[Button::Teleport],
            &[Button::Dash],
        ] {
            v.push(k.iter().chain(d).fold(Input::NONE, |i, b| i.with(*b)));
        }
    }
    for k in [Button::Jump, Button::Teleport] {
        v.push(Input::of(&[Button::Down, k]));
    }
    v.push(Input::of(&[Button::Up, Button::Teleport]));
    v
}

/// 비슷한 자리의 상태는 하나만 남긴다.
fn key(p: &Player) -> (i32, i32, i32, i32, u8) {
    let cd = [p.cd.teleport, p.cd.dash, p.cd.up_jump, p.cd.double_jump];
    let ready = cd.iter().fold(0, |a, t| a * 2 + (*t == 0) as u8);
    (
        p.x / px(10),
        p.y / px(10),
        p.vy / px(3),
        p.push / px(3),
        ready * 4 + p.air_double as u8 * 2 + p.air_up as u8,
    )
}

/// 지금 나온 공격이 모두 지나갈 때까지 맞지 않는 입력. 없으면 None.
pub fn escape(c: &Content, start: &State) -> Option<Vec<Input>> {
    let mut first = start.clone();
    // 이 공격만 본다. 뒤이은 패턴은 나오지 않게 묶어 둔다.
    first.boss.mode = BossMode::Recover { left: 1_000_000 };
    let all = choices();
    let mut front = vec![(first, Vec::<Input>::new())];
    while !front.is_empty() {
        if let Some((_, path)) = front.iter().find(|(s, _)| s.hazards.is_empty()) {
            let ticks = path.iter().flat_map(|i| (0..SEGMENT).map(|t| part(*i, t)));
            return Some(ticks.collect());
        }
        let mut seen = BTreeSet::new();
        let mut next = Vec::new();
        for (s, path) in &front {
            for i in &all {
                let mut n = s.clone();
                let safe = (0..SEGMENT).all(|t| {
                    step(c, &mut n, part(*i, t));
                    n.player.hits_taken == start.player.hits_taken
                });
                if safe && seen.insert(key(&n.player)) {
                    let mut p = path.clone();
                    p.push(*i);
                    next.push((n, p));
                }
            }
        }
        // 너무 많아지면 고르게 솎는다.
        if next.len() > WIDTH {
            let every = next.len();
            next = (0..WIDTH)
                .map(|k| next[k * every / WIDTH].clone())
                .collect();
        }
        front = next;
    }
    None
}

/// 동작의 t틱째 입력. 누르는 순간이 필요한 버튼은 뒤의 절반에서 떼고 방향만 이어 누른다.
fn part(mut i: Input, t: i32) -> Input {
    if t >= SEGMENT / 2 {
        for b in [Button::Jump, Button::Teleport, Button::Dash] {
            i = i.without(b);
        }
    }
    i
}
