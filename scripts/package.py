"""게임과 라이선스를 한 폴더로 묶는다: package.py 운영체제이름 실행파일 나갈폴더 빌드번호"""

import subprocess
import sys
import tarfile
import zipfile
from datetime import datetime, timedelta, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOP = "glasshouse-trial"


def main():
    name, binary, out, number = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3]), sys.argv[4]
    made_at = subprocess.run(
        ["git", "log", "-1", "--format=%ct"], cwd=ROOT, check=True, capture_output=True, text=True
    ).stdout
    # 세 운영체제에서 이름이 같도록 커밋 시각을 한국 날짜로 바꿔 쓴다.
    day = datetime.fromtimestamp(int(made_at), timezone(timedelta(hours=9))).strftime("%Y%m%d")
    files = {
        binary.name: binary,
        "LICENSE.txt": ROOT / "LICENSE",
        "FONT-LICENSE-OFL.txt": ROOT / "assets" / "font" / "OFL.txt",
        "README.txt": ROOT / "docs" / "받은-게임-켜기.md",
    }
    out.mkdir(parents=True, exist_ok=True)
    stem = out / f"{TOP}-{name}-{day}.{number}"
    if name.startswith("windows"):
        made = Path(f"{stem}.zip")
        with zipfile.ZipFile(made, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
            for to, src in files.items():
                z.write(src, f"{TOP}/{to}")
    else:
        # 실행 권한을 파일 시스템에 맡기지 않고 직접 적는다.
        made = Path(f"{stem}.tar.gz")
        with tarfile.open(made, "w:gz") as t:
            for to, src in files.items():
                info = t.gettarinfo(src, f"{TOP}/{to}")
                info.mode = 0o755 if src == binary else 0o644
                info.uid = info.gid = 0
                info.uname = info.gname = ""
                with src.open("rb") as f:
                    t.addfile(info, f)
    print(made, made.stat().st_size)


if __name__ == "__main__":
    main()
