//! Руки экипажа. У каждого одна исходящая связь, но в момент передачи могут держать две разные лапы.
use super::*;

impl Run {
    /// Сквозь закрытый борт не достать даже до зацепера: его место тоже записано в осях кузова.
    pub(super) fn can_touch(&self, i: usize, j: usize) -> bool {
        let (a, b) = (&self.crew[i], &self.crew[j]);
        let (from, to) = (self.spot(i), self.spot(j));
        if !a.on || !b.on || self.table.seated(i) || self.table.seated(j) || from.distance_squared(to) > 5. || self.walled(from, to) {
            return false;
        }
        if [a.stand, b.stand].contains(&Stand::Roof) {
            return a.stand == b.stand || [a.stand, b.stand].contains(&Stand::Ladder);
        }
        let inside = |s| matches!(s, Stand::Seat(_) | Stand::Aboard);
        if inside(a.stand) == inside(b.stand) {
            return true;
        }
        let (inner, outer) = if inside(a.stand) { (a, b) } else { (b, a) };
        if let Stand::Hang(k) = outer.stand {
            return self.van.doors[k as usize].open()
                && match inner.stand {
                    Stand::Seat(s @ 0..2) => s == k,
                    _ => k >= 2,
                };
        }
        let p = if outer.rides() { outer.pos } else { self.van.local(outer.pos) };
        self.reachable(inner.pos, p)
    }

    /// Новая связь не может замкнуть цепочку и не обрывает прежний хват при промахе.
    pub(super) fn can_grab(&self, i: usize, j: usize) -> bool {
        if matches!(self.crew[j].stand, Stand::Seat(_)) || self.crew[i].stand == Stand::Seat(0) {
            return false;
        }
        if self.crew.iter().enumerate().filter(|(k, m)| *k != i && m.on && m.grip == Some(Hold::Mate(j as u8))).count() >= 2 {
            return false;
        }
        let mut end = j;
        for _ in 0..self.crew.len() {
            if end == i {
                return false;
            }
            let Some(Hold::Mate(next)) = self.crew[end].grip else { return true };
            end = next as usize;
        }
        false
    }

    pub(super) fn help(&mut self, i: usize, j: usize, grip: Hold, dt: f32) {
        if !self.can_touch(i, j) || self.spot(i).distance(self.spot(j)) > REACH * 1.2 {
            return self.release(i);
        }
        if let Hold::Heal(_) = grip {
            if !self.crew[j].down {
                return self.release(i);
            }
            let pharmacy = self.road.pharmacy(self.spot(j));
            let kit = self.medkit(i);
            if !pharmacy && kit.is_none() {
                self.crew[i].work = 0.;
                return;
            }
            self.crew[i].work += dt / HEAL;
            if self.crew[i].work + 1e-6 < 1. {
                return;
            }
            if let Some(k) = kit.filter(|_| !pharmacy) {
                self.things[k as usize].at = At::Gone;
                let m = &mut self.crew[i];
                m.item = m.item.filter(|&x| x != k);
                m.bag.iter_mut().filter(|s| **s == Some(k)).for_each(|s| *s = None);
            }
            self.crew[j].down = false;
            // Двое лечили одновременно — у второго аптечка остаётся.
            for n in 0..self.crew.len() {
                if self.crew[n].grip == Some(grip) {
                    self.release(n);
                }
            }
        } else {
            let (me, him) = (self.crew[i].stand, self.crew[j].stand);
            if me != Stand::Aboard || !matches!(him, Stand::Ground | Stand::Hang(2..)) {
                self.crew[i].work = 0.;
                return;
            }
            self.crew[i].work += dt / PULL;
            if self.crew[i].work + 1e-6 < 1. {
                return;
            }
            self.release(i);
            // При втягивании не размыкаем следующую руку, если она ещё достаёт до товарища.
            let next = self.crew[j].grip.filter(|h| matches!(h, Hold::Mate(_)));
            self.release(j);
            self.climb(j, self.crew[i].pos + Vec2::X * 0.1);
            self.crew[j].grip = next;
        }
        self.say(Fx::Grab(j as u8));
    }

    /// E одновременно отпускает обе страхующие лапы. При входе с подножки это же нажатие переводит внутрь.
    pub(super) fn escape(&mut self, j: usize) -> bool {
        let mut held = false;
        for i in 0..self.crew.len() {
            if self.crew[i].grip == Some(Hold::Mate(j as u8)) {
                self.release(i);
                held = true;
            }
        }
        if held && matches!(self.crew[j].grip, Some(Hold::Bumper(_))) {
            self.release(j);
        }
        held && !(matches!(self.crew[j].stand, Stand::Hang(_)) && matches!(self.hop(j), Some((Hop::In(_), _))))
    }

    /// Обе стороны ощущают натяжение. Считаем в общей системе координат после шага:
    /// у стоящего на полу скорость записана относительно фургона, у бегущего — относительно дороги.
    pub(super) fn tethers(&mut self, dt: f32) {
        for i in 0..self.crew.len() {
            let Some(Hold::Mate(j)) = self.crew[i].grip else { continue };
            let j = j as usize;
            let delta = self.spot(i) - self.spot(j);
            let far = delta.length();
            let arriving = self.crew[i].work > 0. && self.crew[j].stand == Stand::Aboard;
            // На лестнице можно уйти вверх из досягаемости, не сделав ни шага в сторону.
            let shoulder = |n: usize| self.eye(n).0.z - 0.3 * self.crew[n].tall();
            let high = shoulder(i) - shoulder(j);
            if arriving || !self.can_grab(i, j) || !self.can_touch(i, j) || far * far + high * high > 1.9 * 1.9 {
                self.release(i);
                continue;
            }
            let speed = |m: &Mate| {
                if m.rides() { self.van.flow(m.pos) + turn(m.pace, self.van.yaw) } else { m.pace + m.vel }
            };
            let relative = speed(&self.crew[i]) - speed(&self.crew[j]);
            let n = delta.normalize_or_zero();
            // Зацепера на подножке уже держит сама машина. Пока они едут вместе,
            // руки могут вытянуться навстречу. Дистанция до петли сама по себе
            // не должна всё время стаскивать спасателя с пола через проём.
            let supported = |m: &Mate| matches!(m.stand, Stand::Ladder | Stand::Hang(_) | Stand::Seat(_));
            let slack = if self.crew[i].rides() && supported(&self.crew[j]) { 1.35 } else { 0.54 };
            let stretch = (far - slack).max(0.);
            let jerk = relative.dot(n);
            if stretch > 0. && jerk > 8. {
                self.release(i);
                self.say(Fx::Slip(i as u8));
                continue;
            }
            if stretch == 0. {
                continue;
            }
            let impulse = n * ((stretch * 65. + jerk * 9.).clamp(0., 48.) * dt);
            if !supported(&self.crew[i]) {
                let pull = if self.crew[i].rides() { turn(impulse, -self.van.yaw) } else { impulse };
                self.crew[i].vel -= pull * 0.36;
            }
            if !supported(&self.crew[j]) {
                let pull = if self.crew[j].rides() { turn(impulse, -self.van.yaw) } else { impulse };
                self.crew[j].vel += pull;
            }
        }
    }
}
