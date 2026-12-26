//! 목표로 삼은 움직임. 근거는 docs/움직임-수치.md에 있다.
use gt_core::{Button, Content, Event, Input, State, geom::px, step};
use gt_harness::{Setup, data};

fn with(speed: i32, jump: i32) -> Content {
    let mut c = data::plain().unwrap();
    c.stage = data::room().unwrap();
    c.spec.speed = speed * 10;
    c.spec.jump = jump * 10;
    c
}

fn at(c: &Content, x: i32) -> State {
    let s = Setup {
        player_x: Some(x),
        boss_x: Some(1000),
        prep: Some(1_000_000),
        ..Default::default()
    };
    s.state(c, 1).unwrap()
}

fn hold(c: &Content, s: &mut State, n: usize, b: &[Button]) {
    for _ in 0..n {
        step(c, s, Input::of(b));
    }
}

fn to_px(v: i32) -> f32 {
    v as f32 / px(1) as f32
}

/// 이동 속도 x에서 초당 1.25x + 25픽셀. 오르내리는 속도는 초당 x + 20픽셀
#[test]
fn walking_and_climbing_follow_the_speed_stat() {
    for (speed, walk, climb) in [
        (100, 150.0, 120.0),
        (140, 200.0, 160.0),
        (160, 225.0, 180.0),
    ] {
        let c = with(speed, 100);
        let mut s = at(&c, 420);
        hold(&c, &mut s, 30, &[Button::Right]);
        let from = s.player.x;
        hold(&c, &mut s, 30, &[Button::Right]);
        let got = to_px(s.player.x - from) * 2.0;
        assert!((got - walk).abs() < 1.0, "속도 {speed}: 걷기 {got}");

        let mut s = at(&c, 920);
        hold(&c, &mut s, 4, &[Button::Jump]);
        hold(&c, &mut s, 6, &[Button::Up]);
        assert!(s.player.climb.is_some());
        let from = s.player.y;
        hold(&c, &mut s, 12, &[Button::Up]);
        let got = to_px(s.player.y - from) * 5.0;
        assert!((got - climb).abs() < 1.0, "속도 {speed}: 사다리 {got}");
    }
}

/// 화면에서 잰 점프 높이 다섯 개와 1픽셀 안에서 맞는다.
#[test]
fn jump_heights_match_the_measured_ones() {
    for (jump, want) in [(100, 77), (105, 85), (110, 93), (115, 102), (120, 111)] {
        let c = with(100, jump);
        let mut s = at(&c, 600);
        let mut top = 0;
        hold(&c, &mut s, 1, &[Button::Jump]);
        for _ in 0..60 {
            step(&c, &mut s, Input::NONE);
            top = top.max(s.player.y);
        }
        assert!(
            (to_px(top) - want as f32).abs() <= 1.0,
            "점프력 {jump}: {top}"
        );
    }
}

/// 더블 점프로 나아가는 거리는 이동 속도와 거의 상관없다.
#[test]
fn double_jump_reach_does_not_depend_on_walking_speed() {
    let reach = |speed| {
        let c = with(speed, 100);
        let mut s = at(&c, 420);
        hold(&c, &mut s, 2, &[Button::Jump]);
        hold(&c, &mut s, 6, &[]);
        let from = s.player.x;
        hold(&c, &mut s, 2, &[Button::Right, Button::Jump]);
        while s.player.ground.is_none() {
            step(&c, &mut s, Input::of(&[Button::Right]));
        }
        to_px(s.player.x - from)
    };
    let (slow, fast) = (reach(100), reach(170));
    assert!((fast - slow).abs() < slow * 0.05, "{slow} / {fast}");
}

/// 점프를 누르고 있으면 착지할 때마다 다시 뛴다.
#[test]
fn holding_jump_keeps_jumping() {
    let c = with(100, 100);
    let mut s = at(&c, 600);
    let (mut jumps, mut was) = (0, true);
    for _ in 0..120 {
        step(&c, &mut s, Input::of(&[Button::Jump]));
        let on = s.player.ground.is_some();
        jumps += (was && !on) as i32;
        was = on;
    }
    assert!((3..=4).contains(&jumps), "{jumps}");
}

/// 줄에서 뛰면서 위를 누르고 있으면 옆 줄은 바로 잡고, 놓은 줄은 바로 잡지 않는다.
#[test]
fn the_next_rope_can_be_caught_at_once() {
    let mut c = with(100, 100);
    let rope = *c.stage.climbs.iter().find(|k| k.x == 920).unwrap();
    let mut other = rope;
    other.x = 948;
    c.stage.climbs.push(other);
    let mut s = at(&c, 920);
    hold(&c, &mut s, 4, &[Button::Jump]);
    hold(&c, &mut s, 6, &[Button::Up]);
    let first = s.player.climb;
    assert!(first.is_some());
    hold(&c, &mut s, 14, &[Button::Up, Button::Right, Button::Jump]);
    assert!(s.player.climb.is_some() && s.player.climb != first);
}

/// 위와 아래를 함께 누르면 줄을 잡지 않고 아래 점프를 할 수 있다.
#[test]
fn up_and_down_together_drop_past_a_ladder() {
    let c = with(100, 100);
    let mut s = Setup {
        player_x: Some(280),
        player_y: Some(132),
        boss_x: Some(1000),
        prep: Some(1_000_000),
        ..Default::default()
    }
    .state(&c, 1)
    .unwrap();
    hold(&c, &mut s, 3, &[Button::Up, Button::Down, Button::Jump]);
    hold(&c, &mut s, 25, &[]);
    assert!(s.player.climb.is_none());
    assert!(to_px(s.player.y) < 110.0, "{}", s.player.y);
}

/// 스탠스가 다 차면 보통 공격에는 밀리지 않고, 크게 밀리는 공격에만 밀린다.
#[test]
fn stance_stops_all_but_heavy_pushes() {
    let pushed = |id: &str, stance| {
        let mut c = with(160, 123);
        c.spec.stance = stance;
        let mut s = Setup {
            player_x: Some(620),
            boss_x: Some(800),
            pattern: Some(id.into()),
            wait: Some(1),
            ..Default::default()
        }
        .state(&c, 1)
        .unwrap();
        for _ in 0..400 {
            let hit = step(&c, &mut s, Input::NONE)
                .iter()
                .any(|e| matches!(e, Event::PlayerHit { .. }));
            if hit {
                return s.player.push != 0;
            }
        }
        panic!("{id}에 맞지 않음");
    };
    assert!(pushed("water", 0));
    assert!(!pushed("water", 1000));
    assert!(pushed("vines", 1000));
}
