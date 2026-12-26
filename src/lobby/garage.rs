//! Подземный паркинг в объёме: бетон под крашеными стенами, столбы, разметка, редкие лампы и шлагбаум на выезде.
//! Свет запечён в вершины один раз, как в подвале, только клетка крупнее: тут далеко видно и мало мелочей.
use bevy::prelude::*;

use super::{
    leaf,
    plan::*,
    room::{Slab, WHITE, beam},
};
use crate::{
    minigames::{
        balkon::{pierce, view::part},
        yard::{CREAM, INK, STEEL},
    },
    space::{Light, Shape, mark},
};

/// Лампы над проездами. Мало и тускло: между ними темно, и фары видно.
const LAMPS: [Vec2; 8] = [
    Vec2::new(-160., -10.),
    Vec2::new(-448., -10.),
    Vec2::new(-740., -60.),
    Vec2::new(-740., -326.),
    Vec2::new(-448., -326.),
    Vec2::new(-160., -326.),
    Vec2::new(-160., -168.),
    Vec2::new(-300., -168.),
];
const HANG: f32 = 41.;
const COLOR: Vec3 = Vec3::new(1.15, 0.80, 0.44);
const REACH: f32 = 215.;
const CELL: f32 = 11.;
const OIL: Vec3 = Vec3::new(0.10, 0.25, 0.21);
const LIME: Vec3 = Vec3::new(0.50, 0.49, 0.44);
const STRIPE: Vec3 = Vec3::new(0.80, 0.50, 0.04);
/// Лист пола зеленоват, а тут — серый бетон.
const GREY: Vec3 = Vec3::new(1.5, 0.95, 1.02);
const RED: Vec3 = Vec3::new(0.66, 0.05, 0.03);

/// Сколько света приходит в точку `p`, что смотрит по `n`.
fn gloom(p: Vec3, n: Vec3) -> Vec3 {
    let ao = [9., 26.].iter().fold(1., |k, &far| {
        let q = p + n * far;
        let gap = PARKING.iter().map(|[lo, hi]| q.distance(q.clamp(*lo, *hi))).fold(if n.z > 0.5 { far } else { q.z }, f32::min);
        k * (1. - 0.45 * (1. - gap / far).clamp(0., 1.))
    });
    let mut c = Vec3::new(0.085, 0.10, 0.13) * (0.8 + 0.2 * n.z) * ao;
    let from = p + n * 0.6;
    let open = |to: Vec3| {
        let (d, far) = ((to - from).normalize(), to.distance(from));
        !PARKING[HULL..].iter().any(|[lo, hi]| pierce(from, d, *lo, *hi, far).is_some())
    };
    for at in LAMPS {
        let to = at.extend(HANG) - p;
        let (far, cos) = (to.length(), n.dot(to.normalize_or_zero()));
        if far > REACH || cos <= 0. {
            continue;
        }
        let fade = (1. - (far / REACH).powi(2)).powi(2) / (1. + (far / 62.).powi(2));
        // лампа длинная: край тени мягкий
        let seen = [-9., -3., 3., 9.].iter().filter(|x| open((at + Vec2::X * **x).extend(HANG))).count() as f32 / 4.;
        c += COLOR * (0.25 + 0.75 * cos) * fade * seen * ao.sqrt();
    }
    // тёплый свет из подвала и холодный с улицы
    let mid = |d: (f32, f32, f32)| (d.0 + d.1) * 0.5;
    for (at, color, size) in [(Vec3::new(PARK.max.x, mid(DOOR), 14.), Vec3::new(1.2, 0.72, 0.3), 44.), (Vec3::new(PARK.min.x, mid(RAMP), 16.), Vec3::new(0.34, 0.42, 0.62), 80.)] {
        let to = at - p;
        c += color * (0.35 + 0.65 * n.dot(to.normalize_or_zero()).max(0.)) * (-(to.length() / size).powi(2)).exp() * ao;
    }
    c * 0.56
}

/// Свет для машин и чушпанов на паркинге; фары — отдельно, в `beam`.
pub(super) fn light() -> Light {
    let mut l = Light::new(LAMPS.map(|p| p.extend(105.)), Vec2::new(1100., 2600.));
    l.veil.w = 1.;
    l
}

/// Крашеная плоскость: цвет вместо рисунка.
fn coat(s: &mut Shape, o: Vec3, u: Vec3, v: Vec3, out: Vec3, color: Vec3) {
    let from = s.len();
    Slab { o, u, v, out, cut: leaf::WHITE, tile: Vec2::splat(20.), tone: color, holes: &[] }.lay_by(CELL, s, gloom);
    s.enamel(from, color);
}

/// Разметка: полоса на полу от `a` до `b`.
fn line(s: &mut Shape, a: Vec2, b: Vec2, w: f32) {
    let side = (b - a).perp().normalize() * w * 0.5;
    coat(s, (a + side).extend(0.22), (b - a).extend(0.), (-side * 2.).extend(0.), Vec3::Z, CREAM * 0.85);
}

/// Стена паркинга от `a` до `b` слева направо, если смотреть на неё: понизу масляная краска, выше побелка. `gap` — проём: от, до, высота.
fn wall(s: &mut Shape, a: Vec2, b: Vec2, gap: Option<(f32, f32, f32)>) {
    let u = (b - a).extend(0.);
    let out = u.cross(Vec3::Z).normalize();
    for (top, low, color) in [(CEIL, 17.5, LIME), (17.5, 16.3, STRIPE * 0.5), (16.3, 0., OIL)] {
        let hole = gap.map(|(from, to, tall)| Rect::new(from, top - tall, to, top - low + 1.)).filter(|h| h.max.y > h.min.y);
        let holes = hole.as_slice();
        let cut = part(leaf::FLOOR, (0.3, 0.6), (0.5, 1.));
        // побелка — по бетону: видно пятна; краска глянцевая и ровная
        let (cut, tile) = if low > 17. { (cut, Vec2::new(135., 60.)) } else { (leaf::WHITE, Vec2::splat(20.)) };
        let tone = if low > 17. { color * GREY * 1.9 } else { color };
        let from = s.len();
        Slab { o: a.extend(top), u, v: -Vec3::Z * (top - low), out, cut, tile, tone, holes }.lay_by(CELL, s, gloom);
        if low < 17. {
            s.enamel(from, color);
        }
    }
}

pub(super) fn fixed() -> Shape {
    let mut shape = Shape::new(leaf::LEAF);
    let s = &mut shape;
    let (lo, hi) = (PARK.min, PARK.max);
    let floor = part(leaf::FLOOR, (0.3, 0.6), (0.5, 1.));
    for (z, out, tone) in [(0., Vec3::Z, 0.95), (CEIL, -Vec3::Z, 0.6)] {
        Slab { o: Vec3::new(lo.x, hi.y, z), u: Vec3::X * PARK.width(), v: -Vec3::Y * PARK.height(), out, cut: floor, tile: Vec2::new(117.4, 52.7), tone: GREY * tone, holes: &[] }.lay_by(CELL, s, gloom);
    }
    wall(s, Vec2::new(lo.x, hi.y), hi, None);
    wall(s, Vec2::new(hi.x, lo.y), lo, None);
    wall(s, hi, Vec2::new(hi.x, lo.y), Some((hi.y - DOOR.1, hi.y - DOOR.0, DOOR.2)));
    wall(s, lo, Vec2::new(lo.x, hi.y), Some((RAMP.0 - lo.y, RAMP.1 - lo.y, RAMP.2)));

    // ---- столбы: понизу полосы, чтобы не боднуть
    for p in pillars() {
        for (k, turn) in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y].into_iter().enumerate() {
            let left = p + turn * PILLAR - turn.perp() * PILLAR;
            let u = (turn.perp() * PILLAR * 2.).extend(0.);
            for (j, (top, low)) in [(CEIL, 20.), (20., 16.), (16., 12.), (12., 8.), (8., 4.), (4., 0.)].into_iter().enumerate() {
                let color = if j == 0 { LIME * 0.9 } else if j % 2 == 1 { STRIPE } else { INK * 1.5 + 0.02 };
                coat(s, left.extend(top), u, -Vec3::Z * (top - low), turn.extend(0.), color * [1., 0.94, 0.88, 0.94][k]);
            }
        }
    }
    // ---- разметка
    for y in ROWS {
        for k in 0..=BAYS {
            let x = bay(0, 0).x + BAY.x * (0.5 - k as f32);
            line(s, Vec2::new(x, y - BAY.y * 0.5 + 3.), Vec2::new(x, y + BAY.y * 0.5 - 3.), 2.4);
        }
    }
    let mid = (ROWS[1] + ROWS[2]) * 0.5;
    line(s, Vec2::new(bay(0, BAYS).x + BAY.x * 0.5, mid), Vec2::new(bay(0, 0).x + BAY.x * 0.5, mid), 2.4);
    // стрелки к выезду
    let (near, far) = (ROWS[0] - (BAY.y + LANE) * 0.5, ROWS[3] + (BAY.y + LANE) * 0.5);
    for (at, dir) in [(Vec2::new(-330., near), -Vec2::X), (Vec2::new(-600., near), -Vec2::X), (Vec2::new(-330., far), -Vec2::X), (Vec2::new(-600., far), -Vec2::X), (Vec2::new(-740., -170.), Vec2::Y)] {
        line(s, at - dir * 17., at + dir * 6., 4.);
        let (tip, side) = (at + dir * 20., dir.perp() * 7.);
        let q = [at + dir * 5. + side, tip, tip, at + dir * 5. - side].map(|p| p.extend(0.22));
        s.lit(q, [WHITE; 4], Vec3::Z, q.map(|p| gloom(p, Vec3::Z) * CREAM * 0.85), mark::ROOM);
    }

    // ---- лепное: балки, трубы, шлагбаум
    let clay = s.len();
    for k in 0..=BAYS / 2 {
        let x = bay(0, 0).x + BAY.x * (0.5 - 2. * k as f32);
        // балка кусками: свет запечён только в углах
        for j in 0..12 {
            let y = |j: usize| f32::lerp(lo.y, hi.y, j as f32 / 12.);
            beam(s, Vec3::new(x - 3.5, y(j), CEIL - 4.5), Vec3::new(x + 3.5, y(j + 1), CEIL), LIME * 0.8);
        }
    }
    for (y, r, color) in [(-79., 2.2, STEEL * 0.8), (-85., 1.3, RED), (-257., 2.2, STEEL * 0.8)] {
        for j in 0..24 {
            let x = |j: usize| f32::lerp(lo.x, hi.x, j as f32 / 24.);
            s.rod(Vec3::new(x(j), y, CEIL - 7.), Vec3::new(x(j + 1), y, CEIL - 7.), (r, r), 8, color, mark::GLOSS, 0.);
        }
    }
    barrier(s);
    let y = |k: f32| f32::lerp(DOOR.0, DOOR.1, k);
    for (a, b, z) in [(-0.07, 0., (0., DOOR.2 + 2.)), (1., 1.07, (0., DOOR.2 + 2.)), (0., 1., (DOOR.2, DOOR.2 + 2.))] {
        beam(s, Vec3::new(hi.x - 1.2, y(a), z.0), Vec3::new(hi.x, y(b), z.1), STRIPE * 0.7);
    }
    s.bake(clay, |p, n| gloom(p, n) / 0.645);

    // ---- лампы: длинные трубки под жестяным козырьком
    for at in LAMPS {
        let at = at.extend(HANG);
        beam(s, at + Vec3::new(-14., -2.4, 0.9), at + Vec3::new(14., 2.4, 1.9), STEEL * 0.35);
        s.rod(at - Vec3::X * 12.5, at + Vec3::X * 12.5, (0.75, 0.75), 8, COLOR * 1.9, mark::CAST, 0.);
        for x in [-11., 11.] {
            s.rod(at + Vec3::new(x, 0., 1.9), Vec3::new(at.x + x, at.y, CEIL), (0.2, 0.2), 5, INK, mark::SOLID, 0.);
        }
    }
    // огонёк над дверью в подвал
    s.orb(Vec3::new(hi.x - 1.8, y(0.5), DOOR.2 + 6.), Vec3::new(1.4, 2.2, 1.4), 8, Vec3::new(1.9, 1.2, 0.5), mark::CAST, 0.25);
    ramp(s, floor);
    shape
}

/// Шлагбаум опущен: полосатая стрела на тумбе, посередине — «кирпич».
fn barrier(s: &mut Shape) {
    let [lo, hi] = PARKING[HULL];
    beam(s, lo, hi, STRIPE);
    beam(s, lo + Vec3::new(-0.3, -0.3, 6.), Vec3::new(hi.x + 0.3, hi.y + 0.3, 9.), INK);
    let [lo, hi] = PARKING[HULL + 1];
    let n = 11;
    for k in 0..n {
        let y = |k: usize| f32::lerp(lo.y, hi.y, k as f32 / n as f32);
        beam(s, Vec3::new(lo.x, y(k), lo.z), Vec3::new(hi.x, y(k + 1), hi.z), if k % 2 == 0 { RED } else { CREAM });
    }
    let [lo, hi] = PARKING[HULL + 2];
    beam(s, lo, Vec3::new(hi.x, hi.y, ARM.1), STEEL * 0.6);
    // «въезд запрещён»
    let at = Vec3::new(ARM.0 + 1.6, (RAMP.0 + RAMP.1) * 0.5, (ARM.1 + ARM.2) * 0.5);
    let tf = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
    s.lathe(&tf, &[Vec2::ZERO, Vec2::new(6.6, 0.), Vec2::new(6.6, 0.6), Vec2::new(0., 0.6)], 28, RED, mark::GLOSS, 0.25);
    beam(s, at + Vec3::new(0.6, -4.4, -1.1), at + Vec3::new(0.9, 4.4, 1.1), CREAM);
}

/// Подъём на улицу за шлагбаумом: наверху — вечернее небо и свет фонаря.
fn ramp(s: &mut Shape, floor: crate::space::Cut) {
    const LONG: f32 = 170.;
    const RISE: f32 = 52.;
    let (x, wide) = (PARK.min.x, RAMP.1 - RAMP.0);
    // чем выше, тем светлее: там фонарь
    let lit = |p: Vec3, n: Vec3| Vec3::new(1.5, 0.95, 0.45) * (0.05 + 0.75 * ((x - p.x) / LONG).clamp(0., 1.).powi(2)) * (0.75 + 0.25 * n.z);
    let slab = |o: Vec3, u: Vec3, v: Vec3, out: Vec3, cut, tile| Slab { o, u, v, out, cut, tile, tone: Vec3::ONE, holes: &[] };
    let up = Vec3::new(-LONG, 0., RISE);
    slab(Vec3::new(x, RAMP.0, 0.), Vec3::Y * wide, up, Vec3::Z, floor, Vec2::new(90., 40.)).lay_by(CELL, s, lit);
    let tall = RISE + 60.;
    let brick = Vec2::new(44., 27.5);
    slab(Vec3::new(x, RAMP.0, tall), -Vec3::X * LONG, -Vec3::Z * tall, Vec3::Y, leaf::BRICKS, brick).lay_by(CELL, s, lit);
    slab(Vec3::new(x - LONG, RAMP.1, tall), Vec3::X * LONG, -Vec3::Z * tall, -Vec3::Y, leaf::BRICKS, brick).lay_by(CELL, s, lit);
    let sky = |p: Vec3, _: Vec3| Vec3::new(0.30, 0.17, 0.10).lerp(Vec3::new(0.02, 0.05, 0.10), ((p.z - RISE) / 60.).clamp(0., 1.));
    slab(Vec3::new(x - LONG, RAMP.0, tall), Vec3::Y * wide, -Vec3::Z * (tall - RISE), Vec3::X, leaf::WHITE, Vec2::splat(20.)).lay_by(CELL, s, sky);
    slab(Vec3::new(x - LONG, RAMP.1, tall), Vec3::X * (LONG + 8.), -Vec3::Y * wide, -Vec3::Z, leaf::WHITE, Vec2::splat(20.)).lay_by(CELL, s, sky);
}
