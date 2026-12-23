//! Объёмные чушпаны для игр в объёме (`space`): лепятся кодом из «трубок», красятся цветами своих рисунков,
//! контур — тушью. Каждый сустав — своя сетка; позу каждый кадр считает `pose`.
//!
//! Размеры — в единицах мира: ноги в нуле, рост около 19, лицом к +y, право — +x, верх — z.
use bevy::{asset::RenderAssetUsages, image::ImageSampler, prelude::*};

use crate::{art, common::Anim, space::Shape};

#[path = "figure_cast.rs"]
mod cast;

/// Суставы. У птиц вместо рук крылья; `Wing*` — вторая пара (моль, летучая мышь); `Bucket` — ведро-подлянка.
#[derive(Clone, Copy, PartialEq)]
pub enum Joint {
    Body,
    Head,
    ArmL,
    ArmR,
    LegL,
    LegR,
    Tail,
    WingL,
    WingR,
    Bucket,
}
use Joint::*;
pub const JOINTS: usize = 10;

pub struct Figure {
    /// Ось сустава и сетка; пустых нет.
    pub parts: Vec<(usize, Vec3, Mesh)>,
    pub paint: Image,
    /// Вместо рук крылья.
    pub bird: bool,
}

/// Чушпан `character` в шапке `hat`.
pub fn build(character: usize, hat: usize) -> Figure {
    let mut k = Clay::new();
    let bird = cast::sculpt(&mut k, character, hat);
    let paint = k.image();
    let leaf = paint.size().as_vec2();
    let pivot = k.pivot;
    let parts = k.parts.into_iter().enumerate().filter(|p| !p.1.is_empty()).map(|(i, mut s)| {
        s.fit(leaf);
        (i, pivot[i], s.mesh())
    }).collect();
    Figure { parts, paint, bird }
}

/// Ширина листа краски; высота — сколько понадобится.
const ATLAS: usize = 1024;
/// Точек краски на заказанную точку.
const FINE: f32 = 1.45;
/// Толщина контура, как на рисунках.
const INK_W: f32 = 0.27;
const INK: Vec3 = Vec3::new(27., 20., 16.);

fn hex(c: u32) -> Vec3 {
    Vec3::new((c >> 16) as f32, (c >> 8 & 255) as f32, (c & 255) as f32)
}

/// Точка краски: место на теле в покое, доля пути вдоль трубки.
#[derive(Clone, Copy)]
struct Dab {
    p: Vec3,
    v: f32,
    /// Угол вокруг трубки: 0 — вбок (`side`), четверть оборота — вперёд.
    th: f32,
}
type Brush<'a> = &'a dyn Fn(Dab) -> Vec3;

enum Skin<'a> {
    Flat(u32),
    /// Ширина (вокруг) и высота (вдоль) куска краски в точках.
    Paint(usize, usize, Brush<'a>),
}
use Skin::*;

#[derive(Clone, Copy)]
struct Ring {
    c: Vec3,
    s: Vec3,
    n: Vec3,
    t: Vec3,
    a: f32,
    b: f32,
}
impl Ring {
    fn at(&self, th: f32) -> Vec3 {
        self.c + self.s * self.a * th.cos() + self.n * self.b * th.sin()
    }
}

/// Белок глаза, зубы: по ним кисть не штрихует.
const WHITE: u32 = 0xf4e8d2;

/// Короткие мазки шерсти и складок поверх краски: темнее и светлее основы, к концу тоньше.
fn strokes(q: Vec2) -> f32 {
    let cell = (q / Vec2::new(19., 27.)).floor();
    let mix = |k: f32| ((cell.x * 12.98 + cell.y * 78.2 + k).sin() * 43758.5).rem_euclid(1.);
    let at = q - cell * Vec2::new(19., 27.) - Vec2::new(5. + mix(1.) * 9., 5.);
    let (long, t) = (9. + mix(2.) * 8., at.y / (9. + mix(2.) * 8.));
    let bend = (mix(3.) - 0.5) * 7. * t * t;
    if at.y < 0. || at.y > long || (at.x - bend).abs() > 1.7 * (1. - t * 0.85) { 1. } else if mix(4.) < 0.5 { 0.6 } else if mix(4.) < 0.72 { 1.16 } else { 1. }
}

struct Clay {
    parts: [Shape; JOINTS],
    pivot: [Vec3; JOINTS],
    px: Vec<[u8; 4]>,
    /// Где кончается занятое на листе краски: x, верх полки, её высота.
    pen: (usize, usize, usize),
    flat: Vec<(u32, Vec2)>,
    ink: f32,
}

impl Clay {
    fn new() -> Self {
        Clay { parts: [0; JOINTS].map(|_| Shape::new(Vec2::ONE)), pivot: [Vec3::ZERO; JOINTS], px: vec![], pen: (0, 0, 0), flat: vec![], ink: INK_W }
    }

    fn image(&mut self) -> Image {
        let mut img = art::rgba_image(ATLAS as u32, (self.px.len() / ATLAS) as u32, self.px.iter().flatten().copied().collect());
        img.asset_usage = RenderAssetUsages::RENDER_WORLD;
        img.sampler = ImageSampler::linear();
        art::add_mips(&mut img);
        img
    }

    /// Место под кусок краски `w`×`h` с каймой.
    fn cell(&mut self, w: usize, h: usize) -> (usize, usize) {
        let (w, h) = (w + 8, h + 8);
        if self.pen.0 + w > ATLAS {
            self.pen = (0, self.pen.1 + self.pen.2, 0);
        }
        let at = (self.pen.0, self.pen.1);
        self.pen = (at.0 + w, at.1, self.pen.2.max(h));
        // кратно восьми: мипы делят пополам без остатка
        let rows = (self.pen.1 + self.pen.2).next_multiple_of(8);
        self.px.resize(self.px.len().max(rows * ATLAS), [90, 80, 72, 255]);
        at
    }

    fn flat(&mut self, c: u32) -> Vec2 {
        if let Some(f) = self.flat.iter().find(|f| f.0 == c) {
            return f.1;
        }
        let (x, y) = self.cell(8, 8);
        let v = hex(c);
        for j in y..y + 16 {
            for i in x..x + 16 {
                self.px[j * ATLAS + i] = [v.x as u8, v.y as u8, v.z as u8, 255];
            }
        }
        let uv = Vec2::new(x as f32 + 8., y as f32 + 8.);
        self.flat.push((c, uv));
        uv
    }

    /// Трубка через точки `keys` (место, полуширина вдоль `side`, полутолщина поперёк), концы скруглены.
    fn tube(&mut self, j: Joint, keys: &[(Vec3, f32, f32)], side: Vec3, skin: Skin) {
        const SUB: usize = 4;
        let last = keys.len() - 1;
        let mut line: Vec<(Vec3, f32, f32)> = vec![];
        for i in 0..last {
            let k = |d: isize| keys[(i as isize + d).clamp(0, last as isize) as usize];
            let (p0, p1, p2, p3) = (k(-1), k(0), k(1), k(2));
            for q in 0..SUB + (i == last - 1) as usize {
                let t = q as f32 / SUB as f32;
                let mix = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2. * b + (c - a) * t + (2. * a - 5. * b + 4. * c - d) * t * t + (3. * b - a - 3. * c + d) * t * t * t);
                let v = |f: fn(Vec3) -> f32| mix(f(p0.0), f(p1.0), f(p2.0), f(p3.0));
                line.push((Vec3::new(v(|p| p.x), v(|p| p.y), v(|p| p.z)), mix(p0.1, p1.1, p2.1, p3.1).max(0.), mix(p0.2, p1.2, p2.2, p3.2).max(0.)));
            }
        }
        let n = line.len();
        let mut rings: Vec<Ring> = (0..n)
            .map(|i| {
                let t = (line[(i + 1).min(n - 1)].0 - line[i.saturating_sub(1)].0).normalize_or(Vec3::Z);
                let s = (side - t * side.dot(t)).normalize_or(t.any_orthonormal_vector());
                Ring { c: line[i].0, s, n: t.cross(s), t, a: line[i].1, b: line[i].2 }
            })
            .collect();
        for (end, dir) in [(0, -1.), (n - 1, 1.)] {
            let r = rings[if dir > 0. { rings.len() - 1 } else { end }];
            let deep = r.a.min(r.b);
            if deep < 0.02 {
                continue;
            }
            for k in 1..=4 {
                let (sin, cos) = (k as f32 / 4. * std::f32::consts::FRAC_PI_2).sin_cos();
                let cap = Ring { c: r.c + r.t * dir * deep * sin, a: r.a * cos.max(0.001), b: r.b * cos.max(0.001), ..r };
                if dir > 0. { rings.push(cap) } else { rings.insert(0, cap) }
            }
        }
        self.rings(j, &rings, skin);
    }

    /// Яйцо: середина, полуразмеры, поворот.
    fn blob(&mut self, j: Joint, c: Vec3, r: Vec3, turn: Quat, skin: Skin) {
        let m = Mat3::from_quat(turn);
        let rings: Vec<Ring> = (0..=12)
            .map(|i| {
                let (sin, cos) = (i as f32 / 12. * std::f32::consts::PI).sin_cos();
                let k = sin.max(0.001);
                Ring { c: c - m.z_axis * r.z * cos, s: m.x_axis, n: m.y_axis, t: m.z_axis, a: r.x * k, b: r.y * k }
            })
            .collect();
        self.rings(j, &rings, skin);
    }

    /// Клок шерсти, коготь, перо: от основания к острию.
    fn spike(&mut self, j: Joint, from: Vec3, to: Vec3, w: f32, flat: f32, side: Vec3, c: u32) {
        let mid = from.lerp(to, 0.45);
        self.tube(j, &[(from, w, w * flat), (mid, w * 0.72, w * flat * 0.72), (to, 0.01, 0.01)], side, Flat(c));
    }

    fn rings(&mut self, j: Joint, r: &[Ring], skin: Skin) {
        let big = r.iter().map(|r| r.a.max(r.b)).fold(0., f32::max);
        let row = if big > 2.6 { 29 } else if big > 1. { 19 } else { 11 };
        let mut far = vec![0f32];
        for w in r.windows(2) {
            far.push(far.last().unwrap() + w[0].at(0.).distance(w[1].at(0.)).max(w[0].at(std::f32::consts::FRAC_PI_2).distance(w[1].at(std::f32::consts::FRAC_PI_2))));
        }
        let long = far.last().unwrap().max(1e-3);
        let tau = std::f32::consts::TAU;
        let place: Box<dyn Fn(f32, f32) -> Vec2> = match skin {
            Flat(c) => {
                let at = self.flat(c);
                Box::new(move |_, _| at)
            }
            Paint(w, h, brush) => {
                let (w, h) = ((w as f32 * FINE) as usize, (h as f32 * FINE) as usize);
                let (x0, y0) = self.cell(w, h);
                for y in 0..h + 8 {
                    for x in 0..w + 8 {
                        let mut sum = Vec3::ZERO;
                        for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                            let u = (x as f32 + dx - 4.) / w as f32;
                            let v = ((y as f32 + dy - 4.) / h as f32).clamp(0., 1.);
                            let i = far.partition_point(|f| *f <= v * long).clamp(1, r.len() - 1);
                            let k = ((v * long - far[i - 1]) / (far[i] - far[i - 1]).max(1e-4)).clamp(0., 1.);
                            let th = u * tau;
                            let c = brush(Dab { p: r[i - 1].at(th).lerp(r[i].at(th), k), v, th: th.rem_euclid(tau) }).clamp(Vec3::ZERO, Vec3::splat(255.));
                            sum += if c == hex(WHITE) { c } else { c * strokes(Vec2::new(u * w as f32, v * h as f32)) };
                        }
                        let c = sum * 0.25;
                        self.px[(y0 + y) * ATLAS + x0 + x] = [c.x as u8, c.y as u8, c.z as u8, 255];
                    }
                }
                Box::new(move |u, v| Vec2::new(x0 as f32 + 4. + u * w as f32, y0 as f32 + 4. + v * h as f32))
            }
        };
        let off = self.pivot[j as usize];
        let at = |i: usize, k: i32| r[i].at(k as f32 / (row - 1) as f32 * tau);
        let mut v = Vec::with_capacity(r.len() * row);
        for i in 0..r.len() {
            let (up, down) = ((i + 1).min(r.len() - 1), i.saturating_sub(1));
            for k in 0..row as i32 {
                let along = at(up, k) - at(down, k);
                // на полюсе кольцо стянуто в точку: берём соседнее
                let ring = if r[i].a < 0.05 * big { if i == 0 { up } else { down } } else { i };
                let around = at(ring, k + 1) - at(ring, k - 1);
                let end = if i == 0 { -r[i].t } else { r[i].t };
                let n = if r[i].a.max(r[i].b) < 0.01 * big && (i == 0 || i == r.len() - 1) { end } else { around.cross(along).normalize_or(end) };
                v.push((at(i, k) - off, n, place(k as f32 / (row - 1) as f32, far[i] / long)));
            }
        }
        let ink = self.ink.min(big * 0.5);
        self.parts[j as usize].grid(row, &v, ink);
    }
}

// ---------------------------------------------------------------- поза

/// Что чушпан делает сейчас.
pub struct Act {
    pub anim: Anim,
    /// Сколько уже длится.
    pub t: f32,
    /// Пройденный путь: ноги переставляются по нему и не скользят.
    pub path: f32,
    /// Свой сдвиг дыхания.
    pub seed: f32,
    /// Толчок, 0..1.
    pub shove: f32,
    /// Держит пистолет перед собой.
    pub armed: bool,
}

/// Во сколько раз сустав крупнее вылепленного: голова, кисти и ноги большие, как на рисунке.
pub fn grow(j: usize) -> Vec3 {
    match j {
        j if j == Head as usize || j == Bucket as usize => Vec3::new(1.2, 1.2, 1.14),
        j if j == ArmL as usize || j == ArmR as usize => Vec3::new(1.12, 1.12, 1.08),
        j if j == LegL as usize || j == LegR as usize => Vec3::new(1.05, 1.2, 1.22),
        j if j == Tail as usize => Vec3::splat(1.12),
        _ => Vec3::new(0.94, 0.94, 1.),
    }
}

/// Поза: куда сдвинуть и наклонить всего чушпана и как повёрнут каждый сустав.
pub fn pose(a: &Act, bird: bool) -> (Transform, [Quat; JOINTS]) {
    let (x, y, z) = (Quat::from_rotation_x, Quat::from_rotation_y, Quat::from_rotation_z);
    let mut q = [Quat::IDENTITY; JOINTS];
    let mut root = Transform::IDENTITY;
    let breath = (a.t * 3. + a.seed).sin();
    // руки: взмах вперёд-вверх и в стороны
    let arms = |q: &mut [Quat; JOINTS], l: f32, r: f32, out: f32| {
        if bird {
            (q[ArmL as usize], q[ArmR as usize]) = (y(out + l.abs() * 0.5) * x(l * 0.25), y(-out - r.abs() * 0.5) * x(r * 0.25));
        } else {
            (q[ArmL as usize], q[ArmR as usize]) = (y(out) * x(l), y(-out) * x(r));
        }
    };
    q[Tail as usize] = z((a.t * 2.2 + a.seed).sin() * 0.16);
    (q[WingL as usize], q[WingR as usize]) = (z(breath * 0.06), z(-breath * 0.06));
    match a.anim {
        Anim::Run => {
            let step = a.path * 0.21 + a.seed;
            let (s, c) = step.sin_cos();
            root.translation.z = c.abs() * 2.6 + 0.9;
            root.rotation = x(-0.36) * y(s * 0.06) * z(s * 0.2);
            (q[LegL as usize], q[LegR as usize]) = (x(s * 1.35 + 0.1), x(-s * 1.35 + 0.1));
            arms(&mut q, -s * 1.35, s * 1.35, 0.22);
            // оглядывается: камера сзади, а рожу видно
            q[Head as usize] = x(0.3) * z(0.55 + s * 0.12) * y(-s * 0.06);
            q[Tail as usize] = x(-0.15 + c.abs() * 0.2) * z(-s * 0.28);
            let flap = (step * 2.).sin() * 0.28;
            (q[WingL as usize], q[WingR as usize]) = (z(0.15 + flap), z(-0.15 - flap));
        }
        Anim::Fail => {
            // опрокидывается на спину, лапы врозь
            let k = (a.t / 0.28).min(1.);
            let fall = k * k * (3. - 2. * k);
            let kick = (a.t * 9.).sin() * 0.12 * (1. - (a.t / 2.).min(1.));
            root.rotation = x(1.5 * fall);
            root.translation = Vec3::new(0., 7. * fall, 3.6 * fall + (k * std::f32::consts::PI).sin() * 3.);
            (q[LegL as usize], q[LegR as usize]) = (y(0.35 * fall) * x(0.75 * fall + kick), y(-0.35 * fall) * x(0.55 * fall - kick));
            arms(&mut q, 0.9 * fall, 0.9 * fall, 0.95 * fall);
            q[Head as usize] = x(0.3 * fall) * z((a.t * 5.).sin() * 0.14 * fall);
            q[Tail as usize] = x(-0.9 * fall);
        }
        Anim::Win => {
            let hop = (a.t * 7.).sin().max(0.);
            root.translation.z = hop * 4.5;
            root.rotation = z((a.t * 3.5).sin() * 0.3);
            arms(&mut q, 2. + hop * 0.3, 2.2 - hop * 0.2, 0.3 + hop * 0.5);
            (q[LegL as usize], q[LegR as usize]) = (y(0.2 * hop), y(-0.2 * hop));
            q[Head as usize] = x(0.22);
        }
        _ => {
            root.scale.z = 1. + breath * 0.014;
            arms(&mut q, breath * 0.07, breath * 0.07, 0.03);
            q[Head as usize] = z((a.t * 0.9 + a.seed * 2.).sin() * 0.1) * x(breath * 0.02);
        }
    }
    if a.shove > 0. {
        // выпад: обе лапы вперёд
        root.rotation = x(-0.32 * a.shove) * root.rotation;
        arms(&mut q, 0.75 * a.shove, 0.75 * a.shove, -0.12);
    }
    if a.armed {
        arms(&mut q, 0.62, 0.62, -0.32);
    }
    q[Bucket as usize] = q[Head as usize];
    (root, q)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_fits_every_hat() {
        for who in 0..crate::art_data::CHARACTERS.len() {
            for hat in 0..crate::art_data::HATS.len() {
                let f = build(who, hat);
                assert!(f.parts.len() >= 7, "{who} в шапке {hat}: частей {}", f.parts.len());
                assert!(f.paint.height() <= 1024, "{who} в шапке {hat}: лист {}", f.paint.height());
                for (j, _, m) in &f.parts {
                    let pos = m.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()).unwrap();
                    assert!(pos.iter().flatten().all(|x| x.is_finite() && x.abs() < 25.), "{who} в шапке {hat}: сустав {j}");
                }
            }
        }
    }
}
