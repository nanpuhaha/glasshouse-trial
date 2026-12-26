//! 어느 키가 어느 동작인지. 키는 이름으로만 다루고, 실제 키보드와 잇는 일은 화면이 한다.
use std::{collections::BTreeMap, path::Path};

use gt_core::Button;

/// (파일에 적는 이름, 화면에 보이는 이름)
pub const KEYS: [(&str, &str); 64] = [
    ("ArrowLeft", "←"),
    ("ArrowRight", "→"),
    ("ArrowUp", "↑"),
    ("ArrowDown", "↓"),
    ("Space", "Space"),
    ("ControlLeft", "Ctrl"),
    ("ControlRight", "오른쪽 Ctrl"),
    ("ShiftLeft", "Shift"),
    ("ShiftRight", "오른쪽 Shift"),
    ("AltLeft", "Alt"),
    ("AltRight", "오른쪽 Alt"),
    ("Tab", "Tab"),
    ("Comma", ","),
    ("Slash", "/"),
    ("Semicolon", ";"),
    ("Quote", "'"),
    ("BracketLeft", "["),
    ("BracketRight", "]"),
    ("Backslash", "\\"),
    ("Backquote", "`"),
    ("Insert", "Insert"),
    ("Delete", "Delete"),
    ("Home", "Home"),
    ("End", "End"),
    ("PageUp", "PageUp"),
    ("PageDown", "PageDown"),
    ("KeyA", "A"),
    ("KeyC", "C"),
    ("KeyD", "D"),
    ("KeyE", "E"),
    ("KeyF", "F"),
    ("KeyG", "G"),
    ("KeyI", "I"),
    ("KeyJ", "J"),
    ("KeyL", "L"),
    ("KeyO", "O"),
    ("KeyQ", "Q"),
    ("KeyS", "S"),
    ("KeyU", "U"),
    ("KeyV", "V"),
    ("KeyW", "W"),
    ("KeyX", "X"),
    ("KeyY", "Y"),
    ("KeyZ", "Z"),
    ("Digit4", "4"),
    ("Digit5", "5"),
    ("Digit6", "6"),
    ("Digit7", "7"),
    ("Digit8", "8"),
    ("Digit9", "9"),
    ("Digit0", "0"),
    ("Numpad0", "숫자판 0"),
    ("Numpad1", "숫자판 1"),
    ("Numpad2", "숫자판 2"),
    ("Numpad3", "숫자판 3"),
    ("Numpad4", "숫자판 4"),
    ("Numpad5", "숫자판 5"),
    ("Numpad6", "숫자판 6"),
    ("Numpad7", "숫자판 7"),
    ("Numpad8", "숫자판 8"),
    ("Numpad9", "숫자판 9"),
    ("F6", "F6"),
    ("F7", "F7"),
    ("F8", "F8"),
];

const DEFAULT: [(Button, &str); Button::COUNT] = [
    (Button::Left, "ArrowLeft"),
    (Button::Right, "ArrowRight"),
    (Button::Up, "ArrowUp"),
    (Button::Down, "ArrowDown"),
    (Button::Jump, "Space"),
    (Button::Dash, "KeyF"),
    (Button::Teleport, "KeyD"),
    (Button::Attack, "KeyA"),
    (Button::Strong, "KeyE"),
    (Button::Shield, "ControlLeft"),
    (Button::Buff, "KeyW"),
    (Button::Burst, "KeyQ"),
    (Button::Bind, "KeyS"),
    (Button::Phase, "ShiftLeft"),
    (Button::Potion, "KeyC"),
    (Button::Cleanse, "KeyV"),
    (Button::Hold, "KeyX"),
    (Button::Flick, "KeyZ"),
    (Button::Plant, "KeyG"),
];

pub const fn title(b: Button) -> &'static str {
    match b {
        Button::Left => "왼쪽",
        Button::Right => "오른쪽",
        Button::Up => "위",
        Button::Down => "아래",
        Button::Jump => "점프",
        Button::Dash => "대시",
        Button::Attack => "기본 공격",
        Button::Strong => "강한 공격",
        Button::Shield => "보호막",
        Button::Teleport => "텔레포트",
        Button::Buff => "극딜 준비",
        Button::Burst => "극딜기",
        Button::Bind => "바인드",
        Button::Phase => "무적기",
        Button::Potion => "물약",
        Button::Cleanse => "이슬병",
        Button::Hold => "누르고 있는 스킬",
        Button::Flick => "모아 쓰는 스킬",
        Button::Plant => "세워 두는 스킬",
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keymap(Vec<(Button, &'static str)>);

impl Default for Keymap {
    fn default() -> Self {
        Keymap(DEFAULT.to_vec())
    }
}

fn known(key: &str) -> Option<&'static str> {
    KEYS.iter().find(|k| k.0 == key).map(|k| k.0)
}

impl Keymap {
    pub fn rows(&self) -> impl Iterator<Item = (Button, &'static str)> + '_ {
        self.0.iter().copied()
    }

    pub fn key(&self, b: Button) -> &'static str {
        self.0.iter().find(|r| r.0 == b).map_or("", |r| r.1)
    }

    pub fn label(&self, b: Button) -> &'static str {
        let k = self.key(b);
        KEYS.iter().find(|r| r.0 == k).map_or("", |r| r.1)
    }

    /// 다른 동작이 쓰던 키면 서로 바꾼다. 바뀐 상대를 돌려준다.
    pub fn set(&mut self, b: Button, key: &str) -> Result<Option<Button>, String> {
        let key = known(key).ok_or("이 키는 쓸 수 없어요")?;
        let old = self.key(b);
        let mut swapped = None;
        for r in &mut self.0 {
            if r.0 == b {
                r.1 = key;
            } else if r.1 == key {
                r.1 = old;
                swapped = Some(r.0);
            }
        }
        Ok(swapped)
    }

    pub fn to_json(&self) -> String {
        let m: BTreeMap<_, _> = self.0.iter().map(|(b, k)| (b.name(), *k)).collect();
        serde_json::to_string_pretty(&m).unwrap_or_default() + "\n"
    }

    /// 적히지 않은 동작은 기본 키를 쓴다. 겹치거나 모르는 이름이면 오류로 알린다.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let m: BTreeMap<String, String> = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mut out = Self::default();
        for (b, k) in &m {
            let b = Button::from_name(b).ok_or_else(|| format!("모르는 동작: {b}"))?;
            let k = known(k).ok_or_else(|| format!("모르는 키: {k}"))?;
            if let Some(r) = out.0.iter_mut().find(|r| r.0 == b) {
                r.1 = k;
            }
        }
        let mut keys: Vec<_> = out.0.iter().map(|r| r.1).collect();
        keys.sort_unstable();
        keys.dedup();
        if keys.len() != out.0.len() {
            return Err("한 키가 두 동작에 쓰임".into());
        }
        Ok(out)
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(t) => Self::from_json(&t),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::write(path, self.to_json()).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_cover_every_button_once() {
        let m = Keymap::default();
        for b in Button::ALL {
            assert_eq!(m.rows().filter(|r| r.0 == b).count(), 1, "{}", b.name());
            assert!(!m.label(b).is_empty());
        }
        assert_eq!(Keymap::from_json(&m.to_json()), Ok(m));
    }

    #[test]
    fn taking_a_used_key_swaps() {
        let mut m = Keymap::default();
        assert_eq!(m.set(Button::Dash, "Space"), Ok(Some(Button::Jump)));
        assert_eq!(
            (m.key(Button::Dash), m.key(Button::Jump)),
            ("Space", "KeyF")
        );
        assert_eq!(m.set(Button::Dash, "KeyY"), Ok(None));
        assert!(m.set(Button::Dash, "KeyR").is_err(), "메뉴가 쓰는 키");
        assert_eq!(
            m.set(Button::Dash, "KeyY"),
            Ok(None),
            "같은 키를 다시 골라도 그대로"
        );
        assert_eq!(Keymap::from_json(&m.to_json()), Ok(m));
    }

    #[test]
    fn broken_files_are_reported() {
        assert!(
            Keymap::from_json(r#"{"jump":"KeyA"}"#)
                .unwrap_err()
                .contains("두 동작")
        );
        assert!(Keymap::from_json(r#"{"fly":"KeyA"}"#).is_err());
        assert!(Keymap::from_json("망가짐").is_err());
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("새 폴더/keys.json");
        assert_eq!(Keymap::load(&p), Ok(Keymap::default()));
        let mut m = Keymap::default();
        m.set(Button::Shield, "KeyS").unwrap();
        m.save(&p).unwrap();
        assert_eq!(Keymap::load(&p), Ok(m));
    }
}
