//! 전투 분석. 한 판에서 무엇으로 때렸고 무엇에 맞았는지 센다. 전투에는 영향을 주지 않는다.
use gt_core::{Content, Event, State};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Dealt {
    pub uses: u32,
    pub hits: u32,
    pub damage: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Faced {
    pub seen: u32,
    pub hits: u32,
    pub blocked: u32,
    pub damage: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Tally {
    pub ticks: u32,
    /// 직업의 스킬 순서
    pub skills: Vec<Dealt>,
    /// 보스의 패턴 순서
    pub patterns: Vec<Faced>,
    pub total: i64,
    /// 극딜 준비가 켜진 동안, 보스가 과열되거나 묶인 동안 준 피해
    pub buffed: i64,
    pub open: i64,
    pub open_ticks: u32,
    pub potions: u32,
    /// 보스의 몸에 닿은 횟수와 피해
    pub touches: u32,
    pub touch_damage: i64,
}

impl Tally {
    pub fn new(c: &Content) -> Self {
        Tally {
            skills: vec![Dealt::default(); c.job.skills.len()],
            patterns: vec![Faced::default(); c.boss.patterns.len()],
            ..Default::default()
        }
    }

    /// 한 틱의 일들. now는 그 틱이 끝난 상태
    pub fn add(&mut self, now: &State, ev: &[Event]) {
        let open = now.overheated() || now.boss.bound > 0;
        self.ticks += 1;
        self.open_ticks += open as u32;
        for e in ev {
            match *e {
                Event::Skill { skill } => self.skills[skill as usize].uses += 1,
                Event::BossHit { skill, damage, .. } => {
                    let (k, d) = (&mut self.skills[skill as usize], damage as i64);
                    k.hits += 1;
                    k.damage += d;
                    self.total += d;
                    if now.player.buff > 0 {
                        self.buffed += d;
                    }
                    if open {
                        self.open += d;
                    }
                }
                Event::Telegraph { pattern } => self.patterns[pattern as usize].seen += 1,
                Event::PlayerHit { pattern, damage } => {
                    let f = &mut self.patterns[pattern as usize];
                    f.hits += 1;
                    f.damage += damage as i64;
                }
                Event::ShieldBlock { pattern } => self.patterns[pattern as usize].blocked += 1,
                Event::Potion => self.potions += 1,
                Event::Touch { damage } => {
                    self.touches += 1;
                    self.touch_damage += damage as i64;
                }
                _ => {}
            }
        }
    }

    /// 피해가 큰 순서의 (스킬 번호, 기록). 쓰지 않은 스킬은 뺀다.
    pub fn best_skills(&self) -> Vec<(usize, Dealt)> {
        let mut v: Vec<_> = self.skills.iter().copied().enumerate().collect();
        v.retain(|(_, d)| d.damage > 0);
        v.sort_by_key(|(i, d)| (-d.damage, *i));
        v
    }

    /// 많이 아팠던 순서의 (패턴 번호, 기록). 나오지 않은 패턴은 뺀다.
    pub fn worst_patterns(&self) -> Vec<(usize, Faced)> {
        let mut v: Vec<_> = self.patterns.iter().copied().enumerate().collect();
        v.retain(|(_, f)| f.seen > 0 || f.hits > 0);
        v.sort_by_key(|(i, f)| (-f.damage, std::cmp::Reverse(f.hits), *i));
        v
    }

    pub fn permille(part: i64, all: i64) -> i64 {
        part * 1000 / all.max(1)
    }
}

/// 기록 하나를 처음부터 다시 돌리며 센다.
pub fn of(c: &Content, r: &crate::Replay) -> Result<Tally, String> {
    let mut s = r.initial()?;
    let mut t = Tally::new(c);
    for i in r.iter_inputs() {
        let ev = gt_core::step(c, &mut s, i);
        t.add(&s, &ev);
    }
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{data, run};

    #[test]
    fn sums_match_the_fight() {
        let c = data::builtin().unwrap();
        let mut bot = run::make_bot("random", 2, 0).unwrap();
        let (f, r) = run::fight(&c, 2, bot.as_mut(), "random");
        let t = of(&c, &r).unwrap();
        assert_eq!(t.ticks, f.ticks);
        assert_eq!(t.total, (c.boss.hp - f.boss_hp) as i64);
        assert_eq!(t.total, t.skills.iter().map(|d| d.damage).sum::<i64>());
        let hits: Vec<u32> = t.patterns.iter().map(|p| p.hits).collect();
        assert_eq!(hits, f.hits_by);
        assert_eq!(hits.iter().sum::<u32>() + t.touches, f.hits_taken);
        assert!(t.buffed <= t.total && t.open <= t.total);
        let best = t.best_skills();
        assert!(best.is_sorted_by_key(|(_, d)| -d.damage));
    }
}
