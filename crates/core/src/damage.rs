//! 데미지 계산. 이 게임을 위해 단순하게 정한 식이며 다른 게임의 값을 재현하지 않는다.
//!
//! 1. 힘 = 공격력 x (100 + 능력치) / 100
//! 2. 스킬 배율
//! 3. 더하는 증가: 데미지 + 보스 데미지 + 버프
//! 4. 곱하는 증가: 최종 데미지들을 차례로
//! 5. 치명타
//! 6. 방어: 보스 방어율에서 방어 무시를 차례로 뺀 나머지
//! 7. 숙련도 흔들림
use crate::{content::Spec, rng::Rng};

pub fn roll(s: &Spec, skill: i32, buff: i32, defense: i32, dice: &mut Rng) -> (i64, bool) {
    let mul = |v: i64, permille: i64| v * permille / 1000;
    let mut v = s.attack as i64 * (100 + s.stat as i64) * 10;
    v = mul(v, skill as i64);
    v = mul(v, 1000 + (s.damage + s.boss_damage + buff) as i64);
    for f in &s.final_damage {
        v = mul(v, 1000 + *f as i64);
    }
    let crit = (dice.below(1000) as i32) < s.crit_rate;
    if crit {
        v = mul(v, 1000 + s.crit_damage as i64);
    }
    let guard = s
        .ignore_defense
        .iter()
        .fold(defense as i64, |d, i| mul(d, 1000 - *i as i64));
    v = mul(v, 1000 - guard);
    v = mul(v, dice.range(s.mastery, 1000) as i64);
    // 첫 줄에서 소수 셋째 자리까지 남겨 두었다.
    ((v / 1000).max(1), crit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain() -> Spec {
        Spec {
            name: "시험".into(),
            hp: 100,
            mp: 0,
            mp_regen: 1,
            attack_speed: 0,
            speed: 1000,
            grip: 0,
            jump: 1000,
            attack: 100,
            stat: 100,
            damage: 0,
            boss_damage: 0,
            final_damage: vec![],
            crit_rate: 0,
            crit_damage: 0,
            ignore_defense: vec![],
            mastery: 1000,
            cooldown_cut: 0,
            buff_time: 0,
            cooldown_flat: 0,
            cooldown_floor: 300,
            stance: 0,
            status_resist: 0,
        }
    }

    #[test]
    fn each_step_multiplies_by_hand_computed_value() {
        let d = &mut Rng::new(1);
        let mut s = plain();
        assert_eq!(roll(&s, 1000, 0, 0, d).0, 200);
        assert_eq!(roll(&s, 2500, 0, 0, d).0, 500);
        s.damage = 200;
        s.boss_damage = 300;
        assert_eq!(
            roll(&s, 1000, 500, 0, d).0,
            400,
            "더하는 증가는 한데 모은다"
        );
        s = plain();
        s.final_damage = vec![100, 200];
        assert_eq!(roll(&s, 1000, 0, 0, d).0, 264, "최종 데미지는 서로 곱한다");
        s = plain();
        s.ignore_defense = vec![500, 500];
        assert_eq!(roll(&s, 1000, 0, 400, d).0, 180, "400 -> 200 -> 100");
        s.crit_rate = 1000;
        s.crit_damage = 500;
        assert_eq!(roll(&s, 1000, 0, 0, d), (300, true));
    }

    #[test]
    fn mastery_stays_in_range() {
        let mut s = plain();
        s.mastery = 800;
        let d = &mut Rng::new(9);
        for _ in 0..500 {
            assert!((160..=200).contains(&roll(&s, 1000, 0, 0, d).0));
        }
    }

    /// 비율을 먼저 빼고 고정값을 나중에 뺀다. 고정값만으로는 5초 밑으로 내려가지 않는다.
    #[test]
    fn cooldown_cuts_apply_in_order() {
        let mut s = plain();
        s.cooldown_cut = 100;
        s.cooldown_flat = 120;
        assert_eq!(s.cooldown(1200), 1200 * 9 / 10 - 120);
        assert_eq!(s.cooldown(400), 300);
        assert_eq!(s.cooldown(240), 216);
        assert_eq!(s.cooldown(0), 0);
    }
}
