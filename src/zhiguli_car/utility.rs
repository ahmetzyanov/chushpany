//! Три кузова без седанного багажника. Контур окна общий у рамы, стекла,
//! уплотнителя, наклеек и луча на паркинге. Координаты — вперёд, вверх, влево.
use super::{van::{FILLER, LAMP}, ARCH, BARE, Body, CAR_LEAF, Doors, HINGE_X, NOSE, POST, RIM, TAIL, U, at};
use crate::{
    common::Exact,
    space::{Shape, mark},
    zhiguli_tune,
};
use bevy::prelude::*;
use std::f32::consts::PI;
use zhiguli_tune::{BODY, RED, RUBBER, STEEL, brick, rod, shiny, turned};

type P = [f32; 3];
const PAINT_UV: Vec2 = Vec2::new(560., 790.);
const WIDTH: f32 = 0.808;
const INK: Vec3 = Vec3::new(0.018, 0.022, 0.024);

#[derive(Clone, Copy)]
pub(crate) struct Profile {
    pub model: Body,
    pub belt: f32,
    pub rail: f32,
    pub front: [f32; 2],
    pub rear: [f32; 2],
    pub width: f32,
    pub hood: f32,
    pub sill: f32,
}

impl Body {
    pub(crate) fn profile(self) -> Profile {
        let (rail, front, rear, width, hood, sill) = match self {
            Self::Bukhanka => (1.88, [1.96, 1.79], [-1.99, -1.94], 0.745, 1.28, 0.825),
            Self::Gazelle => (1.92, [1.45, 0.89], [-2.01, -1.97], 0.756, 1.01, 0.815),
            Self::Niva => (1.535, [0.83, 0.30], [-1.99, -1.57], 0.655, 0.955, 0.325),
            Self::Zhiguli => unreachable!("у седана своя развёртка"),
        };
        Profile { model: self, belt: 0.955 + self.cab().z, rail, front, rear, width, hood, sill }
    }
}

impl Profile {
    pub fn pane(self, front: bool, t: f32, z: f32) -> P {
        let [a, b] = if front { self.front } else { self.rear };
        [f32::lerp(a, b, t), f32::lerp(self.belt, self.rail, t), z]
    }

    pub fn side(self, x: f32, t: f32, k: f32) -> P {
        [x, f32::lerp(self.belt, self.rail, t), k * f32::lerp(WIDTH, self.width, t)]
    }

    pub fn hood_at(self, t: f32, z: f32) -> P {
        [f32::lerp(NOSE, self.front[0], t), f32::lerp(self.hood, self.belt, t), z]
    }

    pub fn door_front(self) -> [f32; 2] {
        [self.model.cab().x + HINGE_X, self.front[1] - 0.09]
    }
}

fn panel(s: &mut Shape, v: [P; 4], out: Vec3, shade: f32) {
    s.skin(v.map(at), [PAINT_UV; 4], out, Vec3::splat(shade), mark::CAR);
}

/// Скруглённый проём внутри четырёхугольника: по две точки на угол, отступ от края `inset`.
pub(super) fn ring(pts: [Vec3; 4], radius: f32, inset: f32) -> [Vec3; 8] {
    std::array::from_fn(|i| {
        let j = i / 2;
        let a = pts[j];
        let b = pts[(j + if i % 2 == 0 { 3 } else { 1 }) % 4];
        let c = pts[(j + if i % 2 == 0 { 1 } else { 3 }) % 4];
        a + (b - a).normalize() * ((radius + inset) * U) + (c - a).normalize() * (inset * U)
    })
}

/// От углов рамы к скруглённому проёму. В каждом стекле отдельный блик из атласа.
pub(super) fn pane(s: &mut Shape, glass: &mut Shape, corners: [P; 4], out: Vec3, radius: f32) {
    let pts = corners.map(at);
    let mid = pts.iter().sum::<Vec3>() * 0.25;
    let (rubber, inner) = (ring(pts, radius, 0.034), ring(pts, radius, 0.055));
    let uv = |p: Vec3| {
        let across = (pts[1] - pts[0]).normalize();
        let w = pts[2].distance(pts[3]).max(pts[0].distance(pts[1]));
        Vec2::new(461. + 132. * (p - mid).dot(across) / w, 109. - 94. * (p.z - mid.z) / (pts[0].z - pts[3].z))
    };
    for i in 0..8 {
        let j = (i + 1) % 8;
        s.skin([pts[i / 2], pts[j / 2], rubber[j], rubber[i]], [PAINT_UV; 4], out, Vec3::ONE, mark::CAR);
        s.skin([rubber[i], rubber[j], inner[j], inner[i]], [BARE; 4], out, INK, mark::CAR);
    }
    for i in 0..4 {
        let v = [inner[2 * i], inner[2 * i + 1], inner[(2 * i + 2) % 8], mid];
        glass.skin(v, v.map(uv), out, Vec3::ONE, mark::PANE);
    }
}

/// `cargo` — корму, капот и лючок бака здесь не рисуем: они живут отдельными деталями в `van.rs`.
pub(super) fn frame(mut doors: Option<&mut Doors>, model: Body, outline: bool, cargo: bool) -> [Shape; 2] {
    let f = model.profile();
    let (mut s, mut glass) = (Shape::new(CAR_LEAF), Shape::new(CAR_LEAF));
    let (roof, post, hinge) = (model.roof(), model.cab().x + POST, f.door_front());
    let (front, rear) = (f.front, f.rear);
    let crown = if model == Body::Bukhanka { 0.16 } else { 0.08 };
    let (a, b, w) = (rear[1] + crown, front[1] - crown, f.width - crown);
    // У Буханки покатая крыша и скруглённые края передней панели.
    let round = if model == Body::Bukhanka { 0.128 } else { 0. };
    let shoulder = NOSE - round;
    let cap = |s: &mut Shape, v: [P; 4], out| {
        if model == Body::Bukhanka {
            let bend = |i: usize| {
                let [x, _, z] = v[i];
                let [a, _, b] = v[3 - i];
                [f32::lerp(x, a, 0.7), f32::lerp(roof, f.rail, 0.29), f32::lerp(z, b, 0.7)]
            };
            let (p, q) = (bend(0), bend(1));
            panel(s, [v[0], v[1], q, p], out, 1.05);
            panel(s, [p, q, v[2], v[3]], out, 1.);
        } else {
            panel(s, v, out, 1.);
        }
    };
    panel(&mut s, [[a, roof, w], [b, roof, w], [b, roof, -w], [a, roof, -w]], Vec3::Z, 1.05);
    for k in [1., -1.] {
        let out = Vec3::Y * k;
        let at_side = |x, h| [x, h, WIDTH * k];
        let strip = |s: &mut Shape, x, y, low, high, tone| {
            panel(s, [at_side(x, high), at_side(y, high), at_side(y, low), at_side(x, low)], out, tone);
        };
        // Арки вырезаны в металле, включая коллизию. Высокая дверь открывается над колесом.
        let top = if model.van() { f.sill } else { 0.82 };
        for x in [-1.21, 1.21] {
            let edge = |i: usize| {
                let a = PI * i as f32 / 14.;
                (x + a.cos_x() * ARCH, RIM + a.sin_x() * ARCH)
            };
            for i in 0..14 {
                let ((l, h), (r, y)) = (edge(i), edge(i + 1));
                panel(&mut s, [at_side(l, h), at_side(r, y), at_side(r, top), at_side(l, top)], out, 0.86);
            }
        }
        for (l, r) in [(TAIL, -1.21 - ARCH), (-1.21 + ARCH, 1.21 - ARCH), (1.21 + ARCH, shoulder)] {
            if !model.van() && l < post && post < r {
                strip(&mut s, l, post, 0.22, top, 0.82);
                strip(&mut s, post, hinge[0], 0.22, f.sill, 0.75);
                strip(&mut s, hinge[0], r, 0.22, top, 0.82);
            } else {
                strip(&mut s, l, r, 0.22, top, 0.82);
            }
        }
        if cargo && k > 0. {
            let ([l, r], [low, high]) = FILLER;
            for (x, y, a, b) in [(TAIL, l, top, f.belt), (r, post, top, f.belt), (l, r, top, low), (l, r, high, f.belt)] {
                strip(&mut s, x, y, a, b, 0.95);
            }
        } else {
            strip(&mut s, TAIL, post, top, f.belt, 0.95);
        }
        if round > 0. {
            let edge = |h, t| [f32::lerp(shoulder, NOSE, t), h, k * (WIDTH - round * t)];
            strip(&mut s, hinge[0], shoulder, top, f.belt, 0.95);
            panel(&mut s, [edge(0.22, 0.), edge(0.22, 1.), edge(f.hood, 1.), edge(f.hood, 0.)], out + Vec3::X, 0.94);
            panel(&mut s, [edge(f.hood, 0.), edge(f.hood, 1.), [front[0], f.belt, (WIDTH - round) * k], at_side(shoulder, f.belt)], out + Vec3::X, 1.);
            panel(&mut s, [at_side(shoulder, f.belt), [front[0], f.belt, (WIDTH - round) * k], at_side(front[0], f.belt), at_side(front[0], f.belt)], Vec3::Z, 1.);
        } else {
            strip(&mut s, hinge[0], front[0], top, f.belt, 0.95);
            panel(&mut s, [at_side(front[0], top), at_side(NOSE, top), at_side(NOSE, f.hood), at_side(front[0], f.belt)], out, 0.95);
        }
        cap(&mut s, [[a, roof, k * w], [b, roof, k * w], f.side(front[1], 1., k), f.side(rear[1], 1., k)], out + Vec3::Z);
        let side = |l: [f32; 2], r: [f32; 2]| [f.side(l[1], 1., k), f.side(r[1], 1., k), f.side(r[0], 0., k), f.side(l[0], 0., k)];
        panel(&mut s, side(hinge, front), out, 0.92);
        let quarter = match model {
            Body::Bukhanka => [-1.83, -1.79],
            Body::Gazelle => [-1.89, -1.85],
            _ => [-1.67, -1.31],
        };
        panel(&mut s, side(rear, quarter), out, 0.91);
        let n = match model {
            Body::Bukhanka => 3,
            Body::Gazelle => 2,
            _ => 1,
        };
        let divider = |i| quarter.map(|v| f32::lerp(v, post, i as f32 / n as f32));
        for i in 0..n {
            pane(&mut s, &mut glass, side(divider(i), divider(i + 1)), out, if model == Body::Bukhanka { 0.065 } else { 0.02 });
        }
        let (door, window) = match doors.as_deref_mut() {
            Some(pair) => {
                let d = &mut pair[(k < 0.) as usize];
                (&mut d.panel, &mut d.glass)
            }
            None => (&mut s, &mut glass),
        };
        strip(door, post, hinge[0], f.sill, f.belt, 0.95);
        pane(door, window, side([post; 2], hinge), out, if model == Body::Bukhanka { 0.05 } else { 0.012 });
    }
    for (is_front, end, peak, x, h, out) in [(true, front, b, NOSE, f.hood, Vec3::X), (false, rear, a, TAIL, f.belt, -Vec3::X)] {
        if cargo && !is_front {
            continue;
        }
        let v = |h, z| [x, h, z];
        let hw = if is_front { WIDTH - round } else { WIDTH };
        panel(&mut s, [v(h, hw), v(h, -hw), v(0.22, -hw), v(0.22, hw)], out, 0.94);
        if !cargo {
            panel(&mut s, [v(h, hw), v(h, -hw), [end[0], f.belt, -hw], [end[0], f.belt, hw]], Vec3::Z, 1.);
        }
        cap(&mut s, [[peak, roof, w], [peak, roof, -w], [end[1], f.rail, -f.width], [end[1], f.rail, f.width]], out + Vec3::Z);
        let halves = if model.van() && !is_front { 2 } else { 1 };
        for i in 0..halves {
            let corner = |t, i| f.pane(is_front, t, (2. * i as f32 / halves as f32 - 1.) * f32::lerp(WIDTH, f.width, t));
            pane(&mut s, &mut glass, [corner(1., i), corner(1., i + 1), corner(0., i + 1), corner(0., i)], out, if model == Body::Bukhanka { 0.075 } else { 0.025 });
        }
    }
    if outline {
        // Из салона не должно быть туши перед стёклами.
        s.outline(0, 0.18);
        for d in doors.into_iter().flatten() {
            d.panel.outline(0, 0.18);
        }
    }
    [s, glass]
}

pub(super) fn fittings(s: &mut Shape, mut doors: Option<&mut Doors>, model: Body, cargo: bool) {
    let f = model.profile();
    let (lamp, span) = model.headlight();
    let (tail, edge) = model.taillight();
    let (amber, lens, trim) = (shiny(0.97, 0.31, 0.025), shiny(1., 0.9, 0.69), shiny(0.10, 0.11, 0.12));
    let cab = model.cab().x;
    let (post, hinge) = (cab + POST, cab + HINGE_X);
    // Бамперы и таблички с номерами с обеих сторон.
    for (x, k) in [(NOSE, 1.), (TAIL, -1.)] {
        let bar = |s: &mut Shape, a, b, low, high, z: f32, c| brick(s, [x + k * a, x + k * b], [low, high], [-z, z], c);
        bar(s, -0.03, 0.115, 0.355, 0.505, 0.846, RUBBER);
        if model == Body::Niva {
            bar(s, 0.112, 0.122, 0.37, 0.479, 0.70, STEEL);
        } else if model == Body::Gazelle {
            bar(s, 0.115, 0.128, 0.416, 0.457, 0.78, trim);
        }
        // задний номер фургона — на левой створке
        if cargo && k < 0. { continue; }
        let (h, dx) = if k > 0. { (0.43, 0.13) } else { (0.66, 0.023) };
        let v = |z: f32, y: f32| at([x + dx * k, h + y, z * k]);
        s.skin(
            [v(-0.27, 0.063), v(0.27, 0.063), v(0.27, -0.063), v(-0.27, -0.063)],
            [Vec2::new(300., 1088.), Vec2::new(473., 1088.), Vec2::new(473., 1128.), Vec2::new(300., 1128.)],
            Vec3::X * k,
            Vec3::ONE,
            mark::CAR,
        );
    }
    // Фасад: штампованные жабры УАЗ, решётка с хромом ГАЗ, чёрная маска Нивы.
    let grille = |s: &mut Shape, w: f32, h, c| brick(s, [NOSE - 0.004, NOSE + 0.024], h, [-w, w], c);
    match model {
        Body::Bukhanka => {
            grille(s, 0.375, [0.59, 0.97], BODY);
            for row in 0..7 {
                let h = 0.615 + 0.05 * row as f32;
                let w = if row == 0 || row == 6 { 0.25 } else { 0.315 };
                for k in [1., -1.] {
                    brick(s, [2.023, 2.034], [h, h + 0.026], [0.025 * k, w * k], RUBBER);
                }
            }
            for k in [1., -1.] {
                rod(s, [2.022, 1.034, 0.], [2.022, 1.088, k * 0.15], 0.012, STEEL);
                rod(s, [2.023, 1.054, k * 0.055], [2.023, 1.106, 0.], 0.01, STEEL);
            }
            rod(s, [2.021, 1.195, -0.71], [2.021, 1.195, 0.71], 0.016, BODY);
        }
        Body::Gazelle => {
            grille(s, 0.405, [0.565, 0.917], RUBBER);
            for h in [0.592, 0.68, 0.768, 0.856] {
                brick(s, [2.024, 2.047], [h, h + 0.031], [-0.38, 0.38], STEEL);
            }
            brick(s, [2.043, 2.055], [0.71, 0.84], [-0.054, 0.054], RED);
            // Габаритные огни высокой крыши.
            for z in [-0.58, 0., 0.58] {
                brick(s, [0.846, 0.89], [1.986, 2.022], [z - 0.046, z + 0.046], amber);
            }
        }
        _ => {
            grille(s, 0.74, [0.57, 0.86], RUBBER);
            for i in 0..6 {
                let h = 0.595 + i as f32 * 0.045;
                brick(s, [2.024, 2.036], [h, h + 0.015], [-0.397, 0.397], trim);
            }
            brick(s, [2.035, 2.045], [0.687, 0.768], [-0.054, 0.054], STEEL);
        }
    }
    for k in [1., -1.] {
        let side = |a, b| [a * k, b * k];
        if model == Body::Gazelle {
            brick(s, [2., 2.03], [0.667, 0.901], side(0.408, 0.773), trim);
            brick(s, [2.03, 2.055], [0.68, 0.884], side(0.426, 0.688), lens);
            brick(s, [2.03, 2.054], [0.68, 0.884], side(0.695, 0.762), amber);
            brick(s, [2.055, 2.059], [0.68, 0.884], side(0.504, 0.513), STEEL);
        } else {
            let disc =
                |s: &mut Shape, h, z, r, c| turned(s, [NOSE, h, z * k], [NOSE + 1., h, z * k], &[[r, 0.], [r, 0.045], [r * 0.88, 0.055], [0., 0.061]], 18, c, 0.07);
            disc(s, lamp, span, 0.123, if model.van() { RUBBER } else { STEEL });
            turned(s, [NOSE, lamp, span * k], [NOSE + 1., lamp, span * k], &[[0.098, 0.055], [0.081, 0.067], [0., 0.078]], 18, lens, 0.);
            if model.van() {
                disc(s, 1.112, span, 0.05, amber);
            } else {
                brick(s, [2., 2.022], [0.868, 0.945], side(0.445, 0.716), RUBBER);
                brick(s, [2.022, 2.037], [0.878, 0.935], side(0.46, 0.56), lens);
                brick(s, [2.022, 2.037], [0.878, 0.935], side(0.56, 0.705), amber);
            }
        }
        let h = if model == Body::Gazelle { 0.24 } else { 0.15 };
        // рядом с широким проёмом фонарь у́же: стоит на стойке
        let (edge, half) = if cargo { LAMP } else { (edge, 0.08) };
        brick(s, [TAIL - 0.023, TAIL], [tail - h - 0.015, tail + h + 0.015], side(edge - half, edge + half), RUBBER);
        for (lo, hi, c) in [(-1., -0.55, lens), (-0.52, 0.47, RED), (0.5, 1., amber)] {
            brick(s, [TAIL - 0.04, TAIL - 0.022], [tail + h * lo, tail + h * hi], side(edge - (half - 0.013), edge + (half - 0.013)), c);
        }
        // Водосток, поясная выштамповка, нижняя ступень, стыки передних дверей.
        rod(s, f.side(f.rear[1], 1., k), f.side(f.front[1], 1., k), 0.016, if model.van() { BODY } else { STEEL });
        for x in [post, hinge] {
            brick(s, [x - 0.007, x + 0.007], [f.sill, f.belt], side(WIDTH, 0.815), RUBBER);
        }
        let (left, right) = if model.van() { (TAIL, if model == Body::Bukhanka { 1.872 } else { NOSE }) } else { (-0.82, 0.82) };
        for (a, b) in [(left, post), (hinge, right)] {
            brick(s, [a, b], [f.sill - 0.028, f.sill], side(WIDTH, 0.824), trim);
        }
        // Кромка колёсных ниш, включая внутренний чёрный рант.
        for x in [-1.21, 1.21] {
            let edge = |i: usize, r: f32| {
                let a = PI * i as f32 / 14.;
                at([x + a.cos() * r, RIM + a.sin() * r, 0.812 * k])
            };
            for i in 0..14 {
                s.skin([edge(i, ARCH), edge(i + 1, ARCH), edge(i + 1, ARCH + 0.025), edge(i, ARCH + 0.025)], [BARE; 4], Vec3::Y * k, INK, mark::CAR);
            }
        }
        if model.van() {
            brick(s, [-0.75, 0.76], [0.285, 0.337], side(0.806, 0.902), RUBBER);
            // Распашные двери сзади, петли и стопоры.
            if !cargo {
                brick(s, [TAIL - 0.012, TAIL], [0.48, f.belt], side(0.56, 0.577), trim);
                for y in [0.57, 1.18] {
                    brick(s, [TAIL - 0.034, TAIL], [y, y + 0.045], side(0.51, 0.61), STEEL);
                }
            }
            if model == Body::Bukhanka {
                for y in [0.925, 1.205] {
                    brick(s, [-1.95, post], [y, y + 0.024], side(WIDTH, 0.828), BODY);
                }
                for i in 0..6 {
                    let x = -1.85 + i as f32 * 0.049;
                    brick(s, [x, x + 0.022], [0.995, 1.136], side(WIDTH, 0.816), trim);
                }
            } else {
                let gap = if cargo && k > 0. { FILLER.0 } else { [post; 2] };
                brick(s, [-1.98, gap[0]], [0.855, 0.912], side(WIDTH, 0.829), RUBBER);
                if gap[1] < post {
                    brick(s, [gap[1], post], [0.855, 0.912], side(WIDTH, 0.829), RUBBER);
                }
                if !cargo {
                    // На служебной Газели нет сдвижной двери и направляющей посреди надписи.
                    brick(s, [-1.91, -0.75], [1.122, 1.141], side(WIDTH, 0.829), trim);
                }
            }
            let x = if model == Body::Gazelle { -0.775 } else { -0.15 };
            if k < 0. && !cargo {
                brick(s, [x, x + 0.014], [0.4, f.belt], side(WIDTH, 0.816), trim);
                brick(s, [post - 0.22, post - 0.08], [f.belt - 0.175, f.belt - 0.13], side(WIDTH, 0.857), RUBBER);
            }
        } else {
            // Три жалюзи в задней стойке трёхдверки.
            for t in [0.42, 0.52, 0.62] {
                let x = f32::lerp(f.rear[0], f.rear[1], t);
                rod(s, f.side(x + 0.06, t, k), f.side(x + 0.229, t, k), 0.014, RUBBER);
            }
            // Шильдик 4×4 под задним стеклом и две выштамповки капота.
            brick(s, [-1.899, -1.545], [0.858, 0.953], side(WIDTH, 0.824), RUBBER);
            let line = |s: &mut Shape, x, h, y, b| {
                let v = |dx: f32, dh: f32| at([-1.722 - dx * k, 0.906 + dh, 0.83 * k]);
                let d = (v(y, b) - v(x, h)).cross(Vec3::Y).normalize() * (0.007 * U);
                s.plain([v(x, h) + d, v(y, b) + d, v(y, b) - d, v(x, h) - d], Vec3::splat(0.85));
            };
            for dx in [-0.11, 0.11] {
                line(s, dx - 0.028, 0.033, dx - 0.028, -0.005);
                line(s, dx - 0.028, -0.005, dx + 0.035, -0.005);
                line(s, dx + 0.016, 0.033, dx + 0.016, -0.034);
            }
            line(s, -0.029, -0.028, 0.029, 0.028);
            line(s, 0.029, -0.028, -0.029, 0.028);
            rod(s, f.hood_at(0.1, 0.583 * k), f.hood_at(0.89, 0.64 * k), 0.011, BODY);
        }
        let door = doors.as_deref_mut().map_or(&mut *s, |d| &mut d[(k < 0.) as usize].panel);
        brick(door, [post, hinge], [f.sill, f.sill + 0.017], side(WIDTH, 0.824), trim);
        brick(door, [post + 0.015, hinge - 0.015], [f.belt - 0.054, f.belt - 0.038], side(WIDTH, 0.822), BODY);
        if model == Body::Bukhanka {
            let x = cab + 0.352;
            rod(door, f.side(x, 0.075, k), f.side(x, 0.925, k), 0.013, RUBBER);
        }
        // Длинные кронштейны у автобусов, низкие зеркала у Нивы.
        let x = cab + 0.59;
        let (z, dh) = if model.van() { (0.956, 0.122) } else { (0.9, 0.059) };
        rod(door, [x, f.belt - 0.025, 0.8 * k], [x, f.belt + 0.067, z * k], 0.018, RUBBER);
        // В «Не глуши» на двери остаётся кронштейн, корпус регулируется и отрывается.
        if !cargo {
            brick(door, [x - 0.034, x + 0.03], [f.belt + 0.1 - dh, f.belt + 0.1 + dh], side(z - 0.085, z + 0.085), RUBBER);
            brick(door, [x - 0.041, x - 0.034], [f.belt + 0.112 - dh, f.belt + 0.088 + dh], side(z - 0.073, z + 0.073), shiny(0.27, 0.43, 0.54));
        }
    }
    if !cargo {
        if model.van() {
            brick(s, [TAIL - 0.01, TAIL], [0.505, f.belt], [-0.008, 0.008], trim);
        }
        brick(s, [TAIL - 0.052, TAIL], [f.belt - 0.136, f.belt - 0.098], [-0.2, -0.037], RUBBER);
    }
    for z in [-0.55, 0.05] {
        let wiper = |t, z| {
            let mut p = f.pane(true, t, z);
            p[0] += 0.016;
            p
        };
        rod(s, wiper(0.04, z), wiper(0.16, z + 0.27), 0.009, RUBBER);
        rod(s, wiper(0.136, z + 0.08), wiper(0.184, z + 0.48), 0.012, RUBBER);
    }
}
