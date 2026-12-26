use serde::{Deserialize, Serialize};

use crate::{
    Button, Content, Input, Rect,
    content::{Damage, Effect, Hold, Shape, Skill, StatusKind},
    geom::px,
    rng::Rng,
};

/// 전투의 전부. 여기 없는 값은 결과에 영향을 줄 수 없다.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub tick: u32,
    /// 보스가 쓰는 난수. 등불잡이의 공격에 따라 패턴이 달라지지 않게 데미지 난수와 가른다.
    pub rng: Rng,
    pub dice: Rng,
    pub player: Player,
    pub boss: BossState,
    pub hazards: Vec<Hazard>,
    /// 세워 둔 것
    pub placed: Option<Placed>,
    /// 보스가 움직이기 전에 남은 준비 시간
    pub prep: i32,
    pub outcome: Option<Outcome>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Win,
    Dead,
    Timeout,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Player {
    /// 발의 가운데
    pub x: i32,
    pub y: i32,
    /// 스스로 움직이는 속도
    pub vx: i32,
    pub vy: i32,
    /// 맞거나 이동기로 얻은 속도. 걷기 상한과 따로 더하고 따로 줄어든다.
    pub push: i32,
    /// -1 왼쪽, 1 오른쪽
    pub facing: i32,
    /// 딛고 선 발판
    pub ground: Option<u8>,
    /// 마지막에 딛은 발판
    pub last_ground: Option<u8>,
    /// 아래 점프로 지나치는 중인 발판
    pub pass: Option<u8>,
    pub climb: Option<u8>,
    pub climb_lock: i32,
    /// 마지막에 잡았던 줄
    pub climb_from: Option<u8>,
    /// 이번에 떠 있는 동안 더블 점프와 윗점프를 썼는가. 서로 이어서 한 번씩 쓸 수 있다
    pub air_double: bool,
    pub air_up: bool,
    pub coyote: i32,
    pub dash: i32,
    pub dash_dir: i32,
    pub hp: i32,
    pub mp: i32,
    pub gauge: i32,
    pub lives: i32,
    /// 쓰러진 뒤 돌아오기까지
    pub down: i32,
    pub invuln: i32,
    pub shield: i32,
    pub buff: i32,
    pub buff_damage: i32,
    pub status: [i32; StatusKind::COUNT],
    pub status_guard: i32,
    /// 이슬병을 쓴 뒤 어떤 상태이상도 걸리지 않는 시간
    pub clean: i32,
    /// 보스의 몸에 다시 아프기까지
    pub touch_guard: i32,
    pub mash: i32,
    pub cast: Option<Cast>,
    pub cd: Cooldowns,
    /// 스킬마다 하나가 다시 차기까지 남은 틱과 지금 모아 둔 개수
    pub skill_cd: Vec<i32>,
    pub stock: Vec<i32>,
    pub buffers: [i32; Button::COUNT],
    pub prev: Input,
    pub hits_taken: u32,
    /// 방금 순간 이동한 거리. 다음 틱에 0이 된다
    pub jumped_by: (i32, i32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cooldowns {
    pub down_jump: i32,
    pub double_jump: i32,
    pub up_jump: i32,
    pub teleport: i32,
    pub dash: i32,
    pub potion: i32,
    pub cleanse: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cast {
    pub skill: u8,
    /// 시작한 뒤 지난 틱
    pub t: i32,
    pub hit: bool,
    /// 누르고 있은 틱
    pub held: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placed {
    pub skill: u8,
    /// 발치의 가운데
    pub x: i32,
    pub y: i32,
    pub left: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BossState {
    /// 몸의 왼쪽 끝
    pub x: i32,
    pub hp: i32,
    pub target_x: i32,
    pub mode: BossMode,
    pub phase: u8,
    pub casts: i32,
    pub last: Option<u8>,
    /// 다음에 반드시 쓸 패턴. 단계가 바뀔 때와 시나리오에서 쓴다.
    pub queued: Option<u8>,
    pub bound: i32,
    /// 묶임이 풀린 뒤부터 줄어든다
    pub bind_resist: i32,
    /// 이번 묶임이 더 늘어날 수 있는 한도, 이미 늘어난 만큼, 묶인 동안 받은 피해
    pub bind_room: i32,
    pub bind_added: i32,
    pub bind_dealt: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BossMode {
    Idle { left: i32 },
    Cast { pattern: u8, left: i32 },
    Recover { left: i32 },
    Overheat { left: i32 },
}

/// 전조(delay)가 끝나면 active 동안 맞히는 사각형.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hazard {
    pub rect: Rect,
    pub vx: i32,
    pub vy: i32,
    /// 전조가 나타나기까지. 이동안은 화면에도 없다.
    pub wait: i32,
    pub delay: i32,
    pub delay_max: i32,
    pub active: i32,
    pub pattern: u8,
    pub attack: u8,
}

impl Hazard {
    pub const fn live(&self) -> bool {
        self.wait == 0 && self.delay == 0
    }
    pub const fn seen(&self) -> bool {
        self.wait == 0
    }
    pub fn data<'a>(&self, c: &'a Content) -> &'a crate::content::Attack {
        &c.boss.patterns[self.pattern as usize].attacks[self.attack as usize]
    }
    pub fn shape<'a>(&self, c: &'a Content) -> &'a Shape {
        &self.data(c).shape
    }
}

impl Player {
    pub const fn has(&self, k: StatusKind) -> bool {
        self.status[k as usize] > 0
    }
    pub const fn grounded(&self) -> bool {
        self.ground.is_some()
    }
    /// 지금 스스로 움직일 수 있는가
    pub const fn free(&self) -> bool {
        self.down == 0 && !self.has(StatusKind::Stun) && !self.has(StatusKind::Stone)
    }
    pub fn casting<'a>(&self, c: &'a Content) -> Option<(&'a Skill, i32)> {
        self.cast.map(|k| (&c.job.skills[k.skill as usize], k.t))
    }
    /// 이동기나 다른 스킬로 지금 동작을 끊을 수 있는가
    pub fn can_cancel(&self, c: &Content) -> bool {
        self.casting(c).is_none_or(|(s, t)| t >= s.cancel_at) || self.holding(c).is_some()
    }
    /// 누르고 있는 스킬과 누른 틱
    pub fn holding<'a>(&self, c: &'a Content) -> Option<(&'a Skill, i32)> {
        let k = self.cast?;
        let s = &c.job.skills[k.skill as usize];
        (s.hold.is_some() && k.t == s.startup && k.held > 0).then_some((s, k.held))
    }
    /// 모아 둔 것과 자원이 있어 지금 쓸 수 있는 스킬인가
    pub fn ready(&self, c: &Content, i: usize) -> bool {
        let k = &c.job.skills[i];
        self.stock[i] > 0 && self.mp >= k.mp && self.gauge >= k.gauge
    }
}

impl State {
    pub fn new(c: &Content, seed: u64) -> Self {
        let x = px(c.stage.boss_start);
        let mut dice = Rng::new(seed ^ 0x6C61_6D70_6C69_7465);
        dice.next_u64();
        State {
            tick: 0,
            rng: Rng::new(seed),
            dice,
            player: Player::spawn(c),
            boss: BossState {
                x,
                hp: c.boss.hp,
                target_x: x,
                mode: BossMode::Idle {
                    left: c.boss.opening,
                },
                phase: 0,
                casts: 0,
                last: None,
                queued: None,
                bound: 0,
                bind_resist: 0,
                bind_room: 0,
                bind_added: 0,
                bind_dealt: 0,
            },
            hazards: Vec::new(),
            placed: None,
            prep: c.rules.prep,
            outcome: None,
        }
    }

    pub fn player_rect(&self, c: &Content) -> Rect {
        self.player.rect(c)
    }

    pub fn boss_rect(&self, c: &Content) -> Rect {
        Rect::new(self.boss.x, 0, px(c.boss.w), px(c.boss.h))
    }

    /// 닿으면 아픈 보스의 몸. 과열되거나 묶인 동안에는 없다.
    pub fn touch_rect(&self, c: &Content) -> Option<Rect> {
        if self.boss.bound > 0 || self.overheated() || self.prep > 0 {
            return None;
        }
        Some(Self::body(c, self.boss.x))
    }

    pub fn body(c: &Content, x: i32) -> Rect {
        let (b, i) = (&c.boss, c.boss.touch.inset);
        Rect::new(x + px(i), 0, px(b.w - i * 2), px(b.h - i))
    }

    /// 세워 둔 것이 닿는 자리
    pub fn placed_rect(&self, c: &Content) -> Option<Rect> {
        let k = self.placed?;
        c.job.skills[k.skill as usize]
            .effects
            .iter()
            .find_map(|e| match e {
                Effect::Place { w, h, .. } => {
                    Some(Rect::new(k.x - px(*w) / 2, k.y, px(*w), px(*h)))
                }
                _ => None,
            })
    }

    /// 지금 휘두르는 공격의 판정. 판정이 나오는 틱에만 있다.
    pub fn swing_rect(&self, c: &Content) -> Option<Rect> {
        let (s, t) = self.player.casting(c)?;
        if t < s.startup || t >= s.startup + s.active {
            return None;
        }
        if matches!(s.hold, Some(Hold::Draw { .. })) && t == s.startup {
            return None;
        }
        s.effects.iter().find_map(|e| match e {
            Effect::Hit { reach, y, h, .. } => {
                let p = &self.player;
                let x = if p.facing > 0 { p.x } else { p.x - px(*reach) };
                Some(Rect::new(x, p.y + px(*y), px(*reach), px(*h)))
            }
            _ => None,
        })
    }

    /// 체력에 맞는 단계
    pub fn phase_by_hp(&self, c: &Content) -> usize {
        let hp = self.boss.hp as i64 * 1000;
        c.boss
            .phases
            .iter()
            .rposition(|p| hp <= p.hp as i64 * c.boss.hp as i64)
            .unwrap_or(0)
    }

    pub const fn overheated(&self) -> bool {
        matches!(self.boss.mode, BossMode::Overheat { .. })
    }
}

impl Player {
    pub fn spawn(c: &Content) -> Self {
        let mut p = Player {
            x: px(c.stage.player_start),
            y: 0,
            vx: 0,
            vy: 0,
            push: 0,
            facing: 1,
            ground: None,
            last_ground: None,
            pass: None,
            climb: None,
            climb_lock: 0,
            climb_from: None,
            air_double: false,
            air_up: false,
            coyote: 0,
            dash: 0,
            dash_dir: 1,
            hp: c.spec.hp,
            mp: c.spec.mp,
            gauge: (c.job.gauge_max as i64 * c.rules.start_gauge as i64 / 1000) as i32,
            lives: c.rules.lives,
            down: 0,
            invuln: 0,
            shield: 0,
            buff: 0,
            buff_damage: 0,
            status: [0; StatusKind::COUNT],
            status_guard: 0,
            clean: 0,
            touch_guard: 0,
            mash: 0,
            cast: None,
            cd: Cooldowns::default(),
            skill_cd: vec![0; c.job.skills.len()],
            stock: c.job.skills.iter().map(|k| k.charges).collect(),
            buffers: [0; Button::COUNT],
            prev: Input::NONE,
            hits_taken: 0,
            jumped_by: (0, 0),
        };
        crate::physics::place(c, &mut p);
        p
    }

    pub fn rect(&self, c: &Content) -> Rect {
        Rect::new(self.x - px(c.job.w) / 2, self.y, px(c.job.w), px(c.job.h))
    }
}

impl Damage {
    pub const fn amount(self, max_hp: i32) -> i32 {
        match self {
            Damage::Fixed(n) => n,
            Damage::Percent(p) => (max_hp as i64 * p as i64 / 1000) as i32,
            Damage::Kill => max_hp,
        }
    }
}
