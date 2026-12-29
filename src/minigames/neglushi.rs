//! «Не глуши»: смена на Газели казино «Семь вёрст». Спека — docs/NE-GLUSHI-CASINO.md.
//!
//! Всё считается в метрах и на каждом компьютере одинаково: сервер раздаёт только нажатия. Дорога — `neglushi_road.rs`,
//! железо — `neglushi_van.rs`, люди, руки и вещи — `neglushi_crew.rs`, блокпосты и огонь — `neglushi_posts.rs`,
//! картинка — `neglushi_view.rs`.
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use bevy::prelude::*;

use super::kit::{Body, End, sorted};
use super::moves::{self, Moves, SPEED, SPRINT};
use super::paintball::{self, look_dir, unpack, wrap};
use super::weapons::Arms;
use super::zhiguli::{dir, overlap};
use super::{Game, playing};
use crate::audio::Sfx;
use crate::car_entry::METRE;
use crate::clay::doll::Blow;
use crate::common::*;

#[path = "neglushi_cabin.rs"]
mod cabin;
#[path = "neglushi_casino.rs"]
mod casino;
#[path = "neglushi_hall.rs"]
mod hall;
#[path = "neglushi_push.rs"]
mod push;
#[path = "neglushi_roulette.rs"]
mod roulette;
#[path = "neglushi_crew.rs"]
mod crew;
#[path = "neglushi_posts.rs"]
mod posts;
#[path = "neglushi_road.rs"]
mod road;
#[path = "neglushi_slots.rs"]
mod slots;
#[path = "neglushi_van.rs"]
mod van;
#[path = "neglushi_view.rs"]
mod view;

use crew::{At, Hold, Mate, Stand, Thing};
use posts::{Bar, Foe, Struck};
use road::{Kind, Road, Trouble};
use van::{Clank, Door, Jack, Tug, Tyre, Van, turn};

const G: Game = Game::Neglushi;

/// Фора и скорости бури, м/с, — от того, сколько до машины.
const HEAD_START: f32 = 90.;
/// На каком метре дороги стоит фургон.
const START: f32 = 24.;
/// Место в глубине бури, откуда пешком уже не выйти, м; и быстрее стольких секунд она не заносит, даже если летит.
const DEEP: f32 = 28.;
const CHOKE: f32 = 6.;
/// Фургон она точит: здоровья в секунду. Последние столько единиц песок густеет до полной слепоты.
pub(super) const GNAW: f32 = 2.;
const BURY: f32 = 40.;
const STORM: [(f32, f32); 3] = [(800., 70. / 3.6), (100., 22. / 3.6), (f32::MIN, 14. / 3.6)];
/// Сколько грязи садится на стекло и фары за секунду в глубокой жиже.
const SPLASH: f32 = 0.05;
/// Столько последних событий помнит заезд: экран берёт новые по номеру.
const EVENTS: usize = 48;

/// Вещь: одна в руках, остальное — в кузове на виду.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ware {
    /// Канистра и вода: сколько осталось, 0..1.
    Can(f32),
    Water(f32),
    Wheel(Tyre),
    Jack,
    /// Восемь патронов к пистолету.
    Ammo,
    Gun(Weapon, u8),
    /// Оторванная дверь: которая и сколько в петлях.
    Door(u8, f32),
    /// Горсть монет: сразу в карман.
    Coins(u8),
    /// Пособие: какая лампа что значит и чем это чинят.
    Book,
    /// Аптечка: одна — один поднятый.
    Medkit,
    /// Опечатанный груз: филиал назначения и номер места в накладной.
    Case(u32, u8),
    Battery,
    Wires,
    Hose,
    Food,
    Trinket,
    Mirror(u8),
    Lid,
}

/// Что случилось: экран добавит звук, пыль и толчок камеры. На игру не влияет.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Fx {
    Van(Clank),
    Shot { from: Vec3, to: Vec3, gun: Weapon, who: Option<u8>, hit: Struck },
    /// Взмахнул ножом; попал ли.
    Slash(u8, bool),
    Hurt(u8),
    Fall(u8),
    /// Ухватился; рука сорвалась.
    Grab(u8),
    /// Достал из слота или убрал.
    Draw(u8),
    Slip(u8),
    Step(u8, moves::Beat),
    /// Щёлкнул гайкой или домкратом; ударил по петле.
    Tick(u8),
    Strike(u8),
    /// Железо о железо или о землю: где.
    Clunk(Vec2),
    /// Чихнул и не завёлся.
    Choke,
    Rattle(Vec2),
    Creak(bool),
    Cab(crate::van_sound::VanSfx),
    Stamp(Vec2),
    HoodShut,
    /// Вещь вылетела из кузова.
    Lost(u16),
    /// Шлагбаум снесли.
    Break(u8),
    /// Отстал: теперь голосует впереди.
    Left(u8),
    /// Подобрал монеты. Дёрнул рычаг автомата; автомат остановился: сколько монет дал, 255 — выпала вещь.
    Coin(u8),
    Spin(u8),
    Pay(u8, u8),
}

/// Весь заезд.
#[derive(Resource, Clone)]
struct Run {
    road: Arc<Road>,
    van: Van,
    cab: cabin::Cab,
    shift: casino::Shift,
    table: roulette::Table,
    crew: Vec<Mate>,
    /// Вещи не исчезают из списка: их номер — имя.
    things: Vec<Thing>,
    foes: Vec<Foe>,
    bars: Vec<Bar>,
    /// Игровые автоматы, по порядку `Road::slots`.
    slots: Vec<slots::Slot>,
    /// На каком метре дороги фронт бури.
    storm: f32,
    /// Запасные магазины к пистолету — общие.
    mags: u8,
    /// Какой прочности петли были сначала.
    hinges: [f32; 4],
    /// Который из домкратов под машиной, сколько забито пальцев, льётся ли и попадает ли.
    jack: u16,
    pins: f32,
    stream: (f32, bool),
    /// Закипел на ходу: остывает неохотно.
    boils: bool,
    /// Кусок, на котором беда уже случилась или прошла мимо.
    met: usize,
    t: f32,
    end: End,
    won: Option<bool>,
    /// Пустая земля: стены считаем сами.
    on: moves::Ground,
    /// Автопрогон: на старте одни боты, они и едут.
    auto: bool,
    fx: VecDeque<(u32, Fx)>,
    count: u32,
}

impl Run {
    fn new(seed: u32, on: &[bool], rng: &mut GameRng) -> Run {
        let mut road = Road::new(seed);
        hall::build(&mut road, false);
        let hinges = std::array::from_fn(|_| rng.range(75., 125.));
        let van = Van::new(&road, START, hinges);
        let (foes, bars) = Run::enlist(&road);
        // двое уже в кабине, остальные — в кузове; людей перед стартом выводит `gather`
        let mut n = 0;
        let crew = on
            .iter()
            .map(|&on| {
                let (stand, pos) = match n {
                    0 | 1 => (Stand::Seat(n as u8), crew::seat(n as u8)),
                    2..5 => (Stand::Seat(n as u8), crew::seat(n as u8)),
                    _ => (Stand::Aboard, Vec2::new(crew::WALL - ((n - 5) / 2) as f32 * 0.45, if n % 2 == 0 { 0.32 } else { -0.32 })),
                };
                n += on as usize;
                Mate::new(on, stand, pos, van.yaw).paid(rng.int(0, 11) as u32)
            })
            .collect();
        let mut things: Vec<Thing> = [(Ware::Wheel(Tyre::Whole), At::Rack(crew::SPARE), Vec2::ZERO), (Ware::Can(1.), At::Cargo, Vec2::new(-1.65, -0.45)), (Ware::Jack, At::Cargo, Vec2::new(-1.2, -0.52)), (Ware::Book, At::Rack(crew::POCKET), Vec2::ZERO), (Ware::Medkit, At::Cargo, Vec2::new(-1.6, 0.5))]
            .into_iter()
            .map(|(w, at, p)| Thing::new(w, at, p))
            .collect();
        casino::load(&mut things, 1);
        Self::stock_road(&mut things, &road);
        Run {
            storm: van.spot.d - 180.,
            slots: vec![default(); road.slots.len()],
            shift: casino::Shift::new(on),
            cab: default(),
            table: roulette::Table::new(on.len()),
            road: Arc::new(road),
            van,
            crew,
            things,
            foes,
            bars,
            mags: 1,
            hinges,
            jack: 0,
            pins: 0.,
            stream: (0., false),
            boils: false,
            met: 0,
            t: 0.,
            end: End::default(),
            won: None,
            on: moves::Ground::new(vec![], |_| 0., vec![], Vec2::splat(1e6)),
            auto: false,
            fx: default(),
            count: 0,
        }
    }

    fn stock_road(things: &mut Vec<Thing>, road: &Road) {
        things.extend(road.loot.iter().map(|&(w, p, z)| Thing { z, still: z > 0., ..Thing::new(w, At::World, p) }));
        // с ржавых машин тоже снимают колёса: они уже стоят на кирпичах
        for s in road.solids.iter().filter(|s| s.what == road::What::Wreck) {
            let at = s.at + s.t * 1.2 - s.t.perp() * 0.95 * if s.seed > 0.5 { 1. } else { -1. };
            things.push(Thing { bolts: 1., yaw: s.t.y.atan2_x(s.t.x), ..Thing::new(Ware::Wheel(Tyre::Whole), At::World, at) });
        }
    }

    /// Начало для людей: все стоят за фургоном, мотор молчит, двери закрыты. Кому за руль, решают сами, —
    /// и первая же минута учит двери, ключу и тому, что ждать никто не будет.
    fn gather(&mut self) {
        let mut n = 0;
        for m in self.crew.iter_mut().filter(|m| m.on) {
            let (row, side) = ((n / 2) as f32, if n % 2 == 0 { 1. } else { -1. });
            *m = Mate::new(true, Stand::Ground, self.van.world(Vec2::new(-3.9 - 0.4 * row, side * (0.75 + 0.95 * row))), self.van.yaw).paid(m.coins);
            n += 1;
        }
    }

    /// Ещё не тронулись с места: пока так, экран подсказывает, с чего начать.
    fn starting(&self) -> bool {
        self.van.spot.d < START + 5.
    }

    /// Чего не хватает, чтобы починить, и куда это нести, в осях машины: домкрат, запаска или канистра.
    fn need(&self) -> Option<(Ware, Vec3)> {
        let v = &self.van;
        let hub = |w: usize| (Van::hub(w) * Vec2::new(1., 1.25)).extend(1.05);
        if v.speed() < 1. && let Some(w) = (0..4).find(|&w| v.wheels[w].tyre != Some(Tyre::Whole)) {
            match v.jack.filter(|j| j.wheel as usize == w) {
                None if v.jack.is_none() => return Some((Ware::Jack, hub(w))),
                Some(j) if j.lift > 0.55 && v.wheels[w].tyre.is_none() => return Some((Ware::Wheel(Tyre::Whole), hub(w))),
                _ => {}
            }
        }
        (v.fuel < 0.12).then(|| (Ware::Can(1.), crew::FILLER.extend(1.2)))
    }

    fn say(&mut self, f: Fx) {
        self.count += 1;
        self.fx.push_back((self.count, f));
        if self.fx.len() > EVENTS {
            self.fx.pop_front();
        }
    }

    /// До бури, м. Меньше нуля — накрыла.
    fn gap(&self) -> f32 {
        self.van.spot.d - self.storm
    }

    /// Насколько стемнело: старт на закате, к середине дороги — ночь.
    fn night(&self) -> f32 {
        let k = (self.van.spot.d / self.road.len * 1.9 - 0.12).clamp(0., 1.);
        k * k * (3. - 2. * k)
    }

    /// Кто едет. Вышел посреди заезда — роняет, что держал; вернулся — очнулся в кузове.
    fn roll_call(&mut self, on: impl Fn(usize) -> bool) {
        for i in 0..self.crew.len() {
            if self.crew[i].on == on(i) {
                continue;
            }
            if self.crew[i].on {
                self.release(i);
                self.table.leave(i);
                self.shift.ready[i] = false;
                self.drop_all(i);
                self.crew[i].on = false;
            } else {
                self.shift.participants[i] = true;
                let m = &self.crew[i];
                self.crew[i] = if self.shift.paid {
                    let yard = hall::Yard::finish(&self.road);
                    Mate::new(true, Stand::Ground, yard.gather(i), yard.facing())
                } else {
                    Mate::new(true, Stand::Aboard, Vec2::new(-0.6, 0.), m.look.x)
                }.paid(m.coins);
            }
        }
    }

    fn tick(&mut self, its: &[Intent], rng: &mut GameRng, dt: f32) {
        // пауза: такты идут, а время стоит
        if dt <= 0. {
            return;
        }
        self.t += dt;
        self.stream = (0., false);
        // на геймпаде «взять» и магазин на одной кнопке: пустой пистолет, а брать нечего — перезаряжает, а не бросает
        let mut its = its.to_vec();
        self.roulette(&mut its, rng, dt, self.leaving());
        for (i, it) in its.iter_mut().enumerate().filter(|(_, it)| it.alt && it.reload) {
            let boards = matches!(self.hop(i), Some((crew::Hop::Cling(_) | crew::Hop::In(_) | crew::Hop::Push(_) | crew::Hop::Rungs, _)));
            it.alt = !self.empty(i) || self.crew[i].grip.is_some() || self.target(i).is_some() || boards;
        }
        self.hands(&its, dt);
        self.throws(&mut its, dt);
        let its = &its[..];
        for (i, it) in its.iter().enumerate().filter(|x| self.crew[x.0].on).map(|x| (x.0, *x.1)).collect::<Vec<_>>() {
            // 1, 2 и обе сразу — три слота
            match (it.main, it.side) {
                (true, side) => self.draw(i, if side { 2 } else { 0 }),
                (_, true) => self.draw(i, 1),
                _ => {}
            }
            if it.knife {
                self.blade(i);
            }
            if self.crew[i].stand == Stand::Seat(0) && self.ware(i) == Some(Ware::Book) {
                // за рулём не читают
                self.wield(i, None);
            }
            if !(it.alt && self.leap(i)) && (it.alt || it.action && !self.shoots(i) && !self.reads(i)) {
                self.press(i, it.alt);
            }
        }
        let tugs = self.work(dt);
        self.drive(its, tugs, dt);
        self.walk(its, dt);
        self.under();
        self.cargo(dt);
        self.gates(dt);
        self.shoot(its, dt);
        self.guards(rng, dt);
        self.woes(rng, dt);
        self.spin_slots(rng, dt);
        self.weather(dt);
        self.strays(dt);
        self.service(rng, dt);
    }

    fn drive(&mut self, its: &[Intent], tugs: [Tug; 4], dt: f32) {
        let driver = self.driver();
        let u = driver.map_or(Vec2::ZERO, |i| Vec2::new(-its[i].mv.x, its[i].mv.y));
        if driver.is_some_and(|i| its[i].jump) {
            self.van.hand ^= true;
            self.say(Fx::Van(Clank::Hand));
        }
        let shove = self.shove(its);
        let mut out = vec![];
        let road = self.road.clone();
        // дверь под колесом: по ней выезжают из грязи
        let pads = std::array::from_fn(|w| {
            let hub = self.van.world(Van::hub(w));
            self.things.iter().any(|t| t.at == At::World && matches!(t.ware, Ware::Door(..)) && t.pos.distance_squared(hub) < 0.6)
        });
        for _ in 0..2 {
            let h = dt * 0.5;
            self.van.drive(&road, u, shove, pads, h, &mut out);
            self.van.collide(&road, &mut out);
            for k in 0..4 {
                self.van.swing(k, tugs[k], h, &mut out);
            }
            // на 90 км/ч за такт проезжают столбик насквозь — смотрим каждые полтакта
            self.van.clip(&road, &mut out);
        }
        self.van.engine(dt, &mut out);
        // домкрат: бросили раньше времени — осел; уехали с него — остался на дороге
        if let Some(mut j) = self.van.jack {
            let hub = self.van.wheels[j.wheel as usize];
            // или скатились: на склоне домкрат без ручника не держит
            let gone = u.y != 0. && self.van.on && hub.tyre.is_some() || self.van.speed() > 0.4;
            if gone {
                j.set = false;
            }
            if j.set {
                j.lift -= dt / 110.;
                j.set = j.lift > 0.6;
            } else if gone || !self.holds(Hold::Jack(j.wheel)) {
                j.lift -= dt * 0.9;
            }
            self.van.jack = Some(j).filter(|j| j.lift > 0.);
            if self.van.jack.is_none() {
                let hub = Van::hub(j.wheel as usize);
                let at = self.van.world(hub + Vec2::Y * hub.y.signum() * 0.45);
                self.things[self.jack as usize] = Thing::new(Ware::Jack, At::World, at);
                self.say(Fx::Clunk(at));
            }
        }
        for c in out {
            self.say(Fx::Van(c));
            match c {
                Clank::Clip(k) | Clank::Torn(k) => {
                    let (f, d) = (&van::FRAMES[k as usize], self.van.doors[k as usize]);
                    if c == Clank::Torn(k) {
                        // улетает со скоростью машины и ещё немного наружу
                        let p = f.at(d.angle, 0.5, 0.);
                        let vel = self.van.flow(p) * 0.8 + turn(f.swing(d.angle), self.van.yaw) * 1.5;
                        let mirror = self.cab.mirror.get_mut(k as usize).and_then(Option::take);
                        self.things.push(Thing { vel, mirror, z: 0.7, vz: 1.5, ..Thing::new(Ware::Door(k, 0.), At::World, self.van.world(p + f.swing(d.angle) * 0.4)) });
                    }
                    let vel = self.van.vel;
                    for i in 0..self.crew.len() {
                        if self.crew[i].on && self.crew[i].stand == Stand::Hang(k) {
                            self.leave(i, Vec2::ZERO);
                            if vel.length() > 2.5 {
                                self.fall(i, vel * 0.8);
                            }
                        }
                    }
                }
                Clank::Bump(k, _) if k > 0.35 => {
                    // удар бросает всех, кто стоит, вперёд
                    for m in self.crew.iter_mut().filter(|m| m.on && matches!(m.stand, Stand::Aboard | Stand::Roof)) {
                        m.vel += Vec2::X * k * if m.grip.is_some() { 0.8 } else { 2.6 };
                    }
                }
                Clank::WheelOff(w) => {
                    let Some(tyre) = self.van.wheels[w as usize].tyre.take() else { continue };
                    let at = self.van.world(Van::hub(w as usize) * Vec2::new(1., 1.3));
                    // колесо обгоняет машину
                    self.things.push(Thing { vel: self.van.vel * 1.25, vz: 1.2, z: 0.1, ..Thing::new(Ware::Wheel(tyre), At::World, at) });
                }
                _ => {}
            }
        }
    }

    /// Беды по дороге и грязь из-под колёс.
    fn woes(&mut self, rng: &mut GameRng, dt: f32) {
        let v = self.van.speed();
        let here = self.van.spot;
        if self.van.hand && v < 0.2 && self.van.health > 0. && self.van.health < 70. && self.road.garage(self.van.pos) {
            self.van.health = (self.van.health + 2. * dt).min(70.);
        }
        if here.path == 0 && here.piece > self.met && here.d > self.road.pieces[here.piece].from + 12. {
            self.met = here.piece;
            let mut out = vec![];
            // не больше двух бед разом
            match self.road.pieces[here.piece].trouble.filter(|_| self.van.woes() < 2) {
                Some(Trouble::Flat) => {
                    let whole: Vec<usize> = (0..4).filter(|&w| self.van.wheels[w].tyre == Some(Tyre::Whole)).collect();
                    if let Some(w) = rng.pick(&whole) {
                        (self.van.wheels[w].tyre, self.van.wheels[w].ran) = (Some(Tyre::Flat), 0.);
                        out.push(Clank::Pop(w as u8));
                    }
                }
                Some(Trouble::Hood) => self.van.pop_hood(&mut out),
                Some(Trouble::Glass) => {
                    self.van.glass = self.van.glass.max(0.85);
                    out.push(Clank::Mud);
                }
                Some(Trouble::Boil) => {
                    (self.boils, self.van.heat) = (true, self.van.heat.max(van::STEAM + 1.));
                    out.push(Clank::Steam);
                }
                None => {}
            }
            out.into_iter().for_each(|c| self.say(Fx::Van(c)));
        }
        // закипевший на ходу остывает вчетверо медленнее
        if self.boils {
            if self.van.heat < 18. {
                self.boils = false;
            } else if self.van.on && v >= 1.2 && !matches!(here.ground, road::Ground::Water(_)) {
                self.van.heat += dt * (0.35 + v * 0.42) * 0.75;
            }
        }
        let fast = (v / 7.).min(1.3);
        let dirt = |w: usize| self.road.find(self.van.world(Van::hub(w))).ground.dirty() * fast * SPLASH * dt;
        let (l, r) = (dirt(0), dirt(1));
        self.van.lamps = [(self.van.lamps[0] + l * 1.25).min(1.), (self.van.lamps[1] + r * 1.25).min(1.)];
        self.van.glass = (self.van.glass + (l + r) * 0.45).min(1.);
    }

    fn weather(&mut self, dt: f32) {
        let gap = self.gap();
        if self.t > HEAD_START {
            self.storm = (self.storm + STORM.iter().find(|s| gap > s.0).unwrap().1 * dt).min(self.road.len);
        }
        self.van.storm = gap < 0.;
    }

    /// Насколько занесло песком: ноль — на краю бури, единица — конец. Пешему — по глубине: назад к краю светлеет.
    /// Мимо голосующего проехали — его заметает и ставит дальше: забирает всегда то, что видно.
    /// Кто на машине, тому по ней: глубже — гуще, а под конец её здоровья не видно совсем ничего.
    pub fn sand(&self, i: usize) -> f32 {
        let (m, deep) = (&self.crew[i], -self.gap());
        if !m.rides() {
            // спрыгнул в буре — светлее не стало
            let deep = self.storm - self.road.find(m.pos).d;
            return m.sand.max(m.late()).max((deep / 60.).clamp(0., 0.5));
        }
        if deep <= 0. { 0. } else { (deep / 60.).min(0.5).max(1. - self.van.health / BURY).clamp(0., 1.) }
    }

    /// Чем кончилось: доехали, развалились или никого не осталось.
    fn verdict(&self) -> Option<bool> {
        if self.shift.finished {
            return Some(true);
        }
        // лежат все — поднять некому
        let left = self.crew.iter().any(|m| m.on && !m.away && !m.down);
        (self.van.health <= 0. || !left).then_some(false)
    }
}

// ---------------------------------------------------------------- Bevy

/// Фургон и его двери — отдельные сущности: их место, углы и крен предсказываются и сглаживаются по сети.
/// Рисует всё `view`, а здесь это просто числа в `Transform`.
#[derive(Component, Clone)]
struct Rig;
#[derive(Component, Clone)]
struct Leaf(u8);

/// Сколько идёт заставка: по ней считает `flow`.
pub(crate) use view::film::LONG;

pub fn plugin(app: &mut App) {
    view::plugin(app);
    app.add_systems(OnEnter(G), setup.before(view::setup))
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, logic.in_set(GameSet::Logic).run_if(playing(G)));
}

/// Едут только люди; боты — лишь в автопрогоне.
fn riding(roster: &Roster, auto: bool) -> impl Fn(usize) -> bool {
    move |i| auto || !roster.players[i].is_bot
}

fn setup(mut commands: Commands, roster: Res<Roster>, art: Res<crate::art::Art>, mut rng: ResMut<GameRng>) {
    let auto = roster.players.iter().all(|p| p.is_bot);
    let on: Vec<bool> = roster.ids().map(riding(&roster, auto)).collect();
    // для проверок: одна и та же дорога и сразу с нужного метра
    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok());
    let seed = rand::Rng::random::<u32>(&mut rng.0);
    let mut run = Run::new(env("CHUSHPANY_ROAD").map_or(seed, |s| s as u32), &on, &mut rng);
    run.auto = auto;
    // метр, кусок дороги или местность: `CHUSHPANY_AT=Ford`, `CHUSHPANY_AT=Gorge`, за двадцать метров до него
    let piece = |k: String| run.road.pieces.iter().find(|p| format!("{:?}", p.kind) == k || format!("{:?}", p.scape) == k).map(|p| p.from - 20.);
    let at = env("CHUSHPANY_AT").or_else(|| std::env::var("CHUSHPANY_AT").ok().and_then(piece));
    if let Some(d) = at {
        run.van = Van { on: true, ..Van::new(&run.road, d, run.hinges) };
        run.storm = d - 260.;
        run.met = run.van.spot.piece;
        let yaw = run.van.yaw;
        run.crew.iter_mut().for_each(|m| m.look.x = yaw);
    }
    if let Ok(what) = std::env::var("CHUSHPANY_SCENE") {
        run.stage(&what);
    } else if at.is_none() && (!auto || std::env::var_os("CHUSHPANY_FILM").is_some()) {
        // боты из-за фургона сами не придут: их сажаем сразу
        run.gather();
    }
    commands.spawn((Rig, rig(&run), DespawnOnExit(G)));
    for k in 0..4 {
        commands.spawn((Leaf(k), hinge(&run, k), DespawnOnExit(G)));
    }
    for i in roster.ids() {
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::ZERO);
        commands.entity(e).insert((Body::new(i), place(&run, i), DespawnOnExit(G)));
    }
    commands.insert_resource(run);
}

/// Место фургона в мире; крен, клевок и капот едут в растяжке, руль — в высоте.
fn rig(run: &Run) -> Transform {
    let v = &run.van;
    Transform { translation: (v.pos * METRE).extend(v.steer * 10.), rotation: Quat::from_rotation_z(v.yaw), scale: Vec3::new(1. + v.lean.x, 1. + v.lean.y, 1. + v.hood) }
}
fn hinge(run: &Run, k: u8) -> Transform {
    let d = &run.van.doors[k as usize];
    Transform::from_xyz(d.angle * 10., 0., 0.).with_scale(Vec3::new(1. + d.on as u8 as f32, 1. + d.latched as u8 as f32, 1.))
}
/// Кто на машине — в её осях (`scale.x` = 2), кто пешком — в мире (1). Так сидящий в кузове не отстаёт от кузова.
fn place(run: &Run, i: usize) -> Transform {
    let m = &run.crew[i];
    let mut t = Transform::from_translation((m.pos * METRE).extend(m.feet() * METRE));
    t.scale = Vec3::new(if m.rides() { 2. } else { 1. }, 1. + m.m.lean * 0.01, 1. + m.m.sink * 0.01);
    t
}

impl Run {
    /// Для снимков (`CHUSHPANY_SCENE=wheel`): первого — за дело, остальных — рядом. Дальше он сам водит рукой (`pilot`).
    fn stage(&mut self, what: &str) {
        let v = &mut self.van;
        let still = |v: &mut Van| (v.on, v.vel) = (false, Vec2::ZERO);
        let open = |a: f32| Door { angle: a, latched: false, ..Door::new(60.) };
        let mut near = |v: &Van, p: Vec2, k: usize| {
            if let Some(m) = self.crew.get_mut(k) {
                (m.stand, m.pos) = (Stand::Ground, v.world(p));
            }
        };
        let (mut item, mut grip) = (None, None);
        match what {
            "casino" | "roulette" | "delivery" => return self.stage_casino(what),
            "push" | "bumper" => return self.stage_push(what == "push"),
            "cargo" => (self.crew[0].stand, self.crew[0].pos, self.crew[0].look.x) = (Stand::Aboard, Vec2::new(-0.8, 0.1), wrap(v.yaw + PI)),
            "hang" | "wipe" | "pour" | "flee" => {
                v.doors[0] = open(1.);
                (self.crew[1].stand, self.crew[1].pos) = (Stand::Seat(0), crew::seat(0));
                (self.crew[0].stand, self.crew[0].pos) = (Stand::Hang(0), crew::hook(0, 1., false));
                match what {
                    "wipe" => (v.glass, grip) = (0.85, Some(Hold::Glass)),
                    "flee" => (self.storm, self.t) = (v.spot.d - 60., HEAD_START),
                    "pour" => (v.fuel, item, grip) = (0.3, Some(Ware::Can(0.8)), Some(Hold::Filler)),
                    _ => {}
                }
            }
            // три гайки на месте, четвёртая вывернута наполовину, пятой нет
            "nuts" => {
                still(v);
                (v.wheels[1].nuts, v.jack) = (0.72, Some(Jack { wheel: 1, lift: 1., set: true }));
                near(v, Vec2::new(1.2, -1.35), 0);
            }
            "wheel" => {
                still(v);
                (v.wheels[1].nuts, v.wheels[1].tyre, v.jack) = (0.5, Some(Tyre::Flat), Some(Jack { wheel: 1, lift: 1., set: true }));
                near(v, Vec2::new(1.2, -1.75), 0);
                near(v, Vec2::new(0.2, -1.9), 2);
                grip = Some(Hold::Nuts(1));
            }
            // на лестнице; на крыше; за рулём с затянутым ручником; колесо, у которого часть гаек отпущена
            "ladder" => {
                (self.crew[0].stand, self.crew[0].pos, self.crew[0].rung, self.crew[0].look) = (Stand::Ladder, crew::LADDER, 0.35, Vec2::new(wrap(v.yaw + 1.57), -0.15));
                if let Some(m) = self.crew.get_mut(1) {
                    (m.stand, m.pos, m.look.x) = (Stand::Roof, Vec2::new(-1., 0.1), v.yaw);
                }
            }
            "roof" => (self.crew[0].stand, self.crew[0].pos, self.crew[0].look) = (Stand::Roof, Vec2::new(-1.4, 0.2), Vec2::new(v.yaw, -0.35)),
            "brake" => {
                v.hand = true;
                (self.crew[0].stand, self.crew[0].pos, self.crew[0].look) = (Stand::Seat(0), crew::seat(0), Vec2::new(wrap(v.yaw - 0.3), -0.75));
            }
            // сидит в кузове лицом назад; читает пособие; за рулём, а горит полприборки
            "back" | "book" => {
                // место уступает тот, кто на нём сидел: он за рулём
                if let Some(m) = self.crew.get_mut(3) {
                    (m.stand, m.pos) = (Stand::Seat(0), crew::seat(0));
                }
                (self.crew[0].stand, self.crew[0].pos, self.crew[0].look) = (Stand::Seat(3), crew::seat(3), Vec2::new(wrap(v.yaw + PI), -0.12));
                if what == "book" {
                    let k = self.racked(crew::POCKET).unwrap() as u16;
                    self.pick(0, k);
                }
            }
            "dash" => {
                (self.crew[0].stand, self.crew[0].look) = (Stand::Seat(0), Vec2::new(v.yaw, -0.18));
                (v.wheels[1].tyre, v.heat, v.fuel) = (Some(Tyre::Flat), van::STEAM, 0.1);
            }
            // лопнуло, а домкрат ещё в кузове: значок над колесом
            "flat" => {
                still(v);
                v.wheels[1].tyre = Some(Tyre::Flat);
                near(v, Vec2::new(0.4, -3.2), 0);
                self.crew[0].look.x = wrap(v.yaw + 1.2);
            }
            "carry" | "shield" => {
                still(v);
                near(v, Vec2::new(-2.9, -1.6), 0);
                item = Some(if what == "carry" { Ware::Wheel(Tyre::Whole) } else { Ware::Door(3, 50.) });
                self.crew[0].look.x = v.yaw;
                if what == "shield" {
                    v.doors[3].on = false;
                }
            }
            "hood" => {
                still(v);
                (v.hood, v.shut, v.heat) = (1.1, false, 90.);
                near(v, Vec2::new(2.75, 0.1), 0);
                (item, grip) = (Some(Ware::Water(1.)), Some(Hold::Radiator));
            }
            "gun" => {
                still(v);
                near(v, Vec2::new(3.2, 1.3), 0);
                (item, self.crew[0].look.x) = (Some(Ware::Gun(Weapon::Pistol, 5)), v.yaw);
            }
            // слоты: автомат, канистра и домкрат
            "bag" => {
                still(v);
                near(v, Vec2::new(0.3, 2.2), 0);
                self.crew[0].look.x = wrap(v.yaw - 1.5);
                for (k, w) in [Ware::Can(0.6), Ware::Jack, Ware::Gun(Weapon::Ak, 24)].into_iter().enumerate() {
                    self.things.push(Thing::new(w, At::World, Vec2::ZERO));
                    self.pick(0, self.things.len() as u16 - 1);
                    if k == 0 {
                        self.draw(0, 0);
                    }
                }
                self.draw(0, 2);
            }
            // заглох насовсем: стрелка у кормы, а в лапах пустой пистолет
            "dead" => {
                still(v);
                near(v, Vec2::new(-5.2, 1.3), 0);
                (v.dead, self.mags) = (true, 2);
                (item, self.crew[0].look.x) = (Some(Ware::Gun(Weapon::Pistol, 0)), wrap(v.yaw - 0.35));
            }
            "down" => {
                still(v);
                near(v, Vec2::new(0.4, -1.8), 0);
                near(v, Vec2::new(0.4, -2.9), 1);
                (self.crew[1].down, item, grip) = (true, Some(Ware::Medkit), Some(Hold::Heal(1)));
            }
            "key" => (v.on, v.vel, grip) = (false, Vec2::ZERO, Some(Hold::Key)),
            "glove" => {
                still(v);
                (self.crew[1].stand, self.crew[1].pos) = (Stand::Aboard, Vec2::new(-0.6, 0.3));
                (self.crew[0].stand, self.crew[0].pos, grip) = (Stand::Seat(1), crew::seat(1), Some(Hold::Glove));
            }
            // буря забирает: пешего за семь секунд, фургон с людьми — за двенадцать
            "sand" => {
                still(v);
                near(v, Vec2::new(-6., 2.2), 0);
                (self.storm, self.t, self.crew[0].look.x) = (v.spot.d - 7., HEAD_START, wrap(v.yaw + 0.25));
            }
            "buried" => {
                still(v);
                (v.dead, self.storm, self.t, v.health) = (true, v.spot.d + 30., HEAD_START, 24.);
            }
            "storm" => (self.storm, self.t) = (v.spot.d - 45., HEAD_START),
            "mud" => (v.glass, v.lamps) = (0.7, [0.9, 0.4]),
            // дом у дороги: `Fuel` — с улицы, `Fuel1` — с порога, `Fuel2` — у самого автомата
            _ => {
                let (name, step) = what.split_at(what.trim_end_matches(char::is_numeric).len());
                if let Some(o) = self.road.sites.iter().find(|o| format!("{:?}", o.place) == name) {
                    *v = Van::new(&self.road, self.road.find(o.org).d, self.hinges);
                    self.storm = v.spot.d - 300.;
                    let (at, face) = self.road.slots.iter().copied().find(|s| s.0.distance(o.org) < 15.).unwrap_or((o.on(0., 2.), Vec2::X));
                    let spots = match step {
                        "2" => [at + face * 0.8, o.on(0., 3.)],
                        "1" => [o.on((o.door.0 + o.door.1) * 0.5, 0.5), at + face * 0.8],
                        _ => [o.on(-7., -8.5), o.on((o.door.0 + o.door.1) * 0.5, 0.5)],
                    };
                    for (m, p) in self.crew.iter_mut().zip(spots) {
                        (m.stand, m.pos) = (Stand::Ground, p);
                    }
                }
            }
        }
        if let Some(w) = item {
            self.things.push(Thing::new(w, At::World, Vec2::ZERO));
            self.pick(0, self.things.len() as u16 - 1);
        }
        self.crew[0].grip = grip;
        // смотрит на то, за что держится
        if let Some((_, p, _)) = grip.and_then(|h| self.spots(0).into_iter().find(|s| s.0 == h)) {
            self.crew[0].look = self.gaze(0, p);
        }
    }
}

/// Автопрогон: первый ведёт по середине дороги, остальные едут.
fn bots(roster: Res<Roster>, run: Res<Run>, mut intents: ResMut<Intents>) {
    for i in roster.ids().filter(|&i| roster.players[i].is_bot) {
        intents.set(i, if run.crew[i].on { run.pilot(i) } else { Intent::default() });
    }
}

impl Run {
    /// Куда глядеть, чтобы видеть точку машины `p`.
    fn gaze(&self, i: usize, p: Vec3) -> Vec2 {
        let to = p - self.eye(i).0;
        // кто едет, наклоняется вместе с машиной, а пеший стоит прямо
        let (to, yaw) = if self.crew[i].rides() { (to, self.van.yaw) } else { (self.van.axes() * to, 0.) };
        Vec2::new(wrap(to.y.atan2_x(to.x) + yaw), to.z.atan2_x(to.truncate().length()))
    }

    /// Самый простой экипаж: сидящий за рулём заводит и едет, прочие просто смотрят вперёд.
    fn pilot(&self, i: usize) -> Intent {
        let (m, v) = (&self.crew[i], &self.van);
        if self.table.seated(i) {
            return Intent { aim: self.table.cursor(i), ..default() };
        }
        if hall::Yard::finish(&self.road).crossed(m.pos) && m.stand == Stand::Ground {
            return Intent { aim: paintball::pack(m.look), ..default() };
        }
        if let Some(Hold::Bumper(k)) = m.grip {
            return Intent { mv: Vec2::Y, aim: paintball::pack(self.gaze(i, push::bar(k))), ..default() };
        }
        if m.stand == Stand::Ground && v.hand && v.dead && !v.on {
            return Intent { aim: paintball::pack(m.look), ..default() };
        }
        if let Some(Hold::Heal(j) | Hold::Mate(j)) = m.grip {
            // поднимают и втаскивают удержанием: просто смотрит на него
            let to = v.inside(self.spot(j as usize).extend(self.road.up(self.spot(j as usize)) + 0.3));
            return Intent { aim: paintball::pack(self.gaze(i, to)), action_held: true, ..default() };
        }
        if m.grip.is_some_and(|h| h != Hold::Key) {
            // водит рукой по кругу: сойдёт для любого дела
            let c = Vec2::new((self.t * 5.).sin_x(), (self.t * 5.).cos_x()) * 0.28;
            return Intent { aim: paintball::pack(m.look + c), action_held: true, ..default() };
        }
        // у дома глядит на автомат, а дотянется — играет, пока есть на что
        if m.stand == Stand::Ground && let Some((k, &(at, _))) = self.road.slots.iter().enumerate().find(|(_, s)| s.0.distance(m.pos) < 24.) {
            let hold = Hold::Slot(k as u8);
            let to = self.spots(i).into_iter().find(|s| s.0 == hold).map_or(self.off(at, 0.9), |s| s.1);
            let look = self.gaze(i, to);
            return Intent { aim: paintball::pack(look), action: m.coins > 0 && self.slots[k].t <= 0. && self.target(i) == Some(hold) && self.t.fract() < 0.1, ..default() };
        }
        if m.stand != Stand::Seat(0) {
            // с лавки в кузове смотрит на бурю
            let back = if matches!(m.stand, Stand::Seat(2..)) { PI } else { 0. };
            let down = if self.reads(i) { -0.44 } else { -0.1 };
            return Intent { aim: paintball::pack(Vec2::new(wrap(v.yaw + back), down)), ..default() };
        }
        if !v.on && v.fuel > 0. {
            // смотрит на ключ и держит кнопку, пока не схватит
            let key = self.spots(i).into_iter().find(|s| s.0 == Hold::Key).map_or(m.look, |s| self.gaze(i, s.1));
            return Intent { aim: paintball::pack(key), action: m.grip.is_none() && key.distance(m.look) < 0.02, action_held: true, ..default() };
        }
        let speed = v.speed();
        // смотрит вперёд на секунду с лишним и держит середину
        let ahead = 5. + speed * 1.1;
        // болото объезжает по мелкому: глубокая колея вьётся то слева, то справа
        let deep = |lane: f32| [-0.75, 0.75].iter().map(|w| match self.road.find(self.road.pose(v.spot.path, v.spot.d + ahead, lane + w).0).ground { road::Ground::Mud(k) => k, _ => 0. }).fold(0., f32::max);
        let lane = [0., 1.2, -1.2, 2.4, -2.4].into_iter().min_by(|a, b| (deep(*a) + (a - v.spot.lane).abs() * 0.04).total_cmp(&(deep(*b) + (b - v.spot.lane).abs() * 0.04))).unwrap();
        let (to, _) = self.road.pose(v.spot.path, v.spot.d + ahead, if deep(0.) > 0.1 { lane } else { 0. });
        let off = v.local(to);
        let bend = off.y.atan2_x(off.x);
        // перед мостом и поворотами сбрасывает заранее
        let limit = |k: usize| match self.road.pieces.get(k).map(|p| p.kind) {
            Some(Kind::Bridge) => 6.,
            Some(Kind::Bends) => 8.,
            Some(Kind::Straight | Kind::Finish) => 22.,
            _ => 12.5,
        };
        let left = (self.road.pieces[v.spot.piece].to - v.spot.d - 12.).max(0.);
        let next: f32 = limit(v.spot.piece + 1);
        let want = limit(v.spot.piece).min((next * next + 4.4 * left).sqrt()) * (1. - bend.abs() * 1.2).max(0.35);
        Intent { mv: Vec2::new(-(bend * 3.2).clamp(-1., 1.), if speed < want { 1. } else { -((speed - want) * 0.5).clamp(0.4, 1.) }), aim: paintball::pack(Vec2::new(v.yaw, -0.05)), ..default() }
    }
}

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    (roster, intents): (Res<Roster>, Res<Intents>),
    mut rng: ResMut<GameRng>,
    mut run: ResMut<Run>,
    mut rigs: Query<&mut Transform, With<Rig>>,
    mut leaves: Query<(&Leaf, &mut Transform), Without<Rig>>,
    mut q: Query<(&mut Body, &mut Transform, &mut Critter), (Without<Rig>, Without<Leaf>)>,
    mut sfx: MessageWriter<Sfx>,
    (mut out, mut state): (MessageWriter<RoundOver>, ResMut<crate::flow::MatchState>),
) {
    let run = &mut *run;
    if run.end.due(&clock) {
        let won = run.won == Some(true);
        let note = run.summary(won);
        // на объезде метры свои: считаем от последнего куска большака
        let here = run.van.spot;
        state.way = if won { 1. } else { (if here.path == 0 { here.d } else { run.road.pieces[run.met].from }) / run.road.len };
        // место 0 — доехал, 1 — нет
        out.write(RoundOver { places: (0..run.crew.len()).map(|i| !(won && run.shift.journal.last().is_some_and(|entry| entry.arrived[i])) as u32).collect(), note: Some(note.into()) });
    }
    if run.end.over() {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    run.roll_call(riding(&roster, run.auto));
    let its: Vec<Intent> = roster.ids().map(|i| intents.get(i)).collect();
    let from = run.count;
    run.tick(&its, &mut rng, dt);
    // свои звуки — сразу, из предсказания; чужие и всё остальное — по событиям, на экране
    if let Some(me) = roster.me() {
        for (_, f) in run.fx.iter().filter(|f| f.0 > from) {
            match *f {
                Fx::Shot { gun, who: Some(i), .. } if i as usize == me => sfx.write(Sfx::Shot(gun)),
                Fx::Slash(i, _) if i as usize == me => sfx.write(Sfx::Slash),
                Fx::Step(i, moves::Beat::Jump) if i as usize == me => sfx.write(Sfx::Jump),
                Fx::Tick(i) if i as usize == me => sfx.write(Sfx::Click),
                Fx::Slip(i) if i as usize == me => sfx.write(Sfx::Slip),
                _ => continue,
            };
        }
    }
    for mut t in &mut rigs {
        *t = rig(run);
    }
    for (l, mut t) in &mut leaves {
        *t = hinge(run, l.0);
    }
    for (b, t, c) in &mut sorted(&mut q) {
        let m = &run.crew[b.i];
        **t = place(run, b.i);
        b.out = !m.on;
        c.anim = if !m.on { Anim::Hidden } else if m.down { Anim::Fail } else { Anim::Idle };
    }
    if run.won.is_none() {
        run.won = run.verdict().or(clock.time_up().then_some(false));
        if let Some(won) = run.won {
            run.end.mark(&clock);
            sfx.write(if won { Sfx::Win } else { Sfx::Fail });
        }
    }
}

pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Run>();
    r.comp::<Rig>();
    r.comp::<Leaf>();
    view::sim_types(r);
}

#[cfg(test)]
#[path = "neglushi_tests.rs"]
mod tests;
