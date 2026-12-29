//! Подземный паркинг за левой стеной подвала: машины стоят где попало, в любую можно сесть и поехать.
//! Здесь — правила: кто за рулём, как едет и обо что бьётся. Физика — та же, что в «Жигулях». Как выглядит — `cars.rs`,
//! где стены и места — `plan.rs`. Машины едут в снимке подвала, поэтому никаких синусов мимо `Exact`.
use std::sync::LazyLock;

use super::*;
use crate::{
    car_entry::{AROUND, DURATION, Entry, HANDLE, HINGE, JAM, KNOCKS, Knock, LATCH, LOW, Leaf, METRE, SCALE, Seat, TRANSFER},
    minigames::zhiguli::{Car, HULL, Pedals, crash, dir, overlap},
    zhiguli_car::{Body, PAINTS, deal},
};

/// Сколько машин на паркинге: от и до.
const CARS: (usize, usize) = (9, 14);
pub(super) const MOST: usize = CARS.1;
/// Кузов в единицах подвала: полдлины и полширины.
const BODY_HALF: Vec2 = Vec2::new(HULL.x * METRE, HULL.y * METRE);

/// На сколько чушпан обходит кузов.
const ROUND: f32 = 6.;
/// Момент, когда при посадке захлопнулась дверь.
const SHUT: f32 = 2.93;
/// Стоит без водителя: на ручнике.
const PARKED: Pedals = Pedals { wheel: 0., gas: 0., hand: true };

/// Треугольники в единицах подвала. Стёкла пропускают луч, стойки и крыша — нет.
type Metal = [Vec<[Vec3; 3]>; 3];
static METAL: LazyLock<[Metal; 4]> = LazyLock::new(|| Body::ALL.map(|model| {
    let mut parts = crate::zhiguli_car::metal(model);
    for face in parts.iter_mut().flatten() {
        *face = face.map(|p| p * SCALE);
    }
    parts
}));

/// Луч пересекает грань с любой стороны (в том числе на выходе из салона).
fn hit_face(from: Vec3, way: Vec3, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let (u, v, p) = (b - a, c - a, from - a);
    let q = way.cross(v);
    let det = u.dot(q);
    if det.abs() < 1e-6 {
        return None;
    }
    let r = p.cross(u);
    let (x, y, t) = (p.dot(q) / det, way.dot(r) / det, v.dot(r) / det);
    (x >= -1e-6 && y >= -1e-6 && x + y <= 1.000001 && t > 0.).then_some(t)
}

/// Стены и столбы, о которые бьются машины, — в метрах.
static WALLS: LazyLock<[Vec<Rect>; 3]> = LazyLock::new(|| plan::LEVELS.map(|z| {
    plan::PARKING[plan::level(z)].iter().filter(|b| b[0].z < z + Body::Zhiguli.roof() * METRE - LOW)
        .map(|b| Rect { min: b[0].truncate() / METRE, max: b[1].truncate() / METRE }).collect()
}));

fn corners(r: &Rect) -> [Vec2; 4] {
    [r.max, Vec2::new(r.max.x, r.min.y), r.min, Vec2::new(r.min.x, r.max.y)]
}

/// Передняя дверь и тот, кто за неё держится: щелчок — пошла сама, повёл мышью или отошёл с ней — ведёт рука.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Gate {
    pub leaf: Leaf,
    pub hand: Option<Grip>,
}

impl Gate {
    pub fn ajar(angle: f32) -> Self {
        Gate { leaf: Leaf { angle, latched: angle <= 0., ..default() }, hand: None }
    }
}

/// Рука на двери: чья, на каком расстоянии от глаза, где была в осях машины и сколько уже прошла, в метрах.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Grip {
    pub slot: u8,
    far: f32,
    at: Vec2,
    work: f32,
}

/// Ширина полотна, докуда распахивается и где за него берутся, долей от петли.
const LONG: f32 = crate::zhiguli_car::HINGE_X - crate::zhiguli_car::POST;
const WIDE: f32 = 1.24;
const GRAB: f32 = 0.83;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Ride {
    /// Краска — `zhiguli_car::enamel`.
    pub paint: u8,
    /// Место — в метрах, как в «Жигулях».
    pub car: Car,
    /// Высота дороги в единицах подвала. На пандусе зависит от x.
    pub z: f32,
    /// Водитель держит газ и рабочий тормоз одновременно.
    pub both: bool,
    /// Водитель затянул ручник. Без водителя машина на ручнике всегда, а сел — отпустил.
    pub brake: bool,
    pub driver: Option<(u8, Entry)>,
    pub passenger: Option<(u8, Entry)>,
    /// Двери: водителя и пассажира.
    pub doors: [Gate; 2],
}

impl Ride {
    pub fn body(&self) -> Body {
        self.car.body()
    }
    fn height(&self) -> f32 {
        self.body().roof() * METRE - LOW
    }
    fn step(&self) -> Vec2 {
        self.outside(Seat::Driver)
    }
    /// Где стоят у этой двери, в осях машины.
    fn outside(&self, seat: Seat) -> Vec2 {
        seat.outside() + self.body().cab().truncate() * METRE
    }
    pub fn transform(&self) -> Transform {
        let slope = plan::tilt(self.at(), self.z);
        Transform::from_translation(self.at().extend(self.z)).with_rotation(Quat::from_rotation_y(-slope.atan()) * self.car.rot())
    }
    /// Точка полотна на доле `k` от петли, в осях машины.
    fn leaf_at(&self, seat: Seat, angle: f32, k: f32) -> Vec2 {
        let hinge = seat.mirror(HINGE + self.body().cab() * METRE).truncate();
        hinge + Vec2::new(-angle.cos_x(), angle.sin_x() * seat.side()) * LONG * METRE * k
    }
    /// Поворот полотна вокруг петли.
    pub fn door(&self, seat: Seat) -> Transform {
        let nudge = self.at_door(seat).map_or(0., Entry::nudge);
        let turn = Quat::from_rotation_z(-(self.doors[seat as usize].leaf.angle + nudge) * seat.side());
        Transform::from_translation(seat.mirror(HINGE + self.body().cab() * METRE)).with_rotation(turn)
    }
    /// Глаз игрока и его взгляд в осях машины.
    fn eye(&self, p: &LPlayer) -> (Vec3, Vec3) {
        let (eye, way) = self.local_ray(p.eye(), look_dir(p.look));
        (self.entry(p.slot).map_or(eye + Vec3::Z * LOW, Entry::eye), way)
    }
    /// За какую дверь этот чушпан сейчас возьмётся: смотрит на неё и достаёт. Из салона — только за свою.
    pub fn grabs(&self, p: &LPlayer) -> Option<Seat> {
        if !self.near(p.m.z) || p.lying() || p.up && p.own > 0 {
            return None;
        }
        let own = self.entry(p.slot);
        if own.is_some_and(|e| !e.seated()) || own.is_none() && self.local(p.pos).length() > 80. {
            return None;
        }
        let (eye, way) = self.eye(p);
        Seat::BOTH.into_iter().find(|&seat| {
            if own.is_some_and(|e| e.seat != seat) || self.at_door(seat).is_some_and(|e| e.holds() && !e.seated()) {
                return false;
            }
            // годится любое место двери по высоте
            let to = self.leaf_at(seat, self.doors[seat as usize].leaf.angle, if own.is_some() { 0.5 } else { GRAB }) - eye.truncate();
            let floor = self.body().cab().z * METRE;
            let to = to.extend((way.z * to.length()).clamp(floor + 0.3 * METRE - eye.z, floor + 1.4 * METRE - eye.z));
            let (far, near) = if own.is_some() { (1.6, 0.8) } else { (2., 0.93) };
            // закрытую чужой борт не заслоняет: из-за машины не открыть
            let side = own.is_some() || eye.y * seat.side() > HINGE.y * 0.9;
            side && to.length() < far * METRE && to.normalize_or_zero().dot(way) > near
        })
    }
    /// Кто стоит в `q` (в осях машины), вплотную к распахнутой двери: куда его отодвинуть.
    fn by_door(&self, q: Vec2, slot: Option<u8>) -> Option<Vec2> {
        Seat::BOTH.into_iter().find_map(|seat| {
            let d = &self.doors[seat as usize];
            if d.leaf.angle < 0.15 || d.hand.is_some_and(|h| Some(h.slot) == slot) || self.at_door(seat).is_some_and(|e| e.holds()) {
                return None;
            }
            let hinge = self.leaf_at(seat, 0., 0.);
            let along = (self.leaf_at(seat, d.leaf.angle, 1.) - hinge) / (LONG * METRE);
            let (t, gap) = (along.dot(q - hinge), along.perp_dot(q - hinge));
            let deep = ROUND * 0.6 - gap.abs();
            (deep > 0. && (2.0..LONG * METRE + 1.).contains(&t)).then(|| along.perp() * deep * if gap < 0. { -1. } else { 1. })
        })
    }
    fn near(&self, z: f32) -> bool {
        (self.z - z).abs() < self.height()
    }
    pub fn entry(&self, slot: u8) -> Option<Entry> {
        self.occupants().find(|d| d.0 == slot).map(|d| d.1)
    }
    pub fn occupants(&self) -> impl Iterator<Item = (u8, Entry)> {
        [self.driver, self.passenger].into_iter().flatten()
    }
    /// Кто сейчас занимает дверь. Водитель может сесть справа первым,
    /// а перелезая от неё к рулю, уступает закрытую дверь следующему.
    pub fn at_door(&self, seat: Seat) -> Option<Entry> {
        self.occupants().map(|(_, e)| e).find(|e| e.door_seat() == seat && (e.time < DURATION || e.exiting || !e.via_passenger()))
    }
    pub fn release(&mut self, slot: u8) {
        if self.driver.is_some_and(|d| d.0 == slot) {
            (self.driver, self.car.pedals, self.both, self.brake) = (None, PARKED, false, false);
        }
        if self.passenger.is_some_and(|d| d.0 == slot) {
            self.passenger = None;
        }
    }
    fn place(&mut self, seat: Seat) -> &mut Option<(u8, Entry)> {
        match seat {
            Seat::Driver => &mut self.driver,
            Seat::Passenger => &mut self.passenger,
        }
    }
    /// Мотор работает, фары и габариты горят.
    pub fn lit(&self) -> bool {
        self.driver.is_some_and(|(_, e)| e.time >= SHUT && !e.exiting && !e.via_passenger())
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
    /// Обе ручки доступны. Место закрепляется с первого шага, в том числе на обходе.
    pub fn board(&self, p: &LPlayer, cars: &[Ride]) -> Option<Entry> {
        if !self.near(p.m.z) || self.car.vel.length() >= 0.5 || !p.m.ground || p.m.act != Gait::Walk || p.lying() {
            return None;
        }
        let q = self.local(p.pos);
        if q.y.abs() <= HINGE.y || q.y.abs() >= 42. || q.x.abs() >= 34. {
            return None;
        }
        let handle = (HINGE + HANDLE + self.body().cab() * METRE).truncate();
        let to = self.world(handle.with_y(handle.y.copysign(q.y))) - p.pos;
        if to.normalize_or_zero().dot(p.ahead()) <= 0.3 {
            return None;
        }
        let seat = match (self.driver, self.passenger) {
            (None, _) => Seat::Driver,
            (_, None) => Seat::Passenger,
            _ => return None,
        };
        let mut e = Entry { seat, ..Entry::new(q, self.body()) };
        // Из правой двери на свободное водительское место перебирается через салон.
        if q.y * seat.side() > 0. || (e.via_passenger() && self.passenger.is_none()) {
            return Some(e);
        }
        // Место у ближней двери занято. Сначала пробуем ближайший бампер, у стены — второй.
        e.time = -AROUND;
        for front in [q.x > 0., q.x <= 0.] {
            e.front = front;
            if (1..=36).all(|i| free(cars, self.z, self.world(e.path(AROUND * (i as f32 / 36. - 1.))))) {
                return Some(e);
            }
        }
        None
    }
    /// Вбегает в распахнутую дверь у свободного места: садится туда, куда вбежал.
    fn runs_in(&self, p: &LPlayer, way: Vec2) -> Option<Entry> {
        if !self.near(p.m.z) || self.car.vel.length() >= 2. || !p.m.ground || p.lying() || way.y < 0.5 {
            return None;
        }
        let q = self.local(p.pos);
        let seat = if q.y > 0. { Seat::Driver } else { Seat::Passenger };
        let (hinge, post) = (self.leaf_at(seat, 0., 0.).x, self.leaf_at(seat, 0., 1.).x);
        let into = -dir(self.car.yaw).perp().dot(p.ahead()) * seat.side();
        let free = if seat == Seat::Driver { self.driver } else { self.passenger }.is_none() && self.at_door(seat).is_none();
        let fits = (post + 1.0..hinge - 2.).contains(&q.x) && (HINGE.y..BODY_HALF.y + ROUND + 3.).contains(&q.y.abs());
        (free && fits && into > 0.6 && self.doors[seat as usize].leaf.angle > OPEN).then(|| Entry { seat, ..Entry::new(q, self.body()) })
    }
    /// Подъехала носом к шлагбауму и встала: отсюда водитель отмечается, как у двери.
    pub fn gate(&self) -> bool {
        let (p, nose) = (self.at(), dir(self.car.yaw));
        self.z == 0. && nose.x < -0.7 && p.x < plan::ARM.0 + BODY_HALF.x + 34. && (plan::RAMP.0..plan::RAMP.1).contains(&p.y) && self.car.vel.length() < 2.
    }
    fn local_ray(&self, from: Vec3, to: Vec3) -> (Vec3, Vec3) {
        let nose = dir(self.car.yaw);
        let slope = plan::tilt(self.at(), self.z);
        let to = to.with_z(to.z - slope * to.x);
        let from = from.with_z(from.z - self.z - slope * (from.x - self.at().x));
        let way = Vec3::new(to.truncate().dot(nose), nose.perp_dot(to.truncate()), to.z);
        (self.local(from.truncate()).extend(from.z), way)
    }

    fn bullet_hit(&self, from: Vec3, to: Vec3, far: f32) -> Option<f32> {
        let (from, way) = self.local_ray(from, to);
        // Габарит с распахнутыми дверями, включая случай, когда стрелок стоит у ручки.
        let half = BODY_HALF.with_y(36.);
        if from.truncate().abs().cmpgt(half).any() && pierce(from, way, (-half).extend(0.), half.extend(self.height()), far).is_none() {
            return None;
        }
        let from = from + Vec3::Z * LOW;
        let [body, left, right] = &METAL[self.body() as usize];
        // Днище, пороги и колёса.
        let mut best = pierce(from, way, (-BODY_HALF).extend(LOW), BODY_HALF.extend(0.3 * METRE), far).map_or(far, |h| h.0);
        let mut check = |faces: &[[Vec3; 3]], origin, ray| {
            for &face in faces {
                if let Some(t) = hit_face(origin, ray, face) {
                    best = best.min(t);
                }
            }
        };
        check(body, from, way);
        for (faces, seat) in [(left, Seat::Driver), (right, Seat::Passenger)] {
            let angle = self.doors[seat as usize].leaf.angle * seat.side();
            if angle != 0. {
                let pivot = seat.mirror(HINGE + self.body().cab() * METRE);
                let turn = dir(angle);
                let rotate = |v: Vec3| turn.rotate(v.truncate()).extend(v.z);
                check(faces, pivot + rotate(from - pivot), rotate(way));
            } else {
                check(faces, from, way);
            }
        }
        (best < far).then_some(best)
    }
}

/// Расставить машины заново: где, какого цвета, носом или кормой к стене.
pub(super) fn fill(luck: &mut u32) -> Vec<Ride> {
    let mut free: Vec<(usize, usize)> = (0..plan::ROWS.len()).flat_map(|r| (0..plan::BAYS).map(move |k| (r, k))).collect();
    let n = CARS.0 + (dice(luck) * (CARS.1 - CARS.0 + 1) as f32) as usize;
    let mut kits: Vec<u16> = (0..n).map(|_| (dice(luck) * 65536.) as u16).collect();
    Body::distribute(&mut kits);
    let paints = deal(&kits, || dice(luck));
    std::iter::zip(kits, paints).enumerate()
        .map(|(i, (kit, paint))| {
            let (row, k) = free.swap_remove((dice(luck) * free.len() as f32) as usize);
            // паркуются не по линейке
            let mut wry = |by: f32| (dice(luck) - 0.5) * by;
            let at = plan::bay(row, k) + Vec2::new(wry(5.), wry(8.));
            let yaw = std::f32::consts::FRAC_PI_2 + wry(0.09);
            let back = dice(luck) < 0.5;
            let mut car = Car::put(kit, at / METRE, if back { yaw - std::f32::consts::PI } else { yaw });
            car.pedals = PARKED;
            // Большинство у подвала, ещё несколько на втором этаже. Крыша свободна для заноса.
            let z = if i % 4 == 3 { plan::DECK } else { 0. };
            Ride { paint, car, z, ..default() }
        })
        .collect()
}

/// Точка `to` — или ближе, если до неё от `from` стена.
pub(super) fn clear(from: Vec3, to: Vec3) -> Vec3 {
    let (way, far) = ((to - from).normalize_or(Vec3::Z), to.distance(from));
    from + way * strike(&plan::ALL, from, way, far + 2.).map_or(far, |h| (h.0 - 2.).max(0.))
}

/// Не встанет ли чушпан в стену или в другую машину.
fn free(cars: &[Ride], z: f32, at: Vec2) -> bool {
    let near = Vec2::splat(ROUND) + BODY_HALF;
    plan::PARK.inflate(-9.).contains(at) && (plan::road(at, z) - z).abs() < 16.
        && !WALLS[plan::level(z)].iter().any(|r| Rect { min: r.min * METRE, max: r.max * METRE }.inflate(8.).contains(at))
        && cars.iter().filter(|c| c.near(z)).all(|c| c.local(at).abs().cmpge(near).any())
}

/// Куда на самом деле шагнёт пеший: сквозь машину не пройти.
pub(super) fn around(cars: &[Ride], slot: Option<u8>, z: f32, from: Vec2, mut to: Vec2) -> Vec2 {
    let half = BODY_HALF + ROUND;
    // Луч с самой границы тоже должен пересекать грань, даже после поворота в оси машины.
    let inner = half - 0.001;
    for c in cars.iter().filter(|c| c.near(z)) {
        let (a, mut b) = (c.local(from), c.local(to));
        if a.min(b).cmpge(half).any() || a.max(b).cmple(-half).any() {
            continue;
        }
        if let Some((_, axis)) = pierce(a.extend(0.), (b - a).extend(0.), (-inner).extend(-1.), inner.extend(1.), 1.) {
            // Даже на длинном кадре остаёмся у ближнего борта, вдоль него скользим.
            b[axis] = half[axis].copysign(a[axis]);
        } else if b.abs().cmplt(half).all() {
            // Машина сама наехала на игрока — вытолкнуть за ближайшую грань.
            let deep = half - b.abs();
            let axis = (deep.y <= deep.x) as usize;
            b[axis] = half[axis].copysign(b[axis]);
        } else {
            continue;
        }
        to = c.world(b);
    }
    // открытая дверь тоже стоит на дороге
    for c in cars.iter().filter(|c| c.near(z)) {
        if let Some(by) = c.by_door(c.local(to), slot) {
            to += dir(c.car.yaw).rotate(by);
        }
    }
    to
}

/// Ход того, кто сидит в машине, садится в неё или вылезает. `way` — вправо и вперёд. `false` — он пеший.
pub(super) fn ride(cars: &mut [Ride], p: &mut LPlayer, it: &Intent, way: Vec2, dt: f32, fx: &mut Vec<Fx>) -> bool {
    if p.lying() {
        cars.iter_mut().for_each(|c| c.release(p.slot));
        return false;
    }
    let (k, mut e, mut take) = if let Some((k, e)) = cars.iter().enumerate().find_map(|(k, c)| Some((k, c.entry(p.slot)?))) {
        (k, e, it.alt)
    } else {
        // Порядок игроков общий: нажали вдвоём — за руль сядет первый. Вбежал в открытую дверь — сел и без E.
        let found = cars.iter().enumerate().find_map(|(k, c)| Some((k, if it.alt { c.board(p, cars) } else { c.runs_in(p, way) }?)));
        let Some((k, e)) = found else { return false };
        (p.m, p.vel, p.go, p.up, p.cue, p.moving) = (Moves { ground: true, z: p.m.z, ..default() }, Vec2::ZERO, Vec2::ZERO, false, false, false);
        (k, e, false)
    };
    if take && e.seated() && cars[k].gate() {
        if p.cd <= 0. {
            p.mark(fx);
        }
        take = false;
    }
    if e.seated() {
        // перелез за руль ради двери — берётся за неё сам
        take |= std::mem::take(&mut e.out);
    }
    // на ходу не выходят
    take &= e.seated() && cars[k].car.vel.length() < 2.;
    let blocked = |seat: Seat| !free(cars, cars[k].z, cars[k].world(cars[k].outside(seat)));
    let shut = Seat::BOTH.map(blocked);
    // Перелезть за руль: обычная пересадка от правой двери, только потом сам возьмётся за левую.
    let over = Entry { time: DURATION, out: true, ..Entry::new(cars[k].outside(Seat::Passenger), cars[k].body()) };
    if take {
        // дверь открывают той же лапой
        (p.up, p.arms.ads) = (false, 0.);
        if !shut[e.seat as usize] {
            e.from = cars[k].outside(e.seat);
        } else if e.seat == Seat::Driver && cars[k].passenger.is_none() && !shut[1] {
            // своя дверь зажата, правая нет: та же пересадка задом наперёд
            e = Entry { time: DURATION + TRANSFER, exiting: true, out: false, ..over };
        } else if e.seat == Seat::Passenger && cars[k].driver.is_none() && !shut[0] {
            cars[k].release(p.slot);
            e = over;
        } else {
            // никак: подёргает дверь и останется
            e.time = DURATION + JAM;
        }
    }
    // Пассажир может обойти машину, но ждёт у правой двери, пока её не освободит водитель.
    let wait = e.seat == Seat::Passenger && cars[k].at_door(Seat::Passenger).is_some_and(|first| first.seat == Seat::Driver);
    let (was, jammed) = (e.time, !e.exiting && !e.via_passenger() && e.time > DURATION);
    // дверь распахнули до него: открывать её незачем
    let open = cars[k].doors[e.door_seat() as usize].leaf.angle > OPEN.max(e.angle().abs() + 0.15) && e.skips();
    let sat = e.seated();
    let done = e.advance(take, if wait { dt.min(-was).max(0.) } else if open { dt * 2.5 } else { dt });
    let past = |t: f32| (was < t) != (e.time < t);
    if jammed {
        if KNOCKS.iter().any(|t| past(DURATION + JAM * (1. - t))) {
            fx.push(Fx::Door(p.pos, true));
        }
        if e.seated() && e.seat == Seat::Passenger && shut[1] && cars[k].driver.is_none() {
            // подёргал свою, а за рулём никого: пробует водительскую и остаётся там — хоть отъедет
            cars[k].release(p.slot);
            e = over;
        }
    }
    let c = &mut cars[k];
    if e.seat == Seat::Driver {
        // обе педали сразу едут вместо бега
        c.both = e.seated() && it.alt_held;
        c.brake = e.seated() && (sat && c.brake) ^ it.jump;
        c.car.pedals = if e.seated() { Pedals::press(Intent { mv: way, digital: it.digital, ..default() }, c.brake) } else { PARKED };
    }
    *c.place(e.seat) = (!done).then_some((p.slot, e));
    p.pos = c.world(e.position().truncate());
    p.m.z = plan::road(p.pos, c.z);
    true
}

/// Дверь распахнута достаточно, чтобы пролезть.
const OPEN: f32 = 0.62;

/// ЛКМ пустой лапой: щелчок по двери, а дальше, не отпуская, её ведёт рука. `true` — занят дверью и не толкается.
pub(super) fn handle(cars: &mut [Ride], p: &LPlayer, it: &Intent) -> bool {
    for c in cars.iter_mut() {
        let Some((n, mut g)) = c.doors.iter().enumerate().find_map(|(n, d)| Some((n, d.hand.filter(|h| h.slot == p.slot)?))) else { continue };
        let (eye, way) = c.eye(p);
        let at = (eye + way * g.far).truncate();
        g.work += at.distance(g.at) / METRE;
        let lost = !it.action_held || p.lying() || !c.near(p.m.z) || at.distance(c.leaf_at(Seat::BOTH[n], c.doors[n].leaf.angle, GRAB)) > 2.2 * METRE;
        c.doors[n].hand = (!lost).then_some(g);
        return !lost;
    }
    if !it.action {
        return false;
    }
    let Some((c, seat)) = cars.iter_mut().find_map(|c| c.grabs(p).map(|s| (c, s))) else { return false };
    let (eye, way) = c.eye(p);
    let d = &mut c.doors[seat as usize];
    d.leaf.click();
    // держится один: второй только щёлкает
    if d.hand.is_none() {
        let far = 1.2 * METRE;
        d.hand = Some(Grip { slot: p.slot, far, at: (eye + way * far).truncate(), work: 0. });
    }
    true
}

impl LobbySim {
    /// Двери: лапа того, кто садится, щелчок, рука, качка — и что им мешает открыться.
    fn swing(&mut self, dt: f32, fx: &mut Vec<Fx>) {
        for k in 0..self.cars.len() {
            for seat in Seat::BOTH {
                let c = &self.cars[k];
                let (n, mut d) = (seat as usize, c.doors[seat as usize]);
                let was = d.leaf.latched;
                let mut thud = false;
                if let Some(e) = c.at_door(seat).filter(|e| e.holds()) {
                    // открывая, не прикроет уже распахнутую
                    let opens = (e.time < 1.5) != e.exiting;
                    let angle = e.angle().abs().max(if opens { d.leaf.angle } else { 0. }).min(WIDE);
                    d = Gate { leaf: Leaf { angle, latched: angle == 0., ..default() }, hand: None };
                } else if c.at_door(seat).is_some_and(|e| if e.exiting { (0.0..0.5).contains(&e.time) } else { (2.93..DURATION).contains(&e.time) }) {
                    d.leaf = default();
                } else if !d.leaf.latched || d.leaf.push != 0. || d.hand.is_some() {
                    let mut hand = d.leaf.pushed(1.1, dt).unwrap_or_else(|()| { thud = true; None });
                    if let Some(g) = &mut d.hand {
                        let Some(p) = self.players.iter().find(|p| p.slot == g.slot) else {
                            // ушёл из игры с дверью в лапе
                            self.cars[k].doors[n].hand = None;
                            continue;
                        };
                        let (eye, way) = c.eye(p);
                        let at = (eye + way * g.far).truncate();
                        if g.work > 0.12 {
                            // повёл мышью заметно — дверь слушается руки, а не щелчка
                            d.leaf.push = 0.;
                            let way = Vec2::new(d.leaf.angle.sin_x(), d.leaf.angle.cos_x() * seat.side());
                            hand = Some((at - g.at).dot(way) / (METRE * LONG * GRAB * dt.max(1e-3)));
                        }
                        g.at = at;
                    }
                    // груз тянет туда, куда не едет кузов; ветер прижимает
                    let mid = c.leaf_at(seat, d.leaf.angle, 0.5) / METRE;
                    let (sin, cos) = (d.leaf.angle.sin_x(), d.leaf.angle.cos_x());
                    let v = c.car.vel.dot(dir(c.car.yaw));
                    let a = 1.5 * (mid * c.car.spin * c.car.spin - c.car.acc).dot(Vec2::new(sin, cos * seat.side())) / LONG - 0.063 * v * v.abs().min(13.) * sin;
                    let from = d.leaf.angle;
                    let knock = d.leaf.swing(hand.map(|w| (w, 25.)), a, [0.55, WIDE, LATCH], dt);
                    thud |= matches!(knock, Some(Knock::Wide(_) | Knock::Touch(_)));
                    // упёрлась в стену, столб или соседнюю машину
                    let stuck = |a: f32| [0.7, 1.].iter().any(|&part| {
                        let at = c.world(c.leaf_at(seat, a, part));
                        WALLS[plan::level(c.z)].iter().any(|r| r.contains(at / METRE))
                            || self.cars.iter().enumerate().any(|(j, o)| j != k && o.near(c.z) && o.local(at).abs().cmplt(BODY_HALF).all())
                    });
                    if d.leaf.angle > 0.1 && stuck(d.leaf.angle) {
                        thud |= d.leaf.vel.abs() > 1.;
                        while d.leaf.angle > 0. && stuck(d.leaf.angle) {
                            d.leaf.angle = (d.leaf.angle - 0.06).max(0.);
                        }
                        (d.leaf.angle, d.leaf.vel, d.leaf.push) = (d.leaf.angle.min(from.max(0.)), -0.2 * d.leaf.vel.abs(), d.leaf.push.min(0.));
                    }
                }
                if d == c.doors[n] {
                    continue;
                }
                if was != d.leaf.latched || thud {
                    let at = c.world(c.leaf_at(seat, d.leaf.angle, 0.6));
                    fx.push(Fx::Door(at, d.leaf.latched || thud));
                }
                self.cars[k].doors[n] = d;
            }
        }
    }

    /// Машина, в которой сидит (или садится, или вылезает) игрок.
    pub(crate) fn driving(&self, slot: u8) -> bool {
        self.ride(slot).is_some_and(|(_, e)| e.seat == crate::car_entry::Seat::Driver)
    }
    pub(super) fn ride(&self, slot: u8) -> Option<(usize, Entry)> {
        self.cars.iter().enumerate().find_map(|(k, c)| Some((k, c.entry(slot)?)))
    }

    /// Кто стреляет из машины: она сама, его место и направление от носа. Сидит — значит, может.
    pub(super) fn gunner(&self, slot: u8) -> Option<(usize, Entry)> {
        self.ride(slot).filter(|(_, e)| e.seated())
    }

    /// Откуда летит пуля: пеший бьёт от глаза, а из машины — от лапы за окном; высунулся (`lean`) — тоже от глаза.
    pub(super) fn muzzle(&self, p: &LPlayer, lean: f32) -> Vec3 {
        let Some((k, e)) = self.gunner(p.slot) else { return p.eye() };
        let c = &self.cars[k];
        let slope = plan::tilt(c.at(), c.z);
        let out = |v: Vec3| {
            let q = c.world(v.truncate());
            q.extend(c.z + slope * (q.x - c.at().x) + v.z - LOW)
        };
        // прижался боком к стене — сквозь неё лапу не высунуть
        let to = out(e.muzzle(lean, wrap(p.look.x - c.car.yaw)));
        clear(out(e.seat.mirror(crate::car_entry::SEAT + e.cab())).with_z(to.z), to)
    }

    /// Достаёт ли он туда, куда смотрит: из левого окна вправо не стреляют.
    pub(super) fn reach(&self, p: &LPlayer) -> bool {
        self.gunner(p.slot).is_none_or(|(k, e)| e.covers(wrap(p.look.x - self.cars[k].car.yaw)))
    }

    /// Первая на пути пули машина; `skip` — та, из которой стреляют.
    pub(super) fn bullet_hit(&self, from: Vec3, to: Vec3, far: f32, skip: Option<usize>) -> Option<f32> {
        self.cars.iter().enumerate().filter(|(k, _)| Some(*k) != skip).filter_map(|(_, c)| c.bullet_hit(from, to, far)).min_by(f32::total_cmp)
    }

    /// Первая на пути камеры машина, кроме `skip`.
    pub(super) fn camera_hit(&self, from: Vec3, to: Vec3, far: f32, skip: Option<usize>) -> Option<f32> {
        self.cars.iter().enumerate().filter(|(k, _)| Some(*k) != skip).filter_map(|(_, c)| {
            let (p, way) = c.local_ray(from, to);
            pierce(p, way, (-BODY_HALF).extend(0.), BODY_HALF.extend(c.height()), far).map(|h| h.0)
        }).min_by(f32::total_cmp)
    }

    /// Машины проехали `dt` и разошлись со стенами и друг с другом.
    fn roll(&mut self, dt: f32) {
        for c in &mut self.cars {
            let u = c.car.pedals;
            c.car.hit = (c.car.hit - dt * 3.).max(0.);
            if c.asleep() && !c.both {
                for _ in 0..2 {
                    c.car.rest(u.wheel, dt * 0.5);
                }
                continue;
            }
            for _ in 0..2 {
                if c.both {
                    // С хода сначала тормозим. На месте буксуют все ведущие колёса.
                    // Руль и подвеска продолжают работать.
                    let forward = c.car.vel.dot(dir(c.car.yaw));
                    let brake = if forward.abs() > 0.45 { -forward.signum() } else { 0. };
                    if c.car.vel.length() < 0.5 {
                        (c.car.vel, c.car.spin) = default();
                    }
                    c.car.step(Pedals { gas: brake, hand: false, ..u }, dt * 0.5);
                    if c.car.vel.length() < 0.5 {
                        (c.car.burn, c.car.slip) = (1., 1.);
                        c.car.skid = if c.car.drives_front() { 1. } else { 0. };
                    }
                } else {
                    // Составляющая силы тяжести вдоль пандуса. На ручнике машина стоит.
                    if !u.hand {
                        let grade = plan::tilt(c.at(), c.z);
                        c.car.vel.x -= 9.81 * grade / (1. + grade * grade) * dt * 0.5;
                    }
                    c.car.step(u, dt * 0.5);
                }
            }
            // Даже последний шаг перед остановкой меняет высоту на склоне.
            c.z = plan::road(c.at(), c.z);
            if u.gas == 0. && c.car.vel.length() < 0.03 && c.car.spin.abs() < 0.03 {
                (c.car.vel, c.car.spin, c.car.acc) = default();
            }
        }
        for i in 0..self.cars.len() {
            for j in i + 1..self.cars.len() {
                let (a, b) = self.cars.split_at_mut(j);
                if a[i].near(b[0].z) && !(a[i].asleep() && b[0].asleep()) {
                    crash(&mut a[i].car, &mut b[0].car);
                }
            }
        }
        for c in self.cars.iter_mut().filter(|c| !c.asleep()) {
            for r in &WALLS[plan::level(c.z)] {
                if r.inflate(HULL.x + HULL.y).contains(c.car.pos) && let Some((at, n, over)) = overlap(c.car.corners(), corners(r)) {
                    c.car.scrape(at - c.car.pos, n, over);
                }
            }
            c.z = plan::road(c.at(), c.z);
        }
    }

    /// Машины едут, бьются о стены и друг о друга и сбивают пеших.
    pub(super) fn drive(&mut self, dt: f32, fx: &mut Vec<Fx>) {
        let was: Vec<f32> = self.cars.iter().map(|c| c.car.hit).collect();
        // Проверяем после ввода обоих, чтобы порядок слотов не влиял на ручник.
        for c in self.cars.iter_mut().filter(|c| c.driver.is_none() || c.passenger.is_some_and(|(_, e)| !e.seated())) {
            c.car.pedals = PARKED;
            c.both = false;
        }
        // в одиночной игре такт длиной с кадр: рывок на четверть секунды пронёс бы машину сквозь стену
        let parts = (dt * 60. - 0.01).ceil().max(1.);
        for _ in 0..parts as usize {
            self.roll(dt / parts);
        }
        self.swing(dt, fx);
        for (slot, c, e) in self.cars.iter().flat_map(|c| c.occupants().map(move |(slot, e)| (slot, c, e))) {
            if let Some(p) = self.players.iter_mut().find(|p| p.slot == slot) {
                p.pos = c.world(e.position().truncate());
                p.m.z = plan::road(p.pos, c.z);
            }
        }
        for (c, was) in self.cars.iter().zip(was) {
            if c.car.hit > was + 0.1 {
                fx.push(Fx::Crash(c.at(), c.car.hit));
            }
        }
        for c in self.cars.iter().filter(|c| !c.asleep()) {
            for p in &mut self.players {
                if !c.near(p.m.z) || p.lying() || self.cars.iter().any(|c| c.entry(p.slot).is_some()) || c.local(p.pos).abs().cmpge(BODY_HALF + ROUND + 1.).any() && c.by_door(c.local(p.pos), None).is_none() {
                    continue;
                }
                // стоит на пути, а не позади
                let flow = c.car.flow(p.pos / METRE - c.car.pos);
                if flow.length() > 2.2 && flow.dot(p.pos - c.at()) > 0. {
                    // домик от машины не отодвинет, но с ног не собьют
                    p.vel = (flow * METRE * 1.2).clamp_length_max(260.);
                    p.held.add(Effect::Stun, 1.4);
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
        // Высоту пандуса восстанавливаем из координаты. В снимок достаточно номера яруса.
        let seats = c.driver.is_some() as u8 | (c.passenger.is_some() as u8) << 1 | (plan::level(c.z) as u8) << 2 | (c.both as u8) << 4 | (c.brake as u8) << 5;
        c.car.save(w.u8(c.paint).u16(c.car.kit).u8(seats));
        for d in &c.doors {
            w.f32(d.leaf.angle).f32(d.leaf.vel).f32(d.leaf.push).u8(d.leaf.latched as u8 | (d.hand.is_some() as u8) << 1);
            if let Some(g) = d.hand {
                w.u8(g.slot).f32(g.far).f32(g.at.x).f32(g.at.y).f32(g.work);
            }
        }
        for (slot, e) in c.occupants() {
            w.u8(slot).f32(e.from.x).f32(e.from.y).f32(e.time).u8(if e.out { 3 } else { e.exiting as u8 | (e.front as u8) << 1 });
        }
    }
}

pub(super) fn load(r: &mut R, players: &[LPlayer]) -> Option<Vec<Ride>> {
    let n = r.u8()? as usize;
    if n > MOST {
        return None;
    }
    let mut cars = Vec::with_capacity(n);
    let mut occupied = [false; 256];
    for _ in 0..n {
        let (paint, kit, seats) = (r.u8()?.min(PAINTS - 1), r.u16()?, r.u8()?);
        let paint = if Body::of(kit).palette().contains(&paint) { paint } else { 0 };
        if seats >= 64 || seats & 48 != 0 && seats & 1 == 0 {
            return None;
        }
        let mut c = Ride { paint, car: Car::load(r, kit)?, both: seats & 16 != 0, brake: seats & 32 != 0, ..default() };
        c.z = plan::road(c.at(), *plan::LEVELS.get(((seats >> 2) & 3) as usize)?);
        for d in &mut c.doors {
            let (angle, vel, push, flags) = (r.f32()?, r.f32()?, r.f32()?, r.u8()?);
            d.leaf = Leaf { angle, vel, latched: flags & 1 != 0, push };
            if flags > 3 || !(0.0..=WIDE).contains(&angle) || !vel.is_finite() || !push.is_finite() {
                return None;
            }
            if flags & 2 != 0 {
                let g = Grip { slot: r.u8()?, far: r.f32()?, at: Vec2::new(r.f32()?, r.f32()?), work: r.f32()? };
                if !g.far.is_finite() || !g.at.is_finite() || !g.work.is_finite() {
                    return None;
                }
                d.hand = Some(g);
            }
        }
        for (i, seat) in Seat::BOTH.into_iter().enumerate() {
            if seats & (1 << i) == 0 {
                continue;
            }
            let slot = r.u8()?;
            let (from, time, flags) = (Vec2::new(r.f32()?, r.f32()?), r.f32()?, r.u8()?);
            let e = Entry { body: Body::of(kit), seat, from, time, exiting: flags == 1, front: flags == 2, out: flags == 3 };
            let most = if e.exiting || e.via_passenger() { e.duration() } else { DURATION + JAM };
            if !(-AROUND..=most).contains(&time) || !from.is_finite() || flags > 3 || (e.exiting && time < 0.) || (e.front && time >= 0.) || (e.out && time < DURATION)
                || occupied[slot as usize] || !players.iter().any(|p| p.slot == slot) {
                return None;
            }
            occupied[slot as usize] = true;
            *c.place(seat) = Some((slot, e));
        }
        cars.push(c);
    }
    Some(cars)
}

/// Поставить игрока к водительской двери свободной машины: `--parking` и проверки.
pub(super) fn valet(sim: &mut LobbySim, k: usize) {
    let c = sim.cars.iter().find(|c| free(&sim.cars, c.z, c.world(c.step()))).unwrap_or(&sim.cars[0]);
    let (at, yaw) = (c.world(c.step()), c.car.yaw);
    sim.players[k].m.z = plan::road(at, c.z);
    (sim.players[k].pos, sim.players[k].look) = (at, Vec2::new(wrap(yaw + LOOK.x), LOOK.y));
}
/// Как смотрит на ручку тот, кто стоит у двери, — относительно машины.
pub(super) const LOOK: Vec2 = Vec2::new(-1.33, -0.16);

#[cfg(test)]
mod tests {
    use super::*;

    /// Двери как у «Газели»: щёлкнул — открыл и закрыл, повёл мышью — ведёт рука; на повороте незакрытая распахивается,
    /// закрытая держится, в стену и соседа не проходит. Гость видит то же самое.
    #[test]
    fn parking_doors_swing_like_the_van() {
        for body in Body::ALL {
            let mut sim = at_doors(1., body);
            sim.players[1].pos = Vec2::new(200., 60.);
            let hold = |sim: &mut LobbySim, n: usize, action: bool, mut look: Vec2, turn: f32| {
                let mut fx = vec![];
                for i in 0..n {
                    look.x += turn;
                    let it = Intent { aim: pack(look), action: action && i == 0, action_held: action && turn != 0., ..default() };
                    fx.extend(sim.step(|s| if s == 3 { it } else { Intent::default() }, DT));
                }
                fx
            };
            let doors = |fx: &[Fx]| fx.iter().filter(|f| matches!(f, Fx::Door(..))).count();
            let look = sim.players[0].look;
            assert_eq!(sim.cars[0].grabs(&sim.players[0]), Some(Seat::Driver), "{body:?}");
            let fx = hold(&mut sim, 90, true, look, 0.);
            assert!((1..3).contains(&doors(&fx)) && sim.cars[0].doors[0].leaf.angle > 0.8, "{body:?} {:?}", sim.cars[0].doors[0]);
            assert!(!fx.iter().any(|f| matches!(f, Fx::Push { .. })), "толкался вместо двери");
            assert_eq!(LobbySim::decode(&sim.encode()), Some(sim.clone()));
            assert_eq!(sim.cars[0].doors[1], Gate::default());
            // оглянулся на ручку — закрыл
            let c = &sim.cars[0];
            let at = c.world(c.leaf_at(Seat::Driver, c.doors[0].leaf.angle, GRAB));
            let to = at - sim.players[0].pos;
            hold(&mut sim, 90, true, Vec2::new(to.to_angle(), -0.2), 0.);
            assert!(sim.cars[0].doors[0].leaf.latched, "{body:?} {:?}", sim.cars[0].doors[0]);
        }
        // держит и ведёт мышью: дверь идёт за рукой и встаёт, где отпустил
        let mut sim = at_doors(1., Body::Zhiguli);
        sim.cars[0].doors[0].leaf = Leaf { angle: 0.6, latched: false, ..default() };
        let c = &sim.cars[0];
        let to = c.world(c.leaf_at(Seat::Driver, 0.6, GRAB)) - sim.players[0].pos;
        let mut look = Vec2::new(to.to_angle(), -0.2);
        let mut guest = sim.clone();
        for i in 0..40 {
            look.x += 0.012;
            let it = Intent { aim: pack(look), action: i == 0, action_held: true, ..default() };
            sim.step(|s| if s == 3 { it } else { Intent::default() }, DT);
            guest.step(|s| if s == 3 { it } else { Intent::default() }, DT);
            guest = LobbySim::decode(&guest.encode()).unwrap();
        }
        assert_eq!(sim, guest);
        let d = sim.cars[0].doors[0];
        assert!(d.hand.is_some() && d.leaf.push == 0. && (0.6..1.2).contains(&d.leaf.vel), "{d:?}");

        // крутой поворот вправо: левую незакрытую уносит, правая на замке
        let mut sim = at_doors(1., Body::Zhiguli);
        sim.players.iter_mut().for_each(|p| p.pos = Vec2::new(200., 60.));
        sim.cars[0].doors[0].leaf.latched = false;
        for _ in 0..40 {
            sim.cars[0].car.acc = Vec2::new(0., -6.);
            sim.swing(DT, &mut vec![]);
        }
        assert!(sim.cars[0].doors[0].leaf.angle > 0.4 && sim.cars[0].doors[1].leaf.latched);

        // рядом стоит другая машина: дверь упирается в неё
        let mut sim = garage(9);
        sim.cars.truncate(2);
        for (i, c) in sim.cars.iter_mut().enumerate() {
            c.car = Car::put(Body::Zhiguli.with_seed(0), Vec2::new(-380., -10. + i as f32 * 2.2 * METRE) / METRE, 0.);
            c.z = 0.;
        }
        sim.cars[0].doors[0].leaf.click();
        for _ in 0..120 { sim.swing(DT, &mut vec![]); }
        assert!((0.1..0.9).contains(&sim.cars[0].doors[0].leaf.angle), "{:?}", sim.cars[0].doors[0]);
    }

    /// Вбежал в открытую дверь — сел на то место, куда вбежал, и закрыл за собой; в закрытую — упёрся.
    #[test]
    fn parking_running_into_an_open_door_sits_down() {
        for (seat, open) in Seat::BOTH.into_iter().flat_map(|s| [(s, true), (s, false)]) {
            let mut sim = at_doors(seat.side(), Body::Zhiguli);
            sim.players[1].pos = Vec2::new(200., 60.);
            if open {
                sim.cars[0].doors[seat as usize].leaf = Leaf { angle: 1.1, latched: false, ..default() };
            }
            let c = &sim.cars[0];
            sim.players[0].pos = c.world(Vec2::new(-3., 34. * seat.side()));
            sim.players[0].look = Vec2::new(wrap(c.car.yaw - 1.57 * seat.side()), 0.);
            for _ in 0..240 { only(&mut sim, false, Vec2::Y); if sim.ride(3).is_some_and(|r| r.1.seated()) { break; } }
            let sat = sim.ride(3).map(|r| (r.1.seat, r.1.seated()));
            assert_eq!(sat, open.then_some((seat, true)));
            assert!(sim.cars[0].doors[seat as usize].leaf.latched);
        }
    }
    use crate::{car_entry::STEP, minigames::paintball::pack};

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
        let aim = pack(sim.players[0].look);
        sim.step(|slot| if slot == 3 { Intent { alt, aim, mv: way, ..default() } } else { Intent::default() }, dt)
    }
    fn run(sim: &mut LobbySim, secs: f32, way: Vec2) {
        for _ in 0..(secs / DT) as usize {
            only(sim, false, way);
        }
    }

    #[test]
    fn parking_burnout_brakes_then_spins_and_launches() {
        for body in Body::ALL {
            burnout(body);
        }
    }

    fn burnout(body: Body) {
        let mut sim = board_both(1., body);
        run(&mut sim, 5.5, Vec2::ZERO);
        sim.cars[0].car.vel = Vec2::X * 8.;
        let both = Intent { aim: pack(LOOK), mv: Vec2::Y, alt_held: true, ..default() };
        let input = |slot| if slot == 3 { both } else { Intent::default() };
        for _ in 0..120 { sim.step(input, DT); }
        let at = sim.cars[0].at();
        assert!(at.x > -380. && sim.cars[0].car.vel == Vec2::ZERO);
        let mut guest = LobbySim::decode(&sim.encode()).unwrap();
        for _ in 0..120 {
            sim.step(input, DT);
            guest.step(input, DT);
        }
        assert_eq!(sim, guest);
        let c = &sim.cars[0];
        assert_eq!(at, c.at());
        assert!(c.both && c.car.slip == 1. && c.car.burn == 1.);
        assert_eq!(c.car.skid == 1., body == Body::Niva);
        run(&mut sim, 0.5, Vec2::Y);
        assert!(!sim.cars[0].both && sim.cars[0].car.vel.x > 1.);
    }

    #[test]
    fn parking_ramps_drive_both_ways_and_sync_mid_climb() {
        for r in plan::SLOPES {
            for (up, body) in [true, false].into_iter().flat_map(|up| Body::ALL.map(|body| (up, body))) {
                let mut sim = board_both(1., body);
                run(&mut sim, 5.5, Vec2::ZERO);
                let sign = if up { r.sign } else { -r.sign };
                let start = Vec2::new(r.end(!up) - sign * 100., r.lane.center().y);
                let c = &mut sim.cars[0];
                c.car.reposition(start / METRE, if sign > 0. { 0. } else { std::f32::consts::PI });
                c.z = r.height(start.x);
                let mut mid = false;
                for _ in 0..360 {
                    let was = sim.cars[0].z;
                    only(&mut sim, false, Vec2::Y);
                    let c = &sim.cars[0];
                    assert!((c.z - was).abs() < 2.);
                    if !mid && (c.z - r.bottom - plan::DECK * 0.5).abs() < 2. {
                        assert_eq!(Some(sim.clone()), LobbySim::decode(&sim.encode()));
                        mid = true;
                    }
                    if sign * (c.at().x - r.end(up)) > 60. { break; }
                }
                assert!(mid);
                assert_eq!(sim.cars[0].z, r.height(r.end(up)));
                assert!(sim.players.iter().all(|p| p.m.z == sim.cars[0].z));
            }
        }
    }

    #[test]
    fn parking_walk_up_and_ignore_lower_cars() {
        let mut sim = garage(5);
        sim.cars.truncate(1);
        let r = plan::SLOPES[0];
        let start = Vec2::new(r.end(false) + 35., r.lane.center().y);
        sim.players[0].pos = start;
        let aim = pack(Vec2::new(std::f32::consts::PI, 0.));
        for _ in 0..650 {
            sim.step(|s| if s == 3 { Intent { aim, mv: Vec2::Y, ..default() } } else { Intent::default() }, DT);
        }
        let p = &sim.players[0];
        assert!(p.pos.x < r.end(true) && p.m.ground && p.m.z == plan::DECK);
        let c = &mut sim.cars[0];
        c.car.reposition((p.pos - STEP) / METRE, 0.);
        assert!(c.board(p, &[]).is_none());
        let at = c.at();
        assert_eq!(around(&sim.cars, None, p.m.z, p.pos, at), at);
    }

    #[test]
    fn parking_closed_ends_and_overlapping_decks() {
        for r in plan::SLOPES {
            for top in [false, true] {
                let mut sim = garage(1);
                sim.cars.truncate(1);
                let x = r.end(top);
                let dir = if top { -r.sign } else { r.sign };
                let z = r.height(r.end(!top));
                let start = Vec2::new(x - dir * 120., r.lane.center().y);
                let c = &mut sim.cars[0];
                c.car.reposition(start / METRE, 0.);
                c.car.vel = Vec2::X * dir * 18.;
                c.z = z;
                for _ in 0..60 { sim.roll(DT); }
                assert_eq!(sim.cars[0].z, z);
                assert!((sim.cars[0].at().x - x) * dir < -BODY_HALF.y);
            }
        }
        let mut sim = garage(1);
        sim.cars.truncate(2);
        let at = Vec2::new(-290., -40.) / METRE;
        for (i, c) in sim.cars.iter_mut().enumerate() {
            c.car.reposition(at, 0.);
            c.z = plan::LEVELS[i];
        }
        sim.cars[1].car.vel = Vec2::X * 6.;
        sim.roll(DT);
        assert_eq!(sim.cars[0].car.pos, at);
        assert!(sim.cars[1].car.vel.x > 5.);
    }

    /// Машин в меру, каждая на своём месте, никто ни в ком не стоит; в другой раз — по-другому.
    #[test]
    fn parking_fills_at_random() {
        let lots: Vec<_> = (1..60u32).map(|k| fill(&mut (k * 7919))).collect();
        for cars in &lots {
            assert!((CARS.0..=CARS.1).contains(&cars.len()));
            for (i, a) in cars.iter().enumerate() {
                assert!(WALLS[plan::level(a.z)].iter().all(|r| overlap(a.car.corners(), corners(r)).is_none()), "машина в стене: {}", a.at());
                assert!(cars[..i].iter().all(|b| overlap(a.car.corners(), b.car.corners()).is_none()));
                assert!(free(cars, a.z, a.world(a.step())), "к двери не подойти: {}", a.at());
            }
        }
        assert!(lots.iter().any(|l| l.len() != lots[0].len()) && lots[0] != lots[1]);
    }

    /// Сел, загорелись фары, поехал, вышел; тот, кто вошёл по сети посреди посадки, видит то же самое.
    #[test]
    fn parking_ride_is_the_same_for_a_guest() {
        let mut sim = garage(9);
        assert!(sim.cars.iter().any(|c| c.board(&sim.players[0], &sim.cars).is_some()));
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
        assert!(sim.players[0].pos.distance(sim.cars[k].world(sim.cars[k].body().cab().truncate() * METRE)) < 12.);
        assert_eq!(LobbySim::decode(&sim.encode()), Some(sim.clone()));
        // стоп-сигнал — пока тормозит, задним ходом гаснет
        sim.cars[k].car.reposition(Vec2::new(-300., -10.) / METRE, std::f32::consts::PI);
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
        assert!(free(&sim.cars, sim.players[0].m.z, sim.players[0].pos), "вышел в стену: {}", sim.players[0].pos);
    }

    fn two_doors(side: f32) -> LobbySim {
        board_both(side, Body::Zhiguli)
    }

    fn at_doors(side: f32, model: Body) -> LobbySim {
        let mut sim = garage(9);
        sim.cars.truncate(1);
        let c = &mut sim.cars[0];
        c.car = Car::put(model.with_seed(c.car.kit), Vec2::new(-380., -10.) / METRE, 0.);
        c.paint = model.palette()[1];
        for (p, x) in sim.players.iter_mut().zip([-7., 5.]) {
            p.pos = c.world(Vec2::new(x + model.cab().x * METRE, STEP.y * side));
            p.look = LOOK.with_x(LOOK.x * side);
        }
        sim
    }

    fn board_both(side: f32, model: Body) -> LobbySim {
        let mut sim = at_doors(side, model);
        let aim = pack(sim.players[0].look);
        sim.step(|_| Intent { alt: true, aim, ..default() }, DT);
        sim
    }

    /// Один чушпан садится через правую дверь, перебирается за руль и выходит слева.
    #[test]
    fn parking_driver_crosses_the_cabin_and_syncs_mid_transfer() {
        for model in Body::ALL {
            let mut sim = at_doors(-1., model);
            sim.leave(7);
            only(&mut sim, true, Vec2::Y);
            let entry = sim.ride(3).unwrap().1;
            assert!(entry.via_passenger() && entry.time > 0.);
            assert!(sim.cars[0].passenger.is_none());
            let mut guest = LobbySim::decode(&sim.encode()).unwrap();
            let mut crossed = false;
            for _ in 0..=(entry.duration() / DT) as usize {
                let c = &sim.cars[0];
                let e = c.entry(3).unwrap();
                if e.seated() { break; }
                let at = c.local(sim.players[0].pos);
                assert!(at.x.abs() < BODY_HALF.x && e.via_passenger(), "{model:?}, обход вместо посадки");
                assert!(!c.lit() && c.car.pedals == PARKED && c.asleep());
                if e.time < DURATION {
                    assert!(at.y < 0.);
                    assert_eq!(c.at_door(Seat::Passenger), Some(e));
                    assert_eq!(c.at_door(Seat::Driver), None);
                } else if !crossed {
                    assert!(at.distance(Seat::Passenger.mirror(crate::car_entry::SEAT + e.cab()).truncate()) < 0.1);
                    crossed = true;
                    guest = LobbySim::decode(&sim.encode()).unwrap();
                }
                only(&mut sim, false, Vec2::Y);
                only(&mut guest, false, Vec2::Y);
                assert_eq!(sim, guest);
            }
            let c = &sim.cars[0];
            let driver = c.entry(3).unwrap();
            assert!(crossed && driver.seated() && !driver.via_passenger() && c.lit());
            assert!(c.local(sim.players[0].pos).distance((crate::car_entry::SEAT + driver.cab()).truncate()) < 0.01);
            assert!(c.car.vel.x > 0.);
            only(&mut sim, true, Vec2::ZERO);
            run(&mut sim, 1.5, Vec2::ZERO);
            assert!(sim.cars[0].at_door(Seat::Driver).unwrap().angle() < 0.);
            run(&mut sim, 2., Vec2::ZERO);
            assert!(sim.ride(3).is_none() && sim.cars[0].local(sim.players[0].pos).y > HINGE.y);
        }
    }

    #[test]
    fn parking_both_sides_reserve_driver_first_and_sync_the_other_door() {
        for (model, side) in Body::ALL.into_iter().flat_map(|m| [(m, 1.), (m, -1.)]) {
            let mut sim = board_both(side, model);
            let c = &sim.cars[0];
            assert_eq!(c.entry(3).unwrap().seat, Seat::Driver);
            assert_eq!(c.entry(7).unwrap().seat, Seat::Passenger);
            assert!(c.board(&sim.players[0], &sim.cars).is_none());
            assert_eq!(c.entry(7).unwrap().time < 0., side > 0.);
            let mut guest = LobbySim::decode(&sim.encode()).unwrap();
            for i in 0..(2. * DURATION / DT) as usize + 5 {
                for s in [&mut sim, &mut guest] {
                    only(s, false, if i < 300 { Vec2::Y } else { Vec2::ZERO });
                }
                assert_eq!(sim, guest);
                let c = &sim.cars[0];
                if side < 0. && c.entry(3).unwrap().time < DURATION {
                    assert_eq!(c.entry(7).unwrap().time, 0.);
                    assert_eq!(c.at_door(Seat::Passenger), c.entry(3));
                }
                if i == 205 {
                    assert!(c.asleep());
                    if side < 0. {
                        assert!(c.entry(3).unwrap().time > DURATION && c.entry(7).unwrap().time > 0.);
                        assert_eq!(c.at_door(Seat::Passenger), c.entry(7));
                    }
                    guest = LobbySim::decode(&sim.encode()).unwrap();
                }
            }
            let c = &sim.cars[0];
            for (p, seat) in sim.players.iter().zip(Seat::BOTH) {
                assert!(c.entry(p.slot).unwrap().seated());
                assert!(c.local(p.pos).distance(seat.mirror(crate::car_entry::SEAT + model.cab() * METRE).truncate()) < 0.01);
            }
            // Пассажир не может поехать или поставить машину на ручник.
            let aim = pack(LOOK);
            sim.step(|s| Intent { aim, mv: if s == 7 { Vec2::Y } else { Vec2::ZERO }, ..default() }, DT);
            assert!(sim.cars[0].asleep());
            only(&mut sim, false, Vec2::Y);
            assert!(sim.cars[0].car.vel.length() > 0.);
            sim.leave(3);
            assert!(!sim.cars[0].lit() && sim.cars[0].car.pedals == PARKED);
            assert_eq!(sim.ride(7).unwrap().1.seat, Seat::Passenger);
            assert_eq!(LobbySim::decode(&sim.encode()), Some(sim.clone()));
        }
    }

    #[test]
    fn parking_waits_after_walking_around_and_preserves_occupied_seats() {
        let mut sim = at_doors(-1., Body::Zhiguli);
        sim.players[1].pos = sim.cars[0].world(STEP);
        sim.step(|slot| Intent { alt: true, aim: pack(if slot == 3 { -LOOK } else { LOOK }), ..default() }, DT);
        assert!(sim.ride(7).unwrap().1.time < 0.);
        run(&mut sim, AROUND + 0.2, Vec2::ZERO);
        assert_eq!(sim.ride(7).unwrap().1.time, 0.);
        assert_eq!(sim.cars[0].at_door(Seat::Passenger), sim.cars[0].entry(3));
        run(&mut sim, 2. * DURATION - AROUND, Vec2::ZERO);
        assert!(sim.ride(7).unwrap().1.seated());

        // Водитель ушёл, пассажир остался. Следующий водитель обойдёт кузов.
        sim.cars[0].release(3);
        sim.players[0].pos = sim.cars[0].world(Seat::Passenger.outside());
        sim.players[0].look = -LOOK;
        only(&mut sim, true, Vec2::ZERO);
        assert!(sim.ride(3).unwrap().1.time < 0.);
        run(&mut sim, AROUND + 0.2, Vec2::ZERO);
        assert_eq!(sim.cars[0].at_door(Seat::Driver), sim.cars[0].entry(3));
        assert!(sim.ride(7).unwrap().1.seated());
    }

    #[test]
    fn parking_front_wheels_turn_before_launch() {
        for body in Body::ALL {
            let mut sim = board_both(1., body);
            run(&mut sim, 5.5, Vec2::ZERO);
            let start = sim.cars[0].car.pos;
            for way in [Vec2::X, Vec2::NEG_X] {
                run(&mut sim, 0.55, way);
                assert!(sim.cars[0].car.steer * way.x < -0.45);
                run(&mut sim, 0.5, Vec2::ZERO);
                assert_eq!(sim.cars[0].car.steer, 0.);
                assert_eq!(sim.cars[0].car.pos, start);
            }
        }
    }

    #[test]
    fn parking_guest_keeps_the_same_chassis_mid_turn() {
        for body in Body::ALL {
            let mut sim = board_both(1., body);
            run(&mut sim, 5.5, Vec2::ZERO);
            run(&mut sim, 0.7, Vec2::Y);
            run(&mut sim, 0.3, Vec2::ONE);
            let mut guest = LobbySim::decode(&sim.encode()).unwrap();
            assert_eq!(guest.cars[0].car.body(), body);
            assert!(guest.cars[0].car.spin.abs() > 0.01);
            for way in [Vec2::new(-1., 1.), Vec2::NEG_Y, Vec2::Y] {
                run(&mut sim, 0.5, way);
                run(&mut guest, 0.5, way);
                assert_eq!(sim, guest);
            }
        }
    }

    #[test]
    fn parking_passenger_exits_on_the_right_without_displacing_driver() {
        let mut sim = two_doors(1.);
        run(&mut sim, 5.5, Vec2::ZERO);
        sim.step(|s| Intent { alt: s == 7, ..default() }, DT);
        run(&mut sim, 1.5, Vec2::Y);
        let e = sim.ride(7).unwrap().1;
        assert!(e.exiting && e.angle() > 0. && sim.cars[0].asleep());
        assert_eq!(LobbySim::decode(&sim.encode()), Some(sim.clone()));
        run(&mut sim, 2., Vec2::ZERO);
        assert!(sim.ride(7).is_none() && sim.ride(3).unwrap().1.seated());
        assert!(sim.cars[0].local(sim.players[1].pos).y < -HINGE.y);
    }

    #[test]
    fn parking_driver_sees_each_dial_past_the_wheel_and_dashboard() {
        use crate::zhiguli_car::{DIALS, U, at, cabin, helm, wheel_at};
        for body in Body::ALL {
            let offset = body.cab() * U;
            let mut interior = cabin(None, body);
            let mut wheel = helm(body);
            interior.turn(0, -offset, 0.);
            wheel.place(0, &wheel_at());
            assert!(wheel.faces().flatten().all(Vec3::is_finite));
            for d in 0..DIALS.len() {
                let (eye, center) = (body.eye(), at(body.dial(d)));
                let blocked = interior.faces().chain(wheel.faces()).any(|f| hit_face(eye, center - eye, f).is_some_and(|t| t < 1.));
                assert!(!blocked, "{body:?}, прибор {d}");
            }
        }
    }

    #[test]
    fn parking_each_body_has_its_own_door_glass_and_roof() {
        for model in Body::ALL {
            let mut c = Ride { car: Car::put(model.with_seed(0), Vec2::ZERO, 0.), ..default() };
            let seat = (model.cab().x - 0.1) * METRE;
            let from = Vec3::new(seat, 45., (1.15 + model.cab().z) * METRE - LOW);
            let side = |c: &Ride, h| c.bullet_hit(from.with_z(h), Vec3::NEG_Y, 45.);
            assert!(side(&c, from.z).is_none(), "{model:?} glass");
            let handle = (0.806 + model.cab().z) * METRE - LOW;
            assert!(side(&c, handle).is_some(), "{model:?} door");
            c.driver = Some((3, Entry { time: 1.4, ..Entry::new(c.step(), model) }));
            c.doors[0].leaf.angle = WIDE;
            assert!(side(&c, handle).is_none(), "{model:?} opening");
            // Водитель заходит справа. Пуля летит через правый проём, левая дверь закрыта.
            c.driver.as_mut().unwrap().1.from.y *= -1.;
            c.doors.swap(0, 1);
            assert!(side(&c, handle).is_some(), "{model:?} left");
            assert!(c.bullet_hit(from.with_z(handle).with_y(-45.), Vec3::Y, 45.).is_none(), "{model:?} right");
            let roof = c.bullet_hit(Vec3::Z * 60., Vec3::NEG_Z, 60.).unwrap();
            assert!((60. - roof - c.height()).abs() < 0.002, "{model:?} roof");
        }
    }

    /// Своя дверь зажата: перелезает к свободной соседней и выходит там; место занято или зажаты обе — дёргает и остаётся.
    /// Одинокий пассажир после своей двери дёргает и водительскую — и остаётся за рулём.
    #[test]
    fn parking_blocked_door_means_climbing_over_or_staying() {
        for body in Body::ALL {
            for (i, seat) in Seat::BOTH.into_iter().enumerate() {
                for (alone, both) in [(true, false), (false, false), (true, true)] {
                    blocked_door(body, i, seat, alone, both);
                }
            }
        }
    }

    fn blocked_door(body: Body, i: usize, seat: Seat, alone: bool, both: bool) {
        let mut sim = board_both(1., body);
        run(&mut sim, 5.5, Vec2::ZERO);
        let slot = sim.players[i].slot;
        if alone {
            let gone = sim.players[1 - i].slot;
            sim.leave(gone);
        }
        let at = |sim: &LobbySim| sim.players.iter().find(|p| p.slot == slot).unwrap().pos;
        for side in [seat.side(), -seat.side()].into_iter().take(1 + both as usize) {
            let at = sim.cars[0].world(Vec2::new(0., side * 36.));
            sim.cars.push(Ride { car: Car::put(0, at / METRE, 0.), ..default() });
        }
        sim.cars.iter_mut().for_each(|c| c.car.pedals = PARKED);
        let (climbs, start) = (alone && !both, at(&sim));
        let mut fx = sim.step(|s| Intent { alt: s == slot, ..default() }, DT);
        assert_eq!(sim.ride(slot).unwrap().1.via_passenger(), climbs);
        assert!(!sim.ride(slot).unwrap().1.seated() && at(&sim).distance(start) < 1., "прыгнул с места");
        for _ in 0..(6. / DT) as usize {
            let was = at(&sim);
            // гость может войти в любой миг возни
            let mut guest = LobbySim::decode(&sim.encode()).unwrap();
            fx.extend(sim.step(|_| Intent::default(), DT));
            guest.step(|_| Intent::default(), DT);
            assert_eq!(sim, guest);
            assert!(at(&sim).distance(was) < 1.5, "{body:?}, телепорт: {was} -> {}", at(&sim));
        }
        let c = &sim.cars[0];
        if climbs {
            assert!(sim.ride(slot).is_none() && c.local(at(&sim)).y * seat.side() < -HINGE.y && free(&sim.cars, c.z, at(&sim)));
            return;
        }
        let e = sim.ride(slot).unwrap().1;
        let moves = alone && seat == Seat::Passenger;
        assert!(e.seated() && e.seat == if moves { Seat::Driver } else { seat });
        let knocks = fx.iter().filter(|f| matches!(f, Fx::Door(_, true))).count();
        assert_eq!(knocks, KNOCKS.len() * (1 + moves as usize));
        assert!(moves || at(&sim).distance(start) < 0.01);
        if moves {
            for _ in 0..5 {
                sim.step(|s| if s == slot { Intent { aim: pack(LOOK), mv: Vec2::Y, ..default() } } else { Intent::default() }, DT);
            }
            assert!(sim.cars[0].lit() && sim.cars[0].car.vel.length() > 0., "за рулём, а не едет");
        }
    }

    #[test]
    fn parking_glass_passes_shots_but_doors_posts_and_roof_stop_them() {
        let mut sim = two_doors(1.);
        run(&mut sim, 5.5, Vec2::ZERO);
        let c = &sim.cars[0];
        let height = 1.15 * METRE - LOW;
        for (i, seat) in Seat::BOTH.into_iter().enumerate() {
            let at = sim.players[i].pos.extend(height);
            for way in [Vec3::Y * seat.side(), Vec3::X, Vec3::NEG_X] {
                let from = at + way * 62.;
                assert!(sim.ray(2, from, -way).1 == Mark::Man(i));
                assert!(sim.camera_hit(from, -way, 100., None).is_some());
                assert!(sim.bullet_hit(from, -way, 100., None).is_none());
                assert!(sim.ray(2, from.with_z(12.), -way).1 == Mark::Car);
            }
        }
        let post = c.world(Vec2::new(-0.36 * METRE, 55.)).extend(height);
        assert!(sim.ray(2, post, Vec3::NEG_Y).1 == Mark::Car);
        assert!(sim.ray(2, c.at().extend(40.), Vec3::NEG_Z).1 == Mark::Car);
        let mut car = c.clone();
        car.car.yaw = 1.17;
        let ray = dir(car.car.yaw).perp().extend(0.);
        let origin = car.world(Vec2::new(-2., -45.)).extend(height);
        assert!(car.bullet_hit(origin, ray, 100.).is_none());
        assert!(car.bullet_hit(origin.with_z(12.), ray, 45.).is_some());
        car.passenger.as_mut().unwrap().1.time = 1.4;
        car.doors[1].leaf.angle = WIDE;
        assert!(car.bullet_hit(origin.with_z(12.), ray, 45.).is_none());
        assert!(car.bullet_hit(origin.with_z(12.), ray, 100.).is_some());
    }

    #[test]
    fn parking_shooting_the_passenger_only_frees_their_seat() {
        let mut sim = two_doors(1.);
        run(&mut sim, 5.5, Vec2::ZERO);
        sim.join(&Joined { slot: 1, name: "стрелок".into(), character: 0, hat: 0 });
        let target = sim.players[1].pos;
        let shooter = &mut sim.players[2];
        shooter.pos = target - Vec2::Y * 48.;
        shooter.arms.take(Weapon::Ak);
        (shooter.own, shooter.up) = (1, true);
        let aim = pack(Vec2::new(std::f32::consts::FRAC_PI_2, 0.13));
        let fire = |slot| if slot == 1 { Intent { aim, action: true, action_held: true, ads: true, ..default() } } else { Intent::default() };
        assert!((0..120).any(|_| {
            sim.step(fire, DT);
            sim.players[1].dead > 0.
        }));
        only(&mut sim, false, Vec2::ZERO);
        assert!(sim.ride(7).is_none() && sim.ride(3).unwrap().1.seated());
        assert_eq!(sim.players[0].hp, HP);
    }

    /// 1 и 2 достают оружие, нож — нет; стреляют из своего окна мимо своей машины, в чужое окно не достать, ручник от огня отдельно.
    #[test]
    fn parking_riders_shoot_out_of_their_own_window() {
        for (i, side) in [(0, 1.), (1, -1.)] {
            let mut sim = two_doors(1.);
            run(&mut sim, 5.5, Vec2::ZERO);
            sim.join(&Joined { slot: 1, name: "мишень".into(), character: 0, hat: 0 });
            let slot = sim.players[i].slot;
            // на верхнем ярусе лапа с оружием выше ровно на ярус
            let low = sim.muzzle(&sim.players[i], 0.);
            sim.cars[0].z = plan::DECK;
            assert!(sim.muzzle(&sim.players[i], 0.).distance(low + Vec3::Z * plan::DECK) < 0.01);
            sim.cars[0].z = 0.;
            sim.players[i].arms.take(Weapon::Rifle);
            sim.players[i].own = 7;
            let press = |sim: &mut LobbySim, it: Intent| {
                let it = Intent { aim: pack(sim.players[i].look), ..it };
                sim.step(|s| if s == slot { it } else { Intent::default() }, DT)
            };
            let wait = |sim: &mut LobbySim, it: Intent| (0..90).for_each(|_| drop(press(sim, it)));
            press(&mut sim, Intent { knife: true, ..default() });
            assert!(!sim.players[i].up, "достал в машине нож");
            press(&mut sim, Intent { main: true, ..default() });
            assert!(sim.players[i].holds(Weapon::Rifle));
            wait(&mut sim, default());
            press(&mut sim, Intent { side: true, ..default() });
            wait(&mut sim, default());
            assert!(sim.players[i].holds(Weapon::Pistol));

            // из чужого окна: сколько ни жми, не стреляет
            sim.players[i].look = Vec2::new(-side * std::f32::consts::FRAC_PI_2, 0.);
            for _ in 0..60 {
                assert!(!press(&mut sim, Intent { action: true, action_held: true, ..default() }).iter().any(|f| matches!(f, Fx::Shot { .. })));
            }

            sim.players[2].pos = sim.players[i].pos + Vec2::Y * side * 48.;
            for ads in [false, true] {
                sim.players[2].hp = HP;
                sim.players[i].look = Vec2::new(side * std::f32::consts::FRAC_PI_2, 0.);
                wait(&mut sim, Intent { ads, ..default() });
                let from = sim.muzzle(&sim.players[i], sim.players[i].lean());
                assert!(sim.cars[0].local(from.truncate()).y * side > BODY_HALF.y, "ствол не за бортом: {from}");
                let way = sim.players[2].pos.extend(6.) - from;
                sim.players[i].look = Vec2::new(way.y.atan2(way.x), way.z.atan2(way.truncate().length()));
                assert!(sim.ray(i, from, way.normalize()).1 == Mark::Man(2));
                let mut guest = LobbySim::decode(&sim.encode()).unwrap();
                let hit = (0..120).any(|_| {
                    let it = Intent { action: true, action_held: true, ads, ..default() };
                    press(&mut guest, it);
                    press(&mut sim, it);
                    assert_eq!(sim, guest);
                    sim.players[2].hp < HP
                });
                assert!(hit, "не попал из окна, прицел: {ads}");
                assert!(!sim.cars[0].car.pedals.hand, "огонь дёрнул ручник");
            }
            // высунулся — сам торчит за бортом
            let (feet, _) = sim.target_body(&sim.players[i]);
            assert!(sim.cars[0].local(feet.truncate()).y * side > BODY_HALF.y);

            // нажал — затянул и держать не надо, нажал ещё раз — отпустил
            press(&mut sim, Intent { jump: true, jump_held: true, ..default() });
            wait(&mut sim, Intent::default());
            assert_eq!(sim.cars[0].car.pedals.hand, i == 0, "ручник — только у водителя");
            assert_eq!(LobbySim::decode(&sim.encode()).unwrap(), sim);
            press(&mut sim, Intent { jump: true, jump_held: true, ..default() });
            wait(&mut sim, Intent::default());
            assert!(!sim.cars[0].car.pedals.hand);
            press(&mut sim, Intent { alt: true, ..default() });
            assert!(sim.ride(slot).unwrap().1.exiting && !sim.players[i].up, "вылезает с оружием наперевес");
        }
    }

    /// Как ни гоняй, из паркинга не выехать: ни сквозь шлагбаум, ни сквозь стену, ни в подвал.
    #[test]
    fn parking_keeps_cars_inside() {
        let mut sim = garage(5);
        only(&mut sim, true, Vec2::ZERO);
        run(&mut sim, 3.3, Vec2::ZERO);
        let (k, _) = sim.ride(3).unwrap();
        // с разгона в шлагбаум: он держит
        sim.cars[k].car.reposition(Vec2::new(plan::ARM.0 + 300., -10.) / METRE, std::f32::consts::PI);
        let mut hit = false;
        for _ in 0..240 {
            hit |= only(&mut sim, false, Vec2::Y).iter().any(|f| matches!(f, Fx::Crash(..)));
        }
        assert!(hit && sim.cars[k].at().x > plan::ARM.0 + BODY_HALF.y && sim.cars[k].at().x < plan::ARM.0 + 145., "{}", sim.cars[k].at());
        // в любую стену под любым углом, с полного хода; и когда игра дёргается
        for i in 0..600 {
            let mut luck = i * 7919 + 1;
            let mut any = |a: f32, b: f32| a + dice(&mut luck) * (b - a);
            let (at, yaw) = (Vec2::new(any(plan::PARK.min.x + 45., plan::PARK.max.x - 45.), any(plan::PARK.min.y + 45., plan::PARK.max.y - 45.)), any(0., 6.28));
            let mut car = Car::put(sim.cars[k].car.kit, at / METRE, yaw);
            car.vel = dir(yaw) * any(0., 22.);
            if WALLS[0].iter().any(|r| overlap(car.corners(), corners(r)).is_some()) || sim.cars.iter().enumerate().any(|(j, c)| j != k && overlap(car.corners(), c.car.corners()).is_some()) {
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
            let aim = pack(sim.players[1].look);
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
        sim.cars[k].car.reposition(Vec2::new(plan::ARM.0 + 145., mid) / METRE, std::f32::consts::PI);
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

    #[test]
    fn parking_sprint_dive_and_slide_stop_at_the_near_side() {
        for (side, slide, dt) in [(1., false, DT), (-1., true, DT), (-1., false, 0.25)] {
            let mut sim = garage(9);
            sim.cars.truncate(1);
            sim.cars[0].car.reposition(Vec2::new(-380., -10.) / METRE, 0.7);
            let c = sim.cars[0].clone();
            let p = &mut sim.players[0];
            p.pos = c.world(Vec2::new(0., side * 60.));
            p.held.add(Effect::Fast, 2.);
            let aim = pack(Vec2::new(c.car.yaw - side * std::f32::consts::FRAC_PI_2, 0.));
            for frame in 0..80 {
                let start = frame == 13;
                let it = Intent { aim, mv: Vec2::Y, alt_held: true, jump: start && !slide, duck: start && slide, ..default() };
                sim.step(|s| if s == 3 { it } else { Intent::default() }, if start { dt } else { DT });
                let p = &sim.players[0];
                if start {
                    assert_eq!(p.m.act, if slide { Gait::Slide } else { Gait::Dive });
                }
                let y = c.local(p.pos).y * side;
                assert!(y >= BODY_HALF.y + ROUND - 0.01, "кадр {frame}, {:?}, борт {side}, y={y}", p.m.act);
            }
        }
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
            sim.step(|s| if s == 3 { Intent { aim: pack(look), mv: Vec2::Y, ..default() } } else { Intent::default() }, DT);
        }
        assert!(c.local(sim.players[0].pos).abs().cmpge(BODY_HALF + ROUND - 0.5).any(), "вошёл в кузов");
        valet(&mut sim, 0);
        only(&mut sim, true, Vec2::ZERO);
        let (k, _) = sim.ride(3).unwrap();
        run(&mut sim, 3.3, Vec2::ZERO);
        // второй стоит на дороге
        sim.cars[k].car.reposition(Vec2::new(-300., -10.) / METRE, std::f32::consts::PI);
        sim.players[1].pos = Vec2::new(-420., -10.);
        let mut down = false;
        for _ in 0..120 {
            only(&mut sim, false, Vec2::Y);
            down |= sim.players[1].held.has(Effect::Stun);
        }
        assert!(down, "проехал сквозь чушпана");
        sim.leave(3);
        assert!(sim.cars.iter().all(|c| c.driver.is_none()));
    }
}
