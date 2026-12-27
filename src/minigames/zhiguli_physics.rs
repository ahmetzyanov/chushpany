//! Движение в гонке и на парковке. Для каждой оси отдельно считаем нагрузку,
//! сколько сцепления уходит на тягу или торможение и сколько остаётся на поворот.
use super::{Car, CarBody, Pedals, dir, mix, sign, wrap};
use crate::common::Exact;
use bevy::prelude::Vec2;

/// Игровые настройки. Мощность в Вт, максимальная сила на старте в Н.
/// База 2,42 м совпадает с расположением колёс у всех четырёх кузовов.
pub(super) struct Handling {
    pub mass: f32,
    pub inertia: f32,
    /// Расстояние от центра масс до задней оси и высота центра масс.
    pub rear: f32,
    height: f32,
    power: f32,
    pull: f32,
    /// Доля тяги передней оси. Остальное получает задняя.
    front_drive: f32,
    /// Сцепление на асфальте, доля на траве, зацеп передних колёс и склонность к заносу.
    pub grip: f32,
    grass: f32,
    bite: f32,
    slide: f32,
    /// Скорость перекладки руля, предельный угол на малой скорости, сила рабочих тормозов.
    pub response: f32,
    lock: f32,
    pub brake: f32,
    /// Лобовое сопротивление.
    drag: f32,
}

pub(super) const BASE: f32 = 2.42;

impl Car {
    #[rustfmt::skip]
    pub(super) fn handling(&self) -> &'static Handling {
        match self.body() {
            // Лёгкая «шестёрка» охотно уходит в занос под газом.
            CarBody::Zhiguli => &Handling {
                mass: 1050., inertia: 1500., rear: 1.24, height: 0.52,
                power: 80_000., pull: 7600., front_drive: 0.,
                grip: 1.10, grass: 0.62, bite: 1.12, slide: 0.30,
                response: 1., lock: 0.62, brake: 1., drag: 1.7,
            },
            // Высокая кабина над передней осью. Мягкая подвеска, большой выворот на парковке.
            CarBody::Bukhanka => &Handling {
                mass: 1760., inertia: 2980., rear: 1.36, height: 0.81,
                power: 112_000., pull: 10_200., front_drive: 0.,
                grip: 1.04, grass: 0.73, bite: 1.045, slide: 0.21,
                response: 0.76, lock: 0.66, brake: 0.88, drag: 3.25,
            },
            // Тяжёлая маршрутка. Тянет на прямой, но ей нужно больше места на торможение и разворот.
            CarBody::Gazelle => &Handling {
                mass: 2180., inertia: 4260., rear: 1.27, height: 0.72,
                power: 162_000., pull: 11_400., front_drive: 0.,
                grip: 1.02, grass: 0.54, bite: 1.015, slide: 0.16,
                response: 0.64, lock: 0.49, brake: 0.80, drag: 3.4,
            },
            // Постоянный полный привод. Тяга делится до ограничения сцеплением каждой оси.
            CarBody::Niva => &Handling {
                mass: 1240., inertia: 1670., rear: 1.29, height: 0.61,
                power: 85_000., pull: 9200., front_drive: 0.5,
                grip: 1.09, grass: 0.82, bite: 1.09, slide: 0.12,
                response: 1.22, lock: 0.58, brake: 0.96, drag: 2.25,
            },
        }
    }
}

impl Handling {
    pub fn max_steer(&self, v: f32) -> f32 {
        (0.15 + 30. / (v * v).max(1.)).min(0.62) * (self.lock / 0.62)
    }

    /// Податливость при ударе. Сила в углу ещё и раскручивает кузов.
    pub fn give(&self, at: Vec2, n: Vec2) -> f32 {
        let arm = at.perp_dot(n);
        1. / self.mass + arm * arm / self.inertia
    }

    /// Силы вдоль передних (x) и задних (y) колёс. На ручнике сцепление выжато.
    fn drive(&self, speed: f32, gas: f32, hand: bool, h: f32) -> Vec2 {
        if hand {
            return Vec2::ZERO;
        }
        let force = if gas > 0. {
            gas * (self.power / speed.abs().max(1.)).min(self.pull)
        } else if gas < 0. {
            gas * 3600. * (self.pull / 7600.)
        } else {
            -sign(speed) * (speed.abs() * self.mass * 0.4 / h).min(500. * (self.mass / 1050.))
        };
        Vec2::new(self.front_drive, 1. - self.front_drive) * force
    }
}

/// Боковая сила шины: пик на ~12°, дальше срыв.
pub(super) fn tyre(x: f32) -> f32 {
    (1.45 * (8.5 * x).atan2_x(1.)).sin_x()
}

impl Car {
    pub fn drives_front(&self) -> bool {
        self.handling().front_drive > 0.
    }

    /// Во сколько раз быстрее дороги крутятся колёса. Ручник блокирует только задние.
    pub fn wheel_rates(&self) -> Vec2 {
        let spin = self.rally_burn.unwrap_or_else(|| {
            let front = if self.drives_front() { self.skid.min(self.burn) } else { 0. };
            Vec2::new(front, self.slip)
        });
        Vec2::new(1. + spin.x, if self.pedals.hand { 0. } else { 1. + spin.y })
    }

    fn steer_wheels(&mut self, wheel: f32, v: f32, assist: f32, h: f32) {
        // Руки крутят руль не мгновенно, обратно быстрее. Помощь при заносе доворачивает по ходу.
        let spec = self.handling();
        let hands = if wheel * self.wheel <= 0. { 7.5 } else { 4.2 } * spec.response * h;
        self.wheel += (wheel - self.wheel).clamp(-hands, hands);
        let want = (self.wheel * spec.max_steer(v) + assist * self.beta).clamp(-0.8, 0.8);
        let rate = 4.5 * spec.response * h;
        self.steer += (want - self.steer).clamp(-rate, rate);
    }

    fn suspension(&mut self, h: f32) {
        let lean = Vec2::new((-self.acc.y * 0.011).clamp(-0.12, 0.12), (self.acc.x * 0.009).clamp(-0.09, 0.09));
        let roll = self.handling().height / 0.52;
        self.lean = self.lean.lerp(lean * roll, (h * 8. / roll).min(1.));
    }

    /// На парковке остановившаяся машина остаётся на месте даже на уклоне.
    /// Колёса всё ещё можно повернуть, а подвеска распрямляется после торможения.
    pub fn rest(&mut self, wheel: f32, h: f32) {
        (self.beta, self.burn, self.slip, self.skid, self.acc) = Default::default();
        if self.wheel != 0. || self.steer != 0. || wheel != 0. {
            self.steer_wheels(wheel, 0., 0., h);
        }
        if self.lean.length_squared() > 1e-12 {
            self.suspension(h);
        } else {
            self.lean = Vec2::ZERO;
        }
    }

    pub fn step(&mut self, u: Pedals, h: f32) {
        let spec = self.handling();
        let (mass, weight, rear) = (spec.mass, spec.mass * 9.81, spec.rear);
        let front = BASE - rear;
        let (nose, f, l, v, assist) = self.steer(u.wheel, h);
        let mu = if self.off() { spec.grip * spec.grass } else { spec.grip };
        // Газ нагружает заднюю ось, торможение — переднюю.
        let shift = (mass * self.acc.x * spec.height / BASE).clamp(-weight * 0.22, weight * 0.22);
        let (nf, nr) = (weight * rear / BASE - shift, weight * front / BASE + shift);
        let against = (u.gas < 0. && f > 0.4) || (u.gas > 0. && f < -0.4);
        let (brake, gas) = if against { (u.gas.abs().min(1.) * spec.brake, 0.) } else { (0., u.gas) };
        let drive = spec.drive(f, gas, u.hand, h);

        // На передней оси и тяга, и боковая сила направлены по повёрнутым колёсам.
        let turn = dir(self.steer);
        let side = l + front * self.spin;
        let (ff, fs) = (f * turn.x + side * turn.y, -f * turn.y + side * turn.x);
        let cap = mu * nf;
        let need = drive.x - sign(ff) * (brake * weight * 0.62).min(cap * 0.95).min(ff.abs() * mass * 0.5 / h);
        let fx = need.clamp(-cap, cap);
        let front_spin = (drive.x.abs() / cap - 1.).max(0.);
        let used = fx / cap;
        let room = (1. - used * used).max(0.05).sqrt();
        let fy = -tyre(fs.atan2_x(ff.abs().max(1.2))) * mu * spec.bite * nf * room;
        let fy = sign(fy) * fy.abs().min(fs.abs() * mass * 0.4 / h);

        // Сзади при срыве тяга оставляет меньше сцепления на поворот.
        let rl = l - rear * self.spin;
        let cap = mu * mix(1.22, 0.96, spec.slide) * nr;
        let (rx, ry, rear_spin) = if u.hand {
            let s = f.hypot_x(rl).max(1e-6);
            let k = (mu * nr * 0.62).min(s * mass * 0.4 / h);
            (-f / s * k, -rl / s * k, 0.)
        } else {
            let need = drive.y - sign(f) * (brake * weight * 0.3).min(f.abs() * mass * 0.4 / h);
            let spin = (need.abs() / cap - 1.).max(0.);
            let rx = need.clamp(-cap, cap);
            let used = rx / cap;
            let room = (mix(0.9, 0.36, spec.slide) - 0.1 * spin.min(1.)).max((1. - used * used).max(0.).sqrt());
            let y = -tyre(rl.atan2_x(f.abs().max(1.2))) * cap * room;
            (rx, sign(y) * y.abs().min(rl.abs() * mass * 0.4 / h), spin)
        };

        // Сопротивление качению зависит от массы, воздуха — от кузова.
        let (soft, stiff) = if self.off() { (48., 260.) } else { (1.9, 110.) };
        let drag = if v > 0.01 { ((soft * v + stiff * v.min(1.)) * (mass / 1050.) + spec.drag * v * v) / v } else { 0. };
        let lateral = fx * turn.y + fy * turn.x;
        let force = Vec2::new(fx * turn.x - fy * turn.y + rx - drag * f, lateral + ry - drag * l);
        let moment = front * lateral - rear * ry;
        self.advance(nose, force / mass, moment, assist, gas == 0. && u.gas.abs() < 0.1, h);
        let loose = ((rl.abs() - 1.6) / 3.).clamp(0., 1.);
        self.burn = if gas != 0. { front_spin.max(rear_spin) } else { 0. };
        self.slip = loose.max(if u.hand && v > 2. { 0.8 } else { 0. }).max(if v < 14. { (rear_spin * 1.1).min(1.) } else { 0. });
        self.skid = ((fs.abs() - 2.4) / 3.).max(front_spin).clamp(0., 1.);
    }

    pub(super) fn steer(&mut self, wheel: f32, h: f32) -> (Vec2, f32, f32, f32, f32) {
        let nose = dir(self.yaw);
        let (f, l) = (self.vel.dot(nose), nose.perp_dot(self.vel));
        let v = self.vel.length();
        self.beta = if v > 2. && f > 0. { l.atan2_x(f) } else { 0. };
        // При парковочном развороте центр масс идёт немного боком даже без заноса.
        // Включаем помощь плавно между 4 и 10 м/с, чтобы сохранить выворот каждой модели.
        let assist = 0.8 * ((v - 4.) / 6.).clamp(0., 1.);
        self.steer_wheels(wheel, v, assist, h);
        (nose, f, l, v, assist)
    }

    pub(super) fn advance(&mut self, nose: Vec2, a: Vec2, moment: f32, assist: f32, coasting: bool, h: f32) {
        let v = self.vel.length();
        let spec = self.handling();
        // За пределом заноса помощь придерживает корму, чтобы на клавишах машину не разворачивало.
        let wild = sign(self.beta) * (self.beta.abs() - mix(0.05, 0.5, spec.slide)).max(0.);
        let calm = if self.beta.abs() > mix(0.03, 0.35, spec.slide) && self.spin * self.beta < 0. { self.spin * 1.6 } else { 0. };
        let hold = assist * spec.inertia * (wild * 9. - calm);
        self.acc = self.acc.lerp(a, (h * 9.).min(1.));
        self.vel += (nose * a.x + nose.perp() * a.y) * h;
        self.spin += (moment + hold) / spec.inertia * h;
        self.spin *= 1. - (if v < 1. { 6. } else { 0.35 } * h).min(1.);
        if v < 0.25 && coasting {
            self.vel *= 0.8;
            self.spin *= 0.8;
        }
        self.pos += self.vel * h;
        self.yaw = wrap(self.yaw + self.spin * h);
        self.suspension(h);
    }
}

#[cfg(test)]
mod tests {
    use super::super::ROAD;
    use super::*;
    const H: f32 = 1. / 120.;
    const GAS: Pedals = Pedals { wheel: 0., gas: 1., hand: false };

    fn drive(car: &mut Car, pedals: Pedals, ticks: usize) {
        car.pedals = pedals;
        for _ in 0..ticks {
            car.step(pedals, H);
        }
    }

    /// На старте ещё нет бокового скольжения, так что повернуть машину может
    /// только тяга на вывернутых передних колёсах. Проверяем и задний ход.
    #[test]
    fn only_niva_drives_both_axles() {
        for body in CarBody::ALL {
            for gas in [0.5, -0.5] {
                let mut c = Car::put(body.with_seed(91), Vec2::ZERO, 0.);
                let spec = c.handling();
                let forces = spec.drive(0., gas, false, H);
                assert!(forces.y * gas > 0.);
                if body == CarBody::Niva {
                    assert_eq!(forces.x, forces.y);
                } else {
                    assert_eq!(forces.x, 0.);
                }
                let u = Pedals { wheel: 1., gas, hand: false };
                drive(&mut c, Pedals { hand: true, ..u }, 60);
                assert_eq!((c.vel, c.spin, c.wheel_rates()), (Vec2::ZERO, 0., Vec2::X));
                drive(&mut c, u, 1);
                let forward = (forces.x * c.steer.cos_x() + forces.y) * H / spec.mass;
                assert!((c.vel.x - forward).abs() < 1e-6);
                assert_eq!(c.spin * gas > 0., body == CarBody::Niva);
                assert_eq!(c.vel.y * gas > 0., body == CarBody::Niva);
            }
        }
    }

    /// С одинаковыми педалями и рулём должны отличаться реальные траектории, а не только таблица настроек.
    #[test]
    fn four_chassis_have_distinct_handling() {
        let [sedan, van, bus, niva] = CarBody::ALL.map(|body| {
            let mut c = Car::put(body.with_seed(17), Vec2::ZERO, 0.);
            let mut grass = c.clone();
            grass.lane = ROAD + 1.;
            drive(&mut grass, GAS, 120);
            assert_eq!(grass.wheel_rates().x > 1., body == CarBody::Niva);
            drive(&mut c, GAS, 120);
            let speed = c.vel.x;
            let mut turn = c.clone();
            drive(&mut turn, Pedals { wheel: 1., ..GAS }, 12);
            let steer = turn.steer;
            drive(&mut turn, Pedals { wheel: 1., ..GAS }, 48);
            assert!(turn.yaw > 0. && turn.yaw < 1.6 && turn.vel.is_finite(), "{body:?}");
            c.reposition(Vec2::ZERO, 0.);
            c.vel.x = 18.;
            for _ in 0..480 {
                drive(&mut c, Pedals { gas: -1., ..GAS }, 1);
                if c.vel.x <= 0.4 {
                    break;
                }
            }
            assert!(c.vel.x <= 0.4 && c.pos.x > 0.);
            println!("{body:?}: за секунду {speed:.2} м/с, на траве {:.2}, руль {steer:.3}, поворот {:.3}, тормозной путь {:.2}", grass.vel.x, turn.yaw, c.pos.x);
            (speed, grass.vel.x, steer, c.pos.x)
        });
        assert!(niva.0 > sedan.0 && sedan.0 > van.0 && van.0 > bus.0);
        assert!(niva.1 > sedan.1 * 1.3 && niva.1 > van.1 && niva.1 > bus.1);
        assert!(niva.2 > sedan.2 && sedan.2 > van.2 && van.2 > bus.2);
        assert!(sedan.3 < niva.3 && niva.3 < van.3 && van.3 < bus.3);
    }

    #[test]
    fn parking_turn_is_tightest_in_bukhanka_and_widest_in_gazelle() {
        let [sedan, van, bus, niva] = CarBody::ALL.map(|body| {
            let mut c = Car::put(body.with_seed(0), Vec2::ZERO, 0.);
            drive(&mut c, Pedals { wheel: 1., hand: true, ..GAS }, 60);
            // Половина поперечного смещения при развороте на 180° даёт радиус задней оси.
            for _ in 0..1200 {
                let gas = if c.vel.length() < 3. { 0.5 } else { 0. };
                drive(&mut c, Pedals { gas, wheel: 1., hand: false }, 1);
                if c.yaw < 0. {
                    break;
                }
            }
            assert!(c.yaw < -3., "{body:?}");
            println!("{body:?}: радиус разворота {:.2} м", c.pos.y * 0.5);
            c.pos.y * 0.5
        });
        assert!(van < sedan && sedan < niva && niva < bus, "{sedan} {van} {bus} {niva}");
    }

    #[test]
    fn tuning_does_not_change_handling() {
        for body in CarBody::ALL {
            let [a, b] = [0, 0x3fff].map(|seed| {
                let mut c = Car::put(body.with_seed(seed), Vec2::ZERO, 0.);
                drive(&mut c, GAS, 240);
                drive(&mut c, Pedals { wheel: -0.7, ..GAS }, 60);
                drive(&mut c, Pedals { hand: true, ..GAS }, 20);
                (c.pos, c.vel, c.yaw, c.spin, c.lean)
            });
            assert_eq!(a, b);
        }
    }
}
