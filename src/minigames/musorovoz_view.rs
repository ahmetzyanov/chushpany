//! Картинка «Мусоровоза»: ночной двор на перекрёстке. Машина слепит фарами, сносит забор и перепрыгивает укрытия
//! прямо над головами тех, кто за ними спрятался; кого поймала — валится в кузов на мусор.
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::*;
use crate::{
    art::Art,
    minigames::{
        balkon::{
            Prop,
            view::{SUN, Skin, Stage, Troupe, around, chance, cover, eyes, flip, house, lay, leaf, part, smooth, sprite, stamp, tree},
        },
        yard::{self, CREAM, FENCE, GOLD, INK, Painted, STEEL, Scene, Sight, Yard, canvas, decal, here, show},
    },
    clay::{Clay, doll::Blow},
    space::{Cut, Lay, Light, Shape, Sheet3d, mark},
};

/// Забор вокруг двора — вплотную к тому месту, где чушпан упирается (`clamp_yard`), — и асфальт за ним: четыре дороги крестом.
const YARD: [Vec2; 2] = [Vec2::new(YX0 - 9., YY0 - 11.), Vec2::new(YX1 + 9., YY1 + 9.)];
const ROADS: Vec2 = Vec2::new(350., 260.);
/// Фонари — в углах: по полосам туда не доехать.
const LAMPS: [Vec2; 4] = [Vec2::new(-165., 80.), Vec2::new(165., 80.), Vec2::new(-165., -101.), Vec2::new(165., -101.)];
/// На сколько машина подпрыгивает и на какой высоте едут в кузове.
const HOP: f32 = 26.;
const BED: f32 = 30.;
/// Сколько машин бывает разом (`waves`).
const TRUCKS: usize = 3;
const ORANGE: Vec3 = Vec3::new(0.85, 0.19, 0.014);
const GREEN: Vec3 = Vec3::new(0.045, 0.21, 0.10);
const TRASH: [Vec3; 5] = [CREAM, Vec3::new(0.10, 0.34, 0.60), Vec3::new(0.75, 0.10, 0.06), Vec3::new(0.62, 0.42, 0.20), Vec3::new(0.20, 0.45, 0.16)];

impl St {
    /// Как высоко морда и хвост машины: перед укрытием она взлетает и садится, миновав тех, кто за ним спрятался.
    fn hop(&self, t: &Truck) -> [f32; 2] {
        let mut z = [0f32; 2];
        for c in self.covers.iter().filter(|c| c.holds(Some(t.id)) && (t.lane.lat(c.pos) - t.lane.c).abs() < t.lane.half_lat(c.half()) + 19.) {
            let (s, half) = (t.lane.s(c.pos), t.lane.half_along(c.half()));
            let (up, down) = (s - half, s + half + SHADOW_LEN);
            let arc = |a: f32, b: f32, c: f32, d: f32| smooth((t.lead - a) / (b - a)) * (1. - smooth((t.lead - c) / (d - c)));
            z[0] = z[0].max(HOP * arc(up - 34., up, down + 40., down + 92.));
            z[1] = z[1].max(HOP * arc(up - 4., up + 28., down + TRUCK_LEN, down + 106.));
        }
        z
    }
    /// Как машина стоит в мире: x — вперёд, z — вверх, начало — под её серединой.
    fn stand(&self, t: &Truck, time: f32) -> Transform {
        let [nose, tail] = self.hop(t);
        let way = t.lane.d();
        let turn = Quat::from_rotation_z(way.to_angle()) * Quat::from_rotation_y(-((nose - tail) / TRUCK_LEN).asin());
        // мотор трясёт
        let shake = Vec3::new(0., 0., 0.35 * (time * 47. + t.id as f32).sin().abs());
        Transform::from_translation(t.at(TRUCK_LEN * 0.5, 0.).extend((nose + tail) * 0.5) + shake).with_rotation(turn)
    }
    /// Машина едет надо мной.
    fn above(&self, p: Vec2) -> bool {
        self.trucks.iter().any(|t| t.lane.contains(p, 0.) && (-46. ..TRUCK_LEN + 8.).contains(&(t.lead - t.lane.s(p))))
    }
}

impl Stage for St {
    const GAME: Game = G;
    fn light(&self) -> Light {
        lights(&[])
    }
    fn armed(&self, _i: usize) -> bool {
        false
    }
    fn aim(&self, _i: usize) -> Option<Vec3> {
        None
    }
    fn vel(&self, i: usize) -> Vec2 {
        self.players[i].face
    }
    fn low(&self, i: usize) -> bool {
        !self.out(i) && self.above(self.players[i].at)
    }
    /// Пойманный летит дугой через кабину и дальше едет на мусоре.
    fn lift(&self, i: usize) -> Vec3 {
        let Some(r) = &self.players[i].ride else { return Vec3::ZERO };
        let Some(t) = self.trucks.iter().find(|t| t.id == r.truck) else { return Vec3::ZERO };
        let (k, [nose, tail]) = (r.flown(), self.hop(t));
        let floor = BED + nose + (tail - nose) * r.spot().x / TRUCK_LEN;
        Vec3::Z * (floor * k + 38. * (k * PI).sin())
    }
    /// Подбросило бампером, дальше лежит на мусоре и уезжает вместе с ним.
    fn fallen(&self, i: usize) -> Option<Blow> {
        self.players[i].ride.as_ref().map(|_| Blow { push: Vec3::Z * 70., head: true })
    }
    fn rides(&self) -> bool {
        true
    }
    fn tint(&self, _i: usize) -> LinearRgba {
        LinearRgba::WHITE
    }
}

impl Scene for St {
    /// Полосы — во весь двор, поэтому и он виден почти весь.
    fn shot(&self, p: Vec2) -> (Vec3, Vec3) {
        let p = clamp_yard(p);
        // к ближнему краю едем охотнее: иначе бордюр прячется под нижней кромкой экрана
        let to = Vec3::new(p.x * 0.42, p.y * if p.y < 0. { 0.44 } else { 0.3 } + 2., 4.);
        (to + Vec3::new(0., -0.82, 0.57) * 158., to)
    }
    fn over(&self) -> bool {
        self.end.over()
    }
    fn best(&self) -> Option<usize> {
        self.alive().next()
    }
    fn out(&self, i: usize) -> bool {
        self.players[i].out.is_some()
    }
    fn afloat(&self, i: usize) -> bool {
        self.out(i)
    }
}

/// Секция забора: где стоит, как повёрнута, когда и куда её снесли.
#[derive(Clone)]
struct Panel(Vec2, f32, Option<(f32, Vec2)>);

/// Что видит этот экран: на игру не влияет.
#[derive(Resource, Clone, Default)]
struct Look {
    panels: Vec<Panel>,
    /// Забор и укрытия: лепим заново каждый кадр. И всё, что освещают фары.
    junk: Handle<Mesh>,
    sheets: Vec<Handle<Sheet3d>>,
    /// Какие машины в воздухе; когда последняя грохнулась на землю.
    flying: Vec<u32>,
    thud: f32,
    puff: f32,
}

/// На земле: горящая полоса, место за укрытием, тени машины и укрытия.
#[derive(Component, Clone, Copy, PartialEq)]
enum Zone {
    Band(usize),
    Safe(usize),
    Truck(usize),
    Cover(usize),
}

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Look>();
    r.comp::<Zone>();
}

pub(super) fn plugin(app: &mut App) {
    yard::plugin::<St, _>(app, paint);
    app.add_systems(EachFrame, zones.run_if(on_screen(G)));
}

/// Удар по укрытию: пыль, обломки и мусор.
pub(super) fn crash(bits: &mut Bits, c: &Cover) {
    let broke = c.hp <= 0;
    bits.dust(c.pos, if broke { 16 } else { 8 });
    let color = match c.kind {
        CoverKind::Bin => GREEN,
        CoverKind::Sofa => Vec3::new(0.42, 0.06, 0.04),
        CoverKind::Block => Vec3::new(0.40, 0.38, 0.33),
        CoverKind::Shed => Vec3::new(0.36, 0.15, 0.06),
    };
    bits.chips(c.pos.extend(8.), if broke { 14 } else { 6 }, color);
    if c.kind == CoverKind::Bin || broke {
        bits.paper(c.pos.extend(10.), if broke { 16 } else { 8 }, &TRASH);
    }
}

/// Фонари и мигалки машин `beacons`: где и какой силы.
fn lights(beacons: &[Vec3]) -> Light {
    let lamps = LAMPS.map(|l| l.extend(84.)).into_iter().chain([Vec3::new(0., -8., 78.), Vec3::new(0., 215., 66.)]);
    Light::new(lamps.chain(beacons.iter().copied()), Vec2::new(430., 1300.))
}

// ---------------------------------------------------------------- двор

fn scenery() -> Shape {
    let mut yard = Shape::new(leaf::LEAF);
    let s = &mut yard;
    let [a, b] = YARD;
    for at in LAMPS {
        s.board(at.extend(0.), Vec3::new(24., 1.4, 58.), 0., if at.x < 0. { leaf::LAMP } else { flip(leaf::LAMP) }, 1.1);
    }
    // за углами забора — газоны: между ними дороги, оттуда и вылетают
    for x in [-1., 1.] {
        for (y0, y1) in [(b.y + 6., 1100.), (-1100., a.y - 6.)] {
            let (l, r) = if x > 0. { (b.x + 8., 1300.) } else { (-1300., a.x - 8.) };
            lay(s, (l, r), (y0, y1), 0.1, leaf::GRASS, Vec2::splat(90.), 1.);
            // бордюр вдоль дорог
            let y = if y0 > 0. { y0 } else { y1 };
            for k in 0..12 {
                s.block(Vec3::new(x * (b.x + 15.5 + k as f32 * 15.), y, 0.), Vec3::new(14.7, 1.3, 1.2), 0., [leaf::KERB; 4], Some(leaf::KERB), 1.);
                s.block(Vec3::new(x * (b.x + 8.), y + y.signum() * (7.5 + k as f32 * 15.), 0.), Vec3::new(14.7, 1.3, 1.2), FRAC_PI_2, [leaf::KERB; 4], Some(leaf::KERB), 1.);
            }
        }
        // в конце дорог дома и дворы
        house(s, Vec2::new(x * (ROADS.x + 44.), -10.), (9, 80.), -x * FRAC_PI_2, 5, 0.9);
        house(s, Vec2::new(x * 316., b.y + 236.), (6, 80.), 0., 5, 0.9);
        house(s, Vec2::new(x * 330., a.y - 230.), (6, 80.), PI, 5, 0.85);
        house(s, Vec2::new(x * 460., b.y + 430.), (6, 90.), 0., 9, 0.8);
        for (k, (dx, dy, h)) in [(34., 40., 92.), (96., 34., 80.), (52., 108., 98.), (140., 90., 86.)].into_iter().enumerate() {
            tree(s, Vec2::new(x * (b.x + dx), b.y + dy), h, k as f32 * 1.3 + x, 12);
            tree(s, Vec2::new(x * (b.x + dx + 8.), a.y - dy - 6.), h * 0.9, k as f32 * 2.1 - x, 10);
        }
    }
    house(s, Vec2::new(0., ROADS.y + 60.), (9, 80.), 0., 5, 1.);
    house(s, Vec2::new(0., -ROADS.y - 90.), (9, 80.), PI, 5, 0.9);
    for (p, at) in [(Prop::Garage, Vec2::new(-238., b.y + 32.)), (Prop::Kiosk, Vec2::new(228., b.y + 30.)), (Prop::Bins, Vec2::new(-206., a.y - 26.)), (Prop::Garage, Vec2::new(236., a.y - 34.))] {
        cover(s, p, at);
    }
    for (at, size, turn, cut) in [
        (Vec2::new(-104., 34.), Vec2::new(18., 48.), 0.5, leaf::HOPSCOTCH),
        (Vec2::new(66., -58.), Vec2::splat(11.), 0.3, leaf::HATCH),
        (Vec2::new(-38., 46.), Vec2::splat(11.), 1.1, leaf::HATCH),
        (Vec2::new(112., 24.), Vec2::new(46., 30.), 0.2, leaf::PATCH),
        (Vec2::new(-88., -58.), Vec2::new(46., 30.), -0.3, leaf::PATCH),
        (Vec2::new(10., -30.), Vec2::new(52., 28.), 0.1, leaf::PATCH),
        (Vec2::new(28., 40.), Vec2::new(34., 26.), -0.2, leaf::CHALK),
        (Vec2::new(-226., -6.), Vec2::new(46., 30.), 0.1, leaf::PATCH),
        (Vec2::new(30., 150.), Vec2::new(46., 30.), 1.4, leaf::PATCH),
        (Vec2::new(236., -20.), Vec2::splat(11.), 0., leaf::HATCH),
    ] {
        decal(s, at, size, turn, 0.14, cut);
    }
    yard
}

/// Забор секциями по кругу.
fn panels() -> Vec<Panel> {
    let [a, b] = YARD;
    let mut v = vec![];
    for (from, to, n) in [(Vec2::new(a.x, b.y), b, 10), (Vec2::new(b.x, a.y), a, 10), (b, Vec2::new(b.x, a.y), 5), (a, Vec2::new(a.x, b.y), 5)] {
        for i in 0..n {
            v.push(Panel(from.lerp(to, (i as f32 + 0.5) / n as f32), (to - from).to_angle(), None));
        }
    }
    v
}

/// Жёлто-белый бордюр под забором: забор снесут, а он останется — дальше него не выйти.
fn kerb() -> Shape {
    let mut s = canvas();
    let [a, b] = [YARD[0] + 3.2, YARD[1] - 3.2];
    for (from, to) in [(a, Vec2::new(b.x, a.y)), (Vec2::new(b.x, a.y), b), (b, Vec2::new(a.x, b.y)), (Vec2::new(a.x, b.y), a)] {
        let n = (from.distance(to) / 11.).round() as usize;
        for i in 0..n {
            let at = from.lerp(to, (i as f32 + 0.5) / n as f32);
            let tf = Transform::from_translation(at.extend(1.1)).with_rotation(Quat::from_rotation_z((to - from).to_angle()));
            s.bar(&tf, Vec3::new(from.distance(to) / n as f32, 3.4, 2.2), if i % 2 == 0 { GOLD } else { CREAM }, mark::SOLID, 0.3);
        }
    }
    s
}

/// Секция забора: стоит или упала вперёд по ходу машины и подпрыгнула разок.
fn slab(s: &mut Shape, Panel(at, yaw, fell): &Panel, now: f32, k: usize) {
    let from = s.len();
    if at.y == YARD[0].y {
        // ближний край — низкие блоки: забор закрыл бы того, кто стоит у него
        s.solid(Vec3::ZERO, Vec3::new(32., 4., 8.), 0., around(leaf::BLOCK_SIDE, leaf::BLOCK_END), Some(leaf::BLOCK_TOP), 1.);
    } else {
        let cut = part(leaf::FENCE, (0., 0.67), (0., 1.));
        s.solid(Vec3::ZERO, Vec3::new(32., 3., FENCE), 0., around(cut, part(leaf::FENCE, (0., 0.06), (0., 1.))), Some(part(leaf::FENCE, (0.03, 0.97), (0., 0.06))), 1.);
    }
    let mut tf = Transform::from_translation(at.extend(0.)).with_rotation(Quat::from_rotation_z(*yaw));
    if let Some((t0, dir)) = fell {
        let (t, seed) = (now - t0, chance(k, 3, 1.) - 0.5);
        let down = smooth(t / 0.3) - 0.14 * (((t - 0.3) / 0.22).clamp(0., 1.) * PI).sin();
        let side = -dir.dot(Vec2::from_angle(yaw + FRAC_PI_2)).signum();
        let slid = 1. - (-5. * t).exp();
        tf.translation += (dir * slid * (6. + 8. * (seed + 0.5))).extend(1.6 * down + k as f32 * 0.02);
        tf.rotation = Quat::from_rotation_z(yaw + seed * 0.7 * slid) * Quat::from_rotation_x(side * down * (FRAC_PI_2 - 0.03));
    }
    s.place(from, &tf);
}

/// Укрытие: от удара сплющивается и распрямляется, после каждого стоит кривее; сломалось — разлетелось.
fn junk(s: &mut Shape, c: &Cover, now: f32) {
    let (from, t, seed) = (s.len(), now - c.hit_at, c.pos.x * 0.7 + c.pos.y);
    let hurt = (c.kind.hp() - c.hp) as f32;
    let size = c.half() * 2.;
    if c.hp <= 0 {
        let (cut, piece) = match c.kind {
            CoverKind::Bin => (leaf::BIN_FRONT, Vec3::new(9., 1.2, 9.)),
            CoverKind::Sofa => (leaf::CARPET, Vec3::new(9., 3.5, 6.)),
            CoverKind::Block => (leaf::BLOCK_END, Vec3::new(6.5, 5., 4.5)),
            CoverKind::Shed => (leaf::TIN, Vec3::new(11., 1.2, 10.)),
        };
        for k in 0..8 {
            let from = s.len();
            let [a, b, d] = [1, 2, 3].map(|j| chance(k, j, seed));
            let u = (t / (0.45 + 0.3 * b)).min(1.);
            let out = Vec2::from_angle(k as f32 * 0.79 + a) * (size.x * 0.3 + 4. + 9. * b) * (1. - (1. - u) * (1. - u));
            s.solid(Vec3::Z * piece.z * -0.5, piece * (0.55 + 0.45 * d), 0., [part(cut, (0., 0.6), (0., 0.6)); 4], Some(part(cut, (0.2, 0.7), (0.2, 0.7))), 0.7);
            let spin = Quat::from_rotation_z(a * TAU) * Quat::from_rotation_x(FRAC_PI_2 * (0.86 + 0.2 * d) + (1. - u) * 9.);
            s.place(from, &Transform::from_translation((c.pos + out).extend(1.6 + 4. * u * (1. - u) * (16. + 22. * d))).with_rotation(spin));
        }
        return;
    }
    let shade = 1. - hurt * 0.12;
    let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    match c.kind {
        CoverKind::Bin => {
            s.solid(v(0., 0., 0.), size.extend(13.), 0., [leaf::BIN_FRONT; 4], Some(leaf::BIN_OPEN), shade);
            if hurt < 1. {
                s.solid(v(0., 0., 13.), (size + 0.8).extend(2.6), 0., [part(leaf::BIN_LID, (0., 1.), (0.55, 1.)); 4], Some(leaf::BIN_LID), shade);
            }
        }
        // диван в ковре
        CoverKind::Sofa => {
            let cloth = |x: (f32, f32), y: (f32, f32)| part(leaf::CARPET, x, y);
            s.solid(v(0., -0.6, 1.), Vec3::new(size.x - 4., size.y - 1.2, 6.), 0., [cloth((0.1, 0.9), (0.6, 0.9)); 4], Some(cloth((0.05, 0.95), (0.1, 0.5))), shade);
            if hurt < 2. {
                s.solid(v(0., size.y * 0.5 - 1.4, 1.), Vec3::new(size.x, 2.8, 15.), 0., [cloth((0., 1.), (0., 1.)); 4], Some(cloth((0., 1.), (0., 0.12))), shade * 0.94);
            }
            for x in [-1., 1.] {
                s.solid(v(x * (size.x * 0.5 - 1.3), -0.4, 0.), Vec3::new(2.8, size.y, 10.), 0., [cloth((0., 0.2), (0., 0.6)); 4], Some(cloth((0., 0.12), (0., 0.4))), shade * 1.05);
            }
        }
        CoverKind::Block => {
            s.solid(v(0., 0., 0.), size.extend(7.), 0., around(leaf::BLOCK_SIDE, leaf::BLOCK_END), Some(leaf::BLOCK_TOP), shade);
            if hurt < 2. {
                s.solid(v(0.6, 0.4, 7.), Vec3::new(size.x - 2.4, size.y - 1.6, 6.5), 0.12, around(leaf::BLOCK_SIDE, leaf::BLOCK_END), Some(leaf::BLOCK_TOP), shade * 1.04);
            }
        }
        // сарайчик из листов под двускатной крышей
        CoverKind::Shed => {
            let (w, d, h, top) = (size.x, size.y * 0.5, 16., 22.);
            s.block(v(0., 0., 0.), size.extend(h), 0., [leaf::GATE_RED, leaf::TIN, leaf::TIN, leaf::TIN], None, shade);
            for y in [-d, d] {
                s.quad([v(0., y, top), v(0., y, top), v(w * 0.5, y, h), v(-w * 0.5, y, h)], leaf::GABLE, Vec3::splat(0.95 * shade));
            }
            let (e, o) = (w * 0.5 + 1.2, d + 1.4);
            for (side, k) in [(-1., 1.12), (1., 0.9)] {
                s.quad([v(0., -o, top + 0.5), v(0., o, top + 0.5), v(side * e, o, h - 0.8), v(side * e, -o, h - 0.8)], leaf::TIN_ROOF, Vec3::splat(k * shade));
            }
            s.hull(from);
        }
    }
    let press = (1. - 0.08 * hurt) * (1. - 0.5 * (-8. * t).exp() * (t * 22.).cos());
    let lean = Quat::from_rotation_y(hurt * 0.07 * (seed.sin() * 9.).signum()) * Quat::from_rotation_z(hurt * 0.12 * seed.cos());
    s.place(from, &Transform { translation: c.pos.extend(0.), rotation: lean, scale: Vec3::new(2. - press, 2. - press, press) });
}

// ---------------------------------------------------------------- машина

/// Мусоровоз носом по x: злая морда с фарами, кузов с горой мусора, рыбий скелет на борту. `far` — сколько проехал.
fn truck(s: &mut Shape, tf: &Transform, far: f32, time: f32, k: f32) {
    let black = Vec3::splat(0.022);
    let dark = Vec3::new(0.05, 0.05, 0.055);
    let p = |x: f32, y: f32, z: f32| tf.transform_point(Vec3::new(x, y, z));
    let on = |at: Vec3| *tf * Transform::from_translation(at);
    // рама, кабина, кузов без крыши
    let body = GREEN;
    for (at, size, color, mark) in [
        ((0., 0., 9.), (70., 15., 3.5), dark, mark::SOLID),
        ((25., 0., 18.), (20., 32., 13.), ORANGE, mark::GLOSS),
        ((23., 0., 30.), (16., 30., 12.), ORANGE, mark::GLOSS),
        ((24., 0., 37.2), (21., 33., 2.4), ORANGE * 0.75, mark::GLOSS),
        ((25., 0., 12.6), (20.6, 32.8, 1.8), CREAM, mark::SOLID),
        ((-12., 0., 13.), (45., 32., 3.), dark, mark::SOLID),
        ((-12., -16., 25.), (46., 2., 25.), body, mark::GLOSS),
        ((-12., 16., 25.), (46., 2., 25.), body, mark::GLOSS),
        ((11., 0., 26.), (2.4, 34., 28.), body, mark::GLOSS),
        ((-34.5, 0., 22.), (2.4, 34., 19.), body * 0.8, mark::GLOSS),
        ((-12., -16.4, 38.4), (48., 3.4, 2.4), ORANGE, mark::GLOSS),
        ((-12., 16.4, 38.4), (48., 3.4, 2.4), ORANGE, mark::GLOSS),
        // стёкла: в кабине горит свет
        ((31.4, 0., 30.6), (1., 25., 8.), Vec3::new(0.62, 0.33, 0.09), mark::HELD),
        ((24., -15.4, 30.4), (9., 0.8, 7.4), Vec3::new(0.42, 0.22, 0.06), mark::HELD),
        ((24., 15.4, 30.4), (9., 0.8, 7.4), Vec3::new(0.42, 0.22, 0.06), mark::HELD),
        ((32., 0., 30.6), (0.8, 1.2, 8.), ORANGE * 0.75, mark::SOLID),
        // пасть
        ((35.2, 0., 16.6), (1.2, 17., 7.6), INK, mark::SOLID),
        ((36.6, 0., 8.4), (2.6, 35., 5.4), black, mark::SOLID),
        ((38.1, 0., 8.4), (0.5, 9.5, 2.8), CREAM, mark::HELD),
        ((-37., 0., 10.), (2., 33., 4.), black, mark::SOLID),
    ] {
        s.bar(&on(Vec3::from(at)), Vec3::from(size), color, mark, 0.36);
    }
    // водитель: одна тень с ушами
    let shade = Vec3::new(0.05, 0.022, 0.012);
    s.orb(p(32., 6.5, 30.), Vec3::new(0.7, 3.2, 3.4), 6, shade, mark::HELD, 0.);
    for y in [4.4, 8.6] {
        s.orb(p(32., y, 33.), Vec3::new(0.6, 1.1, 1.7), 5, shade, mark::HELD, 0.);
    }
    // рёбра кузова, крылья над колёсами, зеркала, скелет рыбы
    for side in [-1., 1.] {
        for x in [-33., -22.5, 9.5] {
            s.bar(&on(Vec3::new(x, side * 17.3, 25.)), Vec3::new(2., 1.4, 25.), body * 0.7, mark::SOLID, 0.25);
        }
        for (x, w) in [(21., 18.), (-19.5, 31.)] {
            s.bar(&on(Vec3::new(x, side * 15.6, 15.8)), Vec3::new(w, 5.4, 1.4), black, mark::SOLID, 0.25);
        }
        s.rod(p(31., side * 15., 33.), p(33., side * 20., 33.), (0.4, 0.4), 5, black, mark::SOLID, 0.);
        s.bar(&on(Vec3::new(33.2, side * 20.4, 30.5)), Vec3::new(1.2, 2.6, 7.), black, mark::SOLID, 0.25);
        let y = side * 17.4;
        let bone = |s: &mut Shape, a: (f32, f32), b: (f32, f32)| s.rod(p(a.0, y, a.1), p(b.0, y, b.1), (0.75, 0.75), 6, CREAM, mark::SOLID, 0.);
        bone(s, (-19., 26.), (1., 26.));
        for (x, h) in [(-14., 3.6), (-9.5, 4.8), (-5., 5.4)] {
            bone(s, (x - 1.2, 26. - h), (x + 1.2, 26.));
            bone(s, (x - 1.2, 26. + h), (x + 1.2, 26.));
        }
        bone(s, (-19., 26.), (-22., 30.));
        bone(s, (-19., 26.), (-22., 22.));
        s.orb(p(3., y, 26.), Vec3::new(4., 0.7, 4.4), 6, CREAM, mark::SOLID, 0.);
        s.orb(p(4.2, y + side * 0.6, 27.2), Vec3::new(1., 0.5, 1.), 5, INK, mark::SOLID, 0.);
        // фары под сердитыми бровями, габариты сзади
        let turn = tf.rotation * Quat::from_rotation_y(FRAC_PI_2);
        let face = |x: f32, y: f32, z: f32| Transform::from_translation(p(x, y, z)).with_rotation(turn);
        s.lathe(&face(34.6, side * 11.8, 17.), &[Vec2::ZERO, Vec2::new(4.6, 0.), Vec2::new(4.6, 1.8), Vec2::new(0., 1.8)], 12, STEEL, mark::GLOSS, 0.36);
        s.lathe(&face(36.4, side * 11.8, 17.), &[Vec2::new(3.8, 0.), Vec2::new(2.8, 1.2), Vec2::new(0., 1.7)], 12, Vec3::new(2.4, 2., 1.25), mark::HELD, 0.);
        let brow = *tf * Transform::from_xyz(37., side * 11., 22.2).with_rotation(Quat::from_rotation_x(side * 0.4));
        s.bar(&brow, Vec3::new(2., 11., 2.4), INK, mark::SOLID, 0.);
        s.bar(&on(Vec3::new(-38.2, side * 12.5, 10.)), Vec3::new(0.8, 5., 2.6), Vec3::new(1.5, 0.05, 0.02), mark::HELD, 0.);
    }
    // зубы и полосатый бампер
    for i in 0..5 {
        let y = (i as f32 - 2.) * 3.3;
        for (z, h) in [(19.2, 2.6), (14.2, 2.2)] {
            s.bar(&on(Vec3::new(36.1, y + (h - 2.6) * 4., z)), Vec3::new(1., 2.5, h), CREAM, mark::SOLID, 0.);
        }
    }
    for i in [-3., -2., 2., 3.] {
        let tilt = *tf * Transform::from_xyz(38.05, i * 4.9, 8.4).with_rotation(Quat::from_rotation_x(0.5));
        s.bar(&tilt, Vec3::new(0.5, 2.3, 5.), GOLD, mark::SOLID, 0.);
    }
    // колёса крутятся: видно по гайкам
    for (x, side) in [21., -12., -27.].into_iter().flat_map(|x| [(x, -1.), (x, 1.)]) {
        let at = *tf * Transform::from_xyz(x, side * 12.6, 7.2).with_rotation(Quat::from_rotation_x(-side * FRAC_PI_2));
        s.lathe(&at, &[(6., 0.), (7.2, 1.2), (7.2, 5.), (6., 6.)].map(Vec2::from), 14, black, mark::SOLID, 0.4);
        s.lathe(&at, &[(6., 6.), (4.2, 5.4), (3.9, 6.6), (0., 6.6)].map(Vec2::from), 10, STEEL * 1.3, mark::GLOSS, 0.);
        for i in 0..5 {
            let a = Vec2::from_angle(i as f32 * TAU / 5. - side * far / 7.2) * 2.5;
            s.orb(at.transform_point(a.extend(6.8)), Vec3::splat(0.7), 4, INK, mark::SOLID, 0.);
        }
    }
    // гора мусора: мешки, коробка, шина; на ней и едут пойманные
    for i in 0..13 {
        let [a, b, c] = [1, 2, 3].map(|j| chance(i, j, k));
        let at = Vec3::new(-32. + i as f32 * 3.3, (a - 0.5) * 22., 27. + b * 4.);
        let r = 5. + 2.4 * c;
        let color = [Vec3::new(0.022, 0.026, 0.04), Vec3::new(0.022, 0.026, 0.04), Vec3::new(0.02, 0.10, 0.24), Vec3::new(0.05, 0.05, 0.06)][i % 4];
        s.orb(p(at.x, at.y, at.z), Vec3::new(r, r, r * 0.86), 6, color, mark::GLOSS, 0.36);
        if i % 3 == 0 {
            s.rod(p(at.x, at.y, at.z + r * 0.7), p(at.x + 0.8, at.y, at.z + r * 1.25), (0.5, 1.2), 5, color * 1.6, mark::SOLID, 0.);
        }
    }
    s.bar(&(on(Vec3::new(5., -8., 34.)) * Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, 0.3, 0.2, 0.5))), Vec3::new(9., 8., 7.), Vec3::new(0.42, 0.24, 0.10), mark::SOLID, 0.36);
    // выхлопная труба и мигалка
    s.rod(p(12.8, -13., 20.), p(12.8, -13., 47.), (1.5, 1.5), 8, STEEL, mark::GLOSS, 0.36);
    s.rod(p(22., 0., 38.), p(22., 0., 40.), (3.4, 3.4), 10, black, mark::SOLID, 0.3);
    let blink = 0.55 + 0.9 * (time * 7. + k).sin().max(0.);
    s.lathe(&on(Vec3::new(22., 0., 40.)), &[(2.8, 0.), (2.7, 3.), (1.6, 4.6), (0., 5.)].map(Vec2::from), 10, Vec3::new(1.5, 0.5, 0.05) * blink, mark::HELD, 0.36);
}

// ---------------------------------------------------------------- сборка

/// Полоса с бегущими стрелками: в точках рисунка — шаг стрелок и полная длина.
const STEP: f32 = 40.;
const BAND: f32 = 520.;

pub(super) fn setup(mut y: Yard, st: Res<St>, art: Res<Art>) {
    let leaves = y.enter();
    let light = st.light();
    let mut sheets = vec![y.build(G, scenery(), &leaves.0, light, Lay::Whole).1];
    let mut ground = Shape::new(Vec2::ONE);
    let [a, b] = YARD;
    let all = [0., 0., 1., 1.] as Cut;
    let tile = Vec2::new(280., 210.);
    lay(&mut ground, (-ROADS.x, ROADS.x), (a.y - 6., b.y + 6.), 0., all, tile, 1.);
    lay(&mut ground, (a.x - 8., b.x + 8.), (b.y + 6., ROADS.y + 30.), 0., all, tile, 1.);
    lay(&mut ground, (a.x - 8., b.x + 8.), (-ROADS.y - 60., a.y - 6.), 0., all, tile, 1.);
    ground.sky();
    sheets.push(y.build(G, ground, &leaves.1, light, Lay::Solid).1);
    let glows = LAMPS.map(|l| (l * 0.96, 0.42));
    y.shade(G, YARD, [], &glows);
    sheets.push(y.paint(G, kerb(), light));
    let mut look = Look { panels: panels(), thud: -9., ..default() };
    let (junk, sheet) = y.build(G, heap(&look.panels, &st.covers, 0.), &leaves.0, light, Lay::Whole);
    sheets.push(sheet);
    (look.junk, look.sheets) = (junk, sheets);
    y.commands.insert_resource(look);

    let scope = DespawnOnExit(G);
    let hidden = || (Transform::default(), Visibility::Hidden, scope.clone());
    let band = stamp(&mut y.images, (BAND * 2.) as usize, (LANE_HALF * 4.) as usize, 255, |p| {
        let u = ((p.x + p.y.abs() * 0.75) * LANE_HALF / STEP).rem_euclid(1.);
        let arrow = (((0.17 - (u - 0.5).abs()) * 40.).clamp(0., 1.)) * ((0.8 - p.y.abs()) * 20.).clamp(0., 1.);
        let edge = ((p.y.abs() - 0.9) * 30.).clamp(0., 1.);
        0.3 + 0.7 * arrow.max(edge)
    });
    let safe = stamp(&mut y.images, 96, 96, 255, |p| {
        let d = p.abs().max_element();
        let dash = ((p.x * 6.).sin() * (p.y * 6.).sin()).abs();
        if d > 0.98 { 0. } else if d > 0.8 { 1. } else { 0.34 + 0.12 * dash }
    });
    for k in 0..TRUCKS {
        y.commands.spawn((Zone::Band(k), sprite(&band, Vec2::ONE, Color::WHITE), hidden()));
        y.commands.spawn((Zone::Truck(k), sprite(&art.soft_shadow, Vec2::new(98., 56.), Color::BLACK.with_alpha(0.85)), hidden()));
    }
    for k in 0..TRUCKS * st.covers.len() {
        y.commands.spawn((Zone::Safe(k), sprite(&safe, Vec2::ONE, Color::srgb(0.25, 1., 0.45)), hidden()));
    }
    for (k, c) in st.covers.iter().enumerate() {
        y.commands.spawn((Zone::Cover(k), sprite(&art.soft_shadow, c.half() * 2. + 15., Color::BLACK.with_alpha(0.7)), hidden()));
    }
    for (i, p) in st.players.iter().enumerate() {
        y.critter(G, i, p.at, Body::new(i), None);
    }
    y.faces(G);
}

/// Забор и укрытия, какие они сейчас.
fn heap(panels: &[Panel], covers: &[Cover], now: f32) -> Shape {
    let mut s = Shape::new(leaf::LEAF);
    panels.iter().enumerate().for_each(|(k, p)| slab(&mut s, p, now, k));
    covers.iter().for_each(|c| junk(&mut s, c, now));
    s
}

/// Полосы горят с предупреждения и гаснут под машиной; за укрытиями — зелёные островки, где не достанет.
fn zones(clock: Res<RoundClock>, st: Res<St>, mut q: Query<(&Zone, &mut Transform, &mut Sprite, &mut Visibility)>) {
    let now = clock.elapsed;
    // полоса, где её начало, насколько скоро приедет
    let lanes: Vec<(Lane, f32, f32, Option<u32>)> = st
        .warns
        .iter()
        .map(|w| (w.lane, w.lane.s_start(), w.t / w.dur, None))
        .chain(st.trucks.iter().map(|t| (t.lane, t.lead - 4., 1., Some(t.id))))
        .collect();
    let mut safe = vec![];
    for (lane, from, _, id) in &lanes {
        for c in st.covers.iter().filter(|c| c.holds(*id)) {
            let (lc, hl) = (lane.lat(c.pos), lane.half_lat(c.half()) + 2.);
            let (lo, hi) = ((lc - hl).max(lane.c - LANE_HALF), (lc + hl).min(lane.c + LANE_HALF));
            let down = lane.s(c.pos) + lane.half_along(c.half());
            if hi - lo > 3. && from - TRUCK_LEN < down + SHADOW_LEN {
                safe.push((lane.point(down + SHADOW_LEN * 0.5, (lo + hi) * 0.5), lane.d().to_angle(), Vec2::new(SHADOW_LEN, hi - lo)));
            }
        }
    }
    for (zone, mut tf, mut s, mut vis) in &mut q {
        let shown = match *zone {
            Zone::Band(k) => lanes.get(k).is_some_and(|&(lane, from, k01, _)| {
                let to = if lane.horiz { HALF_W + 14. } else { HALF_H + 60. };
                let len = (to - from).max(0.);
                (tf.translation, tf.rotation) = (lane.point(from + len * 0.5, lane.c).extend(0.25 + k as f32 * 0.003), Quat::from_rotation_z(lane.d().to_angle()));
                s.custom_size = Some(Vec2::new(len, LANE_HALF * 2.));
                let off = STEP - (now * 70.) % STEP;
                s.rect = Some(Rect::new(off * 2., 0., (off + len) * 2., LANE_HALF * 4.));
                // чем ближе машина, тем чаще мигает и краснее
                let beat = 0.5 + 0.5 * (now * (9. + 16. * k01)).sin();
                s.color = Color::srgb(1., 0.42 - 0.3 * k01, 0.08).with_alpha(0.62 + 0.38 * beat);
                len > 1.
            }),
            Zone::Safe(k) => safe.get(k).is_some_and(|&(at, turn, size)| {
                (tf.translation, tf.rotation) = (at.extend(0.27 + k as f32 * 0.001), Quat::from_rotation_z(turn));
                s.custom_size = Some(size);
                s.color.set_alpha(0.75 + 0.2 * (now * 8.).sin());
                true
            }),
            Zone::Truck(k) => st.trucks.get(k).is_some_and(|t| {
                let [a, b] = st.hop(t);
                let up = (a + b) * 0.5;
                (tf.translation, tf.rotation) = ((t.at(TRUCK_LEN * 0.5, 0.) + SUN * up * 0.6).extend(0.34), Quat::from_rotation_z(t.lane.d().to_angle()));
                s.color.set_alpha(0.85 - up * 0.012);
                true
            }),
            Zone::Cover(k) => {
                let c = &st.covers[k];
                tf.translation = (c.pos + SUN * 5.).extend(0.3);
                c.hp > 0
            }
        };
        vis.set_if_neq(if shown { Visibility::Visible } else { Visibility::Hidden });
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn paint(
    prefs: Res<crate::settings::Settings>,
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    (st, sight, troupe): (Res<St>, Res<Sight>, Res<Troupe>),
    (mut look, mut bits): (ResMut<Look>, ResMut<Bits>),
    (mut meshes, mut sheets, mut clays): (ResMut<Assets<Mesh>>, ResMut<Assets<Sheet3d>>, ResMut<Assets<Clay>>),
    critters: Query<(&Critter, &Transform), (Without<Camera2d>, Without<Skin>)>,
    mut cams: Single<&mut Transform, With<Camera2d>>,
    canvases: Query<&Mesh2d, With<Painted>>,
) {
    let (dt, now, t) = (time.delta_secs(), clock.elapsed, time.elapsed_secs());
    bits.step(dt, |_| false);
    // ещё не выехавшие стоят за забором с включёнными фарами и газуют
    let wait = st.warns.iter().enumerate().map(|(k, w)| Truck { id: st.truck_id + 1 + k as u32, lane: w.lane, lead: w.lane.s_start() - 8. * (1. - w.t / w.dur), speed: 0., passed: vec![], caught: 0 });
    let all: Vec<Truck> = st.trucks.iter().cloned().chain(wait).collect();

    // мигалка бегает кругом, фары бьют вперёд
    let beacons: Vec<Vec3> = all.iter().map(|m| (m.at(20., 0.) + Vec2::from_angle(t * 7. + m.id as f32) * 34.).extend(46.)).collect();
    let mut light = lights(&beacons);
    for (beam, m) in light.beam.iter_mut().zip(&all) {
        let (at, d) = (m.at(2., 0.), m.lane.d());
        *beam = Vec4::new(at.x, at.y, d.x, d.y);
    }
    yard::relight(light, &look.sheets, &troupe, &mut sheets, &mut clays);

    // забор сносит, а приземлилась — земля вздрогнула
    for m in &st.trucks {
        let d = m.lane.d();
        for Panel(at, _, fell) in look.panels.iter_mut().filter(|p| p.2.is_none() && (m.lane.lat(p.0) - m.lane.c).abs() < 31.) {
            if m.lead > m.lane.s(*at) {
                *fell = Some((now, d));
                bits.dust(*at, 7);
                bits.chips(at.extend(9.), 7, Vec3::new(0.42, 0.40, 0.35));
            }
        }
        let up = st.hop(m).iter().sum::<f32>() > 5.;
        let was = look.flying.contains(&m.id);
        if up && !was {
            look.flying.push(m.id);
        } else if was && !up {
            look.flying.retain(|&k| k != m.id);
            look.thud = now;
            for back in [8., 40., 66.] {
                bits.dust(m.at(back, 0.), 7);
            }
            bits.paper(m.at(50., 0.).extend(40.), 12, &TRASH);
        }
    }
    let _ = meshes.insert(look.junk.id(), heap(&look.panels, &st.covers, now).mesh());

    // дым из трубы, из кузова сыплется мусор
    look.puff += dt;
    let puff = look.puff > 0.07;
    if puff {
        look.puff = 0.;
    }
    let mut s = canvas();
    for m in &all {
        let tf = st.stand(m, t);
        truck(&mut s, &tf, m.lead, t, m.id as f32);
        if puff {
            bits.smoke(tf.transform_point(Vec3::new(12.8, -13., 48.)));
            if (t * 14.) as u32 % 3 == 0 && m.speed > 0. {
                bits.paper(tf.transform_point(Vec3::new(-24., 0., 38.)), 1, &TRASH[(t * 5.) as usize % 5..]);
            }
        }
    }
    let me = eyes(&roster);
    for (_, tf) in critters.iter().filter(|c| c.0.player == me) {
        here(&mut s, &*st, &sight, &troupe, me, tf.translation, t);
    }
    bits.draw(&mut s, &cams);
    show(s, &mut meshes, &canvases);

    // тряска: удар рядом, приземление и машина, пролетающая мимо
    let hit = st.covers.iter().map(|c| c.hit_at).fold(look.thud, f32::max);
    let near = st.trucks.iter().map(|m| 1. - m.at(TRUCK_LEN * 0.5, 0.).distance(st.players[me].at) / 110.).fold(0., f32::max);
    let force = 1.5 * (-6. * (now - hit)).exp() + 0.45 * near;
    let sway = cams.right() * (t * 71.).sin() + cams.up() * (t * 93.).cos();
    cams.translation += sway * prefs.shake() * force;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Чушпан упирается в сам забор: не в воздух перед ним и не внутрь него.
    #[test]
    fn yard_ends_at_the_fence() {
        for far in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            let stop = clamp_yard(far * 1e3).dot(far);
            let wall = panels().iter().map(|p| p.0.dot(far)).fold(f32::MIN, f32::max);
            assert!((R + 3. ..14.).contains(&(wall - stop)), "{far}: встал на {stop}, забор на {wall}");
        }
    }

    /// Над тем, кто в тени укрытия, машина пролетает не задев: днище нигде не ниже присевшего.
    #[test]
    fn truck_clears_whoever_hides() {
        for (horiz, dir) in [(true, 1.), (true, -1.), (false, 1.), (false, -1.)] {
            for kind in [CoverKind::Bin, CoverKind::Sofa, CoverKind::Block, CoverKind::Shed] {
                let lane = Lane { horiz, c: 0., dir };
                let mut st = St { covers: vec![Cover { kind, pos: Vec2::new(10., -6.), hp: 1, hit_by: 0, hit_at: 0. }], ..default() };
                let (s, half) = (lane.s(st.covers[0].pos), lane.half_along(kind.half()));
                let (up, down) = (s - half, s + half + SHADOW_LEN);
                for k in 0..300 {
                    let t = Truck { id: 1, lane, lead: up - 60. + k as f32, speed: 0., passed: vec![], caught: 0 };
                    let [nose, tail] = st.hop(&t);
                    for j in 0..=20 {
                        let x = up + (down - up) * j as f32 / 20.;
                        let back = (t.lead - x) / TRUCK_LEN;
                        if (0. ..=1.).contains(&back) {
                            let z = nose + (tail - nose) * back;
                            assert!(z > 17., "{kind:?} {horiz} {dir}: lead {} x {x} z {z}", t.lead);
                        }
                    }
                }
                st.covers[0].hp = 0;
                let t = Truck { id: 7, lane, lead: s, speed: 0., passed: vec![], caught: 0 };
                assert_eq!(st.hop(&t), [0.; 2], "сломанное уже не трамплин");
            }
        }
    }
}
