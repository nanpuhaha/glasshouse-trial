"""PPO를 CPU에서 학습시킨다.

python python/train.py --steps 5_000_000 --out runs/first
"""

import argparse
import json
import time
from pathlib import Path

import torch
from fights import Fights, play, summary
from stable_baselines3 import PPO
from stable_baselines3.common.callbacks import BaseCallback

# 고르는 데만 쓰는 시드. 마지막 평가 시드(evaluate.py)와 겹치지 않는다.
PICK = range(20_000, 20_100)


class Watch(BaseCallback):
    def __init__(self, out: Path, every: int):
        super().__init__()
        self.out, self.every, self.next = out, every, every
        self.best, self.start = -1.0, time.time()

    def _on_step(self):
        return True

    def _on_rollout_end(self):
        if self.num_timesteps < self.next:
            return
        self.next += self.every
        res, _ = play(self.model.policy, list(PICK))
        s = summary(res)
        # 보상이 오르는데 승률이 오르지 않는지 함께 본다.
        rew = self.locals["rollout_buffer"].rewards.sum(0).mean()
        row = {"steps": self.num_timesteps, "sec": round(time.time() - self.start), "rollout_reward": round(float(rew), 3)} | s
        with (self.out / "log.jsonl").open("a") as f:
            f.write(json.dumps(row) + "\n")
        print(row, flush=True)
        score = s["win_rate"] - 0.02 * s["hits"]
        if score > self.best:
            self.best = score
            self.model.save(self.out / "best.zip")


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--steps", type=lambda s: int(s.replace("_", "")), default=5_000_000)
    p.add_argument("--envs", type=int, default=256)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--threads", type=int, default=4)
    p.add_argument("--every", type=int, default=500_000)
    p.add_argument("--resume", type=Path)
    p.add_argument("--out", type=Path, required=True)
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    torch.set_num_threads(a.threads)
    env = Fights(a.envs, seed=a.seed)
    lr = lambda left: 1e-4 + 2.5e-4 * left  # noqa: E731
    if a.resume:
        model = PPO.load(a.resume, env=env, device="cpu", learning_rate=lr)
    else:
        model = PPO(
            "MlpPolicy",
            env,
            n_steps=128,
            batch_size=4096,
            n_epochs=4,
            gamma=0.995,
            gae_lambda=0.95,
            ent_coef=0.005,
            learning_rate=lr,
            clip_range=0.2,
            policy_kwargs={"net_arch": [256, 256]},
            seed=a.seed,
            device="cpu",
        )
    model.learn(a.steps, callback=Watch(a.out, a.every))
    model.save(a.out / "last.zip")


if __name__ == "__main__":
    main()
