//! «Жигули» и «Ралли». Шасси и привод зависят от кузова, в ралли колёса по отдельности вязнут в грязи.
//! Физика в метрах, секундах и килограммах. Для отрисовки (`view`) умножаем метры на `U`.
use super::{Game, kit::*, on_screen, playing};
use crate::{audio::Sfx, zhiguli_car::{Body as CarBody, U}, common::*, flow::{HudLine, MatchState}, net::proto::{R, W}, space::Wires};
use bevy::prelude::*;
use std::{f32::consts::PI, sync::OnceLock};

#[path = "rally.rs"]
mod rally;
#[path = "zhiguli_physics.rs"]
mod physics;
#[path = "zhiguli_view.rs"]
pub(crate) mod view;

const G: Game = Game::Zhiguli;
/// Кругов за каждый раунд из настроек ночи: серии заездов нет, есть один подлиннее.
const LAPS: i32 = 2;
/// Половина асфальта и расстояние до ограды.
const ROAD: f32 = 6.6;
const WALL: f32 = 9.2;
/// Стартуют все из одной точки, поэтому первые секунды машины проезжают друг сквозь друга; в конце мигают.
const GHOST: f32 = 20.;
const BLINK: f32 = 3.;
/// Сидящих друг в друге плавно разводит: за сколько до конца прозрачности начинать и как быстро, м/с.
/// Быстрее — хуже: кучка мечется и разъезжается дольше.
const PART_AT: f32 = 8.;
const PART: f32 = 2.5;
/// Сколько после решающего финиша видны место и таблица (потом ещё `END_PAUSE`).
const SHOW: f32 = 5.7;

/// Осевая грубо, от клетчатой черты против часовой стрелки; `Track::new` сглаживает её и переводит в метры.
#[rustfmt::skip]
const LINE: [(f32,f32);64] = [
    (50.7, -52.6), (61.1, -52.6), (71.4, -52.6), (81.7, -52.6),
    (92.3, -51.8), (101.9, -48.8), (110.5, -43.4), (117.6, -35.6),
    (122.4, -26.9), (125.4, -16.7), (126.3, -6.7), (125.3, 3.2),
    (122.1, 13.2), (116.7, 22.1), (109.7, 28.9), (100.6, 33.8),
    (90.4, 36.2), (80.1, 36.3), (70.3, 34.0), (61.2, 29.1),
    (53.2, 22.9), (45.4, 16.3), (37.0, 10.4), (27.6, 6.4),
    (17.4, 5.0), (7.0, 6.0), (-2.4, 9.8), (-10.6, 16.1),
    (-17.3, 23.6), (-23.9, 31.9), (-30.5, 39.4), (-38.7, 45.9),
    (-48.0, 49.9), (-58.5, 51.1), (-68.3, 51.1), (-78.6, 51.1),
    (-88.9, 51.1), (-99.5, 50.5), (-109.3, 47.8), (-118.0, 42.8),
    (-125.1, 35.6), (-130.4, 26.4), (-133.0, 16.8), (-133.6, 6.2),
    (-131.9, -3.7), (-127.8, -13.4), (-121.8, -21.3), (-113.8, -27.4),
    (-103.7, -31.3), (-94.1, -32.5), (-83.7, -31.6), (-73.8, -28.9),
    (-64.2, -25.7), (-54.0, -23.8), (-44.0, -25.4), (-34.8, -30.3),
    (-27.0, -36.6), (-18.8, -43.0), (-10.2, -48.3), (-0.3, -51.6),
    (9.8, -52.6), (20.0, -52.6), (30.3, -52.6), (40.6, -52.6),
];


/// Синус и косинус угла, одинаковые на всех машинах.
pub(crate) fn dir(a: f32) -> Vec2 {
    Vec2::new(a.cos_x(), a.sin_x())
}
fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(2. * PI) - PI
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// Знак, у нуля — ноль.
fn sign(x: f32) -> f32 {
    if x == 0. { 0. } else { x.signum() }
}

/// Трасса: точки осевой через `ds` метров, направление и кривизна (плюс — влево).
struct Track {
    game: Game,
    p: Vec<Vec2>,
    t: Vec<Vec2>,
    k: Vec<f32>,
    ds: f32,
    lap: f32,
}

fn track() -> &'static Track {
    static T: OnceLock<Track> = OnceLock::new();
    T.get_or_init(|| Track::new(G, &LINE, 0.66))
}

impl Track {
    fn new(game: Game, line: &[(f32, f32)], scale: f32) -> Track {
        let mut p: Vec<Vec2> = line.iter().map(|&q| Vec2::from(q) * scale).collect();
        let n = p.len();
        for _ in 0..2 {
            p = (0..n).map(|i| p[i] * 0.5 + (p[(i + n - 1) % n] + p[(i + 1) % n]) * 0.25).collect();
        }
        let mut fine = vec![];
        for i in 0..n {
            let [a, b, c, d] = [n - 1, 0, 1, 2].map(|j| p[(i + j) % n]);
            fine.extend((0..16).map(|k| k as f32 / 16.).map(|t| (b * 2. + (c - a) * t + (a * 2. - b * 5. + c * 4. - d) * t * t + (b * 3. - a - c * 3. + d) * t * t * t) * 0.5));
        }
        let mut path = vec![0.];
        for i in 0..fine.len() {
            path.push(path[i] + fine[i].distance(fine[(i + 1) % fine.len()]));
        }
        let lap = path[fine.len()];
        let n = (lap / 2.).round() as usize;
        let ds = lap / n as f32;
        let mut j = 0;
        let p: Vec<Vec2> = (0..n)
            .map(|i| {
                let s = i as f32 * ds;
                while path[j + 1] < s {
                    j += 1;
                }
                fine[j].lerp(fine[(j + 1) % fine.len()], (s - path[j]) / (path[j + 1] - path[j]))
            })
            .collect();
        let t: Vec<Vec2> = (0..n).map(|i| (p[(i + 1) % n] - p[(i + n - 1) % n]).normalize()).collect();
        let mut k: Vec<f32> = (0..n).map(|i| (t[(i + n - 2) % n], t[(i + 2) % n])).map(|(a, b)| a.perp_dot(b).atan2_x(a.dot(b)) / (4. * ds)).collect();
        for _ in 0..4 {
            k = (0..n).map(|i| k[i] * 0.5 + (k[(i + n - 1) % n] + k[(i + 1) % n]) * 0.25).collect();
        }
        Track { game, p, t, k, ds, lap }
    }

    fn rally(&self) -> bool {
        self.game == Game::Rally
    }

    fn ghost(&self) -> f32 {
        if self.rally() { 11. } else { GHOST }
    }

    fn at(&self, i: i32) -> usize {
        i.rem_euclid(self.p.len() as i32) as usize
    }

    /// Точка на `d` метре трассы, на `lane` левее осевой, и куда там едут.
    fn pose(&self, d: f32, lane: f32) -> (Vec2, Vec2) {
        let u = d / self.ds;
        let i = u.floor();
        let (a, b, t) = (self.at(i as i32), self.at(i as i32 + 1), u - i);
        let way = self.t[a].lerp(self.t[b], t).normalize();
        (self.p[a].lerp(self.p[b], t) + way.perp() * lane, way)
    }

    fn curve(&self, d: f32) -> f32 {
        self.k[self.at((d / self.ds).round() as i32)]
    }

    /// Где точка на трассе: метр, сдвиг влево, направление. Ищем рядом с прошлым местом `near`, поэтому
    /// соседний рукав не перехватит.
    fn locate(&self, q: Vec2, near: f32) -> (f32, f32, Vec2) {
        let mid = (near / self.ds).round() as i32;
        let far = |i: i32| self.p[self.at(i)].distance_squared(q);
        let best = (mid - 7..=mid + 7).min_by(|&a, &b| far(a).total_cmp(&far(b))).unwrap();
        let (p, t) = (self.p[self.at(best)], self.t[self.at(best)]);
        (best as f32 * self.ds + (q - p).dot(t).clamp(-self.ds, self.ds), t.perp_dot(q - p), t)
    }
}

/// Кузов для столкновений — прямоугольник по модели вместе с бамперами: полдлины и полширины.
pub(crate) const HULL: Vec2 = Vec2::new(2.15, 0.86);
/// Насколько шершава ограда: какую долю силы удара она отбирает у движения вдоль.
const RUB: f32 = 0.4;

/// Что нажато: руль (плюс — влево), газ и тормоз, ручник.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Pedals {
    pub wheel: f32,
    pub gas: f32,
    pub hand: bool,
}

impl Pedals {
    /// Та же ось включает тормоз, пока машина едет в противоположную сторону.
    fn powered(mut self, car: &Car, pace: f32) -> Self {
        let forward = car.vel.dot(dir(car.yaw));
        if forward.abs() <= 0.4 || self.gas * forward >= 0. {
            self.gas = (self.gas * pace).clamp(-1.3, 1.3);
        }
        self
    }
}

impl Pedals {
    /// Ручник — рычаг: нажал — затянул, нажал ещё раз — отпустил. `hand` — затянут ли он сейчас.
    pub fn press(it: Intent, hand: bool) -> Self {
        let k = if it.digital && it.mv.x != 0. && it.mv.y != 0. { std::f32::consts::SQRT_2 } else { 1. };
        Pedals { wheel: (-it.mv.x * k).clamp(-1., 1.), gas: (it.mv.y * k).clamp(-1.3, 1.3), hand: hand ^ it.jump }
    }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub(crate) struct Car {
    /// Старшие биты задают шасси и кузов, остальные отвечают за внешний вид.
    pub kit: u16,
    pub pos: Vec2,
    pub yaw: f32,
    pub vel: Vec2,
    pub spin: f32,
    /// Руки на руле и сами колёса.
    pub wheel: f32,
    pub steer: f32,
    /// Путь по трассе от черты и сдвиг от осевой.
    d: f32,
    lane: f32,
    pub acc: Vec2,
    done: Option<f32>,
    /// Проезжает сквозь других.
    ghost: bool,
    // для бота: упёрся, сдаёт назад
    stuck: f32,
    back: f32,
    // для картинки и звука: угол заноса, срыв задних и передних, колёса крутятся быстрее дороги, удар
    beta: f32,
    pub slip: f32,
    pub skid: f32,
    pub burn: f32,
    pub hit: f32,
    pub pedals: Pedals,
    lean: Vec2,
    /// Только в ралли. Как глубоко вязнет колесо сейчас и сколько грязи осталось в протекторе.
    mud: [f32; 4],
    tread: [f32; 4],
    /// В ралли пробуксовка известна отдельно для передней и задней оси.
    rally_burn: Option<Vec2>,
}

/// Сила удара, если сближались со скоростью `into`. Отскакивают только от сильного, мелкие гаснут.
fn knock(into: f32, bounce: f32, give: f32) -> f32 {
    (into + (into - 1.).max(0.) * bounce).max(0.) / give
}

impl Car {
    fn new(road: &Track, kit: u16, d: f32, lane: f32) -> Car {
        let (pos, way) = road.pose(d, lane);
        Car { kit, pos, yaw: way.y.atan2_x(way.x), d, lane, ..default() }
    }

    fn off(&self) -> bool {
        self.lane.abs() > ROAD + 0.4
    }

    pub fn body(&self) -> CarBody {
        CarBody::of(self.kit)
    }

    /// Не на трассе, а где угодно.
    pub fn put(kit: u16, pos: Vec2, yaw: f32) -> Self {
        Car { kit, pos, yaw, ..default() }
    }

    pub fn reposition(&mut self, pos: Vec2, yaw: f32) {
        *self = Self::put(self.kit, pos, yaw);
    }

    /// Горят стоп-сигналы: тормоз или ручник. Назад — не горят.
    pub fn stop(&self) -> bool {
        self.pedals.hand || (self.pedals.gas < 0. && self.vel.dot(dir(self.yaw)) > 1.)
    }

    /// Крен и клевок кузова: подвеска занижена и зажата, иначе губа чертила бы по асфальту. В правила не возвращается,
    /// поэтому синусы тут обычные.
    pub fn rot(&self) -> Quat {
        let lean = self.lean * 0.45;
        Quat::from_rotation_z(self.yaw) * Quat::from_rotation_y(-lean.y) * Quat::from_rotation_x(lean.x)
    }

    /// Снимок без гоночного: в гараже трассы нет.
    pub fn save(&self, w: &mut W) {
        let u = self.pedals;
        for v in [self.pos.x, self.pos.y, self.yaw, self.vel.x, self.vel.y, self.spin, self.wheel, self.steer, self.acc.x, self.acc.y] {
            w.f32(v);
        }
        for v in [self.beta, self.slip, self.skid, self.burn, self.hit, self.lean.x, self.lean.y, u.wheel, u.gas] {
            w.f32(v);
        }
        w.bool(u.hand);
    }

    pub fn load(r: &mut R, kit: u16) -> Option<Self> {
        let two = |r: &mut R| Some(Vec2::new(r.f32()?, r.f32()?));
        // порядок полей — как в `save`
        Some(Car {
            kit,
            pos: two(r)?,
            yaw: r.f32()?,
            vel: two(r)?,
            spin: r.f32()?,
            wheel: r.f32()?,
            steer: r.f32()?,
            acc: two(r)?,
            beta: r.f32()?,
            slip: r.f32()?,
            skid: r.f32()?,
            burn: r.f32()?,
            hit: r.f32()?,
            lean: two(r)?,
            pedals: Pedals { wheel: r.f32()?, gas: r.f32()?, hand: r.bool()? },
            ..default()
        })
    }

    pub fn corners(&self) -> [Vec2; 4] {
        let (x, y) = (dir(self.yaw) * HULL.x, dir(self.yaw).perp() * HULL.y);
        [x + y, x - y, -x - y, y - x].map(|c| self.pos + c)
    }

    /// Скорость точки кузова `at` (от центра масс).
    pub fn flow(&self, at: Vec2) -> Vec2 {
        self.vel + at.perp() * self.spin
    }

    /// Толчок `j` в точку `at`: скорость и раскрутка сразу.
    fn push(&mut self, at: Vec2, j: Vec2) {
        let spec = self.handling();
        self.vel += j / spec.mass;
        self.spin += at.perp_dot(j) / spec.inertia;
    }

    // Встряску определяет изменение скорости, а не абсолютный импульс тяжёлого кузова.
    fn impact(&mut self, j: f32, threshold: f32) {
        let change = j / self.handling().mass;
        if change > threshold {
            self.hit = self.hit.max((change / 8.6).min(1.));
        }
    }

    fn walls(&mut self, road: &Track) -> f32 {
        // угол глубже — удара на него больше; вровень весь борт — удар в середину и не крутит
        let (mut over, mut n, mut at, mut sum) = (0f32, Vec2::ZERO, Vec2::ZERO, 0f32);
        for q in self.corners() {
            let (_, lane, way) = road.locate(q, self.d);
            let deep = lane.abs() - WALL;
            if deep > over {
                (over, n) = (deep, way.perp() * -sign(lane));
            }
            at += (q - self.pos) * deep.max(0.);
            sum += deep.max(0.);
        }
        if over <= 0. {
            return 0.;
        }
        self.scrape(at / sum, n, over)
    }

    /// Задел стену точкой `at` (от центра масс): она выталкивает по `n` на `over`.
    pub fn scrape(&mut self, at: Vec2, n: Vec2, over: f32) -> f32 {
        self.pos += n * over;
        let j = knock(-self.flow(at).dot(n), 0.25, self.handling().give(at, n));
        self.push(at, n * j);
        // трение не сильнее, чем прижало: вскользь ограда почти не держит
        let along = n.perp();
        let rub = (-self.flow(at).dot(along) / self.handling().give(at, along)).clamp(-RUB * j, RUB * j);
        self.push(at, along * rub);
        self.impact(j, 2.1);
        j
    }

    /// Где машина на трассе теперь.
    fn place(&mut self, road: &Track) {
        (self.d, self.lane, _) = road.locate(self.pos, self.d);
    }

    fn pilot(&self, road: &Track, i: usize, skill: f32, others: &[Car]) -> Pedals {
        let v = self.vel.length();
        if self.back > 0. {
            let (_, way) = road.pose(self.d + 6., 0.);
            return Pedals { wheel: -sign(wrap(way.y.atan2_x(way.x) - self.yaw)), gas: -1., hand: false };
        }
        // На медленном руле начинать поворот раньше, на слабых тормозах оставлять больше пути.
        let spec = self.handling();
        let look = 6. + v * (0.55 + 0.23 * (1. / spec.response - 1.));
        let k = road.curve(self.d + look + 5.);
        let mut lane = (k * 85.).clamp(-3.8, 3.8) * (0.4 + 0.6 * skill) + (i as f32 * 2.4 + self.d * 0.013).sin_x() * (1.6 - skill);
        // со старта, где все в одной точке, — веером по полосам
        let fan = ((i * 7 % 10) as f32 - 4.5) * 0.95;
        lane = mix(fan, lane, ((self.d - 25.) / 40.).clamp(0., 1.));
        if road.rally() {
            lane = rally::line(road, self.d + look, lane, skill);
        }
        // после разгона объезжают и прозрачных: к концу прозрачности кучка уже растянулась
        let avoid_at = if road.rally() { 70. } else { 200. };
        for o in others.iter().filter(|_| self.d > avoid_at) {
            let ahead = o.d - self.d;
            if ahead > 0. && ahead < 4. + v * 0.6 && (o.lane - self.lane).abs() < 2.1 && o.vel.length() < v + 1. {
                lane = (o.lane + if o.lane > 0. { -3.4 } else { 3.4 }).clamp(-5., 5.);
            }
        }
        let to = road.pose(self.d + look, lane).0 - self.pos;
        let err = wrap(to.y.atan2_x(to.x) - self.yaw);
        // не быстрее, чем пропустит любой из ближних поворотов
        let top = (0..13).map(|s| 2. + s as f32 * 4.).fold(34f32, |top, s| {
            let q = road.curve(self.d + s).abs();
            let (corner, brake) = if road.rally() {
                let grip = rally::surface(road, self.d + s, lane).grip();
                ((5.7 + skill * 3.4) * grip, 3.5)
            } else {
                ((6.6 + 4.6 * skill) * (spec.grip / 1.1), 5.2 * spec.brake)
            };
            top.min((corner / q.max(0.003) + 2. * brake * (s - 5.).max(0.)).sqrt())
        });
        let slide = self.beta.abs();
        let mut gas = if v < top - 0.6 { 1. } else if v > top + 1.2 { -1. } else { 0.25 };
        if slide > 0.42 {
            gas = f32::min(gas, 0.35);
        }
        Pedals { wheel: (err * 1.7 / spec.max_steer(v)).clamp(-1., 1.), gas, hand: skill > 0.6 && v > 11. && v < 20. && err.abs() > 0.5 && slide < 0.12 }
    }
}

/// Налезли ли кузова: где, куда выталкивать первую машину и насколько.
fn touch(a: &Car, b: &Car) -> Option<(Vec2, Vec2, f32)> {
    if (a.pos - b.pos).length_squared() > 4. * HULL.length_squared() {
        return None;
    }
    overlap(a.corners(), b.corners())
}

/// То же для любых прямоугольников с углами по кругу: в гараже машина бьётся ещё о стены и столбы. Расцепляем там, где ближе всего.
pub(crate) fn overlap(p: [Vec2; 4], q: [Vec2; 4]) -> Option<(Vec2, Vec2, f32)> {
    let mid = |s: &[Vec2; 4]| (s[0] + s[2]) * 0.5;
    let sides = |s: &[Vec2; 4]| [s[0] - s[3], s[0] - s[1]].map(|v| v / v.length());
    let gap = mid(&p) - mid(&q);
    let reach = |s: &[Vec2; 4], n: Vec2| s.iter().map(|v| v.dot(n)).fold(f32::MIN, f32::max);
    let (mut n, mut over) = (Vec2::ZERO, f32::MAX);
    for axis in [sides(&p), sides(&q)].into_iter().flatten() {
        // точно друг в друге — в стороны
        let axis = if gap.dot(axis) < 0. { -axis } else { axis };
        let deep = reach(&q, axis) + reach(&p, -axis);
        if deep <= 0. {
            return None;
        }
        if deep < over {
            (n, over) = (axis, deep);
        }
    }
    // удар — в углы, что сидят в чужом прямоугольнике: глубже угол — больше его доля
    let within = |s: &[Vec2; 4], v: Vec2| sides(s).into_iter().all(|a| (v - mid(s)).dot(a).abs() < reach(s, a) - mid(s).dot(a) + 0.01);
    let (far, near) = (reach(&q, n), -reach(&p, -n));
    let (mut at, mut sum) = (Vec2::ZERO, 0f32);
    for (v, deep) in p.into_iter().filter(|&v| within(&q, v)).map(|v| (v, far - v.dot(n))).chain(q.into_iter().filter(|&v| within(&p, v)).map(|v| (v, v.dot(n) - near))) {
        at += v * deep.max(0.);
        sum += deep.max(0.);
    }
    Some((if sum > 1e-5 { at / sum } else { (mid(&p) + mid(&q)) * 0.5 }, n, over))
}

/// Плавно развести сидящих друг в друге: без удара, скорости не меняются.
fn part(a: &mut Car, b: &mut Car, step: f32) {
    // от середины к середине: вдоль кузова задний тут же догонит. Точно друг в друге — в стороны
    let gap = a.pos - b.pos;
    let n = if gap.length() > 0.05 { gap / gap.length() } else { dir(a.yaw).perp() };
    a.pos += n * step * 0.5;
    b.pos -= n * step * 0.5;
}

pub(crate) fn crash(a: &mut Car, b: &mut Car) -> f32 {
    let Some((at, n, over)) = touch(a, b) else { return 0. };
    let (p, q) = (at - a.pos, at - b.pos);
    let (first, second) = (a.handling(), b.handling());
    let total = first.mass + second.mass;
    a.pos += n * over * (second.mass / total);
    b.pos -= n * over * (first.mass / total);
    let j = knock((b.flow(q) - a.flow(p)).dot(n), 0.2, first.give(p, n) + second.give(q, n));
    a.push(p, n * j);
    b.push(q, n * -j);
    a.impact(j, 1.43);
    b.impact(j, 1.43);
    j
}

#[derive(Resource, Clone)]
struct Race {
    road: &'static Track,
    rally: Option<rally::Spec>,
    laps: i32,
    cars: Vec<Car>,
    paints: Vec<u8>,
    /// Кто в ком сидел, когда кончилась прозрачность: не бьются, а расходятся.
    inside: Vec<u16>,
    /// Когда всё решилось.
    over: Option<f32>,
    end: End,
}

impl Race {
    fn new(kits: impl IntoIterator<Item = u16>, laps: i32, rally: Option<rally::Spec>) -> Race {
        let road = if rally.is_some() { rally::course() } else { track() };
        let cars: Vec<_> = kits.into_iter().map(|kit| Car { ghost: true, ..Car::new(road, kit, -6., 0.) }).collect();
        Race { road, rally, laps, inside: vec![0; cars.len()], cars, paints: vec![], over: None, end: default() }
    }

    fn rally(n: usize, laps: i32, spec: rally::Spec) -> Race {
        Race::new(std::iter::repeat_n(spec.body.with_seed(0), n), laps, Some(spec))
    }

    fn grid(game: Game, n: usize, rounds: i32, rng: &mut GameRng) -> Race {
        if game == Game::Rally {
            return rally::grid(n, rounds, rng);
        }
        // Кузов у всех один, а тюнинг разыгрываем для каждого гонщика отдельно.
        let kits: Vec<_> = (0..n).map(|_| CarBody::Zhiguli.with_seed(rng.int(0, 1 << 16) as u16)).collect();
        let mut race = Race::new(kits.iter().copied(), rounds * LAPS, None);
        race.paints = crate::zhiguli_car::deal(&kits, || rng.range(0., 1.));
        race
    }

    /// Такт `h` секунд, `t` — время в его конце. Возвращает самый сильный удар.
    fn tick(&mut self, t: f32, h: f32, limit: f32, pedals: impl Fn(usize, &Race) -> Pedals) -> f32 {
        let n = self.cars.len();
        let input: Vec<Pedals> = (0..n)
            .map(|i| match self.cars[i].done {
                Some(_) => {
                    let u = self.cars[i].pilot(self.road, i, 0.2, &self.cars);
                    Pedals { gas: if u.gas > 0. { u.gas * 0.45 } else { u.gas }, ..u }
                }
                None if t > limit => Pedals::default(),
                None => pedals(i, self),
            })
            .collect();
        let ghost = self.road.ghost();
        for (c, u) in self.cars.iter_mut().zip(input) {
            c.hit = (c.hit - h * 3.).max(0.);
            c.pedals = u;
            c.ghost = t < ghost;
            for _ in 0..2 {
                if let Some(spec) = &self.rally {
                    rally::drive(c, self.road, spec, u, h * 0.5);
                } else {
                    c.step(u, h * 0.5);
                }
            }
            c.back = (c.back - h).max(0.);
            c.stuck = if c.vel.length() < 1.2 && t < limit { c.stuck + h } else { 0. };
            if c.stuck > 1.1 {
                (c.back, c.stuck) = (0.9, 0.);
            }
        }
        let mut big = 0f32;
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = self.cars.split_at_mut(j);
                let (a, b) = (&mut a[i], &mut b[0]);
                if t < ghost || self.inside[i] >> j & 1 == 1 {
                    let sit = touch(a, b).is_some();
                    self.inside[i] = self.inside[i] & !(1 << j) | (sit as u16) << j;
                    if sit && t > ghost - PART_AT {
                        part(a, b, PART * h);
                    }
                } else {
                    big = big.max(crash(a, b));
                }
            }
        }
        for c in &mut self.cars {
            big = big.max(c.walls(self.road));
            let was = c.d;
            c.place(self.road);
            let finish = self.road.lap * self.laps as f32;
            if c.done.is_none() && c.d >= finish && t <= limit {
                c.done = Some(t - h * (c.d - finish) / (c.d - was).max(1e-6));
            }
        }
        big
    }

    /// Больше — выше: доехавшие по времени, остальные по пройденному пути.
    fn scores(&self) -> Vec<f32> {
        // Сохраняем миллисекунды фотофиниша в f32. У всех финишировавших
        // положительный результат, у остальных — расстояние до черты со знаком минус.
        let last = self.cars.iter().filter_map(|c| c.done).fold(0., f32::max);
        let finish = self.road.lap * self.laps as f32;
        self.cars.iter().map(|c| c.done.map_or((c.d - finish).min(0.), |t| last - t + 1.)).collect()
    }
}

pub fn plugin(app: &mut App) {
    view::plugin(app);
    for game in [G, Game::Rally] {
        app.add_systems(OnEnter(game), (setup, view::setup).chain())
            .add_systems(OnExit(game), crate::space::leave);
    }
    app.add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G).or_else(playing(Game::Rally))))
        .add_systems(Update, logic.in_set(GameSet::Logic).run_if(playing(G).or_else(playing(Game::Rally))))
        .add_systems(EachFrame, hitboxes.run_if(on_screen(G).or_else(on_screen(Game::Rally))));
}

/// Машина на экране. `Critter` — чтобы сеть знала, чья она: чужие не предсказываются, над машиной висят подлянки.
fn setup(mut commands: Commands, roster: Res<Roster>, mstate: Res<MatchState>, mut rng: ResMut<GameRng>, mut hud: ResMut<HudLine>) {
    let race = Race::grid(mstate.current(), roster.len(), mstate.repeats.max(1) as i32, &mut rng);
    for i in roster.ids() {
        let p = &roster.players[i];
        let critter = Critter { player: i, anim: Anim::Idle, facing_left: false, carry_prop: false, t: 0., last_anim: Anim::Idle, shove: None, character: p.character, hat: p.hat };
        commands.spawn((critter, stand(&race.cars[i]), Visibility::default(), DespawnOnExit(race.road.game)));
    }
    commands.insert_resource(race);
    hud.0.clear();
}

/// Место и наклон машины в мире.
fn stand(c: &Car) -> Transform {
    Transform::from_translation((c.pos * U).extend(0.)).with_rotation(c.rot())
}

/// Отладка: кузова, какими они сталкиваются, — там, где они в правилах, а не на экране.
fn hitboxes(mut wires: Wires, race: Res<Race>) {
    let edges = race.cars.iter().flat_map(|c| {
        let roof = c.body().roof();
        let q = c.corners().map(|v| v * U);
        (0..4).flat_map(move |i| {
            let [low, top] = [0.5, (roof - crate::zhiguli_tune::DROP) * U].map(|z| [q[i].extend(z), q[(i + 1) % 4].extend(z)]);
            [low, top, [low[0], top[0]]]
        })
    });
    wires.lines(edges, DespawnOnExit(race.road.game));
}

fn bots(roster: Res<Roster>, skill: Res<BotSkill>, race: Res<Race>, mut intents: ResMut<Intents>) {
    for i in roster.ids().filter(|&i| roster.players[i].is_bot) {
        let u = race.cars[i].pilot(race.road, i, skill.get(i), &race.cars);
        intents.set(i, Intent { mv: Vec2::new(-u.wheel, u.gas), jump: u.hand != race.cars[i].pedals.hand, ..default() });
    }
}

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    intents: Res<Intents>,
    effects: Res<Effects>,
    mut race: ResMut<Race>,
    mut q: Query<(&Critter, &mut Transform)>,
    mut sfx: MessageWriter<Sfx>,
    mut out: MessageWriter<RoundOver>,
) {
    if race.end.due(&clock) {
        out.write(RoundOver::from_scores(&race.scores()));
    }
    let dt = time.delta_secs().min(0.1);
    let n = (dt * 60.).round().max(1.);
    let wet = |car: &Car| car.mud.iter().any(|&depth| depth > 0.55);
    let was: Vec<_> = race.cars.iter().map(|c| (c.d, c.done, c.hit, wet(c))).collect();
    for k in 0..n as i32 {
        let t = clock.elapsed - dt + dt * (k + 1) as f32 / n;
        race.tick(t, dt / n, clock.limit, |i, race| {
            // нажатие — одно на кадр, сколько бы тактов в нём ни было
            let it = intents.get(i);
            Pedals::press(Intent { jump: it.jump && k == 0, ..it }, race.cars[i].pedals.hand).powered(&race.cars[i], effects.of(i).pace())
        });
    }
    for (i, (c, (d, done, hit, soaked))) in race.cars.iter().zip(was).enumerate() {
        if !soaked && wet(c) && c.vel.length() > 3. && i == roster.me().unwrap_or(0) {
            sfx.write(Sfx::Splash);
        }
        let lap = |d: f32| (d.max(0.) / race.road.lap) as i32;
        if c.done.is_some() && done.is_none() {
            sfx.write(Sfx::Win);
        } else if c.done.is_none() && lap(c.d) > lap(d) {
            sfx.write(Sfx::Coin);
        }
        if c.hit > hit + 0.1 {
            sfx.write(Sfx::Thud);
        }
    }
    for (c, mut tf) in &mut q {
        if let Some(car) = race.cars.get(c.player) {
            *tf = stand(car);
        }
    }
    // ботов, когда люди доехали, не ждём
    let alone = roster.players.iter().all(|p| p.is_bot);
    let home = roster.ids().all(|i| race.cars[i].done.is_some() || (roster.players[i].is_bot && !alone));
    if home || clock.time_up() {
        race.over.get_or_insert(clock.elapsed);
    }
    if race.over.is_some_and(|t| clock.elapsed > t + SHOW) {
        race.end.mark(&clock);
    }
}

pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Race>();
    view::sim_types(r);
}

#[cfg(test)]
mod tests {
    use super::*;
    const H: f32 = 1. / 60.;

    fn race(kits: &[u16], rounds: i32, skill: impl Fn(usize) -> f32) -> (Race, f32) {
        let (mut r, mut worst) = (Race::new(kits.iter().copied(), rounds * LAPS, None), 0f32);
        let limit = G.info().limit * rounds as f32;
        for k in 1..=limit as i32 * 60 {
            let big = r.tick(k as f32 * H, H, limit, |i, r| r.cars[i].pilot(r.road, i, skill(i), &r.cars));
            worst = worst.max(big);
            for c in &r.cars {
                assert!(c.pos.is_finite() && c.lane.abs() < WALL + 0.3, "{k}: вылетел, {}", c.lane);
            }
        }
        (r, worst)
    }

    #[test]
    fn track_is_closed_and_smooth() {
        let t = track();
        assert!((t.lap - 425.).abs() < 5., "круг {}", t.lap);
        assert!(t.pose(0., 3.).0.distance(t.pose(t.lap, 3.).0) < 0.01);
        assert!(t.k.iter().all(|k| k.abs() < 1. / 20.));
        for d in 0..400 {
            let (q, _) = t.pose(d as f32, 4.);
            let (e, lane, _) = t.locate(q, d as f32 + 3.);
            assert!((e - d as f32).abs() < 1.2 && (lane - 4.).abs() < 0.3, "{d}: {e} {lane}");
        }
    }

    /// Боты любой силы доезжают до лимита, сильные быстрее слабых, никто не застрял.
    #[test]
    fn bots_finish_in_time() {
        for (n, rounds) in [(2, 2), (5, 2), (10, 2), (10, 1), (10, 5)] {
            let (r, _) = race(&vec![0; n], rounds, |i| 0.1 + 0.9 * i as f32 / (n - 1) as f32);
            let t: Vec<f32> = r.cars.iter().map(|c| c.done.unwrap_or(999.)).collect();
            println!("{n}: {t:?}");
            assert!(t.iter().all(|&t| (35. ..72.).contains(&(t / rounds as f32))), "{n}: {t:?}");
            assert!(t[n - 1] < t[0], "{n}: {t:?}");
        }
    }

    #[test]
    fn city_grid_only_uses_zhiguli_with_individual_tuning() {
        use rand::{SeedableRng, rngs::StdRng};

        let mut host = GameRng(StdRng::seed_from_u64(2026));
        let mut client = host.clone();
        let mut varied = false;
        for n in (2..=crate::net::proto::MAX_PLAYERS).cycle().take(60) {
            let race = Race::grid(Game::Zhiguli, n, 2, &mut host);
            let other = Race::grid(Game::Zhiguli, n, 2, &mut client);
            assert!(race.rally.is_none());
            assert_eq!(race.laps, 2 * LAPS);
            assert_eq!(race.cars.len(), n);
            assert!(race.cars.iter().all(|car| car.body() == CarBody::Zhiguli));
            varied |= race.cars.iter().any(|car| car.kit != race.cars[0].kit);
            assert_eq!(race.cars, other.cars);
            assert_eq!(race.paints, other.paints);
        }
        assert!(varied);
    }

    #[test]
    fn mixed_grid_finishes_with_every_chassis() {
        for seed in [0u16, 25, 137, 709] {
            let mut kits: Vec<_> = (0..10).map(|i| (seed + i).wrapping_mul(40503)).collect();
            CarBody::distribute(&mut kits);
            let (r, _) = race(&kits, 1, |i| 0.1 + 0.1 * i as f32);
            for (car, kit) in r.cars.iter().zip(kits) {
                assert_eq!(car.body(), CarBody::of(kit));
                assert!(car.done.is_some(), "{seed}: {:?} проехала {:.1} м", car.body(), car.d);
            }
        }
    }

    /// Прозрачные не толкаются, а когда прозрачность кончается, сидящих друг в друге не раскидывает.
    #[test]
    fn ghosts_pass_through_and_leave_softly() {
        let mut r = Race::new([0, 0], 4, None);
        for k in 1..30 * 60 {
            let v: Vec<f32> = r.cars.iter().map(|c| c.vel.length()).collect();
            // едут одинаково, значит, сами из друг друга не выедут
            r.tick(k as f32 * H, H, 150., |_, r| r.cars[0].pilot(r.road, 0, 0.7, &[]));
            assert!(r.cars.iter().zip(v).all(|(c, v)| (c.vel.length() - v).abs() < 1.), "{k}");
            if k == (GHOST - PART_AT) as i32 * 60 - 1 {
                assert!(r.cars[0].pos.distance(r.cars[1].pos) < 0.01 && r.cars[0].ghost);
            }
        }
        let gap = r.cars[0].pos.distance(r.cars[1].pos);
        assert!(r.cars.iter().all(|c| !c.ghost) && gap > 1.2, "между машинами {gap}");
    }

    /// Прозрачных не бывает после `GHOST`, и к этому времени почти все уже разошлись, даже равные боты одной кучкой.
    #[test]
    fn pack_parts_before_going_solid() {
        for (n, spread) in [(5, 1.), (10, 1.), (10, 0.), (8, 0.2)] {
            let mut r = Race::new(std::iter::repeat_n(0, n), 4, None);
            let (mut last, mut jolt) = (0., 0f32);
            for k in 1..=40 * 60 {
                let t = k as f32 * H;
                let big = r.tick(t, H, 150., |i, r| r.cars[i].pilot(r.road, i, 0.5 + spread * (i as f32 / n as f32 - 0.5), &r.cars));
                assert!(r.cars.iter().all(|c| c.ghost == (t < GHOST)));
                if (GHOST - 5. ..GHOST + 1.).contains(&t) {
                    jolt = jolt.max(big);
                }
                if t >= GHOST && r.inside.iter().any(|&b| b != 0) {
                    last = t;
                }
            }
            println!("{n} {spread}: сидели друг в друге до {last:.1} с, удар {jolt:.0}");
            assert!(last < GHOST + 2., "{n}: {last}");
        }
    }

    #[test]
    fn rear_drive_and_handbrake() {
        let drive = |secs: f32, c: &mut Car, u: Pedals| {
            for _ in 0..(secs * 120.) as i32 {
                c.step(u, 1. / 120.);
            }
        };
        let gas = Pedals { gas: 1., ..default() };
        let mut c = Car::new(track(), 0, 0., 0.);
        let yaw = c.yaw;
        drive(3., &mut c, gas);
        let v = c.vel.length();
        assert!(v > 14. && v < 26. && (c.yaw - yaw).abs() < 0.01, "разгон {v}");
        // газ в повороте: зад сносит немного, машину не разворачивает
        let mut turn = c.clone();
        drive(1., &mut turn, Pedals { wheel: 1., ..gas });
        assert!(turn.yaw > yaw + 0.2 && turn.beta.abs() < 0.2, "занос {}", turn.beta);
        // руль до упора на ходу: круто, но без разворота
        let mut bend = Car::new(track(), 0, 0., 0.);
        bend.vel = dir(bend.yaw) * 18.;
        drive(2., &mut bend, Pedals { wheel: 1., gas: 0.35, hand: false });
        assert!((1.2..1.7).contains(&wrap(bend.yaw - yaw)) && bend.beta.abs() < 0.3, "поворот {} занос {}", bend.yaw - yaw, bend.beta);
        // ручник: боком
        drive(0.6, &mut c, Pedals { wheel: 1., hand: true, ..default() });
        assert!(c.beta.abs() > 0.25 && c.beta.abs() < 1.2, "ручник {}", c.beta);
    }

    /// Удар честный: импульс цел, энергии не прибавилось, номера машин ничего не решают, кузова разошлись.
    #[test]
    fn crash_is_fair() {
        let momentum = |a: &Car, b: &Car| a.vel * a.handling().mass + b.vel * b.handling().mass;
        let energy = |a: &Car, b: &Car| [a, b].iter().map(|c| {
            let spec = c.handling();
            spec.mass * c.vel.length_squared() + spec.inertia * c.spin * c.spin
        }).sum::<f32>();
        let mut hits = 0;
        for i in 0..4000 {
            let r = |k: i32| ((i * 7 + k) as f32 * 12.98).sin_x() * 43758.5 % 1.;
            let car = |k: i32, pos: Vec2| Car {
                kit: CarBody::ALL[(i >> (2 * k)) as usize % 4].with_seed(0),
                pos, yaw: r(k) * PI, vel: Vec2::new(r(k + 1), r(k + 2)) * 12., spin: r(k + 3) * 3., ..default()
            };
            let (a, b) = (car(0, Vec2::ZERO), car(1, Vec2::new(r(5), r(6)) * 4.));
            let Some((_, n, over)) = touch(&a, &b) else { continue };
            let ((mut c, mut d), (mut e, mut f)) = ((a.clone(), b.clone()), (a.clone(), b.clone()));
            let j = crash(&mut c, &mut d);
            crash(&mut f, &mut e);
            hits += (j > 0.) as i32;
            assert!(momentum(&c, &d).distance(momentum(&a, &b)) < 0.02, "{i}: импульс");
            assert!(energy(&c, &d) <= energy(&a, &b) * 1.0001, "{i}: энергия {} -> {}", energy(&a, &b), energy(&c, &d));
            assert!(c.vel.distance(e.vel) < 0.01 && (d.spin - f.spin).abs() < 0.01, "{i}: {} {}", c.vel, e.vel);
            assert!(touch(&c, &d).is_none_or(|t| t.2 < 0.001), "{i}: сидят, было {over} вдоль {n}");
        }
        assert!(hits > 500, "{hits}");
    }

    /// Вскользь ограда почти не держит, в лоб — останавливает; кузов за неё не заходит.
    #[test]
    fn wall_scrapes_but_does_not_grab() {
        let run = |deg: f32| {
            let a = deg.to_radians();
            let lane = WALL - HULL.x * a.sin_x() - HULL.y * a.cos_x() - 0.05;
            let (pos, way) = track().pose(-28., lane);
            let mut c = Car { pos, d: -28., lane, yaw: wrap(way.y.atan2_x(way.x) + a), vel: way.rotate(dir(a)) * 25., ..default() };
            for _ in 0..60 {
                c.pos += c.vel * H;
                c.yaw = wrap(c.yaw + c.spin * H);
                c.walls(track());
                c.place(track());
                assert!(c.corners().iter().all(|&q| track().locate(q, c.d).1.abs() < WALL + 0.02), "{deg}°: угол за оградой");
            }
            c.vel.dot(way)
        };
        let v = [5., 20., 45., 90.].map(run);
        println!("после ограды: {v:?}");
        assert!(v[0] > 22. && v[1] > 14. && v[2] < 16. && v[3].abs() < 1., "{v:?}");
    }

    #[test]
    fn shop_items_change_thrust_but_not_brakes_or_steering() {
        let car = Car { vel: Vec2::X * 5., yaw: 0., ..default() };
        for pace in [0.7, 1.25] {
            let pedal = Pedals { gas: 1., wheel: 0.5, hand: false };
            assert_eq!(pedal.powered(&car, pace), Pedals { gas: pace, ..pedal });
            let braking = Pedals { gas: -1., ..pedal };
            assert_eq!(braking.powered(&car, pace), braking);
        }
    }

    #[test]
    fn keyboard_diagonal_is_full_gas_and_full_wheel() {
        let u = Pedals::press(Intent { mv: Vec2::new(-1., 1.).normalize(), digital: true, ..default() }, false);
        assert!(u.wheel > 0.99 && u.gas > 0.99);
        let u = Pedals::press(Intent { mv: Vec2::new(0.3, 1.), ..default() }, false);
        assert_eq!((u.wheel, u.gas), (-0.3, 1.));
        for x in [0.47, 0.49, 0.5] {
            let u = Pedals::press(Intent { mv: Vec2::new(x, 0.5), ..default() }, false);
            assert_eq!((u.wheel, u.gas), (-x, 0.5));
        }
    }
}
