//! Подвал — лобби-локация. Пока все собираются: мяч и ворота из ящиков, толкотня, матрас-батут,
//! зеркало (шапки и зверьки), холодильник с «Бодрячком», выключатель света, доска объявлений
//! с настройками ночи. Ночь начинается, когда все встанут у двери во двор.
//!
//! Всё состояние подвала — ресурс `LobbySim`, шаг `LobbySim::step` — чистая функция от нажатий:
//! у всех игроков по сети подвал считается одинаково, новичку его отдают снимком (`encode`).
use bevy::prelude::*;

use crate::art::{Art, CHARACTERS, HATS};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::{AppState, Config, LobbySettings, StartMatch, StateTimer, plural};
use crate::net::proto::{Cmd, Joined, MAX_PLAYERS, R, W};
use crate::net::{Net, Outbox, TickIn};
use crate::palette;
use crate::settings::{Bind, Settings};
use crate::ui::*;

const SPEED: f32 = 72.0;
const AREA_MIN: Vec2 = Vec2::new(-148.0, -84.0);
const AREA_MAX: Vec2 = Vec2::new(148.0, 40.0);
/// Куда встают пришедшие: у лестницы справа.
const SPAWN: Vec2 = Vec2::new(116.0, 6.0);
/// Зона у двери во двор.
const DOOR_MIN: Vec2 = Vec2::new(100.0, 24.0);
const DOOR_MAX: Vec2 = Vec2::new(138.0, 40.0);
const BOARD: Vec2 = Vec2::new(-122.0, 40.0);
const MIRROR: Vec2 = Vec2::new(-80.0, 40.0);
const FRIDGE: Vec2 = Vec2::new(-38.0, 40.0);
const SWITCH: Vec2 = Vec2::new(86.0, 40.0);
const MATTRESS_MIN: Vec2 = Vec2::new(-148.0, -84.0);
const MATTRESS_MAX: Vec2 = Vec2::new(-104.0, -62.0);
/// Ворота на левой и правой стене: по y от и до.
const GOAL: (f32, f32) = (-34.0, 2.0);
const BALL_START: Vec2 = Vec2::new(0.0, -16.0);
/// Радиус «рядом с предметом».
const NEAR: f32 = 16.0;
const COUNTDOWN: f32 = 3.0;

// ================================================================= состояние

/// Настройки ночи с доски объявлений.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Night {
    pub bots: u8,
    /// 0 сонные, 1 бодрые, 2 злые.
    pub difficulty: u8,
    pub rounds: u8,
    pub repeats: u8,
}

impl Default for Night {
    fn default() -> Self {
        // темп ночи (docs/TEMPO.html): 6 испытаний по 2 раунда — ~13 минут
        Night { bots: 5, difficulty: 1, rounds: 6, repeats: 2 }
    }
}

/// Ботов не больше, чем мест в подвале без хозяина.
pub const MAX_BOTS: u8 = (MAX_PLAYERS - 1) as u8;

impl Night {
    /// Ботов на самом деле: всего игроков от 2 до `MAX_PLAYERS`.
    pub fn bots_for(&self, humans: usize) -> usize {
        (self.bots as usize).clamp(2usize.saturating_sub(humans), MAX_PLAYERS.saturating_sub(humans))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LPlayer {
    pub slot: u8,
    pub name: String,
    pub character: u8,
    pub hat: u8,
    pub pos: Vec2,
    /// Отлёт от толчка.
    pub vel: Vec2,
    pub face_left: bool,
    pub stun: f32,
    /// Прыжок на матрасе: сколько ещё в воздухе (с).
    pub hop: f32,
    pub hop_len: f32,
    pub boost: f32,
    /// Перезарядка действия.
    pub cd: f32,
    /// Последнее движение (для анимации у всех одинаково).
    pub moving: bool,
}

#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct LobbySim {
    pub players: Vec<LPlayer>,
    pub ball: Vec2,
    pub ball_v: Vec2,
    /// Голы: [в левые ворота, в правые].
    pub score: [u8; 2],
    pub dark: bool,
    pub night: Night,
    /// Сколько осталось до выхода, пока все у двери.
    pub door_t: f32,
    /// Отсчёт прошёл: хозяин отправляет старт.
    pub go: bool,
}

/// Что случилось за шаг: звуки и частицы. У всех одинаково, но в снимок не входит.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fx {
    Kick(Vec2),
    Goal(usize),
    Push(Vec2),
    Boing(Vec2),
    Can(Vec2),
    Switch,
    Mirror(Vec2),
    Beep,
}

impl LobbySim {
    pub fn new(night: Night) -> Self {
        LobbySim { ball: BALL_START, night, door_t: COUNTDOWN, ..default() }
    }

    pub fn host(&self) -> Option<u8> {
        self.players.first().map(|p| p.slot)
    }

    pub fn player(&self, slot: u8) -> Option<&LPlayer> {
        self.players.iter().find(|p| p.slot == slot)
    }

    pub fn join(&mut self, j: &Joined) {
        if self.player(j.slot).is_some() {
            return;
        }
        let k = self.players.len() as f32;
        self.players.push(LPlayer {
            slot: j.slot,
            name: crate::net::proto::clean_name(&j.name),
            character: j.character.min(CHARACTERS.len() as u8 - 1),
            hat: j.hat.min(HATS.len() as u8 - 1),
            pos: SPAWN + Vec2::new(-(k % 4.0) * 10.0, -(k / 4.0).floor() * 12.0),
            face_left: true,
            ..default()
        });
        self.door_t = COUNTDOWN;
    }

    pub fn leave(&mut self, slot: u8) {
        self.players.retain(|p| p.slot != slot);
    }

    /// После ночи все снова у лестницы.
    pub fn regroup(&mut self) {
        for (k, p) in self.players.iter_mut().enumerate() {
            let k = k as f32;
            p.pos = SPAWN + Vec2::new(-(k % 4.0) * 10.0, -(k / 4.0).floor() * 12.0);
            p.vel = Vec2::ZERO;
            p.stun = 0.0;
            p.hop = 0.0;
            p.boost = 0.0;
        }
        self.ball = BALL_START;
        self.ball_v = Vec2::ZERO;
        self.door_t = COUNTDOWN;
        self.go = false;
    }

    pub fn at_door(p: &LPlayer) -> bool {
        p.pos.cmpge(DOOR_MIN).all() && p.pos.cmple(DOOR_MAX).all()
    }

    pub fn on_mattress(p: &LPlayer) -> bool {
        p.pos.cmpge(MATTRESS_MIN).all() && p.pos.cmple(MATTRESS_MAX).all()
    }

    /// Высота прыжка в пикселях.
    pub fn hop_height(p: &LPlayer) -> f32 {
        if p.hop <= 0.0 || p.hop_len <= 0.0 {
            return 0.0;
        }
        let k = 1.0 - p.hop / p.hop_len;
        let top = if p.hop_len > 0.6 { 22.0 } else { 5.0 };
        4.0 * top * k * (1.0 - k)
    }

    /// Один такт подвала. `input(slot)` — намерения игрока.
    pub fn step(&mut self, input: impl Fn(u8) -> Intent, dt: f32) -> Vec<Fx> {
        let mut fx = vec![];
        let n = self.players.len();
        for i in 0..n {
            let it = input(self.players[i].slot);
            let p = &mut self.players[i];
            p.stun = (p.stun - dt).max(0.0);
            p.hop = (p.hop - dt).max(0.0);
            p.boost = (p.boost - dt).max(0.0);
            p.cd = (p.cd - dt).max(0.0);
            let mv = if p.stun > 0.0 { Vec2::ZERO } else { it.mv.clamp_length_max(1.0) };
            let speed = SPEED * if p.boost > 0.0 { 1.6 } else { 1.0 };
            p.pos += (mv * speed + p.vel) * dt;
            p.vel *= (1.0 - 7.0 * dt).max(0.0);
            p.moving = mv.length_squared() > 0.01;
            if mv.x.abs() > 0.1 {
                p.face_left = mv.x < 0.0;
            }
            p.pos = p.pos.clamp(AREA_MIN, AREA_MAX);
            // матрас подкидывает сам
            if Self::on_mattress(p) && p.hop <= 0.0 {
                p.hop = 0.45;
                p.hop_len = 0.45;
            }
            let ready = p.stun <= 0.0 && p.cd <= 0.0;
            if it.alt && ready && p.pos.distance(MIRROR) < NEAR {
                p.character = (p.character + 1) % CHARACTERS.len() as u8;
                p.cd = 0.25;
                fx.push(Fx::Mirror(p.pos));
            }
            if !(it.action && ready) {
                continue;
            }
            let pos = p.pos;
            if pos.distance(MIRROR) < NEAR {
                p.hat = (p.hat + 1) % HATS.len() as u8;
                p.cd = 0.25;
                fx.push(Fx::Mirror(pos));
            } else if pos.distance(FRIDGE) < NEAR {
                p.boost = 6.0;
                p.cd = 0.5;
                fx.push(Fx::Can(pos));
            } else if pos.distance(SWITCH) < NEAR {
                self.dark = !self.dark;
                self.players[i].cd = 0.4;
                fx.push(Fx::Switch);
            } else if pos.distance(BOARD) < NEAR {
                // доска открывается у самого игрока (настройки ночи)
            } else if Self::on_mattress(p) {
                p.hop = 1.1;
                p.hop_len = 1.1;
                p.cd = 1.1;
                fx.push(Fx::Boing(pos));
            } else if pos.distance(self.ball) < 14.0 {
                let face = if p.face_left { Vec2::NEG_X } else { Vec2::X };
                let dir = (self.ball - pos).try_normalize().unwrap_or(face);
                self.ball_v = dir * 190.0 + mv * 40.0;
                self.players[i].cd = 0.3;
                fx.push(Fx::Kick(self.ball));
            } else {
                // толкнуть всех рядом (кто не в прыжке)
                p.cd = 0.6;
                let mut hit = false;
                for j in 0..n {
                    let o = &mut self.players[j];
                    if j == i || o.hop > 0.3 {
                        continue;
                    }
                    let d = o.pos - pos;
                    if d.length() < 18.0 {
                        o.vel += d.try_normalize().unwrap_or(Vec2::X) * 150.0;
                        o.stun = o.stun.max(0.8);
                        hit = true;
                    }
                }
                if hit {
                    fx.push(Fx::Push(pos));
                }
            }
        }
        // толкотня: зверьки не проходят друг сквозь друга
        let mut circles: Vec<(Vec2, f32)> = self.players.iter().map(|p| (p.pos, 5.0)).collect();
        separate(&mut circles);
        for (p, c) in self.players.iter_mut().zip(circles) {
            p.pos = c.0.clamp(AREA_MIN, AREA_MAX);
        }
        self.step_ball(dt, &mut fx);
        // дверь: все стоят — отсчёт, кто-то отошёл — заново
        let all = !self.players.is_empty() && self.players.iter().all(Self::at_door);
        if self.go {
        } else if all {
            let before = self.door_t.ceil();
            self.door_t -= dt;
            if self.door_t <= 0.0 {
                self.go = true;
            } else if self.door_t.ceil() < before {
                fx.push(Fx::Beep);
            }
        } else {
            self.door_t = COUNTDOWN;
        }
        fx
    }

    fn step_ball(&mut self, dt: f32, fx: &mut Vec<Fx>) {
        // ведение: зверёк, налетевший на мяч, толкает его
        for p in &self.players {
            if p.hop > 0.3 {
                continue;
            }
            let d = self.ball - p.pos;
            let len = d.length();
            if len < 8.0 {
                let dir = d.try_normalize().unwrap_or(if p.face_left { Vec2::NEG_X } else { Vec2::X });
                self.ball = p.pos + dir * 8.0;
                if self.ball_v.dot(dir) < 60.0 {
                    self.ball_v += dir * 60.0;
                }
            }
        }
        self.ball += self.ball_v * dt;
        self.ball_v *= (1.0 - 1.6 * dt).max(0.0);
        let (lo, hi) = (AREA_MIN + Vec2::splat(2.0), AREA_MAX + Vec2::new(-2.0, 4.0));
        let in_goal = self.ball.y > GOAL.0 && self.ball.y < GOAL.1;
        if self.ball.x < lo.x || self.ball.x > hi.x {
            if in_goal {
                let side = if self.ball.x < lo.x { 0 } else { 1 };
                self.score[side] = self.score[side].saturating_add(1);
                fx.push(Fx::Goal(side));
                self.ball = BALL_START;
                self.ball_v = Vec2::ZERO;
                return;
            }
            self.ball.x = self.ball.x.clamp(lo.x, hi.x);
            self.ball_v.x = -self.ball_v.x * 0.7;
        }
        if self.ball.y < lo.y || self.ball.y > hi.y {
            self.ball.y = self.ball.y.clamp(lo.y, hi.y);
            self.ball_v.y = -self.ball_v.y * 0.7;
        }
    }

    // ------------------------------------------------------------ снимок для новичка

    pub fn encode(&self) -> Vec<u8> {
        let mut w = W::default();
        w.u8(self.players.len() as u8);
        for p in &self.players {
            w.u8(p.slot).str(&p.name).u8(p.character).u8(p.hat);
            w.f32(p.pos.x).f32(p.pos.y).f32(p.vel.x).f32(p.vel.y).bool(p.face_left);
            w.f32(p.stun).f32(p.hop).f32(p.hop_len).f32(p.boost).f32(p.cd).bool(p.moving);
        }
        w.f32(self.ball.x).f32(self.ball.y).f32(self.ball_v.x).f32(self.ball_v.y);
        w.u8(self.score[0]).u8(self.score[1]).bool(self.dark);
        let n = self.night;
        w.u8(n.bots).u8(n.difficulty).u8(n.rounds).u8(n.repeats);
        w.f32(self.door_t).bool(self.go);
        w.0
    }

    pub fn decode(b: &[u8]) -> Option<Self> {
        let r = &mut R(b);
        let mut s = LobbySim::default();
        for _ in 0..r.u8()? {
            s.players.push(LPlayer {
                slot: r.u8()?,
                name: r.str()?,
                character: r.u8()?.min(CHARACTERS.len() as u8 - 1),
                hat: r.u8()?.min(HATS.len() as u8 - 1),
                pos: Vec2::new(r.f32()?, r.f32()?),
                vel: Vec2::new(r.f32()?, r.f32()?),
                face_left: r.bool()?,
                stun: r.f32()?,
                hop: r.f32()?,
                hop_len: r.f32()?,
                boost: r.f32()?,
                cd: r.f32()?,
                moving: r.bool()?,
            });
        }
        s.ball = Vec2::new(r.f32()?, r.f32()?);
        s.ball_v = Vec2::new(r.f32()?, r.f32()?);
        s.score = [r.u8()?, r.u8()?];
        s.dark = r.bool()?;
        s.night = Night { bots: r.u8()?, difficulty: r.u8()?, rounds: r.u8()?, repeats: r.u8()? };
        s.door_t = r.f32()?;
        s.go = r.bool()?;
        r.0.is_empty().then_some(s)
    }
}

// ================================================================= системы

#[derive(Resource, Default, Clone)]
pub struct LobbyFx(pub Vec<Fx>);

/// Окно доски объявлений (у каждого своё).
#[derive(Resource, Default, Clone)]
pub struct BoardUi {
    pub open: bool,
    /// Хозяин правит копию, чтобы быстрые нажатия не терялись, пока команда идёт по сети.
    draft: Night,
}

/// Короткая надпись «Шнырь пришёл» в углу.
#[derive(Resource, Default, Clone)]
struct Toast(String, f32);

pub struct LobbyPlugin;

impl Plugin for LobbyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LobbyFx>()
            .init_resource::<BoardUi>()
            .init_resource::<Toast>()
            .add_systems(OnEnter(AppState::Lobby), enter)
            .add_systems(OnExit(AppState::Lobby), |mut b: ResMut<BoardUi>| b.open = false)
            // после ночи все снова у лестницы (у всех в один такт)
            .add_systems(OnExit(AppState::Podium), |sim: Option<ResMut<LobbySim>>| {
                if let Some(mut s) = sim {
                    s.regroup();
                }
            })
            // приходы и уходы — в любом состоянии: во время ночи ушедшего заменяет бот
            .add_systems(Update, roster_events.in_set(GameSet::Input).run_if(resource_exists::<LobbySim>))
            .add_systems(Update, step.in_set(GameSet::Logic).run_if(in_state(AppState::Lobby)))
            .add_systems(Update, (visuals, hud, copy_link, board).chain().in_set(GameSet::Visual).run_if(in_state(AppState::Lobby)));
    }
}

/// Приходы и уходы из кадра.
fn roster_events(
    tick: Res<TickIn>,
    cfg: Res<crate::flow::Config>,
    mut sim: ResMut<LobbySim>,
    mut roster: ResMut<Roster>,
    state: Res<State<AppState>>,
    mut toast: ResMut<Toast>,
    mut sfx: MessageWriter<Sfx>,
) {
    // сначала уходы: вернувшийся после обрыва уходит и приходит в одном кадре с тем же слотом
    for &s in &tick.leaves {
        let name = sim.player(s).map(|p| p.name.clone()).unwrap_or_default();
        sim.leave(s);
        toast.0 = format!("{name} ушёл");
        toast.1 = 4.0;
        if *state.get() != AppState::Lobby {
            // ночь идёт: вместо ушедшего играет бот
            for p in roster.players.iter_mut().filter(|p| p.slot == Some(s)) {
                p.is_bot = true;
                p.name = format!("{name} (бот)");
                toast.0 = format!("{name} ушёл, за него бот");
            }
        }
    }
    for j in &tick.joins {
        sim.join(j);
        let name = crate::net::proto::clean_name(&j.name);
        toast.0 = format!("{name} спустился в подвал");
        toast.1 = 4.0;
        sfx.write(Sfx::Coin);
        if *state.get() == AppState::Lobby {
            continue;
        }
        // ночь идёт. Вернулся тот, за кого играл бот, — чушпан снова его, с крышечками.
        // Новенький выйдет со следующего испытания (`flow::admit_late`).
        match roster.players.iter_mut().find(|p| p.slot == Some(j.slot)) {
            Some(p) => {
                p.is_bot = cfg.autoplay && !cfg.monkey;
                p.name = name.clone();
                toast.0 = format!("{name} вернулся");
            }
            None => toast.0 = format!("{name} спустился, сыграет со следующего испытания"),
        }
    }
}

/// Одиночная игра: подвал с одним собой.
pub fn solo(lobby: &LobbySettings, s: &Settings) -> LobbySim {
    let mut sim = LobbySim::new(lobby.night);
    let name = if s.name.trim().is_empty() { CHARACTERS[lobby.character].name.to_string() } else { s.name.clone() };
    sim.join(&Joined { slot: 0, name, character: lobby.character as u8, hat: lobby.hat as u8 });
    sim
}

fn enter(mut commands: Commands, net: Res<Net>, cfg: Res<Config>) {
    if net.online {
        // сервер ждёт «все в подвале», чтобы пустить тех, кто пришёл во время ночи
        commands.queue(|w: &mut World| crate::net::report_in_lobby(w));
    }
    spawn_scene(&mut commands);
    if cfg.autoplay {
        commands.spawn((StateTimer(0.3), DespawnOnExit(AppState::Lobby)));
    }
}

#[allow(clippy::too_many_arguments)]
fn step(
    tick: Res<TickIn>,
    time: Res<Time>,
    mut sim: ResMut<LobbySim>,
    mut fx: ResMut<LobbyFx>,
    net: Res<Net>,
    cfg: Res<Config>,
    timer: Query<&StateTimer>,
    mut out: ResMut<Outbox>,
    mut sent: Local<bool>,
    mut start: StartMatch,
) {
    let inputs = &tick.inputs;
    fx.0 = sim.step(|slot| inputs.iter().find(|(s, _)| *s == slot).map(|x| x.1).unwrap_or_default(), time.delta_secs());
    for (_, c) in &tick.cmds {
        match *c {
            Cmd::Night { bots, difficulty, rounds, repeats } => {
                sim.night = Night { bots: bots.min(MAX_BOTS), difficulty: difficulty.min(2), rounds: rounds.clamp(1, 20), repeats: repeats.clamp(1, 9) };
            }
            // сервер пропускает старт только от хозяина
            Cmd::Start => {
                *sent = false;
                let humans: Vec<crate::flow::Human> = sim
                    .players
                    .iter()
                    .map(|p| crate::flow::Human { slot: p.slot, name: p.name.clone(), character: p.character as usize, hat: p.hat as usize })
                    .collect();
                let night = sim.night;
                start.start(&humans, &night, net.slot, net.online.then(|| net.seed ^ (tick.tick as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)));
                return;
            }
            _ => {}
        }
    }
    // хозяин: отсчёт у двери прошёл — стартуем (один раз)
    let host = sim.host() == Some(net.slot);
    let auto = cfg.autoplay && timer.iter().any(|t| t.0 <= 0.0) && sim.players.len() >= cfg.net_players.max(1);
    if !sim.go && !auto {
        *sent = false;
    } else if host && !*sent {
        *sent = true;
        out.0.push(Cmd::Start);
    }
}

// ================================================================= картинка

#[derive(Component, Clone)]
struct Avatar {
    slot: u8,
    look: (u8, u8),
    color: usize,
}
#[derive(Component, Clone)]
struct Glow(u8);
#[derive(Component, Clone)]
struct NameTag(u8);
#[derive(Component, Clone)]
struct BallSprite;
#[derive(Component, Clone)]
struct Dark;
#[derive(Component, Clone)]
struct LampLight;

/// Прямоугольник в мировых координатах (центр).
fn r(commands: &mut Commands, x: f32, y: f32, w: f32, h: f32, color: Color, z: f32) {
    commands.spawn((Sprite::from_color(color, Vec2::new(w, h)), Transform::from_xyz(x, y, z), DespawnOnExit(AppState::Lobby)));
}

fn spawn_scene(commands: &mut Commands) {
    let concrete = Color::srgb(0.27, 0.24, 0.28);
    let wall = Color::srgb(0.20, 0.17, 0.22);
    // пол плиткой: шахматка двух серых
    r(commands, 0.0, -20.0, 320.0, 140.0, concrete, 0.0);
    for gx in 0..20 {
        for gy in 0..9 {
            if (gx + gy) % 2 == 0 {
                r(commands, -152.0 + gx as f32 * 16.0, -82.0 + gy as f32 * 16.0, 16.0, 16.0, Color::srgb(0.25, 0.22, 0.26), 0.01);
            }
        }
    }
    // задняя стена, плинтус, трубы
    r(commands, 0.0, 69.0, 320.0, 42.0, wall, 0.1);
    r(commands, 0.0, 48.0, 320.0, 2.0, palette::INK, 0.12);
    r(commands, 0.0, 82.0, 320.0, 4.0, palette::RUST, 0.2);
    r(commands, 0.0, 76.0, 320.0, 3.0, palette::STEEL_BLUE, 0.2);
    for x in [-140.0, -60.0, 30.0, 140.0] {
        r(commands, x, 79.0, 4.0, 10.0, palette::INK, 0.21);
    }
    // ворота из ящиков у боковых стен
    for side in [-1.0f32, 1.0] {
        let x = side * 156.0;
        r(commands, x, (GOAL.0 + GOAL.1) / 2.0, 8.0, GOAL.1 - GOAL.0, Color::srgb(0.15, 0.13, 0.17), 0.3);
        for y in [GOAL.0 - 3.0, GOAL.1 + 3.0] {
            r(commands, x - side * 2.0, y, 12.0, 6.0, palette::RUST, 0.31);
            r(commands, x - side * 2.0, y - 1.0, 12.0, 1.0, Color::srgb(0.48, 0.23, 0.19), 0.32);
        }
        // сетка: точки через одну
        let mut y = GOAL.0;
        while y < GOAL.1 {
            r(commands, x - side * 3.0, y, 1.0, 1.0, palette::CURB, 0.33);
            y += 3.0;
        }
    }
    // доска объявлений
    r(commands, BOARD.x, 66.0, 34.0, 24.0, Color::srgb(0.62, 0.45, 0.30), 0.4);
    for (dx, dy, c) in [(-8.0, 3.0, palette::CREAM), (6.0, 5.0, palette::LAMP), (-2.0, -5.0, palette::CREAM), (9.0, -4.0, palette::SKY_BLUE)] {
        r(commands, BOARD.x + dx, 66.0 + dy, 10.0, 8.0, c, 0.41);
    }
    // зеркало в рамке
    r(commands, MIRROR.x, 66.0, 20.0, 30.0, palette::INK, 0.4);
    r(commands, MIRROR.x, 66.0, 16.0, 26.0, Color::srgb(0.55, 0.72, 0.80), 0.41);
    r(commands, MIRROR.x - 4.0, 70.0, 2.0, 12.0, Color::srgb(0.80, 0.90, 0.95), 0.42);
    // холодильник «ЗИЛ»
    r(commands, FRIDGE.x, 62.0, 22.0, 38.0, palette::INK, 0.4);
    r(commands, FRIDGE.x, 62.0, 20.0, 36.0, palette::CREAM, 0.41);
    r(commands, FRIDGE.x, 70.0, 20.0, 1.0, palette::CURB, 0.42);
    r(commands, FRIDGE.x + 7.0, 64.0, 2.0, 8.0, palette::CURB, 0.42);
    r(commands, FRIDGE.x - 5.0, 77.0, 6.0, 2.0, palette::RED, 0.42);
    // лампочка на проводе
    r(commands, 20.0, 82.0, 1.0, 14.0, palette::INK, 0.4);
    r(commands, 20.0, 73.0, 5.0, 5.0, palette::LAMP, 0.41);
    commands.spawn((Sprite::from_color(Color::srgba(1.0, 0.85, 0.4, 0.06), Vec2::new(150.0, 120.0)), Transform::from_xyz(20.0, 10.0, 0.05), LampLight, DespawnOnExit(AppState::Lobby)));
    // дверь во двор, табличка и коврик-зона
    r(commands, 119.0, 64.0, 30.0, 32.0, palette::INK, 0.4);
    r(commands, 119.0, 63.0, 26.0, 30.0, Color::srgb(0.36, 0.25, 0.20), 0.41);
    r(commands, 128.0, 62.0, 2.0, 3.0, palette::LAMP, 0.42);
    r(commands, 119.0, 84.0, 18.0, 5.0, palette::BIN_GREEN, 0.42);
    r(commands, 119.0, 32.0, DOOR_MAX.x - DOOR_MIN.x, DOOR_MAX.y - DOOR_MIN.y, Color::srgb(0.42, 0.30, 0.22), 0.02);
    r(commands, 119.0, 32.0, DOOR_MAX.x - DOOR_MIN.x - 4.0, DOOR_MAX.y - DOOR_MIN.y - 4.0, Color::srgb(0.50, 0.36, 0.26), 0.03);
    // выключатель
    r(commands, SWITCH.x, 62.0, 5.0, 7.0, palette::CREAM, 0.4);
    r(commands, SWITCH.x, 63.0, 1.0, 3.0, palette::INK, 0.41);
    // матрас-батут в полоску
    let (mc, ms) = ((MATTRESS_MIN + MATTRESS_MAX) / 2.0, MATTRESS_MAX - MATTRESS_MIN);
    r(commands, mc.x, mc.y, ms.x + 2.0, ms.y + 2.0, palette::INK, 0.04);
    r(commands, mc.x, mc.y, ms.x, ms.y, palette::CREAM, 0.05);
    let mut x = MATTRESS_MIN.x + 2.0;
    while x < MATTRESS_MAX.x {
        r(commands, x, mc.y, 3.0, ms.y, palette::STEEL_BLUE, 0.06);
        x += 7.0;
    }
    // разметка поля мелом
    r(commands, 0.0, -16.0, 1.0, 100.0, Color::srgba(1.0, 1.0, 1.0, 0.15), 0.07);
    // темнота при выключенном свете
    commands.spawn((Sprite::from_color(Color::srgba(0.02, 0.01, 0.05, 0.86), Vec2::new(340.0, 200.0)), Transform::from_xyz(0.0, 0.0, 30.0), Visibility::Hidden, Dark, DespawnOnExit(AppState::Lobby)));
}

#[allow(clippy::too_many_arguments)]
fn visuals(
    mut commands: Commands,
    art: Res<Art>,
    sim: Res<LobbySim>,
    net: Res<Net>,
    mut fx: ResMut<LobbyFx>,
    mut rng: ResMut<FxRng>,
    images: Res<LobbyArt>,
    mut avatars: Query<(Entity, &Avatar, &mut Transform, &mut Critter), Without<Glow>>,
    mut glows: Query<(Entity, &Glow, &mut Transform, &mut Visibility), (Without<Avatar>, Without<BallSprite>)>,
    mut ball: Query<&mut Transform, (With<BallSprite>, Without<Avatar>, Without<Glow>)>,
    mut dark: Query<&mut Visibility, (With<Dark>, Without<Glow>)>,
    mut lamp: Query<&mut Visibility, (With<LampLight>, Without<Dark>, Without<Glow>)>,
    mut sfx: MessageWriter<Sfx>,
) {
    let scope = DespawnOnExit(AppState::Lobby);
    // зверьки: новые — создать, переодевшиеся — пересоздать, ушедшие — убрать
    for (e, a, _, _) in &avatars {
        let idx = sim.players.iter().position(|p| p.slot == a.slot);
        let same = idx.map(|i| (sim.players[i].character, sim.players[i].hat) == a.look && i == a.color).unwrap_or(false);
        if !same {
            commands.entity(e).despawn();
            for (g, gl, _, _) in &glows {
                if gl.0 == a.slot {
                    commands.entity(g).despawn();
                }
            }
        }
    }
    for (i, p) in sim.players.iter().enumerate() {
        let exists = avatars.iter().any(|(_, a, _, _)| a.slot == p.slot && a.look == (p.character, p.hat) && a.color == i);
        if exists {
            continue;
        }
        let col = palette::player_color(i);
        // номер игрока вне состава матча: на зверька в подвале не действуют подлянки
        let e = spawn_critter_look(&mut commands, &art, p.character as usize, p.hat as usize, 0, Some((usize::MAX - 1, col)), p.pos);
        commands.entity(e).insert((Avatar { slot: p.slot, look: (p.character, p.hat), color: i }, scope.clone()));
        if p.slot == net.slot {
            commands.entity(e).insert(YouMarker);
        }
        commands.spawn((Glow(p.slot), Sprite { image: art.ring.clone(), color: col, ..default() }, Transform::from_xyz(p.pos.x, p.pos.y, 31.0), Visibility::Hidden, scope.clone()));
    }
    for (_, a, mut tf, mut c) in &mut avatars {
        let Some(p) = sim.player(a.slot) else { continue };
        let h = LobbySim::hop_height(p);
        tf.translation.x = p.pos.x.round();
        tf.translation.y = (p.pos.y + h).round();
        c.facing_left = p.face_left;
        c.anim = if p.stun > 0.0 {
            Anim::Fail
        } else if h > 6.0 {
            Anim::Win
        } else if p.moving {
            Anim::Run
        } else {
            Anim::Idle
        };
    }
    for (_, g, mut tf, mut vis) in &mut glows {
        let Some(p) = sim.player(g.0) else { continue };
        tf.translation.x = p.pos.x.round();
        tf.translation.y = p.pos.y.round();
        *vis = if sim.dark { Visibility::Visible } else { Visibility::Hidden };
    }
    if ball.is_empty() {
        commands.spawn((BallSprite, Sprite { image: images.ball.clone(), ..default() }, Transform::from_xyz(sim.ball.x, sim.ball.y, 11.0), YSort { base: 10.0 }, scope.clone())).with_child((
            Sprite { image: art.shadow.clone(), color: Color::srgba(1., 1., 1., 0.35), custom_size: Some(Vec2::new(12.0, 3.0)), ..default() },
            Transform::from_xyz(0.0, -6.0, -0.2),
        ));
    }
    for mut tf in &mut ball {
        tf.translation.x = sim.ball.x.round();
        tf.translation.y = (sim.ball.y + 6.0).round();
    }
    for mut v in &mut dark {
        *v = if sim.dark { Visibility::Visible } else { Visibility::Hidden };
    }
    for mut v in &mut lamp {
        *v = if sim.dark { Visibility::Hidden } else { Visibility::Visible };
    }
    for f in fx.0.drain(..) {
        match f {
            Fx::Kick(p) => {
                sfx.write(Sfx::Thud);
                burst(&mut commands, &mut rng.0, p, palette::CURB, 5, 30.0, 20.0);
            }
            Fx::Goal(side) => {
                sfx.write(Sfx::Win);
                let x = if side == 0 { -150.0 } else { 150.0 };
                for c in [palette::LAMP, palette::RED, palette::SKY_BLUE] {
                    burst(&mut commands, &mut rng.0, Vec2::new(x, -16.0), c, 10, 80.0, 25.0);
                }
            }
            Fx::Push(_) => {
                sfx.write(Sfx::Hit);
            }
            Fx::Boing(p) => {
                sfx.write(Sfx::Jump);
                burst(&mut commands, &mut rng.0, p, palette::CREAM, 6, 40.0, 20.0);
            }
            Fx::Can(p) => {
                sfx.write(Sfx::Coin);
                burst(&mut commands, &mut rng.0, p + Vec2::new(0.0, 14.0), palette::RED, 6, 40.0, 25.0);
            }
            Fx::Switch => {
                sfx.write(Sfx::Click);
            }
            Fx::Mirror(p) => {
                sfx.write(Sfx::Whoosh);
                burst(&mut commands, &mut rng.0, p + Vec2::new(0.0, 10.0), palette::SKY_BLUE, 8, 30.0, 25.0);
            }
            Fx::Beep => {
                sfx.write(Sfx::Beep);
            }
        }
    }
}

#[derive(Resource, Clone)]
pub struct LobbyArt {
    ball: Handle<Image>,
}

pub fn setup_art(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    // футбольный: заплатки по краю и пятиугольник в середине, иначе с пяти шагов это просто точка
    #[rustfmt::skip]
    let grid = [
        "...kkkkkk...",
        "..kwwkkwwk..",
        ".kwwwkkwwwk.",
        "kkwwwwwwwwkk",
        "kkkwwkkwwkkk",
        "kwwwkkkkwwwk",
        "kwwwkkkkwwwk",
        "kwwwwkkwwwgk",
        "kkkwwwwwwkkk",
        ".kkwwwwwgkk.",
        "..kkwkkgkk..",
        "....kkkk....",
    ];
    let ball = crate::art::make(&mut images, &grid, &[('k', crate::art::K), ('w', [0xf0, 0xec, 0xe6]), ('g', [0xb8, 0xb2, 0xb6])]);
    commands.insert_resource(LobbyArt { ball });
}

// ================================================================= надписи

#[derive(Component, Clone)]
struct HudPrompt;
#[derive(Component, Clone)]
struct HudPlayers;
#[derive(Component, Clone)]
struct HudScore;
#[derive(Component, Clone)]
struct HudToast;
#[derive(Component, Clone)]
struct HudHead;
/// Кнопка «Скопировать ссылку» (в браузере): ссылка-приглашение в этот подвал.
#[derive(Component, Clone)]
#[require(bevy::ui::RelativeCursorPosition)]
struct CopyLink(String);

fn spawn_hud(commands: &mut Commands, net: &Net) {
    let scope = DespawnOnExit(AppState::Lobby);
    let abs = |left: Option<f32>, right: Option<f32>, top: Option<f32>, bottom: Option<f32>| Node {
        position_type: PositionType::Absolute,
        left: left.map(Val::Px).unwrap_or(Val::Auto),
        right: right.map(Val::Px).unwrap_or(Val::Auto),
        top: top.map(Val::Px).unwrap_or(Val::Auto),
        bottom: bottom.map(Val::Px).unwrap_or(Val::Auto),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(4.0),
        ..default()
    };
    commands.spawn((abs(Some(16.0), None, Some(10.0), None), scope.clone(), HudHead)).with_children(|p| {
        p.spawn(hud_text("ПОДВАЛ", 32.0, HUD_TEXT));
        if net.online {
            match crate::net::ws::invite_link(&net.code) {
                Some(link) => {
                    p.spawn(hud_text(format!("код {}", net.code), SMALL, HUD_ACCENT));
                    p.spawn((chip(KEY, INK), CopyLink(link))).with_child(text("Скопировать ссылку для друзей", SMALL, INK));
                }
                None => {
                    p.spawn(hud_text(format!("код {} — продиктуй друзьям", net.code), SMALL, HUD_ACCENT));
                }
            }
        } else {
            p.spawn(hud_text("один, с ботами", SMALL, HUD_DIM));
        }
    });
    commands.spawn((Node { width: Val::Percent(100.0), align_items: AlignItems::Center, ..abs(Some(0.0), None, Some(12.0), None) }, scope.clone())).with_child((hud_text("", 32.0, HUD_TEXT), HudScore));
    commands.spawn((abs(None, Some(16.0), Some(12.0), None), scope.clone())).with_child((hud_text("", SMALL, HUD_TEXT), TextLayout::justify(Justify::Right), HudPlayers));
    commands
        .spawn((Node { width: Val::Percent(100.0), align_items: AlignItems::Center, ..abs(Some(0.0), None, None, Some(14.0)) }, scope.clone()))
        .with_children(|p| {
            p.spawn((hud_text("", SMALL, HUD_ACCENT), HudToast));
            p.spawn((hud_text("", SMALL, HUD_TEXT), TextLayout::justify(Justify::Center), HudPrompt));
        });
}

#[allow(clippy::too_many_arguments)]
fn hud(
    mut commands: Commands,
    sim: Res<LobbySim>,
    net: Res<Net>,
    settings: Res<Settings>,
    time: Res<Time>,
    mut toast: ResMut<Toast>,
    heads: Query<(), With<HudHead>>,
    mut texts: Query<(&mut Text, Option<&HudPrompt>, Option<&HudPlayers>, Option<&HudScore>, Option<&HudToast>), Without<NameTag>>,
    mut tags: Query<(Entity, &NameTag, &mut Node, &mut Text)>,
    cams: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    ui_scale: Res<UiScale>,
) {
    if heads.is_empty() {
        spawn_hud(&mut commands, &net);
    }
    toast.1 -= time.delta_secs();
    let me = sim.player(net.slot);
    let act = settings.name(Bind::Action);
    let prompt = match me {
        None => String::new(),
        Some(p) => {
            let at = |q: Vec2| p.pos.distance(q) < NEAR;
            let waiting = sim.players.iter().filter(|p| LobbySim::at_door(p)).count();
            if sim.go {
                "Выходим во двор…".to_string()
            } else if LobbySim::at_door(p) {
                if waiting == sim.players.len() {
                    format!("Все у двери! Выходим через {}", sim.door_t.ceil() as i32)
                } else {
                    format!("Ждём у двери остальных: {waiting} из {}", sim.players.len())
                }
            } else if at(BOARD) {
                format!("{act} — доска объявлений: настройки ночи")
            } else if at(MIRROR) {
                format!("{act} — сменить шапку · {} — сменить чушпана", settings.name(Bind::Alt))
            } else if at(FRIDGE) {
                format!("{act} — взять «Бодрячок» (быстрее бегать)")
            } else if at(SWITCH) {
                format!("{act} — {} свет", if sim.dark { "включить" } else { "выключить" })
            } else if LobbySim::on_mattress(p) {
                format!("{act} — прыгнуть повыше")
            } else if p.pos.distance(sim.ball) < 14.0 {
                format!("{act} — пнуть мяч")
            } else {
                format!("{} — бегать · {act} — толкнуть · у двери во двор все вместе — начать ночь", settings.ctl(crate::settings::Ctl::Move))
            }
        }
    };
    let host = sim.host();
    let mut list = String::new();
    for (i, p) in sim.players.iter().enumerate() {
        let ping = net.pings.iter().find(|x| x.0 == p.slot).map(|x| if x.1 == u16::MAX { " свернул игру".into() } else { format!(" {} мс", x.1) }).unwrap_or_default();
        let mark = if LobbySim::at_door(p) { "у двери " } else { "" };
        let crown = if Some(p.slot) == host && net.online { " (хозяин)" } else { "" };
        let you = if p.slot == net.slot { " ← ты" } else { "" };
        list.push_str(&format!("{mark}{}. {}{crown}{ping}{you}\n", i + 1, p.name));
    }
    let bots = sim.night.bots_for(sim.players.len());
    if bots > 0 {
        list.push_str(&format!("+ {bots} {}", plural(bots, "бот", "бота", "ботов")));
    }
    let list = list.trim_end().to_string();
    for (mut t, pr, pl, sc, to) in &mut texts {
        let s = if pr.is_some() {
            prompt.clone()
        } else if pl.is_some() {
            list.clone()
        } else if sc.is_some() {
            format!("{} : {}", sim.score[1], sim.score[0])
        } else if to.is_some() {
            if toast.1 > 0.0 { toast.0.clone() } else { String::new() }
        } else {
            continue;
        };
        if t.0 != s {
            t.0 = s;
        }
    }
    // имена над головами: мировая точка → пиксели интерфейса
    let Ok((cam, cgt)) = cams.single() else { return };
    for (e, tag, _, _) in &tags {
        if sim.player(tag.0).is_none() {
            commands.entity(e).despawn();
        }
    }
    for p in &sim.players {
        if !tags.iter().any(|(_, t, _, _)| t.0 == p.slot) {
            commands.spawn((
                Node { position_type: PositionType::Absolute, ..default() },
                hud_text(p.name.clone(), SMALL, HUD_TEXT),
                NameTag(p.slot),
                DespawnOnExit(AppState::Lobby),
            ));
        }
    }
    for (_, tag, mut node, mut text) in &mut tags {
        let Some(p) = sim.player(tag.0) else { continue };
        if text.0 != p.name {
            text.0 = p.name.clone();
        }
        let world = Vec3::new(p.pos.x, p.pos.y + LobbySim::hop_height(p) + 30.0, 0.0);
        if let Ok(v) = cam.world_to_viewport(cgt, world) {
            let k = ui_scale.0.max(0.01);
            // ponytail: ширина имени на глаз (буква Unifont — полкегля), центровать точнее незачем
            let w = p.name.chars().count() as f32 * SMALL / 2.0;
            node.left = Val::Px(v.x / k - w / 2.0);
            node.top = Val::Px(v.y / k);
        }
    }
}

fn copy_link(mouse: Res<ButtonInput<MouseButton>>, touches: Res<Touches>, buttons: Query<(&CopyLink, &bevy::ui::RelativeCursorPosition)>, mut toast: ResMut<Toast>) {
    if !(mouse.just_pressed(MouseButton::Left) || touches.any_just_pressed()) {
        return;
    }
    for (link, at) in &buttons {
        if at.cursor_over() {
            crate::net::ws::copy(&link.0);
            toast.0 = "Ссылка скопирована — кинь друзьям".into();
            toast.1 = 4.0;
        }
    }
}

// ================================================================= доска объявлений

const B_ROWS: usize = 5;
const B_LABELS: [&str; B_ROWS - 1] = ["Боты", "Сила ботов", "Испытаний", "Раундов в каждом"];
const ROUND_OPTS: [u8; 3] = [4, 6, 8];
const REPEAT_OPTS: [u8; 4] = [1, 2, 3, 5];
/// Строки доски — с 200, чтобы не путаться с меню паузы.
const B0: usize = 200;

#[derive(Component, Clone)]
struct BoardRoot;
#[derive(Component, Clone)]
struct BoardValue(usize);
#[derive(Component, Clone)]
struct BoardNote;

pub fn diff_name(d: u8) -> &'static str {
    ["сонные", "бодрые", "злые"][d.min(2) as usize]
}

#[allow(clippy::too_many_arguments)]
fn board(
    mut commands: Commands,
    input: Res<crate::flow::MenuInput>,
    paused: Res<crate::flow::Paused>,
    sim: Res<LobbySim>,
    net: Res<Net>,
    mut ui: ResMut<BoardUi>,
    mut sel: ResMut<Sel>,
    mut out: ResMut<Outbox>,
    mut lobby: ResMut<LobbySettings>,
    roots: Query<Entity, With<BoardRoot>>,
    mut texts: Query<(&mut Text, Option<&BoardValue>, Option<&BoardNote>)>,
    mut sfx: MessageWriter<Sfx>,
) {
    let host = sim.host() == Some(net.slot);
    let me = sim.player(net.slot);
    // свой вид запоминаем: в следующий раз придёшь таким же
    if let Some(p) = me {
        if (lobby.character, lobby.hat) != (p.character as usize, p.hat as usize) {
            lobby.character = p.character as usize;
            lobby.hat = p.hat as usize;
        }
    }
    // доска одиночного подвала запоминается; сетевая начинается без ботов и одиночную не трогает
    if host && !net.online {
        lobby.night = sim.night;
    }
    if !ui.open {
        let near = me.is_some_and(|p| p.pos.distance(BOARD) < NEAR && p.stun <= 0.0);
        if near && input.confirm && !paused.0 {
            ui.open = true;
            ui.draft = sim.night;
            sel.0 = B0;
            sfx.write(Sfx::Click);
            commands.spawn((root_center(), BoardRoot, Modal(15), GlobalZIndex(15), DespawnOnExit(AppState::Lobby), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)))).with_children(|p| {
                p.spawn(panel(640.0)).with_children(|p| {
                    tape(p);
                    p.spawn(title("Доска объявлений", 32.0));
                    for (i, l) in B_LABELS.iter().enumerate() {
                        spinner_row(p, B0 + i, l);
                    }
                    p.spawn((text_center("", SMALL, INK_SOFT), BoardNote));
                    row_button(p, B0 + B_ROWS - 1, "Закрыть", 32.0, INK);
                });
            });
        }
        return;
    }
    if !(B0..B0 + B_ROWS).contains(&sel.0) {
        sel.0 = B0;
    }
    if input.up {
        sel.0 = B0 + (sel.0 - B0 + B_ROWS - 1) % B_ROWS;
        sfx.write(Sfx::Click);
    }
    if input.down {
        sel.0 = B0 + (sel.0 - B0 + 1) % B_ROWS;
        sfx.write(Sfx::Click);
    }
    let d = input.right as i32 - input.left as i32;
    if d != 0 && host {
        let n = &mut ui.draft;
        let step = |opts: &[u8], v: u8| {
            let i = opts.iter().position(|x| *x == v).unwrap_or(1) as i32;
            opts[(i + d).clamp(0, opts.len() as i32 - 1) as usize]
        };
        match sel.0 - B0 {
            0 => n.bots = (n.bots as i32 + d).clamp(0, MAX_BOTS as i32) as u8,
            1 => n.difficulty = (n.difficulty as i32 + d).clamp(0, 2) as u8,
            2 => n.rounds = step(&ROUND_OPTS, n.rounds),
            3 => n.repeats = step(&REPEAT_OPTS, n.repeats),
            _ => {}
        }
        let n = *n;
        out.0.push(Cmd::Night { bots: n.bots, difficulty: n.difficulty, rounds: n.rounds, repeats: n.repeats });
        sfx.write(Sfx::Click);
    }
    if input.back || (input.confirm && sel.0 == B0 + B_ROWS - 1) {
        ui.open = false;
        for e in &roots {
            commands.entity(e).despawn();
        }
        return;
    }
    let n = if host { ui.draft } else { sim.night };
    let humans = sim.players.len();
    let bots = n.bots_for(humans);
    let values = [
        if bots as u8 == n.bots { format!("{bots} (всего {})", humans + bots) } else { format!("{bots} (просил {}, всего {})", n.bots, humans + bots) },
        diff_name(n.difficulty).to_string(),
        format!("{} за ночь", n.rounds),
        format!("{} {}", n.repeats, plural(n.repeats as usize, "раунд", "раунда", "раундов")),
    ];
    // ponytail: прикидка по таймерам (худший случай): раунд 35 + отсчёт 3 на каждый, правила 15, итоги 10, ларёк с голосом ~25
    let minutes = (n.rounds as usize * (n.repeats as usize * 38 + 50)).div_ceil(60);
    let host_name = sim.players.first().map(|p| p.name.clone()).unwrap_or_default();
    let note = if host { format!("Ночь примерно на {minutes} мин") } else { format!("Ночь примерно на {minutes} мин. Настраивает хозяин: {host_name}") };
    for (mut t, v, nt) in &mut texts {
        let s = if let Some(v) = v {
            values[v.0 - B0].clone()
        } else if nt.is_some() {
            note.clone()
        } else {
            continue;
        };
        if t.0 != s {
            t.0 = s;
        }
    }
}

/// Строка-переключатель «Название   ◀ значение ▶».
fn spinner_row(p: &mut ChildSpawnerCommands, row: usize, label: &str) {
    p.spawn((Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(2.0)), ..hbox(6.0) }, BackgroundColor(Color::NONE), Row(row), Hot(row, Act::Select))).with_children(|p| {
        p.spawn((text(label, SMALL, INK), RowText(row, false), Node { width: Val::Px(180.0), flex_shrink: 0.0, ..default() }));
        p.spawn(grow());
        p.spawn((text_center("◀", SMALL, INK), RowText(row, false), Hot(row, Act::Left), Node { width: Val::Px(28.0), ..default() }));
        p.spawn((text_center("", SMALL, INK), RowText(row, false), BoardValue(row), Hot(row, Act::Right), Node { width: Val::Px(260.0), ..default() }));
        p.spawn((text_center("▶", SMALL, INK), RowText(row, false), Hot(row, Act::Right), Node { width: Val::Px(28.0), ..default() }));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn joined(slot: u8) -> Joined {
        Joined { slot, name: format!("игрок{slot}"), character: slot, hat: 0 }
    }

    #[test]
    fn lobby_step_and_snapshot() {
        let mut a = LobbySim::new(Night::default());
        a.join(&joined(0));
        a.join(&joined(3));
        // бегут к мячу и пинают; оба шага одинаковы на двух копиях
        let mut b = a.clone();
        let input = |s: u8| Intent { mv: if s == 0 { Vec2::new(-1.0, -0.2) } else { Vec2::new(-0.5, -1.0) }, action: true, ..default() };
        for _ in 0..240 {
            a.step(input, 1.0 / 60.0);
            b.step(input, 1.0 / 60.0);
        }
        assert_eq!(a, b);
        // снимок восстанавливается бит в бит и дальше идёт так же
        let mut c = LobbySim::decode(&a.encode()).unwrap();
        assert_eq!(c, a);
        a.step(input, 1.0 / 60.0);
        c.step(input, 1.0 / 60.0);
        assert_eq!(c, a);
        assert!(LobbySim::decode(&a.encode()[1..]).is_none());
        // все у двери → отсчёт → можно стартовать; ушёл один — не мешает остальным
        let mut d = LobbySim::new(Night::default());
        d.join(&joined(1));
        d.join(&joined(2));
        for p in &mut d.players {
            p.pos = Vec2::new(119.0, 32.0);
        }
        d.leave(2);
        for _ in 0..(COUNTDOWN * 60.0) as usize + 2 {
            d.step(|_| Intent::default(), 1.0 / 60.0);
        }
        assert!(d.go);
        assert_eq!(d.host(), Some(1));
        // гол: мяч в левых воротах
        let mut g = LobbySim::new(Night::default());
        g.ball = Vec2::new(-146.0, -16.0);
        g.ball_v = Vec2::new(-200.0, 0.0);
        let fx = g.step(|_| Intent::default(), 1.0 / 60.0);
        assert_eq!(g.score, [1, 0]);
        assert!(fx.contains(&Fx::Goal(0)));
        assert_eq!(Night { bots: 9, ..default() }.bots_for(3), 7);
        assert_eq!(Night { bots: 0, ..default() }.bots_for(1), 1);
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Avatar>();
    r.comp::<Glow>();
    r.comp::<NameTag>();
    r.comp::<BallSprite>();
    r.comp::<Dark>();
    r.comp::<LampLight>();
    r.comp::<HudPrompt>();
    r.comp::<HudPlayers>();
    r.comp::<HudScore>();
    r.comp::<HudToast>();
    r.comp::<HudHead>();
    r.comp::<CopyLink>();
    r.comp::<BoardRoot>();
    r.comp::<BoardValue>();
    r.comp::<BoardNote>();
    r.res::<LobbySim>();
    r.res::<LobbyFx>();
    r.res::<BoardUi>();
    r.res::<Toast>();
    r.res::<LobbyArt>();
}
