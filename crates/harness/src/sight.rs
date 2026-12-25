use gt_core::{
    Content, Rect, State,
    content::StatusKind,
    geom::px,
    state::{BossMode, Hazard, Player},
};
use serde::Serialize;

/// 화면에 그려지는 정보만 담는다. 난수, 다음 패턴, 보스가 쉬는 남은 시간은 없다.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sight {
    pub tick: u32,
    pub player: Player,
    pub boss: Rect,
    pub boss_hp: i32,
    pub phase: i32,
    pub look: Look,
    /// 묶인 보스 위의 막대로 보인다
    pub bound: i32,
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
        let r = px(c.rules.dark_radius);
        let dark = s.player.has(StatusKind::Dark);
        let near =
            |h: &Hazard| !dark || (h.rect.x < s.player.x + r && h.rect.right() > s.player.x - r);
        Sight {
            tick: s.tick,
            player: s.player.clone(),
            boss: s.boss_rect(c),
            boss_hp: s.boss.hp,
            phase: s.boss.phase as i32,
            look: match s.boss.mode {
                BossMode::Idle { .. } | BossMode::Recover { .. } => Look::Calm,
                BossMode::Cast { .. } => Look::Casting,
                BossMode::Overheat { left } => Look::Overheat { left },
            },
            bound: s.boss.bound,
            hazards: s
                .hazards
                .iter()
                .filter(|h| h.seen() && near(h))
                .copied()
                .collect(),
        }
    }

    /// 늦게 본 화면에 지금의 자기 상태를 합친다. 자기 손이 한 일은 바로 안다.
    pub fn with_self(mut self, now: &Sight) -> Self {
        self.tick = now.tick;
        self.player = now.player.clone();
        self
    }

    /// 보이는 것만으로 머릿속에 그린 전투. 보스는 가만히 있고, 새 공격은 나오지 않는다고 본다.
    pub fn imagine(&self, c: &Content, lag: i32) -> State {
        let mut s = State::new(c, 0);
        s.tick = self.tick;
        s.player = self.player.clone();
        s.boss.x = self.boss.x;
        s.boss.target_x = self.boss.x;
        s.boss.hp = self.boss_hp.max(1);
        s.boss.phase = self.phase as u8;
        s.boss.bound = 0;
        s.boss.mode = match self.look {
            Look::Overheat { left } if left > lag => BossMode::Overheat { left: left - lag },
            _ => BossMode::Idle { left: 1_000_000 },
        };
        s.hazards = self
            .hazards
            .iter()
            .map(|h| ahead(h, lag))
            .filter(|h| h.active > 0)
            .collect();
        s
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
