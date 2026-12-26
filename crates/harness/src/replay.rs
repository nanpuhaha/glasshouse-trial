use std::{fmt::Write as _, path::Path};

use gt_core::{CORE_VERSION, Content, Input, Outcome, State, snapshot, step};
use serde::{Deserialize, Serialize};

use crate::{data, kit::Loadout};

/// 전투 기록. 시작 상태와 입력만으로 같은 전투를 다시 만든다.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replay {
    pub format: u32,
    pub core_version: u32,
    pub data_version: String,
    /// 누가 했는지: human, rule, random, ppo, scenario
    pub by: String,
    pub seed: u64,
    /// 고른 직업, 장비, 난이도
    #[serde(default)]
    pub loadout: Loadout,
    /// 처음 상태의 스냅샷(16진수). 구간 연습처럼 중간에서 시작할 수도 있다.
    pub start: String,
    /// [버튼 비트, 이어진 틱 수]
    pub inputs: Vec<(u32, u32)>,
    /// 틱마다 상태 해시의 아래 32비트를 8글자씩 이어 붙인 것
    pub hashes: String,
    pub outcome: Option<Outcome>,
    pub final_hash: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Verdict {
    pub ok: bool,
    pub ticks: u32,
    pub core_version_matches: bool,
    pub data_version_matches: bool,
    /// 기록과 처음 달라진 입력 순서(1부터).
    pub first_diff: Option<u32>,
    pub final_hash: String,
    pub outcome: Option<Outcome>,
}

/// 입력을 적는 방식이 바뀌면 올린다.
const FORMAT: u32 = 3;

/// 기록의 앞부분만. 예전 기록도 어느 규칙으로 했는지는 읽을 수 있다.
#[derive(Deserialize)]
struct Head {
    format: u32,
    core_version: u32,
}

fn short(s: &State) -> u32 {
    snapshot::hash(s) as u32
}

pub fn to_hex(b: &[u8]) -> String {
    b.iter()
        .fold(String::with_capacity(b.len() * 2), |mut s, x| {
            let _ = write!(s, "{x:02x}");
            s
        })
}

pub fn from_hex(s: &str) -> Result<Vec<u8>, String> {
    if !s.is_ascii() || !s.len().is_multiple_of(2) {
        return Err("16진수가 아님".into());
    }
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

impl Replay {
    pub fn start(c: &Content, seed: u64, s: &State, by: &str) -> Self {
        Replay {
            format: FORMAT,
            core_version: CORE_VERSION,
            data_version: data::version(c),
            by: by.into(),
            seed,
            loadout: Loadout::default(),
            start: to_hex(&snapshot::save(s)),
            inputs: Vec::new(),
            hashes: String::new(),
            outcome: None,
            final_hash: String::new(),
        }
    }

    pub const fn with(mut self, l: Loadout) -> Self {
        self.loadout = l;
        self
    }

    pub fn push(&mut self, i: Input, after: &State) {
        match self.inputs.last_mut() {
            Some((bits, n)) if *bits == i.0 => *n += 1,
            _ => self.inputs.push((i.0, 1)),
        }
        let _ = write!(self.hashes, "{:08x}", short(after));
    }

    pub fn finish(&mut self, s: &State) {
        self.outcome = s.outcome;
        self.final_hash = format!("{:016x}", snapshot::hash(s));
    }

    pub fn len(&self) -> u32 {
        self.inputs.iter().map(|i| i.1).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.inputs.is_empty()
    }

    pub fn iter_inputs(&self) -> impl Iterator<Item = Input> + '_ {
        self.inputs
            .iter()
            .flat_map(|(b, n)| (0..*n).map(|_| Input(*b)))
    }

    pub fn initial(&self) -> Result<State, String> {
        snapshot::load(&from_hex(&self.start)?)
    }

    fn hash_at(&self, i: usize) -> Option<u32> {
        u32::from_str_radix(self.hashes.get(i * 8..i * 8 + 8)?, 16).ok()
    }

    /// n번째 입력까지 넣은 상태. 0이면 시작 상태.
    pub fn state_at(&self, c: &Content, n: u32) -> Result<State, String> {
        let mut s = self.initial()?;
        for i in self.iter_inputs().take(n as usize) {
            step(c, &mut s, i);
        }
        Ok(s)
    }

    pub fn verify(&self, c: &Content) -> Result<Verdict, String> {
        let mut s = self.initial()?;
        let mut first_diff = None;
        for (n, i) in self.iter_inputs().enumerate() {
            step(c, &mut s, i);
            if first_diff.is_none() && self.hash_at(n) != Some(short(&s)) {
                first_diff = Some(n as u32 + 1);
            }
        }
        let final_hash = format!("{:016x}", snapshot::hash(&s));
        let ok = first_diff.is_none() && final_hash == self.final_hash && s.outcome == self.outcome;
        Ok(Verdict {
            ok,
            ticks: self.len(),
            core_version_matches: self.core_version == CORE_VERSION,
            data_version_matches: self.data_version == data::version(c),
            first_diff,
            final_hash,
            outcome: s.outcome,
        })
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let t = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&t).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let h: Head =
            serde_json::from_str(text).map_err(|_| "온실지기 기록 파일이 아니에요".to_string())?;
        if h.format < FORMAT || h.core_version < CORE_VERSION {
            return Err(format!(
                "예전 규칙({}판)으로 한 기록이에요. 지금 규칙({CORE_VERSION}판)에서는 같은 전투가 다시 나오지 않아 볼 수 없어요",
                h.core_version
            ));
        }
        if h.format > FORMAT || h.core_version > CORE_VERSION {
            return Err("이 게임보다 새 버전에서 한 기록이에요. 새 버전에서 열어 주세요".into());
        }
        serde_json::from_str(text).map_err(|e| e.to_string())
    }

    /// 지금 데이터로 같은 전투가 다시 나오는가. 수치가 바뀌었으면 이유를 알린다.
    pub fn fits(&self, c: &Content) -> Result<(), String> {
        if self.data_version == data::version(c) {
            Ok(())
        } else {
            Err("수치가 바뀌기 전에 한 기록이라 같은 전투가 다시 나오지 않아 볼 수 없어요".into())
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        let t = serde_json::to_string(self).map_err(|e| e.to_string())?;
        std::fs::write(path, t + "\n").map_err(|e| format!("{}: {e}", path.display()))
    }
}
