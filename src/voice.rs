//! Голос в игре: микрофон → 16 кГц → куски по 20 мс (IMA ADPCM) → сервер → остальные в подвале.
//! Режим включает `Voice::on` и каждый кадр говорит через `Voice::tune`, как слышно каждого; везде номер — слот сети.
//! На игру голос не влияет: он идёт мимо тактов. Записей нет: ни в файлах, ни в журнале.
//!
//! Микрофон открыт, только пока голос нужен режиму, игра идёт по сети и игрок не выключил его в настройках.
//! С `--mute`, без окна и в автоигре — ни звука, ни микрофона.
//! Для проверок: `CHUSHPANY_VOICE=tone` — трель вместо микрофона (голос тогда включён и в подвале, счётчики в журнале),
//! `CHUSHPANY_VOICE=off` — без голоса.
use std::collections::VecDeque;
use std::f64::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::Duration;

use bevy::audio::{AddAudioSource, ChannelCount, Decodable, Sample, SampleRate, Source};
use bevy::prelude::*;

use crate::audio::{AudioSettings, split};
use crate::motor::Biquad;
use crate::net::Net;
use crate::net::proto::{MAX_PLAYERS, ToServer};
use crate::settings::{Bind, Opt, Settings};

const RATE: u32 = 16_000;
/// Отсчётов в куске: 20 мс.
const FRAME: usize = 320;
type Frame = [f32; FRAME];

/// Как слышно игрока. Режим пишет сюда каждый кадр; по умолчанию — ровно и в оба уха.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ear {
    /// 1 — как рядом, 0 — не слышно.
    pub gain: f32,
    /// −1 слева … 1 справа.
    pub pan: f32,
    /// 0 — чисто, 1 — глухо, как из закрытой машины.
    pub muffle: f32,
}
impl Default for Ear {
    fn default() -> Self {
        Ear { gain: 1., pan: 0., muffle: 0. }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum From {
    #[default]
    Mic,
    Tone,
    Off,
}

#[derive(Resource, Default)]
pub struct Voice {
    /// Нужен ли голос: ставит и снимает режим.
    pub on: bool,
    pub ears: [Ear; MAX_PLAYERS],
    from: From,
    /// Голос сейчас ходит: он нужен, и игра идёт по сети.
    live: bool,
    others: [Other; MAX_PLAYERS],
    /// Чей слот сидит на каком месте: слоты у сервера только растут, а мест десять.
    seats: [Option<u8>; MAX_PLAYERS],
    mine: f32,
    out: Vec<ToServer>,
    /// Сколько секунд голос выключен.
    off: f32,
    /// Для проверок: сколько кусков ушло и пришло.
    count: [u32; 2],
}

impl Voice {
    /// Громкость игрока сейчас, 0..1: рот, значок. От `ears` не зависит.
    pub fn level(&self, slot: u8) -> f32 {
        self.seats.iter().position(|s| *s == Some(slot)).map_or(0., |k| self.others[k].level)
    }
    /// Для приглушения магнитолы. Далёкий разговор учитываем ровно настолько, насколько он слышен.
    pub(crate) fn audible(&self) -> f32 {
        self.others.iter().zip(&self.ears).map(|(p, ear)| p.level * ear.gain).fold(self.mine, f32::max)
    }
    /// Как слышно игрока.
    pub fn tune(&mut self, slot: u8, ear: Ear) {
        let k = self.seat(slot);
        self.ears[k] = ear;
    }
    /// Место игрока; мест не осталось — садится туда, где дольше всех молчат: тот, скорее всего, уже ушёл.
    fn seat(&mut self, slot: u8) -> usize {
        let old = self.seats.iter().position(|s| *s == Some(slot)).or_else(|| self.seats.iter().position(|s| s.is_none()));
        old.inspect(|&k| self.seats[k] = Some(slot)).unwrap_or_else(|| {
            let k = (0..MAX_PLAYERS).max_by(|&a, &b| self.others[a].quiet.total_cmp(&self.others[b].quiet)).unwrap();
            (self.seats[k], self.ears[k]) = (Some(slot), Ear::default());
            k
        })
    }
    /// Громкость своего голоса, 0..1; 0 — остальным ничего не уходит.
    pub fn talking(&self) -> f32 {
        self.mine
    }
    /// Что пора отправить (`net::drive_update`).
    pub fn outgoing(&mut self) -> Vec<ToServer> {
        std::mem::take(&mut self.out)
    }
    /// Пришёл кусок голоса. Мусор, повтор и опоздавшее выбрасываем.
    pub fn hear(&mut self, slot: u8, seq: u16, data: &[u8]) {
        let Some(pcm) = decode(data).filter(|_| self.live) else { return };
        let k = self.seat(slot);
        let o = &mut self.others[k];
        let (step, fresh) = (seq.wrapping_sub(o.seq), o.quiet > 1.);
        if !fresh && (step == 0 || step >= 0x8000) {
            return;
        }
        // между кусками дыра — сводим края
        let mut bump = if step == 1 { 0. } else { o.last - pcm[0] };
        for v in pcm {
            o.line.ring.push(v + bump);
            bump *= FADE;
        }
        (o.seq, o.quiet, o.last, o.loud) = (seq, 0., pcm[FRAME - 1], loudness(power(&pcm)));
        self.count[1] += 1;
    }
}

/// Один из остальных.
#[derive(Default)]
struct Other {
    line: Arc<Line>,
    player: Option<Entity>,
    seq: u16,
    /// Секунд с последнего куска.
    quiet: f32,
    last: f32,
    loud: f32,
    level: f32,
}

pub fn plugin(app: &mut App) {
    let from = match std::env::var("CHUSHPANY_VOICE").as_deref() {
        Ok("tone") => From::Tone,
        Ok("off") => From::Off,
        _ => From::Mic,
    };
    app.add_audio_source::<Speech>()
        .insert_resource(Voice { from, ..default() })
        .insert_non_send(Mouth::default())
        .add_systems(PreUpdate, speak)
        .add_systems(PostUpdate, play);
}

/// Среднеквадратичная громкость без постоянного сдвига дешёвых микрофонов.
fn power(pcm: &Frame) -> f32 {
    let n = FRAME as f32;
    let mean = pcm.iter().sum::<f32>() / n;
    (pcm.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / n).sqrt()
}

/// Для глаз: −50 дБ — ноль, −15 дБ — единица.
fn loudness(power: f32) -> f32 {
    ((20. * power.max(1e-6).log10() + 50.) / 35.).clamp(0., 1.)
}

fn glide(now: &mut f32, to: f32, dt: f32) {
    let time = if to > *now { 0.03 } else { 0.12 };
    *now += (to - *now) * (1. - (-dt / time).exp());
}

// ================================================================= кодек

const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230,
    253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327,
    3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

/// IMA ADPCM: полбайта на отсчёт — на сколько шагов он ушёл от прошлого; шаг сам растёт и мельчает.
struct Adpcm {
    now: i32,
    step: usize,
}
impl Adpcm {
    fn decode(&mut self, code: u8) -> f32 {
        let step = STEPS[self.step];
        let d = (0..3).filter(|b| code >> b & 1 != 0).map(|b| step >> (2 - b)).sum::<i32>() + (step >> 3);
        self.now = (self.now + if code & 8 != 0 { -d } else { d }).clamp(-32768, 32767);
        self.step = (self.step as i32 + [-1, -1, -1, -1, 2, 4, 6, 8][code as usize & 7]).clamp(0, 88) as usize;
        self.now as f32 / 32768.
    }
    fn encode(&mut self, v: i32) -> u8 {
        let d = v - self.now;
        let code = (d.abs() * 4 / STEPS[self.step]).min(7) as u8 | if d < 0 { 8 } else { 0 };
        self.decode(code);
        code
    }
}

/// Кусок сам по себе: впереди первый отсчёт и шаг, поэтому потеря соседнего его не портит.
fn encode(pcm: &Frame, step: &mut usize) -> Vec<u8> {
    // `as` сам упирается в края
    let at = |v: f32| (v * 32768.) as i16;
    let mut c = Adpcm { now: at(pcm[0]) as i32, step: *step };
    let mut data = at(pcm[0]).to_le_bytes().to_vec();
    data.push(c.step as u8);
    data.extend(pcm.chunks_exact(2).map(|two| c.encode(at(two[0]) as i32) | c.encode(at(two[1]) as i32) << 4));
    *step = c.step;
    data
}

fn decode(data: &[u8]) -> Option<Frame> {
    let &[lo, hi, step, ref codes @ ..] = data else { return None };
    if codes.len() != FRAME / 2 || step as usize >= STEPS.len() {
        return None;
    }
    let mut c = Adpcm { now: i16::from_le_bytes([lo, hi]) as i32, step: step as usize };
    Some(std::array::from_fn(|i| c.decode(codes[i / 2] >> (i % 2 * 4) & 15)))
}

// ================================================================= между звуковым потоком и игрой

/// Кольцо отсчётов без замков: один пишет, другой читает. Полно — новое пропадает.
struct Ring {
    data: Box<[AtomicU32]>,
    head: AtomicUsize,
    tail: AtomicUsize,
}
impl Ring {
    /// Размер — степень двойки: счётчики идут по кругу.
    fn new(bits: u32) -> Ring {
        Ring { data: (0..1 << bits).map(|_| AtomicU32::new(0)).collect(), head: default(), tail: default() }
    }
    fn len(&self) -> usize {
        self.head.load(Ordering::Acquire).wrapping_sub(self.tail.load(Ordering::Acquire))
    }
    fn push(&self, v: f32) {
        if self.len() < self.data.len() {
            let head = self.head.load(Ordering::Relaxed);
            self.data[head % self.data.len()].store(v.to_bits(), Ordering::Relaxed);
            self.head.store(head.wrapping_add(1), Ordering::Release);
        }
    }
    fn pop(&self) -> Option<f32> {
        if self.len() == 0 {
            return None;
        }
        let tail = self.tail.load(Ordering::Relaxed);
        let v = self.data[tail % self.data.len()].load(Ordering::Relaxed);
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        Some(f32::from_bits(v))
    }
    /// Выбросить `n` самых старых; их должно хватать. Только для читающего.
    fn skip(&self, n: usize) {
        self.tail.fetch_add(n, Ordering::Release);
    }
}

// ================================================================= свой голос

/// Отсчёты микрофона, моно, и их частота; 0 — ещё не открылся.
struct Tap {
    ring: Ring,
    rate: AtomicU32,
}

struct Mic {
    tap: Arc<Tap>,
    /// Упал — запись кончилась. У трели его нет.
    _open: Option<device::Open>,
    /// Трель: время и фаза.
    tone: (f64, f64),
}
impl Mic {
    fn new(tone: bool) -> Mic {
        let tap = Arc::new(Tap { ring: Ring::new(15), rate: default() });
        // в тестах настоящий микрофон не трогаем
        let _open = if tone || cfg!(test) { None } else { device::open(tap.clone()) };
        Mic { tap, _open, tone: default() }
    }
    /// Вместо микрофона: трель, которая то нарастает, то смолкает.
    fn trill(&mut self, dt: f32) {
        const RATE: u32 = 44_100;
        self.tap.rate.store(RATE, Ordering::Relaxed);
        let (t, phase) = &mut self.tone;
        for _ in 0..(dt * RATE as f32).round() as u32 {
            *t += 1. / RATE as f64;
            *phase = (*phase + (420. + 90. * (*t * 6. * TAU).sin()) / RATE as f64).fract();
            self.tap.ring.push(((*phase * TAU).sin() * 0.4 * (*t * 0.4 * TAU).sin().max(0.)) as f32);
        }
    }
}

/// Частота устройства → 16 кГц: сперва срез сверху, иначе шипящие лягут поверх речи.
#[derive(Default)]
struct Down {
    rate: u32,
    low: [Biquad; 2],
    last: f32,
    /// Где следующий отсчёт между прошлым и нынешним, в долях.
    at: f32,
}
impl Down {
    fn new(rate: u32) -> Down {
        let mut d = Down { rate, ..default() };
        for (b, q) in d.low.iter_mut().zip([0.541, 1.307]) {
            b.tune(true, 7000., q, rate as f32);
        }
        d
    }
    fn feed(&mut self, v: f32, out: &mut Vec<f32>) {
        let v = self.low.iter_mut().fold(v, |v, b| b.step(v));
        while self.at < 1. {
            out.push(self.last + (v - self.last) * self.at);
            self.at += self.rate as f32 / RATE as f32;
        }
        self.at -= 1.;
        self.last = v;
    }
}

/// Порог тишины: шум комнаты узнаёт сам — быстро вниз, медленно вверх.
struct Gate {
    noise: f32,
}
impl Default for Gate {
    fn default() -> Self {
        Gate { noise: 0.01 }
    }
}
impl Gate {
    fn open(&mut self, power: f32) -> bool {
        let open = power > (self.noise * 3.).max(0.004);
        self.noise = if power < self.noise { self.noise + (power - self.noise) * 0.2 } else { (self.noise * 1.004).min(power) }.clamp(1e-4, 0.05);
        open
    }
}

/// Свой голос до отправки. Живёт в главном потоке: в браузере микрофон иначе нельзя.
#[derive(Default)]
struct Mouth {
    mic: Option<Mic>,
    down: Down,
    pcm: Vec<f32>,
    gate: Gate,
    /// Сколько ещё кусков отправить: порог держится 300 мс, чтобы не рвать слова.
    hang: u8,
    /// Ещё не ушедшие куски: с двух последних начнётся слово.
    early: VecDeque<(u16, Frame)>,
    step: usize,
    seq: u16,
    loud: f32,
}
impl Mouth {
    /// Следующие 20 мс. `button` — зажата ли кнопка «Говорить»; `None` — решает порог.
    fn frame(&mut self, pcm: Frame, button: Option<bool>, out: &mut Vec<ToServer>) {
        let power = power(&pcm);
        let open = self.gate.open(power);
        let (open, hold, keep) = button.map_or((open, 16, 2), |down| (down, 8, 0));
        self.hang = if open { hold } else { self.hang.saturating_sub(1) };
        self.seq = self.seq.wrapping_add(1);
        self.early.push_back((self.seq, pcm));
        if self.hang == 0 {
            self.early.drain(..self.early.len().saturating_sub(keep));
            self.loud = 0.;
            return;
        }
        self.loud = loudness(power);
        out.extend(self.early.drain(..).map(|(seq, pcm)| ToServer::Voice { seq, data: encode(&pcm, &mut self.step) }));
    }
}

#[allow(clippy::too_many_arguments)]
fn speak(
    mut v: ResMut<Voice>,
    mut me: NonSendMut<Mouth>,
    net: Res<Net>,
    audio: Res<AudioSettings>,
    prefs: Res<Settings>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    time: Res<Time<Real>>,
) {
    let (v, me, dt) = (&mut *v, &mut *me, time.delta_secs());
    let tone = v.from == From::Tone;
    v.live = (v.on || tone) && v.from != From::Off && net.online && !net.catching_up();
    let mode = prefs.val(Opt::Talk);
    if v.live && mode < 2 && (tone || audio.enabled) {
        let mic = me.mic.get_or_insert_with(|| Mic::new(tone));
        if tone {
            mic.trill(dt.min(0.1));
        }
        let (ring, rate) = (&mic.tap.ring, mic.tap.rate.load(Ordering::Relaxed));
        if rate != me.down.rate {
            me.down = Down::new(rate);
        }
        // игра подвисала: старые слова уже не к месту
        let (have, rate) = (ring.len(), rate as usize);
        if have > rate / 4 {
            ring.skip(have - rate / 10);
        }
        while let Some(s) = ring.pop() {
            me.down.feed(s, &mut me.pcm);
        }
        let button = (mode == 1).then(|| prefs.active(Bind::Talk, &keys, &mouse, false));
        let from = v.out.len();
        while let Some(&pcm) = me.pcm.first_chunk() {
            me.pcm.drain(..FRAME);
            me.frame(pcm, button, &mut v.out);
        }
        v.count[0] += (v.out.len() - from) as u32;
    } else if me.mic.is_some() {
        // микрофон закрывается здесь; номера идут дальше, чтобы новое не приняли за старое
        *me = Mouth { seq: me.seq, ..default() };
        v.out.clear();
    }
    glide(&mut v.mine, me.loud, dt);
}

#[cfg(not(target_arch = "wasm32"))]
mod device {
    use super::Tap;
    use bevy::prelude::*;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{BuildStreamError, Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig, StreamError};
    use std::sync::mpsc::{Sender, channel};
    use std::sync::{Arc, atomic::Ordering};
    use std::time::Duration;

    pub struct Open(Sender<bool>);
    impl Drop for Open {
        fn drop(&mut self) {
            let _ = self.0.send(true);
        }
    }

    /// Запись живёт в своём потоке: устройство открывается не сразу, а кадр ждать не должен.
    pub fn open(tap: Arc<Tap>) -> Option<Open> {
        let (tx, rx) = channel();
        let lost = tx.clone();
        std::thread::spawn(move || {
            let mut told = false;
            loop {
                let stream = start(&tap, lost.clone());
                if let (Err(e), false) = (&stream, told) {
                    info!("микрофон не открылся ({e}): слышно только других");
                }
                told = stream.is_err();
                // true — закрываем, false — устройство пропало (вынули наушники): берём то, что теперь по умолчанию
                let end = stream.is_ok() && rx.recv() != Ok(false);
                drop(stream);
                // нет микрофона вовсе — заглядываем изредка: ALSA на каждую попытку ругается в консоль
                let wait = if told { 30 } else { 3 };
                if end || rx.recv_timeout(Duration::from_secs(wait)) == Ok(true) {
                    return;
                }
            }
        });
        Some(Open(tx))
    }

    fn start(tap: &Arc<Tap>, lost: Sender<bool>) -> Result<Stream, String> {
        let dev = cpal::default_host().default_input_device().ok_or("его нет")?;
        let sup = dev.default_input_config().map_err(|e| e.to_string())?;
        let (format, cfg, tap) = (sup.sample_format(), sup.config(), tap.clone());
        let stream = match format {
            SampleFormat::F32 => listen::<f32>(&dev, &cfg, tap, lost),
            SampleFormat::I16 => listen::<i16>(&dev, &cfg, tap, lost),
            SampleFormat::I32 => listen::<i32>(&dev, &cfg, tap, lost),
            SampleFormat::U16 => listen::<u16>(&dev, &cfg, tap, lost),
            f => return Err(format!("формат {f}")),
        };
        let stream = stream.map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(stream)
    }

    fn listen<T: SizedSample>(dev: &Device, cfg: &StreamConfig, tap: Arc<Tap>, lost: Sender<bool>) -> Result<Stream, BuildStreamError>
    where
        f32: FromSample<T>,
    {
        tap.rate.store(cfg.sample_rate, Ordering::Relaxed);
        let all = cfg.channels.max(1) as usize;
        // у звуковых карт каналов бывает восемь, а микрофон — в первых двух
        let some = all.min(2);
        let mut lost = Some(lost);
        dev.build_input_stream(
            cfg,
            move |d: &[T], _: &cpal::InputCallbackInfo| {
                for f in d.chunks_exact(all) {
                    tap.ring.push(f[..some].iter().map(|&s| f32::from_sample_(s)).sum::<f32>() / some as f32);
                }
            },
            move |e| {
                if matches!(e, StreamError::DeviceNotAvailable | StreamError::StreamInvalidated)
                    && let Some(lost) = lost.take()
                {
                    let _ = lost.send(false);
                }
            },
            None,
        )
    }
}

/// Микрофон браузера: `chushpanyMic` в index.html зовёт нас с каждым куском, `stop` его выключает.
#[cfg(target_arch = "wasm32")]
mod device {
    use super::Tap;
    use js_sys::{Float32Array, Function, Reflect};
    use std::sync::{Arc, atomic::Ordering};
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};

    pub struct Open {
        mic: JsValue,
        _cb: Closure<dyn FnMut(Float32Array, f64)>,
    }
    impl Drop for Open {
        fn drop(&mut self) {
            if let Some(stop) = Reflect::get(&self.mic, &"stop".into()).ok().and_then(|f| f.dyn_into::<Function>().ok()) {
                let _ = stop.call0(&self.mic);
            }
        }
    }

    pub fn open(tap: Arc<Tap>) -> Option<Open> {
        let window = web_sys::window()?;
        let f = Reflect::get(&window, &"chushpanyMic".into()).ok()?.dyn_into::<Function>().ok()?;
        let cb = Closure::<dyn FnMut(Float32Array, f64)>::new(move |pcm: Float32Array, rate: f64| {
            tap.rate.store(rate as u32, Ordering::Relaxed);
            for v in pcm.to_vec() {
                tap.ring.push(v);
            }
        });
        let mic = f.call1(&JsValue::NULL, cb.as_ref()).ok()?;
        Some(Open { mic, _cb: cb })
    }
}

// ================================================================= голоса остальных

/// Запас перед началом: столько отсчётов ждём, чтобы рывок сети не порвал слово. Рвёт — растёт до `MOST`.
const WAIT: usize = FRAME * 4;
const MOST: usize = FRAME * 6;
/// Больше — сразу выбрасываем старое.
const LATE: usize = FRAME * 15;
/// Отсчётов между сверками запаса: 2 мс.
const CHECK: usize = 32;
/// Край без щелчка: скачок гаснет за несколько миллисекунд.
const FADE: f32 = 0.985;
/// Громкости догоняют цель за 30 мс.
const EASE: f32 = 1. / (0.03 * RATE as f32);

/// Один говорящий: игра пишет, звуковой поток читает.
struct Line {
    ring: Ring,
    /// Громкость левого и правого уха и доля верхов: 1 — чисто.
    to: [AtomicU32; 3],
}
impl Default for Line {
    fn default() -> Self {
        Line { ring: Ring::new(14), to: [0f32, 0., 1.].map(|v| AtomicU32::new(v.to_bits())) }
    }
}
impl Line {
    fn set(&self, ear: &Ear, volume: f32) {
        // `max` и `min` заодно убирают NaN
        let [l, r] = split(ear.pan.max(-1.).min(1.)).map(|g| g * ear.gain.max(0.).min(4.) * volume);
        // совсем глухо — срез на 400 Гц
        let open = 0.145f32.powf(ear.muffle.max(0.).min(1.));
        for (a, v) in self.to.iter().zip([l, r, open]) {
            a.store(v.to_bits(), Ordering::Relaxed);
        }
    }
}

#[derive(Asset, TypePath, Clone)]
struct Speech(Arc<Line>);

struct SpeechReader {
    line: Arc<Line>,
    /// Играем; иначе копим запас.
    on: bool,
    wait: usize,
    /// Сверок с прошлой тишины; с начала секунды и меньший запас за неё.
    dry: u32,
    seen: u32,
    least: usize,
    /// Шов: свести скачок к нулю.
    cut: bool,
    bump: f32,
    last: f32,
    low: f32,
    now: [f32; 3],
    to: [f32; 3],
    n: usize,
    right: Option<f32>,
}

impl SpeechReader {
    fn check(&mut self) {
        self.to = std::array::from_fn(|i| f32::from_bits(self.line.to[i].load(Ordering::Relaxed)));
        let have = self.line.ring.len();
        self.dry = self.dry.saturating_add(1);
        if !self.on {
            if have >= self.wait {
                // кончилось и тут же пришло ещё: это сеть дёргается, а не человек замолчал
                if self.dry < 100 {
                    self.wait = (self.wait + FRAME).min(MOST);
                }
                (self.on, self.cut, self.seen, self.least) = (true, true, 0, usize::MAX);
            }
            return;
        }
        self.seen += 1;
        self.least = self.least.min(have);
        let second = self.seen * CHECK as u32 >= RATE;
        let extra = if have > LATE { have - self.wait } else if second { self.least.saturating_sub(self.wait) } else { 0 };
        if extra > FRAME {
            self.line.ring.skip(extra);
            self.cut = true;
        }
        if second || self.cut {
            (self.seen, self.least) = (0, usize::MAX);
        }
    }
}
impl Iterator for SpeechReader {
    type Item = Sample;
    fn next(&mut self) -> Option<Sample> {
        if self.right.is_some() {
            return self.right.take();
        }
        if self.n.is_multiple_of(CHECK) {
            self.check();
        }
        self.n = self.n.wrapping_add(1);
        let mut s = 0.;
        if self.on {
            match self.line.ring.pop() {
                Some(v) => s = v,
                None => (self.on, self.cut, self.dry) = (false, true, 0),
            }
        }
        if std::mem::take(&mut self.cut) {
            self.bump = self.last - s;
        }
        self.last = s + self.bump;
        self.bump = if self.bump.abs() < 1e-5 { 0. } else { self.bump * FADE };
        for (now, to) in self.now.iter_mut().zip(self.to) {
            *now += (to - *now) * EASE;
        }
        self.low += (self.last - self.low) * self.now[2];
        self.right = Some((self.low * self.now[1]).clamp(-1., 1.));
        Some((self.low * self.now[0]).clamp(-1., 1.))
    }
}
impl Source for SpeechReader {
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
impl Decodable for Speech {
    type Decoder = SpeechReader;
    fn decoder(&self) -> SpeechReader {
        SpeechReader {
            line: self.0.clone(),
            on: false,
            wait: WAIT,
            dry: u32::MAX,
            seen: 0,
            least: usize::MAX,
            cut: false,
            bump: 0.,
            last: 0.,
            low: 0.,
            now: [0., 0., 1.],
            to: [0., 0., 1.],
            n: 0,
            right: None,
        }
    }
}

fn play(
    mut commands: Commands,
    mut v: ResMut<Voice>,
    audio: Res<AudioSettings>,
    prefs: Res<Settings>,
    time: Res<Time<Real>>,
    mut speeches: ResMut<Assets<Speech>>,
    mut report: Local<f32>,
) {
    let (v, dt) = (&mut *v, time.delta_secs());
    v.off = if v.live { 0. } else { v.off + dt };
    let volume = if v.live { audio.gain(prefs.factor(Opt::Voices)) } else { 0. };
    for (o, ear) in v.others.iter_mut().zip(&v.ears) {
        let fresh = o.quiet < 0.1;
        glide(&mut o.level, if fresh { o.loud } else { 0. }, dt);
        o.quiet += dt;
        o.line.set(ear, volume);
        if v.live && fresh && audio.enabled && o.player.is_none() {
            o.player = Some(commands.spawn(AudioPlayer(speeches.add(Speech(o.line.clone())))).id());
        } else if v.off > 0.2
            && let Some(e) = o.player.take()
        {
            // выключили: уже стихло, убираем источник вместе с недосказанным
            commands.entity(e).despawn();
            o.line = default();
        }
    }
    if v.from == From::Tone && v.live {
        *report += dt;
        if *report > 2. {
            *report = 0.;
            info!("голос: ушло {}, пришло {}, мой {:.2}, остальные {:.2?}", v.count[0], v.count[1], v.mine, v.others.each_ref().map(|o| o.level));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f32, vol: f32, rate: u32) -> impl Iterator<Item = f32> {
        (0..).map(move |i| (i as f32 * hz / rate as f32 * std::f32::consts::TAU).sin() * vol)
    }
    fn frames(v: impl Iterator<Item = f32>, n: usize) -> Vec<Frame> {
        let v: Vec<f32> = v.take(n * FRAME).collect();
        v.as_chunks().0.to_vec()
    }
    /// Во сколько раз сигнал громче ошибки, дБ.
    fn snr(was: &[Frame], now: &[Frame]) -> f32 {
        let sum = |f: &dyn Fn(f32, f32) -> f32| was.as_flattened().iter().zip(now.as_flattened()).map(|(a, b)| f(*a, *b)).sum::<f32>();
        10. * (sum(&|a, _| a * a) / sum(&|a, b| (a - b) * (a - b))).log10()
    }

    /// Кодек: тон и шум узнаются, перегруз не заворачивается, каждый кусок читается сам по себе, мусор не роняет.
    #[test]
    fn codec_round_trip() {
        let round = |pcm: &[Frame]| {
            let mut step = 0;
            let data: Vec<_> = pcm.iter().map(|f| encode(f, &mut step)).collect();
            assert!(data.iter().all(|d| d.len() == 163));
            // задом наперёд: соседи куску не нужны
            let mut back: Vec<_> = data.iter().rev().map(|d| decode(d).unwrap()).collect();
            back.reverse();
            back
        };
        let mut seed = 7u32;
        let mut noise = move || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed as f32 / u32::MAX as f32 * 2. - 1.
        };
        let tone = frames(sine(440., 0.4, RATE), 50);
        let mixed = frames(sine(300., 0.3, RATE).map(|v| v + noise() * 0.1), 50);
        let (a, b) = (snr(&tone, &round(&tone)), snr(&mixed, &round(&mixed)));
        assert!(a > 28. && b > 12., "тон {a} дБ, с шумом {b} дБ");
        let loud = frames(sine(200., 3., RATE), 20);
        let flat: Vec<Frame> = loud.iter().map(|f| f.map(|v| v.clamp(-1., 1.))).collect();
        assert!(snr(&flat, &round(&loud)) > 15., "{}", snr(&flat, &round(&loud)));

        for bad in [&[][..], &[0; 162], &[0; 164], &[255; 163]] {
            assert!(decode(bad).is_none());
        }
        assert!(decode(&[&[0, 128, 88][..], &[0x7f; 160]].concat()).unwrap().iter().all(|v| (-1. ..=1.).contains(v)));
    }

    /// Прореживание: речь проходит, свист выше 8 кГц не ложится поверх неё; частота на выходе — 16 кГц.
    #[test]
    fn down_to_16k() {
        for rate in [8_000, 16_000, 44_100, 48_000, 96_000] {
            let run = |hz| {
                let (mut d, mut out) = (Down::new(rate), vec![]);
                sine(hz, 0.5, rate).take(rate as usize).for_each(|v| d.feed(v, &mut out));
                assert!(out.len().abs_diff(RATE as usize) < 3, "{rate}: {}", out.len());
                (out[4000..].iter().map(|v| v * v).sum::<f32>() / 12000.).sqrt()
            };
            assert!((0.3..0.37).contains(&run(1000.)), "{rate}: {}", run(1000.));
            assert!(rate < 40_000 || run(13_000.) < 0.05, "{rate}: {}", run(13_000.));
        }
    }

    /// Порог: шум комнаты не уходит, слово уходит с началом и хвостом 300 мс; с кнопкой решает кнопка.
    #[test]
    fn gate_and_button() {
        let (hum, word) = (frames(sine(120., 0.008, RATE), 1)[0], frames(sine(300., 0.2, RATE), 1)[0]);
        let mut m = Mouth::default();
        let mut say = |pcm, button, n| {
            let mut out = vec![];
            (0..n).for_each(|_| m.frame(pcm, button, &mut out));
            out.len()
        };
        say(hum, None, 100);
        assert_eq!(say(hum, None, 100), 0);
        assert_eq!(say(word, None, 10), 12);
        assert_eq!(say(hum, None, 100), 15);
        assert_eq!(say(word, Some(false), 50), 0);
        assert_eq!(say(hum, Some(true), 5), 5);
        assert_eq!(say(word, Some(false), 50), 7);
    }

    /// Говорящий и звуковой поток: ровный запас, дыры и рывки сети без щелчков, старое не копится.
    #[test]
    fn jitter_buffer() {
        let line = Arc::new(Line::default());
        line.set(&Ear::default(), 1.);
        let mut reader = Speech(line.clone()).decoder();
        let mut tone = sine(300., 0.4, RATE);
        let (mut left, mut most) = (vec![], 0);
        let mut tick = |push: usize, left: &mut Vec<f32>| {
            tone.by_ref().take(push * FRAME).for_each(|v| line.ring.push(v));
            left.extend(reader.by_ref().take(FRAME * 2).step_by(2));
            line.ring.len()
        };
        for _ in 0..100 {
            most = most.max(tick(1, &mut left));
        }
        assert!(most <= WAIT, "{most}");
        // сеть встала на 200 мс и отдала всё разом
        (0..10).for_each(|_| _ = tick(0, &mut left));
        assert!(left[left.len() - FRAME..].iter().all(|v| v.abs() < 1e-3), "без данных — тишина");
        tick(11, &mut left);
        // часы говорящего спешат: лишний кусок раз в полсекунды
        let mut have = 0;
        for i in 0..500 {
            have = tick(1 + usize::from(i % 25 == 0), &mut left);
        }
        assert!(have <= MOST + FRAME * 5, "копится {have}");
        // обычный тон меняется за отсчёт не больше чем на 0,034
        let jump = left.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0., f32::max);
        assert!(jump < 0.06 && left.iter().all(|v| v.is_finite()), "щелчок {jump}");
        let loud = left[FRAME * 50..FRAME * 90].iter().map(|v| v * v).sum::<f32>() / (FRAME * 40) as f32;
        assert!(loud.sqrt() > 0.15, "не слышно: {}", loud.sqrt());
    }

    /// Уши: сторона, глухота и громкость слышны, NaN из игры не портит звук.
    #[test]
    fn ears() {
        let hear = |hz, ear: Ear| {
            let line = Arc::new(Line::default());
            line.set(&ear, 1.);
            let (mut tone, mut reader, mut out) = (sine(hz, 0.4, RATE), Speech(line.clone()).decoder(), vec![]);
            for _ in 0..60 {
                tone.by_ref().take(FRAME).for_each(|v| line.ring.push(v));
                out.extend(reader.by_ref().take(FRAME * 2));
            }
            assert!(out.iter().all(|v| v.is_finite()));
            [0, 1].map(|c| out[FRAME * 80..].iter().skip(c).step_by(2).map(|v| v.abs()).fold(0., f32::max))
        };
        let ear = Ear::default();
        let [l, r] = hear(300., ear);
        assert!((l - r).abs() < 0.01 && l > 0.25, "{l} {r}");
        let [l, r] = hear(300., Ear { pan: 1., ..ear });
        assert!(l < 0.01 && r > 0.35, "{l} {r}");
        let dull = Ear { muffle: 1., ..ear };
        assert!(hear(3000., dull)[0] < hear(3000., ear)[0] * 0.25);
        assert!(hear(200., dull)[0] > hear(200., ear)[0] * 0.7);
        assert!(hear(300., Ear { gain: 0., ..ear })[0] < 0.01);
        hear(300., Ear { gain: f32::NAN, pan: f32::NAN, muffle: f32::NAN });
    }

    /// Чужие куски: повторы, опоздавшие и мусор выбрасываем, вернувшегося после тишины слышим с любого номера.
    #[test]
    fn hears_in_order() {
        let data = encode(&frames(sine(300., 0.4, RATE), 1)[0], &mut 0);
        let mut v = Voice::default();
        v.hear(3, 1, &data);
        assert_eq!(v.count[1], 0, "голос выключен");
        v.live = true;
        for (seq, n) in [(1, 1), (1, 1), (2, 2), (5, 3), (4, 3), (6, 4)] {
            v.hear(3, seq, &data);
            assert_eq!(v.count[1], n, "{seq}");
        }
        v.hear(3, 7, &[1, 2, 3]);
        v.hear(255, 1, &data);
        assert_eq!((v.count[1], v.others[0].line.ring.len()), (5, FRAME * 4));
        v.others[0].quiet = 2.;
        v.hear(3, 1, &data);
        assert_eq!(v.count[1], 6);
    }

    /// За вечер в подвал вошло больше десяти разных людей: у каждого всё равно своё место, садятся на самое молчаливое.
    #[test]
    fn late_slots_get_their_own_seat() {
        let mut v = Voice::default();
        for slot in 0..10 {
            v.tune(slot, Ear { gain: slot as f32, ..default() });
            v.others[slot as usize].quiet = if slot == 4 { 90. } else { 1. };
        }
        v.tune(12, Ear { gain: 0.5, ..default() });
        v.tune(12, Ear { gain: 0.7, ..default() });
        assert_eq!((v.seats[4], v.ears[4].gain, v.ears[2].gain), (Some(12), 0.7, 2.));
        v.others[4].level = 0.6;
        assert_eq!((v.level(12), v.level(4), v.level(200)), (0.6, 0., 0.));
    }

    /// Микрофон открыт, только когда голос нужен режиму, игра идёт по сети, звук включён и игрок не против.
    #[test]
    fn mic_only_when_needed() {
        let mut app = App::new();
        app.insert_resource(Voice::default())
            .insert_non_send(Mouth::default())
            .init_resource::<Net>()
            .init_resource::<Settings>()
            .init_resource::<Time<Real>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .insert_resource(AudioSettings { enabled: true, master: 1., music: 1., sfx: 1., ambient: 1. })
            .add_systems(Update, speak);
        let mut open = |set: &dyn Fn(&mut World)| {
            set(app.world_mut());
            app.update();
            app.world().non_send::<Mouth>().mic.is_some()
        };
        assert!(!open(&|_| ()));
        assert!(!open(&|w| w.resource_mut::<Voice>().on = true), "без сети");
        assert!(open(&|w| (w.resource_mut::<Net>().online, w.resource_mut::<Net>().live) = (true, true)));
        assert!(!open(&|w| w.resource_mut::<Net>().live = false), "догоняет ночь");
        assert!(open(&|w| w.resource_mut::<Net>().live = true));
        assert!(!open(&|w| w.resource_mut::<Settings>().change(Opt::Talk, 2)), "выключен игроком");
        assert!(open(&|w| w.resource_mut::<Settings>().change(Opt::Talk, 1)));
        assert!(!open(&|w| w.resource_mut::<AudioSettings>().enabled = false), "--mute");
        assert!(open(&|w| w.resource_mut::<AudioSettings>().enabled = true));
        assert!(!open(&|w| w.resource_mut::<Voice>().on = false));
        assert!(!open(&|w| (w.resource_mut::<Voice>().on, w.resource_mut::<Voice>().from) = (true, From::Off)));
    }
}
