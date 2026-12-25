//! 여러 전투를 한 번에 진행하는 Python 모듈. 규칙은 없고 gt-harness를 부르기만 한다.
use gt_harness::{
    Replay, data,
    env::{self, Limits},
    run,
};
use numpy::{IntoPyArray, PyArray1, PyArray2, PyReadonlyArray2, ndarray::Array2};
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};

fn bad(e: impl ToString) -> PyErr {
    PyValueError::new_err(e.to_string())
}

type Stepped<'py> = (
    Bound<'py, PyArray2<f32>>,
    Bound<'py, PyArray1<f32>>,
    Bound<'py, PyArray1<bool>>,
    Vec<(usize, Py<PyDict>)>,
);

#[pyclass]
struct Batch(env::Batch);

impl Batch {
    fn obs<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyArray2<f32>>> {
        let v = py.detach(|| self.0.observe());
        Ok(Array2::from_shape_vec((self.0.envs.len(), env::OBS), v)
            .map_err(bad)?
            .into_pyarray(py))
    }
}

#[pymethods]
impl Batch {
    /// seeds를 주면 평가용으로 그 시드만 한 번씩 돈다.
    #[new]
    #[pyo3(signature = (n=1, seed=0, delay=12, slip_permille=0, seeds=None, by="ppo"))]
    fn new(
        n: usize,
        seed: u64,
        delay: usize,
        slip_permille: u32,
        seeds: Option<Vec<u64>>,
        by: &str,
    ) -> PyResult<Self> {
        let c = data::builtin().map_err(bad)?;
        let l = Limits {
            delay,
            slip_permille,
        };
        Ok(Batch(match seeds {
            Some(s) => env::Batch::evaluation(c, l, &s, by),
            None => env::Batch::training(c, l, n, seed),
        }))
    }

    fn observe<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyArray2<f32>>> {
        self.obs(py)
    }

    fn step<'py>(
        &mut self,
        py: Python<'py>,
        actions: PyReadonlyArray2<'py, i64>,
    ) -> PyResult<Stepped<'py>> {
        let a = actions.as_array();
        if a.shape() != [self.0.envs.len(), env::ACTIONS.len()] {
            return Err(bad(format!("행동의 모양이 {:?}", a.shape())));
        }
        let acts: Vec<env::Action> = a
            .rows()
            .into_iter()
            .map(|r| std::array::from_fn(|i| r[i]))
            .collect();
        let (rew, dones) = py.detach(|| self.0.step(&acts));
        let flags: Vec<bool> = dones.iter().map(Option::is_some).collect();
        let mut infos = Vec::new();
        for (i, d) in dones.into_iter().enumerate() {
            let Some(d) = d else { continue };
            let info = PyDict::new(py);
            info.set_item("outcome", d.outcome.map(|o| format!("{o:?}")))?;
            info.set_item("ticks", d.ticks)?;
            info.set_item("hits", d.hits)?;
            info.set_item("boss_hp", d.boss_hp)?;
            info.set_item("terminal_observation", d.obs.into_pyarray(py))?;
            infos.push((i, info.unbind()));
        }
        Ok((
            self.obs(py)?,
            rew.into_pyarray(py),
            flags.into_pyarray(py),
            infos,
        ))
    }

    /// 같은 화면을 본 규칙 봇의 답
    fn expert<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyArray2<i64>>> {
        let v = py.detach(|| self.0.expert());
        let n = v.len();
        Ok(
            Array2::from_shape_vec((n, env::ACTIONS.len()), v.into_iter().flatten().collect())
                .map_err(bad)?
                .into_pyarray(py),
        )
    }

    /// 평가용 전투의 기록(JSON)
    fn replay(&self, i: usize) -> PyResult<String> {
        let e = self.0.envs.get(i).ok_or_else(|| bad("없는 전투 번호"))?;
        serde_json::to_string(e.record.as_ref().ok_or_else(|| bad("기록하지 않은 전투"))?)
            .map_err(bad)
    }
}

/// 기록의 입력을 학습 환경에 넣어 끝 상태의 해시를 돌려준다.
#[pyfunction]
fn feed(replay: &str) -> PyResult<String> {
    let c = data::builtin().map_err(bad)?;
    let r = Replay::parse(replay).map_err(bad)?;
    let start = r.initial().map_err(bad)?;
    let rec = Replay::start(&c, r.seed, &start, &r.by);
    let mut e = env::Env::new(&c, start, 0, Some(rec));
    let l = Limits {
        delay: 12,
        slip_permille: 0,
    };
    r.iter_inputs().for_each(|i| {
        e.tick(&c, &l, i);
    });
    Ok(e.record.map(|r| r.final_hash).unwrap_or_default())
}

type Lessons<'py> = (Bound<'py, PyArray2<f32>>, Bound<'py, PyArray2<i64>>);

/// 기록들을 (본 것, 한 행동) 배열로 바꾼다.
#[pyfunction]
fn lessons<'py>(py: Python<'py>, replays: Vec<String>, delay: usize) -> PyResult<Lessons<'py>> {
    let c = data::builtin().map_err(bad)?;
    let l = Limits {
        delay,
        slip_permille: 0,
    };
    let (mut obs, mut acts) = (Vec::new(), Vec::new());
    for r in &replays {
        let r = Replay::parse(r).map_err(bad)?;
        let (o, a) = env::lesson(&c, &l, &r).map_err(bad)?;
        obs.extend(o);
        acts.extend(a.into_iter().flatten());
    }
    let n = obs.len() / env::OBS;
    Ok((
        Array2::from_shape_vec((n, env::OBS), obs)
            .map_err(bad)?
            .into_pyarray(py),
        Array2::from_shape_vec((n, env::ACTIONS.len()), acts)
            .map_err(bad)?
            .into_pyarray(py),
    ))
}

/// 시드마다 규칙 봇의 기록(JSON). 네 갈래로 나눠 돈다.
#[pyfunction]
fn rule_replays(py: Python<'_>, seeds: Vec<u64>, delay: usize) -> PyResult<Vec<String>> {
    let c = data::builtin().map_err(bad)?;
    let one = |s: &u64| -> Result<String, String> {
        let mut b = run::make_bot("rule", *s, delay)?;
        let r = run::fight(&c, *s, b.as_mut(), "rule").1;
        serde_json::to_string(&r).map_err(|e| e.to_string())
    };
    let part = seeds.len().div_ceil(4).max(1);
    py.detach(|| {
        std::thread::scope(|sc| {
            let hs: Vec<_> = seeds
                .chunks(part)
                .map(|p| sc.spawn(|| p.iter().map(one).collect::<Result<Vec<_>, _>>()))
                .collect();
            let mut out = Vec::new();
            for h in hs {
                out.extend(h.join().map_err(|_| "봇이 멈춤".to_string())??);
            }
            Ok(out)
        })
    })
    .map_err(|e: String| bad(e))
}

/// 같은 시드에서 규칙 봇이 낸 결과: (이김, 맞은 횟수, 틱)
#[pyfunction]
fn rule_bot(seeds: Vec<u64>, delay: usize) -> PyResult<Vec<(bool, u32, u32)>> {
    let c = data::builtin().map_err(bad)?;
    seeds
        .iter()
        .map(|s| {
            let mut b = run::make_bot("rule", *s, delay).map_err(bad)?;
            let f = run::fight(&c, *s, b.as_mut(), "rule").0;
            Ok((f.boss_hp == 0, f.hits_taken, f.ticks))
        })
        .collect()
}

/// 기록의 입력을 보지도 않고 다른 시드에 그대로 튼다. 시드마다 이겼는지 돌려준다.
#[pyfunction]
fn blind(replay: &str, seeds: Vec<u64>) -> PyResult<Vec<bool>> {
    let c = data::builtin().map_err(bad)?;
    let r = Replay::parse(replay).map_err(bad)?;
    let l = Limits {
        delay: 0,
        slip_permille: 0,
    };
    Ok(seeds
        .iter()
        .map(|s| {
            let mut e = env::Env::new(&c, gt_core::State::new(&c, *s), 0, None);
            r.iter_inputs().for_each(|i| {
                e.tick(&c, &l, i);
            });
            e.state.outcome == Some(gt_core::Outcome::Win)
        })
        .collect())
}

#[pymodule]
fn gt_env(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Batch>()?;
    m.add_function(wrap_pyfunction!(feed, m)?)?;
    m.add_function(wrap_pyfunction!(rule_bot, m)?)?;
    m.add_function(wrap_pyfunction!(blind, m)?)?;
    m.add_function(wrap_pyfunction!(lessons, m)?)?;
    m.add_function(wrap_pyfunction!(rule_replays, m)?)?;
    m.add("OBS", env::OBS)?;
    m.add("ACTIONS", env::ACTIONS.to_vec())?;
    m.add("HOLD", env::HOLD)?;
    Ok(())
}
