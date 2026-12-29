//! Дорога «Не глуши»: по зерну собирает цепочку кусков, развилки, деревья, столбы, места с вещами и блокпосты.
//! Всё в метрах, считается один раз на старте и дальше не меняется. Осевая всегда идёт вправо (x растёт),
//! поэтому дорога сама себя не пересечёт, а ближайшая точка находится по x без перебора.
//! Высота земли — `up`: по ней и едут, и рисуют, и стреляют. Дома у дороги — `neglushi_sites.rs`.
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

/// Что вокруг дороги.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Scape {
    Steppe,
    Forest,
    /// Поле подсолнухов на пологих волнах.
    Field,
    /// Скалы с обеих сторон.
    Gorge,
    /// С одной стороны гора, с другой обрыв.
    Cliff,
    /// Обрыв с обеих сторон.
    Ridge,
    /// Берег озера.
    Shore,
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
    pub scape: Scape,
}

/// Поперечный разрез земли через каждые `CELL` метров по x.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Row {
    /// Высота дороги.
    z: f32,
    /// Насколько поднимается (или обрывается) склон слева и справа, и в полный ли рост там дальние холмы.
    side: [f32; 2],
    far: [f32; 2],
    /// Бугристо ли поле и сколько голого камня.
    wild: f32,
    rock: f32,
}
const CELL: f32 = 2.;

/// Река или ручей поперёк дороги: середина, куда едут, полуширина дна, берег, глубина русла, высота дороги.
#[derive(Clone, Copy, Debug)]
pub(super) struct River {
    pub at: Vec2,
    pub t: Vec2,
    pub half: f32,
    pub bank: f32,
    pub deep: f32,
    pub z: f32,
    /// Полудлина настила; ноль — моста нет, едут вброд.
    pub deck: f32,
}
impl River {
    /// Вдоль дороги и поперёк, от середины. Русло виляет.
    pub fn local(&self, q: Vec2) -> Vec2 {
        let d = q - self.at;
        let y = self.t.perp_dot(d);
        Vec2::new(d.dot(self.t) - if self.deck > 0. { 5. * (y * 0.03).sin_x() } else { 0. }, y)
    }
    /// Насколько глубоко точка в русле, 0..1.
    fn bed(&self, q: Vec2) -> f32 {
        1. - smooth((self.local(q).x.abs() - self.half) / self.bank)
    }
    /// Высота воды.
    pub fn level(&self) -> f32 {
        self.z - if self.deck > 0. { self.deep - 1.1 } else { 0.06 }
    }
}

/// Озеро: от какого до какого x, с какой стороны (0 — слева) и высота воды.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lake {
    pub x: (f32, f32),
    pub side: usize,
    pub z: f32,
}
/// Где кончается берег и начинается вода, м от осевой.
pub(super) const BEACH: f32 = 15.;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum What {
    Tree,
    /// Столбик у обочины: машине ничего, а открытой двери и зацеперу — удар.
    Marker,
    Pole,
    Rail,
    /// Отбойник над обрывом.
    Guard,
    /// Ветка просеки: бьёт только двери и тех, кто снаружи.
    Branch,
    /// Укрытие и будка на блокпосте, ржавые машины в местах.
    Cover,
    Booth,
    Wreck,
    /// Исправная машина у АЗС, СТО или участка.
    Donor,
    /// Дома: стена, стена под окном, полка, прилавок, стол, лежанка, печь, колонка и опора навеса.
    Wall,
    Sill,
    Shelf,
    Counter,
    Table,
    Bed,
    Stove,
    Pump,
    Pillar,
    /// Игровой автомат: лицом туда, куда смотрит `t`.
    Slot,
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
    /// Вещи: что, где и на какой высоте от пола.
    pub loot: Vec<(Ware, Vec2, f32)>,
    pub sites: Vec<Site>,
    /// Игровые автоматы: где стоят и куда смотрят.
    pub slots: Vec<(Vec2, Vec2)>,
    pub posts: Vec<Checkpoint>,
    /// Охрана участков не перекрывает дорогу.
    pub patrol: Vec<Guard>,
    pub rows: Vec<Row>,
    pub row0: f32,
    pub rivers: Vec<River>,
    pub lakes: Vec<Lake>,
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

/// Мягкий шум 0..1 с клеткой в единицу.
pub(super) fn noise(p: Vec2) -> f32 {
    let (i, f) = (p.floor(), p - p.floor());
    let k = f * f * (3. - 2. * f);
    let at = |x: i32, y: i32| dice(i.x as i32 + x, i.y as i32 + y);
    (at(0, 0) + (at(1, 0) - at(0, 0)) * k.x) * (1. - k.y) + (at(0, 1) + (at(1, 1) - at(0, 1)) * k.x) * k.y
}

/// Дальние холмы: у дороги ровно, вдали — гряда на фоне неба.
fn hill(p: Vec2, far: f32) -> f32 {
    let k = smooth((far - 46.) / 130.);
    if k <= 0. {
        return 0.;
    }
    k * (2. + 30. * noise(p / 118.) * (0.35 + 0.65 * noise(p / 47. + 9.)) + 24. * smooth((far - 170.) / 190.) * noise(p / 210. + 4.))
}

/// Склон высотой `h` в `far` метрах от осевой: гора начинается сразу за обочиной и крутая, обрыв положе.
fn bank(h: f32, far: f32) -> f32 {
    h * if h > 0. { smooth((far - 7.2) / 15.) } else { smooth((far - 6.2) / 26.) }
}

pub(super) fn smooth(x: f32) -> f32 {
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
            let next = if kind.heavy() || kind == Kind::Finish || piece == 0 { yaw } else { rng.range(-0.32, 0.32) };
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
            road.pieces.push(Piece { kind, from, to: d, trouble: None, wood: 0., scape: Scape::Steppe });
        }
        road.len = d - 60.;
        road.wood(&mut rng);
        road.raise(&mut rng);
        road.furnish(&mut rng);
        road.troubles(&mut rng);
        road.plant(&mut rng);
        road.solids.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
        road.dig(&mut rng);
        road
    }

    /// Ямы на асфальте: по одной и по две, всегда можно объехать.
    fn dig(&mut self, rng: &mut GameRng) {
        let mut d = START + 40.;
        while d < self.len - 42. {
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
        // у домов двор укатан
        if p.kind == Kind::Stash || s.d < START + 40. || s.d > self.len - 40. {
            return 0.;
        }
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
        if spot.lane.abs() > spot.half && let Some(o) = self.sites.iter().find(|o| o.paved(q) > 0.) {
            spot.ground = o.ground();
        }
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
        if (s.d < START + 40. || s.d > self.len - 40.) && s.lane.abs() < 32. {
            return Ground::Asphalt;
        }
        if s.lane.abs() > s.half {
            // объезд блокпоста — по раскисшей обочине
            return match kind {
                Kind::Post if s.lane.abs() < 9. => Ground::Mud(0.25),
                Kind::Stash if s.lane.abs() < 14. => Ground::Dirt,
                _ => Ground::Verge,
            };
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

    // ------------------------------------------------------------ высота

    /// Кто вокруг и какая где высота. На мостах, в топи и у домов ровно: там и без горки хватает дела.
    fn raise(&mut self, rng: &mut GameRng) {
        const EASE: f32 = 30.;
        let mut z = 0f32;
        let mut bag: Vec<Scape> = vec![];
        // наклон, волна, сколько волн, склоны, холмы
        let mut plan: Vec<(f32, f32, f32, [f32; 2], [f32; 2])> = vec![];
        for i in 0..self.pieces.len() {
            let len = self.pieces[i].to - self.pieces[i].from;
            let kind = self.pieces[i].kind;
            let next = self.pieces.get(i + 1).map(|p| p.kind);
            // перед блокпостом и у домов видно далеко
            let open = matches!(next, Some(Kind::Post | Kind::Fork)) || i == 0;
            let scape = match kind {
                Kind::Straight if open => if i > 0 && rng.chance(0.5) { Scape::Field } else { Scape::Steppe },
                Kind::Straight | Kind::Bends => {
                    if bag.is_empty() {
                        bag = vec![Scape::Gorge, Scape::Cliff, Scape::Ridge, Scape::Shore, Scape::Forest, Scape::Field, Scape::Cliff];
                        rng.shuffle(&mut bag);
                    }
                    // у воды и в поле дорога прямая
                    let k = bag.iter().rposition(|s| kind == Kind::Straight || !matches!(s, Scape::Shore | Scape::Field)).unwrap_or(0);
                    bag.remove(k)
                }
                Kind::Cut | Kind::Swamp => Scape::Forest,
                _ => Scape::Steppe,
            };
            let steep = match kind {
                _ if i == 0 || scape == Scape::Shore => 0.,
                Kind::Straight | Kind::Bends => rng.range(0.06, 0.11),
                Kind::Cut => rng.range(0.03, 0.06),
                Kind::Post => rng.range(0., 0.03),
                _ => 0.,
            };
            let run = (len - EASE) * steep;
            let up = if z + run > 26. { -1. } else if z - run < -18. || rng.chance(0.5) { 1. } else { -1. };
            z += up * run;
            let wave = if scape == Scape::Field { 0.05 } else if kind == Kind::Straight && i > 0 && scape != Scape::Shore { 0.02 } else { 0. };
            let turn = rng.chance(0.5);
            let two = |a: f32, b: f32| if turn { [a, b] } else { [b, a] };
            let mut high = || rng.range(8., 15.);
            let (side, far) = match scape {
                Scape::Gorge => ([high(), high()], [1.; 2]),
                Scape::Cliff => (two(high(), -high()), two(1., 0.15)),
                Scape::Ridge => ([-high(), -high()], [0.15; 2]),
                Scape::Shore => (two(-4.2, 3.), two(0., 1.)),
                Scape::Forest => (two(high() * 0.3, high() * 0.2), [1.; 2]),
                Scape::Field => ([0.; 2], [0.5; 2]),
                Scape::Steppe => ([0.; 2], [1.; 2]),
            };
            let p = &mut self.pieces[i];
            p.scape = scape;
            p.wood = match scape {
                Scape::Field | Scape::Gorge => p.wood.min(0.12),
                Scape::Ridge | Scape::Shore => p.wood.min(0.35),
                Scape::Forest => p.wood.max(0.6),
                _ => p.wood,
            };
            plan.push((up * steep, wave, (len / 75.).round(), side, far));
        }
        // высота вдоль осевой, а потом — по ровной сетке x
        let line = &self.paths[0];
        let slope = |s: &Sample| {
            let (p, (grade, wave, n, ..)) = (&self.pieces[s.piece as usize], plan[s.piece as usize]);
            let (a, len) = (s.d - p.from, p.to - p.from);
            (grade + wave * (a / len * n * TAU).sin_x()) * smooth(a / EASE) * smooth((len - a) / EASE)
        };
        let mut high = vec![0f32];
        for s in line {
            high.push(high[high.len() - 1] + slope(s) * STEP);
        }
        self.row0 = line[0].p.x - 60.;
        let n = ((line[line.len() - 1].p.x + 60. - self.row0) / CELL) as usize;
        self.rows = (0..n)
            .map(|k| {
                let x = self.row0 + k as f32 * CELL;
                let i = line.partition_point(|s| s.p.x <= x).clamp(1, line.len() - 1);
                let (a, b) = (&line[i - 1], &line[i]);
                let u = ((x - a.p.x) / (b.p.x - a.p.x)).clamp(0., 1.);
                let (p, (.., side, far)) = (&self.pieces[a.piece as usize], plan[a.piece as usize]);
                let d = a.d + (b.d - a.d) * u;
                let edge = smooth((d - p.from) / 26.) * smooth((p.to - d) / 26.);
                Row {
                    z: high[i - 1] + (high[i] - high[i - 1]) * u,
                    side: side.map(|h| h * edge),
                    far: far.map(|f| 1. + (f - 1.) * edge),
                    wild: if a.piece == 0 || matches!(p.kind, Kind::Stash | Kind::Fork | Kind::Finish | Kind::Post) { 0. } else { edge },
                    rock: if matches!(p.scape, Scape::Gorge | Scape::Cliff) { edge } else { 0. },
                }
            })
            .collect();
        for p in self.pieces.clone() {
            let (at, t) = self.pose(0, (p.from + p.to) * 0.5, 0.);
            let z = self.row(at.x).z;
            match p.kind {
                Kind::Bridge => self.rivers.push(River { at, t, half: 8., bank: 13., deep: 5.2, z, deck: 27. }),
                Kind::Ford => self.rivers.push(River { at, t, half: 13., bank: 11., deep: 0.5, z, deck: 0. }),
                _ if p.scape == Scape::Shore => {
                    let side = (self.row(at.x).side[1] < 0.) as usize;
                    self.lakes.push(Lake { x: (self.pose(0, p.from, 0.).0.x, self.pose(0, p.to, 0.).0.x), side, z: z - 2.4 });
                }
                _ => {}
            }
        }
    }

    fn row(&self, x: f32) -> Row {
        let Some(last) = self.rows.len().checked_sub(2) else { return default() };
        let u = ((x - self.row0) / CELL).clamp(0., last as f32 + 1.);
        let i = (u as usize).min(last);
        let (a, b, u) = (&self.rows[i], &self.rows[i + 1], u - i as f32);
        let mix = |a: f32, b: f32| a + (b - a) * u;
        Row {
            z: mix(a.z, b.z),
            side: [mix(a.side[0], b.side[0]), mix(a.side[1], b.side[1])],
            far: [mix(a.far[0], b.far[0]), mix(a.far[1], b.far[1])],
            wild: mix(a.wild, b.wild),
            rock: mix(a.rock, b.rock),
        }
    }

    /// Где большак на этом `x`; за его концами — ближайший конец.
    pub fn cross(path: &[Sample], x: f32) -> (Vec2, Vec2) {
        let i = path.partition_point(|s| s.p.x <= x).clamp(1, path.len() - 1);
        let (a, b) = (&path[i - 1], &path[i]);
        let u = ((x - a.p.x) / (b.p.x - a.p.x)).clamp(0., 1.);
        (a.p.lerp(b.p, u), a.t.lerp(b.t, u))
    }

    /// Насколько далеко от любой дороги, м, и с какой стороны от большака: 0 — слева.
    pub fn wild(&self, q: Vec2) -> (f32, usize) {
        let mut out = (f32::MAX, 0);
        for (k, path) in self.paths.iter().enumerate() {
            let (first, last) = (path[0].p.x, path[path.len() - 1].p.x);
            if k > 0 && (q.x < first - 60. || q.x > last + 60.) {
                continue;
            }
            let (p, t) = Self::cross(path, q.x);
            // на косой дороге до неё ближе, чем поперёк карты
            let far = (q.y - p.y).abs() * t.x + (q.x - p.x).abs();
            if k == 0 {
                out.1 = (q.y < p.y) as usize;
            }
            out.0 = out.0.min(far);
        }
        out
    }

    /// Земля без мостов: её и лепит `neglushi_land_view.rs`.
    pub fn soil(&self, q: Vec2) -> f32 {
        if self.rows.is_empty() {
            return 0.;
        }
        let row = self.row(q.x);
        let (far, side) = self.wild(q);
        let h = row.side[side];
        // камень уступами, а не гладкой горкой
        let steps = if row.rock > 0. && h > 0. { 1. + row.rock * 0.5 * (noise(q / 7.) - 0.5) * smooth((far - 8.) / 6.) } else { 1. };
        let mut z = row.z + bank(h, far) * steps + hill(q, far) * row.far[side];
        if row.wild > 0. && far > 7. {
            z += row.wild * 2.2 * (noise(q / 15.) - 0.4) * smooth((far - 7.) / 14.);
        }
        for r in self.rivers.iter().filter(|r| (r.at.x - q.x).abs() < 260.) {
            z += (r.z - r.deep - z) * r.bed(q);
        }
        z
    }

    /// На какой высоте стоят в этой точке: земля, настил моста, а в воде — по пояс.
    pub fn up(&self, q: Vec2) -> f32 {
        if self.rows.is_empty() {
            return 0.;
        }
        for r in self.rivers.iter().filter(|r| r.deck > 0. && (r.at.x - q.x).abs() < r.deck + 4.) {
            let d = q - r.at;
            if d.dot(r.t).abs() < r.deck && r.t.perp_dot(d).abs() < BRIDGE + 0.9 {
                return self.row(q.x).z;
            }
        }
        let z = self.soil(q);
        let wade = |level: f32, z: f32| z.max(level - 0.55);
        if let Some(r) = self.rivers.iter().find(|r| r.deck > 0. && (r.at.x - q.x).abs() < 260. && r.bed(q) > 0.) {
            return wade(r.level(), z);
        }
        match self.lakes.iter().find(|l| (l.x.0..l.x.1).contains(&q.x)) {
            Some(l) if self.wild(q).1 == l.side => wade(l.z, z),
            _ => z,
        }
    }

    /// Глубина воды, м: меньше нуля — сухой берег, нет воды рядом — совсем мало.
    pub fn deep(&self, q: Vec2) -> f32 {
        if let Some(r) = self.rivers.iter().find(|r| (r.at.x - q.x).abs() < 260. && r.bed(q) > 0.) {
            return r.level() - self.soil(q);
        }
        match self.lakes.iter().find(|l| (l.x.0..l.x.1).contains(&q.x)) {
            Some(l) if self.wild(q).1 == l.side => l.z - self.soil(q),
            _ => f32::MIN,
        }
    }

    /// Сколько вокруг голого камня, 0..1.
    pub fn rocky(&self, x: f32) -> f32 {
        self.row(x).rock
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

    /// Берём только то, что было до места поломки и лежит на общем участке.
    /// Это работает и при выезде с пустым кузовом после первого рейса.
    fn troubles(&mut self, rng: &mut GameRng) {
        let (mut spare, mut water, mut since) = (0, 0, 0.);
        let mut jack = false;
        let mut last = None;
        for p in &mut self.pieces {
            since += p.to - p.from;
            if p.kind == Kind::Stash {
                // Изношенное колесо меняют домкратом и запаской из одного или разных мест.
                let site = self.sites.iter().find(|s| s.path == 0 && (p.from..p.to).contains(&s.d)).unwrap();
                for &(w, at, _) in &self.loot {
                    if site.holds(at) {
                        match w {
                            Ware::Wheel(Tyre::Whole) => spare += 1,
                            Ware::Jack => jack = true,
                            Ware::Water(k) if k > 0. => water += 1,
                            _ => (),
                        }
                    }
                }
                // Событие срабатывает в начале куска, здание находится в середине.
                continue;
            }
            if p.from < 450. || p.kind != Kind::Straight || since < 540. {
                continue;
            }
            let mut list = vec![Trouble::Hood, Trouble::Glass];
            if water > 0 {
                list.push(Trouble::Boil);
            }
            if spare > 0 && jack {
                list.extend([Trouble::Flat; 2]);
            }
            list.retain(|t| Some(*t) != last);
            let t = if last.is_none() && list.contains(&Trouble::Flat) { Trouble::Flat } else { rng.pick(&list).unwrap() };
            match t {
                Trouble::Flat => spare -= 1,
                Trouble::Boil => water -= 1,
                _ => (),
            }
            (p.trouble, last, since) = (Some(t), Some(t), 0.);
        }
    }

    pub(super) fn put(&mut self, what: What, (at, t): (Vec2, Vec2), half: Vec2, tall: f32, seed: f32) {
        self.solids.push(Solid { what, at, t, half, tall, seed });
    }

    /// Мосты, места с вещами и блокпосты.
    fn furnish(&mut self, rng: &mut GameRng) {
        let mut forks = 0;
        let mut stops = self.stops(rng).into_iter();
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
                    let (place, machine) = stops.next().unwrap();
                    let side = if rng.chance(0.5) { 1. } else { -1. };
                    self.site(place, 0, mid, side, machine, rng);
                }
                Kind::Post => self.post(0, p.from + (p.to - p.from) * 0.72, rng),
                Kind::Fork => {
                    forks += 1;
                    self.post(0, mid, rng);
                    // на длинной ветке — своё место, иначе ехать туда незачем
                    let path = forks as u8;
                    let d = p.from + (p.to - p.from) * 0.2;
                    let (at, t) = self.pose(path, d, 0.);
                    // дом — с наружной стороны, подальше от короткой ветки
                    let out = t.perp_dot(at - Self::cross(&self.paths[0], at.x).0).signum();
                    self.site(Place::House, path, d, out, false, rng);
                    let (at, t) = self.pose(path, d - 9., out * 7.5);
                    self.put(What::Wreck, (at + t.perp() * out * 2.4, t), Vec2::new(2.1, 0.85), 1.4, rng.f());
                }
                _ => {}
            }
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
                if s.d < START + 40. || s.d > self.len - 40. {
                    continue;
                }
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
        // отбойники там, где есть куда упасть
        for i in (0..self.paths[0].len()).step_by(2) {
            let s = self.paths[0][i];
            if matches!(self.pieces[s.piece as usize].kind, Kind::Bridge) {
                continue;
            }
            for (k, side) in [1., -1.].into_iter().enumerate() {
                if self.row(s.p.x).side[k] < -1. {
                    let at = s.p + s.t * STEP * 0.5 + s.t.perp() * side * (s.half + 0.62);
                    list.push(Solid { what: What::Guard, at, t: s.t, half: Vec2::new(STEP + 0.05, 0.08), tall: 0.75, seed: rng.f() });
                }
            }
        }
        let guards: Vec<Vec2> = self.posts.iter().flat_map(|p| p.guards.iter().map(|g| g.at).chain([p.at])).collect();
        list.retain(|s| {
            let edge = if matches!(s.what, What::Marker | What::Guard) { 0.2 } else { 1.1 };
            let road = self.paths.iter().any(|path| {
                let (i, lane) = Self::nearest(path, s.at);
                path[i].p.distance(s.at) < path[i].half + 12. && lane.abs() < path[i].half + edge
            });
            // место с вещами и двор перед сараем пустые; у блокпоста видно, кто где стоит
            let yard = s.what != What::Guard && self.loot.iter().any(|l| l.1.distance(s.at) < 3.5) || self.solids.iter().any(|o| o.at.distance(s.at) < o.half.length() + if s.what == What::Guard { 0. } else { 1.5 });
            let yard = yard || s.what != What::Guard && self.sites.iter().any(|o| o.at.distance(s.at) < 11.5) || self.sites.iter().any(|o| o.paved(s.at) > -1.5);
            // на голой скале, в воде и сквозь отбойник не растёт
            let (far, side) = self.wild(s.at);
            let row = self.row(s.at.x);
            let bare = s.what == What::Tree && (row.rock > 0.3 && row.side[side] > 2. && far > 7. || row.side[side] < -1. && far < 8. || self.up(s.at) > self.soil(s.at) + 0.05)
                || s.what == What::Marker && row.side[side] < -1.;
            // у старта просторно, а у ворот уже не лес, а улица: огни домов видно издалека
            let set = s.what == What::Tree && self.find(s.at).d > self.len - 80. && s.seed > 0.12;
            !road && !yard && !set && !bare && !guards.iter().any(|g| g.distance(s.at) < 6.)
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
        let light = if d - stash > 380. { Kind::Stash } else { Kind::Straight };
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

#[path = "neglushi_sites.rs"]
mod sites;
pub(super) use sites::{BOARD, Place, Site, WALL};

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
            assert_eq!(r.sites[0].place, Place::Fuel);
            assert_eq!(r.first_fuel(), r.sites[0].d - START);
            assert_eq!(r.pieces.iter().find_map(|p| p.trouble), Some(Trouble::Flat));
            // По очереди проезжаем все комбинации объездов с пустым кузовом и заправкой на старте.
            for mask in 0..1 << (r.paths.len() - 1) {
                let (mut fuel, mut spare, mut jack, mut water, mut past) = (0., 0, false, 0, None);
                let mut fork = 0;
                for p in &r.pieces {
                    let mut path = 0;
                    if p.kind == Kind::Fork {
                        fork += 1;
                        if mask & (1 << (fork - 1)) != 0 {
                            path = fork;
                        }
                    }
                    let mut drive = |m: f32| {
                        fuel += m;
                        assert!(fuel < TANK * 0.8, "по маршруту {mask} до следующего топлива уже {fuel} м");
                    };
                    match p.trouble {
                        Some(Trouble::Flat) => {
                            assert!(jack && spare > 0);
                            spare -= 1;
                        }
                        Some(Trouble::Boil) => {
                            assert!(water > 0);
                            water -= 1;
                        }
                        _ => (),
                    }
                    let from = p.from.max(START);
                    let end = p.to.min(r.len);
                    if path == 0 {
                        drive((end - from) * 0.5);
                    } else {
                        let line = &r.paths[path];
                        drive(line.windows(2).map(|w| w[0].p.distance(w[1].p)).sum::<f32>() + line.last().unwrap().p.distance(r.pose(0, end, 0.).0));
                    }
                    for s in r.sites.iter().filter(|s| s.path as usize == path && (from..end).contains(&s.d)) {
                        assert_ne!(past, Some(s.place));
                        past = Some(s.place);
                        for &(w, _, _) in r.loot.iter().filter(|l| s.holds(l.1)) {
                            match w {
                                Ware::Can(k) if k == 1. => fuel = 0.,
                                Ware::Wheel(Tyre::Whole) => spare += 1,
                                Ware::Jack => jack = true,
                                Ware::Water(k) if k == 1. => water += 1,
                                _ => (),
                            }
                        }
                    }
                    if path == 0 {
                        fuel += (end - from) * 0.5;
                        assert!(fuel < TANK * 0.8);
                    }
                }
            }
            assert!(r.pieces.iter().filter(|p| p.trouble.is_some()).count() >= 4);
        }
    }

    #[test]
    fn casino_yards_are_flat_and_clear() {
        for r in roads().take(4) {
            for d in [START, r.len] {
                let (center, way) = r.pose(0, d, 0.);
                assert!(r.near(center, 32.).all(|s| s.at.distance(center) > 32.));
                for x in -4..=4 {
                    for y in -3..=3 {
                        let at = center + (way * x as f32 + way.perp() * y as f32) * 6.;
                        assert_eq!(r.find(at).ground, Ground::Asphalt);
                        assert!((r.up(at) - r.up(center)).abs() < 0.01);
                        assert_eq!(r.pit(at), 0.);
                    }
                }
            }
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
