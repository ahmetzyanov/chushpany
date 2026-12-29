//! Блокпосты «Не глуши»: стрелки, шлагбаум, шипы — и весь огонь, свой и чужой. Метры.
use super::crew::{At, EYE, Hold, R, Stand, Thing};
use super::road::{HALF, SPIKES, What};
use super::van::*;
use super::*;
use crate::minigames::hit::Capsule;

/// С какого расстояния бандиты замечают и дальше какого бросают.
const SIGHT: f32 = 58.;
/// Рост бандита и насколько он ниже за укрытием.
const TALL: f32 = 0.92;
const HIDE: f32 = 0.45;
/// Сквозь это окно пуля проходит в кабину и кузов.
const BELT: f32 = 1.265;
/// Ниже этого шлагбаум перекрывает дорогу.
pub(super) const LOW: f32 = 0.55;
/// Нож достаёт на столько.
const KNIFE: f32 = 1.35;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Bar {
    /// Насколько поднят, 0..1.
    pub up: f32,
    pub broken: bool,
    /// Полоса шипов уже сработала: утащило колесом.
    pub used: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Foe {
    pub post: u8,
    pub at: Vec2,
    pub look: Vec2,
    pub weapon: Weapon,
    pub hp: i8,
    /// Высунулся из-за укрытия, 0..1.
    pub up: f32,
    t: f32,
    next: f32,
    /// Осталось в очереди и куда она идёт, в мире.
    burst: u8,
    aim: Vec3,
    pub shot: Option<f32>,
    /// Когда лёг и куда отбросило.
    pub dead: Option<f32>,
    pub blow: Blow,
}

/// Во что попало.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Struck {
    Sky,
    Dirt,
    Wood,
    Body,
    Door(u8),
    Tyre(u8),
    Mate(u8),
    /// Дверь в руках: щит.
    Shield(u8),
    Foe(u16),
}

/// Кто стреляет: себя пуля не задевает.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Who {
    Mate(usize),
    Foe(usize),
}

/// Где луч входит в коробку вокруг нуля.
pub(super) fn slab(from: Vec3, way: Vec3, lo: Vec3, hi: Vec3) -> Option<f32> {
    let (mut a, mut b) = (0f32, f32::MAX);
    for k in 0..3 {
        if way[k].abs() < 1e-6 {
            if from[k] < lo[k] || from[k] > hi[k] {
                return None;
            }
            continue;
        }
        let (p, q) = ((lo[k] - from[k]) / way[k], (hi[k] - from[k]) / way[k]);
        (a, b) = (a.max(p.min(q)), b.min(p.max(q)));
    }
    (a <= b).then_some(a)
}

fn body(at: Vec3, tall: f32, r: f32) -> Capsule {
    Capsule { a: at + Vec3::Z * r, b: at + Vec3::Z * (tall - r).max(r), radius: r }
}

impl Run {
    pub(super) fn enlist(road: &Road) -> (Vec<Foe>, Vec<Bar>) {
        let at_posts = road.posts.iter().enumerate().flat_map(|(k, p)| p.guards.iter().enumerate().map(move |(i, g)| (k, i, g)));
        let at_stations = road.patrol.iter().enumerate().map(|(k, g)| (road.posts.len() + k, 0, g));
        let foes = at_posts.chain(at_stations).map(|(k, i, g)| Foe {
            post: k as u8,
            at: g.at,
            look: Vec2::new(g.yaw, 0.),
            weapon: g.weapon,
            hp: 2,
            up: 0.,
            t: i as f32 * 1.3,
            next: 0.8 + i as f32 * 0.35,
            burst: 0,
            aim: Vec3::ZERO,
            shot: None,
            dead: None,
            blow: default(),
        }).collect();
        (foes, vec![Bar { up: 0., broken: false, used: false }; road.posts.len()])
    }

    /// В пул кукол попадает ближайший к экипажу блокпост или полицейский участок.
    pub(super) fn nearest_guard(&self, slot: usize) -> Option<&Foe> {
        let near = |f: &Foe| {
            self.crew.iter().filter(|m| m.on && !m.rides() && !m.away)
                .map(|m| f.at.distance_squared(m.pos)).fold(f.at.distance_squared(self.van.pos), f32::min)
        };
        let group = self.foes.iter().min_by(|a, b| near(a).total_cmp(&near(b)))?.post;
        self.foes.iter().filter(|f| f.post == group).nth(slot)
    }

    /// Куда попадёт пуля: расстояние и во что. Всё в мире.
    pub(super) fn trace(&self, from: Vec3, way: Vec3, who: Who, far: f32) -> (f32, Struck) {
        let mut best = (far, Struck::Sky);
        let mut take = |t: Option<f32>, s: Struck| {
            if let Some(t) = t && t < best.0 {
                best = (t, s);
            }
        };
        // земля: шагаем вдоль пули, пока не окажемся под ней, а последний шаг делим по высоте
        let over = |t: f32| from.z + way.z * t - self.road.up((from + way * t).truncate());
        let (mut t, mut was) = (0., over(0.).max(0.));
        while t < far {
            let next = (t + 1.5).min(far);
            let now = over(next);
            if now < 0. {
                take(Some(t + (next - t) * was / (was - now)), Struck::Dirt);
                break;
            }
            (t, was) = (next, now);
        }
        let flat = way.truncate();
        let mid = from.truncate() + flat * far * 0.5;
        for s in self.road.near(mid, far * 0.5).filter(|s| s.what != What::Marker && s.what != What::Branch) {
            let l = s.local(from.truncate());
            let w = Vec2::new(flat.dot(s.t), s.t.perp_dot(flat));
            // высоту основания считаем, только если мимо не пролетает
            if slab(l.extend(0.), w.extend(0.), (-s.half).extend(-1.), s.half.extend(1.)).is_some() {
                take(slab(l.extend(from.z - self.road.up(s.at)), w.extend(way.z), (-s.half).extend(-1.), s.half.extend(s.tall)), Struck::Wood);
            }
        }
        // люди пешком и на дверях, щиты
        let mate = |m: &crew::Mate, at: Vec3| if m.down { body(at, 0.3, 0.14) } else { body(at, m.tall() + 0.14, 0.2) };
        for (j, m) in self.crew.iter().enumerate().filter(|(j, m)| m.on && who != Who::Mate(*j)) {
            if matches!(m.stand, Stand::Aboard | Stand::Seat(_)) {
                continue;
            }
            let feet = if m.rides() { self.van.out(m.pos.extend(m.feet())) } else { m.pos.extend(self.road.up(m.pos) + m.feet()) };
            if matches!(self.ware(j), Some(Ware::Door(..))) && m.stand == Stand::Ground {
                let ahead = dir(m.look.x);
                let rel = from.truncate() - m.pos;
                let l = Vec3::new(rel.dot(ahead), ahead.perp_dot(rel), from.z - feet.z);
                let w = Vec3::new(flat.dot(ahead), ahead.perp_dot(flat), way.z);
                take(slab(l, w, Vec3::new(0.26, -0.5, 0.05), Vec3::new(0.34, 0.5, 1.25)), Struck::Shield(j as u8));
            }
            take(mate(m, feet).enter(from, way), Struck::Mate(j as u8));
        }
        for (k, f) in self.foes.iter().enumerate().filter(|(k, f)| f.dead.is_none() && who != Who::Foe(*k)) {
            if f.at.distance_squared(mid) < (far * 0.5 + 1.).powi(2) {
                take(body(f.at.extend(self.road.up(f.at)), TALL - HIDE * (1. - f.up), 0.2).enter(from, way), Struck::Foe(k as u16));
            }
        }
        // машина: кто едет в ней, стреляет наружу через окна
        let inside = matches!(who, Who::Mate(i) if self.crew[i].rides() && self.crew[i].stand != Stand::Roof);
        let v = &self.van;
        let (l, w) = (v.inside(from), v.axes().transpose() * way);
        if inside || best.0 < 0.1 {
            return best;
        }
        for (k, f) in FRAMES.iter().enumerate() {
            let d = &v.doors[k];
            if !d.on || d.angle < 0.15 {
                continue;
            }
            let along = f.along(d.angle);
            let rel = l.truncate() - f.hinge;
            let (p, q) = (Vec3::new(rel.dot(along), along.perp_dot(rel), l.z), Vec3::new(w.truncate().dot(along), along.perp_dot(w.truncate()), w.z));
            let mut hit = |t: Option<f32>| if let Some(t) = t && t < best.0 { best = (t, Struck::Door(k as u8)) };
            hit(slab(p, q, Vec3::new(0., -0.04, 0.5), Vec3::new(f.long, 0.04, BELT)));
        }
        let Some(t) = slab(l, w, Vec3::new(TAIL, -0.81, 0.25), Vec3::new(2., 0.81, 2.19)).filter(|&t| t < best.0) else { return best };
        let p = l + w * t;
        let flank = p.y.abs() > 0.8;
        let wheel = (0..4).find(|&i| (Van::hub(i) - p.truncate()).abs().cmplt(Vec2::new(0.32, 0.3)).all() && p.z < 0.63);
        if let Some(i) = wheel.filter(|_| flank) {
            return (t, Struck::Tyre(i as u8));
        }
        let door = if flank && (0.27..1.29).contains(&p.x) { Some(if p.y > 0. { 0 } else { 1 }) } else if p.x < TAIL + 0.01 { Some(if p.y > 0. { 2 } else { 3 }) } else { None };
        let hole = match door {
            Some(k) if v.doors[k].open() || v.doors[k].angle > 0.15 => true,
            Some(k) if p.z < BELT => return (t, Struck::Door(k as u8)),
            _ => p.z > BELT && p.z < 1.95,
        };
        if hole {
            for (j, m) in self.crew.iter().enumerate().filter(|(j, m)| m.on && who != Who::Mate(*j) && matches!(m.stand, Stand::Aboard | Stand::Seat(_))) {
                if let Some(t) = mate(m, m.pos.extend(m.feet())).enter(l, w).filter(|&t| t < best.0) {
                    return (t, Struck::Mate(j as u8));
                }
            }
        }
        (t, Struck::Body)
    }

    /// Последствия попадания.
    fn strike(&mut self, s: Struck, way: Vec3, gun: Weapon, hurt: u8) {
        match s {
            Struck::Body => self.van.health -= 1.,
            Struck::Door(k) => self.van.doors[k as usize].hinge -= 5.,
            Struck::Tyre(w) => {
                let t = &mut self.van.wheels[w as usize];
                if t.tyre == Some(Tyre::Whole) {
                    (t.tyre, t.ran) = (Some(Tyre::Flat), 0.);
                    self.say(Fx::Van(Clank::Pop(w)));
                }
            }
            Struck::Mate(j) => {
                let own = if self.crew[j as usize].rides() { Vec2::ZERO } else { self.crew[j as usize].vel };
                self.fall(j as usize, own + way.truncate() * 1.6);
                self.say(Fx::Hurt(j));
            }
            Struck::Foe(k) => {
                let f = &mut self.foes[k as usize];
                f.hp -= hurt as i8;
                if f.hp <= 0 && f.dead.is_none() {
                    f.dead = Some(self.t);
                    f.blow = Blow { push: way * paintball::shove(gun), head: false };
                    let at = f.at - dir(f.look.x) * 0.3;
                    // пистолетчик роняет патроны, автоматчик — автомат с тем, что осталось
                    let ware = if f.weapon == Weapon::Pistol { Ware::Ammo } else { Ware::Gun(f.weapon, 12 + (k * 5 % 9) as u8) };
                    self.things.push(Thing::new(ware, At::World, at));
                }
            }
            _ => {}
        }
    }

    /// Свой огонь и нож.
    /// Пистолет в лапах пуст, а магазин в запасе есть.
    pub fn empty(&self, i: usize) -> bool {
        let m = &self.crew[i];
        !m.knife && matches!(self.ware(i), Some(Ware::Gun(Weapon::Pistol, _))) && m.arms.left() == 0 && m.arms.load.is_none() && self.mags > 0
    }

    pub(super) fn shoot(&mut self, its: &[Intent], dt: f32) {
        for i in 0..self.crew.len() {
            let mut it = its[i];
            let gun = match self.ware(i) {
                Some(Ware::Gun(g, _)) => Some(g),
                _ => None,
            };
            let draws = self.shoots(i);
            let m = &mut self.crew[i];
            if !m.on || m.down {
                continue;
            }
            if !m.knife && gun.is_none() {
                continue;
            }
            (it.main, it.side, it.knife) = (false, false, false);
            m.spent &= it.action_held;
            // за рулём и за делом не стреляют
            if !draws || m.busy > 0. || m.spent {
                (it.action, it.action_held, it.ads) = (false, false, false);
            }
            // запасных нет ни к автомату, ни к винтовке, к пистолету — сколько нашли
            // на геймпаде «взять» и магазин на одной кнопке: взялся — не перезаряжает
            it.reload &= !it.alt && !m.knife && gun == Some(Weapon::Pistol) && self.mags > 0;
            let was = m.arms.load.is_some();
            let fired = m.arms.tick(&it, false, m.m.run <= 0., dt, false);
            self.mags -= (!was && m.arms.load.is_some()) as u8;
            if !fired {
                continue;
            }
            let moving = (m.pace.length() / 3.7).min(1.4);
            let (gun, off, hurt) = (m.arms.gun(), m.arms.spread(1. + moving * 0.8), m.arms.hurt());
            m.shot = Some(self.t);
            let look = m.look + off;
            let (eye, way) = self.ray(i, look);
            let knife = gun == Weapon::Knife;
            if knife {
                // ножом прощаем промах вбок
                let hit = [0., 0.3, -0.3].into_iter().map(|a| { let w = self.ray(i, look + Vec2::new(a, 0.)).1; (w, self.trace(eye, w, Who::Mate(i), KNIFE).1) }).find(|h| matches!(h.1, Struck::Foe(_)));
                self.say(Fx::Slash(i as u8, hit.is_some()));
                if let Some((w, s)) = hit {
                    self.strike(s, w, gun, hurt);
                }
                continue;
            }
            let (far, s) = self.trace(eye, way, Who::Mate(i), 90.);
            self.say(Fx::Shot { from: eye, to: eye + way * far, gun, who: Some(i as u8), hit: s });
            self.strike(s, way, gun, hurt);
        }
    }

    pub(super) fn guards(&mut self, rng: &mut GameRng, dt: f32) {
        for k in 0..self.foes.len() {
            let f = &self.foes[k];
            if f.dead.is_some() {
                continue;
            }
            let at = f.at;
            let van = at.distance(self.van.pos);
            let near = (0..self.crew.len()).filter(|&i| self.crew[i].on && self.crew[i].stand == Stand::Ground).map(|i| self.crew[i].pos.distance(at)).fold(f32::MAX, f32::min);
            // Дежурный охраняет оружейную и не обстреливает проезжающих мимо.
            let station = f.post as usize >= self.road.posts.len();
            if (station && near > 7.) || van.min(near) > SIGHT {
                self.foes[k].up = 0.;
                continue;
            }
            // сбили машиной
            let l = self.van.local(at);
            if l.x.abs() < HULL.x + 0.15 && l.y.abs() < HULL.y + 0.15 && self.van.speed() > 2. {
                self.foes[k].hp = 0;
                let way = self.van.vel.normalize_or_zero().extend(0.25);
                self.strike(Struck::Foe(k as u16), way * (self.van.speed() / 6.).clamp(0.5, 1.8), Weapon::Rifle, 9);
                self.say(Fx::Clunk(at));
                continue;
            }
            let ground = self.road.up(at);
            let f = &mut self.foes[k];
            f.t += dt;
            // прячется и высовывается; подошли вплотную — уже не прячется
            let peek = f.t.rem_euclid(3.6) < 2.3 || near < 7. || f.burst > 0;
            f.up += ((peek as u8 as f32) - f.up).clamp(-4. * dt, 4. * dt);
            f.next -= dt;
            let eye = at.extend(ground + EYE - HIDE * (1. - f.up));
            let want = f.aim - eye;
            if want != Vec3::ZERO && f.aim != Vec3::ZERO {
                let yaw = want.y.atan2_x(want.x);
                f.look.x = wrap(f.look.x + wrap(yaw - f.look.x).clamp(-6. * dt, 6. * dt));
                f.look.y = want.z.atan2_x(want.truncate().length());
            }
            if f.up < 0.95 || f.next > 0. {
                continue;
            }
            if f.burst == 0 {
                let Some(aim) = self.pick_target(k, eye, rng) else {
                    self.foes[k].next = 0.5;
                    continue;
                };
                let f = &mut self.foes[k];
                f.aim = aim;
                f.burst = if f.weapon == Weapon::Ak { 3 } else { 1 };
                // сперва наводится: видно, что сейчас выстрелит
                f.next = 0.45;
                continue;
            }
            f.burst -= 1;
            f.next = if f.burst > 0 { 0.14 } else if f.weapon == Weapon::Ak { rng.range(1.5, 2.5) } else { rng.range(0.9, 1.6) };
            f.shot = Some(self.t);
            let (gun, aim) = (f.weapon, f.aim);
            let wide = if gun == Weapon::Ak { 0.055 } else { 0.045 };
            let way = (aim - eye).normalize_or(Vec3::X);
            let right = way.cross(Vec3::Z).normalize_or(Vec3::Y);
            let way = (way + (right * rng.range(-1., 1.) + right.cross(way) * rng.range(-0.8, 0.8)) * wide).normalize();
            let (far, s) = self.trace(eye, way, Who::Foe(k), 80.);
            self.say(Fx::Shot { from: eye, to: eye + way * far, gun, who: None, hit: s });
            self.strike(s, way, gun, 1);
        }
    }

    /// Кого выбрал бандит: по людям снаружи охотнее, по колёсам и дверям — раз уж они едут мимо.
    fn pick_target(&self, k: usize, eye: Vec3, rng: &mut GameRng) -> Option<Vec3> {
        let mut list: Vec<(Vec3, f32)> = vec![];
        let station = self.foes[k].post as usize >= self.road.posts.len();
        for m in self.crew.iter().filter(|m| m.on && !m.down && !m.away) {
            if station && (m.stand != Stand::Ground || m.pos.distance(eye.truncate()) > 7.) {
                continue;
            }
            let weight = match m.stand {
                Stand::Ground | Stand::Roof => 1.,
                Stand::Hang(_) | Stand::Ladder => 0.9,
                Stand::Seat(_) => 0.25,
                Stand::Aboard => 0.15,
            };
            let z = m.feet() + m.tall() * 0.6;
            list.push((if m.rides() { self.van.out(m.pos.extend(z)) } else { m.pos.extend(self.road.up(m.pos) + z) }, weight));
        }
        if !station {
            let v = &self.van;
            let side = if v.local(eye.truncate()).y > 0. { 0 } else { 1 };
            for w in [side, side + 2] {
                list.push((v.out(Van::hub(w).extend(RIM)), 0.35));
            }
            list.push((v.out(FRAMES[side].at(v.doors[side].angle, 0.5, 0.).extend(0.95)), 0.4));
            list.push((v.out(Vec3::Z), 0.4));
        }
        list.retain(|(p, _)| {
            let to = *p - eye;
            let far = to.length();
            // стена или будка на пути — не цель
            far < SIGHT && !matches!(self.trace(eye, to / far.max(0.01), Who::Foe(k), far), (t, Struck::Wood | Struck::Foe(_)) if t < far - 0.6)
        });
        let sum: f32 = list.iter().map(|x| x.1).sum();
        let mut roll = rng.f() * sum;
        list.into_iter().find(|x| { roll -= x.1; roll <= 0. }).map(|x| x.0)
    }

    /// Шлагбаумы и шипы.
    pub(super) fn gates(&mut self, dt: f32) {
        for k in 0..self.bars.len() {
            if !self.holds(Hold::Bar(k as u8)) {
                self.bars[k].up = (self.bars[k].up - 0.32 * dt).max(0.);
            }
            let post = &self.road.posts[k];
            if post.at.distance_squared(self.van.pos) > 400. {
                continue;
            }
            let (at, t, spikes) = (post.at, post.t, post.spikes);
            if let Some(mid) = spikes.filter(|_| !self.bars[k].used) {
                for w in 0..4 {
                    let l = self.van.world(Van::hub(w)) - mid;
                    if l.dot(t).abs() < SPIKES.x && t.perp_dot(l).abs() < SPIKES.y && self.van.wheels[w].tyre == Some(Tyre::Whole) {
                        self.bars[k].used = true;
                        self.strike(Struck::Tyre(w as u8), Vec3::Z, Weapon::Ak, 0);
                        break;
                    }
                }
            }
            if self.bars[k].broken || self.bars[k].up > LOW {
                continue;
            }
            let (x, y) = (t * 0.06, t.perp() * (HALF + 0.2));
            let Some((hit, n, over)) = overlap(self.van.corners(), [at + x + y, at + x - y, at - x - y, at - x + y]) else { continue };
            // бьёт поперёк дороги, а не вдоль самой палки
            let n = t * if n.dot(t) < 0. { -1. } else { 1. };
            let into = -self.van.vel.dot(n);
            if into > 4. {
                self.bars[k].broken = true;
                self.van.vel *= 0.74;
                self.van.health -= 15.;
                self.van.hit = 1.;
                self.van.lamps = [1.; 2];
                let mut out = vec![Clank::Bump(0.8, hit)];
                self.van.pop_hood(&mut out);
                out.into_iter().for_each(|c| self.say(Fx::Van(c)));
                self.say(Fx::Break(k as u8));
            } else {
                self.van.pos += n * over.min(0.3);
                self.van.vel += n * into.max(0.);
            }
        }
    }

    /// Свободны ли от людей колёса: сбитый пулей и лежащий под машиной не застревает в ней.
    pub(super) fn under(&mut self) {
        let far = HULL + Vec2::splat(R);
        for i in 0..self.crew.len() {
            let m = &self.crew[i];
            if m.on && m.stand == Stand::Ground && m.down {
                let l = self.van.local(m.pos);
                // При втягивании лежачий впритык к бамперу. Погрешность перевода
                // координат в конце дороги не должна унести его вбок и сорвать хват.
                let deep = far - l.abs();
                if deep.min_element() > 0.002 {
                    let edge = if deep.x < deep.y {
                        Vec2::new(far.x.copysign(l.x), l.y)
                    } else {
                        Vec2::new(l.x, far.y.copysign(l.y))
                    };
                    self.crew[i].pos = self.van.world(edge);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn police_protect_the_armory_and_ignore_through_traffic() {
        let mut rng = GameRng(rand::SeedableRng::seed_from_u64(24));
        let mut r = Run::new(24, &[true], &mut rng);
        let s = *r.road.sites.iter().find(|s| s.place == road::Place::Police).unwrap();
        r.van = Van::new(&r.road, s.d, r.hinges);
        let f = r.nearest_guard(0).unwrap();
        assert!(s.holds(f.at));
        let k = r.foes.iter().position(|g| g.at == f.at).unwrap();
        let eye = f.at.extend(r.road.up(f.at) + EYE);
        assert!(r.pick_target(k, eye, &mut rng).is_none());
        r.crew[0] = Mate::new(true, Stand::Ground, s.on(0., 1.2), 0.);
        assert!(r.pick_target(k, eye, &mut rng).is_some());
        for _ in 0..120 {
            r.guards(&mut rng, 1. / 60.);
        }
        assert!(r.foes[k].shot.is_some());
    }
}
