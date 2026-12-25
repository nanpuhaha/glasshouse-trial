use std::path::Path;

use gt_core::{Content, snapshot::fnv};
use serde::de::DeserializeOwned;

/// 데이터 폴더의 파일. 순서는 `Content`의 필드와 같다.
pub const FILES: [&str; 6] = [
    "stage.ron",
    "physics.ron",
    "rules.ron",
    "job.ron",
    "spec.ron",
    "boss.ron",
];
// 화면 프로그램 하나만 옮겨도 돌도록 기본 데이터는 실행 파일에도 들어 있다.
const BUILTIN: [&str; 6] = [
    include_str!("../../../data/stage.ron"),
    include_str!("../../../data/physics.ron"),
    include_str!("../../../data/rules.ron"),
    include_str!("../../../data/job.ron"),
    include_str!("../../../data/spec.ron"),
    include_str!("../../../data/boss.ron"),
];

fn parse<T: DeserializeOwned>(name: &str, text: &str) -> Result<T, String> {
    let opts =
        ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
    opts.from_str(text).map_err(|e| format!("{name}: {e}"))
}

fn build(text: [&str; 6]) -> Result<Content, String> {
    let [stage, physics, rules, job, spec, boss] = text;
    let c = Content {
        stage: parse(FILES[0], stage)?,
        physics: parse(FILES[1], physics)?,
        rules: parse(FILES[2], rules)?,
        job: parse(FILES[3], job)?,
        spec: parse(FILES[4], spec)?,
        boss: parse(FILES[5], boss)?,
    };
    c.validate()?;
    Ok(c)
}

/// 실행 파일에 들어 있는 기본 데이터.
pub fn builtin() -> Result<Content, String> {
    build(BUILTIN)
}

/// 폴더의 데이터 파일을 읽는다. 다시 컴파일하지 않고 수치를 바꿀 때 쓴다.
/// 증거 폴더의 content.json을 주면 그때의 데이터를 그대로 쓴다.
pub fn load(path: &Path) -> Result<Content, String> {
    let fail = |e: std::io::Error, p: &Path| format!("{}: {e}", p.display());
    if path.is_file() {
        let t = std::fs::read_to_string(path).map_err(|e| fail(e, path))?;
        let c: Content =
            serde_json::from_str(&t).map_err(|e| format!("{}: {e}", path.display()))?;
        c.validate()?;
        return Ok(c);
    }
    let mut text = Vec::new();
    for f in FILES {
        let p = path.join(f);
        text.push(std::fs::read_to_string(&p).map_err(|e| fail(e, &p))?);
    }
    build(std::array::from_fn(|i| text[i].as_str()))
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
        let mut bad = BUILTIN;
        let text = bad[0].replace("ceiling", "celing");
        bad[0] = &text;
        assert!(build(bad).is_err());
    }

    /// 전조가 너무 짧거나 피할 칸이 없는 패턴은 전투 전에 걸러진다.
    #[test]
    fn unfair_patterns_are_rejected() {
        use gt_core::content::Shape;
        let mut c = builtin().unwrap();
        c.boss.patterns[0].attacks[0].telegraph = 20;
        assert!(c.validate().unwrap_err().contains("전조"));
        let mut c = builtin().unwrap();
        c.boss.patterns[1].attacks[0].shape = Shape::Drops {
            count: 12,
            w: 100,
            h: 60,
            speed: 800,
            aim: true,
        };
        assert!(c.validate().unwrap_err().contains("피할 칸"));
        let mut c = builtin().unwrap();
        c.stage.lines[0].b.0 = 900;
        assert!(c.validate().unwrap_err().contains("solid"));
    }
}
