//! 사람이 한 번에 볼 수 있는 자리. 맵이 이보다 넓으면 카메라가 등불잡이를 따라다닌다.
//! 전투 결과에는 영향을 주지 않는다. 화면과 봇의 눈이 같은 식을 쓰게 하려고 여기 둔다.
use crate::{Content, Rect, content::Stage, geom::px};

pub const WIDTH: i32 = 1280;
pub const HEIGHT: i32 = 610;
/// 발이 화면 바닥에서 이만큼 올라가기 전에는 위로 따라가지 않는다. 바닥에서 뛸 때 화면이 출렁이지 않는다.
pub const LIFT: i32 = 250;

/// 발이 (x, y)에 있을 때 카메라가 멈출 자리. 맵 끝에서는 더 나가지 않는다.
pub fn window(c: &Content, x: i32, y: i32) -> Rect {
    place(&c.stage, x, y)
}

fn place(s: &Stage, x: i32, y: i32) -> Rect {
    let room = |size: i32, full: i32| px((size - full).max(0));
    // 맵이 화면보다 좁으면 가운데에 둔다.
    let left = if s.width < WIDTH {
        px(s.width - WIDTH) / 2
    } else {
        (x - px(WIDTH) / 2).clamp(0, room(s.width, WIDTH))
    };
    let low = (y - px(LIFT)).clamp(0, room(s.ceiling, HEIGHT));
    Rect::new(left, low, px(WIDTH), px(HEIGHT))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(w: i32, x: i32, y: i32) -> (i32, i32) {
        let stage = Stage {
            name: String::new(),
            width: w,
            ceiling: 1000,
            time_limit: 1,
            player_start: 0,
            boss_start: 0,
            lines: vec![],
            climbs: vec![],
        };
        let r = place(&stage, px(x), px(y));
        (r.x / px(1), r.y / px(1))
    }

    #[test]
    fn follows_in_the_middle_and_stops_at_the_edges() {
        assert_eq!(at(3000, 1500, 0), (860, 0));
        assert_eq!(at(3000, 1600, 0), (960, 0));
        assert_eq!(at(3000, 100, 0), (0, 0));
        assert_eq!(at(3000, 2990, 0), (1720, 0));
    }

    #[test]
    fn rises_only_after_leaving_the_lower_floors() {
        assert_eq!(at(3000, 1500, 200).1, 0);
        assert_eq!(at(3000, 1500, 400).1, 150);
        assert_eq!(at(3000, 1500, 940).1, 390);
    }

    #[test]
    fn small_rooms_stay_centered() {
        assert_eq!(at(1200, 0, 0), at(1200, 1200, 0));
        assert_eq!(at(1200, 600, 0).0, -40);
    }
}
