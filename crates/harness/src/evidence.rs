use std::path::{Path, PathBuf};

use gt_core::{CORE_VERSION, Content};
use serde_json::json;

use crate::{data, diff::diff, replay::Replay};

/// 실패 하나를 폴더 하나로 남긴다. 이 폴더만으로 다시 실행할 수 있어야 한다.
pub fn write(
    root: &Path,
    name: &str,
    c: &Content,
    r: &Replay,
    bad: u32,
    reason: &str,
    expected_hash: Option<&str>,
) -> Result<PathBuf, String> {
    let safe: String = name
        .chars()
        .map(|x| {
            if x.is_alphanumeric() || x == '-' {
                x
            } else {
                '_'
            }
        })
        .collect();
    let dir = root.join(safe);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let val = |n: u32| -> Result<serde_json::Value, String> {
        serde_json::to_value(r.state_at(c, n)?).map_err(|e| e.to_string())
    };
    let (before, after) = (val(bad.saturating_sub(1))?, val(bad)?);
    let put = |f: &str, v: &serde_json::Value| {
        let t = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(f), t + "\n").map_err(|e| format!("{f}: {e}"))
    };
    r.save(&dir.join("replay.json"))?;
    put(
        "content.json",
        &serde_json::to_value(c).map_err(|e| e.to_string())?,
    )?;
    put("before.json", &before)?;
    put("after.json", &after)?;
    put(
        "diff.json",
        &serde_json::to_value(diff(&before, &after)).map_err(|e| e.to_string())?,
    )?;
    put(
        "report.json",
        &json!({
            "name": name,
            "reason": reason,
            "seed": r.seed,
            "by": r.by,
            "bad_tick": bad,
            "core_version": CORE_VERSION,
            "data_version": data::version(c),
            "replay_core_version": r.core_version,
            "replay_data_version": r.data_version,
            "expected_final_hash": expected_hash.unwrap_or(&r.final_hash),
        }),
    )?;
    let cmd = format!(
        "cargo gt --data {0}/content.json state --replay {0}/replay.json --at {1} --until {bad}\n",
        dir.display(),
        bad.saturating_sub(1)
    );
    std::fs::write(dir.join("repro.txt"), cmd).map_err(|e| e.to_string())?;
    Ok(dir)
}
