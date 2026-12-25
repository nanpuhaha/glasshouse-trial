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
from train import PICK, make, score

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


def coach(model, rounds: int, delay: int, out: Path, envs: int = 256, steps: int = 100, keep: int = 1_500_000):
    """AI가 직접 싸우다 낯선 자리에 가면, 그 자리에서 규칙 봇이 할 일을 물어 배운다.

    기록만 따라 하면 한 번 어긋난 뒤에 할 일을 모른다. 그 빈틈을 메우는 단계다.
    """
    policy, best = model.policy, -9.0
    batch = gt_env.Batch(n=envs, seed=77, delay=delay, slip_permille=50)
    xs, ys = [], []
    obs = batch.observe()
    for r in range(rounds):
        for _ in range(steps):
            xs.append(obs)
            ys.append(batch.expert())
            act, _ = policy.predict(obs, deterministic=r % 2 == 0)
            obs, _, _, _ = batch.step(np.ascontiguousarray(act, dtype=np.int64))
        while sum(map(len, xs)) > keep:
            xs.pop(0), ys.pop(0)
        fit(policy, np.concatenate(xs), np.concatenate(ys), epochs=2, lr=5e-4)
        if (r + 1) % 5 == 0:
            s = summary(play(policy, list(PICK), delay)[0])
            print({"round": r + 1} | s, flush=True)
            if (now := score(s)) > best:
                best = now
                model.save(out / "seed.zip")


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--replays", type=Path)
    p.add_argument("--bot", type=int, default=0, help="규칙 봇의 전투 수")
    p.add_argument("--coach", type=int, default=0, help="직접 싸우며 규칙 봇에게 물어 배우는 횟수")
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
    print(summary(play(model.policy, list(PICK), a.delay)[0]), flush=True)
    coach(model, a.coach, a.delay, a.out)


if __name__ == "__main__":
    main()
