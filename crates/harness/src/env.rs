//! 학습용 묶음 전투. 한 판을 진행하는 길은 화면과 같은 gt_core::step 하나다.
use std::collections::VecDeque;

use gt_core::{Button, Content, Event, Input, Outcome, State, geom::px, rng::Rng, step};

use crate::{
    Replay, Sight,
    sight::{Look, ahead},
};

/// 한 번 고른 행동이 이어지는 틱.
pub const HOLD: usize = 4;
pub type Action = [i64; 8];
/// 행동 묶음: 이동(왼쪽, 멈춤, 오른쪽), 아래, 점프, 대시, 공격, 강한 공격, 보호막, 텔레포트
pub const ACTIONS: Action = [3, 2, 2, 2, 2, 2, 2, 2];
const SLOTS: usize = 10;
const PAST: usize = 3;
const OWN: usize = 24;
pub const OBS: usize = OWN + 7 + SLOTS * 9 + PAST * Button::ALL.len();

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// 보스와 공격을 늦게 보는 틱
    pub delay: usize,
    /// 새로 고른 행동 대신 앞의 행동이 한 번 더 이어질 확률(천분율)
    pub slip_permille: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Done {
    pub outcome: Option<Outcome>,
    pub ticks: u32,
    pub hits: u32,
    pub boss_hp: i32,
    pub obs: Vec<f32>,
}

pub struct Env {
    pub state: State,
    seen: VecDeque<Sight>,
    past: VecDeque<Input>,
    last: Action,
    rng: Rng,
    pub record: Option<Replay>,
}

/// 고른 행동의 n번째 틱에 누를 버튼. 누르는 순간이 필요한 버튼은 앞의 절반만 누른다.
pub fn buttons(a: &Action, n: usize) -> Input {
    let mut i = Input::NONE;
    let mut on = |yes: bool, b: Button| {
        if yes {
            i = i.with(b);
        }
    };
    let tap = n < HOLD / 2;
    on(a[0] == 0, Button::Left);
    on(a[0] == 2, Button::Right);
    on(a[1] == 1, Button::Down);
    on(a[2] == 1, Button::Jump);
    on(a[3] == 1 && tap, Button::Dash);
    on(a[4] == 1 && tap, Button::Attack);
    on(a[5] == 1 && tap, Button::Strong);
    on(a[6] == 1 && tap, Button::Shield);
    on(a[7] == 1 && tap, Button::Teleport);
    i
}

impl Env {
    /// 사람의 한계를 흉내 내는 난수는 전투의 난수와 따로 둔다.
    pub fn new(c: &Content, state: State, noise: u64, record: Option<Replay>) -> Self {
        let first = Sight::of(c, &state);
        Env {
            state,
            seen: VecDeque::from([first]),
            past: VecDeque::from([Input::NONE; PAST]),
            last: [1, 0, 0, 0, 0, 0, 0, 0],
            rng: Rng::new(noise ^ 0x51AB_77E1_0C0D_E001),
            record,
        }
    }

    /// 버튼 그대로 한 틱. 사람의 기록을 넣어 볼 때도 이 길을 쓴다.
    pub fn tick(&mut self, c: &Content, l: &Limits, i: Input) -> Vec<Event> {
        let ev = step(c, &mut self.state, i);
        if let Some(r) = &mut self.record {
            r.push(i, &self.state);
            r.finish(&self.state);
        }
        self.seen.push_back(Sight::of(c, &self.state));
        while self.seen.len() > l.delay + 1 {
            self.seen.pop_front();
        }
        ev
    }

    /// 행동 하나를 HOLD틱 동안 하고 보상을 돌려준다.
    pub fn act(&mut self, c: &Content, l: &Limits, mut a: Action) -> f32 {
        if self.rng.below(1000) < l.slip_permille {
            a = self.last;
        }
        self.last = a;
        let mut reward = -0.002;
        for n in 0..HOLD {
            for e in self.tick(c, l, buttons(&a, n)) {
                reward += match e {
                    Event::BossHit { damage } => 10.0 * damage as f32 / c.boss.hp as f32,
                    Event::PlayerHit { damage, .. } => -4.0 * damage as f32 / c.job.hp as f32,
                    Event::End {
                        outcome: Outcome::Win,
                    } => 5.0,
                    Event::End { .. } => -3.0,
                    _ => 0.0,
                };
            }
            if self.state.outcome.is_some() {
                break;
            }
        }
        self.past.pop_front();
        self.past.push_back(buttons(&a, 0));
        reward
    }

    /// 화면에서 보이는 것만 숫자로 적는다.
    pub fn observe(&self, c: &Content, out: &mut Vec<f32>) {
        let from = out.len();
        let now = Sight::of(c, &self.state);
        let old = self.seen.front().unwrap_or(&now);
        let j = &c.job;
        let p = &now.player;
        let b = |v: bool| if v { 1.0 } else { 0.0 };
        let part = |v: i32, max: i32| v as f32 / max.max(1) as f32;
        let wide = px(c.stage.width) as f32;
        let tall = px(c.stage.ceiling) as f32;
        let mx = now.body.center_x();
        let (kind, t) = p.swing.map_or((0.0, 0.0), |s| {
            let d = s.kind.data(c);
            let k = if s.kind == gt_core::state::SwingKind::Attack {
                1.0
            } else {
                -1.0
            };
            (k, part(s.t, d.startup + d.active + d.recovery))
        });
        out.extend([
            mx as f32 / wide * 2.0 - 1.0,
            p.y as f32 / tall * 4.0,
            p.vx as f32 / j.run_speed as f32,
            p.vy as f32 / j.jump_speed as f32,
            p.facing as f32,
            b(p.grounded),
            b(p.air_dash),
            part(p.hp, j.hp),
            part(p.dash, j.dash.ticks),
            part(p.dash_cd, j.dash.cooldown),
            b(p.dash_cd == 0),
            part(p.invuln, j.hurt_invuln),
            part(p.shield, j.shield.ticks),
            part(p.shield_cd, j.shield.cooldown),
            b(p.shield_cd == 0),
            kind,
            t,
            part(p.strong_cd, j.strong.cooldown),
            b(p.strong_cd == 0),
            part(p.teleport_cd, j.teleport.cooldown),
            b(p.teleport_cd == 0),
            part(p.drop, 12),
            b(p.y > 0 && p.grounded),
            1.0 - self.state.tick as f32 / c.stage.time_limit as f32,
        ]);
        let rel = |x: i32| ((x - mx) as f32 / px(300) as f32).clamp(-4.0, 4.0);
        out.extend([
            rel(old.boss.center_x()),
            old.boss.center_x() as f32 / wide * 2.0 - 1.0,
            part(old.boss_hp, c.boss.hp),
            b(old.look == Look::Calm),
            b(old.look == Look::Casting),
            b(matches!(old.look, Look::Overheat { .. })),
            match old.look {
                Look::Overheat { left } => part(left, c.boss.overheat.ticks),
                _ => 0.0,
            },
        ]);
        // 늦게 본 만큼 앞으로 밀어 지금의 자리를 어림해 준다. 새로 나온 공격은 여전히 늦게 보인다.
        let lag = (now.tick - old.tick) as i32;
        let mut hz: Vec<_> = old
            .hazards
            .iter()
            .map(|h| ahead(h, lag))
            .filter(|h| h.active > 0)
            .collect();
        hz.sort_by_key(|h| ((h.rect.center_x() - mx).abs(), h.rect.y, h.pattern));
        for n in 0..SLOTS {
            match hz.get(n) {
                Some(h) => out.extend([
                    1.0,
                    rel(h.rect.x),
                    rel(h.rect.right()),
                    ((h.rect.y - p.y) as f32 / px(150) as f32).clamp(-4.0, 4.0),
                    ((h.rect.top() - p.y) as f32 / px(150) as f32).clamp(-4.0, 4.0),
                    h.vx as f32 / 1500.0,
                    h.vy as f32 / 3500.0,
                    h.delay as f32 / 60.0,
                    b(h.delay == 0),
                ]),
                None => out.extend([0.0; 9]),
            }
        }
        for i in &self.past {
            out.extend(Button::ALL.map(|k| b(i.has(k))));
        }
        debug_assert_eq!(out.len() - from, OBS);
    }
}

/// 여러 전투를 함께 진행한다. seeds를 주면 그 시드만 한 번씩 돌고(평가), 없으면 끝없이 새 전투를 연다(학습).
pub struct Batch {
    pub content: Content,
    pub limits: Limits,
    pub envs: Vec<Env>,
    rng: Rng,
    fixed: bool,
}

impl Batch {
    pub fn training(content: Content, limits: Limits, n: usize, seed: u64) -> Self {
        let mut b = Batch {
            content,
            limits,
            envs: Vec::new(),
            rng: Rng::new(seed),
            fixed: false,
        };
        for _ in 0..n {
            let e = b.fresh();
            b.envs.push(e);
        }
        b
    }

    pub fn evaluation(content: Content, limits: Limits, seeds: &[u64], by: &str) -> Self {
        let envs = seeds
            .iter()
            .map(|s| {
                let st = State::new(&content, *s);
                let r = Replay::start(&content, *s, &st, by);
                Env::new(&content, st, *s, Some(r))
            })
            .collect();
        Batch {
            content,
            limits,
            envs,
            rng: Rng::new(0),
            fixed: true,
        }
    }

    /// 학습 시드는 2의 40제곱부터 써서, 평가용 작은 시드와 겹치지 않는다.
    fn fresh(&mut self) -> Env {
        let c = &self.content;
        let r = &mut self.rng;
        let seed = (r.next_u64() >> 8) | (1 << 40);
        let mut s = State::new(c, seed);
        // 절반은 다른 자리와 다른 체력에서 시작해 순서를 외우지 못하게 한다.
        if r.below(2) == 0 {
            s.player.x = px(r.range(0, c.stage.width - c.job.w));
            s.boss.x = px(r.range(c.boss.margin, c.stage.width - c.boss.margin - c.boss.w));
            s.boss.target_x = s.boss.x;
            s.boss.hp = r.range(c.boss.hp / 10, c.boss.hp);
            s.boss.casts = r.range(0, c.boss.overheat.every - 1);
        }
        Env::new(c, s, seed, None)
    }

    pub fn observe(&self) -> Vec<f32> {
        let mut v = Vec::with_capacity(self.envs.len() * OBS);
        self.envs
            .iter()
            .for_each(|e| e.observe(&self.content, &mut v));
        v
    }

    /// (보상, 끝난 전투의 결과)
    pub fn step(&mut self, actions: &[Action]) -> (Vec<f32>, Vec<Option<Done>>) {
        let mut rewards = Vec::with_capacity(self.envs.len());
        let mut dones = Vec::with_capacity(self.envs.len());
        for (i, a) in actions.iter().enumerate() {
            let e = &mut self.envs[i];
            if e.state.outcome.is_some() {
                rewards.push(0.0);
                dones.push(None);
                continue;
            }
            rewards.push(e.act(&self.content, &self.limits, *a));
            let s = &e.state;
            if s.outcome.is_none() {
                dones.push(None);
                continue;
            }
            let mut d = Done {
                outcome: s.outcome,
                ticks: s.tick,
                hits: s.player.hits_taken,
                boss_hp: s.boss.hp,
                obs: Vec::with_capacity(OBS),
            };
            e.observe(&self.content, &mut d.obs);
            dones.push(Some(d));
            if !self.fixed {
                self.envs[i] = self.fresh();
            }
        }
        (rewards, dones)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{data, run};

    const LIMITS: Limits = Limits {
        delay: 12,
        slip_permille: 100,
    };

    /// 플레이한 입력을 학습 환경에 넣으면 틱마다 같은 상태가 나온다.
    #[test]
    fn played_inputs_give_the_same_fight_in_the_env() {
        let c = data::builtin().unwrap();
        for seed in 0..5 {
            let r = run::fight(
                &c,
                seed,
                run::make_bot("rule", seed, 12).unwrap().as_mut(),
                "rule",
            )
            .1;
            let again = Replay::start(&c, seed, &r.initial().unwrap(), "rule");
            let mut e = Env::new(&c, r.initial().unwrap(), 0, Some(again));
            for i in r.iter_inputs() {
                e.tick(&c, &LIMITS, i);
            }
            assert_eq!(e.record.unwrap(), r);
        }
    }

    /// 학습 환경에서 고른 행동도 그대로 다시보기가 된다.
    #[test]
    fn env_fights_replay_exactly() {
        let c = data::builtin().unwrap();
        let mut b = Batch::evaluation(c.clone(), LIMITS, &[7, 8], "random");
        let mut r = Rng::new(3);
        for _ in 0..3000 {
            let a: Vec<Action> = (0..2)
                .map(|_| ACTIONS.map(|n| r.below(n as u32) as i64))
                .collect();
            b.step(&a);
        }
        for e in &b.envs {
            assert!(e.state.outcome.is_some());
            assert!(e.record.as_ref().unwrap().verify(&c).unwrap().ok);
        }
    }

    #[test]
    fn observation_is_delayed_for_the_boss_only() {
        let c = data::builtin().unwrap();
        let s = crate::Setup {
            pattern: Some("pots".into()),
            wait: Some(1),
            ..Default::default()
        }
        .state(&c, 1)
        .unwrap();
        let mut e = Env::new(&c, s, 0, None);
        let slot = OWN + 7;
        let mut first = None;
        for t in 1..=30 {
            e.tick(&c, &LIMITS, Input::of(&[Button::Right]));
            let mut o = Vec::new();
            e.observe(&c, &mut o);
            assert!(o[2] > 0.0, "자기 속도는 바로 보인다");
            if first.is_none() && o[slot] > 0.0 {
                first = Some(t);
            }
        }
        assert_eq!(first, Some(1 + LIMITS.delay as i32));
    }
}
