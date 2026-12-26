//! 소리는 모두 식으로 만든다. 녹음이나 음악 파일을 쓰지 않는다.
use std::f32::consts::TAU;

use bevy::prelude::*;
use gt_core::{Content, Event, Outcome, content::Effect};

const RATE: u32 = 44_100;

#[derive(Resource)]
pub struct Bank {
    jump: Handle<AudioSource>,
    dash: Handle<AudioSource>,
    swing: Handle<AudioSource>,
    strong: Handle<AudioSource>,
    clank: Handle<AudioSource>,
    flare: Handle<AudioSource>,
    chime: Handle<AudioSource>,
    snare: Handle<AudioSource>,
    fall: Handle<AudioSource>,
    ouch: Handle<AudioSource>,
    glass: Handle<AudioSource>,
    cues: Vec<Handle<AudioSource>>,
    steam: Handle<AudioSource>,
    blow: Handle<AudioSource>,
    plant: Handle<AudioSource>,
    win: Handle<AudioSource>,
    lose: Handle<AudioSource>,
}

fn wav(sec: f32, f: impl Fn(f32) -> f32) -> AudioSource {
    let n = (sec * RATE as f32) as u32;
    let mut b = Vec::with_capacity(44 + n as usize * 2);
    b.extend(b"RIFF");
    b.extend((36 + n * 2).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(RATE.to_le_bytes());
    b.extend((RATE * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend((n * 2).to_le_bytes());
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        // 끝에서 뚝 끊기는 소리가 나지 않게 줄인다.
        let tail = ((sec - t) / 0.01).min(1.0);
        b.extend(((f(t) * tail).clamp(-1.0, 1.0) * 30_000.0).to_le_bytes_i16());
    }
    AudioSource { bytes: b.into() }
}

trait Pcm {
    fn to_le_bytes_i16(self) -> [u8; 2];
}
impl Pcm for f32 {
    fn to_le_bytes_i16(self) -> [u8; 2] {
        (self as i16).to_le_bytes()
    }
}

fn noise(t: f32) -> f32 {
    let x = ((t * RATE as f32) as u32).wrapping_mul(0x9E37_79B1);
    ((x ^ (x >> 15)).wrapping_mul(0x85EB_CA77) >> 16) as f32 / 32_768.0 - 1.0
}
fn sine(f: f32, t: f32) -> f32 {
    (TAU * f * t).sin()
}
/// from에서 to로 미끄러지는 음
fn glide(from: f32, to: f32, sec: f32, t: f32) -> f32 {
    (TAU * (from * t + (to - from) * t * t / (2.0 * sec))).sin()
}
fn notes(list: &'static [f32], each: f32) -> impl Fn(f32) -> f32 {
    move |t| {
        let i = ((t / each) as usize).min(list.len() - 1);
        let u = t - i as f32 * each;
        (sine(list[i], u) + 0.35 * sine(list[i] * 2.0, u)) * (-u * 7.0).exp() * 0.32
    }
}

pub fn load(mut commands: Commands, mut a: ResMut<Assets<AudioSource>>) {
    commands.insert_resource(Bank {
        jump: a.add(wav(0.10, |t| glide(280.0, 520.0, 0.10, t) * 0.16)),
        dash: a.add(wav(0.16, |t| noise(t) * (-t * 22.0).exp() * 0.22)),
        swing: a.add(wav(0.09, |t| {
            noise(t) * (t * 30.0).min(1.0) * (-t * 30.0).exp() * 0.14
        })),
        strong: a.add(wav(0.40, |t| {
            (glide(120.0, 260.0, 0.4, t) * 0.3 + noise(t) * 0.12) * (-t * 4.0).exp()
        })),
        clank: a.add(wav(0.16, |t| {
            (sine(610.0, t) + 0.6 * sine(1_487.0, t) + 0.4 * sine(2_213.0, t))
                * (-t * 28.0).exp()
                * 0.20
        })),
        // 큰불, 버프와 물약, 상태이상과 바인드, 쓰러짐
        flare: a.add(wav(0.8, |t| {
            (glide(90.0, 40.0, 0.8, t) * 0.4 + noise(t) * 0.26) * (-t * 3.5).exp()
        })),
        chime: a.add(wav(0.5, notes(&[523.0, 784.0, 1_047.0], 0.09))),
        snare: a.add(wav(0.35, |t| {
            (glide(700.0, 160.0, 0.35, t) * 0.22 + noise(t) * 0.05) * (-t * 6.0).exp()
        })),
        fall: a.add(wav(0.7, notes(&[262.0, 208.0, 156.0], 0.2))),
        ouch: a.add(wav(0.28, |t| {
            (glide(300.0, 90.0, 0.28, t).signum() * 0.18 + noise(t) * 0.10) * (-t * 7.0).exp()
        })),
        glass: a.add(wav(0.45, |t| {
            (sine(1_320.0, t) + 0.5 * sine(2_790.0, t)) * (-t * 9.0).exp() * 0.24
        })),
        // 패턴마다 다른 두 음. 눈으로 보기 전에 귀로도 구분할 수 있게 한다.
        cues: [
            &[392.0f32, 330.0][..],
            &[262.0, 523.0],
            &[196.0, 208.0],
            &[147.0, 147.0],
            &[659.0, 784.0],
            &[440.0, 415.0, 440.0],
            &[330.0, 247.0],
            &[175.0, 233.0],
            &[277.0, 262.0, 247.0],
            &[131.0, 262.0, 131.0, 262.0],
        ]
        .into_iter()
        .map(|n| a.add(wav(0.36, notes(n, 0.14))))
        .collect(),
        // 풀무나 고무줄을 당기는 소리, 바닥에 세우는 소리
        blow: a.add(wav(0.5, |t| {
            noise(t) * (t * 9.0).min(1.0) * (-t * 5.0).exp() * 0.2
                + glide(140.0, 260.0, 0.5, t) * (-t * 6.0).exp() * 0.1
        })),
        plant: a.add(wav(0.3, |t| {
            (glide(210.0, 90.0, 0.3, t) * 0.32 + sine(660.0, t) * 0.1) * (-t * 12.0).exp()
        })),
        steam: a.add(wav(0.9, |t| {
            noise(t) * (t * 6.0).min(1.0) * (-t * 3.0).exp() * 0.26
        })),
        win: a.add(wav(1.3, notes(&[330.0, 415.0, 494.0, 622.0, 659.0], 0.16))),
        lose: a.add(wav(1.0, notes(&[294.0, 262.0, 220.0, 175.0], 0.2))),
    });
}

impl Bank {
    pub fn of(&self, c: &Content, e: &Event) -> Option<&Handle<AudioSource>> {
        Some(match e {
            Event::Jump | Event::DoubleJump | Event::UpJump => &self.jump,
            Event::Dash | Event::Teleport => &self.dash,
            Event::Skill { skill } => {
                let k = &c.job.skills[*skill as usize];
                match k.effects.first()? {
                    Effect::Hit { .. } if k.repeat || k.charges > 1 => &self.swing,
                    Effect::Hit { .. } if k.hold.is_some() => &self.blow,
                    Effect::Hit { .. } if k.gauge > 0 => &self.flare,
                    Effect::Hit { .. } => &self.strong,
                    Effect::Shield { .. } | Effect::Invuln { .. } => &self.glass,
                    Effect::Buff { .. } => &self.chime,
                    Effect::Bind { .. } => &self.swing,
                    Effect::Place { .. } => &self.plant,
                }
            }
            Event::Potion | Event::Respawn => &self.chime,
            Event::ShieldBlock { .. } => &self.glass,
            Event::PlayerHit { .. } | Event::Touch { .. } => &self.ouch,
            Event::Cleanse => &self.glass,
            Event::Status { .. } | Event::Bind { .. } => &self.snare,
            Event::Down { .. } => &self.fall,
            Event::BossHit { .. } => &self.clank,
            Event::Telegraph { pattern } => self.cues.get(*pattern as usize % self.cues.len())?,
            Event::Overheat | Event::Phase { .. } => &self.steam,
            Event::End {
                outcome: Outcome::Win,
            } => &self.win,
            Event::End { .. } => &self.lose,
        })
    }
}
