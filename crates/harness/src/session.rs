//! 플레이 화면의 진행. 직접 하기, 기록 보기, 구간 반복을 다룬다. 그리기와 키보드는 모른다.
use gt_core::{Content, Event, Input, State, step};

use crate::replay::Replay;

/// 구간 하나의 길이. 이만큼 맞지 않고 버티면 성공으로 센다.
pub const LOOP_TICKS: u32 = 360;
const AFTER_HIT: u32 = 40;

pub struct Session {
    pub content: Content,
    pub prev: State,
    pub cur: State,
    pub rec: Replay,
    pub seed: u64,
    pub watch: Option<Watch>,
    pub drill: Option<Drill>,
    pub last_input: Input,
}

pub struct Watch {
    pub replay: Replay,
    inputs: Vec<Input>,
    pub at: usize,
}

/// 구간 반복. 정해 둔 순간으로 되돌아간다.
pub struct Drill {
    start: State,
    pub auto: bool,
    pub tries: u32,
    pub clean: u32,
    elapsed: u32,
    back_in: Option<u32>,
}

impl Watch {
    pub const fn len(&self) -> usize {
        self.inputs.len()
    }
    pub const fn is_empty(&self) -> bool {
        self.inputs.is_empty()
    }
    pub const fn done(&self) -> bool {
        self.at >= self.inputs.len()
    }
}

impl Session {
    pub fn play(content: Content, seed: u64) -> Self {
        let cur = State::new(&content, seed);
        let rec = Replay::start(&content, seed, &cur, "human");
        Session {
            prev: cur.clone(),
            cur,
            rec,
            content,
            seed,
            watch: None,
            drill: None,
            last_input: Input::NONE,
        }
    }

    pub fn restart(&mut self, seed: u64) {
        *self = Session::play(self.content.clone(), seed);
    }

    pub fn watch(&mut self, replay: Replay) -> Result<(), String> {
        let start = replay.initial()?;
        self.seed = replay.seed;
        self.set(start);
        self.drill = None;
        self.watch = Some(Watch {
            inputs: replay.iter_inputs().collect(),
            replay,
            at: 0,
        });
        Ok(())
    }

    fn set(&mut self, s: State) {
        self.prev = s.clone();
        self.cur = s;
        self.last_input = Input::NONE;
    }

    /// 한 틱. 보는 중이면 사람 입력은 쓰지 않는다.
    pub fn tick(&mut self, human: Input) -> Vec<Event> {
        let input = match &mut self.watch {
            Some(w) => match w.inputs.get(w.at) {
                Some(i) => {
                    w.at += 1;
                    *i
                }
                None => return Vec::new(),
            },
            None => human,
        };
        let live = self.cur.outcome.is_none();
        self.prev.clone_from(&self.cur);
        self.last_input = input;
        let ev = step(&self.content, &mut self.cur, input);
        if self.watch.is_none() {
            if live {
                self.rec.push(input, &self.cur);
                self.rec.finish(&self.cur);
            }
            self.drill_tick(&ev);
        }
        ev
    }

    fn drill_tick(&mut self, ev: &[Event]) {
        let ended = self.cur.outcome.is_some();
        let Some(d) = &mut self.drill else { return };
        if !d.auto {
            return;
        }
        if let Some(n) = &mut d.back_in {
            *n -= 1;
            if *n == 0 {
                self.rewind();
            }
            return;
        }
        d.elapsed += 1;
        if ended || ev.iter().any(|e| matches!(e, Event::PlayerHit { .. })) {
            d.back_in = Some(AFTER_HIT);
        } else if d.elapsed >= LOOP_TICKS {
            d.clean += 1;
            self.rewind();
        }
    }

    /// 지금 순간을 구간의 시작으로 정한다. 보는 중이면 여기서부터 직접 한다.
    pub fn mark(&mut self) {
        if self.cur.outcome.is_some() {
            return;
        }
        self.watch = None;
        let start = self.cur.clone();
        self.rec = Replay::start(&self.content, self.seed, &start, "human");
        self.drill = Some(Drill {
            start,
            auto: false,
            tries: 1,
            clean: 0,
            elapsed: 0,
            back_in: None,
        });
    }

    pub fn rewind(&mut self) {
        let Some(d) = &mut self.drill else { return };
        d.tries += 1;
        d.elapsed = 0;
        d.back_in = None;
        let s = d.start.clone();
        self.rec = Replay::start(&self.content, self.seed, &s, "human");
        self.set(s);
    }

    pub fn toggle_auto(&mut self) {
        if self.drill.is_none() {
            self.mark();
        }
        if let Some(d) = &mut self.drill {
            d.auto = !d.auto;
            d.elapsed = 0;
            d.back_in = None;
        }
    }

    /// 보는 중에 원하는 틱으로 옮긴다.
    pub fn seek(&mut self, at: usize) -> Result<(), String> {
        let Some(w) = &mut self.watch else {
            return Ok(());
        };
        w.at = at.min(w.inputs.len());
        let mut s = w.replay.initial()?;
        let mut prev = s.clone();
        let mut last = Input::NONE;
        for i in &w.inputs[..w.at] {
            prev.clone_from(&s);
            step(&self.content, &mut s, *i);
            last = *i;
        }
        self.prev = prev;
        self.cur = s;
        self.last_input = last;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{data, run, sight::Sight};

    fn bot_fight(seed: u64) -> Replay {
        let c = data::builtin().unwrap();
        run::fight(
            &c,
            seed,
            run::make_bot("rule", seed, 12).unwrap().as_mut(),
            "rule",
        )
        .1
    }

    /// 화면에서 한 플레이도 봇 실행과 같은 기록이 되어야 한다.
    #[test]
    fn playing_through_session_equals_direct_run() {
        let c = data::builtin().unwrap();
        let want = bot_fight(3);
        let mut s = Session::play(c.clone(), 3);
        let mut bot = run::make_bot("rule", 3, 12).unwrap();
        while s.cur.outcome.is_none() {
            let i = bot.act(&c, &Sight::of(&c, &s.cur));
            s.tick(i);
        }
        assert_eq!(
            (&s.rec.inputs, &s.rec.hashes, &s.rec.final_hash),
            (&want.inputs, &want.hashes, &want.final_hash)
        );
        assert!(s.rec.verify(&c).unwrap().ok);
    }

    #[test]
    fn watching_seeking_and_taking_over() {
        let c = data::builtin().unwrap();
        let r = bot_fight(4);
        let mut s = Session::play(c.clone(), 0);
        s.watch(r.clone()).unwrap();
        for _ in 0..500 {
            s.tick(Input(255));
        }
        assert_eq!(s.cur, r.state_at(&c, 500).unwrap());
        s.seek(200).unwrap();
        assert_eq!(s.cur, r.state_at(&c, 200).unwrap());
        s.mark();
        assert!(s.watch.is_none());
        for _ in 0..60 {
            s.tick(Input::NONE);
        }
        assert!(
            s.rec.verify(&c).unwrap().ok,
            "중간에서 시작한 기록도 재현된다"
        );
        s.rewind();
        assert_eq!(s.cur, r.state_at(&c, 200).unwrap());
    }

    #[test]
    fn auto_loop_returns_after_a_hit() {
        let c = data::builtin().unwrap();
        let mut s = Session::play(c, 1);
        s.toggle_auto();
        let start = s.cur.clone();
        let mut hits = 0;
        for _ in 0..2000 {
            hits += s
                .tick(Input::NONE)
                .iter()
                .filter(|e| matches!(e, Event::PlayerHit { .. }))
                .count();
            if s.drill.as_ref().unwrap().tries == 3 {
                break;
            }
        }
        assert_eq!(s.drill.as_ref().unwrap().tries, 3);
        assert_eq!((hits, &s.cur), (2, &start));
    }
}
