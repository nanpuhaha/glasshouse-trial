"""ci-build 릴리스를 새 빌드로 바꾼다. GitHub Actions의 release 작업에서만 쓴다.

새 릴리스를 초안으로 만들어 파일을 다 올린 뒤에야 옛 릴리스를 지우고 공개한다.
올리다 실패하면 옛 릴리스가 그대로 남는다.
"""

import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

TAG = "ci-build"
SYSTEMS = ("windows-x64", "macos-arm64", "ubuntu-x64")


def run(*cmd, check=True):
    r = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8")
    if check and r.returncode:
        sys.exit(f"{' '.join(cmd[:4])}: {r.stderr}")
    return r


def notes(old, sha, repo):
    span = f"{old}..{sha}" if old else sha
    log = run("git", "log", "--no-merges", "--max-count=30", "--format=- %s (%h)", span).stdout
    return f"""직접 싸우고 AI의 시범을 보며 익히는 2D 보스전 훈련 게임입니다. 이름, 보스, 직업, 스킬, 맵, 그림, 소리를 모두 새로 만든 독자적인 원작입니다.

main에 올라온 커밋 {sha}을(를) 자동으로 빌드했습니다. 검사와 세 운영체제 빌드가 모두 성공한 것만 올라옵니다.

## 켜는 방법

- **Windows:** 압축을 풀고 `gt-play.exe`를 엽니다. 서명하지 않은 파일이라 경고가 나오면 "추가 정보"를 눌러 실행합니다.
- **macOS (Apple Silicon):** 압축을 풀고 터미널에서 `cd` 로 그 폴더에 들어가 `xattr -d com.apple.quarantine gt-play` 를 한 번 한 뒤 `./gt-play` 를 실행합니다.
- **Ubuntu (24.04 이상):** `sudo apt install libasound2t64 libwayland-client0 libxkbcommon0 libxkbcommon-x11-0 libvulkan1 mesa-vulkan-drivers` 를 한 번 한 뒤 `./gt-play` 를 실행합니다.

자세한 안내는 압축 파일의 README.txt에 있습니다.

## 바뀐 점

{log or '- 바뀐 커밋이 없습니다.'}
소스: https://github.com/{repo}/tree/{sha}
"""


def main():
    files = sorted(Path(sys.argv[1]).glob("glasshouse-trial-*"))
    for s in SYSTEMS:
        if sum(s in f.name for f in files) != 1:
            sys.exit(f"{s} 파일이 하나가 아님: {[f.name for f in files]}")
    versions = {m[1] for f in files if (m := re.search(r"-(\d{8}\.\d+)\.", f.name))}
    if len(files) != 3 or len(versions) != 1:
        sys.exit(f"서로 다른 빌드가 섞임: {[f.name for f in files]}")

    repo, sha = os.environ["GITHUB_REPOSITORY"], os.environ["GITHUB_SHA"]
    api = f"repos/{repo}/releases"
    all_ = json.loads(run("gh", "api", f"{api}?per_page=100").stdout)
    ours = [r for r in all_ if r["tag_name"] == TAG]
    live = [r for r in ours if not r["draft"]]
    found = run("git", "rev-parse", "-q", "--verify", f"refs/tags/{TAG}^{{commit}}", check=False)
    old = found.stdout.strip()
    # 예전 실행을 다시 돌려도 새 릴리스를 되돌리지 않는다.
    if live and old and old != sha:
        if run("git", "merge-base", "--is-ancestor", sha, old, check=False).returncode == 0:
            print("이미 더 새로운 커밋이 릴리스되어 있어 그대로 둡니다.")
            return

    with tempfile.NamedTemporaryFile("w", suffix=".md", delete=False, encoding="utf-8") as f:
        f.write(notes(old, sha, repo))
    body = {
        "tag_name": TAG,
        "target_commitish": sha,
        "name": f"CI-Build-{versions.pop()}",
        "body": Path(f.name).read_text(encoding="utf-8"),
        "draft": True,
    }
    Path(f.name).write_text(json.dumps(body), encoding="utf-8")
    new = json.loads(run("gh", "api", api, "--input", f.name).stdout)
    upload = new["upload_url"].split("{")[0]
    for p in files:
        kind = "application/zip" if p.suffix == ".zip" else "application/gzip"
        run("gh", "api", "-X", "POST", f"{upload}?name={p.name}", "-H", f"Content-Type: {kind}", "--input", str(p))
    ready = json.loads(run("gh", "api", f"{api}/{new['id']}").stdout)["assets"]
    sizes = {a["name"]: a["size"] for a in ready if a["state"] == "uploaded"}
    if sizes != {p.name: p.stat().st_size for p in files}:
        sys.exit(f"올라간 파일이 다름: {sizes}")

    # 여기서부터 몇 초 동안만 릴리스가 비어 있다.
    for r in ours:
        run("gh", "api", "-X", "DELETE", f"{api}/{r['id']}")
    if old:
        run("gh", "api", "-X", "DELETE", f"repos/{repo}/git/refs/tags/{TAG}")
    Path(f.name).write_text(json.dumps({"draft": False, "make_latest": "true", "target_commitish": sha}))
    done = json.loads(run("gh", "api", "-X", "PATCH", f"{api}/{new['id']}", "--input", f.name).stdout)
    print(done["html_url"], *sizes, sep="\n")


if __name__ == "__main__":
    main()
