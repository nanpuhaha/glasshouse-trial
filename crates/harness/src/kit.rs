//! 도전 설정: 직업, 장비, 난이도. 고른 값을 기본 데이터에 더해 한 판의 데이터를 만든다.
use std::path::Path;

use gt_core::{
    Content,
    content::{Damage, Job, Spec},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kit {
    pub gear: Vec<Slot>,
    pub levels: Vec<Level>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slot {
    pub slot: String,
    pub options: Vec<Gear>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gear {
    pub name: String,
    pub note: String,
    #[serde(default)]
    pub add: Bonus,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bonus {
    pub hp: i32,
    pub mp: i32,
    pub attack_speed: i32,
    pub speed: i32,
    pub jump: i32,
    pub attack: i32,
    pub stat: i32,
    pub damage: i32,
    pub boss_damage: i32,
    pub final_damage: i32,
    pub crit_rate: i32,
    pub crit_damage: i32,
    pub ignore_defense: i32,
    pub cooldown_cut: i32,
    pub cooldown_flat: i32,
    pub buff_time: i32,
    pub stance: i32,
    pub grip: i32,
    pub status_resist: i32,
}

/// 비율은 모두 천분율
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    pub name: String,
    pub note: String,
    pub boss_hp: i32,
    pub boss_damage: i32,
    pub telegraph: i32,
    pub gap: i32,
    pub lives: i32,
}

/// 고른 번호들. 기록에 함께 저장되어, 나중에도 같은 조건으로 다시 볼 수 있다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Loadout {
    pub job: u8,
    /// 무기, 외투, 장화, 장신구, 몸놀림
    pub gear: [u8; 5],
    pub level: u8,
}

impl Default for Loadout {
    fn default() -> Self {
        Loadout {
            job: 0,
            gear: [0, 0, 0, 0, FIT],
            level: 1,
        }
    }
}

/// 기본 몸놀림: 이동 속도 160
const FIT: u8 = 2;

impl Loadout {
    /// 장비를 아무것도 더하지 않은 몸. 시나리오가 이 수치로 돈다.
    pub const PLAIN: Loadout = Loadout {
        job: 0,
        gear: [0; 5],
        level: 1,
    };

    /// 저장해 둔 설정. 없거나 읽을 수 없으면 기본 설정이다.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| e.to_string())
    }
}

/// 기본 데이터와 고를 수 있는 것들. 증거 폴더에서 읽은 데이터처럼 이미 굳은 것이면 kit이 없다.
#[derive(Clone, Debug)]
pub struct Book {
    pub base: Content,
    pub jobs: Vec<Job>,
    pub kit: Option<Kit>,
}

impl Book {
    pub fn fixed(base: Content) -> Self {
        Book {
            base,
            jobs: Vec::new(),
            kit: None,
        }
    }

    /// 고른 대로 만든 한 판의 데이터
    pub fn fit(&self, l: &Loadout) -> Result<Content, String> {
        let mut c = self.base.clone();
        let Some(kit) = &self.kit else {
            return Ok(c);
        };
        c.job = self
            .jobs
            .get(l.job as usize)
            .ok_or_else(|| format!("없는 직업 번호 {}", l.job))?
            .clone();
        for (slot, n) in kit.gear.iter().zip(l.gear) {
            let g = slot
                .options
                .get(n as usize)
                .ok_or_else(|| format!("{}에 없는 장비 번호 {n}", slot.slot))?;
            wear(&mut c.spec, &g.add);
        }
        let v = kit
            .levels
            .get(l.level as usize)
            .ok_or_else(|| format!("없는 난이도 번호 {}", l.level))?;
        hasten(&mut c);
        harden(&mut c, v);
        c.validate()?;
        Ok(c)
    }

    pub fn describe(&self, l: &Loadout) -> String {
        let Some(kit) = &self.kit else {
            return "고정된 데이터".into();
        };
        let mut s = vec![
            self.jobs.get(l.job as usize).map_or("?", |j| &j.name),
            kit.levels.get(l.level as usize).map_or("?", |v| &v.name),
        ];
        let usual = Loadout::default().gear;
        for ((slot, n), u) in kit.gear.iter().zip(l.gear).zip(usual) {
            if n != u
                && let Some(g) = slot.options.get(n as usize)
            {
                s.push(&g.name);
            }
        }
        s.join(", ")
    }

    /// 번호를 하나 앞뒤로 돌린다. row 0은 직업, 마지막은 난이도, 그 사이는 장비
    pub fn turn(&self, l: &mut Loadout, row: usize, by: i32) {
        let Some(kit) = &self.kit else { return };
        let step = |v: u8, n: usize| (v as i32 + by).rem_euclid(n.max(1) as i32) as u8;
        match row {
            0 => l.job = step(l.job, self.jobs.len()),
            r if r <= kit.gear.len() => {
                l.gear[r - 1] = step(l.gear[r - 1], kit.gear[r - 1].options.len())
            }
            _ => l.level = step(l.level, kit.levels.len()),
        }
    }
}

fn wear(s: &mut Spec, b: &Bonus) {
    s.hp += b.hp;
    s.mp += b.mp;
    s.attack_speed = (s.attack_speed + b.attack_speed).min(400);
    s.speed += b.speed;
    s.jump += b.jump;
    s.attack += b.attack;
    s.stat += b.stat;
    s.damage += b.damage;
    s.boss_damage += b.boss_damage;
    s.crit_rate = (s.crit_rate + b.crit_rate).min(1000);
    s.crit_damage += b.crit_damage;
    s.cooldown_cut += b.cooldown_cut;
    s.cooldown_flat += b.cooldown_flat;
    s.buff_time += b.buff_time;
    s.stance = (s.stance + b.stance).min(1000);
    s.grip += b.grip;
    s.status_resist += b.status_resist;
    // 최종 데미지와 방어 무시는 더하지 않고 차례로 곱한다.
    if b.final_damage != 0 {
        s.final_damage.push(b.final_damage);
    }
    if b.ignore_defense != 0 {
        s.ignore_defense.push(b.ignore_defense);
    }
}

/// 공격 속도만큼 스킬의 선딜과 후딜을 줄인다. 판정 시간과 누르는 시간은 그대로다.
fn hasten(c: &mut Content) {
    let by = |t: i32| t * 1000 / (1000 + c.spec.attack_speed);
    for k in &mut c.job.skills {
        if k.instant {
            continue;
        }
        let after = k.cancel_at - k.startup;
        k.startup = by(k.startup).max(2);
        k.recovery = by(k.recovery).max(1);
        k.cancel_at = k.startup + by(after).max(1);
    }
}

fn harden(c: &mut Content, v: &Level) {
    let by = |x: i32, p: i32| (x as i64 * p as i64 / 1000) as i32;
    c.rules.lives = v.lives;
    c.boss.hp = by(c.boss.hp, v.boss_hp);
    for ph in &mut c.boss.phases {
        ph.telegraph = by(ph.telegraph, v.telegraph);
        ph.gap = by(ph.gap, v.gap).max(1);
    }
    for p in &mut c.boss.patterns {
        p.recover = by(p.recover, v.gap);
        for a in &mut p.attacks {
            a.damage = match a.damage {
                Damage::Fixed(n) => Damage::Fixed(by(n, v.boss_damage)),
                Damage::Percent(n) => Damage::Percent(by(n, v.boss_damage).min(1000)),
                Damage::Kill => Damage::Kill,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data;

    #[test]
    fn every_choice_makes_a_valid_fight() {
        let b = data::book().unwrap();
        let kit = b.kit.clone().unwrap();
        for job in 0..b.jobs.len() as u8 {
            for level in 0..kit.levels.len() as u8 {
                for slot in 0..5 {
                    for n in 0..kit.gear[slot].options.len() as u8 {
                        let mut l = Loadout {
                            job,
                            level,
                            ..Default::default()
                        };
                        l.gear[slot] = n;
                        b.fit(&l).unwrap_or_else(|e| panic!("{l:?}: {e}"));
                    }
                }
            }
        }
    }

    #[test]
    fn choices_change_the_numbers_they_name() {
        let b = data::book().unwrap();
        let plain = b.fit(&Loadout::default()).unwrap();
        let hard = b
            .fit(&Loadout {
                job: 1,
                gear: [1, 1, 3, 1, 0],
                level: 3,
            })
            .unwrap();
        assert_eq!(hard.job.name, "새총지기");
        assert_eq!(hard.spec.attack, plain.spec.attack + 14);
        assert_eq!(hard.spec.hp, plain.spec.hp + 300);
        assert_eq!((hard.spec.stance, hard.spec.grip), (0, 500));
        assert_eq!((plain.spec.speed, plain.spec.stance), (1600, 1000));
        assert_eq!(hard.rules.lives, 1);
        assert!(hard.boss.hp > plain.boss.hp);
        assert_ne!(data::version(&hard), data::version(&plain));
    }

    #[test]
    fn turning_goes_around() {
        let b = data::book().unwrap();
        let mut l = Loadout::default();
        b.turn(&mut l, 0, -1);
        assert_eq!(l.job as usize, b.jobs.len() - 1);
        for _ in 0..b.kit.as_ref().unwrap().gear[0].options.len() {
            b.turn(&mut l, 1, 1);
        }
        assert_eq!(l.gear[0], 0);
        b.turn(&mut l, 6, 1);
        assert_eq!(l.level, 2);
    }
}
