use std::collections::VecDeque;

use gt_core::{
    Button, Content, Event, Input, State,
    content::{Effect, StatusKind},
    px,
    rng::Rng,
    step,
};

use crate::sight::{Look, Sight};

/// 화면 정보를 보고 버튼을 고르는 쪽. 상태를 직접 만질 수 없다.
pub trait Bot {
    fn act(&mut self, c: &Content, see: &Sight) -> Input;
}

pub struct RandomBot {
    rng: Rng,
    hold: u32,
    now: Input,
}

impl RandomBot {
    pub const fn new(seed: u64) -> Self {
        // 전투의 난수와 같은 줄을 쓰지 않게 갈라 둔다.
        RandomBot {
            rng: Rng::new(seed ^ 0xA5A5_5A5A_1234_4321),
            hold: 0,
            now: Input::NONE,
        }
    }
}

impl Bot for RandomBot {
    fn act(&mut self, _: &Content, _: &Sight) -> Input {
        if self.hold == 0 {
            self.hold = 4 + self.rng.below(16);
            self.now = Input(self.rng.below(1 << Button::COUNT));
        }
        self.hold -= 1;
        self.now
    }
}

/// 반응이 늦은 사람처럼, 보스와 공격은 delay틱 전의 화면으로 본다.
pub struct Delayed<B> {
    bot: B,
    delay: usize,
    seen: VecDeque<Sight>,
}

impl<B: Bot> Delayed<B> {
    pub const fn new(bot: B, delay: usize) -> Self {
        Delayed {
            bot,
            delay,
            seen: VecDeque::new(),
        }
    }
}

impl<B: Bot> Bot for Delayed<B> {
    fn act(&mut self, c: &Content, see: &Sight) -> Input {
        self.seen.push_back(see.clone());
        if self.seen.len() > self.delay + 1 {
            self.seen.pop_front();
        }
        let old = self.seen[0].clone().with_self(see);
        self.bot.act(c, &old)
    }
}

/// 보이는 공격을 잠깐 앞까지 그려 보고, 덜 맞고 더 때리는 동작을 고르는 기준 봇.
/// 숨은 정보는 쓰지 않는다. `Sight::imagine`이 만든 상상 속 전투에서만 시험해 본다.
pub struct RuleBot {
    style: Style,
    /// 사람처럼 가끔 새 판단 대신 하던 동작을 이어 갈 확률(천분율)
    slip: u32,
    rng: Rng,
    /// 보이는 화면이 늦은 만큼 공격을 앞으로 밀어 본다.
    lag: i32,
    plan: Plan,
    t: i32,
    last: Input,
}

/// 싸우는 방식. 전략 실험실이 이 값들을 바꿔 가며 견준다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub name: &'static str,
    pub idea: &'static str,
    burst: Burst,
    /// 피해를 주는 것과 맞지 않는 것 사이의 무게. 클수록 욕심을 낸다
    greed: i64,
    /// 공격이 닿는 거리의 천분율. 클수록 멀리 선다
    stand: i32,
    /// 등갓과 깜박임을 쓰는가
    guard: bool,
}

/// 큰 기술을 언제 몰아 쓰는가
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Burst {
    /// 준비, 바인드, 극딜을 잇고, 바인드가 없으면 준비와 극딜만 잇는다
    Chain,
    /// 차는 대로 쓴다
    Now,
    /// 과열이나 바인드 동안에만 쓴다
    Window,
}

impl Style {
    pub const ALL: [Style; 6] = [
        Style {
            name: "균형",
            idea: "피하면서 틈마다 때리고, 큰 기술은 이어서 쓴다",
            burst: Burst::Chain,
            greed: 34,
            stand: 700,
            guard: true,
        },
        Style {
            name: "안전 먼저",
            idea: "공격 표시가 있으면 무조건 피하고 끝에서 때린다",
            burst: Burst::Chain,
            greed: 8,
            stand: 950,
            guard: true,
        },
        Style {
            name: "맞딜",
            idea: "작은 피해는 맞으면서 계속 때린다",
            burst: Burst::Chain,
            greed: 130,
            stand: 600,
            guard: true,
        },
        Style {
            name: "바로 극딜",
            idea: "큰 기술이 차는 대로 바로 쓴다",
            burst: Burst::Now,
            greed: 34,
            stand: 700,
            guard: true,
        },
        Style {
            name: "틈 극딜",
            idea: "과열이나 바인드 때까지 큰 기술을 아낀다",
            burst: Burst::Window,
            greed: 34,
            stand: 700,
            guard: true,
        },
        Style {
            name: "맨몸 회피",
            idea: "보호와 무적 기술 없이 움직임만으로 피한다",
            burst: Burst::Chain,
            greed: 34,
            stand: 700,
            guard: false,
        },
    ];
}

/// 몇 틱 동안 이어지는 간단한 동작
#[derive(Clone, Copy, Debug, PartialEq)]
struct Plan {
    dir: i32,
    kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Walk,
    Hit,
    /// 이만큼 기다렸다 뛴다
    Jump(i32),
    Double,
    UpJump,
    DownJump,
    Teleport(i32),
    Press(Button),
    /// 누르고 있는다
    Keep(Button),
}

/// 다시 생각하기까지의 틱. 사람도 매 틱 마음을 바꾸지는 못한다.
const THINK: i32 = 4;
const AHEAD: i32 = 64;

impl Plan {
    /// 시작하고 t틱째에 누를 버튼
    fn input(self, t: i32) -> Input {
        let mut i = match self.dir {
            -1 => Input::of(&[Button::Left]),
            1 => Input::of(&[Button::Right]),
            _ => Input::NONE,
        };
        let on = |from: i32| (from..from + 2).contains(&t);
        match self.kind {
            Kind::Walk => {}
            Kind::Hit => {
                // 바라보기만 하고 멈춰서 친다.
                if t >= 1 {
                    i = Input::NONE;
                }
                i = i.with(Button::Attack);
            }
            Kind::Jump(at) => {
                if on(at) {
                    i = i.with(Button::Jump);
                }
            }
            Kind::Double | Kind::UpJump => {
                if on(0) || on(9) {
                    i = i.with(Button::Jump);
                }
                if self.kind == Kind::UpJump && t >= 5 {
                    i = i.with(Button::Up);
                }
            }
            Kind::DownJump => {
                i = i.with(Button::Down);
                if on(0) {
                    i = i.with(Button::Jump);
                }
            }
            Kind::Teleport(v) => {
                if t < 3 {
                    match v {
                        1 => i = Input::of(&[Button::Up]),
                        -1 => i = Input::of(&[Button::Down]),
                        _ => {}
                    }
                }
                if on(0) {
                    i = i.with(Button::Teleport);
                }
            }
            Kind::Keep(b) => {
                if t >= 1 {
                    i = Input::NONE;
                }
                i = i.with(b);
            }
            Kind::Press(b) => {
                if on(0) {
                    i = i.with(b);
                }
            }
        }
        i
    }
}

impl RuleBot {
    pub const fn new(lag: i32) -> Self {
        RuleBot {
            style: Style::ALL[0],
            slip: 0,
            rng: Rng::new(0),
            lag,
            plan: Plan {
                dir: 0,
                kind: Kind::Walk,
            },
            t: THINK,
            last: Input::NONE,
        }
    }

    /// 손이 미끄러지는 봇. 난수는 전투의 난수와 따로 둔다.
    pub const fn clumsy(mut self, slip: u32, seed: u64) -> Self {
        self.slip = slip;
        self.rng = Rng::new(seed ^ 0x0C1D_5EED_7A3B_11F0);
        self
    }

    pub const fn style(mut self, s: Style) -> Self {
        self.style = s;
        self
    }

    /// 지금 화면만 보고 앞으로 n틱 동안 누를 버튼. 학습하는 AI에게 답을 알려 줄 때 쓴다.
    pub fn advise(c: &Content, see: &Sight, lag: i32, n: i32) -> Vec<Input> {
        let plan = RuleBot::new(lag).think(c, see);
        (0..n).map(|t| plan.input(t)).collect()
    }

    /// 전조가 덮은 자리에 있으면 가장 가까운 빈자리
    fn refuge(c: &Content, s: &State) -> Option<i32> {
        let p = &s.player;
        let half = px(c.job.w) / 2 + px(5);
        let still: Vec<_> = s
            .hazards
            .iter()
            .filter(|h| h.vx == 0 && (h.vy < 0 || h.rect.y < p.y + px(c.job.h)))
            .collect();
        let bad = |x: i32| {
            still
                .iter()
                .any(|h| h.rect.x < x + half && h.rect.right() > x - half)
        };
        if !bad(p.x) {
            return None;
        }
        let wide = px(c.stage.width) - half;
        (1..150)
            .flat_map(|k| [p.x + px(k * 8), p.x - px(k * 8)])
            .find(|x| (half..=wide).contains(x) && !bad(*x))
    }

    fn score(&self, c: &Content, from: &State, plan: Plan, goal: Option<i32>, until: i32) -> i64 {
        let mut s = from.clone();
        let mut score = 0i64;
        let mut after = Plan {
            dir: 0,
            kind: Kind::Walk,
        };
        for t in 0..until {
            // 짧은 동작이 끝난 뒤에는 피할 곳으로 걷는다고 본다.
            if t == 24
                && let Some(g) = goal
            {
                after.dir = (g - s.player.x).signum();
            }
            let i = if t < 24 || after.dir == 0 {
                plan.input(t)
            } else {
                after.input(t)
            };
            for e in step(c, &mut s, i) {
                score += match e {
                    // 늦게 맞을수록 고칠 기회가 있으니 조금 덜 무겁게 본다.
                    Event::PlayerHit { damage, .. } | Event::Touch { damage } => {
                        -(damage as i64) * (160 - t as i64) / 100
                    }
                    Event::Down { .. } => -4000,
                    Event::Status { .. } => -250,
                    Event::ShieldBlock { .. } => -40,
                    Event::BossHit { damage, .. } => damage as i64 * self.style.greed / 1800,
                    _ => 0,
                };
            }
            if s.outcome.is_some() {
                break;
            }
        }
        let p = &s.player;
        if let Some(g) = goal {
            score -= ((g - p.x).abs() / px(1)) as i64 * 2;
        } else {
            let far = (s.boss_rect(c).center_x() - p.x).abs() / px(1);
            let want = self.stand(c) / px(1);
            score -= ((far - want).max(0) + (want / 2 - far).max(0)) as i64 / 4;
        }
        // 쓸데없이 아껴 둔 기술을 쓰지 않게 한다.
        score
            - match plan.kind {
                Kind::Walk | Kind::Hit => 0,
                Kind::Jump(_) | Kind::Double | Kind::DownJump => 6,
                Kind::UpJump | Kind::Teleport(_) => 25,
                Kind::Press(Button::Flick) => 12,
                Kind::Keep(_) => 40,
                Kind::Press(_) => 90,
            }
    }

    /// 기본 공격이 닿는 거리(보스 몸통 가운데까지)
    fn reach(c: &Content) -> i32 {
        let hit = c.job.skills.iter().find(|k| k.button == Button::Attack);
        let far = hit.and_then(|k| {
            k.effects.iter().find_map(|e| match e {
                Effect::Hit { reach, .. } => Some(*reach),
                _ => None,
            })
        });
        px(far.unwrap_or(100) - 10 + c.boss.w / 2)
    }

    fn stand(&self, c: &Content) -> i32 {
        (Self::reach(c) as i64 * self.style.stand as i64 / 1000) as i32
    }

    fn think(&self, c: &Content, see: &Sight) -> Plan {
        let p = &see.player;
        let s = see.imagine(c, self.lag);
        let boss = see.boss.center_x();
        let to_boss = (boss - p.x).signum();
        let far = (boss - p.x).abs();
        let press = |b| Plan {
            dir: 0,
            kind: Kind::Press(b),
        };
        let skill = |b: Button| {
            c.job
                .skills
                .iter()
                .position(|k| k.button == b)
                .is_some_and(|i| p.ready(c, i))
        };
        if p.has(StatusKind::Stone) {
            let dir = if p.mash == 1 { -1 } else { 1 };
            return Plan {
                dir,
                kind: Kind::Walk,
            };
        }
        if p.cd.cleanse == 0 && p.status.iter().any(|t| *t > 30) {
            return press(Button::Cleanse);
        }
        if p.cd.potion == 0 && p.hp * 1000 < c.spec.hp * 480 {
            return press(Button::Potion);
        }
        let danger = !s.hazards.is_empty();
        if !danger && (p.climb.is_some() || (p.grounded() && p.y > see.boss.h - px(30))) {
            // 너무 높은 데서는 닿지 않는다. 한 층씩 내려간다.
            return Plan {
                dir: 0,
                kind: Kind::DownJump,
            };
        }
        let reach = Self::reach(c);
        if s.prep > 0 {
            // 준비 시간에는 자리를 잡고, 깨어나기 직전에 세워 둘 것을 세운다.
            let near = far < self.stand(c);
            if s.prep < 30 && far < px(150) && skill(Button::Plant) {
                return press(Button::Plant);
            }
            return Plan {
                dir: if near && p.facing == to_boss {
                    0
                } else {
                    to_boss
                },
                kind: Kind::Walk,
            };
        }
        let ready = far < reach && p.facing == to_boss && !p.has(StatusKind::Seal);
        if ready && !danger {
            let window =
                matches!(see.look, Look::Overheat { left } if left > 150) || see.bound > 90;
            let (burst, bind, buff) = (
                skill(Button::Burst),
                skill(Button::Bind) && see.resist == 0,
                skill(Button::Buff),
            );
            let next = match self.style.burst {
                Burst::Now if buff => Some(Button::Buff),
                Burst::Now if burst => Some(Button::Burst),
                Burst::Now if bind => Some(Button::Bind),
                Burst::Chain | Burst::Window if burst && bind && p.buff == 0 && buff => {
                    Some(Button::Buff)
                }
                Burst::Chain | Burst::Window if burst && p.buff > 60 && bind => Some(Button::Bind),
                Burst::Chain if burst && (window || p.buff > 0 || !buff) => Some(Button::Burst),
                Burst::Window if burst && window && !(buff && p.buff == 0) => Some(Button::Burst),
                Burst::Chain | Burst::Window if window && p.buff == 0 && buff => Some(Button::Buff),
                _ => None,
            };
            if let Some(b) = next {
                return press(b);
            }
        }

        let goal = Self::refuge(c, &s);
        // 빈틈에는 가서 때린다.
        let calm = Plan {
            dir: to_boss,
            kind: if far < reach { Kind::Hit } else { Kind::Walk },
        };
        if !danger {
            if far > px(620) && p.grounded() && p.cd.teleport == 0 && c.job.moves.teleport.is_some()
            {
                return Plan {
                    dir: to_boss,
                    kind: Kind::Teleport(0),
                };
            }
            if far >= reach && far > px(330) && p.grounded() && p.cd.double_jump == 0 {
                return Plan {
                    dir: to_boss,
                    kind: Kind::Double,
                };
            }
            // 하던 스킬을 끝까지 누르거나, 넉넉할 때 새로 누른다.
            let on = p.cast.is_some_and(|k| {
                let s = &c.job.skills[k.skill as usize];
                s.hold
                    .is_some_and(|h| k.t <= s.startup && k.held < h.most())
            });
            let keep = Plan {
                // 누르면서도 걸을 수 있으니, 이미 보고 있으면 제자리에 선다.
                dir: if p.facing == to_boss { 0 } else { to_boss },
                kind: Kind::Keep(Button::Hold),
            };
            if on && far < reach {
                return keep;
            }
            if ready && far < px(170) && skill(Button::Plant) {
                return press(Button::Plant);
            }
            if ready && skill(Button::Strong) {
                return press(Button::Strong);
            }
            // 보스가 멈춰 있는 틈에만 길게 누른다.
            let free = see.bound > 60 || matches!(see.look, Look::Overheat { left } if left > 60);
            if free && ready && !skill(Button::Burst) && skill(Button::Hold) {
                return keep;
            }
            if ready && skill(Button::Flick) {
                return press(Button::Flick);
            }
            return calm;
        }

        let mut plans = vec![calm, press(Button::Strong), press(Button::Flick)];
        for dir in [0, -1, 1] {
            plans.push(Plan {
                dir,
                kind: Kind::Walk,
            });
            for at in [0, 8, 16, 24] {
                plans.push(Plan {
                    dir,
                    kind: Kind::Jump(at),
                });
            }
            plans.push(Plan {
                dir,
                kind: Kind::UpJump,
            });
            if dir != 0 {
                plans.push(Plan {
                    dir,
                    kind: Kind::Double,
                });
                plans.push(Plan {
                    dir,
                    kind: Kind::Teleport(0),
                });
            }
        }
        plans.push(Plan {
            dir: 0,
            kind: Kind::Teleport(1),
        });
        plans.push(Plan {
            dir: 0,
            kind: Kind::Teleport(-1),
        });
        plans.push(Plan {
            dir: 0,
            kind: Kind::DownJump,
        });
        if self.style.guard {
            plans.push(press(Button::Shield));
            plans.push(press(Button::Phase));
        }
        // 하던 동작을 이어 가는 것도 후보다.
        let soon = s.hazards.iter().map(|h| h.delay).min().unwrap_or(0);
        let until = AHEAD.max((soon + 30).min(110));
        let best = |a: &(i64, Plan), b: &(i64, Plan)| a.0.cmp(&b.0);
        // 점수가 같으면 앞에 적은 것을 고른다.
        plans
            .into_iter()
            .rev()
            .map(|q| (self.score(c, &s, q, goal, until), q))
            .max_by(best)
            .map_or(calm, |x| x.1)
    }
}

impl Bot for RuleBot {
    fn act(&mut self, c: &Content, see: &Sight) -> Input {
        // 뛰어오르는 동작은 두 번째 점프까지 마친 뒤에 다시 생각한다.
        let hold = match self.plan.kind {
            Kind::Double | Kind::UpJump => 12,
            _ => THINK,
        };
        if self.t >= hold {
            if self.slip == 0 || self.rng.below(1000) >= self.slip {
                self.plan = self.think(c, see);
            }
            self.t = 0;
        }
        let mut out = self.plan.input(self.t);
        self.t += 1;
        // 누르는 순간이 필요한 버튼을 이어 누르고 있으면 한 틱 뗀다.
        if self.t == 1 {
            for b in Button::ALL {
                let held = matches!(
                    b,
                    Button::Left
                        | Button::Right
                        | Button::Up
                        | Button::Down
                        | Button::Attack
                        | Button::Hold
                );
                if !held && self.last.has(b) && out.has(b) {
                    out = out.without(b);
                }
            }
        }
        self.last = out;
        out
    }
}
