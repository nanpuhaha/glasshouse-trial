//! 상태를 도형 목록으로 바꾼다. 게임 화면과 `shot` 명령이 같은 목록을 그린다.
mod art;
mod hud;
#[cfg(feature = "raster")]
pub mod raster;
pub mod shape;

use gt_core::{Button, Content, State, geom::SUB};
pub use shape::{Align, Color, Scene, Shape};

pub const WIDTH: f32 = 1280.0;
pub const HEIGHT: f32 = 720.0;
/// 바닥이 그려지는 높이와 스테이지 왼쪽 끝.
pub const FLOOR: f32 = 610.0;
pub const LEFT: f32 = 40.0;

/// 그릴 것을 고른다. 화면 비교에서 배경이나 UI를 빼고 볼 수 있다.
#[derive(Clone, Debug)]
pub struct Options {
    pub background: bool,
    pub ui: bool,
    pub boxes: bool,
    /// 방금 맞은 쪽을 밝게 그린다(0~1).
    pub boss_flash: f32,
    pub player_flash: f32,
    /// 스킬 칸에 적을 키 이름. 버튼 순서대로
    pub keys: [String; Button::COUNT],
}

impl Default for Options {
    fn default() -> Self {
        Options {
            background: true,
            ui: true,
            boxes: false,
            boss_flash: 0.0,
            player_flash: 0.0,
            keys: [
                "←", "→", "↑", "↓", "Space", "F", "D", "A", "E", "Ctrl", "W", "Q", "S", "Shift",
                "C",
            ]
            .map(String::from),
        }
    }
}

pub fn sx(x: f32) -> f32 {
    LEFT + x
}
pub fn sy(y: f32) -> f32 {
    FLOOR - y
}
pub fn to_px(v: i32) -> f32 {
    v as f32 / SUB as f32
}

/// prev에서 cur로 alpha만큼 간 순간을 그린다. 상태는 바꾸지 않는다.
pub fn draw(c: &Content, prev: &State, cur: &State, alpha: f32, o: &Options) -> Scene {
    let mut s = Scene::default();
    if o.background {
        art::background(&mut s);
    }
    art::stage(&mut s, c);
    art::telegraphs(&mut s, c, cur, alpha);
    art::covers(&mut s, c, cur);
    art::boss(&mut s, c, prev, cur, alpha, o.boss_flash);
    art::hazards(&mut s, c, cur, alpha);
    art::player(&mut s, c, prev, cur, alpha, o.player_flash);
    art::dark(&mut s, c, cur);
    if o.boxes {
        hud::boxes(&mut s, c, cur);
    }
    if o.ui {
        hud::hud(&mut s, c, cur, &o.keys);
    }
    s
}

/// 시범의 그림자. 등불잡이만 옅고 푸르게 겹쳐 그린다.
pub fn ghost(s: &mut Scene, c: &Content, prev: &State, cur: &State, alpha: f32) {
    let from = s.shapes.len();
    art::player(s, c, prev, cur, alpha, 0.0);
    let blue = Color::hex(0x7a_c8_ff);
    for shape in &mut s.shapes[from..] {
        let (Shape::Poly(_, k)
        | Shape::Circle(_, _, k)
        | Shape::Line(_, _, _, k)
        | Shape::Text { color: k, .. }) = shape;
        let a = k.0[3];
        *k = k.mix(blue, 0.65).a(a * 0.42);
    }
}
