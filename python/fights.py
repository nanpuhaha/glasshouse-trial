"""gt_env의 묶음 전투를 Stable-Baselines3가 쓰는 모양으로 감싼다."""

import gt_env
import numpy as np
from gymnasium import spaces
from stable_baselines3.common.vec_env import VecEnv


class Fights(VecEnv):
    def __init__(self, n: int, seed: int, delay: int = 12, slip_permille: int = 50):
        self.batch = gt_env.Batch(n=n, seed=seed, delay=delay, slip_permille=slip_permille)
        self.actions = None
        self.results: list[dict] = []
        super().__init__(
            n,
            spaces.Box(-np.inf, np.inf, (gt_env.OBS,), np.float32),
            spaces.MultiDiscrete(gt_env.ACTIONS),
        )

    def reset(self):
        return self.batch.observe()

    def step_async(self, actions):
        self.actions = np.ascontiguousarray(actions, dtype=np.int64)

    def step_wait(self):
        obs, rewards, dones, ended = self.batch.step(self.actions)
        infos: list[dict] = [{} for _ in range(self.num_envs)]
        for i, info in ended:
            info["TimeLimit.truncated"] = False
            infos[i] = info
            self.results.append({k: info[k] for k in ("outcome", "ticks", "hits", "boss_hp")})
        return obs, rewards, dones, infos

    def close(self):
        pass

    def get_attr(self, attr_name, indices=None):
        return [getattr(self, attr_name, None)] * self.num_envs

    def set_attr(self, attr_name, value, indices=None):
        setattr(self, attr_name, value)

    def env_method(self, method_name, *args, indices=None, **kwargs):
        raise NotImplementedError(method_name)

    def env_is_wrapped(self, wrapper_class, indices=None):
        return [False] * self.num_envs


def play(policy, seeds, delay=12, slip_permille=0, by="ppo", deterministic=True):
    """시드마다 한 판씩 끝까지 돌리고 (결과 목록, 전투 묶음)을 돌려준다."""
    batch = gt_env.Batch(seeds=list(seeds), delay=delay, slip_permille=slip_permille, by=by)
    out: list[dict | None] = [None] * len(seeds)
    obs = batch.observe()
    while any(o is None for o in out):
        act, _ = policy.predict(obs, deterministic=deterministic)
        obs, _, _, ended = batch.step(np.ascontiguousarray(act, dtype=np.int64))
        for i, info in ended:
            out[i] = {k: info[k] for k in ("outcome", "ticks", "hits", "boss_hp")} | {"seed": seeds[i]}
    return out, batch


def summary(results) -> dict:
    n = len(results)
    wins = [r for r in results if r["outcome"] == "Win"]
    return {
        "fights": n,
        "win_rate": round(len(wins) / n, 4),
        "timeouts": sum(r["outcome"] == "Timeout" for r in results),
        "hits": round(sum(r["hits"] for r in results) / n, 3),
        "median_win_sec": round(float(np.median([r["ticks"] for r in wins])) / 60, 1) if wins else None,
    }
