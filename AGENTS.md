# 에이전트 지침

## 범위
이름, 보스, 직업, 그림, 스테이지, 소리, 패턴이 모두 독자적인 2D 보스전 훈련 게임이다. 다른 게임의 캐릭터, 보스, 맵, 그림, 음악, 데이터 파일을 옮기거나 조금 바꿔 넣지 않는다.

## 구조
- `crates/core`: 전투 규칙. 정수만 쓰고 화면, 시계, 파일을 모른다.
- `crates/harness`: 데이터 읽기, 시나리오, 기록, 봇, 증거 폴더.
- `crates/view`: 상태를 도형 목록으로 바꾼다. 게임 화면과 `shot`이 같은 목록을 그린다.
- `crates/cli`: `gt` 명령.
- `crates/play`: Bevy 화면. 무거워서 워크스페이스 밖에 있다. 진행 규칙은 `harness::session`에 둔다.
- `crates/py`, `python/`: 화면 없는 학습 환경과 모방 학습, PPO, 평가.
- `data/`: 물리, 규칙, 스테이지, 스펙, 직업, 보스 수치와 시나리오, 기준 기록. 다시 컴파일하지 않고 `--data data`로 시험한다.

## 명령
```
cargo gt run --scenario data/scenarios
cargo gt run --bot rule --seeds 0..200
cargo gt state --replay 기록.json --at 300 --until 310
cargo gt replay data/golden
cargo gt tally 기록.json
cargo gt shot --replay 기록.json --at 300 --out 화면.png --boxes
cargo gt --loadout 1,0,0,0,0,2 lab --seeds 0..24
```
`--loadout`은 직업, 무기, 외투, 장화, 장신구, 난이도의 번호고, 일곱째로 몸놀림을 더할 수 있다(없으면 이동 속도 160%). 시나리오는 작은 연습실(`data/stages/room.ron`)에서 돌고, `greenhouse: true`면 넓은 온실에서 돈다.
결과는 JSON, 실패하면 종료 코드 1과 `evidence/` 폴더.

## 보스 패턴을 더할 때
`data/boss.ron`에 적고, `data/scenarios/3-patterns.ron`에 피하는 길과 맞는 길을 하나씩 더한다. 모든 자리에서 등갓과 깜박임 없이 피할 수 있는지는 `every_pattern_can_be_escaped_from_anywhere`가 확인한다. 패턴 구성은 이 게임을 위해 새로 만든다.

## 고칠 때
1. 작게 고친다.
2. `cargo test --workspace`와 `cargo clippy --workspace --all-targets -- -D warnings`를 돌린다.
3. 관련 시나리오를 다시 돌리고 `state`로 차이를 본다.
4. 화면이 바뀌면 `shot --compare`의 차이 수치를 먼저 보고, 그다음 그림을 본다.
5. 균형이 바뀌면 봇 대전 결과를 기준값과 비교한다.

## 하지 말 것
- 시험을 끄거나 기대를 느슨하게 해서 통과시키지 않는다.
- `data/golden`과 `data/baselines`를 말없이 바꾸지 않는다. 바꿀 때는 `docs/기준값-변경.md`에 무엇이 왜 달라졌는지 적고, 사람이 확인한 뒤 병합한다.
- 규칙 코드를 크게 고치면 `python3 scripts/fault_drill.py`가 넣는 버그의 자리도 맞춘다.
- 규칙을 바꾸면 `CORE_VERSION`을 올린다.
