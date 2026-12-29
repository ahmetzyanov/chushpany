//! Обмякший чушпан: одиннадцать твёрдых частей на суставах и выпавший ствол. Форму каждой части берём из самой модели
//! (крайние точки её сетки), поэтому подгонять под каждого не нужно. Только картинка: по сети не ходит, у всех своя.
use super::*;

const GRAVITY: f32 = 230.;
/// Чем короче шаг, тем жёстче суставы.
const STEP: f32 = 1. / 300.;
/// Трение о землю и стены.
const GRIP: f32 = 0.75;
/// Как быстро застрявшее выходит из стены и лапа — из живота: рывком нельзя, тело взлетит.
const EASE: f32 = 30.;
/// Вялость суставов: сколько разницы в кручении гаснет за секунду.
const LIMP: f32 = 9.;
/// Насколько толчок опрокидывает.
const TOPPLE: f32 = 0.065;
/// Мёртвый не сидит: пока корпус стоит торчком, его клонит, рад/с².
const TIP: f32 = 45.;
/// Сколько лежит убитый: в конце уходит в землю.
const LIE: f32 = 30.;
/// Части: кость, к какой части крепится, в какой кости сустав, масса. Кости 0..=36 у всех одни (`skeleton` в `tools/cast/kit.mjs`).
const PARTS: [(usize, usize, usize, f32); 11] = [
    (0, 0, 0, 3.),
    (2, 0, 1, 3.5),
    (4, 1, 4, 2.5),
    (6, 1, 6, 0.6),
    (7, 3, 7, 0.6),
    (17, 0, 17, 1.),
    (18, 5, 18, 0.8),
    (22, 1, 22, 0.6),
    (23, 7, 23, 0.6),
    (33, 0, 33, 1.),
    (34, 9, 34, 0.8),
];
const GUN: usize = PARTS.len();
/// Предплечья, голени и ствол не проходят сквозь таз, грудь и голову.
const LIMBS: [usize; 5] = [4, 8, 6, 10, GUN];
/// Куда ищем крайние точки: шесть сторон и восемь углов.
const WAYS: [Vec3; 14] = {
    const fn v(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3::new(x, y, z)
    }
    [
        Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z,
        v(1., 1., 1.), v(1., 1., -1.), v(1., -1., 1.), v(1., -1., -1.), v(-1., 1., 1.), v(-1., 1., -1.), v(-1., -1., 1.), v(-1., -1., -1.),
    ]
};

/// Чем свалило: куда и как сильно толкнуло, в голову ли.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Blow {
    pub push: Vec3,
    pub head: bool,
}

#[derive(Clone)]
struct Part {
    x: Vec3,
    q: Quat,
    v: Vec3,
    w: Vec3,
    was: (Vec3, Quat),
    /// Обратные масса и момент: момент один на все оси, так спокойнее.
    m: f32,
    i: f32,
    /// Середина в осях модели, полуразмер и крайние точки от середины.
    c: Vec3,
    size: Vec3,
    hull: [Vec3; WAYS.len()],
}

impl Part {
    /// Насколько легко сдвинуть точку `r` (от середины) вдоль `n`.
    fn give(&self, r: Vec3, n: Vec3) -> f32 {
        self.m + self.i * r.cross(n).length_squared()
    }
    fn push(&mut self, r: Vec3, p: Vec3) {
        self.x += p * self.m;
        self.turn(r.cross(p) * self.i);
    }
    fn turn(&mut self, a: Vec3) {
        self.q = (Quat::from_scaled_axis(a) * self.q).normalize();
    }
    /// Куда за этот шаг ушла точка `r`.
    fn moved(&self, r: Vec3) -> Vec3 {
        self.x + r - self.was.0 - self.was.1 * (self.q.inverse() * r)
    }
    /// Точка `k` упёрлась: вытолкнуть вдоль `n` на `deep` и придержать трением.
    fn land(&mut self, k: usize, n: Vec3, deep: f32, h: f32) {
        let r = self.q * self.hull[k];
        let moved = self.moved(r);
        let into = -moved.dot(n);
        // точек много, а наружу все вместе не быстрее `EASE`: иначе застрявший в стене ствол выстреливает
        let f = deep.min(into + EASE * h).max(0.) / self.give(r, n);
        self.push(r, n * f);
        let slip = moved + n * into;
        if let Some(way) = slip.try_normalize() {
            self.push(r, way * -(slip.length() / self.give(r, way)).min(GRIP * f));
        }
    }
}

/// Сустав в осях родителя (в миг смерти и у спокойного) и своей части; пределы поворота от позы модели — в осях `axis`.
#[derive(Clone)]
struct Joint {
    up: usize,
    part: usize,
    from: Vec3,
    calm: Vec3,
    own: Vec3,
    axis: Quat,
    lo: Vec3,
    hi: Vec3,
}

#[derive(Clone)]
pub struct Doll {
    parts: Vec<Part>,
    joints: Vec<Joint>,
    /// Прочие кости (кисти, пальцы, стопы, хвост, уши) относительно своей родительской: в миг смерти и у спокойного.
    loose: Vec<[(Quat, Vec3); 2]>,
    /// Куда клонит.
    way: Vec2,
    /// «Дохлик» сам укладывается на бок, даже если упёрся лапой в пол.
    flop: Option<Quat>,
    squash: Vec4,
    /// Сколько прошло со смерти, сколько считаем с последнего толчка и сколько из этого лежит смирно.
    t: f32,
    busy: f32,
    still: f32,
    /// Сколько коробок рядом: одну убрали — он снова падает.
    near: usize,
    /// Где упал и насколько его с тех пор увезло вместе с тем, на чём лежит.
    born: Vec2,
    shift: Vec3,
}

/// Чья это кость: у хвоста, ушей и перьев части нет, они просто ложатся.
fn part_of(bone: usize) -> Option<usize> {
    Some(match bone {
        0 => 0,
        1..=3 => 1,
        4 => 2,
        6 => 3,
        7..=16 => 4,
        17 => 5,
        18..=20 => 6,
        22 => 7,
        23..=32 => 8,
        33 => 9,
        34..=36 => 10,
        _ => return None,
    })
}

fn near(q: Quat) -> Quat {
    if q.w < 0. { -q } else { q }
}

/// Куда вынуть точку `p` из коробки: через ближнюю грань, но не на ту сторону стены, где тела (`hub`) нет.
fn out(p: Vec3, hub: Vec3, [lo, hi]: [Vec3; 2]) -> Option<(Vec3, f32)> {
    if p.cmple(lo).any() || p.cmpge(hi).any() {
        return None;
    }
    let mut best = (Vec3::Z, hi.z - p.z);
    for (k, axis) in [Vec3::X, Vec3::Y].into_iter().enumerate() {
        for (n, deep, shut) in [(axis, hi[k] - p[k], hub[k] < lo[k]), (-axis, p[k] - lo[k], hub[k] > hi[k])] {
            if !shut && deep < best.1 {
                best = (n, deep);
            }
        }
    }
    Some(best)
}

impl Doll {
    /// `last` и `base` — поза и место, в которых его застали, `speed` — как быстро бежал.
    pub fn new(m: &Model, hat: Option<(usize, &Model)>, gun: Option<(Weapon, &Model)>, last: &Pose, base: &Transform, speed: Vec3, blow: Blow) -> Self {
        let rest = |b: usize| m.bones[b].rest;
        let now: Vec<(Quat, Vec3)> = (0..m.bones.len()).map(|b| (base.rotation * Quat::from_vec4(last.bones[b * 2]), base.transform_point(last.spot(b, rest(b))))).collect();
        let (q, p, _) = m.blend(&[(IDLE, 0., 1.)]);
        let calm: Vec<(Quat, Vec3)> = q.into_iter().zip(p).collect();

        let xyz = |p: &[i16; 4], grain: f32| Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) / grain;
        let mut far = [[(f32::MIN, Vec3::ZERO); WAYS.len()]; GUN + 1];
        let mut put = |k: usize, v: Vec3| {
            for (way, best) in WAYS.iter().zip(&mut far[k]) {
                let d = v.dot(*way);
                if d > best.0 {
                    *best = (d, v);
                }
            }
        };
        for (p, b) in m.pos.iter().zip(&m.bone).step_by(3) {
            if let Some(k) = part_of(b[0] as usize) {
                put(k, xyz(p, m.grain));
            }
        }
        if let Some((s, hat)) = hat.map(|(h, hat)| (&m.seats[h - 1], hat)) {
            hat.pos.iter().step_by(3).for_each(|p| put(2, rest(m.head) + s.at + s.q * (xyz(p, hat.grain) * s.fit)));
        }
        if let Some((gun, guns)) = gun {
            guns.gun_indices(gun).step_by(3).for_each(|v| put(GUN, xyz(&guns.pos[v as usize], guns.grain)));
        }

        // одинаковых падений не бывает
        let odd = (base.translation.x * 12.9898 + base.translation.y * 78.233).sin();
        let side = base.rotation * Vec3::X;
        let parts: Vec<Part> = (0..GUN + gun.is_some() as usize)
            .map(|k| {
                let (bone, mass) = PARTS.get(k).map_or((m.gun, 0.8), |p| (p.0, p.3));
                let ends = far[k].map(|f| f.1);
                let (lo, hi) = (Vec3::new(ends[1].x, ends[3].y, ends[5].z), Vec3::new(ends[0].x, ends[2].y, ends[4].z));
                let (c, size) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
                let (q, p) = now[bone];
                let hit = k == if blow.head { 2 } else { 1 };
                Part {
                    x: p + q * (c - rest(bone)),
                    q,
                    v: speed + blow.push * if hit { 1. } else { 0.35 },
                    w: Vec3::ZERO,
                    was: default(),
                    m: 1. / mass,
                    i: 1. / (mass * size.length_squared() * 0.2),
                    c,
                    size,
                    // мех проминается
                    hull: ends.map(|e| (e - c) * if k == GUN { 1. } else { 0.92 }),
                }
            })
            .collect();

        let knee = if rest(18).y * 2. < rest(17).y + rest(19).y { -1. } else { 1. };
        let bend = |pose: &[(Quat, Vec3)], up: usize, own: usize| near(pose[up].0.inverse() * pose[own].0).to_scaled_axis();
        let joints = (1..GUN)
            .map(|k| {
                let (bone, up, pin, _) = PARTS[k];
                let above = PARTS[up].0;
                let at = |pose: &[(Quat, Vec3)]| {
                    let world = pose[bone].1 + pose[bone].0 * (rest(pin) - rest(bone));
                    pose[above].0.inverse() * (world - pose[above].1) + rest(above) - parts[up].c
                };
                let r = bend(&calm, above, bone);
                let left = k > 6;
                let s = if left { -1. } else { 1. };
                // пределы правой стороны; у левой y и z в зеркале
                let (axis, lo, hi) = match k {
                    1 => (Quat::IDENTITY, Vec3::new(-0.7, -0.25, -0.45), Vec3::new(0.3, 0.25, 0.45)),
                    2 => (Quat::IDENTITY, Vec3::new(-0.6, -0.45, -0.7), Vec3::new(0.7, 0.45, 0.7)),
                    3 | 7 => (Quat::IDENTITY, Vec3::new(-1.7, -0.5, -0.8), Vec3::new(1.4, 0.6, 1.1)),
                    // локоть гнётся вокруг своей оси: вперёд и внутрь
                    4 | 8 => (Quat::from_rotation_y(-0.25 * PI * s), Vec3::new(0.15, -0.35, -0.3), Vec3::new(2.2, 0.15, 0.3)),
                    5 | 9 => (Quat::IDENTITY, Vec3::new(r.x - 0.8, r.y * s - 0.5, r.z * s - 0.4), Vec3::new(r.x + 0.8, r.y * s + 0.35, r.z * s + 0.4)),
                    // колено птицы гнётся назад
                    _ => (Quat::IDENTITY, Vec3::new(if knee > 0. { -1.4 } else { 0.05 }, r.y * s - 0.2, r.z * s - 0.2), Vec3::new(if knee > 0. { -0.05 } else { 1.4 }, r.y * s + 0.2, r.z * s + 0.2)),
                };
                let (lo, hi) = if left { (Vec3::new(lo.x, -hi.y, -hi.z), Vec3::new(hi.x, -lo.y, -lo.z)) } else { (lo, hi) };
                Joint { up, part: k, from: at(&now), calm: at(&calm), own: rest(pin) - parts[k].c, axis, lo, hi }
            })
            .collect();

        let local = |pose: &[(Quat, Vec3)], b: usize| {
            let (own, up) = (pose[b], pose[m.bones[b].up]);
            (up.0.inverse() * own.0, up.0.inverse() * (own.1 - up.1))
        };
        // уши под шапкой уже отогнуты: второй раз не гнём
        let loose = (0..now.len()).map(|b| [local(if hat.is_some() && m.bones[b].ear { &calm } else { &now }, b), local(&calm, b)]).collect();
        let mut doll = Doll { parts, joints, loose, flop: None, way: blow.push.truncate().try_normalize().unwrap_or(Vec2::from_angle(odd * PI)), squash: last.squash, t: 0., busy: 0., still: 0., near: 0, born: base.translation.truncate(), shift: Vec3::ZERO };
        // колени подкосились, корпус повело, ствол вылетел из лап
        for (k, w) in [(5, 3.), (6, -6.), (9, 2.), (10, -5.)] {
            doll.parts[k].w = side * w * knee;
        }
        // пуля бьёт выше пояса: корпус опрокидывается через ноги
        for p in &mut doll.parts[..3] {
            p.w = Vec3::Z.cross(blow.push) * TOPPLE + Vec3::Z * odd * 4.;
        }
        if let Some(gun) = doll.parts.get_mut(GUN) {
            gun.v = speed * 0.7 + blow.push * 0.25 + side * (12. + 6. * odd) + Vec3::Z * 26.;
            gun.w = side * 4. + Vec3::Z * odd * 7.;
        }
        doll
    }

    pub fn pretending(&self) -> bool {
        self.flop.is_some()
    }

    pub fn flop(&mut self, facing: Quat) {
        self.flop = Some(facing * Quat::from_rotation_x(0.34) * Quat::from_rotation_y(-1.38));
        self.way = (facing * Vec3::NEG_X).truncate().normalize_or_zero();
        for p in &mut self.parts[..3] {
            p.w = Vec3::Z.cross(self.way.extend(0.)) * 5.4;
        }
    }

    /// Середина груди: сюда смотрит камера, под ней тень.
    pub fn mid(&self) -> Vec3 {
        self.parts[1].x + self.shift
    }
    /// Куда смотрит правый бок: лёжа это уже не вбок от `place`.
    pub fn side(&self) -> Vec3 {
        self.parts[1].q * Vec3::X
    }
    /// Где стоит фигура: ноль — на земле под тазом.
    pub fn place(&self) -> Transform {
        Transform::from_translation(self.parts[0].x.with_z(-9. * ss(LIE - 1., LIE, self.t)) + self.shift)
    }
    /// То, на чём лежит, приехало в `at` и поднимает его на `z`; `k` — насколько догнать за этот кадр.
    pub fn carry(&mut self, at: Vec2, z: f32, k: f32) {
        self.shift = (at - self.born).extend(self.shift.z + (z - self.shift.z) * k);
    }
    /// Оглушённый лежит там, где стоит в игре: за кадр его место ушло на `way` и теперь в `at`, `z` — высота пола под ним;
    /// насколько тело от него отбилось, настолько и подтягиваем, `k` — за этот кадр.
    pub fn haul(&mut self, at: Vec2, way: Vec2, z: f32, k: f32) {
        let d = way.lerp(at - self.parts[0].x.truncate(), k).extend(0.);
        self.parts.iter_mut().for_each(|p| p.x += d);
        self.shift.z = z;
    }
    /// Улёгся: поза больше не меняется.
    pub fn calm(&self) -> bool {
        self.still > 0.4
    }
    /// Сколько лежит.
    pub fn age(&self) -> f32 {
        self.t
    }
    /// Отлежал своё: его больше не видно.
    pub fn gone(&self) -> bool {
        self.t > LIE
    }

    pub fn step(&mut self, boxes: impl Iterator<Item = [Vec3; 2]>, dt: f32) {
        let dt = dt.min(0.1);
        self.t += dt;
        let mid = self.parts[0].x;
        let boxes: Vec<_> = boxes.filter(|&[lo, hi]| mid.clamp(lo, hi).distance(mid) < 45.).collect();
        if boxes.len() != self.near {
            (self.near, self.busy, self.still) = (boxes.len(), 0., 0.);
        }
        // улёгся — больше не считаем
        if self.calm() || dt <= 0. {
            return;
        }
        self.busy += dt;
        let n = (dt / STEP).ceil();
        for _ in 0..n as usize {
            self.tick(&boxes, dt / n);
        }
        // сидя не затихает: заваливается он медленно
        let calm = self.parts.iter().all(|p| p.v.length() < 5. && p.w.length() < 1.) && (self.parts[1].q * Vec3::Z).z < 0.65;
        self.still = if self.busy > 7. { 1. } else if calm { self.still + dt } else { 0. };
    }

    fn tick(&mut self, boxes: &[[Vec3; 2]], h: f32) {
        if let Some(goal) = self.flop {
            // Ведём только таз, грудь и голову. Лапы и контакт с полом остаются у решателя.
            for p in &mut self.parts[..3] {
                let turn = near(goal * p.q.inverse()).to_scaled_axis();
                p.w = p.w.lerp((turn * 14.).clamp_length_max(7.), (h * 82.).min(1.));
            }
        }
        for p in &mut self.parts {
            p.was = (p.x, p.q);
            p.v.z -= GRAVITY * h;
            p.x += p.v * h;
            p.turn(p.w * h);
        }
        let up = self.parts[1].q * Vec3::Z;
        if self.flop.is_none() && up.z > 0.4 {
            // не лёг сразу — упёрся головой или стволом, тогда набок
            let lean = up.truncate();
            let to = lean * 2. + self.way + lean.perp() * 8. * ss(0.6, 1.2, self.t);
            let tip = Vec3::Z.cross(to.normalize_or_zero().extend(0.)) * TIP * h * h;
            self.parts[..3].iter_mut().for_each(|p| p.turn(tip));
        }
        let k = ss(0., 0.25, self.t);
        for j in &self.joints {
            let Ok([a, b]) = self.parts.get_disjoint_mut([j.up, j.part]) else { continue };
            let (ra, rb) = (a.q * j.from.lerp(j.calm, k), b.q * j.own);
            let gap = b.x + rb - a.x - ra;
            if let Some(n) = gap.try_normalize() {
                let f = gap / (a.give(ra, n) + b.give(rb, n));
                a.push(ra, f);
                b.push(rb, -f);
            }
            let r = j.axis.inverse() * near(a.q.inverse() * b.q).to_scaled_axis();
            let fit = r.clamp(j.lo, j.hi);
            if fit != r {
                let goal = a.q * Quat::from_scaled_axis(j.axis * fit);
                let e = near(goal * b.q.inverse()).to_scaled_axis().clamp_length_max(25. * h) / (a.i + b.i);
                a.turn(-e * a.i);
                b.turn(e * b.i);
            }
        }
        for limb in LIMBS {
            for body in 0..3 {
                let Ok([a, b]) = self.parts.get_disjoint_mut([body, limb]) else { continue };
                // середина и дальний конец: он напротив сустава
                let tip = self.joints.get(limb - 1).map_or(Vec3::ZERO, |j| -j.own);
                for r in [Vec3::ZERO, tip] {
                    let (rb, size) = (b.q * r, a.size + 0.6);
                    let ra = b.x + rb - a.x;
                    let l = a.q.inverse() * ra;
                    let s = (l / size).length();
                    if !(0.05..1.).contains(&s) {
                        continue;
                    }
                    let n = a.q * (l / (size * size)).normalize();
                    let gone = (b.moved(rb) - a.moved(ra)).dot(n);
                    let f = n * (l.length() * (1. / s - 1.)).min(EASE * h - gone).max(0.) / (a.give(ra, n) + b.give(rb, n));
                    a.push(ra, -f);
                    b.push(rb, f);
                }
            }
        }
        let hub = self.parts[0].x;
        for p in &mut self.parts {
            for k in 0..WAYS.len() {
                let deep = -(p.x + p.q * p.hull[k]).z;
                if deep > 0. {
                    p.land(k, Vec3::Z, deep, h);
                }
                for &b in boxes {
                    if let Some((n, deep)) = out(p.x + p.q * p.hull[k], hub, b) {
                        p.land(k, n, deep, h);
                    }
                }
            }
        }
        for p in &mut self.parts {
            p.v = ((p.x - p.was.0) / h).clamp_length_max(300.) * (1. - 0.4 * h);
            p.w = (near(p.q * p.was.1.inverse()).xyz() * 2. / h).clamp_length_max(30.) * (1. - 2. * h);
        }
        for j in &self.joints {
            let Ok([a, b]) = self.parts.get_disjoint_mut([j.up, j.part]) else { continue };
            let f = (b.w - a.w) * LIMP * h / (a.i + b.i);
            a.w += f * a.i;
            b.w -= f * b.i;
        }
    }

    /// Поза фигуры, которая стоит в `place`.
    pub fn pose(&self, m: &Model, hat: Option<(usize, &Model)>, swing: impl Fn(f32) -> Quat) -> Pose {
        let rest = |b: usize| m.bones[b].rest;
        let base = self.parts[0].x.with_z(0.);
        let k = ss(0., 0.35, self.t);
        let (mut q, mut p) = (vec![Quat::IDENTITY; m.bones.len()], vec![Vec3::ZERO; m.bones.len()]);
        for (part, bone) in self.parts.iter().zip(PARTS.iter().map(|p| p.0).chain([m.gun])) {
            (q[bone], p[bone]) = (part.q, part.x - base + part.q * (rest(bone) - part.c));
        }
        // поясница и шея — посередине между соседями
        for b in [1, 3] {
            let end = |c: usize| p[c] + q[c] * (rest(b) - rest(c));
            (q[b], p[b]) = (q[b - 1].slerp(q[b + 1], 0.5), end(b - 1).midpoint(end(b + 1)));
        }
        for b in (5..q.len()).filter(|&b| b != m.gun && PARTS.iter().all(|p| p.0 != b)) {
            let (up, [from, calm]) = (m.bones[b].up, self.loose[b]);
            q[b] = (q[up] * from.0.slerp(calm.0, k)).normalize();
            p[b] = p[up] + q[up] * from.1.lerp(calm.1, k);
            // хвост, уши и усики ложатся на землю, а не уходят в неё; перья сидят на лапах
            if !(m.bones[b].ear || b > 36) || ARMS.iter().any(|&a| m.under(b, a)) {
                continue;
            }
            let tip = (b + 1..q.len()).find(|&c| c != m.gun && m.bones[c].up == b).map_or(rest(b) * 2. - rest(up), rest);
            let way = q[b] * (tip - rest(b));
            let long = way.length();
            // хвост ещё и обвисает
            let sag = if m.under(b, 37) && m.bones[37].up == 0 { 0.6 * k * long } else { 0. };
            let z = (way.z - sag).max(0.7 - p[b].z).clamp(-0.97 * long, 0.97 * long);
            if long > 0.01 && z != way.z {
                let to = (way.truncate().normalize_or(Vec2::X) * (long * long - z * z).sqrt()).extend(z);
                q[b] = Quat::from_rotation_arc(way / long, to / long) * q[b];
            }
        }
        let mut pose = m.wear(q, p, Vec3::new(1., 1., 0.), hat, swing);
        pose.squash = self.squash.lerp(pose.squash, ss(0., 0.2, self.t));
        pose.lid = ss(0.05, 0.3, self.t);
        pose
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::{CHARACTERS, HATS, raw};

    #[test]
    fn playing_dead_settles_on_one_side() {
        for (i, who) in CHARACTERS.iter().enumerate() {
            let m = Model::new(&raw(&format!("clay/{}.png", who.key)));
            let mut pose = m.pose(None, |_| Quat::IDENTITY, &[(IDLE, 1., 1.)], None);
            let base = Transform::from_rotation(Quat::from_rotation_z(i as f32));
            let play = crate::emote::Play { what: crate::emote::Gesture::PlayDead, t: 0.2 };
            m.gesture(who.key, &mut pose, base, play, false);
            let mut doll = Doll::new(&m, None, None, &pose, &base, Vec3::ZERO, Blow::default());
            doll.flop(base.rotation);
            for _ in 0..54 {
                doll.haul(Vec2::ZERO, Vec2::ZERO, 0., 0.33);
                doll.step(std::iter::empty(), 1. / 30.);
            }
            let head = m.face(&doll.pose(&m, None, |_| Quat::IDENTITY)).1;
            assert!((head * Vec3::X).z.abs() > 0.55, "{}: не лёг на бок", who.key);
            assert!((head * Vec3::Y).dot(base.rotation * Vec3::Y) > 0.5, "{}: отвернулся", who.key);
        }
    }

    /// Оглушённого толкнули: обмяк, лежит у своего места в игре, а встаёт без рывка и не растягивая лап; добили лежачего — поза та же.
    #[test]
    fn stunned_gets_up() {
        for (c, who) in CHARACTERS.iter().enumerate() {
            let m = Model::new(&raw(&format!("clay/{}.png", who.key)));
            let hat = Model::new(&raw(&format!("clay/{}.png", HATS[1 + c % (HATS.len() - 1)].key)));
            let hat = Some((1 + c % (HATS.len() - 1), &hat));
            let stand = |clip| m.pose(hat, |_| Quat::IDENTITY, &[(clip, 3., 1.)], None);
            // на возвышении, толкнули вправо: место уезжает и тормозит, как в игре
            let floor = 6.;
            let base = Transform::from_xyz(5., 3., 0.).with_rotation(Quat::from_rotation_z(c as f32));
            let mut doll = Doll::new(&m, hat, None, &stand(RUN), &base, Vec3::ZERO, Blow { push: Vec3::new(130., 0., 30.), head: false });
            let (mut at, mut knock) = (base.translation.truncate(), 130.);
            let dt = 1. / 60.;
            for _ in 0..60 {
                let way = Vec2::X * knock * dt;
                (at, knock) = (at + way, knock * (-5. * dt).exp());
                doll.haul(at, way, floor, 1. - (-12. * dt).exp());
                doll.step(std::iter::empty(), dt);
                assert!(doll.place().translation.truncate().distance(at) < 9., "{}: отбился от места", who.key);
            }
            let (lay, down) = (doll.place(), doll.pose(&m, hat, |_| Quat::IDENTITY));
            assert!(doll.mid().z - floor < m.crown(None) * 0.5, "{}: не лёг, грудь на {}", who.key, doll.mid().z - floor);
            assert_eq!(lay.translation.z, floor);

            let (up, to) = (stand(IDLE), Transform::from_translation(at.extend(floor)).with_rotation(Quat::from_rotation_z(1.)));
            let spots = |pose: &Pose, at: &Transform| -> Vec<Vec3> { (0..m.bones.len()).map(|b| at.transform_point(pose.spot(b, m.bones[b].rest))).collect() };
            let far = |a: &[Vec3], b: &[Vec3]| a.iter().zip(b).map(|(a, b)| a.distance(*b)).fold(0., f32::max);
            let rise = |k: f32| spots(&m.rise(&down, &lay, &up, &to, k), &to);
            assert!(far(&rise(0.), &spots(&down, &lay)) < 0.05, "{}: дёрнулся, вставая", who.key);
            assert!(far(&rise(1.), &spots(&up, &to)) < 0.05, "{}: не встал", who.key);
            let (half, ends) = (rise(0.5), [spots(&down, &lay), spots(&up, &to)]);
            for (b, bone) in m.bones.iter().enumerate().skip(1).filter(|b| b.0 != m.gun) {
                let long = |s: &[Vec3]| s[b].distance(s[bone.up]);
                assert!(long(&half) < long(&ends[0]).max(long(&ends[1])) + 0.05, "{}: кость {b} растянулась", who.key);
            }

            let hit = Doll::new(&m, hat, None, &down, &lay, Vec3::ZERO, Blow { push: Vec3::Z * 70., head: true });
            // уши под шапкой не в счёт: их `wear` прижимает заново
            for b in PARTS.map(|p| p.0) {
                let (a, b) = (spots(&down, &lay)[b], hit.place().transform_point(hit.pose(&m, hat, |_| Quat::IDENTITY).spot(b, m.bones[b].rest)));
                assert!(a.truncate().distance(b.truncate()) < 0.05, "{}: добитый дёрнулся {a} {b}", who.key);
            }
        }
    }

    /// Все двенадцать из разных поз, с шапкой и без, в чистом поле и у стены: ложатся на землю, не рвутся, ствол рядом.
    #[test]
    fn everyone_goes_limp() {
        let guns = Model::new(&raw("clay/guns.png"));
        let hats: Vec<Model> = HATS[1..].iter().map(|h| Model::new(&raw(&format!("clay/{}.png", h.key)))).collect();
        let wall = [Vec3::new(9., -40., 0.), Vec3::new(13., 40., 26.)];
        for (c, who) in CHARACTERS.iter().enumerate() {
            let m = Model::new(&raw(&format!("clay/{}.png", who.key)));
            for (n, clip) in [IDLE, RUN, SIT, AIM].into_iter().enumerate() {
                let hat = (n % 2 == 1).then(|| (c % hats.len() + 1, &hats[c % hats.len()]));
                let gun = Weapon::ALL[n];
                let start = m.pose(hat, |_| Quat::IDENTITY, &[(clip, 3., 1.)], Some(((AIM, 0.), 0., Some(gun))));
                // третий тычет стволом в стену насквозь
                let base = Transform::from_xyz(c as f32 * 0.5, 0., 0.).with_rotation(Quat::from_rotation_z([0., 1.6, -1.57, 2.4][n]));
                let boxes = if n > 1 { vec![wall] } else { vec![] };
                let blow = Blow { push: Vec3::new(90., 20., 0.), head: n == 3 };
                let mut doll = Doll::new(&m, hat, Some((gun, &guns)), &start, &base, Vec3::Y * 40., blow);
                // первый кадр — та же поза: без рывка
                let (first, at) = (doll.pose(&m, hat, |_| Quat::IDENTITY), doll.place());
                for b in PARTS.map(|p| p.0) {
                    let (a, b) = (base.transform_point(start.spot(b, m.bones[b].rest)), at.transform_point(first.spot(b, m.bones[b].rest)));
                    assert!(a.distance(b) < 0.05, "{}: дёрнулся {a} {b}", who.key);
                }
                let mut high: f32 = 0.;
                for _ in 0..480 {
                    doll.step(boxes.iter().copied(), 1. / 60.);
                    high = high.max(doll.mid().z);
                    for j in &doll.joints {
                        let (a, b) = (&doll.parts[j.up], &doll.parts[j.part]);
                        let gap = (a.x + a.q * j.from.lerp(j.calm, ss(0., 0.25, doll.t))).distance(b.x + b.q * j.own);
                        assert!(gap < 1.2, "{} {n}: сустав {} разошёлся на {gap}", who.key, j.part);
                    }
                }
                let (pose, at) = (doll.pose(&m, hat, |_| Quat::IDENTITY), doll.place());
                let ends = || doll.parts.iter().flat_map(|p| p.hull.map(|e| p.x + p.q * e));
                let lo = ends().fold(f32::MAX, |lo, p| lo.min(p.z));
                let tall = m.crown(None);
                assert!(at.translation.is_finite() && pose.bones.iter().all(|b| b.is_finite()), "{}: числа сломались", who.key);
                assert!(lo > -0.6, "{} {n}: провалился на {lo}", who.key);
                assert!(high < tall * 1.3, "{} {n}: взлетел на {high}", who.key);
                assert!(doll.mid().z < tall * 0.5, "{} {n}: не лёг, грудь на {}", who.key, doll.mid().z);
                assert!(doll.calm(), "{} {n}: не затих", who.key);
                let gun = &doll.parts[GUN];
                assert!(gun.x.z < 9. && gun.x.distance(at.translation) < 36., "{} {n}: ствол не рядом: {}", who.key, gun.x - at.translation);
                // у стены может и сесть, а в поле только лежит: полулёжа, на хвосте или шапке, выходит до 0,78, сидя — от 0,8.
                // Как именно ляжет, решают последние знаки чисел: на Linux и маке по-разному
                assert!(!boxes.is_empty() || (doll.parts[1].q * Vec3::Z).z < 0.8, "{} {n}: сидит", who.key);
                if !boxes.is_empty() {
                    let deep = ends().filter_map(|p| out(p, doll.parts[0].x, wall)).map(|o| o.1).fold(0., f32::max);
                    assert!(deep < 0.6, "{} {n}: в стене на {deep}", who.key);
                    // стену убрали — не висит в воздухе
                    doll.step(std::iter::empty(), 1. / 60.);
                    assert!(!doll.calm(), "{} {n}: не проснулся", who.key);
                }
                for _ in 0..300 {
                    doll.step(std::iter::empty(), 0.1);
                }
                assert!(doll.gone(), "{} {n}: не убрали", who.key);
            }
        }
    }
}
