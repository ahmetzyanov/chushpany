//! Земля «Не глуши»: степь с холмами, полотно, мосты, броды, лес и всё, что стоит у дороги. Лепится кусками по x:
//! сама дорога известна вся сразу, а на экране нужны только ближние триста метров.
use super::*;
use crate::minigames::{
    balkon::view::{around, house, leaf},
    yard::STEEL,
};

/// Плитка травы, м, и кусок земли.
const TILE: f32 = 90. / METRE;
pub(super) const SLAB: f32 = TILE * 12.;
/// Куда вбок от дороги тянутся клетки земли, в плитках: вдали они шире.
const LANES: [f32; 15] = [0., 1., 2., 3., 4., 5., 6., 8., 10., 13., 18., 26., 38., 55., 80.];
/// Обочина за кромкой полотна.
const EDGE: f32 = 1.7;

const CREAM: Vec3 = Vec3::new(0.62, 0.58, 0.48);
const RUST: Vec3 = Vec3::new(0.21, 0.085, 0.038);
const WOOD: Vec3 = Vec3::new(0.16, 0.105, 0.066);
const WATER: Vec3 = Vec3::new(0.030, 0.034, 0.036);
/// Светоотражатель: под фарами ярче всего вокруг.
const GLINT: Vec3 = Vec3::new(7., 1.3, 0.35);

pub(super) use super::super::road::dice;

/// Мягкий шум 0..1 с клеткой в единицу.
fn noise(p: Vec2) -> f32 {
    let (i, f) = (p.floor(), p - p.floor());
    let k = f * f * (3. - 2. * f);
    let at = |x: i32, y: i32| dice(i.x as i32 + x, i.y as i32 + y);
    (at(0, 0) + (at(1, 0) - at(0, 0)) * k.x) * (1. - k.y) + (at(0, 1) + (at(1, 1) - at(0, 1)) * k.x) * k.y
}

/// Где проходит путь на этом `x`; за его концами — ближайший конец.
fn cross(path: &[Sample], x: f32) -> Vec2 {
    let i = path.partition_point(|s| s.p.x <= x).clamp(1, path.len() - 1);
    let (a, b) = (path[i - 1].p, path[i].p);
    a.lerp(b, ((x - a.x) / (b.x - a.x)).clamp(0., 1.))
}

/// Насколько далеко от любой дороги, м.
fn wild(road: &Road, p: Vec2) -> f32 {
    road.paths.iter().map(|path| {
        let q = cross(path, p.x);
        (p.y - q.y).abs() + (p.x - q.x).abs()
    }).fold(f32::MAX, f32::min)
}

/// Холмы: у дороги ровно, вдали — гряда на фоне неба.
fn hill(p: Vec2, far: f32) -> f32 {
    let k = smooth((far - 46.) / 130.);
    k * (2. + 30. * noise(p / 118.) * (0.35 + 0.65 * noise(p / 47. + 9.)) + 24. * smooth((far - 170.) / 190.) * noise(p / 210. + 4.))
}

/// Кусок земли номер `k`: середина в метрах, земля, полотно и всё, что стоит.
pub(super) fn slab(road: &Road, k: i32) -> (Vec2, [Shape; 3]) {
    let (x0, x1) = (k as f32 * SLAB, (k + 1) as f32 * SLAB);
    let mid = cross(&road.paths[0], (x0 + x1) * 0.5);
    let mid = Vec2::new((x0 + x1) * 0.5, mid.y);
    let land = Land { road, mid, x: (x0, x1) };
    let mut ground = Shape::new(leaf::LEAF);
    let mut way = Shape::new(Vec2::ONE);
    let mut things = Shape::new(leaf::LEAF);
    land.steppe(&mut ground);
    for path in 0..road.paths.len() {
        land.ribbon(&mut way, path as u8);
    }
    land.pits(&mut way);
    land.waters(&mut way);
    land.stand(&mut things);
    land.woods(&mut things, k);
    land.tufts(&mut things, k);
    land.village(&mut things);
    // пустую сетку движок не любит
    for s in [&mut way, &mut things] {
        if s.is_empty() {
            s.plain([Vec3::Z * -900.; 4], Vec3::ZERO);
        }
    }
    (mid, [ground, way, things])
}

struct Land<'a> {
    road: &'a Road,
    mid: Vec2,
    x: (f32, f32),
}

impl Land<'_> {
    /// Из метров мира в единицы куска; `z` — уже в единицах.
    fn at(&self, p: Vec2, z: f32) -> Vec3 {
        ((p - self.mid) * METRE).extend(z)
    }
    fn mine(&self, p: Vec2) -> bool {
        (self.x.0..self.x.1).contains(&p.x)
    }

    fn steppe(&self, s: &mut Shape) {
        let cols: Vec<f32> = LANES.iter().skip(1).rev().map(|l| -l * TILE).chain(LANES.iter().map(|l| l * TILE)).collect();
        let row = |i: usize| -> Vec<(Vec3, Vec3)> {
            let x = self.x.0 + i as f32 * TILE;
            let y = cross(&self.road.paths[0], x).y;
            cols.iter()
                .map(|&off| {
                    let p = Vec2::new(x, y + off);
                    let far = wild(self.road, p);
                    let z = hill(p, far) * METRE - 0.6;
                    // сухая трава пятнами, в низинах темнее
                    let dry = smooth(noise(p / 13.) * 0.7 + noise(p / 41. + 3.) * 0.75 - 0.2);
                    let tone = Vec3::new(0.50, 0.60, 0.34).lerp(Vec3::new(1.18, 0.98, 0.56), dry) * (0.66 + 0.5 * noise(p / 5.3 + 20.));
                    (self.at(p, z), tone)
                })
                .collect()
        };
        // соседние плитки отражены, поэтому швов нет
        let g = leaf::GRASS;
        let uv = |i: usize, j: usize| Vec2::new(if i % 2 == 0 { g[0] } else { g[2] }, if j % 2 == 0 { g[1] } else { g[3] });
        let mut a = row(0);
        for i in 0..12 {
            let b = row(i + 1);
            for j in 0..cols.len() - 1 {
                let q = [a[j], b[j], b[j + 1], a[j + 1]];
                s.lit(q.map(|v| v.0), [uv(i, j), uv(i + 1, j), uv(i + 1, j + 1), uv(i, j + 1)], Vec3::Z, q.map(|v| v.1), 1.);
            }
            a = b;
        }
    }

    /// Полотно одного пути: асфальт с разметкой, грунт с колеями, жижа и лужи в ней.
    fn ribbon(&self, s: &mut Shape, path: u8) {
        const ACROSS: usize = 22;
        // бугор — полтора-два метра: реже его не вылепить
        const PART: usize = 6;
        let line = &self.road.paths[path as usize];
        let (a, b) = (line.partition_point(|q| q.p.x < self.x.0), line.partition_point(|q| q.p.x < self.x.1));
        if a >= b || b >= line.len() && a + 1 >= line.len() {
            return;
        }
        #[derive(Clone, Copy)]
        struct Point {
            at: Vec3,
            uv: Vec2,
            tone: Vec3,
            wet: f32,
        }
        let stripe = |i: usize, sub: usize| -> [Point; ACROSS + 1] {
            let (p, q) = (line[i], line[(i + 1).min(line.len() - 1)]);
            let k = sub as f32 / PART as f32;
            let d = p.d + (q.d - p.d) * k;
            let (at, way) = (p.p.lerp(q.p, k), p.t.lerp(q.t, k).normalize_or(Vec2::X));
            let half = p.half + (q.half - p.half) * k;
            let along = ((d / 15.).rem_euclid(2.) - 1.).abs();
            let step = i as i32 * PART as i32 + sub as i32;
            std::array::from_fn(|j| {
                let v = j as f32 / ACROSS as f32;
                // узлы гуще у кромок: там рваный край
                let wide = half + EDGE;
                let ragged = 0.55 * (noise(Vec2::new(d * 0.8, 7. + (v > 0.5) as u8 as f32 * 50. + path as f32 * 90.)) - 0.5) + 0.25 * (dice(step, j as i32) - 0.5);
                let lane = wide * (1. - 2. * v);
                let out = ((lane.abs() - half - ragged) / EDGE).clamp(0., 1.);
                let spot = Spot { path, d, lane: lane.clamp(-half + 0.01, half - 0.01), way, half, piece: p.piece as usize, ground: Soil::Verge };
                let ground = self.road.ground(&spot);
                let grain = 0.82 + 0.36 * dice(step, 1000 + j as i32);
                // без листа асфальта: от него только зерно и камешки
                let soil = Vec2::new(0.16 + along * 0.48, 0.03 + v * 0.31);
                let clay = |deep: f32| {
                    let bend = 0.32 * (d * 0.20).sin() + 0.14 * (d * 0.51).cos();
                    let rut = (((lane - bend).abs() - 0.75).abs() * 1.6).min(1.);
                    Vec3::new(3.1, 1.52, 0.72) * grain * (0.72 + 0.28 * rut) * (1. - 0.66 * deep)
                };
                let (uv, tone, z, wet) = match ground {
                    Soil::Asphalt => (Vec2::new(along, 0.02 + v * 0.76), Vec3::splat(1.12) * (0.9 + 0.2 * noise(Vec2::new(d / 9., lane / 2.))), 0.25, 0.),
                    Soil::Mud(deep) => (soil, clay(deep), 0.3 + deep * (2.6 * noise(Vec2::new(d * 1.7, lane * 2.1)) - 1.15), deep),
                    Soil::Water(deep) => (soil, clay(0.4 + deep), 0.2, 0.),
                    _ => (soil, clay(0.), 0.22 + 0.5 * noise(Vec2::new(d * 0.9, lane * 1.4)), 0.),
                };
                let turf = Vec3::new(1.15, 1.02, 0.5) * (0.6 + 0.5 * dice(step, 300 + j as i32));
                let tone = tone.lerp(turf, smooth(out * 1.15));
                // бугор: подъём к нам светлее, спуск за ним в тени, макушка выгорела
                let spot = Spot { lane, ..spot };
                let (rise, next) = (self.road.rise(&spot), self.road.rise(&Spot { d: d + 0.25, ..spot }));
                let tone = tone * (1. + 2.6 * rise + (next - rise) * 4. * if next > rise { 1.6 } else { 2.6 }).clamp(0.45, 1.7);
                let z = z + rise * METRE;
                Point { at: self.at(at + way.perp() * lane, z * (1. - out) - 1.1 * out), uv: uv.lerp(soil, (out * 3.).min(1.)), tone, wet: wet * (1. - out) }
            })
        };
        let mut prev = stripe(a, 0);
        for i in a..b {
            for sub in 1..=PART {
                let next = stripe(i, sub);
                for j in 0..ACROSS {
                    let q = [prev[j], next[j], next[j + 1], prev[j + 1]];
                    s.lit(q.map(|p| p.at), q.map(|p| p.uv), Vec3::Z, q.map(|p| p.tone), 1.);
                    // вода стоит ровно, а берег ей делают сами кочки
                    if q.iter().any(|p| p.wet > 0.55) {
                        s.skin(q.map(|p| p.at.with_z(0.62)), [Vec2::ZERO; 4], Vec3::Z, WATER * Vec3::new(1.7, 1.25, 0.8), mark::GLOSS);
                    }
                }
                prev = next;
            }
            let (p, q) = (line[i], line[(i + 1).min(line.len() - 1)]);
            let asphalt = |p: &Sample| self.road.ground(&Spot { path, d: p.d, lane: 0., way: p.t, half: p.half, piece: p.piece as usize, ground: Soil::Verge }) == Soil::Asphalt;
            if !asphalt(&p) || !asphalt(&q) {
                continue;
            }
            let mut paint = |lane: f32, w: f32, fade: f32| {
                let on = |s: &Sample, l: f32| self.at(s.p + s.t.perp() * l, 0.36);
                s.plain([on(&p, lane + w), on(&q, lane + w), on(&q, lane - w), on(&p, lane - w)], CREAM * fade);
            };
            if i % 5 < 2 {
                paint(0., 0.07, 1.2);
            }
            for side in [-1., 1.] {
                // кромка местами стёрлась
                let k = noise(Vec2::new(p.d / 6., 3. + side));
                if k > 0.3 {
                    paint(side * (p.half - 0.28), 0.05, 0.55 + k * 0.6);
                }
            }
        }
    }

    /// Ямы: выкрошенный край, под ним тень, на дне щебень или лужа.
    fn pits(&self, s: &mut Shape) {
        const N: usize = 11;
        for (n, p) in self.road.pits.iter().enumerate().filter(|(_, p)| self.mine(p.at)) {
            let n = n as i32;
            // край рваный, и у каждого кольца свой: иначе выходит крышка люка
            let wave = |i: usize, k: f32| 0.7 + 0.5 * dice(n, 40 + (i % N) as i32) + 0.28 * dice(n, (k * 100.) as i32 * 16 + (i % N) as i32);
            let rim = |i: usize, k: f32, z: f32| self.at(p.at + Vec2::from_angle((i as f32 + 0.5 * dice(n, 90 + (i % N) as i32)) / N as f32 * TAU) * p.r * k * wave(i, k), z);
            let wet = dice(n, 3) < 0.3;
            for i in 0..N {
                let ring = |s: &mut Shape, a: f32, b: f32, z: f32, c: Vec3, m: f32| {
                    s.skin([rim(i, a, z), rim(i + 1, a, z), rim(i + 1, b, z), rim(i, b, z)], [Vec2::ZERO; 4], Vec3::Z, c * (0.8 + 0.4 * dice(n, 70 + i as i32)), m);
                };
                ring(s, 1.3, 0.94, 0.40, Vec3::new(0.115, 0.098, 0.08), mark::SOLID);
                ring(s, 1., 0.66, 0.44, Vec3::splat(0.012), mark::SOLID);
                if wet {
                    ring(s, 0.72, 0., 0.48, WATER * 1.2, mark::GLOSS);
                } else {
                    ring(s, 0.72, 0., 0.48, Vec3::new(0.052, 0.044, 0.036) * (1.25 - 0.5 * p.deep), mark::SOLID);
                }
            }
        }
    }

    /// Река под мостом и брод.
    fn waters(&self, s: &mut Shape) {
        for (n, p) in self.road.pieces.iter().enumerate() {
            let mid = (p.from + p.to) * 0.5;
            if !self.mine(self.road.pose(0, mid, 0.).0) {
                continue;
            }
            let (at, way) = self.road.pose(0, mid, 0.);
            match p.kind {
                Kind::Bridge => {
                    // берега: `side` — ближний и дальний
                    let bank = |l: f32, side: f32| at + way.perp() * l + way * (side * (9. + 3.5 * noise(Vec2::new(l / 16., n as f32 * 7. + side))) + 5. * (l * 0.03).sin());
                    for i in -16..16 {
                        let (a, b) = (i as f32 * 9., (i + 1) as f32 * 9.);
                        let q = |z: f32, k: f32| [self.at(bank(a, k), z), self.at(bank(b, k), z), self.at(bank(b, -k), z), self.at(bank(a, -k), z)];
                        s.skin(q(-0.3, 1.), [Vec2::ZERO; 4], Vec3::Z, WATER, mark::GLOSS);
                        // тёмный сырой берег
                        s.skin(q(-0.42, 1.16), [Vec2::new(0.24, 0.11), Vec2::new(0.24, 0.18), Vec2::new(0.31, 0.18), Vec2::new(0.31, 0.11)], Vec3::Z, Vec3::new(1.1, 0.72, 0.4), 1.);
                    }
                    self.deck(s, p.from + 13., p.to - 13.);
                }
                Kind::Ford => {
                    let n = 26;
                    let row = |i: usize| {
                        let k = i as f32 / n as f32;
                        let d = p.from + (p.to - p.from) * k;
                        let deep = smooth((0.5 - (k - 0.5).abs() - 0.2) / 0.13);
                        let (q, t) = self.road.pose(0, d, 0.);
                        std::array::from_fn::<Vec3, 9, _>(|j| {
                            let l = (j as f32 - 4.) / 4.;
                            // вода выше у дороги: сама земля плоская, а по самые двери должно быть там, где едут
                            let edge = 1. - smooth((l.abs() - 0.35) / 0.65);
                            self.at(q + t.perp() * (l * (15. + 6. * noise(Vec2::new(d / 11., l.signum())))), deep * edge * 0.42 * METRE - 0.45)
                        })
                    };
                    let mut a = row(0);
                    for i in 1..=n {
                        let b = row(i);
                        for j in 0..8 {
                            s.skin([a[j], b[j], b[j + 1], a[j + 1]], [Vec2::ZERO; 4], Vec3::Z, WATER * 1.3, mark::GLOSS);
                        }
                        a = b;
                    }
                }
                _ => {}
            }
        }
    }

    /// Настил моста: доски поперёк, каждая своего тона.
    fn deck(&self, s: &mut Shape, from: f32, to: f32) {
        let n = ((to - from) / 0.42) as i32;
        for i in 0..n {
            let d = from + i as f32 * 0.42;
            let (p, t) = self.road.pose(0, d, 0.);
            let half = self.road.find(p).half + 0.42;
            let skew = (dice(i, 5) - 0.5) * 0.12;
            let long = |side: f32| half + dice(i, 7 + side as i32) * 0.16;
            let z = 0.9 + dice(i, 9) * 0.5;
            let v = |x: f32, side: f32| self.at(p + t * (x + skew * side) + t.perp() * side * long(side), z);
            let tone = WOOD * (0.75 + 0.75 * dice(i, 11));
            s.skin([v(0., 1.), v(0.38, 1.), v(0.38, -1.), v(0., -1.)], [Vec2::ZERO; 4], Vec3::Z, tone, mark::SOLID);
            for side in [-1., 1.] {
                let (a, b) = (v(0., side), v(0.38, side));
                s.skin([a, b, b - Vec3::Z * 3., a - Vec3::Z * 3.], [Vec2::ZERO; 4], (t.perp() * side).extend(0.), tone * 0.7, mark::SOLID);
            }
        }
    }

    // ------------------------------------------------------------ что стоит

    fn stand(&self, s: &mut Shape) {
        let road = self.road;
        for (n, o) in road.solids.iter().enumerate().filter(|(_, o)| self.mine(o.at)) {
            let base = self.at(o.at, 0.);
            let turn = Quat::from_rotation_z(o.t.to_angle());
            let tall = o.tall * METRE;
            let on = |x: f32, y: f32, z: f32| base + turn * Vec3::new(x, y, z);
            let bar = |s: &mut Shape, x: f32, y: f32, z: f32, size: Vec3, c: Vec3| s.bar(&Transform::from_translation(on(x, y, z)).with_rotation(turn), size, c, mark::SOLID, 0.);
            match o.what {
                What::Tree => self.plant(s, base.truncate(), tall * 1.25, o.seed, n as i32),
                What::Marker => {
                    let lean = Quat::from_rotation_y((o.seed - 0.5) * 0.3) * Quat::from_rotation_x((dice(n as i32, 3) - 0.5) * 0.3);
                    let tf = |z: f32| Transform::from_translation(base + turn * lean * Vec3::Z * z).with_rotation(turn * lean);
                    s.bar(&tf(tall * 0.5), Vec3::new(1.7, 2.4, tall), Vec3::new(0.50, 0.50, 0.47), mark::SOLID, 0.);
                    s.bar(&tf(tall * 0.72), Vec3::new(1.8, 2.5, 2.4), Vec3::splat(0.03), mark::SOLID, 0.);
                    s.bar(&tf(tall * 0.72), Vec3::new(1.95, 1.4, 1.7), GLINT, mark::SOLID, 0.);
                }
                What::Pole => self.pole(s, o, base, tall),
                What::Rail => {
                    let (l, c) = (o.half.x * METRE * 2., if n % 2 == 0 { Vec3::new(0.42, 0.40, 0.35) } else { Vec3::new(0.30, 0.055, 0.035) });
                    for z in [tall * 0.55, tall * 0.96] {
                        bar(s, 0., 0., z, Vec3::new(l + 1.2, 1.5, 2.2), c * (0.8 + 0.4 * o.seed));
                    }
                    for x in [-0.5, 0.] {
                        bar(s, x * l, 0., tall * 0.5, Vec3::new(1.9, 1.9, tall), RUST * 1.5);
                    }
                }
                What::Branch => {
                    // сухая ветка торчит из леса к самой дороге
                    let side = road.find(o.at).lane.signum();
                    let root = on(0.4, side * 1.9 * METRE, 0.);
                    let tip = on(0., -side * o.half.y * METRE, tall * 0.62);
                    let knee = root.lerp(tip, 0.35).with_z(tall * 0.8);
                    s.rod(root, root.with_z(tall * 1.5) + Vec3::X * 3., (2.1, 0.9), 6, WOOD * 0.7, mark::SOLID, 0.);
                    s.rod(root.with_z(tall * 0.7), knee, (1.3, 1.), 5, WOOD * 0.8, mark::SOLID, 0.);
                    s.rod(knee, tip, (1., 0.35), 5, WOOD * 0.8, mark::SOLID, 0.);
                    for k in 0..5 {
                        let p = knee.lerp(tip, 0.2 + k as f32 * 0.2);
                        let (a, up) = (dice(n as i32, k) * TAU, 4. + 7. * dice(n as i32, k + 9));
                        let q = p + (Vec2::from_angle(a) * 6.5).extend(up - 5.);
                        s.rod(p, q, (0.45, 0.15), 4, WOOD * 0.8, mark::SOLID, 0.);
                        for m in 0..3 {
                            let (w, h) = (Vec2::from_angle(a + m as f32) * 2.6, Vec3::Z * 2.);
                            let c = Vec3::new(0.24, 0.30, 0.10) * (0.7 + 0.5 * dice(n as i32, k * 3 + m));
                            s.plain([q - w.extend(0.) - h, q + w.extend(0.) - h, q + w.extend(0.) * 0.4 + h, q - w.extend(0.) * 0.4 + h], c);
                        }
                    }
                }
                What::Cover => {
                    // бетонный блок и пара мешков сверху
                    let size = Vec3::new(o.half.x * 2., o.half.y * 2., o.tall) * METRE;
                    let from = s.len();
                    s.block(Vec3::ZERO, Vec3::new(size.y, size.x, size.z), FRAC_PI_2, around(leaf::BLOCK_SIDE, leaf::BLOCK_END), Some(leaf::BLOCK_TOP), 0.95);
                    s.turn(from, base, o.t.to_angle());
                }
                What::Booth => self.booth(s, o, base),
                What::Shed => {
                    let from = s.len();
                    let (w, d, h) = (o.half.x * 2. * METRE, o.half.y * 2. * METRE, tall * 0.78);
                    // ворота к дороге
                    let front = if road.find(o.at).lane > 0. { 0. } else { PI };
                    for (k, x) in [-0.25, 0.25].into_iter().enumerate() {
                        let gate = if (k == 0) == (o.seed > 0.5) { leaf::GATE_RED } else { leaf::GATE_BLUE };
                        s.block(Vec3::new(x * w, 0., 0.), Vec3::new(w * 0.5 - 1., d, h), 0., around(gate, leaf::TIN), None, 0.86);
                        let (e, top) = (w * 0.25 + 1.6, tall + 3.);
                        for y in [-d * 0.5, d * 0.5] {
                            s.quad([Vec3::new(x * w, y, top), Vec3::new(x * w, y, top), Vec3::new(x * w + w * 0.25, y, h), Vec3::new(x * w - w * 0.25, y, h)], leaf::GABLE, Vec3::splat(0.82));
                        }
                        for (side, k) in [(-1., 1.), (1., 0.82)] {
                            let o = d * 0.5 + 3.;
                            let v = |k: f32, y: f32, z: f32| Vec3::new(x * w + side * k, y, z);
                            s.quad([v(0., -o, top + 0.5), v(0., o, top + 0.5), v(e, o, h - 0.9), v(e, -o, h - 0.9)], leaf::TIN_ROOF, Vec3::splat(k));
                        }
                    }
                    s.turn(from, base, o.t.to_angle() + front);
                }
                // ржавые машины — настоящими кузовами, их ставит `scene`
                What::Wreck => {
                    for (x, y) in [(1.2, 0.62), (1.2, -0.62), (-1.2, 0.62), (-1.2, -0.62)] {
                        for z in 0..3 {
                            bar(s, x * METRE, y * METRE, 0.9 + z as f32 * 1.7, Vec3::new(5.2, 2.6, 1.6), Vec3::new(0.30, 0.10, 0.06) * (0.7 + 0.2 * z as f32));
                        }
                    }
                }
            }
        }
        // стойка шлагбаума и щит перед постом
        for c in road.posts.iter().filter(|c| self.mine(c.at)) {
            let p = self.at(c.at + c.t.perp() * c.side * (super::road::HALF + 0.3), 0.);
            let turn = Quat::from_rotation_z(c.t.to_angle());
            s.bar(&Transform::from_translation(p + Vec3::Z * 8.5).with_rotation(turn), Vec3::new(5., 5., 17.), Vec3::new(0.42, 0.07, 0.03), mark::SOLID, 0.);
            s.bar(&Transform::from_translation(p + Vec3::Z * 17.6).with_rotation(turn), Vec3::new(6., 6., 1.4), Vec3::splat(0.05), mark::SOLID, 0.);
            for side in [-1., 1.] {
                let (q, t) = road.pose(c.path, c.d - 34., side * 4.6);
                self.warning(s, self.at(q, 0.), t);
            }
        }
        self.miles(s);
    }

    /// Ель или берёза с рыжей листвой.
    fn plant(&self, s: &mut Shape, at: Vec2, h: f32, seed: f32, n: i32) {
        if seed > 0.8 {
            // берёза: белый ствол и крона комьями, осенняя
            let (tall, bark) = (h * 0.82, Vec3::new(0.52, 0.50, 0.45));
            let bend = Vec2::new(dice(n, 1) - 0.5, dice(n, 2) - 0.5) * h * 0.07;
            s.rod(at.extend(-2.), (at + bend).extend(tall * 0.8), (h * 0.014, h * 0.006), 6, bark, mark::SOLID, 0.);
            for k in 0..4 {
                let z = tall * (0.12 + 0.13 * k as f32);
                s.bar(&Transform::from_translation((at + bend * z / tall).extend(z)).with_rotation(Quat::from_rotation_z(dice(n, 30 + k) * TAU)), Vec3::new(h * 0.028, h * 0.012, h * 0.008), Vec3::splat(0.03), mark::SOLID, 0.);
            }
            for k in 0..6 {
                let (a, u) = (k as f32 * 2.4 + seed * 50., k as f32 / 5.);
                let off = Vec2::from_angle(a) * h * 0.13 * (1. - 0.75 * u) * (0.6 + 0.8 * dice(n, 40 + k));
                let r = h * (0.155 - 0.06 * u) * (0.85 + 0.35 * dice(n, 50 + k));
                let gold = Vec3::new(0.30, 0.20, 0.035).lerp(Vec3::new(0.16, 0.20, 0.05), dice(n, 60)) * (0.65 + 0.55 * dice(n, 70 + k));
                s.orb((at + bend + off).extend(tall * (0.5 + 0.47 * u)), Vec3::new(r, r, r * 0.82), 4, gold, mark::SOLID, 0.);
            }
            return;
        }
        let trunk = WOOD * 0.55;
        s.rod(at.extend(-2.), at.extend(h * 0.95), (h * 0.017, h * 0.004), 5, trunk, mark::SOLID, 0.);
        let tiers = 5;
        let lean = Vec2::new(dice(n, 1) - 0.5, dice(n, 2) - 0.5) * h * 0.05;
        for k in 0..tiers {
            let u = k as f32 / (tiers - 1) as f32;
            let z = h * (0.13 + 0.62 * u);
            let r = h * (0.215 - 0.145 * u) * (0.88 + 0.24 * dice(n, 20 + k));
            let tip = (at + lean * u).extend(z + h * (0.27 - 0.05 * u));
            let edge = |j: i32| {
                let a = j as f32 * TAU / 9. + seed * 9. + k as f32 * 0.4;
                let far = r * (0.8 + 0.36 * dice(n * 31 + k, j.rem_euclid(9)));
                (at + lean * u + Vec2::from_angle(a) * far).extend(z - h * 0.035 * (j.rem_euclid(2) as f32) - r * 0.12)
            };
            for j in 0..9 {
                let green = Vec3::new(0.050, 0.118, 0.066) * (0.55 + 0.35 * u + 0.5 * dice(n * 17 + k, j));
                let out = (edge(j) + edge(j + 1) - tip * 2.).with_z(h * 0.05);
                s.skin([edge(j + 1), edge(j), tip, tip], [Vec2::ZERO; 4], out, green, mark::SOLID);
            }
        }
    }

    /// Деревянный столб с перекладиной и провода до следующего.
    fn pole(&self, s: &mut Shape, o: &Solid, base: Vec3, tall: f32) {
        let across = o.t.perp();
        let ends = |at: Vec3, h: f32, across: Vec2| [-1., 1.].map(|k| at + (across * k * 13.).extend(h - 5.));
        s.rod(base, base + Vec3::Z * tall, (2.4, 1.7), 7, WOOD * 0.85, mark::SOLID, 0.);
        s.rod(base + (across * 9.).extend(0.), base + Vec3::Z * tall * 0.62, (1.5, 1.2), 5, WOOD * 0.7, mark::SOLID, 0.);
        s.bar(&Transform::from_translation(base + Vec3::Z * (tall - 7.)).with_rotation(Quat::from_rotation_z(across.to_angle())), Vec3::new(30., 1.7, 1.9), WOOD * 0.7, mark::SOLID, 0.);
        for p in ends(base, tall, across) {
            s.bar(&Transform::from_translation(p - Vec3::Z * 0.6), Vec3::new(1.1, 1.1, 2.2), Vec3::new(0.35, 0.42, 0.40), mark::SOLID, 0.);
        }
        let i = self.road.solids.partition_point(|q| q.at.x <= o.at.x);
        let Some(next) = self.road.solids[i..].iter().take_while(|q| q.at.x < o.at.x + 60.).find(|q| q.what == What::Pole) else { return };
        let to = ends(self.at(next.at, 0.), next.tall * METRE, next.t.perp());
        for (a, b) in ends(base, tall, across).into_iter().zip(to) {
            let sag = |k: f32| a.lerp(b, k) - Vec3::Z * 4. * k * (1. - k) * 15.;
            for j in 0..7 {
                let (p, q) = (sag(j as f32 / 7.), sag((j + 1) as f32 / 7.));
                let w = Vec3::Z * 0.28;
                s.plain([p + w, q + w, q - w, p - w], Vec3::splat(0.12));
            }
        }
    }

    /// Будка охраны: окно горит, на крыше прожектор.
    fn booth(&self, s: &mut Shape, o: &Solid, base: Vec3) {
        let from = s.len();
        let (x, y, h) = (o.half.x * 2. * METRE, o.half.y * 2. * METRE, o.tall * METRE);
        let (tin, frame) = (Vec3::new(0.10, 0.17, 0.19), Vec3::new(0.30, 0.29, 0.25));
        let mut bar = |at: Vec3, size: Vec3, c: Vec3, m: f32| s.bar(&Transform::from_translation(at), size, c, m, 0.);
        bar(Vec3::Z * h * 0.27, Vec3::new(x, y, h * 0.54), tin, mark::SOLID);
        for (k, l) in [(1., 1.), (1., -1.), (-1., 1.), (-1., -1.)] {
            bar(Vec3::new(k * (x * 0.5 - 1.2), l * (y * 0.5 - 1.2), h * 0.7), Vec3::new(2.4, 2.4, h * 0.34), frame, mark::SOLID);
        }
        bar(Vec3::Z * h * 0.7, Vec3::new(x - 3.4, y - 3.4, h * 0.32), Vec3::new(1.5, 0.92, 0.36), mark::SIGN);
        bar(Vec3::Z * h * 0.92, Vec3::new(x + 5., y + 5., h * 0.12), frame * 0.7, mark::SOLID);
        bar(Vec3::new(-x * 0.5, 0., h + 2.5), Vec3::new(3., 5., 4.), Vec3::splat(0.04), mark::SOLID);
        bar(Vec3::new(-x * 0.5 - 1.6, 0., h + 2.5), Vec3::new(0.4, 4., 3.), Vec3::new(3.2, 2.9, 2.2), mark::SIGN);
        s.turn(from, base, o.t.to_angle());
    }

    /// Красный круг на щите: впереди стреляют.
    fn warning(&self, s: &mut Shape, at: Vec3, way: Vec2) {
        let turn = Quat::from_rotation_z(way.to_angle());
        s.rod(at, at + Vec3::Z * 34., (0.8, 0.8), 5, STEEL * 0.6, mark::SOLID, 0.);
        let face = |r: f32, off: f32, c: Vec3, s: &mut Shape| {
            let p = |k: i32| at + Vec3::Z * 36. + turn * Vec3::new(-off, r * (k as f32 * TAU / 16.).cos(), r * (k as f32 * TAU / 16.).sin());
            for k in 0..8 {
                s.skin([p(k), p(k + 1), p(15 - k), p(16 - k)], [Vec2::ZERO; 4], turn * Vec3::NEG_X, c, mark::SOLID);
            }
        };
        face(9., 0.9, Vec3::new(1.5, 0.12, 0.06), s);
        face(6.6, 1.1, Vec3::new(1.3, 1.25, 1.1), s);
        s.bar(&Transform::from_translation(at + Vec3::Z * 36. + turn * Vec3::NEG_X * 1.4).with_rotation(turn), Vec3::new(0.3, 9.5, 2.4), Vec3::splat(0.03), mark::SOLID, 0.);
    }

    /// Километровые столбы: сколько ещё ехать.
    fn miles(&self, s: &mut Shape) {
        for km in 1..=(self.road.len / 1000.) as i32 {
            let (p, t) = self.road.pose(0, self.road.len - km as f32 * 1000., -(super::road::HALF + 1.5));
            if !self.mine(p) {
                continue;
            }
            let (at, turn) = (self.at(p, 0.), Quat::from_rotation_z(t.to_angle()));
            for y in [-7., 7.] {
                s.rod(at + turn * Vec3::Y * y, at + turn * Vec3::Y * y + Vec3::Z * 44., (0.9, 0.9), 5, STEEL * 0.6, mark::SOLID, 0.);
            }
            s.bar(&Transform::from_translation(at + Vec3::Z * 44.).with_rotation(turn), Vec3::new(0.8, 24., 28.), Vec3::new(0.025, 0.09, 0.36), mark::SOLID, 0.);
            s.bar(&Transform::from_translation(at + Vec3::Z * 44. + turn * Vec3::X * 0.3).with_rotation(turn), Vec3::new(0.7, 26., 30.), Vec3::splat(0.6), mark::SOLID, 0.);
            digit(s, km as usize, |y, z| at + Vec3::Z * (44. + z * 9.) + turn * Vec3::new(-0.7, -y * 5.5, 0.), turn * Vec3::NEG_X);
        }
    }

    /// Чаща за первыми деревьями: сквозь неё не пройти, она только видна.
    fn woods(&self, s: &mut Shape, k: i32) {
        for i in 0..150 {
            let side = if i % 2 == 0 { 1. } else { -1. };
            let x = self.x.0 + dice(k, i) * SLAB;
            let p = cross(&self.road.paths[0], x);
            let far = 16. + 95. * dice(k, 1000 + i).powf(1.4);
            let at = p + Vec2::new(0., side * far);
            let spot = self.road.find(p);
            let wood = self.road.pieces[spot.piece].wood;
            // лес клочьями, а не ровным слоем
            if dice(k, 2000 + i) > wood * 0.95 * smooth(noise(at / 38.) * 1.7 - 0.2) + 0.05 || wild(self.road, at) < 14. {
                continue;
            }
            let base = self.at(at, hill(at, wild(self.road, at)) * METRE);
            let from = s.len();
            self.plant(s, Vec2::ZERO, (7.5 + 7. * dice(k, 3000 + i)) * METRE, dice(k, 4000 + i), k * 200 + i);
            s.turn(from, base, 0.);
        }
    }

    /// Пучки травы у обочины: по ним видно скорость.
    fn tufts(&self, s: &mut Shape, k: i32) {
        for path in 0..self.road.paths.len() {
            let line = &self.road.paths[path];
            let (a, b) = (line.partition_point(|q| q.p.x < self.x.0), line.partition_point(|q| q.p.x < self.x.1));
            for i in 0..(b - a) as i32 * 15 {
                let q = &line[a + i as usize / 15];
                let side = if i % 2 == 0 { 1. } else { -1. };
                let u = dice(k * 7 + path as i32, i);
                let at = q.p + q.t * 2. * dice(k, 5000 + i) + q.t.perp() * side * (q.half + 0.35 + 9. * u * u);
                if wild(self.road, at) < q.half - 0.4 {
                    continue;
                }
                let base = self.at(at, -0.8);
                let tall = 3.5 + 8. * dice(k, 6000 + i) * (0.5 + 0.5 * noise(at / 7.));
                let tone = Vec3::new(0.30, 0.33, 0.13).lerp(Vec3::new(0.60, 0.46, 0.20), dice(k, 7000 + i)) * 1.05;
                for m in 0..4 {
                    let r = Vec2::from_angle(dice(i, m * 3 + k) * TAU);
                    let (w, tip) = (r.perp() * 0.55, base + (r * tall * (0.2 + 0.4 * dice(i, m + 40))).extend(tall * (0.6 + 0.4 * dice(i, m + 60))));
                    s.plain([base - w.extend(0.), base + w.extend(0.), tip, tip], tone * (0.7 + 0.5 * dice(i, m + 80)));
                }
            }
        }
    }

    /// Конец дороги: ворота в шашечку, за ними дома с горящими окнами.
    fn village(&self, s: &mut Shape) {
        let end = self.road.len;
        let (gate, t) = self.road.pose(0, end, 0.);
        let turn = Quat::from_rotation_z(t.to_angle());
        if self.mine(gate) {
            let at = self.at(gate, 0.);
            for side in [-1., 1.] {
                s.rod(at + turn * Vec3::new(0., side * 92., 0.), at + turn * Vec3::new(0., side * 92., 96.), (2.6, 2.2), 8, Vec3::new(0.42, 0.07, 0.03), mark::SOLID, 0.);
            }
            for (i, j) in (0..23).flat_map(|i| (0..3).map(move |j| (i, j))) {
                let c = if (i + j) % 2 == 0 { Vec3::splat(1.1) } else { Vec3::splat(0.02) };
                s.bar(&Transform::from_translation(at + turn * Vec3::new(0., (i as f32 - 11.) * 8., 78. + j as f32 * 8.)).with_rotation(turn), Vec3::new(1.2, 8., 8.), c, mark::SOLID, 0.);
            }
            for i in 0..24 {
                let k = i as f32 / 23.;
                let p = at + turn * Vec3::new(0., (k - 0.5) * 184., 76. - 4. * k * (1. - k) * 9.);
                let c = [Vec3::new(3.2, 1.4, 0.3), Vec3::new(3., 0.4, 0.2), Vec3::new(0.5, 2.2, 0.8)][i % 3];
                s.orb(p, Vec3::splat(1.1), 4, c, mark::SIGN, 0.);
            }
        }
        // дома: у каждого своё место, лепит тот кусок, где он стоит
        for i in 0..8 {
            let side = if i % 2 == 0 { 1. } else { -1. };
            let (p, t) = self.road.pose(0, end - 70. + (i / 2) as f32 * 42., side * (30. + 9. * dice(i, 77)));
            if self.mine(p) {
                let from = s.len();
                house(s, Vec2::ZERO, (9, 80.), 0., 5, 0.9);
                s.turn(from, self.at(p, 0.), t.to_angle() + if side > 0. { 0. } else { PI });
            }
        }
        for i in 0..14 {
            let side = if i % 2 == 0 { 1. } else { -1. };
            let (p, t) = self.road.pose(0, end - 96. + (i / 2) as f32 * 24., side * 6.2);
            if self.mine(p) {
                let at = self.at(p, 0.);
                let arm = (t.perp() * -side * 16.).extend(0.);
                s.rod(at, at + Vec3::Z * 96., (1.7, 1.1), 6, STEEL * 0.5, mark::SOLID, 0.);
                s.rod(at + Vec3::Z * 95., at + Vec3::Z * 98. + arm, (1.1, 0.9), 5, STEEL * 0.5, mark::SOLID, 0.);
                s.orb(at + Vec3::Z * 96.4 + arm, Vec3::new(3.4, 3.4, 1.4), 5, Vec3::new(5., 3.3, 1.5), mark::SIGN, 0.);
            }
        }
    }
}

/// Цифра семью палочками, как на заправке. `p(вбок, вверх)` — точка щита, −1..1.
fn digit(s: &mut Shape, n: usize, p: impl Fn(f32, f32) -> Vec3, out: Vec3) {
    const ON: [u8; 10] = [0b1110111, 0b0100100, 0b1011101, 0b1101101, 0b0101110, 0b1101011, 0b1111011, 0b0100101, 0b1111111, 0b1101111];
    // верх, левый верх, правый верх, середина, левый низ, правый низ, низ
    let bars = [([-1., 1.], [1., 1.]), ([-1., 1.], [-1., 0.]), ([1., 1.], [1., 0.]), ([-1., 0.], [1., 0.]), ([-1., 0.], [-1., -1.]), ([1., 0.], [1., -1.]), ([-1., -1.], [1., -1.])];
    for (_, (a, b)) in bars.into_iter().enumerate().filter(|(i, _)| ON[n % 10] & (1 << i) != 0) {
        let (a, b): ([f32; 2], [f32; 2]) = (a, b);
        let flat = a[1] == b[1];
        let (w, h) = if flat { (0.2, 0.13) } else { (0.2, 0.) };
        let q = if flat { [p(a[0] - w, a[1] + h), p(b[0] + w, b[1] + h), p(b[0] + w, b[1] - h), p(a[0] - w, a[1] - h)] } else { [p(a[0] - w, a[1]), p(a[0] + w, a[1]), p(b[0] + w, b[1]), p(b[0] - w, b[1])] };
        s.skin(q, [Vec2::ZERO; 4], out, Vec3::splat(1.5), mark::SOLID);
    }
}

/// Кузова ржавых машин стоят отдельными сущностями: у них свой лист.
pub(super) fn wrecks(road: &Road) -> impl Iterator<Item = &Solid> {
    road.solids.iter().filter(|s| s.what == What::Wreck)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Земля без разрывов: соседние куски сходятся вершина в вершину, и у дороги нигде не горбится.
    #[test]
    fn slabs_meet_and_the_roadside_is_flat() {
        let road = Road::new(3);
        for k in [-30, -7, 0, 12] {
            let edge = |k: i32, x: f32| -> Vec<Vec3> {
                let (mid, [ground, ..]) = slab(&road, k);
                let mut v: Vec<Vec3> = ground.faces().flatten().map(|p| p + (mid * METRE).extend(0.)).filter(|p| (p.x - x).abs() < 0.1).collect();
                v.sort_by(|a, b| a.y.total_cmp(&b.y));
                v.dedup_by(|a, b| a.distance(*b) < 0.1);
                v
            };
            let x = (k + 1) as f32 * SLAB * METRE;
            let (a, b) = (edge(k, x), edge(k + 1, x));
            assert_eq!(a.len(), LANES.len() * 2 - 1);
            assert!(a.iter().zip(&b).all(|(p, q)| p.distance(*q) < 0.2));
        }
        for path in &road.paths {
            for s in path.iter().step_by(9) {
                for lane in [-20., 0., 20.] {
                    let p = s.p + s.t.perp() * lane;
                    assert_eq!(hill(p, wild(&road, p)), 0.);
                }
            }
        }
    }

    /// Кусок лепится быстро и не разрастается: за кадр успеваем один.
    #[test]
    fn slab_is_light() {
        for seed in 0..3 {
            let road = Road::new(seed);
            let (a, b) = ((road.paths[0][0].p.x / SLAB) as i32, (road.paths[0].last().unwrap().p.x / SLAB) as i32);
            let most = (a..=b).map(|k| slab(&road, k).1.map(|s| s.len())).max_by_key(|n| n.iter().sum::<usize>()).unwrap();
            println!("самый тяжёлый кусок: {most:?}");
            assert!(most.iter().sum::<usize>() < 130_000, "{most:?}");
        }
    }
}
