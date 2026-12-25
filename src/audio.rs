//! Синтезированные эффекты, сэмплы оружия и музыка играются как свой источник `Pcm`.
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
use crate::flow::{AppState, Paused};
use crate::synth::*;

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
}

/// Звук со стороны: `pan` −1 слева, 1 справа. Только для экрана, на игру не влияет.
#[derive(Message, Clone, Copy)]
pub struct SfxAt {
    pub s: Sfx,
    pub pan: f32,
    pub gain: f32,
}

const ALL: [Sfx; 43] = [
    Sfx::Bell, Sfx::Beep, Sfx::Go, Sfx::Jump, Sfx::Hit, Sfx::Cap, Sfx::Fail, Sfx::Win, Sfx::Splash,
    Sfx::Whoosh, Sfx::Bark, Sfx::Honk, Sfx::Click, Sfx::Shot(Weapon::Pistol), Sfx::FarShot(Weapon::Pistol),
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
    data: Arc<[i16]>,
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

/// Пузырёк: короткий синус, взлетающий вверх.
fn bubble(f: f32) -> Vec<f32> {
    let mut o = Osc::default();
    voice(0.05, |t| o.sine(f * (1.0 + 12.0 * t)) * env(t, 0.05, 0.003, 0.015, 0.01))
}

/// Шум через полосовой фильтр, центр которого ведёт `fc(t)`, громкость — `amp(t)`.
fn swish(secs: f32, seed: u32, q: f32, fc: impl Fn(f32) -> f32, amp: impl Fn(f32) -> f32) -> Vec<f32> {
    let (mut rng, mut f) = (Rng::new(seed), Svf::default());
    voice(secs, |t| f.step(rng.next(), fc(t), q).1 * amp(t))
}

/// Глухая труба с сурдиной (для «провала» и гудка).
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
fn thump(f0: f32, f1: f32, decay: f32, noise: f32, noise_fc: f32) -> Vec<f32> {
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
        Sfx::HandleGun => (sample(include_bytes!("../assets/audio/handle.pcm")), 0.035),
        Sfx::CatchGun => (sample(include_bytes!("../assets/audio/catch.pcm")), 0.073),
        // отсчёт и громкость в настройках: мягкий деревянный «тук»
        Sfx::Beep => {
            add(&mut v, &marimba(hz(81.0), 0.09), 0.0, 1.0);
            (room(v, 0.4, 0.3), 0.18)
        }
        // «пошли!»: быстрый мажорный взлёт маримбы с колокольчиком наверху
        Sfx::Go => {
            for (i, n) in [69.0, 73.0, 76.0, 81.0].into_iter().enumerate() {
                add(&mut v, &marimba(hz(n), 0.12), i as f32 * 0.045, 0.8);
            }
            add(&mut v, &bell(hz(93.0), 3.0, 0.6, 0.25), 0.14, 0.35);
            (room(v, 0.5, 0.5), 0.24)
        }
        // прыжок: «боинь» вверх
        Sfx::Jump => {
            let mut o = Osc::default();
            v = voice(0.16, |t| {
                let f = 260.0 * (1.0 + 1.3 * (t / 0.12).min(1.0).sqrt());
                (o.sine(f) + 0.2 * (TAU * 2.0 * o.0).sin()) * env(t, 0.1, 0.006, 0.0, 0.06)
            });
            (v, 0.17)
        }
        // удар: глухой «бум» и деревянный щелчок
        Sfx::Hit => {
            add(&mut v, &thump(170.0, 60.0, 0.06, 0.6, 1800.0), 0.0, 1.0);
            add(&mut v, &marimba(330.0, 0.03), 0.0, 0.5);
            (v, 0.21)
        }
        // крышечка: звонкий металлический «тинь»
        Sfx::Cap => {
            add(&mut v, &bell(hz(88.0), 2.76, 1.2, 0.08), 0.0, 1.0);
            add(&mut v, &bell(hz(95.0), 2.76, 0.8, 0.1), 0.05, 0.7);
            (room(v, 0.3, 0.3), 0.14)
        }
        // монетка / покупка: «динь-дилинь» маримбой с колокольчиком
        Sfx::Coin => {
            for (t, n) in [(0.0, 83.0), (0.07, 88.0)] {
                add(&mut v, &marimba(hz(n), 0.1), t, 0.7);
                add(&mut v, &bell(hz(n), 4.0, 0.5, 0.12), t, 0.3);
            }
            (room(v, 0.35, 0.4), 0.18)
        }
        // школьный звонок: молоточек дребезжит по двум чашкам
        Sfx::Bell => {
            for i in 0..10 {
                add(&mut v, &bell(hz(90.0 + (i % 2) as f32 * 3.0), 2.76, 1.4, 0.1), i as f32 * 0.055, 0.8);
            }
            (room(v, 0.4, 0.35), 0.2)
        }
        // проигрыш: труба с сурдиной вниз, последняя нота с вибрато
        Sfx::Fail => {
            for (i, n) in [67.0, 66.0, 65.0].into_iter().enumerate() {
                add(&mut v, &brass(hz(n - 12.0), 0.18, 0.0), i as f32 * 0.24, 1.0);
            }
            add(&mut v, &brass(hz(52.0), 0.6, 0.02), 0.72, 1.0);
            (room(v, 0.25, 0.4), 0.21)
        }
        // победа: арпеджио до мажора, тёплый аккорд и искры
        Sfx::Win => {
            for (i, n) in [72.0, 76.0, 79.0, 84.0].into_iter().enumerate() {
                add(&mut v, &marimba(hz(n), 0.14), i as f32 * 0.08, 0.7);
            }
            for n in [72.0, 76.0, 79.0, 86.0] {
                add(&mut v, &epiano(hz(n), 0.5, 0.6), 0.32, 0.35);
            }
            for (t, n) in [(0.36, 91.0), (0.46, 96.0), (0.58, 100.0)] {
                add(&mut v, &bell(hz(n), 3.5, 0.5, 0.15), t, 0.2);
            }
            (room(v, 0.5, 0.6), 0.24)
        }
        // плюх в воду: шум, уходящий вниз, и пузырьки
        Sfx::Splash => {
            add(&mut v, &swish(0.5, 21, 0.8, |t| 1500.0 * (-t * 5.0).exp() + 250.0, |t| env(t, 0.1, 0.01, 0.12, 0.35)), 0.0, 1.0);
            let mut rng = Rng::new(4);
            for _ in 0..7 {
                let (t, f) = (rng.range(0.05, 0.4), rng.range(450.0, 1200.0));
                add(&mut v, &bubble(f), t, 0.35);
            }
            (v, 0.24)
        }
        // взмах: шум, полоса которого проходит вверх и назад
        Sfx::Whoosh => {
            v = swish(0.3, 33, 2.0, |t| 250.0 + 750.0 * (PI * t / 0.3).sin(), |t| (PI * t / 0.3).sin().powi(2));
            (v, 0.11)
        }
        // гав-гав: пила, съезжающая вниз, через «пасть» (полосовой фильтр)
        Sfx::Bark => {
            for (t, f0) in [(0.0, 420.0), (0.17, 390.0)] {
                let (mut o, mut flt, mut rng) = (Osc::default(), Svf::default(), Rng::new(8));
                let w = voice(0.12, |t| {
                    let s = o.saw(f0 - 900.0 * t) + rng.next() * 0.3;
                    flt.step(s, 900.0 - 1500.0 * t, 1.6).1 * env(t, 0.06, 0.008, 0.0, 0.06)
                });
                add(&mut v, &w, t, 1.0);
            }
            (v, 0.21)
        }
        // гудок мусоровоза: два тона терцией, дважды
        Sfx::Honk => {
            for t in [0.0, 0.3] {
                add(&mut v, &brass(hz(58.0), 0.2, 0.0), t, 0.6);
                add(&mut v, &brass(hz(62.0), 0.2, 0.0), t, 0.6);
            }
            (v.into_iter().map(|s| (1.3 * s).tanh()).collect(), 0.20)
        }
        // щелчок меню: тихий короткий «тик»
        Sfx::Click => {
            let mut o = Osc::default();
            v = voice(0.04, |t| o.sine(1500.0 - 4000.0 * t) * env(t, 0.04, 0.001, 0.008, 0.01));
            (v, 0.07)
        }
        // поскользнулся: свисток вниз с дрожью
        Sfx::Slip => {
            let mut o = Osc::default();
            v = voice(0.4, |t| {
                let f = 1100.0 * (-t * 3.5).exp() + 220.0;
                o.sine(f * (1.0 + 0.015 * (TAU * 9.0 * t).sin())) * env(t, 0.3, 0.02, 0.0, 0.1)
            });
            (v, 0.14)
        }
        // упал: низкий мягкий удар
        Sfx::Thud => {
            add(&mut v, &thump(120.0, 50.0, 0.08, 0.5, 900.0), 0.0, 1.0);
            (v, 0.17)
        }
        // шлёп грязью: мокрый шум и пара пузырей вниз
        Sfx::Splat => {
            add(&mut v, &thump(180.0, 70.0, 0.035, 0.8, 1300.0), 0.0, 1.0);
            add(&mut v, &swish(0.2, 17, 0.7, |t| 900.0 - 2000.0 * t, |t| env(t, 0.05, 0.004, 0.05, 0.1)), 0.01, 0.8);
            (v, 0.17)
        }
        // лапка по асфальту: сухой короткий стук
        Sfx::Patter => {
            add(&mut v, &thump(300.0, 150.0, 0.018, 0.9, 2600.0), 0.0, 1.0);
            (v, 0.12)
        }
        // фитиль: шипение, края мягкие — куски идут внахлёст и сливаются
        Sfx::Hiss => {
            v = swish(0.42, 51, 0.6, |t| 5200.0 + 900.0 * (TAU * 11.0 * t).sin(), |t| (PI * t / 0.42).sin().powi(2));
            (v, 0.035)
        }
        // лапа отлипла: треск липучки и «чпок»
        Sfx::Rip => {
            add(&mut v, &swish(0.16, 61, 1.2, |t| 1400.0 + 9000.0 * t, |t| env(t, 0.12, 0.004, 0.0, 0.03) * (0.4 + 0.6 * (TAU * 55.0 * t).sin().max(0.0))), 0.0, 1.0);
            add(&mut v, &bubble(520.0), 0.13, 1.4);
            (v, 0.17)
        }
        // взвизг перед прыжком: вверх, с дрожью
        Sfx::Screech => {
            let (mut o, mut m, mut flt) = (Osc::default(), Osc::default(), Svf::default());
            v = voice(0.36, |t| {
                let f = 520.0 + 2300.0 * t + 90.0 * m.sine(38.0);
                flt.step(o.saw(f), 2400.0, 1.4).1 * env(t, 0.28, 0.02, 0.0, 0.07)
            });
            (v, 0.13)
        }
        // взрыв: низкий удар и долгий раскат
        Sfx::Boom => {
            add(&mut v, &thump(150.0, 34.0, 0.16, 1.6, 2400.0), 0.0, 1.0);
            add(&mut v, &swish(0.9, 71, 0.5, |t| 900.0 * (-t * 4.0).exp() + 120.0, |t| (-t * 5.0).exp()), 0.0, 1.1);
            (v.into_iter().map(|s| (1.6 * s).tanh()).collect(), 0.3)
        }
        // одышка: выдох
        Sfx::Pant => {
            v = swish(0.34, 81, 0.9, |t| 1500.0 - 1700.0 * t, |t| (PI * t / 0.34).sin().powi(2));
            (v, 0.06)
        }
    }
}

fn to_pcm(v: &[f32], target: f32) -> Pcm {
    let peak = v.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let k = (target / loudness(v).max(1e-6)).min(0.9 / peak.max(1e-6));
    let fade = len(0.005);
    let n = v.len();
    let data = v.iter().enumerate().map(|(i, s)| (soft_clip(s * k * ((n - i) as f32 / fade as f32).min(1.0)) * 32767.0) as i16).collect();
    Pcm { data, channels: 1, looped: false }
}

#[derive(Resource)]
struct SfxBank(Vec<(Sfx, Handle<Pcm>)>);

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

fn channel(s: Sfx) -> crate::settings::Opt {
    use crate::settings::Opt;
    match s {
        Sfx::Shot(_) | Sfx::FarShot(_) | Sfx::MagOut(_) | Sfx::MagIn(_) | Sfx::Pull(_) | Sfx::Lock(_) | Sfx::HandleGun | Sfx::CatchGun => Opt::Shots,
        Sfx::Patter | Sfx::Slip | Sfx::Jump => Opt::Steps,
        Sfx::Hit | Sfx::Splat | Sfx::Thud => Opt::Hits,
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
        if let Some((_, h)) = bank.0.iter().find(|(k, _)| k == s) {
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
        let Some(mono) = bank.0.iter().find(|(k, _)| *k == e.s).and_then(|(_, h)| sources.get(h)) else { continue };
        let ears = split(e.pan).map(|g| g * e.gain.min(2.0));
        let data = mono.data.iter().flat_map(|&x| ears.map(|g| (x as f32 * g) as i16)).collect();
        let speed = 1.0 + (rand::random::<f32>() - 0.5) * 0.12;
        let pcm = sources.add(Pcm { data, channels: 2, looped: false });
        commands.spawn((AudioPlayer(pcm), PlaybackSettings::DESPAWN.with_volume(Volume::Linear(settings.gain(settings.sfx * prefs.factor(channel(e.s))))).with_speed(speed)));
    }
}

/// Громкость левого и правого уха: вместе всегда одинаково громко.
fn split(pan: f32) -> [f32; 2] {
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
#[derive(Resource, Default)]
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
struct MusicBank {
    ready: [Option<Handle<Pcm>>; 3],
    job: Option<(Track, SyncCell<LoopJob>)>,
}

/// Сколько времени кадра отдавать счёту петель.
const SYNTH_BUDGET: Duration = Duration::from_millis(4);

impl MusicBank {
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
        app.add_audio_source::<Pcm>()
            .add_audio_source::<crate::motor::Motors>()
            .add_message::<Sfx>()
            .add_message::<SfxAt>()
            .insert_resource(AudioSettings { enabled: self.enabled, master: 0.8, music: 0.6, sfx: 0.8, ambient: 1. })
            .init_resource::<MusicBank>()
            .init_resource::<Hush>()
            .init_resource::<Heard>()
            .add_systems(Startup, setup)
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

    /// Все звуки и петли: без NaN, без перегруза; у петель шов не щёлкает.
    #[test]
    fn sounds_are_sane() {
        for s in ALL {
            let (v, level) = synth(s);
            let p = to_pcm(&v, level);
            assert!(!p.data.is_empty(), "{s:?}");
            assert!(v.iter().all(|x| x.is_finite()), "{s:?}");
            assert!(p.data.iter().all(|&x| x.abs() < 32767), "{s:?} упирается в потолок");
        }
        for (name, t) in [("yard", block_on(yard())), ("basement", block_on(basement())), ("rush", block_on(rush()))] {
            assert_eq!(t.len() % 2, 0);
            let peak = t.iter().map(|x| x.unsigned_abs()).max().unwrap();
            assert!(peak > 8000 && peak < 32767, "{name}: пик {peak}");
            // шов петли: скачок через шов не больше обычного скачка между соседними отсчётами
            let jump = |i: usize, j: usize| (t[i] as i32 - t[j] as i32).abs();
            let typical = (2..t.len()).step_by(2).map(|i| jump(i, i - 2)).max().unwrap();
            assert!(jump(0, t.len() - 2) <= typical, "{name}: щелчок на шве");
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
