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
pub mod proto;
pub mod screen;
pub mod ws;

use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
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
use proto::*;

/// Шаг такта: ровно 1/60 с в наносекундах, у всех одинаково.
const DT_NS: u64 = 1_000_000_000 / TICK_HZ as u64;
/// Сколько кадров сервера держим про запас от рывков сети.
const BUFFER: usize = 3;

/// Сборка для сервера: в один подвал пускают только одинаковые, иначе игра у игроков разойдётся.
/// Коммит берём из CI (`GITHUB_SHA`): старая вкладка после выкладки — тоже другая сборка.
pub fn build_id() -> String {
    let platform = if cfg!(target_arch = "wasm32") { "браузер".to_string() } else { format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH) };
    let commit = option_env!("GITHUB_SHA").map_or("своя", |s| s.get(..7).unwrap_or(s));
    format!("{} {commit} {platform}", env!("CARGO_PKG_VERSION"))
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
    acc: f32,
    ping_t: f32,
    /// Когда пришло сообщение, которое сейчас разбираем (`ws::clock_ms`).
    rx_at: u32,
    request: Option<Request>,
    hello: Option<ToServer>,
}

impl Net {
    pub fn connect(&mut self, url: String, hello: ToServer) {
        self.phase = Phase::Connecting;
        self.request = Some(Request::Connect { url, hello });
    }
    pub fn leave(&mut self) {
        self.request = Some(Request::Leave);
    }
    pub fn busy(&self) -> bool {
        matches!(self.phase, Phase::Connecting | Phase::Waiting(_) | Phase::Loading)
    }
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
    pub cmds: Vec<(u8, Cmd)>,
    pub joins: Vec<Joined>,
    pub leaves: Vec<u8>,
}

impl TickIn {
    pub fn input(&self, slot: u8) -> Intent {
        self.inputs.iter().find(|(s, _)| *s == slot).map(|x| x.1).unwrap_or_default()
    }
}

/// Нажатия этого игрока, накопленные с прошлой отправки.
#[derive(Resource, Default)]
pub struct LocalInput {
    pub it: Intent,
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
            .insert_non_send(Conn::default())
            .init_schedule(DriveUpdate)
            .add_systems(DriveUpdate, drive_update)
            .add_systems(Update, apply_tick_inputs.in_set(GameSet::Input));
        // Update запускаем сами (см. описание модуля)
        let mut order = app.world_mut().resource_mut::<MainScheduleOrder>();
        order.labels.retain(|l| *l != Update.intern());
        order.insert_after(RunFixedMainLoop, DriveUpdate);
        screen::plugin(app);
    }
}

/// Нажатия людей из такта → `Intents` по номерам в составе матча.
fn apply_tick_inputs(tick: Res<TickIn>, roster: Res<Roster>, mut intents: ResMut<Intents>) {
    for (i, p) in roster.players.iter().enumerate() {
        if let (false, Some(s)) = (p.is_bot, p.slot) {
            intents.set(i, tick.input(s));
        }
    }
}

fn to_intent(i: &NetInput) -> Intent {
    Intent {
        mv: (Vec2::new(i.mx as f32, i.my as f32) / 100.0).clamp_length_max(1.0),
        action: i.pressed & BTN_ACTION != 0,
        action_held: i.held & BTN_ACTION != 0,
        alt: i.pressed & BTN_ALT != 0,
        alt_held: i.held & BTN_ALT != 0,
    }
}

fn to_net(it: &Intent) -> NetInput {
    let q = |v: f32| (v.clamp(-1.0, 1.0) * 100.0).round() as i8;
    let bits = |a: bool, b: bool| ((a as u8) * BTN_ACTION) | ((b as u8) * BTN_ALT);
    NetInput { mx: q(it.mv.x), my: q(it.mv.y), held: bits(it.action_held, it.alt_held), pressed: bits(it.action, it.alt) }
}

fn send(world: &World, m: &ToServer) {
    if let Some(s) = &world.non_send::<Conn>().0 {
        s.send(m.encode());
    }
}


/// Раз в кадр экрана: сеть, потом такты игры.
fn drive_update(world: &mut World) {
    if let Some(r) = world.resource_mut::<Net>().request.take() {
        match r {
            Request::Connect { url, hello } => {
                stop(world, Phase::Connecting);
                world.resource_mut::<Net>().hello = Some(hello);
                world.non_send_mut::<Conn>().0 = Some(ws::Socket::connect(&url, ToServer::Input(NetInput::default()).encode()));
            }
            Request::Leave => stop(world, Phase::Off),
        }
    }
    poll(world);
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
        let it = std::mem::take(&mut world.resource_mut::<LocalInput>().it);
        let cmds = std::mem::take(&mut world.resource_mut::<Outbox>().0);
        *world.resource_mut::<TickIn>() = TickIn { tick: 0, inputs: vec![(slot, it)], cmds: cmds.into_iter().map(|c| (slot, c)).collect(), ..default() };
        world.run_schedule(Update);
        *world.resource_mut::<MenuInput>() = MenuInput::default();
        return;
    }
    // по сети: своё — на сервер, потом сколько пришло тактов
    let it = std::mem::take(&mut world.resource_mut::<LocalInput>().it);
    send(world, &ToServer::Input(to_net(&it)));
    // зажатые кнопки держим до следующего кадра, нажатия уже ушли
    world.resource_mut::<LocalInput>().it = Intent { action: false, alt: false, ..it };
    for c in std::mem::take(&mut world.resource_mut::<Outbox>().0) {
        send(world, &ToServer::Cmd(c));
    }
    world.resource_mut::<Net>().acc += dt;
    // отстали (свёрнутая вкладка браузера живёт ~1 кадр в секунду, или догоняем после снимка) —
    // гоним всё накопленное, но не больше 10 секунд игры за кадр
    let mut budget = if world.resource::<Net>().queue.len() > 2 * BUFFER { 10 * TICK_HZ as usize } else { 3 };
    while budget > 0 {
        let mut net = world.resource_mut::<Net>();
        let q = net.queue.len();
        let step = 1.0 / TICK_HZ as f32;
        if q == 0 {
            net.acc = net.acc.min(step);
            break;
        }
        if net.acc < step && q <= BUFFER {
            break;
        }
        net.acc = (net.acc - step).max(0.0);
        let f = net.queue.pop_front().unwrap();
        budget -= 1;
        run_tick(world, f);
        if !world.resource::<Net>().online {
            break;
        }
    }
}

fn run_tick(world: &mut World, f: Frame) {
    let tick = f.tick;
    *world.resource_mut::<TickIn>() = TickIn { tick, inputs: f.inputs.iter().map(|(s, i)| (*s, to_intent(i))).collect(), cmds: f.cmds, joins: f.joins, leaves: f.leaves };
    // время игры — от номера такта: у всех одно, сколько бы кадров ни рисовал экран
    let mut t = Time::<()>::default();
    t.advance_to(Duration::from_nanos(DT_NS * tick.saturating_sub(1) as u64));
    t.advance_to(Duration::from_nanos(DT_NS * tick as u64));
    *world.resource_mut::<Time>() = t;
    world.run_schedule(Update);
    world.run_schedule(StateTransition);
    *world.resource_mut::<MenuInput>() = MenuInput::default();
    world.resource_mut::<Net>().tick = tick;
    let lobby = *world.resource::<State<AppState>>().get() == AppState::Lobby;
    if let Some(min) = world.resource::<Net>().snap_req {
        if tick >= min && lobby {
            world.resource_mut::<Net>().snap_req = None;
            let data = world.resource::<LobbySim>().encode();
            send(world, &ToServer::Snapshot { tick, data });
        }
    }
    if tick.is_multiple_of(2 * TICK_HZ) {
        let hash = checksum(world);
        send(world, &ToServer::Checksum { tick, hash });
    }
}

/// Отпечаток того, что у всех должно совпадать.
fn checksum(world: &mut World) -> u64 {
    let mut h = DefaultHasher::new();
    let state = *world.resource::<State<AppState>>().get();
    format!("{state:?}").hash(&mut h);
    if state == AppState::Lobby {
        world.resource::<LobbySim>().encode().hash(&mut h);
        return h.finish();
    }
    for p in &world.resource::<Roster>().players {
        (p.caps, p.mess, p.is_bot).hash(&mut h);
    }
    world.resource::<GameRng>().0.clone().next_u64().hash(&mut h);
    world.resource::<RoundClock>().elapsed.to_bits().hash(&mut h);
    let mut q = world.query::<(&Critter, &Transform)>();
    let mut v: Vec<(usize, u32, u32)> = q.iter(world).map(|(c, t)| (c.player, t.translation.x.to_bits(), t.translation.y.to_bits())).collect();
    v.sort();
    v.hash(&mut h);
    h.finish()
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
                world.resource_mut::<Net>().open = true;
                if let Some(h) = world.resource_mut::<Net>().hello.take() {
                    send(world, &h);
                }
            }
            ws::WsEvent::Msg(b, at) => match ToClient::decode(&b) {
                Some(m) => {
                    world.resource_mut::<Net>().rx_at = at;
                    on_msg(world, m)
                }
                None => stop(world, Phase::Failed("Сервер прислал непонятное: обнови игру".into())),
            },
            ws::WsEvent::Closed(e) => {
                let msg = if world.resource::<Net>().open { format!("Связь с сервером пропала: {e}") } else { e };
                stop(world, Phase::Failed(msg));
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
                begin(world, LobbySim::new(night), tick);
            }
        }
        ToClient::Refused(s) => stop(world, Phase::Failed(s)),
        ToClient::Waiting(s) => world.resource_mut::<Net>().phase = Phase::Waiting(s),
        ToClient::Frame(f) => {
            let mut net = world.resource_mut::<Net>();
            if net.online {
                net.queue.push_back(f);
            }
        }
        ToClient::SnapshotReq { min_tick } => world.resource_mut::<Net>().snap_req = Some(min_tick),
        ToClient::Snapshot { tick, data } => {
            if world.resource::<Net>().phase != Phase::Loading {
                return;
            }
            match LobbySim::decode(&data) {
                Some(sim) => begin(world, sim, tick),
                None => stop(world, Phase::Failed("Не смог разобрать подвал от друга: у вас разные версии игры?".into())),
            }
        }
        ToClient::Pong { t } => {
            let mut net = world.resource_mut::<Net>();
            net.rtt = Some(net.rx_at.wrapping_sub(t) as f32);
        }
        ToClient::Pings(v) => world.resource_mut::<Net>().pings = v,
        ToClient::Desync { tick } => {
            warn!("Сервер: игра у игроков разошлась на такте {tick}");
            world.resource_mut::<Net>().desync = true;
        }
    }
}

/// В подвал по сети: состояние на такте `tick`, дальше кадры сервера.
fn begin(world: &mut World, sim: LobbySim, tick: u32) {
    world.insert_resource(sim);
    let mut net = world.resource_mut::<Net>();
    net.online = true;
    net.phase = Phase::Online;
    net.tick = tick;
    net.acc = 0.0;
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
    *net = Net { phase, slot: 0, ..default() };
    if was_online {
        world.resource_mut::<Paused>().0 = false;
        world.resource_mut::<Time<Virtual>>().unpause();
        world.resource_mut::<NextState<Game>>().set(Game::None);
        world.resource_mut::<NextState<AppState>>().set(AppState::Menu);
        world.run_schedule(StateTransition);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_quantize() {
        let it = Intent { mv: Vec2::new(0.6, -0.8), action: true, action_held: true, alt: false, alt_held: true };
        let back = to_intent(&to_net(&it));
        assert!((back.mv - Vec2::new(0.6, -0.8)).length() < 0.01, "{:?}", back.mv);
        assert!(back.action && back.action_held && !back.alt && back.alt_held);
        // одинаковые байты — одинаковое намерение у всех
        assert_eq!(to_intent(&to_net(&back)).mv, back.mv);
    }
}
