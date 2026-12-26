use serde::{Deserialize, Serialize};

/// 사람, 봇, 학습 환경이 함께 쓰는 유일한 입력 목록.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Button {
    Left,
    Right,
    Up,
    Down,
    Jump,
    Dash,
    Teleport,
    Attack,
    Strong,
    Shield,
    Buff,
    Burst,
    Bind,
    Phase,
    Potion,
    /// 상태이상을 푼다
    Cleanse,
    /// 누르고 있는 동안 이어지는 스킬
    Hold,
    /// 모아 두었다 짧게 쓰는 스킬
    Flick,
    /// 바닥에 세워 두는 스킬
    Plant,
}

impl Button {
    pub const COUNT: usize = 19;
    pub const ALL: [Button; Button::COUNT] = [
        Button::Left,
        Button::Right,
        Button::Up,
        Button::Down,
        Button::Jump,
        Button::Dash,
        Button::Teleport,
        Button::Attack,
        Button::Strong,
        Button::Shield,
        Button::Buff,
        Button::Burst,
        Button::Bind,
        Button::Phase,
        Button::Potion,
        Button::Cleanse,
        Button::Hold,
        Button::Flick,
        Button::Plant,
    ];

    /// 새 입력을 더하면 여기서 컴파일 오류가 난다.
    pub const fn name(self) -> &'static str {
        match self {
            Button::Left => "left",
            Button::Right => "right",
            Button::Up => "up",
            Button::Down => "down",
            Button::Jump => "jump",
            Button::Dash => "dash",
            Button::Teleport => "teleport",
            Button::Attack => "attack",
            Button::Strong => "strong",
            Button::Shield => "shield",
            Button::Buff => "buff",
            Button::Burst => "burst",
            Button::Bind => "bind",
            Button::Phase => "phase",
            Button::Potion => "potion",
            Button::Cleanse => "cleanse",
            Button::Hold => "hold",
            Button::Flick => "flick",
            Button::Plant => "plant",
        }
    }

    pub fn from_name(s: &str) -> Option<Button> {
        Button::ALL.into_iter().find(|b| b.name() == s)
    }

    const fn bit(self) -> u32 {
        1 << self as u8
    }
}

/// 한 틱에 눌려 있는 버튼. 누른 순간은 직전 틱과 비교해 코어가 정한다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Input(pub u32);

impl Input {
    pub const NONE: Input = Input(0);

    pub fn of(buttons: &[Button]) -> Self {
        buttons.iter().fold(Self::NONE, |i, b| i.with(*b))
    }
    pub const fn with(self, b: Button) -> Self {
        Input(self.0 | b.bit())
    }
    pub const fn without(self, b: Button) -> Self {
        Input(self.0 & !b.bit())
    }
    pub const fn has(self, b: Button) -> bool {
        self.0 & b.bit() != 0
    }
    /// 양쪽을 함께 누르면 제자리에 선다.
    pub const fn dir(self) -> i32 {
        self.has(Button::Right) as i32 - self.has(Button::Left) as i32
    }
    pub const fn updown(self) -> i32 {
        self.has(Button::Up) as i32 - self.has(Button::Down) as i32
    }
    /// 좌우를 바꾼 입력
    pub const fn mirrored(self) -> Self {
        let both = Button::Left.bit() | Button::Right.bit();
        let l = if self.has(Button::Right) {
            Button::Left.bit()
        } else {
            0
        };
        let r = if self.has(Button::Left) {
            Button::Right.bit()
        } else {
            0
        };
        Input(self.0 & !both | l | r)
    }
    /// "right+jump" 형식. 빈 글자나 "none"은 아무것도 누르지 않음.
    pub fn parse(s: &str) -> Result<Self, String> {
        let s = s.trim();
        if s.is_empty() || s == "none" {
            return Ok(Self::NONE);
        }
        s.split('+').try_fold(Self::NONE, |i, n| {
            Button::from_name(n.trim())
                .map(|b| i.with(b))
                .ok_or_else(|| format!("모르는 입력: {n}"))
        })
    }
    pub fn label(self) -> String {
        let names: Vec<_> = Button::ALL
            .into_iter()
            .filter(|b| self.has(*b))
            .map(Button::name)
            .collect();
        if names.is_empty() {
            "none".into()
        } else {
            names.join("+")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_round_trips_for_every_input() {
        // 하나씩, 둘씩 모두 본다. 전부 켠 것도 한 번 본다.
        let one = |i: usize| 1u32 << i;
        let n = Button::COUNT;
        let pairs = (0..n).flat_map(|a| (a..n).map(move |b| one(a) | one(b)));
        for bits in pairs.chain([0, one(n) - 1]) {
            assert_eq!(Input::parse(&Input(bits).label()), Ok(Input(bits)));
        }
        assert!(Input::parse("fly").is_err());
    }
}
