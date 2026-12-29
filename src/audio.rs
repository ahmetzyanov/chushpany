//! Синтезированные эффекты, сэмплы и музыка играются как свой источник `Pcm`.
//! Музыка — три петли по месту действия, между ними плавный переход.
//! Громкость: общая × музыка или × эффекты, в квадрате — так ползунок ощущается ровнее.
use std::f32::consts::{PI, TAU};
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use bevy::audio::{AddAudioSource, AudioPlayer, AudioSink, AudioSinkPlayback, ChannelCount, Decodable, PlaybackSettings, Sample, SampleRate, Source, Volume};
use bevy::platform::{cell::SyncCell, time::Instant};
use bevy::prelude::*;

use crate::common::Weapon;
use crate::settings::Opt;
use crate::flow::{AppState, Paused};
use crate::synth::*;
use crate::van_sound::VanSfx;

#[derive(Message, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    Beep,
    Go,
    Jump,
    Hit,
    Cap,
    Fail,
    Win,
    Splash,
    Whoosh,
    Slash,
    Bark,
    Honk,
    Click,
    Shot(Weapon),
    FarShot(Weapon),
    Slip,
    Thud,
    Splat,
    Coin,
    /// Звонок «Табуреток»: кто сел, тот сел.
    Bell,
    // «Петарда»: топот, фитиль, лапа отлипла, взвизг перед прыжком, взрыв, одышка
    Patter,
    Hiss,
    Rip,
    Screech,
    Boom,
    Pant,
    MagOut(Weapon),
    MagIn(Weapon),
    Pull(Weapon),
    Lock(Weapon),
    HandleGun,
    CatchGun,
    Clap,
    Whistle,
    Seed,
    Gulp,
    CigarDraw,
    CigarExhale,
    /// «Не глуши»: фургон и дорога.
    Van(VanSfx),
}

/// Звук со стороны: `pan` −1 слева, 1 справа. Только для экрана, на игру не влияет.
#[derive(Message, Clone, Copy)]
pub struct SfxAt {
    pub s: Sfx,
    pub pan: f32,
    pub gain: f32,
}

const ALL: [Sfx; 50] = [
    Sfx::Clap, Sfx::Gulp, Sfx::CigarDraw, Sfx::CigarExhale, Sfx::Whistle, Sfx::Seed,
    Sfx::Bell, Sfx::Beep, Sfx::Go, Sfx::Jump, Sfx::Hit, Sfx::Cap, Sfx::Fail, Sfx::Win, Sfx::Splash,
    Sfx::Whoosh, Sfx::Slash, Sfx::Bark, Sfx::Honk, Sfx::Click, Sfx::Shot(Weapon::Pistol), Sfx::FarShot(Weapon::Pistol),
    Sfx::Shot(Weapon::Ak), Sfx::FarShot(Weapon::Ak), Sfx::Shot(Weapon::Rifle), Sfx::FarShot(Weapon::Rifle), Sfx::Slip, Sfx::Thud, Sfx::Splat, Sfx::Coin,
    Sfx::Patter, Sfx::Hiss, Sfx::Rip, Sfx::Screech, Sfx::Boom, Sfx::Pant, Sfx::HandleGun, Sfx::CatchGun,
    Sfx::MagOut(Weapon::Pistol), Sfx::MagIn(Weapon::Pistol), Sfx::Pull(Weapon::Pistol), Sfx::Lock(Weapon::Pistol),
    Sfx::MagOut(Weapon::Ak), Sfx::MagIn(Weapon::Ak), Sfx::Pull(Weapon::Ak), Sfx::Lock(Weapon::Ak),
    Sfx::MagOut(Weapon::Rifle), Sfx::MagIn(Weapon::Rifle), Sfx::Pull(Weapon::Rifle), Sfx::Lock(Weapon::Rifle),
];

#[derive(Resource)]
pub struct AudioSettings {
    pub enabled: bool,
    pub master: f32,
    pub music: f32,
    pub sfx: f32,
    pub ambient: f32,
}

impl AudioSettings {
    pub fn gain(&self, channel: f32) -> f32 {
        let x = self.master * channel;
        x * x
    }
}

// ================================================================= источник

/// Готовый звук в памяти: 16 бит, моно или стерео, один раз или по кругу.
#[derive(Asset, TypePath, Clone)]
pub struct Pcm {
    pub data: Arc<[i16]>,
    channels: u16,
    looped: bool,
}

pub struct PcmReader {
    pcm: Pcm,
    pos: usize,
}

impl Decodable for Pcm {
    type Decoder = PcmReader;
    fn decoder(&self) -> PcmReader {
        PcmReader { pcm: self.clone(), pos: 0 }
    }
}

impl Iterator for PcmReader {
    type Item = Sample;
    fn next(&mut self) -> Option<Sample> {
        if self.pos >= self.pcm.data.len() {
            if !self.pcm.looped || self.pcm.data.is_empty() {
                return None;
            }
            self.pos = 0;
        }
        self.pos += 1;
        Some(self.pcm.data[self.pos - 1] as f32 / 32768.0)
    }
}

impl Source for PcmReader {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(self.pcm.channels).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        (!self.pcm.looped).then(|| Duration::from_secs_f32(self.pcm.data.len() as f32 / (RATE as f32 * self.pcm.channels as f32)))
    }
}

// ================================================================= эффекты

/// Крошка под подошвой и разлетающиеся осколки — пачка коротких нерегулярных импульсов.
pub fn grit(seed: u32, dur: f32, fc: f32) -> Vec<f32> {
    let (mut rng, mut filter) = (Rng::new(seed), Svf::default());
    let mut amp = 1.0;
    voice(dur, |t| {
        amp *= 0.991;
        if rng.next() > 0.99 {
            amp = rng.range(0.3, 1.0);
        }
        filter.step(rng.next(), fc, 1.1).1 * amp * (1.0 - t / dur)
    })
}

/// Шум через полосовой фильтр, центр которого ведёт `fc(t)`, громкость — `amp(t)`.
pub fn swish(secs: f32, seed: u32, q: f32, fc: impl Fn(f32) -> f32, amp: impl Fn(f32) -> f32) -> Vec<f32> {
    let (mut rng, mut f) = (Rng::new(seed), Svf::default());
    voice(secs, |t| f.step(rng.next(), fc(t), q).1 * amp(t))
}

/// Язычок клаксона с расстройкой.
fn brass(f: f32, dur: f32, vib: f32) -> Vec<f32> {
    let (mut a, mut b, mut flt) = (Osc::default(), Osc(0.3), Svf::default());
    voice(dur + 0.08, |t| {
        let v = 1.0 + vib * ((t - 0.12).max(0.0) * 4.0).min(1.0) * (TAU * 5.0 * t).sin();
        let s = a.saw(f * v) + b.saw(f * v * 1.003);
        let e = env(t, dur, 0.025, 0.0, 0.08);
        flt.step(s, f * 1.8 + 700.0 * e, 0.9).0 * e
    })
}

/// Падение: синус, съезжающий от `f0` к `f1`, и глухой шум удара.
pub fn thump(f0: f32, f1: f32, decay: f32, noise: f32, noise_fc: f32) -> Vec<f32> {
    let (mut o, mut rng, mut lp) = (Osc::default(), Rng::new(11), Lp::new(noise_fc));
    voice(decay * 5.0, |t| {
        let body = o.sine(f1 + (f0 - f1) * (-t / (decay * 0.5)).exp()) * (-t / decay).exp();
        body + lp.step(rng.next()) * noise * (-t / (decay * 0.4)).exp()
    })
}

fn sample(bytes: &[u8]) -> Vec<f32> {
    bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.).collect()
}

macro_rules! gun_sample {
    ($gun:expr, $suffix:literal) => {
        sample(match $gun {
            Weapon::Pistol => include_bytes!(concat!("../assets/audio/pistol", $suffix, ".pcm")),
            Weapon::Ak => include_bytes!(concat!("../assets/audio/ak", $suffix, ".pcm")),
            Weapon::Rifle => include_bytes!(concat!("../assets/audio/rifle", $suffix, ".pcm")),
            Weapon::Knife => &[],
        })
    };
}

/// Звук и его громкость «на слух» (среднеквадратичное по 50 мс).
fn synth(s: Sfx) -> (Vec<f32>, f32) {
    let mut v = vec![];
    match s {
        // Sound, моно s16le на частоте RATE. Чужие выстрелы тише.
        Sfx::Shot(gun) => (gun_sample!(gun, ""), 0.14),
        Sfx::FarShot(gun) => (gun_sample!(gun, ""), 0.14 * 0.29),
        Sfx::MagOut(gun) => (gun_sample!(gun, "_out"), 0.078),
        Sfx::MagIn(gun) => (gun_sample!(gun, "_in"), 0.105),
        Sfx::Pull(gun) => (gun_sample!(gun, "_pull"), 0.065),
        Sfx::Lock(gun) => (gun_sample!(gun, "_lock"), 0.11),
        Sfx::Van(s) => crate::van_sound::synth(s, 0),
        Sfx::HandleGun => (sample(include_bytes!("../assets/audio/handle.pcm")), 0.035),
        Sfx::CatchGun => (sample(include_bytes!("../assets/audio/catch.pcm")), 0.073),
        Sfx::Beep => {
            add(&mut v, &cowbell(hz(81.0), 0.042), 0.0, 0.65);
            add(&mut v, &thump(320.0, 134.0, 0.032, 0.4, 3400.0), 0.0, 1.0);
            (v, 0.15)
        }
        Sfx::Go => {
            add(&mut v, &kick(1.0), 0.0, 1.0);
            add(&mut v, &cowbell(hz(86.0), 0.105), 0.0, 0.6);
            add(&mut v, &cowbell(hz(93.0), 0.08), 0.085, 0.35);
            (room(v, 0.32, 0.38), 0.22)
        }
        Sfx::Jump => {
            add(&mut v, &thump(185.0, 81.0, 0.034, 1.3, 1250.0), 0.0, 1.0);
            add(&mut v, &swish(0.19, 15, 0.85, |t| 520.0 + 8700.0 * t, |t| env(t, 0.08, 0.055, 0.0, 0.11)), 0.01, 0.77);
            (v, 0.125)
        }
        Sfx::Hit => {
            add(&mut v, &thump(265.0, 72.0, 0.065, 1.1, 3100.0), 0.0, 1.0);
            add(&mut v, &grit(12, 0.065, 2600.0), 0.009, 1.4);
            (room(v, 0.21, 0.22), 0.21)
        }
        // Крышка подскакивает на ребре. У покупки слышна ещё и защёлка.
        Sfx::Cap | Sfx::Coin => {
            for (t, f, gain) in [(0.0, 1310.0, 1.0), (0.057, 1660.0, 0.62), (0.093, 1290.0, 0.34)] {
                add(&mut v, &cowbell(f, 0.033), t, gain);
            }
            if s == Sfx::Coin {
                add(&mut v, &thump(440.0, 160.0, 0.025, 1.6, 4100.0), 0.0, 1.0);
                add(&mut v, &cowbell(1975.0, 0.065), 0.135, 0.75);
            }
            (room(v, 0.24, 0.26), 0.135)
        }
        Sfx::Bell => {
            for i in 0..8 {
                add(&mut v, &cowbell(925.0 + (i % 2) as f32 * 62.0, 0.086), i as f32 * 0.047, 0.7);
            }
            (room(v, 0.48, 0.45), 0.17)
        }
        Sfx::Fail => {
            add(&mut v, &bass(110.0, 32.0, 0.28), 0.0, 0.85);
            add(&mut v, &thump(140.0, 42.0, 0.13, 1.4, 1300.0), 0.27, 1.0);
            add(&mut v, &grit(63, 0.24, 900.0), 0.27, 0.9);
            (room(v, 0.39, 0.52), 0.17)
        }
        Sfx::Win => {
            for (at, note) in [(0.0, 74.0), (0.105, 77.0), (0.21, 81.0), (0.42, 86.0)] {
                add(&mut v, &cowbell(hz(note), 0.124), at, 0.53);
            }
            add(&mut v, &kick(1.0), 0.0, 1.0);
            add(&mut v, &bass(hz(38.0), hz(50.0), 0.43), 0.42, 0.85);
            (room(v, 0.32, 0.56), 0.21)
        }
        Sfx::Splash | Sfx::Splat => {
            let wet = s == Sfx::Splash;
            let dur = if wet { 0.48 } else { 0.17 };
            add(&mut v, &thump(210.0, 63.0, dur * 0.21, 1.4, 1400.0), 0.0, 1.0);
            add(&mut v, &swish(dur, 21, 0.68, |t| 360.0 + 2600.0 * (-4.0 * t / dur).exp(), |t| env(t, dur * 0.25, 0.012, 0.0, dur * 0.75)), 0.0, 1.15);
            let mut rng = Rng::new(41);
            for _ in 0..if wet { 24 } else { 8 } {
                let t = rng.range(0.02, dur);
                let f = rng.range(490.0, 2200.0);
                add(&mut v, &thump(f, f * 1.6, 0.009, 0.8, f), t, 0.33 * (1.0 - t / dur));
            }
            (v, if wet { 0.2 } else { 0.16 })
        }
        // Взмах ножа оставляем прежним.
        Sfx::Slash => {
            v = swish(0.3, 33, 2.0, |t| 250.0 + 750.0 * (PI * t / 0.3).sin(), |t| (PI * t / 0.3).sin().powi(2));
            (v, 0.11)
        }
        Sfx::Whoosh => {
            v = swish(0.24, 33, 1.1, |t| 180.0 + 2300.0 * (-19.0 * t).exp(), |t| env(t, 0.08, 0.047, 0.0, 0.16));
            add(&mut v, &grit(32, 0.12, 3400.0), 0.035, 0.21);
            (v, 0.11)
        }
        Sfx::Bark => {
            for (at, f) in [(0.0, 270.0), (0.225, 230.0)] {
                let (mut o, mut throat, mut rng) = (Osc::default(), Svf::default(), Rng::new(8));
                let w = voice(0.2, |t| {
                    let pitch = f * (0.48 + 0.7 * (-14.0 * t).exp());
                    let x = o.saw(pitch * (1.0 + 0.16 * rng.next())) + rng.next() * 0.48;
                    let growl = throat.step(x, 780.0 - 2100.0 * t, 2.1).1;
                    (growl * 3.0).tanh() * env(t, 0.064, 0.012, 0.0, 0.136)
                });
                add(&mut v, &w, at, 1.0);
            }
            (room(v, 0.42, 0.55), 0.18)
        }
        Sfx::Honk => {
            for (at, dur) in [(0.0, 0.13), (0.23, 0.38)] {
                for f in [155.0, 194.0, 309.0] {
                    add(&mut v, &brass(f, dur, 0.007), at, 0.57);
                }
            }
            (room(v.into_iter().map(|s| (1.7 * s).tanh()).collect(), 0.3, 0.5), 0.18)
        }
        Sfx::Clap => {
            for (i, at) in [0., 0.009, 0.022].into_iter().enumerate() {
                let slap = swish(0.13, 28 + i as u32, 1.1, |_| 1650., |t| (-t * 39.).exp());
                add(&mut v, &slap, at, 1. - 0.22 * i as f32);
            }
            (room(v, 0.23, 0.38), 0.095)
        }
        Sfx::Whistle => {
            // Два выдоха сквозь зубы, высота немного плывёт.
            for (at, start, end, dur) in [(0., 990., 1460., 0.48), (0.65, 1390., 870., 0.82)] {
                let (mut tone, mut air) = (Osc::default(), Rng::new(71));
                let breath = voice(dur + 0.1, |t| {
                    let f = start + (end - start) * crate::emote::ease(0., dur, t);
                    let pitch = f + 14. * (t * 31.).sin() + 5. * air.next();
                    (tone.sine(pitch) + 0.06 * air.next()) * env(t, dur, 0.09, 0., 0.1)
                });
                add(&mut v, &breath, at, 1.);
            }
            (room(v, 0.13, 0.19), 0.049)
        }
        Sfx::Seed => {
            add(&mut v, &thump(1780., 850., 0.008, 2.1, 7900.), 0., 1.);
            add(&mut v, &grit(53, 0.043, 5400.), 0.027, 0.96);
            add(&mut v, &grit(82, 0.083, 2300.), 0.12, 0.29);
            (v, 0.035)
        }
        Sfx::Gulp => {
            for (at, low) in [(0., 235.), (0.23, 182.)] {
                add(&mut v, &thump(low * 0.66, low * 1.38, 0.032, 0.34, 640.), at, 0.8);
                add(&mut v, &thump(low, low * 0.52, 0.041, 0.45, 960.), at + 0.06, 0.93);
            }
            (v, 0.105)
        }
        Sfx::CigarDraw => (sample(include_bytes!("../assets/audio/cigar_draw.pcm")), 0.076),
        Sfx::CigarExhale => (sample(include_bytes!("../assets/audio/cigar_exhale.pcm")), 0.048),
        Sfx::Click => {
            add(&mut v, &thump(630.0, 270.0, 0.009, 1.6, 4800.0), 0.0, 1.0);
            add(&mut v, &cowbell(940.0, 0.008), 0.019, 0.55);
            (v, 0.074)
        }
        Sfx::Slip => {
            v = swish(0.33, 48, 5.5, |t| 480.0 + 1100.0 * (-8.0 * t).exp() + 58.0 * (TAU * 26.0 * t).sin(), |t| env(t, 0.14, 0.02, 0.0, 0.19));
            add(&mut v, &grit(41, 0.25, 850.0), 0.01, 0.7);
            (v, 0.13)
        }
        Sfx::Thud | Sfx::Patter => {
            let step = s == Sfx::Patter;
            let d = if step { 0.023 } else { 0.077 };
            add(&mut v, &thump(190.0, if step { 98.0 } else { 51.0 }, d, 0.76, 1200.0), 0.0, 1.0);
            add(&mut v, &grit(39, d * 3.0, 1700.0), 0.012, 0.83);
            (v, if step { 0.09 } else { 0.16 })
        }
        Sfx::Hiss => {
            v = swish(0.42, 51, 0.75, |t| 3900.0 + 750.0 * (TAU * 13.0 * t).sin(), |t| (PI * t / 0.42).sin().powi(2));
            add(&mut v, &grit(87, 0.24, 6300.0), 0.09, 0.7);
            (v, 0.038)
        }
        Sfx::Rip => {
            v = grit(61, 0.155, 3200.0);
            add(&mut v, &thump(480.0, 95.0, 0.024, 0.8, 1600.0), 0.124, 0.67);
            (v, 0.15)
        }
        Sfx::Screech => {
            let (mut o, mut m, mut flt) = (Osc::default(), Osc::default(), Svf::default());
            v = voice(0.32, |t| {
                let f = 320.0 + 1800.0 * t + 65.0 * m.sine(31.0);
                flt.step(o.saw(f), f * 1.9, 2.0).1 * env(t, 0.21, 0.012, 0.0, 0.11)
            });
            add(&mut v, &grit(23, 0.27, 1800.0), 0.0, 0.5);
            (room(v, 0.2, 0.32), 0.12)
        }
        Sfx::Boom => {
            add(&mut v, &thump(230.0, 38.0, 0.17, 2.2, 4200.0), 0.0, 1.0);
            add(&mut v, &swish(1.2, 71, 0.9, |t| 1800.0 * (-t * 7.0).exp() + 95.0, |t| (-t * 4.1).exp()), 0.0, 1.55);
            for at in [0.095, 0.163, 0.29] {
                add(&mut v, &grit(71, 0.36, 1800.0), at, 0.13 / at);
            }
            (room(v.into_iter().map(|s| (1.9 * s).tanh()).collect(), 0.45, 0.68), 0.26)
        }
        Sfx::Pant => {
            v = swish(0.32, 81, 1.4, |t| 930.0 - 1780.0 * t, |t| env(t, 0.07, 0.045, 0.0, 0.25));
            add(&mut v, &swish(0.22, 19, 0.8, |_| 2450.0, |t| env(t, 0.06, 0.03, 0.0, 0.16)), 0.0, 0.35);
            (v, 0.058)
        }
    }
}

pub fn to_pcm(v: &[f32], target: f32) -> Pcm {
    let peak = v.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let k = (target / loudness(v).max(1e-6)).min(0.9 / peak.max(1e-6));
    let fade = len(0.005);
    let n = v.len();
    let data = v.iter().enumerate().map(|(i, s)| (soft_clip(s * k * ((n - i) as f32 / fade as f32).min(1.0)) * 32767.0) as i16).collect();
    Pcm { data, channels: 1, looped: false }
}

#[derive(Resource)]
struct SfxBank(Vec<(Sfx, Handle<Pcm>)>);
impl SfxBank {
    /// У звука бывает несколько дублей — любой из них.
    fn pick(&self, s: Sfx) -> Option<&Handle<Pcm>> {
        let takes = self.0.iter().filter(|(k, _)| *k == s);
        let n = takes.clone().count().max(1);
        takes.map(|(_, h)| h).nth(rand::random_range(0..n))
    }
}

fn setup(mut commands: Commands, mut sources: ResMut<Assets<Pcm>>) {
    let bank = ALL
        .iter()
        .map(|&s| {
            let (v, level) = synth(s);
            (s, sources.add(to_pcm(&v, level)))
        })
        .collect();
    commands.insert_resource(SfxBank(bank));
}

/// Звуков фургона с дублями под сотню: считаем по одному за кадр, когда заставка уже прошла.
fn van_takes(mut n: Local<usize>, mut bank: ResMut<SfxBank>, mut sources: ResMut<Assets<Pcm>>) {
    let takes = VanSfx::TAKES as usize;
    if let Some(&s) = VanSfx::ALL.get(*n / takes) {
        let (v, level) = crate::van_sound::synth(s, (*n % takes) as u32);
        bank.0.push((Sfx::Van(s), sources.add(to_pcm(&v, level))));
        *n += 1;
    }
}

fn channel(s: Sfx) -> crate::settings::Opt {
    use crate::settings::Opt;
    match s {
        Sfx::Shot(_) | Sfx::FarShot(_) | Sfx::MagOut(_) | Sfx::MagIn(_) | Sfx::Pull(_) | Sfx::Lock(_) | Sfx::HandleGun | Sfx::CatchGun => Opt::Shots,
        Sfx::Patter | Sfx::Slip | Sfx::Jump => Opt::Steps,
        Sfx::Hit | Sfx::Splat | Sfx::Thud | Sfx::Van(VanSfx::BulletTin | VanSfx::BulletWood | VanSfx::BulletDirt | VanSfx::Fall) => Opt::Hits,
        Sfx::Click | Sfx::Beep | Sfx::Coin | Sfx::Cap | Sfx::Win | Sfx::Fail | Sfx::Go => Opt::Clicks,
        _ => Opt::Ambient,
    }
}

fn play(
    prefs: Res<crate::settings::Settings>,
    mut commands: Commands,
    mut reader: MessageReader<Sfx>,
    bank: Option<Res<SfxBank>>,
    settings: Res<AudioSettings>,
    mut last: Local<Vec<(Sfx, f64)>>,
    time: Res<Time<Real>>,
    net: Res<crate::net::Net>,
    mut heard: ResMut<Heard>,
) {
    let mut heard = std::mem::take(&mut heard.0);
    let Some(bank) = bank else { return };
    // вход посреди ночи: прогоняем её за секунды — без звуков
    if net.catching_up() {
        reader.clear();
        return;
    }
    let now = time.elapsed_secs_f64();
    for s in reader.read() {
        // своё уже прозвучало в момент нажатия
        if let Some(k) = heard.iter().position(|h| h == s) {
            heard.swap_remove(k);
            continue;
        }
        if !settings.enabled {
            continue;
        }
        // не играть один и тот же звук чаще 20 раз в секунду
        if let Some(l) = last.iter_mut().find(|(k, _)| k == s) {
            if now - l.1 < 0.05 {
                continue;
            }
            l.1 = now;
        } else {
            last.push((*s, now));
        }
        // шумы чуть меняют высоту от раза к разу, чтобы не звучать пулемётом; музыкальные — нет
        let musical = matches!(s, Sfx::Beep | Sfx::Go | Sfx::Win | Sfx::Fail | Sfx::Coin | Sfx::Cap | Sfx::Honk | Sfx::Bell);
        let speed = if musical { 1.0 } else { 1.0 + (rand::random::<f32>() - 0.5) * 0.12 };
        if let Some(h) = bank.pick(*s) {
            commands.spawn((AudioPlayer(h.clone()), PlaybackSettings::DESPAWN.with_volume(Volume::Linear(settings.gain(settings.sfx * prefs.factor(channel(*s))))).with_speed(speed)));
        }
    }
}

/// Звуки со стороны: тот же эффект, разложенный на два уха.
fn play_at(
    prefs: Res<crate::settings::Settings>,
    mut commands: Commands,
    mut reader: MessageReader<SfxAt>,
    bank: Option<Res<SfxBank>>,
    settings: Res<AudioSettings>,
    net: Res<crate::net::Net>,
    mut sources: ResMut<Assets<Pcm>>,
) {
    let Some(bank) = bank.filter(|_| settings.enabled && !net.catching_up()) else {
        reader.clear();
        return;
    };
    for e in reader.read() {
        let Some(mono) = bank.pick(e.s).and_then(|h| sources.get(h)) else { continue };
        let ears = split(e.pan).map(|g| g * e.gain.min(2.0));
        let data = mono.data.iter().flat_map(|&x| ears.map(|g| (x as f32 * g) as i16)).collect();
        let speed = 1.0 + (rand::random::<f32>() - 0.5) * 0.12;
        let pcm = sources.add(Pcm { data, channels: 2, looped: false });
        commands.spawn((AudioPlayer(pcm), PlaybackSettings::DESPAWN.with_volume(Volume::Linear(settings.gain(settings.sfx * prefs.factor(channel(e.s))))).with_speed(speed)));
    }
}

/// Громкость левого и правого уха: вместе всегда одинаково громко.
pub fn split(pan: f32) -> [f32; 2] {
    let p = pan.clamp(-1.0, 1.0);
    [(0.5 - p * 0.5).sqrt(), (0.5 + p * 0.5).sqrt()]
}

// ================================================================= музыка

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Track {
    Yard,
    Basement,
    Rush,
}

/// Музыка смолкла по сюжету мини-игры (табуретки: магнитола замолчала). Сбрасывает сама игра.
#[derive(Resource, Default, PartialEq)]
pub struct Hush(pub bool);

#[derive(Component)]
struct Music {
    track: Track,
    /// 0..1: доля громкости при переходе.
    level: f32,
}

type LoopJob = std::pin::Pin<Box<dyn Future<Output = Vec<i16>> + Send>>;

/// Петли считаются понемногу каждый кадр и остаются в памяти: сперва нужная, потом заранее остальные.
/// Целиком петля — полсекунды и больше, в браузере это замерший экран.
#[derive(Resource, Default)]
pub(crate) struct MusicBank {
    ready: [Option<Handle<Pcm>>; 3],
    job: Option<(Track, SyncCell<LoopJob>)>,
}

/// Сколько времени кадра отдавать счёту петель.
const SYNTH_BUDGET: Duration = Duration::from_millis(4);

impl MusicBank {
    /// Магнитола использует те же отсчёты, даже если фоновую петлю приглушили.
    pub(crate) fn samples(&self, track: usize, sources: &Assets<Pcm>) -> Option<Arc<[i16]>> {
        sources.get(self.ready.get(track)?.as_ref()?).map(|p| p.data.clone())
    }

    fn work(&mut self, want: Track, sources: &mut Assets<Pcm>) {
        if self.job.is_none() {
            let next = [want, Track::Yard, Track::Basement, Track::Rush].into_iter().find(|t| self.ready[*t as usize].is_none());
            self.job = next.map(|t| {
                let job: LoopJob = match t {
                    Track::Yard => Box::pin(yard()),
                    Track::Basement => Box::pin(basement()),
                    Track::Rush => Box::pin(rush()),
                };
                (t, SyncCell::new(job))
            });
        }
        let Some((track, job)) = &mut self.job else { return };
        let start = Instant::now();
        while start.elapsed() < SYNTH_BUDGET {
            if let Poll::Ready(data) = job.get().as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                self.ready[*track as usize] = Some(sources.add(Pcm { data: data.into(), channels: 2, looped: true }));
                self.job = None;
                return;
            }
        }
    }
}

fn track_for(state: AppState) -> Track {
    match state {
        AppState::Net | AppState::Lobby => Track::Basement,
        AppState::Intro | AppState::MiniGame => Track::Rush,
        AppState::Boot | AppState::Menu | AppState::Vote | AppState::View | AppState::Results | AppState::Shop | AppState::Podium => Track::Yard,
    }
}

#[allow(clippy::too_many_arguments)]
fn music(
    mut commands: Commands,
    state: Res<State<AppState>>,
    paused: Res<Paused>,
    settings: Res<AudioSettings>,
    time: Res<Time<Real>>,
    mut bank: ResMut<MusicBank>,
    mut sources: ResMut<Assets<Pcm>>,
    mut q: Query<(Entity, &mut Music, Option<&mut AudioSink>)>,
    hush: Res<Hush>,
    mut duck: Local<f32>,
) {
    let want = settings.enabled.then(|| track_for(*state.get()));
    if let Some(w) = want {
        // на заставке — только то, что заиграет в меню: счёт отбирает время у загрузки картинок
        if *state.get() != AppState::Boot || bank.ready[w as usize].is_none() {
            bank.work(w, &mut sources);
        }
        if let Some(h) = &bank.ready[w as usize]
            && !q.iter().any(|(_, m, _)| m.track == w)
        {
            commands.spawn((AudioPlayer(h.clone()), PlaybackSettings::ONCE.with_volume(Volume::SILENT), Music { track: w, level: 0.0 }));
        }
    }
    // нужная петля ещё считается — пусть пока доиграет прежняя
    let waiting = want.is_some_and(|w| bank.ready[w as usize].is_none());
    let dt = time.delta_secs().min(0.1);
    // в паузе музыка тише, но не замолкает
    // тишина наступает за 0.1 с — обрыв слышно, но без щелчка
    *duck = if hush.0 { (*duck - dt / 0.1).max(0.0) } else { (*duck + dt / 0.3).min(1.0) };
    let gain = settings.gain(settings.music) * if paused.0 { 0.35 } else { 1.0 } * *duck;
    for (e, mut m, sink) in &mut q {
        if Some(m.track) == want || waiting {
            m.level = (m.level + dt / 1.5).min(1.0);
        } else {
            m.level -= dt / 0.8;
            if m.level <= 0.0 {
                commands.entity(e).despawn();
                continue;
            }
        }
        if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(gain * m.level * m.level));
        }
    }
}

/// Звуки пришедших тактов, которые предсказание уже проиграло: второй раз не надо.
#[derive(Resource, Default)]
pub struct Heard(pub Vec<Sfx>);

pub struct SfxPlugin {
    pub enabled: bool,
}

impl Plugin for SfxPlugin {
    fn build(&self, app: &mut App) {
        let defaults = crate::settings::Settings::default();
        app.add_audio_source::<Pcm>()
            .add_audio_source::<crate::motor::Motors>()
            .add_message::<Sfx>()
            .add_message::<SfxAt>()
            .insert_resource(AudioSettings {
                enabled: self.enabled,
                master: defaults.factor(Opt::Volume),
                music: defaults.factor(Opt::Music),
                sfx: defaults.factor(Opt::Sfx),
                ambient: defaults.factor(Opt::Ambient),
            })
            .init_resource::<MusicBank>()
            .init_resource::<Hush>()
            .init_resource::<Heard>()
            .add_plugins(crate::van_sound::plugin)
            .add_systems(Startup, setup)
            .add_systems(PostUpdate, van_takes.run_if(not(in_state(AppState::Boot))).run_if(|s: Res<AudioSettings>| s.enabled))
            .add_systems(PostUpdate, (play, play_at, music));
    }
}

/// Послушать: `CHUSHPANY_AUDIO_DUMP=папка cargo test sounds_are_sane`.
#[cfg(test)]
pub fn dump(path: &str, data: &[i16], ch: u16) {
    let n = (data.len() * 2) as u32;
    let mut v = Vec::with_capacity(44 + n as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + n).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    for x in [16u32.to_le_bytes().as_slice(), &1u16.to_le_bytes(), &ch.to_le_bytes(), &RATE.to_le_bytes(), &(RATE * 2 * ch as u32).to_le_bytes(), &(2 * ch).to_le_bytes(), &16u16.to_le_bytes()] {
        v.extend_from_slice(x);
    }
    v.extend_from_slice(b"data");
    v.extend_from_slice(&n.to_le_bytes());
    for s in data {
        v.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, v).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::tasks::block_on;

    #[test]
    fn shots_start_immediately_and_others_are_quieter() {
        let peak = |s| {
            let (v, level) = synth(s);
            let p = to_pcm(&v, level);
            p.data.iter().take(len(0.01)).map(|x| x.unsigned_abs()).max().unwrap()
        };
        for gun in Weapon::GUNS {
            let (own, other) = (peak(Sfx::Shot(gun)), peak(Sfx::FarShot(gun)));
            assert!(own > 16000 && other > 0 && other < own / 2, "{gun:?}: {own}, {other}");
        }
    }

    /// У каждого звука фургона в банке все дубли, и любой из них находится.
    #[test]
    fn van_takes_fill_the_bank() {
        let mut app = App::new();
        app.insert_resource(SfxBank(vec![])).init_resource::<Assets<Pcm>>().add_systems(Update, van_takes);
        let takes = VanSfx::TAKES as usize;
        for _ in 0..VanSfx::ALL.len() * takes + 2 {
            app.update();
        }
        let bank = app.world().resource::<SfxBank>();
        assert_eq!(bank.0.len(), VanSfx::ALL.len() * takes);
        for s in VanSfx::ALL {
            let heard: std::collections::HashSet<_> = (0..100).filter_map(|_| bank.pick(Sfx::Van(s))).map(|h| h.id()).collect();
            assert_eq!(heard.len(), takes, "{s:?}");
        }
    }

    /// Все звуки и петли: без NaN, без перегруза; у петель шов не щёлкает.
    #[test]
    fn sounds_are_sane() {
        for s in ALL {
            let (v, level) = synth(s);
            let p = to_pcm(&v, level);
            assert!(p.data.iter().any(|x| x.unsigned_abs() > 256), "{s:?}: тишина");
            assert!(v.iter().all(|x| x.is_finite()), "{s:?}");
            assert!(p.data.iter().all(|&x| x.abs() < 32767), "{s:?} упирается в потолок");
        }
        for (name, t) in [("yard", block_on(yard())), ("basement", block_on(basement())), ("rush", block_on(rush()))] {
            assert_eq!(t.len() % 2, 0);
            let peak = t.iter().map(|x| x.unsigned_abs()).max().unwrap();
            assert!(peak > 8000 && peak < 32767, "{name}: пик {peak}");
            // шов петли: скачок через шов не больше обычного скачка между соседними отсчётами
            let jump = |i: usize, j: usize| (t[i] as i32 - t[j] as i32).abs();
            for ch in 0..2 {
                let typical = (2 + ch..t.len()).step_by(2).map(|i| jump(i, i - 2)).max().unwrap();
                assert!(jump(ch, t.len() - 2 + ch) <= typical, "{name}: щелчок на шве, канал {ch}");
            }
            if let Ok(dir) = std::env::var("CHUSHPANY_AUDIO_DUMP") {
                dump(&format!("{dir}/{name}.wav"), &t, 2);
            }
        }
        if let Ok(dir) = std::env::var("CHUSHPANY_AUDIO_DUMP") {
            for s in ALL {
                let (v, level) = synth(s);
                dump(&format!("{dir}/sfx_{s:?}.wav"), &to_pcm(&v, level).data, 1);
            }
        }
    }
}
