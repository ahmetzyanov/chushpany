//! Фургон «Не глуши»: тяжёлый ход, четыре двери со своей физикой, колёса, мотор и здоровье. Метры, секунды, килограммы.
//! Оси машины: x — вперёд, y — влево. Кто за что держится и кто где стоит — в `neglushi.rs`, здесь только железо.
use crate::car_entry::{Knock, LATCH, Leaf};
use super::road::{Ground, Road, Solid, Spot, What};
use super::*;

const MASS: f32 = 2180.;
const INERTIA: f32 = 4260.;
const G9: f32 = 9.81;
/// Полдлины и полширины кузова, полбазы и полколеи, пол и порог.
pub(super) const HULL: Vec2 = Vec2::new(2.15, 0.86);
pub(super) const AXLE: Vec2 = Vec2::new(1.21, 0.7);
pub(super) const FLOOR: f32 = 0.61;
pub(super) const TAIL: f32 = -2.03;
pub(super) const RIM: f32 = 0.315;

// Ход — крутить здесь.
/// Ватт на килограмм и потолок тяги: до сорока за семь секунд.
const POWER: f32 = 15.;
const PULL: f32 = 2.;
/// Воздух: по асфальту выходит 90 км/ч.
const AIR: f32 = 0.0008;
const BRAKE: f32 = 3.2;
const HEIGHT: f32 = 0.95;
/// На спущенной шине — не быстрее 30 км/ч, на голом диске — 15: иначе от бури не уползти.
const FLAT_V: f32 = 8.;
const RIM_V: f32 = 4.1;
/// Сильнее этого спущенное колесо не тормозит, м/с²: с тремя и лопнувшим передним на 90 км/ч фургон уже не поймать.
const LIMP: f32 = 2.;
/// Сколько метров шина живёт спущенной.
pub(super) const SHRED: f32 = 500.;
/// Один толкающий, м/с²; от скольки метров в секунду мотор схватывает.
const SHOVE: f32 = 0.42;
pub(super) const CATCH: f32 = 6. / 3.6;

// Мотор.
/// Стоя до пара — минута, ещё через четверть глохнет.
pub(super) const STEAM: f32 = 60.;
pub(super) const STALL: f32 = 75.;
const LOCK: f32 = 30.;

// Двери.
/// Масса полотна и того, кто на нём висит.
const PANEL: f32 = 26.;
const HANGER: f32 = 34.;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) enum Tyre {
    #[default]
    Whole,
    Flat,
    Rim,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Wheel {
    pub tyre: Option<Tyre>,
    /// На какой высоте дорога под колесом, м: бугор поднимает, яма роняет. И сколько ещё не стучать снова.
    pub rise: f32,
    hole: bool,
    quiet: f32,
    /// Сколько проехал спущенным.
    pub ran: f32,
    /// Затянуты ли гайки: 1 — да, 0 — колесо снимается рукой.
    pub nuts: f32,
    /// Сколько повернулся, рад, и как глубоко увяз, 0..1.
    pub roll: f32,
    pub sink: f32,
    /// Крутится быстрее дороги.
    pub spin: f32,
}

/// Какая дверь где: петля, длина, ход до упора; высота ручки. Водительская, пассажирская, левая и правая задние створки.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub hinge: Vec2,
    pub long: f32,
    pub far: f32,
    /// 1 — левая, −1 — правая.
    pub side: f32,
    pub rear: bool,
}

pub(super) const FRAMES: [Frame; 4] = [
    Frame { hinge: Vec2::new(1.29, 0.808), long: 1.02, far: 1.25, side: 1., rear: false },
    Frame { hinge: Vec2::new(1.29, -0.808), long: 1.02, far: 1.25, side: -1., rear: false },
    Frame { hinge: Vec2::new(TAIL, 0.69), long: 0.69, far: 2.75, side: 1., rear: true },
    Frame { hinge: Vec2::new(TAIL, -0.69), long: 0.69, far: 2.75, side: -1., rear: true },
];

impl Frame {
    /// Куда от петли смотрит полотно, открытое на `a`.
    pub fn along(&self, a: f32) -> Vec2 {
        let (s, c) = (a.sin_x(), a.cos_x());
        if self.rear { Vec2::new(-s, -c * self.side) } else { Vec2::new(-c, s * self.side) }
    }
    /// Куда едет кромка, когда дверь открывается.
    pub fn swing(&self, a: f32) -> Vec2 {
        let (s, c) = (a.sin_x(), a.cos_x());
        if self.rear { Vec2::new(-c, s * self.side) } else { Vec2::new(s, c * self.side) }
    }
    /// Точка полотна на доле `k` от петли, на `out` метров наружу от него.
    pub fn at(&self, a: f32, k: f32, out: f32) -> Vec2 {
        self.hinge + self.along(a) * self.long * k + self.swing(a) * out
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Door {
    pub angle: f32,
    pub vel: f32,
    pub latched: bool,
    /// Прочность петель и какой она была новой: у каждой двери свой запас.
    pub hinge: f32,
    pub on: bool,
    /// Недавно задела столб: один столб бьёт один раз.
    pub hurt: f32,
    /// Толкнули щелчком: сколько ещё идёт сама, с; плюс — открывается, минус — закрывается.
    pub push: f32,
    /// На ней висит запаска: распахивается не до конца, иначе колесо упрётся в борт.
    pub spare: bool,
}

impl Door {
    pub fn new(hinge: f32) -> Self {
        Door { angle: 0., vel: 0., latched: true, hinge, on: true, hurt: 0., push: 0., spare: false }
    }
    pub fn leaf(&self) -> Leaf {
        Leaf { angle: self.angle, vel: self.vel, latched: self.latched, push: self.push }
    }
    pub fn set(&mut self, l: Leaf) {
        (self.angle, self.vel, self.latched, self.push) = (l.angle, l.vel, l.latched, l.push);
    }
    /// Можно ли пройти.
    pub fn open(&self) -> bool {
        !self.on || self.angle > 0.62
    }
    pub fn sags(&self) -> bool {
        self.on && self.hinge < 30.
    }
    /// Гремит: закрыта, да не защёлкнута.
    pub fn rattles(&self) -> bool {
        self.on && !self.latched && self.angle < 0.12
    }
}

/// Что тянет дверь: рука (желаемая скорость кромки, рад/с) и сколько на ней висит.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Tug {
    pub hand: Option<f32>,
    pub hang: u8,
}

/// Что случилось с железом за такт: игра добавит звук, осколки и последствия.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Clank {
    /// Щёлкнул замок; дверь хлопнула (насколько сильно); задела столб; сорвалась с петель.
    Unlatch(u8),
    Slam(u8, f32),
    Clip(u8),
    Torn(u8),
    /// Кузов ударился: сила 0..1 и куда.
    Bump(f32, Vec2),
    /// Колесо влетело в яму; наехало на бугор — и насколько сильно.
    Pit(u8, f32),
    Knock(u8, f32),
    Pop(u8),
    Shred(u8),
    WheelOff(u8),
    Stall,
    Steam,
    /// Мотор схватил. Впервые за смену — ещё и титр.
    Start(bool),
    /// Втягивающее щёлкнуло, стартер уже не крутит.
    Click,
    /// Заглушили ключом, без потери здоровья.
    Off,
    Dry,
    /// Дёрнули ручник.
    Hand,
    HoodUp,
    /// Залепило стекло.
    Mud,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) struct Jack {
    pub wheel: u8,
    /// Насколько поднято, 0..1.
    pub lift: f32,
    /// Докачали до упора: сам держит, только понемногу оседает.
    pub set: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Van {
    pub pos: Vec2,
    pub yaw: f32,
    pub vel: Vec2,
    pub spin: f32,
    /// Руки на руле и сами колёса.
    pub wheel: f32,
    pub steer: f32,
    /// Ускорение в осях машины: по нему кренится кузов и летает груз.
    pub acc: Vec2,
    /// Крен и клевок, рад, и их скорость.
    pub lean: Vec2,
    pub sway: Vec2,
    pub gas: f32,
    /// Тормозит: горят стоп-сигналы.
    pub brake: bool,
    /// Затянут ручник: задние колёса стоят, кто бы ни сидел за рулём.
    pub hand: bool,
    pub wheels: [Wheel; 4],
    pub doors: [Door; 4],
    pub health: f32,
    pub on: bool,
    /// Секунд простоя: до `STEAM` и до `STALL`.
    pub heat: f32,
    /// Перегрелся: столько ещё не заведётся.
    pub lock: f32,
    /// Штатный стартер уже отработал единственный пуск за смену.
    pub dead: bool,
    /// Ещё один пуск от установленного аккумулятора.
    pub battery: bool,
    /// Механик во дворе и провода от донора. Обе помощи снимаются при запуске или отъезде.
    pub external: bool,
    /// Номер подключённого комплекта в инвентаре. Достал его снова — снял с клемм.
    pub wired: Option<u16>,
    /// На сколько секунд вспыхнула лампа после щелчка ключом.
    pub flash: f32,
    /// Доля бака.
    pub fuel: f32,
    /// Капот: угол и защёлкнут ли.
    pub hood: f32,
    pub shut: bool,
    /// Грязь 0..1: левая и правая фара, лобовое.
    pub lamps: [f32; 2],
    pub glass: f32,
    pub glove: f32,
    pub key: f32,
    pub jack: Option<Jack>,
    pub spot: Spot,
    /// Последний удар, гаснет.
    pub hit: f32,
    /// Рессоры: насколько кузов приподнят над обычным, м, и его скорость вверх.
    pub bob: Vec2,
    /// Насколько сейчас подбросило, м/с² — общее для всех, по нему и плещет бензин.
    pub jolt: f32,
    pub storm: bool,
    /// Высота земли под машиной и её уклон в осях машины: вперёд и влево, метров на метр.
    pub lift: f32,
    pub slope: Vec2,
}

/// Уклон, на котором машина ещё стоит сама и держит домкрат.
pub(super) const LEVEL: f32 = 0.025;

pub(super) fn turn(p: Vec2, yaw: f32) -> Vec2 {
    dir(yaw).rotate(p)
}

/// Как машина лежит на земле в этом месте: средняя высота под колёсами и уклон в её осях.
pub(super) fn lie(road: &Road, pos: Vec2, yaw: f32) -> (f32, Vec2) {
    let z: [f32; 4] = std::array::from_fn(|i| road.up(pos + turn(Van::hub(i), yaw)));
    let slope = Vec2::new(z[0] + z[1] - z[2] - z[3], z[0] + z[2] - z[1] - z[3]) / (4. * AXLE);
    (z.iter().sum::<f32>() * 0.25, slope.clamp_length_max(0.6))
}
pub(super) fn axes(yaw: f32, slope: Vec2) -> Mat3 {
    let n = dir(yaw);
    let x = n.extend(slope.x).normalize();
    let z = x.cross(n.perp().extend(slope.y)).normalize();
    Mat3::from_cols(x, z.cross(x), z)
}

/// Боковая сила шины: пик на ~12°, дальше срыв.
fn tyre(x: f32) -> f32 {
    (1.45 * (8.5 * x).atan2_x(1.)).sin_x()
}

fn sign(x: f32) -> f32 {
    if x == 0. { 0. } else { x.signum() }
}

fn to(x: &mut f32, goal: f32, step: f32) {
    *x += (goal - *x).clamp(-step, step);
}

impl Van {
    pub fn new(road: &Road, d: f32, hinges: [f32; 4]) -> Van {
        let (pos, way) = road.pose(0, d, 0.);
        let mut van = Van {
            lift: 0.,
            slope: Vec2::ZERO,
            pos,
            yaw: way.y.atan2_x(way.x),
            vel: Vec2::ZERO,
            spin: 0.,
            wheel: 0.,
            steer: 0.,
            acc: Vec2::ZERO,
            lean: Vec2::ZERO,
            sway: Vec2::ZERO,
            gas: 0.,
            brake: false,
            hand: false,
            wheels: [Wheel { tyre: Some(Tyre::Whole), rise: 0., hole: false, quiet: 0., ran: 0., nuts: 1., roll: 0., sink: 0., spin: 0. }; 4],
            doors: hinges.map(Door::new),
            health: 100.,
            on: false,
            heat: 0.,
            lock: 0.,
            dead: false,
            battery: false,
            external: false,
            wired: None,
            flash: 0.,
            fuel: 1.,
            hood: 0.,
            shut: true,
            lamps: [0.; 2],
            glass: 0.,
            glove: 0.,
            key: 0.,
            jack: None,
            spot: road.find(pos),
            hit: 0.,
            bob: Vec2::ZERO,
            jolt: 0.,
            storm: false,
        };
        van.settle(road);
        van
    }

    /// Встать на землю всеми колёсами: средняя высота и уклон.
    pub fn settle(&mut self, road: &Road) {
        (self.lift, self.slope) = lie(road, self.pos, self.yaw);
    }

    /// Оси машины в мире: вперёд, влево и вверх — с уклоном дороги, но без крена на рессорах.
    pub fn axes(&self) -> Mat3 {
        axes(self.yaw, self.slope)
    }
    /// Точка из осей машины (вверх — от земли под ней) в мир с высотой и обратно.
    pub fn out(&self, p: Vec3) -> Vec3 {
        self.pos.extend(self.lift) + self.axes() * p
    }
    pub fn inside(&self, q: Vec3) -> Vec3 {
        self.axes().transpose() * (q - self.pos.extend(self.lift))
    }

    /// Из осей машины в мир и обратно.
    pub fn world(&self, p: Vec2) -> Vec2 {
        self.pos + turn(p, self.yaw)
    }
    pub fn local(&self, q: Vec2) -> Vec2 {
        let (d, n) = (q - self.pos, dir(self.yaw));
        Vec2::new(d.dot(n), n.perp_dot(d))
    }
    /// Скорость точки кузова, заданной в его осях.
    pub fn flow(&self, p: Vec2) -> Vec2 {
        self.vel + turn(p, self.yaw).perp() * self.spin
    }
    pub fn speed(&self) -> f32 {
        self.vel.length()
    }
    pub fn corners(&self) -> [Vec2; 4] {
        [HULL, Vec2::new(HULL.x, -HULL.y), -HULL, Vec2::new(-HULL.x, HULL.y)].map(|p| self.world(p))
    }
    /// Где стоит колесо, в осях машины: левое и правое переднее, левое и правое заднее.
    pub fn hub(i: usize) -> Vec2 {
        AXLE * Vec2::new(if i < 2 { 1. } else { -1. }, if i % 2 == 0 { 1. } else { -1. })
    }
    /// Насколько осел борт: спущенное колесо, увязло, домкрат. Метры вверх на каждом колесе.
    pub fn ride(&self, i: usize) -> f32 {
        let w = &self.wheels[i];
        let low = match w.tyre {
            Some(Tyre::Whole) => 0.,
            // спущенная шина шлёпает: угол кузова ходит вместе с её оборотами
            Some(Tyre::Flat) => -0.07 + 0.014 * (w.roll * 2.).cos_x(),
            Some(Tyre::Rim) => -0.1,
            None => -0.2,
        };
        let up = self.jack.filter(|j| j.wheel as usize == i).map_or(0., |j| j.lift);
        low * (1. - up) + 0.09 * up - 0.13 * w.sink
    }
    /// Высота дороги под машиной в среднем, м.
    fn rise(&self) -> f32 {
        self.wheels.iter().map(|w| w.rise).sum::<f32>() * 0.25
    }
    /// Все колёса на месте и на земле.
    pub fn whole(&self) -> bool {
        self.wheels.iter().all(|w| w.tyre.is_some()) && self.jack.is_none_or(|j| j.lift < 0.05)
    }
    /// Что не так — лампы на приборке: колесо, перегрев, бензин, аккумулятор, капот, двери. По ним же листают пособие.
    /// Последняя — ручник: это не беда, она не пищит.
    pub fn alarms(&self) -> [bool; 7] {
        let wheel = self.wheels.iter().any(|w| w.tyre != Some(Tyre::Whole) || w.nuts < 0.35);
        let door = self.doors.iter().any(|d| !d.on || !d.latched && self.speed() > 2.);
        let flat = self.flash > 0. || !self.on && !self.powered();
        [wheel, self.heat > STEAM * 0.6 || self.lock > 0., self.fuel < 0.15, flat, !self.shut, door, self.hand]
    }
    /// Скольких бед сейчас хватает: больше двух разом генератор не добавляет.
    pub fn woes(&self) -> usize {
        let flat = self.wheels.iter().any(|w| w.tyre != Some(Tyre::Whole));
        [flat, !self.shut, self.glass > 0.45, self.lamps[0].max(self.lamps[1]) > 0.55, self.heat > STEAM * 0.7, self.fuel < 0.12, !self.on].into_iter().filter(|&x| x).count()
    }

    fn give(at: Vec2, n: Vec2) -> f32 {
        let arm = at.perp_dot(n);
        1. / MASS + arm * arm / INERTIA
    }
    pub fn push(&mut self, at: Vec2, j: Vec2) {
        self.vel += j / MASS;
        self.spin += at.perp_dot(j) / INERTIA;
    }

    /// Такт кузова. `u` — руль (плюс — влево) и газ, `shove` — сколько толкают и куда, `pads` — что подложено под колёса.
    pub fn drive(&mut self, road: &Road, u: Vec2, shove: Vec2, pads: [bool; 4], h: f32, out: &mut Vec<Clank>) {
        let nose = dir(self.yaw);
        let (f, l) = (self.vel.dot(nose), nose.perp_dot(self.vel));
        let v = self.vel.length();
        let was = self.rise();
        // руль тяжёлый: стоя почти не крутится, на ходу колёса догоняют руки с задержкой
        let ease = 0.22 + 0.78 * (v / 3.5).min(1.);
        to(&mut self.wheel, u.x.clamp(-1., 1.), 2.1 * ease * h);
        // чем быстрее, тем меньше вывернешь, но на ста метрах прямой перекрутить и сорваться в занос можно
        let most = (0.05 + 20. / (v * v).max(1.)).min(0.52);
        let lag = 1. - (-5.5 * ease * h).exp_x();
        // спущенное переднее уводит руль к себе, заднее — вполовину слабее
        let sick = |i: usize| if self.wheels[i].tyre == Some(Tyre::Whole) { 0. } else if i < 2 { 1. } else { 0.5 };
        let pull = (sick(0) + sick(2) - sick(1) - sick(3)) * 0.035 * (self.speed() / 2.).min(1.) * (10. / v.max(1.)).min(1.);
        self.steer += (self.wheel * most + pull - self.steer) * lag;

        let running = self.on && self.whole();
        self.gas = u.y;
        let braking = u.y * sign(f) < 0. && f.abs() > 0.35;
        self.brake = braking || self.hand;
        let thrust = if !running || braking || self.hand {
            0.
        } else if u.y < 0. {
            u.y * (2. / f.abs().max(1.)).min(1.1)
        } else {
            u.y * (POWER / f.abs().max(1.)).min(PULL)
        };
        let pitch = (self.acc.x * HEIGHT / (2. * AXLE.x)).clamp(-2., 2.);
        let roll = (self.acc.y * HEIGHT / (2. * AXLE.y)).clamp(-3.4, 3.4);
        let turned = dir(self.steer);
        let mut force = -Vec2::new(f, l) * (AIR * v);
        let mut moment = 0.;
        for i in 0..4 {
            let front = i < 2;
            let arm = Self::hub(i);
            let side = arm.y.signum();
            let spot = road.find(self.pos + turn(arm, self.yaw));
            let ground = if pads[i] { Ground::Dirt } else { spot.ground };
            let deep = if let Ground::Mud(d) = ground { d } else { 0. };
            let pit = if pads[i] { 0. } else { road.pit(self.pos + turn(arm, self.yaw)) };
            let w = &mut self.wheels[i];
            // колесо идёт ровно по дороге, какой её видно, а кузов догоняет его на рессорах
            let was = w.rise;
            to(&mut w.rise, if pads[i] { 0. } else { road.rise(&spot) - 0.09 * pit }, 3. * h);
            w.quiet -= h;
            // влетел в яму: удар снизу, а руль рвёт в её сторону
            if pit > 0. && !w.hole && v > 2.5 {
                let k = pit * (v / 13.).min(1.7);
                self.steer += if front { side * 0.045 * k } else { 0. };
                w.quiet = 0.3;
                out.push(Clank::Pit(i as u8, k));
            } else if w.quiet <= 0. && w.rise - was > 0.35 * h {
                w.quiet = 0.3;
                out.push(Clank::Knock(i as u8, ((w.rise - was) / h / 2.).min(1.)));
            }
            w.hole = pit > 0.;
            // на ходу колея такая, какая есть, а буксуя на месте колесо закапывается
            if v > 1.2 || deep < 0.3 {
                w.sink += (deep - w.sink) * (h * 3.).min(1.);
            } else {
                w.sink = (w.sink + w.spin * 0.3 * h).clamp(deep, deep + 0.35);
            }
            let ground = if deep > 0. { Ground::Mud(w.sink.max(deep)) } else { ground };
            let load = ((G9 * 0.5 + if front { -pitch } else { pitch }) * (0.5 - side * roll / G9)).max(0.2);
            let (still, fast) = ground.drag();
            let (grip, limp) = match w.tyre {
                Some(Tyre::Whole) => (1., 0.),
                // спущенное держит скорость внизу, но не бьёт стеной: лопнуло на полном ходу — руль ещё ловит
                Some(Tyre::Flat) => (0.72, (0.16 + 0.9 * (v / FLAT_V).powi(4)).min(LIMP)),
                Some(Tyre::Rim) => (0.42, (0.3 + 0.9 * (v / RIM_V).powi(4)).min(LIMP * 1.5)),
                // на ступице не едут
                None => (0.6, 3.),
            };
            // подвешенное домкратом колесо дороги не касается
            let cap = ground.grip() * grip * load;
            let axis = if front { turned } else { Vec2::X };
            let flow = Vec2::new(f, l) + arm.perp() * self.spin;
            let (along, across) = (axis.dot(flow), axis.perp_dot(flow));
            let brake = if self.hand && !front {
                cap
            } else if braking {
                u.y.abs().min(1.) * BRAKE * if front { 0.3 } else { 0.2 }
            } else if u.y == 0. || !running {
                // накат: мотор придерживает, а заглохший и без водителя — нет
                if running { 0.07 } else { 0.005 }
            } else {
                0.
            };
            let push = if front { 0. } else { thrust * 0.5 } - sign(along) * brake.min(along.abs() * 0.2 / h);
            let slip = push.abs() / cap - 1.;
            let whirl = if !front && u.y != 0. && !braking && running { slip.clamp(0., 1.) } else { 0. };
            w.spin += (whirl - w.spin) * (h * 8.).min(1.);
            w.roll = (w.roll + (along + w.spin * 9. * sign(u.y)) * h / RIM).rem_euclid(TAU);
            let corner = -tyre(across.atan2_x(along.abs().max(1.5))) * cap;
            let corner = sign(corner) * corner.abs().min(across.abs() * 0.18 / h);
            let force_w = axis.rotate(Vec2::new(push, corner).clamp_length_max(cap));
            // тормозящая сила больного колеса — на нём, оттого машину и тянет вбок
            let drag = (load * (still + fast * flow.length()) + limp).min(flow.length() * 0.24 / h);
            let force_w = force_w - flow * (drag / flow.length().max(0.6));
            force += force_w;
            moment += arm.perp_dot(force_w);
            if w.tyre == Some(Tyre::Flat) {
                w.ran += along.abs() * h;
                if w.ran > SHRED {
                    w.tyre = Some(Tyre::Rim);
                    out.push(Clank::Shred(i as u8));
                }
            } else if w.tyre == Some(Tyre::Rim) {
                self.health -= along.abs() * h / 50.;
            }
            // уехали на незатянутых гайках
            if w.tyre.is_some() && w.nuts < 0.35 && v > 2.5 {
                w.nuts -= h * 0.25;
                if w.nuts < -0.1 {
                    out.push(Clank::WheelOff(i as u8));
                }
            }
        }
        force += shove * SHOVE;
        let weight = -self.slope * G9;
        // задранный домкратом кузов не катится, но на склоне без ручника он с домкрата съедет
        let jacked = self.jack.is_some_and(|j| j.lift > 0.05) && (self.hand || self.slope.length() < LEVEL);
        let held = self.hand && v < 0.25 && self.slope.length() < 0.3;
        // что чувствуют груз, двери и рессоры: всё, кроме тяжести; стоя на склоне — ровно она и тянет вниз
        let felt = if held || jacked { -weight } else { force };
        force += weight;
        if jacked {
            force = Vec2::ZERO;
            moment = 0.;
            self.vel *= 1. - (h * 8.).min(1.);
            self.spin *= 1. - (h * 8.).min(1.);
        }
        self.acc = self.acc.lerp(felt, (h * 9.).min(1.));
        self.vel += turn(force, self.yaw) * h;
        self.spin += moment * MASS / INERTIA * h;
        self.spin *= 1. - (if v < 1. { 5. } else { 0.5 } * h).min(1.);
        if v < 0.14 && u.y == 0. && shove == Vec2::ZERO && self.slope.length() < LEVEL {
            self.vel *= 0.8;
            self.spin *= 0.8;
        }
        // на ручнике не толкнуть и не скатиться
        if held && self.vel.length() < 0.25 {
            (self.vel, self.spin) = (Vec2::ZERO, 0.);
        }
        self.pos += self.vel * h;
        self.yaw = wrap(self.yaw + self.spin * h);
        self.spot = road.find(self.pos);
        if self.external && !hall::Yard::start(road).crossed(self.pos) {
            self.external = false;
        }
        if self.wired.is_some() && (self.speed() > 0.5 || !road.donor(self.terminals())) {
            self.wired = None;
        }
        self.settle(road);
        // кузов на мягких рессорах: кренится поздно и качается дальше сам
        // под каждым колесом своя высота: бугор слева валит вправо, передним — задирает нос
        let g = self.wheels.map(|w| w.rise);
        let tilt = Vec2::new((g[1] + g[3] - g[0] - g[2]) / AXLE.y, (g[0] + g[1] - g[2] - g[3]) / AXLE.x) * 0.25;
        let want = tilt + Vec2::new((-self.acc.y * 0.030).clamp(-0.17, 0.17), (self.acc.x * 0.018).clamp(-0.08, 0.08));
        self.sway += ((want - self.lean) * 34. - self.sway * 4.2) * h;
        self.lean += self.sway * h;
        self.hit = (self.hit - h * 2.5).max(0.);
        // пружина и амортизатор между дорогой и кузовом: на ровном тихо, за бугром качнёт ещё раз-другой
        let now = self.rise();
        self.jolt = (now - self.bob.x) * 72. + ((now - was) / h - self.bob.y) * 5.;
        self.bob.y += self.jolt * h;
        self.bob.x += self.bob.y * h;
    }

    /// Кузов об деревья, перила и укрытия.
    pub fn collide(&mut self, road: &Road, out: &mut Vec<Clank>) {
        for s in road.near(self.pos, HULL.length()).filter(|s| s.hard()) {
            let Some((at, n, over)) = overlap(self.corners(), s.corners()) else { continue };
            self.pos += n * over;
            let arm = at - self.pos;
            let flow = |v: &Van| v.vel + arm.perp() * v.spin;
            let into = -flow(self).dot(n);
            let j = (into + (into - 1.).max(0.) * 0.2).max(0.) / Self::give(arm, n);
            self.push(arm, n * j);
            let along = n.perp();
            let rub = (-flow(self).dot(along) / Self::give(arm, along)).clamp(-0.35 * j, 0.35 * j);
            self.push(arm, along * rub);
            self.bump(into, at, out);
        }
    }

    /// Удар на скорости `into`: от 5 до 20 здоровья, лёгкое касание не считается.
    pub fn bump(&mut self, into: f32, at: Vec2, out: &mut Vec<Clank>) {
        if into > 1.1 {
            let k = ((into - 1.1) / 7.5).min(1.);
            self.health -= 5. + 15. * k;
            self.hit = 1.;
            out.push(Clank::Bump(0.25 + 0.75 * k, at));
            if into > 5. && self.shut {
                self.pop_hood(out);
            }
        }
    }

    pub fn pop_hood(&mut self, out: &mut Vec<Clank>) {
        if self.shut {
            self.shut = false;
            out.push(Clank::HoodUp);
        }
    }

    /// Мотор и капот. Остывает на ходу, стоя греется.
    pub fn engine(&mut self, h: f32, out: &mut Vec<Clank>) {
        let v = self.speed();
        self.flash = (self.flash - h).max(0.);
        self.lock = (self.lock - h).max(0.);
        let ford = matches!(self.spot.ground, Ground::Water(_));
        let was = self.heat;
        if self.on && v < 1.2 {
            self.heat += h;
        } else {
            self.heat -= h * if self.on { 0.35 + v * 0.42 } else { 1.6 };
        }
        if ford {
            self.heat -= h * 14.;
        }
        self.heat = self.heat.clamp(0., STALL);
        if was < STEAM && self.heat >= STEAM {
            out.push(Clank::Steam);
        }
        if self.on {
            self.fuel -= self.vel.length() * h / super::road::TANK;
            // стоя тоже ест, но понемногу
            self.fuel -= h * 0.0002;
        }
        let drowned = ford && v < 1.6 && self.on && self.gas < 0.1;
        if self.on && (self.heat >= STALL || self.fuel <= 0. || drowned) {
            if self.fuel <= 0. {
                out.push(Clank::Dry);
            }
            if self.heat >= STALL {
                self.lock = LOCK;
            }
            self.fuel = self.fuel.max(0.);
            self.stall(out);
        }
        if self.storm {
            self.health -= super::GNAW * h;
        }
        self.health = self.health.max(0.);
        // открытый капот задирает ветром, стоя он ложится сам, но не защёлкивается
        if self.shut {
            self.hood = 0.;
        } else {
            let want = if v > 3. { 1.05 } else { 0.85 };
            self.hood += (want - self.hood) * (h * 5.).min(1.);
        }
    }

    pub fn stall(&mut self, out: &mut Vec<Clank>) {
        if self.on {
            (self.on, self.dead) = (false, true);
            self.health -= 10.;
            out.push(Clank::Stall);
        }
    }

    pub fn terminals(&self) -> Vec2 {
        self.world(super::push::TERMINALS.truncate())
    }

    pub fn powered(&self) -> bool {
        !self.dead || self.external || self.wired.is_some() || self.battery || self.speed() >= CATCH
    }

    /// Пустой бак и перегрев блокируют даже внешний пуск. Накат и провода
    /// позволяют приберечь установленный аккумулятор до следующей остановки.
    pub fn crank(&mut self, out: &mut Vec<Clank>) -> bool {
        if self.on {
            return false;
        }
        if !self.powered() {
            self.flash = 0.35;
            out.push(Clank::Click);
            return false;
        }
        if self.fuel <= 0. || self.lock > 0. || self.heat >= STALL {
            return false;
        }
        if self.dead && !self.external && self.wired.is_none() && self.speed() < CATCH {
            self.battery = false;
        }
        out.push(Clank::Start(!self.dead));
        (self.on, self.dead, self.wired, self.external, self.flash) = (true, true, None, false, 0.);
        true
    }

    // ------------------------------------------------------------ двери

    /// Такт двери `k`: рука, вес зацеперов, качка, ветер, замок и петли.
    pub fn swing(&mut self, k: usize, tug: Tug, h: f32, out: &mut Vec<Clank>) {
        let (f, acc, spin) = (&FRAMES[k], self.acc, self.spin);
        let v = self.vel.dot(dir(self.yaw));
        let d = &mut self.doors[k];
        d.hurt = (d.hurt - h).max(0.);
        if !d.on {
            return;
        }
        // петли устают от висящих и от болтанки
        let wear = match tug.hang {
            0 => 0.,
            1 => 1.5,
            n => 1.5 * 3. * (n - 1) as f32,
        };
        let flaps = !d.latched && d.angle > 0.15 && d.vel.abs() > 0.25;
        d.hinge -= (wear + if flaps { 1. } else { 0. }) * h;
        // в осях машины груз тянет туда, куда не едет кузов
        let (mid, tip) = (f.at(d.angle, 0.5, 0.), f.at(d.angle, 0.85, 0.2));
        let pull = |p: Vec2| -acc + p * (spin * spin);
        let men = tug.hang as f32 * HANGER;
        let inertia = PANEL * f.long * f.long / 3. + men * (tip - f.hinge).length_squared();
        let s = f.swing(d.angle);
        let mut torque = pull(mid).dot(s) * PANEL * f.long * 0.5 + pull(tip).dot(s) * men * f.long * 0.85;
        // ветер: передние прижимает, распахнутую назад створку уносит дальше
        // дальше сорока семи давит уже не сильнее: иначе на полном ходу дверь не открыть вовсе
        let wind = v * v.abs().min(13.);
        torque += if f.rear { 0.10 * wind * (-(d.angle.cos_x())).max(0.) } else { -0.55 * wind * d.angle.sin_x() };
        let weak = d.hinge < 30.;
        let hand = tug.hand.map(|w| (w, 260. * f.long * 0.85 / inertia));
        let mut leaf = d.leaf();
        let knock = leaf.swing(hand, torque / inertia, [if weak { 1.05 } else { 0.55 }, if d.spare { 2.1 } else { f.far }, if weak { LATCH * 1.8 } else { LATCH }], h);
        d.set(leaf);
        // удары расшатывают петли
        match knock {
            Some(Knock::Unlatch) => out.push(Clank::Unlatch(k as u8)),
            Some(Knock::Wide(hard)) => {
                d.hinge -= 5. * (hard / 6.).min(1.);
                out.push(Clank::Slam(k as u8, (hard / 7.).min(1.)));
            }
            Some(Knock::Shut(hard)) => {
                d.hinge -= if hard > 3.2 { 5. } else { 1.5 };
                out.push(Clank::Slam(k as u8, (hard / 6.).clamp(0.3, 1.)));
            }
            Some(Knock::Touch(_)) => out.push(Clank::Slam(k as u8, 0.12)),
            None => {}
        }
        if d.hinge <= 0. {
            d.on = false;
            out.push(Clank::Torn(k as u8));
        }
    }

    /// Открытые двери собирают столбики, перила и ветки. Возвращает, какие двери задели и что.
    pub fn clip(&mut self, road: &Road, out: &mut Vec<Clank>) {
        for k in 0..4 {
            let f = &FRAMES[k];
            let d = self.doors[k];
            if !d.on || d.angle < 0.2 || d.hurt > 0. {
                continue;
            }
            let hits = |s: &Solid| [0.6, 1.].iter().any(|&part| s.push(self.world(f.at(d.angle, part, 0.)), 0.07).is_some());
            let Some(s) = road.near(self.world(f.hinge), f.long + 0.3).find(|s| hits(s)) else { continue };
            // стоя о столбик дверь просто упирается
            let flow = self.flow(f.at(d.angle, 1., 0.));
            let along = turn(f.swing(d.angle), self.yaw);
            let into = -flow.dot(along) + d.vel * f.long;
            let hard = flow.length();
            let d = &mut self.doors[k];
            if hard < 1.5 {
                d.vel = d.vel.min(0.) - 0.4;
                continue;
            }
            d.hurt = 0.45;
            // тонкая ветка хлещет, столб и перила рвут петли
            d.hinge -= if s.what == What::Branch { 16. } else { 40. } * (hard / 8.).clamp(0.4, 1.);
            d.vel = (d.vel + if into > 0. { -1. } else { 1. } * hard * 0.9).clamp(-9., 9.);
            out.push(Clank::Clip(k as u8));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::road::Kind;
    use super::*;

    const H: f32 = 1. / 120.;

    /// Прямая километровая дорога из одного куска.
    fn straight() -> Road {
        let line = (0..800).map(|i| super::super::road::Sample { p: Vec2::X * (i as f32 * 2.), t: Vec2::X, half: 3.5, d: i as f32 * 2., piece: 0 }).collect();
        let piece = super::super::road::Piece { kind: Kind::Straight, from: 0., to: 1600., trouble: None, wood: 0., scape: super::super::road::Scape::Steppe };
        Road { paths: vec![line], pieces: vec![piece], len: 1600., ..default() }
    }
    fn van(road: &Road) -> Van {
        Van { on: true, ..Van::new(road, 40., [100.; 4]) }
    }
    fn run(v: &mut Van, road: &Road, u: Vec2, secs: f32) {
        for _ in 0..(secs / H) as usize {
            v.drive(road, u, Vec2::ZERO, [false; 4], H, &mut vec![]);
        }
    }

    /// Числа из спеки: 0–40 за семь секунд, потолок 90 км/ч, тормозной путь с сорока — двадцать метров.
    #[test]
    fn heavy_as_promised() {
        let road = straight();
        let mut v = van(&road);
        let mut t = 0.;
        while v.speed() < 40. / 3.6 {
            run(&mut v, &road, Vec2::Y, 0.1);
            t += 0.1;
            assert!(t < 14., "не разогнался: {}", v.speed());
        }
        assert!((6.0..8.).contains(&t), "до сорока за {t}");
        let from = v.pos.x;
        while v.speed() > 0.3 {
            run(&mut v, &road, Vec2::NEG_Y, 0.02);
        }
        assert!((16.0..24.).contains(&(v.pos.x - from)), "тормозит {}", v.pos.x - from);
        run(&mut v, &road, Vec2::Y, 60.);
        assert!((86.0..94.).contains(&(v.speed() * 3.6)), "потолок {}", v.speed() * 3.6);
        assert!(v.pos.y.abs() < 0.01);
        // задом — не гоняют
        let mut v = van(&road);
        v.pos.x = 1500.;
        run(&mut v, &road, Vec2::NEG_Y, 30.);
        assert!((25.0..45.).contains(&(v.speed() * 3.6)), "задом {}", v.speed() * 3.6);
    }

    /// Лопнуло на 90 км/ч — фургон тянет вбок, но руль его ловит, а не разворачивает волчком.
    #[test]
    fn blowout_can_be_held() {
        let road = straight();
        for w in 0..4 {
            let mut v = van(&road);
            v.vel = Vec2::X * 25.;
            v.wheels[w].tyre = Some(Tyre::Flat);
            let (mut yaw, mut off) = (0f32, 0f32);
            for _ in 0..(5. / H) as usize {
                let u = Vec2::new((-(v.yaw + v.pos.y * 0.04) * 5. - v.spin * 1.5).clamp(-1., 1.), 0.);
                v.drive(&road, u, Vec2::ZERO, [false; 4], H, &mut vec![]);
                (yaw, off) = (yaw.max(v.yaw.abs()), off.max(v.pos.y.abs()));
            }
            println!("колесо {w}: увело на {yaw:.2} рад и {off:.1} м, осталось {:.0} км/ч", v.speed() * 3.6);
            assert!(yaw < 0.3 && off < 4., "колесо {w}: {yaw} рад, {off} м");
            assert!(v.speed() < 13., "спущенное не держит: {}", v.speed());
        }
    }

    /// Яма на асфальте бьёт один раз, тянет руль в свою сторону и качает кузов; рядом с ней — ничего.
    #[test]
    fn pit_kicks_the_wheel() {
        let mut road = straight();
        road.pits = vec![super::super::road::Pit { at: Vec2::new(120., 0.7), r: 0.5, deep: 1. }];
        let pass = |lane: f32| {
            let mut v = van(&road);
            (v.pos.y, v.vel) = (lane, Vec2::X * 15.);
            let (mut out, mut most) = (vec![], 0f32);
            while v.pos.x < 140. {
                v.drive(&road, Vec2::ZERO, Vec2::ZERO, [false; 4], H, &mut out);
                most = most.max(v.jolt);
            }
            (out, most, v.yaw)
        };
        let (out, most, yaw) = pass(0.);
        assert!(matches!(out[..], [Clank::Pit(0, a), Clank::Pit(2, _)] if a > 0.8), "{out:?}");
        assert!(most > 3. && yaw > 0.004, "{most} {yaw}");
        let (out, most, _) = pass(-2.);
        assert!(out.is_empty() && most < 0.01, "по ровному не трясёт: {out:?} {most}");
    }

    /// На грунте машину качают только бугры: стук — сначала спереди, через базу сзади, и кузов поднимается следом.
    #[test]
    fn bumps_rock_the_body_one_by_one() {
        let mut road = straight();
        road.pieces[0].kind = super::super::road::Kind::Cut;
        let mut v = van(&road);
        v.vel = Vec2::X * 8.;
        let (from, mut out, mut high, mut knocks) = (v.pos.x, vec![], 0f32, vec![]);
        while v.pos.x < from + 90. {
            let n = out.len();
            v.drive(&road, Vec2::new((-v.yaw * 6. - v.pos.y * 0.5).clamp(-1., 1.), 0.6), Vec2::ZERO, [false; 4], H, &mut out);
            high = high.max(v.bob.x);
            for c in &out[n..] {
                let Clank::Knock(w, _) = *c else { panic!("{c:?}") };
                assert!(v.wheels[w as usize].rise > 0., "стукнуло на ровном");
                knocks.push((w, v.pos.x));
            }
        }
        assert!((10..60).contains(&knocks.len()) && (0.015..0.12).contains(&high), "{} стуков, кузов до {high}", knocks.len());
        let &(front, x) = knocks.iter().find(|k| k.0 < 2).unwrap();
        assert!(knocks.iter().any(|k| k.0 == front + 2 && (1.8..3.2).contains(&(k.1 - x))), "{knocks:?}");
    }

    /// Спущенная шина держит до тридцати и тянет в свою сторону, голый диск — до пятнадцати.
    #[test]
    fn flat_tyre_limps_and_pulls() {
        let road = straight();
        for (tyre, top) in [(Tyre::Flat, 30.), (Tyre::Rim, 15.)] {
            let mut v = van(&road);
            v.wheels[0].tyre = Some(tyre);
            run(&mut v, &road, Vec2::Y, 3.);
            assert!(v.yaw > 0.01, "не тянет влево: {}", v.yaw);
            // дальше держим прямо
            for _ in 0..(20. / H) as usize {
                let u = Vec2::new((-v.yaw * 6. - v.pos.y * 0.5).clamp(-1., 1.), 1.);
                v.drive(&road, u, Vec2::ZERO, [false; 4], H, &mut vec![]);
            }
            let kmh = v.speed() * 3.6;
            assert!((top * 0.7..top * 1.15).contains(&kmh), "{tyre:?}: {kmh}");
        }
    }

    /// Стоя греется минуту до пара, ещё через четверть минуты глохнет; заводится только с толкача.
    #[test]
    fn engine_boils_stalls_and_push_starts() {
        let road = straight();
        let mut v = van(&road);
        let mut seen = vec![];
        for _ in 0..(74. / H) as usize {
            v.engine(H, &mut seen);
        }
        assert_eq!(seen, [Clank::Steam]);
        for _ in 0..(2. / H) as usize {
            v.engine(H, &mut seen);
        }
        assert!(!v.on && seen.contains(&Clank::Stall) && v.health == 90.);
        assert!(!v.crank(&mut seen), "перегретый не заводится");
        for _ in 0..(LOCK / H) as usize + 2 {
            v.engine(H, &mut seen);
        }
        assert!(!v.crank(&mut seen), "аккумулятор мёртв");
        // толкают двое
        let mut t = 0.;
        while v.speed() < CATCH {
            v.drive(&road, Vec2::ZERO, Vec2::X * 2., [false; 4], H, &mut seen);
            t += H;
            assert!(t < 6., "вдвоём не разогнать");
        }
        assert!(v.crank(&mut seen) && v.on);
    }

    /// Один тоже дотолкает: иначе одинокий водитель застрял бы навсегда.
    #[test]
    fn one_can_push_start() {
        let road = straight();
        let mut v = Van { on: false, dead: true, ..van(&road) };
        let mut t = 0.;
        while v.speed() < 2.6 {
            v.drive(&road, Vec2::ZERO, Vec2::X, [false; 4], H, &mut vec![]);
            t += H;
            assert!(t < 14.);
        }
        // отпустил, бежит к двери: шесть секунд машина ещё катится быстро
        run(&mut v, &road, Vec2::ZERO, 6.);
        assert!(v.speed() > CATCH, "{}", v.speed());
    }

    fn swing(v: &mut Van, k: usize, tug: Tug, secs: f32) -> Vec<Clank> {
        let mut out = vec![];
        for _ in 0..(secs / H) as usize {
            v.swing(k, tug, H, &mut out);
        }
        out
    }

    /// Рывок открывает замок, сильный толчок захлопывает, слабый — нет.
    #[test]
    fn door_opens_with_a_jerk_and_needs_a_slam() {
        let road = straight();
        for k in 0..4 {
            let mut v = van(&road);
            assert!(swing(&mut v, k, Tug { hand: Some(0.5), hang: 0 }, 0.5).is_empty(), "слабо потянул — не открылась");
            let out = swing(&mut v, k, Tug { hand: Some(2.), hang: 0 }, 0.6);
            assert_eq!(out[0], Clank::Unlatch(k as u8));
            assert!(v.doors[k].angle > 0.8 && v.doors[k].open());
            let mut soft = v.clone();
            swing(&mut soft, k, Tug { hand: Some(-0.7), hang: 0 }, 3.);
            assert!(!soft.doors[k].latched && soft.doors[k].angle < 0.1);
            assert!(soft.doors[k].rattles());
            swing(&mut v, k, Tug { hand: Some(-3.), hang: 0 }, 1.);
            assert!(v.doors[k].latched);
        }
    }

    /// Незащёлкнутая на прямой держится, а в повороте распахивается: правая — в левом, левая — в правом.
    #[test]
    fn loose_door_flies_open_in_a_turn() {
        let road = straight();
        for (k, lateral) in [(0, -5.), (1, 5.), (2, -5.), (3, 5.)] {
            let mut v = van(&road);
            v.doors[k].latched = false;
            assert!(swing(&mut v, k, default(), 2.).is_empty());
            // задние створки распахивает разгоном: у них петли по бокам, а полотно смотрит назад
            v.acc = if k < 2 { Vec2::new(0., lateral) } else { Vec2::new(4., lateral) };
            swing(&mut v, k, default(), 1.2);
            assert!(v.doors[k].angle > 0.4, "{k}: {}", v.doors[k].angle);
        }
    }

    /// Ветер прижимает переднюю: на ходу сама закрывается, стоя — остаётся.
    #[test]
    fn wind_shuts_the_front_door() {
        let road = straight();
        for (speed, shut) in [(0., false), (11., true)] {
            let mut v = van(&road);
            (v.doors[0].latched, v.doors[0].angle) = (false, 0.9);
            v.vel = Vec2::X * speed;
            swing(&mut v, 0, default(), 3.);
            assert_eq!(v.doors[0].angle < 0.1, shut, "{speed}: {}", v.doors[0].angle);
        }
    }

    /// Один висит около минуты, двое — втрое меньше; потом дверь отваливается.
    #[test]
    fn hinges_hold_one_for_a_minute() {
        let road = straight();
        for (hang, from, to) in [(1, 55., 75.), (2, 18., 26.)] {
            let mut v = van(&road);
            let mut t = 0.;
            while v.doors[1].on {
                swing(&mut v, 1, Tug { hand: None, hang }, 0.5);
                t += 0.5;
            }
            assert!((from..to).contains(&t), "{hang}: {t}");
        }
    }

    #[test]
    fn geometry_of_the_leaves() {
        for f in &FRAMES {
            // закрытая лежит в борту, открытая смотрит наружу
            let shut = f.at(0., 1., 0.);
            assert!(if f.rear { (shut.x - TAIL).abs() < 1e-4 && shut.y.abs() < 0.01 } else { (shut.y.abs() - 0.808).abs() < 1e-4 && shut.x < f.hinge.x });
            let open = f.at(1.2, 1., 0.);
            assert!(if f.rear { open.x < TAIL - 0.6 } else { open.y.abs() > 1.6 });
            // скорость кромки — производная места
            for a in [0., 0.4, 1.1] {
                let d = (f.along(a + 1e-3) - f.along(a - 1e-3)) / 2e-3;
                assert!(d.distance(f.swing(a)) < 1e-2);
            }
        }
    }
}
