//! Бампер и пуск. Один и тот же луч проверяет точку захвата для симуляции и подсказки.
use super::*;

/// Контакты под капотом, в осях Газели.
pub(super) const TERMINALS: Vec3 = Vec3::new(1.66, -0.56, 0.93);
/// Узкая металлическая накладка между резиновыми кромками бампера.
const BAR: f32 = van::TAIL - 0.128;
const RUN: f32 = SPEED * SPRINT / METRE;
const LANES: [f32; 3] = [-0.48, 0., 0.48];

pub(super) fn bar(k: u8) -> Vec3 {
    Vec3::new(BAR, LANES[k as usize], 0.437)
}

pub(super) fn palms(k: u8) -> [Vec3; 2] {
    [-0.13, 0.13].map(|side| bar(k) + Vec3::new(-0.018, side, 0.))
}

fn feet(k: u8) -> Vec2 {
    bar(k).truncate() - Vec2::X * 0.41
}

impl Run {
    /// Снимки для проверки игры от первого лица и со стороны.
    pub(super) fn stage_push(&mut self, watch: bool) {
        let v = &mut self.van;
        (v.on, v.vel, v.hand, v.dead) = (false, Vec2::ZERO, true, true);
        let p = if watch { Vec2::new(-4.35, 1.45) } else { Vec2::new(-2.95, 0.) };
        self.crew[0] = Mate::new(true, Stand::Ground, v.world(p), v.yaw);
        self.crew[0].look = self.gaze(0, bar(1) + Vec3::Z * if watch { 0.21 } else { 0. });
        if watch {
            for (i, k) in [(1, 0), (2, 2)] {
                if let Some(m) = self.crew.get_mut(i) {
                    *m = Mate::new(true, Stand::Ground, self.van.world(feet(k)), self.van.yaw);
                    self.brace(i, k);
                }
            }
        }
    }

    /// На узкой стоянке сзади может оказаться столб, а при разгрузке — открытая створка.
    fn blocked_bumper(&self, k: u8) -> bool {
        let at = feet(k);
        let q = self.van.world(at);
        self.road.near(q, crew::R).any(|s| s.what != road::What::Branch && s.push(q, crew::R).is_some())
            || (2..4).any(|j| {
                let (f, d) = (&van::FRAMES[j], self.van.doors[j]);
                if !d.on || d.angle < 0.15 {
                    return false;
                }
                let (along, delta) = (f.along(d.angle), at - f.hinge);
                (delta - along * delta.dot(along).clamp(0., f.long)).length_squared() < (crew::R + 0.05).powi(2)
            })
    }

    /// Пересечение с плоскостью заднего бампера. Луч выше отдаём створке,
    /// даже если пятки стоят вплотную. У оторванной двери бампер остаётся.
    pub(super) fn bumper(&self, i: usize) -> Option<(crew::Hop, Vec3)> {
        let m = &self.crew[i];
        if m.stand != Stand::Ground || !m.m.ground || m.grip.is_some() || self.ware(i).is_some_and(Ware::big) {
            return None;
        }
        let (eye, look) = self.eye(i);
        let gaze = look_dir(look);
        if gaze.x <= 0.01 || eye.x >= BAR {
            return None;
        }
        let far = (BAR - eye.x) / gaze.x;
        let at = eye + gaze * far;
        if far > 1.55 || at.y.abs() > 0.86 || !(0.32..0.54).contains(&at.z) {
            return None;
        }
        (0..LANES.len() as u8)
            .filter(|&k| {
                !self.holds(Hold::Bumper(k))
                    && self.van.flow(feet(k)).length() <= RUN
                    && self.van.world(feet(k)).distance_squared(m.pos) < 1.4 * 1.4
                    && !self.blocked_bumper(k)
            })
            .min_by(|&a, &b| (bar(a).y - at.y).abs().total_cmp(&(bar(b).y - at.y).abs()))
            .map(|k| (crew::Hop::Push(k), bar(k)))
    }

    pub(super) fn brace(&mut self, i: usize, k: u8) {
        let m = &mut self.crew[i];
        (m.grip, m.firm, m.work, m.vel) = (Some(Hold::Bumper(k)), true, 0., Vec2::ZERO);
        // Разные места начинают шаг с разной ноги.
        m.m = Moves { ground: true, ..default() };
        m.m.gait.phase = k as f32 / 3.;
        self.say(Fx::Grab(i as u8));
    }

    /// При 10 км/ч толкающий уже переходит на бег. Оставляем немного
    /// скорости в запасе, чтобы можно было одному добежать до кабины.
    pub(super) fn shove(&self, its: &[Intent]) -> Vec2 {
        let mut thrust = 0.;
        for (m, it) in self.crew.iter().zip(its) {
            let Some(Hold::Bumper(k)) = m.grip else { continue };
            if !m.on || m.down || m.stand != Stand::Ground || !m.m.ground || it.jump {
                continue;
            }
            let at = feet(k);
            if self.van.world(at).distance_squared(m.pos) < 0.24 * 0.24 {
                let speed = self.van.flow(at).length();
                thrust += it.mv.y.clamp(0., 1.) * ((3.1 - speed) / 0.55).clamp(0., 1.);
            }
        }
        Vec2::X * thrust
    }

    /// Держится за своё место и переставляет ноги за машиной. Быстрее бега
    /// удержаться нельзя. Отдельно считаем переступание под нагрузкой на ручнике.
    pub(super) fn push_step(&mut self, i: usize, k: u8, it: &Intent, dt: f32) -> bool {
        let m = &self.crew[i];
        let goal = self.van.world(feet(k));
        let shift = goal - m.pos;
        let speed = self.van.flow(feet(k)).length();
        let blocked = self.blocked_bumper(k);
        if it.mv.y < -0.15 || it.jump || speed > RUN || shift.length() > 1.45 || blocked {
            self.release(i);
            if speed > RUN || blocked {
                self.say(Fx::Slip(i as u8));
            }
            return false;
        }
        let m = &mut self.crew[i];
        let ahead = dir(self.van.yaw);
        let step = shift.clamp_length_max(RUN * dt);
        m.pos += step;
        (m.vel, m.pace) = (Vec2::ZERO, step / dt);
        m.work += (it.mv.y.clamp(0., 1.) - m.work).clamp(-6. * dt, 6. * dt);
        let stride = if speed < 0.7 && m.work > 0. { ahead * 0.7 * m.work * dt } else { step };
        let was = m.m.gait.phase;
        m.m.stride(stride * METRE, ahead, dt);
        let now = m.m.gait.phase;
        m.m.sink = 1. + m.work * (0.9 + 0.55 * (now * TAU * 2.).cos_x());
        // На подъёме Газель может катиться назад, тогда фаза идёт на убыль.
        if m.work > 0.3 && (now < 0.5) != (was < 0.5) {
            self.say(Fx::Step(i as u8, moves::Beat::Land));
            if (now - was).abs() > 0.5 {
                self.say(Fx::Creak(self.van.hand));
            }
        }
        true
    }

    pub(super) fn ignition(&mut self, i: usize) {
        let mut events = vec![];
        if !self.van.crank(&mut events) && events.is_empty() {
            self.say(Fx::Choke);
        }
        for c in events {
            self.say(Fx::Van(c));
        }
        // Одна попытка на нажатие: удержание ключа после щелчка не заведёт
        // фургон само собой, когда несколько секунд спустя его разгонят.
        self.release(i);
    }
}
