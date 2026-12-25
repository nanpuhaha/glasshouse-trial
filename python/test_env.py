"""학습 환경이 실제 플레이와 같은지 확인한다."""

import json
from pathlib import Path

import gt_env
import numpy as np
from fights import Fights, play
from imitate import load

GOLDEN = Path(__file__).parent.parent / "data" / "golden"


def test_played_records_match_in_the_env():
    files = sorted(GOLDEN.glob("*.json"))
    assert len(files) >= 6
    for f in files:
        text = f.read_text()
        assert gt_env.feed(text) == json.loads(text)["final_hash"], f.name


def test_same_seed_and_actions_give_same_batch():
    def go():
        env = Fights(8, seed=5)
        rng = np.random.default_rng(0)
        total = np.zeros(8)
        for _ in range(300):
            env.step_async(np.stack([rng.integers(0, k, 8) for k in gt_env.ACTIONS], 1))
            obs, r, _, _ = env.step_wait()
            total += r
        return obs, total

    (a, x), (b, y) = go(), go()
    np.testing.assert_array_equal(a, b)
    np.testing.assert_array_equal(x, y)
    assert np.isfinite(a).all()


class Still:
    def predict(self, obs, deterministic=True):
        return np.tile([1, 1] + [0] * (len(gt_env.ACTIONS) - 2), (len(obs), 1)), None


def test_standing_still_loses():
    res, batch = play(Still(), [1, 2, 3])
    assert all(r["outcome"] != "Win" for r in res)
    assert json.loads(batch.replay(0))["outcome"] != "Win"


def test_lessons_come_only_from_records_of_these_rules(tmp_path):
    good = (GOLDEN / "rule-0.json").read_text()
    (tmp_path / "a.json").write_text(good)
    (tmp_path / "b.json").write_text(good.replace('"seed":0', '"seed":0', 1)[:-200])
    texts = load(tmp_path)
    assert len(texts) == 1
    obs, acts = gt_env.lessons(texts, 12)
    assert obs.shape == (len(acts), gt_env.OBS) and len(acts) > 500
    assert (acts < np.array(gt_env.ACTIONS)).all() and (acts >= 0).all()
