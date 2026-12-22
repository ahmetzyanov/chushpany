//! Синтез звука при запуске, без файлов: осцилляторы, фильтры, ревербератор, инструменты
//! и три музыкальные петли. Своя случайность (`Rng`): звук не трогает случайность игры по сети.
//!
//! Звук нарочно тёплый: синусы, FM-электропиано, щипок Карплуса — Стронга, всё через фильтры
//! и общую реверберацию. Квадрат остался только в мелодии мини-игр, и тот под фильтром.
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

pub const RATE: u32 = 32000;
pub const SR: f32 = RATE as f32;

pub fn len(secs: f32) -> usize {
    (secs.max(0.0) * SR) as usize
}

/// Частота MIDI-ноты (69 — ля первой октавы, 440 Гц).
pub fn hz(midi: f32) -> f32 {
    440.0 * 2f32.powf((midi - 69.0) / 12.0)
}

// ================================================================= кирпичики

pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Rng {
        Rng(seed.wrapping_mul(2654435761).max(1))
    }
    /// −1..1
    pub fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * (self.next() * 0.5 + 0.5)
    }
}

/// Однополюсный фильтр нижних частот.
pub struct Lp {
    y: f32,
    c: f32,
}

impl Lp {
    pub fn new(fc: f32) -> Lp {
        Lp { y: 0.0, c: 1.0 - (-TAU * fc / SR).exp() }
    }
    pub fn step(&mut self, x: f32) -> f32 {
        self.y += (x - self.y) * self.c;
        self.y
    }
}

/// Фильтр с резонансом (state variable, TPT): шаг отдаёт (низы, полоса, верхи).
#[derive(Default)]
pub struct Svf(f32, f32);

impl Svf {
    pub fn step(&mut self, x: f32, fc: f32, q: f32) -> (f32, f32, f32) {
        let g = (PI * fc.clamp(20.0, SR * 0.45) / SR).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let (a2, a3) = (g * a1, g * g * a1);
        let v3 = x - self.1;
        let v1 = a1 * self.0 + a2 * v3;
        let v2 = self.1 + a2 * self.0 + a3 * v3;
        self.0 = 2.0 * v1 - self.0;
        self.1 = 2.0 * v2 - self.1;
        (v2, v1, x - k * v1 - v2)
    }
}

/// Фаза осциллятора 0..1. Пила и квадрат — со сглаженными скачками (polyBLEP), чтобы не звенели.
#[derive(Default, Clone, Copy)]
pub struct Osc(pub f32);

fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let t = t / dt;
        2.0 * t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + 2.0 * t + 1.0
    } else {
        0.0
    }
}

impl Osc {
    fn adv(&mut self, f: f32) {
        self.0 = (self.0 + f / SR).fract();
    }
    pub fn sine(&mut self, f: f32) -> f32 {
        let s = (TAU * self.0).sin();
        self.adv(f);
        s
    }
    pub fn saw(&mut self, f: f32) -> f32 {
        let dt = f / SR;
        let s = 2.0 * self.0 - 1.0 - blep(self.0, dt);
        self.adv(f);
        s
    }
    pub fn square(&mut self, f: f32, duty: f32) -> f32 {
        let dt = f / SR;
        let s = if self.0 < duty { 1.0 } else { -1.0 } + blep(self.0, dt) - blep((self.0 + 1.0 - duty).fract(), dt);
        self.adv(f);
        s
    }
}

/// Огибающая: плавная атака `a`, спад с постоянной времени `d` (0 — без спада),
/// после `dur` — отпускание за `r` секунд до нуля.
pub fn env(t: f32, dur: f32, a: f32, d: f32, r: f32) -> f32 {
    env_with(t, dur, a, if d > 0.0 { (-t / d).exp() } else { 1.0 }, r)
}

/// `env` с уже посчитанным спадом `dec`.
fn env_with(t: f32, dur: f32, a: f32, dec: f32, r: f32) -> f32 {
    let att = if t < a { let x = t / a; x * x * (3.0 - 2.0 * x) } else { 1.0 };
    let rel = if t > dur { ((dur + r - t) / r).max(0.0).powi(2) } else { 1.0 };
    att * dec * rel
}

/// Голос длиной `secs`: f(t) для каждого отсчёта.
pub fn voice(secs: f32, mut f: impl FnMut(f32) -> f32) -> Vec<f32> {
    (0..len(secs)).map(|i| f(i as f32 / SR)).collect()
}

/// Сложить `b` в `a` со сдвигом `at` секунд (a растёт при нужде).
pub fn add(a: &mut Vec<f32>, b: &[f32], at: f32, gain: f32) {
    let o = len(at);
    if a.len() < o + b.len() {
        a.resize(o + b.len(), 0.0);
    }
    for (i, s) in b.iter().enumerate() {
        a[o + i] += s * gain;
    }
}

/// Мягкий ограничитель: до 0.6 линейно, выше плавно упирается в 1.
pub fn soft_clip(x: f32) -> f32 {
    let a = x.abs();
    if a < 0.6 { x } else { x.signum() * (0.6 + 0.4 * ((a - 0.6) / 0.4).tanh()) }
}

/// Для измерения громкости: срезать низы ниже ~120 Гц, их ухо (и динамик ноутбука) слышит слабее.
fn weigh(v: impl Iterator<Item = f32>) -> impl Iterator<Item = f32> {
    let (mut a, mut b) = (Lp::new(120.0), Lp::new(120.0));
    v.map(move |x| {
        let h = x - a.step(x);
        h - b.step(h)
    })
}

/// Громкость «на слух»: наибольшее среднеквадратичное по окнам 50 мс, без глубоких низов.
pub fn loudness(v: &[f32]) -> f32 {
    let v: Vec<f32> = weigh(v.iter().copied()).collect();
    let w = len(0.05).max(1);
    let mut best = 0.0f32;
    let mut i = 0;
    while i < v.len() {
        let e = &v[i..(i + w).min(v.len())];
        best = best.max((e.iter().map(|s| s * s).sum::<f32>() / w as f32).sqrt());
        i += w / 4;
    }
    best
}

/// Ревербератор как Freeverb: шесть гребёнок с затуханием и два всепропускающих звена.
struct Reverb {
    combs: Vec<(Vec<f32>, usize, f32)>,
    aps: Vec<(Vec<f32>, usize)>,
    fb: f32,
    damp: f32,
}

impl Reverb {
    fn new(size: f32, damp: f32, spread: usize) -> Reverb {
        let k = SR / 44100.0;
        Reverb {
            combs: [1116, 1188, 1277, 1356, 1422, 1557].iter().map(|&n| (vec![0.0; ((n + spread) as f32 * k) as usize], 0, 0.0)).collect(),
            aps: [556, 341].iter().map(|&n| (vec![0.0; ((n + spread) as f32 * k) as usize], 0)).collect(),
            fb: 0.7 + 0.28 * size,
            damp,
        }
    }

    fn step(&mut self, s: f32) -> f32 {
        let input = s * 0.02;
        let mut y = 0.0;
        for (buf, p, store) in &mut self.combs {
            let o = buf[*p];
            *store = o * (1.0 - self.damp) + *store * self.damp;
            buf[*p] = input + *store * self.fb;
            *p = (*p + 1) % buf.len();
            y += o;
        }
        for (buf, p) in &mut self.aps {
            let b = buf[*p];
            buf[*p] = y + b * 0.5;
            *p = (*p + 1) % buf.len();
            y = b - y;
        }
        y
    }
}

/// Хвост комнаты для одиночного звука: сухой + `wet` реверберации.
pub fn room(mut v: Vec<f32>, wet: f32, size: f32) -> Vec<f32> {
    v.resize(v.len() + len(0.25 + size), 0.0);
    let mut rv = Reverb::new(size, 0.5, 0);
    v.iter().map(|d| d + rv.step(*d) * wet).collect()
}

// ================================================================= инструменты

/// FM-электропиано: тёплое «тело» и короткий звон язычка; чуть плывёт, как старая плёнка.
pub fn epiano(f: f32, dur: f32, vel: f32) -> Vec<f32> {
    epiano_with(&mut vec![], f, dur, vel)
}

/// `epiano`, где всё, что зависит только от времени (плывущая высота и четыре спада), берётся из `tab`:
/// таблица общая для всех нот петли и растёт под самую длинную.
fn epiano_with(tab: &mut Vec<[f32; 5]>, f: f32, dur: f32, vel: f32) -> Vec<f32> {
    let n = len(dur + 0.4);
    for i in tab.len()..n {
        let t = i as f32 / SR;
        tab.push([1.0 + 0.0015 * (TAU * 0.7 * t).sin(), (-t * 5.0).exp(), (-t * 25.0).exp(), (-t * 7.0).exp(), (-t / 1.8).exp()]);
    }
    let mut p = 0.0f32;
    tab[..n]
        .iter()
        .enumerate()
        .map(|(i, &[drift, e5, e25, e7, dec])| {
            p = (p + f * drift / SR).fract();
            let idx = vel * (0.2 + 1.1 * e5);
            let body = (TAU * p + idx * (TAU * p).sin()).sin();
            let tine = (TAU * p + 0.7 * e25 * (TAU * (p * 14.0).fract()).sin()).sin() * e7;
            (body + 0.25 * vel * tine) * env_with(i as f32 / SR, dur, 0.003, dec, 0.4) * vel * 0.5
        })
        .collect()
}

/// Подложка: три расстроенные пилы под двойным фильтром, медленная атака.
pub fn pad(f: f32, dur: f32, bright: f32) -> Vec<f32> {
    let mut o = [Osc(0.0), Osc(0.33), Osc(0.71)];
    let fc = (f * (1.5 + 4.0 * bright)).min(3000.0);
    let (mut l1, mut l2) = (Lp::new(fc), Lp::new(fc));
    voice(dur + 1.2, |t| {
        let s = o[0].saw(f * 0.9945) + o[1].saw(f) + o[2].saw(f * 1.0057);
        let breathe = 1.0 + 0.12 * (TAU * 0.23 * t + f).sin();
        l2.step(l1.step(s)) * env(t, dur, 0.7, 0.0, 1.2) * breathe * 0.3
    })
}

/// Мягкий бас: синус с парой обертонов (слышно и на ноутбуке).
pub fn sub(f: f32, dur: f32) -> Vec<f32> {
    let mut o = Osc::default();
    voice(dur + 0.12, |t| {
        let p = TAU * o.0;
        o.adv(f);
        let s = p.sin() + 0.3 * (2.0 * p).sin() + 0.1 * (3.0 * p).sin();
        (1.4 * s).tanh() * env(t, dur, 0.008, 2.5, 0.12)
    })
}

/// Упругий бас для мини-игр: пила, фильтр закрывается после удара.
pub fn pluck_bass(f: f32, dur: f32) -> Vec<f32> {
    let (mut o, mut o2, mut flt) = (Osc::default(), Osc(0.5), Svf::default());
    voice(dur + 0.06, |t| {
        let s = o.saw(f) * 0.7 + o2.sine(f * 0.5) * 0.6;
        let (lp, _, _) = flt.step(s, f * 1.5 + 1600.0 * (-t * 14.0).exp(), 1.1);
        lp * env(t, dur, 0.003, 0.6, 0.06)
    })
}

/// Щипок струны (Карплус — Стронг): тёплая гитара или арфа. `bright` 0..1.
pub fn pluck(f: f32, dur: f32, bright: f32, rng: &mut Rng) -> Vec<f32> {
    let d = SR / f - 0.5;
    let n = len(dur + 0.25);
    let mut y = vec![0.0f32; n];
    let mut ex = Lp::new(800.0 + 5000.0 * bright);
    for i in 0..n {
        let exc = if (i as f32) < d { ex.step(rng.next()) } else { 0.0 };
        let pos = i as f32 - d;
        let fb = if pos >= 1.0 {
            let j = pos as usize;
            let fr = pos - j as f32;
            let a = y[j] + (y[j + 1] - y[j]) * fr;
            let b = y[j - 1] + (y[j] - y[j - 1]) * fr;
            0.5 * (a + b)
        } else {
            0.0
        };
        // после отпускания струну глушат
        let g = if (i as f32) < dur * SR { 0.996 } else { 0.93 };
        y[i] = exc + g * fb;
    }
    for (i, s) in y.iter_mut().enumerate() {
        *s *= env(i as f32 / SR, dur, 0.002, 0.0, 0.25) * 0.8;
    }
    y
}

/// Колокольчик / калимба (FM): `ratio` — отношение модулятора, `decay` — длина звона.
pub fn bell(f: f32, ratio: f32, index: f32, decay: f32) -> Vec<f32> {
    let mut p = 0.0f32;
    voice(decay * 4.0, |t| {
        p = (p + f / SR).fract();
        let i = index * (-t / (decay * 0.4)).exp();
        (TAU * p + i * (TAU * (p * ratio).fract()).sin()).sin() * env(t, decay * 4.0, 0.002, decay, 0.05) * 0.5
    })
}

/// Маримба: основной тон и четвёртый обертон, который гаснет быстрее.
pub fn marimba(f: f32, decay: f32) -> Vec<f32> {
    let mut o = Osc::default();
    voice(decay * 5.0, |t| {
        let p = TAU * o.0;
        o.adv(f);
        let s = p.sin() * (-t / decay).exp() + 0.25 * (4.0 * p).sin() * (-t / (decay * 0.2)).exp();
        s * env(t, decay * 5.0, 0.001, 0.0, 0.05) * 0.6
    })
}

/// Мелодия мини-игр: два квадрата под фильтром — кивок восьми битам, но без визга.
pub fn lead(f: f32, dur: f32) -> Vec<f32> {
    let (mut a, mut b, mut flt) = (Osc::default(), Osc(0.25), Svf::default());
    voice(dur + 0.12, |t| {
        let vib = 1.0 + 0.004 * ((t - 0.2).max(0.0) * 6.0).min(1.0) * (TAU * 5.5 * t).sin();
        let s = a.square(f * vib, 0.5) * 0.5 + b.square(f * vib * 1.004, 0.3) * 0.5;
        let (lp, _, _) = flt.step(s, (f * 3.0).min(2400.0) + 900.0 * (-t * 10.0).exp(), 0.8);
        lp * env(t, dur, 0.006, 0.0, 0.12) * (0.75 + 0.25 * (-t * 6.0).exp()) * 0.45
    })
}

pub fn kick(vel: f32) -> Vec<f32> {
    let (mut o, mut rng, mut lp) = (Osc::default(), Rng::new(3), Lp::new(2500.0));
    voice(0.45, |t| {
        let body = o.sine(55.0 + 75.0 * (-t * 30.0).exp()) * (-t * 9.0).exp();
        let click = lp.step(rng.next()) * (-t * 300.0).exp() * 0.4;
        (1.6 * (body + click)).tanh() * vel * env(t, 0.45, 0.002, 0.0, 0.05)
    })
}

/// Малый барабан; `soft` 0..1 — тише и глуше (лоу-фай).
pub fn snare(vel: f32, soft: f32, rng: &mut Rng) -> Vec<f32> {
    let (mut o, mut flt, mut lp) = (Osc::default(), Svf::default(), Lp::new(7000.0 - 4500.0 * soft));
    voice(0.3, |t| {
        let body = o.sine(185.0 - 30.0 * t) * (-t * 28.0).exp() * 0.6;
        let (_, bp, _) = flt.step(rng.next(), 1900.0, 0.6);
        lp.step(body + bp * 1.4 * (-t * (16.0 + 10.0 * soft)).exp()) * vel * env(t, 0.3, 0.001, 0.0, 0.04)
    })
}

/// Тарелка: шум без низов, `open` — открытая и длинная.
pub fn hat(vel: f32, open: bool, rng: &mut Rng) -> Vec<f32> {
    let (mut lo, mut hi) = (Lp::new(6500.0), Lp::new(11000.0));
    let d = if open { 0.09 } else { 0.022 };
    voice(d * 5.0, |t| {
        let n = rng.next();
        hi.step(n - lo.step(n)) * (-t / d).exp() * vel * 0.8
    })
}

// ================================================================= сведение

/// Точка, где счёт петли можно прервать до следующего кадра: петля считается полсекунды, а браузер
/// рисует и считает звук в одном потоке. Кто и сколько считает за кадр — `audio::music`.
async fn pause() {
    let mut waited = false;
    std::future::poll_fn(|cx| {
        if std::mem::replace(&mut waited, true) {
            return std::task::Poll::Ready(());
        }
        cx.waker().wake_by_ref();
        std::task::Poll::Pending
    })
    .await
}

/// Сколько отсчётов считать между паузами на сведении (миллисекунда-другая).
const CHUNK: usize = 8192;

type Chord = (i32, [i32; 4]);

/// Петля длиной в целое число тактов: всё, что вылезает за конец, звучит в её начале.
pub struct Mix {
    /// Секунд на долю.
    pub beat: f32,
    dry: [Vec<f32>; 2],
    /// Шина, которую приглушает бочка («качает», как в электронике).
    duck: [Vec<f32>; 2],
    send: [Vec<f32>; 2],
    kicks: Vec<usize>,
    /// Уже посчитанные голоса: в петле одни и те же ноты звучат десятки раз, а синус и экспонента в браузере дороги.
    voices: HashMap<(&'static str, [u32; 3]), Arc<Vec<f32>>>,
    /// Таблица электропиано (`epiano_with`).
    tab: Vec<[f32; 5]>,
    pub rng: Rng,
}

impl Mix {
    pub fn new(bpm: f32, bars: usize, seed: u32) -> Mix {
        let beat = 60.0 / bpm;
        let n = len(beat * 4.0 * bars as f32);
        let z = || [vec![0.0; n], vec![0.0; n]];
        Mix { beat, dry: z(), duck: z(), send: z(), kicks: vec![], voices: HashMap::new(), tab: vec![], rng: Rng::new(seed) }
    }

    /// Положить голос на долю `at`: громкость, панорама −1..1, доля в реверберацию, доля под «качание».
    pub async fn put(&mut self, at: f32, v: &[f32], gain: f32, pan: f32, send: f32, duck: f32) {
        let n = self.dry[0].len();
        let start = len(at * self.beat);
        let a = (pan.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
        let lr = [a.cos() * gain, a.sin() * gain];
        for (c, g) in lr.into_iter().enumerate() {
            for (bus, k) in [(&mut self.dry[c], 1.0 - duck), (&mut self.duck[c], duck), (&mut self.send[c], send)] {
                if k == 0.0 {
                    continue;
                }
                // голос кусками до конца петли, дальше — с её начала
                let (mut j, mut v) = (start % n, v);
                while !v.is_empty() {
                    let (now, rest) = v.split_at(v.len().min(n - j));
                    for (o, s) in bus[j..].iter_mut().zip(now) {
                        *o += s * g * k;
                    }
                    (j, v) = (0, rest);
                }
            }
        }
        pause().await;
    }

    /// Голос без случайности: одинаковые `args` считаются один раз.
    fn voice(&mut self, name: &'static str, args: [f32; 3], make: fn([f32; 3]) -> Vec<f32>) -> Arc<Vec<f32>> {
        self.voices.entry((name, args.map(f32::to_bits))).or_insert_with(|| Arc::new(make(args))).clone()
    }

    fn epiano(&mut self, f: f32, dur: f32, vel: f32) -> Arc<Vec<f32>> {
        let key = ("epiano", [f, dur, vel].map(f32::to_bits));
        let tab = &mut self.tab;
        self.voices.entry(key).or_insert_with(|| Arc::new(epiano_with(tab, f, dur, vel))).clone()
    }

    fn pad(&mut self, f: f32, dur: f32, bright: f32) -> Arc<Vec<f32>> {
        self.voice("pad", [f, dur, bright], |[f, d, b]| pad(f, d, b))
    }

    fn sub(&mut self, f: f32, dur: f32) -> Arc<Vec<f32>> {
        self.voice("sub", [f, dur, 0.0], |[f, d, _]| sub(f, d))
    }

    fn pluck_bass(&mut self, f: f32, dur: f32) -> Arc<Vec<f32>> {
        self.voice("bass", [f, dur, 0.0], |[f, d, _]| pluck_bass(f, d))
    }

    /// Голос с эхом: повторы через `delay` долей, тише и с другой стороны.
    pub async fn echo(&mut self, at: f32, v: &[f32], gain: f32, send: f32, delay: f32) {
        for (k, (g, pan)) in [(1.0, 0.0), (0.35, -0.6), (0.15, 0.6)].into_iter().enumerate() {
            self.put(at + delay * k as f32, v, gain * g, pan, send, 0.0).await;
        }
    }

    pub async fn kick(&mut self, at: f32, vel: f32, gain: f32) {
        self.kicks.push(len(at * self.beat));
        let k = self.voice("kick", [vel, 0.0, 0.0], |[v, ..]| kick(v));
        self.put(at, &k, gain, 0.0, 0.05, 0.0).await;
    }

    /// Человеческая неточность: ±`amt` доли.
    pub fn hum(&mut self, amt: f32) -> f32 {
        self.rng.next() * amt
    }

    /// Свести в стерео i16 (чередуя каналы), громкость по среднеквадратичному `rms`.
    /// Всё на месте, в тех же дорожках: лишние копии раздувают память браузера, а обратно он её не отдаёт.
    pub async fn finish(self, rms: f32, room_size: f32, pump: f32, tone: f32) -> Vec<i16> {
        let Mix { mut dry, duck, send, kicks, voices, .. } = self;
        drop(voices);
        let n = dry[0].len();
        let mut lift = vec![1.0f32; n];
        for &k in &kicks {
            for j in 0..len(0.3) {
                let t = j as f32 / SR;
                let g = 1.0 - pump * (t / 0.004).min(1.0) * (-t / 0.09).exp();
                let i = (k + j) % n;
                lift[i] = lift[i].min(g);
            }
        }
        // хвост конца петли звучит в её начале: ревербератор сперва прогревается последними секундами
        let warm = len(3.0).min(n);
        for (((dry, duck), mut wet), spread) in dry.iter_mut().zip(duck).zip(send).zip([0, 23]) {
            let mut rv = Reverb::new(room_size, 0.45, spread);
            for part in wet[n - warm..].chunks(CHUNK) {
                part.iter().for_each(|&s| _ = rv.step(s));
                pause().await;
            }
            for part in wet.chunks_mut(CHUNK) {
                part.iter_mut().for_each(|s| *s = rv.step(*s));
                pause().await;
            }
            let mut lp = Lp::new(tone);
            // фильтр петли тоже прогреваем концом, чтобы шов был чистым
            for i in n - len(0.05)..n {
                lp.step(dry[i] + duck[i] * lift[i] + wet[i]);
            }
            for i in 0..n {
                dry[i] = lp.step(dry[i] + duck[i] * lift[i] + wet[i]);
                if i % CHUNK == 0 {
                    pause().await;
                }
            }
        }
        drop(lift);
        let out = || (0..n).flat_map(|i| [dry[0][i], dry[1][i]]);
        let now = (weigh(out()).map(|s| s * s).sum::<f32>() / (n * 2) as f32).sqrt().max(1e-6);
        pause().await;
        let peak = out().fold(0.0f32, |m, s| m.max(s.abs()));
        // громкость по цели, но пики не выше 0.9: ограничитель только подстраховывает
        let k = (rms / now).min(0.9 / peak);
        pause().await;
        out().map(|s| (soft_clip(s * k) * 32767.0) as i16).collect()
    }
}

/// Громкость петель (взвешенное среднеквадратичное): одна на все, чтобы при переходе ничего не прыгало.
/// Выше — и бочки начнут упираться в ограничитель.
const LOOP_LEVEL: f32 = 0.07;

/// Аккорды по долям: (начало, длина, аккорд).
fn chords(list: &[Chord], per: f32) -> Vec<(f32, f32, Chord)> {
    list.iter().enumerate().map(|(i, &c)| (i as f32 * per, per, c)).collect()
}

/// Ноты мелодии: (доля в такте, нота, длина в долях), по тактам.
type Line = &'static [&'static [(f32, i32, f32)]];

// ================================================================= «Двор»: меню, итоги, ларёк, рассвет

/// Ночной двор, 72 удара: подложка, электропиано, бас, калимба во второй половине, тихий ветер.
pub async fn yard() -> Vec<i16> {
    const GMAJ9: Chord = (43, [59, 62, 66, 69]);
    const FSM9: Chord = (42, [57, 61, 64, 68]);
    const EM9: Chord = (40, [55, 59, 62, 66]);
    const A11: Chord = (45, [55, 59, 62, 64]);
    const BM9: Chord = (47, [57, 61, 62, 66]);
    const FS7: Chord = (42, [58, 61, 64, 67]);
    const MELODY: Line = &[
        &[(0.0, 78, 1.5), (1.5, 76, 0.5), (2.0, 74, 1.0), (3.0, 73, 1.0)],
        &[(0.0, 74, 0.5), (0.5, 71, 1.5), (2.5, 69, 0.5), (3.0, 71, 1.0)],
        &[(0.0, 76, 1.0), (1.0, 78, 0.5), (1.5, 79, 1.5), (3.0, 78, 1.0)],
        &[(0.0, 76, 1.0), (1.0, 73, 1.0), (2.0, 70, 2.0)],
        &[(0.0, 78, 1.5), (1.5, 81, 0.5), (2.0, 78, 1.0), (3.0, 76, 1.0)],
        &[(0.0, 74, 1.5), (1.5, 76, 0.5), (2.0, 78, 2.0)],
        &[(0.0, 79, 1.0), (1.0, 78, 0.5), (1.5, 76, 0.5), (2.0, 74, 1.0), (3.0, 71, 1.0)],
        &[(0.0, 73, 1.5), (1.5, 76, 0.5), (2.0, 70, 1.0), (3.0, 73, 1.0)],
    ];
    let prog = [GMAJ9, FSM9, EM9, A11, GMAJ9, FSM9, EM9, A11, BM9, GMAJ9, EM9, FS7, BM9, GMAJ9, EM9, FS7];
    let mut m = Mix::new(72.0, prog.len(), 1);
    let b = m.beat;
    for (bar, (at, dur, (root, ch))) in chords(&prog, 4.0).into_iter().enumerate() {
        for (k, &n) in ch.iter().enumerate() {
            let v = m.pad(hz(n as f32), dur * b, 0.15);
            m.put(at, &v, 0.16, -0.5 + k as f32 / 3.0, 0.7, 0.0).await;
        }
        // электропиано: ломаный аккорд, во второй половине гуще
        let hits: &[(f32, usize, f32)] = if bar < 8 {
            &[(0.0, 0, 0.6), (0.0, 1, 0.5), (1.5, 2, 0.45), (2.5, 3, 0.5), (3.25, 1, 0.35)]
        } else {
            &[(0.0, 0, 0.6), (0.0, 2, 0.5), (1.0, 1, 0.4), (1.5, 3, 0.45), (2.5, 2, 0.45), (3.0, 0, 0.35), (3.5, 1, 0.35)]
        };
        for &(t, k, vel) in hits {
            let h = m.hum(0.02);
            let v = m.epiano(hz(ch[k] as f32), (4.0 - t).min(2.0) * b, vel);
            m.put(at + t + h, &v, 0.75, if k % 2 == 0 { -0.3 } else { 0.3 }, 0.45, 0.0).await;
        }
        for (t, d, n) in [(0.0, 2.25, root), (2.5, 0.5, root), (3.0, 0.75, root + 7)] {
            let v = m.sub(hz(n as f32), d * b);
            m.put(at + t, &v, 0.22, 0.0, 0.05, 0.0).await;
        }
        // с пятого такта тихие барабаны: бочка, обод, качающиеся восьмые
        if bar >= 4 {
            for t in [0.0, 2.5] {
                m.kick(at + t, 0.55, 0.25).await;
            }
            for t in [1.0, 3.0] {
                let v = snare(0.35, 1.0, &mut m.rng);
                m.put(at + t + 0.02, &v, 0.5, 0.1, 0.2, 0.0).await;
            }
            for i in 0..8 {
                let swing = if i % 2 == 1 { 0.08 } else { 0.0 };
                let v = hat(if i % 2 == 0 { 0.3 } else { 0.18 }, false, &mut m.rng);
                m.put(at + i as f32 * 0.5 + swing, &v, 0.5, 0.3, 0.1, 0.0).await;
            }
        }
        if bar >= 8 {
            for &(t, n, d) in MELODY[bar - 8] {
                let v = bell(hz(n as f32), 5.0, 0.9, 0.35 + d * b * 0.25);
                m.echo(at + t, &v, 0.5, 0.5, 0.75).await;
            }
        }
    }
    // ветер во дворе: шум в полосе, медленно гуляет
    let total = m.dry[0].len() as f32 / SR;
    let (mut lo, mut hi, mut rng) = (Lp::new(700.0), Lp::new(180.0), Rng::new(9));
    // `voice` на всю петлю — полсотни миллисекунд, поэтому тем же счётом, но кусками
    let mut wind = Vec::with_capacity(len(total));
    for i in 0..len(total) {
        if i % CHUNK == 0 {
            pause().await;
        }
        let (n, t) = (rng.next(), i as f32 / SR);
        let gust = 0.5 + 0.5 * (TAU * t / total * 3.0).sin() * (TAU * t / total * 5.0).sin();
        wind.push((lo.step(n) - hi.step(n)) * (0.3 + 0.7 * gust));
    }
    m.put(0.0, &wind, 0.06, 0.0, 0.3, 0.0).await;
    m.finish(LOOP_LEVEL, 0.8, 0.0, 7000.0).await
}

// ================================================================= «Подвал»: лобби и игра по сети

/// Лоу-фай бит, 86 ударов: электропиано, бас, хруст пластинки, гитара во второй половине.
pub async fn basement() -> Vec<i16> {
    const DBMAJ9: Chord = (37, [60, 63, 65, 68]);
    const C7S9: Chord = (36, [58, 63, 64, 67]);
    const FM9: Chord = (41, [56, 60, 63, 67]);
    const EBM9: Chord = (39, [54, 58, 61, 65]);
    const AB13: Chord = (44, [54, 60, 63, 65]);
    const MELODY: Line = &[
        &[(0.5, 72, 0.5), (1.0, 75, 0.5), (1.5, 77, 1.0), (3.0, 80, 1.0)],
        &[(0.0, 79, 1.5), (1.5, 76, 0.5), (2.0, 72, 2.0)],
        &[(0.5, 68, 0.5), (1.0, 72, 0.5), (1.5, 75, 0.5), (2.0, 79, 1.0), (3.0, 77, 1.0)],
        &[(0.0, 78, 1.0), (1.0, 77, 1.0), (2.0, 75, 1.0), (3.0, 72, 1.0)],
        &[(0.0, 77, 1.5), (1.5, 75, 0.5), (2.0, 72, 1.0), (3.0, 68, 1.0)],
        &[(0.0, 70, 0.5), (0.5, 72, 0.5), (1.0, 76, 1.0), (2.0, 79, 2.0)],
        &[(0.0, 80, 1.0), (1.0, 79, 0.5), (1.5, 77, 0.5), (2.0, 75, 1.0), (3.0, 72, 1.0)],
        &[(0.0, 73, 1.0), (1.0, 75, 1.0), (2.0, 72, 2.0)],
    ];
    let mut prog = vec![];
    for bar in 0..16 {
        let at = bar as f32 * 4.0;
        match bar % 4 {
            0 => prog.push((at, 4.0, DBMAJ9)),
            1 => prog.push((at, 4.0, C7S9)),
            2 => prog.push((at, 4.0, FM9)),
            _ => {
                prog.push((at, 2.0, EBM9));
                prog.push((at + 2.0, 2.0, AB13));
            }
        }
    }
    let mut m = Mix::new(86.0, 16, 2);
    let b = m.beat;
    let sw = 0.1; // свинг: слабые восьмые позже
    for &(at, dur, (root, ch)) in &prog {
        let bar = (at / 4.0) as usize;
        // аккорды «щипком», ноты чуть вразнобой, как живыми пальцами
        let hits: &[(f32, f32, f32)] = if dur > 2.0 { &[(0.0, 1.4, 0.6), (1.5 + sw, 0.4, 0.4), (2.5 + sw, 1.2, 0.5)] } else { &[(0.0, 1.4, 0.55), (1.5 + sw, 0.4, 0.35)] };
        for &(t, d, vel) in hits {
            for (k, &n) in ch.iter().enumerate() {
                let vel = vel * (0.9 + 0.1 * m.rng.next());
                let v = epiano_with(&mut m.tab, hz(n as f32), d * b, vel);
                let h = k as f32 * 0.012 + m.hum(0.01);
                m.put(at + t + h, &v, 0.5, -0.3 + 0.2 * k as f32, 0.35, 0.3).await;
            }
        }
        let line: &[(f32, i32, f32)] =
            if dur > 2.0 { &[(0.0, 0, 1.25), (1.5 + sw, 12, 0.3), (2.5 + sw, 0, 0.8), (3.5 + sw, 7, 0.4)] } else { &[(0.0, 0, 1.4), (1.5 + sw, 7, 0.4)] };
        for &(t, iv, d) in line {
            let v = m.sub(hz((root + iv) as f32), d * b);
            m.put(at + t, &v, 0.25, 0.0, 0.0, 0.25).await;
        }
        if bar >= 4 && dur > 2.0 {
            for (k, &n) in ch.iter().enumerate() {
                let v = m.pad(hz(n as f32 + 12.0), dur * b, 0.05);
                m.put(at, &v, 0.05, if k % 2 == 0 { -0.7 } else { 0.7 }, 0.8, 0.5).await;
            }
        }
    }
    for bar in 0..16 {
        let at = bar as f32 * 4.0;
        // бум-бэп: бочка, ленивый малый, восьмые с акцентами
        for (t, v) in [(0.0, 0.9), (1.5 + sw, 0.6), (2.5, 0.8)] {
            m.kick(at + t, v, 0.35).await;
        }
        for t in [1.0, 3.0] {
            let v = snare(0.6, 0.6, &mut m.rng);
            m.put(at + t + 0.03, &v, 0.45, 0.05, 0.25, 0.0).await;
        }
        for i in 0..8 {
            let t = i as f32 * 0.5 + if i % 2 == 1 { sw } else { 0.0 };
            let open = bar % 2 == 1 && i == 7;
            let vel = if i % 2 == 0 { 0.4 } else { 0.22 } + m.hum(0.05);
            let v = hat(vel, open, &mut m.rng);
            m.put(at + t, &v, 0.45, 0.25, 0.08, 0.0).await;
        }
        if bar >= 8 {
            for &(t, n, d) in MELODY[bar - 8] {
                let v = pluck(hz(n as f32), d * b, 0.35, &mut m.rng);
                let h = m.hum(0.02);
                m.echo(at + t + h, &v, 0.9, 0.4, 0.75).await;
            }
        }
    }
    // хруст пластинки и шипение
    let total = m.dry[0].len() as f32 / SR;
    let (mut rng, mut hiss_lp, mut pop_lp) = (Rng::new(5), Lp::new(4000.0), Lp::new(3000.0));
    let mut pop = 0.0f32;
    let vinyl = voice(total, |_| {
        if rng.next() > 0.9994 {
            pop = rng.range(0.3, 1.0);
        }
        pop *= 0.8;
        hiss_lp.step(rng.next()) * 0.08 + pop_lp.step(pop * rng.next())
    });
    m.put(0.0, &vinyl, 0.1, 0.0, 0.0, 0.0).await;
    m.finish(LOOP_LEVEL, 0.6, 0.35, 8000.0).await
}

// ================================================================= «Двор не спит»: мини-игры

/// Бодрая петля для мини-игр, 124 удара, 32 такта: ровная бочка, упругий бас,
/// арпеджио щипками, мелодия, середина в другой тональности и с напряжением.
pub async fn rush() -> Vec<i16> {
    const AM9: Chord = (45, [60, 64, 67, 71]);
    const FMAJ9: Chord = (41, [57, 60, 64, 67]);
    const CADD9: Chord = (48, [55, 60, 62, 64]);
    const G6: Chord = (43, [55, 59, 62, 64]);
    const DM9: Chord = (38, [53, 57, 60, 64]);
    const E7B9: Chord = (40, [56, 59, 62, 65]);
    const MELODY: Line = &[
        &[(0.0, 69, 0.5), (0.5, 72, 0.5), (1.0, 76, 1.0), (2.5, 74, 0.5), (3.0, 72, 0.5), (3.5, 74, 0.5)],
        &[(0.0, 76, 1.5), (1.5, 72, 0.5), (2.0, 69, 1.0), (3.0, 67, 1.0)],
        &[(0.0, 67, 0.5), (0.5, 69, 0.5), (1.0, 72, 1.0), (2.0, 76, 0.5), (2.5, 79, 1.5)],
        &[(0.0, 74, 1.5), (1.5, 71, 0.5), (2.0, 74, 1.0), (3.0, 71, 1.0)],
        &[(0.0, 81, 1.0), (1.0, 79, 0.5), (1.5, 76, 0.5), (2.0, 74, 0.5), (2.5, 76, 1.5)],
        &[(0.0, 72, 0.5), (0.5, 74, 0.5), (1.0, 76, 1.0), (2.0, 81, 1.0), (3.0, 79, 1.0)],
        &[(0.0, 76, 1.5), (1.5, 74, 0.5), (2.0, 72, 1.0), (3.0, 74, 1.0)],
        &[(0.0, 71, 1.0), (1.0, 74, 1.0), (2.0, 71, 2.0)],
    ];
    let a = [AM9, FMAJ9, CADD9, G6];
    let bmid = [DM9, AM9, FMAJ9, E7B9];
    let prog: Vec<Chord> = (0..32).map(|bar| if (16..24).contains(&bar) { bmid[bar % 4] } else { a[bar % 4] }).collect();
    let mut m = Mix::new(124.0, prog.len(), 3);
    let b = m.beat;
    for (bar, (at, dur, (root, ch))) in chords(&prog, 4.0).into_iter().enumerate() {
        let intro = bar < 4;
        // подложка под «качанием» бочки
        for (k, &n) in ch.iter().enumerate() {
            let v = m.pad(hz(n as f32), dur * b, 0.3);
            m.put(at, &v, 0.12, -0.6 + 0.4 * k as f32, 0.5, 0.9).await;
        }
        // бас восьмыми, на слабых — октава
        for i in 0..8 {
            let iv = match i {
                3 | 6 => 12,
                7 => 7,
                _ => 0,
            };
            let v = m.pluck_bass(hz((root + iv) as f32), 0.4 * b);
            m.put(at + i as f32 * 0.5, &v, if i % 2 == 0 { 0.3 } else { 0.24 }, 0.0, 0.0, 0.6).await;
        }
        for t in 0..4 {
            m.kick(at + t as f32, if t % 2 == 0 { 1.0 } else { 0.85 }, 0.45).await;
        }
        for i in 0..16 {
            let t = i as f32 * 0.25;
            if intro && i % 2 == 1 {
                continue;
            }
            let open = !intro && i % 4 == 2;
            let vel = if open { 0.35 } else if i % 2 == 0 { 0.3 } else { 0.18 };
            let v = hat(vel, open, &mut m.rng);
            m.put(at + t, &v, 0.5, 0.35, 0.05, 0.0).await;
        }
        if !intro {
            for t in [1.0, 3.0] {
                let v = snare(0.8, 0.2, &mut m.rng);
                m.put(at + t, &v, 0.42, -0.05, 0.3, 0.0).await;
            }
            // сбивка в конце каждой восьмёрки тактов
            if bar % 8 == 7 {
                for i in 0..4 {
                    let v = snare(0.3 + 0.12 * i as f32, 0.3, &mut m.rng);
                    m.put(at + 3.0 + i as f32 * 0.25, &v, 0.4, 0.1, 0.3, 0.0).await;
                }
            }
            // арпеджио шестнадцатыми щипками, на октаву выше аккорда
            let order = [0, 1, 2, 3, 2, 1, 2, 3];
            for i in 0..16 {
                let n = ch[order[i % 8]] + 12;
                let v = pluck(hz(n as f32), 0.22 * b, 0.55, &mut m.rng);
                let pan = if i % 2 == 0 { -0.4 } else { 0.4 };
                m.put(at + i as f32 * 0.25, &v, if i % 4 == 0 { 0.4 } else { 0.3 }, pan, 0.25, 0.4).await;
            }
        }
        // мелодия во второй восьмёрке и в последней
        if (8..16).contains(&bar) || bar >= 24 {
            for &(t, n, d) in MELODY[bar % 8] {
                let v = lead(hz((n + if bar >= 24 { 12 } else { 0 }) as f32), d * b * 0.9);
                m.echo(at + t, &v, if bar >= 24 { 0.32 } else { 0.4 }, 0.35, 0.75).await;
            }
        }
        // в середине вместо мелодии — колокольчики на сильные доли
        if (16..24).contains(&bar) {
            for (t, k) in [(0.0, 3), (1.5, 2), (3.0, 1)] {
                let v = bell(hz((ch[k] + 24) as f32), 3.5, 0.8, 0.3);
                m.put(at + t, &v, 0.18, if k % 2 == 0 { 0.5 } else { -0.5 }, 0.6, 0.0).await;
            }
        }
    }
    m.finish(LOOP_LEVEL, 0.5, 0.45, 9000.0).await
}
