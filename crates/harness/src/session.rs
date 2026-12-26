//! 플레이 화면의 진행. 직접 하기, 기록 보기, 구간 반복을 다룬다. 그리기와 키보드는 모른다.
use gt_core::{Content, Event, Input, State, step};

use crate::{Book, Loadout, Tally, replay::Replay};

/// 구간 하나의 길이. 이만큼 맞지 않고 버티면 성공으로 센다.
pub const LOOP_TICKS: u32 = 360;
const AFTER_HIT: u32 = 40;

pub struct Session {
    pub book: Book,
    /// 지금 판의 직업, 장비, 난이도
    pub loadout: Loadout,
    pub content: Content,
    pub prev: State,
    pub cur: State,
    pub rec: Replay,
    pub seed: u64,
    pub watch: Option<Watch>,
    pub drill: Option<Drill>,
    pub ghost: Option<Ghost>,
    pub last_input: Input,
    /// 지금 판의 전투 분석
    pub tally: Tally,
}

pub struct Watch {
    pub replay: Replay,
    inputs: Vec<Input>,
    pub at: usize,
}

/// 시범이 하던 전투를 옆에서 그대로 이어 가는 그림자.
/// 자기 보스와 따로 싸우므로, 내 보스의 체력이나 자리가 달라지면 서로 어긋날 수 있다.
#[derive(Clone)]
pub struct Ghost {
    pub by: String,
    pub prev: State,
    pub cur: State,
    pub last_input: Input,
    inputs: Vec<Input>,
    at: usize,
}

impl Ghost {
    fn tick(&mut self, c: &Content) {
        let Some(i) = self.inputs.get(self.at) else {
            return;
        };
        self.at += 1;
        self.last_input = *i;
        self.prev.clone_from(&self.cur);
        step(c, &mut self.cur, *i);
    }

    pub const fn done(&self) -> bool {
        self.at >= self.inputs.len()
    }
}

/// 구간 반복. 정해 둔 순간으로 되돌아간다.
pub struct Drill {
    start: State,
    ghost: Option<Ghost>,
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
        Self::start(
            Book::fixed(content.clone()),
            Loadout::default(),
            content,
            seed,
        )
    }

    pub fn open(book: Book, loadout: Loadout, seed: u64) -> Result<Self, String> {
        let c = book.fit(&loadout)?;
        Ok(Self::start(book, loadout, c, seed))
    }

    fn start(book: Book, loadout: Loadout, content: Content, seed: u64) -> Self {
        let cur = State::new(&content, seed);
        let rec = Replay::start(&content, seed, &cur, "human").with(loadout);
        Session {
            book,
            loadout,
            prev: cur.clone(),
            cur,
            rec,
            tally: Tally::new(&content),
            content,
            seed,
            watch: None,
            drill: None,
            ghost: None,
            last_input: Input::NONE,
        }
    }

    pub fn restart(&mut self, seed: u64) {
        *self = Self::start(self.book.clone(), self.loadout, self.content.clone(), seed);
    }

    /// 도전 설정을 바꾸고 새로 시작한다.
    pub fn equip(&mut self, l: Loadout, seed: u64) -> Result<(), String> {
        *self = Self::open(self.book.clone(), l, seed)?;
        Ok(())
    }

    pub fn watch(&mut self, replay: Replay) -> Result<(), String> {
        let start = replay.initial()?;
        // 기록이 쓰던 직업, 장비, 난이도로 바꿔서 본다.
        let c = self.book.fit(&replay.loadout)?;
        replay.fits(&c)?;
        self.content = c;
        self.loadout = replay.loadout;
        self.seed = replay.seed;
        self.set(start);
        self.tally = Tally::new(&self.content);
        self.drill = None;
        self.ghost = None;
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
        if live {
            self.tally.add(&self.cur, &ev);
        }
        if self.watch.is_none() {
            if let Some(g) = &mut self.ghost {
                g.tick(&self.content);
            }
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
        // 준비 시간은 버틴 시간으로 세지 않는다.
        if self.cur.prep > 0 {
            return;
        }
        d.elapsed += 1;
        if ended
            || ev
                .iter()
                .any(|e| matches!(e, Event::PlayerHit { .. } | Event::Touch { .. }))
        {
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
        if let Some(w) = self.watch.take() {
            self.ghost = Some(self.shadow(w));
        }
        let start = self.cur.clone();
        self.rec = Replay::start(&self.content, self.seed, &start, "human").with(self.loadout);
        self.tally = Tally::new(&self.content);
        self.drill = Some(Drill {
            start,
            ghost: self.ghost.clone(),
            auto: false,
            tries: 1,
            clean: 0,
            elapsed: 0,
            back_in: None,
        });
    }

    /// 보던 시범을 지금 순간부터 옆에서 이어 가게 한다.
    fn shadow(&self, w: Watch) -> Ghost {
        Ghost {
            by: w.replay.by,
            prev: self.cur.clone(),
            cur: self.cur.clone(),
            last_input: Input::NONE,
            inputs: w.inputs,
            at: w.at,
        }
    }

    /// 보던 시범과 같은 판을 처음부터 직접 한다. 시범은 그림자로 함께 달린다.
    pub fn chase(&mut self) -> Result<(), String> {
        self.seek(0)?;
        let Some(w) = self.watch.take() else {
            return Ok(());
        };
        self.ghost = Some(self.shadow(w));
        self.drill = None;
        self.rec = Replay::start(&self.content, self.seed, &self.cur, "human").with(self.loadout);
        Ok(())
    }

    pub fn rewind(&mut self) {
        let Some(d) = &mut self.drill else { return };
        d.tries += 1;
        d.elapsed = 0;
        d.back_in = None;
        let s = d.start.clone();
        self.ghost.clone_from(&d.ghost);
        self.rec = Replay::start(&self.content, self.seed, &s, "human").with(self.loadout);
        self.tally = Tally::new(&self.content);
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
        let mut tally = Tally::new(&self.content);
        for i in &w.inputs[..w.at] {
            prev.clone_from(&s);
            let ev = step(&self.content, &mut s, *i);
            tally.add(&s, &ev);
            last = *i;
        }
        self.prev = prev;
        self.cur = s;
        self.last_input = last;
        self.tally = tally;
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
        assert_eq!(s.tally.ticks, 200, "되감으면 분석도 되감긴다");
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
                .filter(|e| matches!(e, Event::PlayerHit { .. } | Event::Touch { .. }))
                .count();
            if s.drill.as_ref().unwrap().tries == 3 {
                break;
            }
        }
        assert_eq!(s.drill.as_ref().unwrap().tries, 3);
        assert_eq!((hits, &s.cur), (2, &start));
    }

    /// 그림자는 시범과 똑같이 끝나고, 내 전투에는 아무 영향도 주지 않는다.
    #[test]
    fn ghost_repeats_the_demo_without_touching_my_fight() {
        let r = bot_fight(9);
        let c = data::builtin().unwrap();
        let mut s = Session::play(c.clone(), 1);
        s.watch(r.clone()).unwrap();
        s.chase().unwrap();
        let mut alone = Session::play(c, 9);
        for _ in 0..r.len() {
            s.tick(Input::NONE);
            alone.tick(Input::NONE);
        }
        assert_eq!(s.cur, alone.cur);
        let g = s.ghost.as_ref().unwrap();
        assert!(g.done());
        assert_eq!(
            format!("{:016x}", gt_core::snapshot::hash(&g.cur)),
            r.final_hash
        );

        // 구간 연습으로 되돌아가면 그림자도 함께 되돌아간다.
        s.watch(r).unwrap();
        s.seek(400).unwrap();
        s.mark();
        let before = s.ghost.as_ref().unwrap().cur.clone();
        (0..50).for_each(|_| drop(s.tick(Input::NONE)));
        assert_ne!(s.ghost.as_ref().unwrap().cur, before);
        s.rewind();
        assert_eq!(s.ghost.as_ref().unwrap().cur, before);
    }
}
