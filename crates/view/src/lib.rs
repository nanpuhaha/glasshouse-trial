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
/// 카메라가 맨 아래에 있을 때 바닥이 그려지는 높이. 이 아래는 HUD 자리다.
pub const FLOOR: f32 = 610.0;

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
    /// 카메라의 왼쪽 아래(스테이지 픽셀). 없으면 등불잡이에게 바로 맞춘다.
    pub camera: Option<[f32; 2]>,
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
                "C", "V", "X", "Z", "G",
            ]
            .map(String::from),
            camera: None,
        }
    }
}

pub fn sx(x: f32) -> f32 {
    x
}
pub fn sy(y: f32) -> f32 {
    FLOOR - y
}
pub fn to_px(v: i32) -> f32 {
    v as f32 / SUB as f32
}

/// 카메라가 가야 할 자리. 전투 규칙의 `view::window`와 같은 식이다.
pub fn aim(c: &Content, prev: &State, cur: &State, alpha: f32) -> [f32; 2] {
    let (a, b) = (&prev.player, &cur.player);
    let mix = |a: i32, b: i32| a + ((b - a) as f32 * alpha) as i32;
    let r = gt_core::view::window(c, mix(a.x, b.x), mix(a.y, b.y));
    [to_px(r.x), to_px(r.y)]
}

/// 스테이지 좌표로 그린 도형을 카메라만큼 옮기고, 화면에 걸치지 않는 것은 버린다.
fn pan(s: &mut Scene, from: usize, cam: [f32; 2]) {
    let (dx, dy) = (-cam[0], cam[1]);
    let moved = s.shapes.split_off(from).into_iter().filter_map(|mut k| {
        let shift = |p: &mut [f32; 2]| {
            p[0] += dx;
            p[1] += dy;
        };
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        let mut grow = |p: [f32; 2], r: f32| {
            for i in 0..2 {
                lo[i] = lo[i].min(p[i] - r);
                hi[i] = hi[i].max(p[i] + r);
            }
        };
        match &mut k {
            Shape::Poly(p, _) => p.iter_mut().for_each(|p| {
                shift(p);
                grow(*p, 0.0);
            }),
            Shape::Circle(p, r, _) => {
                shift(p);
                grow(*p, *r);
            }
            Shape::Line(a, b, w, _) => {
                shift(a);
                shift(b);
                grow(*a, *w);
                grow(*b, *w);
            }
            Shape::Text { at, .. } => {
                shift(at);
                grow(*at, 80.0);
            }
        }
        (lo[0] < WIDTH && hi[0] > 0.0 && lo[1] < HEIGHT && hi[1] > 0.0).then_some(k)
    });
    let kept: Vec<_> = moved.collect();
    s.shapes.extend(kept);
}

/// prev에서 cur로 alpha만큼 간 순간을 그린다. 상태는 바꾸지 않는다.
pub fn draw(c: &Content, prev: &State, cur: &State, alpha: f32, o: &Options) -> Scene {
    let mut s = Scene::default();
    let cam = o.camera.unwrap_or_else(|| aim(c, prev, cur, alpha));
    if o.background {
        art::background(&mut s, cam);
    }
    let world = s.shapes.len();
    art::stage(&mut s, c);
    art::telegraphs(&mut s, c, cur, alpha);
    art::covers(&mut s, c, cur);
    art::placed(&mut s, c, cur);
    art::boss(&mut s, c, prev, cur, alpha, o.boss_flash);
    art::hazards(&mut s, c, cur, alpha);
    art::player(&mut s, c, prev, cur, alpha, o.player_flash);
    if o.boxes {
        hud::boxes(&mut s, c, cur, cam);
    }
    pan(&mut s, world, cam);
    art::dark(&mut s, c, cur, cam);
    if o.ui {
        hud::markers(&mut s, c, cur, cam);
        hud::hud(&mut s, c, cur, &o.keys);
        hud::map(&mut s, c, cur, cam);
    }
    s
}

/// 시범의 그림자. 등불잡이만 옅고 푸르게 겹쳐 그린다.
pub fn ghost(s: &mut Scene, c: &Content, prev: &State, cur: &State, alpha: f32, cam: [f32; 2]) {
    let from = s.shapes.len();
    art::player(s, c, prev, cur, alpha, 0.0);
    pan(s, from, cam);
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
