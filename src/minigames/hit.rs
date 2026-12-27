//! Общая геометрия выстрела. В симуляции нет зависимости от скина и частоты отрисовки.
use super::moves::{Footwork, Moves, RAISE, compress, rotation, stance};
use crate::{
    common::{Exact, Trail, Weapon},
    net::proto::{R, W},
};
use bevy::prelude::*;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(crate) struct Capsule {
    pub a: Vec3,
    pub b: Vec3,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(crate) struct Target {
    feet: Vec3,
    ahead: Vec2,
    low: f32,
    lean: f32,
    tilt: f32,
    grip: f32,
    form: [f32; 4],
    gait: Footwork,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Head,
    Body,
    Leg,
    Arm,
}

/// Колено и середина стопы правой ноги, восемь равноотстоящих фаз RUN.
/// Левая повторяет цикл через пол-оборота. Координаты усреднены по общему ригу
/// всех 12 моделей, включая расширение шага в Model::posed.
const RUN: [(Vec3, Vec3); 8] = [
    (Vec3::new(1.3, 2., 4.2), Vec3::new(1.4, 3.6, 1.3)),
    (Vec3::new(1.8, 2., 3.9), Vec3::new(1.5, 2.3, 1.1)),
    (Vec3::new(1.7, 1.8, 3.5), Vec3::new(1.5, 0.9, 1.2)),
    (Vec3::new(1.9, 1.5, 4.5), Vec3::new(1.7, 0., 2.2)),
    (Vec3::new(2.2, 1.1, 6.2), Vec3::new(1.8, -0.4, 3.7)),
    (Vec3::new(2.2, 1., 6.4), Vec3::new(1.7, 0., 3.6)),
    (Vec3::new(2.2, 0.5, 7.2), Vec3::new(1.7, 0.7, 5.)),
    (Vec3::new(1.7, 2., 6.8), Vec3::new(1.4, 3.4, 4.)),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Contact {
    pub t: f32,
    pub head: bool,
}

impl Capsule {
    /// Луч с единичным направлением. Сначала проверяем точку старта, затем
    /// обе сферы и боковую поверхность между ними. Вдоль оси хватит сфер.
    pub fn enter(self, from: Vec3, dir: Vec3) -> Option<f32> {
        let v = self.b - self.a;
        let len = v.length();
        let axis = v.normalize_or_zero();
        let p = from - self.a;
        let r2 = self.radius * self.radius;
        if (p - axis * p.dot(axis).clamp(0., len)).length_squared() <= r2 {
            return Some(0.);
        }
        let mut best = f32::INFINITY;
        // Через векторное произведение: нет вычитания двух квадратов дальности.
        let entry = |p: Vec3, d: Vec3| {
            let dd = d.length_squared();
            let gap = r2 * dd - p.cross(d).length_squared();
            if dd <= 1e-10 || gap < 0. {
                return None;
            }
            let t = (-p.dot(d) - gap.sqrt()) / dd;
            (t >= 0.).then_some(t)
        };
        for end in [p, p - v] {
            if let Some(t) = entry(end, dir) {
                best = best.min(t);
            }
        }
        if len > 0. {
            let along = dir.dot(axis);
            let z = p.dot(axis);
            if let Some(t) = entry(p - axis * z, dir - axis * along)
                && (0. ..=len).contains(&(z + t * along))
            {
                best = best.min(t);
            }
        }
        best.is_finite().then_some(best)
    }
}

impl Target {
    pub fn runner(at: Vec2, low: f32) -> Self {
        Self::running(at, low, Vec2::Y, Footwork::default())
    }

    pub fn running(at: Vec2, low: f32, ahead: Vec2, gait: Footwork) -> Self {
        Self { feet: at.extend(0.), ahead, low, gait, ..default() }
    }

    pub fn player(feet: Vec3, look: Vec2, m: &Moves, weapon: Option<Weapon>) -> Self {
        let eye = Vec2::new(look.x.cos_x(), look.x.sin_x());
        let k = (m.run / RAISE).clamp(0., 1.);
        let run = k * k * (3. - 2. * k);
        let grip = match weapon {
            None | Some(Weapon::Knife) => 0.,
            Some(Weapon::Pistol) => 1. - run,
            _ => 1.,
        };
        let tilt = if weapon.is_some() { (look.y.sin_x() * 0.35).lerp(-0.12, run) } else { 0. };
        Self { feet, ahead: m.facing(eye), low: m.low(), lean: m.lean, tilt, grip, form: m.form, gait: m.gait }
    }

    /// Оси модели — вправо, вперёд, вверх. Сначала ставим суставы, затем
    /// применяем общий с отрисовкой наклон, сжатие и поворот в мир.
    pub fn capsules(self) -> [(Part, Capsule); 13] {
        use Part::*;
        let (mut base, bend, [face, grip]) = stance(self.form, self.lean);
        base.rotation *= rotation(Vec3::X, self.tilt);
        let walk = (1. - self.form.iter().sum::<f32>()).max(0.);
        let low = self.low * walk;
        let go = self.gait.strength * walk;
        compress(&mut base, Vec3::ZERO, low, self.form);
        let world = |p: Vec3| {
            let v = base.transform_point(p);
            self.feet + self.ahead.rotate(Vec2::new(v.y, -v.x)).extend(v.z)
        };
        let cap = |part, a, b, radius| {
            let point = |p| {
                world(match part {
                    Head => face.transform_point(p),
                    Arm => grip.transform_point(p),
                    _ => p,
                })
            };
            (part, Capsule { a: point(a), b: point(b), radius })
        };
        let [slide, dive, belly, _] = self.form;
        let tuck = low + slide + dive + belly;
        let phase = self.gait.phase * std::f32::consts::TAU;
        let swing = phase.cos_x();
        let bob = go * (1. - low) * (0.4 + 0.4 * (phase * 2.).cos_x());
        let upper = Vec3::new(0., go * (1.4 - self.grip) - 0.65 * low, bob - 1.15 * low);
        let head = upper + Vec3::Z * 13.;
        // Передняя часть морды уже черепа. Отдельная капсула не расширяет затылок и виски.
        let skull = cap(Head, head, head + Vec3::Y * 0.85, 4.5 - 1.1 * tuck);
        let nose = cap(Head, head + Vec3::new(0., 3., -0.3), head + Vec3::new(0., 5.8, -0.6), 2.05 - 0.45 * tuck);
        let pelvis = Vec3::new(0., -0.65 * low, 6.25 - 0.45 * low + bob);
        let body = cap(Body, pelvis, upper + Vec3::Z * 8., 3.55 - 0.85 * tuck);
        let hip = rotation(Vec3::Z, self.gait.hip * go);
        let side = |i: usize| {
            let sign = if i == 0 { 1. } else { -1. };
            let mirror = |p: Vec3| p.with_x(p.x * sign);
            let at = self.gait.phase * 8.;
            let j = (at as usize % RUN.len() + i * 4) % RUN.len();
            let (a, b) = RUN[j];
            let (c, d) = RUN[(j + 1) % RUN.len()];
            let stride = swing * sign * go;
            let root = Vec3::new(1.65, 0., 4.8 + bob).lerp(Vec3::new(1.65, -0.8, 3.), low);
            let knee = Vec3::new(2.35, 1., 3.).lerp(a.lerp(c, at.fract()), go).lerp(Vec3::new(3.1, 0.9 + stride, 3.7), low);
            let foot = Vec3::new(2.85, 0.85, 1.15).lerp(b.lerp(d, at.fract()), go).lerp(Vec3::new(3., 1.1 + stride, 1.4 + go), low);
            // Оба сгиба идут вокруг поперечной оси бедра, как в Model::posed.
            let axis = Vec3::new(1., -0.26, -0.06).normalize();
            let thigh = rotation(axis, bend[i].x);
            let shin = rotation(axis, bend[i].x + bend[i].y);
            let joint = root + thigh * (knee - root);
            let toe = joint + shin * (foot - knee);
            let leg = |p| hip * mirror(p);
            let thigh = cap(Leg, leg(root), leg(joint), 1.48 - 0.26 * low);
            let sole = |p| leg(toe + shin * p);
            let foot =
                cap(Leg, sole(Vec3::new(-0.15, -1.1, -0.35)), sole(Vec3::new(0.35, 1.55, -0.35)), 1.25 - 0.18 * low - 0.15 * go);
            let shin = cap(Leg, leg(joint), leg(toe), 1.42 - 0.24 * low - 0.18 * go);

            // Свободные руки идут в противофазе с ногами. При хвате проверяем
            // плечо и предплечье до кисти включительно, ствол в цель не входит.
            let free = [
                Vec3::new(2.65, 0.3, 8.5),
                Vec3::new(4.4, -0.4 - stride, 7.2 + 1.8 * go),
                Vec3::new(4.2, 1.8 - 2. * stride, 5.8 + 2. * go),
            ];
            let held = if i == 0 {
                [Vec3::new(2.6, -0.6, 8.5), Vec3::new(4.15, -0.2, 6.2), Vec3::new(3.4, 3.25, 5.4)]
            } else {
                [Vec3::new(-2.5, 1.4, 8.3), Vec3::new(-1.5, 3.5, 7.), Vec3::new(0.7, 5.9, 6.3)]
            };
            let [shoulder, elbow, hand] = std::array::from_fn(|j| upper + mirror(free[j]).lerp(held[j], self.grip));
            let arm = cap(Arm, shoulder, elbow, 1.52 - 0.25 * tuck);
            let forearm = cap(Arm, elbow, hand, 1.42 - 0.25 * tuck);
            [thigh, shin, foot, arm, forearm]
        };
        let [right_thigh, right_shin, right_foot, right_arm, right_forearm] = side(0);
        let [left_thigh, left_shin, left_foot, left_arm, left_forearm] = side(1);
        [
            skull,
            body,
            nose,
            right_thigh,
            right_shin,
            left_thigh,
            left_shin,
            right_arm,
            right_forearm,
            left_arm,
            left_forearm,
            right_foot,
            left_foot,
        ]
    }

    pub fn intersect(self, from: Vec3, dir: Vec3) -> Option<Contact> {
        self.capsules()
            .into_iter()
            .filter_map(|(part, cap)| cap.enter(from, dir).map(|t| Contact { t, head: part == Part::Head }))
            .min_by(|a, b| a.t.total_cmp(&b.t))
    }

    /// Нож по-прежнему ограничен расстоянием до тела, а не до края сферы.
    pub fn within(self, eye: Vec3, reach: f32) -> bool {
        self.feet.truncate().distance(eye.truncate()) < reach
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct History(VecDeque<Target>);

impl History {
    /// Запись до движения, индекс совпадает с Trail и net::lag.
    pub fn record(&mut self, pose: Target) {
        if self.0.front().is_some_and(|prev| prev.feet.distance(pose.feet) > 40.) {
            self.0.clear();
        }
        self.0.push_front(pose);
        self.0.truncate(Trail::MAX_LAG as usize + 1);
    }

    pub fn seen(&self, lag: u8, now: Target) -> Target {
        if lag == 0 { now } else { self.0.get(lag as usize).or(self.0.back()).copied().unwrap_or(now) }
    }

    pub fn save(&self, w: &mut W) {
        w.u8(self.0.len() as u8);
        for pose in &self.0 {
            let Target { feet, ahead, low, lean, tilt, grip, form, gait } = *pose;
            for value in [feet.x, feet.y, feet.z, ahead.x, ahead.y, low, lean, tilt, grip].into_iter().chain(form) {
                w.f32(value);
            }
            gait.save(w);
        }
    }

    pub fn load(r: &mut R) -> Option<Self> {
        let n = r.u8()?;
        if n > Trail::MAX_LAG + 1 {
            return None;
        }
        let mut history = Self::default();
        for _ in 0..n {
            let mut f = || r.f32();
            let pose = Target {
                feet: Vec3::new(f()?, f()?, f()?),
                ahead: Vec2::new(f()?, f()?),
                low: f()?,
                lean: f()?,
                tilt: f()?,
                grip: f()?,
                form: [f()?, f()?, f()?, f()?],
                gait: Footwork::load(r)?,
            };
            history.0.push_back(pose);
        }
        Some(history)
    }
}

/// Для отладки оставляем позу у луча даже при промахе.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Trace {
    pub from: Vec3,
    pub to: Vec3,
    pub target: Option<Target>,
    pub blocked: bool,
}

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Trace>();
}

impl Trace {
    pub fn new(from: Vec3, to: Vec3, blocked: bool, victim: Option<usize>, mut poses: impl Iterator<Item = (usize, Target)>) -> Self {
        let target = if let Some(i) = victim {
            poses.find(|p| p.0 == i).map(|p| p.1)
        } else {
            let dir = (to - from).normalize_or_zero();
            let len = from.distance(to);
            let gap = |p: &Target| {
                p.capsules()
                    .into_iter()
                    .flat_map(|(_, cap)| {
                        [cap.a, cap.b].map(|end| {
                            let along = (end - from).dot(dir).clamp(0., len);
                            (from + dir * along).distance(end) - cap.radius
                        })
                    })
                    .fold(f32::INFINITY, f32::min)
            };
            poses.map(|p| p.1).min_by(|a, b| gap(a).total_cmp(&gap(b)))
        };
        Self { from, to, target, blocked }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_surface_including_caps_grazes_and_inside() {
        let cap = Capsule { a: Vec3::Z * 4., b: Vec3::Z * 12., radius: 4. };
        let at = Vec3::new(-60., 0., 8.);
        assert_eq!(cap.enter(at, Vec3::X), Some(56.));
        assert_eq!(cap.enter(at.with_y(4.), Vec3::X), Some(60.));
        assert_eq!(cap.enter(at.with_y(4.01), Vec3::X), None);
        assert_eq!(cap.enter(Vec3::Z * 20., -Vec3::Z), Some(4.));
        assert_eq!(cap.enter(Vec3::Z * 6., Vec3::X), Some(0.));
        assert_eq!(cap.enter(at, -Vec3::X), None);
        // У ближайшей к оси точки луч уже выше головы, но в сферу он успел войти.
        let t = Target::runner(Vec2::X * 15., 0.);
        let dir = Vec3::new(15., 0., 3.04).normalize();
        let hit = t.intersect(Vec3::Z * 14.5, dir).unwrap();
        assert!(hit.head && hit.t * dir.x < 15.);
    }

    #[test]
    fn side_shots_follow_head_and_cover() {
        let m = Moves { form: [0., 0., 1., 0.], dir: Vec2::X, ..default() };
        let target = Target::player(Vec3::ZERO, Vec2::ZERO, &m, Some(Weapon::Ak));
        let shot = |x, z| target.intersect(Vec3::new(x, -60., z), Vec3::Y);
        assert!(shot(8., 3.6).unwrap().head);
        assert!(!shot(-4., 2.5).unwrap().head);
        assert!(shot(0., 10.).is_none());
        let low = Target::runner(Vec2::X * 40., 1.);
        assert!(low.intersect(Vec3::Z * 11.5, Vec3::X).is_none());
        assert!(low.intersect(Vec3::Z * 8., Vec3::X).unwrap().head);
        let raised = Target::player(Vec3::Z * 16., Vec2::ZERO, &Moves::default(), None);
        assert!(raised.intersect(Vec3::ZERO, Vec3::X).is_none());
    }

    #[test]
    fn slide_dive_lean_and_height_follow_the_same_facing() {
        let feet = Vec3::new(15., 25., 9.);
        for (k, x, z) in [(0, -2.9, 7.28), (1, 6.73, 6.46), (2, 7.3, 4.67), (3, 0., 13.)] {
            let mut m = Moves { dir: Vec2::Y, ..default() };
            m.form[k] = 1.;
            let t = Target::player(feet, Vec2::X * std::f32::consts::FRAC_PI_2, &m, Some(Weapon::Ak));
            let point = feet + Vec3::new(0., x, z);
            let [(_, head), _, (_, nose), ..] = t.capsules();
            assert!(head.a.distance(point) < 0.02, "{k} {:?} {point:?}", head.a);
            assert!(nose.b.y > head.a.y + 4. && nose.b.z > feet.z + nose.radius);
            assert!(t.intersect(point - Vec3::X * 20., Vec3::X).unwrap().head);
        }
        let leaning = Target::player(feet, Vec2::ZERO, &Moves { lean: 1., ..default() }, None);
        let side = feet + Vec3::new(-60., -6., 13.);
        assert!(leaning.intersect(side, Vec3::X).unwrap().head);
        assert!(Target::player(feet, Vec2::ZERO, &default(), None).intersect(side, Vec3::X).is_none());
    }

    #[test]
    fn two_legs_have_a_clear_gap_and_independent_contacts() {
        for ahead in [Vec2::Y, Vec2::X, Vec2::new(0.6, -0.8)] {
            for low in [0., 1.] {
                let target = Target::running(Vec2::ZERO, low, ahead, default());
                let shoot = |x: f32, z: f32| target.intersect((-ahead * 40. - ahead.perp() * x).extend(z), ahead.extend(0.));
                for z in [0.3, 0.9, if low == 0. { 2.55 } else { 1.05 }] {
                    assert_eq!(shoot(0., z), None, "между ног, {low} {z}");
                    for side in [-1., 1.] {
                        assert!(!shoot(side * 3.2, z).unwrap().head);
                    }
                }
                assert!(shoot(5.6, 0.8).is_none());
            }
        }
    }

    #[test]
    fn only_the_face_extends_the_headshot_in_front() {
        let target = Target::player(Vec3::ZERO, Vec2::ZERO, &Moves::default(), Some(Weapon::Pistol));
        let side = |x, z| target.intersect(Vec3::new(x, -40., z), Vec3::Y);
        assert!(side(7.3, 12.4).unwrap().head);
        assert!(side(-7.3, 12.4).is_none());
        assert!(side(7.3, 15.).is_none());
        assert!(!side(6.4, 6.3).unwrap().head);
        assert!(side(9., 6.3).is_none());
        // Концы стопы выступают за обе стороны голени.
        for x in [-1., 3.2] {
            assert!(!side(x, 0.8).unwrap().head);
        }
        let runner = Target::runner(Vec2::ZERO, 0.);
        for x in [-5., 5.] {
            assert!(!runner.intersect(Vec3::new(x, -40., 6.), Vec3::Y).unwrap().head);
        }
    }

    #[test]
    fn steps_switch_support_and_rewind_with_the_rest_of_the_pose() {
        let step = |phase| Target::running(Vec2::ZERO, 0., Vec2::Y, Footwork { phase, strength: 1., hip: 0. });
        let right = step(0.);
        let left = step(0.5);
        let shoot = |target: Target, x| target.intersect(Vec3::new(x, -40., 1.), Vec3::Y);
        assert!(shoot(right, 1.5).is_some() && shoot(right, -1.5).is_none());
        assert!(shoot(left, 1.5).is_none() && shoot(left, -1.5).is_some());
        let mut history = History::default();
        history.record(right);
        history.record(left);
        let mut bytes = W::default();
        history.save(&mut bytes);
        let recovered = History::load(&mut R(&bytes.0)).unwrap();
        assert_eq!(shoot(recovered.seen(1, left), 1.5), shoot(right, 1.5));
        assert!(shoot(recovered.seen(0, left), 1.5).is_none());
    }

    #[test]
    fn limbs_stay_connected_through_each_pose_and_stride() {
        for i in 0..15 {
            let mut m = Moves::default();
            if i == 1 {
                m.sink = 5.;
            }
            if (2..=5).contains(&i) {
                m.form[i - 2] = 1.;
            }
            if i == 6 {
                m.lean = 1.;
            }
            if i >= 7 {
                m.gait = Footwork { phase: (i - 7) as f32 / 8., strength: 1., hip: 0. };
            }
            let parts = Target::player(Vec3::ZERO, Vec2::ZERO, &m, Some(Weapon::Pistol)).capsules();
            for [a, b] in [[3, 4], [5, 6], [7, 8], [9, 10]] {
                assert_eq!(parts[a].1.b, parts[b].1.a);
            }
            for [shin, foot] in [[4, 11], [6, 12]] {
                let p = parts[shin].1.b;
                assert_eq!(parts[foot].1.enter(p, Vec3::Z), Some(0.));
            }
        }
    }

    #[test]
    fn history_keeps_whole_pose_at_each_latency_and_survives_join() {
        let mut h = History::default();
        let poses = (0..=15)
            .map(|i| {
                let m = Moves { lean: i as f32 / 15., sink: i as f32 / 3., ..default() };
                Target::player(Vec3::new(i as f32, 0., i as f32), Vec2::X * (i as f32 * 0.1), &m, Some(Weapon::Ak))
            })
            .collect::<Vec<_>>();
        for &p in &poses {
            h.record(p);
        }
        let now = Target::runner(Vec2::ZERO, 0.);
        for ms in [0, 50, 100, 150, 250, 300] {
            let lag = (ms * 60 / 1000) as u8;
            assert_eq!(h.seen(lag, now), if lag == 0 { now } else { poses[15 - lag.min(15) as usize] });
        }
        let mut w = W::default();
        h.save(&mut w);
        assert_eq!(History::load(&mut R(&w.0)), Some(h.clone()));
        let next = Target::runner(Vec2::splat(180.), 0.);
        h.record(next);
        assert_eq!(h.seen(12, now), next);
    }
}
