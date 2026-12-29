//! Посадка через передние двери. Всё в осях машины (+X вперёд, +Y влево, +Z вверх).
//! В симуляции храним место, исходную точку, время и направление. Дверь, силуэт и обе
//! камеры берут один и тот же кадр, в том числе сразу после подключения зрителя.
use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

use crate::clay::{self, Drive, Model, Pose};
use crate::common::Weapon;
use crate::minigames::{balkon::view::sight_line, zhiguli::view::regrip};
use crate::zhiguli_car as car;

// На парковке сохраняем рост пешего чушпана. В гонке меньше и водитель, и машина.
pub const METRE: f32 = 19.;
pub const SCALE: f32 = METRE / car::U;
pub const HINGE: Vec3 = Vec3::new(car::HINGE_X * METRE, 0.8 * METRE, 0.);
const fn on_door([x, h, z]: [f32; 3]) -> Vec3 {
    Vec3::new(x * METRE - HINGE.x, z * METRE - HINGE.y, h * METRE)
}
pub const HANDLE: Vec3 = on_door(car::HANDLE);
pub const PULL: Vec3 = on_door(car::PULL);
/// Кузов опущен, а чушпан стоит на полу: в осях машины пол выше.
pub const LOW: f32 = crate::zhiguli_tune::DROP * METRE;
pub const SEAT: Vec3 = Vec3::new(car::SEAT * METRE, car::HELM[2] * METRE, 0.36 * METRE);

/// Точка обода под углом `a` от верха влево; `lift` — насколько кулак отпустил его.
pub fn rim(a: f32, lift: f32) -> Vec3 {
    let ((sin, cos), r) = (a.sin_cos(), car::RING + 0.03 * lift);
    car::wheel_at().transform_point(car::at([-0.05 * lift, r * cos, r * sin])) * SCALE
}
/// Куда кладёт лапу на опущенное стекло, пока машина стоит.
pub const LEDGE: Vec3 = Vec3::new(3., 14., 20.);
/// Между лапами у педалей; у пассажира — так же, на его стороне. Ближе к двери: посередине салона тоннель.
const PEDALS: Vec3 = Vec3::new(6.3, SEAT.y + 0.9, 5.2);
/// Насколько ближе к рулю перемещается камера, пока чушпан садится.
pub const CLOSE: f32 = 2.;
/// Где кулаки держат руль, когда он стоит прямо.
pub const GRIP: f32 = 1.2;

/// Правое плечо от глаза в гонке, в осях чушпана: настолько ниже, чтобы и при самом широком угле обзора остаться под кадром.
/// Вниз там не посмотреть, поэтому и туловища нет.
pub const SHOULDER: Vec3 = Vec3::new(3.8, 0., -13.);

/// Лапа с оружием за окном и глаз того, кто сам туда высунулся: вперёд, вверх, наружу, в метрах.
const FIST: [f32; 3] = [0.34, 1.18, 0.95];
const LEAN: [f32; 3] = [0.04, 1.2, 0.98];

/// Нижний край стекла передней двери от её петли: сюда оно уходит.
pub const SILL: Vec3 = Vec3::new(0., 0.7175 * METRE - HINGE.y, 1.005 * METRE);
/// Насколько при этом сдвигается таз, в метрах, и кренится корпус.
const RISE: Vec3 = Vec3::new(0., 0.26, 0.14);
const TILT: f32 = 0.7;

pub const DURATION: f32 = 3.2;
/// Время на пересадку через тоннель после захлопывания правой двери.
pub const TRANSFER: f32 = 1.25;
/// Сколько дёргает зажатую дверь: столько времени сверх `DURATION` у того, кто уже сидит на своём месте.
pub const JAM: f32 = 1.3;
/// Когда при этом плечо бьёт в дверь, в долях `JAM`, и сколько длится толчок.
pub const KNOCKS: [f32; 3] = [0.28, 0.48, 0.68];
const KNOCK: f32 = 0.16;

/// Обход с противоположного борта идёт до нулевого кадра посадки.
pub const AROUND: f32 = 2.1;
pub const STEP: Vec2 = Vec2::new(-7., 28.);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seat {
    Driver,
    Passenger,
}

impl Seat {
    pub const BOTH: [Self; 2] = [Self::Driver, Self::Passenger];

    pub fn side(self) -> f32 {
        if self == Self::Driver { 1. } else { -1. }
    }

    pub fn mirror(self, p: Vec3) -> Vec3 {
        p.with_y(p.y * self.side())
    }

    pub fn outside(self) -> Vec2 {
        STEP.with_y(STEP.y * self.side())
    }
}

/// Лапа у окна в этом кадре: с оружием или просто на нём лежит.
#[derive(Clone, Copy, Default)]
pub struct Armed {
    pub gun: Option<Weapon>,
    /// Насколько вынес его за окно и насколько высунулся сам, 0..1.
    pub out: f32,
    pub lean: f32,
    /// Куда целится: поворот от носа машины и наклон.
    pub look: Vec2,
    /// Ствол задран: перезаряжает или в ту сторону из окна не достать.
    pub tip: f32,
    pub kick: f32,
    /// Сколько секунд машина стоит и насколько лапа уже легла на окно, 0..1.
    pub still: f32,
    pub rest: f32,
    /// Правая и левая заняты делом в кабине: к чему тянутся, в осях машины, и насколько уже дотянулись, 0..1.
    pub reach: [(Vec3, f32); 2],
}

/// Рычаг ручника на экране: лапа берётся за него, дёргает и возвращается на руль.
#[derive(Clone, Copy, Default, Debug)]
pub struct Lever {
    on: bool,
    left: f32,
    /// Насколько поднят и насколько на нём лапа, 0..1.
    pub up: f32,
    pub hold: f32,
}

impl Lever {
    /// Кадр. Возвращает, дёрнули ли только что.
    pub fn step(&mut self, on: bool, dt: f32) -> bool {
        let flip = on != self.on;
        if flip {
            (self.on, self.left) = (on, 0.46);
        }
        self.left = (self.left - dt).max(0.);
        self.hold += (self.grabbed() as u8 as f32 - self.hold) * (1. - (-16. * dt).exp());
        // сперва дотянулся, потом тянет
        if self.left < 0.32 {
            self.up += (on as u8 as f32 - self.up).clamp(-dt / 0.15, dt / 0.15);
        }
        flip
    }
    pub fn grabbed(&self) -> bool {
        self.left > 0.
    }
}

/// Дверь на петлях: замок, щелчок и хлопок одни и те же и у «Газели», и у машин в подвале.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leaf {
    /// Насколько распахнута, рад, и с какой скоростью.
    pub angle: f32,
    pub vel: f32,
    pub latched: bool,
    /// Толкнули щелчком: сколько ещё идёт сама, с; плюс — открывается, минус — закрывается.
    pub push: f32,
}

/// Чем кончился такт: замок отпустил; упёрлась распахнутой, захлопнулась или стукнула и отошла — с какой скоростью.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Knock {
    Unlatch,
    Wide(f32),
    Shut(f32),
    Touch(f32),
}

/// Дверь по щелчку ходит сама: с такой скоростью, рад/с, и не дольше стольких секунд.
const PUSH: f32 = 3.;
pub const PUSHES: f32 = 1.6;
/// Захлопывается, если прикрыли быстрее.
pub const LATCH: f32 = 1.5;
/// Незащёлкнутая держится за счёт уплотнителя: сильнее качнуло — распахнулась.
const CATCHING: f32 = 3.4;

impl Default for Leaf {
    fn default() -> Self {
        Leaf { angle: 0., vel: 0., latched: true, push: 0. }
    }
}

impl Leaf {
    pub fn click(&mut self) {
        self.push = if self.angle > 0.3 || !self.latched && self.angle < 0.12 { -PUSHES } else { PUSHES };
    }

    /// Куда её ведёт щелчок; `wide` — где хватит. `Err` — прикрыта, да не защёлкнута: дожал.
    pub fn pushed(&mut self, wide: f32, dt: f32) -> Result<Option<f32>, ()> {
        if self.push == 0. {
            return Ok(None);
        }
        let way = self.push.signum();
        if way < 0. && !self.latched && self.angle < 0.03 {
            (self.latched, self.push) = (true, 0.);
            return Err(());
        }
        let done = self.latched && way < 0. || way > 0. && self.angle > wide || self.push.abs() <= dt;
        self.push = if done { 0. } else { self.push - way * dt };
        Ok((!done).then_some(way * PUSH))
    }

    /// Такт: `hand` — какую скорость хочет рука и какое ускорение ей по силам, `a` — куда тянут качка и ветер,
    /// `rub` — трение петель, `far` — упор, `latch` — с какой скорости защёлкивается.
    pub fn swing(&mut self, hand: Option<(f32, f32)>, mut a: f32, [rub, far, latch]: [f32; 3], h: f32) -> Option<Knock> {
        let mut knock = None;
        if let Some((hand, _)) = hand.filter(|&(w, _)| self.latched && w > 0.9) {
            // дёрнул за ручку на себя: замок отпустил, дальше тянет рука
            (self.latched, self.vel) = (false, hand.min(2.2));
            knock = Some(Knock::Unlatch);
        }
        if self.latched {
            (self.angle, self.vel) = (0., 0.);
            return None;
        }
        if let Some((hand, most)) = hand {
            // рука сильная, но не бесконечно
            a += ((hand - self.vel) * 26.).clamp(-most, most);
        } else if self.angle < 0.05 && self.vel.abs() < 0.3 && a < CATCHING {
            // прилипла к уплотнителю
            (self.angle, self.vel, a) = (0., 0., 0.);
        } else {
            a -= self.vel * 0.9;
            a = if self.vel.abs() < 0.05 && a.abs() < rub { -self.vel / h } else { a - self.vel.signum() * rub };
        }
        self.vel = (self.vel + a * h).clamp(-9., 9.);
        self.angle += self.vel * h;
        if self.angle >= far {
            let hard = self.vel;
            (self.angle, self.vel) = (far, -hard * 0.28);
            return if hard > 2.2 { Some(Knock::Wide(hard)) } else { knock };
        }
        if self.angle <= 0. {
            let hard = -self.vel;
            (self.angle, self.vel) = (0., 0.);
            if hard > latch {
                self.latched = true;
                return Some(Knock::Shut(hard));
            }
            if hard > 0.5 {
                // стукнула и отошла: не защёлкнулась
                self.vel = hard * 0.18;
                return Some(Knock::Touch(hard));
            }
        }
        knock
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub body: car::Body,
    pub seat: Seat,
    pub front: bool,
    pub from: Vec2,
    pub time: f32,
    pub exiting: bool,
    /// Перелезает за руль, чтобы выйти: как сядет, сам возьмётся за водительскую дверь.
    pub out: bool,
}

fn ease(t: f32, start: f32, end: f32) -> f32 {
    let k = ((t - start) / (end - start)).clamp(0., 1.);
    k * k * (3. - 2. * k)
}

/// Горка: 0 — 1 — 0. Место и дверь считает симуляция, поэтому без синусов.
fn bump(t: f32, start: f32, end: f32) -> f32 {
    let k = ((t - start) / (end - start)).clamp(0., 1.);
    4. * k * (1. - k)
}

impl Entry {
    pub fn new(from: Vec2, body: car::Body) -> Self {
        Self { body, seat: Seat::Driver, front: false, from, time: 0., exiting: false, out: false }
    }

    pub fn cab(self) -> Vec3 {
        self.body.cab() * METRE
    }

    /// Место за рулём закреплено сразу. С какой стороны зашёл, уже есть в снимке.
    /// При обходе `from` меняется на точку у нужной двери в нулевом кадре.
    pub fn via_passenger(self) -> bool {
        self.seat == Seat::Driver && self.time >= 0. && self.from.y < 0.
    }

    pub fn door_seat(self) -> Seat {
        if self.via_passenger() { Seat::Passenger } else { self.seat }
    }

    pub fn duration(self) -> f32 {
        if self.via_passenger() { DURATION + TRANSFER } else { DURATION }
    }

    /// Доля пересадки от правой подушки к рулю, с задержкой перед первым движением.
    fn across(self) -> f32 {
        if self.via_passenger() { ease(self.time, DURATION + 0.1, DURATION + TRANSFER - 0.15) } else { 0. }
    }

    /// Дверь зажата: насколько тянется к ней и насколько сейчас наваливается плечом.
    fn jam(self) -> (f32, f32) {
        if self.exiting || self.via_passenger() || self.time <= DURATION {
            return (0., 0.);
        }
        let k = 1. - (self.time - DURATION) / JAM;
        (ease(k, 0., 0.18) * (1. - ease(k, 0.8, 1.)), KNOCKS.map(|t| bump(k, t - KNOCK * 0.5, t + KNOCK * 0.5)).iter().sum())
    }

    /// Насколько толчок в зажатую дверь кренит кузов, в радианах.
    pub fn rock(self) -> f32 {
        -0.035 * self.jam().1 * self.seat.side()
    }

    /// Над тоннелем приподнимает таз и пригибает голову.
    fn tuck(self) -> f32 {
        let k = self.across();
        4. * k * (1. - k)
    }

    pub fn seated(self) -> bool {
        !self.exiting && self.time == self.duration()
    }

    /// Выйти можно, когда сел на своё место. На выходе играем обычную посадку назад.
    pub fn advance(&mut self, take: bool, dt: f32) -> bool {
        if take && self.seated() {
            self.exiting = true;
        }
        if self.time < 0. && self.time + dt >= 0. {
            self.from = self.seat.outside() + self.cab().truncate();
            self.front = false;
        }
        self.time = if self.exiting {
            (self.time - dt).max(0.)
        } else if self.time > self.duration() {
            (self.time - dt).max(self.duration())
        } else {
            (self.time + dt).min(self.duration())
        };
        if self.via_passenger() && self.seated() {
            // Водитель выходит уже через левую дверь.
            self.from = Seat::Driver.outside() + self.cab().truncate();
            self.time = DURATION;
        }
        self.exiting && self.time == 0.
    }

    /// Откуда стреляют, в осях машины: из-за окна; `lean` — насколько сам высунулся, `yaw` — куда целится от носа.
    pub fn muzzle(self, lean: f32, yaw: f32) -> Vec3 {
        // чем дальше вбок смотрит, тем дальше назад вдоль окна держит: иначе лапа ляжет поперёк перекрестья
        let back = Vec3::X * 0.42 * METRE * ((self.aside(yaw) - 0.4) / 0.6).clamp(0., 1.);
        self.seat.mirror((car::at(FIST) * SCALE - back).lerp(car::at(LEAN) * SCALE, lean) + self.cab())
    }

    /// Сколько от носа машины до взгляда, если считать в сторону своего окна.
    fn aside(self, yaw: f32) -> f32 {
        // чуть за корму — ещё своя сторона
        (yaw * self.seat.side() + 1.9).rem_euclid(std::f32::consts::TAU) - 1.9
    }
    /// Достаёт ли туда оружие из своего окна: вперёд поверх капота, вбок и назад. `yaw` — от носа машины.
    pub fn covers(self, yaw: f32) -> bool {
        (-0.7..3.4).contains(&self.aside(yaw))
    }
    /// Ближайшее направление, куда достаёт.
    pub fn limit(self, yaw: f32) -> f32 {
        self.aside(yaw).clamp(-0.68, 3.3) * self.seat.side()
    }

    /// Скругляем углы пути вокруг бамперов. Та же траектория нужна для проверки прохода.
    pub fn path(self, time: f32) -> Vec2 {
        let end = self.seat.outside() + self.cab().truncate();
        let x = if self.front { 53. } else { -53. };
        let a = Vec2::new(x, -end.y);
        let b = Vec2::new(x, end.y);
        let u = 3. * (1. + time / AROUND);
        let point = |t: f32| self.from.lerp(a, t.clamp(0., 1.))
            + (b - a) * (t - 1.).clamp(0., 1.) + (end - b) * (t - 2.).clamp(0., 1.);
        let radius = 0.19_f32.min(u).min(3. - u).max(0.);
        (point(u - radius) + point(u) * 2. + point(u + radius)) * 0.25
    }

    pub fn position(self) -> Vec3 {
        if self.time < 0. {
            return self.path(self.time).extend(LOW);
        }
        let t = self.time;
        // Шаг к ручке, шаг назад вместе с дверью, затем через порог и вниз на подушку.
        let cab = self.cab();
        let door = self.door_seat();
        let at = door.mirror(self.from.extend(LOW))
            .lerp(Vec3::new(-6. + cab.x, 24., LOW), ease(t, 0., 0.46))
            .lerp(Vec3::new(-9. + cab.x, 33., LOW), ease(t, 0.48, 0.92))
            .lerp(Vec3::new(-1., 20., 0.) + cab, ease(t, 1.02, 1.64))
            .lerp(SEAT + cab, ease(t, 1.55, 2.28));
        let step = ease(t, 1.26, 1.84) * (1. - ease(t, 1.84, 2.28));
        let sit = door.mirror(at) + Vec3::Z * (3.1 * step - 0.45 * ease(t, 2.18, 2.31) * (1. - ease(t, 2.31, 2.54)));
        // Переносит вес на левую ногу, чуть привстаёт над тоннелем и опускается за руль.
        sit.lerp(SEAT + cab, self.across()) + Vec3::new(0.8, 0., 1.45) * self.tuck() + Vec3::Y * 0.9 * self.jam().1 * door.side()
    }

    pub fn angle(self) -> f32 {
        // Лапа тянет дверь за собой уже при опускании на сиденье.
        let open = ease(self.time, 0.5, 1.18) * (1. - 0.70 * ease(self.time, 1.76, 2.33) - 0.30 * ease(self.time, 2.33, 2.93));
        // зажатая чуть отходит и бьётся обо что-то снаружи
        -(1.24 * open + 0.07 * self.jam().1) * self.door_seat().side()
    }

    /// Дверь сейчас ведёт его лапа, а не петли.
    pub fn holds(self) -> bool {
        (0.5..2.93).contains(&self.time)
    }

    /// Плечом в зажатую: на сколько она отходит.
    pub fn nudge(self) -> f32 {
        0.07 * self.jam().1
    }

    /// Дверь уже распахнута, и открывать её незачем: этот кусок — бегом.
    pub fn skips(self) -> bool {
        if self.exiting { (1.2..2.93).contains(&self.time) } else { (0.0..0.96).contains(&self.time) }
    }

    pub fn door(self) -> Transform {
        Transform::from_translation(self.door_seat().mirror(HINGE + self.cab())).with_rotation(Quat::from_rotation_z(self.angle()))
    }

    fn duck(self) -> f32 {
        ease(self.time, 1.18, 1.85) * (1. - ease(self.time, 1.87, 2.43))
    }

    pub fn turn(self) -> f32 {
        ease(self.time, 0., 0.48)
    }

    /// Сел: 0..1.
    pub fn sat(self) -> f32 {
        ease(self.time, 1.55, 2.28)
    }

    /// Тянется за дверью, чтобы захлопнуть, или к зажатой.
    fn reach(self) -> f32 {
        ease(self.time, 1.96, 2.32) * (1. - ease(self.time, 2.55, 3.18)) + self.jam().0
    }

    pub fn eye(self) -> Vec3 {
        let (duck, pull) = (self.duck(), self.reach());
        let seated = self.body.eye() * SCALE - SEAT;
        self.position() + (Vec3::Z * 14.5).lerp(seated, ease(self.time, 1.86, 2.54))
            + Vec3::new(1.8 * duck, self.door_seat().side() * 1.3 * pull, -3. * duck - 0.7 * pull - 2. * self.tuck())
    }

    /// Точка, за которой следует камера со стороны.
    pub fn focus(self) -> Vec3 {
        let seat = SEAT + self.cab();
        self.position().lerp(self.door_seat().mirror(seat).lerp(seat, self.across()), 0.32)
    }

    /// Из глаз следим за ручкой, ныряем под крышу, переводим взгляд с двери на дорогу.
    /// Со стороны камера отходит к заднему крылу, чтобы дверь не перекрыла чушпана.
    pub fn camera(self, walking: Transform, behind: bool) -> Transform {
        let t = self.time;
        let door = self.door_seat();
        let target = if behind {
            let focus = self.focus().with_z(11. + self.cab().z);
            let eye = Vec3::new(-44., 81., 35.).lerp(Vec3::new(-22., 69., 31.), ease(t, 1., 2.6));
            // На другую сторону по дуге за кормой, не сквозь салон.
            let orbit = Quat::from_rotation_z(-2. * eye.y.atan2(-eye.x) * self.across());
            Transform::from_translation(orbit * door.mirror(eye) + self.cab()).looking_at(focus, Vec3::Z)
        } else {
            let (duck, pull, eye) = (self.duck(), self.reach(), self.eye());
            let handle = self.door().transform_point(door.mirror(HANDLE));
            let ahead = Vec3::new(1., 0., -0.19);
            let dash = (door.mirror(car::at(car::HELM) * SCALE + self.cab()) - eye).normalize_or(ahead);
            let dir = (handle - eye)
                .normalize_or(ahead)
                .lerp(dash, ease(t, 0.88, 1.55))
                .lerp(ahead, ease(t, 1.72, 2.17))
                .lerp(door.mirror(Vec3::new(0.54, 0.8, -0.44)), pull)
                .lerp(Vec3::new(0.9, 0.54, -0.38), self.tuck());
            let mut cam = Transform::from_translation(eye).looking_to(dir, Vec3::Z);
            cam.rotation *= Quat::from_rotation_z(door.side() * (0.11 * duck - 0.055 * pull));
            cam
        };
        let k = self.turn();
        Transform::from_translation(walking.translation.lerp(target.translation, k)).with_rotation(walking.rotation.slerp(target.rotation, k))
    }

    /// Кулаки привязаны к подвижным ручкам и ободу. Переводим точки в оси скелета
    /// до решения локтей, чтобы кисти не скользили при повороте корпуса. `helm` — насколько повёрнут руль,
    /// `own` — смотрим его глазами, видим грудь, лапы и ноги.
    #[allow(clippy::too_many_arguments)]
    pub fn pose(self, model: &Model, hat: Option<(usize, &Model)>, yaw: f32, clock: f32, seated_scale: f32, helm: f32, own: bool, arm: &Armed) -> (Transform, Pose) {
        // дёргает дверь — сидит, как сидел: ведёт его `jam`
        let t = self.time.min(self.duration());
        let (jam, knock) = self.jam();
        let k = self.turn();
        let entry = self.door_seat();
        let sign = entry.side();
        let passenger = entry == Seat::Passenger;
        let helm = if self.seat == Seat::Passenger { 0. } else { helm };
        let tuck = self.tuck();
        // Левая тянется к рулю первой, правой ещё отталкивается от сиденья.
        let grab = |side: f32| if side > 0. { ease(t, DURATION + 0.25, DURATION + 0.91) } else { ease(t, DURATION + 0.58, DURATION + TRANSFER) };
        let face = -1.25 * (1. - ease(t, 0.62, 1.53)) - 0.5 * self.duck();
        let run = ease(t, -AROUND, -AROUND + 0.23) * (1. - ease(t, -0.28, 0.));
        let mut walking = Quat::from_rotation_z(yaw - FRAC_PI_2);
        if run > 0. {
            let way = self.path(t + 0.16) - self.path(t - 0.16);
            walking = walking.slerp(Quat::from_rotation_z(way.to_angle() - FRAC_PI_2), run);
        }
        let rotation = walking.slerp(Quat::from_rotation_z(sign * face - FRAC_PI_2), k);
        let sat = self.sat();
        // Настоящему телу руль велик, а педали далеко. Своими глазами сидит крупнее: лапы и ноги достают почти не растягиваясь.
        // Высунулся целиться — обычного роста: прицел подогнан к глазу по нему.
        let seated = if own { sat * (1. - arm.lean) } else { 0. };
        let scale = (1. + (seated_scale - 1.) * ease(t, 1.19, 1.93)) * (1. + 0.22 * seated);
        // высунулся — привстал и подался к двери
        let rise = self.seat.mirror(RISE * METRE) * arm.lean;
        // За рулём откидывается на спинку. Срез шеи остаётся за глазом, внизу видно куртку и колени.
        let (back, loll, nod) = if own {
            let shift = model.behind().lerp(4.5, sat).lerp(1.6, seated);
            (rotation * Vec3::Y * shift * scale + Vec3::Z * 0.3 * seated, (0.8 * sat).lerp(1.1, seated) - 0.45 * tuck, 0.)
        } else {
            // Со стороны видна и голова. Прижимаемся к спинке, чтобы морда не вошла в обод.
            // Над тоннелем привстаём ниже, чтобы не задеть крышу.
            let rest = sat * (1. - arm.lean);
            (Vec3::new(0.9 * rest + 0.8 * tuck, 0., 0.75 * tuck), 0.36 * rest - 0.09 * tuck, -0.11 * rest)
        };
        let base = Transform::from_translation(self.position() + rise - back).with_rotation(rotation).with_scale(Vec3::splat(scale));
        // Стоит — лапа у окна лежит на нём, другая держит руль сверху. По дороге лапа приподнимается.
        let rest_on = ease(arm.rest, 0., 1.) * (1. - jam);
        let door = self.door();
        let local = |p: Vec3| rotation.inverse() * (p - base.translation) / scale;
        let axle = rotation.inverse() * car::wheel_at().rotation * Vec3::X;
        let slide = |side: f32| {
            // со стороны поворота перехватывают раньше
            let (slip, lift) = regrip(helm.abs(), if side * helm > 0. { 0.75 } else { 1.35 });
            (slip * helm.signum() - if side == sign { 0. } else { side * 0.35 * rest_on }, lift)
        };
        // настоящая кисть обхватывает обод, пока лапа на руле
        let hug = [-1., 1.].map(|side: f32| {
            let (slip, lift) = slide(side);
            let a = side * GRIP + slip;
            let up = rotation.inverse() * (rim(a - side * 0.05, 0.) - rim(a + side * 0.05, 0.)).normalize();
            let on = if side == sign { (ease(t, 2.87, 3.19) - jam) * (1. - rest_on) * (1. - arm.out) } else { ease(t, 1.68, 2.24) };
            (local(rim(a, lift) + self.cab()), Quat::from_mat3(&Mat3::from_cols(axle.cross(up), axle, up)), if passenger { grab(side) } else { on })
        });
        let hands = [-1., 1.].map(|side: f32| {
            let outer = side == sign;
            let (slip, lift) = slide(side);
            // Пассажир опирается на торпеду, затем опускает кулаки на колени.
            let wheel = local(rim(side * GRIP + slip, lift) + self.cab());
            let rest = if passenger { Vec3::new(-side * 3.2, 4.6, 4.8).lerp(wheel, grab(side)) } else { wheel };
            let ready = Vec3::new(-side * 4.8, 3., 6.8);
            let target = if !outer {
                if passenger {
                    let dash = local(car::at([0.44, 0.92, -0.21]) * SCALE + self.cab());
                    ready.lerp(dash, ease(t, 1.65, 2.13)).lerp(rest, ease(t, 2.34, 2.89))
                } else {
                    ready.lerp(rest, ease(t, 1.68, 2.24))
                }
            } else {
                let outside = local(door.transform_point(entry.mirror(HANDLE)));
                let inside = local(door.transform_point(entry.mirror(PULL)));
                outside.lerp(ready, ease(t, 0.72, 1.06)).lerp(inside, ease(t, 1.62, 2.22)).lerp(rest, ease(t, 2.87, 3.19) - jam)
            };
            let fist = Quat::from_axis_angle(axle, -slip) * Quat::from_rotation_x(0.34) * Quat::from_rotation_y(-side * 0.41);
            let grip = if outer {
                let bar = rotation.inverse() * door.rotation * Quat::from_rotation_z(-FRAC_PI_2) * Quat::from_rotation_y(sign * FRAC_PI_2);
                bar.slerp(fist, ease(t, 0.72, 1.06) - ease(t, 1.62, 2.22) + ease(t, 2.87, 3.19) - jam)
            } else {
                fist
            };
            if !outer {
                return (target, grip);
            }
            let lift = Vec3::Z * 5. * rest_on * (1. - rest_on);
            let target = target.lerp(local(self.seat.mirror(LEDGE + self.cab())), rest_on) + lift;
            let grip = grip.slerp(Quat::from_rotation_z(sign * 0.2) * Quat::from_rotation_y(sign * 1.4), rest_on);
            if arm.out <= 0. {
                return (target, grip);
            }
            // Ствол смотрит, куда целятся. Сидя держит его на вытянутой за окном, высунувшись — перед глазом.
            let gun = arm.gun.unwrap_or_default();
            let turn = Quat::from_rotation_z(self.limit(arm.look.x) - FRAC_PI_2)
                * Quat::from_rotation_x(arm.look.y.lerp(1.25, arm.tip) + arm.kick * 0.14 * (1. - 0.7 * arm.lean));
            let line = sight_line(gun);
            let sight = Vec3::new(0., (-line.x).max(8.5) - arm.kick, -line.y) + clay::HANDLE;
            let at = self.muzzle(0., arm.look.x).lerp(self.muzzle(1., arm.look.x) + turn * sight * scale, arm.lean);
            (target.lerp(local(at), arm.out), grip.slerp(rotation.inverse() * turn, arm.out))
        });
        let (mut hands, mut hug) = (hands, hug);
        for ((h, r), &(to, k)) in hands.iter_mut().zip(&mut hug).zip(&arm.reach) {
            (h.0, r.2) = (h.0.lerp(local(to), k), r.2 * (1. - k));
        }
        let pull = ease(t, 1.85, 2.29) * (1. - ease(t, 2.35, 2.95)) + jam * 0.7 + knock * 0.6;
        // целится — грудь доворачивается к цели, остальное добирает шея
        let aside = self.limit(arm.look.x);
        let twist = (aside * 0.4).clamp(-0.9, 0.9) * arm.out;
        let turn = (helm * 0.26).clamp(-0.75, 0.75).lerp((aside - twist).clamp(-1.3, 1.3), arm.out);
        let step_over = |delay: f32| ease(t, DURATION + delay, DURATION + delay + 0.78);
        let feet = (seated > 0.).then(|| {
            let end = PEDALS + self.cab();
            let targets = [-1., 1.].map(|side: f32| {
                // По очереди переносит ноги над тоннелем. Левая раньше таза, правая следом.
                let delay = if side > 0. { 0. } else { 0.44 };
                let k = step_over(delay);
                let step = entry.mirror(end).lerp(end, k) + Vec3::Z * (4. * k * (1. - k) * 3.2);
                local(step) - Vec3::X * side * 3.8
            });
            (targets, seated)
        });
        let drive = Drive {
            hands,
            rim: hug,
            lean: Quat::from_rotation_y(-0.32 * sign * pull - TILT * sign * arm.lean) * Quat::from_rotation_z(twist + 0.34 * tuck) * Quat::from_rotation_x(-0.1 - 0.63 * self.duck() + loll),
            look: Quat::from_rotation_z(0.46 * sign * pull + turn + 0.18 * tuck) * Quat::from_rotation_x(0.35 * self.duck() + nod + arm.look.y * arm.out) * Quat::from_rotation_y(TILT * 0.8 * sign * arm.lean),
            wind: 1.1 * ease(t, 1.18, 1.78),
            feet,
            gun: arm.gun.map(|_| usize::from(sign > 0.)),
        };
        let rest = model.frame(clay::IDLE, clock);
        let step = |start: f32| ease(t, start, start + 0.17) * (1. - ease(t, start + 0.17, start + 0.35));
        let mut knees = [0.25 * step(0.04) + 0.28 * step(0.81) + ease(t, 1.22, 1.73), 0.32 * step(0.48) + 0.33 * step(1.09) + ease(t, 1.68, 2.23)];
        if passenger {
            knees.reverse();
            // Со стороны ступни ведёт сгиб колена, своими глазами они привязаны к полу.
            if !own {
                for (knee, delay) in knees.iter_mut().zip([0.44, 0.]) {
                    let k = step_over(delay);
                    *knee += 0.35 * 4. * k * (1. - k);
                }
            }
        }
        let mut pose = model.board(hat, |_| Quat::IDENTITY, rest, &drive, knees);
        if k < 1. {
            let idle = model.pose(hat, |_| Quat::IDENTITY, &[(clay::IDLE, rest, 1. - run), (clay::RUN, model.frame(clay::RUN, clock), run)], None);
            pose = model.rise(&idle, &Transform::IDENTITY, &pose, &Transform::IDENTITY, k);
        }
        pose.lid = clay::blink(clock);
        (base, pose)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parking_views_follow_the_same_entry_and_reverse() {
        for seat in Seat::BOTH {
            for body in car::Body::ALL { check_entry(seat, body); }
        }
    }

    #[test]
    fn both_cameras_follow_the_driver_across_the_cabin() {
        for body in car::Body::ALL {
            let cab = body.cab() * METRE;
            let from = Seat::Passenger.outside() + cab.truncate();
            let mut e = Entry::new(from, body);
            let walking = Transform::from_translation(from.extend(14.5)).looking_to(Vec3::Y, Vec3::Z);
            let cameras = |e: Entry| [false, true].map(|behind| e.camera(walking, behind));
            let mut prev = cameras(e);
            for i in 1..=270 {
                e.advance(false, 1. / 60.);
                let now = cameras(e);
                if i < 192 {
                    let passenger = Entry { seat: Seat::Passenger, ..e };
                    assert_eq!(e.position(), passenger.position());
                    assert_eq!(e.door(), passenger.door());
                    assert_eq!(now, cameras(passenger));
                } else {
                    assert_eq!(e.angle(), 0.);
                    assert!(now[0].translation.distance(e.position()) < 18.);
                    assert!(now[1].translation.distance(e.position()) > 45.);
                    for (j, (was, at)) in prev.into_iter().zip(now).enumerate() {
                        assert!(was.translation.distance(at.translation) < [0.6, 5.][j], "{body:?} {i} {j}: рывок камеры");
                        assert!(was.rotation.angle_between(at.rotation) < 0.09, "{body:?} {i} {j}: скачок взгляда");
                    }
                }
                prev = now;
            }
            assert!(e.seated() && e.door_seat() == Seat::Driver);
            assert!(e.position().distance(SEAT + cab) < 0.001);
        }
    }

    fn check_entry(seat: Seat, body: car::Body) {
        let cab = body.cab() * METRE;
        let from = seat.outside() + cab.truncate();
        let mut entry = Entry { seat, ..Entry::new(from, body) };
        let walking = Transform::from_translation(from.extend(14.5)).looking_to(seat.mirror(Vec3::NEG_Y), Vec3::Z);
        for i in 0..=192 {
            entry.time = DURATION * i as f32 / 192.;
            let eyes = entry.camera(walking, false);
            let back = entry.camera(walking, true);
            assert!(eyes.rotation.is_finite() && back.rotation.is_finite());
            assert!(eyes.translation.z > 9. && eyes.translation.z < 23. + cab.z);
            if entry.time >= 0.5 {
                assert!(back.translation.distance(entry.position()) > 35.);
                assert!(back.forward().dot((entry.position().with_z(11. + cab.z) - back.translation).normalize()) > 0.95);
            }
            // Между осью корпуса и полотном остаётся место и на замахе, и у порога.
            let door = entry.door();
            let p = door.rotation.inverse() * (entry.position() - door.translation);
            let closest = Vec2::new(p.x.clamp(car::POST * METRE - HINGE.x, 0.), 0.);
            assert!(p.truncate().distance(closest) > 6., "door at {}", entry.time);
            if i == 0 || i == 192 {
                assert!(entry.door().transform_point(seat.mirror(HANDLE)).distance(seat.mirror(HINGE + HANDLE + cab)) < 0.001);
            }
            entry.exiting = true;
            assert_eq!(eyes, entry.camera(walking, false));
            entry.exiting = false;
        }
        assert!(entry.position().distance(seat.mirror(SEAT + cab)) < 0.001);
        assert!(entry.camera(walking, false).forward().x > 0.95);
    }
}
