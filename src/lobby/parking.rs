//! Подземный паркинг за левой стеной подвала: машины стоят где попало, в любую можно сесть и поехать.
//! Здесь — правила: кто за рулём, как едет и обо что бьётся. Физика — та же, что в «Жигулях». Как выглядит — `cars.rs`,
//! где стены и места — `plan.rs`. Машины едут в снимке подвала, поэтому никаких синусов мимо `Exact`.
use std::sync::LazyLock;

use super::*;
use crate::{
    car_entry::{DURATION, Entry, HANDLE, HINGE, LOW, METRE},
    minigames::zhiguli::{Car, HULL, Pedals, crash, dir, overlap},
    zhiguli_car::{PAINTS, deal},
};

/// Сколько машин на паркинге: от и до.
const CARS: (usize, usize) = (9, 14);
pub(super) const MOST: usize = CARS.1;
/// Кузов в единицах подвала: полдлины и полширины; высота.
const BODY_HALF: Vec2 = Vec2::new(HULL.x * METRE, HULL.y * METRE);
const ROOF: f32 = 1.425 * METRE - LOW;
/// На сколько чушпан обходит кузов.
const ROUND: f32 = 6.;
/// Когда при посадке захлопнулась дверь: тут заводится мотор и загораются фары.
const SHUT: f32 = 2.93;
/// Стоит без водителя: на ручнике.
const PARKED: Pedals = Pedals { wheel: 0., gas: 0., hand: true };
/// Куда выходят, в осях машины: через свою дверь, а если она прижата — где свободно.
const OUT: [Vec2; 6] = [Vec2::new(-7., 28.), Vec2::new(-7., -28.), Vec2::new(-56., 0.), Vec2::new(56., 0.), Vec2::new(-56., 28.), Vec2::new(56., -28.)];

/// Стены и столбы, о которые бьются машины, — в метрах.
static WALLS: LazyLock<Vec<Rect>> = LazyLock::new(|| {
    let low = |b: &&[Vec3; 2]| b[0].z < ROOF;
    plan::PARKING.iter().chain(&SOLIDS[1..2]).filter(low).map(|b| Rect { min: b[0].truncate() / METRE, max: b[1].truncate() / METRE }).collect()
});

fn corners(r: &Rect) -> [Vec2; 4] {
    [r.max, Vec2::new(r.max.x, r.min.y), r.min, Vec2::new(r.min.x, r.max.y)]
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Ride {
    /// Краска — `zhiguli_car::enamel`.
    pub paint: u8,
    /// Что навешано: `Kit::roll` от этого числа.
    pub kit: u16,
    /// Место — в метрах, как в «Жигулях».
    pub car: Car,
    pub driver: Option<(u8, Entry)>,
}

impl Ride {
    pub fn entry(&self, slot: u8) -> Option<Entry> {
        self.driver.filter(|d| d.0 == slot).map(|d| d.1)
    }
    /// Мотор работает, фары и габариты горят.
    pub fn lit(&self) -> bool {
        self.driver.is_some_and(|(_, e)| e.time >= SHUT)
    }
    pub fn at(&self) -> Vec2 {
        self.car.pos * METRE
    }
    /// Из осей машины в подвал и обратно.
    fn world(&self, p: Vec2) -> Vec2 {
        let nose = dir(self.car.yaw);
        self.at() + nose * p.x + nose.perp() * p.y
    }
    fn local(&self, p: Vec2) -> Vec2 {
        let (d, nose) = (p - self.at(), dir(self.car.yaw));
        Vec2::new(d.dot(nose), nose.perp_dot(d))
    }
    /// Стоит и ничем не занята: такую не считаем.
    fn asleep(&self) -> bool {
        self.car.pedals.gas == 0. && self.car.vel == Vec2::ZERO && self.car.spin == 0.
    }
    /// Дотянется ли `p` до ручки водительской двери — и смотрит ли туда.
    pub fn reach(&self, p: &LPlayer) -> bool {
        let q = self.local(p.pos);
        let to = self.world((HINGE + HANDLE).truncate()) - p.pos;
        self.driver.is_none() && self.car.vel.length() < 0.5 && q.y > HINGE.y && q.y < 42. && q.x.abs() < 34. && p.m.ground && p.m.act == Gait::Walk && !p.lying() && to.normalize_or_zero().dot(p.ahead()) > 0.3
    }
    /// Подъехала носом к шлагбауму и встала: отсюда водитель отмечается, как у двери.
    pub fn gate(&self) -> bool {
        let (p, nose) = (self.at(), dir(self.car.yaw));
        nose.x < -0.7 && p.x < plan::ARM.0 + BODY_HALF.x + 34. && (plan::RAMP.0..plan::RAMP.1).contains(&p.y) && self.car.vel.length() < 2.
    }
    /// Докуда долетит луч до кузова.
    fn pierce(&self, from: Vec3, to: Vec3, far: f32) -> Option<f32> {
        let nose = dir(self.car.yaw);
        let way = Vec3::new(to.truncate().dot(nose), nose.perp_dot(to.truncate()), to.z);
        pierce(self.local(from.truncate()).extend(from.z), way, (-BODY_HALF).extend(0.), BODY_HALF.extend(ROOF), far).map(|h| h.0)
    }
}

/// Расставить машины заново: где, какого цвета, носом или кормой к стене.
pub(super) fn fill(luck: &mut u32) -> Vec<Ride> {
    let mut free: Vec<(usize, usize)> = (0..plan::ROWS.len()).flat_map(|r| (0..plan::BAYS).map(move |k| (r, k))).collect();
    let n = CARS.0 + (dice(luck) * (CARS.1 - CARS.0 + 1) as f32) as usize;
    let kits: Vec<u16> = (0..n).map(|_| (dice(luck) * 65536.) as u16).collect();
    let paints = deal(&kits, || dice(luck));
    std::iter::zip(kits, paints)
        .map(|(kit, paint)| {
            let (row, k) = free.swap_remove((dice(luck) * free.len() as f32) as usize);
            // паркуются не по линейке
            let mut wry = |by: f32| (dice(luck) - 0.5) * by;
            let at = plan::bay(row, k) + Vec2::new(wry(5.), wry(8.));
            let yaw = std::f32::consts::FRAC_PI_2 + wry(0.09);
            let back = dice(luck) < 0.5;
            let mut car = Car::put(at / METRE, if back { yaw - std::f32::consts::PI } else { yaw });
            car.pedals = PARKED;
            Ride { paint, kit, car, driver: None }
        })
        .collect()
}

/// Не встанет ли чушпан в стену или в другую машину.
fn free(cars: &[Ride], at: Vec2) -> bool {
    let near = Vec2::splat(ROUND) + BODY_HALF;
    plan::PARK.inflate(-9.).contains(at) && !WALLS.iter().any(|r| Rect { min: r.min * METRE, max: r.max * METRE }.inflate(8.).contains(at)) && cars.iter().all(|c| c.local(at).abs().cmpge(near).any())
}

/// Куда на самом деле шагнёт пеший: сквозь машину не пройти.
pub(super) fn around(cars: &[Ride], mut p: Vec2) -> Vec2 {
    for c in cars {
        let (q, half) = (c.local(p), BODY_HALF + ROUND);
        let deep = half - q.abs();
        if deep.min_element() > 0. {
            p = c.world(if deep.x < deep.y { Vec2::new(half.x.copysign(q.x), q.y) } else { Vec2::new(q.x, half.y.copysign(q.y)) });
        }
    }
    p
}

/// Ход того, кто сидит в машине, садится в неё или вылезает. `way` — вправо и вперёд. `false` — он пеший.
pub(super) fn ride(cars: &mut [Ride], p: &mut LPlayer, it: &Intent, way: Vec2, dt: f32, fx: &mut Vec<Fx>) -> bool {
    if p.lying() {
        // подстрелили у двери — машина снова ничья
        cars.iter_mut().filter(|c| c.entry(p.slot).is_some()).for_each(|c| (c.driver, c.car.pedals) = (None, PARKED));
        return false;
    }
    let (k, mut e, mut take) = match cars.iter().position(|c| c.entry(p.slot).is_some()) {
        Some(k) => (k, cars[k].entry(p.slot).unwrap(), it.alt),
        // порядок игроков общий: нажали вдвоём — место займёт первый
        None => match cars.iter().position(|c| it.alt && c.reach(p)) {
            Some(k) => {
                (p.m, p.vel, p.go, p.up, p.cue, p.moving) = (Moves { ground: true, ..default() }, Vec2::ZERO, Vec2::ZERO, false, false, false);
                (k, Entry::new(cars[k].local(p.pos)), false)
            }
            None => return false,
        },
    };
    if take && e.seated() && cars[k].gate() {
        if p.cd <= 0. {
            p.mark(fx);
        }
        take = false;
    }
    // на ходу не выходят
    take &= e.seated() && cars[k].car.vel.length() < 2.;
    if take {
        match OUT.iter().position(|&q| free(cars, cars[k].world(q))) {
            Some(0) => e.from = OUT[0],
            // дверь прижата: вылезает, где свободно
            Some(i) => {
                p.pos = cars[k].world(OUT[i]);
                (cars[k].driver, cars[k].car.pedals) = (None, PARKED);
                fx.push(Fx::Door(p.pos, true));
                return true;
            }
            None => {
                fx.push(Fx::Door(p.pos, false));
                take = false;
            }
        }
    }
    let was = e.time;
    let done = e.advance(take, dt);
    let past = |t: f32| (was < t) != (e.time < t);
    if past(0.5) || past(SHUT) {
        fx.push(Fx::Door(p.pos, past(SHUT) != e.exiting));
    }
    let c = &mut cars[k];
    c.car.pedals = if e.seated() { Intent { mv: way, action_held: it.action_held, ..default() }.into() } else { PARKED };
    c.driver = (!done).then_some((p.slot, e));
    p.pos = c.world(e.position().truncate());
    true
}

impl LobbySim {
    /// Машина, в которой сидит (или садится, или вылезает) игрок.
    pub(super) fn ride(&self, slot: u8) -> Option<(usize, Entry)> {
        self.cars.iter().enumerate().find_map(|(k, c)| Some((k, c.entry(slot)?)))
    }

    /// Первая на пути луча машина, кроме `skip`.
    pub(super) fn metal(&self, from: Vec3, to: Vec3, far: f32, skip: Option<usize>) -> Option<f32> {
        self.cars.iter().enumerate().filter(|(k, _)| Some(*k) != skip).filter_map(|(_, c)| c.pierce(from, to, far)).min_by(f32::total_cmp)
    }

    /// Машины проехали `dt` и разошлись со стенами и друг с другом.
    fn roll(&mut self, dt: f32) {
        for c in &mut self.cars {
            let u = c.car.pedals;
            c.car.hit = (c.car.hit - dt * 3.).max(0.);
            if c.asleep() {
                continue;
            }
            c.car.step(u, dt * 0.5);
            c.car.step(u, dt * 0.5);
            if u.gas == 0. && c.car.vel.length() < 0.03 && c.car.spin.abs() < 0.03 {
                (c.car.vel, c.car.spin, c.car.acc) = default();
            }
        }
        for i in 0..self.cars.len() {
            for j in i + 1..self.cars.len() {
                let (a, b) = self.cars.split_at_mut(j);
                if !(a[i].asleep() && b[0].asleep()) {
                    crash(&mut a[i].car, &mut b[0].car);
                }
            }
        }
        for c in self.cars.iter_mut().filter(|c| !c.asleep()) {
            for r in WALLS.iter() {
                if r.inflate(HULL.x + HULL.y).contains(c.car.pos) && let Some((at, n, over)) = overlap(c.car.corners(), corners(r)) {
                    c.car.scrape(at - c.car.pos, n, over);
                }
            }
        }
    }

    /// Машины едут, бьются о стены и друг о друга и сбивают пеших.
    pub(super) fn drive(&mut self, dt: f32, fx: &mut Vec<Fx>) {
        let was: Vec<f32> = self.cars.iter().map(|c| c.car.hit).collect();
        for c in self.cars.iter_mut().filter(|c| c.driver.is_none()) {
            c.car.pedals = PARKED;
        }
        // в одиночной игре такт длиной с кадр: рывок на четверть секунды пронёс бы машину сквозь стену
        let parts = (dt * 60. - 0.01).ceil().max(1.);
        for _ in 0..parts as usize {
            self.roll(dt / parts);
        }
        for (slot, c, e) in self.cars.iter().filter_map(|c| c.driver.map(|(slot, e)| (slot, c, e))) {
            if let Some(p) = self.players.iter_mut().find(|p| p.slot == slot) {
                p.pos = c.world(e.position().truncate());
            }
        }
        for (c, was) in self.cars.iter().zip(was) {
            if c.car.hit > was + 0.1 {
                fx.push(Fx::Crash(c.at(), c.car.hit));
            }
        }
        for c in self.cars.iter().filter(|c| !c.asleep()) {
            for p in &mut self.players {
                if p.dead > 0. || p.stun > 0. || self.cars.iter().any(|c| c.entry(p.slot).is_some()) || c.local(p.pos).abs().cmpge(BODY_HALF + ROUND + 1.).any() {
                    continue;
                }
                // стоит на пути, а не позади
                let flow = c.car.flow(p.pos / METRE - c.car.pos);
                if flow.length() > 2.2 && flow.dot(p.pos - c.at()) > 0. {
                    p.vel = (flow * METRE * 1.2).clamp_length_max(260.);
                    p.stun = 1.4;
                    p.m.run = 0.;
                    fx.push(Fx::Crash(p.pos, 0.5));
                }
            }
        }
    }
}

pub(super) fn save(cars: &[Ride], w: &mut W) {
    w.u8(cars.len() as u8);
    for c in cars {
        c.car.save(w.u8(c.paint).u16(c.kit).bool(c.driver.is_some()));
        if let Some((slot, e)) = c.driver {
            w.u8(slot).f32(e.from.x).f32(e.from.y).f32(e.time).bool(e.exiting);
        }
    }
}

pub(super) fn load(r: &mut R, players: &[LPlayer]) -> Option<Vec<Ride>> {
    let mut cars = vec![];
    for _ in 0..r.u8()? {
        let (paint, kit, taken) = (r.u8()?.min(PAINTS - 1), r.u16()?, r.bool()?);
        let mut c = Ride { paint, kit, car: Car::load(r)?, driver: None };
        if taken {
            let slot = r.u8()?;
            let e = Entry { from: Vec2::new(r.f32()?, r.f32()?), time: r.f32()?, exiting: r.bool()? };
            if !(0.0..=DURATION).contains(&e.time) || !e.from.is_finite() || !players.iter().any(|p| p.slot == slot) {
                return None;
            }
            c.driver = Some((slot, e));
        }
        cars.push(c);
    }
    Some(cars)
}

/// Поставить игрока к водительской двери свободной машины: `--parking` и проверки.
pub(super) fn valet(sim: &mut LobbySim, k: usize) {
    let c = sim.cars.iter().find(|c| free(&sim.cars, c.world(OUT[0]))).unwrap_or(&sim.cars[0]);
    let (at, yaw) = (c.world(OUT[0]), c.car.yaw);
    (sim.players[k].pos, sim.players[k].look) = (at, Vec2::new(wrap(yaw + LOOK.x), LOOK.y));
}
/// Как смотрит на ручку тот, кто стоит у двери, — относительно машины.
pub(super) const LOOK: Vec2 = Vec2::new(-1.33, -0.16);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minigames::paintball::pack;

    const DT: f32 = 1. / 60.;

    fn garage(luck: u32) -> LobbySim {
        let mut sim = LobbySim::new(Night { bots: 0, ..default() }, luck);
        for slot in [3, 7] {
            sim.join(&Joined { slot, name: format!("чушпан {slot}"), character: 0, hat: 0 });
        }
        valet(&mut sim, 0);
        sim
    }
    /// Только слот 3: нажал «взять», жмёт `way`, смотрит, куда смотрел.
    fn only(sim: &mut LobbySim, alt: bool, way: Vec2) -> Vec<Fx> {
        tick(sim, alt, way, DT)
    }
    fn tick(sim: &mut LobbySim, alt: bool, way: Vec2, dt: f32) -> Vec<Fx> {
        let aim = pack(sim.players[0].look, way);
        sim.step(|slot| if slot == 3 { Intent { alt, aim, ..default() } } else { Intent::default() }, dt)
    }
    fn run(sim: &mut LobbySim, secs: f32, way: Vec2) {
        for _ in 0..(secs / DT) as usize {
            only(sim, false, way);
        }
    }

    /// Машин в меру, каждая на своём месте, никто ни в ком не стоит; в другой раз — по-другому.
    #[test]
    fn parking_fills_at_random() {
        let lots: Vec<_> = (1..60u32).map(|k| fill(&mut (k * 7919))).collect();
        for cars in &lots {
            assert!((CARS.0..=CARS.1).contains(&cars.len()));
            for (i, a) in cars.iter().enumerate() {
                assert!(WALLS.iter().all(|r| overlap(a.car.corners(), corners(r)).is_none()), "машина в стене: {}", a.at());
                assert!(cars[..i].iter().all(|b| overlap(a.car.corners(), b.car.corners()).is_none()));
                assert!(free(cars, a.world(OUT[0])), "к двери не подойти: {}", a.at());
            }
        }
        assert!(lots.iter().any(|l| l.len() != lots[0].len()) && lots[0] != lots[1]);
    }

    /// Сел, загорелись фары, поехал, вышел; тот, кто вошёл по сети посреди посадки, видит то же самое.
    #[test]
    fn parking_ride_is_the_same_for_a_guest() {
        let mut sim = garage(9);
        assert!(sim.cars.iter().any(|c| c.reach(&sim.players[0])));
        only(&mut sim, true, Vec2::ZERO);
        let (k, _) = sim.ride(3).expect("не сел");
        run(&mut sim, 1.4, Vec2::Y);
        assert!(!sim.cars[k].lit() && sim.cars[k].asleep(), "поехал, не сев");
        let mut guest = LobbySim::decode(&sim.encode()).unwrap();
        assert_eq!(guest, sim);
        for t in 0..600 {
            let way = [Vec2::Y, Vec2::new(0.7, 0.7), Vec2::new(-0.7, -0.7)][t / 60 % 3];
            only(&mut sim, false, way);
            only(&mut guest, false, way);
            assert_eq!(sim.encode(), guest.encode());
        }
        assert!(sim.cars[k].lit() && sim.ride(3).unwrap().1.seated());
        assert!(sim.players[0].pos.distance(sim.cars[k].at()) < 12.);
        assert_eq!(LobbySim::decode(&sim.encode()), Some(sim.clone()));
        // стоп-сигнал — пока тормозит, задним ходом гаснет
        sim.cars[k].car = Car::put(Vec2::new(-300., -10.) / METRE, std::f32::consts::PI);
        run(&mut sim, 1., Vec2::Y);
        assert!(!sim.cars[k].car.stop());
        run(&mut sim, 0.1, Vec2::NEG_Y);
        assert!(sim.cars[k].car.stop());
        run(&mut sim, 1.5, Vec2::NEG_Y);
        assert!(!sim.cars[k].car.stop() && sim.cars[k].car.vel.x > 0.);
        // встал — вышел на пол, а не в стену
        for _ in 0..400 {
            sim.cars[k].car.vel = Vec2::ZERO;
            only(&mut sim, true, Vec2::ZERO);
            if sim.ride(3).is_none() {
                break;
            }
        }
        assert!(sim.ride(3).is_none() && !sim.cars[k].lit());
        assert!(free(&sim.cars, sim.players[0].pos), "вышел в стену: {}", sim.players[0].pos);
    }

    /// Как ни гоняй, из паркинга не выехать: ни сквозь шлагбаум, ни сквозь стену, ни в подвал.
    #[test]
    fn parking_keeps_cars_inside() {
        let mut sim = garage(5);
        only(&mut sim, true, Vec2::ZERO);
        run(&mut sim, 3.3, Vec2::ZERO);
        let (k, _) = sim.ride(3).unwrap();
        // с разгона в шлагбаум: он держит
        sim.cars[k].car = Car::put(Vec2::new(-500., -10.) / METRE, std::f32::consts::PI);
        let mut hit = false;
        for _ in 0..240 {
            hit |= only(&mut sim, false, Vec2::Y).iter().any(|f| matches!(f, Fx::Crash(..)));
        }
        assert!(hit && sim.cars[k].at().x > plan::ARM.0 + BODY_HALF.y && sim.cars[k].at().x < -650., "{}", sim.cars[k].at());
        // в любую стену под любым углом, с полного хода; и когда игра дёргается
        for i in 0..600 {
            let mut luck = i * 7919 + 1;
            let mut any = |a: f32, b: f32| a + dice(&mut luck) * (b - a);
            let (at, yaw) = (Vec2::new(any(plan::PARK.min.x + 45., plan::PARK.max.x - 45.), any(plan::PARK.min.y + 45., plan::PARK.max.y - 45.)), any(0., 6.28));
            let mut car = Car::put(at / METRE, yaw);
            car.vel = dir(yaw) * any(0., 22.);
            if WALLS.iter().any(|r| overlap(car.corners(), corners(r)).is_some()) || sim.cars.iter().enumerate().any(|(j, c)| j != k && overlap(car.corners(), c.car.corners()).is_some()) {
                continue;
            }
            sim.cars[k].car = car;
            let dt = [DT, 0.1, 0.25, 1. / 240.][i as usize % 4];
            for _ in 0..90 {
                tick(&mut sim, false, Vec2::Y, dt);
                for c in &sim.cars {
                    assert!(plan::PARK.inflate(-10.).contains(c.at()), "{i}: таранили из {at} под {yaw}, одна уехала в {}", c.at());
                }
            }
        }
        let mut luck = 77u32;
        for _ in 0..90 {
            let way = Vec2::from_angle((dice(&mut luck) * 8.).floor() * std::f32::consts::FRAC_PI_4);
            run(&mut sim, 0.7, way);
            for c in &sim.cars {
                assert!(plan::PARK.inflate(-10.).contains(c.at()) && c.car.vel.is_finite(), "уехала: {}", c.at());
            }
        }
    }

    /// Шлагбаум — такой же выход, как дверь: отмечаются пешком и из-за руля, а отсчёт застаёт и в машине.
    #[test]
    fn parking_barrier_is_a_way_out_too() {
        let mut sim = garage(5);
        let mid = (plan::RAMP.0 + plan::RAMP.1) * 0.5;
        for y in [plan::RAMP.0 + 8., mid, plan::RAMP.1 - 8.] {
            sim.cars.clear();
            (sim.players[1].pos, sim.players[1].look, sim.players[1].cd) = (Vec2::new(plan::ARM.0 + 16., y), Vec2::new(std::f32::consts::PI, 0.), 0.);
            assert_eq!(sim.players[1].spot(), Some(Spot::Door), "{y}");
            let was = sim.players[1].ready;
            let aim = pack(sim.players[1].look, Vec2::ZERO);
            sim.step(|slot| Intent { alt: slot == 7, aim, ..default() }, DT);
            assert_ne!(sim.players[1].ready, was);
        }
        assert!(sim.players[1].ready && !sim.players[0].ready);
        let mut sim = LobbySim { players: sim.players.clone(), ..garage(5) };
        valet(&mut sim, 0);
        only(&mut sim, true, Vec2::ZERO);
        let (k, _) = sim.ride(3).unwrap();
        run(&mut sim, 3.3, Vec2::ZERO);
        // подъехал сам, упёрся — и отметился, не вылезая
        sim.cars[k].car = Car::put(Vec2::new(-650., mid) / METRE, std::f32::consts::PI);
        assert!(!sim.cars[k].gate());
        run(&mut sim, 1.5, Vec2::Y);
        run(&mut sim, 1., Vec2::ZERO);
        assert!(sim.cars[k].gate(), "{} {}", sim.cars[k].at(), sim.cars[k].car.vel);
        for ready in [true, false, true] {
            only(&mut sim, true, Vec2::ZERO);
            assert!(sim.players[0].ready == ready && sim.ride(3).unwrap().1.seated());
            run(&mut sim, 0.5, Vec2::ZERO);
        }
        run(&mut sim, 3., Vec2::ZERO);
        assert!(sim.go && sim.ride(3).is_some());
        sim.regroup();
        assert!(!sim.players[0].ready && sim.ride(3).is_none());
        // а в стороне от шлагбаума та же кнопка выпускает из машины
        valet(&mut sim, 0);
        only(&mut sim, true, Vec2::ZERO);
        run(&mut sim, 3.3, Vec2::ZERO);
        only(&mut sim, true, Vec2::ZERO);
        assert!(!sim.players[0].ready);
        run(&mut sim, 3.3, Vec2::ZERO);
        assert!(sim.ride(3).is_none());
    }

    /// Сквозь машину не пройти, а едущая сбивает с ног; ушёл из игры — место свободно.
    #[test]
    fn parking_cars_are_solid_and_seat_frees() {
        let mut sim = garage(9);
        let c = sim.cars[0].clone();
        sim.players[0].pos = c.world(Vec2::new(0., 60.));
        sim.players[0].look = Vec2::new(wrap(c.car.yaw - std::f32::consts::FRAC_PI_2), 0.);
        let look = sim.players[0].look;
        for _ in 0..180 {
            sim.step(|s| if s == 3 { Intent { aim: pack(look, Vec2::Y), ..default() } } else { Intent::default() }, DT);
        }
        assert!(c.local(sim.players[0].pos).abs().cmpge(BODY_HALF + ROUND - 0.5).any(), "вошёл в кузов");
        valet(&mut sim, 0);
        only(&mut sim, true, Vec2::ZERO);
        let (k, _) = sim.ride(3).unwrap();
        run(&mut sim, 3.3, Vec2::ZERO);
        // второй стоит на дороге
        sim.cars[k].car = Car::put(Vec2::new(-300., -10.) / METRE, std::f32::consts::PI);
        sim.players[1].pos = Vec2::new(-420., -10.);
        let mut down = false;
        for _ in 0..120 {
            only(&mut sim, false, Vec2::Y);
            down |= sim.players[1].stun > 0.;
        }
        assert!(down, "проехал сквозь чушпана");
        sim.leave(3);
        assert!(sim.cars.iter().all(|c| c.driver.is_none()));
    }
}
