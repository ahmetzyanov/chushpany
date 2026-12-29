//! Дорога «Не глуши»: по зерну собирает цепочку кусков, развилки, деревья, столбы, места с вещами и блокпосты.
//! Всё в метрах, считается один раз на старте и дальше не меняется. Осевая всегда идёт вправо (x растёт),
//! поэтому дорога сама себя не пересечёт, а ближайшая точка находится по x без перебора.
use super::*;
use crate::zhiguli_car::Body;
use rand::{SeedableRng, rngs::StdRng};

/// Шаг точек осевой.
pub(super) const STEP: f32 = 2.;
/// Сколько ехать от старта до финиша.
pub(super) const LENGTH: f32 = 6500.;
/// Половина обычной дороги и моста.
pub(super) const HALF: f32 = 3.5;
pub(super) const BRIDGE: f32 = 2.15;
/// На сколько бак: не дальше этого нужна новая канистра.
pub(super) const TANK: f32 = 2600.;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Kind {
    Straight,
    Bends,
    Bridge,
    Swamp,
    Ford,
    Cut,
    Stash,
    Post,
    /// Развилка: короткая ветка — в `paths[0]`, длинная — отдельным путём.
    Fork,
    Finish,
}

impl Kind {
    pub fn heavy(self) -> bool {
        !matches!(self, Kind::Straight | Kind::Stash | Kind::Finish)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Ground {
    Asphalt,
    Dirt,
    /// Насколько проваливается колесо, 0..1.
    Mud(f32),
    /// Брод: глубина воды, м.
    Water(f32),
    Verge,
}

impl Ground {
    pub fn grip(self) -> f32 {
        match self {
            Ground::Asphalt => 0.95,
            Ground::Dirt => 0.74,
            Ground::Mud(deep) => 0.52 - 0.36 * deep,
            Ground::Water(_) => 0.6,
            Ground::Verge => 0.44,
        }
    }
    /// Сопротивление качению в долях нагрузки: стоячее и на каждый м/с.
    pub fn drag(self) -> (f32, f32) {
        match self {
            Ground::Asphalt => (0.010, 0.0),
            Ground::Dirt => (0.022, 0.002),
            Ground::Mud(deep) => (0.045 + 0.09 * deep, 0.007 + 0.006 * deep),
            Ground::Water(deep) => (0.03 + 0.05 * deep, 0.01 + 0.02 * deep),
            Ground::Verge => (0.055, 0.008),
        }
    }
    /// Сколько грязи летит из-под колёс.
    pub fn dirty(self) -> f32 {
        match self {
            Ground::Mud(deep) => 0.35 + 0.65 * deep,
            Ground::Verge => 0.12,
            Ground::Dirt => 0.04,
            _ => 0.,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Trouble {
    Flat,
    Hood,
    Glass,
    Boil,
}

/// Точка осевой: место, куда едут, кривизна (плюс — влево), полуширина, метр от старта и номер куска.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sample {
    pub p: Vec2,
    pub t: Vec2,
    pub half: f32,
    pub d: f32,
    pub piece: u16,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Piece {
    pub kind: Kind,
    pub from: f32,
    pub to: f32,
    pub trouble: Option<Trouble>,
    /// Насколько вокруг лес: 0 — степь, 1 — чаща.
    pub wood: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum What {
    Tree,
    /// Столбик у обочины: машине ничего, а открытой двери и зацеперу — удар.
    Marker,
    Pole,
    Rail,
    /// Ветка просеки: бьёт только двери и тех, кто снаружи.
    Branch,
    /// Укрытие и будка на блокпосте, сараи и ржавые машины в местах.
    Cover,
    Booth,
    Shed,
    Wreck,
}

/// Препятствие: прямоугольник, повёрнутый по `t`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Solid {
    pub what: What,
    pub at: Vec2,
    pub t: Vec2,
    pub half: Vec2,
    pub tall: f32,
    /// Разный вид одинаковых вещей.
    pub seed: f32,
}

impl Solid {
    pub fn corners(&self) -> [Vec2; 4] {
        let (x, y) = (self.t * self.half.x, self.t.perp() * self.half.y);
        [x + y, x - y, -x - y, y - x].map(|c| self.at + c)
    }
    /// Из мира в свои оси.
    pub fn local(&self, q: Vec2) -> Vec2 {
        let d = q - self.at;
        Vec2::new(d.dot(self.t), self.t.perp_dot(d))
    }
    /// Кузов об это бьётся.
    pub fn hard(&self) -> bool {
        !matches!(self.what, What::Marker | What::Branch)
    }
    /// Куда вытолкнуть кружок радиуса `r`, если он внутри.
    pub fn push(&self, q: Vec2, r: f32) -> Option<Vec2> {
        let (l, half) = (self.local(q), self.half + r);
        if l.abs().cmpge(half).any() {
            return None;
        }
        let deep = half - l.abs();
        let out = if deep.x < deep.y { Vec2::X * deep.x * if l.x < 0. { -1. } else { 1. } } else { Vec2::Y * deep.y * if l.y < 0. { -1. } else { 1. } };
        Some(self.t * out.x + self.t.perp() * out.y)
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Guard {
    pub at: Vec2,
    pub yaw: f32,
    pub weapon: Weapon,
}

/// Блокпост: где шлагбаум, куда через него едут, где шипы и кто охраняет.
#[derive(Clone, Debug)]
pub(super) struct Checkpoint {
    pub path: u8,
    pub d: f32,
    pub at: Vec2,
    pub t: Vec2,
    /// С какой стороны стойка шлагбаума: 1 — слева.
    pub side: f32,
    /// Середина полосы шипов.
    pub spikes: Option<Vec2>,
    pub guards: Vec<Guard>,
}

/// Полуширина полосы шипов поперёк дороги и вдоль неё. С другого края её можно объехать.
pub(super) const SPIKES: Vec2 = Vec2::new(0.35, 1.7);

/// Яма в асфальте: середина, радиус и глубина, 0..1.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Pit {
    pub at: Vec2,
    pub r: f32,
    pub deep: f32,
}

#[derive(Clone, Default)]
pub(super) struct Road {
    /// Нулевой путь — от старта до финиша, остальные — длинные ветки развилок.
    pub paths: Vec<Vec<Sample>>,
    pub pieces: Vec<Piece>,
    /// По возрастанию x.
    pub solids: Vec<Solid>,
    pub loot: Vec<(Ware, Vec2)>,
    pub posts: Vec<Checkpoint>,
    /// По возрастанию x.
    pub pits: Vec<Pit>,
    pub len: f32,
}

/// Точка на дороге: путь, метр, сдвиг влево от осевой, куда едут, полуширина и грунт.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Spot {
    pub path: u8,
    pub d: f32,
    pub lane: f32,
    pub way: Vec2,
    pub half: f32,
    pub piece: usize,
    pub ground: Ground,
}

/// Случайное 0..1 от двух целых: одно и то же у всех и всегда.
pub(super) fn dice(a: i32, b: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9e37_79b1) ^ (b as u32).wrapping_mul(0x85eb_ca77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) >> 8) as f32 / 16_777_216.
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// Осевая куска в его осях: направление на `s` метре. Все куски кончаются тем же направлением, каким начались.
fn heading(kind: Kind, s: f32, len: f32, turn: f32) -> f32 {
    let edge = smooth(s / 22.) * smooth((len - s) / 22.);
    let (wide, waves) = match kind {
        Kind::Bends => (0.72, 2.),
        Kind::Cut => (0.26, 1.),
        Kind::Swamp => (0.2, 1.5),
        _ => (0., 1.),
    };
    turn * wide * edge * (s / len * waves * TAU).sin_x()
}

impl Road {
    pub fn new(seed: u32) -> Road {
        let mut rng = GameRng(StdRng::seed_from_u64(seed as u64));
        let mut road = Road { paths: vec![vec![]], ..default() };
        let plan = plan(&mut rng);
        // середина дороги — у начала координат: на краях f32 точнее
        let (mut at, mut yaw, mut d) = (Vec2::new(-LENGTH * 0.47, 0.), 0f32, 0f32);
        for &(kind, len) in &plan {
            let piece = road.pieces.len() as u16;
            let turn = if rng.chance(0.5) { 1. } else { -1. };
            let from = d;
            // куда дорога клонится в целом: не дальше трети радиана от «вправо»
            let next = if kind.heavy() { yaw } else { rng.range(-0.32, 0.32) };
            if kind == Kind::Fork {
                let (short, long) = fork(at, yaw, len, turn);
                let n = short.len();
                for (i, (p, t)) in short.into_iter().enumerate() {
                    road.paths[0].push(Sample { p, t, half: HALF, d: from + i as f32 * STEP, piece });
                }
                d = from + n as f32 * STEP;
                let m = long.len() as f32;
                road.paths.push(long.into_iter().enumerate().map(|(i, (p, t))| Sample { p, t, half: HALF, d: from + (d - from) * i as f32 / m, piece }).collect());
                at += dir(yaw) * len;
            } else {
                let n = (len / STEP) as usize;
                for i in 0..n {
                    let s = i as f32 * STEP;
                    let a = yaw + (next - yaw) * smooth(s / len) + heading(kind, s, len, turn);
                    let t = dir(a);
                    let half = if kind == Kind::Bridge { HALF + (BRIDGE - HALF) * smooth((len * 0.5 - (s - len * 0.5).abs()) / 14.) } else { HALF };
                    road.paths[0].push(Sample { p: at, t, half, d, piece });
                    at += t * STEP;
                    d += STEP;
                }
                yaw = next;
            }
            road.pieces.push(Piece { kind, from, to: d, trouble: None, wood: 0. });
        }
        road.len = d - 60.;
        road.wood(&mut rng);
        road.troubles(&mut rng);
        road.furnish(&mut rng);
        road.plant(&mut rng);
        road.solids.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
        road.dig(&mut rng);
        road
    }

    /// Ямы на асфальте: по одной и по две, всегда можно объехать.
    fn dig(&mut self, rng: &mut GameRng) {
        let mut d = 34.;
        while d < self.len {
            let half = HALF - 0.6;
            let lane = rng.range(-half, half);
            let two = rng.chance(0.35);
            for (d, lane) in [(d, lane), (d + rng.range(1.2, 3.), lane - rng.range(0.9, 1.7) * lane.signum())].into_iter().take(1 + two as usize) {
                let pit = Pit { at: self.pose(0, d, lane).0, r: rng.range(0.32, 0.7), deep: rng.range(0.45, 1.) };
                // по всей яме — асфальт, и на нём никто не стоит
                let clean = [-1., 0., 1.].iter().all(|k| self.find(self.pose(0, d + k * 2., lane).0).ground == Ground::Asphalt);
                if clean && !self.posts.iter().any(|p| p.at.distance(pit.at) < 12.) {
                    self.pits.push(pit);
                }
            }
            d += rng.range(9., 24.);
        }
        self.pits.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
    }

    /// Высота дороги под точкой, м. Асфальт ровный — на нём только ямы; на грунте и обочине бугры, каждый виден
    /// (`ribbon` в `neglushi_land_view.rs` лепит по этому же), и каждый качает машину один раз.
    pub fn rise(&self, s: &Spot) -> f32 {
        let p = &self.pieces[s.piece];
        let dirt = if s.path > 0 || matches!(p.kind, Kind::Cut | Kind::Swamp | Kind::Ford) { 0.85 * smooth((s.d - p.from).min(p.to - s.d) / 5.) } else { 0. };
        let amp = dirt.max(smooth((s.lane.abs() - s.half + 0.2) / 0.8));
        // бугор на каждые пять с половиной метров, местами пропуск
        const CELL: f32 = 5.5;
        let n = (s.d / CELL).floor();
        let r = |k: i32| dice(n as i32, 40 + k + s.path as i32 * 10);
        if amp <= 0. || r(0) < 0.2 {
            return 0.;
        }
        let u = (s.d - (n + 0.35 + 0.3 * r(1)) * CELL) / (0.75 + 0.55 * r(2));
        // у одного колеса бугор выше, чем у другого
        let side = 0.65 + 0.35 * (s.lane * if r(3) < 0.5 { -1.3 } else { 1.3 }).clamp(-1., 1.);
        amp * side * (0.05 + 0.055 * r(4)) * (1. - u * u).max(0.).powi(2)
    }

    /// Глубина ямы под точкой, 0..1.
    pub fn pit(&self, q: Vec2) -> f32 {
        let a = self.pits.partition_point(|p| p.at.x < q.x - 1.);
        self.pits[a..].iter().take_while(|p| p.at.x <= q.x + 1.).filter(|p| p.at.distance_squared(q) < p.r * p.r).map(|p| p.deep).fold(0., f32::max)
    }

    /// Точка на `d` метре пути, на `lane` левее осевой.
    pub fn pose(&self, path: u8, d: f32, lane: f32) -> (Vec2, Vec2) {
        let s = &self.paths[path as usize];
        let i = s.partition_point(|q| q.d <= d).clamp(1, s.len() - 1);
        let (a, b) = (s[i - 1], s[i]);
        let k = (d - a.d) / (b.d - a.d);
        let t = a.t.lerp(b.t, k.clamp(0., 1.)).normalize();
        (a.p.lerp(b.p, k) + t.perp() * lane, t)
    }

    /// Ближайшая точка осевой этого пути: номер отрезка и сдвиг.
    fn nearest(path: &[Sample], q: Vec2) -> (usize, f32) {
        let mid = path.partition_point(|s| s.p.x <= q.x);
        // вбок от крутой дороги ближайшая точка уходит по x: чем дальше, тем шире ищем
        let far = path[mid.clamp(1, path.len()) - 1].p.distance(q).min(60.);
        let wide = (far / STEP) as usize + 2;
        let (a, b) = (mid.saturating_sub(wide), (mid + wide).min(path.len()));
        let i = (a..b).min_by(|&i, &j| path[i].p.distance_squared(q).total_cmp(&path[j].p.distance_squared(q))).unwrap_or(0);
        (i, path[i].t.perp_dot(q - path[i].p))
    }

    /// Где точка на дороге. На развилке — на той ветке, что ближе.
    pub fn find(&self, q: Vec2) -> Spot {
        let mut best = (f32::MAX, 0, 0, 0f32);
        for (k, path) in self.paths.iter().enumerate() {
            let (first, last) = (path[0].p.x, path[path.len() - 1].p.x);
            if k > 0 && (q.x < first - 2. || q.x > last + 2.) {
                continue;
            }
            let (i, lane) = Self::nearest(path, q);
            let gap = path[i].p.distance_squared(q);
            if gap < best.0 {
                best = (gap, k, i, lane);
            }
        }
        let (_, k, i, lane) = best;
        let s = self.paths[k][i];
        let d = s.d + (q - s.p).dot(s.t).clamp(-STEP, STEP);
        let mut spot = Spot { path: k as u8, d, lane, way: s.t, half: s.half, piece: s.piece as usize, ground: Ground::Verge };
        spot.ground = self.ground(&spot);
        spot
    }

    /// Доля куска, на которой стоит точка.
    fn along(&self, s: &Spot) -> f32 {
        let p = &self.pieces[s.piece];
        ((s.d - p.from) / (p.to - p.from)).clamp(0., 1.)
    }

    pub fn ground(&self, s: &Spot) -> Ground {
        let k = self.along(s);
        let kind = self.pieces[s.piece].kind;
        // длинная ветка развилки идёт через болото
        let swamp = kind == Kind::Swamp || s.path > 0;
        if swamp {
            let deep = smooth((0.5 - (k - 0.5).abs()) / 0.14);
            if deep > 0.02 && s.lane.abs() < s.half + 1.5 {
                // лужи: то левая колея глубже, то правая
                let wave = (s.d * 0.21).sin_x() * 0.5 + (s.d * 0.087 + 1.7).sin_x() * 0.5;
                let rut = 1. - ((s.lane - wave * 1.9) / 2.3).powi(2);
                return Ground::Mud((deep * (0.3 + 0.7 * rut.max(0.))).clamp(0., 1.));
            }
        }
        if s.lane.abs() > s.half {
            // объезд блокпоста — по раскисшей обочине
            return if kind == Kind::Post && s.lane.abs() < 9. { Ground::Mud(0.25) } else { Ground::Verge };
        }
        match kind {
            Kind::Ford => {
                let deep = smooth((0.5 - (k - 0.5).abs() - 0.22) / 0.12) * 0.45;
                if deep > 0.01 { Ground::Water(deep) } else { Ground::Dirt }
            }
            Kind::Cut | Kind::Swamp => Ground::Dirt,
            _ if s.path > 0 => Ground::Dirt,
            _ => Ground::Asphalt,
        }
    }

    /// Препятствия не дальше `r` от точки.
    pub fn near(&self, q: Vec2, r: f32) -> impl Iterator<Item = &Solid> {
        // самое длинное препятствие — секция перил, 4 метра
        let r = r + 4.2;
        let a = self.solids.partition_point(|s| s.at.x < q.x - r);
        self.solids[a..].iter().take_while(move |s| s.at.x <= q.x + r).filter(move |s| (s.at.y - q.y).abs() <= r)
    }

    // ------------------------------------------------------------ что где стоит

    fn wood(&mut self, rng: &mut GameRng) {
        let mut wood = 0.35;
        for p in &mut self.pieces {
            wood = (wood + rng.range(-0.4, 0.4)).clamp(0.05, 0.8);
            p.wood = match p.kind {
                Kind::Cut => 1.,
                Kind::Post => wood.min(0.25),
                Kind::Stash => wood.min(0.4),
                Kind::Swamp => wood.max(0.45),
                _ => wood,
            };
        }
    }

    /// Беда, которой нужна вещь, — только после места, где эта вещь лежала. Первый километр — на разгон.
    fn troubles(&mut self, rng: &mut GameRng) {
        // запаска едет с самого начала
        let (mut spare, mut since) = (1, 0f32);
        let mut last = None;
        for p in &mut self.pieces {
            since += p.to - p.from;
            if p.kind == Kind::Stash {
                spare += 1;
            }
            if p.from < 450. || p.kind.heavy() || since < 540. || matches!(p.kind, Kind::Finish) {
                continue;
            }
            let mut list = vec![Trouble::Hood, Trouble::Glass, Trouble::Boil];
            if spare > 0 {
                list.extend([Trouble::Flat; 2]);
            }
            list.retain(|t| Some(*t) != last);
            // первая беда — всегда колесо: домкрат и запаска уже в кузове, а дело есть всем
            let t = rng.pick(&list).filter(|_| last.is_some()).or(Some(Trouble::Flat));
            if t == Some(Trouble::Flat) {
                spare -= 1;
            }
            (p.trouble, last, since) = (t, t, 0.);
        }
    }

    fn put(&mut self, what: What, (at, t): (Vec2, Vec2), half: Vec2, tall: f32, seed: f32) {
        self.solids.push(Solid { what, at, t, half, tall, seed });
    }

    /// Мосты, места с вещами и блокпосты.
    fn furnish(&mut self, rng: &mut GameRng) {
        let mut forks = 0;
        let mut finds = 0;
        for k in 0..self.pieces.len() {
            let p = self.pieces[k];
            let mid = (p.from + p.to) * 0.5;
            match p.kind {
                Kind::Bridge => {
                    let (a, b) = (p.from + 14., p.to - 14.);
                    let n = ((b - a) / 4.).ceil();
                    for i in 0..n as usize {
                        for side in [-1., 1.] {
                            let pose = self.pose(0, a + (i as f32 + 0.5) * (b - a) / n, side * (BRIDGE + 0.12));
                            self.put(What::Rail, pose, Vec2::new((b - a) / n * 0.5, 0.09), 1., rng.f());
                        }
                    }
                }
                Kind::Cut => {
                    // ветки висят над самым краем: закрытая дверь проходит, открытая — нет
                    let mut d = p.from + 18.;
                    while d < p.to - 18. {
                        let side = if rng.chance(0.5) { 1. } else { -1. };
                        let pose = self.pose(0, d, side * rng.range(2.75, 3.3));
                        self.put(What::Branch, pose, Vec2::new(0.12, 0.7), 1.9, rng.f());
                        d += rng.range(5., 10.);
                    }
                }
                Kind::Stash => {
                    finds += 1;
                    self.stash(mid, finds, rng);
                }
                Kind::Post => self.post(0, p.from + (p.to - p.from) * 0.72, rng),
                Kind::Fork => {
                    forks += 1;
                    self.post(0, mid, rng);
                    // на длинной ветке — своё место, иначе ехать туда незачем
                    let path = forks as u8;
                    let (at, t) = self.pose(path, p.from + (p.to - p.from) * 0.2, 7.5);
                    self.loot.push((Ware::Can(1.), at));
                    self.loot.push((Ware::Ammo, at + t * 1.4));
                    self.loot.push((Ware::Gun(Weapon::Rifle, 10), at - t * 1.2));
                    self.put(What::Wreck, (at + t.perp() * 2.4, t), Vec2::new(2.1, 0.85), 1.4, rng.f());
                }
                _ => {}
            }
        }
    }

    /// Гараж, заправка или свалка у дороги. Канистра есть всегда: дальше бака до следующей не бывает.
    fn stash(&mut self, d: f32, n: usize, rng: &mut GameRng) {
        let side = if rng.chance(0.5) { 1. } else { -1. };
        let shed = self.pose(0, d + 4., side * 12.5);
        self.put(What::Shed, shed, Vec2::new(4.2, 2.6), 3.2, rng.f());
        let wreck = self.pose(0, d - 8., side * rng.range(8.5, 10.));
        let lean = rng.range(-0.5, 0.5);
        self.put(What::Wreck, (wreck.0, dir(lean).rotate(wreck.1)), Vec2::new(2.1, 0.85), 1.4, rng.f());
        let mut list = vec![Ware::Can(1.), Ware::Wheel(Tyre::Whole)];
        list.push(if n % 2 == 1 { Ware::Water(1.) } else { Ware::Ammo });
        if rng.chance(0.3) {
            list.push(rng.pick(&[Ware::Gun(Weapon::Ak, 30), Ware::Gun(Weapon::Rifle, 10)]).unwrap());
        }
        for (i, w) in list.into_iter().enumerate() {
            let (at, _) = self.pose(0, d - 3. + i as f32 * 2.6 + rng.range(-0.5, 0.5), side * rng.range(6.6, 8.6));
            self.loot.push((w, at));
        }
        // свой домкрат легко забыть на обочине, а без него колёс не менять
        if n % 2 == 0 {
            self.loot.push((Ware::Jack, self.pose(0, d - 5.5, side * 6.8).0));
        }
    }

    fn post(&mut self, path: u8, d: f32, rng: &mut GameRng) {
        let side = if rng.chance(0.5) { 1. } else { -1. };
        let (at, t) = self.pose(path, d, 0.);
        let booth = self.pose(path, d + 2.5, side * 6.4);
        self.put(What::Booth, booth, Vec2::new(1.2, 1.1), 2.5, rng.f());
        let mut guards = vec![];
        let hard = d / LENGTH;
        let n = 2 + (hard * 2.2 + rng.f()) as usize;
        for i in 0..n {
            // укрытия по обе стороны дороги, стрелок — за своим
            let s = if i % 2 == 0 { side } else { -side };
            let (ahead, out) = (1. + i as f32 * 4.5 + rng.range(0., 2.), rng.range(4.6, 5.6));
            let cover = self.pose(path, d + ahead, s * out);
            // ниже глаз стоящего: пригнулся — спрятан, встал — стреляет поверх
            self.put(What::Cover, cover, Vec2::new(0.35, 1.), 0.62, rng.f());
            let (g, way) = self.pose(path, d + ahead + 1.1, s * (out + rng.range(-0.4, 0.4)));
            let weapon = if i == 0 || rng.chance(0.4) { Weapon::Ak } else { Weapon::Pistol };
            guards.push(Guard { at: g, yaw: (-way.y).atan2_x(-way.x), weapon });
        }
        let spikes = rng.chance(0.25 + 0.6 * hard).then(|| self.pose(path, d - 9., -side * 1.6).0);
        self.posts.push(Checkpoint { path, d, at, t, side, spikes, guards });
    }

    /// Деревья, столбики и столбы вдоль всех путей. Ничего не ставим на дорогу и туда, где лежат вещи.
    fn plant(&mut self, rng: &mut GameRng) {
        let mut list: Vec<Solid> = vec![];
        for k in 0..self.paths.len() {
            for i in 0..self.paths[k].len() {
                let s = self.paths[k][i];
                let piece = self.pieces[s.piece as usize];
                let calm = matches!(piece.kind, Kind::Straight | Kind::Bends | Kind::Finish);
                if k == 0 && calm && i % 12 == 0 {
                    for side in [-1., 1.] {
                        list.push(Solid { what: What::Marker, at: s.p + s.t.perp() * side * (s.half + 0.45), t: s.t, half: Vec2::splat(0.06), tall: 0.8, seed: rng.f() });
                    }
                }
                if k == 0 && i % 20 == 5 && !matches!(piece.kind, Kind::Bridge | Kind::Ford) {
                    list.push(Solid { what: What::Pole, at: s.p - s.t.perp() * (s.half + 3.2), t: s.t, half: Vec2::splat(0.14), tall: 6.5, seed: rng.f() });
                }
                for side in [-1., 1.] {
                    for row in 0..3 {
                        if !rng.chance(0.42 * piece.wood * piece.wood + 0.035) {
                            continue;
                        }
                        let first = if piece.kind == Kind::Cut { 1.3 } else { 2.6 };
                        let lane = s.half + first + row as f32 * 3.6 + rng.range(0., 3.2);
                        let at = s.p + s.t.perp() * side * lane + s.t * rng.range(-1., 1.);
                        let r = rng.range(0.16, 0.3);
                        list.push(Solid { what: What::Tree, at, t: s.t, half: Vec2::splat(r), tall: rng.range(6., 11.), seed: rng.f() });
                    }
                }
            }
        }
        let guards: Vec<Vec2> = self.posts.iter().flat_map(|p| p.guards.iter().map(|g| g.at).chain([p.at])).collect();
        let start = self.pose(0, START - 5., 0.).0;
        list.retain(|s| {
            let edge = if s.what == What::Marker { 0.2 } else { 1.1 };
            let road = self.paths.iter().any(|path| {
                let (i, lane) = Self::nearest(path, s.at);
                path[i].p.distance(s.at) < path[i].half + 12. && lane.abs() < path[i].half + edge
            });
            // место с вещами и двор перед сараем пустые; у блокпоста видно, кто где стоит
            let yard = self.loot.iter().any(|l| l.1.distance(s.at) < 3.5) || self.solids.iter().any(|o| o.at.distance(s.at) < o.half.length() + 1.5);
            // у старта просторно, а у ворот уже не лес, а улица: огни домов видно издалека
            let set = s.what == What::Tree && (start.distance(s.at) < 15. || self.find(s.at).d > self.len - 80. && s.seed > 0.12);
            !road && !yard && !set && !guards.iter().any(|g| g.distance(s.at) < 6.)
        });
        self.solids.extend(list);
    }
}

/// Развилка длиной `len` по прямой: короткая ветка почти прямая, длинная уходит вбок и возвращается.
type Line = Vec<(Vec2, Vec2)>;
fn fork(at: Vec2, yaw: f32, len: f32, turn: f32) -> (Line, Line) {
    let (x, y) = (dir(yaw), dir(yaw).perp() * turn);
    let line = |bulge: f32| {
        let f = |u: f32| {
            let s = (u * PI).sin_x();
            at + x * len * u + y * bulge * s * s
        };
        // точки через равное расстояние, и последняя — ровно в шаге от следующего куска
        let n = 4000;
        let at = |i: usize| f(i as f32 / n as f32);
        let whole: f32 = (0..n).map(|i| at(i).distance(at(i + 1))).sum();
        let count = (whole / STEP).round();
        let step = whole / count;
        let mut out: Line = vec![];
        let (mut last, mut left) = (at(0), 0f32);
        for i in 1..=n {
            let q = at(i);
            let gap = q.distance(last);
            if left <= gap && out.len() < count as usize {
                out.push((last, (q - last).normalize()));
                left += step;
            }
            left -= gap;
            last = q;
        }
        out
    };
    (line(-9.), line(58.))
}

/// Цепочка кусков: тяжёлые не идут подряд, перед блокпостом — прямая, до следующей канистры — не дальше бака.
fn plan(rng: &mut GameRng) -> Vec<(Kind, f32)> {
    let mut out = vec![(Kind::Straight, 130.), (Kind::Bends, 150.), (Kind::Straight, 90.), (Kind::Stash, 90.)];
    let mut d: f32 = out.iter().map(|p| p.1).sum();
    let (mut stash, mut post) = (d, 0f32);
    let mut bag: Vec<Kind> = vec![];
    while d < LENGTH - 260. {
        // блокпосты — на равных долях пути, один из них на развилке
        let due = LENGTH * [0.26, 0.47, 0.68, 0.86].get(post as usize).copied().unwrap_or(2.);
        let heavy = if d >= due {
            post += 1.;
            if post as usize % 2 == 0 { Kind::Fork } else { Kind::Post }
        } else {
            if bag.is_empty() {
                bag = vec![Kind::Bends, Kind::Bends, Kind::Bridge, Kind::Swamp, Kind::Ford, Kind::Cut];
                rng.shuffle(&mut bag);
                // на стыке мешков один кусок дважды не идёт
                if out.iter().rev().find(|p| p.0.heavy()).map(|p| p.0) == bag.last().copied() {
                    bag.reverse();
                }
            }
            bag.pop().unwrap()
        };
        let light = if d - stash > 800. { Kind::Stash } else { Kind::Straight };
        if light == Kind::Stash {
            stash = d;
        }
        let gun = matches!(heavy, Kind::Post | Kind::Fork);
        let mut push = |k: Kind, len: f32| {
            out.push((k, len));
            d += len;
        };
        // прямые длинные: на них и разгоняются, а повороты и мосты заставляют тормозить
        push(light, if light == Kind::Stash { 90. } else { rng.range(110., 210.) });
        if gun {
            // с сотни метров блокпост должно быть видно
            push(Kind::Straight, 110.);
        }
        push(heavy, match heavy {
            Kind::Bends => 160.,
            Kind::Bridge => 80.,
            Kind::Swamp => 130.,
            Kind::Ford => 80.,
            Kind::Cut => 120.,
            Kind::Post => 110.,
            _ => 270.,
        });
    }
    out.push((Kind::Straight, 100.));
    out.push((Kind::Finish, 160.));
    out
}

/// Кузов для столкновений — тот же, что у модели.
pub(super) const VAN: Body = Body::Gazelle;

#[cfg(test)]
mod tests {
    use super::*;

    fn roads() -> impl Iterator<Item = Road> {
        (0..24).map(|k| Road::new(k * 7919 + 3))
    }

    #[test]
    fn same_seed_same_road() {
        let (a, b, c) = (Road::new(5), Road::new(5), Road::new(6));
        assert_eq!(a.pits, b.pits);
        let key = |r: &Road| (r.paths[0].iter().map(|s| (s.p, s.half)).collect::<Vec<_>>(), r.solids.len(), r.loot.len());
        assert!(key(&a) == key(&b) && key(&a) != key(&c));
    }

    /// Правила сборки из спеки.
    #[test]
    fn pieces_follow_the_rules() {
        for r in roads() {
            assert!((LENGTH * 0.9..LENGTH * 1.15).contains(&r.len), "{}", r.len);
            let kinds: Vec<Kind> = r.pieces.iter().map(|p| p.kind).collect();
            assert!(kinds.windows(2).all(|w| !(w[0].heavy() && w[1].heavy())), "{kinds:?}");
            for (i, k) in kinds.iter().enumerate() {
                if matches!(k, Kind::Post | Kind::Fork) {
                    assert_eq!(kinds[i - 1], Kind::Straight);
                }
            }
            assert!((3..=4).contains(&r.posts.len()), "{}", r.posts.len());
            for k in [Kind::Bends, Kind::Bridge, Kind::Swamp, Kind::Ford, Kind::Cut, Kind::Fork] {
                assert!(kinds.contains(&k), "нет {k:?}");
            }
            // бензин: от места с канистрой до следующего — меньше бака
            let mut last = 0.;
            for p in r.pieces.iter().filter(|p| matches!(p.kind, Kind::Stash | Kind::Finish)) {
                assert!(p.from - last < TANK * 0.8, "{}", p.from - last);
                last = p.from;
            }
            // запаска нужна не раньше, чем нашлась
            let mut spare = 1;
            for p in &r.pieces {
                spare += (p.kind == Kind::Stash) as i32;
                spare -= (p.trouble == Some(Trouble::Flat)) as i32;
                assert!(spare >= 0);
            }
            assert!(r.pieces.iter().filter(|p| p.trouble.is_some()).count() >= 4);
        }
    }

    /// Осевая гладкая, идёт вправо, и `find` возвращает ту самую точку, из которой пришли.
    #[test]
    fn line_is_smooth_and_found_back() {
        for r in roads() {
            for (k, path) in r.paths.iter().enumerate() {
                for w in path.windows(2) {
                    assert!((w[0].p.distance(w[1].p) - STEP).abs() < 0.12, "{}", w[0].p.distance(w[1].p));
                    assert!(w[1].p.x > w[0].p.x + 0.5 && w[1].d > w[0].d);
                    assert!(w[0].t.dot(w[1].t) > 0.985, "излом {:?}", r.pieces[w[0].piece as usize].kind);
                }
                for s in path.iter().skip(40).step_by(17).filter(|s| s.d < r.len) {
                    for lane in [-3., 0., 2.5, 8.] {
                        let f = r.find(s.p + s.t.perp() * lane);
                        let fork = r.pieces[s.piece as usize].kind == Kind::Fork;
                        if !fork {
                            assert_eq!(f.path as usize, k);
                            assert!((f.d - s.d).abs() < 3.5 && (f.lane - lane).abs() < 0.35, "{} {} / {lane} {}", s.d, f.d, f.lane);
                        }
                    }
                }
            }
        }
    }

    /// Дорога свободна: по осевой машина проходит, ни во что не упершись, а двери цепляют только на мосту и в просеке.
    #[test]
    fn van_fits_everywhere() {
        for r in roads() {
            for (k, path) in r.paths.iter().enumerate() {
                for s in path.iter().filter(|s| s.d < r.len) {
                    for o in r.near(s.p, 3.) {
                        let gap = o.corners().into_iter().map(|c| s.t.perp_dot(c - s.p).abs()).fold(f32::MAX, f32::min);
                        let beside = o.corners().into_iter().any(|c| (c - s.p).dot(s.t).abs() < 1.);
                        assert!(!beside || !o.hard() || gap > 1.6, "путь {k}, метр {}: {o:?}", s.d);
                    }
                }
            }
        }
    }

    /// Ям на асфальте много, но мимо каждой есть где проехать.
    #[test]
    fn asphalt_is_pitted_but_passable() {
        for r in roads() {
            assert!(r.pits.len() > 120, "{}", r.pits.len());
            assert!(r.pits.windows(2).all(|w| w[0].at.x <= w[1].at.x));
            for p in &r.pits {
                assert_eq!(r.find(p.at).ground, Ground::Asphalt);
                assert_eq!(r.pit(p.at + Vec2::Y * p.r * 0.5), r.pit(p.at));
                // колея машины 1.4 м: где-то поперёк дороги оба колеса идут чисто
                let d = r.find(p.at).d;
                let free = (-20..=20).map(|k| k as f32 * 0.1).any(|lane| [-0.7, 0.7].iter().all(|w| (-3..=3).all(|s| r.pit(r.pose(0, d + s as f32 * 0.25, lane + w).0) == 0.)));
                assert!(free, "не объехать {p:?}");
            }
        }
    }

    #[test]
    fn swamp_is_deep_and_ford_is_wet() {
        for r in roads() {
            for p in &r.pieces {
                let at = |k: f32| r.find(r.pose(0, p.from + (p.to - p.from) * k, 0.).0).ground;
                match p.kind {
                    Kind::Swamp => assert!(matches!(at(0.5), Ground::Mud(d) if d > 0.25), "{:?}", at(0.5)),
                    Kind::Ford => assert!(matches!(at(0.5), Ground::Water(d) if d > 0.3) && at(0.05) == Ground::Dirt),
                    Kind::Straight => assert_eq!(at(0.5), Ground::Asphalt),
                    _ => {}
                }
            }
        }
    }
}
