//! 저장해 둔 내 기록 목록. 볼 수 없는 기록도 이유와 함께 보여 준다.
use std::{path::Path, time::SystemTime};

use gt_core::{Outcome, TICKS_PER_SEC};

use crate::{Book, Replay};

pub struct Entry {
    /// 언제 했는가
    pub when: String,
    /// 직업과 난이도, 볼 수 없으면 파일 이름
    pub title: String,
    pub result: String,
    /// 볼 수 있는 기록이거나, 볼 수 없는 이유
    pub replay: Result<Replay, String>,
}

/// 폴더에서 새로 한 순서로 most개까지 읽는다.
pub fn recent(book: &Book, dir: &Path, most: usize) -> Vec<Entry> {
    let Ok(files) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<_> = files
        .flatten()
        .map(|f| f.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p)))
        .collect();
    files.sort_by(|a, b| b.cmp(a));
    let now = SystemTime::now();
    files
        .into_iter()
        .take(most)
        .map(|(t, p)| {
            let age = now.duration_since(t).map_or(0, |d| d.as_secs());
            entry(book, &p, ago(age))
        })
        .collect()
}

fn entry(book: &Book, path: &Path, when: String) -> Entry {
    let replay = std::fs::read_to_string(path)
        .map_err(|_| "파일을 읽지 못했어요".to_string())
        .and_then(|t| Replay::parse(&t))
        .and_then(|r| {
            r.fits(&book.fit(&r.loadout)?)?;
            Ok(r)
        });
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let (title, result) = match &replay {
        Ok(r) => {
            let end = match r.outcome {
                Some(Outcome::Win) => "이김",
                Some(Outcome::Dead) => "쓰러짐",
                Some(Outcome::Timeout) => "시간 다 됨",
                None => "도중에 멈춤",
            };
            let sec = r.len() as f32 / TICKS_PER_SEC as f32;
            (book.describe(&r.loadout), format!("{end}  {sec:.1}초"))
        }
        Err(_) => (name.into_owned(), "볼 수 없음".into()),
    };
    Entry {
        when,
        title,
        result,
        replay,
    }
}

fn ago(sec: u64) -> String {
    match sec {
        0..60 => "방금".into(),
        60..3600 => format!("{}분 전", sec / 60),
        3600..86400 => format!("{}시간 전", sec / 3600),
        _ => format!("{}일 전", sec / 86400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{data, run};

    #[test]
    fn old_records_stay_in_the_list_with_a_reason() {
        let book = data::book().unwrap();
        let c = data::builtin().unwrap();
        let d = tempfile::tempdir().unwrap();
        assert!(recent(&book, &d.path().join("없음"), 9).is_empty());
        let mut bot = run::make_bot("rule", 2, 12).unwrap();
        let r = run::fight(&c, 2, bot.as_mut(), "human").1;
        r.save(&d.path().join("a.json")).unwrap();
        let mut old = r;
        old.core_version = 1;
        old.save(&d.path().join("b.json")).unwrap();
        std::fs::write(d.path().join("c.json"), "망가짐").unwrap();
        std::fs::write(d.path().join("d.txt"), "기록이 아닌 파일").unwrap();
        let v = recent(&book, d.path(), 9);
        assert_eq!(v.len(), 3);
        let mut why: Vec<_> = v.iter().filter_map(|e| e.replay.as_ref().err()).collect();
        why.sort();
        assert!(why[0].contains("예전 규칙(1판)"), "{why:?}");
        assert!(why[1].contains("기록 파일이 아니에요"), "{why:?}");
        assert_eq!(recent(&book, d.path(), 2).len(), 2);
        assert_eq!((ago(59), ago(7300)), ("방금".into(), "2시간 전".into()));
    }
}
