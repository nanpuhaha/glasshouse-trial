use std::collections::VecDeque;

use gt_core::{Button, Content, Input, rng::Rng, state::Hazard};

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
            self.now = Input(self.rng.below(256) as u8);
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

/// "예고가 보이면 피하고, 빈틈이면 공격한다"를 손으로 적은 기준 봇.
pub struct RuleBot {
    /// 보이는 화면이 늦은 만큼 공격을 앞으로 밀어 본다.
    lag: i32,
    last: Input,
}

const fn ahead(h: &Hazard, t: i32) -> Hazard {
    let mut h = *h;
    let wait = if h.delay < t { h.delay } else { t };
    h.delay -= wait;
    let go = t - wait;
    h.rect.x += h.vx * go;
    h.rect.y += h.vy * go;
    h.active -= go;
    h
}

impl RuleBot {
    pub const fn new(lag: i32) -> Self {
        RuleBot {
            lag,
            last: Input::NONE,
        }
    }

    fn think(&self, c: &Content, see: &Sight) -> Input {
        let px = gt_core::px;
        let body = see.body;
        let p = &see.player;
        let me = body.center_x();
        let hz: Vec<Hazard> = see
            .hazards
            .iter()
            .map(|h| ahead(h, self.lag))
            .filter(|h| h.active > 0)
            .collect();
        let toward = |x: i32| {
            if x > me + px(6) {
                Input::of(&[Button::Right])
            } else if x < me - px(6) {
                Input::of(&[Button::Left])
            } else {
                Input::NONE
            }
        };

        // 앞으로 n틱 안에, 옆으로만 움직이는 공격이 몸에 닿는가
        let soon = |h: &Hazard, n: i32| {
            (0..=n).any(|t| {
                let r = ahead(h, t);
                r.delay == 0 && r.rect.x < body.right() && r.rect.right() > body.x
            })
        };

        let mut out = Input::NONE;
        let mut moved = false;

        // 떨어지는 것: 겹치는 칸에서 가장 가까운 빈칸으로 나간다.
        let falling: Vec<_> = hz
            .iter()
            .filter(|h| h.vy < 0 && h.rect.top() > body.y)
            .collect();
        let covers = |x: i32| {
            falling.iter().any(|h| {
                h.rect.x < x + body.w / 2 + px(8) && h.rect.right() > x - body.w / 2 - px(8)
            })
        };
        if covers(me) {
            let limit = px(c.stage.width) - body.w / 2;
            let best = (1..120)
                .flat_map(|k| [me + px(k * 10), me - px(k * 10)])
                .find(|x| *x >= body.w / 2 && *x <= limit && !covers(*x));
            if let Some(x) = best {
                out = toward(x);
                moved = true;
                let near = falling
                    .iter()
                    .any(|h| h.delay == 0 && h.rect.y < body.top() + px(120));
                if near && p.dash_cd == 0 {
                    out = out.with(Button::Dash);
                }
            }
        }

        // 옆에서 오는 것
        let sides: Vec<_> = hz.iter().filter(|h| h.vx != 0).collect();
        let full: Vec<_> = sides
            .iter()
            .filter(|h| h.rect.top() >= px(c.stage.ceiling))
            .collect();
        if let Some(w) = full
            .iter()
            .find(|h| h.vx.signum() * (me - h.rect.center_x()) > -px(30))
        {
            // 천장까지 닿는 조각이 있으면 벽이고, 그 아랫면이 틈의 윗쪽이다.
            let base = sides
                .iter()
                .filter(|h| h.rect.x == w.rect.x && h.rect.y == 0 && h.rect.top() < w.rect.y)
                .map(|h| h.rect.top())
                .max()
                .unwrap_or(0);
            if base >= px(c.stage.platforms.first().map_or(0, |f| f.y)) {
                // 높은 틈은 발판 위에서 넘긴다.
                let f = c
                    .stage
                    .platforms
                    .iter()
                    .min_by_key(|f| (px(f.x + f.w / 2) - me).abs());
                if let Some(f) = f
                    && body.y < px(f.y)
                {
                    out = toward(px(f.x + f.w / 2));
                    moved = true;
                    if (px(f.x + f.w / 2) - me).abs() < px(f.w / 2 + 20) && p.grounded {
                        out = out.with(Button::Jump);
                    }
                }
            } else if base > 0 && p.grounded && soon(w, 9) {
                out = out.with(Button::Jump);
            } else if base == 0 && p.y > 0 && p.grounded {
                out = Input::of(&[Button::Down, Button::Jump]);
                moved = true;
            }
            let blocked = body.y < base || body.top() > w.rect.y;
            if blocked && soon(w, 3) {
                if p.dash_cd == 0 {
                    let d = if w.vx > 0 {
                        Button::Left
                    } else {
                        Button::Right
                    };
                    out = Input::of(&[d, Button::Dash]);
                    moved = true;
                } else if p.shield_cd == 0 {
                    out = out.with(Button::Shield);
                }
            }
        } else if full.is_empty() {
            for h in &sides {
                // 물줄기가 나오기 직전에는 보스 발밑을 피한다.
                if h.delay > 0
                    && h.rect.x < body.right() + px(60)
                    && h.rect.right() > body.x - px(60)
                    && !moved
                {
                    out = if me < h.rect.center_x() {
                        toward(0)
                    } else {
                        toward(px(c.stage.width))
                    };
                    moved = true;
                }
                if body.y < h.rect.top() && soon(h, 8) && p.grounded {
                    out = out.with(Button::Jump);
                }
            }
        }

        // 빈틈: 닿는 거리로 가서 때린다.
        let reach = px(c.job.attack.reach) + see.boss.w / 2 - px(16);
        let far = (see.boss.center_x() - me).abs();
        let facing_boss = p.facing == (see.boss.center_x() - me).signum();
        if !moved {
            if far > reach {
                out = Input(out.0 | toward(see.boss.center_x()).0);
            } else if !facing_boss {
                out = out.with(if see.boss.center_x() > me {
                    Button::Right
                } else {
                    Button::Left
                });
            }
        }
        if far <= reach && facing_boss {
            let safe = matches!(see.look, Look::Overheat { left } if left > self.lag + c.job.strong.startup)
                || hz.is_empty();
            if safe && p.strong_cd == 0 && p.swing.is_none() {
                out = out.with(Button::Strong);
            } else {
                out = out.with(Button::Attack);
            }
        }
        out
    }
}

impl Bot for RuleBot {
    fn act(&mut self, c: &Content, see: &Sight) -> Input {
        let mut out = self.think(c, see);
        // 누르는 순간이 필요한 버튼은 한 틱 떼었다가 다시 누른다. 점프는 높이 뛰려고 계속 누른다.
        for b in [Button::Dash, Button::Attack, Button::Strong, Button::Shield] {
            if self.last.has(b) && out.has(b) {
                out = Input(out.0 & !Input::of(&[b]).0);
            }
        }
        if self.last.has(Button::Jump) && see.player.vy > 0 {
            out = out.with(Button::Jump);
        }
        self.last = out;
        out
    }
}
