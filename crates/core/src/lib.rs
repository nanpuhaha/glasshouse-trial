//! 전투 규칙의 유일한 자리. 정수만 쓰고, 1초는 60틱이며, 화면·시계·파일을 모른다.
#![deny(clippy::float_arithmetic)]

pub mod boss;
pub mod content;
pub mod damage;
pub mod geom;
pub mod input;
pub mod invariant;
pub mod physics;
pub mod rng;
pub mod sim;
pub mod skill;
pub mod snapshot;
pub mod state;
pub mod view;

/// 규칙이 바뀌어 옛 리플레이의 결과가 달라지면 올린다.
pub const CORE_VERSION: u32 = 7;
pub const TICKS_PER_SEC: u32 = 60;

pub use content::Content;
pub use geom::{Rect, SUB, px, vel};
pub use input::{Button, Input};
pub use sim::{Event, step};
pub use state::{Outcome, State};
