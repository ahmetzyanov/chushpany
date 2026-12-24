//! Подвал — лобби-локация. Пока все собираются: мяч и ворота из ящиков, толкотня, матрас-батут,
//! зеркало-гардероб (чушпаны и шапки), холодильник с «Бодрячком», выключатель света, доска объявлений
//! с настройками ночи. Ночь начинается, когда все отметятся у двери во двор.
//!
//! Всё состояние подвала — ресурс `LobbySim`, шаг `LobbySim::step` — чистая функция от нажатий:
//! у всех игроков по сети подвал считается одинаково, новичку его отдают снимком (`encode`).
use bevy::prelude::*;

use crate::art::{Art, Sheet, CHARACTERS, HAT_ROOM, HATS};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::{AppState, Config, LobbySettings, StartMatch, StateTimer, plural};
use crate::net::proto::{Cmd, Joined, MAX_PLAYERS, R, W};
use crate::net::{Net, Outbox, TickIn};
use crate::palette;
use crate::settings::{Ctl, Settings};
use crate::ui::*;

const SPEED: f32 = 72.0;
// Пол и предметы — по карте подвала (assets/art/maps/cellar): стена кончается на y = −18.
const AREA_MIN: Vec2 = Vec2::new(-148.0, -84.0);
const AREA_MAX: Vec2 = Vec2::new(148.0, -18.0);
/// Куда встают пришедшие: у лестницы справа.
const SPAWN: Vec2 = Vec2::new(122.0, -36.0);
/// Зона у двери во двор.
const DOOR_MIN: Vec2 = Vec2::new(104.0, -30.0);
const DOOR_MAX: Vec2 = Vec2::new(140.0, -18.0);
const BOARD: Vec2 = Vec2::new(62.0, -18.0);
const MIRROR: Vec2 = Vec2::new(-42.0, -18.0);
const FRIDGE: Vec2 = Vec2::new(-1.0, -18.0);
/// Вентиль на трубе гасит свет.
const SWITCH: Vec2 = Vec2::new(-126.0, -18.0);
/// Шина-батут в левом нижнем углу.
const MATTRESS_MIN: Vec2 = Vec2::new(-138.0, -84.0);
const MATTRESS_MAX: Vec2 = Vec2::new(-108.0, -70.0);
/// Ворота на левой и правой стене: по y от и до.
const GOAL: (f32, f32) = (-66.0, -36.0);
const BALL_START: Vec2 = Vec2::new(0.0, -52.0);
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
    /// Отметился у двери: готов идти во двор. Дальше ходит где хочет, толчки отметку не снимают.
    pub ready: bool,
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
    /// Сколько осталось до выхода, пока все отмечены.
    pub door_t: f32,
    /// Отсчёт прошёл: хозяин отправляет старт.
    pub go: bool,
}

/// Что случилось за шаг: звуки и частицы. У всех одинаково, но в снимок не входит.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fx {
    Kick(Vec2),
    Goal(usize),
    Push { slot: u8, dir: Vec2, hit: bool },
    Boing(Vec2),
    Can(Vec2),
    Switch,
    Mirror(Vec2),
    /// Отметился у двери (true) или снял отметку.
    Ready(Vec2, bool),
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
            p.ready = false;
        }
        self.ball = BALL_START;
        self.ball_v = Vec2::ZERO;
        self.door_t = COUNTDOWN;
        self.go = false;
    }

    /// Гардероб: игрок `slot` выбрал чушпана и шапку. Вернёт, где он стоит, если вид сменился.
    pub fn look(&mut self, slot: u8, character: u8, hat: u8) -> Option<Vec2> {
        let p = self.players.iter_mut().find(|p| p.slot == slot)?;
        let look = (character.min(CHARACTERS.len() as u8 - 1), hat.min(HATS.len() as u8 - 1));
        if (p.character, p.hat) == look {
            return None;
        }
        (p.character, p.hat) = look;
        Some(p.pos)
    }

    /// Все люди отметились у двери (ботов не ждут).
    pub fn all_ready(&self) -> bool {
        !self.players.is_empty() && self.players.iter().all(|p| p.ready)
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
            if !(it.action && p.stun <= 0.0 && p.cd <= 0.0) {
                continue;
            }
            let pos = p.pos;
            if pos.distance(MIRROR) < NEAR || pos.distance(BOARD) < NEAR {
                // гардероб и доска объявлений открываются у самого игрока
            } else if Self::at_door(p) {
                // отметиться (или снять отметку) можно только у двери
                p.ready = !p.ready;
                p.cd = 0.4;
                fx.push(Fx::Ready(pos, p.ready));
            } else if pos.distance(FRIDGE) < NEAR {
                p.boost = 6.0;
                p.cd = 0.5;
                fx.push(Fx::Can(pos));
            } else if pos.distance(SWITCH) < NEAR {
                self.dark = !self.dark;
                self.players[i].cd = 0.4;
                fx.push(Fx::Switch);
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
                p.cd = 1.0; // столько же, сколько лежит толкнутый
                let slot = p.slot;
                let mut dir = if p.face_left { Vec2::NEG_X } else { Vec2::X };
                let mut hit = false;
                for j in 0..n {
                    let o = &mut self.players[j];
                    if j == i || o.hop > 0.3 {
                        continue;
                    }
                    let d = o.pos - pos;
                    if d.length() < 18.0 {
                        dir = d.try_normalize().unwrap_or(Vec2::X);
                        o.vel += dir * 150.0;
                        o.stun = o.stun.max(1.0);
                        hit = true;
                    }
                }
                fx.push(Fx::Push { slot, dir, hit });
            }
        }
        // толкотня: чушпаны не проходят друг сквозь друга
        let mut circles: Vec<(Vec2, f32)> = self.players.iter().map(|p| (p.pos, 5.0)).collect();
        separate(&mut circles);
        for (p, c) in self.players.iter_mut().zip(circles) {
            p.pos = c.0.clamp(AREA_MIN, AREA_MAX);
        }
        self.step_ball(dt, &mut fx);
        // дверь: все отметились — отсчёт, кто-то снял отметку или пришёл новый — заново
        let all = self.all_ready();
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
        // ведение: чушпан, налетевший на мяч, толкает его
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
            w.f32(p.stun).f32(p.hop).f32(p.hop_len).f32(p.boost).f32(p.cd).bool(p.moving).bool(p.ready);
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
                ready: r.bool()?,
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
            .init_resource::<WardrobeUi>()
            .add_systems(Update, hover_wardrobe.run_if(in_state(AppState::Lobby)))
            .init_resource::<Toast>()
            .init_resource::<Copied>()
            .init_resource::<Learned>()
            .add_systems(OnEnter(AppState::Lobby), enter)
            .add_systems(OnExit(AppState::Lobby), |mut b: ResMut<BoardUi>, mut w: ResMut<WardrobeUi>| {
                b.open = false;
                w.open = false;
            })
            // после ночи все снова у лестницы (у всех в один такт)
            .add_systems(OnExit(AppState::Podium), |sim: Option<ResMut<LobbySim>>| {
                if let Some(mut s) = sim {
                    s.regroup();
                }
            })
            // приходы и уходы — в любом состоянии: во время ночи ушедшего заменяет бот
            .add_systems(Update, roster_events.in_set(GameSet::Input).run_if(resource_exists::<LobbySim>))
            .add_systems(Update, step.in_set(GameSet::Logic).run_if(in_state(AppState::Lobby)))
            .add_systems(Update, (visuals, reflection, hud, hud_heads, paint_marks, door_glow, pin_signs, copy_link, board, wardrobe).chain().before(crate::ui::dress_cues).in_set(GameSet::Visual).run_if(in_state(AppState::Lobby)));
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

fn enter(mut commands: Commands, art: Res<Art>, net: Res<Net>, cfg: Res<Config>) {
    if net.online {
        // сервер ждёт «все в подвале», чтобы пустить тех, кто пришёл во время ночи
        commands.queue(|w: &mut World| crate::net::report_in_lobby(w));
    }
    spawn_scene(&mut commands, &art);
    if cfg.autoplay || cfg.only_game.is_some() || cfg.quick {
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
    for (s, c) in &tick.cmds {
        match *c {
            Cmd::Look { character, hat } => {
                if let Some(at) = sim.look(*s, character, hat) {
                    fx.0.push(Fx::Mirror(at));
                }
            }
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
    let auto = (cfg.autoplay || cfg.only_game.is_some() || cfg.quick) && timer.iter().any(|t| t.0 <= 0.0) && sim.players.len() >= cfg.net_players.max(1);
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

fn spawn_scene(commands: &mut Commands, art: &Art) {
    let scope = DespawnOnExit(AppState::Lobby);
    crate::scenery::backdrop(commands, "cellar", scope.clone());
    // Линия мела в goal.svg отстоит от края рисунка на 4, совпадает с порогом step_ball.
    for side in [-1.0f32, 1.0] {
        let line = side * (AREA_MAX.x - 2.0);
        let goal = Sprite { image: art.goal.clone(), flip_x: side > 0.0, custom_size: Some(Vec2::new(32.0, GOAL.1 - GOAL.0 + 10.0)), ..default() };
        commands.spawn((goal, Transform::from_xyz(line - side * 12.0, (GOAL.0 + GOAL.1) * 0.5, 0.2), scope.clone()));
        for y in [GOAL.0 - 5.0, GOAL.1 + 0.5] {
            let x = line + side * 3.0;
            let shadow = Sprite { image: art.soft_shadow.clone(), color: INK.with_alpha(0.85), custom_size: Some(Vec2::new(23.0, 9.0)), ..default() };
            commands.spawn((shadow, Transform::from_xyz(x, y, 0.25), scope.clone()));
            let post = Sprite { flip_x: side > 0.0, color: Color::srgb(0.86, 0.8, 0.7), ..art.prop(Sheet::Street, 11, 17.0) };
            commands.spawn((post, Transform::from_xyz(x, y + 4.0, 0.3), scope.clone()));
        }
    }
    let (mc, ms) = ((MATTRESS_MIN + MATTRESS_MAX) / 2.0, MATTRESS_MAX - MATTRESS_MIN);
    commands.spawn((art.prop(Sheet::Teams, 11, ms.x * 1.2), Transform::from_xyz(mc.x, mc.y, 0.05), scope.clone()));
    // тёплое пятно лампы; гаснет вместе со светом
    commands.spawn((Sprite { image: art.soft_shadow.clone(), color: Color::srgba(1.0, 0.75, 0.35, 0.1), custom_size: Some(Vec2::new(220.0, 150.0)), ..default() }, Transform::from_xyz(-72.0, 20.0, 0.06), LampLight, scope.clone()));
    // свет из двери во двор, пока идёт отсчёт
    commands.spawn((Sprite { image: art.soft_shadow.clone(), color: Color::srgba(1.0, 0.8, 0.4, 0.3), custom_size: Some(Vec2::new(70.0, 90.0)), ..default() }, Transform::from_xyz(122.0, 10.0, 0.07), Visibility::Hidden, DoorGlow, scope.clone()));
    // темнота при выключенном свете
    commands.spawn((Sprite::from_color(Color::srgba(0.02, 0.01, 0.05, 0.86), Vec2::new(340.0, 200.0)), Transform::from_xyz(0.0, 0.0, 30.0), Visibility::Hidden, Dark, scope));
}

#[allow(clippy::too_many_arguments)]
fn visuals(
    mut commands: Commands,
    art: Res<Art>,
    sim: Res<LobbySim>,
    net: Res<Net>,
    mut fx: ResMut<LobbyFx>,
    mut rng: ResMut<FxRng>,
    mut avatars: Query<(Entity, &Avatar, &mut Transform, &mut Critter), Without<Glow>>,
    mut glows: Query<(Entity, &Glow, &mut Transform, &mut Visibility), (Without<Avatar>, Without<BallSprite>)>,
    mut ball: Query<&mut Transform, (With<BallSprite>, Without<Avatar>, Without<Glow>)>,
    mut dark: Query<&mut Visibility, (With<Dark>, Without<Glow>)>,
    mut lamp: Query<&mut Visibility, (With<LampLight>, Without<Dark>, Without<Glow>)>,
    mut marks: Query<(Entity, &mut ReadyMark, &mut Transform), (Without<Avatar>, Without<Glow>, Without<BallSprite>)>,
    mut you: Query<&mut YouMarker>,
    time: Res<Time>,
    mut sfx: MessageWriter<Sfx>,
) {
    let scope = DespawnOnExit(AppState::Lobby);
    // чушпаны: новые — создать, переодевшиеся — пересоздать, ушедшие — убрать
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
            commands.entity(e).insert(YouMarker(false));
        }
        commands.spawn((Glow(p.slot), Sprite { image: art.ring_hd.clone(), color: col, custom_size: Some(Vec2::new(18.0, 6.2)), ..default() }, Transform::from_xyz(p.pos.x, p.pos.y, 31.0), Visibility::Hidden, scope.clone()));
    }
    for (_, a, mut tf, mut c) in &mut avatars {
        let Some(p) = sim.player(a.slot) else { continue };
        let h = LobbySim::hop_height(p);
        // без округления до пикселя игры: по сети картинку ставит на точку экрана сглаживание (`net::smooth`),
        // а с округлением шаг за такт 1-1-1-1-2 — и сглаженное идёт рывками
        tf.translation.x = p.pos.x;
        tf.translation.y = p.pos.y + h;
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
        tf.translation.x = p.pos.x;
        tf.translation.y = p.pos.y;
        *vis = if sim.dark { Visibility::Visible } else { Visibility::Hidden };
    }
    // галочка над тем, кто отметился: у своего — вместо стрелки «это ты», у остальных — над именем
    for p in sim.players.iter().filter(|p| p.ready) {
        if !marks.iter().any(|(_, m, _)| m.0 == p.slot) {
            let atlas = TextureAtlas { layout: art.icons_grid.clone(), index: Icon::Check as usize };
            let sprite = Sprite { image: art.icons.clone(), texture_atlas: Some(atlas), custom_size: Some(Vec2::splat(12.0)), ..default() };
            commands.spawn((ReadyMark(p.slot, 0.0), sprite, Transform::from_xyz(0.0, 0.0, -60.0), scope.clone())); // место — со следующего такта
        }
    }
    for (e, mut m, mut tf) in &mut marks {
        let Some(p) = sim.player(m.0).filter(|p| p.ready) else {
            commands.entity(e).despawn();
            continue;
        };
        m.1 += time.delta_secs();
        let (k, turn) = slap_at(m.1);
        let head = crate::art::CELL + if m.0 == net.slot { 6.0 } else { 15.0 };
        *tf = Transform::from_xyz(p.pos.x, p.pos.y + LobbySim::hop_height(p) + head, 60.0).with_rotation(Quat::from_rotation_z(-turn.as_radians())).with_scale(Vec3::splat(k));
    }
    for mut y in &mut you {
        y.0 = sim.player(net.slot).is_some_and(|p| p.ready);
    }
    if ball.is_empty() {
        commands.spawn((BallSprite, art.prop(Sheet::Field, 3, 10.0), Transform::from_xyz(sim.ball.x, sim.ball.y, 11.0), YSort { base: 10.0 }, scope.clone())).with_child((
            Sprite { image: art.soft_shadow.clone(), color: Color::srgba(0.02, 0.05, 0.06, 0.55), custom_size: Some(Vec2::new(10.0, 3.0)), ..default() },
            Transform::from_xyz(0.0, -5.0, -0.2),
        ));
    }
    for mut tf in &mut ball {
        tf.translation.x = sim.ball.x;
        tf.translation.y = sim.ball.y + 6.0;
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
            Fx::Push { slot, dir, hit } => {
                if let Some((_, _, _, mut c)) = avatars.iter_mut().find(|(_, a, _, _)| a.slot == slot) {
                    c.shove(dir);
                }
                sfx.write(if hit { Sfx::Hit } else { Sfx::Whoosh });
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
            Fx::Ready(p, on) => {
                sfx.write(if on { Sfx::Cap } else { Sfx::Click });
                if on {
                    burst(&mut commands, &mut rng.0, p + Vec2::new(0.0, 14.0), palette::LAMP, 6, 35.0, 20.0);
                }
            }
            Fx::Beep => {
                sfx.write(Sfx::Beep);
            }
        }
    }
}

/// Отражение в зеркале на стене: свой чушпан, пока стоишь рядом. Без подписи понятно, что тут переодеваются.
#[derive(Component, Clone)]
struct Reflection((u8, u8, bool));

fn reflection(mut commands: Commands, art: Res<Art>, sim: Res<LobbySim>, net: Res<Net>, shown: Query<(Entity, &Reflection)>) {
    // в зеркале смотрит в другую сторону
    let want = sim.player(net.slot).filter(|p| p.pos.distance(MIRROR) < NEAR).map(|p| (p.character, p.hat, !p.face_left));
    if shown.iter().next().map(|(_, r)| r.0) == want {
        return;
    }
    for (e, _) in &shown {
        commands.entity(e).despawn();
    }
    let Some((c, h, left)) = want else { return };
    let (c, h) = (c as usize, h as usize);
    let tint = Color::srgba(1.0, 1.0, 1.0, 0.6);
    // ноги у низа стекла (зеркало на карте подвала)
    commands.spawn((Reflection((c as u8, h as u8, left)), Transform::from_xyz(MIRROR.x, 26.0, 0.415).with_scale(Vec3::splat(0.85)), Visibility::default(), DespawnOnExit(AppState::Lobby))).with_children(|p| {
        p.spawn((Sprite { color: tint, flip_x: left, ..art.chushpan(c, crate::art::frame::IDLE) }, crate::art::FOOT, Transform::default()));
        for (cell, z) in crate::art::hat_layers(h) {
            let (at, rot, w) = crate::art::hat_pose(c, h, crate::art::frame::IDLE, left);
            p.spawn((Sprite { color: tint, flip_x: left, ..art.prop(Sheet::Hats, cell, w) }, Transform::from_translation(at.extend(z)).with_rotation(Quat::from_rotation_z(rot))));
        }
    });
}

// ================================================================= надписи

#[derive(Component, Clone)]
struct HudScore;
#[derive(Component, Clone)]
struct HudToast;
#[derive(Component, Clone)]
struct HudHead;
/// Отсчёт над дверью: 3 · 2 · 1, когда все отметились.
#[derive(Component, Clone)]
struct DoorCount;
/// Подсказка под своим чушпаном на обрывке бумаги: клавиша и значок — что будет у того, рядом с чем стоишь.
#[derive(Component, Clone)]
struct HudHint;
#[derive(Component, Clone)]
struct HintKey;
#[derive(Component, Clone)]
struct HintIcon;
/// Галочка над чушпаном, который отметился у двери: чей он и сколько секунд она видна.
#[derive(Component, Clone)]
struct ReadyMark(u8, f32);
/// Плашка с кодом (в браузере): по нажатию копирует ссылку-приглашение в этот подвал.
#[derive(Component, Clone)]
#[require(bevy::ui::RelativeCursorPosition)]
struct CopyLink(String);
/// Головы людей в углу: кто в подвале и кто отметился. Хранит, по какому составу построены.
#[derive(Component, Clone)]
struct HudHeads(Vec<(u8, u8, bool)>);
#[derive(Component, Clone)]
struct HeadFace(u8);
/// Значки, которые то видны, то нет.
#[derive(Component, Clone, Copy, PartialEq)]
enum Mark {
    /// Значок на плашке кода: «копировать» (false) или «скопировано» (true).
    Copy(bool),
    /// Подсказка «бегать / толкнуть» — до первых шагов и первого нажатия.
    Keys,
    /// На голове в углу: отметился, плохая связь, свернул игру.
    Tick(u8),
    Lag(u8),
    Away(u8),
}

/// Сколько ещё показывать «скопировано» на плашке кода.
#[derive(Resource, Default, Clone)]
struct Copied(f32);
/// Игрок уже бегал и нажимал действие: подсказка клавиш больше не нужна.
#[derive(Resource, Default, Clone)]
struct Learned(bool, bool);

/// Вывеска над предметом подвала: мировая точка, куда её прибить.
#[derive(Component, Clone)]
struct Pin(Vec2);

/// Вывеска «во двор» и отсчёт — над дверью.
fn pin_signs(cams: Query<(&Camera, &GlobalTransform)>, ui_scale: Res<UiScale>, mut pins: Query<(&Pin, &mut Node)>) {
    let Ok((cam, cgt)) = cams.single() else { return };
    let k = ui_scale.0.max(0.01);
    for (pin, mut node) in &mut pins {
        if let Ok(v) = cam.world_to_viewport(cgt, pin.0.extend(0.0)) {
            node.left = Val::Px(v.x / k);
            node.top = Val::Px(v.y / k);
        }
    }
}

/// Значок поверх угла головы: `at` — (left, top, right, bottom), заданные стороны в пикселях.
fn corner(at: [Option<f32>; 4], size: f32, display: Display) -> Node {
    let v = |x: Option<f32>| x.map(Val::Px).unwrap_or(Val::Auto);
    Node {
        position_type: PositionType::Absolute,
        left: v(at[0]),
        top: v(at[1]),
        right: v(at[2]),
        bottom: v(at[3]),
        width: Val::Px(size),
        height: Val::Px(size),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        display,
        ..default()
    }
}

fn spawn_hud(commands: &mut Commands, net: &Net) {
    let scope = DespawnOnExit(AppState::Lobby);
    let abs = |left: Option<f32>, right: Option<f32>, top: Option<f32>, bottom: Option<f32>| Node {
        position_type: PositionType::Absolute,
        left: left.map(Val::Px).unwrap_or(Val::Auto),
        right: right.map(Val::Px).unwrap_or(Val::Auto),
        top: top.map(Val::Px).unwrap_or(Val::Auto),
        bottom: bottom.map(Val::Px).unwrap_or(Val::Auto),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(10.0),
        ..default()
    };
    // слева сверху: код комнаты жёлтой плашкой и, пока не освоился, клавиши
    commands.spawn((abs(Some(16.0), None, Some(14.0), None), scope.clone(), HudHead)).with_children(|p| {
        if net.online {
            let link = crate::net::ws::invite_link(&net.code);
            let mut chip = p.spawn((
                Node { padding: UiRect::axes(Val::Px(10.0), Val::Px(3.0)), align_self: AlignSelf::FlexStart, ..hbox(8.0) },
                UiTransform { rotation: Rot2::degrees(-2.0), ..default() },
                BackgroundColor(T_GOLD),
                Outline::new(Val::Px(2.0), Val::ZERO, T_INK),
                BoxShadow::new(T_INK, Val::Px(3.0), Val::Px(3.0), Val::ZERO, Val::ZERO),
            ));
            chip.with_children(|p| {
                p.spawn(big(net.code.clone(), 22.0, T_INK));
                if link.is_some() {
                    p.spawn((Ico(Icon::Copy, T_INK), Node { position_type: PositionType::Relative, ..corner([None; 4], 20.0, Display::Flex) }, Mark::Copy(false)));
                    p.spawn((tick(24.0), Mark::Copy(true)));
                }
            });
            if let Some(link) = link {
                chip.insert(CopyLink(link));
            }
        }
        p.spawn((scrap_box(6.0), Scrap, Mark::Keys)).with_children(|p| {
            p.spawn(cue(Press::Do(Ctl::Move)));
            p.spawn(Node { width: Val::Px(10.0), ..default() });
            p.spawn(cue(Press::Do(Ctl::Action)));
            p.spawn(ico(Icon::Push, 26.0, Color::WHITE));
        });
    });
    // счёт — только после первого гола
    commands.spawn((Node { width: Val::Percent(100.0), align_items: AlignItems::Center, ..abs(Some(0.0), None, Some(12.0), None) }, scope.clone())).with_child((hud_title("", 36.0, HUD_TEXT), HudScore));
    // справа сверху: головы людей
    commands.spawn((Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(12.0), ..abs(None, Some(18.0), Some(16.0), None) }, HudHeads(vec![]), scope.clone()));
    commands
        .spawn((Node { width: Val::Percent(100.0), align_items: AlignItems::Center, ..abs(Some(0.0), None, None, Some(14.0)) }, scope.clone()))
        .with_child((hud_text("", SMALL, HUD_ACCENT), HudToast));
    // над дверью: стрелка во двор, выше — отсчёт
    let pinned = |at: Vec2| (Node { position_type: PositionType::Absolute, ..default() }, UiTransform { translation: Val2::percent(-50.0, -50.0), rotation: Rot2::degrees(-3.0), ..default() }, Pin(at), scope.clone());
    commands
        .spawn((pinned(Vec2::new(119.0, 24.0)), BackgroundColor(T_GOLD), Outline::new(Val::Px(2.0), Val::ZERO, T_INK), BoxShadow::new(T_INK, Val::Px(3.0), Val::Px(3.0), Val::ZERO, Val::ZERO)))
        .insert(Node { position_type: PositionType::Absolute, padding: UiRect::axes(Val::Px(10.0), Val::Px(3.0)), ..default() })
        .with_child(ico(Icon::Next, 18.0, T_INK));
    commands.spawn(pinned(Vec2::new(119.0, 48.0))).with_child((hud_title("", 72.0, HUD_ACCENT), DoorCount));
    // под ногами на обрывке бумаги: не закрывает то, у чего стоишь (зеркало, доску), читается на любом фоне
    commands.spawn((
        Node { position_type: PositionType::Absolute, ..scrap_box(8.0) },
        UiTransform::from_rotation(Rot2::degrees(-1.5)),
        Scrap,
        Visibility::Hidden,
        GlobalZIndex(5),
        HudHint,
        scope,
    ))
    .with_children(|p| {
        p.spawn((cue(Press::Do(Ctl::Action)), HintKey));
        p.spawn((ico(Icon::Check, 28.0, Color::WHITE), HintIcon));
    });
}

/// Что будет по «действию» там, где стоит игрок (в том же порядке, что в `LobbySim::step`). Нечего — None.
/// Значок того, что будет, и его цвет.
fn action_hint(sim: &LobbySim, p: &LPlayer) -> Option<(Icon, Color)> {
    let at = |q: Vec2| p.pos.distance(q) < NEAR;
    let whole = |i: Icon| (i, Color::WHITE);
    Some(if at(MIRROR) {
        whole(Icon::Hanger)
    } else if at(BOARD) {
        (Icon::Gear, T_INK)
    } else if LobbySim::at_door(p) {
        whole(if p.ready { Icon::Undo } else { Icon::Check })
    } else if at(FRIDGE) {
        whole(Icon::Bolt)
    } else if at(SWITCH) {
        // лампочка погаснет — серая
        (Icon::Bulb, if sim.dark { Color::WHITE } else { Color::srgb(0.5, 0.55, 0.6) })
    } else if LobbySim::on_mattress(p) {
        whole(Icon::Jump)
    } else if p.pos.distance(sim.ball) < 14.0 {
        whole(Icon::Ball)
    } else if sim.players.iter().any(|o| o.slot != p.slot && o.hop <= 0.3 && o.pos.distance(p.pos) < 18.0) {
        whole(Icon::Push)
    } else {
        return None;
    })
}

#[allow(clippy::too_many_arguments)]
fn hud(
    mut commands: Commands,
    sim: Res<LobbySim>,
    net: Res<Net>,
    time: Res<Time>,
    mut toast: ResMut<Toast>,
    heads: Query<(), With<HudHead>>,
    mut texts: Query<(&mut Text, Option<&HudScore>, Option<&HudToast>, Option<&DoorCount>), Without<NameTag>>,
    (mut hint_key, mut hint_icon): (Query<&mut Cue, With<HintKey>>, Query<&mut Ico, With<HintIcon>>),
    mut tags: Query<(Entity, &NameTag, &mut Node, &mut Text)>,
    mut hint_box: Query<(&mut Node, &mut Visibility, &bevy::ui::ComputedNode), (With<HudHint>, Without<NameTag>)>,
    (board, wardrobe): (Res<BoardUi>, Res<WardrobeUi>),
    cams: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    ui_scale: Res<UiScale>,
) {
    if heads.is_empty() {
        spawn_hud(&mut commands, &net);
    }
    toast.1 -= time.delta_secs();
    let me = sim.player(net.slot);
    let windows = board.open || wardrobe.open;
    let hint = me.filter(|p| !sim.go && !windows && p.stun <= 0.0).and_then(|p| action_hint(&sim, p));
    let count = if sim.all_ready() && !sim.go { (sim.door_t.ceil() as i32).to_string() } else { String::new() };
    if let Some((icon, color)) = hint {
        for mut i in &mut hint_icon {
            i.set_if_neq(Ico(icon, color));
        }
        // клавиша сама показывает, что её жмут; отметился — так и осталась утопленной
        let down = icon == Icon::Undo || time.elapsed_secs() % 1.7 > 1.5;
        for mut q in &mut hint_key {
            q.set_if_neq(Cue { down, ..*q });
        }
    }
    for (mut t, sc, to, dc) in &mut texts {
        let s = if sc.is_some() {
            if sim.score == [0, 0] { String::new() } else { format!("{} : {}", sim.score[1], sim.score[0]) }
        } else if to.is_some() {
            if toast.1 > 0.0 { toast.0.clone() } else { String::new() }
        } else if dc.is_some() {
            count.clone()
        } else {
            continue;
        };
        if t.0 != s {
            t.0 = s;
        }
    }
    // имена над головами: мировая точка → пиксели интерфейса
    let Ok((cam, cgt)) = cams.single() else { return };
    let k = ui_scale.0.max(0.01);
    for (mut node, mut vis, computed) in &mut hint_box {
        let Some(p) = me.filter(|_| hint.is_some()) else {
            *vis = Visibility::Hidden;
            continue;
        };
        *vis = Visibility::Inherited;
        let size = computed.size() * computed.inverse_scale_factor();
        let screen_h = cam.logical_viewport_size().map_or(720.0, |s| s.y) / k;
        // под кольцом у ног (без прыжка, чтобы не скакала); у нижнего края экрана — над именем
        let below = cam.world_to_viewport(cgt, Vec3::new(p.pos.x, p.pos.y - 3.0, 0.0)).ok().map(|v| (v, v.y / k + 2.0));
        let above = || cam.world_to_viewport(cgt, Vec3::new(p.pos.x, p.pos.y + LobbySim::hop_height(p) + 41.0, 0.0)).ok().map(|v| (v, v.y / k - size.y - 2.0));
        if let Some((v, top)) = below.filter(|(_, top)| top + size.y < screen_h - 2.0).or_else(above) {
            let width = cam.logical_viewport_size().map_or(1280.0, |s| s.x) / k;
            node.left = Val::Px((v.x / k - size.x / 2.0).clamp(4.0, (width - size.x - 4.0).max(4.0)));
            node.top = Val::Px(top);
        }
    }
    // над своим имени нет: его видно по контуру и стрелке
    for (e, tag, _, _) in &tags {
        if sim.player(tag.0).is_none() || tag.0 == net.slot {
            commands.entity(e).despawn();
        }
    }
    for p in sim.players.iter().filter(|p| p.slot != net.slot) {
        if !tags.iter().any(|(_, t, _, _)| t.0 == p.slot) {
            commands.spawn((
                Node { position_type: PositionType::Absolute, ..default() },
                UiTransform::from_translation(Val2::percent(-50.0, 0.0)),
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
            node.left = Val::Px(v.x / k);
            node.top = Val::Px(v.y / k);
        }
    }
}

/// Головы людей в углу. Состав сменился — построить заново; каждый кадр — кто отметился и как связь.
/// В одиночной игре голов нет: ждать некого.
#[allow(clippy::type_complexity)]
fn hud_heads(
    mut commands: Commands,
    art: Res<Art>,
    sim: Res<LobbySim>,
    net: Res<Net>,
    mut roots: Query<(Entity, &mut HudHeads)>,
    mut faces: Query<(&HeadFace, &mut ImageNode)>,
) {
    let host = sim.host();
    let want: Vec<(u8, u8, bool)> = if net.online { sim.players.iter().map(|p| (p.slot, p.character, Some(p.slot) == host)).collect() } else { vec![] };
    for (e, mut heads) in &mut roots {
        if heads.0 == want {
            continue;
        }
        heads.0 = want.clone();
        commands.entity(e).despawn_related::<Children>().with_children(|p| {
            for &(slot, character, host) in &want {
                let me = slot == net.slot;
                p.spawn((
                    art.face(character as usize),
                    Node { width: Val::Px(44.0), height: Val::Px(44.0), ..default() },
                    Outline::new(Val::Px(if me { 3.0 } else { 2.0 }), Val::ZERO, if me { CHALK } else { T_INK }),
                    HeadFace(slot),
                ))
                .with_children(|p| {
                    p.spawn((face_tick(44.0), Mark::Tick(slot)));
                    if host {
                        p.spawn((Ico(Icon::Star, T_GOLD), corner([Some(-8.0), Some(-8.0), None, None], 18.0, Display::Flex)));
                    }
                    p.spawn((Ico(Icon::Clock, T_RED), BackgroundColor(T_INK), corner([Some(-7.0), None, None, Some(-7.0)], 18.0, Display::None), Mark::Lag(slot)));
                    p.spawn((Ico(Icon::Pause, CHALK), corner([Some(11.0), Some(11.0), None, None], 22.0, Display::None), Mark::Away(slot)));
                });
            }
        });
    }
    for (f, mut img) in &mut faces {
        let ready = sim.player(f.0).is_some_and(|p| p.ready);
        let away = net.pings.iter().any(|x| x.0 == f.0 && x.1 == u16::MAX);
        let c = if away { Color::srgba(0.35, 0.35, 0.35, 0.8) } else if ready { Color::WHITE } else { Color::srgba(0.62, 0.62, 0.62, 0.7) };
        if img.color != c {
            img.color = c;
        }
    }
}

/// Значки, которые то видны, то нет: «скопировано», клавиши, значки на головах.
fn paint_marks(
    sim: Res<LobbySim>,
    net: Res<Net>,
    time: Res<Time>,
    mut copied: ResMut<Copied>,
    mut learned: ResMut<Learned>,
    mut marks: Query<(&Mark, &mut Node)>,
) {
    copied.0 -= time.delta_secs();
    let me = sim.player(net.slot);
    if let Some(p) = me {
        learned.0 |= p.moving;
        learned.1 |= p.cd > 0.0;
    }
    let ping = |slot: u8| net.pings.iter().find(|x| x.0 == slot).map_or(0, |x| x.1);
    for (m, mut node) in &mut marks {
        let on = match *m {
            Mark::Copy(done) => (copied.0 > 0.0) == done,
            Mark::Keys => !(learned.0 && learned.1),
            Mark::Tick(s) => sim.player(s).is_some_and(|p| p.ready),
            Mark::Lag(s) => (150..u16::MAX).contains(&ping(s)),
            Mark::Away(s) => ping(s) == u16::MAX,
        };
        let d = if on { Display::Flex } else { Display::None };
        if node.display != d {
            node.display = d;
        }
    }
}

/// Свет из двери, пока идёт отсчёт.
#[derive(Component, Clone)]
struct DoorGlow;

fn door_glow(sim: Res<LobbySim>, time: Res<Time>, mut glow: Query<(&mut Sprite, &mut Visibility), With<DoorGlow>>) {
    for (mut s, mut v) in &mut glow {
        let on = sim.all_ready() && !sim.go;
        *v = if on { Visibility::Visible } else { Visibility::Hidden };
        s.color = s.color.with_alpha(0.25 + 0.12 * (time.elapsed_secs() * 6.0).sin());
    }
}

fn copy_link(mouse: Res<ButtonInput<MouseButton>>, touches: Res<Touches>, buttons: Query<(&CopyLink, &bevy::ui::RelativeCursorPosition)>, mut copied: ResMut<Copied>) {
    if !(mouse.just_pressed(MouseButton::Left) || touches.any_just_pressed()) {
        return;
    }
    for (link, at) in &buttons {
        if at.cursor_over() {
            crate::net::ws::copy(&link.0);
            copied.0 = 2.0;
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
    mut settings: Option<ResMut<Settings>>,
    roots: Query<Entity, With<BoardRoot>>,
    mut texts: Query<(&mut Text, Option<&BoardValue>, Option<&BoardNote>)>,
    mut sfx: MessageWriter<Sfx>,
) {
    let host = sim.host() == Some(net.slot);
    let me = sim.player(net.slot);
    // свой вид запоминаем: в следующий раз придёшь таким же (и после перезапуска — в настройках)
    if let Some(p) = me {
        if (lobby.character, lobby.hat) != (p.character as usize, p.hat as usize) {
            lobby.character = p.character as usize;
            lobby.hat = p.hat as usize;
            if let Some(s) = settings.as_mut() {
                s.look = crate::art::look_key(lobby.character, lobby.hat);
            }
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
                    p.spawn(title("Доска объявлений", 32.0));
                    for (i, l) in B_LABELS.iter().enumerate() {
                        spinner_row(p, B0 + i, l);
                    }
                    p.spawn((text_center("", SMALL, PANEL_DIM), BoardNote));
                    row_button(p, B0 + B_ROWS - 1, "Закрыть", 32.0);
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
    p.spawn(setting_row(row, 6.0)).with_children(|p| {
        p.spawn((text(label, SMALL, CHALK), RowText(row, CHALK), Node { width: Val::Px(180.0), flex_shrink: 0.0, ..default() }));
        p.spawn(grow());
        p.spawn((text_center("◀", SMALL, CHALK), RowText(row, CHALK), Hot(row, Act::Left), Node { width: Val::Px(28.0), ..default() }));
        p.spawn((text_center("", SMALL, CHALK), RowText(row, CHALK), BoardValue(row), Hot(row, Act::Right), Node { width: Val::Px(260.0), ..default() }));
        p.spawn((text_center("▶", SMALL, CHALK), RowText(row, CHALK), Hot(row, Act::Right), Node { width: Val::Px(28.0), ..default() }));
    });
}

// ================================================================= гардероб

/// Ряды гардероба (чушпаны, шапки) — с 300, чтобы не путаться с доской и меню паузы.
const W0: usize = 300;
/// Масштаб спрайта в зеркале и в клетках.
const BIG: f32 = 8.0;
const SMALL_K: f32 = 3.0;
/// Прыжок при смене чушпана — как `Anim::Win`, кадр 0,13 с.
const HOP: [f32; 10] = [0., 3., 5., 6., 6., 5., 3., 0., 0., 0.];
const GLASS: Color = Color::srgb(0.55, 0.72, 0.80);
const ROW_BG: Color = Color::srgba(0.35, 0.64, 0.62, 0.22);

/// Окно гардероба у зеркала (у каждого своё).
#[derive(Resource, Default, Clone)]
pub struct WardrobeUi {
    pub open: bool,
    /// Свой выбор: в окне виден сразу, в подвал идёт командой `Cmd::Look`.
    draft: (u8, u8),
    left: bool,
    /// Сколько идёт прыжок после смены чушпана (< 0 — стоит).
    hop: f32,
    /// Что нарисовано: ряд, выбор, поворот, чужие чушпаны с номером цвета. Другое — окно собирается заново.
    shown: Option<(usize, (u8, u8), bool, Vec<(u8, usize)>)>,
}

#[derive(Component, Clone)]
struct WardrobeRoot;
/// Плакат окна: клик мимо него закрывает гардероб.
#[derive(Component, Clone)]
#[require(bevy::ui::RelativeCursorPosition)]
struct WardrobePanel;
/// Чушпан в зеркале: подпрыгивает и дышит.
#[derive(Component, Clone)]
struct WardrobeFigure;

#[allow(clippy::too_many_arguments)]
fn wardrobe(
    mut commands: Commands,
    (input, paused, board): (Res<crate::flow::MenuInput>, Res<crate::flow::Paused>, Res<BoardUi>),
    (mouse, touches): (Res<ButtonInput<MouseButton>>, Res<Touches>),
    (art, time, sim, net): (Res<Art>, Res<Time>, Res<LobbySim>, Res<Net>),
    mut ui: ResMut<WardrobeUi>,
    mut sel: ResMut<Sel>,
    mut out: ResMut<Outbox>,
    roots: Query<Entity, With<WardrobeRoot>>,
    panels: Query<&bevy::ui::RelativeCursorPosition, With<WardrobePanel>>,
    mut figure: Query<&mut Node, With<WardrobeFigure>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Some(me) = sim.player(net.slot) else { return };
    if !ui.open {
        let near = me.pos.distance(MIRROR) < NEAR && me.stun <= 0.0;
        if !(near && input.confirm && !paused.0 && !board.open) {
            return;
        }
        *ui = WardrobeUi { open: true, draft: (me.character, me.hat), left: me.face_left, hop: -1.0, shown: None };
        sel.0 = W0;
        sfx.write(Sfx::Click);
    } else {
        let click = mouse.just_pressed(MouseButton::Left) || touches.any_just_pressed();
        if input.confirm || input.back || (click && !panels.iter().any(|r| r.cursor_over())) {
            ui.open = false;
            for e in &roots {
                commands.entity(e).despawn();
            }
            return;
        }
        if !(W0..W0 + 2).contains(&sel.0) {
            sel.0 = W0;
        }
        if input.up || input.down {
            sel.0 = if sel.0 == W0 { W0 + 1 } else { W0 };
            sfx.write(Sfx::Click);
        }
        let chars = sel.0 == W0;
        let (n, cur) = if chars { (CHARACTERS.len(), ui.draft.0) } else { (HATS.len(), ui.draft.1) };
        let d = input.right as i32 - input.left as i32;
        let to = match input.pick {
            Some(i) => Some(i.min(n - 1) as u8),
            None if d != 0 => Some((cur as i32 + d).rem_euclid(n as i32) as u8),
            None => None,
        };
        if let Some(to) = to.filter(|&t| t != cur) {
            if chars {
                // поворачивается туда, куда листаешь
                ui.left = if d != 0 { d < 0 } else { to < cur };
                ui.draft.0 = to;
                ui.hop = 0.0;
            } else {
                ui.draft.1 = to;
            }
            // звук и искры — когда подвал применит команду (`Fx::Mirror`)
            out.0.push(Cmd::Look { character: ui.draft.0, hat: ui.draft.1 });
        }
    }
    // чушпан в зеркале: прыжок после смены, иначе дышит, как `Anim::Idle`
    if ui.hop >= 0.0 {
        ui.hop += time.delta_secs();
        if ui.hop >= 1.3 {
            ui.hop = -1.0;
        }
    }
    let up = if ui.hop >= 0.0 { HOP[(ui.hop / 0.13) as usize % 10] } else if (time.elapsed_secs() / 0.13) as u32 % 8 < 4 { 0.0 } else { -1.0 };
    for mut n in &mut figure {
        n.top = Val::Px(-up * BIG);
    }
    let others: Vec<(u8, usize)> = sim.players.iter().enumerate().filter(|(_, p)| p.slot != net.slot).map(|(i, p)| (p.character, i)).collect();
    let key = (sel.0, ui.draft, ui.left, others);
    if ui.shown.as_ref() == Some(&key) {
        return;
    }
    // ponytail: окно (~60 узлов) собирается заново на каждый шаг — дёшево и без рассинхрона рамок
    for e in &roots {
        commands.entity(e).despawn();
    }
    let (row, c, h, left) = (sel.0 - W0, ui.draft.0 as usize, ui.draft.1 as usize, ui.left);
    let mine = sim.players.iter().position(|p| p.slot == net.slot).unwrap_or(0);
    let others = &key.3;
    commands.spawn((root_center(), WardrobeRoot, Modal(15), GlobalZIndex(15), DespawnOnExit(AppState::Lobby), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)))).with_children(|p| {
        p.spawn((panel(760.0), WardrobePanel)).with_children(|p| {
            p.spawn(hbox(24.0)).with_children(|p| {
                // зеркало, под ним кто это: размеры постоянные, имя и выбор ничего не двигают
                p.spawn(Node { width: Val::Px(200.0), flex_shrink: 0.0, flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(6.0), ..default() }).with_children(|p| {
                    p.spawn((
                        Node { width: Val::Px(176.0), height: Val::Px(232.0), border: UiRect::all(Val::Px(6.0)), padding: UiRect::bottom(Val::Px(8.0)), justify_content: JustifyContent::Center, align_items: AlignItems::FlexEnd, ..default() },
                        BackgroundColor(GLASS),
                        BorderColor::all(INK),
                    ))
                    .with_children(|p| {
                        p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(12.0), top: Val::Px(14.0), width: Val::Px(8.0), height: Val::Px(60.0), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.35))));
                        look_node(p, &art, (c, h), BIG, HAT_ROOM, left, Some(palette::player_color(mine)), WardrobeFigure);
                    });
                    p.spawn((text_center(CHARACTERS[c].name, 32.0, CHALK), Node { height: Val::Px(34.0), ..default() }));
                    p.spawn(text_center(CHARACTERS[c].kind, SMALL, PANEL_DIM));
                });
                // чушпаны и шапки; шапки — на своём чушпане, видно, как сядет
                p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(10.0), ..default() }).with_children(|p| {
                    wardrobe_row(p, 0, row == 0, (6, Vec2::new(60.0, 60.0)), CHARACTERS.len(), c, |p, i| {
                        p.spawn((art.face(i), Node { width: Val::Px(54.0), height: Val::Px(54.0), ..default() }));
                        // чужой чушпан: квадратик цвета того игрока
                        for (k, &(_, j)) in others.iter().filter(|o| o.0 as usize == i).enumerate() {
                            p.spawn((
                                Node { position_type: PositionType::Absolute, top: Val::Px(1.0), right: Val::Px(1.0 + k as f32 * 10.0), width: Val::Px(12.0), height: Val::Px(12.0), border: UiRect::all(Val::Px(2.0)), ..default() },
                                BackgroundColor(palette::player_color(j)),
                                BorderColor::all(INK),
                            ));
                        }
                    });
                    wardrobe_row(p, 1, row == 1, (4, Vec2::new(92.0, 84.0)), HATS.len(), h, |p, i| look_node(p, &art, (c, i), SMALL_K, HAT_ROOM, false, None, ()));
                });
            });
            hints(p, &[(Press::Nav("←→"), "листать"), (Press::Nav("↑↓"), "ряд"), (Press::Do(Ctl::Action), "готово")]);
        });
    });
    ui.shown = Some(key);
}

#[derive(Component, Clone)]
struct WardrobeCell(bool);

fn hover_wardrobe(mut cells: Query<(&WardrobeCell, &bevy::ui::RelativeCursorPosition, &mut BorderColor)>) {
    for (cell, cursor, mut border) in &mut cells {
        let color = if cell.0 { T_ORANGE } else if cursor.cursor_over() { T_MINT } else { Color::NONE };
        border.set_if_neq(BorderColor::all(color));
    }
}

/// Ряд гардероба: ◀ сетка клеток ▶. Выбранная клетка в оранжевой рамке; размеры от выбора не зависят.
fn wardrobe_row(p: &mut ChildSpawnerCommands, row: usize, active: bool, (cols, cell): (u16, Vec2), n: usize, chosen: usize, mut fill: impl FnMut(&mut ChildSpawnerCommands, usize)) {
    let id = W0 + row;
    let ink = if active { CHALK } else { PANEL_DIM };
    p.spawn((Node { padding: UiRect::all(Val::Px(6.0)), border: UiRect::all(Val::Px(2.0)), ..hbox(6.0) }, BackgroundColor(if active { ROW_BG } else { Color::NONE }), BorderColor::all(if active { PANEL_LINE } else { Color::NONE })))
        .with_children(|p| {
            p.spawn((text_center("◀", 32.0, ink), Hot(id, Act::Left), Node { width: Val::Px(32.0), ..default() }));
            p.spawn(Node { display: Display::Grid, grid_template_columns: RepeatedGridTrack::px(cols, cell.x), row_gap: Val::Px(4.0), column_gap: Val::Px(4.0), ..default() }).with_children(|p| {
                for i in 0..n {
                    let on = i == chosen;
                    p.spawn((
                        Node { width: Val::Px(cell.x), height: Val::Px(cell.y), border: UiRect::all(Val::Px(3.0)), justify_content: JustifyContent::Center, align_items: AlignItems::FlexEnd, ..default() },
                        BackgroundColor(if on { PANEL_KEY } else { Color::NONE }),
                        BorderColor::all(if on { T_ORANGE } else { Color::NONE }),
                        Hot(id, Act::Pick(i)),
                        OwnLook,
                        WardrobeCell(on),
                    ))
                    .with_children(|p| fill(p, i));
                }
            });
            p.spawn((text_center("▶", 32.0, ink), Hot(id, Act::Right), Node { width: Val::Px(32.0), ..default() }));
        });
}

/// Чушпан в шапке из картинок интерфейса: спрайт ×`k`, сверху запас `room` пикселей под шапку, ноги внизу.
#[allow(clippy::too_many_arguments)]
/// Чушпан в шапке для интерфейса: `k` — масштаб (px на пиксель старой сетки 16×16), `room` — запас сверху под шапку.
fn look_node(p: &mut ChildSpawnerCommands, art: &Art, (ch, hat): (usize, usize), k: f32, room: i32, left: bool, ring: Option<Color>, extra: impl Bundle) {
    let side = 16.0 * k * 1.3;
    let u = side / crate::art::CELL;
    let top = room as f32 * k * 0.5;
    let (fx, fy) = (side * 0.5, top + side * 307.0 / 320.0);
    let below = if ring.is_some() { 3.2 * u } else { 0.0 };
    let at = |x: f32, y: f32, w: f32, h: f32| Node { position_type: PositionType::Absolute, left: Val::Px(x), top: Val::Px(y), width: Val::Px(w), height: Val::Px(h), ..default() };
    p.spawn((Node { width: Val::Px(side), height: Val::Px(fy + below), flex_shrink: 0.0, ..default() }, extra)).with_children(|p| {
        if let Some(c) = ring {
            let (w, h) = (18.0 * u, 6.2 * u);
            p.spawn((ImageNode::new(art.ring_hd.clone()).with_color(c), at(fx - w / 2.0, fy - h / 2.0, w, h)));
        }
        p.spawn((ImageNode { flip_x: left, ..art.figure(ch, crate::art::frame::IDLE) }, at(0.0, top, side, side)));
        for (cell, z) in crate::art::hat_layers(hat) {
            let (o, rot, w) = crate::art::hat_pose(ch, hat, crate::art::frame::IDLE, left);
            let size = w * u;
            let (ax, ay) = (fx + o.x * u, fy - o.y * u);
            p.spawn((
                ImageNode { flip_x: left, ..art.prop_node(Sheet::Hats, cell) },
                at(ax - size / 2.0, ay - size / 2.0, size, size),
                ZIndex(if z < 0.0 { -1 } else { 1 }),
                UiTransform::from_rotation(Rot2::radians(-rot)),
            ));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn joined(slot: u8) -> Joined {
        Joined { slot, name: format!("игрок{slot}"), character: slot, hat: 0 }
    }

    #[test]
    fn shove_points_at_victim_and_respects_cooldown() {
        let mut sim = LobbySim::new(Night::default());
        sim.join(&joined(0));
        sim.join(&joined(1));
        sim.players[0].pos = Vec2::new(60.0, -50.0);
        sim.players[1].pos = Vec2::new(48.0, -50.0);
        let push = |slot| Intent { action: slot == 0, ..default() };
        let fx = sim.step(push, 1.0 / 60.0);
        assert!(fx.contains(&Fx::Push { slot: 0, dir: Vec2::NEG_X, hit: true }));
        assert!(sim.players[1].vel.x < 0.0);
        assert!(!sim.step(push, 1.0 / 60.0).iter().any(|e| matches!(e, Fx::Push { .. })));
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
        // гардероб: плохие номера обрезаются, повтор и чужой слот ничего не меняют, снимок помнит вид
        let at = a.player(3).unwrap().pos;
        assert_eq!(a.look(3, 200, 200), Some(at));
        let p = a.player(3).unwrap();
        assert_eq!((p.character, p.hat), (CHARACTERS.len() as u8 - 1, HATS.len() as u8 - 1));
        assert_eq!(a.look(3, 200, 200), None);
        assert_eq!(a.look(9, 1, 1), None);
        assert_eq!(LobbySim::decode(&a.encode()).unwrap(), a);
        // у зеркала «действие» больше не переодевает: окно открывается у самого игрока
        let mut m = LobbySim::new(Night::default());
        m.join(&joined(1));
        m.players[0].pos = MIRROR - Vec2::Y * 8.0;
        let before = (m.players[0].character, m.players[0].hat);
        m.step(|_| Intent { action: true, alt: true, ..default() }, 1.0 / 60.0);
        assert_eq!((m.players[0].character, m.players[0].hat), before);
        // просто стоять у двери — не отметка
        let mut d = LobbySim::new(Night::default());
        d.join(&joined(1));
        d.join(&joined(2));
        d.join(&joined(3));
        for p in &mut d.players {
            p.pos = Vec2::new(122.0, -24.0);
        }
        let idle = |_| Intent::default();
        for _ in 0..(COUNTDOWN * 60.0) as usize + 2 {
            d.step(idle, 1.0 / 60.0);
        }
        assert!(!d.go);
        // нажали у двери — отмечены; первый ушёл к мячу и толкнули его — отметка на месте
        let fx = d.step(|s| Intent { action: s != 3, ..default() }, 1.0 / 60.0);
        assert_eq!(fx.iter().filter(|e| matches!(e, Fx::Ready(_, true))).count(), 2);
        assert!(d.players[0].ready && d.players[1].ready && !d.players[2].ready);
        for _ in 0..60 {
            d.step(|s| Intent { mv: if s == 1 { Vec2::NEG_X } else { Vec2::ZERO }, ..default() }, 1.0 / 60.0);
        }
        assert!(!LobbySim::at_door(&d.players[0]) && d.players[0].ready);
        d.players[0].vel = Vec2::new(-150.0, 0.0);
        d.players[0].stun = 0.8;
        // ушёл неотмеченный — отсчёт по оставшимся, снимок помнит отметки
        d.leave(3);
        assert_eq!(LobbySim::decode(&d.encode()).unwrap(), d);
        for _ in 0..(COUNTDOWN * 60.0) as usize - 10 {
            d.step(idle, 1.0 / 60.0);
        }
        assert!(!d.go && d.players[0].ready);
        // второй передумал у двери — отсчёт заново; отметился снова — дотикал
        d.step(|s| Intent { action: s == 2, ..default() }, 1.0 / 60.0);
        assert!(!d.players[1].ready && d.door_t == COUNTDOWN);
        d.players[1].cd = 0.0;
        d.step(|s| Intent { action: s == 2, ..default() }, 1.0 / 60.0);
        for _ in 0..(COUNTDOWN * 60.0) as usize + 2 {
            d.step(idle, 1.0 / 60.0);
        }
        assert!(d.go);
        assert_eq!(d.host(), Some(1));
        // новичок не отмечен; после ночи отметки сброшены
        d.regroup();
        assert!(d.players.iter().all(|p| !p.ready));
        // гол: мяч в левых воротах
        let mut g = LobbySim::new(Night::default());
        g.ball = Vec2::new(-146.0, -52.0);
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
    r.comp::<Pin>();
    r.comp::<Glow>();
    r.comp::<NameTag>();
    r.comp::<BallSprite>();
    r.comp::<Dark>();
    r.comp::<LampLight>();
    r.comp::<HudScore>();
    r.comp::<HudToast>();
    r.comp::<HudHead>();
    r.comp::<CopyLink>();
    r.comp::<HudHeads>();
    r.comp::<HeadFace>();
    r.comp::<Mark>();
    r.comp::<DoorCount>();
    r.comp::<DoorGlow>();
    r.comp::<BoardRoot>();
    r.comp::<BoardValue>();
    r.comp::<BoardNote>();
    r.comp::<HudHint>();
    r.comp::<HintKey>();
    r.comp::<HintIcon>();
    r.comp::<ReadyMark>();
    r.comp::<Reflection>();
    r.comp::<WardrobeCell>();
    r.comp::<WardrobeRoot>();
    r.comp::<WardrobePanel>();
    r.comp::<WardrobeFigure>();
    r.res::<WardrobeUi>();
    r.res::<LobbySim>();
    r.res::<LobbyFx>();
    r.res::<BoardUi>();
    r.res::<Toast>();
    r.res::<Copied>();
    r.res::<Learned>();
}
