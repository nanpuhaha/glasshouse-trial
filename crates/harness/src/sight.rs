use gt_core::{
    Content, Rect, State,
    content::StatusKind,
    geom::px,
    state::{BossMode, Hazard, Placed, Player},
    view,
};
use serde::Serialize;

/// 화면에 그려지는 정보만 담는다. 난수, 다음 패턴, 보스가 쉬는 남은 시간은 없다.
/// 맵이 넓어도 카메라에 잡히는 것만 본다. 화면 밖의 보스는 어느 쪽인지만 안다.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sight {
    pub tick: u32,
    pub player: Player,
    pub boss: Rect,
    /// 거짓이면 boss는 화면 끝에 붙여 둔 자리다
    pub boss_seen: bool,
    pub boss_hp: i32,
    pub phase: i32,
    pub look: Look,
    /// 묶인 보스 위의 막대로 보인다
    pub bound: i32,
    /// 보스 체력 아래에 남은 시간으로 보인다
    pub resist: i32,
    /// 보스가 깨어나기까지 남은 준비 시간
    pub prep: i32,
    pub placed: Option<Placed>,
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
        let eye = view::window(c, s.player.x, s.player.y);
        let mut boss = s.boss_rect(c);
        let boss_seen = boss.overlaps(&eye);
        if !boss_seen {
            boss.x = boss.x.clamp(eye.x - boss.w, eye.right());
        }
        let shown = |h: &Hazard| {
            let mut r = h.rect;
            if h.vy < 0 {
                // 떨어지는 화분은 화면 위에 있어도 바닥 표시가 보인다.
                r.h = (r.top() - eye.y).max(r.h);
                r.y = r.y.min(eye.y);
            } else if h.vx != 0 && h.delay > 0 {
                // 옆에서 오는 공격은 지나갈 길 전체가 미리 보인다.
                return h.rect.y < eye.top() && h.rect.top() > eye.y;
            }
            r.overlaps(&eye)
        };
        let near =
            |h: &Hazard| !dark || (h.rect.x < s.player.x + r && h.rect.right() > s.player.x - r);
        Sight {
            tick: s.tick,
            player: s.player.clone(),
            boss,
            boss_seen,
            boss_hp: s.boss.hp,
            phase: s.boss.phase as i32,
            look: match s.boss.mode {
                _ if !boss_seen => Look::Calm,
                BossMode::Idle { .. } | BossMode::Recover { .. } => Look::Calm,
                BossMode::Cast { .. } => Look::Casting,
                BossMode::Overheat { left } => Look::Overheat { left },
            },
            bound: if boss_seen { s.boss.bound } else { 0 },
            resist: s.boss.bind_resist,
            prep: s.prep,
            placed: s.placed,
            hazards: s
                .hazards
                .iter()
                .filter(|h| h.seen() && shown(h) && near(h))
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
        // 묶인 동안에는 몸에 닿아도 아프지 않다.
        s.boss.bound = (self.bound - lag).max(0);
        s.boss.bind_resist = self.resist;
        s.prep = (self.prep - lag).max(0);
        s.placed = self.placed;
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
