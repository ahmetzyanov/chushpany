//! Посадка в левую переднюю дверь. Всё в осях машины (+X вперёд, +Y влево, +Z вверх).
//! В симуляции храним только исходную точку, время и направление. Дверь, силуэт и обе
//! камеры берут один и тот же кадр, в том числе сразу после подключения зрителя.
use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

use crate::clay::{self, Drive, Model, Pose};
use crate::minigames::zhiguli::view::regrip;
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
/// Где кулаки держат руль, когда он стоит прямо.
pub const GRIP: f32 = 1.2;

/// Правое плечо от глаза, в осях чушпана: настолько ниже, чтобы и при самом широком угле обзора остаться под кадром.
pub const SHOULDER: Vec3 = Vec3::new(3.8, 0., -13.);

pub const DURATION: f32 = 3.2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub from: Vec2,
    pub time: f32,
    pub exiting: bool,
}

fn ease(t: f32, start: f32, end: f32) -> f32 {
    let k = ((t - start) / (end - start)).clamp(0., 1.);
    k * k * (3. - 2. * k)
}

impl Entry {
    pub fn new(from: Vec2) -> Self {
        Self { from, time: 0., exiting: false }
    }

    pub fn seated(self) -> bool {
        !self.exiting && self.time >= DURATION
    }

    /// Повторное нажатие принимаем, когда дверь захлопнулась. На выходе играем назад.
    pub fn advance(&mut self, take: bool, dt: f32) -> bool {
        if take && self.seated() {
            self.exiting = true;
        }
        self.time = (self.time + if self.exiting { -dt } else { dt }).clamp(0., DURATION);
        self.exiting && self.time == 0.
    }

    pub fn position(self) -> Vec3 {
        let t = self.time;
        // Шаг к ручке, шаг назад вместе с дверью, затем через порог и вниз на подушку.
        let at = self
            .from
            .extend(LOW)
            .lerp(Vec3::new(-6., 24., LOW), ease(t, 0., 0.46))
            .lerp(Vec3::new(-9., 33., LOW), ease(t, 0.48, 0.92))
            .lerp(Vec3::new(-1., 20., 0.), ease(t, 1.02, 1.64))
            .lerp(SEAT, ease(t, 1.55, 2.28));
        let step = ease(t, 1.26, 1.84) * (1. - ease(t, 1.84, 2.28));
        at + Vec3::Z * (3.1 * step - 0.45 * ease(t, 2.18, 2.31) * (1. - ease(t, 2.31, 2.54)))
    }

    pub fn door(self) -> Transform {
        // Лапа тянет дверь за собой уже при опускании на сиденье.
        let open = ease(self.time, 0.5, 1.18) * (1. - 0.70 * ease(self.time, 1.76, 2.33) - 0.30 * ease(self.time, 2.33, 2.93));
        Transform::from_translation(HINGE).with_rotation(Quat::from_rotation_z(-1.24 * open))
    }

    fn duck(self) -> f32 {
        ease(self.time, 1.18, 1.85) * (1. - ease(self.time, 1.87, 2.43))
    }

    fn turn(self) -> f32 {
        ease(self.time, 0., 0.48)
    }

    /// Тянется за дверью, чтобы захлопнуть.
    fn reach(self) -> f32 {
        ease(self.time, 1.96, 2.32) * (1. - ease(self.time, 2.55, 3.18))
    }

    fn eye(self) -> Vec3 {
        let (duck, pull) = (self.duck(), self.reach());
        let seated = car::at(car::EYE) * SCALE - SEAT;
        self.position() + (Vec3::Z * 14.5).lerp(seated, ease(self.time, 1.86, 2.54)) + Vec3::new(1.8 * duck, 1.3 * pull, -3. * duck - 0.7 * pull)
    }

    /// Из глаз следим за ручкой, ныряем под крышу, переводим взгляд с двери на дорогу.
    /// Со стороны камера отходит к заднему крылу, чтобы дверь не перекрыла чушпана.
    pub fn camera(self, walking: Transform, behind: bool) -> Transform {
        let t = self.time;
        let pos = self.position();
        let target = if behind {
            let focus = pos.lerp(SEAT, 0.32).with_z(11.);
            let eye = Vec3::new(-44., 81., 36.).lerp(Vec3::new(-22., 69., 24.), ease(t, 1., 2.6));
            Transform::from_translation(eye).looking_at(focus, Vec3::Z)
        } else {
            let (duck, pull, eye) = (self.duck(), self.reach(), self.eye());
            let handle = self.door().transform_point(HANDLE);
            let ahead = Vec3::new(1., 0., -0.19);
            let wheel = (car::at(car::HELM) * SCALE - eye).normalize_or(ahead);
            let dir = (handle - eye)
                .normalize_or(ahead)
                .lerp(wheel, ease(t, 0.88, 1.55))
                .lerp(ahead, ease(t, 1.72, 2.17))
                .lerp(Vec3::new(0.54, 0.8, -0.44), pull);
            let mut cam = Transform::from_translation(eye).looking_to(dir, Vec3::Z);
            cam.rotation *= Quat::from_rotation_z(0.11 * duck - 0.055 * pull);
            cam
        };
        let k = self.turn();
        Transform::from_translation(walking.translation.lerp(target.translation, k)).with_rotation(walking.rotation.slerp(target.rotation, k))
    }

    /// Кулаки привязаны к подвижным ручкам и ободу. Переводим точки в оси скелета
    /// до решения локтей, чтобы кисти не скользили при повороте корпуса. `helm` — насколько повёрнут руль,
    /// `own` — смотрим его глазами: видны одни рукава.
    pub fn pose(self, model: &Model, hat: Option<(usize, &Model)>, yaw: f32, clock: f32, seated_scale: f32, helm: f32, own: bool) -> (Transform, Pose) {
        let t = self.time;
        let k = self.turn();
        let face = -1.25 * (1. - ease(t, 0.62, 1.53)) - 0.5 * self.duck();
        let rotation = Quat::from_rotation_z(yaw - FRAC_PI_2).slerp(Quat::from_rotation_z(face - FRAC_PI_2), k);
        let scale = 1. + (seated_scale - 1.) * ease(t, 1.19, 1.93);
        let base = Transform::from_translation(self.position()).with_rotation(rotation).with_scale(Vec3::splat(scale));
        let door = self.door();
        let local = |p: Vec3| rotation.inverse() * (p - base.translation) / scale;
        let hands = [-1., 1.].map(|side: f32| {
            // со стороны поворота перехватывают раньше
            let (slip, lift) = regrip(helm.abs(), if side * helm > 0. { 0.75 } else { 1.35 });
            let slip = slip * helm.signum();
            let rim = local(rim(side * GRIP + slip, lift));
            let ready = Vec3::new(-side * 4.8, 3., 6.8);
            let target = if side < 0. {
                ready.lerp(rim, ease(t, 1.68, 2.24))
            } else {
                let outside = local(door.transform_point(HANDLE));
                let inside = local(door.transform_point(PULL));
                outside.lerp(ready, ease(t, 0.72, 1.06)).lerp(inside, ease(t, 1.62, 2.22)).lerp(rim, ease(t, 2.87, 3.19))
            };
            let axle = rotation.inverse() * car::wheel_at().rotation * Vec3::X;
            let fist = Quat::from_axis_angle(axle, -slip) * Quat::from_rotation_x(0.34) * Quat::from_rotation_y(-side * 0.41);
            let grip = if side > 0. {
                let bar = rotation.inverse() * door.rotation * Quat::from_rotation_z(-FRAC_PI_2) * Quat::from_rotation_y(FRAC_PI_2);
                bar.slerp(fist, ease(t, 0.72, 1.06) - ease(t, 1.62, 2.22) + ease(t, 2.87, 3.19))
            } else {
                fist
            };
            (target, grip)
        });
        let pull = ease(t, 1.85, 2.29) * (1. - ease(t, 2.35, 2.95));
        let drive = Drive {
            hands,
            lean: Quat::from_rotation_y(-0.32 * pull) * Quat::from_rotation_x(-0.1 - 0.63 * self.duck()),
            look: Quat::from_rotation_z(0.46 * pull + (helm * 0.26).clamp(-0.75, 0.75)) * Quat::from_rotation_x(0.35 * self.duck()),
            wind: 1.1 * ease(t, 1.18, 1.78),
        };
        let rest = model.frame(clay::IDLE, clock);
        let step = |start: f32| ease(t, start, start + 0.17) * (1. - ease(t, start + 0.17, start + 0.35));
        let knees = [0.25 * step(0.04) + 0.28 * step(0.81) + ease(t, 1.22, 1.73), 0.32 * step(0.48) + 0.33 * step(1.09) + ease(t, 1.68, 2.23)];
        let mut pose = model.board(hat, |_| Quat::IDENTITY, rest, &drive, knees);
        if k < 1. {
            let idle = model.pose(hat, |_| Quat::IDENTITY, &[(clay::IDLE, rest, 1.)], None);
            pose = model.rise(&idle, &Transform::IDENTITY, &pose, &Transform::IDENTITY, k);
        }
        if own {
            model.sleeves(&mut pose, [1., -1.].map(|side| local(self.eye() + rotation * (SHOULDER * Vec3::new(side, 1., 1.)))));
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
        let from = Vec2::new(-7., 29.);
        let mut entry = Entry::new(from);
        let walking = Transform::from_translation(from.extend(14.5)).looking_to(Vec3::NEG_Y, Vec3::Z);
        for i in 0..=192 {
            entry.time = DURATION * i as f32 / 192.;
            let eyes = entry.camera(walking, false);
            let back = entry.camera(walking, true);
            assert!(eyes.rotation.is_finite() && back.rotation.is_finite());
            assert!(eyes.translation.z > 9. && eyes.translation.z < 23.);
            if entry.time >= 0.5 {
                assert!(back.translation.distance(entry.position()) > 35.);
                assert!(back.forward().dot((entry.position().with_z(11.) - back.translation).normalize()) > 0.95);
            }
            // Между осью корпуса и полотном остаётся место и на замахе, и у порога.
            let door = entry.door();
            let p = door.rotation.inverse() * (entry.position() - door.translation);
            let closest = Vec2::new(p.x.clamp(car::POST * METRE - HINGE.x, 0.), 0.);
            assert!(p.truncate().distance(closest) > 6., "door at {}", entry.time);
            if i == 0 || i == 192 {
                assert!(entry.door().transform_point(HANDLE).distance(HINGE + HANDLE) < 0.001);
            }
            entry.exiting = true;
            assert_eq!(eyes, entry.camera(walking, false));
            entry.exiting = false;
        }
        assert!(entry.position().distance(SEAT) < 0.001);
        assert!(entry.camera(walking, false).forward().x > 0.95);
    }
}
