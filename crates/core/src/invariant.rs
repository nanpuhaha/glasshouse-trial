use crate::{Content, State, geom::px, state::BossMode};

/// 어떤 입력에도 깨지면 안 되는 조건.
pub fn check(c: &Content, s: &State) -> Result<(), String> {
    let (p, b, j) = (&s.player, &s.boss, &c.job);
    let ck = |ok: bool, m: &dyn Fn() -> String| if ok { Ok(()) } else { Err(m()) };
    ck((0..=j.hp).contains(&p.hp), &|| {
        format!("등불잡이 체력 {}", p.hp)
    })?;
    ck((0..=c.boss.hp).contains(&b.hp), &|| {
        format!("보스 체력 {}", b.hp)
    })?;
    ck((0..=px(c.stage.width - j.w)).contains(&p.x), &|| {
        format!("벽 통과 x={}", p.x)
    })?;
    ck((0..=px(c.stage.ceiling - j.h)).contains(&p.y), &|| {
        format!("바닥이나 천장 통과 y={}", p.y)
    })?;
    let (lo, hi) = (
        px(c.boss.margin),
        px(c.stage.width - c.boss.margin - c.boss.w),
    );
    ck((lo..=hi).contains(&b.x), &|| {
        format!("보스가 자리를 벗어남 x={}", b.x)
    })?;
    for (name, v, max) in [
        ("dash", p.dash, j.dash.ticks),
        ("dash_cd", p.dash_cd, j.dash.cooldown),
        ("shield", p.shield, j.shield.ticks),
        ("shield_cd", p.shield_cd, j.shield.cooldown),
        ("teleport_cd", p.teleport_cd, j.teleport.cooldown),
        ("strong_cd", p.strong_cd, j.strong.cooldown),
        ("attack_cd", p.attack_cd, j.attack.cooldown),
        ("invuln", p.invuln, j.hurt_invuln.max(j.block_invuln)),
    ] {
        ck((0..=max).contains(&v), &|| {
            format!("{name}={v}, 범위 0~{max}")
        })?;
    }
    ck(p.facing.abs() == 1, &|| format!("facing={}", p.facing))?;
    ck(s.hazards.len() <= 64, &|| {
        format!("공격이 {}개로 쌓임", s.hazards.len())
    })?;
    ck(b.casts <= c.boss.overheat.every, &|| {
        format!("과열 없이 {}번 공격", b.casts)
    })?;
    if let BossMode::Cast { pattern, .. } = b.mode {
        ck((pattern as usize) < c.boss.patterns.len(), &|| {
            format!("없는 패턴 {pattern}")
        })?;
    }
    ck(s.tick <= c.stage.time_limit, &|| {
        format!("끝나지 않는 전투 tick={}", s.tick)
    })?;
    let over = p.hp == 0 || b.hp == 0 || s.tick >= c.stage.time_limit;
    ck(over == s.outcome.is_some(), &|| {
        format!("끝남 표시가 어긋남 {:?}", s.outcome)
    })
}
