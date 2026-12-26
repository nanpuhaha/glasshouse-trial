//! 게임 위에 겹치는 안내, 입력 표시, 결과.
use gt_core::{Button, Input, Outcome, TICKS_PER_SEC};
use gt_harness::{Keymap, Loadout, Session, Tally, keymap, records::Entry};
use gt_view::{Align, Color, Scene};

use crate::{LAB_FIGHTS, Lab};

const INK: Color = Color::hex(0x0c_15_19);
const PAPER: Color = Color::hex(0xe9_f3_ee);
const DIM: Color = Color::hex(0x9d_b5_af);
const FLAME: Color = Color::hex(0xff_c4_5e);

pub struct Look<'a> {
    pub speed: f32,
    pub paused: bool,
    pub help: bool,
    pub keys: &'a Keymap,
    /// 키 설정 화면: (고른 줄, 새 키를 기다리는 중)
    pub setting: Option<(usize, bool)>,
    /// 도전 설정 화면: (고른 줄, 고르는 중인 값)
    pub setup: Option<(usize, Loadout)>,
    pub review: bool,
    pub records: Option<&'a (usize, Vec<Entry>)>,
    pub lab: Option<&'a Lab>,
    pub note: &'a str,
}

pub fn draw(s: &mut Scene, g: &Session, l: &Look) {
    // 안내 창이 열리면 글자가 겹치지 않게 그것만 그린다.
    if let Some((row, waiting)) = l.setting {
        setting(s, l.keys, row, waiting, l.note);
        return;
    }
    if let Some((row, pick)) = l.setup {
        setup(s, g, row, &pick, l.note);
        return;
    }
    if let Some(lab) = l.lab {
        lab_panel(s, g, lab, l.note);
        return;
    }
    if l.review {
        s.rect(230.0, 50.0, 820.0, 540.0, INK.a(0.95));
        s.rect(230.0, 50.0, 820.0, 4.0, FLAME);
        s.text(640.0, 82.0, 26.0, Align::Center, PAPER, "전투 분석");
        analysis(s, g, 116.0);
        s.text(640.0, 566.0, 16.0, Align::Center, DIM, "Esc 닫기");
        return;
    }
    if let Some((row, list)) = l.records {
        records(s, *row, list);
        return;
    }
    if l.help {
        help(s, g, l.keys);
        return;
    }
    pressed(s, 106.0, "나", g.last_input, FLAME);
    if let Some(gh) = g.ghost.as_ref().filter(|x| !x.done()) {
        pressed(s, 131.0, "시범", gh.last_input, Color::hex(0x7a_c8_ff));
    }

    let mode = match (&g.watch, &g.drill) {
        (Some(w), _) => {
            let who = match w.replay.by.as_str() {
                "ppo" => "AI 시범",
                "rule" => "규칙 봇 시범",
                _ => "다시보기",
            };
            format!("{who}  {:.1}초 / {:.1}초", secs(w.at), secs(w.len()))
        }
        (None, Some(d)) => {
            let auto = if d.auto {
                "자동 반복"
            } else {
                "구간 연습"
            };
            format!("{auto}  {}번째, 성공 {}번", d.tries, d.clean)
        }
        (None, None) if g.ghost.is_some() => format!("시범과 함께 하기  시드 {}", g.seed),
        (None, None) => format!("직접 하기  시드 {}", g.seed),
    };
    s.text(60.0, 92.0, 18.0, Align::Left, FLAME, mode);
    s.text(
        60.0,
        114.0,
        15.0,
        Align::Left,
        DIM,
        g.book.describe(&g.loadout),
    );
    if (l.speed - 1.0).abs() > 0.01 {
        s.text(
            60.0,
            138.0,
            18.0,
            Align::Left,
            FLAME,
            format!("속도 {:.0}%", l.speed * 100.0),
        );
    }
    if !l.note.is_empty() {
        s.text(640.0, 160.0, 19.0, Align::Center, PAPER, l.note);
    }

    if g.watch.as_ref().is_some_and(|w| w.done()) {
        panel(
            s,
            "시범이 끝났어요",
            &[
                "T: 이 시범을 그림자로 두고 처음부터 직접 하기",
                "R: 처음부터 혼자 하기",
                "왼쪽 화살표: 되감기",
            ],
        );
    } else if let (None, Some(o)) = (&g.watch, g.cur.outcome)
        && !g.drill.as_ref().is_some_and(|d| d.auto)
    {
        let title = match o {
            Outcome::Win => "온실지기를 멈춰 세웠어요!",
            Outcome::Dead => "등불이 꺼졌어요",
            Outcome::Timeout => "시간이 다 됐어요",
        };
        let sum = format!(
            "{:.1}초, 맞은 횟수 {}번, 보스 체력 {}",
            secs(g.cur.tick as usize),
            g.cur.player.hits_taken,
            g.cur.boss.hp
        );
        s.rect(230.0, 40.0, 820.0, 560.0, INK.a(0.93));
        s.rect(230.0, 40.0, 820.0, 4.0, FLAME);
        s.text(640.0, 74.0, 28.0, Align::Center, PAPER, title);
        s.text(640.0, 106.0, 18.0, Align::Center, PAPER, sum);
        analysis(s, g, 138.0);
        for (y, t) in [
            (554.0, "R 같은 판 다시    N 새로운 판    F2 도전 설정"),
            (580.0, "B 같은 판을 규칙 봇이 하는 것 보기"),
        ] {
            s.text(640.0, y, 16.0, Align::Center, DIM, t);
        }
    } else if l.paused {
        panel(
            s,
            "멈춤",
            &[
                "P: 이어 하기    마침표: 한 틱씩",
                "1: 여기를 구간 시작으로",
                "F1: 조작 방법    F2: 도전 설정",
                "F3: 전략 실험실    F4: 전투 분석    F5: 내 기록",
            ],
        );
    }
}

fn secs(t: usize) -> f32 {
    t as f32 / TICKS_PER_SEC as f32
}

/// 지금 누르고 있는 버튼
fn pressed(s: &mut Scene, y: f32, who: &str, i: Input, lit: Color) {
    const NAMES: [(&str, f32); Button::COUNT] = [
        ("←", 24.0),
        ("→", 24.0),
        ("↑", 24.0),
        ("↓", 24.0),
        ("점프", 32.0),
        ("대시", 32.0),
        ("텔포", 32.0),
        ("평타", 32.0),
        ("강", 24.0),
        ("등갓", 32.0),
        ("준비", 32.0),
        ("극딜", 32.0),
        ("바인드", 42.0),
        ("무적", 32.0),
        ("물약", 32.0),
        ("이슬", 32.0),
        ("누름", 32.0),
        ("모음", 32.0),
        ("세움", 32.0),
    ];
    let mut x = 650.0;
    s.text(x - 8.0, y, 14.0, Align::Right, lit, who);
    for (b, (name, w)) in Button::ALL.into_iter().zip(NAMES) {
        let on = i.has(b);
        s.rect(x, y - 10.0, w, 20.0, if on { lit } else { INK.a(0.75) });
        let c = if on { INK } else { DIM.a(0.6) };
        s.text(x + w / 2.0, y, 12.0, Align::Center, c, name);
        x += w + 2.0;
    }
}

/// 키 설정의 줄 수. 마지막 줄은 기본값으로 되돌리기다.
pub const ROWS: usize = Button::ALL.len() + 1;

fn setting(s: &mut Scene, m: &Keymap, row: usize, waiting: bool, note: &str) {
    let (x, y, w, h) = (390.0, 40.0, 500.0, 566.0);
    s.rect(x, y, w, h, INK.a(0.95));
    s.rect(x, y, w, 4.0, FLAME);
    s.text(640.0, y + 28.0, 24.0, Align::Center, PAPER, "키 설정");
    let line = |i: usize| y + 66.0 + i as f32 * 22.6;
    s.rect(x + 24.0, line(row) - 11.0, w - 48.0, 22.0, FLAME.a(0.22));
    for (i, (b, _)) in m.rows().enumerate() {
        s.text(
            x + 44.0,
            line(i),
            17.0,
            Align::Left,
            PAPER,
            keymap::title(b),
        );
        let (t, c) = if waiting && i == row {
            ("새 키를 누르세요", PAPER)
        } else {
            (m.label(b), FLAME)
        };
        s.text(x + w - 44.0, line(i), 17.0, Align::Right, c, t);
    }
    s.text(
        640.0,
        line(ROWS - 1),
        17.0,
        Align::Center,
        PAPER,
        "기본값으로 되돌리기",
    );
    s.text(640.0, y + h - 48.0, 16.0, Align::Center, PAPER, note);
    let tip = if waiting {
        "Esc: 그만두기"
    } else {
        "↑ ↓ 고르기    Enter 바꾸기    Esc 닫기"
    };
    s.text(640.0, y + h - 22.0, 16.0, Align::Center, DIM, tip);
}

/// 직업, 장비 넷, 몸놀림, 난이도, 시작
pub const SETUP_ROWS: usize = 8;

fn setup(s: &mut Scene, g: &Session, row: usize, l: &Loadout, note: &str) {
    let (x, y, w, h) = (290.0, 60.0, 700.0, 520.0);
    s.rect(x, y, w, h, INK.a(0.95));
    s.rect(x, y, w, 4.0, FLAME);
    s.text(640.0, y + 34.0, 26.0, Align::Center, PAPER, "도전 설정");
    let line = |i: usize| y + 84.0 + i as f32 * 41.0;
    let Some(kit) = &g.book.kit else {
        s.text(
            640.0,
            line(2),
            18.0,
            Align::Center,
            DIM,
            "이 데이터는 설정을 바꿀 수 없어요",
        );
        return;
    };
    s.rect(x + 24.0, line(row) - 19.0, w - 48.0, 38.0, FLAME.a(0.20));
    let mut rows = Vec::new();
    let job = g.book.jobs.get(l.job as usize);
    let reach = job.map_or("", |j| {
        if j.moves.teleport.is_some() {
            "텔레포트로 붙어서 싸운다"
        } else {
            "멀리서 쏘고, 텔레포트가 없다"
        }
    });
    rows.push(("직업", job.map_or("", |j| j.name.as_str()), reach));
    for (slot, n) in kit.gear.iter().zip(l.gear) {
        if let Some(o) = slot.options.get(n as usize) {
            rows.push((&slot.slot, &o.name, &o.note));
        }
    }
    if let Some(v) = kit.levels.get(l.level as usize) {
        rows.push(("난이도", &v.name, &v.note));
    }
    for (i, (what, name, note)) in rows.iter().enumerate() {
        s.text(x + 48.0, line(i), 19.0, Align::Left, DIM, *what);
        s.text(x + 250.0, line(i), 20.0, Align::Center, PAPER, *name);
        if i == row {
            for (ax, d) in [(x + 150.0, -1.0), (x + 350.0, 1.0)] {
                let y = line(i);
                s.poly(
                    &[
                        [ax + d * 8.0, y],
                        [ax - d * 5.0, y - 8.0],
                        [ax - d * 5.0, y + 8.0],
                    ],
                    FLAME,
                );
            }
        }
        s.text(x + 385.0, line(i), 17.0, Align::Left, DIM, *note);
    }
    s.text(
        640.0,
        line(SETUP_ROWS - 1),
        21.0,
        Align::Center,
        FLAME,
        "이대로 시작하기",
    );
    if let Ok(c) = g.book.fit(l) {
        let p = &c.spec;
        let nums = [
            format!(
                "체력 {}   MP {}   공격력 {}   치명타 {}%   쿨타임 감소 {}%",
                p.hp,
                p.mp,
                p.attack,
                p.crit_rate / 10,
                p.cooldown_cut / 10
            ),
            format!(
                "이동 속도 {}%   점프력 {}%   보스 체력 {}   목숨 {}",
                p.speed / 10,
                p.jump / 10,
                c.boss.hp,
                c.rules.lives
            ),
        ];
        for (i, t) in nums.into_iter().enumerate() {
            s.text(
                640.0,
                y + 416.0 + i as f32 * 26.0,
                17.0,
                Align::Center,
                PAPER,
                t,
            );
        }
    }
    let tip = if note.is_empty() {
        "↑ ↓ 고르기    ← → 바꾸기    Enter 시작    Esc 닫기"
    } else {
        note
    };
    s.text(640.0, y + h - 24.0, 16.0, Align::Center, DIM, tip);
}

fn records(s: &mut Scene, row: usize, list: &[Entry]) {
    let (x, y, w, h) = (190.0, 60.0, 900.0, 520.0);
    s.rect(x, y, w, h, INK.a(0.95));
    s.rect(x, y, w, 4.0, FLAME);
    s.text(640.0, y + 34.0, 26.0, Align::Center, PAPER, "내 기록");
    let line = |i: usize| y + 84.0 + i as f32 * 35.0;
    if list.is_empty() {
        s.text(
            640.0,
            line(3),
            18.0,
            Align::Center,
            DIM,
            "아직 저장된 기록이 없어요. 3초 넘게 싸우면 저절로 저장돼요",
        );
    } else {
        s.rect(x + 20.0, line(row) - 16.0, w - 40.0, 32.0, FLAME.a(0.20));
    }
    for (i, e) in list.iter().enumerate() {
        let col = if e.replay.is_ok() { PAPER } else { DIM };
        s.text(x + 36.0, line(i), 16.0, Align::Left, DIM, &e.when);
        s.text(x + 150.0, line(i), 17.0, Align::Left, col, &e.title);
        s.text(x + w - 36.0, line(i), 17.0, Align::Right, col, &e.result);
    }
    let why = list.get(row).and_then(|e| e.replay.as_ref().err());
    let (tip, col) = match why {
        Some(e) => (e.as_str(), FLAME),
        None => ("↑ ↓ 고르기    Enter 다시보기    Esc 닫기", DIM),
    };
    s.text(640.0, y + h - 32.0, 15.0, Align::Center, col, tip);
}

fn lab_panel(s: &mut Scene, g: &Session, lab: &Lab, note: &str) {
    let (x, y, w, h) = (250.0, 60.0, 780.0, 520.0);
    s.rect(x, y, w, h, INK.a(0.95));
    s.rect(x, y, w, 4.0, FLAME);
    s.text(640.0, y + 34.0, 26.0, Align::Center, PAPER, "전략 실험실");
    let what = lab
        .of
        .as_ref()
        .map_or(String::new(), |l| g.book.describe(l));
    s.text(640.0, y + 66.0, 17.0, Align::Center, FLAME, what);
    if lab.rows.is_empty() {
        s.text(
            640.0,
            y + 230.0,
            20.0,
            Align::Center,
            PAPER,
            "여섯 가지 전략으로 싸워 보는 중이에요",
        );
        s.text(640.0, y + h - 24.0, 16.0, Align::Center, DIM, "Esc 닫기");
        return;
    }
    let cols = [360.0, 480.0, 600.0, 710.0];
    for (c, t) in cols
        .into_iter()
        .zip(["이긴 비율", "걸린 시간", "맞은 횟수", "쓰러짐"])
    {
        s.text(x + c, y + 104.0, 16.0, Align::Center, DIM, t);
    }
    let line = |i: usize| y + 138.0 + i as f32 * 38.0;
    s.rect(
        x + 24.0,
        line(lab.row) - 18.0,
        w - 48.0,
        36.0,
        FLAME.a(0.20),
    );
    for (i, r) in lab.rows.iter().enumerate() {
        s.text(
            x + 48.0,
            line(i),
            19.0,
            Align::Left,
            FLAME,
            format!("{}", i + 1),
        );
        s.text(x + 80.0, line(i), 20.0, Align::Left, PAPER, r.name);
        let m = &r.summary;
        let cells = [
            format!("{:.0}%", m.win_permille as f32 / 10.0),
            m.median_win_ticks
                .map_or("-".into(), |t| format!("{:.0}초", secs(t as usize))),
            format!("{:.1}번", m.hits_per_fight_x100 as f32 / 100.0),
            format!("{:.1}번", r.downs_x100 as f32 / 100.0),
        ];
        for (c, t) in cols.into_iter().zip(cells) {
            s.text(x + c, line(i), 18.0, Align::Center, PAPER, t);
        }
    }
    if let Some(r) = lab.rows.get(lab.row) {
        s.text(640.0, y + 388.0, 18.0, Align::Center, FLAME, r.idea);
    }
    s.text(
        640.0,
        y + 424.0,
        15.0,
        Align::Center,
        DIM,
        format!("규칙 봇이 사람처럼 늦게 보고 가끔 헛손질하며 전략마다 {LAB_FIGHTS}판씩 했어요."),
    );
    s.text(
        640.0,
        y + 446.0,
        15.0,
        Align::Center,
        DIM,
        "판 수가 적어서, 비율이 비슷한 전략끼리는 순위가 바뀔 수 있어요.",
    );
    let tip = if note.is_empty() {
        "↑ ↓ 고르기    Enter 가장 잘한 판 보기    Esc 닫기"
    } else {
        note
    };
    s.text(640.0, y + h - 24.0, 16.0, Align::Center, DIM, tip);
}

/// 왼쪽은 준 피해, 오른쪽은 맞은 공격. top부터 400픽셀쯤 쓴다.
fn analysis(s: &mut Scene, g: &Session, top: f32) {
    let (c, t) = (&g.content, &g.tally);
    let red = Color::hex(0xff_8a_6a);
    let sec = secs(t.ticks as usize).max(0.1);
    let (l, r, w) = (260.0, 670.0, 350.0);

    let head = format!("준 피해 {}   1초에 {:.0}", t.total, t.total as f32 / sec);
    s.text(l, top + 8.0, 18.0, Align::Left, FLAME, head);
    let best = t.best_skills();
    let most = best.first().map_or(1, |x| x.1.damage);
    for (n, (i, d)) in best.iter().take(8).enumerate() {
        let y = top + 40.0 + n as f32 * 34.0;
        let k = &c.job.skills[*i];
        s.rect(l, y + 9.0, w, 5.0, PAPER.a(0.10));
        s.rect(l, y + 9.0, w * d.damage as f32 / most as f32, 5.0, FLAME);
        s.text(l, y - 2.0, 16.0, Align::Left, PAPER, &k.name);
        let used = format!("{}번 써서 {}번 닿음", d.uses, d.hits);
        s.text(l + w - 58.0, y - 2.0, 13.0, Align::Right, DIM, used);
        let share = Tally::permille(d.damage, t.total) as f32 / 10.0;
        let share = format!("{share:.0}%");
        s.text(l + w, y - 2.0, 16.0, Align::Right, PAPER, share);
    }
    if best.is_empty() {
        s.text(
            l,
            top + 40.0,
            16.0,
            Align::Left,
            DIM,
            "아직 닿은 공격이 없어요",
        );
    }

    let taken: i64 = t.patterns.iter().map(|p| p.damage).sum();
    let head = format!("받은 피해 {taken}   물약 {}번", t.potions);
    s.text(r, top + 8.0, 18.0, Align::Left, red, head);
    for (n, (i, f)) in t.worst_patterns().iter().take(11).enumerate() {
        let y = top + 38.0 + n as f32 * 24.0;
        let name = &c.boss.patterns[*i].name;
        s.text(r, y, 16.0, Align::Left, PAPER, name);
        let (word, col) = if f.hits > 0 {
            (format!("{}번 가운데 {}번 맞음", f.seen, f.hits), red)
        } else if f.blocked > 0 {
            (format!("{}번, 막음 {}번", f.seen, f.blocked), PAPER)
        } else {
            (format!("{}번 모두 피함", f.seen), DIM)
        };
        s.text(r + w, y, 14.0, Align::Right, col, word);
    }

    let pct = |a| Tally::permille(a, t.total) as f32 / 10.0;
    let open = secs(t.open_ticks as usize);
    let lines = [
        format!(
            "피해의 {:.0}%를 극딜 준비가 켜진 동안 넣었어요.",
            pct(t.buffed)
        ),
        format!(
            "보스가 과열되거나 묶인 {open:.0}초 동안 {:.0}%를 넣었어요.",
            pct(t.open)
        ),
    ];
    for (n, t) in lines.into_iter().enumerate() {
        s.text(
            640.0,
            top + 350.0 + n as f32 * 26.0,
            16.0,
            Align::Center,
            PAPER,
            t,
        );
    }
}

fn panel(s: &mut Scene, title: &str, lines: &[&str]) {
    let h = 80.0 + lines.len() as f32 * 32.0;
    let y = 220.0;
    s.rect(370.0, y, 540.0, h, INK.a(0.90));
    s.rect(370.0, y, 540.0, 4.0, FLAME);
    s.text(640.0, y + 38.0, 28.0, Align::Center, PAPER, title);
    for (i, l) in lines.iter().enumerate() {
        s.text(
            640.0,
            y + 84.0 + i as f32 * 32.0,
            19.0,
            Align::Center,
            DIM,
            *l,
        );
    }
}

fn k_of(m: &Keymap, b: Button) -> String {
    m.label(b).to_string()
}

fn help(s: &mut Scene, g: &Session, m: &Keymap) {
    let (x, y, w, h) = (180.0, 30.0, 920.0, 572.0);
    s.rect(x, y, w, h, INK.a(0.93));
    s.rect(x, y, w, 4.0, FLAME);
    s.text(640.0, y + 38.0, 30.0, Align::Center, PAPER, "온실지기 훈련");
    let k = |b| k_of(m, b);
    let jump = k(Button::Jump);
    // 스킬 이름은 지금 고른 직업의 것으로 적는다.
    let skill = |b: Button, what: &str| {
        let k = g.content.job.skills.iter().find(|k| k.button == b);
        let name = k.map_or("없음", |k| k.name.as_str());
        (k_of(m, b), format!("{name}: {what}"))
    };
    let plain = [
        (format!("{} {}", k(Button::Left), k(Button::Right)), "이동"),
        (jump.clone(), "점프, 공중에서 한 번 더: 더블 점프"),
        (format!("{} + {jump}", k(Button::Up)), "공중에서: 윗점프"),
        (format!("{} + {jump}", k(Button::Down)), "아래 점프"),
        (
            format!("{} {}", k(Button::Up), k(Button::Down)),
            "사다리와 밧줄",
        ),
        (k(Button::Teleport), "텔레포트 (위아래로도)"),
        (k(Button::Dash), "대시"),
        (k(Button::Potion), "물약"),
        (k(Button::Cleanse), "이슬병: 상태이상을 푼다"),
    ];
    let mut left: Vec<(String, String)> =
        plain.into_iter().map(|(a, b)| (a, b.to_string())).collect();
    left.extend([
        skill(Button::Attack, "기본 공격"),
        skill(Button::Strong, "센 공격"),
        skill(Button::Hold, "누르고 있기"),
        skill(Button::Flick, "모아 두고 던지기"),
        skill(Button::Plant, "세워 두기"),
        skill(Button::Shield, "한 번 막는다"),
        skill(Button::Buff, "극딜 준비"),
        skill(Button::Burst, "게이지를 쓰는 큰 기술"),
        skill(Button::Bind, "보스를 묶는다"),
        skill(Button::Phase, "잠깐 무적"),
    ]);
    let right = [
        ("F2", "도전 설정: 직업, 장비, 난이도"),
        ("F3", "전략 실험실: 어떤 전략이 좋은지"),
        ("F4", "전투 분석: 무엇에 맞고 무엇으로 때렸는지"),
        ("F5", "내 기록 다시보기"),
        ("K", "키 설정"),
        ("R / N", "같은 판 / 새로운 판"),
        ("P", "멈춤"),
        ("- / =", "느리게 / 빠르게"),
        ("1 / 2", "구간 시작 / 되돌아가기"),
        ("3", "맞으면 저절로 되돌아가기"),
        ("B / T", "규칙 봇 / 추천 시범 보기"),
        ("보다가 T", "시범을 그림자로 두고 함께 하기"),
        ("H / M", "판정 보기 / 소리 끄기"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()));
    let mut column = |x: f32, gap: f32, list: &[(String, String)]| {
        for (i, (k, d)) in list.iter().enumerate() {
            let yy = y + 78.0 + i as f32 * gap;
            s.text(x, yy, 17.0, Align::Left, FLAME, k);
            s.text(x + 118.0, yy, 16.0, Align::Left, PAPER, d);
        }
    };
    column(x + 40.0, 21.6, &left);
    column(x + 490.0, 28.0, &right);
    s.text(
        640.0,
        y + 494.0,
        16.0,
        Align::Center,
        DIM,
        "대시와 텔레포트에는 무적이 없어요. 보스가 과열되거나 묶였을 때 몰아서 공격하세요.",
    );
    s.text(
        640.0,
        y + 540.0,
        21.0,
        Align::Center,
        FLAME,
        "Enter를 누르면 시작해요",
    );
}
