//! Синтез звука при запуске, без файлов: осцилляторы, фильтры, ревербератор, инструменты
//! и три музыкальные петли. Своя случайность (`Rng`): звук не трогает случайность игры по сети.
//! Общий звук двора — перегруженный 808, ковбелл и короткие отражения от бетона.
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

/// Два импульсных генератора бьют в один резонатор. Короткий щелчок и длинный звон.
pub fn cowbell(f: f32, decay: f32) -> Vec<f32> {
    let (mut a, mut b, mut filter) = (Osc::default(), Osc::default(), Svf::default());
    voice(decay * 5.0, |t| {
        let x = a.square(f, 0.5) + b.square(f * 1.483, 0.5);
        let ring = filter.step(x, f * (1.4 + 3.0 * (-85.0 * t).exp()), 1.1).1;
        (2.2 * ring).tanh() * env(t, decay * 4.0, 0.001, decay, decay)
    })
}

/// 808 с короткой атакой по высоте и слайдом в конце ноты.
pub fn bass(f: f32, end: f32, dur: f32) -> Vec<f32> {
    let mut o = Osc::default();
    voice(dur + 0.04, |t| {
        let glide = ((t - dur) / 0.095 + 1.0).clamp(0.0, 1.0);
        let pitch = f + (end - f) * glide * glide + 46.0 * (-56.0 * t).exp();
        let grit = (TAU * 2.0 * o.0).sin() * 0.34 + (TAU * 5.0 * o.0).sin() * 0.16;
        (3.3 * (o.sine(pitch) + grit)).tanh() * env(t, dur, 0.005, 1.35, 0.04)
    })
}

pub fn kick(vel: f32) -> Vec<f32> {
    let (mut o, mut rng, mut lp) = (Osc::default(), Rng::new(3), Lp::new(2500.0));
    voice(0.45, |t| {
        let body = o.sine(49.0 + 158.0 * (-t * 47.0).exp()) * (-t * 13.0).exp();
        let click = lp.step(rng.next()) * (-t * 300.0).exp() * 0.4;
        (2.8 * (body + click)).tanh() * vel * env(t, 0.39, 0.001, 0.0, 0.06)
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
    let (mut lo, mut hi) = (Lp::new(2650.0), Lp::new(12200.0));
    let d = if open { 0.09 } else { 0.022 };
    voice(d * 5.0, |t| {
        let n = rng.next();
        hi.step(n - lo.step(n)) * (-t / d).exp() * vel * 1.25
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
    pub rng: Rng,
}

impl Mix {
    pub fn new(bpm: f32, bars: usize, seed: u32) -> Mix {
        let beat = 60.0 / bpm;
        let n = len(beat * 4.0 * bars as f32);
        let z = || [vec![0.0; n], vec![0.0; n]];
        Mix { beat, dry: z(), duck: z(), send: z(), kicks: vec![], voices: HashMap::new(), rng: Rng::new(seed) }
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

    fn pad(&mut self, f: f32, dur: f32, bright: f32) -> Arc<Vec<f32>> {
        self.voice("pad", [f, dur, bright], |[f, d, b]| pad(f, d, b))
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
const LOOP_LEVEL: f32 = 0.076;

impl Mix {
    // Партии записаны шестнадцатыми от начала такта. Ноты абсолютные (MIDI).
    async fn low(&mut self, bar: usize, notes: &[(u8, u8, u8, u8)]) {
        for &(step, note, end, length) in notes {
            let args = [hz(note as f32), hz(end as f32), length as f32 * self.beat / 4.0];
            let v = self.voice("808", args, |[f, end, d]| bass(f, end, d));
            self.put(bar as f32 * 4.0 + step as f32 * 0.25, &v, 0.78, 0.0, 0.0, 1.0).await;
        }
    }

    async fn hook(&mut self, bar: usize, notes: &[(u8, u8)], decay: f32, gain: f32) {
        for &(step, note) in notes {
            let v = self.voice("bell", [hz(note as f32), decay, 0.0], |[f, d, _]| cowbell(f, d));
            let accent = if step % 4 == 0 { 1.0 } else { 0.74 };
            self.echo(bar as f32 * 4.0 + step as f32 * 0.25, &v, gain * accent, 0.22, 0.75).await;
        }
    }

    async fn drums(&mut self, bar: usize, kicks: &[u8], snares: &[u8], swing: f32) {
        let start = bar as f32 * 4.0;
        for &i in kicks {
            self.kick(start + i as f32 * 0.25, if i % 4 == 0 { 1.0 } else { 0.82 }, 1.12).await;
        }
        for &i in snares {
            let at = start + i as f32 * 0.25;
            let clap = snare(1.0, 0.1, &mut self.rng);
            self.put(at, &clap, 0.89, 0.0, 0.24, 0.0).await;
            self.put(at + 0.027, &clap, 0.31, 0.32, 0.16, 0.0).await;
        }
        for i in 0..8 {
            let at = start + i as f32 * 0.5 + (i % 2) as f32 * swing;
            let open = i == 5 && bar % 2 == 0;
            let roll = i == 7 && bar % 4 == 3;
            let pan = self.hum(0.48);
            let h = hat(1.0, open, &mut self.rng);
            for j in 0..if roll { 4 } else { 1 } {
                let gain = if j > 0 { 0.13 + j as f32 * 0.07 } else if i % 2 == 0 { 0.26 } else { 0.43 };
                self.put(at + j as f32 * 0.125, &h, gain, pan, 0.1, 0.0).await;
            }
        }
    }

    async fn haze(&mut self, bar: usize, chord: [u8; 3]) {
        for (note, pan) in chord.into_iter().zip([-0.65, 0.15, 0.7]) {
            let v = self.pad(hz(note as f32), self.beat * 7.0, 0.28);
            self.put(bar as f32 * 4.0, &v, 0.53, pan, 0.43, 1.0).await;
        }
    }
}

/// Темп и число тактов в порядке Track. Магнитола считает время и без аудиоустройства.
pub const PLAYLIST: [(f32, usize); 3] = [(108., 16), (92., 16), (148., 24)];

/// Двор: синкопированный бит, далёкий аккорд над гаражами, ответ на октаву выше.
pub async fn yard() -> Vec<i16> {
    let (tempo, bars) = PLAYLIST[0];
    let mut m = Mix::new(tempo, bars, 1);
    for bar in 0..bars {
        let start = bar as f32 * 4.0;
        if bar % 2 == 0 {
            m.haze(bar, [[50, 57, 65], [46, 53, 62], [50, 57, 65], [51, 58, 67]][bar / 2 % 4]).await;
        }
        if bar != 7 {
            m.drums(bar, if bar % 2 == 0 { &[0, 6, 11] } else { &[0, 3, 10] }, &[4, 12], 0.045).await;
            let n = [38, 34, 38, 39][bar / 2 % 4];
            m.low(bar, &[(0, n, n, 5), (6, n, n, 3), (11, n, if bar % 2 == 1 { 38 } else { n + 12 }, 4)]).await;
        } else {
            m.kick(start, 1.0, 1.0).await;
        }
        let line: &[_] = match bar % 4 {
            0 => &[(0, 74), (3, 77), (6, 81), (11, 75), (14, 74)],
            1 => &[(3, 69), (8, 74), (10, 75)],
            2 => &[(0, 70), (6, 77), (9, 74), (12, 70)],
            _ => &[(2, 69), (6, 70), (14, 73)],
        };
        if !(8..10).contains(&bar) {
            m.hook(bar, line, 0.115, 0.33).await;
        }
        if bar >= 8 {
            m.hook(bar, &[(4, 86), (7, 81)], 0.066, 0.2).await;
        }
    }
    m.finish(LOOP_LEVEL, 0.68, 0.87, 9800.0).await
}

/// Подвал: медленный полутемп, гул за стеной, редкие удары по железу.
pub async fn basement() -> Vec<i16> {
    let (tempo, bars) = PLAYLIST[1];
    let mut m = Mix::new(tempo, bars, 2);
    for bar in 0..bars {
        if bar % 2 == 0 {
            m.haze(bar, [[45, 52, 60], [41, 48, 57], [45, 52, 60], [46, 53, 62]][bar / 2 % 4]).await;
        }
        let n = [33, 29, 33, 34][bar / 2 % 4];
        if bar % 8 != 7 {
            m.drums(bar, if bar % 2 == 0 { &[0, 7, 10] } else { &[0, 5, 13] }, &[8], 0.064).await;
            m.low(bar, &[(0, n, n, 7), (10, n + 12, n, 5)]).await;
        }
        match bar % 4 {
            0 => m.hook(bar, &[(0, 69), (7, 72), (10, 70)], 0.18, 0.28).await,
            2 => m.hook(bar, &[(3, 65), (6, 64), (13, 60)], 0.15, 0.32).await,
            _ if bar >= 8 => m.hook(bar, &[(6, 76), (12, 72)], 0.09, 0.21).await,
            _ => {}
        }
    }
    m.finish(LOOP_LEVEL, 0.42, 0.78, 4800.0).await
}

/// Мини-игры: прямая бочка, рубленый ковбелл, остановки перед возвратом баса.
pub async fn rush() -> Vec<i16> {
    let (tempo, bars) = PLAYLIST[2];
    let mut m = Mix::new(tempo, bars, 3);
    for bar in 0..bars {
        let stop = bar % 8 == 7;
        let half = (12..16).contains(&bar);
        let kicks: &[_] = if stop { &[0, 4] } else if half { &[0, 6, 11] } else { &[0, 4, 8, 12] };
        m.drums(bar, kicks, if half { &[8] } else { &[4, 12] }, 0.012).await;
        let n = [38, 38, 41, 39, 38, 38, 34, 33][bar % 8];
        if stop {
            m.low(bar, &[(0, n, 45, 7)]).await;
        } else {
            m.low(bar, &[(0, n, n, 5), (6, n, n + 12, 2), (8, n, n, 5), (14, n + 12, n, 2)]).await;
        }
        let line: &[_] = match bar % 4 {
            0 => &[(0, 74), (3, 74), (6, 81), (8, 80), (11, 77), (14, 75)],
            1 => &[(0, 74), (2, 69), (6, 74), (10, 77), (13, 81)],
            2 => &[(0, 77), (3, 81), (6, 84), (9, 81), (12, 80), (14, 77)],
            _ if stop => &[(0, 69), (4, 73), (14, 73), (15, 75)],
            _ => &[(0, 75), (6, 70), (8, 75), (11, 77), (14, 75)],
        };
        if half {
            m.hook(bar, &[(0, 62), (6, 65), (11, 63)], 0.16, 0.38).await;
        } else {
            m.hook(bar, line, 0.082, 0.39).await;
        }
        // Хриплый ответ басу между ударами бочки.
        if !half && !stop {
            let stab = m.voice("stab", [hz(n as f32 + 12.0), 0.0, 0.0], |[f, ..]| {
                let (mut a, mut b, mut filter) = (Osc::default(), Osc::default(), Svf::default());
                voice(0.18, |t| {
                    let x = a.saw(f) + b.saw(f * 1.012);
                    let edge = filter.step(x, 270.0 + 2100.0 * (-t * 24.0).exp(), 1.7).1;
                    (edge * 3.4).tanh() * env(t, 0.105, 0.005, 0.11, 0.075)
                })
            });
            for i in [0.5, 1.5, 2.5, 3.5] {
                m.put(bar as f32 * 4.0 + i, &stab, 0.35, 0.0, 0.14, 0.0).await;
            }
        }
        if bar >= 16 && !stop {
            m.hook(bar, &[(2, 86), (10, 81)], 0.06, 0.22).await;
        }
    }
    m.finish(LOOP_LEVEL, 0.37, 0.98, 11200.0).await
}
