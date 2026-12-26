//! 학습용 묶음 전투. 한 판을 진행하는 길은 화면과 같은 gt_core::step 하나다.
use std::collections::VecDeque;

use gt_core::{
    Button, Content, Event, Input, Outcome, State,
    content::StatusKind,
    geom::{px, vel},
    physics,
    rng::Rng,
    step,
};

use crate::{
    Replay, Sight,
    bot::RuleBot,
    sight::{Look, ahead},
};

/// 한 번 고른 행동이 이어지는 틱.
pub const HOLD: usize = 4;
pub type Action = [i64; 6];
/// 행동 묶음: 좌우(왼쪽, 멈춤, 오른쪽), 위아래(아래, 없음, 위), 점프, 대시, 텔레포트, 손(없음과 SKILLS 가운데 하나)
pub const ACTIONS: Action = [3, 3, 2, 2, 2, 1 + SKILLS.len() as i64];
const SKILLS: [Button; 12] = [
    Button::Attack,
    Button::Strong,
    Button::Shield,
    Button::Buff,
    Button::Burst,
    Button::Bind,
    Button::Phase,
    Button::Potion,
    Button::Cleanse,
    Button::Hold,
    Button::Flick,
    Button::Plant,
];
/// 누르고 있어야 이어지는 버튼
const fn kept(b: Button) -> bool {
    matches!(b, Button::Attack | Button::Hold)
}
pub const STAY: Action = [1, 1, 0, 0, 0, 0];
const SLOTS: usize = 10;
const SLOT: usize = 12;
const PAST: usize = 3;
const OWN: usize = 34 + 7 + KEEP * 3 + StatusKind::COUNT;
const FOE: usize = 11;
/// 스킬 칸 수
const KEEP: usize = 10;
pub const OBS: usize = OWN + FOE + SLOTS * SLOT + PAST * Button::COUNT;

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
    on(a[1] == 0, Button::Down);
    on(a[1] == 2, Button::Up);
    on(a[2] == 1 && tap, Button::Jump);
    on(a[3] == 1 && tap, Button::Dash);
    on(a[4] == 1 && tap, Button::Teleport);
    for (k, b) in SKILLS.into_iter().enumerate() {
        on(a[5] == k as i64 + 1 && (tap || kept(b)), b);
    }
    i
}

/// 틱마다 누른 버튼 HOLD개를 가장 가까운 행동 하나로 옮긴다. 사람과 봇의 기록에서 배울 때 쓴다.
pub fn nearest(prev: Input, window: &[Input]) -> Action {
    let held = |b: Button| window.iter().filter(|i| i.has(b)).count() * 2 >= window.len().max(1);
    let mut last = prev;
    let mut fresh = Input::NONE;
    for i in window {
        for b in Button::ALL {
            if i.has(b) && !last.has(b) {
                fresh = fresh.with(b);
            }
        }
        last = *i;
    }
    let way = |minus: Button, plus: Button| 1 + held(plus) as i64 - held(minus) as i64;
    let skill = SKILLS
        .into_iter()
        .rposition(|b| fresh.has(b) || (kept(b) && held(b)))
        .map_or(0, |k| k as i64 + 1);
    [
        way(Button::Left, Button::Right),
        way(Button::Down, Button::Up),
        fresh.has(Button::Jump) as i64,
        fresh.has(Button::Dash) as i64,
        fresh.has(Button::Teleport) as i64,
        skill,
    ]
}

impl Env {
    /// 사람의 한계를 흉내 내는 난수는 전투의 난수와 따로 둔다.
    pub fn new(c: &Content, state: State, noise: u64, record: Option<Replay>) -> Self {
        let first = Sight::of(c, &state);
        Env {
            state,
            seen: VecDeque::from([first]),
            past: VecDeque::from([Input::NONE; PAST]),
            last: STAY,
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
                    Event::BossHit { damage, .. } => 10.0 * damage as f32 / c.boss.hp as f32,
                    Event::PlayerHit { damage, .. } | Event::Touch { damage } => {
                        -4.0 * damage as f32 / c.spec.hp as f32
                    }
                    Event::Status { .. } => -0.3,
                    Event::Down { .. } => -2.0,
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

    /// 같은 화면을 본 규칙 봇이라면 고를 행동
    pub fn expert(&self, c: &Content) -> Action {
        let now = Sight::of(c, &self.state);
        let old = self.seen.front().unwrap_or(&now).clone();
        let lag = (now.tick - old.tick) as i32;
        let plan = RuleBot::advise(c, &old.with_self(&now), lag, HOLD as i32);
        nearest(Input::NONE, &plan)
    }

    /// 화면에서 보이는 것만 숫자로 적는다.
    pub fn observe(&self, c: &Content, out: &mut Vec<f32>) {
        let from = out.len();
        let now = Sight::of(c, &self.state);
        let old = self.seen.front().unwrap_or(&now);
        let (j, m) = (&c.job, &c.job.moves);
        let p = &now.player;
        let b = |v: bool| if v { 1.0 } else { 0.0 };
        let part = |v: i32, max: i32| v as f32 / max.max(1) as f32;
        let wide = px(c.stage.width) as f32;
        let tall = px(c.stage.ceiling) as f32;
        let walk = vel(c.physics.walk_speed) as f32;
        let jump = vel(c.physics.jump_speed) as f32;
        let mx = p.x;
        let (skill, t) = p.casting(c).map_or((-1.0, 0.0), |(s, t)| {
            (
                part(p.cast.map_or(0, |k| k.skill as i32), KEEP as i32),
                part(t, s.total()),
            )
        });
        let line = |i: Option<u8>| i.map_or(-1.0, |i| i as f32 / c.stage.lines.len() as f32);
        out.extend([
            mx as f32 / wide * 2.0 - 1.0,
            p.y as f32 / tall * 4.0,
            p.vx as f32 / walk,
            p.vy as f32 / jump,
            p.push as f32 / walk / 3.0,
            p.facing as f32,
            b(p.grounded()),
            line(p.ground),
            b(p.climb.is_some()),
            b(p.air_double),
            b(p.air_up),
            part(p.clean, c.rules.cleanse.guard),
            part(p.touch_guard, c.boss.touch.every),
            part(p.dash, m.dash.map_or(1, |d| d.ticks)),
            part(p.hp, c.spec.hp),
            part(p.mp, c.spec.mp),
            part(p.gauge, j.gauge_max),
            part(p.lives, c.rules.lives),
            part(p.down, c.rules.respawn),
            part(p.invuln, c.rules.hurt_invuln),
            part(p.shield, 45),
            part(p.buff, 600),
            b(p.buff > 0),
            part(p.status_guard, c.rules.status_guard),
            p.mash as f32,
            b(p.cast.is_some()),
            skill,
            t,
            b(p.can_cancel(c)),
            1.0 - self.state.tick as f32 / c.stage.time_limit as f32,
            part(now.prep, c.rules.prep),
            p.holding(c)
                .map_or(0.0, |(k, t)| part(t, k.hold.map_or(1, |h| h.most()))),
            now.placed.map_or(0.0, |k| k.left as f32 / 600.0),
            now.placed.map_or(0.0, |k| {
                ((k.x - mx) as f32 / px(300) as f32).clamp(-4.0, 4.0)
            }),
        ]);
        for t in [
            p.cd.down_jump,
            p.cd.double_jump,
            p.cd.up_jump,
            p.cd.teleport,
            p.cd.dash,
            p.cd.potion,
            p.cd.cleanse,
        ] {
            out.push((t as f32 / 120.0).min(4.0));
        }
        for n in 0..KEEP {
            let k = j.skills.get(n);
            let cd = p.skill_cd.get(n).copied().unwrap_or(0);
            out.push((cd as f32 / 300.0).min(4.0));
            out.push(b(k.is_some() && p.ready(c, n)));
            out.push(k.map_or(0.0, |k| part(p.stock[n], k.charges)));
        }
        out.extend(p.status.map(|t| t as f32 / 120.0));
        let rel = |x: i32| ((x - mx) as f32 / px(300) as f32).clamp(-4.0, 4.0);
        let left = match old.look {
            Look::Overheat { left } => left,
            _ => 0,
        };
        out.extend([
            rel(old.boss.center_x()),
            old.boss.center_x() as f32 / wide * 2.0 - 1.0,
            part(old.boss_hp, c.boss.hp),
            b(old.look == Look::Calm),
            b(old.look == Look::Casting),
            b(left > 0),
            part(left, c.boss.overheat.ticks),
            old.bound as f32 / 300.0,
            (old.resist as f32 / 600.0).min(4.5),
            part(old.phase, c.boss.phases.len() as i32),
            b(old.boss_seen),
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
                    h.vx as f32 / vel(300) as f32,
                    h.vy as f32 / vel(800) as f32,
                    h.delay as f32 / 60.0,
                    b(h.delay == 0),
                    part(h.data(c).damage.amount(c.spec.hp), c.spec.hp),
                    b(h.data(c).status.is_some()),
                    h.active as f32 / 60.0,
                ]),
                None => out.extend([0.0; SLOT]),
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
            s.player.x = px(r.range(c.job.w, c.stage.width - c.job.w));
            s.player.y = px([0, 90, 160, 300][r.below(4) as usize]);
            physics::place(c, &mut s.player);
            s.prep = 0;
            s.player.hp = r.range(c.spec.hp / 3, c.spec.hp);
            s.player.gauge = r.range(0, c.job.gauge_max);
            let near = s.player.x / px(1) + r.range(-700, 700);
            s.boss.x = px(near.clamp(c.boss.margin, c.stage.width - c.boss.margin - c.boss.w));
            s.boss.target_x = s.boss.x;
            s.boss.hp = r.range(c.boss.hp / 10, c.boss.hp);
            s.boss.phase = s.phase_by_hp(c) as u8;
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

    /// 전투마다 규칙 봇의 답. 앞을 그려 보는 계산이 무거워 네 갈래로 나눈다.
    pub fn expert(&self) -> Vec<Action> {
        let c = &self.content;
        let part = self.envs.len().div_ceil(4).max(1);
        std::thread::scope(|sc| {
            let hs: Vec<_> = self
                .envs
                .chunks(part)
                .map(|es| sc.spawn(move || es.iter().map(|e| e.expert(c)).collect::<Vec<_>>()))
                .collect();
            hs.into_iter()
                .flat_map(|h| h.join().unwrap_or_default())
                .collect()
        })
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

/// 기록 하나를 (본 것, 한 행동) 짝으로 바꾼다. 사람이나 봇을 흉내 내는 학습에 쓴다.
/// 입력은 틱마다 그대로 넣으므로 전투는 기록과 똑같이 흘러간다.
pub fn lesson(c: &Content, l: &Limits, r: &Replay) -> Result<(Vec<f32>, Vec<Action>), String> {
    let mut e = Env::new(c, r.initial()?, 0, None);
    let inputs: Vec<Input> = r.iter_inputs().collect();
    let (mut obs, mut acts) = (Vec::new(), Vec::new());
    let mut prev = Input::NONE;
    for w in inputs.as_chunks::<HOLD>().0 {
        e.observe(c, &mut obs);
        let a = nearest(prev, w);
        acts.push(a);
        for i in w {
            e.tick(c, l, *i);
        }
        e.past.pop_front();
        e.past.push_back(buttons(&a, 0));
        prev = w[HOLD - 1];
        if e.state.outcome.is_some() {
            break;
        }
    }
    Ok((obs, acts))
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
        for _ in 0..3700 {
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
        let slot = OWN + FOE;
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

    /// 행동으로 옮겼다가 다시 버튼으로 바꾸면 같은 행동이 나온다.
    #[test]
    fn actions_survive_the_round_trip() {
        let mut r = Rng::new(3);
        for _ in 0..500 {
            let a: Action = ACTIONS.map(|n| r.below(n as u32) as i64);
            let w: Vec<_> = (0..HOLD).map(|n| buttons(&a, n)).collect();
            assert_eq!(nearest(Input::NONE, &w), a);
        }
    }

    #[test]
    fn lessons_have_one_action_per_view() {
        let c = data::builtin().unwrap();
        let mut b = run::make_bot("rule", 3, 12).unwrap();
        let (f, r) = run::fight(&c, 3, b.as_mut(), "rule");
        let (o, a) = lesson(&c, &LIMITS, &r).unwrap();
        assert_eq!(o.len(), a.len() * OBS);
        assert_eq!(a.len(), f.ticks as usize / HOLD);
        assert!(a.iter().any(|a| a[5] == 1) && a.iter().any(|a| a[2] == 1));
    }
}
