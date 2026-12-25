use std::path::Path;

use gt_core::{Content, snapshot::fnv};
use serde::de::DeserializeOwned;

const STAGE: &str = include_str!("../../../data/stage.ron");
const JOB: &str = include_str!("../../../data/job.ron");
const BOSS: &str = include_str!("../../../data/boss.ron");

fn parse<T: DeserializeOwned>(name: &str, text: &str) -> Result<T, String> {
    // 화면 프로그램 하나만 옮겨도 돌도록 기본 데이터는 실행 파일에도 들어 있다.
    let opts =
        ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
    opts.from_str(text).map_err(|e| format!("{name}: {e}"))
}

fn build(stage: &str, job: &str, boss: &str) -> Result<Content, String> {
    let c = Content {
        stage: parse("stage.ron", stage)?,
        job: parse("job.ron", job)?,
        boss: parse("boss.ron", boss)?,
    };
    c.validate()?;
    Ok(c)
}

/// 실행 파일에 들어 있는 기본 데이터.
pub fn builtin() -> Result<Content, String> {
    build(STAGE, JOB, BOSS)
}

/// 폴더의 데이터 파일을 읽는다. 다시 컴파일하지 않고 수치를 바꿀 때 쓴다.
pub fn load(dir: &Path) -> Result<Content, String> {
    let read = |f: &str| {
        std::fs::read_to_string(dir.join(f)).map_err(|e| format!("{}: {e}", dir.join(f).display()))
    };
    build(&read("stage.ron")?, &read("job.ron")?, &read("boss.ron")?)
}

pub fn from_ron<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse(&path.display().to_string(), &text)
}

/// 데이터 값으로 잰 버전. 주석이나 띄어쓰기를 고쳐도 바뀌지 않는다.
pub fn version(c: &Content) -> String {
    let bytes = postcard::to_allocvec(c).unwrap_or_default();
    format!("{:016x}", fnv(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_matches_data_folder() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        assert_eq!(builtin().unwrap(), load(&dir).unwrap());
    }

    #[test]
    fn bad_data_is_rejected() {
        let mut c = builtin().unwrap();
        c.boss.phases[0].weights[0].0 = "없는것".into();
        assert!(c.validate().unwrap_err().contains("없는 패턴"));
        let bad = STAGE.replace("ceiling", "celing");
        assert!(build(&bad, JOB, BOSS).is_err());
    }
}
