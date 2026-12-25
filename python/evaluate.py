"""학습에 쓰지 않은 시드에서 AI와 규칙 봇을 비교하고, 보상 허점을 살핀 뒤 기록을 저장한다.

python python/evaluate.py runs/first/best.zip --out runs/first/eval
"""

import argparse
import json
from pathlib import Path

import gt_env
import numpy as np
from fights import play, summary
from stable_baselines3 import PPO

FINAL = range(10_000, 10_200)


def rule(seeds, delay):
    r = gt_env.rule_bot(list(seeds), delay)
    return [{"outcome": "Win" if w else "Dead", "hits": h, "ticks": t, "boss_hp": 0} for w, h, t in r]


def camping(policy, seeds, delay):
    """한곳에 머무는 비율: 가장 오래 머문 120픽셀 칸에서 보낸 시간."""
    batch = gt_env.Batch(seeds=list(seeds), delay=delay)
    obs, live = batch.observe(), np.ones(len(seeds), bool)
    where = []
    while live.any():
        where += [int((x + 1) * 5) for x in obs[live, 0]]
        act, _ = policy.predict(obs, deterministic=True)
        obs, _, done, _ = batch.step(np.ascontiguousarray(act, dtype=np.int64))
        live &= ~done
    return round(float(np.bincount(where).max() / len(where)), 3)


def copied(best: str, seeds) -> float:
    """가장 좋은 기록의 입력을 다른 시드에 그대로 틀었을 때의 승률. 높으면 보스가 너무 뻔하다."""
    return float(np.mean(gt_env.blind(best, list(seeds))))


def main():
    p = argparse.ArgumentParser()
    p.add_argument("model", type=Path)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--delay", type=int, default=12)
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    policy = PPO.load(a.model, device="cpu").policy
    seeds = list(FINAL)
    res, batch = play(policy, seeds, a.delay)
    shaky, _ = play(policy, seeds, a.delay, slip_permille=100)
    slower, _ = play(policy, seeds, a.delay + 3)
    wins = sorted((r for r in res if r["outcome"] == "Win"), key=lambda r: (r["hits"], r["ticks"]))
    report = {
        "seeds": [FINAL.start, FINAL.stop],
        "delay": a.delay,
        "ppo": summary(res),
        "rule": summary(rule(seeds, a.delay)),
        "ppo_slip_10pct": summary(shaky),
        "ppo_delay_plus_3": summary(slower),
        "checks": {"time_in_favorite_spot": camping(policy, seeds[:50], a.delay)},
    }
    if wins:
        fast = min(wins, key=lambda r: r["ticks"])
        for name, r in {"clean": wins[0], "fast": fast}.items():
            (a.out / f"{name}.json").write_text(batch.replay(seeds.index(r["seed"])) + "\n")
            report[name] = r
        best = batch.replay(seeds.index(wins[0]["seed"]))
        report["checks"]["win_rate_of_copied_inputs"] = copied(best, range(30_000, 30_200))
    (a.out / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
    print(json.dumps(report, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
