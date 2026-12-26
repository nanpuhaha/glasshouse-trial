//! 전략 실험실. 성격이 다른 규칙 봇들을 같은 시드에서 싸우게 하고 순위를 매긴다.
use gt_core::{Content, Outcome};
use serde::Serialize;

use crate::{
    Loadout, Replay,
    bot::{Delayed, RuleBot, Style},
    run::{self, Fight, Summary},
};

#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub style: usize,
    pub name: &'static str,
    pub idea: &'static str,
    pub summary: Summary,
    pub downs_x100: u64,
    /// 이 전략으로 가장 깨끗하게 이긴 판. 없으면 가장 많이 깎은 판
    #[serde(skip)]
    pub best: Option<Replay>,
}

/// 실험실의 봇은 사람에 가깝게 늦게 보고 가끔 헛손질한다. 완벽한 봇끼리는 차이가 나지 않는다.
#[derive(Clone, Copy, Debug)]
pub struct Human {
    pub delay: usize,
    pub slip: u32,
}

impl Default for Human {
    fn default() -> Self {
        Human {
            delay: 18,
            slip: 500,
        }
    }
}

/// 전략마다 seeds를 모두 돈다. 전투 사이에만 나누므로 결과는 갈래 수와 상관없이 같다.
pub fn compare(c: &Content, l: Loadout, seeds: std::ops::Range<u64>, h: Human) -> Vec<Row> {
    let jobs: Vec<(usize, u64)> = (0..Style::ALL.len())
        .flat_map(|s| seeds.clone().map(move |k| (s, k)))
        .collect();
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(8));
    let part = jobs.len().div_ceil(threads).max(1);
    let done: Vec<(usize, Fight, Replay)> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .chunks(part)
            .map(|p| {
                sc.spawn(move || {
                    p.iter()
                        .map(|(s, seed)| {
                            let bot = RuleBot::new(h.delay as i32)
                                .style(Style::ALL[*s])
                                .clumsy(h.slip, *seed);
                            let mut bot = Delayed::new(bot, h.delay);
                            let (f, r) = run::fight(c, *seed, &mut bot, "rule");
                            (*s, f, r.with(l))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter()
            .flat_map(|h| h.join().unwrap_or_default())
            .collect()
    });
    let mut rows: Vec<Row> = Style::ALL
        .iter()
        .enumerate()
        .map(|(i, st)| {
            let mine: Vec<_> = done.iter().filter(|d| d.0 == i).collect();
            let fights: Vec<Fight> = mine.iter().map(|d| d.1.clone()).collect();
            let best = mine
                .iter()
                .min_by_key(|(_, f, _)| {
                    let won = f.outcome == Some(Outcome::Win);
                    (!won, if won { 0 } else { f.boss_hp }, f.hits_taken, f.ticks)
                })
                .map(|d| d.2.clone());
            Row {
                style: i,
                name: st.name,
                idea: st.idea,
                downs_x100: fights.iter().map(|f| f.downs as u64).sum::<u64>() * 100
                    / fights.len().max(1) as u64,
                summary: run::summarize(&fights),
                best,
            }
        })
        .collect();
    // 이기는 비율, 그다음 빠르기, 그다음 덜 맞기
    rows.sort_by_key(|r| {
        (
            std::cmp::Reverse(r.summary.win_permille),
            r.summary.median_win_ticks.unwrap_or(u32::MAX),
            r.summary.hits_per_fight_x100,
        )
    });
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data;

    #[test]
    fn comparison_is_repeatable_and_keeps_a_true_record() {
        let l = Loadout::default();
        let c = data::book().unwrap().fit(&l).unwrap();
        let a = compare(&c, l, 0..2, Human::default());
        let b = compare(&c, l, 0..2, Human::default());
        assert_eq!(a.len(), Style::ALL.len());
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x.name, y.name);
            assert_eq!(x.best, y.best);
            assert!(x.best.as_ref().unwrap().verify(&c).unwrap().ok);
        }
    }
}
