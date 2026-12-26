use serde::{Deserialize, Serialize};

use crate::{Content, Input, Outcome, State, boss, content::StatusKind, skill};

/// 한 틱에 일어난 일. 소리, 보상, 설명에 쓰며 상태에는 들어가지 않는다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    Jump,
    DoubleJump,
    UpJump,
    Dash,
    Teleport,
    Skill {
        skill: u8,
    },
    Potion,
    Cleanse,
    ShieldBlock {
        pattern: u8,
    },
    PlayerHit {
        pattern: u8,
        damage: i32,
    },
    /// 보스의 몸에 닿았다
    Touch {
        damage: i32,
    },
    Status {
        kind: StatusKind,
    },
    Down {
        lives: i32,
    },
    Respawn,
    BossHit {
        skill: u8,
        damage: i32,
        crits: u8,
    },
    Bind {
        ok: bool,
    },
    Telegraph {
        pattern: u8,
    },
    Overheat,
    Phase {
        phase: u8,
    },
    End {
        outcome: Outcome,
    },
}

/// 한 틱 진행한다. 사람, 봇, 학습, 리플레이가 모두 이 함수만 쓴다.
pub fn step(c: &Content, s: &mut State, input: Input) -> Vec<Event> {
    let mut ev = Vec::new();
    if s.outcome.is_some() {
        return ev;
    }
    s.tick += 1;
    skill::act(c, s, input, &mut ev);
    skill::standing(c, s, &mut ev);
    boss::act(c, s, &mut ev);
    boss::hazards_move(s);
    boss::hazards_hit(c, s, &mut ev);
    boss::touch(c, s, &mut ev);
    s.player.prev = input;

    // 같은 틱에 서로 쓰러지면 이긴 것으로 한다.
    s.outcome = if s.boss.hp == 0 {
        Some(Outcome::Win)
    } else if s.player.lives == 0 {
        Some(Outcome::Dead)
    } else if s.tick >= c.stage.time_limit {
        Some(Outcome::Timeout)
    } else {
        None
    };
    if let Some(outcome) = s.outcome {
        ev.push(Event::End { outcome });
    }
    ev
}
