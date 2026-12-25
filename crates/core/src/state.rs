use serde::{Deserialize, Serialize};

use crate::{Content, Input, Rect, geom::px, rng::Rng};

/// 전투의 전부. 여기 없는 값은 결과에 영향을 줄 수 없다.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub tick: u32,
    pub rng: Rng,
    pub player: Player,
    pub boss: BossState,
    pub hazards: Vec<Hazard>,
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
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
    /// -1 왼쪽, 1 오른쪽
    pub facing: i32,
    pub hp: i32,
    pub grounded: bool,
    pub air_dash: bool,
    pub coyote: i32,
    pub drop: i32,
    pub dash: i32,
    pub dash_dir: i32,
    pub dash_cd: i32,
    pub invuln: i32,
    pub shield: i32,
    pub shield_cd: i32,
    pub teleport_cd: i32,
    /// 방금 순간 이동한 거리. 다음 틱에 0이 된다.
    pub jumped_by: i32,
    pub swing: Option<SwingState>,
    pub attack_cd: i32,
    pub strong_cd: i32,
    pub buffers: Buffers,
    pub prev: Input,
    pub hits_taken: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SwingKind {
    Attack,
    Strong,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SwingState {
    pub kind: SwingKind,
    /// 시작한 뒤 지난 틱
    pub t: i32,
    pub hit: bool,
}

/// 조금 일찍 누른 입력이 남은 시간
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Buffers {
    pub jump: i32,
    pub dash: i32,
    pub attack: i32,
    pub strong: i32,
    pub shield: i32,
    pub teleport: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BossState {
    pub x: i32,
    pub hp: i32,
    pub target_x: i32,
    pub mode: BossMode,
    pub casts: i32,
    pub last: Option<u8>,
    /// 시나리오와 구간 연습에서 다음 패턴을 정해 둘 때 쓴다.
    pub forced: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BossMode {
    Idle { left: i32 },
    Cast { pattern: u8, left: i32 },
    Recover { left: i32 },
    Overheat { left: i32 },
}

/// 예고가 끝나면 움직이며 맞히는 사각형.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hazard {
    pub rect: Rect,
    pub vx: i32,
    pub vy: i32,
    pub delay: i32,
    pub delay_max: i32,
    pub active: i32,
    pub damage: i32,
    pub pattern: u8,
}

impl State {
    pub fn new(c: &Content, seed: u64) -> Self {
        let x = px(c.stage.boss_start);
        State {
            tick: 0,
            rng: Rng::new(seed),
            player: Player {
                x: px(c.stage.player_start),
                y: 0,
                vx: 0,
                vy: 0,
                facing: 1,
                hp: c.job.hp,
                grounded: true,
                air_dash: true,
                coyote: 0,
                drop: 0,
                dash: 0,
                dash_dir: 1,
                dash_cd: 0,
                invuln: 0,
                shield: 0,
                shield_cd: 0,
                teleport_cd: 0,
                jumped_by: 0,
                swing: None,
                attack_cd: 0,
                strong_cd: 0,
                buffers: Buffers::default(),
                prev: Input::NONE,
                hits_taken: 0,
            },
            boss: BossState {
                x,
                hp: c.boss.hp,
                target_x: x,
                mode: BossMode::Idle {
                    left: c.boss.opening,
                },
                casts: 0,
                last: None,
                forced: None,
            },
            hazards: Vec::new(),
            outcome: None,
        }
    }

    pub fn player_rect(&self, c: &Content) -> Rect {
        Rect::new(self.player.x, self.player.y, px(c.job.w), px(c.job.h))
    }

    pub fn boss_rect(&self, c: &Content) -> Rect {
        Rect::new(self.boss.x, 0, px(c.boss.w), px(c.boss.h))
    }

    /// 지금 휘두르는 공격의 판정. 판정이 나오는 틱에만 있다.
    pub fn swing_rect(&self, c: &Content) -> Option<Rect> {
        let s = self.player.swing?;
        let d = s.kind.data(c);
        if s.t < d.startup || s.t >= d.startup + d.active {
            return None;
        }
        let body = self.player_rect(c);
        let x = if self.player.facing > 0 {
            body.center_x()
        } else {
            body.center_x() - px(d.reach)
        };
        Some(Rect::new(x, body.y + px(d.y), px(d.reach), px(d.h)))
    }

    pub fn phase(&self, c: &Content) -> usize {
        let hp = self.boss.hp as i64 * 1000;
        c.boss
            .phases
            .iter()
            .rposition(|p| hp <= p.hp_permille as i64 * c.boss.hp as i64)
            .unwrap_or(0)
    }

    pub fn overheated(&self) -> bool {
        matches!(self.boss.mode, BossMode::Overheat { .. })
    }
}

impl SwingKind {
    pub const fn data(self, c: &Content) -> &crate::content::Swing {
        match self {
            SwingKind::Attack => &c.job.attack,
            SwingKind::Strong => &c.job.strong,
        }
    }
}
