use std::collections::BTreeSet;

use gt_core::{Content, Event, Input, Outcome, State, geom::px, invariant, state::BossMode, step};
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
}

impl Setup {
    pub fn state(&self, c: &Content, seed: u64) -> Result<State, String> {
        let mut s = State::new(c, seed);
        if let Some(x) = self.player_x {
            s.player.x = px(x);
        }
        if let Some(y) = self.player_y {
            s.player.y = px(y);
        }
        if let Some(x) = self.boss_x {
            s.boss.x = px(x);
            s.boss.target_x = px(x);
        }
        if let Some(hp) = self.boss_hp {
            s.boss.hp = hp;
        }
        if let Some(id) = &self.pattern {
            let i = c
                .pattern_index(id)
                .ok_or_else(|| format!("없는 패턴 id: {id}"))?;
            s.boss.forced = Some(i as u8);
        }
        if let Some(left) = self.wait {
            s.boss.mode = BossMode::Idle { left };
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
    BossDamage(i32),
    Overheated,
    /// 끝났을 때의 위치(픽셀, 양 끝 포함).
    EndX(i32, i32),
    EndY(i32, i32),
    /// 가장 높이 오른 곳(픽셀, 양 끝 포함).
    PeakY(i32, i32),
    Ends(Outcome),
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
pub fn run(c: &Content, sc: &Scenario) -> Result<(Report, Replay), String> {
    let mut s = sc.setup.state(c, sc.seed)?;
    let mut rec = Replay::start(c, sc.seed, &s, "scenario");
    let script = expand(&sc.inputs)?;
    if script.len() > sc.ticks as usize {
        return Err(format!("{}: 입력이 ticks보다 김", sc.name));
    }
    let hp = s.boss.hp;
    let (mut hit, mut blocked, mut saw) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    let mut hot = false;
    let mut peak = s.player.y;
    let mut failures = Vec::new();
    for t in 0..sc.ticks as usize {
        let input = script.get(t).copied().unwrap_or(Input::NONE);
        for e in step(c, &mut s, input) {
            match e {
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
            Expect::BossDamage(n) => hp - s.boss.hp == *n,
            Expect::Overheated => hot,
            Expect::EndX(a, b) => within(s.player.x, *a, *b),
            Expect::EndY(a, b) => within(s.player.y, *a, *b),
            Expect::PeakY(a, b) => within(peak, *a, *b),
            Expect::Ends(o) => s.outcome == Some(*o),
        };
        if !ok {
            failures.push(format!(
                "기대 {e:?}: x={} y={} 최고={} 보스 피해={} 맞은 패턴={:?} 결과={:?}",
                s.player.x / px(1),
                s.player.y / px(1),
                peak / px(1),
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
    Ok((report, rec))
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
