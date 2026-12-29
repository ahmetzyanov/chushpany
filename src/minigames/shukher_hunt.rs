//! Одна и та же проверка видимости для ботов, фонаря и мухобойки.
use super::*;

#[derive(Clone, Default)]
pub(super) struct Role {
    pub hunter: bool,
    pub swing: f32,
    /// Когда снова можно бить.
    ready: f32,
    paw: DashQueue,
    pub beam: f32,
    pub copy: Option<(Vec3, Prop)>,
    spent: bool,
    caught: f32,
    captures: usize,
    pub moving: bool,
}

impl Market {
    // Под прилавком можно достать предмет низким ударом. Оба луча
    // обрываются о стены, в том числе о стенку самого прилавка.
    fn sees(&self, from: Vec3, at: Vec3, height: f32) -> bool {
        [14., 4.].into_iter().any(|h| {
            let eye = from + Vec3::Z * h;
            let delta = at + Vec3::Z * (height * 0.55) - eye;
            !self.blocks.iter().any(|b| b.intersect(eye, delta, 1., 0.) < 1.)
        })
    }
}

impl Visitor {
    fn reaches(&self, at: Vec3, range: f32, cosine: f32) -> bool {
        let d = at - self.at;
        let flat = d.truncate();
        d.length_squared() < range * range && (flat.length_squared() < 36. || flat.dot(self.face) >= cosine * flat.length())
    }
}

impl Walk {
    pub(super) fn remaining(&self) -> usize {
        self.visitors.iter().filter(|v| !v.role.hunter).count()
    }

    pub(super) fn events(&mut self, last: f32, sound: &mut MessageWriter<Sfx>) {
        if last < self.hide && self.time >= self.hide {
            sound.write(Sfx::Go);
        }
        if last < self.departure - 2. && self.time >= self.departure - 2. {
            sound.write(Sfx::Honk);
        }
        if last < self.departure && self.time >= self.departure {
            self.leave();
        }
        // Снимок места шума не следует за сбежавшим игроком.
        let beat = |t: f32| ((t - self.hide).max(0.) / 15.) as u32;
        if beat(self.time) > beat(last) {
            self.pulse = Some((self.time, self.visitors.iter().filter(|v| !v.role.hunter).map(|v| v.at).collect()));
        }
    }

    fn leave(&mut self) {
        let map = Arc::make_mut(&mut self.map);
        let (blocks, goods, lamps) = map.parked;
        map.blocks.truncate(blocks);
        map.goods.truncate(goods);
        map.lamps.truncate(lamps);
        map.streets();
    }

    pub(super) fn truck(&self) -> Option<Block> {
        let t = self.time - self.departure;
        if !(0. ..2.2).contains(&t) {
            return None;
        }
        let x = t * t * 78.;
        Some(Block { lo: Vec3::new(x - 52., -19., 0.), hi: Vec3::new(x + 62., 19., 43.) })
    }

    // Водитель сгоняет зазевавшихся к ближайшему свободному месту у обочины.
    // Не оставляем камеру в кузове и не переносим игрока сквозь прилавок.
    pub(super) fn clear_lane(&mut self) {
        let Some(truck) = self.truck() else { return };
        for v in &mut self.visitors {
            if let Some((at, p)) = v.role.copy
                && truck.overlaps(at, p.size())
            {
                v.role.copy = None;
            }
            if !truck.overlaps(v.at, v.size()) {
                continue;
            }
            let side = if v.at.y < 0. { -1. } else { 1. };
            let y = 20. + v.size().y * 0.5;
            let spots = (0..12).flat_map(|n| [n as f32 * 5., n as f32 * -5.]).flat_map(|dx| [side, -side].map(move |s| (dx, y * s)));
            if let Some(p) = spots.map(|(dx, y)| Vec3::new(v.at.x + dx, y, 0.)).find(|&p| self.map.free(p, v.size())) {
                v.at = p;
                v.up = 35.;
                v.grounded = false;
            }
        }
    }

    pub(super) fn play(&mut self, i: usize, it: Intent, effects: &mut Effects) -> Option<Sfx> {
        let v = &mut self.visitors[i];
        let now = self.time;
        v.role.moving = it.mv != Vec2::ZERO || !v.grounded;
        if !v.role.hunter {
            if it.action
                && !v.role.spent
                && v.grounded
                && let Some(prop) = v.mask
            {
                v.role.spent = true;
                v.role.copy = Some((v.at, prop));
                return Some(Sfx::Click);
            }
            return None;
        }
        if now < self.hide || effects.has(i, Effect::Stun) {
            return None;
        }
        let flash = it.ads && (v.role.beam == 0. || now >= v.role.beam + 6.);
        if flash {
            v.role.beam = now + 1.4;
        }
        if v.role.beam > now {
            let eye = v.clone();
            for (j, other) in self.visitors.iter().enumerate() {
                if !other.role.hunter && eye.reaches(other.at, 105., 0.87) && self.map.sees(eye.at, other.at, other.size().z) {
                    effects.add(j, Effect::Marked, 2.);
                }
            }
        }
        let role = &mut self.visitors[i].role;
        let swing = role.paw.take(it.action, Vec2::ZERO, role.ready - now, false);
        let me = &self.visitors[i];
        if swing.is_none() {
            return flash.then_some(Sfx::Click);
        }

        // Копия и игрок конкурируют за один удар. При равном расстоянии
        // сначала лопается копия.
        let mut hit = None;
        let mut best = f32::INFINITY;
        for (j, other) in self.visitors.iter().enumerate() {
            let body = (!other.role.hunter).then(|| (other.at, other.size().z));
            let copy = other.role.copy.map(|(at, prop)| (at, prop.size().z));
            for (fake, target) in [(true, copy), (false, body)] {
                if let Some((at, height)) = target {
                    let d = me.at.distance_squared(at);
                    if d < best && me.reaches(at, 28., 0.58) && self.map.sees(me.at, at, height) {
                        best = d;
                        hit = Some((j, fake));
                    }
                }
            }
        }
        self.visitors[i].role.swing = now + 0.4;
        self.visitors[i].role.ready = now + 0.4;
        if let Some((j, false)) = hit
            && !effects.guard(j)
        {
            self.visitors[i].role.captures += 1;
            let target = &mut self.visitors[j];
            target.role = Role { hunter: true, caught: now, ready: now + 1., ..default() };
            if let Some(h) = effects.of_mut(j) {
                h.clear(Effect::Marked);
                h.add(Effect::Stun, 1.);
            }
            target.mask = None;
            // Вставать в полный рост в лазу нельзя. Там возвращаем к входу.
            if !self.map.free(target.at, BODY) {
                target.at = Visitor::new(j).at;
                target.up = 0.;
            }
            Some(Sfx::Hit)
        } else {
            let fooled = hit.filter(|h| h.1);
            if let Some((j, _)) = fooled {
                self.visitors[j].role.copy = None;
            }
            let secs = if fooled.is_some() { 1.8 } else { 0.85 };
            // стан не взялся (только что лежал или в домике) — промах всё равно стоит времени
            if !effects.add(i, Effect::Stun, secs) {
                self.visitors[i].role.ready = now + secs;
            }
            Some(if fooled.is_some() { Sfx::Splat } else { Sfx::Whoosh })
        }
    }

    pub(super) fn status(&self) -> String {
        let v = &self.visitors[self.local];
        let r = &v.role;
        let t = self.time;
        if self.tour || self.waiting() {
            return String::new();
        }
        if !self.practice && self.departure - 2. < t && t < self.departure + 0.6 {
            return "Шухер! Фургон уезжает".into();
        }
        if r.hunter {
            let hint = if self.local != self.first && r.caught + 1. > t {
                "Поймали! Теперь ты ищешь".into()
            } else if let Some(p) = self.last_signal(v.at, 3.) {
                format!("Шум · {}", market::area(p))
            } else if r.beam > t {
                "Свети на вещи!".into()
            } else if r.beam > 0. && r.beam + 6. > t {
                format!("Фонарь через {} с", (r.beam + 6. - t).ceil())
            } else {
                "Фонарь готов".into()
            };
            return format!("Ищи ещё {} · {hint}", self.remaining());
        }
        let label = match v.mask {
            Some(p) => p.name(),
            None => {
                let p = self.map.nearest(v.at);
                if self.map.free(v.at, p.size()) { p.name() } else { "Мало места" }
            }
        };
        if self.practice {
            format!("{} · {label}", market::area(v.at))
        } else if t < self.hide {
            format!("Прячься! {} с · {label}", (self.hide - t).ceil())
        } else {
            let noise = 15 - ((t - self.hide) as u32 % 15);
            let what = if v.mask.is_none() { "Без маски" } else { label };
            format!("{what} · шум через {noise} с · копий {}", usize::from(!r.spent))
        }
    }

    pub(super) fn last_signal(&self, from: Vec3, duration: f32) -> Option<Vec3> {
        let (at, points) = self.pulse.as_ref()?;
        if self.time - at > duration {
            return None;
        }
        points.iter().copied().min_by(|a, b| a.distance_squared(from).total_cmp(&b.distance_squared(from)))
    }

    pub(super) fn result(&self) -> RoundOver {
        let left = self.remaining();
        // Выжившие делят победу. При полном разгроме выигрывает первый
        // охотник. Пойманным идут в зачёт время в укрытии и свои находки.
        let scores: Vec<_> = self
            .visitors
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let r = &v.role;
                if !r.hunter || (i == self.first && left == 0) {
                    1.
                } else if i == self.first {
                    (self.visitors.len() - 1 - left) as f32 / (self.visitors.len() - 1) as f32
                } else {
                    let survival = (r.caught - self.hide) / (self.time - self.hide).max(0.01);
                    (survival * 0.55 + r.captures as f32 * 0.12).min(0.95)
                }
            })
            .collect();
        let mut result = RoundOver::from_scores(&scores);
        result.note = Some(if left == 0 { "Всех нашли!".into() } else { format!("Осталось в укрытии: {left}") });
        result
    }
}

// Сетка проходов между ларьками. В поиске от бота запоминаем первый
// поворот к ближайшей достижимой клетке, даже если цель за прилавком.
const WIDTH: usize = 71;
const CELLS: usize = WIDTH * 51;
fn point(n: usize) -> Vec2 {
    Vec2::new((n % WIDTH) as f32 - 35., (n / WIDTH) as f32 - 25.) * 8.
}

impl Market {
    pub(super) fn streets(&mut self) {
        self.open = (0..CELLS).map(|n| self.free(point(n).extend(0.), BODY)).collect();
    }

    fn route(&self, from: Vec2, goal: Vec2) -> Vec2 {
        let distance = |n| point(n).distance_squared(from);
        let Some(start) = (0..CELLS).filter(|&n| self.open[n]).min_by(|&a, &b| distance(a).total_cmp(&distance(b))) else { return goal };
        let mut via = vec![usize::MAX; CELLS];
        via[start] = start;
        let mut queue = std::collections::VecDeque::from([start]);
        let mut best = start;
        while let Some(n) = queue.pop_front() {
            if point(n).distance_squared(goal) < point(best).distance_squared(goal) {
                best = n;
                if point(n).distance_squared(goal) < 32. {
                    break;
                }
            }
            for k in [n.wrapping_sub(1), n + 1, n.wrapping_sub(WIDTH), n + WIDTH] {
                if k < CELLS && self.open[k] && via[k] == usize::MAX {
                    via[k] = if distance(n) < 130. { k } else { via[n] };
                    queue.push_back(k);
                }
            }
        }
        point(via[best])
    }
}

impl Walk {
    pub(super) fn bot(&mut self, i: usize, effects: &Effects) -> Intent {
        let v = &self.visitors[i];
        let t = self.time;
        if v.role.hunter && t < self.hide {
            return default();
        }
        let at = v.at.truncate();
        let mut it = Intent::default();
        let mut direct = false;
        let goal = if v.role.hunter {
            let seen = self
                .visitors
                .iter()
                .enumerate()
                .filter(|(j, p)| !p.role.hunter && (p.mask.is_none() || effects.has(*j, Effect::Marked) || p.role.moving))
                .map(|(_, p)| p)
                .filter(|p| v.reaches(p.at, 145., -0.15) && self.map.sees(v.at, p.at, p.size().z))
                .min_by(|a, b| a.at.distance_squared(v.at).total_cmp(&b.at.distance_squared(v.at)));
            it.ads = t > self.hide + 1.5 && (v.role.beam == 0. || t > v.role.beam + 6.);
            if let Some(p) = seen {
                direct = true;
                it.action = v.reaches(p.at, 25., 0.62);
                p.at.truncate()
            } else if let Some(noise) = self.last_signal(v.at, 7.) {
                let near = v.at.distance_squared(noise) < 24. * 24.;
                direct = near;
                it.action = near && v.reaches(noise, 25., 0.65) && self.map.sees(v.at, noise, 8.);
                noise.truncate()
            } else {
                market::ROUTE[(i + ((t - self.hide) / 3.) as usize) % market::ROUTE.len()]
            }
        } else {
            let threat = self.visitors.iter().find(|p| p.role.hunter && p.at.distance_squared(v.at) < 57. * 57. && self.map.sees(v.at, p.at, BODY.z));
            let escape = t >= self.hide && (effects.has(i, Effect::Marked) || v.mask.is_none());
            if escape && let Some(p) = threat {
                direct = true;
                it.action = v.mask.is_some();
                at + (at - p.at.truncate()).normalize_or(Vec2::Y) * 60.
            } else {
                // Цели рядом с настоящими товарами, в каждом раунде другие.
                let slot = (i * 37 + self.first * 23) % self.map.parked.1;
                let goal = self.map.goods[slot].0.truncate();
                if v.mask.is_some() {
                    return default();
                }
                if at.distance_squared(goal) < 23. * 23. || t > self.hide * 0.78 {
                    let prop = self.map.nearest(v.at);
                    if v.grounded && self.map.free(v.at, prop.size()) {
                        return Intent { alt: true, ..default() };
                    }
                }
                goal
            }
        };
        let v = &mut self.visitors[i];
        if direct || at.distance_squared(goal) < 16. * 16. {
            v.waypoint = goal;
            v.think = 0.;
        } else if t >= v.think || at.distance_squared(v.waypoint) < 4. {
            v.waypoint = self.map.route(at, goal);
            v.think = t + 0.16;
        }
        it.mv = ((v.waypoint - at) * 0.3).clamp_length_max(0.85);
        it.jump = it.mv.length_squared() > 0.2 && v.grounded && !self.map.free(v.at + it.mv.extend(0.) * 4., v.size());
        it
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round() -> Walk {
        let mut visitors: Vec<_> = (0..3).map(Visitor::new).collect();
        visitors[0].role.hunter = true;
        visitors[1].at = visitors[0].at + Vec3::Y * 17.;
        visitors[1].mask = Some(Prop::Pot);
        Walk {
            map: Arc::new(Market::default()),
            visitors,
            time: 13.,
            flush: 0.,
            remainder: 0.,
            tour: false,
            watching: false,
            practice: false,
            hide: 12.,
            departure: 42.,
            sheets: default(),
            first: 0,
            pulse: None,
            local: 0,
            done: false,
        }
    }

    /// Прошло время: эффекты тают вместе с часами раунда.
    fn until(w: &mut Walk, fx: &mut Effects, t: f32) {
        fx.step(&mut Intents::default(), t, t - w.time);
        w.time = t;
    }

    fn hit() -> Intent {
        Intent { action: true, ..default() }
    }

    #[test]
    fn only_the_waiting_seeker_gets_the_countdown() {
        let mut w = round();
        w.time = 4.25;
        assert_eq!(w.countdown(), Some((7.75, 12.)));
        assert!(w.status().is_empty());
        w.local = 1;
        assert_eq!(w.countdown(), None);
        assert!(w.status().starts_with("Прячься!"));
        w.local = 0;
        w.time = w.hide;
        assert_eq!(w.countdown(), None);
        assert!(w.status().starts_with("Ищи ещё"));
    }

    #[test]
    fn hunter_waits_and_miss_locks_attacks() {
        let (mut w, mut fx) = (round(), Effects::new(3));
        w.time = 11.;
        assert!(w.waiting());
        assert_eq!(w.play(0, hit(), &mut fx), None);
        w.time = 12.;
        w.visitors[0].face = -Vec2::Y;
        assert_eq!(w.play(0, hit(), &mut fx), Some(Sfx::Whoosh));
        assert!(fx.has(0, Effect::Stun));
        w.visitors[0].face = Vec2::Y;
        until(&mut w, &mut fx, 12.55);
        assert_eq!(w.play(0, hit(), &mut fx), None);
        until(&mut w, &mut fx, 13.);
        fx.add(1, Effect::Marked, 2.);
        assert_eq!(w.play(0, hit(), &mut fx), Some(Sfx::Hit));
        assert!(w.visitors[1].role.hunter && w.visitors[1].mask.is_none());
        assert!(fx.has(1, Effect::Stun) && !fx.has(1, Effect::Marked));
        assert_eq!(w.remaining(), 1);
        assert_eq!(w.result().places[2], 0);
        until(&mut w, &mut fx, 15.);
        w.visitors[2].at = w.visitors[1].at + Vec3::Y * 15.;
        assert_eq!(w.play(1, hit(), &mut fx), Some(Sfx::Hit));
        assert_eq!(w.remaining(), 0);
        assert_eq!(w.result().places[0], 0);
    }

    #[test]
    fn miss_costs_time_even_without_stun() {
        let (mut w, mut fx) = (round(), Effects::new(3));
        fx.add(0, Effect::Safe, 5.);
        w.visitors[0].face = -Vec2::Y;
        assert_eq!(w.play(0, hit(), &mut fx), Some(Sfx::Whoosh));
        let t = w.time;
        until(&mut w, &mut fx, t + 0.5);
        assert!(!fx.has(0, Effect::Stun));
        assert_eq!(w.play(0, hit(), &mut fx), None);
        until(&mut w, &mut fx, t + 0.9);
        assert_eq!(w.play(0, hit(), &mut fx), Some(Sfx::Whoosh));
    }

    #[test]
    fn belt_saves_the_hider() {
        let (mut w, mut fx) = (round(), Effects::new(3));
        fx.add(1, Effect::Safe, 5.);
        w.play(0, Intent { ads: true, ..hit() }, &mut fx);
        assert!(!w.visitors[1].role.hunter && w.visitors[1].mask.is_some() && !fx.has(1, Effect::Marked));
        assert!(fx.of(1).knock > 0. && fx.has(0, Effect::Stun));
    }

    #[test]
    fn flashlight_and_hits_respect_walls() {
        let (mut w, mut fx) = (round(), Effects::new(3));
        let flash = Intent { ads: true, ..default() };
        let a = w.visitors[0].at;
        Arc::make_mut(&mut w.map).blocks.push(Block { lo: a + Vec3::new(-10., 8., 0.), hi: a + Vec3::new(10., 9., 30.) });
        w.play(0, flash, &mut fx);
        assert!(!fx.has(1, Effect::Marked));
        assert_eq!(w.play(0, hit(), &mut fx), Some(Sfx::Whoosh));
        Arc::make_mut(&mut w.map).blocks[0].lo.z = 10.;
        until(&mut w, &mut fx, 14.);
        w.play(0, default(), &mut fx);
        assert!(fx.has(1, Effect::Marked));
        assert_eq!(w.play(0, hit(), &mut fx), Some(Sfx::Hit));
        until(&mut w, &mut fx, 15.);
        assert_eq!(w.play(0, flash, &mut fx), None);
    }

    #[test]
    fn bots_need_a_clue_and_the_noise_stays_put() {
        let mut w = round();
        w.visitors[2].role.hunter = true;
        Arc::make_mut(&mut w.map).streets();
        let mut fx = Effects::new(3);
        let from = w.visitors[0].at;
        let spot = w.visitors[1].at;
        assert!(!w.bot(0, &fx).action);
        w.visitors[1].role.moving = true;
        assert!(w.bot(0, &fx).action);
        w.visitors[1].role.moving = false;
        fx.add(1, Effect::Marked, 2.);
        assert!(w.bot(0, &fx).action);
        fx = Effects::new(3);
        w.pulse = Some((w.time, vec![spot]));
        w.visitors[1].at += Vec3::X * 80.;
        assert_eq!(w.last_signal(from, 3.), Some(spot));
        assert!(w.bot(0, &fx).action);
        assert_eq!(w.play(0, hit(), &mut fx), Some(Sfx::Whoosh));
        w.time += 8.;
        assert_eq!(w.last_signal(from, 7.), None);
    }

    #[test]
    fn players_sharing_a_hideout_share_first_place() {
        let mut w = round();
        w.visitors[2].at = w.visitors[1].at;
        w.time = 72.;
        assert_eq!(w.result().places, [2, 0, 0]);
    }

    #[test]
    fn one_decoy_takes_one_hit() {
        let (mut w, mut fx) = (round(), Effects::new(3));
        let drop = Intent { action: true, ..default() };
        assert_eq!(w.play(1, drop, &mut fx), Some(Sfx::Click));
        assert_eq!(w.play(0, hit(), &mut fx), Some(Sfx::Splat));
        assert_eq!(w.play(1, drop, &mut fx), None);
        assert_eq!(w.remaining(), 2);
        assert!(fx.of(0).secs(Effect::Stun) > 1.);
    }

    #[test]
    fn van_takes_its_cargo_but_leaves_the_player() {
        let mut w = round();
        w.map = Arc::new(market::build().0);
        let parked = w.map.clone();
        let at = Vec3::new(-15., 0., 0.);
        assert!(!parked.free(at, BODY));
        w.visitors[1].at = at.with_z(13.);
        w.leave();
        assert!(w.map.free(at, BODY) && !parked.free(at, BODY));
        assert_eq!(w.map.goods.len() + 3, parked.goods.len());
        assert_eq!(w.map.lamps.len() + 1, parked.lamps.len());
        w.time = w.departure;
        w.clear_lane();
        let v = &w.visitors[1];
        assert!(w.map.free(v.at, v.size()) && !w.truck().unwrap().overlaps(v.at, v.size()));
        assert!(v.mask.is_some());
    }
}
