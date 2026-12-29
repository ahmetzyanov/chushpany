//! Звуки фургона из «Не глуши», без файлов: одиночные (`VanSfx`) и одна живая петля — мотор, кузов, погода, вещи.
//! Экран каждый кадр пишет в `VanSound`, что сейчас слышно; пока там одни нули, петли нет вовсе.
use std::f32::consts::{E, PI, TAU};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::Duration;

use bevy::audio::{AddAudioSource, ChannelCount, Decodable, Sample, SampleRate, Source, Volume};
use bevy::prelude::*;

use crate::audio::{AudioSettings, grit, swish, thump};
use crate::flow::{AppState, Paused};
use crate::minigames::Game;
use crate::motor::Biquad;
use crate::synth::*;

// ================================================================= общее

/// Железка, которая звенит от удара: один затухающий тон.
#[derive(Clone, Copy)]
struct Mode {
    a: f32,
    b: f32,
    gain: f32,
    y: [f32; 2],
}
impl Mode {
    fn new((f, decay, gain): (f32, f32, f32)) -> Mode {
        let (r, w) = ((-1. / (decay * SR)).exp(), TAU * f / SR);
        Mode { a: 2. * r * w.cos(), b: r * r, gain: gain * w.sin(), y: [0.; 2] }
    }
    #[inline]
    fn step(&mut self, x: f32) -> f32 {
        let y = x * self.gain + self.a * self.y[0] - self.b * self.y[1];
        self.y = [y, self.y[0]];
        y
    }
}

/// Скрип: петля цепляется и срывается, каждый срыв бьёт по железу.
struct Creak {
    left: f32,
    body: [Mode; 3],
}
impl Creak {
    fn new(body: [(f32, f32, f32); 3]) -> Creak {
        Creak { left: 0., body: body.map(Mode::new) }
    }
    /// `hz` — срывов в секунду.
    #[inline]
    fn step(&mut self, hz: f32, r: &mut Rng) -> f32 {
        self.left -= hz / SR;
        let mut x = 0.;
        if self.left <= 0. {
            self.left += 1. + 0.3 * r.next();
            x = 1. + 0.5 * r.next();
        }
        self.body.iter_mut().map(|m| m.step(x)).sum()
    }
}

/// Старая «четвёрка» УМЗ. Каждая вспышка считается на ходу, а не берётся из петли, как в `motor`: петля не умеет чихать.
struct Engine {
    /// До следующей вспышки, в долях рабочего цикла (два оборота), и чей был черёд.
    left: f32,
    cyl: usize,
    /// Сколько вспышек ещё пропустит (последняя — кашель) и как от этого просели обороты.
    skip: u32,
    sag: f32,
    puff: [f32; 2],
    valve: f32,
    dc: f32,
    pipe: [f32; 448],
    at: usize,
    soft: f32,
    body: [Biquad; 5],
    low: Biquad,
    tappets: Biquad,
    ping: [Mode; 2],
}
impl Engine {
    fn new() -> Engine {
        let band = |(f, q)| {
            let mut b = Biquad::default();
            b.tune(false, f, q, SR);
            b
        };
        Engine {
            left: 0.,
            cyl: 0,
            skip: 0,
            sag: 0.,
            puff: [0.; 2],
            valve: 0.,
            dc: 0.,
            pipe: [0.; 448],
            at: 0,
            soft: 0.,
            body: [(66., 1.3), (128., 1.8), (275., 2.), (610., 1.7), (1450., 1.2)].map(band),
            low: default(),
            tappets: band((3100., 1.4)),
            ping: [(870., 0.007, 0.6), (2650., 0.004, 0.5)].map(Mode::new),
        }
    }

    fn fill(&mut self, out: &mut Block, (mut vol, slope): (f32, f32), p: &VanSound, r: &mut Rng) {
        // цилиндры разные: один запаздывает, другой слабее — старый мотор троит
        const LATE: [f32; 4] = [0., 0.012, -0.008, 0.006];
        const LOUD: [f32; 4] = [1., 0.74, 1.12, 0.86];
        let (rpm, load) = (p.rpm.max(40.), p.load);
        let rate = rpm / 120. / SR;
        let width = (0.013 / rate).clamp(8., 70.);
        let (k, norm) = ((-1. / width).exp(), E / width);
        // чем выше обороты, тем гуще вспышки: громкость держим ровной
        let even = 1.5 / (0.62 + rpm / 2600.);
        self.low.tune(true, 420. + rpm * 0.13 + load * (650. + rpm * 0.4), 0.8, SR);
        for s in out {
            self.sag += ((self.skip > 0) as u8 as f32 - self.sag) * 0.0003;
            let was = self.left;
            self.left -= rate * (1. - 0.25 * self.sag);
            let mut x = 0.;
            if self.left <= 0. {
                let last = self.cyl;
                self.cyl = (last + 1) % 4;
                self.left += 0.25 + LATE[self.cyl] - LATE[last] + r.next() * 0.004;
                let fire = if self.skip > 0 {
                    self.skip -= 1;
                    if self.skip == 0 { 1.7 } else { 0.05 }
                } else {
                    if r.range(0., 1.) < p.misfire * 0.2 {
                        self.skip = 2 + (r.range(0., 5.) * p.misfire) as u32;
                    }
                    1.
                };
                x = LOUD[last] * (1. + 0.1 * r.next()) * fire * (0.4 + 0.6 * load);
            } else if was > 0.14 && self.left <= 0.14 {
                self.valve = 0.5 + 0.2 * r.next();
            }
            // перегрет: детонация звенит почти на каждой вспышке, но всякий раз по-разному
            let knock = if x > 0.3 { p.knock * r.range(0., 1.).powi(2) } else { 0. };
            self.puff = [k * self.puff[0] + x, k * (self.puff[1] + self.puff[0])];
            let n = r.next();
            let puff = self.puff[1] * norm * (1. + 0.5 * n);
            self.valve *= 0.9;
            self.soft += (self.pipe[self.at] - self.soft) * 0.3;
            let v = puff - self.soft * 0.5;
            self.pipe[self.at] = v;
            self.at = (self.at + 1) % self.pipe.len();
            self.dc += (v - self.dc) * 0.004;
            let [a, b, c, d, e] = &mut self.body;
            let y = a.step(v) + 1.2 * b.step(v) + 1.3 * c.step(v) + 1.1 * d.step(v) + 0.6 * e.step(v) + 0.2 * (v - self.dc);
            let y = self.low.step(y) * even;
            let y = y / (1. + 0.7 * y.abs());
            let [a, b] = &mut self.ping;
            vol += slope;
            *s += (y + self.tappets.step(self.valve * n) * 0.5 + a.step(knock) + b.step(knock)) * vol;
        }
    }
}

// ================================================================= одиночные

/// Одиночные звуки фургона и дороги. Тяжёлое — низко, щелчки — высоко.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VanSfx {
    /// Щёлкнул замок двери.
    Latch,
    /// Дверь хлопнула: 0 — прикрыли, 1 — закрыли, 2 — со всей силы.
    Slam(u8),
    /// Не защёлкнулась: стукнула и отскочила.
    Bump,
    /// Дверь задела столб.
    Post,
    TornOff,
    Hinge,
    TyrePop,
    /// Шину размотало.
    Shred,
    WheelOff,
    /// Железная вещь упала на землю.
    Clank,
    /// Канистра: поставили, внутри плеснуло.
    Can,
    Jack,
    /// Один щелчок гайки.
    Nut,
    Hammer,
    WipeGlass,
    WipeLamp,
    HoodPop,
    HoodSlam,
    /// Стартер прокрутил, не схватило.
    Crank,
    /// Завёлся.
    Catch,
    /// Чихнул и заглох.
    Stall,
    Steam,
    /// Шлагбаум сломали.
    Barrier,
    BulletTin,
    BulletWood,
    /// В землю; иногда с рикошетом.
    BulletDirt,
    /// Тело упало.
    Fall,
    Grab,
    /// Рука сорвалась.
    HandSlip,
    /// Грязь в лобовое.
    Mud,
    /// Вещь выехала из кузова.
    SlideOut,
    /// Втащили своего.
    PullIn,
    /// Колесо наехало на бугор: рессора ухнула.
    Knock,
    /// Приборка: что-то не так.
    Beep,
    /// Перелистнули пособие.
    Page,
}

impl VanSfx {
    pub const ALL: [VanSfx; 37] = {
        use VanSfx::*;
        [
            Latch, Slam(0), Slam(1), Slam(2), Bump, Post, TornOff, Hinge, TyrePop, Shred, WheelOff, Clank, Can, Jack, Nut, Hammer, WipeGlass,
            WipeLamp, HoodPop, HoodSlam, Crank, Catch, Stall, Steam, Barrier, BulletTin, BulletWood, BulletDirt, Fall, Grab, HandSlip, Mud, SlideOut, PullIn, Knock, Beep, Page,
        ]
    };
    /// Дублей у каждого: подряд один и тот же не слышно.
    pub const TAKES: u32 = 3;

    /// `force` 0..1.
    pub fn slam(force: f32) -> VanSfx {
        VanSfx::Slam((force * 3.).clamp(0., 2.) as u8)
    }
}

fn seed(r: &mut Rng) -> u32 {
    r.range(1., 1e6) as u32
}

/// Удар по железу или дереву: все тона разом, каждый раз чуть другие.
fn ring(r: &mut Rng, modes: &[(f32, f32, f32)]) -> Vec<f32> {
    let mut v = vec![];
    for &(f, decay, gain) in modes {
        let mut m = Mode::new((f * (1. + 0.05 * r.next()), decay, gain * (1. + 0.3 * r.next())));
        let mut x = 1.;
        add(&mut v, &voice(decay * 7., |_| m.step(std::mem::take(&mut x))), 0., 1.);
    }
    v
}

/// Удар по кузову: гулкий лист жести. `size` выше — лист меньше, `hard` 0..1 — резче.
fn tin(r: &mut Rng, size: f32, hard: f32) -> Vec<f32> {
    let mut v = thump(150. * size, 47. * size, 0.06 + 0.035 * hard, 0.9 + 0.7 * hard, 420. + 1000. * hard);
    let sheet = [(76., 0.11, 0.8), (119., 0.13, 0.75), (188., 0.1, 0.55), (293., 0.08, 0.4), (436., 0.06, 0.12 + 0.16 * hard), (705., 0.04, 0.05 + 0.13 * hard), (1130., 0.025, 0.12 * hard)];
    add(&mut v, &ring(r, &sheet.map(|(f, d, g)| (f * size, d, g))), 0., 1.);
    v
}

/// Сильный удар упирается в потолок и оттого громче, а не просто выше пиком.
fn squash(v: Vec<f32>, drive: f32) -> Vec<f32> {
    let peak = v.iter().fold(0f32, |m, s| m.max(s.abs()));
    v.into_iter().map(|s| (s / peak * drive).tanh()).collect()
}

/// Болтанка после удара: `n` мелких стуков, всё тише.
fn shake(r: &mut Rng, v: &mut Vec<f32>, n: usize, from: f32, gap: f32, gain: f32) {
    let mut at = from;
    for i in 0..n {
        let hit = ring(r, &[(233., 0.03, 0.8), (512., 0.025, 0.6), (1240., 0.012, 0.35), (2350., 0.006, 0.2)]);
        add(v, &hit, at, gain * (1. - i as f32 / n as f32));
        at += gap * r.range(0.6, 1.4);
    }
}

/// Стартер крутит: визг шестерни проседает на каждом сжатии.
fn starter(r: &mut Rng, secs: f32) -> Vec<f32> {
    let (mut a, mut b, mut f, mut lp) = (Osc::default(), Osc(0.4), Svf::default(), Lp::new(900.));
    let hz = 5.6 * (1. + 0.08 * r.next());
    voice(secs + 0.12, |t| {
        let press = (PI * hz * t).sin().powi(2);
        // отпустили ключ — докручивается и садится
        let run = (1. - (-t * 30.).exp()) * (1. - (t - secs).max(0.) / 0.12);
        let pitch = (228. - 62. * press) * run.max(0.2);
        let whine = f.step(a.saw(pitch) + 0.5 * b.saw(pitch * 2.98), 760., 1.3).1;
        let chug = lp.step(r.next()) * (1. - press).powi(3) * 1.6;
        (whine * (0.45 + 0.3 * press) + chug) * run
    })
}

/// Тот же мотор, что в живой петле, но записанный: обороты и громкость ведут `rpm(t)` и `vol(t)`.
fn revs(r: &mut Rng, secs: f32, misfire: f32, rpm: impl Fn(f32) -> f32, vol: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut e = Engine::new();
    let dt = BLOCK as f32 / SR;
    let mut v = vec![];
    for i in 0..(secs / dt) as usize {
        let t = i as f32 * dt;
        let mut out = [0.; BLOCK];
        let (a, b) = (vol(t), vol(t + dt));
        e.fill(&mut out, (a, (b - a) / BLOCK as f32), &VanSound { rpm: rpm(t), load: 0.5, misfire, ..default() }, r);
        v.extend(out);
    }
    v
}

/// Звук и его громкость «на слух», как `audio::synth`. `take` — который дубль.
pub fn synth(s: VanSfx, take: u32) -> (Vec<f32>, f32) {
    let r = &mut Rng::new(take + 1);
    let j = 1. + 0.12 * r.next();
    let mut v = vec![];
    match s {
        VanSfx::Latch => {
            for (at, gain) in [(0., 1.), (0.031 * j, 0.7)] {
                add(&mut v, &ring(r, &[(1240., 0.011, 0.6), (2380., 0.008, 0.9), (3900., 0.005, 0.7), (310., 0.02, 0.2)]), at, gain);
                add(&mut v, &thump(520., 210., 0.006, 1.2, 5200.), at, gain * 0.6);
            }
            (v, 0.085)
        }
        VanSfx::Slam(n) => {
            let force = n as f32 / 2.;
            v = tin(r, 1.05 * j, 0.2 + 0.7 * force);
            add(&mut v, &ring(r, &[(1720., 0.01, 0.3), (2900., 0.006, 0.2)]), 0.011, 1.);
            shake(r, &mut v, 2 + 2 * n as usize, 0.07, 0.045, 0.1 + 0.16 * force);
            (room(squash(v, 0.6 + 1.1 * n as f32), 0.14, 0.18), 0.1 + 0.065 * n as f32)
        }
        VanSfx::Bump => {
            for (at, gain) in [(0., 1.), (0.094 * j, 0.45), (0.165 * j, 0.2)] {
                add(&mut v, &thump(172., 74., 0.034, 0.7, 700.), at, gain);
                add(&mut v, &ring(r, &[(163., 0.05, 0.6), (308., 0.045, 0.45), (640., 0.025, 0.2), (1500., 0.008, 0.12)]), at, gain);
            }
            (v, 0.1)
        }
        VanSfx::Post => {
            v = tin(r, 1.2, 0.9);
            for _ in 0..6 {
                let at = r.range(0., 0.1);
                add(&mut v, &ring(r, &[(390., 0.02, 0.6), (820., 0.015, 0.5), (1650., 0.01, 0.35)]), at, 0.7);
            }
            add(&mut v, &grit(seed(r), 0.24, 1250.), 0.005, 0.9);
            shake(r, &mut v, 7, 0.12, 0.055, 0.45);
            (room(squash(v, 1.8), 0.16, 0.2), 0.24)
        }
        VanSfx::TornOff => {
            let (mut c, mut rip) = (Creak::new([(780., 0.012, 0.8), (1340., 0.01, 0.7), (2250., 0.006, 0.4)]), Svf::default());
            let tear = voice(0.4, |t| {
                let scrape = rip.step(r.next(), 700. + 1500. * t, 4.).1;
                (c.step(105. + 160. * t, r) + scrape * 0.5) * env(t, 0.36, 0.03, 0., 0.04)
            });
            add(&mut v, &tear, 0., 0.8);
            add(&mut v, &tin(r, 0.9 * j, 1.), 0.35, 1.5);
            add(&mut v, &grit(seed(r), 0.3, 1600.), 0.35, 0.8);
            // дверь кувыркается по дороге
            for (at, gain) in [(0.68, 0.7), (0.93, 0.5), (1.09, 0.32), (1.2, 0.2)] {
                add(&mut v, &tin(r, 1.25, 0.8), at * j, gain);
            }
            shake(r, &mut v, 6, 0.72, 0.09, 0.3);
            (room(squash(v, 1.8), 0.18, 0.25), 0.24)
        }
        VanSfx::Hinge => {
            let mut c = Creak::new([(610. * j, 0.014, 0.9), (1190. * j, 0.01, 0.6), (2080. * j, 0.005, 0.3)]);
            v = voice(0.46, |t| c.step((48. + 62. * (PI * t / 0.46).sin()) * j, r) * env(t, 0.32, 0.05, 0., 0.14));
            (v, 0.055)
        }
        VanSfx::TyrePop => {
            add(&mut v, &thump(215. * j, 42., 0.07, 1.7, 2600.), 0., 1.);
            add(&mut v, &swish(0.55, seed(r), 0.7, |t| 500. + 2000. * (-5. * t).exp(), |t| (-6.5 * t).exp()), 0.004, 0.45);
            shake(r, &mut v, 3, 0.09, 0.06, 0.25);
            (room(squash(v, 2.2), 0.25, 0.4), 0.25)
        }
        VanSfx::Shred => {
            let mut at = 0.;
            for _ in 0..7 {
                let gain = r.range(0.55, 1.);
                add(&mut v, &thump(235., 88., 0.02, 1.5, 1300.), at, gain);
                add(&mut v, &grit(seed(r), 0.06, 2100.), at, gain * 0.8);
                at += r.range(0.05, 0.09);
            }
            add(&mut v, &grit(seed(r), 0.4, 1500.), 0.05, 0.6);
            (v, 0.16)
        }
        VanSfx::WheelOff => {
            v = tin(r, 1.1, 0.4);
            add(&mut v, &ring(r, &[(890., 0.03, 0.5), (1730., 0.02, 0.35), (3100., 0.01, 0.2)]), 0., 1.);
            // само колесо прыгает мягко
            for (at, gain) in [(0.27, 0.9), (0.49, 0.6), (0.64, 0.35), (0.73, 0.2)] {
                add(&mut v, &thump(128., 61., 0.05, 0.6, 450.), at * j, gain);
            }
            (v, 0.17)
        }
        VanSfx::Clank => {
            for (at, gain) in [(0., 1.), (0.135 * j, 0.42), (0.21 * j, 0.18)] {
                add(&mut v, &thump(165., 60., 0.04, 0.9, 900.), at, gain);
                add(&mut v, &ring(r, &[(243., 0.07, 0.8), (538., 0.08, 0.6), (1015., 0.06, 0.3), (1790., 0.035, 0.16)]), at, gain * 0.8);
            }
            add(&mut v, &grit(seed(r), 0.12, 1300.), 0.01, 0.5);
            (v, 0.16)
        }
        VanSfx::Can => {
            add(&mut v, &thump(180., 88., 0.03, 0.7, 800.), 0., 0.8);
            add(&mut v, &ring(r, &[(152., 0.07, 0.8), (279., 0.06, 0.7), (455., 0.045, 0.4), (890., 0.025, 0.2)]), 0., 1.);
            for at in [0.04, 0.27 * j] {
                let slosh = swish(0.3, seed(r), 2.6, |t| 330. + 420. * (PI * t / 0.3).sin(), |t| (PI * t / 0.3).sin().powi(2));
                add(&mut v, &slosh, at, 0.75);
            }
            for _ in 0..5 {
                let (at, f) = (r.range(0.08, 0.5), r.range(330., 640.));
                add(&mut v, &thump(f, f * 1.5, 0.012, 0., 500.), at, 0.22);
            }
            (v, 0.12)
        }
        VanSfx::Jack => {
            for (at, gain) in [(0., 1.), (0.043 * j, 0.55)] {
                add(&mut v, &ring(r, &[(990., 0.014, 0.8), (2150., 0.01, 0.8), (3650., 0.006, 0.5)]), at, gain);
                add(&mut v, &thump(270., 125., 0.013, 1., 1800.), at, gain * 0.35);
            }
            (v, 0.08)
        }
        VanSfx::Nut => {
            for (at, gain) in [(0., 1.), (0.012, 0.4)] {
                add(&mut v, &ring(r, &[(2550., 0.006, 0.9), (4080., 0.005, 0.8), (5900., 0.003, 0.5)]), at, gain);
            }
            add(&mut v, &thump(900., 520., 0.004, 1.5, 7000.), 0., 0.3);
            (v, 0.045)
        }
        VanSfx::Hammer => {
            add(&mut v, &thump(330., 118., 0.018, 1.6, 3800.), 0., 1.);
            add(&mut v, &ring(r, &[(1420., 0.09, 0.6), (2870., 0.065, 0.55), (4630., 0.045, 0.35), (6400., 0.025, 0.2)]), 0., 0.9);
            add(&mut v, &ring(r, &[(181., 0.055, 0.6), (392., 0.045, 0.4)]), 0.002, 0.5);
            (v, 0.14)
        }
        VanSfx::WipeGlass => {
            let (mut a, mut b) = (Osc::default(), Osc::default());
            let dur = 0.27 * j;
            v = voice(dur + 0.05, |t| {
                let f = 780. * j * (1. + 0.42 * (PI * t / dur).sin()) * (1. + 0.02 * r.next());
                (a.sine(f) + 0.35 * b.sine(f * 2.01)) * (0.65 + 0.35 * (TAU * 47. * t).sin()) * env(t, dur, 0.06, 0., 0.05)
            });
            add(&mut v, &swish(dur, seed(r), 0.8, |_| 2300., |t| env(t, dur - 0.08, 0.05, 0., 0.08)), 0., 0.5);
            (v, 0.045)
        }
        VanSfx::WipeLamp => {
            for (at, fc) in [(0., 1350.), (0.17 * j, 1850.)] {
                add(&mut v, &swish(0.16, seed(r), 0.9, |t| fc + 2600. * t, |t| (PI * t / 0.16).sin().powi(2)), at, 1.);
            }
            (v, 0.045)
        }
        VanSfx::HoodPop => {
            add(&mut v, &ring(r, &[(1150., 0.012, 0.5), (2250., 0.007, 0.35)]), 0., 1.);
            add(&mut v, &thump(210., 84., 0.03, 1., 1100.), 0., 0.8);
            // лист подбросило, он «вобулирует»
            let sheet = ring(r, &[(93., 0.13, 0.9), (147., 0.13, 0.8), (239., 0.1, 0.6), (381., 0.06, 0.35), (900., 0.025, 0.12)]);
            add(&mut v, &sheet.iter().enumerate().map(|(i, s)| s * (0.7 + 0.3 * (TAU * 17. * i as f32 / SR).cos())).collect::<Vec<_>>(), 0.012, 1.);
            shake(r, &mut v, 3, 0.1, 0.07, 0.25);
            (v, 0.14)
        }
        VanSfx::HoodSlam => {
            v = tin(r, 1.45 * j, 0.7);
            add(&mut v, &ring(r, &[(1500., 0.012, 0.35), (2700., 0.007, 0.2)]), 0.014, 1.);
            shake(r, &mut v, 5, 0.06, 0.04, 0.3);
            (room(squash(v, 1.5), 0.12, 0.15), 0.2)
        }
        VanSfx::Crank => {
            v = starter(r, 0.85 * j);
            add(&mut v, &thump(190., 90., 0.025, 1.2, 1400.), 0.87 * j, 0.8);
            (v, 0.1)
        }
        VanSfx::Catch => {
            v = starter(r, 0.3);
            let start = revs(r, 1.1, 0.12, |t| if t < 0.4 { 260. + 3600. * t } else { 850. + 850. * (-(t - 0.4) * 5.).exp() }, |t| env(t, 0.75, 0.05, 0., 0.35));
            add(&mut v, &start, 0.2, 1.5);
            (v, 0.15)
        }
        VanSfx::Stall => {
            v = revs(r, 1.15, 0.8, |t| 780. - 560. * t, |t| env(t, 0.85, 0.02, 0., 0.3));
            // последний рывок качает кузов
            add(&mut v, &thump(120., 48., 0.07, 0.9, 500.), 1.02 * j, 0.3);
            shake(r, &mut v, 3, 1.06, 0.06, 0.14);
            (squash(v, 1.6), 0.15)
        }
        VanSfx::Steam => {
            v = swish(1.2, seed(r), 0.6, |t| 2500. + 2300. * (-4. * t).exp(), |t| env(t, 0.9, 0.012, 0.5, 0.3));
            add(&mut v, &swish(0.4, seed(r), 0.8, |_| 480., |t| (-9. * t).exp()), 0., 1.1);
            (v, 0.1)
        }
        VanSfx::Barrier => {
            add(&mut v, &thump(205., 72., 0.05, 1.6, 2400.), 0., 1.);
            for (at, gain) in [(0., 1.), (0.016, 0.8), (0.05, 0.75), (0.092, 0.5)] {
                add(&mut v, &ring(r, &[(262., 0.022, 0.8), (525., 0.018, 0.7), (950., 0.012, 0.5), (1680., 0.007, 0.3)]), at * j, gain);
            }
            add(&mut v, &grit(seed(r), 0.35, 2100.), 0.02, 0.8);
            // обломки упали
            for at in [0.33, 0.44, 0.51] {
                add(&mut v, &ring(r, &[(310., 0.02, 0.8), (610., 0.015, 0.5), (1100., 0.008, 0.25)]), at * j, 0.4);
            }
            (room(squash(v, 1.5), 0.14, 0.2), 0.22)
        }
        VanSfx::BulletTin => {
            add(&mut v, &thump(640., 230., 0.01, 2., 6000.), 0., 1.);
            add(&mut v, &ring(r, &[(196., 0.05, 0.6), (870., 0.045, 0.5), (1660., 0.05, 0.45), (2740., 0.035, 0.3), (4350., 0.02, 0.2)]), 0.001, 1.);
            (v, 0.13)
        }
        VanSfx::BulletWood => {
            add(&mut v, &thump(420., 165., 0.014, 1.6, 2600.), 0., 1.);
            add(&mut v, &ring(r, &[(405., 0.016, 0.9), (770., 0.012, 0.6), (1290., 0.007, 0.35)]), 0., 1.);
            add(&mut v, &grit(seed(r), 0.07, 2600.), 0.006, 0.5);
            (v, 0.12)
        }
        VanSfx::BulletDirt => {
            add(&mut v, &thump(190., 68., 0.022, 2., 1500.), 0., 1.);
            add(&mut v, &grit(seed(r), 0.17, 1700.), 0.004, 1.);
            if take > 0 {
                let mut o = Osc::default();
                let (hi, wob) = (2900. * j, r.range(21., 37.));
                let whine = voice(0.42, |t| o.sine(hi * (-1.7 * t).exp() + 60. * (TAU * wob * t).sin()) * (0.7 + 0.3 * (TAU * wob * t).cos()) * env(t, 0.1, 0.015, 0., 0.32));
                add(&mut v, &whine, 0.015, 0.3);
            }
            (v, 0.1)
        }
        VanSfx::Fall => {
            for (at, gain) in [(0., 1.), (0.105 * j, 0.55), (0.19 * j, 0.22)] {
                add(&mut v, &thump(122., 45., 0.05, 0.9, 380.), at, gain);
            }
            add(&mut v, &swish(0.2, seed(r), 0.7, |_| 750., |t| (PI * t / 0.2).sin().powi(2)), 0., 0.3);
            (v, 0.13)
        }
        VanSfx::Grab => {
            add(&mut v, &swish(0.1, seed(r), 0.8, |_| 1500., |t| (PI * t / 0.1).sin().powi(2)), 0., 0.6);
            add(&mut v, &thump(255., 118., 0.02, 1.7, 1700.), 0.055, 1.);
            add(&mut v, &ring(r, &[(228., 0.04, 0.4), (520., 0.03, 0.25)]), 0.056, 1.);
            (v, 0.09)
        }
        VanSfx::HandSlip => {
            v = swish(0.24, seed(r), 4.5, |t| (1450. - 3300. * t) * j, |t| env(t, 0.13, 0.03, 0., 0.11));
            add(&mut v, &ring(r, &[(410., 0.025, 0.5), (980., 0.012, 0.3)]), 0.17, 0.5);
            (v, 0.075)
        }
        VanSfx::Mud => {
            add(&mut v, &thump(175., 63., 0.035, 1.3, 900.), 0., 1.);
            add(&mut v, &swish(0.24, seed(r), 0.7, |t| 260. + 1500. * (-13. * t).exp(), |t| env(t, 0.05, 0.008, 0., 0.19)), 0., 1.2);
            add(&mut v, &ring(r, &[(1450., 0.012, 0.15)]), 0.001, 1.);
            for _ in 0..6 {
                let (at, f) = (r.range(0.05, 0.3), r.range(420., 1300.));
                add(&mut v, &thump(f, f * 1.5, 0.009, 0.7, f), at, 0.25);
            }
            (v, 0.17)
        }
        VanSfx::SlideOut => {
            let mut c = Creak::new([(240., 0.014, 0.6), (545., 0.012, 0.5), (1130., 0.007, 0.3)]);
            let mut f = Svf::default();
            v = voice(0.46, |t| (c.step((34. + 70. * t) * j, r) + f.step(r.next(), 620. + 700. * t, 1.2).1 * 0.8) * env(t, 0.36, 0.08, 0., 0.1));
            add(&mut v, &ring(r, &[(205., 0.05, 0.8), (470., 0.04, 0.5), (980., 0.02, 0.25)]), 0.41, 0.9);
            (v, 0.13)
        }
        VanSfx::PullIn => {
            add(&mut v, &swish(0.27, seed(r), 0.8, |t| 600. + 2300. * t, |t| (PI * t / 0.27).sin().powi(2)), 0., 0.55);
            add(&mut v, &thump(112., 50., 0.06, 0.8, 480.), 0.22 * j, 1.);
            add(&mut v, &ring(r, &[(88., 0.09, 0.7), (143., 0.08, 0.5), (238., 0.05, 0.3)]), 0.222 * j, 1.);
            add(&mut v, &thump(150., 72., 0.035, 0.6, 600.), 0.34 * j, 0.45);
            (v, 0.13)
        }
        VanSfx::Knock => {
            add(&mut v, &thump(118. * j, 44., 0.055, 0.7, 330.), 0., 1.);
            add(&mut v, &ring(r, &[(71., 0.09, 0.7), (112., 0.07, 0.4), (187., 0.04, 0.15)]), 0.004, 0.8);
            (v, 0.13)
        }
        VanSfx::Beep => {
            let (mut a, mut b) = (Osc::default(), Osc::default());
            v = voice(0.2, |t| (a.sine(1180.) + 0.3 * b.sine(2360.)) * env(t, 0.12, 0.006, 0., 0.05));
            (v, 0.05)
        }
        VanSfx::Page => {
            v = swish(0.24, seed(r), 0.8, |t| 1500. + 3800. * t / 0.24, |t| (PI * t / 0.24).sin().powi(2) * (0.7 + 0.3 * (TAU * 31. * t).sin()));
            (v, 0.05)
        }
    }
}

// ================================================================= живая петля

/// Отсчётов между сверками с экраном.
const BLOCK: usize = 64;
type Block = [f32; BLOCK];

macro_rules! live {
    ($($(#[$doc:meta])* $name:ident $lo:literal $hi:literal;)*) => {
        /// Что слышно сейчас. Экран пишет сюда каждый кадр; одни нули — тишина.
        #[derive(Resource, Clone, Copy, Default, Debug, PartialEq)]
        pub struct VanSound { $($(#[$doc])* pub $name: f32,)* }
        /// То же самое на пути к звуковому потоку.
        #[derive(Default)]
        struct Wire { $($name: AtomicU32,)* }
        impl Wire {
            fn set(&self, s: &VanSound) { $(self.$name.store(s.$name.to_bits(), Relaxed);)* }
            // `max` и `min` заодно убирают NaN
            fn get(&self) -> VanSound { VanSound { $($name: f32::from_bits(self.$name.load(Relaxed)).max($lo).min($hi),)* } }
        }
        impl VanSound {
            fn follow(&mut self, to: &VanSound, ease: f32) { $(self.$name += (to.$name - self.$name) * ease;)* }
        }
    };
}
live! {
    /// Мотор: 1 — работает, 0 — заглох; затихает сам. Дальше от машины — меньше.
    engine 0. 1.;
    /// Гудок слышно и на заглушённой машине.
    horn 0. 1.;
    /// Разговоры в зале и звон со стороны стола. У зала свой источник, независимо от фургона.
    crowd 0. 1.;
    chips 0. 1.;
    chip_pan -1. 1.;
    /// Обороты: холостые около 750, потолок 4500.
    rpm 0. 6000.;
    /// Газ.
    load 0. 1.;
    /// Бензин на исходе: пропускает вспышки и кашляет.
    misfire 0. 1.;
    /// Перегрет: детонация.
    knock 0. 1.;
    /// Где машина и всё, что в ней: −1 слева, 1 справа.
    pan -1. 1.;

    /// Скорость, м/с: без неё покрытия молчат.
    speed 0. 40.;
    /// Доли покрытий под колёсами.
    asphalt 0. 1.;
    dirt 0. 1.;
    mud 0. 1.;
    water 0. 1.;
    /// Незащёлкнутая дверь гремит.
    rattle 0. 1.;
    /// Спущенная шина шлёпает на каждом обороте.
    flat 0. 1.;

    wind 0. 1.;
    /// Стена пыли: насколько близко и с какой стороны.
    storm 0. 1.;
    storm_pan -1. 1.;
    /// Песок сечёт по ушам и железу: у самой гибели забивает всё.
    sand 0. 1.;
    /// Погоду глушит закрытый кузов.
    muffle 0. 1.;
    crickets 0. 1.;

    /// Льётся бензин; `spill` — какая доля мимо горловины.
    pour 0. 1.;
    spill 0. 1.;
    /// Колесо катится по полу кузова.
    roll 0. 1.;
    /// Голый диск по дороге.
    rim 0. 1.;
    /// Кипит, шипит пар.
    boil 0. 1.;
}

impl VanSound {
    /// Слышно ли хоть что-то.
    fn loud(&self) -> f32 {
        let road = self.speed * (self.asphalt + self.dirt + self.mud + self.water);
        self.engine + self.horn + self.crowd + self.chips + road + self.rattle + self.flat + self.wind + self.storm + self.crickets + self.pour + self.roll + self.rim + self.boil
    }
}

/// Один слой: громкость ведём плавно по отсчётам, а пока его не слышно — не считаем.
struct Layer<const F: usize> {
    amp: f32,
    f: [Biquad; F],
}
impl<const F: usize> Default for Layer<F> {
    fn default() -> Self {
        Layer { amp: 0., f: std::array::from_fn(|_| default()) }
    }
}
impl<const F: usize> Layer<F> {
    /// Громкость в начале блока и её шаг за отсчёт; `None` — слоя не слышно.
    fn ramp(&mut self, to: f32) -> Option<(f32, f32)> {
        let was = std::mem::replace(&mut self.amp, to);
        (was.max(to) > 3e-4).then_some((was, (to - was) / BLOCK as f32))
    }
    /// `tune` — частоты фильтров и полосы ли они, `f` — отсчёт слоя.
    #[inline]
    fn add(&mut self, out: &mut Block, to: f32, tune: [(f32, f32); F], mut f: impl FnMut(&mut [Biquad; F], usize) -> f32) {
        let Some((mut g, d)) = self.ramp(to) else { return };
        for (b, (hz, q)) in self.f.iter_mut().zip(tune) {
            // добротность со знаком минус — срез сверху, а не полоса
            b.tune(q < 0., hz, q.abs(), SR);
        }
        for (i, s) in out.iter_mut().enumerate() {
            g += d;
            *s += f(&mut self.f, i) * g;
        }
    }
}

/// Медленный случайный ход 0..1: порывы, чавканье, трепет пара.
#[derive(Default, Clone, Copy)]
struct Drift(f32, f32);
impl Drift {
    fn step(&mut self, hz: f32, r: &mut Rng) -> f32 {
        let k = hz * BLOCK as f32 / SR;
        if r.range(0., 1.) < k {
            self.1 = r.range(0., 1.);
        }
        self.0 += (self.1 - self.0) * (k * 3.).min(1.);
        self.0
    }
}

/// Удары через неровные промежутки, в среднем раз в `gap` секунд.
#[derive(Default)]
struct Taps(f32);
impl Taps {
    #[inline]
    fn step(&mut self, gap: f32, r: &mut Rng) -> f32 {
        self.0 -= 1.;
        if self.0 > 0. {
            return 0.;
        }
        self.0 = gap * SR * r.range(0.25, 1.75);
        r.range(0.35, 1.)
    }
}

#[derive(Default)]
struct Cricket {
    amp: Layer<0>,
    tone: Osc,
    /// Секунд от начала трели и сколько ждать следующей.
    t: f32,
    wait: f32,
}

/// Две движущиеся форманты поверх шумного голоса. У каждого свой темп, паузы и регистр.
#[derive(Default)]
struct Murmur {
    amp: Layer<2>,
    throat: Osc,
    slope: Drift,
    vowel: Drift,
    breath: Drift,
    left: f32,
    syllables: u8,
    emphasis: f32,
}

impl Murmur {
    fn fill(&mut self, out: &mut Block, r: &mut Rng, pitch: f32, gain: f32) {
        self.left -= BLOCK as f32 / SR;
        if self.left <= 0. {
            if self.syllables == 0 {
                self.syllables = r.range(3., 10.) as u8;
                self.left = r.range(0.12, 0.67);
                self.emphasis = 0.;
            } else {
                self.syllables -= 1;
                self.left = r.range(0.09, 0.29);
                self.emphasis = r.range(0.32, 1.);
            }
        }
        let hz = pitch * (0.81 + 0.44 * self.slope.step(6., r));
        let vowel = self.vowel.step(9., r);
        let breath = self.breath.step(8., r);
        let level = self.emphasis * (self.left / 0.08).min(1.);
        let formants = [(340. + 480. * vowel, 3.6), (970. + 960. * breath, 4.4)];
        self.amp.add(out, 0.12 * gain * level, formants, |[low, high], _| {
            let x = self.throat.saw(hz) * 0.66 + r.next() * (0.46 + 0.42 * breath);
            low.step(x) + 0.37 * high.step(x)
        });
    }
}

/// Крупье пересчитывает стопку, затем некоторое время за столом тихо.
struct Chips {
    amp: Layer<0>,
    body: [Mode; 3],
    wait: usize,
    tail: usize,
    left: u8,
}

impl Default for Chips {
    fn default() -> Self {
        Self {
            amp: default(), wait: len(0.64), tail: 0, left: 0,
            body: [(1240., 0.009, 0.45), (2870., 0.017, 0.7), (4780., 0.006, 0.48)].map(Mode::new),
        }
    }
}

impl Chips {
    fn fill(&mut self, out: &mut Block, r: &mut Rng, gain: f32) {
        self.amp.add(out, 0.12 * gain, [], |_, _| {
            let mut strike = 0.;
            if self.wait == 0 {
                if self.left == 0 {
                    self.left = r.range(2., 6.) as u8;
                }
                self.left -= 1;
                self.wait = len(if self.left == 0 { r.range(1.9, 4.2) } else { r.range(0.05, 0.14) });
                self.tail = len(0.19);
                strike = r.range(0.48, 1.);
            }
            self.wait -= 1;
            if self.tail == 0 {
                return 0.;
            }
            self.tail -= 1;
            self.body.iter_mut().map(|m| m.step(strike)).sum()
        });
    }
}

#[derive(Asset, TypePath, Clone, Default)]
struct VanLoop(Arc<Wire>);

struct VanReader {
    wire: Arc<Wire>,
    to: VanSound,
    now: VanSound,
    r: Rng,
    engine: Engine,
    motor: Layer<0>,
    horn: Layer<1>,
    brass: [Osc; 2],
    talk: [Murmur; 5],
    chips: Chips,
    axle: Osc,
    axles: Layer<0>,
    asphalt: Layer<2>,
    dirt: Layer<2>,
    stones: Taps,
    mud: Layer<1>,
    water: Layer<2>,
    rattle: Layer<0>,
    knocks: Taps,
    door: [Mode; 4],
    flat: Layer<1>,
    slap: f32,
    tyre: [Mode; 2],
    wind: Layer<2>,
    storm: Layer<3>,
    crickets: [Cricket; 3],
    glug: Layer<3>,
    bubble: f32,
    spill: Layer<1>,
    drops: Taps,
    drop: [Mode; 2],
    roll: Layer<1>,
    turn: f32,
    floor: [Mode; 2],
    rim: Layer<3>,
    tooth: f32,
    boil: Layer<2>,
    drift: [Drift; 8],
    /// Громкость левого и правого уха: машина, буря, рулетка.
    ears: [[f32; 2]; 3],
    buf: [f32; BLOCK * 2],
    at: usize,
}

impl VanReader {
    fn new(wire: Arc<Wire>) -> VanReader {
        VanReader {
            wire,
            to: default(),
            now: default(),
            r: Rng::new(17),
            engine: Engine::new(),
            motor: default(),
            horn: default(),
            brass: default(),
            talk: default(),
            chips: default(),
            axle: default(),
            axles: default(),
            asphalt: default(),
            dirt: default(),
            stones: default(),
            mud: default(),
            water: default(),
            rattle: default(),
            knocks: default(),
            door: [(188., 0.035, 0.8), (431., 0.04, 0.7), (720., 0.022, 0.25), (1160., 0.01, 0.1)].map(Mode::new),
            flat: default(),
            slap: 0.,
            tyre: [(64., 0.05, 0.9), (131., 0.03, 0.6)].map(Mode::new),
            wind: default(),
            storm: default(),
            crickets: default(),
            glug: default(),
            bubble: 0.,
            spill: default(),
            drops: default(),
            drop: [(1270., 0.005, 0.6), (2130., 0.004, 0.5)].map(Mode::new),
            roll: default(),
            turn: 0.,
            floor: [(83., 0.05, 0.8), (207., 0.04, 0.45)].map(Mode::new),
            rim: default(),
            tooth: 0.,
            boil: default(),
            drift: default(),
            ears: [[PI / 4.; 2]; 3].map(|e| e.map(f32::sin)),
            buf: [0.; BLOCK * 2],
            at: BLOCK * 2,
        }
    }

    /// Следующий блок; `false` — всё стихло, петле пора кончаться.
    fn fill(&mut self) -> bool {
        self.to = self.wire.get();
        let dt = BLOCK as f32 / SR;
        let silent = self.now.engine < 1e-3;
        let engine = self.now.engine;
        // всё догоняет цель за 30 мс, а мотор стихает дольше
        let ease = 1. - (-dt / 0.03).exp();
        self.now.follow(&self.to, ease);
        self.now.engine = engine + (self.to.engine - engine) * ease * 0.3;
        if silent {
            self.now.rpm = self.to.rpm;
        }
        self.buf = [0.; BLOCK * 2];
        if self.to.loud() == 0. && self.now.loud() < 1e-3 {
            return false;
        }

        let (p, r) = (self.now, &mut self.r);
        let n: Block = std::array::from_fn(|_| r.next());
        // машина, ветер и буря звучат каждый со своей стороны
        let (mut van, mut air, mut storm) = ([0.; BLOCK], [0.; BLOCK], [0.; BLOCK]);

        // ---- мотор и мост
        if let Some(vol) = self.motor.ramp(p.engine * 0.75 * (0.85 + 0.15 * p.load)) {
            self.engine.fill(&mut van, vol, &p, r);
        }
        let k = (p.speed / 12.).min(1.4);
        let road = (p.asphalt + p.dirt + p.mud + p.water).min(1.);
        self.axles.add(&mut van, 0.02 * k * road, [], |_, _| self.axle.sine(p.speed * 33.));

        // Два язычка под капотом. Сглаживание общего слоя даёт мягкую атаку и короткий хвост.
        let [low, high] = &mut self.brass;
        self.horn.add(&mut van, 0.34 * p.horn, [(1470., -0.92)], |[f], _| {
            f.step(low.saw(367.) + 0.78 * high.saw(439.))
        });

        // ---- покрытия
        let [bump, chew, wash, gust, howl, roar, flow, steam] = &mut self.drift;
        self.asphalt.add(&mut van, 0.42 * k * p.asphalt, [(200. + p.speed * 14., -0.9), (900., 0.8)], |[a, b], i| a.step(n[i]) + 0.08 * b.step(n[i]));
        let bump = bump.step(7., r);
        let gap = 0.035 / p.speed.max(0.5);
        self.dirt.add(&mut van, k * p.dirt, [(125., -1.), (820., 1.)], |[a, b], i| {
            a.step(n[i]) * (0.55 + 0.7 * bump) + b.step(self.stones.step(gap, r) * n[i]) * 0.5
        });
        // чавкает: полоса ползает, громкость рвётся
        let chew = chew.step(4. + p.speed * 0.7, r);
        self.mud.add(&mut van, 1.5 * k.sqrt() * p.mud * (0.15 + chew * chew), [(210. + 620. * chew, 2.6)], |[a], i| a.step(n[i]));
        let wash = wash.step(5., r);
        self.water.add(&mut van, 0.6 * k.sqrt() * p.water * (0.45 + 0.7 * wash), [(560. + 480. * wash, 1.), (2900., 0.7)], |[a, b], i| a.step(n[i]) + 0.12 * b.step(n[i]));

        // ---- кузов
        let gap = 0.13 - 0.085 * p.rattle;
        self.rattle.add(&mut van, 0.2 * p.rattle, [], |_, _| {
            let x = self.knocks.step(gap, r);
            self.door.iter_mut().map(|m| m.step(x)).sum()
        });
        // резина шлёпает раз за оборот и шуршит между шлепками: чем быстрее едешь, тем чаще
        let turn = p.speed.max(0.5) / (TAU * 0.3) / SR;
        self.flat.add(&mut van, 0.75 * p.flat, [(310., 0.9)], |[a], i| {
            self.slap += turn;
            let x = if self.slap >= 1. { self.slap -= 1.; r.range(0.8, 1.) } else { 0. };
            self.tyre.iter_mut().map(|m| m.step(x)).sum::<f32>() + a.step(n[i]) * 0.5 * (1. - self.slap).powi(3)
        });

        // ---- погода; закрытый кузов срезает верх, низ проходит
        let (gust, howl, roar) = (gust.step(0.7, r), howl.step(0.5, r), roar.step(1.1, r));
        let open = 1. - p.muffle;
        let tune = [(260. + 420. * gust * (0.3 + 0.7 * open), 1.5), (760. + 520. * howl, 9.)];
        self.wind.add(&mut air, 2. * p.wind * (0.3 + 0.7 * gust) * (0.35 + 0.65 * open), tune, |[a, b], i| a.step(n[i]) + b.step(n[i]) * 0.4 * howl * open);
        let (low, mid, sand) = (2.6 - 0.7 * p.muffle, (1. + 1.1 * roar) * (0.2 + 0.8 * open), 0.025 * p.storm * open * open + 0.22 * p.sand * (0.35 + 0.65 * open) * (0.6 + 0.5 * gust));
        self.storm.add(&mut storm, p.storm * (0.7 + 0.45 * roar), [(78. + 30. * roar, -1.1), (230. + 200. * roar, 1.5), (3000., 0.7)], |[a, b, c], i| {
            a.step(n[i]) * low + b.step(n[i]) * mid + c.step(n[i]) * sand
        });

        // ---- вещи
        self.bubble = (self.bubble + dt * (4.6 + 2. * flow.step(3., r))).fract();
        let b = self.bubble;
        let gulp = (PI * b).sin().powi(2);
        self.glug.add(&mut van, 1.6 * p.pour * (1. - p.spill) * (0.12 + gulp), [(165. + 330. * b * b, 7.), (128., 4.), (2100., 0.8)], |[x, y, z], i| {
            x.step(n[i]) + 0.8 * y.step(n[i]) + 0.05 * z.step(n[i])
        });
        self.spill.add(&mut van, 0.27 * p.pour * p.spill * (0.6 + 0.5 * flow.0), [(1500., 0.6)], |[a], i| {
            let x = self.drops.step(0.012, r);
            a.step(n[i]) + self.drop.iter_mut().map(|m| m.step(x)).sum::<f32>()
        });
        // колесо переваливается по рёбрам пола
        self.roll.add(&mut van, 0.5 * p.roll, [(145., 1.1)], |[a], i| {
            self.turn += (3. + 6. * p.roll) / SR;
            let x = if self.turn >= 1. { self.turn -= 1.; r.range(0.3, 0.7) } else { 0. };
            a.step(n[i]) * 0.7 + self.floor.iter_mut().map(|m| m.step(x)).sum::<f32>()
        });
        self.rim.add(&mut van, 0.6 * p.rim, [(640. + 14. * p.speed, 4.), (1720., 6.), (3150., 5.)], |[a, b, c], i| {
            // зубец за зубцом: рычит, а не шипит
            self.tooth = (self.tooth + (34. + 5. * p.speed) / SR).fract();
            let x = n[i] * (1. - self.tooth).powi(2) * 2.;
            a.step(x) * 1.2 + b.step(x) * 0.8 + c.step(x) * 0.45
        });
        let steam = steam.step(9., r);
        self.boil.add(&mut van, 0.2 * p.boil * (0.7 + 0.4 * steam), [(4700., 0.7), (260. + 260. * steam, 4.)], |[a, b], i| a.step(n[i]) + 1.4 * b.step(n[i]) * steam);

        // ---- зал: за прилавками раздельные группы, у рулетки — один источник
        if p.crowd > 3e-4 {
            for (voice, (pitch, side)) in self.talk.iter_mut().zip([(109., 0.14), (172., 0.28), (138., 0.57), (193., 0.69), (122., 0.87)]) {
                let mut one = [0.; BLOCK];
                voice.fill(&mut one, r, pitch, p.crowd);
                for (i, s) in one.iter().enumerate() {
                    self.buf[i * 2] += s * (1. - side);
                    self.buf[i * 2 + 1] += s * side;
                }
            }
        }
        let mut table = [0.; BLOCK];
        self.chips.fill(&mut table, r, p.chips);

        // ---- по ушам
        for ((bus, pan), ears) in [(&van, p.pan), (&storm, p.storm_pan), (&table, p.chip_pan)].into_iter().zip(&mut self.ears) {
            let turn = (pan + 1.) * PI / 4.;
            let was = std::mem::replace(ears, [turn.cos(), turn.sin()]);
            for ear in 0..2 {
                let d = (ears[ear] - was[ear]) / BLOCK as f32;
                for i in 0..BLOCK {
                    self.buf[i * 2 + ear] += bus[i] * (was[ear] + d * i as f32);
                }
            }
        }
        for (i, s) in self.buf.iter_mut().enumerate() {
            *s += air[i / 2] * 0.7;
        }
        for (c, (hz, side)) in self.crickets.iter_mut().zip([(4210., 0.25), (4460., 0.62), (4690., 0.85)]) {
            c.t += dt;
            if c.t > c.wait {
                (c.t, c.wait) = (0., r.range(0.45, 1.2));
            }
            // трель — четыре коротких стрекота
            let e = if c.t < 0.136 { (PI * c.t / 0.034).sin().powi(2) } else { 0. };
            let mut one = [0.; BLOCK];
            c.amp.add(&mut one, 0.08 * p.crickets * (1. - 0.9 * p.muffle) * e, [], |_, _| c.tone.sine(hz));
            if c.amp.amp > 0. {
                for (i, s) in one.iter().enumerate() {
                    self.buf[i * 2] += s * (1. - side);
                    self.buf[i * 2 + 1] += s * side;
                }
            }
        }
        for s in &mut self.buf {
            *s = soft_clip(*s) * 0.95;
        }
        true
    }
}

impl Decodable for VanLoop {
    type Decoder = VanReader;
    fn decoder(&self) -> VanReader {
        VanReader::new(self.0.clone())
    }
}
impl Iterator for VanReader {
    type Item = Sample;
    fn next(&mut self) -> Option<Sample> {
        if self.at == self.buf.len() {
            if !self.fill() {
                return None;
            }
            self.at = 0;
        }
        self.at += 1;
        Some(self.buf[self.at - 1])
    }
}
impl Source for VanReader {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

pub fn plugin(app: &mut App) {
    app.add_audio_source::<Speaker>().add_audio_source::<VanLoop>().init_resource::<VanSound>().add_systems(PostUpdate, apply);
}

/// Раз в кадр: передать петле, что слышно; завести её, когда понадобилась. Стихнув, она кончается и убирается сама.
fn apply(
    mut commands: Commands,
    (state, game): (Res<State<AppState>>, Res<State<Game>>),
    mut sound: ResMut<VanSound>,
    (settings, paused): (Res<AudioSettings>, Res<Paused>),
    mut sources: ResMut<Assets<VanLoop>>,
    wire: Local<VanLoop>,
    mut q: Query<Option<&mut AudioSink>, With<AudioPlayer<VanLoop>>>,
) {
    // вышли из игры — писать сюда больше некому
    if game.is_changed() || !matches!(state.get(), AppState::Intro | AppState::MiniGame) {
        sound.set_if_neq(default());
    }
    wire.0.set(&sound);
    if settings.enabled && q.is_empty() && sound.loud() > 0. {
        commands.spawn((AudioPlayer(sources.add(wire.clone())), PlaybackSettings::DESPAWN.with_volume(Volume::SILENT)));
    }
    for mut sink in q.iter_mut().flatten() {
        sink.set_volume(Volume::Linear(if paused.0 || !settings.enabled { 0. } else { settings.gain(settings.sfx * settings.ambient) }));
    }
}

/// Послушать и увидеть таблицу: `CHUSHPANY_AUDIO_DUMP=папка cargo test van_sound -- --nocapture`.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{dump, to_pcm};

    /// Мощность по частотам, 1024 точки с окном Ханна, один канал.
    fn spectrum(v: &[f32]) -> Vec<f32> {
        fn fft(x: &[Vec2]) -> Vec<Vec2> {
            let n = x.len();
            if n == 1 {
                return x.to_vec();
            }
            let half = |k| fft(&x.iter().skip(k).step_by(2).copied().collect::<Vec<_>>());
            let (a, b) = (half(0), half(1));
            (0..n).map(|k| a[k % (n / 2)] + Vec2::from_angle(-TAU * k as f32 / n as f32).rotate(b[k % (n / 2)])).collect()
        }
        let mut sum = vec![0.; 512];
        let v: Vec<f32> = v.iter().copied().chain([0.; 1024]).collect();
        for w in v.windows(1024).step_by(512) {
            let w: Vec<Vec2> = w.iter().enumerate().map(|(i, s)| Vec2::new(s * (PI * i as f32 / 1024.).sin().powi(2), 0.)).collect();
            for (s, c) in sum.iter_mut().zip(fft(&w)) {
                *s += c.length_squared();
            }
        }
        sum
    }

    /// Строка таблицы: секунды, пик, громкость, постоянная составляющая, центр спектра.
    fn judge(name: &str, v: &[f32], bad: &mut Vec<String>) -> f32 {
        let n = v.len() as f32;
        let peak = v.iter().fold(0f32, |m, s| m.max(s.abs()));
        let rms = (v.iter().map(|s| s * s).sum::<f32>() / n).sqrt();
        let dc = v.iter().sum::<f32>() / n;
        let p = spectrum(v);
        let centre = p.iter().enumerate().map(|(i, p)| i as f32 * SR / 1024. * p).sum::<f32>() / p.iter().sum::<f32>();
        println!("{name:<16} {:>5.2} с  пик {peak:.2}  rms {rms:.3}  ухо {:.3}  dc {dc:+.4}  центр {centre:>5.0} Гц", n / SR, loudness(v));
        if !v.iter().all(|s| s.is_finite()) || peak >= 1. || rms < 0.004 || dc.abs() > 0.12 * rms {
            bad.push(format!("{name}: пик {peak}, rms {rms}, сдвиг {dc}"));
        }
        centre
    }

    fn save(name: &str, v: &[f32], channels: u16) {
        if let Ok(dir) = std::env::var("CHUSHPANY_AUDIO_DUMP") {
            dump(&format!("{dir}/van_{name}.wav"), &v.iter().map(|s| (s * 32000.) as i16).collect::<Vec<_>>(), channels);
        }
    }

    #[test]
    fn van_one_shots_are_sane() {
        use VanSfx::*;
        let mut bad = vec![];
        for s in VanSfx::ALL {
            let mut centre = 0.;
            for take in 0..VanSfx::TAKES {
                let (v, level) = synth(s, take);
                let v: Vec<f32> = to_pcm(&v, level).data.iter().map(|&x| x as f32 / 32768.).collect();
                let name = format!("{s:?}_{take}").replace(['(', ')'], "");
                if !(0.02..3.).contains(&(v.len() as f32 / SR)) || v[0].abs() > 0.6 || v[v.len() - 1].abs() > 0.01 {
                    bad.push(format!("{name}: {} отсчётов, края {} и {}", v.len(), v[0], v[v.len() - 1]));
                }
                centre += judge(&name, &v, &mut bad) / VanSfx::TAKES as f32;
                save(&name, &v, 1);
            }
            let range = match s {
                Slam(_) | Bump | HoodSlam | Fall | WheelOff | PullIn | Knock => 40. ..600.,
                Clank | Can | TyrePop | Post | Barrier | Stall | HoodPop | Mud => 40. ..1100.,
                Latch | Jack | Hammer | Steam | WipeLamp | Page => 1300. ..6000.,
                Nut => 2500. ..7000.,
                _ => 40. ..4000.,
            };
            if !range.contains(&centre) {
                bad.push(format!("{s:?}: центр спектра {centre} Гц"));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// Каждый слой сам по себе и что ему нужно, чтобы зазвучать.
    fn layers() -> Vec<(&'static str, VanSound)> {
        let z = VanSound::default();
        let idle = VanSound { engine: 1., rpm: 760., ..z };
        let road = VanSound { speed: 11., ..z };
        vec![
            ("horn", VanSound { horn: 1., ..z }),
            ("idle", idle),
            ("pull", VanSound { rpm: 2300., load: 1., ..idle }),
            ("fast", VanSound { rpm: 3900., load: 0.6, ..idle }),
            ("misfire", VanSound { rpm: 1500., load: 0.6, misfire: 1., ..idle }),
            ("knock", VanSound { rpm: 1500., load: 0.8, knock: 1., ..idle }),
            ("asphalt", VanSound { asphalt: 1., ..road }),
            ("dirt", VanSound { dirt: 1., ..road }),
            ("mud", VanSound { mud: 1., speed: 5., ..z }),
            ("water", VanSound { water: 1., speed: 5., ..z }),
            ("rattle", VanSound { rattle: 1., ..z }),
            ("flat", VanSound { flat: 1., speed: 5., ..z }),
            ("wind", VanSound { wind: 1., ..z }),
            ("storm", VanSound { storm: 1., ..z }),
            ("sand", VanSound { storm: 1., sand: 1., ..z }),
            ("storm_inside", VanSound { storm: 1., muffle: 1., ..z }),
            ("crickets", VanSound { crickets: 1., ..z }),
            ("pour", VanSound { pour: 1., ..z }),
            ("spill", VanSound { pour: 1., spill: 1., ..z }),
            ("roll", VanSound { roll: 1., ..z }),
            ("rim", VanSound { rim: 1., speed: 4., ..z }),
            ("boil", VanSound { boil: 1., ..z }),
            ("all", VanSound { engine: 1., horn: 0.7, rpm: 2500., load: 1., misfire: 0.5, knock: 1., pan: 0.3, speed: 11., asphalt: 0.25, dirt: 0.25, mud: 0.25, water: 0.25, rattle: 1., flat: 1., wind: 1., storm: 1., storm_pan: -0.5, sand: 1., muffle: 0.3, crickets: 1., pour: 1., spill: 0.5, roll: 1., rim: 1., boil: 1., crowd: 1., chips: 1., chip_pan: -0.2 }),
        ]
    }

    fn play(reader: &mut VanReader, s: &VanSound, secs: f32) -> Vec<f32> {
        reader.wire.set(s);
        reader.by_ref().take(len(secs) / BLOCK * BLOCK * 2).collect()
    }

    fn mono(v: &[f32]) -> Vec<f32> {
        v.chunks_exact(2).map(|s| (s[0] + s[1]) * 0.5).collect()
    }

    fn leap(v: &[f32]) -> f32 {
        v.windows(3).map(|w| (w[2] - w[0]).abs()).fold(0., f32::max)
    }

    #[test]
    fn van_loops_are_sane() {
        let (mut centre, mut bad) = (std::collections::HashMap::new(), vec![]);
        for (name, s) in layers() {
            let mut reader = VanLoop::default().decoder();
            let v = play(&mut reader, &s, 4.5);
            save(&format!("loop_{name}"), &v, 2);
            centre.insert(name, judge(name, &mono(&v[len(0.5) * 2..]), &mut bad));
            // выключили — стихает и кончается совсем
            let tail = play(&mut reader, &VanSound::default(), 3.);
            assert!(tail.len() < len(1.) * 2, "{name}: петля не кончилась, ещё {} с", tail.len() as f32 / SR / 2.);
            assert!(tail.iter().rev().take(64).all(|s| s.abs() < 0.004), "{name}: оборвалась");
            assert!(reader.next().is_none());
        }
        assert!(bad.is_empty(), "{bad:#?}");
        assert!(centre["storm"] < 500. && centre["storm_inside"] < centre["storm"] && centre["dirt"] < 700. && centre["idle"] < 500.);
        assert!(centre["crickets"] > 4000. && centre["boil"] > 2500. && centre["pour"] < centre["spill"]);
    }

    /// Рычаги дёргают рывком каждые 0.1 с: скачков в волне не больше, чем бывает в ровном звуке.
    #[test]
    fn van_loops_do_not_click() {
        let all = layers();
        for (name, s) in &all {
            let calm = |s: &VanSound| leap(&play(&mut VanLoop::default().decoder(), s, 6.));
            let other = VanSound { pan: -1., storm_pan: 1., rpm: 900., load: 0., muffle: 0.9, spill: 0.2, speed: s.speed * 0.4, ..*s };
            let limit = calm(s).max(calm(&other)) * 1.3 + 0.01;
            let mut reader = VanLoop::default().decoder();
            // одним куском: щелчок бывает как раз на стыке
            let mut v = vec![];
            for i in 0..40 {
                v.extend(play(&mut reader, [s, &other, &VanSound::default(), s][i % 4], 0.1));
                v.resize((i + 1) * (len(0.1) / BLOCK * BLOCK * 2), 0.);
            }
            println!("{name}: скачок {:.3}, обычный до {limit:.3}", leap(&v));
            assert!(leap(&v) < limit, "{name}: щёлкает");
        }
    }

    #[test]
    fn van_loops_are_cheap() {
        let ms = |s: &VanSound| {
            let mut reader = VanLoop::default().decoder();
            play(&mut reader, s, 1.);
            let best = (0..5).map(|_| { let t = std::time::Instant::now(); play(&mut reader, s, 1.); t.elapsed().as_secs_f32() * 1000. });
            best.fold(f32::MAX, f32::min)
        };
        for (name, s) in layers() {
            println!("секунда «{name}»: {:.2} мс", ms(&s));
        }
        // на занятой машине замер плавает: порог с большим запасом
        assert!(ms(&layers().last().unwrap().1) < 60.);
        let t = std::time::Instant::now();
        let worst = VanSfx::ALL.map(|s| { let t = std::time::Instant::now(); synth(s, 1); (t.elapsed(), s) }).into_iter().max_by_key(|x| x.0).unwrap();
        println!("все одиночные, один дубль: {:?}, дольше всех {worst:?}", t.elapsed());
    }

    #[test]
    fn casino_floor_is_quiet_between_stacks_and_fades_out_on_exit() {
        let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
        let crowd = VanSound { crowd: 1., ..default() };
        let room = play(&mut VanLoop::default().decoder(), &crowd, 4.);
        save("crowd", &room, 2);
        assert!((0.001..0.075).contains(&rms(&room)));
        assert!(room.chunks_exact(2).any(|s| (s[0] - s[1]).abs() > 0.001));

        // Слышно, даже когда двигатель заглушён и никто не поставил фишки.
        let mut reader = VanLoop::default().decoder();
        let chips = VanSound { chips: 1., chip_pan: 1., ..default() };
        let table = play(&mut reader, &chips, 6.);
        save("chips", &table, 2);
        assert_eq!(table.len(), 2 * len(6.));
        assert!(table.iter().step_by(2).all(|x| x.abs() < 0.001));
        let audible = table.chunks_exact(2 * len(0.1)).filter(|v| rms(v) > 0.001).count();
        assert!((2..25).contains(&audible), "{audible} звучащих десятых секунды");
        let mut speaker = VanLoop::default().decoder();
        play(&mut speaker, &VanSound { crowd: 1., ..chips }, 1.);
        let tail = play(&mut speaker, &VanSound::default(), 1.);
        assert!(tail.len() < 2 * len(0.5) && tail.iter().rev().take(64).all(|x| x.abs() < 0.001));
        assert_eq!(speaker.next(), None);
    }

    #[test]
    fn radio_resumes_in_stereo_and_closed_doors_filter_the_sound() {
        // В начале тишина, затем меняющий знак сигнал для проверки низкочастотного фильтра.
        let samples = (0..2000).flat_map(|n| [if n < 800 { 0 } else if n % 2 == 0 { 12000 } else { -12000 }; 2]).collect::<Vec<i16>>();
        let speaker = Speaker::new(0, samples.into());
        let sound = |air| {
            speaker.set(800. / SR, 1., 1., air);
            speaker.decoder().take(2048).collect::<Vec<_>>()
        };
        let direct = sound(1.);
        assert!(direct.iter().step_by(2).all(|&left| left == 0.));
        assert!(direct[257].abs() > 0.1);
        assert!(direct[2047].abs() > 0.3);
        let outside = sound(0.);
        assert!(outside[2047].abs() < direct[2047].abs() * 0.15);
    }

    /// Петля одна, без звука её нет вовсе, а вышли из игры — всё обнулилось.
    #[test]
    fn van_loop_lives_only_when_needed() {
        for enabled in [true, false] {
            let mut app = App::new();
            app.add_plugins((bevy::state::app::StatesPlugin, bevy::asset::AssetPlugin::default()))
                .init_state::<Game>()
                .insert_state(AppState::MiniGame)
                .init_asset::<VanLoop>()
                .init_resource::<VanSound>()
                .init_resource::<Paused>()
                .insert_resource(AudioSettings { enabled, master: 1., music: 1., sfx: 1., ambient: 1. })
                .add_systems(PostUpdate, apply);
            let count = |app: &mut App| app.world_mut().query::<&AudioPlayer<VanLoop>>().iter(app.world()).count();
            app.update();
            app.update();
            assert_eq!(count(&mut app), 0, "тишина, а петля есть");
            for wind in [0.5, 1.] {
                app.world_mut().resource_mut::<VanSound>().wind = wind;
                app.update();
                assert_eq!(count(&mut app), enabled as usize);
            }
            app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::Results);
            app.update();
            assert_eq!(*app.world().resource::<VanSound>(), VanSound::default());
        }
    }
}

/// Радио воспроизводит звук из MusicBank с общей позиции. У машины один динамик,
/// поэтому сводим в моно, пропускаем через двери, затем разводим по ушам.
#[derive(Asset, TypePath)]
pub(crate) struct Speaker {
    pub track: usize,
    samples: Arc<[i16]>,
    wire: Arc<Tuner>,
}

#[derive(Default)]
struct Tuner {
    /// Позиция в стереокадрах, доля прямого звука, громкость по ушам.
    frame: AtomicU32,
    air: AtomicU32,
    gain: [AtomicU32; 2],
}

impl Speaker {
    pub fn new(track: usize, samples: Arc<[i16]>) -> Self {
        Self { track, samples, wire: default() }
    }

    pub fn set(&self, time: f32, pan: f32, gain: f32, air: f32) {
        self.wire.frame.store((time * SR) as u32, Relaxed);
        self.wire.air.store(air.to_bits(), Relaxed);
        for (ear, weight) in self.wire.gain.iter().zip(crate::audio::split(pan)) {
            ear.store((weight * gain).to_bits(), Relaxed);
        }
    }
}

pub(crate) struct RadioReader {
    samples: Arc<[i16]>,
    wire: Arc<Tuner>,
    frame: usize,
    last: usize,
    gain: [f32; 2],
    filter: Lp,
    right: Option<f32>,
}

impl Decodable for Speaker {
    type Decoder = RadioReader;
    fn decoder(&self) -> RadioReader {
        let frame = self.wire.frame.load(Relaxed) as usize;
        RadioReader {
            samples: self.samples.clone(), wire: self.wire.clone(), frame, last: frame,
            gain: [0.; 2], filter: Lp::new(750.), right: None,
        }
    }
}

impl Iterator for RadioReader {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        if let Some(r) = self.right.take() {
            return Some(r);
        }
        // На медленном клиенте и после перемотки возвращаемся к общему времени,
        // не переставляя головку из-за обычной задержки аудиобуфера.
        if self.frame % BLOCK == 0 {
            let at = self.wire.frame.load(Relaxed) as usize;
            if at != self.last && at.abs_diff(self.frame) > RATE as usize / 5 {
                self.frame = at;
                self.gain = [0.; 2];
            }
            self.last = at;
        }
        let k = self.frame * 2;
        let samples = self.samples.get(k..k + 2)?;
        self.frame += 1;
        let dry = (samples[0] as f32 + samples[1] as f32) / 65536.;
        let closed = self.filter.step(dry);
        let value = closed + (dry - closed) * f32::from_bits(self.wire.air.load(Relaxed));
        for (level, target) in self.gain.iter_mut().zip(&self.wire.gain) {
            *level += 0.004 * (f32::from_bits(target.load(Relaxed)) - *level);
        }
        self.right = Some(value * self.gain[1]);
        Some(value * self.gain[0])
    }
}

impl Source for RadioReader {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> ChannelCount { ChannelCount::new(2).unwrap() }
    fn sample_rate(&self) -> SampleRate { SampleRate::new(RATE).unwrap() }
    fn total_duration(&self) -> Option<Duration> { None }
}
