use std::collections::BTreeSet;

use gt_core::{
    Content, Event, Input, Outcome, State,
    content::{Line, StatusKind},
    geom::{px, vel},
    invariant, physics,
    state::BossMode,
    step,
};
use serde::{Deserialize, Serialize};

use crate::{data, replay::Replay};

/// 전투를 정해 둔 상황에서 시작하게 한다. 길이는 픽셀, 시간은 틱.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Setup {
    pub player_x: Option<i32>,
    pub player_y: Option<i32>,
    pub boss_x: Option<i32>,
    pub boss_hp: Option<i32>,
    /// 다음에 쓸 패턴.
    pub pattern: Option<String>,
    /// 첫 공격까지 남은 시간. 아주 크게 주면 보스가 가만히 있다.
    pub wait: Option<i32>,
    pub hp: Option<i32>,
    pub gauge: Option<i32>,
    pub status: Vec<(StatusKind, i32)>,
    /// 과열 상태로 시작한다(남은 틱)
    pub overheat: Option<i32>,
    /// 다시 묶이기까지 남은 틱
    pub bind_resist: Option<i32>,
    /// 준비 시간
    pub prep: Option<i32>,
}

impl Setup {
    pub fn state(&self, c: &Content, seed: u64) -> Result<State, String> {
        let mut s = State::new(c, seed);
        if let Some(x) = self.player_x {
            s.player.x = px(x);
        }
        s.player.y = px(self.player_y.unwrap_or(0));
        // 적어 준 높이 바로 아래의 발판에 세운다.
        physics::place(c, &mut s.player);
        if let Some(hp) = self.hp {
            s.player.hp = hp;
        }
        // 따로 적지 않으면 준비 시간 없이 빈 게이지로 바로 시작한다.
        s.player.gauge = self.gauge.unwrap_or(0);
        s.prep = self.prep.unwrap_or(0);
        for (k, t) in &self.status {
            s.player.status[*k as usize] = *t;
        }
        if let Some(x) = self.boss_x {
            s.boss.x = px(x);
            s.boss.target_x = px(x);
        }
        if let Some(hp) = self.boss_hp {
            s.boss.hp = hp;
            s.boss.phase = s.phase_by_hp(c) as u8;
        }
        if let Some(id) = &self.pattern {
            let i = c
                .pattern_index(id)
                .ok_or_else(|| format!("없는 패턴 id: {id}"))?;
            s.boss.queued = Some(i as u8);
        }
        if let Some(t) = self.bind_resist {
            s.boss.bind_resist = t;
        }
        if let Some(left) = self.wait {
            s.boss.mode = BossMode::Idle { left };
        }
        if let Some(left) = self.overheat {
            s.boss.mode = BossMode::Overheat { left };
        }
        invariant::check(c, &s).map_err(|e| format!("setup이 잘못됨: {e}"))?;
        Ok(s)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub name: String,
    pub seed: u64,
    #[serde(default)]
    pub setup: Setup,
    /// 연습실 대신 카메라가 따라다니는 넓은 온실에서 돈다
    #[serde(default)]
    pub greenhouse: bool,
    /// 이 시나리오에서만 쓰는 발판. 발판 규칙을 따로 떼어 시험할 때 쓴다.
    #[serde(default)]
    pub lines: Option<Vec<Line>>,
    /// (틱 수, 누르고 있는 버튼). 다 쓰면 아무것도 누르지 않는다.
    pub inputs: Vec<(u32, String)>,
    pub ticks: u32,
    pub expect: Vec<Expect>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Expect {
    /// 이 패턴에 맞는다.
    HitBy(String),
    /// 한 번도 맞지 않는다.
    NotHit,
    /// 이 패턴을 보호막으로 막는다.
    Blocked(String),
    /// 이 패턴이 실제로 나왔다. 피하는 시나리오가 헛돌지 않았는지 확인한다.
    Saw(String),
    /// 보스에게 준 피해(양 끝 포함)
    BossDamage(i32, i32),
    Overheated,
    /// 이 상태이상에 걸린다
    Status(StatusKind),
    Down,
    Respawned,
    Bound(bool),
    /// 끝났을 때 딛고 있는 발판 번호
    OnLine(u8),
    InAir,
    Climbing,
    Hp(i32, i32),
    Mp(i32, i32),
    Gauge(i32, i32),
    /// 한 틱이라도 이보다 빨리 옆으로 움직였다(초당 픽셀)
    Faster(i32),
    /// 한 번도 이보다 빨리 옆으로 움직이지 않았다(초당 픽셀)
    NeverFaster(i32),
    /// 끝났을 때의 위치(픽셀, 양 끝 포함).
    EndX(i32, i32),
    EndY(i32, i32),
    /// 가장 높이 오른 곳(픽셀, 양 끝 포함).
    PeakY(i32, i32),
    Ends(Outcome),
    /// 끝났을 때 보스와 등불잡이 사이(픽셀, 양 끝 포함)
    BossAway(i32, i32),
    /// 보스의 몸에 닿았다
    Touched,
    /// 끝났을 때 아무 상태이상도 없다
    Clear,
    /// 끝났을 때 보스가 묶여 있는 남은 틱(양 끝 포함)
    BindLeft(i32, i32),
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub name: String,
    pub ok: bool,
    pub ticks: u32,
    pub hash: String,
    pub failures: Vec<String>,
}

pub fn expand(script: &[(u32, String)]) -> Result<Vec<Input>, String> {
    let mut v = Vec::new();
    for (n, label) in script {
        let i = Input::parse(label)?;
        v.extend((0..*n).map(|_| i));
    }
    Ok(v)
}

/// 시나리오를 돌린다. 기록을 함께 돌려주므로 실패하면 그대로 증거가 된다.
pub fn run(c: &Content, sc: &Scenario) -> Result<(Report, Replay, Content), String> {
    let mut c = c.clone();
    if !sc.greenhouse {
        c.stage = data::room()?;
    }
    if let Some(l) = &sc.lines {
        c.stage.lines.clone_from(l);
        c.stage.climbs.clear();
        c.validate().map_err(|e| format!("{}: {e}", sc.name))?;
    }
    let c = &c;
    let mut s = sc.setup.state(c, sc.seed)?;
    let mut rec = Replay::start(c, sc.seed, &s, "scenario");
    let script = expand(&sc.inputs)?;
    if script.len() > sc.ticks as usize {
        return Err(format!("{}: 입력이 ticks보다 김", sc.name));
    }
    let hp = s.boss.hp;
    let (mut hit, mut blocked, mut saw) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    let mut afflicted = Vec::new();
    let (mut hot, mut fell, mut back, mut touched, mut bound) = (false, false, false, false, None);
    let mut fastest = 0;
    let mut peak = s.player.y;
    let mut failures = Vec::new();
    for t in 0..sc.ticks as usize {
        let input = script.get(t).copied().unwrap_or(Input::NONE);
        let x = s.player.x;
        for e in step(c, &mut s, input) {
            match e {
                Event::Status { kind } => afflicted.push(kind),
                Event::Down { .. } => fell = true,
                Event::Touch { .. } => touched = true,
                Event::Respawn => back = true,
                Event::Bind { ok } => bound = Some(ok),
                Event::PlayerHit { pattern, .. } => {
                    hit.insert(pattern);
                }
                Event::ShieldBlock { pattern } => {
                    blocked.insert(pattern);
                }
                Event::Telegraph { pattern } => {
                    saw.insert(pattern);
                }
                Event::Overheat => hot = true,
                _ => {}
            }
        }
        rec.push(input, &s);
        if s.player.jumped_by == (0, 0) && !back {
            fastest = fastest.max((s.player.x - x).abs());
        }
        peak = peak.max(s.player.y);
        if let Err(e) = invariant::check(c, &s) {
            failures.push(format!("틱 {}: {e}", s.tick));
            break;
        }
        if s.outcome.is_some() {
            break;
        }
    }
    let named = |set: &BTreeSet<u8>, id: &str| -> Result<bool, String> {
        let i = c
            .pattern_index(id)
            .ok_or_else(|| format!("없는 패턴 id: {id}"))?;
        Ok(set.contains(&(i as u8)))
    };
    let within = |v: i32, lo: i32, hi: i32| v >= px(lo) && v <= px(hi);
    for e in &sc.expect {
        let ok = match e {
            Expect::HitBy(id) => named(&hit, id)?,
            Expect::NotHit => hit.is_empty(),
            Expect::Blocked(id) => named(&blocked, id)?,
            Expect::Saw(id) => named(&saw, id)?,
            Expect::BossDamage(a, b) => (*a..=*b).contains(&(hp - s.boss.hp)),
            Expect::Status(k) => afflicted.contains(k),
            Expect::Down => fell,
            Expect::Respawned => back,
            Expect::Bound(b) => bound == Some(*b),
            Expect::OnLine(i) => s.player.ground == Some(*i),
            Expect::InAir => s.player.ground.is_none() && s.player.climb.is_none(),
            Expect::Climbing => s.player.climb.is_some(),
            Expect::Hp(a, b) => (*a..=*b).contains(&s.player.hp),
            Expect::Mp(a, b) => (*a..=*b).contains(&s.player.mp),
            Expect::Gauge(a, b) => (*a..=*b).contains(&s.player.gauge),
            Expect::Faster(v) => fastest > vel(*v),
            Expect::NeverFaster(v) => fastest <= vel(*v),
            Expect::Overheated => hot,
            Expect::EndX(a, b) => within(s.player.x, *a, *b),
            Expect::EndY(a, b) => within(s.player.y, *a, *b),
            Expect::PeakY(a, b) => within(peak, *a, *b),
            Expect::Touched => touched,
            Expect::Clear => s.player.status.iter().all(|t| *t == 0),
            Expect::BindLeft(a, b) => (*a..=*b).contains(&s.boss.bound),
            Expect::Ends(o) => s.outcome == Some(*o),
            Expect::BossAway(a, b) => {
                within((s.boss_rect(c).center_x() - s.player.x).abs(), *a, *b)
            }
        };
        if !ok {
            failures.push(format!(
                "기대 {e:?}: x={} y={} 최고={} 발판={:?} 체력={} 가장 빠름={} 보스 피해={} 맞은 패턴={:?} 결과={:?}",
                s.player.x / px(1),
                s.player.y / px(1),
                peak / px(1),
                s.player.ground,
                s.player.hp,
                fastest / vel(1),
                hp - s.boss.hp,
                hit.iter()
                    .map(|i| &c.boss.patterns[*i as usize].id)
                    .collect::<Vec<_>>(),
                s.outcome
            ));
        }
    }
    rec.finish(&s);
    let report = Report {
        name: sc.name.clone(),
        ok: failures.is_empty(),
        ticks: s.tick,
        hash: format!("{:016x}", gt_core::snapshot::hash(&s)),
        failures,
    };
    Ok((report, rec, c.clone()))
}

/// 폴더면 안의 .ron을 이름 순서로 모두 읽는다.
pub fn load_all(path: &std::path::Path) -> Result<Vec<Scenario>, String> {
    let mut files = Vec::new();
    if path.is_dir() {
        for e in std::fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))? {
            let p = e.map_err(|e| e.to_string())?.path();
            if p.extension().is_some_and(|x| x == "ron") {
                files.push(p);
            }
        }
        files.sort();
    } else {
        files.push(path.to_path_buf());
    }
    let mut out: Vec<Scenario> = Vec::new();
    for f in &files {
        out.extend(data::from_ron::<Vec<Scenario>>(f)?);
    }
    if out.is_empty() {
        return Err(format!("{}: 시나리오가 없음", path.display()));
    }
    Ok(out)
}
