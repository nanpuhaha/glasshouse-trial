use crate::{Content, State, geom::px, physics::height, state::BossMode};

/// 어떤 입력에도 깨지면 안 되는 조건.
pub fn check(c: &Content, s: &State) -> Result<(), String> {
    let (p, b, j) = (&s.player, &s.boss, &c.job);
    let ck = |ok: bool, m: &dyn Fn() -> String| if ok { Ok(()) } else { Err(m()) };
    ck((0..=c.spec.hp).contains(&p.hp), &|| {
        format!("등불잡이 체력 {}", p.hp)
    })?;
    ck((p.hp == 0) == (p.down > 0), &|| {
        format!("쓰러짐 표시가 어긋남 hp={} down={}", p.hp, p.down)
    })?;
    ck((0..=c.rules.lives).contains(&p.lives), &|| {
        format!("데스카운트 {}", p.lives)
    })?;
    ck((0..=c.spec.mp).contains(&p.mp), &|| format!("MP {}", p.mp))?;
    ck((0..=j.gauge_max).contains(&p.gauge), &|| {
        format!("게이지 {}", p.gauge)
    })?;
    ck((0..=c.boss.hp).contains(&b.hp), &|| {
        format!("보스 체력 {}", b.hp)
    })?;
    let half = px(j.w) / 2;
    ck((half..=px(c.stage.width) - half).contains(&p.x), &|| {
        format!("벽 통과 x={}", p.x)
    })?;
    ck((0..=px(c.stage.ceiling - j.h)).contains(&p.y), &|| {
        format!("바닥이나 천장 통과 y={}", p.y)
    })?;
    if let Some(i) = p.ground {
        let l = &c.stage.lines[i as usize];
        ck(p.y == height(l, p.x), &|| {
            format!("발판 {i}에서 떨어져 서 있음 y={}", p.y)
        })?;
        ck(p.climb.is_none(), &|| "서 있으면서 매달림".into())?;
    }
    let (lo, hi) = (
        px(c.boss.margin),
        px(c.stage.width - c.boss.margin - c.boss.w),
    );
    ck((lo..=hi).contains(&b.x), &|| {
        format!("보스가 자리를 벗어남 x={}", b.x)
    })?;
    for (k, cd) in j.skills.iter().zip(&p.skill_cd) {
        ck((0..=k.cooldown).contains(cd), &|| {
            format!("{} 쿨타임 {cd}", k.id)
        })?;
    }
    ck(p.facing.abs() == 1, &|| format!("facing={}", p.facing))?;
    ck(s.hazards.len() <= 128, &|| {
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
    let over = p.lives == 0 || b.hp == 0 || s.tick >= c.stage.time_limit;
    ck(over == s.outcome.is_some(), &|| {
        format!("끝남 표시가 어긋남 {:?}", s.outcome)
    })
}
