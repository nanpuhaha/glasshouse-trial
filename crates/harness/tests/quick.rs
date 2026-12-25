//! 변경마다 도는 빠른 검사.
use std::path::PathBuf;

use gt_core::{Content, Input, State, invariant, snapshot, step};
use gt_harness::{Replay, data, evidence, run, scenario};
use proptest::prelude::*;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn content() -> Content {
    data::builtin().unwrap()
}

#[test]
fn scenarios_pass() {
    let c = content();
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

fn inputs() -> impl Strategy<Value = Vec<(u16, u32)>> {
    prop::collection::vec((0u16..1 << gt_core::Button::COUNT, 1u32..40), 1..80)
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
#[test]
fn every_pattern_can_be_escaped_from_anywhere() {
    use gt_harness::{Setup, planner};
    let c = content();
    let n: u64 = std::env::var("GT_CASES").map_or(6, |v| v.parse().unwrap_or(6));
    let jobs: Vec<_> = c
        .boss
        .phases
        .iter()
        .flat_map(|ph| {
            let hp = (ph.hp as i64 * c.boss.hp as i64 / 1000) as i32;
            let ids = ph
                .weights
                .iter()
                .map(|w| w.0.clone())
                .chain(ph.enter.clone());
            ids.map(move |id| (hp, id))
        })
        .collect();
    let bad: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|(hp, id)| {
                let c = &c;
                sc.spawn(move || {
                    let mut bad = Vec::new();
                    for k in 0..n {
                        let x = 60 + (k * 397 % 1080) as i32;
                        let y = [0, 62, 132][k as usize % 3];
                        let boss_x = 60 + (k * 211 % 990) as i32;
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
                        step(c, &mut s, Input::NONE);
                        // 보고 움직이기까지 0.2초는 가만히 있는다.
                        for _ in 0..12 {
                            step(c, &mut s, Input::NONE);
                        }
                        if planner::escape(c, &s).is_none() {
                            bad.push(format!("{id} 체력 {hp} 시드 {k} x {x} y {y} 보스 {boss_x}"));
                        }
                    }
                    bad
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}
