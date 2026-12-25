//! 데이터 파일이 채우는 값. 길이는 픽셀, 속도는 1틱에 움직이는 1/256픽셀, 시간은 틱.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Content {
    pub stage: Stage,
    pub job: Job,
    pub boss: Boss,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    pub name: String,
    pub width: i32,
    pub ceiling: i32,
    pub time_limit: u32,
    pub player_start: i32,
    pub boss_start: i32,
    pub platforms: Vec<Platform>,
}

/// 아래에서 위로 통과하는 발판. y는 윗면.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Platform {
    pub x: i32,
    pub y: i32,
    pub w: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub name: String,
    pub hp: i32,
    pub w: i32,
    pub h: i32,
    pub run_speed: i32,
    pub ground_accel: i32,
    pub air_accel: i32,
    pub gravity: i32,
    pub max_fall: i32,
    pub jump_speed: i32,
    /// 점프 버튼을 일찍 놓으면 위로 오르는 속도를 이 값까지 줄인다.
    pub jump_cut_speed: i32,
    /// 발판에서 떨어진 직후에도 점프를 받아 주는 시간.
    pub coyote: i32,
    /// 조금 일찍 누른 입력을 기억하는 시간.
    pub buffer: i32,
    pub hurt_invuln: i32,
    pub block_invuln: i32,
    pub knockback: i32,
    pub dash: Dash,
    pub attack: Swing,
    pub strong: Swing,
    pub shield: Shield,
    pub teleport: Teleport,
}

/// 누른 방향으로 순간 이동한다. 무적은 없다.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Teleport {
    pub distance: i32,
    pub cooldown: i32,
}

/// 빠르게 달려 나간다. 무적은 없다.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dash {
    pub ticks: i32,
    pub speed: i32,
    pub cooldown: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Swing {
    pub startup: i32,
    pub active: i32,
    pub recovery: i32,
    pub cooldown: i32,
    pub damage: i32,
    pub reach: i32,
    pub y: i32,
    pub h: i32,
    /// 쓰는 동안의 달리기 속도(천분율).
    pub move_permille: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shield {
    pub ticks: i32,
    pub cooldown: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boss {
    pub name: String,
    pub hp: i32,
    pub w: i32,
    pub h: i32,
    pub walk_speed: i32,
    /// 벽에서 이만큼 떨어진 곳까지만 걷는다.
    pub margin: i32,
    pub opening: i32,
    pub overheat: Overheat,
    /// 앞에서부터 보고, 체력이 hp_permille 이하인 마지막 단계를 쓴다.
    pub phases: Vec<Phase>,
    pub patterns: Vec<Pattern>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Overheat {
    pub every: i32,
    pub ticks: i32,
    pub damage_permille: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase {
    pub hp_permille: i32,
    pub gap: i32,
    pub telegraph_permille: i32,
    /// (패턴 id, 뽑힐 비중)
    pub weights: Vec<(String, u32)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pattern {
    pub id: String,
    pub name: String,
    pub telegraph: i32,
    pub recover: i32,
    pub damage: i32,
    pub kind: PatternKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum PatternKind {
    /// 보스 발밑에서 양쪽으로 달리는 낮은 물줄기.
    Wave { w: i32, h: i32, speed: i32 },
    /// 표시한 세로 칸으로 떨어진다. 첫 칸은 등불잡이가 선 자리.
    Drops {
        count: u32,
        w: i32,
        h: i32,
        speed: i32,
    },
    /// 한쪽 벽에서 밀려오는 벽. gaps 가운데 하나만 비어 있다.
    Wall {
        w: i32,
        speed: i32,
        gaps: Vec<(i32, i32)>,
    },
}

impl Content {
    pub fn pattern_index(&self, id: &str) -> Option<usize> {
        self.boss.patterns.iter().position(|p| p.id == id)
    }

    /// 데이터 파일의 실수를 전투 전에 잡는다.
    pub fn validate(&self) -> Result<(), String> {
        let (s, j, b) = (&self.stage, &self.job, &self.boss);
        let ck = |ok: bool, m: &str| if ok { Ok(()) } else { Err(m.to_string()) };
        ck((200..=8000).contains(&s.width), "stage.width는 200~8000")?;
        ck(
            (200..=4000).contains(&s.ceiling),
            "stage.ceiling은 200~4000",
        )?;
        ck(s.time_limit > 0, "stage.time_limit은 1 이상")?;
        ck(j.hp > 0 && b.hp > 0, "체력은 1 이상")?;
        ck(j.w > 0 && j.h > 0 && b.w > 0 && b.h > 0, "몸 크기는 1 이상")?;
        ck(
            s.player_start >= 0 && s.player_start + j.w <= s.width,
            "player_start가 스테이지 밖",
        )?;
        ck(
            b.margin >= 0 && b.margin * 2 + b.w < s.width,
            "boss.margin이 너무 큼",
        )?;
        ck(
            s.boss_start >= b.margin && s.boss_start + b.w <= s.width - b.margin,
            "boss_start가 margin 밖",
        )?;
        ck(
            j.gravity > 0 && j.max_fall > 0,
            "gravity와 max_fall은 1 이상",
        )?;
        for p in &s.platforms {
            ck(
                p.y > 0 && p.w > 0 && p.x >= 0 && p.x + p.w <= s.width,
                "발판이 스테이지 밖",
            )?;
        }
        ck(b.overheat.every > 0, "overheat.every는 1 이상")?;
        ck(
            b.phases.first().is_some_and(|p| p.hp_permille >= 1000),
            "첫 단계의 hp_permille은 1000 이상",
        )?;
        ck(b.patterns.len() <= 64, "패턴은 64개까지")?;
        for ph in &b.phases {
            ck(ph.telegraph_permille > 0, "telegraph_permille은 1 이상")?;
            ck(
                ph.weights.iter().any(|w| w.1 > 0),
                "비중이 있는 패턴이 하나는 필요",
            )?;
            for (id, _) in &ph.weights {
                if self.pattern_index(id).is_none() {
                    return Err(format!("없는 패턴 id: {id}"));
                }
            }
        }
        for p in &b.patterns {
            let bad = |m: &str| Err(format!("패턴 {}: {m}", p.id));
            if p.telegraph < 1 || p.damage < 1 || p.recover < 0 {
                return bad("telegraph와 damage는 1 이상, recover는 0 이상");
            }
            match &p.kind {
                PatternKind::Wave { w, h, speed } => {
                    if *w < 1 || *h < 1 || *speed < 1 {
                        return bad("w, h, speed는 1 이상");
                    }
                }
                PatternKind::Drops { count, w, h, speed } => {
                    if *w < 1 || *h < 1 || *speed < 1 || *count < 1 {
                        return bad("count, w, h, speed는 1 이상");
                    }
                    if *count as i32 >= s.width / w {
                        return bad("피할 칸이 없음");
                    }
                }
                PatternKind::Wall { w, speed, gaps } => {
                    if *w < 1 || *speed < 1 || gaps.is_empty() {
                        return bad("w와 speed는 1 이상, gaps는 하나 이상");
                    }
                    if gaps
                        .iter()
                        .any(|g| g.0 < 0 || g.1 <= j.h || g.0 + g.1 > s.ceiling)
                    {
                        return bad("틈이 몸보다 작거나 스테이지 밖");
                    }
                }
            }
        }
        Ok(())
    }
}
