use std::collections::VecDeque;

use gt_core::{Button, Content, Event, Input, State, content::StatusKind, px, rng::Rng, step};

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
            self.now = Input(self.rng.below(1 << Button::COUNT) as u16);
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
    /// 보이는 화면이 늦은 만큼 공격을 앞으로 밀어 본다.
    lag: i32,
    plan: Plan,
    t: i32,
    last: Input,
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
            lag,
            plan: Plan {
                dir: 0,
                kind: Kind::Walk,
            },
            t: THINK,
            last: Input::NONE,
        }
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

    fn score(c: &Content, from: &State, plan: Plan, goal: Option<i32>, until: i32) -> i64 {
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
                    Event::PlayerHit { damage, .. } => -(damage as i64) * (160 - t as i64) / 100,
                    Event::Down { .. } => -4000,
                    Event::Status { .. } => -250,
                    Event::ShieldBlock { .. } => -40,
                    Event::BossHit { damage, .. } => {
                        damage as i64 * 1000 / c.boss.hp as i64 * 34 / 10
                    }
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
            score -= ((far - 120).max(0) + (60 - far).max(0)) as i64 / 4;
        }
        // 쓸데없이 아껴 둔 기술을 쓰지 않게 한다.
        score
            - match plan.kind {
                Kind::Walk | Kind::Hit => 0,
                Kind::Jump(_) | Kind::Double | Kind::DownJump => 6,
                Kind::UpJump | Kind::Teleport(_) => 25,
                Kind::Press(_) => 90,
            }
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
                .is_some_and(|i| {
                    let k = &c.job.skills[i];
                    p.skill_cd[i] == 0 && p.mp >= k.mp && p.gauge >= k.gauge
                })
        };
        if p.has(StatusKind::Stone) {
            let dir = if p.mash == 1 { -1 } else { 1 };
            return Plan {
                dir,
                kind: Kind::Walk,
            };
        }
        if p.cd.potion == 0 && p.hp * 1000 < c.spec.hp * 480 {
            return press(Button::Potion);
        }
        let danger = !s.hazards.is_empty();
        let reach = px(130) + see.boss.w / 2;
        let ready = far < reach && p.facing == to_boss && !p.has(StatusKind::Seal);
        if ready && !danger {
            let window =
                matches!(see.look, Look::Overheat { left } if left > 150) || see.bound > 90;
            if skill(Button::Burst) && skill(Button::Bind) && p.buff == 0 && skill(Button::Buff) {
                return press(Button::Buff);
            }
            if skill(Button::Burst) && p.buff > 60 && skill(Button::Bind) {
                return press(Button::Bind);
            }
            if skill(Button::Burst) && (window || p.buff > 0 || !skill(Button::Buff)) {
                return press(Button::Burst);
            }
            if window && p.buff == 0 && skill(Button::Buff) {
                return press(Button::Buff);
            }
        }

        let goal = Self::refuge(c, &s);
        // 빈틈에는 가서 때린다.
        let calm = Plan {
            dir: to_boss,
            kind: if far < reach { Kind::Hit } else { Kind::Walk },
        };
        if !danger {
            if far >= reach && far > px(330) && p.grounded() && p.cd.double_jump == 0 {
                return Plan {
                    dir: to_boss,
                    kind: Kind::Double,
                };
            }
            if ready && skill(Button::Strong) {
                return press(Button::Strong);
            }
            return calm;
        }

        let mut plans = vec![calm, press(Button::Strong)];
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
        plans.push(press(Button::Shield));
        plans.push(press(Button::Phase));
        // 하던 동작을 이어 가는 것도 후보다.
        let soon = s.hazards.iter().map(|h| h.delay).min().unwrap_or(0);
        let until = AHEAD.max((soon + 30).min(110));
        let best = |a: &(i64, Plan), b: &(i64, Plan)| a.0.cmp(&b.0);
        // 점수가 같으면 앞에 적은 것을 고른다.
        plans
            .into_iter()
            .rev()
            .map(|q| (Self::score(c, &s, q, goal, until), q))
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
            self.plan = self.think(c, see);
            self.t = 0;
        }
        let mut out = self.plan.input(self.t);
        self.t += 1;
        // 누르는 순간이 필요한 버튼을 이어 누르고 있으면 한 틱 뗀다.
        if self.t == 1 {
            for b in Button::ALL {
                let held = matches!(
                    b,
                    Button::Left | Button::Right | Button::Up | Button::Down | Button::Attack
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
