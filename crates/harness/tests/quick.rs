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
    for sc in scenario::load_all(&root().join("data/scenarios")).unwrap() {
        let (r, _) = scenario::run(&c, &sc).unwrap();
        assert!(r.ok, "{}: {:?}", r.name, r.failures);
    }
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
    b.boss.forced = Some(1);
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

fn inputs() -> impl Strategy<Value = Vec<(u8, u32)>> {
    prop::collection::vec((any::<u8>(), 1u32..40), 1..80)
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
