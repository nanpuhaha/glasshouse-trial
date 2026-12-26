use serde::{Deserialize, Serialize};

/// 1픽셀을 3600칸으로 나눈 정수 좌표. 초당 1픽셀이 1틱에 60칸, 초당초당 1픽셀이 1칸이라 나머지가 생기지 않는다.
/// y는 위쪽이 양수, 바닥은 0.
pub const SUB: i32 = 3600;

pub const fn px(v: i32) -> i32 {
    v * SUB
}

/// 초당 픽셀을 1틱에 움직이는 칸으로.
pub const fn vel(px_per_sec: i32) -> i32 {
    px_per_sec * (SUB / 60)
}

/// 왼쪽 아래 모서리와 크기로 적는 사각형.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    /// 네 방향으로 by씩 넓힌다.
    pub const fn grow(self, by: i32) -> Self {
        Self::new(self.x - by, self.y - by, self.w + by * 2, self.h + by * 2)
    }
    pub const fn right(&self) -> i32 {
        self.x + self.w
    }
    pub const fn top(&self) -> i32 {
        self.y + self.h
    }
    pub const fn center_x(&self) -> i32 {
        self.x + self.w / 2
    }
    /// 모서리만 닿은 것은 겹친 것이 아니다.
    pub const fn overlaps(&self, o: &Rect) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.top() && o.y < self.top()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touching_edges_do_not_overlap() {
        let a = Rect::new(0, 0, 10, 10);
        assert!(!a.overlaps(&Rect::new(10, 0, 10, 10)));
        assert!(!a.overlaps(&Rect::new(0, 10, 10, 10)));
        assert!(a.overlaps(&Rect::new(9, 9, 10, 10)));
    }
}
