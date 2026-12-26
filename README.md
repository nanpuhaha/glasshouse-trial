# glasshouse-trial

직접 싸우고, AI가 찾은 전략을 보며 익히는 2D 보스전 훈련 게임. 이름, 보스, 직업, 그림, 소리, 패턴은 모두 이 게임을 위해 새로 만든 것이다.

유리 온실을 지키는 태엽 정원사 **온실지기**에게 **등불잡이**가 도전한다. (둘 다 가칭) 멀리서 싸우는 두 번째 직업 **새총지기**도 고를 수 있다.

맵은 한 화면보다 넓고 카메라가 따라다닌다. 화면 밖의 보스와 다가오는 공격은 가장자리 화살표로, 전체 위치는 작은 지도로 보인다.

## 해 보기

Rust가 설치된 컴퓨터(Windows, macOS, Linux)에서:

```
cd crates/play
cargo run --release
```

첫 빌드는 몇 분 걸린다. 자동 빌드된 실행 파일은 Actions의 `play` 실행 결과에 있다.

| 키 | 동작 | 키 | 동작 |
| --- | --- | --- | --- |
| ← → | 이동 | A | 기본 공격 (불씨를 모은다) |
| Space | 점프, 공중에서 한 번 더 누르면 더블 점프 | E | 불꽃 내려치기 |
| ↑ + Space (공중) | 윗점프 | W | 심지 돋우기 (극딜 준비) |
| ↓ + Space | 아래 점프 | Q | 큰불 (불씨 100) |
| ↑ ↓ | 사다리와 밧줄 | S | 그림자 못 (보스 묶기) |
| D | 텔레포트 | Shift | 깜박임 (잠깐 무적) |
| F | 대시 | Ctrl | 등갓 (한 번 막기) |
| | | C | 물약 |

| 메뉴 키 | 동작 | 메뉴 키 | 동작 |
| --- | --- | --- | --- |
| K | 키 설정 | 1 / 2 | 구간 시작 / 되돌아가기 |
| R / N | 같은 판 / 새로운 판 | 3 | 맞으면 저절로 되돌아가기 |
| P | 멈춤 | B / T | 규칙 봇 / 추천 시범 |
| - / = | 느리게 / 빠르게 | 시범을 보다가 T | 시범을 그림자로 두고 함께 하기 |
| H | 전조와 판정 보기 | M | 소리 |
| F2 | 도전 설정 (직업, 장비, 난이도) | F3 | 전략 실험실 |
| F4 | 전투 분석 (맞은 공격, 스킬별 피해) | | |

전투 키는 K 화면에서 바꿀 수 있고, 다음에 켤 때도 그대로다. 맥에서는 Ctrl과 화살표를 함께 누르면 시스템 기능이 먼저 반응할 수 있다.

## 수치 바꾸기

`data/`의 파일을 고치고 `cargo run --release -- --data ../../data`로 켜면 다시 컴파일하지 않아도 된다.

| 파일 | 내용 |
| --- | --- |
| `physics.ron` | 걷기, 점프, 중력, 밀림 |
| `rules.ron` | 데스카운트, 물약, 상태이상 |
| `stage.ron` | 발판, 벽, 사다리 |
| `spec.ron` | 공격력, 치명타, 방어 무시, 쿨타임 감소, 버프 시간 |
| `job.ron`, `jobs/` | 직업마다의 이동기와 스킬 |
| `kit.ron` | 고를 수 있는 장비와 난이도 |
| `boss.ron` | 단계, 패턴, 전조, 판정, 피해, 밀림, 상태이상 |

## 전략 견주기

F3을 누르면 성격이 다른 규칙 봇 여섯이 지금 고른 직업, 장비, 난이도로 24판씩 싸우고 순위를 보여 준다. 줄을 골라 Enter를 누르면 그 전략의 가장 잘한 판이 나오고, 보다가 T를 누르면 그림자로 두고 따라 할 수 있다. 명령으로는:

```
cargo gt --loadout 1,1,0,2,0,3 lab --seeds 0..100
```

## AI 학습

```
python -m venv .venv && . .venv/bin/activate
pip install -r python/requirements.txt
(cd crates/py && maturin develop --release)
python python/imitate.py --replays replays --bot 200 --coach 50 --out runs/seed
python python/train.py --resume runs/seed/seed.zip --warmup 800_000 --steps 15_000_000 --lr 1e-4 --out runs/ppo
python python/evaluate.py runs/ppo/best.zip --out runs/ppo/eval
```

직접 플레이한 전투는 `replays` 폴더에 저장된다. 규칙이 바뀌기 전의 기록은 저절로 건너뛴다.

## 더 보기

- 만드는 방식과 명령: [AGENTS.md](AGENTS.md)
- 결정 기록: [docs/adr](docs/adr)
- 움직임 수치: [docs/움직임-수치.md](docs/움직임-수치.md)
- 학습 결과: [docs/학습-결과.md](docs/학습-결과.md)
- 말뜻: [docs/용어집.md](docs/용어집.md)

## 라이선스
GPL-3.0
