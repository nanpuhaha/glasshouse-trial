#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! 키보드와 화면만 맡는다. 전투는 gt-core의 step이 한 틱씩 진행한다.
mod overlay;
mod paint;
mod sound;

use std::{env::var_os, num::NonZeroU32, path::PathBuf};

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::{PresentMode, WindowResolution},
};
use clap::Parser;
use gt_core::{Button, Event as Hit, Input, TICKS_PER_SEC};
use gt_harness::{Keymap, Replay, Session, data, keymap, run};

/// 추천 시범. 학습이 끝나면 여기에 AI 기록이 들어간다.
const SHOWCASE: Option<&str> = None;

#[derive(Parser, Resource, Clone)]
#[command(name = "gt-play", about = "온실지기 훈련")]
struct Args {
    /// 전투의 시드
    #[arg(long)]
    seed: Option<u64>,
    /// 이 기록을 연다
    #[arg(long)]
    replay: Option<PathBuf>,
    /// 데이터 폴더. 없으면 실행 파일에 든 값을 쓴다
    #[arg(long)]
    data: Option<PathBuf>,
    /// 기록을 저장할 폴더
    #[arg(long, default_value = "replays")]
    save: PathBuf,
    /// 키 설정 파일. 없으면 사용자 설정 폴더를 쓴다
    #[arg(long)]
    keys: Option<PathBuf>,
    /// 화면 하나를 저장하고 끝낸다(자동 확인용)
    #[arg(long)]
    shot: Option<PathBuf>,
    #[arg(long, default_value_t = 0)]
    at: usize,
    /// 수직 동기화를 끈다. 입력이 조금 빨라지지만 화면이 찢어질 수 있다
    #[arg(long)]
    no_vsync: bool,
}

#[derive(Resource)]
struct Game {
    s: Session,
    /// 틱 사이에 짧게 눌렀다 뗀 버튼도 놓치지 않게 모아 둔다.
    tapped: Input,
    clock: f64,
    speed: usize,
    paused: bool,
    help: bool,
    boxes: bool,
    mute: bool,
    saved: bool,
    boss_flash: f32,
    player_flash: f32,
    note: String,
    note_left: f32,
    save: PathBuf,
    keys: Keymap,
    keys_file: PathBuf,
    setting: Option<(usize, bool)>,
    pops: Vec<Pop>,
}

/// 맞은 자리에 떠오르는 피해량
struct Pop {
    x: f32,
    y: f32,
    age: f32,
    big: bool,
    text: String,
}

const SPEEDS: [f32; 5] = [0.25, 0.5, 0.75, 1.0, 1.5];

/// 키 이름과 실제 키. 이름 목록에 있는데 여기 빠지면 시험이 알려 준다.
const CODES: [(&str, KeyCode); keymap::KEYS.len()] = {
    macro_rules! same {
        ($($k:ident)*) => { [$((stringify!($k), KeyCode::$k)),*] };
    }
    same! {
        ArrowLeft ArrowRight ArrowUp ArrowDown Space ControlLeft ControlRight ShiftLeft ShiftRight
        AltLeft AltRight Tab Comma Slash Semicolon Quote BracketLeft BracketRight Backslash
        Backquote Insert Delete Home End PageUp PageDown KeyA KeyC KeyD KeyE KeyF KeyG KeyI KeyJ
        KeyL KeyO KeyQ KeyS KeyU KeyV KeyW KeyX KeyY KeyZ Digit4 Digit5 Digit6 Digit7 Digit8 Digit9
        Digit0 Numpad0 Numpad1 Numpad2 Numpad3 Numpad4 Numpad5 Numpad6 Numpad7 Numpad8 Numpad9
        F2 F3 F4 F5 F6 F7 F8
    }
};

fn code(name: &str) -> Option<KeyCode> {
    CODES.iter().find(|c| c.0 == name).map(|c| c.1)
}

fn bindings(m: &Keymap) -> Vec<(KeyCode, Button)> {
    m.rows().filter_map(|(b, k)| Some((code(k)?, b))).collect()
}

/// 사용자별 설정 폴더. 없으면 지금 폴더를 쓴다.
fn keys_file() -> PathBuf {
    let base = if cfg!(windows) {
        var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    base.unwrap_or_default()
        .join("glasshouse-trial")
        .join("keys.json")
}

fn main() -> Result<(), String> {
    let args = Args::parse();
    let content = match &args.data {
        Some(d) => data::load(d)?,
        None => data::builtin()?,
    };
    let mut s = Session::play(content, args.seed.unwrap_or_else(fresh_seed));
    if let Some(p) = &args.replay {
        s.watch(Replay::load(p)?)?;
        s.seek(args.at)?;
    }
    let file = args.keys.clone().unwrap_or_else(keys_file);
    let (keys, trouble) = match Keymap::load(&file) {
        Ok(k) => (k, String::new()),
        Err(e) => (
            Keymap::default(),
            format!("키 설정을 읽지 못해 기본 키로 시작해요: {e}"),
        ),
    };
    let game = Game {
        keys,
        keys_file: file,
        setting: None,
        pops: Vec::new(),
        help: args.replay.is_none() && args.shot.is_none(),
        paused: args.shot.is_some(),
        s,
        tapped: Input::NONE,
        clock: 0.0,
        speed: 3,
        boxes: false,
        mute: false,
        saved: false,
        boss_flash: 0.0,
        player_flash: 0.0,
        note_left: if trouble.is_empty() { 0.0 } else { 8.0 },
        note: trouble,
        save: args.save.clone(),
    };
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "온실지기 훈련".into(),
                resolution: WindowResolution::new(1280, 720),
                present_mode: if args.no_vsync {
                    PresentMode::AutoNoVsync
                } else {
                    PresentMode::AutoVsync
                },
                // 화면에 밀려 있는 장면을 줄여 입력이 늦게 보이지 않게 한다.
                desired_maximum_frame_latency: NonZeroU32::new(1),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::BLACK))
        .insert_resource(game)
        .insert_resource(args)
        .add_systems(Startup, (paint::setup, sound::load))
        .add_systems(
            Update,
            (commands_keys, advance, paint::paint, smoke).chain(),
        )
        .run();
    Ok(())
}

fn fresh_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_millis() as u64 % 1_000_000)
}

impl Game {
    fn say(&mut self, t: impl Into<String>) {
        self.note = t.into();
        self.note_left = 2.0;
    }

    fn pop(&mut self, x: i32, y: i32, text: String, big: bool) {
        // 겹치지 않게 좌우로 조금씩 흩는다.
        let shift = (self.s.cur.tick % 5) as f32 * 14.0 - 28.0;
        self.pops.push(Pop {
            x: gt_view::sx(gt_view::to_px(x)) + shift,
            y: gt_view::sy(gt_view::to_px(y)) - 10.0,
            age: 0.0,
            big,
            text,
        });
    }

    /// 3초 넘게 한 전투를 기록으로 남긴다.
    fn keep(&mut self) {
        if self.saved
            || self.s.watch.is_some()
            || self.s.rec.len() < 3 * TICKS_PER_SEC
            || self.s.drill.is_some()
        {
            return;
        }
        self.saved = true;
        let name = format!("human-{}-{}.json", self.s.seed, fresh_seed());
        match self.s.rec.save(&self.save.join(name)) {
            Ok(()) => self.say("기록을 저장했어요"),
            Err(e) => {
                warn!("기록을 저장하지 못함: {e}");
                self.say("기록을 저장하지 못했어요");
            }
        }
    }

    fn fresh(&mut self, seed: u64) {
        self.keep();
        self.s.restart(seed);
        self.saved = false;
        self.paused = false;
        self.clock = 0.0;
    }

    fn show(&mut self, r: Replay) {
        self.keep();
        self.saved = false;
        self.paused = false;
        if let Err(e) = self.s.watch(r) {
            self.say(e);
        }
    }
}

fn commands_keys(keys: Res<ButtonInput<KeyCode>>, mut g: ResMut<Game>) {
    let hit = |k| keys.just_pressed(k);
    if g.setting.is_some() {
        change_keys(&keys, &mut g);
        return;
    }
    if hit(KeyCode::KeyK) {
        g.setting = Some((0, false));
        g.tapped = Input::NONE;
        return;
    }
    for (k, b) in bindings(&g.keys) {
        if hit(k) {
            g.tapped = g.tapped.with(b);
        }
    }
    if g.help {
        if hit(KeyCode::Enter) || hit(KeyCode::F1) || hit(KeyCode::Escape) {
            g.help = false;
            g.tapped = Input::NONE;
        }
        return;
    }
    if hit(KeyCode::F1) {
        g.help = true;
    }
    if hit(KeyCode::KeyP) || hit(KeyCode::Escape) {
        g.paused = !g.paused;
    }
    if hit(KeyCode::KeyR) {
        let seed = g.s.seed;
        g.fresh(seed);
    }
    if hit(KeyCode::KeyN) {
        g.fresh(fresh_seed());
    }
    if hit(KeyCode::KeyH) {
        g.boxes = !g.boxes;
    }
    if hit(KeyCode::KeyM) {
        g.mute = !g.mute;
        let t = if g.mute {
            "소리를 껐어요"
        } else {
            "소리를 켰어요"
        };
        g.say(t);
    }
    if hit(KeyCode::Minus) {
        g.speed = g.speed.saturating_sub(1);
    }
    if hit(KeyCode::Equal) {
        g.speed = (g.speed + 1).min(SPEEDS.len() - 1);
    }
    if hit(KeyCode::Digit1) || (hit(KeyCode::Enter) && g.s.watch.is_some()) {
        g.s.mark();
        g.paused = false;
        g.say("여기가 구간 시작이에요. 2를 누르면 돌아와요");
    }
    if hit(KeyCode::Digit2) {
        g.s.rewind();
        g.paused = false;
    }
    if hit(KeyCode::Digit3) {
        g.s.toggle_auto();
        let on = g.s.drill.as_ref().is_some_and(|d| d.auto);
        g.say(if on {
            "맞으면 저절로 되돌아가요"
        } else {
            "자동 반복을 껐어요"
        });
    }
    if hit(KeyCode::KeyB) {
        let (c, seed) = (g.s.content.clone(), g.s.seed);
        if let Ok(mut b) = run::make_bot("rule", seed, 12) {
            let r = run::fight(&c, seed, b.as_mut(), "rule").1;
            g.show(r);
        }
    }
    if hit(KeyCode::KeyT) {
        if g.s.watch.is_some() {
            g.saved = false;
            g.paused = false;
            match g.s.chase() {
                Ok(()) => g.say("푸른 그림자가 시범이에요. 함께 움직여 보세요"),
                Err(e) => g.say(e),
            }
            return;
        }
        match SHOWCASE.map(Replay::parse) {
            Some(Ok(r)) => g.show(r),
            Some(Err(e)) => g.say(e),
            None => g.say("추천 시범은 AI를 학습시킨 뒤에 들어가요"),
        }
    }
    if let Some(at) = g.s.watch.as_ref().map(|w| w.at) {
        let second = TICKS_PER_SEC as usize;
        let to = if hit(KeyCode::ArrowLeft) {
            Some(at.saturating_sub(second))
        } else if hit(KeyCode::ArrowRight) {
            Some(at + second)
        } else {
            None
        };
        if let Some(Err(e)) = to.map(|t| g.s.seek(t)) {
            g.say(e);
        }
    }
}

/// 키 설정 화면. 바꿀 때마다 파일에 저장한다.
fn change_keys(keys: &ButtonInput<KeyCode>, g: &mut Game) {
    let Some((row, waiting)) = g.setting else {
        return;
    };
    let hit = |k| keys.just_pressed(k);
    if waiting {
        if hit(KeyCode::Escape) {
            g.setting = Some((row, false));
            return;
        }
        let Some(k) = keys.get_just_pressed().next() else {
            return;
        };
        let Some((b, _)) = g.keys.rows().nth(row) else {
            return;
        };
        let name = CODES.iter().find(|c| c.1 == *k).map_or("", |c| c.0);
        match g.keys.set(b, name) {
            Ok(other) => {
                g.setting = Some((row, false));
                let mut t = format!("{}: {}", keymap::title(b), g.keys.label(b));
                if let Some(o) = other {
                    t += &format!(
                        ", {}: {}로 서로 바꿨어요",
                        keymap::title(o),
                        g.keys.label(o)
                    );
                }
                store_keys(g, t);
            }
            Err(_) => g.say("메뉴가 쓰거나 쓸 수 없는 키예요. 다른 키를 눌러 주세요"),
        }
        return;
    }
    if hit(KeyCode::Escape) || hit(KeyCode::KeyK) {
        g.setting = None;
        g.tapped = Input::NONE;
    } else if hit(KeyCode::ArrowDown) {
        g.setting = Some(((row + 1) % overlay::ROWS, false));
    } else if hit(KeyCode::ArrowUp) {
        g.setting = Some(((row + overlay::ROWS - 1) % overlay::ROWS, false));
    } else if hit(KeyCode::Enter) {
        if row + 1 == overlay::ROWS {
            g.keys = Keymap::default();
            store_keys(g, "기본 키로 되돌렸어요".into());
        } else {
            g.setting = Some((row, true));
        }
    }
}

fn store_keys(g: &mut Game, done: String) {
    match g.keys.save(&g.keys_file) {
        Ok(()) => g.say(done),
        Err(e) => {
            warn!("키 설정을 저장하지 못함: {e}");
            g.say("바꿨지만 저장하지 못했어요. 다음에 켜면 돌아가요");
        }
    }
}

fn advance(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    bank: Res<sound::Bank>,
    mut commands: Commands,
    mut g: ResMut<Game>,
) {
    let dt = time.delta_secs();
    g.boss_flash = (g.boss_flash - dt * 9.0).max(0.0);
    g.player_flash = (g.player_flash - dt * 4.0).max(0.0);
    g.note_left -= dt;
    g.pops.retain_mut(|p| {
        p.age += dt;
        p.age < 0.8
    });
    if g.note_left <= 0.0 {
        g.note.clear();
    }
    if g.help || g.setting.is_some() {
        return;
    }
    let one = 1.0 / f64::from(TICKS_PER_SEC);
    if g.paused {
        if !keys.just_pressed(KeyCode::Period) {
            return;
        }
        g.clock = one;
    } else {
        // 창을 옮기다 멈춘 시간까지 한꺼번에 따라잡지 않는다.
        g.clock += (f64::from(dt) * f64::from(SPEEDS[g.speed])).min(0.1);
    }
    let held = bindings(&g.keys)
        .into_iter()
        .filter(|(k, _)| keys.pressed(*k))
        .fold(Input::NONE, |i, (_, b)| i.with(b));
    while g.clock >= one {
        g.clock -= one;
        let input = Input(held.0 | g.tapped.0);
        g.tapped = Input::NONE;
        for e in g.s.tick(input) {
            match e {
                Hit::BossHit { damage, crits } => {
                    g.boss_flash = 1.0;
                    let r = g.s.cur.boss_rect(&g.s.content);
                    g.pop(r.center_x(), r.top(), format!("{damage}"), crits > 1);
                }
                Hit::PlayerHit { damage, .. } => {
                    g.player_flash = 1.0;
                    let r = g.s.cur.player_rect(&g.s.content);
                    g.pop(r.center_x(), r.top(), format!("-{damage}"), false);
                }
                Hit::End { .. } => g.keep(),
                _ => {}
            }
            if !g.mute
                && let Some(h) = bank.of(&g.s.content, &e)
            {
                commands.spawn((AudioPlayer::new(h.clone()), PlaybackSettings::DESPAWN));
            }
        }
    }
}

/// `--shot`: 화면이 다 준비된 뒤 한 장을 저장하고 끝낸다.
fn smoke(
    args: Res<Args>,
    mut frame: Local<u32>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(out) = &args.shot else { return };
    *frame += 1;
    if *frame == 40 {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(out.clone()));
    }
    if *frame > 60 && out.exists() || *frame > 600 {
        exit.write(if out.exists() {
            AppExit::Success
        } else {
            AppExit::error()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_name_has_a_code() {
        for (name, _) in keymap::KEYS {
            assert!(code(name).is_some(), "{name}");
        }
        assert_eq!(bindings(&Keymap::default()).len(), Button::ALL.len());
    }
}
