//! 게임 위에 겹치는 안내, 입력 표시, 결과.
use gt_core::{Button, Input, Outcome, TICKS_PER_SEC};
use gt_harness::{Keymap, Session, keymap};
use gt_view::{Align, Color, FLOOR, Scene};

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
    pub note: &'a str,
}

pub fn draw(s: &mut Scene, g: &Session, l: &Look) {
    pressed(s, g.last_input);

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
        (None, None) => format!("직접 하기  시드 {}", g.seed),
    };
    s.text(60.0, 92.0, 18.0, Align::Left, FLAME, mode);
    if (l.speed - 1.0).abs() > 0.01 {
        s.text(
            1220.0,
            92.0,
            18.0,
            Align::Right,
            FLAME,
            format!("속도 {:.0}%", l.speed * 100.0),
        );
    }
    if !l.note.is_empty() && l.setting.is_none() {
        s.text(640.0, 130.0, 19.0, Align::Center, PAPER, l.note);
    }

    if let Some((row, waiting)) = l.setting {
        setting(s, l.keys, row, waiting, l.note);
    } else if l.help {
        help(s, l.keys);
    } else if g.watch.as_ref().is_some_and(|w| w.done()) {
        panel(
            s,
            "시범이 끝났어요",
            &[
                "Enter: 이 순간부터 직접 하기",
                "R: 처음부터 직접 하기",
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
        panel(
            s,
            title,
            &[
                &sum,
                "R: 같은 판 다시    N: 새로운 판",
                "B: 같은 판을 규칙 봇이 하는 것 보기",
            ],
        );
    } else if l.paused {
        panel(
            s,
            "멈춤",
            &[
                "P: 이어 하기    마침표: 한 틱씩",
                "1: 여기를 구간 시작으로",
                "F1: 조작 방법",
            ],
        );
    }
}

fn secs(t: usize) -> f32 {
    t as f32 / TICKS_PER_SEC as f32
}

fn pressed(s: &mut Scene, i: Input) {
    let (mut x, y) = (846.0, FLOOR + 32.0);
    for (b, name, w) in [
        (Button::Left, "←", 30.0),
        (Button::Down, "↓", 30.0),
        (Button::Right, "→", 30.0),
        (Button::Attack, "공격", 44.0),
        (Button::Strong, "강", 30.0),
        (Button::Jump, "점프", 44.0),
        (Button::Dash, "대시", 44.0),
        (Button::Teleport, "텔포", 44.0),
        (Button::Shield, "막", 30.0),
    ] {
        let on = i.has(b);
        s.rect(x, y + 7.0, w, 30.0, if on { FLAME } else { INK });
        s.text(
            x + w / 2.0,
            y + 22.0,
            15.0,
            Align::Center,
            if on { INK } else { DIM },
            name,
        );
        x += w + 4.0;
    }
}

/// 키 설정의 줄 수. 마지막 줄은 기본값으로 되돌리기다.
pub const ROWS: usize = Button::ALL.len() + 1;

fn setting(s: &mut Scene, m: &Keymap, row: usize, waiting: bool, note: &str) {
    let (x, y, w, h) = (390.0, 78.0, 500.0, 500.0);
    s.rect(x, y, w, h, INK.a(0.95));
    s.rect(x, y, w, 4.0, FLAME);
    s.text(640.0, y + 34.0, 26.0, Align::Center, PAPER, "키 설정");
    let line = |i: usize| y + 78.0 + i as f32 * 36.0;
    s.rect(x + 24.0, line(row) - 16.0, w - 48.0, 32.0, FLAME.a(0.22));
    for (i, (b, _)) in m.rows().enumerate() {
        s.text(
            x + 44.0,
            line(i),
            19.0,
            Align::Left,
            PAPER,
            keymap::title(b),
        );
        let (t, c) = if waiting && i == row {
            ("새 키를 누르세요", PAPER)
        } else {
            (m.label(b), FLAME)
        };
        s.text(x + w - 44.0, line(i), 19.0, Align::Right, c, t);
    }
    s.text(
        640.0,
        line(ROWS - 1),
        19.0,
        Align::Center,
        PAPER,
        "기본값으로 되돌리기",
    );
    s.text(640.0, y + h - 62.0, 17.0, Align::Center, PAPER, note);
    let tip = if waiting {
        "Esc: 그만두기"
    } else {
        "↑ ↓ 고르기    Enter 바꾸기    Esc 닫기"
    };
    s.text(640.0, y + h - 32.0, 17.0, Align::Center, DIM, tip);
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

fn help(s: &mut Scene, m: &Keymap) {
    let (x, y, w, h) = (220.0, 82.0, 840.0, 500.0);
    s.rect(x, y, w, h, INK.a(0.93));
    s.rect(x, y, w, 4.0, FLAME);
    s.text(640.0, y + 38.0, 30.0, Align::Center, PAPER, "온실지기 훈련");
    let k = |b| m.label(b).to_string();
    let left = [
        (format!("{} {}", k(Button::Left), k(Button::Right)), "이동"),
        (k(Button::Jump), "점프 (길게 누르면 높이)"),
        (
            format!("{} + {}", k(Button::Down), k(Button::Jump)),
            "발판에서 내려오기",
        ),
        (k(Button::Attack), "기본 공격"),
        (k(Button::Strong), "강한 공격"),
        (k(Button::Dash), "대시"),
        (k(Button::Teleport), "텔레포트"),
        (k(Button::Shield), "보호막 (한 번 막음)"),
    ];
    let right = [
        ("K", "키 설정"),
        ("R / N", "같은 판 / 새로운 판"),
        ("P", "멈춤"),
        ("- / =", "느리게 / 빠르게"),
        ("1 / 2", "구간 시작 / 되돌아가기"),
        ("3", "맞으면 저절로 되돌아가기"),
        ("B / T", "규칙 봇 / 추천 시범 보기"),
        ("H / M", "판정 보기 / 소리 끄기"),
    ]
    .map(|(a, b)| (a.to_string(), b));
    for (col, list) in [(x + 40.0, left), (x + 460.0, right)] {
        for (i, (k, d)) in list.into_iter().enumerate() {
            let yy = y + 92.0 + i as f32 * 36.0;
            s.text(col, yy, 19.0, Align::Left, FLAME, k);
            s.text(col + 130.0, yy, 18.0, Align::Left, PAPER, d);
        }
    }
    s.text(
        640.0,
        y + 400.0,
        18.0,
        Align::Center,
        DIM,
        "대시와 텔레포트에는 무적이 없어요. 보스가 김을 뿜으며 과열되면 몰아서 공격하세요.",
    );
    s.text(
        640.0,
        y + 452.0,
        21.0,
        Align::Center,
        FLAME,
        "Enter를 누르면 시작해요",
    );
}
