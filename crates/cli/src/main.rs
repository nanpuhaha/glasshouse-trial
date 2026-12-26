//! 결과는 표준 출력에 JSON으로, 문제는 실패 코드로 알린다.
//! 0 통과, 1 검사 실패, 2 사용법이나 파일 오류.
use std::{
    path::{Path, PathBuf},
    process::ExitCode,
    time::Instant,
};

use clap::{Args, Parser, Subcommand};
use gt_core::{Content, State, step};
use gt_harness::{Book, Loadout, Replay, data, diff::diff, evidence, lab, run, scenario};
use serde_json::{Value, json};

#[derive(Parser)]
#[command(name = "gt", about = "보스전 훈련 게임을 화면 없이 돌리고 확인한다")]
struct Cli {
    /// 데이터 폴더나 증거 폴더의 content.json. 없으면 실행 파일에 든 기본값을 쓴다.
    #[arg(long, global = true)]
    data: Option<PathBuf>,
    /// 실패 증거를 남길 폴더
    #[arg(long, global = true, default_value = "evidence")]
    evidence: PathBuf,
    /// 직업, 무기, 외투, 장화, 장신구, 난이도, 몸놀림의 번호. 몸놀림은 빼도 된다. 예: 1,1,0,2,0,2
    #[arg(long, global = true)]
    loadout: Option<String>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// 시나리오나 시드 묶음을 돌린다
    Run(RunArgs),
    /// 원하는 틱의 상태를 읽거나 두 틱의 차이를 본다
    State(StateArgs),
    /// 기록을 다시 돌려 처음 달라진 틱을 찾는다
    Replay {
        /// 기록 파일이나 폴더
        #[arg(required = true)]
        paths: Vec<PathBuf>,
    },
    /// 기록 한 판에서 무엇으로 때리고 무엇에 맞았는지 센다
    Tally { replay: PathBuf },
    /// 전략이 다른 봇들을 같은 시드에서 견줘 순위를 매긴다
    Lab {
        #[arg(long, default_value = "0..40")]
        seeds: String,
        /// 늦게 보는 틱
        #[arg(long, default_value_t = 18)]
        delay: usize,
        /// 새 판단 대신 하던 동작을 이어 갈 확률(천분율)
        #[arg(long, default_value_t = 500)]
        slip: u32,
        /// 전략마다 가장 잘한 판을 저장할 폴더
        #[arg(long)]
        save: Option<PathBuf>,
    },
    /// 원하는 틱의 화면을 PNG로 저장한다. GPU가 필요 없다
    Shot(ShotArgs),
}

#[derive(Args)]
struct ShotArgs {
    #[arg(long)]
    replay: PathBuf,
    #[arg(long)]
    at: u32,
    #[arg(long, short)]
    out: PathBuf,
    #[arg(long)]
    no_ui: bool,
    #[arg(long)]
    no_background: bool,
    /// 판정 사각형을 겹쳐 그린다
    #[arg(long)]
    boxes: bool,
    /// 이 그림과 비교해 다른 픽셀의 비율을 낸다
    #[arg(long)]
    compare: Option<PathBuf>,
    /// 다른 픽셀이 백만 개 가운데 이만큼을 넘으면 실패한다
    #[arg(long, default_value_t = 500)]
    max_ppm: u64,
}

#[derive(Args)]
struct RunArgs {
    /// 시나리오 파일이나 폴더
    #[arg(long, conflicts_with = "bot")]
    scenario: Option<PathBuf>,
    /// rule 또는 random
    #[arg(long, required_unless_present = "scenario")]
    bot: Option<String>,
    /// "0..100"처럼 시작 포함, 끝 제외
    #[arg(long, default_value = "0..20")]
    seeds: String,
    /// 봇이 보스와 공격을 늦게 보는 틱
    #[arg(long, default_value_t = 12)]
    delay: usize,
    /// 판마다의 결과도 낸다
    #[arg(long)]
    each: bool,
    /// 기록을 저장할 폴더
    #[arg(long)]
    save: Option<PathBuf>,
    /// 이 파일의 기준과 요약이 다르면 실패한다
    #[arg(long)]
    baseline: Option<PathBuf>,
}

#[derive(Args)]
struct StateArgs {
    #[arg(long)]
    replay: PathBuf,
    /// 넣은 입력 수. 0이면 시작 상태.
    #[arg(long)]
    at: u32,
    /// 주면 at과 until의 차이만 낸다
    #[arg(long)]
    until: Option<u32>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match go(&cli) {
        Ok((v, ok)) => {
            println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(e) => {
            eprintln!("{}", json!({ "error": e }));
            ExitCode::from(2)
        }
    }
}

fn go(cli: &Cli) -> Result<(Value, bool), String> {
    let book = match &cli.data {
        Some(d) => data::load(d)?,
        None => data::book()?,
    };
    let pick = loadout(cli)?;
    let c = book.fit(&pick)?;
    match &cli.cmd {
        Cmd::Run(a) => match &a.scenario {
            // 시나리오는 장비를 더하지 않은 수치로 적혀 있다.
            Some(p) => {
                let plain = if cli.loadout.is_none() {
                    book.fit(&Loadout::PLAIN)?
                } else {
                    c
                };
                run_scenarios(cli, &plain, p, a.save.as_deref())
            }
            None => run_bot(cli, &c, pick, a),
        },
        Cmd::State(a) => state(&book, a),
        Cmd::Replay { paths } => replay(cli, &book, paths),
        Cmd::Tally { replay } => count(&book, replay),
        Cmd::Shot(a) => shot(&book, a),
        Cmd::Lab {
            seeds: s,
            delay,
            slip,
            save,
        } => {
            let h = lab::Human {
                delay: *delay,
                slip: *slip,
            };
            compare(&book, &c, pick, s, h, save.as_deref())
        }
    }
}

/// "직업,무기,외투,장화,장신구,난이도" 번호. 뒤에 몸놀림을 더 적을 수 있다
fn loadout(cli: &Cli) -> Result<Loadout, String> {
    let Some(t) = &cli.loadout else {
        return Ok(Loadout::default());
    };
    let n: Vec<u8> = t.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let (n, fit) = match n[..] {
        [.., fit] if n.len() == 7 => (&n[..6], fit),
        _ => (&n[..], Loadout::default().gear[4]),
    };
    let [job, a, b, c, d, level] = n[..] else {
        return Err(format!("--loadout은 번호 여섯 개나 일곱 개: {t}"));
    };
    Ok(Loadout {
        job,
        gear: [a, b, c, d, fit],
        level,
    })
}

fn count(book: &Book, path: &Path) -> Result<(Value, bool), String> {
    let r = Replay::load(path)?;
    let c = book.fit(&r.loadout)?;
    let t = gt_harness::tally::of(&c, &r)?;
    let skills: Vec<_> = t
        .best_skills()
        .into_iter()
        .map(|(i, d)| json!({"id": c.job.skills[i].id, "record": d}))
        .collect();
    let patterns: Vec<_> = t
        .worst_patterns()
        .into_iter()
        .map(|(i, f)| json!({"id": c.boss.patterns[i].id, "record": f}))
        .collect();
    let v = json!({
        "ticks": t.ticks, "damage": t.total, "skills": skills, "patterns": patterns,
        "touches": t.touches,
        "touch_damage": t.touch_damage,
        "buffed_permille": gt_harness::Tally::permille(t.buffed, t.total),
        "open_permille": gt_harness::Tally::permille(t.open, t.total),
    });
    Ok((v, true))
}

fn compare(
    book: &Book,
    c: &Content,
    l: Loadout,
    range: &str,
    h: lab::Human,
    save: Option<&Path>,
) -> Result<(Value, bool), String> {
    let rows = lab::compare(c, l, seeds(range)?, h);
    if let Some(d) = save {
        for r in &rows {
            if let Some(b) = &r.best {
                b.save(&d.join(format!("{}.json", r.name)))?;
            }
        }
    }
    Ok((
        json!({ "loadout": book.describe(&l), "seeds": range, "delay": h.delay, "slip": h.slip, "strategies": rows }),
        true,
    ))
}

fn run_scenarios(
    cli: &Cli,
    c: &Content,
    path: &Path,
    save: Option<&Path>,
) -> Result<(Value, bool), String> {
    let mut out = Vec::new();
    let mut ok = true;
    for sc in scenario::load_all(path)? {
        let (rep, rec, used) = scenario::run(c, &sc)?;
        if let Some(d) = save {
            rec.save(&d.join(format!("{}.json", out.len())))?;
        }
        let mut v = json!(rep);
        if !rep.ok {
            ok = false;
            let dir = evidence::write(
                &cli.evidence,
                &format!("scenario-{}", sc.name),
                &used,
                &rec,
                rec.len(),
                &rep.failures.join("; "),
                None,
            )?;
            v["evidence"] = json!(dir);
        }
        out.push(v);
    }
    let failed = out.iter().filter(|v| v["ok"] == false).count();
    Ok((
        json!({ "ok": ok, "total": out.len(), "failed": failed, "scenarios": out }),
        ok,
    ))
}

fn seeds(s: &str) -> Result<std::ops::Range<u64>, String> {
    let bad = || format!("시드 범위는 0..100처럼 적는다: {s}");
    let (a, b) = s.split_once("..").ok_or_else(bad)?;
    let r = a.parse().map_err(|_| bad())?..b.parse().map_err(|_| bad())?;
    if r.is_empty() { Err(bad()) } else { Ok(r) }
}

fn run_bot(cli: &Cli, c: &Content, pick: Loadout, a: &RunArgs) -> Result<(Value, bool), String> {
    let name = a.bot.as_deref().unwrap_or("rule");
    let clock = Instant::now();
    let mut all = Vec::new();
    let mut proofs = Vec::new();
    for seed in seeds(&a.seeds)? {
        let mut bot = run::make_bot(name, seed, a.delay)?;
        let (f, rec) = run::fight(c, seed, bot.as_mut(), name);
        let rec = rec.with(pick);
        if let Some(d) = &a.save {
            rec.save(&d.join(format!("{name}-{seed}.json")))?;
        }
        if let Some(why) = &f.broken {
            let n = format!("invariant-{name}-{seed}");
            proofs.push(evidence::write(
                &cli.evidence,
                &n,
                c,
                &rec,
                rec.len(),
                why,
                None,
            )?);
        }
        all.push(f);
    }
    let sum = json!(run::summarize(&all));
    let ticks: u64 = all.iter().map(|f| f.ticks as u64).sum();
    let mut ok = proofs.is_empty();
    let mut v = json!({
        "bot": name, "seeds": a.seeds, "delay": a.delay,
        "data_version": data::version(c),
        "summary": sum,
        "ticks_per_sec": (ticks as f64 / clock.elapsed().as_secs_f64()) as u64,
        "evidence": proofs,
    });
    if a.each {
        v["fights"] = json!(all);
    }
    if let Some(b) = &a.baseline {
        let t = std::fs::read_to_string(b).map_err(|e| format!("{}: {e}", b.display()))?;
        let want: Value = serde_json::from_str(&t).map_err(|e| e.to_string())?;
        let d = diff(&want["summary"], &v["summary"]);
        ok &= d.is_empty();
        v["baseline_diff"] = json!(d);
    }
    v["ok"] = json!(ok);
    Ok((v, ok))
}

fn state(book: &Book, a: &StateArgs) -> Result<(Value, bool), String> {
    let r = Replay::load(&a.replay)?;
    let c = &book.fit(&r.loadout)?;
    let val = |s: &State| serde_json::to_value(s).map_err(|e| e.to_string());
    let last = a.until.unwrap_or(a.at).max(a.at);
    if last > r.len() {
        return Err(format!("기록은 {}틱까지", r.len()));
    }
    let mut s = r.state_at(c, a.at)?;
    let first = val(&s)?;
    let Some(until) = a.until else {
        return Ok((first, true));
    };
    let mut events = Vec::new();
    for i in r
        .iter_inputs()
        .skip(a.at as usize)
        .take(until.saturating_sub(a.at) as usize)
    {
        for e in step(c, &mut s, i) {
            events.push(json!({ "tick": s.tick, "input": i.label(), "event": e }));
        }
    }
    Ok((
        json!({ "from": a.at, "to": until, "events": events, "changes": diff(&first, &val(&s)?) }),
        true,
    ))
}

fn replay(cli: &Cli, book: &Book, paths: &[PathBuf]) -> Result<(Value, bool), String> {
    let mut files = Vec::new();
    for p in paths {
        if p.is_dir() {
            let mut v: Vec<_> = std::fs::read_dir(p)
                .map_err(|e| format!("{}: {e}", p.display()))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "json"))
                .collect();
            v.sort();
            files.extend(v);
        } else {
            files.push(p.clone());
        }
    }
    if files.is_empty() {
        return Err("기록 파일이 없음".into());
    }
    let (mut ok, mut out) = (true, Vec::new());
    for f in files {
        let r = Replay::load(&f)?;
        let c = &book.fit(&r.loadout)?;
        let verdict = r.verify(c)?;
        let mut v = json!(verdict);
        v["file"] = json!(f);
        if !verdict.ok {
            ok = false;
            let stem = f.file_stem().unwrap_or_default().to_string_lossy();
            let bad = verdict.first_diff.unwrap_or_else(|| r.len());
            let why = "기록한 상태 해시와 다름";
            let dir = evidence::write(
                &cli.evidence,
                &format!("replay-{stem}"),
                c,
                &r,
                bad,
                why,
                None,
            )?;
            v["evidence"] = json!(dir);
        }
        out.push(v);
    }
    Ok((json!({ "ok": ok, "replays": out }), ok))
}

fn shot(book: &Book, a: &ShotArgs) -> Result<(Value, bool), String> {
    let r = Replay::load(&a.replay)?;
    let c = &book.fit(&r.loadout)?;
    if a.at > r.len() {
        return Err(format!("기록은 {}틱까지", r.len()));
    }
    let s = r.state_at(c, a.at)?;
    let o = gt_view::Options {
        ui: !a.no_ui,
        background: !a.no_background,
        boxes: a.boxes,
        ..Default::default()
    };
    let img = gt_view::raster::render(&gt_view::draw(c, &s, &s, 1.0, &o))?;
    if let Some(d) = a.out.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    img.save_png(&a.out)
        .map_err(|e| format!("{}: {e}", a.out.display()))?;
    let mut v = json!({ "out": a.out, "at": a.at });
    let mut ok = true;
    if let Some(p) = &a.compare {
        let old = gt_view::raster::load(p)?;
        let ppm = gt_view::raster::diff_ppm(&img, &old)?;
        ok = ppm <= a.max_ppm;
        v["different_ppm"] = json!(ppm);
    }
    v["ok"] = json!(ok);
    Ok((v, ok))
}
