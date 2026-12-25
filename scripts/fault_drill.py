"""버그를 일부러 넣어 하네스가 잡는지, 증거 폴더만으로 다시 볼 수 있는지 확인한다."""

import json
import os
import shlex
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SIM = "crates/core/src/sim.rs"
STATE = "crates/core/src/state.rs"

# 이름, 파일, 원래 코드, 버그가 든 코드, 잡아야 하는 검사(None이면 cargo 시험)
FAULTS = [
    ("dash-safe", SIM, "if s.player.invuln > 0 {", "if s.player.invuln > 0 || s.player.dash > 0 {",
     ["run", "--scenario", "data/scenarios"]),
    ("wall-gap", SIM, "let max_x = px(c.stage.width - j.w);", "let max_x = px(c.stage.width - j.w + 12);",
     ["run", "--bot", "random", "--seeds", "0..60"]),
    ("short-buffer", SIM, "*t = j.buffer;", "*t = j.buffer - 1;", ["replay", "data/golden"]),
    ("lost-field", STATE, "    pub drop: i32,", "    #[serde(skip)]\n    pub drop: i32,", None),
]


def sh(cmd, cwd, env):
    return subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True, encoding="utf-8")


def main():
    ok = True
    env = os.environ | {"CARGO_TARGET_DIR": str(ROOT / "target" / "drill")}
    exe = ROOT / "target" / "drill" / "release" / ("gt.exe" if os.name == "nt" else "gt")
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp) / "repo"
        skip = shutil.ignore_patterns("target", ".git", ".venv", "runs", "evidence", "replays")
        shutil.copytree(ROOT, work, ignore=skip)
        for name, file, good, bad, check in FAULTS:
            path = work / file
            text = path.read_text(encoding="utf-8")
            if text.count(good) != 1:
                sys.exit(f"{name}: 버그를 넣을 자리를 찾지 못함. scripts/fault_drill.py를 코드에 맞게 고친다.")
            path.write_text(text.replace(good, bad), encoding="utf-8")
            if check is None:
                r = sh(["cargo", "test", "-q", "-p", "gt-harness", "--test", "quick"], work, env)
                caught = r.returncode != 0 and "golden_replays_match" in r.stdout and "left:" in r.stdout
                note = "스냅샷 왕복 시험에서 값이 달라짐" if caught else r.stdout[-400:] + r.stderr[-400:]
            else:
                b = sh(["cargo", "build", "-q", "--release", "-p", "gt-cli"], work, env)
                if b.returncode:
                    sys.exit(f"{name}: 빌드 실패\n{b.stderr}")
                r = sh([str(exe), *check], work, env)
                proofs = sorted((work / "evidence").glob("*")) if (work / "evidence").exists() else []
                caught = r.returncode == 1 and bool(proofs)
                note = "증거 없음"
                if caught:
                    caught, note = reproduce(proofs[0], work, exe, env)
                shutil.rmtree(work / "evidence", ignore_errors=True)
            path.write_text(text, encoding="utf-8")
            ok &= caught
            print(f"{'잡음' if caught else '놓침'}  {name}: {note}")
    sys.exit(0 if ok else 1)


def reproduce(proof: Path, work: Path, exe: Path, env):
    """증거 폴더의 명령과 기록만으로 문제의 틱을 다시 만든다."""
    report = json.loads((proof / "report.json").read_text(encoding="utf-8"))
    cmd = shlex.split((proof / "repro.txt").read_text(encoding="utf-8"))
    r = sh([str(exe), *cmd[2:]], work, env)
    if r.returncode:
        return False, f"{proof.name}: 재현 명령이 실패함 {r.stderr}"
    s = sh([str(exe), "state", "--replay", str(proof / "replay.json"), "--at", str(report["bad_tick"])], work, env)
    same = json.loads(s.stdout) == json.loads((proof / "after.json").read_text(encoding="utf-8"))
    return same, f"{report['bad_tick']}틱에서 재현, {report['reason'][:60]}"


if __name__ == "__main__":
    main()
