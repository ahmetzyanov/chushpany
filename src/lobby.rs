//! Подвал — лобби-локация, и тир за стеной. Пока все собираются: мяч и ворота из ящиков, толкотня, шина-батут,
//! зеркало-гардероб (чушпаны и шапки), холодильник с пивом, вентиль гасит свет, доска объявлений
//! с настройками ночи. В тире — любое оружие: из него бьют банки, мишени и друг друга, где угодно. Убитый лежит
//! `LIE` секунд, встаёт на том же месте и ещё `SAFE` секунд неуязвим. Ночь начинается, когда все отметятся у двери во двор.
//!
//! За левой стеной — подземный паркинг: случайные машины, в любую можно сесть и поехать.
//!
//! Смотрят из глаз (V — со стороны), ходят и стреляют, как в «Стрелке»: `Moves` и `Arms` — её же.
//! Где что стоит — `plan.rs`, как выглядит — `room.rs`, камера и экран — `view.rs`; машины — `parking.rs` и `cars.rs`.
//!
//! Всё состояние подвала — ресурс `LobbySim`, шаг `LobbySim::step` — чистая функция от нажатий:
//! у всех игроков по сети подвал считается одинаково, новичку его отдают снимком (`encode`).
use std::f32::consts::PI;

use bevy::prelude::*;

use crate::art::{Art, Sheet, CHARACTERS, HAT_ROOM, HATS};
use crate::audio::{Sfx, SfxAt};
use crate::clay::doll::Blow;
use crate::common::*;
use crate::effects::{Effect, Held};
use crate::emote::{Gesture, Play};
use crate::flow::{AppState, Config, LobbySettings, StartMatch, StateTimer, plural};
use crate::minigames::{
    balkon::{BODY, pierce, view::{bullet, flat_off}},
    hit::{Capsule, History, Target, Trace},
    moves::{Act as Gait, Beat, Moves, RAISE, SPEED, SPRINT},
    paintball::{look_dir, shove, strike, unpack, wrap},
    weapons::Arms,
    yard::{Bits, GOLD, rgb},
};
use crate::net::proto::{Cmd, Joined, MAX_PLAYERS, R, W};
use crate::net::{Net, Outbox, TickIn};
use crate::palette;
use crate::settings::{Ctl, Settings};
use crate::ui::*;
use plan::{CEIL, CELLAR, GOAL, GROUND, SOLIDS, Spot, TARGETS, TYRE};

mod cars;
mod garage;
mod leaf;
mod parking;
mod plan;
mod room;
mod street;
mod view;

/// Куда встают пришедшие: у лестницы, лицом в подвал.
const SPAWN: Vec2 = Vec2::new(60.0, -22.0);
const SPAWN_YAW: f32 = 3.45;
const BALL_START: Vec3 = Vec3::new(0.0, -60.0, BALL_R);
pub(crate) const BALL_R: f32 = 3.7;
const COUNTDOWN: f32 = 3.0;
/// Жизней, как в «Стрелке»; не задевали `HEAL` секунд — снова все.
const HP: u8 = 3;
const HEAL: f32 = 5.0;
/// Сколько после пули экран красный.
const SORE: f32 = 0.3;
/// Сколько убитый лежит и сколько потом неуязвим.
const LIE: f32 = 2.0;
const SAFE: f32 = 5.0;
/// Нож: докуда достаёт и насколько прощает промах вбок.
const BLADE: f32 = 24.0;
const ARC: f32 = 0.3;
/// По диагонали паркинга с запасом.
const FAR: f32 = 1700.0;

// ================================================================= состояние

/// Настройки ночи с доски объявлений. Режимов два: ночь мини-игр и «Не глуши» — один заезд, для него
/// остальные строки ничего не значат.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Night {
    pub bots: u8,
    /// 0 сонные, 1 бодрые, 2 злые.
    pub difficulty: u8,
    pub rounds: u8,
    pub repeats: u8,
    /// «Не глуши» вместо мини-игр.
    pub van: bool,
}

impl Default for Night {
    fn default() -> Self {
        // темп ночи (docs/TEMPO.html): 6 испытаний по 2 раунда — ~13 минут
        Night { bots: 5, difficulty: 1, rounds: 6, repeats: 2, van: false }
    }
}

/// Слоты ботов — с этого: на сервере таких нет.
const BOT: u8 = 100;
/// Бот бродит вполшага.
const AMBLE: f32 = 0.5;

/// Случайная доля 0..1: одинаковая у всех, кто считает этот подвал.
fn dice(luck: &mut u32) -> f32 {
    *luck ^= *luck << 13;
    *luck ^= *luck >> 17;
    *luck ^= *luck << 5;
    (*luck >> 8) as f32 / (1 << 24) as f32
}

/// Ботов не больше, чем мест в подвале без хозяина.
pub const MAX_BOTS: u8 = (MAX_PLAYERS - 1) as u8;

impl Night {
    /// Ботов на самом деле: всего игроков от 2 до `MAX_PLAYERS`. В фургон боты не садятся.
    pub fn bots_for(&self, humans: usize) -> usize {
        if self.van {
            return 0;
        }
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
    /// Как быстро идёт на самом деле.
    go: Vec2,
    /// Взгляд: поворот (0 — вдоль x, против часовой) и наклон.
    look: Vec2,
    m: Moves,
    history: History,
    guarded_hits: u32,
    /// Лежит от толчка, бежит от банки из холодильника, неуязвим после подъёма.
    pub held: Held,
    /// Перезарядка действия.
    pub cd: f32,
    /// Последнее движение (для анимации у всех одинаково).
    pub moving: bool,
    /// Отметился у двери: готов идти во двор. Дальше ходит где хочет, толчки отметку не снимают.
    pub ready: bool,
    arms: Arms,
    /// Что взял в тире — биты: основной, пистолет, нож. Держит ли сейчас в лапах, или убрал.
    own: u8,
    up: bool,
    /// Щёлкнул на бегу: выстрелит, когда опустит ствол.
    cue: bool,
    /// Сколько прошло с последнего выстрела.
    shot: f32,
    hp: u8,
    /// Сколько ещё заживает.
    sore: f32,
    /// Убит: сколько ещё лежит.
    dead: f32,
    /// Чем свалило: от этого падает тело.
    blow: Blow,
    /// Сколько раз попал и сколько из них в голову: по счётчикам вспыхивает метка у прицела.
    hits: u32,
    heads: u32,
    /// Бот: куда бредёт, сколько ещё на это даёт и сколько ещё стоит.
    goal: Vec2,
    legs: f32,
    rest: f32,
}

impl LPlayer {
    pub fn bot(&self) -> bool {
        self.slot >= BOT
    }
    /// Бот бродит: выбрал точку, дошёл, постоял. Возвращает шаг, как `unpack`: вбок и вперёд от взгляда.
    fn stroll(&mut self, luck: &mut u32, dt: f32) -> Vec2 {
        if self.rest > 0.0 {
            self.rest -= dt;
            return Vec2::ZERO;
        }
        if self.legs <= 0.0 {
            // по одной точке за такт, пока к ней не найдётся прямая дорога
            let room = plan::STROLL[(dice(luck) < 0.3) as usize];
            let at = room.min + room.size() * Vec2::new(dice(luck), dice(luck));
            let far = at.distance(self.pos);
            if far > 25.0 && plan::clear(self.pos, at) {
                (self.goal, self.legs) = (at, far / (SPEED * AMBLE) + 1.5);
            }
            return Vec2::ZERO;
        }
        self.legs -= dt;
        let to = self.goal - self.pos;
        let turn = wrap(to.y.atan2_x(to.x) - self.look.x);
        self.look = Vec2::new(wrap(self.look.x + turn.clamp(-4.0 * dt, 4.0 * dt)), 0.0);
        if to.length() < 6.0 || self.legs <= 0.0 {
            (self.legs, self.rest) = (0.0, 0.4 + dice(luck) * 4.0);
        }
        if turn.abs() < 0.5 { Vec2::Y * AMBLE } else { Vec2::ZERO }
    }
    fn eye(&self) -> Vec3 {
        self.m.eye(self.pos, self.look.x)
    }
    fn ahead(&self) -> Vec2 {
        Vec2::new(self.look.x.cos_x(), self.look.x.sin_x())
    }
    /// Опора фигуры и её рост. Наклон учитывается в общей позе.
    fn body(&self) -> (Vec3, f32) {
        (self.pos.extend(self.m.z), self.m.tall(BODY.y))
    }
    fn lying(&self) -> bool {
        self.dead > 0.0 || self.held.has(Effect::Stun)
    }
    /// Во сколько раз хуже летит на ходу и в прыжке; сидя — кучнее.
    fn shaky(&self) -> f32 {
        if self.m.act != Gait::Walk || !self.m.ground { 1.7 } else { 1.0 + self.go.length() / SPEED * 0.6 - self.m.low() * 0.35 }
    }
    /// Что будет, если нажать «взять»: зависит от того, где стоит и куда смотрит.
    fn spot(&self) -> Option<Spot> {
        plan::spot(self.eye(), look_dir(self.look)).filter(|_| !self.lying())
    }
    /// Отметился у выхода — у двери или у шлагбаума — или передумал.
    fn mark(&mut self, fx: &mut Vec<Fx>) {
        self.ready = !self.ready;
        self.cd = 0.4;
        fx.push(Fx::Ready(self.pos, self.ready));
    }
    /// Насколько высунулся из окна машины: целится — высовывается.
    fn lean(&self) -> f32 {
        if self.up { self.arms.ads } else { 0.0 }
    }
    /// Держит ли в лапах именно это.
    fn holds(&self, gun: Weapon) -> bool {
        self.up && self.own > 0 && self.arms.gun() == gun
    }
    /// На свои места: и новичок, и все после ночи.
    fn stand(&mut self, k: usize) {
        let (slot, name, character, hat) = (self.slot, std::mem::take(&mut self.name), self.character, self.hat);
        let pos = SPAWN - Vec2::new((k % 4) as f32 * 12.0, (k / 4) as f32 * 14.0);
        *self = LPlayer { slot, name, character, hat, pos, look: Vec2::new(SPAWN_YAW, 0.0), m: Moves { ground: true, ..default() }, shot: 9.0, hp: HP, ready: slot >= BOT, ..default() };
    }
}

#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct LobbySim {
    /// Сперва люди, за ними боты.
    pub players: Vec<LPlayer>,
    pub ball: Vec3,
    pub ball_v: Vec3,
    /// Голы: [в левые ворота, в правые].
    pub score: [u8; 2],
    pub dark: bool,
    pub night: Night,
    /// Сколько осталось до выхода, пока все отмечены.
    pub door_t: f32,
    /// Отсчёт прошёл: хозяин отправляет старт.
    pub go: bool,
    /// Часы подвала: по ним ездит бегучая мишень.
    clock: f32,
    /// Сбитые мишени тира: через сколько поднимутся.
    down: [f32; TARGETS],
    /// Машины на паркинге: где стоят, как едут и кто за рулём.
    cars: Vec<parking::Ride>,
    /// Случай для ботов и машин.
    luck: u32,
}

/// Что случилось за шаг: звуки и частицы. У всех одинаково, но в снимок не входит.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fx {
    Kick(Vec3),
    Goal(usize),
    Push { slot: u8, dir: Vec2, hit: bool },
    Boing(Vec2),
    Switch,
    Mirror(Vec2),
    /// Отметился у двери (true) или снял отметку.
    Ready(Vec2, bool),
    Beep,
    /// Взял оружие со стенда (true) или повесил обратно.
    Take(u8, bool),
    Moved(u8, Beat),
    /// Выстрелил: куда попал и как там стоит стена, если это она.
    Shot { slot: u8, gun: Weapon, trace: Trace, wall: Option<Vec3> },
    Slash(u8),
    /// Досталось чушпану: кому, куда и насмерть ли; `None` — неуязвим.
    Hurt { slot: u8, at: Vec3, dead: Option<bool> },
    /// Встал после смерти.
    Rise(Vec2),
    Target(usize, Vec3),
    /// Дверь машины: захлопнулась (true) или щёлкнула ручкой.
    Door(Vec2, bool),
    /// Машина врезалась (или сбила чушпана): где и насколько сильно.
    Crash(Vec2, f32),
}

/// Во что попал луч.
#[derive(Clone, Copy, PartialEq)]
enum Mark {
    Wall(Vec3),
    /// Кузов: он уедет, поэтому дырки на нём не остаётся.
    Car,
    Man(usize),
    Target(usize),
    Ball,
}

impl LobbySim {
    /// `luck` — от него зависит, какие боты придут, куда пойдут и какие машины на паркинге.
    pub fn new(night: Night, luck: u32) -> Self {
        let mut luck = luck | 1;
        let cars = parking::fill(&mut luck);
        LobbySim { ball: BALL_START, night, door_t: COUNTDOWN, cars, luck, ..default() }
    }

    /// Люди, без ботов.
    pub fn people(&self) -> impl Iterator<Item = &LPlayer> {
        self.players.iter().filter(|p| !p.bot())
    }

    /// Кто раньше зашёл. Вышел — хозяин следующий и остаётся им, даже если прежний вернулся: тот встаёт в конец.
    /// Сервер считает так же (`Lobby::host`): старт от другого он не примет.
    pub fn host(&self) -> Option<u8> {
        self.people().next().map(|p| p.slot)
    }

    /// Ботов столько, сколько просит доска: они уже в подвале, бродят и готовы идти.
    fn crowd(&mut self) {
        let people = self.people().count();
        let all = if people == 0 { 0 } else { people + self.night.bots_for(people) };
        self.players.truncate(all);
        for k in self.players.len()..all {
            // чушпаны, которых ещё никто не взял: их больше, чем мест
            let free: Vec<usize> = (0..CHARACTERS.len()).filter(|&c| self.players.iter().all(|p| p.character as usize != c)).collect();
            let c = free[(dice(&mut self.luck) * free.len() as f32) as usize];
            let hat = (dice(&mut self.luck) * HATS.len() as f32) as u8;
            let mut p = LPlayer { slot: BOT + (k - people) as u8, name: CHARACTERS[c].name.to_string(), character: c as u8, hat, ..default() };
            p.stand(k);
            p.rest = dice(&mut self.luck) * 2.0;
            self.players.push(p);
        }
    }

    pub fn can_gesture(&self, slot: u8) -> bool {
        !self.go && self.ride(slot).is_none() && self.player(slot).is_some_and(|p| !p.lying() && !p.held.play.is_some_and(Play::fetch))
    }

    fn fetching(&self) -> Option<Play> {
        self.players.iter().filter_map(|p| p.held.play).find(|p| p.fetch())
    }

    pub fn player(&self, slot: u8) -> Option<&LPlayer> {
        self.players.iter().find(|p| p.slot == slot)
    }

    pub fn join(&mut self, j: &Joined) {
        if self.player(j.slot).is_some() {
            return;
        }
        let mut p = LPlayer {
            slot: j.slot,
            name: crate::net::proto::clean_name(&j.name),
            character: j.character.min(CHARACTERS.len() as u8 - 1),
            hat: j.hat.min(HATS.len() as u8 - 1),
            ..default()
        };
        let k = self.people().count();
        p.stand(k);
        self.players.insert(k, p);
        self.crowd();
        self.door_t = COUNTDOWN;
    }

    pub fn leave(&mut self, slot: u8) {
        self.players.retain(|p| p.slot != slot);
        self.cars.iter_mut().for_each(|c| c.release(slot));
        self.crowd();
    }

    /// После ночи все снова у лестницы, а машины стоят по-новому.
    pub fn regroup(&mut self) {
        for (k, p) in self.players.iter_mut().enumerate() {
            p.stand(k);
        }
        self.ball = BALL_START;
        self.ball_v = Vec3::ZERO;
        self.cars = parking::fill(&mut self.luck);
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

    /// Все отметились у двери; боты готовы всегда.
    pub fn all_ready(&self) -> bool {
        !self.players.is_empty() && self.players.iter().all(|p| p.ready)
    }

    /// Высота цели при посадке отсчитывается от подушки, а не от пола паркинга.
    fn target_body(&self, p: &LPlayer) -> (Vec3, f32) {
        let (mut feet, tall) = p.body();
        if let Some((_, e)) = self.ride(p.slot) {
            feet.z += e.position().z - crate::car_entry::LOW;
            if e.seated() {
                // высунулся — попадают в того, кто за бортом
                feet = feet.lerp(self.muzzle(p, 1.0).with_z(feet.z + 2.0), p.lean());
            }
        }
        (feet, tall)
    }

    fn target(&self, p: &LPlayer, lag: u8) -> Target {
        let feet = self.target_body(p).0;
        let weapon = (p.up && p.own > 0).then(|| p.arms.gun());
        p.history.seen(lag, Target::player(feet, p.look, &p.m, weapon))
    }

    pub(crate) fn marker(&self, slot: u8, from: Vec3, dir: Vec3) -> Option<f32> {
        let me = self.players.iter().position(|p| p.slot == slot)?;
        Some(self.ray(me, from, dir).0)
    }

    fn ray(&self, me: usize, from: Vec3, dir: Vec3) -> (f32, Mark) {
        let (t, mark, _) = self.ray_at(me, from, dir, 0);
        (t, mark)
    }

    fn ray_at(&self, me: usize, from: Vec3, dir: Vec3, lag: u8) -> (f32, Mark, bool) {
        let mut best = strike(&plan::ALL, from, dir, FAR).map_or((FAR, Mark::Wall(-dir)), |(t, out)| (t, Mark::Wall(out)));
        let mut near = |t: Option<f32>, what: Mark| {
            if let Some(t) = t.filter(|t| *t < best.0) {
                best = (t, what);
            }
        };
        for k in (0..TARGETS).filter(|&k| self.down[k] <= 0.0) {
            let [lo, hi] = plan::target(k, self.clock);
            near(pierce(from, dir, lo, hi, FAR).map(|h| h.0), Mark::Target(k));
        }
        let ball = Capsule { a: self.ball, b: self.ball, radius: BALL_R };
        near(ball.enter(from, dir), Mark::Ball);
        let own = self.players.get(me).and_then(|p| self.gunner(p.slot)).map(|r| r.0);
        near(self.bullet_hit(from, dir, FAR, own), Mark::Car);
        let mut head = false;
        for (j, o) in self.players.iter().enumerate().filter(|(j, o)| *j != me && o.dead <= 0.0) {
            if let Some(hit) = self.target(o, lag).intersect(from, dir).filter(|h| h.t < best.0) {
                best = (hit.t, Mark::Man(j));
                head = hit.head;
            }
        }
        (best.0, best.1, head)
    }

    /// Один такт подвала. `input(slot)` — намерения игрока.
    pub fn step(&mut self, input: impl Fn(u8) -> Intent, dt: f32) -> Vec<Fx> {
        let mut fx = vec![];
        for i in 0..self.players.len() {
            if self.players[i].dead <= 0. {
                let pose = self.target(&self.players[i], 0);
                self.players[i].history.record(pose);
            }
        }
        self.clock += dt;
        for d in &mut self.down {
            *d = (*d - dt).max(0.0);
        }
        // кто что нажал и куда бы ушёл без стен
        let mut its = vec![];
        let mut want = vec![];
        let mut fridge_busy = self.fetching().is_some();
        for p in &mut self.players {
            let mut it = input(p.slot);
            if p.lying() || it.interrupts_gesture() {
                p.held.play = None;
            }
            if p.held.play.is_some_and(|p| p.fetch() && p.t + dt >= crate::emote::FETCH) {
                fx.push(Fx::Door(p.pos, true));
            }
            p.held.tick(dt);
            for t in [&mut p.cd, &mut p.sore] {
                *t = (*t - dt).max(0.0);
            }
            p.shot = (p.shot + dt).min(9.0);
            if p.sore <= 0.0 && p.dead <= 0.0 {
                p.hp = HP;
            }
            if p.dead > 0.0 {
                p.dead -= dt;
                if p.dead <= 0.0 {
                    (p.dead, p.hp, p.sore) = (0.0, HP, 0.0);
                    p.history = default();
                    p.held.add(Effect::Safe, SAFE);
                    p.arms.take(p.arms.gun());
                    fx.push(Fx::Rise(p.pos));
                }
            }
            let mut way = Vec2::ZERO;
            if let Some(look) = unpack(it.aim).filter(|_| p.dead <= 0.0) {
                (p.look, way) = (look, it.mv);
            }
            if p.bot() && !p.lying() {
                way = p.stroll(&mut self.luck, dt);
            }
            let ahead = p.ahead();
            if parking::ride(&mut self.cars, p, &it, way, dt, &mut fx) {
                p.held.play = None;
                // толкотни с ним нет, пинать нечем, а стрелять — из окна
                want.push((p.pos, 0.0));
                its.push((Intent { mv: Vec2::ZERO, ..it }, 0.0));
                continue;
            }
            it.mv = ahead * way.y - ahead.perp() * way.x;
            if p.lying() {
                it = Intent::default();
            }
            p.held.gesture_input(&it);
            if let Some(spot) = p.spot().filter(|_| it.alt && !p.held.play.is_some_and(Play::fetch)) {
                // на геймпаде это одна кнопка с магазином
                it.reload = false;
                match spot {
                    // гардероб и доска объявлений открываются у самого игрока
                    Spot::Mirror | Spot::Board => {}
                    _ if p.cd > 0.0 => {}
                    Spot::Door => p.mark(&mut fx),
                    Spot::Fridge => {
                        if !fridge_busy && !it.interrupts_gesture() {
                            fridge_busy = true;
                            p.held.request(Some(Gesture::Fridge), false);
                            fx.push(Fx::Door(p.pos, false));
                        }
                    }
                    Spot::Valve => {
                        self.dark = !self.dark;
                        p.cd = 0.4;
                        fx.push(Fx::Switch);
                    }
                    Spot::Gun(gun) => {
                        let bit = match gun {
                            Weapon::Ak | Weapon::Rifle => 1,
                            Weapon::Pistol => 2,
                            Weapon::Knife => 4,
                        };
                        // то же самое вешает обратно, другое — берёт
                        let back = p.holds(gun);
                        if back {
                            p.own &= !bit;
                            p.up = false;
                        } else {
                            p.arms.take(gun);
                            p.own |= bit;
                            p.up = true;
                        }
                        p.cd = 0.3;
                        fx.push(Fx::Take(p.slot, !back));
                    }
                }
            }
            // Подходит сбоку от створки тем же шагом, с теми же стенами и толкотнёй.
            if p.held.play.is_some_and(Play::fetch) {
                p.look = Vec2::new(1.79, -0.18);
                way = ((crate::emote::props::STAND - p.pos) / (SPEED * dt.max(0.001))).clamp_length_max(1.);
                it = Intent { mv: way, ..default() };
            }
            p.moving = way != Vec2::ZERO && !p.lying();
            // бежит только вперёд; огонь и присед важнее бега
            let armed = p.up && p.own > 0;
            p.cue |= armed && it.action && p.m.run > 0.0;
            let calm = !(armed && (it.action || it.action_held || p.cue)) && p.m.act == Gait::Walk;
            let on = it.alt_held && it.mv.dot(ahead) > 0.3 && calm;
            p.m.sprint(on, &it, dt);
            let fast = SPEED * p.held.pace();
            let step = if p.held.play.is_some_and(Play::fetch) {
                it.mv * SPEED * dt
            } else {
                it.mv * SPEED * p.held.pace_with((SPRINT - 1.0) * p.m.run / RAISE) * p.m.pace() * dt
            };
            let shove = crate::common::coast(&mut p.vel, 7., dt);
            want.push((p.pos + step + shove, if p.dead > 0.0 { 0.0 } else { 5.0 }));
            its.push((it, fast));
        }
        // толкотня: чушпаны не проходят друг сквозь друга
        separate_if(&mut want, |i, j| (self.players[i].m.z - self.players[j].m.z).abs() < BODY.y);
        for ((p, (to, _)), (it, fast)) in self.players.iter_mut().zip(want).zip(&its) {
            if p.dead > 0.0 || self.cars.iter().any(|c| c.entry(p.slot).is_some()) {
                p.go = Vec2::ZERO;
                continue;
            }
            let fell = -p.m.vz;
            let base = plan::road(p.pos, p.m.z);
            p.m.z -= base;
            let (q, beat) = p.m.step(&GROUND[plan::level(base)], p.pos, to - p.pos, p.ahead(), it, *fast, dt);
            // Нырок и подкат заменяют обычный шаг внутри step.
            let q = parking::around(&self.cars, base, p.pos, q);
            p.m.stride(q - p.pos, p.ahead(), dt);
            let floor = plan::road(q, base);
            p.m.z += floor;
            p.go = (q - p.pos) / dt.max(0.001);
            p.pos = q;
            if let Some(beat) = beat {
                fx.push(Fx::Moved(p.slot, beat));
            }
            // шина подкидывает сама, с каждым разом выше
            if p.m.ground && p.m.z > TYRE.2 * 0.6 && q.distance(TYRE.0) < TYRE.1 + 3.0 {
                p.m.vz = (fell * 1.12 + 25.0).clamp(62.0, 136.0);
                p.m.ground = false;
                fx.push(Fx::Boing(q));
            }
            let ceiling = if q.x < plan::PARK.max.x { floor + plan::CLEAR } else { CEIL };
            if p.m.z > ceiling - 19.0 {
                (p.m.z, p.m.vz) = (ceiling - 19.0, p.m.vz.min(0.0));
            }
        }
        self.drive(dt, &mut fx);
        self.fight(&its, dt, &mut fx);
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

    /// Стреляют, режут, а с пустыми лапами — пинают мяч и толкаются.
    fn fight(&mut self, its: &[(Intent, f32)], dt: f32, fx: &mut Vec<Fx>) {
        // выстрелы одного такта одновременны: сперва все целятся, потом всем достаётся
        let mut hits = vec![];
        for (i, &(mut it, _)) in its.iter().enumerate() {
            let (riding, gunner) = (self.ride(self.players[i].slot).is_some(), self.gunner(self.players[i].slot).is_some());
            if gunner {
                // нож в окне ни к чему
                it.knife = false;
                if !self.reach(&self.players[i]) {
                    (it.action, it.action_held) = (false, false);
                }
            } else if riding {
                it = Intent::default();
            }
            let p = &mut self.players[i];
            if p.lying() {
                p.cue = false;
                continue;
            }
            // достаёт только то, что взял; номер того, что уже в лапах, убирает его
            (it.main, it.side, it.knife) = (it.main && p.own & 1 > 0, it.side && p.own & 2 > 0, it.knife && p.own & 4 > 0);
            let key = [it.main, it.side, it.knife].iter().filter(|k| **k).count();
            let same = key == 1 && [it.main, it.side, it.knife][p.arms.hand as usize];
            if key > 0 && p.arms.idle() {
                p.up = !(p.up && same);
            }
            if !(p.up && p.own > 0) {
                p.cue = false;
                if it.action && p.cd <= 0.0 && !riding {
                    self.shove(i, fx);
                }
                continue;
            }
            // в нырке и на пузе не до прицела; на бегу ствол опущен
            it.ads &= matches!(p.m.act, Gait::Walk | Gait::Slide);
            let free = p.m.run <= 0.0;
            let cue = p.cue && free;
            p.cue &= !free;
            if !p.arms.tick(&it, cue, free, dt, false) {
                continue;
            }
            p.shot = 0.0;
            let off = p.arms.spread(p.shaky());
            let (slot, gun, hurt, look) = (p.slot, p.arms.gun(), p.arms.hurt(), p.look + off);
            let eye = self.muzzle(&self.players[i], self.players[i].lean());
            let knife = gun == Weapon::Knife;
            let fan = if knife { [0.0, ARC, -ARC].as_slice() } else { &[0.0] };
            let aimed = |a: &f32| {
                let dir = look_dir(look + Vec2::new(*a, 0.0));
                let (far, mark, head) = self.ray_at(i, eye, dir, it.lag);
                (dir, far, mark, head)
            };
            let on = |h: &(Vec3, f32, Mark, bool)| {
                !matches!(h.2, Mark::Wall(_) | Mark::Car) && (!knife || h.1 < BLADE &&
                    !matches!(h.2, Mark::Man(j) if !self.target(&self.players[j], it.lag).within(eye, BLADE)))
            };
            let shot = fan.iter().map(aimed).reduce(|a, b| if on(&a) { a } else { b }).unwrap();
            if knife {
                fx.push(Fx::Slash(slot));
            } else {
                let wall = if let Mark::Wall(out) = shot.2 { Some(out) } else { None };
                let victim = if let Mark::Man(j) = shot.2 { Some(j) } else { None };
                let blocked = matches!(shot.2, Mark::Wall(_) | Mark::Car) && shot.1 < FAR;
                let poses = self.players.iter().enumerate().filter(|(_, o)| o.slot != slot && o.dead <= 0.)
                    .map(|(j, o)| (j, self.target(o, it.lag)));
                let trace = Trace::new(eye, eye + shot.0 * shot.1, blocked, victim, poses);
                fx.push(Fx::Shot { slot, gun, trace, wall });
            }
            if on(&shot) {
                hits.push((i, gun, hurt, eye + shot.0 * shot.1, shot.0, shot.2, !knife && shot.3));
            }
        }
        for (i, gun, hurt, at, dir, mark, head) in hits {
            match mark {
                Mark::Wall(_) | Mark::Car => continue,
                Mark::Ball => {
                    self.ball_v += dir * 150.0 + Vec3::Z * 45.0;
                    fx.push(Fx::Kick(at));
                }
                Mark::Target(k) => {
                    self.down[k] = plan::BACK;
                    fx.push(Fx::Target(k, at));
                }
                Mark::Man(j) => {
                    let o = &mut self.players[j];
                    // двое попали разом: второму достаётся уже лежачий
                    if o.dead > 0.0 {
                        continue;
                    }
                    if o.held.guard() {
                        fx.push(Fx::Hurt { slot: o.slot, at, dead: None });
                        self.players[i].guarded_hits += 1;
                        continue;
                    }
                    o.hp = o.hp.saturating_sub(hurt + head as u8);
                    (o.sore, o.blow) = (HEAL, Blow { push: dir * shove(gun), head });
                    if o.hp == 0 {
                        (o.dead, o.vel, o.go, o.moving) = (LIE, Vec2::ZERO, Vec2::ZERO, false);
                        o.held.clear(Effect::Stun);
                        o.m = Moves { ground: true, ..default() };
                    }
                    fx.push(Fx::Hurt { slot: o.slot, at, dead: Some(o.hp == 0) });
                }
            }
            self.players[i].hits += 1;
            self.players[i].heads += head as u32;
        }
    }

    /// Пустыми лапами: мяч под носом — пнуть, куда смотришь, иначе толкнуть всех перед собой.
    fn shove(&mut self, i: usize, fx: &mut Vec<Fx>) {
        let p = &mut self.players[i];
        let (slot, pos, z, ahead, tilt) = (p.slot, p.pos, p.m.z, p.ahead(), p.look.y);
        let to = self.ball - pos.extend(z);
        if to.truncate().length() < 17.0 && to.z < 16.0 && to.truncate().dot(ahead) > -4.0 {
            self.ball_v = (ahead * 185.0).extend(55.0 + tilt.max(-0.2) * 230.0) + p.go.extend(0.0) * 0.4;
            p.cd = 0.3;
            fx.push(Fx::Kick(self.ball));
            return;
        }
        p.cd = 1.0; // столько же, сколько лежит толкнутый
        let mut hit = false;
        for (j, o) in self.players.iter_mut().enumerate() {
            let d = o.pos - pos;
            if j == i || o.dead > 0.0 || self.cars.iter().any(|c| c.entry(o.slot).is_some()) || (o.m.z - z).abs() > 9.0 || d.length() > 20.0 || d.length() > 8.0 && d.normalize().dot(ahead) < 0.35 {
                continue;
            }
            hit = true;
            if o.held.guard() {
                continue;
            }
            o.vel += d.normalize_or(ahead) * 150.0;
            o.held.add(Effect::Stun, 1.0);
            o.m.run = 0.0;
        }
        fx.push(Fx::Push { slot, dir: ahead, hit });
    }

    fn step_ball(&mut self, dt: f32, fx: &mut Vec<Fx>) {
        // ведение: чушпан, налетевший на мяч, толкает его
        for p in self.players.iter().filter(|p| p.dead <= 0.0) {
            let (d, r) = (self.ball.truncate() - p.pos, 4.5 + BALL_R);
            if d.length() < r && self.ball.z - BALL_R < p.m.z + 16.0 && self.ball.z + BALL_R > p.m.z {
                let dir = d.normalize_or(p.ahead());
                self.ball = (p.pos + dir * r).extend(self.ball.z);
                if self.ball_v.truncate().dot(dir) < 70.0 {
                    self.ball_v += (dir * 70.0).extend(0.0);
                }
            }
        }
        let was = self.ball;
        self.ball += self.ball_v * dt;
        self.ball_v.z -= 260.0 * dt;
        let low = self.ball.z <= BALL_R + 0.1;
        self.ball_v = (self.ball_v.truncate() * (1.0 - if low { 1.5 } else { 0.2 } * dt).max(0.0)).extend(self.ball_v.z);
        let bounce = |v: &mut f32, k: f32| *v = if v.abs() < 22.0 && k < 0.65 { 0.0 } else { -*v * k };
        // ящики, диван, холодильник: отскакивает по короткой стороне; стены подвала — ниже, в тир не пускает порог
        for [lo, hi] in SOLIDS.iter().skip(plan::SHELL) {
            let (lo, hi) = (*lo - BALL_R, *hi + BALL_R);
            if self.ball.cmple(lo).any() || self.ball.cmpge(hi).any() {
                continue;
            }
            if was.z >= hi.z {
                self.ball.z = hi.z;
                bounce(&mut self.ball_v.z, 0.6);
                continue;
            }
            let (a, b) = (self.ball - lo, hi - self.ball);
            let k = if a.x.min(b.x) < a.y.min(b.y) { 0 } else { 1 };
            let back = a[k] < b[k];
            self.ball[k] = if back { lo[k] } else { hi[k] };
            if (self.ball_v[k] > 0.0) == back {
                bounce(&mut self.ball_v[k], 0.7);
            }
        }
        let (lo, hi) = (CELLAR.min.extend(0.0) + BALL_R, CELLAR.max.extend(CEIL) - BALL_R);
        if (self.ball.x < lo.x || self.ball.x > hi.x) && self.ball.y > GOAL.0 && self.ball.y < GOAL.1 && self.ball.z < GOAL.2 {
            let side = (self.ball.x > hi.x) as usize;
            self.score[side] = self.score[side].saturating_add(1);
            fx.push(Fx::Goal(side));
            (self.ball, self.ball_v) = (BALL_START + Vec3::Z * 20.0, Vec3::ZERO);
            return;
        }
        for k in 0..3 {
            let to = self.ball[k].clamp(lo[k], hi[k]);
            if to != self.ball[k] {
                self.ball[k] = to;
                bounce(&mut self.ball_v[k], if k == 2 { 0.6 } else { 0.7 });
            }
        }
    }

    // ------------------------------------------------------------ снимок для новичка

    pub fn encode(&self) -> Vec<u8> {
        let mut w = W::default();
        w.u8(self.players.len() as u8);
        for p in &self.players {
            w.u8(p.slot).str(&p.name).u8(p.character).u8(p.hat);
            for v in [p.pos, p.vel, p.go, p.look] {
                w.f32(v.x).f32(v.y);
            }
            for v in p.held.pack().into_iter().chain([p.cd, p.shot, p.sore, p.dead, p.blow.push.x, p.blow.push.y, p.blow.push.z]) {
                w.f32(v);
            }
            w.bool(p.moving).bool(p.ready).bool(p.up).bool(p.cue).bool(p.blow.head).u8(p.own).u8(p.hp).u32(p.hits).u32(p.heads);
            w.u32(p.guarded_hits);
            p.history.save(&mut w);
            p.m.save(&mut w);
            p.arms.save(&mut w);
            w.f32(p.goal.x).f32(p.goal.y).f32(p.legs).f32(p.rest);
        }
        for v in [self.ball, self.ball_v] {
            w.f32(v.x).f32(v.y).f32(v.z);
        }
        w.u8(self.score[0]).u8(self.score[1]).bool(self.dark);
        let n = self.night;
        w.u8(n.bots).u8(n.difficulty).u8(n.rounds).u8(n.repeats).bool(n.van);
        w.f32(self.door_t).bool(self.go).f32(self.clock);
        for d in self.down {
            w.f32(d);
        }
        w.u32(self.luck);
        parking::save(&self.cars, &mut w);
        w.0
    }

    pub fn decode(b: &[u8]) -> Option<Self> {
        let r = &mut R(b);
        let two = |r: &mut R| Some(Vec2::new(r.f32()?, r.f32()?));
        let three = |r: &mut R| Some(Vec3::new(r.f32()?, r.f32()?, r.f32()?));
        let mut s = LobbySim::default();
        for _ in 0..r.u8()? {
            // порядок полей — как в `encode`
            s.players.push(LPlayer {
                slot: r.u8()?,
                name: r.str()?,
                character: r.u8()?.min(CHARACTERS.len() as u8 - 1),
                hat: r.u8()?.min(HATS.len() as u8 - 1),
                pos: two(r)?,
                vel: two(r)?,
                go: two(r)?,
                look: two(r)?,
                held: {
                    let mut v = [0.0; crate::effects::PACKED];
                    for v in &mut v {
                        *v = r.f32()?;
                    }
                    Held::unpack(v)
                },
                cd: r.f32()?,
                shot: r.f32()?,
                sore: r.f32()?,
                dead: r.f32()?,
                blow: Blow { push: three(r)?, head: false },
                moving: r.bool()?,
                ready: r.bool()?,
                up: r.bool()?,
                cue: r.bool()?,
                ..default()
            });
            let p = s.players.last_mut()?;
            p.blow.head = r.bool()?;
            (p.own, p.hp, p.hits, p.heads) = (r.u8()? & 7, r.u8()?, r.u32()?, r.u32()?);
            p.guarded_hits = r.u32()?;
            p.history = History::load(r)?;
            p.m = Moves::load(r)?;
            p.arms = Arms::load(r)?;
            (p.goal, p.legs, p.rest) = (two(r)?, r.f32()?, r.f32()?);
        }
        (s.ball, s.ball_v) = (three(r)?, three(r)?);
        s.score = [r.u8()?, r.u8()?];
        s.dark = r.bool()?;
        s.night = Night { bots: r.u8()?, difficulty: r.u8()?, rounds: r.u8()?, repeats: r.u8()?, van: r.bool()? };
        s.door_t = r.f32()?;
        s.go = r.bool()?;
        s.clock = r.f32()?;
        for d in &mut s.down {
            *d = r.f32()?;
        }
        s.luck = r.u32()?;
        s.cars = parking::load(r, &s.players)?;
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
        view::plugin(app);
        app.init_resource::<LobbyFx>()
            .init_resource::<BoardUi>()
            .init_resource::<WardrobeUi>()
            .add_systems(Update, hover_wardrobe.run_if(in_state(AppState::Lobby)))
            .init_resource::<Toast>()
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
            // у «Не глуши» пьедестала нет: в подвал — сразу с итогов
            .add_systems(OnExit(AppState::Results), |sim: Option<ResMut<LobbySim>>, m: Res<crate::flow::MatchState>| {
                if let Some(mut s) = sim.filter(|_| m.trip()) {
                    s.regroup();
                }
            })
            // приходы и уходы — в любом состоянии: во время ночи ушедшего заменяет бот
            .add_systems(Update, roster_events.in_set(GameSet::Input).run_if(resource_exists::<LobbySim>))
            .add_systems(Update, step.in_set(GameSet::Logic).run_if(in_state(AppState::Lobby)))
            .add_systems(
                Update,
                (visuals, hud, hud_heads, paint_marks, board, wardrobe).chain().before(crate::ui::dress_cues).in_set(GameSet::Visual).run_if(in_state(AppState::Lobby)),
            );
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
            None if sim.night.van => toast.0 = format!("{name} спустился, ждёт в подвале"),
            None => toast.0 = format!("{name} спустился, сыграет со следующего испытания"),
        }
    }
}

/// Одиночная игра: подвал с одним собой.
pub fn solo(lobby: &LobbySettings, s: &Settings) -> LobbySim {
    let luck = rand::random();
    #[cfg(all(feature = "dvoyniki-bench", target_arch = "wasm32"))]
    let luck = crate::minigames::dvoyniki::bench::lobby_seed().unwrap_or(luck);
    let mut sim = LobbySim::new(lobby.night, luck);
    let name = if s.name.trim().is_empty() { CHARACTERS[lobby.character].name.to_string() } else { s.name.clone() };
    sim.join(&Joined { slot: 0, name, character: lobby.character as u8, hat: lobby.hat as u8 });
    pose(&mut sim);
    sim
}

/// `--parking`: то же, но сразу у водительской двери.
pub fn solo_parking(lobby: &LobbySettings, s: &Settings) -> LobbySim {
    let mut sim = solo(lobby, s);
    if std::env::var_os("CHUSHPANY_SPOT").is_none() {
        parking::valet(&mut sim, 0);
    }
    sim
}

/// `--effects`: в ряд, на каждом свой эффект снова и снова, на мне — все по очереди.
pub fn solo_effects(lobby: &LobbySettings, s: &Settings) -> LobbySim {
    let mut sim = solo(lobby, s);
    sim.night.bots = 0;
    for k in 0..Effect::ALL.len() {
        let c = (lobby.character + k + 1) % CHARACTERS.len();
        sim.join(&Joined { slot: k as u8 + 1, name: Effect::ALL[k].info().word.into(), character: c as u8, hat: ((k * 3) % HATS.len()) as u8 });
    }
    sim.crowd();
    if std::env::var_os("CHUSHPANY_SPOT").is_none() {
        (sim.players[0].pos, sim.players[0].look) = (Vec2::new(62.0, -50.0), Vec2::new(PI, -0.08));
    }
    sim
}
/// Такт стенда: ряд стоит на месте, тяжёлый и быстрый бегают взад-вперёд, по домику бьют.
fn show_effects(sim: &mut LobbySim, dt: f32) {
    let t = sim.clock;
    let every = |period: f32| t.rem_euclid(period) < dt;
    for (k, p) in sim.players.iter_mut().enumerate() {
        if k == 0 {
            if every(5.0) {
                p.held = Held::default();
                p.held.add(Effect::ALL[((t / 5.0) as usize + 6) % Effect::ALL.len()], 4.0);
            }
        } else {
            let e = Effect::ALL[k - 1];
            let long = if e == Effect::Stun { 2.0 } else { 5.0 };
            if every(long + 1.0) {
                p.held.add(e, long);
            }
            p.pos.y = -104.0 + k as f32 * 13.0;
            if matches!(e, Effect::Slow | Effect::Fast) {
                let back = if p.pos.x > 20.0 { true } else if p.pos.x < -60.0 { false } else { p.look.x > 1.0 };
                p.go = Vec2::X * if back { -1.0 } else { 1.0 } * 50.0 * p.held.pace();
                p.pos.x += p.go.x * dt;
                (p.look, p.moving) = (Vec2::X * if back { PI } else { 0.0 }, true);
            } else {
                (p.pos.x, p.look) = (-4.0, Vec2::ZERO);
            }
        }
        if every(1.6) {
            p.held.guard();
        }
    }
}

/// Числа из переменной для снимков: наборы — через `;`, числа в них — через запятую.
fn staged(var: &str) -> Vec<Vec<f32>> {
    std::env::var(var).map_or(vec![], |s| s.split(';').map(|p| p.split(',').filter_map(|x| x.trim().parse().ok()).collect()).collect())
}

/// Поставить себя для снимка: `CHUSHPANY_SPOT=x,y,поворот,наклон[,ствол 1..4[,сколько соседей[,темно[,сколько нас за рулём]]]]`.
/// Машины — `CHUSHPANY_CARS=x,y,поворот,краска[,фары[,набор]];…`: набор — число для `Kit::roll`, без него k; камера — `CHUSHPANY_CAM` (`view.rs`).
fn pose(sim: &mut LobbySim) {
    let cars = staged("CHUSHPANY_CARS");
    if !cars.is_empty() {
        // фары: за рулём никого, но машина думает, что кто-то есть
        let ghost = |kit| (u8::MAX, crate::car_entry::Entry { time: crate::car_entry::DURATION, ..crate::car_entry::Entry::new(Vec2::ZERO, crate::zhiguli_car::Body::of(kit)) });
        sim.cars = (cars.iter().enumerate().filter(|(_, v)| v.len() > 3))
            .map(|(k, v)| {
                let kit = v.get(5).map_or(k as u16, |&s| s as u16);
                let palette = crate::zhiguli_car::Body::of(kit).palette();
                let paint = if palette.contains(&(v[3] as u8)) { v[3] as u8 } else { palette[0] };
                let car = crate::minigames::zhiguli::Car::put(kit, Vec2::new(v[0], v[1]) / crate::car_entry::METRE, v[2]);
                parking::Ride { paint, car, driver: v.get(4).filter(|&&on| on > 0.).map(|_| ghost(kit)), ..default() }
            })
            .collect();
    }
    let Ok(s) = std::env::var("CHUSHPANY_SPOT") else { return };
    let v: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let get = |k: usize| v.get(k).copied().unwrap_or(0.0);
    if get(5) > 0.0 {
        sim.night.bots = 0;
    }
    for k in 1..=(get(5) as u8).min(7) {
        sim.join(&Joined { slot: k, name: CHARACTERS[k as usize].name.to_string(), character: k, hat: k });
    }
    sim.dark = get(6) > 0.0;
    let (at, look) = (Vec2::new(get(0), get(1)), Vec2::new(get(2), get(3)));
    for (k, p) in sim.players.iter_mut().enumerate() {
        // соседи — полукругом перед глазами, лицом ко мне
        let a = look.x + (k as f32 - 0.5 - get(5) * 0.5) * 0.36;
        let far = if k == 0 { 0.0 } else { 34.0 + (k % 3) as f32 * 9.0 };
        p.pos = at + Vec2::from_angle(a) * far;
        p.look = if k == 0 { look } else { Vec2::new(a + std::f32::consts::PI, 0.0) };
    }
    // первый за рулём — я, на своём месте; остальные соседи — в своих машинах впереди, гуськом
    for k in 0..(get(7) as usize).min(sim.players.len()) {
        let way = Vec2::from_angle(look.x);
        sim.cars[k].car.reposition((at + way * (k as f32 * 130.0) + way.perp() * (k as f32 * 24.0)) / crate::car_entry::METRE, look.x);
        sim.cars[k].driver = Some((sim.players[k].slot, crate::car_entry::Entry { time: crate::car_entry::DURATION, ..crate::car_entry::Entry::new(Vec2::new(-7.0, 28.0), sim.cars[k].body()) }));
    }
    if let Some(&gun) = (get(4) as usize).checked_sub(1).and_then(|k| Weapon::ALL.get(k)) {
        sim.players[0].arms.take(gun);
        (sim.players[0].own, sim.players[0].up) = (7, true);
    }
}

fn enter(mut commands: Commands, net: Res<Net>, cfg: Res<Config>) {
    if net.online {
        // сервер ждёт «все в подвале», чтобы пустить тех, кто пришёл во время ночи
        commands.queue(|w: &mut World| crate::net::report_in_lobby(w));
    }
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
    fx.0 = sim.step(|slot| tick.input(slot), time.delta_secs());
    if cfg.effects {
        show_effects(&mut sim, time.delta_secs());
    }
    for (s, c) in &tick.cmds {
        match *c {
            Cmd::Look { character, hat } => {
                if let Some(at) = sim.look(*s, character, hat) {
                    fx.0.push(Fx::Mirror(at));
                }
            }
            Cmd::Night { bots, difficulty, rounds, repeats, van } => {
                sim.night = Night { bots: bots.min(MAX_BOTS), difficulty: difficulty.min(2), rounds: rounds.clamp(1, 20), repeats: repeats.clamp(1, 9), van };
                sim.crowd();
            }
            // сервер пропускает старт только от хозяина
            Cmd::Start => {
                *sent = false;
                let guests: Vec<crate::flow::Guest> = sim
                    .players
                    .iter()
                    .map(|p| crate::flow::Guest { slot: (!p.bot()).then_some(p.slot), name: p.name.clone(), character: p.character as usize, hat: p.hat as usize })
                    .collect();
                let night = sim.night;
                start.start(&guests, &night, net.slot, net.online.then(|| net.seed ^ (tick.tick as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)));
                return;
            }
            _ => {}
        }
    }
    // хозяин: отсчёт у двери прошёл — стартуем (один раз)
    let host = sim.host() == Some(net.slot);
    let auto = (cfg.autoplay || cfg.only_game.is_some() || cfg.quick) && timer.iter().any(|t| t.0 <= 0.0) && sim.people().count() >= cfg.net_players.max(1);
    if !sim.go && !auto {
        *sent = false;
    } else if host && !*sent {
        *sent = true;
        out.0.push(Cmd::Start);
    }
}

// ================================================================= картинка

/// Номера чушпанов подвала в `Critter`: вне состава матча, подлянки на них не действуют.
const SEAT: usize = 1000;

/// Чушпан игрока из этого слота. Рисует его `view.rs`, здесь — только место и движение.
#[derive(Component, Clone)]
struct Avatar(u8);
/// Где мяч.
#[derive(Component, Clone)]
struct BallAt;
/// Где стоит машина с этим номером.
#[derive(Component, Clone)]
struct CarAt(usize);

/// Вправо от взгляда — минус перпендикуляр, как в управлении движением.
fn nearby(me: &LPlayer, at: Vec2, s: Sfx) -> SfxAt {
    let delta = at - me.pos;
    let pan = -me.ahead().perp().dot(delta.normalize_or_zero());
    let gain = 0.68 / (1.0 + delta.length_squared() / 42.0_f32.powi(2));
    SfxAt { s, pan, gain }
}

/// Ставим чушпанов и мяч на места, на события — звуки и осколки.
#[allow(clippy::too_many_arguments)]
fn visuals(
    mut commands: Commands,
    (art, sim, net): (Res<Art>, Res<LobbySim>, Res<Net>),
    mut fx: ResMut<LobbyFx>,
    (mut bits, mut scene): (Option<ResMut<Bits>>, Option<ResMut<view::Scene>>),
    mut avatars: Query<(Entity, &Avatar, &mut Transform, &mut Critter)>,
    (mut ball, mut cars): (Query<&mut Transform, (With<BallAt>, Without<Avatar>)>, Query<(Entity, &CarAt, &mut Transform), (Without<Avatar>, Without<BallAt>)>),
    mut sfx: MessageWriter<Sfx>,
    mut spatial: MessageWriter<SfxAt>,
    mut strides: Local<[f32; MAX_PLAYERS]>,
    time: Res<Time>,
) {
    let listener = sim.player(net.slot);
    if let Some(me) = listener {
        for (p, stride) in sim.players.iter().zip(strides.iter_mut()) {
            if !p.moving || !p.m.ground || p.m.act != Gait::Walk {
                *stride = 0.0;
                continue;
            }
            *stride += p.go.length().min(SPEED * SPRINT) * time.delta_secs();
            if *stride >= 21.0 {
                *stride %= 21.0;
                let mut step = nearby(me, p.pos, Sfx::Patter);
                step.gain *= 1.0 - 0.65 * p.m.low();
                if step.gain > 0.08 {
                    spatial.write(step);
                }
            }
        }
    }
    let scope = DespawnOnExit(AppState::Lobby);
    for (i, p) in sim.players.iter().enumerate().filter(|(_, p)| !avatars.iter().any(|a| a.1.0 == p.slot)) {
        let e = spawn_critter_look(&mut commands, &art, p.character as usize, p.hat as usize, 0, Some((SEAT + i, Color::WHITE)), p.pos);
        commands.entity(e).queue(flat_off);
        commands.entity(e).remove::<YSort>().insert((Avatar(p.slot), Transform::from_translation(p.pos.extend(p.m.z)), scope.clone()));
        if p.slot == net.slot {
            commands.entity(e).insert(YouMarker(false));
        }
    }
    for (e, a, mut tf, mut c) in &mut avatars {
        let Some((i, p)) = sim.players.iter().enumerate().find(|(_, p)| p.slot == a.0) else {
            commands.entity(e).despawn();
            continue;
        };
        c.player = SEAT + i;
        tf.translation = p.pos.extend(p.m.z);
        // присед и наклон едут в растяжке, как в «Стрелке»: предсказание возвращает экрану только `Transform`
        tf.scale = Vec3::new(1.0, 1.0 + p.m.lean * 0.01, 1.0 + p.m.sink * 0.01);
        c.anim = if p.lying() {
            Anim::Fail
        } else if p.moving {
            Anim::Run
        } else {
            Anim::Idle
        };
    }
    for (e, at, mut tf) in &mut cars {
        match sim.cars.get(at.0) {
            Some(c) => *tf = c.transform(),
            None => commands.entity(e).despawn(),
        }
    }
    for k in cars.iter().count()..sim.cars.len() {
        let c = &sim.cars[k];
        commands.spawn((CarAt(k), c.transform(), scope.clone()));
    }
    if ball.is_empty() {
        commands.spawn((BallAt, Transform::from_translation(sim.ball), scope.clone()));
    }
    for mut tf in &mut ball {
        tf.translation = sim.ball;
    }
    // в тени предсказания экрана нет: осколки падают в пустоту
    let mut none = Bits::default();
    let air = bits.as_deref_mut().unwrap_or(&mut none);
    let party = [GOLD, rgb(palette::RED), rgb(palette::SKY_BLUE)];
    for f in fx.0.drain(..) {
        let sound = match f {
            Fx::Kick(at) => {
                air.dust(at.truncate(), 4);
                Sfx::Thud
            }
            Fx::Goal(side) => {
                air.paper(Vec3::new([-84.0, 84.0][side], (GOAL.0 + GOAL.1) * 0.5, 14.0), 40, &party);
                Sfx::Win
            }
            Fx::Push { slot, dir, hit } => {
                if let Some((_, _, _, mut c)) = avatars.iter_mut().find(|a| a.1.0 == slot) {
                    c.shove(dir);
                }
                if hit { Sfx::Hit } else { Sfx::Whoosh }
            }
            Fx::Boing(at) => {
                air.dust(at, 8);
                Sfx::Jump
            }
            Fx::Switch => Sfx::Click,
            Fx::Mirror(at) => {
                air.stars(at);
                Sfx::Whoosh
            }
            Fx::Ready(at, on) => {
                if on {
                    air.paper(at.extend(20.0), 14, &party);
                }
                if on { Sfx::Cap } else { Sfx::Click }
            }
            Fx::Beep => Sfx::Beep,
            Fx::Take(slot, on) if slot == net.slot => if on { Sfx::CatchGun } else { Sfx::Click },
            Fx::Moved(slot, beat) => {
                let sound = match beat {
                    Beat::Slide | Beat::Dive => Sfx::Whoosh,
                    Beat::Jump => Sfx::Jump,
                    Beat::Land => Sfx::Thud,
                };
                if slot != net.slot {
                    if let (Some(me), Some(p)) = (listener, sim.player(slot)) {
                        spatial.write(nearby(me, p.pos, sound));
                    }
                    continue;
                }
                sound
            }
            Fx::Take(..) => continue,
            Fx::Shot { slot, gun, trace, wall } => {
                let hit = trace.to;
                bullet(&mut commands, &art, scope.clone(), sim.players.iter().position(|p| p.slot == slot).unwrap_or(0), trace);
                if let Some(out) = wall {
                    air.chips(hit + out, 3, Vec3::splat(0.3));
                    if let Some(s) = &mut scene {
                        s.motion.holes.push((hit, out, 0.0));
                    }
                }
                if slot == net.slot { Sfx::Shot(gun) } else { Sfx::FarShot(gun) }
            }
            Fx::Slash(slot) => if slot == net.slot { Sfx::Slash } else { continue },
            Fx::Hurt { at, dead, .. } => match dead {
                // в домике: мел с линии сбивает `effects_view`
                None => Sfx::Click,
                Some(dead) => {
                    air.chips(at, if dead { 14 } else { 5 }, rgb(palette::RED) * 0.8);
                    if dead { Sfx::Hit } else { Sfx::Thud }
                }
            },
            Fx::Rise(at) => {
                air.dust(at, 8);
                Sfx::Go
            }
            Fx::Door(at, shut) => {
                if let Some(me) = listener {
                    spatial.write(nearby(me, at, if shut { Sfx::Thud } else { Sfx::Click }));
                }
                continue;
            }
            Fx::Crash(at, hard) => {
                if let Some(me) = listener {
                    let mut bang = nearby(me, at, if hard > 0.6 { Sfx::Hit } else { Sfx::Thud });
                    // удар слышно через весь паркинг
                    bang.gain = bang.gain.max(0.2) * hard.clamp(0.3, 1.0);
                    spatial.write(bang);
                }
                continue;
            }
            Fx::Target(k, at) => {
                if k < plan::JARS {
                    air.goo(at, 16, 0.6, room::PICKLES[k]);
                    air.chips(at, 8, Vec3::new(0.7, 0.8, 0.75));
                    Sfx::Splat
                } else {
                    air.chips(at, 5, GOLD);
                    Sfx::Coin
                }
            }
        };
        sfx.write(sound);
    }
}

// ================================================================= надписи

#[derive(Component, Clone)]
struct HudScore;
#[derive(Component, Clone)]
struct HudToast;
#[derive(Component, Clone)]
struct HudHead;
/// Отсчёт сверху: 3 · 2 · 1, когда все отметились.
#[derive(Component, Clone)]
struct DoorCount;
/// Подсказка под перекрестьем на обрывке бумаги: клавиша и значок — что будет с тем, на что смотришь.
#[derive(Component, Clone)]
struct HudHint;
#[derive(Component, Clone)]
struct HintKey;
#[derive(Component, Clone)]
struct HintIcon;
/// Имя над головой: чьё и какое.
#[derive(Component, Clone)]
struct NameTag(u8, String);
/// Головы в углу: кто в подвале, кто из них бот и кто отметился. Хранит, по какому составу построены.
#[derive(Component, Clone)]
struct HudHeads(Vec<(u8, u8, bool)>);
#[derive(Component, Clone)]
struct HeadFace(u8);
/// Значки, которые то видны, то нет.
#[derive(Component, Clone, Copy, PartialEq)]
enum Show {
    Code,
    /// Подсказка с клавишами — до первых шагов и первого толчка; за рулём своя — пока хоть раз не вышел.
    Keys,
    Wheel,
    Passenger,
    /// У имени и на голове в углу: отметился, плохая связь, свернул игру.
    Tick(u8),
    Lag(u8),
    Away(u8),
}

/// Игрок уже ходил и толкался (или стрелял): подсказка клавиш больше не нужна. Дальше — сидит за рулём и уже выходил из машины.
#[derive(Resource, Default, Clone)]
struct Learned(bool, bool, bool, bool);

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

/// Клавиши подвала. Стволов и прицела тут нет: их клавиши — у самих стволов на экране.
const KEYS: [(Ctl, &str); 7] = [(Ctl::Move, "ходить"), (Ctl::Run, "бежать"), (Ctl::Hop, "прыгнуть"), (Ctl::Slide, "присесть"), (Ctl::Fire, "толкнуть, стрелять"), (Ctl::View, "вид"), (Ctl::Gestures, "жесты")];
/// То же за рулём.
const WHEEL: [(Ctl, &str); 4] = [(Ctl::Move, "ехать"), (Ctl::Hop, "ручник"), (Ctl::Take, "выйти"), (Ctl::View, "вид")];

pub(crate) fn invite_corner() -> Node {
    Node { position_type: PositionType::Absolute, left: Val::Px(16.), top: Val::Px(14.), ..default() }
}

pub(crate) fn invite_badge(p: &mut ChildSpawnerCommands, code: &str, button: impl Bundle, status: impl Bundle) {
    p.spawn((
        Node { padding: UiRect::axes(Val::Px(10.), Val::Px(4.)), border: UiRect::all(Val::Px(2.)), ..hbox(8.) },
        UiTransform::from_rotation(Rot2::degrees(-2.)),
        BackgroundColor(T_GOLD),
        BorderColor::all(T_INK),
        BoxShadow::new(T_INK, Val::Px(3.), Val::Px(3.), Val::ZERO, Val::ZERO),
        button,
    )).with_children(|p| {
        p.spawn(big(code, 22., T_INK));
        p.spawn((ico(Icon::Copy, 22., T_INK), status));
    });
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
    let wide = |top: Option<f32>, bottom: Option<f32>| Node { width: Val::Percent(100.0), align_items: AlignItems::Center, ..abs(Some(0.0), None, top, bottom) };
    // В меню эта же плашка живёт внутри модального окна и принимает нажатия.
    commands.spawn((invite_corner(), scope.clone(), HudHead, Show::Code)).with_children(|p| {
        if net.online && crate::net::proto::valid_code(&net.code) {
            invite_badge(p, &net.code, (), ());
        }
    });
    // слева снизу, пока не освоился, — клавиши
    for (show, keys) in [(Show::Keys, &KEYS[..]), (Show::Wheel, &WHEEL), (Show::Passenger, &WHEEL[2..])] {
        commands.spawn((abs(Some(18.0), None, None, Some(18.0)), scope.clone(), show)).with_children(|p| {
            if matches!(show, Show::Wheel) {
                p.spawn(hbox(7.0)).with_children(|p| {
                    p.spawn(cue(Press::Gas));
                    p.spawn(hud_text("+", SMALL, HUD_TEXT));
                    p.spawn(cue(Press::Brake));
                    p.spawn(hud_text("бернаут", SMALL, HUD_TEXT));
                });
            }
            for &(key, what) in keys {
                p.spawn(hbox(9.0)).with_children(|p| {
                    p.spawn(cue(Press::Do(key)));
                    p.spawn(hud_text(what, SMALL, HUD_TEXT));
                });
            }
        });
    }
    // счёт — только после первого гола, отсчёт — когда все отметились
    commands.spawn((wide(Some(12.0), None), scope.clone())).with_child((hud_title("", 36.0, HUD_TEXT), HudScore));
    commands.spawn((wide(Some(56.0), None), scope.clone())).with_child((hud_title("", 96.0, HUD_ACCENT), DoorCount));
    // справа сверху: головы людей
    commands.spawn((Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(12.0), ..abs(None, Some(18.0), Some(16.0), None) }, HudHeads(vec![]), scope.clone()));
    commands.spawn((wide(None, Some(14.0)), scope.clone())).with_child((hud_text("", SMALL, HUD_ACCENT), HudToast));
    // под перекрестьем на обрывке бумаги: читается на любом фоне
    let under = Node { top: Val::Percent(60.0), ..wide(None, None) };
    commands.spawn((under, Visibility::Hidden, GlobalZIndex(5), HudHint, scope)).with_children(|p| {
        p.spawn((Node { align_self: AlignSelf::Center, ..scrap_box(8.0) }, UiTransform::from_rotation(Rot2::degrees(-1.5)), Scrap)).with_children(|p| {
            p.spawn((cue(Press::Do(Ctl::Take)), HintKey));
            p.spawn((ico(Icon::Check, 28.0, Color::WHITE), HintIcon));
        });
    });
}

/// Значок того, что будет, если нажать «взять», и его цвет. Нечего брать — None.
fn action_hint(sim: &LobbySim, p: &LPlayer) -> Option<(Icon, Color)> {
    let whole = |i: Icon| (i, Color::WHITE);
    let leave = whole(if p.ready { Icon::Undo } else { Icon::Check });
    if let Some((k, e)) = sim.ride(p.slot) {
        return (e.seated() && sim.cars[k].gate()).then_some(leave);
    }
    let Some(spot) = p.spot() else { return sim.cars.iter().any(|c| c.board(p, &sim.cars).is_some()).then_some(whole(Icon::Next)) };
    Some(match spot {
        Spot::Mirror => whole(Icon::Hanger),
        Spot::Board => (Icon::Gear, T_INK),
        Spot::Door => leave,
        Spot::Fridge if sim.fetching().is_some() || p.held.play.is_some() => return None,
        Spot::Fridge => whole(Icon::Bolt),
        // лампочка погаснет — серая
        Spot::Valve => (Icon::Bulb, if sim.dark { Color::WHITE } else { Color::srgb(0.5, 0.55, 0.6) }),
        Spot::Gun(gun) => whole(if p.holds(gun) { Icon::Undo } else { Icon::Push }),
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
    mut texts: Query<(&mut Text, Option<&HudScore>, Option<&HudToast>, Option<&DoorCount>)>,
    (mut hint_key, mut hint_icon): (Query<&mut Cue, With<HintKey>>, Query<&mut Ico, With<HintIcon>>),
    mut hint_box: Query<(&mut Visibility, &mut Node), With<HudHint>>,
    (board, wardrobe): (Res<BoardUi>, Res<WardrobeUi>),
) {
    if heads.is_empty() {
        spawn_hud(&mut commands, &net);
    }
    toast.1 -= time.delta_secs();
    let windows = board.open || wardrobe.open;
    let hint = sim.player(net.slot).filter(|_| !sim.go && !windows).and_then(|p| action_hint(&sim, p));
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
    for (mut v, mut n) in &mut hint_box {
        v.set_if_neq(if hint.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        // за рулём — выше: под перекрестьем приборы
        let top = Val::Percent(if sim.ride(net.slot).is_some() { 38.0 } else { 60.0 });
        if n.top != top {
            n.top = top;
        }
    }
    for (mut t, sc, to, dc) in &mut texts {
        let s = if sc.is_some() {
            if sim.score == [0, 0] { String::new() } else { format!("{} : {}", sim.score[1], sim.score[0]) }
        } else if to.is_some() {
            if toast.1 > 0.0 { toast.0.clone() } else { String::new() }
        } else if dc.is_some() {
            if sim.all_ready() && !sim.go { (sim.door_t.ceil() as i32).to_string() } else { String::new() }
        } else {
            continue;
        };
        if t.0 != s {
            t.0 = s;
        }
    }
}

/// Имена над головами, рядом — галочка, если отметился. За стеной, убитого и издалека в темноте не видно; своего нет.
#[allow(clippy::type_complexity)]
fn tags(
    mut commands: Commands,
    (sim, net, sight): (Res<LobbySim>, Res<Net>, Res<view::Sight>),
    (ui_scale, look): (Res<UiScale>, Res<crate::look::Look>),
    cams: Query<&Camera, With<Camera2d>>,
    bodies: Query<(&Avatar, &Transform)>,
    mut tags: Query<(Entity, &NameTag, &mut Node, &mut Visibility)>,
) {
    let Ok(cam) = cams.single() else { return };
    // камеру этого кадра ещё не разнесли по `GlobalTransform`
    let (from, eye, k) = (GlobalTransform::from(sight.cam), sight.cam.translation, ui_scale.0.max(0.01));
    let others = || sim.players.iter().filter(|p| p.slot != net.slot);
    for p in others().filter(|p| !tags.iter().any(|t| t.1.0 == p.slot && t.1.1 == p.name)) {
        let node = Node { position_type: PositionType::Absolute, ..hbox(5.0) };
        commands.spawn((node, NameTag(p.slot, p.name.clone()), UiTransform::from_translation(Val2::percent(-50.0, -100.0)), Visibility::Hidden, ZIndex(-2), DespawnOnExit(AppState::Lobby))).with_children(|c| {
            c.spawn((tick(26.0), Show::Tick(p.slot)));
            if p.bot() {
                c.spawn(ico(Icon::Bot, 20.0, HUD_TEXT));
            }
            c.spawn(hud_text(p.name.clone(), SMALL, HUD_TEXT));
        });
    }
    for (e, tag, mut node, mut vis) in &mut tags {
        let Some(p) = others().find(|p| p.slot == tag.0 && p.name == tag.1) else {
            commands.entity(e).despawn();
            continue;
        };
        // у водителя — над крышей
        let tall = if sim.ride(p.slot).is_some_and(|r| r.1.time > 1.5) { 30.0 } else { p.m.tall(21.0) };
        let head = bodies.iter().find(|b| b.0.0 == p.slot).map(|b| b.1.translation + Vec3::Z * tall).filter(|_| p.dead <= 0.0);
        let at = head
            .filter(|&at| {
                let (to, far) = ((at - eye).normalize_or_zero(), at.distance(eye));
                strike(&plan::ALL, eye, to, far).is_none() && !(sim.dark && far > 60.0)
            })
            .and_then(|at| cam.world_to_viewport(&from, at).ok());
        vis.set_if_neq(if at.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let (Some(v), Some(screen)) = (at, cam.logical_viewport_size()) {
            let v = look.bent(v, screen);
            (node.left, node.top) = (Val::Px(v.x / k), Val::Px(v.y / k));
        }
    }
}

/// Головы в углу. Состав сменился — построить заново; каждый кадр — кто отметился и как связь.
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
    // звезда хозяина — только в компании
    let want: Vec<(u8, u8, bool)> = sim.players.iter().map(|p| (p.slot, p.character, net.online && Some(p.slot) == host)).collect();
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
                    p.spawn((face_tick(44.0), Show::Tick(slot)));
                    if host {
                        p.spawn((Ico(Icon::Star, T_GOLD), corner([Some(-8.0), Some(-8.0), None, None], 18.0, Display::Flex)));
                    }
                    if slot >= BOT {
                        p.spawn((Ico(Icon::Bot, CHALK), BackgroundColor(T_INK), corner([None, None, Some(-7.0), Some(-7.0)], 22.0, Display::Flex)));
                    }
                    p.spawn((Ico(Icon::Clock, T_RED), BackgroundColor(T_INK), corner([Some(-7.0), None, None, Some(-7.0)], 18.0, Display::None), Show::Lag(slot)));
                    p.spawn((Ico(Icon::Pause, CHALK), corner([Some(11.0), Some(11.0), None, None], 22.0, Display::None), Show::Away(slot)));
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

/// Видимость кода, подсказок и значков на головах.
fn paint_marks(sim: Res<LobbySim>, net: Res<Net>, paused: Res<crate::flow::Paused>, settings: Res<Settings>, mut learned: ResMut<Learned>, mut marks: Query<(&Show, &mut Node)>) {
    let me = sim.player(net.slot);
    if let Some(p) = me {
        learned.0 |= p.moving;
        learned.1 |= p.cd > 0.0 || p.hits > 0;
    }
    let ping = |slot: u8| net.pings.iter().find(|x| x.0 == slot).map_or(0, |x| x.1);
    let ride = sim.ride(net.slot);
    let driving = ride.is_some_and(|(_, e)| e.seat == crate::car_entry::Seat::Driver);
    let gate = ride.is_some_and(|r| sim.cars[r.0].gate());
    learned.3 |= learned.2 && !driving;
    learned.2 = driving;
    for (m, mut node) in &mut marks {
        let on = match *m {
            Show::Code => !paused.0,
            Show::Keys => ride.is_none() && !settings.on(crate::settings::Opt::Skip) && !(learned.0 && learned.1),
            // у шлагбаума та же клавиша отмечается, а не выпускает
            Show::Wheel => driving && !gate && !settings.on(crate::settings::Opt::Skip) && !learned.3,
            Show::Passenger => ride.is_some() && !driving && !gate && !settings.on(crate::settings::Opt::Skip),
            Show::Tick(s) => sim.player(s).is_some_and(|p| p.ready),
            Show::Lag(s) => (150..u16::MAX).contains(&ping(s)),
            Show::Away(s) => ping(s) == u16::MAX,
        };
        let d = if on { Display::Flex } else { Display::None };
        if node.display != d {
            node.display = d;
        }
    }
}

// ================================================================= доска объявлений

const B_ROWS: usize = 6;
const B_LABELS: [&str; B_ROWS - 2] = ["Боты", "Сила ботов", "Испытаний", "Раундов в каждом"];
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
/// Строка, которой в «Не глуши» нет: ботов, испытаний и раундов там не бывает.
#[derive(Component, Clone)]
struct NightOnly;
/// Карточка режима на доске: `true` — «Не глуши». Невыбранная — тусклая, на выбранной галочка.
#[derive(Component, Clone)]
struct ModeCard(bool);
#[derive(Component, Clone)]
struct ModeTick(bool);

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
    (art, mut nodes, mut cards): (Res<Art>, Query<(&mut Node, Option<&ModeTick>), Or<(With<NightOnly>, With<ModeTick>)>>, Query<(&ModeCard, &mut Outline, &Children)>),
    mut pictures: Query<&mut ImageNode>,
    (mut sfx, mut show): (MessageWriter<Sfx>, Local<Option<Option<String>>>),
) {
    let host = sim.host() == Some(net.slot);
    let me = sim.player(net.slot);
    // для снимков: CHUSHPANY_BOARD=1 или van — доска открыта сама, на этом режиме
    let show = show.get_or_insert_with(|| std::env::var("CHUSHPANY_BOARD").ok());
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
        let near = me.is_some_and(|p| p.spot() == Some(Spot::Board));
        let shown = me.and_then(|_| show.take());
        if (near && input.take && !paused.0) || shown.is_some() {
            ui.open = true;
            ui.draft = sim.night;
            ui.draft.van |= shown.as_deref() == Some("van");
            sel.0 = B0;
            sfx.write(Sfx::Click);
            commands.spawn((root_center(), BoardRoot, Modal(15), GlobalZIndex(15), DespawnOnExit(AppState::Lobby), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)))).with_children(|p| {
                p.spawn(panel(640.0)).with_children(|p| {
                    p.spawn(title("Доска объявлений", 32.0));
                    p.spawn(Node { justify_content: JustifyContent::Center, margin: UiRect::vertical(Val::Px(6.0)), ..hbox(26.0) }).with_children(|p| {
                        mode_card(p, false, "Мини-игры", &["luzha", "petarda", "vyshibaly"].map(|k| art.posters.get(k).cloned().unwrap_or_default()));
                        mode_card(p, true, "Не глуши", &[art.posters.get("neglushi").cloned().unwrap_or_default()]);
                    });
                    for (i, l) in B_LABELS.iter().enumerate() {
                        spinner_row(p, B0 + 1 + i, l);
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
    // у «Не глуши» между карточками и «Закрыть» строк нет
    let van = if host { ui.draft.van } else { sim.night.van };
    let there = |r: usize| !van || r == 0 || r == B_ROWS - 1;
    for (go, by) in [(input.up, B_ROWS - 1), (input.down, 1)] {
        if go {
            while {
                sel.0 = B0 + (sel.0 - B0 + by) % B_ROWS;
                !there(sel.0 - B0)
            } {}
            sfx.write(Sfx::Click);
        }
    }
    let d = input.right as i32 - input.left as i32;
    if d != 0 && host {
        let n = &mut ui.draft;
        let step = |opts: &[u8], v: u8| {
            let i = opts.iter().position(|x| *x == v).unwrap_or(1) as i32;
            opts[(i + d).clamp(0, opts.len() as i32 - 1) as usize]
        };
        match sel.0 - B0 {
            0 => n.van = d > 0,
            1 => n.bots = (n.bots as i32 + d).clamp(0, MAX_BOTS as i32) as u8,
            2 => n.difficulty = (n.difficulty as i32 + d).clamp(0, 2) as u8,
            3 => n.rounds = step(&ROUND_OPTS, n.rounds),
            4 => n.repeats = step(&REPEAT_OPTS, n.repeats),
            _ => {}
        }
        let n = *n;
        out.0.push(Cmd::Night { bots: n.bots, difficulty: n.difficulty, rounds: n.rounds, repeats: n.repeats, van: n.van });
        sfx.write(Sfx::Click);
    }
    if input.back || input.take || (input.confirm && sel.0 == B0 + B_ROWS - 1) {
        ui.open = false;
        for e in &roots {
            commands.entity(e).despawn();
        }
        return;
    }
    let n = if host { ui.draft } else { sim.night };
    let humans = sim.people().count();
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
    let long = if n.van { "Один заезд, 15–20 мин".to_string() } else { format!("Ночь примерно на {minutes} мин") };
    let note = if host { long } else { format!("{long}. Настраивает хозяин: {host_name}") };
    for (mut node, tick) in &mut nodes {
        let d = if tick.map_or(!n.van, |t| t.0 == n.van) { Display::Flex } else { Display::None };
        if node.display != d {
            node.display = d;
        }
    }
    for (card, mut edge, kids) in &mut cards {
        let on = card.0 == n.van;
        edge.set_if_neq(Outline::new(Val::Px(3.0), Val::ZERO, if !on { Color::NONE } else if sel.0 == B0 { T_ORANGE } else { CHALK }));
        for &k in kids {
            if let Ok(mut img) = pictures.get_mut(k) {
                let c = if on { Color::WHITE } else { Color::srgb(0.42, 0.42, 0.42) };
                if img.color != c {
                    img.color = c;
                }
            }
        }
    }
    for (mut t, v, nt) in &mut texts {
        let s = if let Some(v) = v {
            values[v.0 - B0 - 1].clone()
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

/// Карточка режима: афиши веером и подпись. Нажатие мышью — то же, что стрелка в её сторону.
fn mode_card(p: &mut ChildSpawnerCommands, van: bool, label: &str, posters: &[Handle<Image>]) {
    let (w, h) = (200.0, 172.0);
    p.spawn((
        Node { width: Val::Px(w), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::vertical(Val::Px(10.0)), row_gap: Val::Px(8.0), ..default() },
        BackgroundColor(T_INK.with_alpha(0.55)),
        Hot(B0, if van { Act::Right } else { Act::Left }),
        OwnLook,
        ModeCard(van),
    ))
    .with_children(|p| {
        let n = posters.len();
        // афиши лежат веером: абсолютные, чтобы нахлёстывались
        for (k, img) in posters.iter().enumerate() {
            let side = k as f32 - (n as f32 - 1.0) * 0.5;
            let pic = Node { position_type: PositionType::Absolute, top: Val::Px(10.0), left: Val::Px(w * 0.5 - h / 3.0 + side * 38.0), width: Val::Px(h / 1.5), height: Val::Px(h), ..default() };
            p.spawn((ImageNode::new(img.clone()), pic, UiTransform::from_rotation(Rot2::degrees(side * 7.0)), ZIndex(1 - side.abs() as i32)));
        }
        p.spawn(Node { height: Val::Px(h), ..default() });
        p.spawn(big(label, 20.0, CHALK));
        p.spawn((corner([Some(-10.0), Some(-10.0), None, None], 34.0, Display::None), Ico(Icon::Check, Color::WHITE), ZIndex(3), ModeTick(van)));
    });
}

/// Строка-переключатель «Название   ◀ значение ▶».
fn spinner_row(p: &mut ChildSpawnerCommands, row: usize, label: &str) {
    p.spawn((setting_row(row, 6.0), NightOnly)).with_children(|p| {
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
/// Масштаб спрайта в клетках.
const SMALL_K: f32 = 3.0;
const ROW_BG: Color = Color::srgba(0.35, 0.64, 0.62, 0.22);

/// Окно гардероба у зеркала (у каждого своё).
#[derive(Resource, Default, Clone)]
pub struct WardrobeUi {
    pub open: bool,
    /// Свой выбор: в окне виден сразу, в подвал идёт командой `Cmd::Look`.
    draft: (u8, u8),
    /// Что нарисовано: ряд, выбор, чужие чушпаны с номером цвета. Другое — окно собирается заново.
    shown: Option<(usize, (u8, u8), Vec<(u8, usize)>)>,
}

#[derive(Component, Clone)]
struct WardrobeRoot;
/// Плакат окна: клик мимо него закрывает гардероб.
#[derive(Component, Clone)]
#[require(bevy::ui::RelativeCursorPosition)]
struct WardrobePanel;

#[allow(clippy::too_many_arguments)]
fn wardrobe(
    mut commands: Commands,
    (input, paused, board): (Res<crate::flow::MenuInput>, Res<crate::flow::Paused>, Res<BoardUi>),
    (mouse, touches): (Res<ButtonInput<MouseButton>>, Res<Touches>),
    (art, sim, net): (Res<Art>, Res<LobbySim>, Res<Net>),
    mut ui: ResMut<WardrobeUi>,
    mut sel: ResMut<Sel>,
    mut out: ResMut<Outbox>,
    roots: Query<Entity, With<WardrobeRoot>>,
    panels: Query<&bevy::ui::RelativeCursorPosition, With<WardrobePanel>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Some(me) = sim.player(net.slot) else { return };
    if !ui.open {
        let near = me.spot() == Some(Spot::Mirror);
        if !(near && input.take && !paused.0 && !board.open) {
            return;
        }
        *ui = WardrobeUi { open: true, draft: (me.character, me.hat), shown: None };
        sel.0 = W0;
        sfx.write(Sfx::Click);
    } else {
        let click = mouse.just_pressed(MouseButton::Left) || touches.any_just_pressed();
        if input.confirm || input.back || input.take || me.lying() || (click && !panels.iter().any(|r| r.cursor_over())) {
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
                ui.draft.0 = to;
            } else {
                ui.draft.1 = to;
            }
            // звук и искры — когда подвал применит команду (`Fx::Mirror`)
            out.0.push(Cmd::Look { character: ui.draft.0, hat: ui.draft.1 });
        }
    }
    let others: Vec<(u8, usize)> = sim.people().enumerate().filter(|(_, p)| p.slot != net.slot).map(|(i, p)| (p.character, i)).collect();
    let key = (sel.0, ui.draft, others);
    if ui.shown.as_ref() == Some(&key) {
        return;
    }
    // ponytail: окно (~60 узлов) собирается заново на каждый шаг — дёшево и без рассинхрона рамок
    for e in &roots {
        commands.entity(e).despawn();
    }
    let (row, c, h) = (sel.0 - W0, ui.draft.0 as usize, ui.draft.1 as usize);
    let others = &key.2;
    // сам чушпан — слева, живьём, а за ним его отражение: подвал не затемняем
    let right = Node { align_items: AlignItems::FlexEnd, padding: UiRect::right(Val::Px(36.0)), ..root_center() };
    commands.spawn((right, WardrobeRoot, Modal(15), GlobalZIndex(15), DespawnOnExit(AppState::Lobby))).with_children(|p| {
        p.spawn((panel(560.0), WardrobePanel)).with_children(|p| {
            p.spawn(Node { justify_content: JustifyContent::Center, align_items: AlignItems::Baseline, ..hbox(14.0) }).with_children(|p| {
                p.spawn(text_center(CHARACTERS[c].name, 32.0, CHALK));
                p.spawn(text_center(CHARACTERS[c].kind, SMALL, PANEL_DIM));
            });
            // чушпаны и шапки; шапки — на своём чушпане, видно, как сядет
            p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(10.0), ..default() }).with_children(|p| {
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
                    wardrobe_row(p, 1, row == 1, (4, Vec2::new(92.0, 84.0)), HATS.len(), h, |p, i| look_node(p, &art, (c, i), SMALL_K, HAT_ROOM));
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

/// Чушпан в шапке для интерфейса: `k` — масштаб (px на пиксель старой сетки 16×16), `room` — запас сверху под шапку.
fn look_node(p: &mut ChildSpawnerCommands, art: &Art, (ch, hat): (usize, usize), k: f32, room: i32) {
    let side = 16.0 * k * 1.3;
    let u = side / crate::art::CELL;
    let top = room as f32 * k * 0.5;
    let (fx, fy) = (side * 0.5, top + side * 307.0 / 320.0);
    let at = |x: f32, y: f32, w: f32, h: f32| Node { position_type: PositionType::Absolute, left: Val::Px(x), top: Val::Px(y), width: Val::Px(w), height: Val::Px(h), ..default() };
    p.spawn(Node { width: Val::Px(side), height: Val::Px(fy), flex_shrink: 0.0, ..default() }).with_children(|p| {
        p.spawn((art.figure(ch, crate::art::frame::IDLE), at(0.0, top, side, side)));
        for (cell, z) in crate::art::hat_layers(hat) {
            let (o, rot, w) = crate::art::hat_pose(ch, hat, crate::art::frame::IDLE, false);
            let size = w * u;
            let (ax, ay) = (fx + o.x * u, fy - o.y * u);
            p.spawn((
                art.prop_node(Sheet::Hats, cell),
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

    #[test]
    fn footsteps_follow_the_listener() {
        let mut me = LPlayer::default();
        let mut p = LPlayer { pos: Vec2::new(0., -12.), ..default() };
        let close = nearby(&me, p.pos, Sfx::Patter);
        assert!(close.pan > 0.99);
        p.pos.y = -80.;
        assert!(nearby(&me, p.pos, Sfx::Patter).gain < close.gain);
        me.look.x = std::f32::consts::PI;
        assert!(nearby(&me, p.pos, Sfx::Patter).pan < -0.99);
        assert_eq!(nearby(&me, me.pos, Sfx::Patter).pan, 0.);
    }

    fn joined(slot: u8) -> Joined {
        Joined { slot, name: format!("игрок{slot}"), character: slot, hat: 0 }
    }

    const DT: f32 = 1.0 / 60.0;

    /// Подвал с игроками из слотов `0..n`: стоят порознь, каждый — где сказано, смотрит на `yaw`.
    fn cellar(at: &[(Vec2, f32)]) -> LobbySim {
        let mut sim = LobbySim::new(Night { bots: 0, ..default() }, 1);
        for (k, &(pos, yaw)) in at.iter().enumerate() {
            sim.join(&joined(k as u8));
            let p = &mut sim.players[k];
            (p.pos, p.look) = (pos, Vec2::new(yaw, 0.0));
        }
        // одному подвал приводит бота — тут он только мешал бы
        sim.players.truncate(at.len());
        sim
    }
    fn idle(_: u8) -> Intent {
        Intent::default()
    }
    fn press(who: u8, it: Intent) -> impl Fn(u8) -> Intent {
        move |s| if s == who { it } else { Intent::default() }
    }
    /// Встаёт так, чтобы смотреть на вещь в упор.
    fn stand_at(sim: &mut LobbySim, k: usize, what: Spot) {
        let at = plan::SPOTS.iter().find(|s| s.0 == what).unwrap().1;
        let room = if at.y > CELLAR.min.y { CELLAR } else { plan::RANGE };
        let from = if at.y > 0.5 { at.truncate() - Vec2::Y * 14.0 } else if at.y > -1.5 { at.truncate() - Vec2::Y * 12.0 } else { at.truncate() + Vec2::X * 14.0 };
        let p = &mut sim.players[k];
        p.pos = from.clamp(room.min + 5.0, room.max - 5.0);
        let to = at - p.eye();
        p.look = Vec2::new(to.y.atan2(to.x), to.normalize().z.asin());
        p.cd = 0.0;
    }

    #[test]
    fn shove_points_at_victim_and_respects_cooldown() {
        use std::f32::consts::PI;
        let mut sim = cellar(&[(Vec2::new(60.0, -50.0), PI), (Vec2::new(48.0, -50.0), 0.0)]);
        let push = press(0, Intent { action: true, ..default() });
        let fx = sim.step(&push, DT);
        assert!(fx.iter().any(|e| matches!(e, Fx::Push { slot: 0, dir, hit: true } if dir.x < -0.99)), "{fx:?}");
        assert!(sim.players[1].vel.x < 0.0 && sim.players[1].held.has(Effect::Stun));
        assert!(!sim.step(&push, DT).iter().any(|e| matches!(e, Fx::Push { .. })));
    }

    #[test]
    fn same_contact_for_every_outfit_and_rewound_pose() {
        let at = Vec2::new(0., -60.);
        let mut sim = cellar(&[(at + 40. * Vec2::X, 0.), (at, 0.)]);
        let from = sim.players[0].pos.extend(14.);
        let shoot = |sim: &LobbySim, lag| sim.ray_at(0, from, -Vec3::X, lag);
        let first = shoot(&sim, 0);
        assert!(matches!(first, (_, Mark::Man(1), true)));
        let reference = sim.target(&sim.players[1], 0).capsules();
        for skin in 0..CHARACTERS.len() {
            sim.look(1, skin as u8, (skin % HATS.len()) as u8);
            assert!(shoot(&sim, 0) == first, "скин {skin}");
            assert_eq!(sim.target(&sim.players[1], 0).capsules(), reference);
            let foot = |y| sim.ray_at(0, from.with_y(at.y + y).with_z(1.), -Vec3::X, 0);
            assert!(!matches!(foot(0.).1, Mark::Man(_)));
            for side in [-3., 3.] {
                assert!(matches!(foot(side), (_, Mark::Man(1), false)), "скин {skin}, нога {side}");
            }
        }
        let standing = sim.target(&sim.players[1], 0);
        sim.players[1].m.sink = 5.;
        let crouched = sim.target(&sim.players[1], 0);
        let p = &mut sim.players[1];
        p.history.record(standing);
        for _ in 0..6 { p.history.record(crouched); }
        p.pos.y += 12.;
        p.m.z = 18.;
        assert!(!matches!(shoot(&sim, 0).1, Mark::Man(_)));
        assert!(!matches!(shoot(&sim, 5).1, Mark::Man(_)));
        assert!(shoot(&sim, 6) == first);
        assert!(shoot(&LobbySim::decode(&sim.encode()).unwrap(), 6) == first);
    }

    #[test]
    fn full_pose_history_fits_lobby_snapshot() {
        let mut sim = cellar(&[(SPAWN, SPAWN_YAW); MAX_PLAYERS]);
        for _ in 0..=crate::common::Trail::MAX_LAG {
            sim.step(idle, DT);
        }
        let state = sim.encode();
        assert_eq!(sim.players.len(), MAX_PLAYERS);
        assert!(state.len() < 64 * 1024);
        assert_eq!(LobbySim::decode(&state).unwrap(), sim);
    }

    #[test]
    fn same_steps_and_snapshot() {
        use crate::minigames::paintball::pack;
        let mut a = LobbySim::new(Night::default(), 7);
        a.join(&joined(0));
        a.join(&joined(3));
        a.players[0].own = 7;
        a.players[0].up = true;
        let mut b = a.clone();
        // бегают, крутят головой, прыгают, стреляют: обе копии идут одинаково
        let input = |t: u32, s: u8| {
            let k = t as f32 * 0.02 + s as f32;
            Intent { aim: pack(Vec2::new(k, (k * 0.7).sin() * 0.4)), mv: Vec2::new((k * 1.3).sin(), 1.0).normalize(), action: t % 7 == 0, action_held: t % 90 < 40, jump: t % 50 == 0, alt: t % 37 == 0, duck: t % 130 > 100, alt_held: t % 200 > 90, ..default() }
        };
        for t in 0..900 {
            assert_eq!(a.step(|s| input(t, s), DT), b.step(|s| input(t, s), DT));
        }
        assert_eq!(a, b);
        // снимок восстанавливается бит в бит и дальше идёт так же
        let mut c = LobbySim::decode(&a.encode()).unwrap();
        assert_eq!(c, a);
        for t in 900..1000 {
            a.step(|s| input(t, s), DT);
            c.step(|s| input(t, s), DT);
        }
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
    }

    #[test]
    fn gestures_survive_joining_and_playing_dead_is_only_a_pose() {
        let mut sim = cellar(&[(SPAWN, SPAWN_YAW)]);
        for what in Gesture::WHEEL {
            let pick = Intent { gesture: Some(what), ..default() };
            sim.step(press(0, pick), DT);
            for _ in 0..45 { sim.step(idle, DT); }
            let p = &sim.players[0];
            assert_eq!(p.held.play.unwrap().what, what);
            assert!(!p.lying() && p.hp == HP);
            let mut copy = LobbySim::decode(&sim.encode()).unwrap();
            for _ in 0..420 {
                assert_eq!(sim.step(idle, DT), copy.step(idle, DT));
            }
            assert_eq!(sim, copy);
            assert_eq!(sim.players[0].held.play.is_some(), what.looping());
            if what.looping() {
                let aim = crate::minigames::paintball::pack(Vec2::new(SPAWN_YAW + 0.5, 0.));
                copy.step(press(0, Intent { aim, ..default() }), DT);
                assert_eq!(copy.players[0].held.play.unwrap().what, what);
                copy.step(press(0, Intent { aim, mv: Vec2::Y * 0.12, ..default() }), DT);
                assert!(copy.players[0].held.play.is_none(), "{what:?}");
                sim.step(press(0, pick), DT);
                assert!(sim.players[0].held.play.is_none());
            }
        }
    }

    #[test]
    fn fridge_and_wheel_share_the_drink_even_after_joining() {
        let mut sim = cellar(&[(SPAWN, SPAWN_YAW)]);
        stand_at(&mut sim, 0, Spot::Fridge);
        sim.step(press(0, Intent { alt: true, ..default() }), DT);
        for _ in 0..50 { sim.step(idle, DT); }
        assert!(sim.fetching().is_some());
        assert_eq!(sim.players[0].held.dizziness(), 0);
        let mut copy = LobbySim::decode(&sim.encode()).unwrap();
        for _ in 0..250 {
            assert_eq!(sim.step(idle, DT), copy.step(idle, DT));
        }
        assert_eq!(sim, copy);
        assert_eq!(sim.players[0].held.dizziness(), 1);
        sim.step(press(0, Intent { gesture: Some(Gesture::Beer), ..default() }), DT);
        for _ in 0..180 { sim.step(idle, DT); }
        let held = &sim.players[0].held;
        assert_eq!((held.dizziness(), held.pace()), (2, 1.15));
        assert_eq!(LobbySim::decode(&sim.encode()).unwrap(), sim);
    }

    /// До каждой вещи можно подойти ногами, и взгляд на неё находит именно её.
    #[test]
    fn everything_is_within_reach() {
        let mut sim = cellar(&[(SPAWN, SPAWN_YAW)]);
        for (what, _) in plan::SPOTS {
            stand_at(&mut sim, 0, what);
            let was = sim.players[0].pos;
            assert_eq!(sim.players[0].spot(), Some(what));
            sim.step(idle, DT);
            assert!(sim.players[0].pos.distance(was) < 1.0, "{what:?}: стоит в стене");
            let before = (sim.players[0].character, sim.players[0].hat);
            let fx = sim.step(press(0, Intent { alt: true, ..default() }), DT);
            // гардероб и доска открываются у самого игрока, остальное слышно всем; и никто не подпрыгнул
            assert_eq!(fx.is_empty(), matches!(what, Spot::Mirror | Spot::Board), "{what:?}: {fx:?}");
            if what == Spot::Fridge {
                assert_eq!(sim.players[0].held.pace(), 1.);
                for _ in 0..(5. / DT) as usize { sim.step(idle, DT); }
                assert_eq!(sim.players[0].held.pace(), 1.15);
            }
            assert!(sim.players[0].m.ground && before == (sim.players[0].character, sim.players[0].hat));
            if let Spot::Gun(gun) = what {
                assert!(sim.players[0].holds(gun));
            }
        }
        assert_eq!(sim.players[0].own, 7);
        assert!(sim.dark && sim.players[0].ready && sim.players[0].held.has(Effect::Dizzy));
        // то же оружие ещё раз — повесил обратно
        sim.players[0].cd = 0.0;
        sim.step(press(0, Intent { alt: true, ..default() }), DT);
        assert!(!sim.players[0].holds(Weapon::Knife) && sim.players[0].own == 3);
    }

    #[test]
    fn knife_kills_in_two_slashes_or_one_stab_even_at_head_height() {
        for stab in [false, true] {
            let mut sim = cellar(&[(Vec2::new(18., -60.), std::f32::consts::PI), (Vec2::new(0., -60.), 0.)]);
            sim.ball = Vec3::new(60., -90., BALL_R);
            sim.players[0].arms.take(Weapon::Knife);
            (sim.players[0].own, sim.players[0].up) = (4, true);
            let hit = press(0, Intent { action: !stab, ads: stab, ..default() });
            for n in 1..=if stab { 1 } else { 2 } {
                for _ in 0..30 {
                    sim.step(idle, DT);
                }
                sim.step(&hit, DT);
                assert_eq!(sim.players[0].hits, n);
                assert_eq!(sim.players[0].heads, 0);
                assert_eq!(sim.players[1].dead > 0., stab || n == 2);
            }
        }
    }

    /// Убитый лежит две секунды, встаёт там же и ещё пять секунд неуязвим.
    #[test]
    fn dies_and_rises_on_the_spot() {
        use std::f32::consts::PI;
        let mut sim = cellar(&[(Vec2::new(40.0, -60.0), PI), (Vec2::new(0.0, -60.0), 0.0)]);
        sim.ball = Vec3::new(60.0, -90.0, BALL_R);
        sim.players[0].arms.take(Weapon::Ak);
        (sim.players[0].own, sim.players[0].up) = (1, true);
        let fire = press(0, Intent { action: true, action_held: true, ads: true, ..default() });
        let mut t = 0;
        while sim.players[1].dead <= 0.0 {
            sim.step(&fire, DT);
            t += 1;
            assert!(t < 240, "за четыре секунды не попал");
        }
        assert!(sim.players[0].hits > 0 && sim.players[1].hp == 0);
        let at = sim.players[1].pos;
        // лежачий никуда не идёт и ничего не жмёт
        let run = press(1, Intent { aim: crate::minigames::paintball::pack(Vec2::ZERO), mv: Vec2::Y, action: true, jump: true, ..default() });
        let mut lay = 0;
        while sim.players[1].dead > 0.0 {
            sim.step(&run, DT);
            lay += 1;
        }
        assert!((lay as f32 * DT - LIE).abs() < 0.05, "лежал {lay} тактов");
        // такт, в котором встал, уже идёт
        assert!(sim.players[1].pos.distance(at) < 2.0 && sim.players[1].hp == HP);
        // пять секунд пули отскакивают, потом снова бьют
        let (mut safe, mut bounced) = (0, 0);
        let hits_before = sim.players[0].hits;
        while sim.players[1].held.has(Effect::Safe) {
            bounced += sim.step(&fire, DT).iter().filter(|f| matches!(f, Fx::Hurt { slot: 1, dead: None, .. })).count();
            assert!(sim.players[1].hp == HP && sim.players[1].dead <= 0.0);
            safe += 1;
        }
        assert_eq!(sim.players[0].hits, hits_before);
        assert_eq!(sim.players[0].guarded_hits as usize, bounced);
        assert!((safe as f32 * DT - SAFE).abs() < 0.05 && bounced > 0, "неуязвим {safe} тактов, отскочило {bounced}");
        sim.players[0].arms.take(Weapon::Ak);
        assert!((0..240).any(|_| {
            sim.step(&fire, DT);
            sim.players[1].dead > 0.0
        }));
    }

    #[test]
    fn targets_fall_and_rise() {
        let mut sim = cellar(&[(Vec2::new(-30.0, -165.0), 0.0)]);
        (sim.players[0].own, sim.players[0].up) = (1, true);
        sim.players[0].arms.take(Weapon::Rifle);
        for _ in 0..60 {
            sim.step(idle, DT); // достал
        }
        for k in 0..TARGETS {
            let mid = |sim: &LobbySim| (plan::target(k, sim.clock)[0] + plan::target(k, sim.clock)[1]) * 0.5;
            sim.players[0].pos = Vec2::new(if k < plan::JARS { -34.0 } else { [18.0, 24.0, -10.0, 0.0][k - plan::JARS] }, -165.0);
            // соседняя мишень может заслонить: остальные лежат
            sim.down = std::array::from_fn(|j| (j != k) as u8 as f32);
            let to = mid(&sim) - sim.players[0].eye();
            let hit = sim.ray(0, sim.players[0].eye(), to.normalize()).1;
            assert!(hit == Mark::Target(k), "мишень {k} не простреливается");
        }
        sim.down = [plan::BACK; TARGETS];
        let t = (0..600).find(|_| {
            sim.step(idle, DT);
            sim.down[0] <= 0.0
        });
        assert!((t.unwrap() as f32 * DT - plan::BACK).abs() < 0.1);
    }

    /// Из подвала в тир и обратно ходят ногами; лежачего и дивана хватает, чтобы остановить.
    #[test]
    fn walks_through_the_gate() {
        use crate::minigames::paintball::pack;
        use std::f32::consts::FRAC_PI_2;
        let mut sim = cellar(&[(Vec2::new(0.0, -80.0), -FRAC_PI_2)]);
        sim.ball = Vec3::new(60.0, -90.0, BALL_R);
        let go = press(0, Intent { aim: pack(Vec2::new(-FRAC_PI_2, 0.0)), mv: Vec2::Y, alt_held: true, ..default() });
        for _ in 0..120 {
            sim.step(&go, DT);
        }
        let y = sim.players[0].pos.y;
        assert!(y < plan::RANGE.max.y && y > plan::COUNTER.0, "не прошёл в тир: {y}");
        // мяч в тир не закатывается
        sim.ball = Vec3::new(0.0, -100.0, BALL_R);
        sim.ball_v = Vec3::new(0.0, -300.0, 0.0);
        for _ in 0..60 {
            sim.step(idle, DT);
            assert!(CELLAR.contains(sim.ball.truncate()));
        }
    }

    #[test]
    fn ready_at_the_door_starts_the_night() {
        let mut d = cellar(&[(SPAWN, 0.0); 3]);
        for k in 0..3 {
            stand_at(&mut d, k, Spot::Door);
            d.players[k].pos.x += k as f32 * 6.0 - 6.0;
        }
        // просто стоять у двери — не отметка
        for _ in 0..(COUNTDOWN * 60.0) as usize + 2 {
            d.step(idle, DT);
        }
        assert!(!d.go);
        let take = |who: &'static [u8]| move |s: u8| Intent { alt: who.contains(&s), ..default() };
        let fx = d.step(take(&[0, 1]), DT);
        assert_eq!(fx.iter().filter(|e| matches!(e, Fx::Ready(_, true))).count(), 2);
        assert!(d.players[0].ready && d.players[1].ready && !d.players[2].ready);
        // отметка остаётся, куда бы ни ушёл
        d.players[0].pos = Vec2::new(0.0, -60.0);
        d.players[0].held.add(Effect::Stun, 0.8);
        // ушёл неотмеченный — отсчёт по оставшимся, снимок помнит отметки
        d.leave(2);
        assert_eq!(LobbySim::decode(&d.encode()).unwrap(), d);
        for _ in 0..(COUNTDOWN * 60.0) as usize - 10 {
            d.step(idle, DT);
        }
        assert!(!d.go && d.players[0].ready);
        // второй передумал у двери — отсчёт заново; отметился снова — дотикал
        d.step(take(&[1]), DT);
        assert!(!d.players[1].ready && d.door_t == COUNTDOWN);
        d.players[1].cd = 0.0;
        d.step(take(&[1]), DT);
        for _ in 0..(COUNTDOWN * 60.0) as usize + 2 {
            d.step(idle, DT);
        }
        assert!(d.go);
        assert_eq!(d.host(), Some(0));
        // после ночи отметки сброшены, оружие осталось в тире
        d.regroup();
        assert!(d.players.iter().all(|p| !p.ready && p.own == 0));
    }

    /// Хозяин вышел — хозяин следующий, и вернувшийся на свой слот прежний его не сменяет (на сервере — тест `host_passes_on`).
    #[test]
    fn host_passes_on() {
        let mut d = cellar(&[(SPAWN, 0.0); 3]);
        assert_eq!(d.host(), Some(0));
        d.leave(0);
        assert_eq!(d.host(), Some(1));
        d.join(&joined(0));
        assert_eq!(d.host(), Some(1));
        // и у зашедшего по снимку тоже
        assert_eq!(LobbySim::decode(&d.encode()).unwrap().host(), Some(1));
        d.leave(1);
        d.leave(2);
        assert_eq!(d.host(), Some(0));
    }

    /// Боты приходят, как только их попросили: готовы, бродят, не застревают, а люди вытесняют их с мест.
    #[test]
    fn bots_stroll_ready_and_give_way() {
        let mut s = LobbySim::new(Night { bots: 5, ..default() }, 3);
        assert!(s.players.is_empty());
        s.join(&joined(4));
        assert_eq!((s.players.len(), s.host()), (6, Some(4)));
        assert!(s.players[1..].iter().all(|p| p.bot() && p.ready) && !s.all_ready());
        // за каждые полминуты каждый успевает куда-то сходить; толчки не мешают
        let mut far = vec![0.0f32; 6];
        let mut hall = false;
        for lap in 0..6 {
            let from: Vec<Vec2> = s.players.iter().map(|p| p.pos).collect();
            far.fill(0.0);
            for t in 0..1800 {
                if t == 900 {
                    s.players[1 + lap % 5].vel = Vec2::new(150.0, -90.0);
                }
                s.step(idle, DT);
                for (k, p) in s.players.iter().enumerate() {
                    far[k] = far[k].max(p.pos.distance(from[k]));
                    hall |= p.pos.y < plan::RANGE.max.y;
                    assert!(p.pos.is_finite() && p.pos.y > plan::COUNTER.0, "{} ушёл за прилавок: {}", p.name, p.pos);
                }
            }
            assert!(far[1..].iter().all(|d| *d > 25.0), "круг {lap}: кто-то стоит: {far:?}");
        }
        assert!(hall, "в тир никто не зашёл");
        // человек отметился — ботов ждать не надо
        s.players[0].ready = true;
        assert!(s.all_ready());
        // людей прибавилось — боты уступают места, хозяин прежний; ушли все — уходят и боты
        for k in [0, 1, 2, 3, 5, 6, 7] {
            s.join(&joined(k));
        }
        assert_eq!((s.players.len(), s.people().count(), s.host()), (MAX_PLAYERS, 8, Some(4)));
        assert!(s.players[..8].iter().all(|p| !p.bot()));
        for k in 0..8 {
            s.leave(k);
        }
        assert!(s.players.is_empty());
    }

    #[test]
    fn goals_and_bots() {
        let mut g = LobbySim::new(Night::default(), 1);
        g.ball = Vec3::new(-84.0, -60.0, BALL_R);
        g.ball_v = Vec3::new(-200.0, 0.0, 0.0);
        let fx = g.step(idle, DT);
        assert_eq!(g.score, [1, 0]);
        assert!(fx.contains(&Fx::Goal(0)));
        assert_eq!(Night { bots: 9, ..default() }.bots_for(3), 7);
        assert_eq!(Night { bots: 0, ..default() }.bots_for(1), 1);
        assert_eq!(Night { bots: 5, van: true, ..default() }.bots_for(1), 0);
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Avatar>();
    r.comp::<BallAt>();
    r.comp::<CarAt>();
    r.comp::<HudScore>();
    r.comp::<HudToast>();
    r.comp::<HudHead>();
    r.comp::<DoorCount>();
    r.comp::<HudHint>();
    r.comp::<HintKey>();
    r.comp::<HintIcon>();
    r.comp::<NameTag>();
    r.comp::<HudHeads>();
    r.comp::<HeadFace>();
    r.comp::<Show>();
    r.comp::<BoardRoot>();
    r.comp::<BoardValue>();
    r.comp::<BoardNote>();
    r.comp::<NightOnly>();
    r.comp::<ModeCard>();
    r.comp::<ModeTick>();
    r.comp::<WardrobeCell>();
    r.comp::<WardrobeRoot>();
    r.comp::<WardrobePanel>();
    r.res::<WardrobeUi>();
    r.res::<LobbySim>();
    r.res::<LobbyFx>();
    r.res::<BoardUi>();
    r.res::<Toast>();
    r.res::<Learned>();
}
