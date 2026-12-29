//! Игра по сети: подключение к серверу, общий такт, снимок подвала для новичков, пинг.
//!
//! Как это работает. Расписание `Update` (вся логика игры) запускает не Bevy, а `drive_update`:
//! * без сети — раз в кадр, как обычно;
//! * по сети — раз на кадр сервера (60 в секунду) с ровным шагом времени. В кадре сервера нажатия
//!   всех игроков, поэтому у всех одна и та же игра. Ввод с клавиатуры копится между тактами
//!   (`LocalInput`, `MenuInput`) и уходит на сервер раз в кадр экрана.
//!
//! Чтобы игра не разошлась, у всех одна сборка (сервер сверяет `build_id`), системы идут
//! в одном потоке в одном порядке, случайность для красоты отдельная (`FxRng`), а раз в
//! две секунды клиенты шлют отпечаток состояния — сервер скажет, если что-то разошлось.
pub mod predict;
mod markers;
pub mod proto;
pub mod shadow;
pub mod screen;
pub mod smooth;
pub mod ws;

use std::collections::VecDeque;
use std::time::Duration;

use bevy::app::MainScheduleOrder;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;
use bevy::state::state::StateTransition;
use rand::RngCore;

use crate::common::*;
use crate::flow::{AppState, Config, LobbySettings, MenuInput, Paused};
use crate::lobby::LobbySim;
use crate::minigames::Game;
use crate::settings::{NetStats, Settings};
use crate::update::Gate;
use proto::*;

/// Шаг такта: ровно 1/60 с в наносекундах, у всех одинаково.
const DT_NS: u64 = 1_000_000_000 / TICK_HZ as u64;
/// Шаг такта в мс — для часов воспроизведения.
const STEP_MS: f64 = 1000.0 / TICK_HZ as f64;
/// Сколько последних кадров сервера помним, чтобы знать разброс сети (4 с).
const JITTER_WINDOW: usize = 4 * TICK_HZ as usize;
/// Кадров не было столько мс, а потом пришли пачкой — это обрыв, а не разброс: пачку проматываем сразу.
/// Но если такое повторяется чаще, чем раз в `HOLE_REST_MS`, сеть просто такая: держим запас.
const HOLE_MS: f64 = 500.0;
const HOLE_REST_MS: f64 = 10_000.0;
/// Связь пропала посреди игры — столько стучимся обратно в свой подвал, раз в `RETRY_MS`.
const RECONNECT_MS: f64 = 60_000.0;
const RETRY_MS: f64 = 2_000.0;
/// Сервер шлёт кадры 60 раз в секунду и отвечает на пинг раз в секунду: столько тишины — связи нет,
/// даже если сокет об этом ещё не знает (пропал Wi-Fi — TCP молчит минутами).
const SILENT_MS: f64 = 5_000.0;
/// Догоняем пришедшие такты не дольше стольких мс за кадр экрана: новичок посреди ночи прогоняет её всю.
const CATCHUP_MS: f64 = 25.0;

/// Сборка для сервера: в один подвал пускают только одинаковые, иначе игра у игроков разойдётся.
/// Браузер и компьютер — вместе: математика у них одна (`common::Exact`).
/// Коммит берём из CI (`GITHUB_SHA`): старая вкладка после выкладки — тоже другая сборка.
pub fn build_id() -> String {
    format!("{} {}", env!("CARGO_PKG_VERSION"), commit().unwrap_or("своя"))
}

/// Коммит сборки из CI; у своей его нет.
pub fn commit() -> Option<&'static str> {
    option_env!("GITHUB_SHA")?.get(..7)
}

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Phase {
    #[default]
    Off,
    Connecting,
    Waiting(String),
    /// Пустили, ждём снимок подвала.
    Loading,
    Online,
    Failed(String),
}

enum Request {
    Connect { url: String, hello: ToServer },
    Leave,
}

#[derive(Resource, Default)]
pub struct Net {
    /// Идёт игра по сети (подвал или ночь).
    pub online: bool,
    pub phase: Phase,
    /// Мой слот в подвале (без сети — 0).
    pub slot: u8,
    pub code: String,
    pub seed: u64,
    /// Последний сыгранный такт.
    pub tick: u32,
    /// Пинг игроков подвала по слотам, мс (сервер присылает раз в секунду); `u16::MAX` — свернул игру.
    pub pings: Vec<(u8, u16)>,
    /// Мой пинг до сервера, мс.
    pub rtt: Option<f32>,
    pub desync: bool,
    /// Код из ссылки-приглашения: экран сети сразу предлагает войти в этот подвал.
    pub invite: Option<String>,
    open: bool,
    queue: VecDeque<Frame>,
    snap_req: Option<u32>,
    /// Часы воспроизведения: какое время сервера (`такт × STEP_MS`) сейчас на экране.
    pc: Option<f64>,
    /// Насколько позже своего такта приходили последние кадры (мс, со сдвигом часов).
    offs: VecDeque<f64>,
    /// Когда пришёл последний новый кадр; когда был последний обрыв; до какого такта идёт его пачка.
    frame_at: Option<f64>,
    hole_at: Option<f64>,
    burst: u32,
    /// Догнали поток после входа: теперь кадры идут вживую и по ним можно мерить разброс.
    pub live: bool,
    last_now: Option<f64>,
    /// За 10 с: кадров экрана, когда нужный такт ещё не пришёл (игра встала), и кадров-повторов
    /// (с быстрой полосой кадр приходит несколькими копиями — значит, она жива).
    starved: u32,
    dups: u32,
    ping_t: f32,
    /// Когда пришло сообщение, которое сейчас разбираем (`ws::clock_ms`).
    rx_at: u32,
    request: Option<Request>,
    hello: Option<ToServer>,
    /// Куда и с чем стучаться снова, если связь пропадёт.
    url: String,
    again: Option<ToServer>,
    /// Переподключаемся: (до какого времени пробуем, когда следующая попытка), мс `ws::clock_ms`.
    retry: Option<(f64, f64)>,
    /// Когда пришло последнее сообщение от сервера.
    last_rx: f64,
    /// Вошли — с какого такта и когда начали догонять (для лога).
    caught: Option<(u32, f64)>,
    /// Сколько времени набежало на следующее нажатие для сервера (с).
    in_acc: f32,
}

impl Net {
    pub fn connect(&mut self, url: String, hello: ToServer) {
        crate::update::check(&url);
        self.phase = Phase::Connecting;
        self.request = Some(Request::Connect { url, hello });
    }
    pub fn leave(&mut self) {
        self.request = Some(Request::Leave);
    }
    pub fn busy(&self) -> bool {
        matches!(self.phase, Phase::Connecting | Phase::Waiting(_) | Phase::Loading)
    }
    /// Прогоняем накопившиеся такты (вход посреди ночи): без звуков и предсказания.
    pub fn catching_up(&self) -> bool {
        self.online && !self.live
    }
    /// Доля такта на экране: подтверждённое рисуем между тактами `tick − 1` и `tick`.
    fn shown_t(&self) -> f32 {
        self.pc.map_or(1.0, |pc| ((pc - self.tick as f64 * STEP_MS) / STEP_MS).clamp(0.0, 1.0) as f32)
    }
    /// Такт, который игрок сейчас видит (для `NetInput::view`).
    fn view(&self) -> u8 {
        let back = smooth::enabled() && self.shown_t() < 0.5;
        (self.tick.wrapping_sub(back as u32)) as u8
    }
}

/// Сколько тактов назад нажавший видел чужих, если его нажатие попало в такт `tick`.
fn lag(tick: u32, view: u8) -> u8 {
    let l = (tick as u8).wrapping_sub(1).wrapping_sub(view);
    if l < 128 { l } else { 0 }
}

/// Приветствие серверу от этого игрока.
pub fn hello(settings: &Settings, lobby: &LobbySettings, join: Option<String>) -> ToServer {
    let name = if settings.name.trim().is_empty() { crate::art::CHARACTERS[lobby.character].name.to_string() } else { settings.name.clone() };
    ToServer::Hello { version: VERSION, build: build_id(), user: settings.id.clone(), name: clean_name(&name), character: lobby.character as u8, hat: lobby.hat as u8, join }
}

/// Сервер всегда наш; `--server` / `CHUSHPANY_SERVER` — только для проверок.
pub fn server_url(cfg: &Config) -> String {
    cfg.server.clone().filter(|s| !s.is_empty()).unwrap_or_else(ws::default_url)
}

/// Что пришло в этом такте: нажатия людей по слотам, команды, приходы и уходы.
#[derive(Resource, Default)]
pub struct TickIn {
    pub tick: u32,
    pub inputs: Vec<(u8, Intent)>,
    /// Они же, как пришли: по ним видно, что сервер повторил прошлое.
    raw: Vec<(u8, NetInput)>,
    pub cmds: Vec<(u8, Cmd)>,
    pub joins: Vec<Joined>,
    pub leaves: Vec<u8>,
}

impl TickIn {
    pub fn input(&self, slot: u8) -> Intent {
        let mut it = self.inputs.iter().find(|(s, _)| *s == slot).map(|x| x.1).unwrap_or_default();
        it.gesture = self.cmds.iter().rev().find_map(|(s, c)| match c {
            Cmd::Gesture { pick } if *s == slot => crate::emote::Gesture::from_pick(*pick),
            _ => None,
        });
        it
    }
}

/// Нажатия этого игрока, накопленные с прошлой отправки.
#[derive(Resource, Default)]
pub struct LocalInput {
    pub it: Intent,
    /// Куда шёл с прошлой отправки (последний ход не ноль): как нажатия, короткий тычок между
    /// отправками не теряется. И сглаженный свой, нарисованный на долю такта вперёд, не откатывается,
    /// когда стрелку отпустили до отправки.
    pub(crate) moved: Option<(Vec2, bool)>,
}

impl LocalInput {
    /// Что уйдёт на сервер: ход — зажатый сейчас, а отпущен — последний с прошлой отправки.
    pub fn outgoing(&self) -> Intent {
        if let Some((mv, digital)) = self.moved.filter(|_| self.it.mv == Vec2::ZERO) {
            Intent { mv, digital, ..self.it }
        } else {
            self.it
        }
    }

    // Запоминаем ход после поворота камеры. Стрелка могла уйти на поворот головы.
    fn remember_motion(&mut self) {
        if self.it.mv != Vec2::ZERO {
            self.moved = Some((self.it.mv, self.it.digital));
        }
    }
}

/// Команды этого игрока (покупка, «готов», старт): без сети применяются в следующем кадре.
#[derive(Resource, Default)]
pub struct Outbox(pub Vec<Cmd>);

/// Соединение живёт только в главном потоке (в браузере иначе нельзя).
#[derive(Default)]
struct Conn(Option<ws::Socket>);

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct DriveUpdate;

pub struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Net>()
            .init_resource::<TickIn>()
            .init_resource::<LocalInput>()
            .init_resource::<Outbox>()
            .init_resource::<predict::Predict>()
            .init_resource::<smooth::Smooth>()
            .init_resource::<smooth::Covered>()
            .insert_non_send(Conn::default())
            .init_schedule(DriveUpdate)
            .add_systems(DriveUpdate, drive_update)
            .add_systems(Update, apply_tick_inputs.in_set(GameSet::Input));
        // Update запускаем сами (см. описание модуля)
        let mut order = app.world_mut().resource_mut::<MainScheduleOrder>();
        order.labels.retain(|l| *l != Update.intern());
        order.insert_after(RunFixedMainLoop, DriveUpdate);
        screen::plugin(app);
        markers::plugin(app);
    }
}

/// Нажатия людей из такта → `Intents` по номерам в составе матча.
fn apply_tick_inputs(tick: Res<TickIn>, roster: Res<Roster>, game: Res<State<Game>>, mut intents: ResMut<Intents>) {
    for (i, p) in roster.players.iter().enumerate() {
        if let (false, Some(s)) = (p.is_bot, p.slot) {
            let mut it = tick.input(s);
            if !crate::emote::Gesture::allowed(*game.get()) {
                it.gesture = None;
            }
            intents.set(i, it);
        }
    }
}

fn to_intent(i: &NetInput) -> Intent {
    let (knife, show) = (i.pressed & BTN_KNIFE == BTN_KNIFE, i.pressed & BTN_KNIFE == BTN_SHOW);
    Intent {
        knife,
        show,
        gesture: None,
        mv: (Vec2::new(i.mx as f32, i.my as f32) / 100.0).clamp_length_max(1.0),
        action: i.pressed & BTN_ACTION != 0,
        action_held: i.held & BTN_ACTION != 0,
        alt: i.pressed & BTN_ALT != 0,
        alt_held: i.held & BTN_ALT != 0,
        jump: i.pressed & BTN_JUMP != 0,
        duck: i.pressed & BTN_DUCK != 0,
        reload: !knife && !show && i.pressed & BTN_RELOAD != 0,
        main: !knife && !show && i.pressed & BTN_MAIN != 0,
        side: !knife && i.pressed & BTN_SIDE != 0,
        ads: i.pressed & BTN_ADS != 0,
        aim: Vec2::new(i.aim[0] as f32, i.aim[1] as f32) / 32767.,
        digital: i.digital,
        duck_press: i.duck_press,
        jump_held: i.jump_held,
        throw_held: i.throw_held,
        look: i.held >> 2,
        lag: 0,
    }
}

fn to_net(it: &Intent) -> NetInput {
    let q = |v: f32| (v.clamp(-1.0, 1.0) * 100.0).round() as i8;
    let bits = |a: bool, b: bool| ((a as u8) * BTN_ACTION) | ((b as u8) * BTN_ALT);
    // смена всё равно бросит перезарядку, а вместе они значат другое (`BTN_KNIFE`, `BTN_SHOW`)
    let swap = it.main || it.side || it.knife;
    let more = [(it.jump, BTN_JUMP), (it.duck, BTN_DUCK), (it.reload && !swap, BTN_RELOAD), (it.main, BTN_MAIN), (it.side, BTN_SIDE), (it.ads, BTN_ADS), (it.knife, BTN_KNIFE), (it.show && !swap, BTN_SHOW)];
    let pressed = more.into_iter().filter(|b| b.0).fold(bits(it.action, it.alt), |all, b| all | b.1);
    let aim = it.aim.to_array().map(|v| (v.clamp(-1., 1.) * 32767.).round() as i16);
    NetInput { mx: q(it.mv.x), my: q(it.mv.y), digital: it.digital, duck_press: it.duck_press, jump_held: it.jump_held, throw_held: it.throw_held, aim,
        held: bits(it.action_held, it.alt_held) | it.look << 2, pressed, seq: 0, view: 0 }
}

/// Сервер повторил прошлое нажатие (новое опоздало): всё то же, только `pressed` пуст. Присед и прицел при этом не отпускали.
fn keep_held(now: &mut [(u8, NetInput)], was: &[(u8, NetInput)]) {
    for (slot, i) in now {
        let old = was.iter().find(|w| w.0 == *slot).map(|w| w.1);
        if let Some(old) = old.filter(|o| NetInput { pressed: 0, duck_press: false, ..*o } == *i) {
            i.pressed = old.pressed & (BTN_DUCK | BTN_ADS);
        }
    }
}

fn send(world: &World, m: &ToServer) {
    if let Some(s) = &world.non_send::<Conn>().0 {
        s.send(m.encode());
    }
}


/// Раз в кадр экрана: сеть, потом такты игры.
fn drive_update(world: &mut World) {
    // экран показывал сглаженное и предсказание — вернуть настоящее, пока игра его не трогала
    smooth::restore(world);
    shadow::restore(world);
    predict::restore(world);
    let now = ws::clock_ms() as f64;
    let retry = world.resource::<Net>().retry;
    match retry {
        Some((until, _)) if now > until => stop(world, Phase::Failed("Связь с сервером пропала и не вернулась".into())),
        Some((_, at)) if now >= at && world.non_send::<Conn>().0.is_none() => {
            let mut net = world.resource_mut::<Net>();
            let (url, hello) = (net.url.clone(), net.again.clone());
            if let Some(hello) = hello {
                net.request = Some(Request::Connect { url, hello });
            }
        }
        _ => {}
    }
    let request = world.resource_mut::<Net>().request.take();
    match (request, crate::update::gate()) {
        (None, _) => {}
        // отставшая игра в подвал не идёт: сначала обновится
        (Some(r @ Request::Connect { .. }), Gate::Wait) => world.resource_mut::<Net>().request = Some(r),
        (Some(Request::Connect { .. }), Gate::Stop(why)) => stop(world, Phase::Failed(why)),
        (Some(Request::Connect { url, hello }), Gate::Go) => {
            let (retry, code) = {
                let net = world.resource::<Net>();
                (net.retry, net.code.clone())
            };
            stop(world, Phase::Connecting);
            let mut net = world.resource_mut::<Net>();
            (net.retry, net.code, net.url) = (retry, code, url.clone());
            net.again = Some(hello.clone());
            net.hello = Some(hello);
            world.non_send_mut::<Conn>().0 = Some(ws::Socket::connect(&url, ToServer::Input(NetInput::default()).encode()));
        }
        (Some(Request::Leave), _) => stop(world, Phase::Off),
    }
    poll(world);
    // после разбора: свёрнутая вкладка кадров не рисует, но сообщения копятся с метками прихода
    let silent = {
        let net = world.resource::<Net>();
        net.open && ws::clock_ms() as f64 - net.last_rx > SILENT_MS
    };
    if silent {
        lost(world, "сервер молчит".into());
    }
    let dt = world.resource::<Time<Real>>().delta_secs();
    {
        let mut net = world.resource_mut::<Net>();
        net.ping_t += dt;
        let due = net.open && net.ping_t >= 1.0;
        if due {
            net.ping_t = 0.0;
        }
        let rtt = net.rtt.unwrap_or(0.0).min(60_000.0) as u16;
        let ping = if net.open { net.rtt } else { None };
        world.resource_mut::<NetStats>().ping_ms = ping;
        if due {
            send(world, &ToServer::Ping { t: ws::clock_ms(), rtt });
        }
    }
    if !world.resource::<Net>().online {
        // без сети: как обычный кадр Bevy
        let slot = world.resource::<Net>().slot;
        let it = std::mem::take(&mut *world.resource_mut::<LocalInput>()).it;
        let cmds = std::mem::take(&mut world.resource_mut::<Outbox>().0);
        *world.resource_mut::<TickIn>() = TickIn { tick: 0, inputs: vec![(slot, it)], cmds: cmds.into_iter().map(|c| (slot, c)).collect(), ..default() };
        world.run_schedule(Update);
        *world.resource_mut::<MenuInput>() = MenuInput::default();
        run_frame(world);
        return;
    }
    // по сети: своё — на сервер ровно раз в такт (как usercmd в CS): сервер берёт по одному за такт,
    // и предсказание знает, в какой такт попадёт каждое нажатие. Экран 60 Гц — по одному на кадр
    // (допуск четверть такта гасит дрожь кадров), 120 Гц — через кадр; после долгого кадра — не больше 8.
    let step = 1.0 / TICK_HZ as f32;
    let raw = world.resource::<LocalInput>().it;
    let it = world.resource::<LocalInput>().outgoing();
    let view = world.resource::<Net>().view();
    let n = inputs_due(&mut world.resource_mut::<Net>().in_acc, dt);
    for k in 0..n {
        // нажатия — в первое, зажатое — во все
        let it = if k == 0 { it } else { it.held() };
        let seq = world.resource_mut::<predict::Predict>().push(to_intent(&to_net(&it)), step, view);
        let m = ToServer::Input(NetInput { seq, view, ..to_net(&it) }).encode();
        if let Some(s) = &world.non_send::<Conn>().0 {
            s.send(m.clone());
            // ещё и быстрой полосой, если она поднялась; сервер возьмёт номер один раз
            s.send_gram(m);
        }
    }
    // зажатые кнопки держим до следующего кадра, нажатия уже ушли
    if n > 0 {
        *world.resource_mut::<LocalInput>() = LocalInput { it: raw.held(), moved: None };
    } else {
        world.resource_mut::<LocalInput>().remember_motion();
    }
    for c in std::mem::take(&mut world.resource_mut::<Outbox>().0) {
        send(world, &ToServer::Cmd(c));
    }
    for m in world.get_resource_mut::<crate::voice::Voice>().map(|mut v| v.outgoing()).unwrap_or_default() {
        send(world, &m);
    }
    // Кадр такта k играем, когда часы воспроизведения дошли до k: часы идут вровень с реальным временем
    // и держатся на запасе, который покрывает 95% опозданий кадров за последние 4 с. Сеть ровная —
    // запас пара мс; был рывок — запас вырос, рывок ушёл из окна — запас сам сдулся.
    // часы те же, что метят приход кадров (автоигра подменяет время Bevy, а это — настоящее)
    let now = ws::clock_ms() as f64;
    let mut budget = 10 * TICK_HZ as usize;
    let pc = playout(&mut world.resource_mut::<Net>(), now);
    while budget > 0 && (ws::clock_ms() as f64) - now < CATCHUP_MS {
        let Some(f) = next_due(&mut world.resource_mut::<Net>(), pc) else { break };
        budget -= 1;
        run_tick(world, f);
        if !world.resource::<Net>().online {
            break;
        }
    }
    let ticked = budget < 10 * TICK_HZ as usize;
    // Между тактами экран рисует точку на доле такта (`smooth`). Своё и предсказанное — по времени
    // до следующего нажатия: от последнего ушедшего к такту с тем, что зажато сейчас. Нажатие уходит
    // до четверти такта раньше срока — тогда доля чуть меньше нуля.
    let smooth_on = smooth::enabled();
    let k = if smooth_on { smooth::screen_k(world) } else { 1.0 };
    let own_t = (world.resource::<Net>().in_acc / step).clamp(-0.25, 1.0);
    let next = smooth_on.then_some(Intent { lag: world.resource::<Net>().view(), ..world.resource::<LocalInput>().outgoing().held() });
    world.resource_mut::<smooth::Covered>().0.clear();
    // предсказание: вся игра в тени, а если не вышло — хотя бы своя ходьба
    // для проверок: CHUSHPANY_PREDICT=0 — без предсказания, =walk — только своя ходьба
    let mode = std::env::var("CHUSHPANY_PREDICT").unwrap_or_default();
    let trace = std::env::var_os("CHUSHPANY_TRACE").is_some().then(|| predict::mine(world).map(|m| m.1));
    let net = world.resource::<Net>();
    if net.online && !net.catching_up() && mode != "0" && (mode == "walk" || !shadow::predict(world, shadow::Now { ticked, sent: n, next, t: own_t, k, dt })) {
        let ahead = next.map_or(Vec2::ZERO, |i| i.mv * own_t.max(0.0) * step);
        predict::show(world, dt, ahead, k);
    }
    let net = world.resource::<Net>();
    if smooth_on && net.online {
        // подтверждённое: по часам воспроизведения, между тактами `tick − 1` и `tick`
        let t = net.shown_t();
        smooth::show(world, t, k);
    }
    if world.resource::<Net>().online {
        smooth::ride(world);
    }
    run_frame(world);
    if let Some(real) = trace {
        predict::trace(world, raw.mv, real, own_t, ticked || n > 0);
    }
    let net = world.resource::<Net>();
    let jitter = net.live.then(|| jitter_ms(&net.offs)).flatten();
    world.resource_mut::<NetStats>().buffer_ms = jitter;
}

/// Раз в кадр экрана, после тактов и сглаживания: украшения (частицы, стрелка «это ты») —
/// по настоящему времени кадра, а не по тактам. В игру они не входят.
fn run_frame(world: &mut World) {
    let tick_time = *world.resource::<Time>();
    *world.resource_mut::<Time>() = world.resource::<Time<Virtual>>().as_generic();
    world.run_schedule(crate::common::EachFrame);
    *world.resource_mut::<Time>() = tick_time;
}

/// Сколько нажатий отправить за этот кадр экрана: в среднем ровно 60 в секунду.
fn inputs_due(acc: &mut f32, dt: f32) -> u32 {
    let step = 1.0 / TICK_HZ as f32;
    *acc = (*acc + dt).min(8.0 * step);
    let mut n = 0;
    while *acc > 0.75 * step {
        *acc -= step;
        n += 1;
    }
    n
}

/// Сдвинуть часы воспроизведения на кадр экрана; `None` — пока нечем мерить, играем всё пришедшее.
fn playout(net: &mut Net, now: f64) -> Option<f64> {
    let dt_ms = now - net.last_now.unwrap_or(now);
    net.last_now = Some(now);
    if !net.live || net.offs.is_empty() {
        if net.queue.len() <= 2 {
            // догнали: дальше кадры вживую
            net.live = true;
            if let Some((k, t)) = net.caught.take() {
                info!("сеть: догнал {} тактов за {:.0} мс", net.tick.saturating_sub(k), now - t);
            }
        }
        net.pc = None;
        return None;
    }
    let target = now - quantile(&net.offs, 0.95) - 2.0;
    let pc = match net.pc {
        Some(pc) if (target - pc).abs() < 250.0 => {
            // подстраиваемся плавно, не больше чем на 10% хода часов
            let pc = pc + dt_ms;
            pc + ((target - pc) * 0.1).clamp(-0.1 * dt_ms, 0.1 * dt_ms)
        }
        // большой разрыв (обрыв, свёрнутая вкладка), и накопилось много: проматываем, как при входе посреди ночи
        _ if net.queue.len() > 30 => {
            net.live = false;
            net.pc = None;
            return None;
        }
        // начало или разрыв поменьше: прыжок
        _ => target,
    };
    net.pc = Some(pc);
    Some(pc)
}

/// Следующий кадр, если до него дошли часы (без часов — любой пришедший).
fn next_due(net: &mut Net, pc: Option<f64>) -> Option<Frame> {
    let due = net.queue.front().is_some_and(|f| pc.is_none_or(|pc| f.tick as f64 * STEP_MS <= pc));
    if !due {
        if let (Some(pc), true) = (pc, net.queue.is_empty()) {
            // кадра нет — часы не убегают вперёд, иначе потом отыграют пачкой
            let wait = (net.tick + 1) as f64 * STEP_MS;
            if pc > wait {
                net.starved += 1;
            }
            net.pc = Some(pc.min(wait));
        }
        return None;
    }
    let f = net.queue.pop_front()?;
    net.tick = f.tick;
    Some(f)
}

/// Кадр сервера пришёл в `rx_at` (мс).
fn on_frame(net: &mut Net, f: Frame) {
    if !net.online {
        return;
    }
    // только следующий по счёту: с быстрой полосой кадр приходит и по WebSocket, и датаграммами,
    // вперемешку. Дырку (пропало больше четырёх датаграмм подряд) закроет WebSocket — он отдаёт все по порядку.
    if f.tick != net.queue.back().map_or(net.tick, |q| q.tick) + 1 {
        net.dups += 1;
        return;
    }
    // кадр помечен поздно из-за долгого своего кадра (загрузка сцены, в браузере сокет ждёт главный поток):
    // это не сеть, в разброс не берём — иначе запас раздувается на 4 с после каждой загрузки
    let at = net.rx_at as f64;
    let stalled = net.last_now.is_some_and(|t| at - t > 4.0 * STEP_MS);
    // обрыв: кадры копились в пути и пришли разом. Их опоздание — не разброс сети: с ним игра отстала бы
    // на весь обрыв и ещё 4 с догоняла
    let gap = net.frame_at.replace(at).map_or(0.0, |t| at - t);
    if net.live && gap > HOLE_MS {
        if net.hole_at.is_none_or(|t| at - t > HOLE_REST_MS) {
            net.burst = f.tick + (gap / STEP_MS) as u32;
        }
        net.hole_at = Some(at);
    }
    if net.live && !stalled && f.tick >= net.burst {
        let off = at - f.tick as f64 * STEP_MS;
        net.offs.push_back(off);
        if net.offs.len() > JITTER_WINDOW {
            net.offs.pop_front();
        }
    }
    net.queue.push_back(f);
}

fn quantile(v: &VecDeque<f64>, q: f64) -> f64 {
    let mut s: Vec<f64> = v.iter().copied().collect();
    s.sort_by(f64::total_cmp);
    s[((s.len() as f64 * q) as usize).min(s.len() - 1)]
}

/// Запас на разброс сети, мс: на сколько позже самого быстрого кадра играем.
fn jitter_ms(offs: &VecDeque<f64>) -> Option<f32> {
    let min = offs.iter().copied().reduce(f64::min)?;
    Some((quantile(offs, 0.95) + 2.0 - min) as f32)
}

fn run_tick(world: &mut World, mut f: Frame) {
    let tick = f.tick;
    keep_held(&mut f.inputs, &world.resource::<TickIn>().raw);
    *world.resource_mut::<TickIn>() = TickIn { tick, raw: f.inputs.clone(), inputs: f.inputs.iter().map(|(s, i)| (*s, Intent { lag: lag(tick, i.view), ..to_intent(i) })).collect(), cmds: f.cmds, joins: f.joins, leaves: f.leaves };
    // время игры — от номера такта: у всех одно, сколько бы кадров ни рисовал экран
    let mut t = Time::<()>::default();
    t.advance_to(Duration::from_nanos(DT_NS * tick.saturating_sub(1) as u64));
    t.advance_to(Duration::from_nanos(DT_NS * tick as u64));
    *world.resource_mut::<Time>() = t;
    world.run_schedule(Update);
    world.run_schedule(StateTransition);
    // вход в экран может сам назначить следующий (заставка выбирает мини-игру): доводим в этом же такте.
    // Иначе его применит смена кадра Bevy — до следующего такта или после, как повезёт с кадрами,
    // и у игроков мини-игра начнётся на разных тактах.
    for _ in 0..3 {
        let pending = !matches!(*world.resource::<NextState<AppState>>(), NextState::Unchanged) || !matches!(*world.resource::<NextState<Game>>(), NextState::Unchanged);
        if !pending {
            break;
        }
        world.run_schedule(StateTransition);
    }
    *world.resource_mut::<MenuInput>() = MenuInput::default();
    world.resource_mut::<Net>().tick = tick;
    let slot = world.resource::<Net>().slot;
    let mine = f.inputs.iter().find(|(s, _)| *s == slot).map(|(_, i)| i);
    if let Some(i) = mine {
        let heard = world.resource_mut::<predict::Predict>().heard(i.seq);
        if let Some(mut h) = world.get_resource_mut::<crate::audio::Heard>() {
            h.0.extend(heard);
        }
    }
    predict::after_tick(world, mine.map_or(Vec2::ZERO, |i| to_intent(i).mv), mine.map(|i| i.seq));
    smooth::after_tick(world);
    let lobby = *world.resource::<State<AppState>>().get() == AppState::Lobby;
    if let Some(min) = world.resource::<Net>().snap_req {
        if tick >= min && lobby {
            world.resource_mut::<Net>().snap_req = None;
            let data = snapshot(world);
            send(world, &ToServer::Snapshot { tick, data });
        }
    }
    if tick.is_multiple_of(10 * TICK_HZ) {
        let buf = jitter_ms(&world.resource::<Net>().offs).unwrap_or(0.0);
        let (starved, dups) = { let mut n = world.resource_mut::<Net>(); (std::mem::take(&mut n.starved), std::mem::take(&mut n.dups)) };
        let (sum, n) = std::mem::take(&mut world.resource_mut::<predict::Predict>().miss);
        let sh = world.remove_resource::<shadow::Stats>().unwrap_or_default();
        let f = sh.frames.max(1) as f32;
        info!(
            "сеть: такт {tick}, запас {buf:.0} мс, встала {starved} кадров, повторов {dups}, промах ходьбы {:.2} пикс; тень: {} прогонов, {:.2} мс и {:.1} такта на прогон, сущностей {}, промах своего {:.2} пикс, чужие позади на {:.2} пикс",
            sum / n.max(1) as f32,
            sh.frames,
            sh.ms / f,
            sh.ticks as f32 / f,
            sh.entities,
            sh.own.0 / sh.own.1.max(1) as f32,
            sh.others.0 / sh.others.1.max(1) as f32,
        );
    }
    let every = if std::env::var_os("CHUSHPANY_DUMP").is_some() { 1 } else { 2 * TICK_HZ };
    if tick.is_multiple_of(every) {
        let hash = checksum(world);
        send(world, &ToServer::Checksum { tick, hash });
    }
}

/// Слепок для новичка: подвал и нажатия последнего такта. Без них он не знал бы, что держать, если
/// следующее нажатие опоздает (`keep_held`), и чужой присед у него пропал бы — игра разошлась бы.
fn snapshot(world: &World) -> Vec<u8> {
    let last = world.resource::<TickIn>();
    let mut w = W::default();
    w_frame(&mut w, &Frame { tick: last.tick, inputs: last.raw.clone(), ..default() });
    w.0.extend(world.resource::<LobbySim>().encode());
    w.0
}

fn open_snapshot(data: &[u8]) -> Option<(LobbySim, Vec<(u8, NetInput)>)> {
    let r = &mut R(data);
    let last = r_frame(r)?;
    Some((LobbySim::decode(r.0)?, last.inputs))
}

/// FNV-1a: отпечаток одинаков в браузере и на компьютере (`DefaultHasher` считает `usize`, а он там разный).
fn fnv(h: u64, b: &[u8]) -> u64 {
    b.iter().fold(h, |h, x| (h ^ *x as u64).wrapping_mul(0x100_0000_01b3))
}

/// Отпечаток того, что у всех должно совпадать.
fn checksum(world: &mut World) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325;
    let state = *world.resource::<State<AppState>>().get();
    h = fnv(h, format!("{state:?}").as_bytes());
    if state == AppState::Lobby {
        return fnv(h, &world.resource::<LobbySim>().encode());
    }
    for p in &world.resource::<Roster>().players {
        h = fnv(h, format!("{:?}", (p.caps, p.mess, p.is_bot)).as_bytes());
    }
    h = fnv(h, &world.resource::<GameRng>().0.clone().next_u64().to_le_bytes());
    h = fnv(h, &world.resource::<RoundClock>().elapsed.to_bits().to_le_bytes());
    let mut q = world.query_filtered::<(&Critter, &Transform), Without<crate::common::Puppet>>();
    // номер — u32: у фигур без игрока он `usize::MAX`, а в браузере usize вдвое короче
    let mut v: Vec<(u32, u32, u32)> = q.iter(world).map(|(c, t)| (c.player as u32, t.translation.x.to_bits(), t.translation.y.to_bits())).collect();
    v.sort();
    h = fnv(h, format!("{v:?}").as_bytes());
    // для разбора рассинхрона: CHUSHPANY_DUMP=1 — что вошло в отпечаток
    if std::env::var_os("CHUSHPANY_DUMP").is_some() {
        let rng = world.resource::<GameRng>().0.clone().next_u64();
        let clock = world.resource::<RoundClock>().elapsed;
        let pos: Vec<(u32, f32, f32)> = v.iter().map(|(p, x, y)| (*p, f32::from_bits(*x), f32::from_bits(*y))).collect();
        println!("CHK {} {state:?} rng={rng} clock={clock} {pos:?}", world.resource::<Net>().tick);
    }
    h
}

/// Вызывается при входе в подвал по сети: сервер пустит тех, кто ждал конца ночи.
pub fn report_in_lobby(world: &mut World) {
    let tick = world.resource::<TickIn>().tick;
    send(world, &ToServer::InLobby { tick });
}

fn poll(world: &mut World) {
    loop {
        let ev = world.non_send::<Conn>().0.as_ref().and_then(|s| s.poll());
        let Some(ev) = ev else { break };
        match ev {
            ws::WsEvent::Open => {
                let mut net = world.resource_mut::<Net>();
                net.open = true;
                net.last_rx = ws::clock_ms() as f64;
                if let Some(h) = world.resource_mut::<Net>().hello.take() {
                    send(world, &h);
                }
            }
            ws::WsEvent::Msg(b, at) => match ToClient::decode(&b) {
                Some(m) => {
                    let mut net = world.resource_mut::<Net>();
                    net.rx_at = at;
                    net.last_rx = net.last_rx.max(at as f64);
                    on_msg(world, m)
                }
                None => stop(world, Phase::Failed("Сервер прислал непонятное: обнови игру".into())),
            },
            ws::WsEvent::Closed(e) => {
                lost(world, e);
                break;
            }
        }
    }
}

fn on_msg(world: &mut World, m: ToClient) {
    match m {
        ToClient::Welcome { slot, code, seed, tick, snapshot } => {
            let mut net = world.resource_mut::<Net>();
            net.slot = slot;
            net.code = code.clone();
            net.seed = seed;
            net.tick = tick;
            net.queue.clear();
            // для проверок по сети: код подвала в вывод
            println!("LOBBY_CODE {code}");
            if snapshot {
                net.phase = Phase::Loading;
            } else {
                // по сети играют с друзьями: ботов нет, пока хозяин не добавит на доске (один сам — один бот)
                let night = crate::lobby::Night { bots: 0, ..world.resource::<LobbySettings>().night };
                begin(world, LobbySim::new(night, seed as u32), tick, vec![]);
            }
        }
        ToClient::Refused(s) => stop(world, Phase::Failed(s)),
        ToClient::Waiting(s) => world.resource_mut::<Net>().phase = Phase::Waiting(s),
        ToClient::Frame(f) => on_frame(&mut world.resource_mut::<Net>(), f),
        ToClient::SnapshotReq { min_tick } => world.resource_mut::<Net>().snap_req = Some(min_tick),
        ToClient::Snapshot { tick, data } => {
            if world.resource::<Net>().phase != Phase::Loading {
                return;
            }
            match open_snapshot(&data) {
                Some((sim, raw)) => begin(world, sim, tick, raw),
                None => stop(world, Phase::Failed("Не смог разобрать подвал от друга: у вас разные версии игры?".into())),
            }
        }
        ToClient::Pong { t } => {
            let mut net = world.resource_mut::<Net>();
            net.rtt = Some(net.rx_at.wrapping_sub(t) as f32);
        }
        ToClient::Pings(v) => world.resource_mut::<Net>().pings = v,
        ToClient::Marker { slot, at } => {
            world.write_message(markers::Marker { slot, at: IVec3::from(at).as_vec3() / 16. });
        }
        // мимо тактов: на игру голос не влияет. В тени его нет — ресурс ставит только `voice::plugin`
        ToClient::Voice { slot, seq, data } => {
            if let Some(mut v) = world.get_resource_mut::<crate::voice::Voice>() {
                v.hear(slot, seq, &data);
            }
        }
        ToClient::Fast { port, hash, token } => {
            if let Some(s) = &world.non_send::<Conn>().0 {
                s.fast(port, &hash, &token);
            }
        }
        ToClient::Desync { tick, heal } => {
            warn!("Сервер: игра разошлась с остальными на такте {tick}");
            if heal {
                // входим заново: сервер отдаст ночь с начала, пересчитаем её за секунды
                lost(world, "игра разошлась с остальными".into());
            } else {
                world.resource_mut::<Net>().desync = true;
            }
        }
    }
}

/// Связь пропала. Шла игра — стучимся обратно в свой подвал: сервер вернёт слот, а с ним и чушпана.
fn lost(world: &mut World, why: String) {
    let now = ws::clock_ms() as f64;
    let net = world.resource::<Net>();
    let msg = if net.open { format!("Связь с сервером пропала: {why}") } else { why };
    let until = net.retry.map_or(now + RECONNECT_MS, |r| r.0);
    // первая попытка почти сразу (сменилась сеть), дальше — реже
    let delay = if net.retry.is_some() { RETRY_MS } else { 500.0 };
    let again = net.again.clone().filter(|_| (net.online || net.retry.is_some()) && !net.code.is_empty() && now < until);
    let Some(mut hello) = again else { return stop(world, Phase::Failed(msg)) };
    warn!("Сеть: {msg}; стучимся обратно");
    let (url, code) = (net.url.clone(), net.code.clone());
    if let ToServer::Hello { join, .. } = &mut hello {
        *join = Some(code.clone());
    }
    stop(world, Phase::Connecting);
    let mut net = world.resource_mut::<Net>();
    net.retry = Some((until, now + delay));
    (net.url, net.code, net.again) = (url, code, Some(hello));
}

/// В подвал по сети: состояние и нажатия (`TickIn::raw`) на такте `tick`, дальше кадры сервера.
fn begin(world: &mut World, sim: LobbySim, tick: u32, raw: Vec<(u8, NetInput)>) {
    world.insert_resource(sim);
    // у вернувшегося тут номер такта до обрыва: подвал с ним доложил бы серверу «ночь кончилась»
    *world.resource_mut::<TickIn>() = TickIn { tick, raw, ..default() };
    let mut net = world.resource_mut::<Net>();
    net.retry = None;
    net.caught = Some((tick, ws::clock_ms() as f64));
    net.online = true;
    net.phase = Phase::Online;
    net.tick = tick;
    net.pc = None;
    net.offs.clear();
    net.live = false;
    net.desync = false;
    world.resource_mut::<NextState<Game>>().set(Game::None);
    world.resource_mut::<NextState<AppState>>().set(AppState::Lobby);
    world.run_schedule(StateTransition);
}

/// Закрыть соединение. Если шла игра по сети — в меню.
fn stop(world: &mut World, phase: Phase) {
    if let Phase::Failed(why) = &phase {
        warn!("Сеть: {why}");
    }
    world.non_send_mut::<Conn>().0 = None;
    let mut net = world.resource_mut::<Net>();
    let was_online = net.online;
    // стучимся обратно — на экран сети (Esc — отмена), иначе в меню
    let screen = if phase == Phase::Connecting { AppState::Net } else { AppState::Menu };
    *net = Net { phase, slot: 0, ..default() };
    if was_online {
        world.resource_mut::<Paused>().0 = false;
        world.resource_mut::<Time<Virtual>>().unpause();
        world.resource_mut::<NextState<Game>>().set(Game::None);
        world.resource_mut::<NextState<AppState>>().set(screen);
        world.run_schedule(StateTransition);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Обрыв на 3 с: кадры пришли пачкой — проматываем их сразу, и запас остаётся прежним.
    /// Обрывы один за другим — сеть такая, запас растёт.
    #[test]
    fn hole_does_not_slow_down() {
        let mut net = Net { online: true, ..default() };
        let mut tick = 0;
        // кадр k приходит в k × шаг, но не раньше `held`
        let mut run = |net: &mut Net, n: u32, held: f64| {
            for _ in 0..n {
                tick += 1;
                let now = 1000.0 + tick as f64 * STEP_MS;
                if now >= held {
                    let from = net.queue.back().map_or(net.tick, |q| q.tick) + 1;
                    net.rx_at = now as u32;
                    for t in from..=tick {
                        on_frame(net, Frame { tick: t, ..default() });
                    }
                }
                let pc = playout(net, now);
                while next_due(net, pc).is_some() {}
            }
            tick - net.tick
        };
        assert!(run(&mut net, 600, 0.0) <= 2);
        let back = 1000.0 + 780.0 * STEP_MS;
        run(&mut net, 180, back);
        assert!(run(&mut net, 5, 0.0) <= 2);
        assert!(jitter_ms(&net.offs).unwrap() < 10.0);
        // второй обрыв почти сразу
        run(&mut net, 60, back + 65.0 * STEP_MS);
        run(&mut net, 5, 0.0);
        assert!(jitter_ms(&net.offs).unwrap() > 300.0);
    }

    /// Вошедший по слепку считает то же, что старожил, хотя первое же нажатие после слепка опоздало
    /// и сервер повторил прошлое: зажатые присед и прицел он берёт из такта, которого новичок не видел.
    #[test]
    fn newcomer_keeps_in_step() {
        use rand::{Rng, SeedableRng};
        let mut rng = rand::rngs::StdRng::seed_from_u64(1);
        let [mut host, mut guest] = [0, 1].map(|slot| {
            let mut app = shadow::tests::client(AppState::Boot);
            app.init_resource::<Time>().world_mut().resource_mut::<Net>().slot = slot;
            app
        });
        begin(host.world_mut(), LobbySim::new(crate::lobby::Night { bots: 2, ..default() }, 7), 0, vec![]);
        let mut last = [NetInput::default(); 3];
        let mut off = vec![];
        for tick in 1..=1200u32 {
            let inputs = (0..3u8).map(|s| {
                let i = &mut last[s as usize];
                // сервер: нажатие опоздало — прошлое ещё раз, без `pressed`
                (i.pressed, i.duck_press) = (0, false);
                if rng.random_bool(0.6) {
                    let mut on = |p: f64, b: u8| if rng.random_bool(p) { b } else { 0 };
                    let pressed = on(0.05, BTN_ACTION) | on(0.05, BTN_ALT) | on(0.05, BTN_JUMP) | on(0.5, BTN_DUCK) | on(0.3, BTN_ADS);
                    let aim = crate::minigames::paintball::pack(Vec2::new(rng.random_range(-3.0..3.0), 0.0)).to_array().map(|v| (v * 32767.0) as i16);
                    *i = NetInput { mx: rng.random_range(-100..=100), my: rng.random_range(-100..=100), aim, pressed, seq: i.seq + 1, ..default() };
                }
                (s, *i)
            }).collect();
            let joins = if tick == 1 { (0..3).map(|slot| Joined { slot, name: "Шнырь".into(), character: slot, hat: 0 }).collect() } else { vec![] };
            let f = Frame { tick, inputs, joins, ..default() };
            run_tick(host.world_mut(), f.clone());
            if tick > 1 {
                run_tick(guest.world_mut(), f);
                if checksum(host.world_mut()) != checksum(guest.world_mut()) {
                    off.push(tick);
                }
            }
            // входит заново каждые 10 тактов
            if tick % 10 == 1 {
                let data = snapshot(host.world());
                guest.world_mut().resource_mut::<Net>().phase = Phase::Loading;
                on_msg(guest.world_mut(), ToClient::Snapshot { tick, data });
            }
        }
        let sim = host.world().resource::<LobbySim>();
        assert!(sim.people().count() == 3 && sim.players.len() == 5);
        assert!(off.is_empty(), "разошлись на {} тактах: {off:?}", off.len());
    }

    #[test]
    fn lag_from_view() {
        // нажал, видя такт 100, попало в такт 111: между ними десять
        assert_eq!(lag(111, 100), 10);
        assert_eq!(lag(261, 250), 10);
        assert_eq!((lag(101, 100), lag(100, 100)), (0, 0));
    }

    /// Нажатий на сервер — по одному на такт: экран 60 Гц с дрожью кадров — ровно по одному,
    /// 120 Гц — через кадр, 30 Гц — по два, после зависания — не больше восьми.
    #[test]
    fn inputs_once_per_tick() {
        let step = 1.0 / TICK_HZ as f32;
        let run = |dts: &[f32]| -> Vec<u32> {
            let mut acc = 0.0;
            dts.iter().map(|dt| inputs_due(&mut acc, *dt)).collect()
        };
        let jitter: Vec<f32> = (0..600).map(|k| step * if k % 2 == 0 { 0.94 } else { 1.06 }).collect();
        assert!(run(&jitter).iter().all(|n| *n == 1));
        let hz120 = run(&[step / 2.0; 600]);
        assert_eq!(hz120.iter().sum::<u32>(), 300);
        assert!(hz120.windows(2).all(|w| w[0] + w[1] == 1), "{hz120:?}");
        assert!(run(&[step * 2.0; 60]).iter().all(|n| *n == 2));
        assert_eq!(run(&[1.0]), [8]);
        // тычок между отправками: отпустил до отправки — уходит ход, после отправки — стоп
        let mut l = LocalInput { it: Intent { mv: Vec2::X * 0.4, ..default() }, ..default() };
        l.remember_motion();
        l.it = Intent { aim: Vec2::Y, digital: true, ..default() };
        assert_eq!(l.outgoing().mv, Vec2::X * 0.4);
        assert_eq!(l.outgoing().aim, Vec2::Y);
        assert!(!l.outgoing().digital);
        l.moved = None;
        assert_eq!(l.outgoing().mv, Vec2::ZERO);
    }

    #[test]
    fn gestures_are_per_slot_and_cannot_request_a_fridge() {
        let tick = TickIn { cmds: vec![(5, Cmd::Gesture { pick: 1 }), (3, Cmd::Gesture { pick: crate::emote::Gesture::Fridge as u8 })], ..default() };
        assert_eq!(tick.input(5).gesture, Some(crate::emote::Gesture::Beer));
        assert_eq!(tick.input(5).held().gesture, None);
        assert_eq!(tick.input(3).gesture, None);
        for (pick, what) in crate::emote::Gesture::WHEEL.into_iter().enumerate() {
            let tick = TickIn { cmds: vec![(1, Cmd::Gesture { pick: pick as u8 })], ..default() };
            assert_eq!(tick.input(1).gesture, Some(what));
            assert_eq!(tick.input(2).gesture, None);
        }
    }

    #[test]
    fn van_throw_is_held_and_table_clicks_fire_once() {
        let aim = Vec2::new(0.119, -0.674);
        let windup = Intent { throw_held: true, ..default() };
        assert!(windup.any() && to_intent(&to_net(&windup.held())).throw_held);
        assert!(!to_intent(&to_net(&Intent::default().after(windup))).throw_held);
        // Два кадра до отправки: колесо и кнопка успевают вместе. При сетевой задержке остаётся только курсор.
        for up in [false, true] {
            let click = Intent { action: up, duck_press: !up, aim, ..default() };
            let it = click.after(Intent { main: up, side: !up, ..default() });
            let sent = to_net(&it);
            let back = to_intent(&sent);
            assert_eq!((back.main, back.side, back.action, back.duck_press), (up, !up, up, !up));
            assert!(back.aim.distance(aim) < 0.00003 && !back.held().any());
            let mut again = [(1, NetInput { pressed: 0, duck_press: false, ..sent })];
            keep_held(&mut again, &[(1, sent)]);
            let repeated = to_intent(&again[0].1);
            assert_eq!(repeated.aim, back.aim);
            assert!(!repeated.any());
        }
    }

    #[test]
    fn input_quantize() {
        let it = Intent { mv: Vec2::new(0.6, -0.8), action: true, action_held: true, alt: false, alt_held: true, ..default() };
        let back = to_intent(&to_net(&it));
        assert!((back.mv - Vec2::new(0.6, -0.8)).length() < 0.01, "{:?}", back.mv);
        assert!(back.action && back.action_held && !back.alt && back.alt_held);
        // прыжок и присед доезжают; сервер повторил опоздавшее — присед держится, прыжок второй раз не играет
        let sent = NetInput { seq: 7, ..to_net(&Intent { jump: true, jump_held: true, duck: true, duck_press: true, digital: true, ..default() }) };
        let back = to_intent(&sent);
        assert!(back.jump && back.jump_held && back.duck && back.duck_press && back.digital && !back.action && !back.alt);
        assert!(!back.held().duck_press);
        let mut again = [(3, NetInput { pressed: 0, duck_press: false, ..sent })];
        keep_held(&mut again, &[(3, sent)]);
        let back = to_intent(&again[0].1);
        assert!(back.duck && !back.duck_press && !back.jump);
        // остальные кнопки «Стрелки» — каждая сама и вместе с прицелом
        for k in 0..6 {
            let it = Intent { reload: k == 0, main: k == 1, side: k == 3, knife: k == 4, show: k == 5, ads: k == 2, aim: Vec2::new(0.4, -0.2), ..default() };
            let sent = to_net(&it);
            let back = to_intent(&sent);
            assert_eq!((back.reload, back.main, back.side, back.knife, back.show, back.ads, back.any()), (it.reload, it.main, it.side, it.knife, it.show, it.ads, true));
            let mut again = [(3, NetInput { pressed: 0, ..sent })];
            keep_held(&mut again, &[(3, sent)]);
            let back = to_intent(&again[0].1);
            assert_eq!((back.reload, back.main, back.side, back.show, back.ads), (false, false, false, false, it.ads));
        }
        let both = to_intent(&to_net(&Intent { reload: true, main: true, ..default() }));
        assert!(both.main && !both.reload && !both.show);
        // одинаковые байты — одинаковое намерение у всех
        assert_eq!(to_intent(&to_net(&Intent { aim: Vec2::ZERO, ..back })).mv, back.mv);
        // прицел: мельче пикселя экрана 1280, кнопки не портит
        for yaw in [0.0, 1.0, 3.1, -2.0, 6.2] {
            let it = to_intent(&to_net(&Intent { mv: Vec2::new(-0.6, 0.8), look: Intent::look(yaw), alt_held: true, ..default() }));
            assert!(it.facing().unwrap().dot(Vec2::from_angle(yaw)) > 0.998 && it.alt_held && !it.action_held && it.mv == Vec2::new(-0.6, 0.8), "{yaw}");
        }
        assert_eq!(to_intent(&to_net(&Intent { mv: Vec2::X, ..default() })).facing(), None);
        for aim in [Vec2::new(0.3337, -0.7123), Vec2::new(-1.0, 1.0), Vec2::new(-0.0013, 0.0)] {
            let n = to_net(&Intent { aim, mv: Vec2::new(-0.23, 0.49), action_held: true, ..default() });
            let back = to_intent(&n);
            assert_eq!(back.mv, Vec2::new(-0.23, 0.49));
            assert!((back.aim - aim).abs().max_element() < 0.000016 && back.action_held && !back.alt_held, "{aim} → {}", back.aim);
            assert_eq!(to_net(&back), n);
        }
    }

    /// Ровная сеть → кадр играется почти сразу по приходу; 5 с рывков по 80 мс → запас вырос,
    /// а через окно (4 с) после них сдулся обратно; по одному такту на кадр экрана.
    #[test]
    fn playout_drains_after_spike() {
        let mut net = Net { online: true, live: true, ..default() };
        let frame = |tick| Frame { tick, inputs: vec![], cmds: vec![], joins: vec![], leaves: vec![] };
        let arrive = |k: u32| k as f64 * STEP_MS + 35.0 + if (600..900).contains(&k) && k % 30 < 5 { 80.0 - (k % 30) as f64 * STEP_MS } else { (k % 3) as f64 };
        let (mut next, mut delays, mut per_frame) = (1u32, vec![], vec![]);
        for i in 0..1500 {
            let now = 7.0 + i as f64 * 1000.0 / 60.0;
            while arrive(next) <= now {
                net.rx_at = arrive(next) as u32;
                on_frame(&mut net, frame(next));
                next += 1;
            }
            let pc = playout(&mut net, now);
            let mut n = 0;
            while let Some(f) = next_due(&mut net, pc) {
                delays.push((f.tick, now - arrive(f.tick)));
                n += 1;
            }
            per_frame.push(n);
        }
        let avg = |a: u32, b: u32| {
            let v: Vec<f64> = delays.iter().filter(|(t, _)| (a..b).contains(t)).map(|x| x.1).collect();
            v.iter().sum::<f64>() / v.len() as f64
        };
        assert!(avg(300, 590) < 12.0, "ровная сеть: {}", avg(300, 590));
        assert!(avg(700, 900) > 30.0, "в рывках запас должен вырасти: {}", avg(700, 900));
        assert!(avg(1250, 1450) < 12.0, "запас не сдулся: {}", avg(1250, 1450));
        let steady = per_frame[1250..1450].iter().filter(|&&n| n == 1).count();
        assert!(steady > 195, "неровно: {steady} из 200 кадров по одному такту");
    }

    #[test]
    fn own_stall_is_not_jitter() {
        let mut net = Net { online: true, live: true, ..default() };
        let frame = |tick| Frame { tick, inputs: vec![], cmds: vec![], joins: vec![], leaves: vec![] };
        let arrive = |k: u32| k as f64 * STEP_MS + 35.0 + (k % 3) as f64;
        let mut next = 1u32;
        for i in 0..700 {
            // кадр 600 длился 300 мс: всё, что пришло за это время, помечено его концом
            let now = 7.0 + i as f64 * STEP_MS + if i >= 600 { 300.0 } else { 0.0 };
            while arrive(next) <= now {
                net.rx_at = if i == 600 { now } else { arrive(next) } as u32;
                on_frame(&mut net, frame(next));
                next += 1;
            }
            let pc = playout(&mut net, now);
            while next_due(&mut net, pc).is_some() {}
        }
        let j = jitter_ms(&net.offs).unwrap();
        assert!(j < 12.0, "запас раздуло своей заминкой: {j}");
    }
}
