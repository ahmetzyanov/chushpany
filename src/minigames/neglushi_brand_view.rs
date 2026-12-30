//! «Семь вёрст». Одна вывеска для зала, машины и пломб. Все наклейки — часть соответствующей сетки.
use super::*;
use crate::zhiguli_car::{self as car, U, van as hull};

// #651C32, #FFF0CE, #F5B83D в линейном свете.
const CHERRY: Vec3 = Vec3::new(0.1301, 0.0116, 0.0319);
const IVORY: Vec3 = Vec3::new(1., 0.8714, 0.6172);
const GOLD: Vec3 = Vec3::new(0.9131, 0.4793, 0.0467);
const DARK: Vec3 = Vec3::new(0.018, 0.012, 0.021);

/// Общие модели для витрины, мира и значков слотов. У ящиков разные номера, у дверей разные петли.
pub(super) const STOCK: [Ware; 7] = [Ware::Battery, Ware::Wires, Ware::Hose, Ware::Food, Ware::Trinket, Ware::Mirror(0), Ware::Lid];

fn ink(s: &mut Shape, p: [Vec3; 4], out: Vec3, color: Vec3, glow: bool) {
    s.skin(p, [Vec2::ZERO; 4], out, color, if glow { mark::LAMP } else { mark::SOLID });
}

fn patch(s: &mut Shape, at: Vec3, right: Vec3, up: Vec3, color: Vec3) {
    let corner = |u: f32, v: f32| at + right * u + up * v;
    ink(s, [corner(-0.5, 0.5), corner(0.5, 0.5), corner(0.5, -0.5), corner(-0.5, -0.5)], right.cross(up), color, false);
}

// Трафарет с рублеными углами. Штрихи идут по сетке 6 × 9, снизу вверх.
#[rustfmt::skip]
fn glyph(c: char) -> &'static [&'static [(i8,i8)]] {
    match c {
        'А' => &[&[(0,0),(3,9),(6,0)], &[(1,3),(5,3)]],
        'Б' => &[&[(6,9),(0,9),(0,0),(5,0),(6,1),(6,3),(5,4),(0,4)]],
        'В' => &[&[(0,0),(0,9),(5,9),(6,8),(6,6),(5,5),(0,5)], &[(5,5),(6,4),(6,1),(5,0),(0,0)]],
        'Г' => &[&[(0,0),(0,9),(6,9)]],
        'Д' => &[&[(0,1),(2,4),(2,9),(5,9),(5,1)], &[(0,0),(0,1),(6,1),(6,0)]],
        'Е' => &[&[(6,9),(0,9),(0,0),(6,0)], &[(0,5),(5,5)]],
        'Ё' => &[&[(6,7),(0,7),(0,0),(6,0)], &[(0,4),(5,4)], &[(1,10)], &[(5,10)]],
        'Ж' => &[&[(0,9),(3,4),(0,0)], &[(3,9),(3,0)], &[(6,9),(3,4),(6,0)]],
        'З' | '3' => &[&[(0,9),(5,9),(6,8),(6,6),(5,5),(2,5)], &[(5,5),(6,4),(6,1),(5,0),(0,0)]],
        'И' => &[&[(0,9),(0,0),(6,9),(6,0)]],
        'Й' => &[&[(0,7),(0,0),(6,7),(6,0)], &[(2,10),(4,10)]],
        'К' => &[&[(0,0),(0,9)], &[(6,9),(1,4),(6,0)]],
        'Л' => &[&[(0,0),(1,1),(2,9),(6,9),(6,0)]],
        'М' => &[&[(0,0),(0,9),(3,4),(6,9),(6,0)]],
        'Н' => &[&[(0,9),(0,0)], &[(6,9),(6,0)], &[(0,5),(6,5)]],
        'О' | '0' => &[&[(1,0),(0,1),(0,8),(1,9),(5,9),(6,8),(6,1),(5,0),(1,0)]],
        'П' => &[&[(0,0),(0,9),(6,9),(6,0)]],
        'Р' => &[&[(0,0),(0,9),(5,9),(6,8),(6,6),(5,5),(0,5)]],
        'С' => &[&[(6,8),(5,9),(1,9),(0,8),(0,1),(1,0),(5,0),(6,1)]],
        'Т' => &[&[(0,9),(6,9)], &[(3,9),(3,0)]],
        'У' => &[&[(0,9),(3,3)], &[(6,9),(2,0),(0,0)]],
        'Ч' => &[&[(0,9),(0,6),(1,5),(6,5)], &[(6,9),(6,0)]],
        'Ш' => &[&[(0,9),(0,0),(6,0),(6,9)], &[(3,9),(3,0)]],
        'Ы' => &[&[(0,9),(0,0),(3,0),(3,4),(0,4)], &[(6,9),(6,0)]],
        'Ь' => &[&[(0,9),(0,0),(5,0),(6,1),(6,3),(5,4),(0,4)]],
        '1' => &[&[(0,7),(3,9),(3,0)], &[(0,0),(6,0)]],
        '2' => &[&[(0,8),(1,9),(5,9),(6,8),(6,6),(0,1),(0,0),(6,0)]],
        '4' => &[&[(3,9),(0,4),(0,3),(6,3)], &[(5,6),(5,0)]],
        '5' => &[&[(6,9),(0,9),(0,5),(5,5),(6,4),(6,1),(5,0),(0,0)]],
        '6' => &[&[(5,9),(2,9),(0,7),(0,1),(1,0),(5,0),(6,1),(6,4),(5,5),(0,5)]],
        '7' => &[&[(0,9),(6,9),(2,0)]],
        '8' => &[&[(1,5),(0,6),(0,8),(1,9),(5,9),(6,8),(6,6),(5,5),(1,5),(0,4),(0,1),(1,0),(5,0),(6,1),(6,4),(5,5)]],
        '9' => &[&[(1,0),(4,0),(6,2),(6,8),(5,9),(1,9),(0,8),(0,5),(1,4),(6,4)]],
        '.' => &[&[(3,0)]],
        ':' => &[&[(3,2)], &[(3,7)]],
        '-' => &[&[(1,4),(5,4)]],
        _ => &[],
    }
}

/// Векторы задают полную ширину и высоту вывески. Оси могут быть наклонены по форме борта.
pub(super) fn sign(s: &mut Shape, text: &str, at: Vec3, right: Vec3, up: Vec3, color: Vec3, glow: bool) {
    let step = |c| if matches!(c, ' ' | '.' | ':') { 5. } else { 10. };
    let width = (text.chars().map(step).sum::<f32>() - 2.).max(1.);
    let mut x = -width * 0.5 - 1.;
    let normal = right.cross(up);
    for c in text.chars() {
        let mid = x + step(c) * 0.5;
        let dot = |(u, v): (i8, i8)| Vec2::new(mid + u as f32 - 3., v as f32 - 4.5);
        let point = |a: Vec2| at + right * ((a.x + a.y * 0.065) / width) + up * (a.y / 11.);
        for &line in glyph(c) {
            let mut draw = |a: Vec2, b: Vec2| {
                let d = (b - a).normalize_or(Vec2::X);
                let r = d.perp() * 0.94;
                let extra = d * if d.x * d.y == 0. { 0.94 } else { 0.62 };
                ink(s, [a - extra + r, b + extra + r, b + extra - r, a - extra - r].map(point), normal, color, glow);
            };
            if line.len() == 1 {
                draw(dot(line[0]), dot(line[0]));
            }
            for pair in line.windows(2) {
                draw(dot(pair[0]), dot(pair[1]));
            }
        }
        x += step(c);
    }
}

/// Золотая семёрка с дорогой вместо ножки. Координаты в долях диаметра фишки.
fn seven(mut face: impl FnMut([Vec2; 4], Vec3)) {
    let p = Vec2::new;
    let road = |h: f32, k: f32| {
        let bend = 0.165 - 0.30 * h - 0.04 * (h * PI).sin();
        p(bend + k * (0.045 + 0.054 * h), 0.16 - 0.435 * h)
    };
    for (extra, c) in [(0.026, CHERRY), (0., GOLD)] {
        let (w, t, b) = (0.206 + extra, 0.247 + extra, 0.14 - extra);
        face([p(-w, t), p(w, t), p(w, b), p(-w, b)], c);
        let edge = |h, side| road(h, side) + p(side * extra, -extra * h);
        for j in 0..6 {
            let (a, b) = (j as f32 / 6., (j + 1) as f32 / 6.);
            face([edge(a, -1.), edge(a, 1.), edge(b, 1.), edge(b, -1.)], c);
        }
    }
    for a in [0.12, 0.38, 0.68] {
        let b = a + 0.12 + a * 0.08;
        face([road(a, -0.16), road(a, 0.16), road(b, 0.16), road(b, -0.16)], Vec3::ONE);
    }
}

pub(super) fn chip(s: &mut Shape, at: Vec3, right: Vec3, up: Vec3, glow: bool) {
    let normal = right.cross(up).normalize_or_zero();
    let point = |p: Vec2| at + right * p.x + up * p.y;
    let ring = |i: usize| Vec2::from_angle((i % 32) as f32 * (TAU / 32.));
    for i in 0..32 {
        let (a, b) = (ring(i), ring(i + 1));
        let stripe = if i % 4 < 2 { CHERRY } else { IVORY };
        for (lo, hi, color) in [(0., 0.35, Vec3::ONE), (0.35, 0.385, GOLD), (0.385, 0.46, stripe), (0.46, 0.5, GOLD)] {
            ink(s, [a * lo, a * hi, b * hi, b * lo].map(point), normal, color, glow);
        }
    }
    let lift = normal * (right.length() * 0.006);
    seven(|q, color| {
        let offset = if color == CHERRY {
            1.
        } else if color == GOLD {
            2.
        } else {
            3.
        };
        ink(s, q.map(|p| point(p) + lift * offset), normal, color, glow);
    });
}

/// Только у служебной Газели. В локальных координатах каждой створки, включая оторванные.
pub(super) fn livery(van: &mut hull::VanParts) {
    let f = car::Body::Gazelle.profile();
    let z = Vec3::Z * U;
    for (i, k) in [1., -1.].into_iter().enumerate() {
        let along = -Vec3::X * (k * U);
        let out = Vec3::Y * k * U;
        let edge = car::Body::Gazelle.cab().x + car::POST;
        let band = |s: &mut Shape, a: f32, b: f32, pivot: Vec3| {
            let at = (Vec3::new((a + b) * 0.5, k * 0.811, 1.071) - pivot) * U;
            patch(s, at, along * (b - a), z * 0.284, CHERRY);
            for side in [-1., 1.] {
                patch(s, at + out * 0.002 + z * (0.126 * side), along * (b - a), z * 0.011, GOLD);
            }
        };
        band(&mut van.body, car::TAIL, edge - 0.009, Vec3::ZERO);
        // Справа лестница закрывает конец борта. Вся строка помещается за ней.
        let (x, width) = if i == 0 { (-0.89, 2.04) } else { (-1.27, 1.34) };
        let mid = Vec3::new(x, 0.815 * k, 1.067) * U;
        sign(&mut van.body, "СЕМЬ ВЁРСТ", mid, along * width, z * 0.188, IVORY, false);

        let h = hull::DOORS[i].hinge;
        let s = &mut van.doors[i].panel;
        band(s, edge + 0.009, h.x - 0.009, h);
        let at = |x| (Vec3::new(x, 0.816 * k, 1.071) - h) * U;
        chip(s, at(0.754), along * 0.255, z * 0.255, false);
        sign(s, "07", at(1.065), along * 0.227, z * 0.15, GOLD, false);

        // Полоса выше запаски и уровня глаз сидящих на лавке, чтобы видеть дорогу в зеркале.
        let s = &mut van.doors[i + 2].panel;
        let [x, h, y] = f.pane(false, 0.62, k * 0.345);
        let centre = (Vec3::new(x - 0.006, y, h) - hull::DOORS[i + 2].hinge) * U;
        let rise = (Vec3::Z + Vec3::X * ((f.rear[1] - f.rear[0]) / (f.rail - f.belt))) * U;
        let right = Vec3::NEG_Y * U;
        patch(s, centre, right * 0.671, rise * 0.222, CHERRY);
        for side in [-1., 1.] {
            patch(s, centre - Vec3::X * (0.002 * U) + rise * (0.098 * side), right * 0.671, rise * 0.01, GOLD);
        }
        let (label, width) = if i == 0 { ("НЕ", 0.25) } else { ("ГЛУШИ", 0.595) };
        sign(s, label, centre - Vec3::X * (0.004 * U), right * width, rise * 0.145, IVORY, false);
    }

    let nose = |t| {
        let [x, h, y] = f.hood_at(t, 0.);
        (Vec3::new(x, y, h + 0.004) - hull::HOOD) * U
    };
    let cross = Vec3::Y * U;
    let road = nose(0.05) - nose(0.94);
    let mid = (nose(0.05) + nose(0.94)) * 0.5;
    patch(&mut van.hood, mid, road, cross * 0.241, CHERRY);
    for side in [-1., 1.] {
        patch(&mut van.hood, mid + cross * (0.112 * side) + z * 0.002, road, cross * 0.01, GOLD);
    }
    for t in [0.2, 0.5, 0.8] {
        patch(&mut van.hood, nose(t) + z * 0.003, road * 0.193, cross * 0.026, Vec3::ONE);
    }
}

/// Пропсы в единицах машины. Начало координат — середина донышка.
fn block3(s: &mut Shape, p: Vec3, size: Vec3, color: Vec3) {
    s.bar(&Transform::from_translation(p * U), size * U, color, mark::SOLID, 0.);
}

fn tube(s: &mut Shape, a: Vec3, b: Vec3, r: f32, color: Vec3) {
    s.rod(a * U, b * U, (r * U, r * U), 8, color, mark::GLOSS, 0.);
}

fn cashbox(s: &mut Shape, n: u8) {
    let v = Vec3::new;
    let brass = Vec3::new(0.63, 0.31, 0.049);
    let metal = Vec3::new(0.19, 0.15, 0.12);
    let shadow = CHERRY * 0.38;
    // Кофр из двух половин. Вдоль стыка идёт латунная отбортовка.
    block3(s, v(0., 0., 0.121), v(0.314, 0.312, 0.222), CHERRY);
    block3(s, v(0., 0., 0.019), v(0.318, 0.316, 0.025), shadow);
    // У канта, прокладки и крышки общие границы: боковины лежат в одной плоскости.
    let mut bottom = 0.193;
    for (top, color) in [(0.205, brass), (0.217, DARK), (0.249, CHERRY)] {
        block3(s, v(0., 0., (bottom + top) * 0.5), v(0.318, 0.316, top - bottom), color);
        bottom = top;
    }
    let label = format!("{n:02}");
    for k in [-1., 1.] {
        let x = Vec3::X * k;
        let side = Vec3::Y * k;
        // Литые башмаки, угловая фурнитура и заклёпки.
        for j in [-1., 1.] {
            let p = v(k * 0.147, j * 0.145, 0.);
            block3(s, p + Vec3::Z * 0.13, v(0.029, 0.029, 0.205), metal);
            for h in [0.021, 0.24] {
                let q = p + Vec3::Z * h;
                block3(s, q, v(0.041, 0.04, 0.042), brass);
                tube(s, q + x * 0.02, q + x * 0.023, 0.006, shadow);
            }
        }
        // С обоих торцов видно номер, даже когда ящик упёрся в борт.
        let end = x * 0.159 + Vec3::Z * 0.103;
        patch(s, end * U, side * (0.214 * U), Vec3::Z * (0.114 * U), shadow);
        sign(s, &label, (end + x * 0.002) * U, side * (0.139 * U), Vec3::Z * (0.083 * U), IVORY, false);
        // Замки с золотыми пломбами.
        block3(s, x * 0.16 + Vec3::Z * 0.21, v(0.009, 0.058, 0.07), brass);
        let seal = x * 0.166 + Vec3::Z * 0.204;
        tube(s, seal - x * 0.003, seal, 0.036, shadow);
        chip(s, (seal + x * 0.002) * U, side * (0.063 * U), Vec3::Z * (0.063 * U), false);
        // Пазы и ухваты по бокам — ровно в точках, куда ложатся лапы.
        block3(s, side * 0.156 + Vec3::Z * 0.115, v(0.181, 0.008, 0.102), shadow);
        for j in [-1., 1.] {
            let p = v(j * 0.067, k * 0.159, 0.145);
            tube(s, p, p + side * 0.02, 0.008, brass);
        }
        tube(s, v(-0.073, k * 0.179, 0.145), v(0.073, k * 0.179, 0.145), 0.01, DARK);
        // Ленты проходят под угольниками и по крышке.
        block3(s, side * 0.111 + Vec3::Z * 0.133, v(0.32, 0.017, 0.24), brass);
    }
    let top = Vec3::Z * (0.251 * U);
    chip(s, top + Vec3::X * (0.041 * U), -Vec3::Y * (0.146 * U), Vec3::X * (0.146 * U), false);
    sign(s, &label, top - Vec3::X * (0.082 * U), -Vec3::Y * (0.113 * U), Vec3::X * (0.061 * U), GOLD, false);
}

/// Пусковые провода и шланг различаются цветом и зажимами.
fn cables(s: &mut Shape, electric: bool) {
    let v = Vec3::new;
    let brass = Vec3::new(0.78, 0.32, 0.046);
    let (height, r) = if electric { (0.017, 0.009) } else { (0.027, 0.014) };
    for k in [1., -1.] {
        let wire = if !electric {
            Vec3::new(0.01, 0.22, 0.07)
        } else if k < 0. {
            Vec3::new(0.72, 0.037, 0.012)
        } else {
            DARK
        };
        let h = if k < 0. { r + height } else { r };
        let point = |i: i32| (Vec2::from_angle(i as f32 * TAU / 20.) * 0.112 * k).extend(h);
        // Непрерывная трубка без граней на стыках.
        let profile: Vec<_> = (0..=8).map(|j| (Vec2::new(0.112, h) + Vec2::from_angle(j as f32 * TAU / 8.) * r) * U).collect();
        s.lathe(&Transform::IDENTITY, &profile, 24, wire, mark::SOLID, 0.);
        for (i, j) in [(0, 1.), (19, -1.)] {
            let p = point(i);
            let q = p + v(k * 0.02, j * k * 0.065, 0.);
            tube(s, p, q, r, wire);
            if electric {
                let edge = q + Vec3::Y * (k * j * 0.034);
                block3(s, edge, v(0.022, 0.072, 0.02), wire);
                for dx in [-0.007, 0.007] {
                    block3(s, edge + v(dx, k * j * 0.046, 0.), v(0.007, 0.038, 0.014), brass);
                }
            } else {
                tube(s, q, q + Vec3::Y * (k * j * 0.035), 0.019, brass);
            }
        }
    }
}

fn battery(s: &mut Shape) {
    let v = Vec3::new;
    let red = v(0.76, 0.034, 0.012);
    block3(s, v(0., 0., 0.083), v(0.262, 0.16, 0.166), DARK);
    block3(s, v(0., 0., 0.164), v(0.271, 0.168, 0.027), v(0.062, 0.057, 0.054));
    for k in [-1., 1.] {
        let p = v(k * 0.098, 0.036, 0.178);
        tube(s, p, p + Vec3::Z * 0.021, 0.019, if k < 0. { red } else { Vec3::splat(0.46) });
        tube(s, v(k * 0.061, 0., 0.178), v(k * 0.061, 0., 0.223), 0.008, DARK);
        let p = v(0., k * 0.081, 0.088);
        patch(s, p * U, Vec3::X * (-k * 0.184 * U), Vec3::Z * (0.081 * U), GOLD);
        for j in [-1., 1.] {
            let q = p + v(j * 0.061, k * 0.002, 0.);
            patch(s, q * U, Vec3::X * (-k * 0.037 * U), Vec3::Z * (0.012 * U), DARK);
            if j < 0. {
                patch(s, q * U, Vec3::X * (-k * 0.012 * U), Vec3::Z * (0.037 * U), DARK);
            }
        }
    }
    tube(s, v(-0.066, 0., 0.223), v(0.066, 0., 0.223), 0.012, red);
}

pub(super) fn prop(w: Ware) -> Shape {
    let mut s = Shape::new(car::CAR_LEAF);
    let v = Vec3::new;
    match w {
        Ware::Case(_, n) => cashbox(&mut s, n),
        Ware::Battery => battery(&mut s),
        Ware::Hose | Ware::Wires => cables(&mut s, w == Ware::Wires),
        Ware::Mirror(_) | Ware::Lid => {
            s = if w == Ware::Lid { hull::glove() } else { hull::mirror() };
            let rot = Quat::from_rotation_y(FRAC_PI_2);
            let (lo, hi) = s.faces().flatten().map(|p| rot * p).fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), p| (lo.min(p), hi.max(p)));
            s.place(0, &Transform::from_translation(-((lo + hi) * 0.5).with_z(lo.z)).with_rotation(rot));
        }
        Ware::Food => {
            // Сэндвич в бумажной обёртке.
            let toast = v(0.73, 0.38, 0.094);
            for (z, h, c) in [(0.016, 0.032, toast), (0.039, 0.014, v(0.64, 0.08, 0.052)), (0.052, 0.012, v(0.12, 0.35, 0.01)), (0.075, 0.034, toast)] {
                block3(&mut s, v(0., 0., z), v(0.154, 0.102, h), c);
            }
            block3(&mut s, v(0., 0., 0.047), v(0.066, 0.106, 0.094), IVORY);
            block3(&mut s, v(0., 0., 0.048), v(0.014, 0.11, 0.095), CHERRY);
        }
        Ware::Trinket => {
            // Пара вишнёвых игральных костей на шнурке.
            for k in [-1., 1.] {
                let p = v(0.047 * k, 0., 0.04);
                block3(&mut s, p, Vec3::splat(0.08), CHERRY);
                for j in [-1., 1.] {
                    for side in [-1., 1.] {
                        if k < 0. && side != j {
                            continue;
                        }
                        let dot = p + v(j * 0.02, side * 0.02, 0.04);
                        tube(&mut s, dot, dot + Vec3::Z * 0.002, 0.007, IVORY);
                    }
                }
                tube(&mut s, p + Vec3::Z * 0.04, p + Vec3::Z * 0.042, 0.007, IVORY);
                tube(&mut s, p + v(0., 0.032, 0.04), v(0., 0.04, 0.145), 0.003, GOLD);
            }
        }
        _ => unreachable!("отдельный комплект реквизита для {w:?}"),
    }
    s
}

/// Цветная печать на накладной. У рисунка на сукне, на дверях и в интерфейсе один контур семёрки.
pub(super) fn badge(images: &mut Assets<Image>) -> Handle<Image> {
    const N: usize = 96;
    let mut strokes = Vec::new();
    seven(|quad, c| strokes.push((quad, c)));
    let mut rgba = Vec::with_capacity(N * N * 4);
    for i in 0..N * N {
        let p = Vec2::new(i as f32 % N as f32 + 0.5, (i / N) as f32 + 0.5) / N as f32 - 0.5;
        let p = Vec2::new(p.x, -p.y);
        let r = p.length();
        let ground = if r < 0.35 {
            Vec3::ONE
        } else if (0.385..0.46).contains(&r) {
            if (p.to_angle() * 8.).sin() >= 0. { CHERRY } else { IVORY }
        } else {
            GOLD
        };
        let color = strokes.iter().rev().find(|(q, _)| (0..4).all(|j| (q[(j + 1) % 4] - q[j]).perp_dot(p - q[j]) <= 0.)).map_or(ground, |(_, c)| *c);
        let rgb = if color == CHERRY {
            [101, 28, 50]
        } else if color == IVORY {
            [255, 240, 206]
        } else if color == GOLD {
            [245, 184, 61]
        } else {
            [255; 3]
        };
        rgba.extend(rgb);
        rgba.push(((0.5 - r) * N as f32 * 255.) as u8);
    }
    let mut img = crate::art::rgba_image(N as u32, N as u32, rgba);
    img.sampler = bevy::image::ImageSampler::linear();
    images.add(img)
}

/// Белые силуэты под тонировку слота и карточки товара.
pub(super) fn icon(images: &mut Assets<Image>, w: Ware) -> Handle<Image> {
    let v = Vec2::new;
    stamp(images, 64, 64, 255, |p| {
        let rect = |x, y, a, b| block(p, v(x, y), v(a, b), 0.045);
        let d = match w {
            Ware::Case(..) => {
                let box_ = rect(0., 0.04, 0.87, 0.68);
                let straps = (0.07 - (p.x.abs() - 0.54).abs()).max(rect(0., -0.19, 0.95, 0.045));
                box_.min(-straps).max(rect(0., -0.19, 0.15, 0.16))
            }
            Ware::Battery => {
                let top = rect(0., -0.49, 0.89, 0.14).max(rect(0., -0.7, 0.67, 0.1).min(p.x.abs() - 0.36));
                let poles = rect(-0.4, 0.2, 0.22, 0.062).max(rect(-0.4, 0.2, 0.062, 0.22)).max(rect(0.4, 0.2, 0.22, 0.062));
                rect(0., 0.22, 0.82, 0.51).min(-poles).max(top)
            }
            Ware::Wires => {
                let clamp = |k: f32| {
                    let q = Vec2::from_angle(k * 0.42).rotate(p - v(k * 0.37, -0.21));
                    let grip = block(q, v(0., 0.14), v(0.135, 0.36), 0.08);
                    let jaws = block(q, v(0., -0.22), v(0.19, 0.21), 0.05);
                    grip.max(jaws.min(-block(q, v(0., -0.36), v(0.077, 0.17), 0.03)))
                };
                clamp(1.).max(clamp(-1.)).max((0.088 - ((p - v(0., 0.24)).length() - 0.57).abs()).min(p.y - 0.15))
            }
            Ware::Hose => (0.12 - (p.length() - 0.52).abs()).max(stick(p, v(-0.84, 0.51), v(0., 0.51), 0.115)).max(rect(-0.76, 0.51, 0.098, 0.21)),
            Ware::Mirror(_) => rect(0., 0., 0.59, 0.87).min(-rect(0., 0., 0.44, 0.73)).max(stick(p, v(-0.3, 0.14), v(0.23, -0.45), 0.07)).max(stick(
                p,
                v(-0.14, 0.32),
                v(0.12, 0.04),
                0.06,
            )),
            Ware::Lid => rect(0., 0., 0.88, 0.58).min(-rect(0., -0.27, 0.28, 0.091)),
            Ware::Door(..) => rect(0., 0., 0.67, 0.85).min(-rect(0., -0.4, 0.52, 0.3)).min(-rect(-0.31, 0.16, 0.19, 0.066)),
            Ware::Food => rect(0., -0.36, 0.77, 0.25).min(0.84 - (p - v(0., 0.12)).length()).max(rect(0., 0.12, 0.83, 0.11)).max(rect(0., 0.48, 0.75, 0.14)),
            Ware::Trinket => block(p, Vec2::ZERO, Vec2::splat(0.77), 0.16).min(p.length() - 0.13).min((p.abs() - 0.42).length() - 0.13),
            _ => 0.,
        };
        d * 26.
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_lid_meets_the_gasket_without_overlap() {
        let model = prop(Ware::Case(1, 1));
        // Снаружи по всему периметру прокладка и крышка должны делить только кромку.
        for (axis, radius) in [(0, 0.159), (1, 0.158)] {
            for side in [-1., 1.] {
                let heights = |color: Vec3| model.faces().zip(model.tints())
                    .filter(move |(face, tint)| Vec3::from(*tint) == color && face.iter().all(|p| (p[axis] / U - side * radius).abs() < 1e-5))
                    .flat_map(|(face, _)| face.map(|p| p.z / U));
                let gasket = heights(DARK).reduce(f32::max).unwrap();
                let lid = heights(CHERRY).reduce(f32::min).unwrap();
                assert!((gasket - lid).abs() < 1e-5, "ось {axis}, сторона {side}: {gasket} и {lid}");
            }
        }
    }

    #[test]
    fn load_fits_between_walls_without_touching_handles() {
        let mut next = f32::NEG_INFINITY;
        for (i, p) in casino::BAYS.into_iter().enumerate() {
            let model = prop(Ware::Case(1, i as u8 + 1));
            let (lo, hi) = model.faces().flatten().map(|q| q / U + p.extend(0.)).fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), q| (a.min(q), b.max(q)));
            assert!(lo.y > next && lo.y > -0.75 && hi.y < 0.75);
            assert!(lo.z.abs() < 0.001 && hi.z < 0.29);
            assert!(hi.x < -0.55, "влез в лавку: {hi}");
            next = hi.y;
        }
    }

    #[test]
    fn rear_words_move_with_their_own_door_and_clear_the_view() {
        let mut van = hull::van();
        let before = [2, 3].map(|i| van.doors[i].panel.faces().count());
        livery(&mut van);
        for (i, count) in before.into_iter().enumerate() {
            let h = hull::DOORS[i + 2];
            let words = &van.doors[i + 2].panel;
            let mut letters = 0;
            for (face, color) in words.faces().zip(words.tints()).skip(count) {
                if Vec3::from(color) == IVORY {
                    letters += 1;
                }
                for q in face {
                    let p = h.hinge + q / U;
                    assert!(p.z > 1.515 && p.z < 1.92 && (p.y * h.hinge.y) > 0.);
                    assert!((h.hinge + h.turn(1.8) * (q / U)).x < car::TAIL + 0.03);
                }
            }
            assert!(letters > 0);
        }
    }

    #[test]
    fn hall_and_shop_have_all_their_letters() {
        for label in ["СЕМЬ ВЁРСТ", "НЕ ГЛУШИ", "КАЗИНО", "СКЛАД", "БОКС", "ТИР", "КАССА", "РЕЙС", "ПОДВАЛ", "ВЫДАЧА", "НЕЧЁТ", "0123456789-:"]
        {
            for c in label.chars().filter(|&c| c != ' ') {
                assert!(!glyph(c).is_empty(), "нет буквы {c} в {label}");
            }
        }
    }
}
