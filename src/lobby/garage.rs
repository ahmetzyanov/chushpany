//! Два яруса под бетоном, между ними два открытых с торцов подъёма, наверху — крыша.
//! Границы плит, ограждения и высота асфальта общие с физикой в plan.
use bevy::prelude::*;

use super::{leaf, plan::*, room::{WHITE, beam}};
use crate::{
    minigames::{balkon::view::part, yard::{CREAM, INK, STEEL}},
    space::{Light, Shape, mark},
};

const COLOR: Vec3 = Vec3::new(1.15, 0.80, 0.44);
const LIME: Vec3 = Vec3::new(0.50, 0.49, 0.44);
const STRIPE: Vec3 = Vec3::new(0.80, 0.50, 0.04);
const GREY: Vec3 = Vec3::new(1.5, 0.95, 1.02);
const RED: Vec3 = Vec3::new(0.66, 0.05, 0.03);
const BANDS: [Vec3; 3] = [Vec3::new(0.06, 0.42, 0.38), Vec3::new(0.92, 0.22, 0.04), Vec3::new(0.12, 0.44, 0.94)];
const HANG: f32 = CLEAR - 10.;

fn lamps() -> impl Iterator<Item = Vec2> {
    [-246., -554., -862., -1170.].into_iter().flat_map(|x| {
        [-590., -326., -8., 262.].map(move |y| Vec2::new(x, y))
    })
}

pub(super) fn light() -> Light {
    let mut l = Light::new(lamps().map(|p| p.extend(162.)), Vec2::new(1150., 2800.));
    l.veil.w = 1.;
    l.decks.w = DECK;
    l
}

/// Свет ламп и холодное небо за открытыми пролётами. Запекается в сетку один раз.
fn gloom(p: Vec3, n: Vec3, k: usize) -> Vec3 {
    let edge = (p.truncate() - PARK.min).min(PARK.max - p.truncate()).min_element().max(0.);
    let sky = if k == 2 { 1. } else { (1. - edge / 175.).max(0.).powi(2) };
    let mut c = Vec3::new(0.062, 0.083, 0.12) + Vec3::new(0.14, 0.20, 0.32) * sky;
    let high = LEVELS[k] + HANG - p.z;
    for at in lamps() {
        let to = (at - p.truncate()).extend(high);
        let d = to.length_squared();
        if d < 260. * 260. {
            let cos = n.dot(to.normalize_or_zero()).max(0.);
            c += COLOR * (0.15 + 0.85 * cos) * (1. - d / (260. * 260.)).powi(2) / (1. + d / 4800.);
        }
    }
    if k == 0 {
        c += COLOR * (1. - p.distance(Vec3::new(PARK.max.x, -16., 16.)) / 65.).max(0.);
    }
    if n.z > 0.5 && k < 2 {
        let d = (p.y - PARK.center().y).abs();
        if d < 30. {
            let x = (p.x - bay(0, 0).x - BAY.x * 0.5).abs();
            let near = (x - (x / (2. * BAY.x)).round().min(5.) * 2. * BAY.x).abs();
            c *= 0.44 + 0.56 * (near.max(d) / 30.).min(1.);
        }
    }
    c * 0.65
}

fn cast(s: &mut Shape, a: Vec3, b: Vec3, color: Vec3) {
    s.bar(&Transform::from_translation(a.midpoint(b)), b - a, color, mark::CAST, 0.);
}

/// Бетонные плиты. Чередование плитки сохраняет рисунок по обе стороны каждого шва.
fn pavement(s: &mut Shape, k: usize, ceiling: bool, slope: Option<Slope>) {
    use super::room::Slab;
    let floor = part(leaf::FLOOR, (0.3, 0.6), (0.5, 1.));
    let z = LEVELS[k];
    let area = slope.map_or(PARK, |r| r.lane);
    let holes: Vec<_> = SLOPES.iter().filter(|r| slope.is_none() && if ceiling { r.bottom == z } else { r.joins(z) })
        .map(|r| Rect::new(r.lane.min.x - PARK.min.x, PARK.max.y - r.lane.max.y, r.lane.max.x - PARK.min.x, PARK.max.y - r.lane.min.y)).collect();
    let from = s.len();
    Slab {
        o: Vec3::new(area.min.x, area.max.y, z + if ceiling { CLEAR } else { 0. }),
        u: Vec3::X * area.width(), v: -Vec3::Y * area.height(),
        out: if ceiling { -Vec3::Z } else { Vec3::Z }, cut: floor, tile: Vec2::new(150., 68.),
        tone: GREY * if ceiling { 0.62 } else { 1. }, holes: &holes,
    }.lay_by(22., s, |p, n| gloom(p, n, k));
    if let Some(r) = slope {
        s.warp(from, |p| p.with_z(r.height(p.x)));
    }
}

/// Разметка следует изгибу пандуса.
fn line(s: &mut Shape, a: Vec2, b: Vec2, w: f32, k: usize, color: Vec3) {
    let side = (b - a).perp().normalize() * w * 0.5;
    let count = (a.distance(b) / 18.).ceil() as usize;
    let at = |i| a.lerp(b, i as f32 / count as f32);
    for i in 0..count {
        let q = [at(i) + side, at(i + 1) + side, at(i + 1) - side, at(i) - side]
            .map(|p| p.extend(road(p, LEVELS[k]) + 0.32));
        s.lit(q, [WHITE; 4], Vec3::Z, q.map(|p| gloom(p.with_z(LEVELS[k]), Vec3::Z, k) * color), mark::ROOM);
    }
}

fn arrow(s: &mut Shape, p: Vec2, dir: Vec2, k: usize, color: Vec3) {
    line(s, p - dir * 26., p + dir * 18., 5., k, color);
    for side in [-1., 1.] {
        line(s, p + dir.perp() * side * 14., p + dir * 21., 5., k, color);
    }
}

/// Цифра на опорах и у въезда читается с обоих направлений.
fn number(s: &mut Shape, at: Vec3, right: Vec3, k: usize) {
    let p = |x, z| at + right * x + Vec3::Z * z;
    let ink = CREAM * 1.6;
    let bar = |s: &mut Shape, a, b| s.rod(a, b, (1.25, 1.25), 6, ink, mark::CAST, 0.);
    if k == 0 {
        bar(s, p(0., -8.), p(0., 8.));
        bar(s, p(0., 8.), p(-4., 4.));
    } else {
        for z in [-8., 0., 8.] { bar(s, p(-4., z), p(4., z)); }
        bar(s, p(4., 8.), p(4., 0.));
        let x = if k == 1 { -4. } else { 4. };
        bar(s, p(x, 0.), p(x, -8.));
    }
}

fn storey(s: &mut Shape, k: usize) {
    let (z, band, lo, hi) = (LEVELS[k], BANDS[k], PARK.min, PARK.max);
    let roof = k == 2;
    pavement(s, k, false, None);
    if !roof { pavement(s, k, true, None); }

    // Те же коробки, что в симуляции. Полосы на столбах, цвет яруса на отбойниках.
    let from = s.len();
    for &[a, b] in &PARKING[k] {
        if k == 0 && BARRIER.contains(&[a, b]) { continue; }
        let pillar = b.x - a.x == PILLAR * 2. && b.y - a.y == PILLAR * 2.;
        if pillar {
            for i in 0..5 {
                beam(s, a.with_z(z + i as f32 * 4.), b.with_z(z + (i + 1) as f32 * 4.), if i % 2 == 0 { INK } else { STRIPE });
            }
            beam(s, a.with_z(z + 20.), b.with_z(z + 45.), band);
            beam(s, a.with_z(z + 45.), b, LIME);
            for side in [-1., 1.] {
                number(s, a.midpoint(b).with_z(z + 32.) + Vec3::Y * side * (PILLAR + 0.9), -Vec3::X * side, k);
            }
        } else {
            // За этой стеной подвал: кирпич, откосы и притолоку проёма рисует он. Во всю толщину легли бы
            // в те же плоскости и мерцали, поэтому здесь только сторона паркинга.
            let b = if k == 0 && a.x == hi.x { b.with_x(a.x + 0.1) } else { b };
            // На длинных стенках свет меняется по длине.
            let n = ((b - a).truncate().max_element() / 52.).ceil() as usize;
            let axis = (b.y - a.y > b.x - a.x) as usize;
            for i in 0..n {
                let (mut a, mut b) = (a, b);
                let step = (b[axis] - a[axis]) / n as f32;
                b[axis] = a[axis] + (i + 1) as f32 * step;
                a[axis] += i as f32 * step;
                if a.z == z {
                    beam(s, a, b.with_z(z + 11.), LIME * 0.55);
                    beam(s, a.with_z(z + 11.), b.with_z(z + 18.), band);
                    a.z = z + 18.;
                }
                beam(s, a, b, LIME);
            }
        }
    }
    if !roof {
        for p in pillars() {
            // Балки оканчиваются у шахты, через которую поднимается машина.
            let r = SLOPES[k];
            let (start, end) = if k == 0 { (r.divider, hi.y) } else { (lo.y, r.divider) };
            beam(s, Vec3::new(p.x - 4., start, z + CLEAR - 5.), Vec3::new(p.x + 4., end, z + CLEAR), LIME);
        }
        for y in [-65., -71., -262.] {
            let point = |x| Vec3::new(x, y, z + CLEAR - 7.);
            s.rod(point(lo.x), point(hi.x), (1.55, 1.55), 8, if y == -65. { RED } else { STEEL }, mark::GLOSS, 0.);
        }
    }
    if k == 0 {
        barrier(s);
        for y in [DOOR.0 - 1., DOOR.1 + 1.] {
            beam(s, Vec3::new(hi.x - 1.2, y - 1., 0.), Vec3::new(hi.x, y + 1., DOOR.2), STRIPE);
        }
        cast(s, Vec3::new(hi.x - 1., DOOR.0, DOOR.2), Vec3::new(hi.x, DOOR.1, DOOR.2 + 2.), COLOR);
    }
    s.bake(from, |p, n| gloom(p, n, k) / 0.645);

    // Торцы плит между потолком и следующим ярусом, в том числе над въездом на пандус.
    if !roof {
        for x in [lo.x - 8., hi.x] {
            cast(s, Vec3::new(x, lo.y, z + CLEAR), Vec3::new(x + 8., hi.y, z + DECK), LIME * 0.25);
        }
        for y in [lo.y - 8., hi.y] {
            let r = SLOPES[k];
            let spans = if (y - PARK.center().y).signum() == r.sign {
                [(lo.x, r.lane.min.x), (r.lane.max.x, hi.x)]
            } else {
                [(lo.x, PARK.center().x), (PARK.center().x, hi.x)]
            };
            for (a, b) in spans {
                cast(s, Vec3::new(a, y, z + CLEAR), Vec3::new(b, y + 8., z + DECK), LIME * 0.25);
            }
        }
    }
    // По наружному краю — стойки в створе отбойника, наверху на них прожекторы.
    for side in [-1., 1.] {
        for i in 0..=8 {
            let x = lo.x + i as f32 * PARK.width() / 8.;
            let y = PARK.center().y + side * (PARK.height() * 0.5 + 4.);
            let at = Vec2::new(x, y);
            let top = at.extend(z + if roof { 78. } else { DECK });
            cast(s, at.extend(z + 20.) - Vec3::new(4., 4., 0.), top + Vec3::new(4., 4., 0.), LIME * 0.18);
            if roof && i % 2 == 0 {
                cast(s, top - Vec3::new(10., 5., 4.), top + Vec3::new(10., 5., 0.), Vec3::new(1., 1.35, 2.));
            }
        }
    }
    if !roof {
        for p in lamps() {
            if SLOPES[k].lane.contains(p) { continue; }
            let at = p.extend(z + HANG);
            cast(s, at + Vec3::new(-18., -3., 1.), at + Vec3::new(18., 3., 2.), STEEL * 0.35);
            for y in [-1.4, 1.4] {
                cast(s, at + Vec3::new(-16., y - 0.6, 0.), at + Vec3::new(16., y + 0.6, 1.), COLOR * 2.);
            }
            for x in [-15., 15.] {
                s.rod(at + Vec3::new(x, 0., 2.), at.with_z(z + CLEAR) + Vec3::X * x, (0.2, 0.2), 5, INK, mark::SOLID, 0.);
            }
        }
    }
    for y in ROWS {
        for i in 0..=BAYS {
            let p = bay(0, i).with_y(y) + Vec2::X * BAY.x * 0.5;
            line(s, p - Vec2::Y * 44., p + Vec2::Y * 44., 2., k, CREAM);
        }
    }
    let mid = PARK.center();
    line(s, mid - Vec2::X * 330., mid + Vec2::X * 330., 2., k, CREAM);
    for x in [-1158., -258.] {
        for y in [-360., 30.] {
            let dir = if x < mid.x { Vec2::Y } else { -Vec2::Y };
            let color = if k < 2 && (x < mid.x) == (k == 1) { BANDS[k + 1] * 2. } else { CREAM };
            arrow(s, Vec2::new(x, y), dir, k, color);
        }
    }
    if k == 0 {
        for x in [-550., -855.] { arrow(s, Vec2::new(x, -6.), -Vec2::X, k, CREAM); }
    }
}

fn climb(s: &mut Shape, r: Slope) {
    let k = level(r.bottom);
    pavement(s, k, false, Some(r));
    let mid = r.lane.center();
    for side in [-1., 1.] {
        let y = mid.y + side * 90.;
        line(s, Vec2::new(r.lane.min.x, y), Vec2::new(r.lane.max.x, y), 3., k, STRIPE);
        for i in 0..24 {
            let x = |j| r.lane.min.x + j as f32 * r.lane.width() / 24.;
            let p = |j| Vec3::new(x(j), y + side * 7., r.height(x(j)) + 12.);
            s.rod(p(i), p(i + 1), (1.4, 1.4), 6, if i % 2 == 0 { BANDS[k + 1] } else { CREAM * 0.6 }, mark::CAST, 0.);
            s.rod(p(i), p(i) - Vec3::Z * 12., (0.8, 0.8), 5, STEEL, mark::SOLID, 0.);
        }
    }
    for i in -4..=4 {
        let p = mid + Vec2::X * i as f32 * 72.;
        line(s, p - Vec2::X * 18., p + Vec2::X * 18., 2., k, CREAM);
    }
    for (up, dir) in [(true, r.sign), (false, -r.sign)] {
        let target = if up { k + 1 } else { k };
        let p = Vec2::new(r.end(!up), mid.y);
        for offset in [-78., 96., 330.] {
            arrow(s, p + Vec2::new(offset * dir, -dir * 43.), Vec2::X * dir, if offset < 0. { level(r.height(p.x)) } else { k }, CREAM * 1.4);
        }
        let at = p.extend(r.height(p.x) + 62.);
        // Стойки вынесены за габарит проезда, табличка видна и со стороны подъёма.
        for side in [-1., 1.] {
            let post = at + Vec3::Y * side * 99.;
            cast(s, post - Vec3::new(2.5, 2.5, 42.), post + Vec3::new(2.5, 2.5, 3.), STEEL * 0.45);
        }
        cast(s, at - Vec3::new(2., 100., 3.), at + Vec3::new(2., 100., 3.), BANDS[target] * 0.8);
        let sign = at + Vec3::Y * (r.divider - p.y).signum() * 72.;
        cast(s, sign - Vec3::new(3., 14., 12.), sign + Vec3::new(3., 14., 12.), BANDS[target]);
        number(s, sign - Vec3::X * dir * 4., -Vec3::Y * dir, target);
        number(s, sign + Vec3::X * dir * 4., Vec3::Y * dir, level(r.height(p.x)));
    }
}

pub(super) fn fixed() -> Shape {
    let mut shape = Shape::new(leaf::LEAF);
    for k in 0..LEVELS.len() { storey(&mut shape, k); }
    for r in SLOPES { climb(&mut shape, r); }
    shape
}

/// Шлагбаум опущен: полосатая стрела на тумбе, посередине — «кирпич».
fn barrier(s: &mut Shape) {
    let [lo, hi] = BARRIER[0];
    beam(s, lo, hi, STRIPE);
    beam(s, lo + Vec3::new(-0.3, -0.3, 6.), Vec3::new(hi.x + 0.3, hi.y + 0.3, 9.), INK);
    let [lo, hi] = BARRIER[1];
    let n = 11;
    for k in 0..n {
        let y = |k: usize| f32::lerp(lo.y, hi.y, k as f32 / n as f32);
        beam(s, Vec3::new(lo.x, y(k), lo.z), Vec3::new(hi.x, y(k + 1), hi.z), if k % 2 == 0 { RED } else { CREAM });
    }
    let [lo, hi] = BARRIER[2];
    beam(s, lo, Vec3::new(hi.x, hi.y, ARM.1), STEEL * 0.6);
    // Отметка остановки перед шлагбаумом и стойки фотоэлементов.
    for y in [RAMP.0 - 5., RAMP.1 + 5.] {
        let at = Vec3::new(PARK.min.x, y, 37.);
        cast(s, at - Vec3::new(0.4, 1., 10.), at + Vec3::new(0.8, 1., 10.), COLOR * 1.6);
    }
    line(s, Vec2::new(ARM.0 + 20., RAMP.0), Vec2::new(ARM.0 + 20., RAMP.1), 4., 0, CREAM);
    // «въезд запрещён»
    let at = Vec3::new(ARM.0 + 1.6, (RAMP.0 + RAMP.1) * 0.5, (ARM.1 + ARM.2) * 0.5);
    let tf = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
    s.lathe(&tf, &[Vec2::ZERO, Vec2::new(6.6, 0.), Vec2::new(6.6, 0.6), Vec2::new(0., 0.6)], 28, RED, mark::GLOSS, 0.25);
    beam(s, at + Vec3::new(0.6, -4.4, -1.1), at + Vec3::new(0.9, 4.4, 1.1), CREAM);
}
