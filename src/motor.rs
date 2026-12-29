//! Звук моторов: каждая вспышка в цилиндре — хлопок, дальше его красят выхлопная труба и кузов.
//! Один источник сводит все машины, ветер, шины и мост; экран каждый кадр говорит ему, что звучит.
use std::f32::consts::{PI, TAU};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use bevy::audio::{ChannelCount, Decodable, Sample, SampleRate, Source};
use bevy::prelude::*;

/// Обороты, на которых записаны петли; между ними — плавный переход.
const REVS: [f32; 4] = [1000., 1900., 3300., 5400.];
/// Частота петель и частота вывода.
const SR: f32 = 22050.;
const OUT: u32 = 32000;
/// Отсчётов между сверками с экраном.
const BLOCK: usize = 64;
/// Километры в час тут ни при чём: обороты на метр в секунду для каждой передачи.
const GEAR: [f32; 4] = [3.67, 2.1, 1.36, 1.];
const WHEEL: f32 = 0.31;

fn noise(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed as f32 / u32::MAX as f32 * 2. - 1.
}

/// Фильтр второго порядка: полоса или срез сверху.
#[derive(Clone, Default)]
pub struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    x: [f32; 2],
    y: [f32; 2],
}
impl Biquad {
    /// `low` — срез сверху, иначе полоса.
    pub fn tune(&mut self, low: bool, f: f32, q: f32, rate: f32) {
        let (sin, cos) = (TAU * f.min(rate * 0.45) / rate).sin_cos();
        let al = sin / 2. / q;
        let a0 = 1. + al;
        self.b = if low { [(1. - cos) / 2., 1. - cos, (1. - cos) / 2.] } else { [al, 0., -al] }.map(|b| b / a0);
        self.a = [-2. * cos / a0, (1. - al) / a0];
    }
    #[inline]
    pub fn step(&mut self, v: f32) -> f32 {
        let o = self.b[0] * v + self.b[1] * self.x[0] + self.b[2] * self.x[1] - self.a[0] * self.y[0] - self.a[1] * self.y[1];
        self.x = [v, self.x[0]];
        self.y = [o, self.y[0]];
        o
    }
}

/// Петля мотора на постоянных оборотах.
fn engine(rpm: f32) -> Vec<f32> {
    // цилиндры чуть разные — отсюда бульканье
    let (late, loud) = ([0., 0.011, -0.007, 0.005], [1., 0.8, 1.1, 0.88]);
    let mut seed = 7;
    let cyc = 120. / rpm;
    let n = (1.8 / cyc).round().max(8.) as usize;
    let len = (n as f32 * cyc * SR).round() as usize;
    let mut x = vec![0f32; len];
    for i in 0..n {
        for j in 0..4 {
            let t0 = (i as f32 + j as f32 / 4. + late[j] + noise(&mut seed) * 0.0015) * cyc * SR;
            let t0 = t0.floor() as i32;
            let a = (0.02 * cyc * SR).max(9.);
            let amp = loud[j] * (1. + noise(&mut seed) * 0.07);
            for k in 0..(a * 9.) as i32 {
                let u = k as f32 / a;
                x[(t0 + k).rem_euclid(len as i32) as usize] += amp * u * (1. - u).exp() * (1. + noise(&mut seed) * 0.38);
            }
            // клапана
            let c0 = t0 + (cyc * SR * 0.11) as i32;
            for k in 0..40 {
                x[(c0 + k).rem_euclid(len as i32) as usize] += noise(&mut seed) * 0.1 * (-k as f32 / 9.).exp();
            }
        }
    }
    let mean = x.iter().sum::<f32>() / len as f32;
    let mut body = [(85., 1.4, 1.1), (170., 2., 1.), (390., 2.2, 0.95), (820., 1.8, 0.7), (1700., 1.4, 0.4), (3400., 1.2, 0.16)].map(|(f, q, g)| {
        let mut b = Biquad::default();
        b.tune(false, f, q, SR);
        (b, g)
    });
    // эхо в трубе; три прохода, чтобы петля сошлась без щелчка
    let (mut pipe, mut at, mut soft) = (vec![0f32; (0.0105 * SR) as usize], 0, 0.);
    let mut y = vec![0f32; len];
    for _ in 0..3 {
        for (x, y) in x.iter().zip(&mut y) {
            soft += (pipe[at] - soft) * 0.3;
            let v = x - mean - soft * 0.5;
            pipe[at] = v;
            at = (at + 1) % pipe.len();
            *y = v * 0.22 + body.iter_mut().map(|(b, g)| b.step(v) * *g).sum::<f32>();
        }
    }
    let k = 0.3 / (y.iter().map(|v| v * v).sum::<f32>() / len as f32).sqrt();
    y.iter().map(|v| (v * k * 2.35).tanh() / 2.05).collect()
}

fn loops() -> &'static [Vec<f32>; 4] {
    static LOOPS: OnceLock<[Vec<f32>; 4]> = OnceLock::new();
    LOOPS.get_or_init(|| REVS.map(engine))
}

/// Мотор и коробка на четыре передачи: на старте и с ручником сцепление выжато.
#[derive(Clone)]
pub struct Gearbox {
    pub rpm: f32,
    pub load: f32,
    gear: usize,
    cut: f32,
}
impl Default for Gearbox {
    fn default() -> Self {
        Gearbox { rpm: 900., load: 0., gear: 0, cut: 0. }
    }
}
impl Gearbox {
    /// `v` — скорость вдоль машины, м/с; `free` — сцепление выжато; `spin` — буксуют ли колёса.
    pub fn step(&mut self, dt: f32, v: f32, gas: f32, free: bool, spin: f32) {
        let per = |g: usize| GEAR[g] * 4.4 * 60. / (TAU * WHEEL);
        let gas = if (gas > 0. && v > -0.4) || (gas < 0. && v < 0.4) { gas.abs() } else { 0. };
        let v = v.abs();
        let want = if free { 900. + gas * 4300. } else { (900. + if v < 5. { gas * 1700. } else { 0. }).max(v * per(self.gear)) + spin.min(1.) * 500. };
        let rate = if !free { 15. } else if want > self.rpm { 7. } else { 3.5 };
        self.rpm += (want.min(6200.) - self.rpm) * (1. - (-dt * rate).exp());
        self.cut -= dt;
        if !free && self.cut < -0.25 {
            if self.gear < 3 && v * per(self.gear) > 5200. {
                (self.gear, self.cut) = (self.gear + 1, 0.2);
            } else if self.gear > 0 && v * per(self.gear - 1) < 3700. {
                (self.gear, self.cut) = (self.gear - 1, 0.14);
            }
        }
        let (to, rate) = if self.cut > 0. { (0., 40.) } else { (gas, 12.) };
        self.load += (to - self.load) * (1. - (-dt * rate).exp());
    }
}

/// Что слышно от одной машины.
#[derive(Clone, Copy, Default)]
pub struct Tone {
    pub rpm: f32,
    pub load: f32,
    pub vol: f32,
    /// −1 слева … 1 справа.
    pub side: f32,
}

/// Что слышно сейчас всё вместе.
#[derive(Clone, Default)]
pub struct Mix {
    pub cars: Vec<Tone>,
    /// Своя скорость, м/с: ветер и вой моста.
    pub speed: f32,
    /// Визг шин, 0..1.
    pub squeal: f32,
    pub vol: f32,
}

#[derive(Asset, TypePath, Clone, Default)]
pub struct Motors(pub Arc<Mutex<Mix>>);

#[derive(Clone, Default)]
struct Voice {
    now: Tone,
    pos: [f32; 4],
    low: Biquad,
}

pub struct MotorsReader {
    mix: Arc<Mutex<Mix>>,
    to: Mix,
    voices: Vec<Voice>,
    speed: f32,
    squeal: f32,
    vol: f32,
    wind: Biquad,
    tyre: Biquad,
    howl: f32,
    seed: u32,
    buf: [f32; BLOCK * 2],
    at: usize,
}

impl MotorsReader {
    fn fill(&mut self) {
        // экран занят — доигрываем прежнее
        if let Ok(m) = self.mix.try_lock() {
            self.to.clone_from(&m);
        }
        self.buf = [0.; BLOCK * 2];
        // громкости догоняют цель за 30 мс
        let ease = 1. - (-(BLOCK as f32) / OUT as f32 / 0.03).exp();
        self.voices.resize(self.to.cars.len(), default());
        let loops = loops();
        for (v, to) in self.voices.iter_mut().zip(&self.to.cars) {
            let was = v.now;
            v.now.rpm = if was.rpm == 0. { to.rpm } else { was.rpm + (to.rpm - was.rpm) * ease };
            v.now.load += (to.load - was.load) * ease;
            v.now.side += (to.side - was.side) * ease;
            let (rpm, load) = (v.now.rpm.max(300.), v.now.load);
            let vol = to.vol * (0.42 + 0.58 * load) * (0.55 + 0.45 * (rpm / 5000.).min(1.));
            v.now.vol += (vol - was.vol) * ease;
            if v.now.vol.max(was.vol) < 0.002 {
                continue;
            }
            let k = (0..2).take_while(|&k| rpm > REVS[k + 1]).count();
            let m = ((rpm / REVS[k]).ln() / (REVS[k + 1] / REVS[k]).ln()).clamp(0., 1.);
            let gains = [(1. - m).powf(0.7), m.powf(0.7)];
            let (dark, bright) = (420. + rpm * 0.12, 1100. + rpm * 0.75);
            v.low.tune(true, dark + (bright - dark) * load, 1., OUT as f32);
            let turn = (v.now.side + 1.) * PI / 4.;
            let (l, r) = (turn.cos(), turn.sin());
            for i in 0..BLOCK {
                let mut s = 0.;
                for (j, g) in [k, k + 1].into_iter().zip(gains) {
                    let data = &loops[j];
                    let p = v.pos[j];
                    let (a, b) = (data[p as usize % data.len()], data[(p as usize + 1) % data.len()]);
                    s += (a + (b - a) * p.fract()) * g;
                    v.pos[j] = (p + rpm / REVS[j] * SR / OUT as f32) % data.len() as f32;
                }
                let s = v.low.step(s) * (was.vol + (v.now.vol - was.vol) * i as f32 / BLOCK as f32);
                self.buf[i * 2] += s * l;
                self.buf[i * 2 + 1] += s * r;
            }
        }
        self.speed += (self.to.speed - self.speed) * ease;
        self.squeal += (self.to.squeal - self.squeal) * ease;
        let v = self.speed;
        self.wind.tune(true, 500., 0.7, OUT as f32);
        self.tyre.tune(false, 640. + v * 21., 4.8, OUT as f32);
        let (wind, tyre, howl) = (0.09 * (v / 30.).powi(2).min(1.), self.squeal * 0.43, 0.012 * (v / 20.).min(1.));
        let turn = v.max(1.) / (TAU * WHEEL) * 41. / OUT as f32;
        for i in 0..BLOCK {
            let n = noise(&mut self.seed);
            self.howl = (self.howl + turn).fract();
            self.vol += (self.to.vol - self.vol) * 0.0002;
            let all = self.wind.step(n) * wind + self.tyre.step(n) * tyre + ((self.howl - 0.5).abs() * 4. - 1.) * howl;
            for s in &mut self.buf[i * 2..i * 2 + 2] {
                // мягкий потолок: десять моторов не хрипят
                *s = ((*s + all) * self.vol * 1.7).tanh() * 0.7;
            }
        }
    }
}

impl Decodable for Motors {
    type Decoder = MotorsReader;
    fn decoder(&self) -> MotorsReader {
        MotorsReader {
            mix: self.0.clone(),
            to: default(),
            voices: vec![],
            speed: 0.,
            squeal: 0.,
            vol: 0.,
            wind: default(),
            tyre: default(),
            howl: 0.,
            seed: 11,
            buf: [0.; BLOCK * 2],
            at: BLOCK * 2,
        }
    }
}
impl Iterator for MotorsReader {
    type Item = Sample;
    fn next(&mut self) -> Option<Sample> {
        if self.at == self.buf.len() {
            self.fill();
            self.at = 0;
        }
        self.at += 1;
        Some(self.buf[self.at - 1])
    }
}
impl Source for MotorsReader {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(OUT).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Разгон с места: без NaN и щелчков, передачи переключаются, обороты в рабочих пределах.
    /// Послушать: `CHUSHPANY_AUDIO_DUMP=папка cargo test motors_are_sane`.
    #[test]
    fn motors_are_sane() {
        let motors = Motors::default();
        let mut reader = motors.decoder();
        let (mut box_, mut out, mut top) = (Gearbox::default(), vec![], 0);
        for f in 0..60 * 14 {
            let t = f as f32 / 60.;
            let v = if t < 1. { 0. } else if t < 11. { 27. * (1. - (-(t - 1.) / 4.5).exp()) } else { 24. - (t - 11.) * 6. };
            box_.step(1. / 60., v, if t < 11. { 1. } else { 0. }, t < 1., 0.);
            top = top.max(box_.gear);
            assert!((700. ..6300.).contains(&box_.rpm), "{t}: {}", box_.rpm);
            let me = Tone { rpm: box_.rpm, load: box_.load, vol: 0.62, side: 0. };
            let rival = Tone { rpm: box_.rpm * 0.94, vol: 0.34 / (1. + ((t - 7.) * 6. / 8.).powi(2)), side: (t - 7.).clamp(-0.8, 0.8), ..me };
            *motors.0.lock().unwrap() = Mix { cars: vec![me, rival], speed: v, squeal: if (8. ..9.).contains(&t) { 0.7 } else { 0. }, vol: 0.8 };
            out.extend(reader.by_ref().take(OUT as usize / 60 * 2));
        }
        assert!(top >= 2, "коробка застряла на {top}");
        assert!(out.iter().all(|s| s.is_finite() && s.abs() < 0.75));
        let loudness = |a: f32, b: f32| {
            let s = &out[(a * OUT as f32) as usize * 2..(b * OUT as f32) as usize * 2];
            (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
        };
        assert!(loudness(3., 6.) > 0.06, "мотора не слышно: {}", loudness(3., 6.));
        if let Ok(dir) = std::env::var("CHUSHPANY_AUDIO_DUMP") {
            let pcm: Vec<i16> = out.iter().map(|s| (s * 32000.) as i16).collect();
            crate::audio::dump(&format!("{dir}/motors.wav"), &pcm, 2);
        }
    }
}
