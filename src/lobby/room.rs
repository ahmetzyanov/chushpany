//! Подвал и тир в объёме. Стены и мебель рисованы с листа `podval.webp`, свет ламп и тени запечены в вершины один раз;
//! мелочь — лепная, как сами чушпаны. Что движется — `moving`, каждый кадр заново.
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::{BALL_R, LobbySim, leaf, plan::*};
use crate::{
    minigames::{
        balkon::{pierce, view::part},
        futbol::view::ball,
        yard::{CREAM, GOLD, INK, STEEL, pin, rgb},
    },
    palette,
    space::{Cut, Light, Shape, mark},
};

const WOOD: Vec3 = Vec3::new(0.30, 0.145, 0.055);
const DARK: Vec3 = Vec3::new(0.055, 0.05, 0.055);
const COPPER: Vec3 = Vec3::new(0.42, 0.13, 0.05);
const RED: Vec3 = Vec3::new(0.62, 0.05, 0.025);
const GREEN: Vec3 = Vec3::new(0.07, 0.19, 0.13);
/// Белая точка листа.
pub(super) const WHITE: Vec2 = Vec2::new(leaf::WHITE[0] + 6., leaf::WHITE[1] + 6.);

// ---------------------------------------------------------------- свет

/// Лампы: где висит, цвет, докуда светит. Свет из одной комнаты в другую не идёт.
const LAMPS: [(Vec3, Vec3, f32); 8] = [
    (Vec3::new(-46., -36., 33.), WARM, 118.),
    (Vec3::new(12., -58., 33.), WARM, 118.),
    (Vec3::new(56., -78., 33.), WARM, 92.),
    (Vec3::new(-34., -150., 33.), WARM, 96.),
    (Vec3::new(22., -152., 33.), WARM, 96.),
    (Vec3::new(-38., -214., 36.), COLD, 92.),
    (Vec3::new(22., -236., 36.), COLD, 110.),
    (Vec3::new(-14., -296., 36.), COLD, 110.),
];
const WARM: Vec3 = Vec3::new(1.75, 1.12, 0.56);
const COLD: Vec3 = Vec3::new(1.35, 1.3, 1.05);
/// Фонарь во дворе: в дверь падает косой столб света.
const POST: Vec3 = Vec3::new(112., 74., 66.);
const POST_COLOR: Vec3 = Vec3::new(3.1, 1.9, 0.72);
/// Красная лампочка над проёмом в тир.
const SIGN: Vec3 = Vec3::new(0., -106., 43.);

/// Сколько света приходит в точку `p`, что смотрит по `n`. Единица — как нарисовано на листе.
fn glow(p: Vec3, n: Vec3) -> Vec3 {
    let range = p.y < -116.;
    // углы и щели темнее: чем ближе к выступу что-то ещё, тем меньше туда попадает
    let ao = [3.5, 10.].iter().fold(1., |k, &far| {
        let q = p + n * far;
        let gap = SOLIDS.iter().chain(&PARKING[0][2..5]).map(|[lo, hi]| q.distance(q.clamp(*lo, *hi))).fold(if n.z > 0.5 { far } else { q.z }, f32::min);
        k * (1. - 0.42 * (1. - gap / far).clamp(0., 1.))
    });
    let mut c = Vec3::new(0.15, 0.20, 0.25) * (0.8 + 0.2 * n.z) * ao;
    let from = p + n * 0.6;
    let open = |to: Vec3| {
        let (d, far) = ((to - from).normalize(), to.distance(from));
        !SOLIDS[SHELL..].iter().any(|[lo, hi]| pierce(from, d, *lo, *hi, far).is_some())
    };
    // лампа не точка: край тени мягкий
    let soft = |at: Vec3, size: f32| (0..5).filter(|&k| open(at + if k == 4 { Vec3::ZERO } else { Vec2::from_angle(k as f32 * FRAC_PI_2 + 0.4).extend(0.) * size })).count() as f32 / 5.;
    for (at, color, reach) in LAMPS {
        let to = at - p;
        let (far, cos) = (to.length(), n.dot(to.normalize_or_zero()));
        if (at.y < -116.) != range || far > reach || cos <= 0. {
            continue;
        }
        let fade = (1. - (far / reach).powi(2)).powi(2) / (1. + (far / 46.).powi(2));
        c += color * (0.25 + 0.75 * cos) * fade * soft(at, 3.) * ao.sqrt();
    }
    if !range {
        let to = POST - p;
        let cos = n.dot(to.normalize());
        if cos > 0. {
            // фонарь видно только сквозь дверь
            let through = |s: Vec3| {
                let q = p.lerp(s, (CELLAR.max.y - p.y) / (s.y - p.y));
                q.x > EXIT.0 && q.x < EXIT.1 && q.z < EXIT.2 && open(s)
            };
            let seen = (0..9).filter(|k| through(POST + Vec3::new((k % 3) as f32 - 1., 0., (k / 3) as f32 - 1.) * 2.6)).count() as f32 / 9.;
            c += POST_COLOR * cos.sqrt() * seen * (1. - p.distance(Vec3::new(72., 10., 0.)) / 260.).max(0.);
        }
        // отсвет фонаря у двери и красный от лампочки у проёма
        for (at, color, size) in [(Vec3::new(72., 6., 14.), Vec3::new(1.1, 0.66, 0.24), 30.), (SIGN, Vec3::new(0.9, 0.10, 0.05), 20.)] {
            let to = at - p;
            c += color * (0.4 + 0.6 * n.dot(to.normalize_or_zero()).max(0.)) * (-(to.length() / size).powi(2)).exp() * ao;
        }
    }
    c * 0.56
}

/// Свет для чушпанов и лепного. `dark` — насколько погас свет, `sparks` — пятна поярче: вспышки выстрелов.
pub(super) fn light(sim: &LobbySim, dark: f32, sparks: impl Iterator<Item = Vec3>) -> Light {
    let day = Vec3::new(72., -8., 46.);
    if dark <= 0. {
        // шейдер пропускает пачку из четырёх, если вся она далеко: в первой — подвал, дальше — тир
        let lamp = |l: &(Vec3, Vec3, f32)| l.0.truncate().extend(l.2 * 0.62);
        let (cellar, range) = LAMPS.split_at(3);
        let mut l = Light::new(cellar.iter().map(lamp).chain([day]).chain(range.iter().map(lamp)), Vec2::new(900., 2000.));
        // комната: фонарик на груди при свете почти не виден
        l.veil.w = 1.;
        return l;
    }
    // в темноте: дверь, окошко, магнитофон — и чуть-чуть вокруг каждого
    let near = sim.players.iter().filter(|p| p.dead <= 0.).map(|p| p.pos.extend(17.));
    let mut l = Light::new([day, Vec3::new(88., -18., 26.), Vec3::new(33., -100., 14.)].into_iter().chain(near).chain(sparks).take(24), Vec2::new(900., 2000.));
    (l.veil.z, l.veil.w) = (-dark, 1.);
    l
}

// ---------------------------------------------------------------- из чего сложено

/// Плоскость с рисунком и запечённым светом: `o` — левый верхний угол, `u` и `v` — вправо и вниз на всю длину, `out` — наружу.
/// Рисунок лежит плитками `tile`, через одну — зеркально: швов не видно. `holes` — дыры, в тех же мерах от `o`.
pub(super) struct Slab<'a> {
    pub o: Vec3,
    pub u: Vec3,
    pub v: Vec3,
    pub out: Vec3,
    pub cut: Cut,
    pub tile: Vec2,
    pub tone: Vec3,
    pub holes: &'a [Rect],
}

/// Клетка, в углах которой считается свет.
const CELL: f32 = 5.;

impl Slab<'_> {
    fn lay(self, s: &mut Shape, light: impl Fn(Vec3, Vec3) -> Vec3) {
        self.lay_by(CELL, s, light);
    }

    /// То же, а клетка — `cell`.
    pub fn lay_by(self, cell: f32, s: &mut Shape, light: impl Fn(Vec3, Vec3) -> Vec3) {
        let size = Vec2::new(self.u.length(), self.v.length());
        let (u, v) = (self.u / size.x, self.v / size.y);
        // где резать: по клеткам, краям плиток и дыр
        let cuts = |k: usize| {
            let step = self.tile[k] / (self.tile[k] / cell).ceil();
            let mut x: Vec<f32> = (0..=(size[k] / step) as usize).map(|i| i as f32 * step).chain([size[k]]).chain(self.holes.iter().flat_map(|h| [h.min[k], h.max[k]])).filter(|x| (0. ..=size[k]).contains(x)).collect();
            x.sort_by(f32::total_cmp);
            x.dedup_by(|a, b| *a - *b < 0.01);
            x
        };
        let (xs, ys) = (cuts(0), cuts(1));
        let at = |x: f32, y: f32| self.o + u * x + v * y;
        let lit: Vec<Vec3> = ys.iter().flat_map(|&y| xs.iter().map(move |&x| (x, y))).map(|(x, y)| light(at(x, y), self.out) * self.tone).collect();
        let uv = |x: f32, y: f32, mid: Vec2| {
            let one = |k: usize, x: f32, mid: f32| {
                let tile = (mid / self.tile[k]).floor();
                let k = (x / self.tile[k] - tile).clamp(0., 1.);
                if tile as i32 % 2 == 0 { k } else { 1. - k }
            };
            let k = Vec2::new(one(0, x, mid.x), one(1, y, mid.y));
            Vec2::new(self.cut[0] + (self.cut[2] - self.cut[0]) * k.x, self.cut[1] + (self.cut[3] - self.cut[1]) * k.y)
        };
        for j in 0..ys.len() - 1 {
            for i in 0..xs.len() - 1 {
                let mid = Vec2::new(xs[i] + xs[i + 1], ys[j] + ys[j + 1]) * 0.5;
                if self.holes.iter().any(|h| h.contains(mid)) {
                    continue;
                }
                let q = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                s.lit(q.map(|(i, j)| at(xs[i], ys[j])), q.map(|(i, j)| uv(xs[i], ys[j], mid)), self.out, q.map(|(i, j)| lit[j * xs.len() + i]), mark::ROOM);
            }
        }
    }
}

/// Стена во всю высоту комнаты: от `a` до `b` слева направо, если смотреть на неё.
fn wall(s: &mut Shape, a: Vec2, b: Vec2, cut: Cut, tile: Vec2, holes: &[Rect]) {
    let u = (b - a).extend(0.);
    Slab { o: a.extend(CEIL), u, v: -Vec3::Z * CEIL, out: u.cross(Vec3::Z).normalize(), cut, tile, tone: Vec3::ONE, holes }.lay(s, glow);
}

/// Пол (`z` 0) или потолок комнаты.
fn deck(s: &mut Shape, r: Rect, z: f32, cut: Cut, tile: Vec2, tone: f32) {
    let out = if z > 1. { -Vec3::Z } else { Vec3::Z };
    Slab { o: Vec3::new(r.min.x, r.max.y, z), u: Vec3::X * r.width(), v: -Vec3::Y * r.height(), out, cut, tile, tone: Vec3::splat(tone), holes: &[] }.lay(s, glow);
}

/// Рисунок целиком на стене: `o` — левый верх, `u` — вправо, вниз на `tall`.
fn sign(s: &mut Shape, o: Vec3, u: Vec3, tall: f32, cut: Cut, tone: Vec3) {
    Slab { o, u, v: -Vec3::Z * tall, out: u.cross(Vec3::Z).normalize(), cut, tile: Vec2::new(u.length(), tall), tone, holes: &[] }.lay(s, glow);
}

/// Ящик из `SOLIDS` (или любая коробка): рисунки спереди (к −y), сзади, справа, слева и сверху; `plank` — рисунок не
/// во всю грань, а досками такого размера.
fn chest(s: &mut Shape, [lo, hi]: [Vec3; 2], cuts: [Cut; 5], plank: Option<Vec2>, tone: f32) {
    let from = s.len();
    let d = hi - lo;
    let (down, tone) = (-Vec3::Z * d.z, Vec3::splat(tone));
    let faces = [
        (Vec3::new(lo.x, lo.y, hi.z), Vec3::X * d.x, down, -Vec3::Y),
        (Vec3::new(hi.x, hi.y, hi.z), -Vec3::X * d.x, down, Vec3::Y),
        (Vec3::new(hi.x, lo.y, hi.z), Vec3::Y * d.y, down, Vec3::X),
        (Vec3::new(lo.x, hi.y, hi.z), -Vec3::Y * d.y, down, -Vec3::X),
        (Vec3::new(lo.x, hi.y, hi.z), Vec3::X * d.x, -Vec3::Y * d.y, Vec3::Z),
    ];
    for ((o, u, v, out), cut) in faces.into_iter().zip(cuts) {
        let tile = plank.unwrap_or(Vec2::new(u.length(), v.length()));
        Slab { o, u, v, out, cut, tile, tone, holes: &[] }.lay(s, glow);
    }
    s.outline(from, 0.32);
}

/// Доска или брус из лепного дерева между точками.
pub(super) fn beam(s: &mut Shape, lo: Vec3, hi: Vec3, color: Vec3) {
    s.bar(&Transform::from_translation((lo + hi) * 0.5), hi - lo, color, mark::SOLID, 0.2);
}

/// Кольцо: шина, вентиль.
fn hoop(s: &mut Shape, tf: &Transform, big: f32, thin: f32, color: Vec3, mark: f32) {
    let round: Vec<Vec2> = (0..=10).map(|i| Vec2::new(big, 0.) + Vec2::from_angle(i as f32 / 10. * TAU) * thin).collect();
    s.lathe(tf, &round, 24, color, mark, 0.25);
}

/// Банка с соленьями: стекло цвета того, что внутри, и крышка.
fn jar(s: &mut Shape, at: Vec3, k: f32, color: Vec3) {
    let tf = Transform::from_translation(at).with_scale(Vec3::splat(k));
    s.lathe(&tf, &[(0., 0.), (1.75, 0.), (1.9, 0.5), (1.9, 3.5), (1.3, 4.4), (1.3, 4.7)].map(Vec2::from), 14, color, mark::GLOSS, 0.2);
    s.lathe(&tf, &[(1.3, 4.6), (1.5, 4.6), (1.5, 5.4), (0., 5.5)].map(Vec2::from), 14, GOLD * 0.8, mark::GLOSS, 0.15);
}
pub(super) const PICKLES: [Vec3; 5] = [Vec3::new(0.12, 0.30, 0.05), Vec3::new(0.62, 0.10, 0.03), Vec3::new(0.70, 0.36, 0.05), Vec3::new(0.30, 0.03, 0.12), Vec3::new(0.52, 0.46, 0.20)];

/// Лампа на проводе: эмалированный колпак и горящая лампочка.
fn lamp(s: &mut Shape, at: Vec3, color: Vec3) {
    s.rod(at + Vec3::Z * 3., at.with_z(CEIL), (0.18, 0.18), 5, INK, mark::SOLID, 0.);
    let tf = Transform::from_translation(at);
    s.lathe(&tf, &[(0.5, 4.2), (1.1, 3.4), (1.3, 2.6), (4.6, 0.2), (4.7, -0.3)].map(Vec2::from).into_iter().rev().collect::<Vec<_>>(), 20, GREEN, mark::GLOSS, 0.2);
    s.lathe(&tf, &[(4.5, 0.1), (1.2, 2.4), (0., 2.6)].map(Vec2::from).into_iter().rev().collect::<Vec<_>>(), 20, color, mark::CAST, 0.);
    s.orb(at + Vec3::Z * 0.6, Vec3::splat(1.5), 8, color * 1.8, mark::CAST, 0.);
}

/// Мишень-круги на плоскости, что смотрит по `out`.
fn rings(s: &mut Shape, at: Vec3, out: Vec3, r: f32, tilt: Quat) {
    let turn = tilt * Quat::from_rotation_arc(Vec3::Z, out);
    for (k, color) in [CREAM, RED, CREAM, RED].into_iter().enumerate() {
        let tf = Transform::from_translation(at + turn * Vec3::Z * k as f32 * 0.06).with_rotation(turn);
        s.lathe(&tf, &[Vec2::new(r * (1. - k as f32 * 0.25), 0.), Vec2::ZERO], 28, color, mark::SOLID, 0.);
    }
}

/// Всё, что стоит на месте, и то же самое за зеркалом.
pub(super) fn fixed() -> [Shape; 2] {
    let mut shape = Shape::new(leaf::LEAF);
    let s = &mut shape;
    let (lo, hi) = (CELLAR.min, CELLAR.max);
    let (a, b) = (RANGE.min, RANGE.max);
    let paper = Vec2::new(90., CEIL);
    let brick = Vec2::new(44., 27.5);
    let ground = part(leaf::FLOOR, (0., 0.5), (0.36, 1.));
    let slabs = Vec2::new(90., 40.);
    // ---- подвал: обои, кирпич, бетон
    let mirror = Rect::new(MIRROR.x - PANE.x - lo.x, CEIL - PANE.y, MIRROR.x + PANE.x - lo.x, CEIL - 2.);
    let exit = Rect::new(EXIT.0 - lo.x, CEIL - EXIT.2, EXIT.1 - lo.x, CEIL + 1.);
    wall(s, Vec2::new(lo.x, hi.y), hi, leaf::WALL, paper, &[mirror, exit]);
    wall(s, lo, Vec2::new(lo.x, hi.y), leaf::BRICKS, brick, &[Rect::new(DOOR.0 - lo.y, CEIL - DOOR.2, DOOR.1 - lo.y, CEIL + 1.)]);
    // проём в паркинг
    let slot = Rect::new(PARK.max.x, DOOR.0, lo.x, DOOR.1);
    deck(s, slot, 0., ground, slabs, 1.);
    deck(s, slot, DOOR.2, ground, slabs, 0.7);
    let over = [Rect::new(-1., -1., 20., CEIL - DOOR.2)];
    wall(s, Vec2::new(PARK.max.x, DOOR.1), Vec2::new(lo.x, DOOR.1), leaf::BRICKS, brick, &over);
    wall(s, Vec2::new(lo.x, DOOR.0), Vec2::new(PARK.max.x, DOOR.0), leaf::BRICKS, brick, &over);
    let window = Rect::new(hi.y + 4., CEIL - 42., hi.y + 32., CEIL - 30.6);
    wall(s, hi, Vec2::new(hi.x, lo.y), leaf::BRICKS, brick, &[window]);
    wall(s, Vec2::new(hi.x, lo.y), lo, leaf::WALL, paper, &[Rect::new(hi.x - GATE.x, CEIL - GATE.y, hi.x + GATE.x, CEIL + 1.)]);
    deck(s, CELLAR, 0., ground, slabs, 1.05);
    deck(s, CELLAR, CEIL, ground, slabs, 0.62);
    // ---- проём и тир
    let through = Rect::new(-GATE.x, b.y, GATE.x, lo.y);
    deck(s, through, 0., ground, slabs, 1.);
    deck(s, through, GATE.y, leaf::PLANKS, Vec2::new(27.2, 13.6), 0.7);
    for side in [-1., 1.] {
        let (p, q) = (Vec2::new(side * GATE.x, lo.y), Vec2::new(side * GATE.x, b.y));
        let (p, q) = if side < 0. { (q, p) } else { (p, q) };
        wall(s, p, q, leaf::BRICKS, brick, &[Rect::new(-1., -1., 20., CEIL - GATE.y)]);
    }
    wall(s, Vec2::new(a.x, b.y), b, leaf::BRICKS, brick, &[Rect::new(-GATE.x - a.x, CEIL - GATE.y, GATE.x - a.x, CEIL + 1.)]);
    wall(s, a, Vec2::new(a.x, b.y), leaf::BRICKS, brick, &[]);
    wall(s, b, Vec2::new(b.x, a.y), leaf::BRICKS, brick, &[]);
    wall(s, Vec2::new(b.x, a.y), a, leaf::BRICKS, brick, &[]);
    deck(s, RANGE, 0., ground, slabs, 0.95);
    deck(s, RANGE, CEIL, ground, slabs, 0.55);

    // ---- лестница к тротуару во дворе
    let lit = |p: Vec3, n: Vec3| Vec3::new(1.9, 1.1, 0.45) * (0.35 + p.z / 34. + 0.25 * n.z - 0.2 * n.y.abs()) * 0.645;
    let (x0, wide) = (EXIT.0, EXIT.1 - EXIT.0);
    for k in 0..10 {
        let (y, z) = (hi.y + k as f32 * 4., k as f32 * 3.6);
        let one = |o: Vec3, v: Vec3, out: Vec3, tone: f32| Slab { o, u: Vec3::X * wide, v, out, cut: ground, tile: Vec2::new(60., 30.), tone: Vec3::splat(tone), holes: &[] };
        one(Vec3::new(x0, y + 4., z), -Vec3::Y * 4., Vec3::Z, 1.1).lay(s, lit);
        one(Vec3::new(x0, y + 4., z + 3.6), -Vec3::Z * 3.6, -Vec3::Y, 0.7).lay(s, lit);
    }
    for (o, u) in [(Vec3::new(x0, hi.y, 45.), Vec3::Y * 44.), (Vec3::new(EXIT.1, hi.y + 44., 45.), -Vec3::Y * 44.)] {
        Slab { o, u, v: -Vec3::Z * 45., out: u.cross(Vec3::Z).normalize(), cut: leaf::BRICKS, tile: brick, tone: Vec3::ONE, holes: &[] }.lay(s, lit);
    }
    for x in [x0 + 1.8, EXIT.1 - 1.8] {
        let rail = |y| Vec3::new(x, hi.y + y, 10. + y * 0.9);
        s.rod(rail(0.), rail(40.), (0.54, 0.54), 7, STEEL, mark::GLOSS, 0.);
        for y in [2., 18., 34.] {
            s.rod(rail(y), rail(y) - Vec3::Z * 12., (0.4, 0.4), 6, STEEL, mark::GLOSS, 0.);
        }
    }

    // ---- на стенах
    let y = hi.y - 0.25;
    sign(s, Vec3::new(-55., y, 39.), Vec3::X * 15., 19.5, leaf::POSTER, Vec3::ONE);
    sign(s, Vec3::new(-37., y, 32.), Vec3::X * 8., 6.4, leaf::PHOTO, Vec3::ONE);
    sign(s, Vec3::new(20., y, 28.), Vec3::X * 28., 17.6, leaf::BOARD, Vec3::splat(1.15));

    // ковёр
    Slab { o: Vec3::new(-76., -14., 0.8), u: Vec3::X * 56., v: -Vec3::Y * 36., out: Vec3::Z, cut: leaf::RUG, tile: Vec2::new(56., 36.), tone: Vec3::ONE, holes: &[] }.lay(s, glow);

    // ---- мебель: те же коробки, о которые бьются
    let whole = |c: Cut| [c; 5];
    let sofa = &SOLIDS[SHELL + 1..SHELL + 5];
    // сиденье чуть у́же: иначе спорит за одну плоскость с боками подлокотников и спинки
    let seat = [sofa[0][0] + Vec3::new(0.2, 0.2, 0.), sofa[0][1] - Vec3::X * 0.2];
    chest(s, seat, whole(leaf::LEATHER), Some(Vec2::new(16., 11.)), 1.);
    chest(s, sofa[1], whole(leaf::LEATHER), Some(Vec2::new(16., 11.)), 1.05);
    chest(s, sofa[2], whole(leaf::LEATHER), Some(Vec2::new(16., 11.)), 0.95);
    chest(s, sofa[3], whole(leaf::LEATHER), Some(Vec2::new(16., 11.)), 0.95);
    // Корпус без передней стенки. Дверца на петле — в moving.
    let [from, to] = SOLIDS[SHELL + 5];
    chest(s, [from.with_y(7.), to], whole(leaf::ENAMEL), None, 0.68);
    for x in [from.x, to.x - 0.85] {
        chest(s, [Vec3::new(x, 0., 0.), Vec3::new(x + 0.85, 7., to.z)], whole(leaf::ENAMEL), None, 1.05);
    }
    for z in [0., 4.7, 9.7, 15.3, 22.8] {
        let h = if z == 22.8 { 1.2 } else { 0.34 };
        s.bar(&Transform::from_xyz(2., 3.6, z + h*0.5), Vec3::new(13.9, 7.2, h), Vec3::new(0.67, 0.8, 0.87), mark::GLOSS, 0.05);
    }
    for z in [7.25, 12.3, 17.95] {
        for x in [-2., 2., 6.] {
            if z != 12.3 || x != -2. {
                crate::emote::props::can(s, Transform::from_xyz(x, 2., z), -1.);
            }
        }
    }
    chest(s, SOLIDS[SHELL + 6], [leaf::RUST, leaf::RUST, leaf::GATE, leaf::GATE, leaf::RUST], None, 1.);
    for (k, b) in SOLIDS[SHELL + 7..SHELL + 11].iter().enumerate() {
        chest(s, *b, if k % 2 == 0 { whole(leaf::CRATE) } else { whole(leaf::CRATE_UP) }, None, 1.1);
        // на крайних — ещё по ящику поменьше
        if k % 3 == 0 {
            let at = Vec3::new((b[0].x + b[1].x) * 0.5, (b[0].y + b[1].y) * 0.5, 9.);
            chest(s, [at - Vec3::new(3., 3., 0.), at + Vec3::new(3., 3., 6.)], whole(leaf::CRATE_UP), None, 1.1);
        }
    }
    chest(s, SOLIDS[SHELL + 11], whole(leaf::CRATE), None, 1.1);
    let plank = Some(Vec2::new(27.2, 13.6));
    chest(s, SOLIDS[SHELL + 13], whole(leaf::PLANKS), plank, 1.05);
    for b in &SOLIDS[SHELL + 14..SHELL + 17] {
        chest(s, *b, whole(leaf::PLANKS), plank, 0.9);
    }
    chest(s, SOLIDS[SHELL + 17], whole(leaf::PLANKS), plank, 1.);
    // щит с оружием
    let board = [Vec3::new(a.x, RACK.0, 6.), Vec3::new(a.x + 0.9, RACK.1, 29.)];
    chest(s, board, whole(leaf::PLANKS), plank, 0.8);

    // ---- лепное: печём той же лампой
    let clay = s.len();
    frames(s);
    things(s);
    s.bake(clay, |p, n| glow(p, n) / 0.645);
    for (at, color, _) in LAMPS {
        lamp(s, at, color);
    }
    s.orb(SIGN, Vec3::new(1.5, 1.5, 1.9), 8, Vec3::new(1.5, 0.07, 0.03), mark::CAST, 0.25);
    // лампочки гримёрки вокруг зеркала
    for k in 0..5 {
        for side in [-1., 1.] {
            s.orb(Vec3::new(MIRROR.x + side * 7.8, hi.y - 1.4, 4. + k as f32 * 4.5), Vec3::splat(0.75), 6, Vec3::new(1.9, 1.35, 0.7), mark::CAST, 0.2);
        }
    }
    laundry(s);
    // место лестницы свободно; из стены с зеркалом ничего не берём, а пол под ней нужен
    let tone = Vec3::new(0.80, 0.92, 0.92);
    let mut glass = s.glass(hi.y, tone, |p| p.y > lo.y - 0.5 && (p.y < hi.y - 0.05 || p.z <= 0.) && p.x <= EXIT.0 - 4.);
    // за дырой стоит двор, поэтому отражение закрыто со всех сторон. У лестницы — кирпич, как на той стене, что за ней
    let (near, back) = (BEHIND.min.y, BEHIND.max.y);
    let side = Slab { o: Vec3::new(BEHIND.max.x, back, CEIL), u: -Vec3::Y * (back - near), v: -Vec3::Z * CEIL, out: -Vec3::X, cut: leaf::BRICKS, tile: brick, tone, holes: &[] };
    side.lay(&mut glass, |p, n| glow(p.with_y(2. * hi.y - p.y), n));
    // паркинга и тира в отражении нет: проёмы там тёмные
    let mut dark = |v: [Vec3; 4], out| glass.skin(v, [WHITE; 4], out, Vec3::splat(0.012), mark::ROOM);
    dark([(DOOR.1, DOOR.2), (DOOR.0, DOOR.2), (DOOR.0, 0.), (DOOR.1, 0.)].map(|(y, z)| Vec3::new(PARK.max.x + 1., 2. * hi.y - y, z)), Vec3::X);
    dark([(-GATE.x, GATE.y), (GATE.x, GATE.y), (GATE.x, 0.), (-GATE.x, 0.)].map(|(x, z)| Vec3::new(x, back + 0.3, z)), -Vec3::Y);
    [shape, glass]
}

/// Где стоит отражение подвала: по ту сторону стены с зеркалом, до лестницы. Больше там ничего быть не должно — видно в зеркале.
pub(super) const BEHIND: Rect = Rect { min: Vec2::new(CELLAR.min.x, CELLAR.max.y), max: Vec2::new(55., 2. * CELLAR.max.y - CELLAR.min.y) };

#[cfg(test)]
#[test]
fn only_the_room_is_behind_the_mirror() {
    use bevy::mesh::VertexAttributeValues::Float32x3;
    let triangles = |s: Shape| {
        let mesh = s.mesh();
        let Some(Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        let of: Vec<_> = mesh.indices().unwrap().iter().collect();
        of.chunks(3).map(|t| t.iter().map(|&i| Vec3::from(at[i])).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)))).collect::<Vec<_>>()
    };
    // отражена вся комната, от зеркала до стены с тиром
    let [_, glass] = fixed();
    let glass = triangles(glass);
    let far = glass.iter().map(|t| t.1.y).fold(f32::MIN, f32::max);
    let near = glass.iter().map(|t| t.0.y).fold(f32::MAX, f32::min);
    assert!((near - BEHIND.min.y).abs() < 1. && (far - BEHIND.max.y).abs() < 1., "{near} {far}");
    // и двор в неё не залез
    let (lo, hi) = (BEHIND.min.extend(0.), BEHIND.max.extend(CEIL));
    let inside = triangles(super::street::fixed()).into_iter().filter(|t| (0..3).all(|k| t.0[k] < hi[k] && t.1[k] > lo[k])).count();
    assert_eq!(inside, 0);
}

/// Рамы, балки, полки, трубы.
fn frames(s: &mut Shape) {
    let y = CELLAR.max.y;
    // рама: от и до по x и z, толщина
    let mut frame = |x: (f32, f32), z: (f32, f32), y: f32, deep: f32, w: f32, color: Vec3| {
        let (n, f) = (y - deep.max(0.), y - deep.min(0.));
        beam(s, Vec3::new(x.0 - w, n, z.0 - w), Vec3::new(x.0, f, z.1 + w), color);
        beam(s, Vec3::new(x.1, n, z.0 - w), Vec3::new(x.1 + w, f, z.1 + w), color);
        beam(s, Vec3::new(x.0, n, z.1), Vec3::new(x.1, f, z.1 + w), color);
        if z.0 > 0.5 {
            beam(s, Vec3::new(x.0, n, z.0 - w), Vec3::new(x.1, f, z.0), color);
        }
    };
    frame((MIRROR.x - PANE.x, MIRROR.x + PANE.x), (2., PANE.y), y, 1.3, 1.9, WOOD * 1.1);
    frame((20., 48.), (10.4, 28.), y, 0.9, 1., WOOD);
    frame((-55., -40.), (19.5, 39.), y, 0.7, 0.6, DARK);
    frame((EXIT.0, EXIT.1), (0., EXIT.2), y, 1.4, 2., COPPER * 0.6);
    frame((-GATE.x, GATE.x), (0., GATE.y), CELLAR.min.y, -1.4, 2., WOOD * 0.9);
    frame((-GATE.x, GATE.x), (0., GATE.y), RANGE.max.y, 1.4, 2., WOOD * 0.9);
    // проём в паркинг и синий знак «P», подвешенный к трубе
    let x = CELLAR.min.x;
    for (y, z) in [((DOOR.0 - 2., DOOR.0), (0., DOOR.2 + 2.)), ((DOOR.1, DOOR.1 + 2.), (0., DOOR.2 + 2.)), ((DOOR.0, DOOR.1), (DOOR.2, DOOR.2 + 2.))] {
        beam(s, Vec3::new(x, y.0, z.0), Vec3::new(x + 1.2, y.1, z.1), STEEL * 0.5);
    }
    let sign = Vec3::new(x + 5.4, (DOOR.0 + DOOR.1) * 0.5, 34.5);
    beam(s, sign - Vec3::new(0.4, 6.4, 6.4), sign + Vec3::new(0.3, 6.4, 6.4), CREAM * 0.9);
    // щит и буква начинаются внутри таблички: сзади, из проёма, видна только она
    let mut plate = |lo: (f32, f32), hi: (f32, f32), deep: f32, color: Vec3| beam(s, sign + Vec3::new(0., lo.0, lo.1), sign + Vec3::new(deep, hi.0, hi.1), color);
    plate((-5.8, -5.8), (5.8, 5.8), 0.45, Vec3::new(0.02, 0.10, 0.42));
    plate((-2.9, -4.2), (-1.3, 4.2), 0.7, CREAM);
    plate((-1.3, 2.7), (0.7, 4.2), 0.7, CREAM);
    plate((-1.3, -1.2), (0.7, 0.3), 0.7, CREAM);
    let half: Vec<Vec3> = (0..=8).map(|k| Vec2::from_angle(-FRAC_PI_2 + PI * k as f32 / 8.)).map(|a| sign + Vec3::new(0.4, 0.6 + a.x * 1.95, 1.5 + a.y * 1.95)).collect();
    for w in half.windows(2) {
        // внахлёст: дуга без щелей
        s.rod(w[0] + (w[0] - w[1]) * 0.35, w[1] + (w[1] - w[0]) * 0.35, (0.78, 0.78), 6, CREAM, mark::SOLID, 0.);
    }
    // балки под потолком
    for y in [-6., -46., -92.] {
        beam(s, Vec3::new(CELLAR.min.x, y - 1.6, CEIL - 3.4), Vec3::new(CELLAR.max.x, y + 1.6, CEIL), WOOD * 0.7);
    }
    for y in [-130., -180., -230., -280.] {
        beam(s, Vec3::new(RANGE.min.x, y - 1.6, CEIL - 3.4), Vec3::new(RANGE.max.x, y + 1.6, CEIL), WOOD * 0.7);
    }
    // окно
    let x = CELLAR.max.x;
    for (lo, hi) in [((-33., 29.6), (-3., 30.8)), ((-33., 41.8), (-3., 43.)), ((-33., 30.), (-31.8, 42.6)), ((-4.2, 30.), (-3., 42.6)), ((-18.5, 30.), (-17.7, 42.6))] {
        beam(s, Vec3::new(x - 1., lo.0, lo.1), Vec3::new(x, hi.0, hi.1), DARK * 1.6);
    }
    // Толщина стены за рамой, подоконник выходит на улицу.
    beam(s, Vec3::new(x - 2., -34., 29.4), Vec3::new(x + 7., -2., 30.7), STEEL);
    for y in [-33., -4.] {
        beam(s, Vec3::new(x, y, 30.), Vec3::new(x + 6., y + 1., 42.), DARK * 2.);
    }
    // ворота мелом на кирпиче
    for (x, k) in [(CELLAR.min.x, 1.), (CELLAR.max.x, -1.)] {
        for (a, b) in [((GOAL.0, 0.), (GOAL.0 + 1., GOAL.2)), ((GOAL.1 - 1., 0.), (GOAL.1, GOAL.2)), ((GOAL.0, GOAL.2 - 1.), (GOAL.1, GOAL.2))] {
            let v = [(a.0, b.1), (b.0, b.1), (b.0, a.1), (a.0, a.1)].map(|(y, z)| Vec3::new(x + k * 0.2, y, z));
            s.skin(v, [WHITE; 4], Vec3::X * k, CREAM * 0.9, mark::SOLID);
        }
    }
    // трубы: стояки, вдоль стены под потолком и по тиру
    for (k, x) in [-85., -80.5, -75.5].into_iter().enumerate() {
        s.rod(Vec3::new(x, 6., 0.), Vec3::new(x, 6., CEIL), ([1.7, 1.3, 1.5][k], [1.7, 1.3, 1.5][k]), 12, [STEEL, COPPER, COPPER][k], mark::GLOSS, 0.25);
        for z in [5., 24., 38.] {
            hoop(s, &Transform::from_xyz(x, 6., z), [1.7, 1.3, 1.5][k], 0.5, STEEL * 0.7, mark::GLOSS);
        }
    }
    s.rod(Vec3::new(-75.5, 6., 15.), Vec3::new(-75.5, 2.4, 15.), (0.7, 0.7), 8, STEEL, mark::GLOSS, 0.2);
    s.rod(Vec3::new(CELLAR.min.x, 7.4, 40.), Vec3::new(EXIT.0 - 6., 7.4, 40.), (1.2, 1.2), 10, COPPER * 0.9, mark::GLOSS, 0.25);
    s.rod(Vec3::new(CELLAR.min.x + 3., 8., 36.), Vec3::new(CELLAR.min.x + 3., CELLAR.min.y, 36.), (1.5, 1.5), 10, STEEL * 0.8, mark::GLOSS, 0.25);
    s.rod(Vec3::new(RANGE.max.x - 3., RANGE.max.y, 38.), Vec3::new(RANGE.max.x - 3., RANGE.min.y, 38.), (1.4, 1.4), 10, COPPER * 0.8, mark::GLOSS, 0.25);
    // стеллаж с соленьями
    let [lo, hi] = SOLIDS[SHELL + 12];
    for x in [lo.x, (lo.x + hi.x) * 0.5 - 0.6, hi.x - 1.2] {
        beam(s, Vec3::new(x, lo.y, 0.), Vec3::new(x + 1.2, hi.y, hi.z), WOOD * 0.8);
    }
    for z in [2., 11.5, 21., hi.z - 1.2] {
        // доски между стойками, а не вровень с ними
        beam(s, Vec3::new(lo.x + 0.1, lo.y, z), Vec3::new(hi.x - 0.1, hi.y - 0.1, z + 1.2), WOOD);
    }
    beam(s, Vec3::new(lo.x, lo.y, 0.), Vec3::new(hi.x, lo.y + 0.5, hi.z), WOOD * 0.45);
}

/// Банки, шина, магнитофон, мешки, подушки, мишень над проёмом.
fn things(s: &mut Shape) {
    let [lo, hi] = SOLIDS[SHELL + 12];
    for (row, z) in [3.2, 12.7, 22.2].into_iter().enumerate() {
        for k in 0..8 {
            // пустые места и разный рост: полку собирали не по линейке
            let r = ((row * 8 + k) as f32 * 7.31).sin();
            if r > 0.72 {
                continue;
            }
            jar(s, Vec3::new(lo.x + 3.8 + k as f32 * 4.9 + r * 0.5, hi.y - 3.6 + r, z), 1.05 + r * 0.2, PICKLES[(row * 3 + k) % 5]);
        }
    }
    // шина-батут: покрышка и натянутый матрас
    let at = TYRE.0.extend(0.);
    hoop(s, &Transform::from_translation(at + Vec3::Z * 2.7), TYRE.1 - 2., 2.7, DARK, mark::SOLID);
    s.lathe(&Transform::from_translation(at), &[(TYRE.1 - 2.6, 4.2), (TYRE.1 - 4., 4.9), (0., 4.6)].map(Vec2::from), 24, palette_blue(), mark::SOLID, 0.);
    for (r, color) in [(6.6, CREAM), (4.4, RED), (2.2, CREAM)] {
        s.lathe(&Transform::from_translation(at + Vec3::Z * (4.95 - r * 0.02)), &[Vec2::new(r, 0.), Vec2::new(0., 0.05)], 24, color, mark::SOLID, 0.);
    }
    // подушки на диване
    for (x, color, turn) in [(SOFA.x + 9., Vec3::new(0.62, 0.36, 0.05), 0.3), (SOFA.y - 9.5, palette_blue(), -0.4)] {
        let tf = Transform::from_xyz(x, 2., 10.2).with_rotation(Quat::from_euler(EulerRot::ZXY, turn, -0.35, 0.)).with_scale(Vec3::new(4.4, 1.7, 4.));
        s.lathe(&tf, &(0..=8).map(|j| j as f32 / 8. * PI).map(|a| Vec2::new(a.sin().powf(0.6), -a.cos())).collect::<Vec<_>>(), 16, color, mark::SOLID, 0.08);
    }
    // мешки с песком у дальней стены тира и у прилавка
    for (row, z) in [1.9, 5.3, 8.7, 11.6].into_iter().enumerate() {
        for k in 0..11 {
            let x = RANGE.min.x + 6. + k as f32 * 11.4 + (row % 2) as f32 * 5.;
            if x < RANGE.max.x - 3. {
                let y = RANGE.min.y + if row < 2 { 5.5 } else { 3. };
                s.orb(Vec3::new(x, y, z), Vec3::new(6.2, 3.8, 2.2), 7, Vec3::new(0.30, 0.22, 0.12) * (0.85 + 0.3 * ((k * 7 + row * 3) % 5) as f32 / 5.), mark::SOLID, 0.25);
            }
        }
    }
    // мишень над проёмом: там стреляют
    rings(s, Vec3::new(0., CELLAR.min.y + 0.5, 37.2), Vec3::Y, 4.6, Quat::IDENTITY);
    // рельс бегучей мишени
    s.rod(Vec3::new(-54., -311., 1.5), Vec3::new(54., -311., 1.5), (0.5, 0.5), 6, STEEL * 0.8, mark::GLOSS, 0.2);
    // гильзы и кружка на прилавке
    for k in 0..9 {
        let r = Vec2::from_angle(k as f32 * 2.4) * (1. + k as f32 * 0.5);
        let at = Vec3::new(20. + r.x, -173. + r.y * 0.5, COUNTER.3 + 0.25);
        s.rod(at, at + Vec2::from_angle(k as f32).extend(0.) * 1.3, (0.25, 0.25), 6, GOLD * 0.7, mark::GLOSS, 0.);
    }
    s.lathe(&Transform::from_xyz(-20., -174., COUNTER.3), &[(0., 0.), (1.5, 0.), (1.6, 3.2), (1.3, 3.2), (1.25, 0.6), (0., 0.6)].map(Vec2::from), 14, GREEN * 1.6, mark::GLOSS, 0.2);
}

fn palette_blue() -> Vec3 {
    Vec3::new(0.06, 0.24, 0.34)
}

/// Бельё на верёвке наискосок через подвал.
fn laundry(s: &mut Shape) {
    let (a, b) = (Vec3::new(CELLAR.min.x, -28., 41.), Vec3::new(-24., CELLAR.min.y, 41.));
    let at = |k: f32| a.lerp(b, k) - Vec3::Z * 3.2 * (1. - (2. * k - 1.).powi(2));
    let from = s.len();
    for i in 0..12 {
        s.rod(at(i as f32 / 12.), at((i + 1) as f32 / 12.), (0.16, 0.16), 4, CREAM * 0.7, mark::SOLID, 0.);
    }
    s.bake(from, |p, n| glow(p, n) / 0.645);
    let along = (b - a).with_z(0.).normalize();
    for (k, cut, w) in [(0.16, leaf::TANK, 8.6), (0.32, leaf::SOCK_A, 3.8), (0.39, leaf::SOCK_B, 3.8), (0.54, leaf::TOWEL, 11.5), (0.72, leaf::PANTS, 10.5)] {
        let tall = w * (cut[3] - cut[1]) / (cut[2] - cut[0]);
        sign(s, at(k) - along * w * 0.5 + Vec3::Z * 1.1, along * w, tall, cut, Vec3::splat(1.05));
    }
}

// ---------------------------------------------------------------- что движется

/// Что на экране движется само: к состоянию подвала тянется плавно.
#[derive(Default)]
pub(super) struct Motion {
    /// Насколько погас свет; поворот вентиля; насколько лежит каждая мишень.
    pub dark: f32,
    wheel: f32,
    flap: [f32; TARGETS],
    /// Как повёрнут мяч и где был.
    roll: Quat,
    was: Vec3,
    /// Следы пуль: место, наружу, возраст.
    pub holes: Vec<(Vec3, Vec3, f32)>,
}

impl Motion {
    pub fn step(&mut self, sim: &LobbySim, at: Vec3, dt: f32) {
        let ease = |rate: f32| 1. - (-rate * dt).exp();
        let on = sim.dark as u8 as f32;
        self.dark = (self.dark + (on - self.dark).signum() * dt * 4.).clamp(on.min(self.dark), on.max(self.dark));
        self.wheel += (on * 4.4 - self.wheel) * ease(9.);
        for (f, d) in self.flap.iter_mut().zip(sim.down) {
            // падает сразу, встаёт не спеша
            *f += ((d > 0.) as u8 as f32 - *f) * ease(if d > 0. { 16. } else { 7. });
        }
        let went = at - self.was;
        self.was = at;
        if went.length() < 20. && went.length() > 1e-3 {
            self.roll = (Quat::from_scaled_axis(Vec3::Z.cross(went) / BALL_R) * self.roll).normalize();
        }
        self.holes.iter_mut().for_each(|h| h.2 += dt);
        self.holes.retain(|h| h.2 < 20.);
        let extra = self.holes.len().saturating_sub(60);
        self.holes.drain(..extra);
    }
}

pub(super) fn moving(s: &mut Shape, sim: &LobbySim, m: &Motion, clock: f32, t: f32) {
    use crate::emote::{GRAB, props};
    let fetch = sim.fetching();
    let t_door = fetch.map_or(0., |p| p.t);
    let door = props::door(t_door);
    let first = s.len();
    s.solid(Vec3::new(-7., -0.05, 0.), Vec3::new(14., 1.1, 24.), 0.,
        [leaf::FRIDGE, leaf::ENAMEL, leaf::ENAMEL, leaf::ENAMEL], Some(leaf::ENAMEL), 0.94);
    s.bar(&Transform::from_translation(props::HANDLE), Vec3::new(0.65, 1.5, 5.), STEEL, mark::GLOSS, 0.12);
    s.place(first, &door);
    if t_door < GRAB && t_door > 0. {
        props::can(s, Transform::from_translation(props::SHELF), -1.);
    }
    // вентиль
    let turn = Quat::from_rotation_x(FRAC_PI_2) * Quat::from_rotation_z(m.wheel);
    let hub = Vec3::new(-75.5, 1.6, 15.);
    hoop(s, &Transform::from_translation(hub).with_rotation(turn), 3.6, 0.55, RED, mark::GLOSS);
    for k in 0..4 {
        let to = turn * Vec2::from_angle(k as f32 * FRAC_PI_2).extend(0.) * 3.4;
        s.rod(hub, hub + to, (0.4, 0.4), 6, RED, mark::GLOSS, 0.15);
    }
    s.orb(hub - Vec3::Y * 0.3, Vec3::splat(0.95), 6, STEEL, mark::GLOSS, 0.2);
    // мяч
    ball(s, m.was, m.roll);
    // магнитофон: приседает в такт, колонки бьют
    let beat = (1. - (t * 2.) % 1.).powi(3);
    let (at, k) = (Vec3::new(33., -105., 9.), 1. - beat * 0.05);
    let from = s.len();
    let faces = [Vec4::new(-6., 1.6, 6., 1.6), Vec4::new(6., -1.6, -6., -1.6), Vec4::new(6., 1.6, 6., -1.6), Vec4::new(-6., -1.6, -6., 1.6)];
    let lit = glow(at + Vec3::new(0., 3., 3.), Vec3::Y) * 1.3;
    for (i, f) in faces.into_iter().enumerate() {
        let (p, q) = (Vec3::new(f.x, f.y, 0.), Vec3::new(f.z, f.w, 0.));
        let c = if i == 0 { leaf::BOOMBOX } else { part(leaf::BOOMBOX, (0.02, 0.05), (0.02, 0.95)) };
        // к комнате магнитофон стоит лицом: левый край рисунка — справа по x
        let (l, r) = if i == 0 { (q, p) } else { (p, q) };
        s.skin([l + Vec3::Z * 6.6, r + Vec3::Z * 6.6, r, l], [Vec2::new(c[0], c[1]), Vec2::new(c[2], c[1]), Vec2::new(c[2], c[3]), Vec2::new(c[0], c[3])], (p + q) * Vec3::new((i > 1) as u8 as f32, (i < 2) as u8 as f32, 0.), lit, mark::ROOM);
    }
    s.skin([(-6., -1.6), (6., -1.6), (6., 1.6), (-6., 1.6)].map(|(x, y)| Vec3::new(x, y, 6.6)), [Vec2::new(leaf::BOOMBOX[0] + 8., leaf::BOOMBOX[1] + 60.); 4], Vec3::Z, lit, mark::ROOM);
    s.outline(from, 0.3);
    s.stretch(from, Vec3::new(1. / k.sqrt(), 1., k));
    s.turn(from, at, 0.);
    s.rod(at + Vec3::new(-4., 0., 6.4 * k), at + Vec3::new(-4., 0., 8.6 * k), (0.3, 0.3), 6, STEEL, mark::GLOSS, 0.15);
    s.rod(at + Vec3::new(4., 0., 6.4 * k), at + Vec3::new(4., 0., 8.6 * k), (0.3, 0.3), 6, STEEL, mark::GLOSS, 0.15);
    s.rod(at + Vec3::new(-4.2, 0., 8.6 * k), at + Vec3::new(4.2, 0., 8.6 * k), (0.4, 0.4), 6, DARK, mark::GLOSS, 0.15);
    // мишени
    for (k, &flap) in m.flap.iter().enumerate() {
        let [lo, hi] = target(k, clock);
        let foot = Vec3::new((lo.x + hi.x) * 0.5, (lo.y + hi.y) * 0.5, lo.z);
        if k < JARS {
            // разбитой нет, новая вырастает
            if flap < 0.9 {
                jar(s, foot, 1. - flap, PICKLES[k]);
            }
            continue;
        }
        let from = s.len();
        let body: Vec<Vec2> = [(0., 0.), (4., 0.), (4.4, 1.), (4.4, 7.), (3.6, 8.6), (1.6, 9.4), (0., 9.6)].map(Vec2::from).into();
        let flat = Transform::from_scale(Vec3::new(1., 0.16, 1.));
        s.lathe(&flat, &body, 16, CREAM * 0.9, mark::SOLID, 0.3);
        s.orb(Vec3::Z * 12., Vec3::new(2.7, 0.7, 2.9), 8, CREAM * 0.9, mark::SOLID, 0.3);
        rings(s, Vec3::new(0., 0.75, 5.), Vec3::Y, 2.9, Quat::IDENTITY);
        rings(s, Vec3::new(0., 0.68, 12.), Vec3::Y, 1.4, Quat::IDENTITY);
        // сбитая падает от стрелка, качнувшись
        s.place(from, &Transform::from_translation(foot).with_rotation(Quat::from_rotation_x(flap * 1.5)));
        beam(s, foot - Vec3::new(3., 1.2, foot.z.min(2.)), foot + Vec3::new(3., 1.2, 0.2), DARK * 2.);
    }
    // над дверью и над выездом: лампочка за каждого — горит, когда он отметился; под ней стрелка, пока я сам не отметился
    let n = sim.players.len() as f32;
    let blink = if sim.all_ready() { 0.75 + 0.25 * (t * 12.).sin() } else { 1. };
    let green = Vec3::new(0.35, 2.2, 0.4) * blink;
    let door = Vec3::new((EXIT.0 + EXIT.1) * 0.5, CELLAR.max.y - 1.8, EXIT.2 + 4.6);
    let gate = Vec3::new(PARK.min.x + 2.4, (RAMP.0 + RAMP.1) * 0.5, RAMP.2 + 3.6);
    for (mid, along, size, wide) in [(door, Vec3::X, 1.35, 22.), (gate, Vec3::Y, 2., 60.)] {
        let step = (wide / n.max(1.)).min(size * 3.4);
        for (i, p) in sim.players.iter().enumerate() {
            let at = mid + along * (i as f32 - (n - 1.) * 0.5) * step;
            let (color, m) = if p.ready { (green, mark::CAST) } else { (rgb(palette::player_color(i)) * 0.35, mark::GLOSS) };
            s.orb(at, Vec3::splat(size), 8, color, m, 0.3);
        }
    }
    // огонёк на тумбе шлагбаума зеленеет, когда готовы все
    s.orb(Vec3::new(ARM.0, RAMP.1 + 7., 23.6), Vec3::splat(1.7), 8, if sim.all_ready() { green } else { Vec3::new(1.9, 0.09, 0.04) }, mark::CAST, 0.25);
    for &(at, out, age) in &m.holes {
        let tf = Transform::from_translation(at + out * 0.18).with_rotation(Quat::from_rotation_arc(Vec3::Z, out));
        let r = 0.5 * ((20. - age) * 0.5).min(1.);
        s.lathe(&tf, &[Vec2::new(r * 1.7, 0.), Vec2::ZERO], 7, CREAM * 0.35, mark::SOLID, 0.);
        s.lathe(&tf, &[Vec2::new(r, 0.06), Vec2::new(0., 0.06)], 7, INK, mark::SOLID, 0.);
    }
}

/// Стрелка над дверью и над шлагбаумом: туда.
pub(super) fn way_out(s: &mut Shape, t: f32) {
    pin(s, Vec3::new(ARM.0 + 9., (RAMP.0 + RAMP.1) * 0.5, 27.), 1.4, GOLD * 3., t);
    pin(s, Vec3::new((EXIT.0 + EXIT.1) * 0.5, CELLAR.max.y - 5., EXIT.2 + 7.5 - 12.), 1., GOLD, t);
}
