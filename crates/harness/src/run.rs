use gt_core::{Content, Event, Outcome, State, invariant, step};
use serde::Serialize;

use crate::{
    bot::{Bot, Delayed, RandomBot, RuleBot},
    replay::Replay,
    sight::Sight,
};

#[derive(Clone, Debug, Serialize)]
pub struct Fight {
    pub seed: u64,
    pub outcome: Option<Outcome>,
    pub ticks: u32,
    pub hits_taken: u32,
    pub downs: u32,
    pub boss_hp: i32,
    pub hits_by: Vec<u32>,
    pub touches: u32,
    pub hash: String,
    pub broken: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    pub fights: usize,
    pub wins: usize,
    pub win_permille: usize,
    pub timeouts: usize,
    pub median_win_ticks: Option<u32>,
    pub hits_per_fight_x100: u64,
    pub broken: usize,
}

pub fn make_bot(name: &str, seed: u64, delay: usize) -> Result<Box<dyn Bot>, String> {
    match name {
        "random" => Ok(Box::new(RandomBot::new(seed))),
        "rule" => Ok(Box::new(Delayed::new(RuleBot::new(delay as i32), delay))),
        _ => Err(format!("모르는 봇: {name} (rule, random)")),
    }
}

/// 한 판을 끝까지 돌린다. 불변 조건은 틱마다 확인한다.
pub fn fight(c: &Content, seed: u64, bot: &mut dyn Bot, by: &str) -> (Fight, Replay) {
    let mut s = State::new(c, seed);
    let mut rec = Replay::start(c, seed, &s, by);
    let mut hits_by = vec![0; c.boss.patterns.len()];
    let mut touches = 0;
    let mut broken = None;
    while s.outcome.is_none() {
        let input = bot.act(c, &Sight::of(c, &s));
        for e in step(c, &mut s, input) {
            match e {
                Event::PlayerHit { pattern, .. } => hits_by[pattern as usize] += 1,
                Event::Touch { .. } => touches += 1,
                _ => {}
            }
        }
        rec.push(input, &s);
        if let Err(e) = invariant::check(c, &s) {
            broken = Some(format!("틱 {}: {e}", s.tick));
            break;
        }
    }
    rec.finish(&s);
    let f = Fight {
        seed,
        outcome: s.outcome,
        ticks: s.tick,
        hits_taken: s.player.hits_taken,
        downs: (c.rules.lives - s.player.lives) as u32,
        boss_hp: s.boss.hp,
        hits_by,
        touches,
        hash: rec.final_hash.clone(),
        broken,
    };
    (f, rec)
}

pub fn summarize(all: &[Fight]) -> Summary {
    let mut won: Vec<u32> = all
        .iter()
        .filter(|f| f.outcome == Some(Outcome::Win))
        .map(|f| f.ticks)
        .collect();
    won.sort_unstable();
    let n = all.len().max(1);
    Summary {
        fights: all.len(),
        wins: won.len(),
        win_permille: won.len() * 1000 / n,
        timeouts: all
            .iter()
            .filter(|f| f.outcome == Some(Outcome::Timeout))
            .count(),
        median_win_ticks: won.get(won.len() / 2).copied(),
        hits_per_fight_x100: all.iter().map(|f| f.hits_taken as u64).sum::<u64>() * 100 / n as u64,
        broken: all.iter().filter(|f| f.broken.is_some()).count(),
    }
}
