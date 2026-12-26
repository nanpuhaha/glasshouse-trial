#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! 키보드와 화면만 맡는다. 전투는 gt-core의 step이 한 틱씩 진행한다.
mod overlay;
mod paint;
mod sound;

use std::{
    env::var_os,
    num::NonZeroU32,
    path::PathBuf,
    sync::{Mutex, mpsc},
};

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::{PresentMode, WindowResolution},
};
use clap::Parser;
use gt_core::{Button, Event as Hit, Input, TICKS_PER_SEC};
use gt_harness::{
    Keymap, Loadout, Replay, Session, data, keymap,
    lab::{self, Human, Row},
    records::{self, Entry},
    run,
};

/// 추천 시범. 학습한 AI가 처음 보는 시드에서 이긴 기록이다.
const SHOWCASE: &str = include_str!("../../../data/showcase.json");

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
    /// 따라다니는 카메라의 왼쪽 아래. 그림에만 쓰고 전투에는 닿지 않는다.
    cam: [f32; 2],
    /// 내가 고른 도전 설정. 시범을 보면 화면의 설정이 잠깐 바뀌므로 따로 둔다.
    mine: Loadout,
    setup: Option<(usize, Loadout)>,
    /// 전투 분석 창
    review: bool,
    /// 내 기록 목록: (고른 줄, 기록들)
    records: Option<(usize, Vec<Entry>)>,
    lab: Lab,
}

/// 전략 실험실. 계산은 다른 스레드에서 하고 다 되면 받아 온다.
#[derive(Default)]
struct Lab {
    open: bool,
    row: usize,
    of: Option<Loadout>,
    rows: Vec<Row>,
    wait: Option<Mutex<mpsc::Receiver<Vec<Row>>>>,
}

/// 목록에 보이는 기록 수
const RECORDS: usize = 10;

/// 전략마다 싸우는 판 수
const LAB_FIGHTS: u64 = 24;

/// 맞은 자리에 떠오르는 피해량. 자리는 스테이지 픽셀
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
        F6 F7 F8
    }
};

fn code(name: &str) -> Option<KeyCode> {
    CODES.iter().find(|c| c.0 == name).map(|c| c.1)
}

fn bindings(m: &Keymap) -> Vec<(KeyCode, Button)> {
    m.rows().filter_map(|(b, k)| Some((code(k)?, b))).collect()
}

/// 사용자별 설정 폴더. 없으면 지금 폴더를 쓴다.
fn settings() -> PathBuf {
    let base = if cfg!(windows) {
        var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    base.unwrap_or_default().join("glasshouse-trial")
}

fn main() -> Result<(), String> {
    let args = Args::parse();
    let book = match &args.data {
        Some(d) => data::load(d)?,
        None => data::book()?,
    };
    let file = args
        .keys
        .clone()
        .unwrap_or_else(|| settings().join("keys.json"));
    let seed = args.seed.unwrap_or_else(fresh_seed);
    let mine = Loadout::load(&file.with_file_name("loadout.json"));
    // 예전 판의 설정처럼 지금 없는 번호가 있으면 기본 설정으로 연다.
    let (mine, mut s) = match Session::open(book.clone(), mine, seed) {
        Ok(s) => (mine, s),
        Err(_) => {
            let l = Loadout::default();
            (l, Session::open(book, l, seed)?)
        }
    };
    // 열 수 없는 기록이어도 창은 띄우고 이유를 알린다.
    let mut trouble = String::new();
    if let Some(p) = &args.replay
        && let Err(e) = std::fs::read_to_string(p)
            .map_err(|_| "기록 파일을 찾지 못했어요".to_string())
            .and_then(|t| Replay::parse(&t))
            .and_then(|r| s.watch(r))
            .and_then(|()| s.seek(args.at))
    {
        trouble = e;
    }
    let keys = Keymap::load(&file).unwrap_or_else(|e| {
        trouble = format!("키 설정을 읽지 못해 기본 키로 시작해요: {e}");
        Keymap::default()
    });
    let game = Game {
        keys,
        keys_file: file,
        setting: None,
        pops: Vec::new(),
        cam: gt_view::aim(&s.content, &s.prev, &s.cur, 1.0),
        mine,
        setup: None,
        review: false,
        records: None,
        lab: Lab::default(),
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
            x: gt_view::to_px(x) + shift,
            y: gt_view::to_px(y) + 10.0,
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
        self.begin();
    }

    fn begin(&mut self) {
        self.saved = false;
        self.paused = false;
        self.clock = 0.0;
        self.pops.clear();
        self.tapped = Input::NONE;
    }

    /// 고른 직업, 장비, 난이도로 새 판을 연다.
    fn challenge(&mut self, l: Loadout) {
        self.keep();
        match self.s.equip(l, fresh_seed()) {
            Ok(()) => {
                self.mine = l;
                self.begin();
            }
            Err(e) => self.say(e),
        }
    }

    /// 그리는 순간이 앞뒤 두 틱 사이의 어디쯤인가
    fn alpha(&self) -> f32 {
        if self.paused {
            1.0
        } else {
            (self.clock * f64::from(TICKS_PER_SEC)).min(1.0) as f32
        }
    }

    /// 창이 덮고 있어 전투가 멈춰 있는가
    const fn covered(&self) -> bool {
        self.help
            || self.setting.is_some()
            || self.setup.is_some()
            || self.records.is_some()
            || self.lab.open
            || self.review
    }

    /// 카메라를 목표 쪽으로 부드럽게 옮긴다. 새 판처럼 멀리 바뀌면 바로 맞춘다.
    fn follow(&mut self, dt: f32) {
        let to = gt_view::aim(&self.s.content, &self.s.prev, &self.s.cur, self.alpha());
        let far = (to[0] - self.cam[0]).hypot(to[1] - self.cam[1]) > 700.0;
        for (at, (to, rate)) in self.cam.iter_mut().zip(to.into_iter().zip([10.0, 7.0])) {
            let k = if far { 1.0 } else { 1.0 - (-dt * rate).exp() };
            *at += (to - *at) * k;
        }
    }

    /// 지금 내 설정으로 전략들을 겨루게 한다. 이미 한 설정이면 결과를 그대로 보여 준다.
    fn experiment(&mut self) {
        self.lab.open = true;
        if self.lab.of == Some(self.mine) {
            return;
        }
        let l = self.mine;
        let c = match self.s.book.fit(&l) {
            Ok(c) => c,
            Err(e) => return self.say(e),
        };
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            // 받는 쪽이 먼저 사라졌으면 버려도 되는 결과다.
            let _ = tx.send(lab::compare(&c, l, 0..LAB_FIGHTS, Human::default()));
        });
        self.lab.row = 0;
        self.lab.of = Some(l);
        self.lab.rows.clear();
        self.lab.wait = Some(Mutex::new(rx));
    }

    fn show(&mut self, r: Replay) {
        self.keep();
        self.begin();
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
    if g.setup.is_some() {
        choose(&keys, &mut g);
        return;
    }
    if g.records.is_some() {
        browse(&keys, &mut g);
        return;
    }
    if g.lab.open {
        experiments(&keys, &mut g);
        return;
    }
    if g.review {
        if hit(KeyCode::F4) || hit(KeyCode::Escape) || hit(KeyCode::Enter) {
            g.review = false;
            g.tapped = Input::NONE;
        }
        return;
    }
    if hit(KeyCode::F4) {
        g.review = true;
        g.help = false;
        return;
    }
    if hit(KeyCode::F2) {
        g.setup = Some((0, g.mine));
        g.tapped = Input::NONE;
        return;
    }
    if hit(KeyCode::F3) {
        g.tapped = Input::NONE;
        g.experiment();
        return;
    }
    if hit(KeyCode::F5) {
        g.keep();
        g.records = Some((0, records::recent(&g.s.book, &g.save, RECORDS)));
        g.tapped = Input::NONE;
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
        let l = g.mine;
        g.challenge(l);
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
            let r = run::fight(&c, seed, b.as_mut(), "rule").1.with(g.s.loadout);
            g.show(r);
        }
    }
    if hit(KeyCode::KeyT) {
        if g.s.watch.is_some() {
            g.begin();
            match g.s.chase() {
                Ok(()) => g.say("푸른 그림자가 시범이에요. 함께 움직여 보세요"),
                Err(e) => g.say(e),
            }
            return;
        }
        match Replay::parse(SHOWCASE) {
            Ok(r) => g.show(r),
            Err(e) => g.say(e),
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

/// 도전 설정 화면. 위아래로 줄을, 좌우로 값을 고른다.
fn choose(keys: &ButtonInput<KeyCode>, g: &mut Game) {
    let Some((row, mut l)) = g.setup else { return };
    let hit = |k| keys.just_pressed(k);
    let rows = overlay::SETUP_ROWS;
    if hit(KeyCode::Escape) || hit(KeyCode::F2) {
        g.setup = None;
        g.tapped = Input::NONE;
    } else if hit(KeyCode::ArrowDown) {
        g.setup = Some(((row + 1) % rows, l));
    } else if hit(KeyCode::ArrowUp) {
        g.setup = Some(((row + rows - 1) % rows, l));
    } else if hit(KeyCode::ArrowLeft) || hit(KeyCode::ArrowRight) {
        let by = if hit(KeyCode::ArrowLeft) { -1 } else { 1 };
        g.s.book.turn(&mut l, row, by);
        g.setup = Some((row, l));
    } else if hit(KeyCode::Enter) {
        g.setup = None;
        g.help = false;
        g.challenge(l);
        let file = g.keys_file.with_file_name("loadout.json");
        if let Err(e) = l.save(&file) {
            warn!("도전 설정을 저장하지 못함: {e}");
        }
    }
}

/// 내 기록 화면. 볼 수 없는 기록을 고르면 이유를 알린다.
fn browse(keys: &ButtonInput<KeyCode>, g: &mut Game) {
    let hit = |k| keys.just_pressed(k);
    let Some((row, list)) = &mut g.records else {
        return;
    };
    let n = list.len();
    if hit(KeyCode::Escape) || hit(KeyCode::F5) {
        g.records = None;
        g.tapped = Input::NONE;
    } else if n == 0 {
    } else if hit(KeyCode::ArrowDown) {
        *row = (*row + 1) % n;
    } else if hit(KeyCode::ArrowUp) {
        *row = (*row + n - 1) % n;
    } else if hit(KeyCode::Enter)
        && let Ok(r) = &list[*row].replay
    {
        let r = r.clone();
        g.records = None;
        g.help = false;
        g.show(r);
        g.say("내가 한 판이에요. ← →로 넘겨 보고, 1을 누르면 거기서 이어서 해요");
    }
}

/// 전략 실험실 화면
fn experiments(keys: &ButtonInput<KeyCode>, g: &mut Game) {
    let hit = |k| keys.just_pressed(k);
    let n = g.lab.rows.len();
    if hit(KeyCode::Escape) || hit(KeyCode::F3) {
        g.lab.open = false;
        g.tapped = Input::NONE;
    } else if n == 0 {
    } else if hit(KeyCode::ArrowDown) {
        g.lab.row = (g.lab.row + 1) % n;
    } else if hit(KeyCode::ArrowUp) {
        g.lab.row = (g.lab.row + n - 1) % n;
    } else if hit(KeyCode::Enter)
        && let Some(r) = g.lab.rows.get(g.lab.row)
        && let Some(best) = r.best.clone()
    {
        let name = r.name;
        g.lab.open = false;
        g.help = false;
        g.show(best);
        g.say(format!(
            "{name} 전략에서 가장 잘한 판이에요. T를 누르면 함께 해요"
        ));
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
    let done = g
        .lab
        .wait
        .as_ref()
        .and_then(|w| w.lock().ok()?.try_recv().ok());
    if let Some(rows) = done {
        g.lab.rows = rows;
        g.lab.wait = None;
    }
    if !g.covered() {
        play(&time, &keys, &bank, &mut commands, &mut g);
    }
    g.follow(dt);
}

/// 지난 시간만큼 전투를 진행한다.
fn play(
    time: &Time,
    keys: &ButtonInput<KeyCode>,
    bank: &sound::Bank,
    commands: &mut Commands,
    g: &mut Game,
) {
    let dt = time.delta_secs();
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
                Hit::BossHit { damage, crits, .. } => {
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
                Hit::Bind { ok: false } => {
                    let r = g.s.cur.boss_rect(&g.s.content);
                    g.pop(r.center_x(), r.top(), "묶기 저항".into(), false);
                }
                Hit::Touch { damage } => {
                    g.player_flash = 1.0;
                    let r = g.s.cur.player_rect(&g.s.content);
                    g.pop(r.center_x(), r.top(), format!("-{damage} 부딪힘"), false);
                }
                Hit::Cleanse => {
                    let r = g.s.cur.player_rect(&g.s.content);
                    g.pop(r.center_x(), r.top(), "맑아짐".into(), false);
                }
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
