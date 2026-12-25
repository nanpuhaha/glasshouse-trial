use gt_core::{
    Content, Rect, State,
    state::{BossMode, Hazard, Player},
};
use serde::Serialize;

/// 화면에 그려지는 정보만 담는다. 난수, 다음 패턴, 보스가 쉬는 남은 시간은 없다.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sight {
    pub tick: u32,
    pub player: Player,
    pub body: Rect,
    pub boss: Rect,
    pub boss_hp: i32,
    pub look: Look,
    pub hazards: Vec<Hazard>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Look {
    Calm,
    Casting,
    /// 남은 시간은 보스 머리 위 막대로 보인다.
    Overheat {
        left: i32,
    },
}

impl Sight {
    pub fn of(c: &Content, s: &State) -> Self {
        Sight {
            tick: s.tick,
            player: s.player.clone(),
            body: s.player_rect(c),
            boss: s.boss_rect(c),
            boss_hp: s.boss.hp,
            look: match s.boss.mode {
                BossMode::Idle { .. } | BossMode::Recover { .. } => Look::Calm,
                BossMode::Cast { .. } => Look::Casting,
                BossMode::Overheat { left } => Look::Overheat { left },
            },
            hazards: s.hazards.clone(),
        }
    }

    /// 늦게 본 화면에 지금의 자기 상태를 합친다. 자기 손이 한 일은 바로 안다.
    pub fn with_self(mut self, now: &Sight) -> Self {
        self.tick = now.tick;
        self.player = now.player.clone();
        self.body = now.body;
        self
    }
}

/// 보이는 속도와 남은 예고 시간으로 t틱 뒤의 자리를 어림한다. 사람도 이렇게 미리 본다.
pub const fn ahead(h: &Hazard, t: i32) -> Hazard {
    let mut h = *h;
    let wait = if h.delay < t { h.delay } else { t };
    h.delay -= wait;
    let go = t - wait;
    h.rect.x += h.vx * go;
    h.rect.y += h.vy * go;
    h.active -= go;
    h
}
