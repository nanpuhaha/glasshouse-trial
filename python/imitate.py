"""기록을 흉내 내는 학습(모방 학습). 결과를 train.py --resume에 넣어 PPO를 이어 간다.

python python/imitate.py --bot 400 --out runs/seed
python python/imitate.py --replays replays --out runs/mine        # 직접 플레이한 기록으로
python python/imitate.py --replays replays --bot 200 --out runs/mix
"""

import argparse
import json
from pathlib import Path

import gt_env
import numpy as np
import torch
from fights import Fights, play, summary
from train import PICK, make

# 학습, 선택, 평가 시드와 겹치지 않는다.
BOT_FROM = 50_000


def load(folder: Path) -> list[str]:
    """지금 규칙으로 다시 돌렸을 때 똑같이 끝나는 기록만 쓴다."""
    good = []
    for f in sorted(folder.glob("*.json")):
        text = f.read_text(encoding="utf-8")
        try:
            same = gt_env.feed(text) == json.loads(text)["final_hash"]
        except (ValueError, KeyError):
            same = False
        if same:
            good.append(text)
        else:
            print(f"건너뜀(예전 규칙의 기록이거나 깨진 파일): {f.name}")
    return good


def fit(policy, obs, acts, epochs: int, batch: int = 4096, lr: float = 1e-3):
    opt = torch.optim.Adam(policy.parameters(), lr=lr)
    n = len(obs)
    cut = int(n * 0.95)
    x, y = torch.as_tensor(obs), torch.as_tensor(acts)
    for e in range(epochs):
        order = torch.randperm(cut)
        for g in opt.param_groups:
            g["lr"] = lr * (1 - e / epochs) + 1e-5
        for i in range(0, cut, batch):
            k = order[i : i + batch]
            _, logp, _ = policy.evaluate_actions(x[k], y[k])
            loss = -logp.mean()
            opt.zero_grad()
            loss.backward()
            opt.step()
        with torch.no_grad():
            held = -policy.evaluate_actions(x[cut:], y[cut:])[1].mean().item()
        print({"epoch": e + 1, "loss": round(loss.item(), 3), "held_out": round(held, 3)}, flush=True)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--replays", type=Path)
    p.add_argument("--bot", type=int, default=0, help="규칙 봇의 전투 수")
    p.add_argument("--epochs", type=int, default=12)
    p.add_argument("--delay", type=int, default=12)
    p.add_argument("--threads", type=int, default=4)
    p.add_argument("--out", type=Path, required=True)
    a = p.parse_args()
    torch.set_num_threads(a.threads)
    texts = load(a.replays) if a.replays else []
    own = len(texts)
    if a.bot:
        texts += gt_env.rule_replays(list(range(BOT_FROM, BOT_FROM + a.bot)), a.delay)
    if not texts:
        raise SystemExit("쓸 수 있는 기록이 없어요. --replays 폴더를 확인하거나 --bot을 주세요.")
    obs, acts = gt_env.lessons(texts, a.delay)
    print({"replays": own, "bot": a.bot, "samples": len(obs)}, flush=True)
    model = make(Fights(8, seed=1, delay=a.delay), seed=1)
    fit(model.policy, obs, acts, a.epochs)
    a.out.mkdir(parents=True, exist_ok=True)
    model.save(a.out / "seed.zip")
    res, _ = play(model.policy, list(PICK), a.delay)
    print(summary(res))


if __name__ == "__main__":
    main()
