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
/// Куда вбок от дороги тянутся клетки земли, в полуплитках: вдали они шире. И сколько рядов в куске.
const LANES: [f32; 23] = [0., 1., 2., 3., 4., 5., 6., 7., 8., 9., 10., 11., 12., 14., 16., 20., 26., 34., 46., 62., 84., 116., 160.];
const ROWS: usize = 24;
/// Обочина за кромкой полотна.
const EDGE: f32 = 1.7;

const CREAM: Vec3 = Vec3::new(0.62, 0.58, 0.48);
const RUST: Vec3 = Vec3::new(0.21, 0.085, 0.038);
const WOOD: Vec3 = Vec3::new(0.16, 0.105, 0.066);
const WATER: Vec3 = Vec3::new(0.030, 0.034, 0.036);
/// Светоотражатель: под фарами ярче всего вокруг.
const GLINT: Vec3 = Vec3::new(7., 1.3, 0.35);

pub(super) use super::super::road::dice;
use super::super::road::{BEACH, BRIDGE, Scape, noise};

#[path = "neglushi_sites_view.rs"]
mod sites;
pub(super) use sites::{LEVER, bulb, coins, lever, reel};

/// Кусок земли номер `k`: середина в метрах, земля, полотно и всё, что стоит.
pub(super) fn slab(road: &Road, k: i32) -> (Vec2, [Shape; 3]) {
    let (x0, x1) = (k as f32 * SLAB, (k + 1) as f32 * SLAB);
    let mid = Road::cross(&road.paths[0], (x0 + x1) * 0.5).0;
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
    land.bridges(&mut way);
    land.stand(&mut things);
    land.woods(&mut things, k);
    land.tufts(&mut things, k);
    land.signs(&mut things, k);
    land.village(&mut things);
    land.houses(&mut things);
    land.lots(&mut way);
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
    /// Из метров мира в единицы куска; `z` — над землёй, уже в единицах.
    fn at(&self, p: Vec2, z: f32) -> Vec3 {
        ((p - self.mid) * METRE).extend(self.road.up(p) * METRE + z)
    }
    /// То же, а высота — от нуля мира, м.
    fn sea(&self, p: Vec2, z: f32) -> Vec3 {
        (p - self.mid).extend(z) * METRE
    }
    fn mine(&self, p: Vec2) -> bool {
        (self.x.0..self.x.1).contains(&p.x)
    }

    fn steppe(&self, s: &mut Shape) {
        let half = TILE * 0.5;
        let cols: Vec<f32> = LANES.iter().skip(1).rev().map(|l| -l * half).chain(LANES.iter().map(|l| l * half)).collect();
        // рисунок травы: вблизи — сколько намерили, а широкая клетка вдали — одна плитка
        let mut across = vec![0f32];
        for w in cols.windows(2) {
            across.push(across[across.len() - 1] + ((w[1] - w[0]) / TILE).min(1.));
        }
        // соседние плитки отражены, поэтому швов нет
        let fold = |x: f32| (x.rem_euclid(2.) - 1.).abs();
        let g = leaf::GRASS;
        let row = |i: usize| -> Vec<(Vec3, Vec2, Vec3)> {
            let x = self.x.0 + i as f32 * half;
            let y = Road::cross(&self.road.paths[0], x).0.y;
            cols.iter()
                .zip(&across)
                .map(|(&off, v)| {
                    let p = Vec2::new(x, y + off);
                    let z = self.road.soil(p);
                    let uv = Vec2::new(g[0] + (g[2] - g[0]) * fold(i as f32 * 0.5), g[1] + (g[3] - g[1]) * fold(*v));
                    (self.sea(p, z) - Vec3::Z * 0.6, uv, self.turf(p, z))
                })
                .collect()
        };
        let mut a = row(0);
        for i in 0..ROWS {
            let b = row(i + 1);
            for j in 0..cols.len() - 1 {
                let q = [a[j], b[j], b[j + 1], a[j + 1]];
                s.lit(q.map(|v| v.0), q.map(|v| v.1), Vec3::Z, q.map(|v| v.2), 1.);
            }
            a = b;
        }
    }

    /// Чем покрыта земля: трава, поле, голый камень, песок у воды, укатанный двор.
    fn turf(&self, p: Vec2, z: f32) -> Vec3 {
        let road = self.road;
        let (far, side) = road.wild(p);
        // трава пятнами, где-то суше, где-то темнее
        let dry = smooth(noise(p / 13.) * 0.7 + noise(p / 41. + 3.) * 0.75 - 0.2);
        let mut tone = Vec3::new(0.42, 0.62, 0.30).lerp(Vec3::new(0.86, 0.98, 0.46), dry);
        let d = road.find(Road::cross(&road.paths[0], p.x).0);
        let piece = &road.pieces[d.piece];
        let edge = smooth((d.d - piece.from).min(piece.to - d.d) / 20.);
        if piece.scape == Scape::Field {
            // подсолнухи: жёлто-зелёное море
            tone = tone.lerp(Vec3::new(1.25, 1.12, 0.30), 0.75 * edge * smooth((far - 9.) / 5.) * smooth((190. - far) / 60.));
        }
        // круто — голый камень; на скалах он и сверху проступает
        let steep = Vec2::new(road.soil(p + Vec2::X) - z, road.soil(p + Vec2::Y) - z).length();
        let rock = road.rocky(p.x) * smooth((steep - 0.45) / 0.4) + 0.5 * smooth((steep - 0.75) / 0.4);
        let strata = 0.75 + 0.5 * noise(Vec2::new(z * 1.3, p.x / 9.));
        tone = tone.lerp(Vec3::new(1.05, 0.84, 0.66) * strata, rock.min(1.));
        let clay = Vec3::new(1.02, 0.72, 0.44);
        // берега: сырая глина у рек и песок у озера
        for r in road.rivers.iter().filter(|r| (r.at.x - p.x).abs() < 260.) {
            let q = r.local(p).x.abs() - r.half - r.bank * 0.55;
            tone = tone.lerp(clay * 0.7, smooth(1. - q / 3.5));
        }
        for l in road.lakes.iter().filter(|l| (l.x.0..l.x.1).contains(&p.x) && l.side == side) {
            tone = tone.lerp(Vec3::new(1.5, 1.24, 0.86), smooth((0.9 - (z - l.z)) / 0.5));
        }
        // двор у дома
        for o in road.sites.iter().filter(|o| o.at.distance_squared(p) < 900.) {
            let q = p - o.org;
            let (u, v) = (q.dot(o.t).abs() - o.place.size().0.x, q.dot(o.out));
            let gap = u.max(v - o.place.size().0.y).max(-v - o.place.size().1 + 3.).min(-o.paved(p)) + 3. * (noise(p / 2.6) - 0.5);
            tone = tone.lerp(clay * 0.85, smooth((3. - gap) / 2.4));
        }
        tone * (0.66 + 0.5 * noise(p / 5.3 + 20.))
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
            let k_ = k;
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
                let here = at + way.perp() * lane;
                // длинная ветка развилки начинается и кончается под большаком, а не поверх него
                let under = if path > 0 { let q = self.road.wild(here).0; let main = { let (c, t) = Road::cross(&self.road.paths[0], here.x); (here.y - c.y).abs() * t.x }; if q < main + 0.01 { 1. - smooth((main - HALF - 0.3) / 1.2) } else { 0. } } else { 0. };
                let out = out.max(under);
                // асфальт кончается рваной кромкой, а не по линейке
                let d = d + 3.4 * (noise(Vec2::new(lane * 0.9, d * 0.13)) - 0.5) + 0.9 * (dice(step, 2000 + j as i32) - 0.5);
                let k = self.road.pieces.partition_point(|q| q.to <= d).min(self.road.pieces.len() - 1);
                let piece = if path > 0 { p.piece as usize } else { k };
                let spot = Spot { path, d, lane: lane.clamp(-half + 0.01, half - 0.01), way, half, piece, ground: Soil::Verge };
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
                    Soil::Water(_) => (soil, clay(0.35) * (0.8 + 0.5 * dice(step, 1500 + j as i32)), 0.2, 0.),
                    _ => (soil, clay(0.), 0.22 + 0.5 * noise(Vec2::new(d * 0.9, lane * 1.4)), 0.),
                };
                let wash = if let Soil::Water(deep) = ground { (deep * 2.2).min(1.) } else { 0. };
                let turf = Vec3::new(1.15, 1.02, 0.5) * (0.6 + 0.5 * dice(step, 300 + j as i32));
                let tone = tone.lerp(turf, smooth(out * 1.15));
                // бугор: подъём к нам светлее, спуск за ним в тени, макушка выгорела
                let spot = Spot { lane, d: p.d + (q.d - p.d) * k_, piece: p.piece as usize, ..spot };
                let (rise, next) = (self.road.rise(&spot), self.road.rise(&Spot { d: spot.d + 0.25, ..spot }));
                // к обочинам бугор и сам сходит на нет, иначе он — ровный брус поперёк дороги
                let mid = smooth((half + 0.4 - lane.abs() - 1.1 * noise(Vec2::new(d * 0.7, lane))) / 1.2);
                let tone = tone * (1. + mid * (1.3 * rise + (next - rise) * 4.)).clamp(0.72, 1.35);
                let z = z + rise * METRE;
                let tone = tone * (1. - 0.45 * wash);
                Point { at: self.at(here, z * (1. - out) - 1.1 * out), uv: uv.lerp(soil, (out * 3.).min(1.)), tone, wet: wet * (1. - out) }
            })
        };
        let mut prev = stripe(a, 0);
        for i in a..b {
            // на мосту — настил, под ним пусто
            let deck = |q: &Sample| path == 0 && self.road.rivers.iter().any(|r| r.deck > 0. && r.at.distance(q.p) < r.deck - 0.5);
            if deck(&line[i]) && deck(&line[(i + 1).min(line.len() - 1)]) {
                prev = stripe(i, PART);
                continue;
            }
            for sub in 1..=PART {
                let next = stripe(i, sub);
                for j in 0..ACROSS {
                    let q = [prev[j], next[j], next[j + 1], prev[j + 1]];
                    s.lit(q.map(|p| p.at), q.map(|p| p.uv), Vec3::Z, q.map(|p| p.tone), 1.);
                    // вода стоит ровно, а берег ей делают сами кочки
                    if q.iter().any(|p| p.wet > 0.55) {
                        let level = self.road.up(line[i].p) * METRE + 0.62;
                        s.skin(q.map(|p| p.at.with_z(level)), [Vec2::ZERO; 4], Vec3::Z, WATER * Vec3::new(1.7, 1.25, 0.8), mark::GLOSS);
                    }
                }
                prev = next;
            }
            let (p, q) = (line[i], line[(i + 1).min(line.len() - 1)]);
            let asphalt = |p: &Sample| self.road.ground(&Spot { path, d: p.d, lane: 0., way: p.t, half: p.half, piece: p.piece as usize, ground: Soil::Verge }) == Soil::Asphalt;
            if !asphalt(&p) || !asphalt(&q) {
                continue;
            }
            // `side`: ноль — осевая, ±1 — кромка: дорога где шире, где уже
            let mut paint = |side: f32, w: f32, fade: f32| {
                let on = |s: &Sample, w: f32| self.at(s.p + s.t.perp() * (side * (s.half - 0.28) + w), 0.36);
                s.plain([on(&p, w), on(&q, w), on(&q, -w), on(&p, -w)], CREAM * fade);
            };
            if i % 5 < 2 {
                paint(0., 0.07, 1.2);
            }
            for side in [-1., 1.] {
                // кромка местами стёрлась
                let k = noise(Vec2::new(p.d / 6., 3. + side));
                // у съезда к дому кромки нет
                let gate = self.road.sites.iter().any(|o| o.paved(p.p + p.t.perp() * side * (p.half + 1.)) > 0.);
                if k > 0.3 && !gate {
                    paint(side, 0.05, 0.55 + k * 0.6);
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

    /// Река под мостом, ручей на броде и озеро. Берега — сама земля (`Road::soil`), вода только налита в них.
    fn waters(&self, s: &mut Shape) {
        // в `uv.x` — насколько мелко: по нему у берега белеет пена (`space.wesl`)
        let mut sheet = |q: [Vec2; 4], z: f32| {
            let shoal = |p: Vec2| Vec2::new((1. - (z - self.road.soil(p)) / 0.7).clamp(0., 1.), 0.);
            s.skin(q.map(|p| self.sea(p, z)), q.map(shoal), Vec3::Z, Vec3::new(0.022, 0.040, 0.042), mark::WATER);
        };
        for r in self.road.rivers.iter().filter(|r| self.mine(r.at)) {
            const WIDE: usize = 10;
            let far = r.half + r.bank;
            // вблизи дороги мельче: там на воду смотрят в упор
            let mut y = -300f32;
            while y < 300. {
                let next = y + if y.abs() < 32. { 3. } else { 12. };
                for i in 0..WIDE {
                    let x = |i: usize| (i as f32 / WIDE as f32 * 2. - 1.) * far;
                    let on = |x: f32, y: f32| r.at + r.t * (x - r.local(r.at + r.t.perp() * y).x) + r.t.perp() * y;
                    sheet([on(x(i), y), on(x(i + 1), y), on(x(i + 1), next), on(x(i), next)], r.level());
                }
                y = next;
            }
        }
        for l in &self.road.lakes {
            let side = if l.side == 0 { 1. } else { -1. };
            for i in 0..ROWS / 2 {
                let x = [i, i + 1].map(|i| self.x.0 + i as f32 * TILE);
                if x[0] < l.x.0 || x[1] > l.x.1 {
                    continue;
                }
                for w in [BEACH - 4., BEACH + 1., BEACH + 6., BEACH + 14., 50., 120., 390.].windows(2) {
                    let on = |x: f32, far: f32| Vec2::new(x, Road::cross(&self.road.paths[0], x).0.y + side * far);
                    sheet([on(x[0], w[0]), on(x[1], w[0]), on(x[1], w[1]), on(x[0], w[1])], l.z);
                }
            }
        }
    }

    fn bridges(&self, s: &mut Shape) {
        for r in self.road.rivers.iter().filter(|r| r.deck > 0. && self.mine(r.at)) {
            let d = self.road.find(r.at).d;
            self.deck(s, d - r.deck, d + r.deck);
            // быки и прогоны: снизу и сбоку мост на чём-то стоит
            let turn = Quat::from_rotation_z(r.t.to_angle());
            for k in -2..=2 {
                for side in [-1., 1.] {
                    let p = r.at + r.t * k as f32 * 6. + r.t.perp() * side * (BRIDGE - 0.1);
                    let (top, foot) = (self.sea(p, r.z - 0.15), self.sea(p, self.road.soil(p) - 0.4));
                    s.rod(foot, top, (4.4, 3.6), 7, WOOD * 0.6, mark::SOLID, 0.);
                }
                let mid = self.sea(r.at + r.t * k as f32 * 6., r.z - 0.32);
                s.bar(&Transform::from_translation(mid).with_rotation(turn), Vec3::new(5., (BRIDGE * 2. + 0.6) * METRE, 5.), WOOD * 0.55, mark::SOLID, 0.);
            }
            for side in [-1., 1.] {
                let p = self.sea(r.at + r.t.perp() * side * (BRIDGE - 0.3), r.z - 0.16);
                s.bar(&Transform::from_translation(p).with_rotation(turn), Vec3::new((r.deck + 1.) * 2. * METRE, 4., 5.), WOOD * 0.6, mark::SOLID, 0.);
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
                What::Tree => {
                    let from = s.len();
                    self.plant(s, Vec2::ZERO, tall * 1.25, o.seed, n as i32);
                    s.turn(from, base, 0.);
                }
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
                    let knee = root.lerp(tip, 0.35).with_z(base.z + tall * 0.8);
                    s.rod(root, root.with_z(base.z + tall * 1.5) + Vec3::X * 3., (2.1, 0.9), 6, WOOD * 0.7, mark::SOLID, 0.);
                    s.rod(root.with_z(base.z + tall * 0.7), knee, (1.3, 1.), 5, WOOD * 0.8, mark::SOLID, 0.);
                    s.rod(knee, tip, (1., 0.35), 5, WOOD * 0.8, mark::SOLID, 0.);
                    for k in 0..5 {
                        let p = knee.lerp(tip, 0.2 + k as f32 * 0.2);
                        let (a, up) = (dice(n as i32, k) * TAU, 4. + 7. * dice(n as i32, k + 9));
                        let q = p + (Vec2::from_angle(a) * 6.5).extend(up - 5.);
                        s.rod(p, q, (0.45, 0.15), 4, WOOD * 0.8, mark::SOLID, 0.);
                        for m in 0..3 {
                            let (w, h) = (Vec2::from_angle(a + m as f32) * 2.6, Vec3::Z * 2.);
                            let c = Vec3::new(0.10, 0.28, 0.05) * (0.7 + 0.5 * dice(n as i32, k * 3 + m));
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
                What::Guard => {
                    let l = o.half.x * METRE * 2.;
                    // гнутый профиль: две волны и кромка между ними
                    let c = Vec3::new(0.40, 0.41, 0.40) * (0.75 + 0.4 * o.seed);
                    let ends = [-1., 1.].map(|k| self.at(o.at + o.t * o.half.x * k, tall));
                    let tilt = Quat::from_rotation_y(-((ends[1].z - ends[0].z) / l).atan());
                    let mut rail = |z: f32, y: f32, size: Vec3, c: Vec3| s.bar(&Transform::from_translation((ends[0] + ends[1]) * 0.5 + Vec3::Z * z + turn * Vec3::Y * y).with_rotation(turn * tilt), size, c, mark::SOLID, 0.);
                    let y = if road.find(o.at).lane > 0. { -1. } else { 1. };
                    rail(-0.9, y * 0.7, Vec3::new(l + 1., 1.1, 2.4), c);
                    rail(-4.3, y * 0.7, Vec3::new(l + 1., 1.1, 2.4), c);
                    rail(-2.6, 0., Vec3::new(l + 1., 0.8, 3.), c * 0.55);
                    for x in [-0.5, 0.5] {
                        bar(s, x * l * 0.5, -y * 1.2, tall * 0.4, Vec3::new(1.8, 1.8, tall * 1.1), c * 0.6);
                    }
                    bar(s, 0., y * 1.5, tall - 2.6, Vec3::new(0.9, 0.5, 1.4), GLINT);
                }
                What::Wall | What::Sill | What::Shelf | What::Counter | What::Table | What::Bed | What::Stove | What::Pump | What::Pillar | What::Slot => {
                    let Some(place) = road.sites.iter().find(|q| q.at.distance_squared(o.at) < 400.) else { continue };
                    self.furniture(s, o, place, base, n as i32);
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

    /// Ель или берёза.
    fn plant(&self, s: &mut Shape, at: Vec2, h: f32, seed: f32, n: i32) {
        if seed > 0.8 {
            // берёза: белый ствол и крона комьями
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
                let green = Vec3::new(0.135, 0.320, 0.035).lerp(Vec3::new(0.060, 0.270, 0.050), dice(n, 60)) * (0.65 + 0.55 * dice(n, 70 + k));
                s.orb((at + bend + off).extend(tall * (0.5 + 0.47 * u)), Vec3::new(r, r, r * 0.82), 4, green, mark::SOLID, 0.);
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
                let green = Vec3::new(0.034, 0.215, 0.056) * (0.60 + 0.35 * u + 0.5 * dice(n * 17 + k, j));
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
            let p = Road::cross(&self.road.paths[0], x).0;
            let far = 16. + 95. * dice(k, 1000 + i).powf(1.4);
            let at = p + Vec2::new(0., side * far);
            let spot = self.road.find(p);
            let piece = &self.road.pieces[spot.piece];
            let wood = piece.wood;
            // лес клочьями, а не ровным слоем
            if dice(k, 2000 + i) > wood * 0.95 * smooth(noise(at / 38.) * 1.7 - 0.2) + 0.05 || self.road.wild(at).0 < 14. || self.road.deep(at) > -0.1 || self.road.sites.iter().any(|o| o.at.distance_squared(at) < 180. || o.paved(at) > -2.5) {
                continue;
            }
            let base = self.at(at, 0.);
            let from = s.len();
            self.plant(s, Vec2::ZERO, (7.5 + 7. * dice(k, 3000 + i)) * METRE, dice(k, 4000 + i), k * 200 + i);
            s.turn(from, base, 0.);
        }
    }

    /// То, по чему узнают место: подсолнухи в поле, валуны под скалами, камыш и камни у воды.
    fn signs(&self, s: &mut Shape, k: i32) {
        for i in 0..260 {
            let side = if i % 2 == 0 { 1. } else { -1. };
            let x = self.x.0 + dice(k, 9000 + i) * SLAB;
            let (p, _) = Road::cross(&self.road.paths[0], x);
            let spot = self.road.find(p);
            let piece = &self.road.pieces[spot.piece];
            let r = |n: i32| dice(k * 3 + n, 9500 + i);
            let near = |a: f32, b: f32| p + Vec2::Y * side * (a + (b - a) * r(1) * r(1));
            let water = self.road.rivers.iter().any(|q| (q.at.x - x).abs() < q.half + q.bank + 4.) || piece.scape == Scape::Shore;
            if water {
                let at = near(7., 34.);
                if self.road.wild(at).0 < 6.5 || !(-0.3..0.45).contains(&self.road.deep(at)) {
                    continue;
                }
                let base = self.sea(at, self.road.soil(at));
                if r(2) < 0.35 {
                    s.orb(base, Vec3::new(3. + 9. * r(3), 3. + 7. * r(4), 2. + 5. * r(5)), 3, Vec3::new(0.15, 0.14, 0.125) * (0.7 + 0.6 * r(6)), mark::SOLID, 0.);
                    continue;
                }
                for m in 0..5 {
                    let q = base + (Vec2::from_angle(dice(i, m) * TAU) * 6. * dice(i, m + 9)).extend(0.);
                    let h = 14. + 14. * dice(i, m + 20);
                    let tip = q + (Vec2::from_angle(dice(i, m + 30) * TAU) * 2.5).extend(h);
                    s.rod(q, tip, (0.35, 0.2), 4, Vec3::new(0.10, 0.20, 0.05), mark::SOLID, 0.);
                    if m % 2 == 0 {
                        s.rod(q.lerp(tip, 0.78), q.lerp(tip, 0.97), (0.75, 0.75), 5, Vec3::new(0.13, 0.06, 0.03), mark::SOLID, 0.);
                    }
                }
            } else if piece.scape == Scape::Field {
                // рядами вдоль дороги
                let at = p + Vec2::Y * side * (9.5 + (r(1) * r(1) * 26.).round() * 1.1);
                if self.road.wild(at).0 < 8.5 {
                    continue;
                }
                let base = self.at(at, 0.);
                let h = 19. + 8. * r(2);
                let top = base + Vec3::new(-1.5, 0., h);
                s.rod(base, top, (0.5, 0.4), 4, Vec3::new(0.09, 0.22, 0.04), mark::SOLID, 0.);
                // повёрнут к закату, туда же, куда едут
                let face = Quat::from_rotation_y(FRAC_PI_2 - 0.35);
                let disc = |s: &mut Shape, r: f32, z: f32, n: i32, c: Vec3| {
                    let v = |j: i32| top + face * (Vec2::from_angle(j as f32 * TAU / n as f32) * r * if j % 2 == 0 { 1. } else { 0.8 }).extend(z);
                    for j in 0..n / 2 {
                        s.skin([top + face * Vec3::Z * z, v(j * 2), v(j * 2 + 1), v(j * 2 + 2)], [Vec2::ZERO; 4], face * Vec3::Z, c, mark::SOLID);
                        s.skin([top + face * Vec3::Z * z, v(j * 2), v(j * 2 + 1), v(j * 2 + 2)], [Vec2::ZERO; 4], face * Vec3::NEG_Z, Vec3::new(0.10, 0.20, 0.03), mark::SOLID);
                    }
                };
                disc(s, 5.2, 0., 12, Vec3::new(0.85, 0.47, 0.025));
                disc(s, 2.4, 0.3, 8, Vec3::new(0.10, 0.045, 0.02));
                for (a, z) in [(0.7, 0.45), (3.6, 0.62)] {
                    let w = Vec2::from_angle(a + r(5) * 6.);
                    let q = base + Vec3::Z * h * z;
                    s.plain([q, q + (w * 5. + w.perp() * 1.8).extend(1.5), q + (w * 8.).extend(-0.5), q + (w * 5. - w.perp() * 1.8).extend(1.5)], Vec3::new(0.32, 0.50, 0.20));
                }
            } else if matches!(piece.scape, Scape::Gorge | Scape::Cliff) && r(2) < 0.3 {
                let at = near(6.6, 30.);
                if self.road.wild(at).0 < 6.2 {
                    continue;
                }
                let size = 3. + 13. * r(3) * r(4);
                s.orb(self.at(at, 0.), Vec3::new(size * (0.8 + 0.6 * r(5)), size, size * (0.6 + 0.4 * r(6))), 3, Vec3::new(0.19, 0.145, 0.11) * (0.7 + 0.6 * r(7)), mark::SOLID, 0.);
            }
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
                if self.road.wild(at).0 < q.half - 0.4 || self.road.deep(at) > -0.1 || self.road.sites.iter().any(|o| o.at.distance_squared(at) < 80. || o.paved(at) > -0.3) {
                    continue;
                }
                let base = self.at(at, -0.8);
                let tall = 3.5 + 8. * dice(k, 6000 + i) * (0.5 + 0.5 * noise(at / 7.));
                let tone = Vec3::new(0.24, 0.38, 0.12).lerp(Vec3::new(0.52, 0.52, 0.20), dice(k, 7000 + i)) * 1.05;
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
    fn slabs_meet_and_the_road_lies_on_them() {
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
        // а игра и картинка знают одну и ту же высоту: полотно лежит на земле, а не висит и не тонет
        for d in (30..6000).step_by(37) {
            let (p, _) = road.pose(0, d as f32, 0.);
            let r = road.rivers.iter().any(|r| r.at.distance(p) < 32.);
            assert!(r || (road.soil(p) - road.up(p)).abs() < 1e-3, "{d}");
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
            assert!(most.iter().sum::<usize>() < 220_000, "{most:?}");
        }
    }
}
