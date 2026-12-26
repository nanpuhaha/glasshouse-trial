//! 변경마다 도는 빠른 검사.
use std::path::PathBuf;

use gt_core::{Content, Input, State, invariant, snapshot, step};
use gt_harness::{Replay, data, evidence, run, scenario, sight::Sight};
use proptest::prelude::*;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn content() -> Content {
    data::builtin().unwrap()
}

#[test]
fn scenarios_pass() {
    let c = data::plain().unwrap();
    let mut bad = Vec::new();
    for sc in scenario::load_all(&root().join("data/scenarios")).unwrap() {
        match scenario::run(&c, &sc) {
            Ok((r, ..)) if r.ok => {}
            Ok((r, ..)) => bad.push(format!("{}: {:?}", r.name, r.failures)),
            Err(e) => bad.push(e),
        }
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

/// 패턴을 더하면 피하는 시나리오와 맞는 시나리오도 함께 있어야 한다.
#[test]
fn every_pattern_has_dodge_and_hit_scenarios() {
    use scenario::Expect::{HitBy, NotHit, Saw};
    let all = scenario::load_all(&root().join("data/scenarios")).unwrap();
    for p in &content().boss.patterns {
        let hit = all.iter().any(|s| s.expect.contains(&HitBy(p.id.clone())));
        let dodge = all
            .iter()
            .any(|s| s.expect.contains(&Saw(p.id.clone())) && s.expect.contains(&NotHit));
        assert!(hit && dodge, "{}: 맞음 {hit}, 피함 {dodge}", p.id);
    }
}

/// 저장해 둔 기록은 모든 운영체제에서 같은 해시를 내야 한다.
#[test]
fn golden_replays_match() {
    let c = content();
    let mut n = 0;
    for f in std::fs::read_dir(root().join("data/golden")).unwrap() {
        let p = f.unwrap().path();
        if p.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let r = Replay::load(&p).unwrap();
        let v = r.verify(&c).unwrap();
        assert!(
            v.data_version_matches && v.core_version_matches,
            "{}: 버전이 다름",
            p.display()
        );
        assert!(v.ok, "{}: 처음 달라진 틱 {:?}", p.display(), v.first_diff);
        // 스냅샷은 어느 틱에서 저장해도 값 하나 빠지지 않아야 한다.
        let mut s = r.initial().unwrap();
        for i in r.iter_inputs() {
            step(&c, &mut s, i);
            assert_eq!(
                snapshot::load(&snapshot::save(&s)).unwrap(),
                s,
                "틱 {}",
                s.tick
            );
        }
        n += 1;
    }
    assert!(n >= 6, "기준 기록이 {n}개뿐");
}

/// 추천 시범은 지금 규칙에서 그대로 재현되고, AI가 이긴 전투여야 한다.
#[test]
fn showcase_is_a_win_by_the_ai() {
    let r = Replay::load(&root().join("data/showcase.json")).unwrap();
    assert_eq!(r.by, "ppo");
    assert_eq!(r.outcome, Some(gt_core::Outcome::Win));
    let v = r.verify(&content()).unwrap();
    assert!(v.ok, "처음 달라진 틱 {:?}", v.first_diff);
}

#[test]
fn same_seed_same_fight() {
    let c = content();
    for name in ["rule", "random"] {
        let go = || run::fight(&c, 42, run::make_bot(name, 42, 12).unwrap().as_mut(), name).1;
        assert_eq!(go(), go());
    }
    let other = run::fight(
        &c,
        43,
        run::make_bot("rule", 43, 12).unwrap().as_mut(),
        "rule",
    )
    .1;
    let first = run::fight(
        &c,
        42,
        run::make_bot("rule", 42, 12).unwrap().as_mut(),
        "rule",
    )
    .1;
    assert_ne!(other.final_hash, first.final_hash);
}

/// 봇은 보이는 것만 받는다. 난수나 쉬는 시간이 달라도 화면이 같으면 같은 정보여야 한다.
#[test]
fn sight_hides_rng_and_timers() {
    let c = content();
    let a = State::new(&c, 1);
    let mut b = State::new(&c, 999);
    b.boss.mode = gt_core::state::BossMode::Idle { left: 5 };
    b.boss.target_x += 1000;
    b.boss.queued = Some(1);
    assert_eq!(gt_harness::Sight::of(&c, &a), gt_harness::Sight::of(&c, &b));
}

#[test]
fn tampered_replay_points_at_first_different_tick() {
    let c = content();
    let (_, mut r) = run::fight(
        &c,
        5,
        run::make_bot("rule", 5, 12).unwrap().as_mut(),
        "rule",
    );
    let at = 300 * 8;
    r.hashes.replace_range(at..at + 8, "00000000");
    let v = r.verify(&c).unwrap();
    assert!(!v.ok);
    assert_eq!(v.first_diff, Some(301));

    let dir = tempfile::tempdir().unwrap();
    let e = evidence::write(dir.path(), "시험 실패", &c, &r, 301, "일부러 고침", None).unwrap();
    for f in [
        "replay.json",
        "content.json",
        "before.json",
        "after.json",
        "diff.json",
        "report.json",
        "repro.txt",
    ] {
        assert!(e.join(f).exists(), "{f}가 없음");
    }
    assert_eq!(Replay::load(&e.join("replay.json")).unwrap(), r);
}

#[test]
fn snapshot_of_other_version_is_refused() {
    let c = content();
    let mut b = snapshot::save(&State::new(&c, 1));
    b[0] ^= 0xff;
    assert!(snapshot::load(&b).unwrap_err().contains("버전"));
    assert!(snapshot::load(&[1]).is_err());
}

fn inputs() -> impl Strategy<Value = Vec<(u32, u32)>> {
    prop::collection::vec((0u32..1 << gt_core::Button::COUNT, 1u32..40), 1..80)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: std::env::var("GT_CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(200),
        ..ProptestConfig::default()
    })]

    /// 어떤 입력에도 불변 조건이 지켜지고, 중간에 저장했다 이어도 결과가 같다.
    #[test]
    fn any_input_keeps_invariants_and_snapshots(seed in any::<u64>(), script in inputs(), cut in 0usize..3000) {
        let c = content();
        let all: Vec<Input> = script.iter().flat_map(|(b, n)| (0..*n).map(|_| Input(*b))).collect();
        let cut = cut.min(all.len());
        let mut s = State::new(&c, seed);
        let mut resumed = None;
        for (n, i) in all.iter().enumerate() {
            if n == cut {
                resumed = Some(snapshot::load(&snapshot::save(&s)).unwrap());
            }
            step(&c, &mut s, *i);
            prop_assert_eq!(&snapshot::load(&snapshot::save(&s)).unwrap(), &s);
            if let Err(e) = invariant::check(&c, &s) {
                prop_assert!(false, "틱 {}: {}", s.tick, e);
            }
        }
        if let Some(mut r) = resumed {
            for i in &all[cut..] {
                step(&c, &mut r, *i);
            }
            prop_assert_eq!(snapshot::hash(&r), snapshot::hash(&s));
            prop_assert_eq!(r, s);
        }
    }
}

/// 어느 자리에서 시작해도, 등갓과 깜박임 없이 모든 패턴을 피할 길이 있다.
/// 두 직업을 보통 난이도와 가장 어려운 난이도에서 모두 본다.
#[test]
fn every_pattern_can_be_escaped_from_anywhere() {
    use gt_harness::{Loadout, Setup, planner};
    let book = data::book().unwrap();
    let n: u64 = std::env::var("GT_CASES").map_or(3, |v| v.parse().unwrap_or(3));
    let mut jobs = Vec::new();
    // 가장 느린 몸놀림과 기본 몸놀림 모두에서 피할 수 있어야 한다.
    for (job, level, fit) in [
        (0, 1, 0),
        (0, 3, 0),
        (1, 1, 0),
        (1, 3, 0),
        (0, 3, 2),
        (1, 3, 2),
    ] {
        let l = Loadout {
            job,
            level,
            gear: [0, 0, 0, 0, fit],
        };
        let c = std::sync::Arc::new(book.fit(&l).unwrap());
        for ph in &c.boss.phases {
            let hp = (ph.hp as i64 * c.boss.hp as i64 / 1000) as i32;
            for id in ph.weights.iter().map(|w| &w.0).chain(&ph.enter) {
                jobs.extend((0..n).map(|k| (l, c.clone(), hp, id.clone(), k)));
            }
        }
    }
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
    let bad: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..threads)
            .map(|t| {
                let mine = jobs.iter().skip(t).step_by(threads);
                sc.spawn(move || {
                    mine.filter_map(|(l, c, hp, id, k)| {
                        let k = *k;
                        let x = [60 + (k * 877 % 2880) as i32, 40, 2960]
                            [(k % 4 / 2 * (1 + k % 2)) as usize];
                        let y = [0, 62, 268, 132, 400][k as usize % 5];
                        // 보스가 처음부터 몸을 겹치고 있지는 않게 한다. 구석에 몰린 자리는 그대로 둔다.
                        let gap = 130 + (k * 211 % 400) as i32;
                        let boss_x = if k % 2 == 0 && x > gap + 60 {
                            x - gap - 45
                        } else {
                            x + gap - 45
                        }
                        .clamp(60, 2840);
                        // 보스는 등불잡이 쪽 벽까지 자리를 비워 두고 공격을 시작한다.
                        let boss_x = if x < boss_x + 45 {
                            boss_x.max(c.boss.corner)
                        } else {
                            boss_x.min(3000 - c.boss.corner - 90)
                        };
                        let mut s = Setup {
                            player_x: Some(x),
                            player_y: Some(y),
                            boss_x: Some(boss_x),
                            boss_hp: Some(*hp),
                            pattern: Some(id.clone()),
                            wait: Some(1),
                            ..Default::default()
                        }
                        .state(c, k)
                        .unwrap();
                        // 보고 움직이기까지 0.2초는 가만히 있는다.
                        for _ in 0..13 {
                            step(c, &mut s, Input::NONE);
                        }
                        planner::escape(c, &s).is_none().then(|| {
                            format!("{l:?} {id} 체력 {hp} 시드 {k} x {x} y {y} 보스 {boss_x}")
                        })
                    })
                    .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

/// 화면 밖의 보스는 방향만 알 수 있고, 화면 밖 공격은 가까이 오기 전까지 보이지 않는다.
#[test]
fn eyes_stop_at_the_edge_of_the_screen() {
    use gt_core::view;
    let c = content();
    let place = |boss_x| {
        gt_harness::Setup {
            player_x: Some(400),
            boss_x: Some(boss_x),
            pattern: Some("pots".into()),
            wait: Some(1),
            ..Default::default()
        }
        .state(&c, 1)
        .unwrap()
    };
    let (near, far, farther) = (place(700), place(2000), place(2600));
    let (n, a, b) = (
        Sight::of(&c, &near),
        Sight::of(&c, &far),
        Sight::of(&c, &farther),
    );
    assert!(n.boss_seen && !a.boss_seen && !b.boss_seen);
    assert_eq!(a.boss, b.boss, "보이지 않으면 거리를 알 수 없다");

    // 기록 속의 모든 순간에, 봇이 본 공격은 화면에 걸쳐 있거나 화면으로 들어올 공격뿐이다.
    let r = run::fight(
        &c,
        5,
        run::make_bot("rule", 5, 12).unwrap().as_mut(),
        "rule",
    )
    .1;
    let mut s = State::new(&c, 5);
    let mut hidden = 0;
    for i in r.iter_inputs() {
        step(&c, &mut s, i);
        let eye = view::window(&c, s.player.x, s.player.y);
        assert!(eye.x >= 0 && eye.right() <= gt_core::px(c.stage.width));
        assert!(
            s.player_rect(&c).overlaps(&eye),
            "등불잡이는 늘 화면 안에 있다"
        );
        hidden += s.hazards.iter().filter(|h| h.seen()).count() - Sight::of(&c, &s).hazards.len();
    }
    assert!(
        hidden > 0,
        "화면 밖 공격이 한 번도 없으면 이 시험이 아무것도 보지 못한다"
    );
}

/// 어떤 직업과 장신구에서도, 쿨타임이 돌아오자마자 쓴 바인드는 저항에 막히지 않는다.
#[test]
fn a_bind_on_cooldown_always_lands() {
    use gt_core::{Button, Event, content::Effect};
    use gt_harness::{Loadout, Setup};
    let book = data::book().unwrap();
    let charms = book.kit.as_ref().unwrap().gear[3].options.len() as u8;
    for job in 0..book.jobs.len() as u8 {
        for charm in 0..charms {
            let l = Loadout {
                job,
                gear: [0, 0, 0, charm, 2],
                level: 0,
            };
            let mut c = book.fit(&l).unwrap();
            // 끝까지 늘어난 묶임에서도 되는지 본다.
            c.rules.bind_full = 1;
            let i = c.job.skills.iter().position(|k| k.button == Button::Bind);
            let i = i.unwrap();
            let Some(Effect::Bind { ticks, stretch, .. }) = c.job.skills[i].effects.first() else {
                panic!("바인드 효과가 없음");
            };
            let longest = ticks + ticks * stretch / 1000;
            let mut s = Setup {
                player_x: Some(620),
                boss_x: Some(700),
                wait: Some(1_000_000),
                ..Default::default()
            }
            .state(&c, 1)
            .unwrap();
            let (mut landed, mut bound) = (Vec::new(), 0);
            while landed.len() < 3 && s.tick < 12_000 {
                let ready = s.player.skill_cd[i] == 0 && s.player.mp > 60;
                let press = if ready && s.tick.is_multiple_of(2) {
                    Input::of(&[Button::Bind])
                } else if s.boss.bound > 0 {
                    Input::of(&[Button::Attack])
                } else {
                    Input::NONE
                };
                for e in step(&c, &mut s, press) {
                    if let Event::Bind { ok } = e {
                        landed.push(ok);
                    }
                }
                bound += (s.boss.bound > 0 && landed.len() == 1) as i32;
            }
            assert_eq!(landed, [true; 3], "{}", book.describe(&l));
            assert!(
                (longest - 2..=longest).contains(&bound),
                "{bound} / {longest}"
            );
        }
    }
}

/// 예전 규칙의 기록은 왜 열 수 없는지 알려 준다.
#[test]
fn old_records_say_why_they_cannot_open() {
    let r = std::fs::read_to_string(root().join("data/golden/rule-0.json")).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&r).unwrap();
    v["core_version"] = 4.into();
    let e = Replay::parse(&v.to_string()).unwrap_err();
    assert!(e.contains("예전 규칙(4판)"), "{e}");
    let mut r = Replay::parse(&r).unwrap();
    r.data_version = "다름".into();
    let mut s = gt_harness::Session::open(data::book().unwrap(), r.loadout, 1).unwrap();
    assert!(s.watch(r).unwrap_err().contains("수치가 바뀌기 전"));
    assert!(s.watch.is_none(), "실패하면 하던 판이 그대로 남는다");
}
