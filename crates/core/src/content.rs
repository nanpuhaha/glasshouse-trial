//! 데이터 파일이 채우는 값. 길이는 픽셀, 속도는 초당 픽셀, 시간은 틱, 비율은 천분율.
use serde::{Deserialize, Serialize};

use crate::Button;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Content {
    pub stage: Stage,
    pub physics: Physics,
    pub rules: Rules,
    pub job: Job,
    pub spec: Spec,
    pub boss: Boss,
}

// ---------------------------------------------------------------- 스테이지

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    pub name: String,
    pub width: i32,
    pub ceiling: i32,
    pub time_limit: u32,
    /// 몸의 가운데가 놓일 자리
    pub player_start: i32,
    pub boss_start: i32,
    pub lines: Vec<Line>,
    #[serde(default)]
    pub climbs: Vec<Climb>,
}

/// 발판 하나. 끝점이 같으면 이어진 발판이고, 위아래로 선 것은 벽이다.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub a: (i32, i32),
    pub b: (i32, i32),
    /// 아래 점프로 내려갈 수 없는 바닥
    #[serde(default)]
    pub solid: bool,
}

impl Line {
    pub const fn is_wall(&self) -> bool {
        self.a.0 == self.b.0
    }
    /// 왼쪽 끝, 오른쪽 끝
    pub const fn ends(&self) -> ((i32, i32), (i32, i32)) {
        if self.a.0 <= self.b.0 {
            (self.a, self.b)
        } else {
            (self.b, self.a)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Climb {
    pub x: i32,
    pub bottom: i32,
    pub top: i32,
    pub kind: ClimbKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClimbKind {
    Ladder,
    Rope,
}

// ---------------------------------------------------------------- 움직임

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Physics {
    pub walk_speed: i32,
    pub jump_speed: i32,
    pub gravity: i32,
    pub fall_speed: i32,
    /// 초당초당 픽셀
    pub walk_accel: i32,
    pub walk_drag: i32,
    /// 경사가 걷는 속도를 바꾸는 정도. 1000이면 수직에 가까운 오르막에서 멈춘다.
    pub walk_slant: i32,
    pub air_accel: i32,
    pub air_drag: i32,
    /// 밖에서 밀린 속도가 줄어드는 정도(땅, 공중)
    pub push_drag: i32,
    pub push_air_drag: i32,
    pub climb_speed: i32,
    /// 사다리에서 옆으로 뛸 때의 점프 세기
    pub climb_jump: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// 쓰러져도 되는 횟수. 이 수만큼 쓰러지면 진다.
    pub lives: i32,
    pub respawn: i32,
    pub respawn_invuln: i32,
    pub hurt_invuln: i32,
    pub block_invuln: i32,
    /// 보스가 움직이기 전에 준비하는 시간과, 그때 차 있는 게이지(천분율)
    pub prep: i32,
    pub start_gauge: i32,
    pub potion: Potion,
    pub cleanse: Cleanse,
    /// 묶인 보스에게 최대 체력의 이만큼(천분율)을 넣으면 묶임이 끝까지 늘어난다
    pub bind_full: i32,
    /// 스턴이나 석화가 풀린 뒤 다시 걸리지 않는 시간
    pub status_guard: i32,
    /// 석화 중에 좌우를 번갈아 누를 때마다 줄어드는 시간
    pub stone_mash: i32,
    /// 암흑일 때 보이는 거리
    pub dark_radius: i32,
    /// 패턴 파일 검사: 전조는 어느 단계에서도 이보다 짧을 수 없다
    pub min_telegraph: i32,
}

/// 상태이상을 모두 풀고, guard 동안 새로 걸리지 않는다. 석화는 풀지 못한다.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cleanse {
    pub cooldown: i32,
    pub guard: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Potion {
    pub hp: i32,
    pub mp: i32,
    pub cooldown: i32,
}

// ---------------------------------------------------------------- 직업과 스펙

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub name: String,
    /// 그림만 고른다. 판정에는 쓰지 않는다.
    #[serde(default)]
    pub look: Look,
    pub w: i32,
    pub h: i32,
    pub coyote: i32,
    /// 조금 일찍 누른 입력을 기억하는 시간
    pub buffer: i32,
    pub gauge_name: String,
    pub gauge_max: i32,
    pub moves: Moves,
    pub skills: Vec<Skill>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Look {
    #[default]
    Lantern,
    Sling,
}

/// 직업마다 있는 이동기만 적는다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Moves {
    pub down_jump: Option<DownJump>,
    pub double_jump: Option<AirJump>,
    pub up_jump: Option<AirJump>,
    pub teleport: Option<Teleport>,
    pub dash: Option<Dash>,
}

/// 살짝 튀어 오른 뒤 서 있던 발판을 지나 내려간다.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DownJump {
    pub hop: i32,
    pub cooldown: i32,
    /// 이만큼 아래까지 발판이 있어야 쓸 수 있다
    pub reach: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirJump {
    pub forward: i32,
    pub up: i32,
    pub cooldown: i32,
}

/// 누른 방향으로 순간 이동한다. 무적은 없다.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Teleport {
    pub side: i32,
    pub vertical: i32,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub button: Button,
    #[serde(default)]
    pub mp: i32,
    #[serde(default)]
    pub gauge: i32,
    #[serde(default)]
    pub gauge_gain: i32,
    #[serde(default)]
    pub cooldown: i32,
    /// 선딜, 판정, 후딜
    #[serde(default)]
    pub startup: i32,
    #[serde(default)]
    pub active: i32,
    #[serde(default)]
    pub recovery: i32,
    /// 시작하고 이만큼 지나면 이동기나 다른 스킬로 끊을 수 있다
    #[serde(default)]
    pub cancel_at: i32,
    /// 다른 동작 중에도 바로 켜진다
    #[serde(default)]
    pub instant: bool,
    /// 누르고 있으면 이어서 쓴다
    #[serde(default)]
    pub repeat: bool,
    /// 쓰는 동안 걷는 속도
    #[serde(default)]
    pub move_permille: i32,
    /// 이만큼 모아 두고 잇달아 쓸 수 있다. 하나씩 cooldown마다 다시 찬다
    #[serde(default = "one")]
    pub charges: i32,
    /// 버튼을 누르고 있는 동안 이어진다
    #[serde(default)]
    pub hold: Option<Hold>,
    pub effects: Vec<Effect>,
}

const fn one() -> i32 {
    1
}

/// 선딜이 끝난 자리에서 버튼을 뗄 때까지, 길어도 most틱 멈춰 있는다.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Hold {
    /// 누르는 동안 every틱마다 때리고 그때마다 mp를 쓴다
    Stream { every: i32, most: i32, mp: i32 },
    /// 놓을 때 한 번 때린다. 오래 당길수록 세지고, 바로 놓으면 weak(천분율)만큼만 아프다
    Draw { most: i32, weak: i32 },
}

impl Hold {
    pub const fn most(&self) -> i32 {
        match self {
            Hold::Stream { most, .. } | Hold::Draw { most, .. } => *most,
        }
    }
}

impl Skill {
    pub const fn total(&self) -> i32 {
        self.startup + self.active + self.recovery
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Effect {
    /// 앞쪽 사각형. 닿으면 lines번 나눠 때린다
    Hit {
        reach: i32,
        y: i32,
        h: i32,
        permille: i32,
        lines: i32,
    },
    /// 한 번 막는 보호막
    Shield { ticks: i32 },
    /// 무적
    Invuln { ticks: i32 },
    /// 잠시 데미지가 오른다
    Buff { ticks: i32, damage: i32 },
    /// 발 앞에 세워 두면 ticks 동안 every틱마다 둘레의 보스를 때린다. 하나만 세울 수 있다
    Place {
        ticks: i32,
        every: i32,
        w: i32,
        h: i32,
        permille: i32,
        lines: i32,
    },
    /// 보스를 멈춘다. 풀린 뒤 resist 동안은 다시 걸리지 않는다.
    /// 묶인 동안 피해를 넣은 만큼 stretch(천분율)까지 길어진다
    Bind {
        ticks: i32,
        resist: i32,
        stretch: i32,
    },
}

/// 스펙 프리셋. 계산 순서는 `damage.rs`에 있다.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub name: String,
    pub hp: i32,
    pub mp: i32,
    /// 몇 틱마다 MP가 1 차는가
    pub mp_regen: i32,
    /// 스킬의 선딜과 후딜이 빨라지는 정도. 도전 설정을 맞출 때 스킬 시간에 미리 반영한다
    pub attack_speed: i32,
    pub speed: i32,
    pub jump: i32,
    pub attack: i32,
    pub stat: i32,
    pub damage: i32,
    pub boss_damage: i32,
    /// 서로 곱해지는 값들
    pub final_damage: Vec<i32>,
    pub crit_rate: i32,
    pub crit_damage: i32,
    pub ignore_defense: Vec<i32>,
    /// 데미지가 흔들리는 아래쪽 끝
    pub mastery: i32,
    pub cooldown_cut: i32,
    pub buff_time: i32,
    /// 비율로 줄인 뒤 더 빼는 틱. 이것만으로는 cooldown_floor 밑으로 내려가지 않는다
    pub cooldown_flat: i32,
    pub cooldown_floor: i32,
    /// 맞아도 밀려나지 않을 확률
    pub stance: i32,
    /// 밀리는 거리가 줄어드는 정도
    pub grip: i32,
    /// 상태이상 시간이 줄어드는 정도
    pub status_resist: i32,
}

impl Spec {
    /// 스킬을 쓴 뒤 다시 쓸 때까지의 틱. 비율을 먼저, 고정값을 나중에 뺀다.
    pub const fn cooldown(&self, base: i32) -> i32 {
        let cut = (base as i64 * (1000 - self.cooldown_cut) as i64 / 1000) as i32;
        let flat = cut - self.cooldown_flat;
        if cut <= self.cooldown_floor {
            cut
        } else if flat < self.cooldown_floor {
            self.cooldown_floor
        } else {
            flat
        }
    }
}

// ---------------------------------------------------------------- 보스

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boss {
    pub name: String,
    pub hp: i32,
    pub defense: i32,
    pub w: i32,
    pub h: i32,
    pub walk_speed: i32,
    /// 등불잡이가 이보다 멀어지면 chase_speed로 쫓아온다
    pub chase_from: i32,
    pub chase_speed: i32,
    /// 이보다 멀면 공격하지 않고 다가온다
    pub cast_within: i32,
    /// 등불잡이 쪽 벽까지 이만큼은 비워 두고 공격한다. 구석에 가두지 않는다
    pub corner: i32,
    /// 한 번의 공격이 퍼지는 폭. 등불잡이를 가운데 두고, 맵이 더 좁으면 맵 폭이 된다
    pub arena: i32,
    /// 벽에서 이만큼 떨어진 곳까지만 걷는다
    pub margin: i32,
    pub opening: i32,
    pub touch: Touch,
    pub overheat: Overheat,
    /// 앞에서부터 보고, 체력이 hp 이하인 마지막 단계를 쓴다
    pub phases: Vec<Phase>,
    pub patterns: Vec<Pattern>,
}

/// 보스의 몸에 닿았을 때. 과열되거나 묶인 동안에는 아프지 않다.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Touch {
    /// 보이는 몸보다 이만큼 안쪽부터 아프다
    pub inset: i32,
    pub damage: Damage,
    pub push: Push,
    /// 한 번 닿고 다시 아프기까지, 과열이나 묶임이 풀린 뒤 봐주는 시간
    pub every: i32,
    pub grace: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Overheat {
    pub every: i32,
    pub ticks: i32,
    pub damage: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase {
    pub hp: i32,
    pub gap: i32,
    /// 전조 시간에 곱하는 천분율
    pub telegraph: i32,
    /// 이 단계에 들어서면 먼저 쓰는 패턴
    #[serde(default)]
    pub enter: Option<String>,
    /// (패턴 id, 뽑힐 비중)
    pub weights: Vec<(String, u32)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pattern {
    pub id: String,
    pub name: String,
    /// 보스가 준비 동작을 하는 시간
    pub cast: i32,
    pub recover: i32,
    pub attacks: Vec<Attack>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attack {
    /// 패턴이 시작되고 전조가 나타나기까지
    #[serde(default)]
    pub at: i32,
    pub telegraph: i32,
    pub shape: Shape,
    pub damage: Damage,
    #[serde(default)]
    pub push: Push,
    /// 버티기로 막을 수 없는 밀림
    #[serde(default)]
    pub heavy: bool,
    #[serde(default)]
    pub status: Option<(StatusKind, i32)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Shape {
    /// 보스 발밑에서 양쪽으로 달린다
    Wave { w: i32, h: i32, speed: i32 },
    /// 세로 칸으로 떨어진다. aim이면 첫 칸은 등불잡이가 선 자리
    Drops {
        count: u32,
        w: i32,
        h: i32,
        speed: i32,
        aim: bool,
    },
    /// 한쪽 벽에서 밀려온다. gaps 가운데 하나만 비어 있다
    Wall {
        w: i32,
        speed: i32,
        gaps: Vec<(i32, i32)>,
    },
    /// 제자리에 active 동안 남는 칸들. aim이면 첫 칸은 등불잡이가 선 자리
    Zones {
        count: u32,
        w: i32,
        y: i32,
        h: i32,
        active: i32,
        aim: bool,
    },
    /// 표시된 안전한 자리만 빼고 모두 맞는다
    Safe { count: u32, w: i32, active: i32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Damage {
    Fixed(i32),
    /// 최대 체력의 천분율
    Percent(i32),
    /// 보호막으로도 막지 못한다. 무적으로만 넘긴다
    Kill,
}

/// 맞았을 때 밀리는 속도. x는 공격이 가던 쪽, 멈춘 공격이면 공격의 가운데에서 멀어지는 쪽.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Push {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum StatusKind {
    /// 아무것도 못 한다
    Stun,
    /// 가까운 곳만 보인다
    Dark,
    /// 좌우가 바뀐다
    Reverse,
    /// 스킬을 못 쓴다. 이동기와 물약은 쓸 수 있다
    Seal,
    /// 굳는다. 좌우를 번갈아 누르면 빨리 풀린다
    Stone,
}

impl StatusKind {
    pub const COUNT: usize = 5;
    pub const ALL: [StatusKind; StatusKind::COUNT] = [
        StatusKind::Stun,
        StatusKind::Dark,
        StatusKind::Reverse,
        StatusKind::Seal,
        StatusKind::Stone,
    ];
}

impl Content {
    pub fn pattern_index(&self, id: &str) -> Option<usize> {
        self.boss.patterns.iter().position(|p| p.id == id)
    }
    pub fn skill_index(&self, id: &str) -> Option<usize> {
        self.job.skills.iter().position(|s| s.id == id)
    }

    /// 데이터 파일의 실수를 전투 전에 잡는다.
    pub fn validate(&self) -> Result<(), String> {
        self.check_stage()?;
        self.check_player()?;
        self.check_boss()
    }

    fn check_stage(&self) -> Result<(), String> {
        let (s, j, f) = (&self.stage, &self.job, &self.physics);
        ck((200..=8000).contains(&s.width), "stage.width는 200~8000")?;
        ck(
            (200..=4000).contains(&s.ceiling),
            "stage.ceiling은 200~4000",
        )?;
        ck(s.time_limit > 0, "stage.time_limit은 1 이상")?;
        ck(
            (j.w..=s.width - j.w).contains(&s.player_start),
            "player_start가 스테이지 밖",
        )?;
        ck(
            !s.lines.is_empty() && s.lines.len() <= 200,
            "발판은 1~200개",
        )?;
        for l in &s.lines {
            for (x, y) in [l.a, l.b] {
                ck(
                    (0..=s.width).contains(&x) && (0..s.ceiling).contains(&y),
                    "발판이 스테이지 밖",
                )?;
            }
            ck(l.a != l.b, "길이가 없는 발판")?;
        }
        // 바닥이 처음부터 끝까지 이어져 있어야 떨어져 사라지지 않는다.
        let mut x = 0;
        while x < s.width {
            let next = s
                .lines
                .iter()
                .filter(|l| l.solid && !l.is_wall())
                .map(Line::ends);
            x = next
                .filter(|(a, b)| a.0 <= x && b.0 > x)
                .map(|(_, b)| b.0)
                .max()
                .ok_or_else(|| format!("x={x}에 내려갈 수 없는 바닥(solid)이 없음"))?;
        }
        for c in &s.climbs {
            ck(
                c.bottom >= 0 && c.bottom < c.top && c.top < s.ceiling,
                "사다리 높이가 잘못됨",
            )?;
            ck((0..=s.width).contains(&c.x), "사다리가 스테이지 밖")?;
        }
        ck(
            f.walk_speed > 0 && f.jump_speed > 0 && f.gravity > 0 && f.fall_speed > 0,
            "움직임 상수는 1 이상",
        )?;
        ck(
            [
                f.walk_accel,
                f.walk_drag,
                f.air_accel,
                f.air_drag,
                f.push_drag,
                f.push_air_drag,
            ]
            .iter()
            .all(|v| *v > 0),
            "가속과 마찰은 1 이상",
        )?;
        ck((0..=1000).contains(&f.walk_slant), "walk_slant는 0~1000")
    }

    fn check_player(&self) -> Result<(), String> {
        let (j, p, r) = (&self.job, &self.spec, &self.rules);
        ck(
            j.w > 0 && j.h > 0 && p.hp > 0 && p.mp >= 0 && p.mp_regen > 0,
            "몸 크기, 체력, mp_regen은 1 이상",
        )?;
        ck(p.speed > 0 && p.jump > 0, "speed와 jump는 1 이상")?;
        ck((0..=900).contains(&p.grip), "grip은 0~900")?;
        ck((1..=1000).contains(&p.mastery), "mastery는 1~1000")?;
        ck((0..=400).contains(&p.attack_speed), "attack_speed는 0~400")?;
        ck(
            r.prep >= 0 && (0..=1000).contains(&r.start_gauge),
            "prep은 0 이상, start_gauge는 0~1000",
        )?;
        ck((0..=900).contains(&p.cooldown_cut), "cooldown_cut은 0~900")?;
        ck(
            p.cooldown_flat >= 0 && p.cooldown_floor >= 0,
            "cooldown_flat과 cooldown_floor는 0 이상",
        )?;
        ck(
            (0..=1000).contains(&p.stance) && (0..=900).contains(&p.status_resist),
            "stance는 0~1000, status_resist는 0~900",
        )?;
        ck(
            p.ignore_defense.iter().all(|v| (0..=1000).contains(v)),
            "ignore_defense는 0~1000",
        )?;
        ck(
            r.lives > 0 && r.respawn > 0 && r.potion.cooldown > 0 && r.cleanse.cooldown > 0,
            "lives, respawn, potion.cooldown, cleanse.cooldown은 1 이상",
        )?;
        ck(j.skills.len() <= 32, "스킬은 32개까지")?;
        for (i, s) in j.skills.iter().enumerate() {
            let bad = |m: &str| Err(format!("스킬 {}: {m}", s.id));
            if [
                s.mp,
                s.gauge,
                s.cooldown,
                s.startup,
                s.active,
                s.recovery,
                s.cancel_at,
            ]
            .iter()
            .any(|v| *v < 0)
            {
                return bad("음수 값");
            }
            if s.gauge > j.gauge_max || s.mp > p.mp {
                return bad("자원 한도보다 많이 씀");
            }
            if !s.instant && s.cancel_at <= s.startup && s.cancel_at < s.total() {
                return bad("cancel_at은 선딜보다 뒤여야 함");
            }
            if s.charges < 1 || (s.charges > 1 && s.cooldown < 1) {
                return bad("charges는 1 이상, 모으는 스킬은 cooldown도 1 이상");
            }
            if let Some(h) = &s.hold {
                let ok = match h {
                    Hold::Stream { every, most, mp } => *every > 0 && most >= every && *mp >= 0,
                    Hold::Draw { most, weak } => {
                        *most > 0 && (1..=1000).contains(weak) && s.active > 1
                    }
                };
                let only_hits = s.effects.iter().all(|e| matches!(e, Effect::Hit { .. }));
                if !ok || s.instant || s.repeat || !only_hits {
                    return bad("hold의 값이 잘못됨");
                }
            }
            if j.skills[..i]
                .iter()
                .any(|o| o.id == s.id || o.button == s.button)
            {
                return bad("id나 버튼이 겹침");
            }
            for e in &s.effects {
                let ok = match e {
                    Effect::Hit {
                        reach,
                        h,
                        permille,
                        lines,
                        ..
                    } => *reach > 0 && *h > 0 && *permille > 0 && *lines > 0 && s.active > 0,
                    Effect::Place {
                        ticks,
                        every,
                        w,
                        h,
                        permille,
                        lines,
                    } => ticks > every && [every, w, h, permille, lines].iter().all(|v| **v > 0),
                    Effect::Shield { ticks } | Effect::Invuln { ticks } => *ticks > 0,
                    Effect::Buff { ticks, damage } => *ticks > 0 && *damage >= 0,
                    Effect::Bind {
                        ticks,
                        resist,
                        stretch,
                    } => *ticks > 0 && *resist > 0 && (0..=1000).contains(stretch),
                };
                if !ok {
                    return bad("효과의 값이 잘못됨");
                }
            }
        }
        Ok(())
    }

    fn check_boss(&self) -> Result<(), String> {
        let (s, j, b, r) = (&self.stage, &self.job, &self.boss, &self.rules);
        ck(
            b.hp > 0 && b.w > 0 && b.h > 0,
            "보스의 체력과 크기는 1 이상",
        )?;
        ck((0..1000).contains(&b.defense), "boss.defense는 0~999")?;
        ck(
            b.touch.inset * 2 < b.w && b.touch.every > 0 && r.bind_full > 0,
            "touch.inset은 몸 폭의 절반보다 작고, touch.every와 bind_full은 1 이상",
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
            b.arena >= 400 && b.chase_speed > 0 && b.corner * 2 + b.w < s.width,
            "boss.arena는 400 이상, chase_speed는 1 이상, corner는 맵 폭의 절반보다 작게",
        )?;
        let arena = b.arena.min(s.width);
        ck(b.overheat.every > 0, "overheat.every는 1 이상")?;
        ck(
            b.phases.first().is_some_and(|p| p.hp >= 1000),
            "첫 단계의 hp는 1000 이상",
        )?;
        ck(
            b.phases.windows(2).all(|w| w[0].hp > w[1].hp),
            "단계의 hp는 뒤로 갈수록 작아야 함",
        )?;
        ck(b.patterns.len() <= 64, "패턴은 64개까지")?;
        for ph in &b.phases {
            ck(ph.telegraph > 0, "phase.telegraph는 1 이상")?;
            ck(
                ph.weights.iter().any(|w| w.1 > 0),
                "비중이 있는 패턴이 하나는 필요",
            )?;
            for id in ph.weights.iter().map(|w| &w.0).chain(&ph.enter) {
                if self.pattern_index(id).is_none() {
                    return Err(format!("없는 패턴 id: {id}"));
                }
            }
        }
        for p in &b.patterns {
            let bad = |m: &str| Err(format!("패턴 {}: {m}", p.id));
            if p.cast < 1 || p.recover < 0 || p.attacks.is_empty() || p.attacks.len() > 16 {
                return bad("cast는 1 이상, attacks는 1~16개");
            }
            // 이 패턴이 나오는 단계 가운데 가장 빠른 전조
            let quickest = b
                .phases
                .iter()
                .filter(|ph| {
                    ph.weights.iter().any(|w| w.0 == p.id && w.1 > 0)
                        || ph.enter.as_ref() == Some(&p.id)
                })
                .map(|ph| ph.telegraph)
                .min()
                .unwrap_or(1000);
            for a in &p.attacks {
                if a.at < 0 || a.telegraph * quickest / 1000 < r.min_telegraph {
                    return bad(&format!("전조가 {}틱보다 짧음", r.min_telegraph));
                }
                if matches!(a.damage, Damage::Fixed(n) | Damage::Percent(n) if n < 0) {
                    return bad("피해가 음수");
                }
                if a.status.is_some_and(|x| x.1 < 1) {
                    return bad("상태이상 시간은 1 이상");
                }
                match &a.shape {
                    Shape::Wave { w, h, speed } => {
                        if *w < 1 || *h < 1 || *speed < 1 {
                            return bad("w, h, speed는 1 이상");
                        }
                    }
                    Shape::Drops {
                        count, w, h, speed, ..
                    } => {
                        if *w < 1 || *h < 1 || *speed < 1 || *count < 1 {
                            return bad("count, w, h, speed는 1 이상");
                        }
                        if *count as i32 >= arena / w {
                            return bad("피할 칸이 없음");
                        }
                    }
                    Shape::Zones {
                        count,
                        w,
                        y,
                        h,
                        active,
                        ..
                    } => {
                        if *w < 1 || *h < 1 || *y < 0 || *active < 1 || *count < 1 {
                            return bad("count, w, h, active는 1 이상");
                        }
                        if *count as i32 >= arena / w {
                            return bad("피할 칸이 없음");
                        }
                    }
                    Shape::Wall { w, speed, gaps } => {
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
                    Shape::Safe { count, w, active } => {
                        if *count < 1 || *active < 1 || *w <= j.w || *count as i32 * w > arena {
                            return bad("안전한 자리가 몸보다 작거나 스테이지보다 넓음");
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

fn ck(ok: bool, m: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(m.to_string()) }
}
