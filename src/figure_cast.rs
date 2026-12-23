//! Двенадцать чушпанов и их шапки: из чего слеплены и как раскрашены. Цвета сняты с листов `cast/*.webp`,
//! порядок — `CHARACTERS`. Середина тела — x = 0, поэтому всё парное лепится через `for s in PAIR`.
use super::*; use std::f32::consts::{FRAC_PI_2, TAU};

const PAIR: [f32; 2] = [-1., 1.];
const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const NO: Quat = Quat::IDENTITY;
const DARK: u32 = 0x282420;
const CREAM: u32 = 0xeadcca;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
fn arm(s: f32) -> Joint {
    if s < 0. { ArmL } else { ArmR }
}
fn leg(s: f32) -> Joint {
    if s < 0. { LegL } else { LegR }
}
fn wing(s: f32) -> Joint {
    if s < 0. { WingL } else { WingR }
}
/// Зубцы шерсти: 0..1.
fn saw(t: f32) -> f32 {
    (t.rem_euclid(1.) - 0.5).abs() * 2.
}
/// Внутри (`d` < 0) — `c`, по краю тушь шириной `line`.
fn on(base: Vec3, d: f32, c: u32, line: f32) -> Vec3 {
    if d.abs() < line * 0.5 { INK } else if d < 0. { hex(c) } else { base }
}
/// До овала (меньше нуля — внутри).
fn oval(x: f32, z: f32, rx: f32, rz: f32) -> f32 {
    ((x / rx).hypot(z / rz) - 1.) * rx.min(rz)
}

/// Злой глаз спереди: белок, срезанный бровью, зрачок к переносице.
struct Eye {
    x: f32,
    z: f32,
    rx: f32,
    rz: f32,
    /// На сколько бровь выше середины и как круто падает к носу.
    brow: f32,
    slope: f32,
}
impl Eye {
    fn on(&self, base: Vec3, p: Vec3) -> Vec3 {
        if p.y < 0. {
            return base;
        }
        let (x, z) = (p.x.abs() - self.x, p.z - self.z);
        let lid = z - self.brow - self.slope * x;
        let ball = oval(x, z, self.rx * 1.14, self.rz * 1.14);
        let d = ball.max(lid);
        // бровь толще к переносице
        let brow = lid.abs() < 0.36 - x * 0.1 && x.abs() < self.rx * 1.3;
        let pupil = oval(x + self.rx * 0.32, z + self.rz * 0.2, 0.52, 0.64);
        let glint = oval(x + self.rx * 0.32 - 0.18, z + self.rz * 0.2 - 0.2, 0.17, 0.17);
        // мешок под глазом
        let bag = (oval(x, z + 0.15, self.rx * 1.42, self.rz * 1.42)).abs() < 0.08 && z < -self.rz * 0.75;
        if brow || d.abs() < 0.13 || (bag && d > 0.) { INK } else if d > 0. { base } else if glint < 0. { hex(WHITE) } else if pupil < 0. { INK } else { hex(WHITE) }
    }
}

/// Нога: бедро от `hip`, лодыжка, ступня носком вперёд.
struct Leg {
    x: f32,
    hip: f32,
    r: (f32, f32),
    foot: Vec3,
    c: u32,
    toes: u32,
}
fn legs(k: &mut Clay, l: Leg, paint: Option<Brush>) {
    for s in PAIR {
        let j = leg(s);
        k.pivot[j as usize] = v(s * l.x * 0.7, 0., l.hip);
        let path = [(v(s * l.x * 0.75, 0., l.hip), l.r.0, l.r.0), (v(s * l.x * 1.05, 0.35, l.hip * 0.55), (l.r.0 + l.r.1) * 0.5, (l.r.0 + l.r.1) * 0.5), (v(s * l.x, 0., 1.1), l.r.1, l.r.1)];
        k.tube(j, &path, X, Paint(80, 48, paint.unwrap_or(&|_| hex(l.c))));
        let f = l.foot;
        let toes = |d: Dab| {
            let u = (d.p.x - s * l.x) / f.x;
            if d.p.y > f.y * 0.95 && d.p.z > 0.35 && (u.abs() - 0.33).abs() < 0.07 { INK } else { hex(l.toes) }
        };
        k.blob(j, v(s * l.x * 1.04, f.y * 0.45, f.z * 0.92), v(f.x, f.z, f.y), Quat::from_rotation_x(-FRAC_PI_2), Paint(56, 40, &toes));
    }
}

/// Рука от плеча через локоть к кулаку.
struct Arm {
    from: Vec3,
    elbow: Vec3,
    fist: Vec3,
    r: (f32, f32),
    c: u32,
    hand: u32,
    size: f32,
}
fn arms(k: &mut Clay, a: Arm, paint: Option<Brush>) {
    for s in PAIR {
        let j = arm(s);
        let m = v(s, 1., 1.);
        k.pivot[j as usize] = a.from * m;
        k.tube(j, &[(a.from * m, a.r.0, a.r.0), (a.elbow * m, (a.r.0 + a.r.1) * 0.5, (a.r.0 + a.r.1) * 0.5), (a.fist * m, a.r.1, a.r.1)], X, Paint(72, 64, paint.unwrap_or(&|_| hex(a.c))));
        let f = a.fist * m;
        // пальцы сжаты: три чёрточки спереди
        let knuckles = |d: Dab| {
            let u = (d.p.z - f.z) / a.size;
            let w = (d.p.x - f.x).abs() / a.size;
            if d.p.y > f.y && w < 0.6 && [-0.34, 0.04, 0.42].iter().any(|q| (u - q).abs() < 0.055) { INK } else { hex(a.hand) }
        };
        k.blob(j, f, v(a.size, a.size, a.size * 0.95), NO, Paint(48, 32, &knuckles));
    }
}

/// Туловище: кольца (y, z, полуширина, полутолщина) снизу вверх.
fn trunk(k: &mut Clay, keys: &[(f32, f32, f32, f32)], skin: Skin) {
    let keys: Vec<_> = keys.iter().map(|q| (v(0., q.0, q.1), q.2, q.3)).collect();
    k.tube(Body, &keys, X, skin);
}

/// Ухо: лепесток от головы к кончику, спереди — другое нутро.
fn ear(k: &mut Clay, at: Vec3, tip: Vec3, w: f32, round: bool, c: u32, inside: u32) {
    for s in PAIR {
        let m = v(s, 1., 1.);
        let (a, b) = (at * m, tip * m);
        let axis = (b - a).normalize();
        let paint = |d: Dab| {
            // на сколько от середины уха вбок, доля полуширины
            let across = d.th.cos().abs();
            let edge = if round { 0.72 } else { 0.62 };
            if d.th.sin() > 0. { on(hex(c), (across - edge).max(0.1 - d.v).max(d.v - 0.86) * w, inside, 0.2) } else { hex(c) }
        };
        let keys: Vec<(Vec3, f32, f32)> = if round {
            (0..=6).map(|i| i as f32 / 6.).map(|t| (a.lerp(b, t), w * (1. - (t * 1.75 - 0.75).max(-0.55).powi(2)).max(0.0).sqrt(), 0.5 * (1.02 - t * t).max(0.).sqrt())).collect()
        } else {
            vec![(a, w * 0.9, 0.7), (a.lerp(b, 0.35), w, 0.6), (a.lerp(b, 0.72), w * 0.55, 0.45), (b, 0.03, 0.03)]
        };
        k.tube(Head, &keys, axis.cross(Y).normalize() * -1., Paint(72, 56, &paint));
    }
}

/// Перья крыла поверх него: ряды острых концов.
fn feathers(d: Dab, base: u32, dark: u32, ranks: f32) -> Vec3 {
    let along = d.v * ranks;
    let tip = saw(d.p.y * 0.42 + along.floor() * 0.5) * 0.45;
    let f = along.fract();
    if f > 0.95 - tip && f < 1.08 - tip { INK } else if f > 0.75 - tip { hex(dark) } else { hex(base) }
}

/// Место шапки: середина края, половина ширины головы, наклон назад.
struct Crown(Vec3, f32, f32);

/// Чушпан `who` в шапке `hat`; правда — вместо рук крылья.
pub fn sculpt(k: &mut Clay, who: usize, hat: usize) -> bool {
    let crown = match who {
        0 => enot(k),
        1 => golub(k),
        2 => krysa(k),
        3 => vorona(k),
        4 => zhaba(k),
        5 => opossum(k),
        6 => chayka(k),
        7 => mysh(k),
        8 => lisa(k),
        9 => blokha(k),
        10 => mol(k),
        _ => krot(k),
    };
    self::hat(k, Head, hat, &crown);
    k.pivot[Bucket as usize] = k.pivot[Head as usize];
    self::hat(k, Bucket, 4, &Crown(crown.0 - Vec3::Z * crown.1 * 0.35, crown.1 * 1.12, crown.2));
    matches!(who, 1 | 6)
}

fn enot(k: &mut Clay) -> Crown {
    const FUR: u32 = 0xa99b92;
    const SUIT: u32 = 0x27484c;
    let stripes = |x: f32| (x.abs() - 0.42).abs() < 0.24;
    let suit = |d: Dab| if (d.p.y > 0. && d.p.x.abs() < 0.13) || (d.p.z - 5.9).abs() < 0.12 { INK } else { hex(SUIT) };
    trunk(k, &[(0., 4., 2.9, 2.5), (0.1, 6., 3.3, 2.9), (0.2, 8.2, 3.2, 2.7), (0.2, 10., 2.3, 2.)], Paint(120, 64, &suit));
    let trousers = |d: Dab| if d.th.cos() * d.p.x.signum() > 0. && stripes(d.p.y * 1.1) { hex(CREAM) } else { hex(SUIT) };
    legs(k, Leg { x: 2.1, hip: 4.6, r: (1.9, 1.35), foot: v(1.5, 2.3, 0.95), c: SUIT, toes: 0xb8a99d }, Some(&trousers));
    let sleeve = |d: Dab| if d.v > 0.86 { hex(CREAM) } else if d.v > 0.82 { INK } else if d.th.cos() * d.p.x.signum() > 0. && stripes(d.th.sin() * 1.3) { hex(CREAM) } else { hex(SUIT) };
    arms(k, Arm { from: v(2.9, 0., 9.), elbow: v(4.7, -0.3, 6.7), fist: v(4.1, 2.9, 6.), r: (1.5, 1.2), c: SUIT, hand: 0x9d8d83, size: 1.55 }, Some(&sleeve));
    // косынка: узел сзади, угол на груди
    k.tube(Body, &[(v(0., 0.2, 9.1), 2.9, 2.6), (v(0., 0.2, 10.3), 2.6, 2.3)], X, Flat(0xb8493c));
    k.tube(Body, &[(v(0., 2.6, 9.9), 2., 0.4), (v(0., 3., 8.6), 1.1, 0.35), (v(0., 3.1, 7.2), 0.03, 0.03)], X, Flat(0xb8493c));
    for s in PAIR {
        k.spike(Body, v(s * 0.4, -2.5, 9.6), v(s * 2.2, -4., 8.6), 0.7, 0.45, Vec3::Z, 0xb8493c);
    }
    let coat = |d: Dab| {
        let (x, z) = (d.p.x.abs(), d.p.z);
        let mut c = hex(FUR);
        if d.p.y > -1. {
            let droop = z + (x - 1.4).max(0.) * 0.34;
            if x > 0.5 && (15.4..16.5).contains(&droop) || (droop < 12.4 && x > 1.8) { c = hex(CREAM) }
            c = on(c, (droop - 13.9).abs() - 1.55 + (x - 4.4).max(0.) * 0.5, DARK, 0.);
            if x < 0.55 && z > 13.5 { c = hex(0x5e534c) }
        }
        Eye { x: 2.1, z: 13.7, rx: 1.35, rz: 1.25, brow: 0.35, slope: 0.42 }.on(c, d.p)
    };
    head(k, v(0., 0.4, 13.7), v(5.2, 4.5, 4.2), 10., Paint(220, 112, &coat));
    muzzle(k, v(0., 4.1, 12.2), v(0., 6.9, 12.5), (2.4, 1.7), 1.1, CREAM, 0xe2d3c1, DARK, 0.85);
    for s in PAIR {
        for (z, l) in [(12.9, 7.), (11.7, 6.5)] {
            k.spike(Head, v(s * 4., -0.2, z), v(s * l, -0.7, z - 1.), 1.2, 0.8, Vec3::Z, FUR);
        }
    }
    for (x, z) in [(-1.2, 19.6), (0.2, 20.5), (1.4, 19.3)] {
        k.spike(Head, v(x * 0.7, 0.4, 17.2), v(x * 1.3, -1.2, z), 0.9, 0.7, X, 0x847a71);
    }
    ear(k, v(3.3, -0.2, 16.6), v(5.1, -0.4, 21.2), 1.95, true, FUR, DARK);
    let rings = |d: Dab| if d.v > 0.9 || saw(d.v * 5.2) + saw(d.th * 2.4) * 0.12 > 0.56 { hex(DARK) } else { hex(0xb3a398) };
    tail(k, &[(v(0., -2., 4.6), 0.9), (v(0.4, -4.6, 4.4), 1.9), (v(1., -6.6, 7.4), 2.5), (v(1.2, -6.9, 11.), 2.3), (v(1., -6., 13.6), 0.9)], Paint(100, 140, &rings));
    // хвост и загривок топорщатся
    for (at, dir, r, c) in [(v(0.4, -4.6, 4.4), v(0., -1., 1.), 1.9, 0xb3a398), (v(1., -6.7, 8.2), v(0., 0., 1.6), 2.4, DARK), (v(1.2, -6.8, 11.), v(0., 0., 1.6), 2.2, 0xb3a398)] {
        shag(k, Tail, at, dir, r, 8, c);
    }
    // молния и карманы куртки
    k.blob(Body, v(0., 3.1, 6.7), v(0.28, 0.25, 0.5), NO, Flat(0xe0ab2e));
    Crown(v(0., 0.1, 16.3), 4.5, 0.05)
}

fn head(k: &mut Clay, c: Vec3, r: Vec3, neck: f32, skin: Skin) {
    k.pivot[Head as usize] = v(0., 0., neck);
    k.blob(Head, c, r, NO, skin);
}

/// Морда: клином от головы к носу, пасть — тёмная черта, на конце нос.
#[allow(clippy::too_many_arguments)]
fn muzzle(k: &mut Clay, from: Vec3, to: Vec3, r: (f32, f32), tip: f32, top: u32, under: u32, nose: u32, nose_r: f32) {
    let mouth = |d: Dab| {
        let t = ((d.p.y - from.y) / (to.y - from.y)).clamp(0., 1.);
        let line = from.z.lerp(to.z, t) - r.1 * 0.36 + (1. - t) * d.p.x.abs() * 0.35;
        // ухмылка: ряд зубов под чертой, к щеке сходит на нет
        let gap = 0.75 * (1. - ((t - 0.5) / 0.4).powi(2));
        let below = line - d.p.z;
        if gap > 0. && below > 0.1 && below < gap {
            return if saw(d.p.y * 1.25) < 0.16 { INK } else { hex(WHITE) };
        }
        if gap > 0. && (below - gap).abs() < 0.12 { INK } else { on(hex(top), d.p.z - line, under, 0.26) }
    };
    k.tube(Head, &[(from, r.0, r.1), (from.lerp(to, 0.5), (r.0 + tip) * 0.52, (r.1 + tip) * 0.52), (to, tip, tip * 0.9)], X, Paint(112, 64, &mouth));
    k.blob(Head, to + v(0., tip * 0.55, tip * 0.5), Vec3::splat(nose_r) * v(1.15, 0.9, 0.85), NO, Flat(nose));
}

fn tail(k: &mut Clay, keys: &[(Vec3, f32)], skin: Skin) {
    k.pivot[Tail as usize] = keys[0].0;
    let keys: Vec<_> = keys.iter().map(|q| (q.0, q.1, q.1)).collect();
    k.tube(Tail, &keys, X, skin);
}

/// Воротник из клочьев вокруг оси `dir`: `n` штук, корни на радиусе `r`, острия дальше на `dir`.
fn shag(k: &mut Clay, j: Joint, at: Vec3, dir: Vec3, r: f32, n: usize, c: u32) {
    let axis = dir.normalize();
    let s = axis.any_orthonormal_vector();
    for i in 0..n {
        let (sin, cos) = ((i as f32 + 0.3 * saw(i as f32 * 0.37)) / n as f32 * TAU).sin_cos();
        let out = s * cos + axis.cross(s) * sin;
        k.spike(j, at + out * r * 0.8, at + out * r * 1.3 + dir * (0.8 + 0.4 * saw(i as f32 * 0.29)), r * 0.42, 0.6, axis.cross(out), c);
    }
}

/// Птичья нога: голая лапа с тремя пальцами.
fn claws(k: &mut Clay, x: f32, hip: f32, c: u32) {
    for s in PAIR {
        let j = leg(s);
        k.pivot[j as usize] = v(s * x, 0., hip);
        k.tube(j, &[(v(s * x, 0., hip), 0.75, 0.75), (v(s * x, 0.1, 0.7), 0.5, 0.5)], X, Flat(c));
        for (dx, dy) in [(-1.5, 2.6), (0., 3.2), (1.5, 2.6), (0., -1.7)] {
            k.tube(j, &[(v(s * x, 0., 0.55), 0.55, 0.45), (v(s * x + dx * 0.6, dy * 0.6, 0.6), 0.5, 0.42), (v(s * x + dx, dy, 0.35), 0.18, 0.18)], X, Flat(c));
        }
    }
}

/// Сложенное крыло вдоль бока; перья рисует `paint`, на конце — маховые.
fn folded(k: &mut Clay, x: f32, top: Vec2, tip: Vec2, w: f32, paint: Brush, quill: u32) {
    for s in PAIR {
        let j = arm(s);
        let at = |t: f32, out: f32| v(s * (x + out), top.x + (tip.x - top.x) * t, top.y + (tip.y - top.y) * t);
        k.pivot[j as usize] = at(0., 0.);
        k.tube(j, &[(at(0., -0.3), w * 0.75, 0.8), (at(0.3, 0.35), w, 0.95), (at(0.65, 0.1), w * 0.8, 0.75), (at(0.95, -0.7), w * 0.35, 0.4)], Y, Paint(120, 80, paint));
        for i in 0..3 {
            let f = i as f32;
            k.spike(j, at(0.62, -0.1) + v(0., f * 0.9 - 0.9, -f * 0.5), at(1.12 - f * 0.1, -0.9) + v(0., f * 1. - 0.3, -f * 0.3), 1., 0.4, Y, quill);
        }
    }
}

fn golub(k: &mut Clay) -> Crown {
    let coat = |d: Dab| {
        let z = d.p.z + saw(d.th * 3.2) * 1.1;
        let c = if z > 13.2 { 0x737895 } else if z > 11.3 { 0x5aa58f } else if z > 9.9 { 0x8583a0 } else { 0xb7b4bb };
        let c = if d.p.y < -0.5 && z < 9.9 { 0x9a98a4 } else { c };
        Eye { x: 1.75, z: 16.9, rx: 1.25, rz: 1.1, brow: 0.3, slope: 0.4 }.on(hex(c), d.p)
    };
    k.pivot[Head as usize] = v(0., 0.4, 11.5);
    trunk(k, &[(-1.2, 3.6, 2.1, 2.4), (-0.4, 5.6, 4.2, 4.5), (0.2, 8.2, 4.6, 4.6), (0.6, 10.6, 3.7, 3.7), (0.6, 12.4, 2.9, 2.9)], Paint(150, 96, &coat));
    k.tube(Head, &[(v(0., 0.6, 11.), 3.2, 3.2), (v(0., 0.7, 13.6), 2.9, 2.9), (v(0., 0.9, 16.4), 3.4, 3.4), (v(0., 0.9, 18.), 2.8, 2.8), (v(0., 0.9, 18.9), 1.6, 1.6)], X, Paint(180, 110, &coat));
    beak(k, v(0., 3.8, 16.), v(0., 7.4, 14.7), 1.15, 0x8b8578);
    k.blob(Head, v(0., 4.6, 16.7), v(1., 0.8, 0.6), NO, Flat(CREAM));
    claws(k, 1.9, 3.8, 0xd08a45);
    let wing = |d: Dab| if d.v > 0.36 { feathers(d, 0x8d8a99, 0x4a4754, 4.) } else { hex(0xa9a6b2) };
    folded(k, 4.3, Vec2::new(0.8, 9.8), Vec2::new(-6.4, 4.2), 3.3, &wing, 0x4a4754);
    for s in [-1., 0., 1.] {
        k.spike(Tail, v(s * 0.9, -3.2, 5.2), v(s * 1.8, -8.6, 3.2), 1.3, 0.35, X, 0x6d6a78);
    }
    k.pivot[Tail as usize] = Vec3::ZERO;
    shag(k, Head, v(0., 0.7, 12.6), v(0., 0., -1.4), 3., 10, 0x5aa58f);
    for s in PAIR {
        shag(k, leg(s), v(s * 1.9, 0., 3.9), v(0., 0., -1.2), 1.4, 6, 0xb7b4bb);
    }
    Crown(v(0., 0.7, 17.4), 3.3, 0.08)
}

fn beak(k: &mut Clay, from: Vec3, to: Vec3, r: f32, c: u32) {
    k.tube(Head, &[(from, r, r * 0.9), (from.lerp(to, 0.55) + Vec3::Z * 0.35, r * 0.75, r * 0.65), (to, 0.1, 0.1)], X, Flat(c));
}

fn krysa(k: &mut Clay) -> Crown {
    const FUR: u32 = 0x94817b;
    const SKIN: u32 = 0xe39184;
    // майка: лямки на плечах, вырез спереди и сзади
    let vest = |d: Dab| {
        let neck = if d.p.y > 0. { 8.3 } else { 8.9 };
        let strap = (d.p.x.abs() - 1.25).abs() < 0.5;
        let cloth = d.p.z > 4.6 && (d.p.z < neck || strap) && d.p.x.abs() < 2.3 + (8. - d.p.z).max(0.) * 0.5;
        let edge = (d.p.z - 4.6).abs() < 0.14 || (!strap && (d.p.z - neck).abs() < 0.14);
        if edge { INK } else if cloth { hex(0xf1bd47) } else { hex(FUR) }
    };
    trunk(k, &[(0., 3.6, 1.7, 1.6), (0.1, 5.2, 2.3, 2.), (0., 7.4, 2.1, 1.8), (0., 9.4, 1.6, 1.4), (0.3, 11., 1.2, 1.2)], Paint(140, 100, &vest));
    legs(k, Leg { x: 2., hip: 4.4, r: (1.35, 0.75), foot: v(1.2, 2.5, 0.7), c: FUR, toes: SKIN }, None);
    arms(k, Arm { from: v(1.9, 0., 8.9), elbow: v(3.6, -0.7, 6.8), fist: v(3.3, 2.5, 6.2), r: (0.85, 0.65), c: FUR, hand: SKIN, size: 1.35 }, None);
    let coat = |d: Dab| Eye { x: 1.65, z: 14.4, rx: 1.3, rz: 1.25, brow: 0.35, slope: 0.4 }.on(hex(FUR), d.p);
    head(k, v(0., 0.4, 13.7), v(3.6, 3.5, 3.1), 10.8, Paint(170, 90, &coat));
    muzzle(k, v(0., 3., 12.8), v(0., 7.8, 13.), (2.1, 1.6), 0.95, FUR, 0xa8958c, SKIN, 1.05);
    for s in PAIR {
        k.blob(Head, v(s * 0.52, 6.1, 11.3), v(0.5, 0.25, 0.95), NO, Flat(0xf4e8d2));
        k.spike(Head, v(s * 2.6, -0.4, 11.8), v(s * 4.4, -1., 10.4), 0.9, 0.8, Vec3::Z, FUR);
        k.spike(Head, v(s * 0.6, -0.3, 16.2), v(s * 1.1, -1.4, 18.2), 0.6, 0.7, X, FUR);
    }
    ear(k, v(2.4, -0.4, 15.2), v(5.8, -0.6, 21.4), 3.2, true, FUR, SKIN);
    let bands = |d: Dab| if saw(d.v * 13.) < 0.16 { hex(0xa8574c) } else { hex(SKIN) };
    tail(k, &[(v(0., -1.4, 4.2), 0.75), (v(0.3, -4.2, 2.2), 0.62), (v(1.6, -7.2, 3.2), 0.55), (v(2.4, -7.6, 6.4), 0.48), (v(1.4, -6.6, 8.8), 0.36), (v(0.6, -7.6, 10.4), 0.05)], Paint(24, 160, &bands));
    shag(k, Body, v(0., 0.2, 10.4), v(0., 0., -1.5), 1.7, 8, FUR);
    for s in PAIR {
        shag(k, arm(s), v(s * 3.5, 1.2, 6.5), v(0., -0.9, 0.4), 0.85, 5, FUR);
    }
    Crown(v(0., 0.1, 15.6), 3.3, 0.06)
}

fn vorona(k: &mut Clay) -> Crown {
    const BLACK: u32 = 0x2e2c2f;
    let coat = |d: Dab| if saw(d.p.z * 0.45 + saw(d.th * 2.2) * 0.45) > 0.93 { hex(0x56535a) } else { hex(BLACK) };
    trunk(k, &[(-1.2, 3.4, 1.9, 2.1), (-0.5, 5.4, 3.4, 3.5), (0., 8., 3.5, 3.3), (0.1, 10.4, 2.4, 2.3)], Paint(130, 90, &coat));
    claws(k, 1.8, 3.8, 0x625f63);
    let wing = |d: Dab| feathers(d, 0x3b383e, 0x5b585f, 5.);
    for s in PAIR {
        let j = arm(s);
        k.pivot[j as usize] = v(s * 3., 0., 9.4);
        k.tube(j, &[(v(s * 3., 0.2, 9.6), 1.8, 0.9), (v(s * 4.1, -0.7, 7.2), 2.4, 0.95), (v(s * 3.9, -2.4, 4.4), 1.5, 0.6)], Y, Paint(100, 72, &wing));
        for i in 0..3 {
            let f = i as f32;
            k.spike(j, v(s * 4., -1.4 - f * 0.7, 5.8 + f * 0.8), v(s * 4.2, -4. - f * 1.1, 2.6 + f * 1.5), 0.85, 0.5, Y, 0x3b383e);
        }
        k.tube(j, &[(v(s * 4., 0.6, 7.6), 0.85, 0.85), (v(s * 3.8, 2.8, 6.8), 0.7, 0.7)], X, Flat(BLACK));
        k.blob(j, v(s * 3.7, 3.4, 6.8), Vec3::splat(1.35), NO, Flat(0x56535a));
        k.spike(Tail, v(s * 0.8, -3., 5.), v(s * 1.7, -7.6, 2.4), 1.2, 0.4, X, BLACK);
    }
    let face = |d: Dab| Eye { x: 1.8, z: 14.7, rx: 1.35, rz: 1.2, brow: 0.35, slope: 0.42 }.on(coat(d), d.p);
    head(k, v(0., 0.4, 14.), v(3.9, 3.9, 3.7), 10.6, Paint(190, 100, &face));
    // хохол назад
    for (x, y, z) in [(0., -5.4, 18.6), (1.5, -5.2, 16.6), (-1.5, -5.2, 16.8), (0.8, -5.6, 14.4), (-0.9, -5.4, 14.), (0., -4.4, 12.)] {
        k.spike(Head, v(x * 0.9, -1.6, 13.4 + (z - 13.4) * 0.5), v(x * 1.5, y, z), 1.5, 0.8, X, BLACK);
    }
    k.tube(Head, &[(v(0., 3.3, 14.4), 1.5, 1.2), (v(0., 6., 14.9), 1.1, 0.8), (v(0., 8.9, 13.7), 0.08, 0.08)], X, Flat(0x6b686c));
    k.tube(Head, &[(v(0., 3.3, 12.7), 1.3, 0.7), (v(0., 5.8, 11.9), 0.8, 0.45), (v(0., 7.6, 11.4), 0.08, 0.08)], X, Flat(0x6b686c));
    k.blob(Head, v(0., 4.6, 13.2), v(0.9, 1.5, 0.35), NO, Flat(0xc8655a));
    // ключ в клюве
    const GOLD: u32 = 0xe0ab2e;
    let ring = |r: f32, at: Vec3| -> Vec<(Vec3, f32, f32)> { (0..=10).map(|i| i as f32 / 10. * TAU).map(|a| (at + v(a.cos() * r, 0., a.sin() * r), 0.2, 0.2)).collect() };
    k.tube(Head, &ring(1., v(0., 6.6, 11.2)), Y, Flat(GOLD));
    k.tube(Head, &ring(0.85, v(0., 6.6, 9.5)), Y, Flat(GOLD));
    k.tube(Head, &[(v(0., 6.6, 8.7), 0.28, 0.28), (v(0., 6.6, 5.6), 0.28, 0.28)], X, Flat(GOLD));
    for z in [5.8, 6.7] {
        k.tube(Head, &[(v(0., 6.6, z), 0.24, 0.24), (v(1.1, 6.6, z), 0.24, 0.24)], Y, Flat(GOLD));
    }
    shag(k, Body, v(0., 0.1, 10.6), v(0., 0., -1.6), 2.9, 9, 0x3b383e);
    for s in PAIR {
        shag(k, leg(s), v(s * 1.8, 0., 3.9), v(0., 0., -1.2), 1.2, 6, BLACK);
    }
    Crown(v(0., 0.1, 16.3), 3.6, 0.1)
}

fn zhaba(k: &mut Clay) -> Crown {
    const SKIN: u32 = 0xa79a4e;
    let warts = |d: Dab| {
        let g = Vec2::new(d.p.x * 0.42 + d.p.y * 0.21, d.p.z * 0.4 - d.p.y * 0.24 + 0.3);
        let cell = g.floor();
        let mix = (cell.x * 12.98 + cell.y * 78.2).sin() * 43758.5;
        let r = mix.rem_euclid(1.);
        let at = g - cell - Vec2::new(0.35 + r * 0.3, 0.4 + (r * 7.).fract() * 0.2);
        if at.length() < 0.12 + 0.13 * r { hex(0x6a5f33) } else { hex(SKIN) }
    };
    let body = |d: Dab| {
        let belly = oval(d.p.x, d.p.z - 6.3, 3.9, 4.2);
        if d.p.y > 0. { on(warts(d), belly, 0xf4e0b6, 0.22) } else { warts(d) }
    };
    trunk(k, &[(0., 2.8, 3.4, 3.1), (0.2, 5., 5., 4.5), (-0.2, 8., 4.9, 4.4), (-0.4, 11., 4.2, 3.7)], Paint(170, 100, &body));
    legs(k, Leg { x: 3.6, hip: 3.6, r: (1.9, 1.05), foot: v(1.7, 2.6, 0.75), c: SKIN, toes: SKIN }, Some(&warts));
    arms(k, Arm { from: v(4.3, 0., 9.), elbow: v(6., -0.4, 6.2), fist: v(4.8, 3.2, 5.2), r: (1.6, 1.1), c: SKIN, hand: SKIN, size: 1.6 }, Some(&warts));
    let coat = |d: Dab| {
        let (x, z) = (d.p.x.abs(), d.p.z);
        let mouth = z - 11.9 + x * x * 0.045;
        let c = if d.p.y > 0. { on(warts(d), mouth, 0xf4e0b6, 0.34) } else { warts(d) };
        if d.p.y > 0. && oval(x - 0.6, z - 13., 0.22, 0.16) < 0. { INK } else { c }
    };
    head(k, v(0., 1.1, 12.4), v(5.5, 4.4, 3.2), 9.6, Paint(200, 90, &coat));
    for s in PAIR {
        let ball = |d: Dab| {
            let q = v(d.p.x * s, d.p.y, d.p.z);
            Eye { x: 2.5, z: 15.6, rx: 1.35, rz: 1.25, brow: 0.35, slope: 0.4 }.on(hex(SKIN), q)
        };
        k.blob(Head, v(s * 2.6, 1.8, 15.4), v(2., 1.9, 1.9), NO, Paint(100, 64, &ball));
        k.blob(Body, v(s * 2.4, -3.4, 10.6), v(0.9, 0.7, 0.9), NO, Flat(0x8f8443));
        k.blob(Body, v(s * 1.2, -4.2, 7.6), v(0.8, 0.6, 0.8), NO, Flat(0x8f8443));
        k.blob(Body, v(s * 3.4, -3.2, 6.6), v(0.8, 0.7, 0.8), NO, Flat(0x8f8443));
    }
    // бородавки спереди, перепонки между пальцами
    for (x, y, z) in [(4.4, 1.8, 13.6), (-4.6, 1.4, 12.6), (3.6, 3.4, 14.2), (-1.1, 4.4, 14.4)] {
        k.blob(Head, v(x, y, z), Vec3::splat(0.5), NO, Flat(0x8f8443));
    }
    Crown(v(0., 0.4, 15.4), 4., 0.04)
}

fn opossum(k: &mut Clay) -> Crown {
    const FUR: u32 = 0x958682;
    const SKIN: u32 = 0xdb978f;
    let coat = |d: Dab| if d.p.z + saw(d.th * 3.4) * 1.3 < 4.6 { hex(0x2c2422) } else if saw(d.p.z * 0.55 + saw(d.th * 3.) * 0.4) > 0.94 { hex(0x5e5353) } else { hex(FUR) };
    trunk(k, &[(0., 3., 2.6, 2.4), (0., 5.4, 3.7, 3.3), (0., 8., 3.4, 3.), (0.2, 10.6, 2.5, 2.3)], Paint(150, 96, &coat));
    for i in 0..9 {
        let a = i as f32 / 9. * TAU;
        k.spike(Body, v(a.cos() * 3., a.sin() * 2.6, 5.4), v(a.cos() * 4.3, a.sin() * 3.8, 3.4), 0.9, 0.7, Vec3::Z.cross(v(a.cos(), a.sin(), 0.)), FUR);
    }
    legs(k, Leg { x: 2.1, hip: 4.2, r: (1.6, 0.9), foot: v(1.3, 2.4, 0.75), c: 0x2c2422, toes: SKIN }, None);
    arms(k, Arm { from: v(2.8, 0., 9.), elbow: v(4.4, -0.4, 6.8), fist: v(3.7, 2.9, 6.), r: (1.25, 0.8), c: 0x3b2f2c, hand: SKIN, size: 1.4 }, None);
    let face = |d: Dab| {
        let mask = d.p.y > -0.6 + saw(d.p.z * 0.7) * 1.1 && d.p.z < 17.2 - d.p.x.abs() * 0.1;
        let c = if mask { hex(0xeee0d2) } else { hex(FUR) };
        Eye { x: 1.75, z: 14.7, rx: 1.3, rz: 1.2, brow: 0.35, slope: 0.4 }.on(c, d.p)
    };
    head(k, v(0., 0.4, 14.), v(4.1, 3.9, 3.5), 10.6, Paint(190, 100, &face));
    muzzle(k, v(0., 3.2, 13.2), v(0., 7.6, 13.4), (2.2, 1.7), 0.85, 0xeee0d2, 0xe0ccbc, SKIN, 0.95);
    k.tube(Head, &[(v(0.5, 5.6, 12.3), 0.75, 0.3), (v(0.8, 6.3, 11.2), 0.8, 0.3), (v(0.9, 6.2, 10.), 0.5, 0.25)], X, Flat(0xd1817a));
    for s in PAIR {
        k.spike(Head, v(s * 3., -0.4, 12.2), v(s * 5.2, -1., 10.8), 1.1, 0.8, Vec3::Z, 0xeee0d2);
        k.spike(Head, v(s * 0.6, -0.4, 16.8), v(s * 1.4, -1.6, 19.2), 0.7, 0.7, X, 0x5e5353);
    }
    ear(k, v(2.7, -0.3, 16.2), v(4.6, -0.5, 20.4), 1.95, true, 0x3b3230, 0x5e5052);
    let bands = |d: Dab| if saw(d.v * 12.) < 0.16 { hex(0xa0605a) } else { hex(SKIN) };
    tail(k, &[(v(0., -2.2, 3.6), 0.85), (v(0.6, -5.2, 2.6), 0.7), (v(2., -7.6, 4.6), 0.6), (v(2., -7.2, 7.4), 0.5), (v(0.6, -6.2, 7.6), 0.4), (v(0.2, -6.6, 6.2), 0.2)], Paint(24, 150, &bands));
    shag(k, Body, v(0., 0.1, 10.8), v(0., 0., -1.7), 2.6, 9, FUR);
    Crown(v(0., 0.1, 16.1), 3.6, 0.05)
}

fn chayka(k: &mut Clay) -> Crown {
    const PLUME: u32 = 0xefe4d4;
    let coat = |d: Dab| Eye { x: 1.6, z: 16., rx: 1.15, rz: 1., brow: 0.25, slope: 0.4 }.on(hex(PLUME), d.p);
    trunk(k, &[(-1.6, 4., 1.9, 2.4), (-0.8, 5.8, 3.7, 4.2), (0., 8., 3.7, 4.), (0.6, 9.8, 2.5, 2.6)], Flat(PLUME));
    k.pivot[Head as usize] = v(0., 0.5, 10.4);
    k.tube(Head, &[(v(0., 0.6, 9.6), 2.5, 2.5), (v(0., 1.1, 12.), 1.75, 1.75), (v(0., 0.9, 14.), 2.3, 2.3), (v(0., 0.9, 16.), 3., 3.), (v(0., 0.7, 17.8), 2., 2.), (v(0., 0.7, 18.4), 1., 1.)], X, Paint(170, 120, &coat));
    // разинутый клюв
    k.tube(Head, &[(v(0., 3.1, 15.9), 1.25, 1.), (v(0., 6., 17.2), 0.95, 0.8), (v(0., 8.4, 17.4), 0.75, 0.7), (v(0., 9.6, 15.9), 0.08, 0.08)], X, Flat(0xe39b3d));
    k.tube(Head, &[(v(0., 3., 14.6), 1.15, 0.7), (v(0., 5.4, 12.8), 0.85, 0.55), (v(0., 7.4, 11.4), 0.1, 0.1)], X, Flat(0xe39b3d));
    k.blob(Head, v(0., 4.4, 14.6), v(0.8, 1.6, 0.4), Quat::from_rotation_x(-0.3), Flat(0xc4554c));
    claws(k, 1.7, 4.2, 0xe39b3d);
    let wing = |d: Dab| if d.v > 0.45 { feathers(d, 0xa19795, 0x3a3230, 4.) } else if d.th.sin() < -0.75 { hex(PLUME) } else { hex(0xa8a09f) };
    folded(k, 3.5, Vec2::new(0.8, 9.2), Vec2::new(-7.4, 4.6), 2.8, &wing, 0x3a3230);
    for s in [-1., 0., 1.] {
        k.spike(Tail, v(s * 0.8, -4., 5.8), v(s * 1.7, -8.6, 4.2), 1.2, 0.35, X, PLUME);
    }
    shag(k, Head, v(0., 0.8, 11.2), v(0., 0., -1.5), 2.2, 9, PLUME);
    for s in PAIR {
        shag(k, leg(s), v(s * 1.7, 0., 4.2), v(0., 0., -1.2), 1.4, 6, PLUME);
    }
    Crown(v(0., 0.7, 16.9), 2.9, 0.08)
}

fn mysh(k: &mut Clay) -> Crown {
    const FUR: u32 = 0x8d6d63;
    const SKIN: u32 = 0xc1837d;
    let coat = |d: Dab| if saw(d.p.z * 0.6 + saw(d.th * 3.) * 0.4) > 0.93 { hex(0x63483f) } else { hex(FUR) };
    trunk(k, &[(0., 3., 1.7, 1.6), (0.1, 4.8, 2.5, 2.2), (0., 7., 2.6, 2.2), (0.2, 9., 1.9, 1.7)], Paint(120, 80, &coat));
    legs(k, Leg { x: 1.9, hip: 3.6, r: (1.15, 0.7), foot: v(1.1, 2., 0.65), c: FUR, toes: 0x80655e }, None);
    arms(k, Arm { from: v(2.2, 0.2, 7.8), elbow: v(3.4, 0., 6.), fist: v(2.8, 2.6, 5.4), r: (0.9, 0.7), c: FUR, hand: FUR, size: 1.25 }, None);
    let face = |d: Dab| Eye { x: 1.7, z: 12.4, rx: 1.35, rz: 1.2, brow: 0.35, slope: 0.42 }.on(coat(d), d.p);
    head(k, v(0., 0.4, 11.8), v(4., 3.6, 3.3), 9., Paint(180, 96, &face));
    muzzle(k, v(0., 3., 10.9), v(0., 5., 11.2), (1.9, 1.5), 1., FUR, 0x7a5a50, 0x5c4038, 0.7);
    for s in PAIR {
        k.spike(Head, v(s * 0.8, 5., 10.4), v(s * 0.8, 5.1, 8.9), 0.38, 0.8, X, 0xf4e8d2);
        k.spike(Head, v(s * 3., -0.4, 10.6), v(s * 4.8, -1., 9.2), 0.9, 0.8, Vec3::Z, FUR);
        // крыло: перепонка между пальцами, снизу — фестоны
        let j = wing(s);
        k.pivot[j as usize] = v(s * 1.6, -1.5, 8.);
        let web = |d: Dab| if saw((d.p.x.abs() - 2.) * 0.3) < 0.1 { hex(0x5a3c40) } else { hex(0xa2737c) };
        k.tube(j, &[(v(s * 1.6, -1.8, 7.4), 2., 0.3), (v(s * 4., -2.6, 8.4), 3.4, 0.28), (v(s * 6.8, -3., 8.4), 3.2, 0.26), (v(s * 9., -3.2, 7.2), 2.2, 0.22), (v(s * 10.6, -3.2, 4.6), 0.1, 0.1)], -Vec3::Z, Paint(48, 130, &web));
        k.tube(j, &[(v(s * 1.6, -1.9, 8.4), 0.6, 0.6), (v(s * 5.6, -2.8, 11.9), 0.5, 0.5), (v(s * 8., -3.1, 10.6), 0.42, 0.42), (v(s * 10.8, -3.3, 4.2), 0.08, 0.08)], X, Flat(0x6a4c48));
        k.spike(j, v(s * 5.6, -2.8, 11.6), v(s * 5.9, -2.9, 14.), 0.5, 0.9, X, 0x6a4c48);
        for (x, z) in [(3.4, 3.4), (6., 3.6), (8.4, 4.)] {
            k.spike(j, v(s * x, -2.7, 6.4), v(s * (x + 0.4), -2.9, z - 0.6), 1.3, 0.22, X, 0xa2737c);
        }
    }
    ear(k, v(2.3, -0.2, 13.6), v(4.6, -0.5, 21.6), 2.2, false, FUR, SKIN);
    shag(k, Body, v(0., 0.2, 9.2), v(0., 0., -1.7), 2.3, 9, 0xb08d80);
    Crown(v(0., 0.1, 13.9), 3.3, 0.04)
}

fn lisa(k: &mut Clay) -> Crown {
    const FUR: u32 = 0xd2602e;
    const JEAN: u32 = 0x37618a;
    let jacket = |d: Dab| {
        let open = if d.p.y > 0. { d.p.x.abs() - 1.1 } else { 9. };
        if d.p.z < 5.3 { hex(if d.p.y > 0.8 { CREAM } else { FUR }) } else if (d.p.z - 5.4).abs() < 0.13 { INK } else if (d.p.y < 0. && (d.p.z - 8.7).abs() < 0.1) || (open - 0.6).abs() < 0.08 { hex(0x223f5c) } else { on(hex(JEAN), open, 0xf1e4d0, 0.26) }
    };
    trunk(k, &[(0., 4.2, 2.5, 2.2), (0.1, 6., 2.9, 2.5), (0.1, 8.2, 2.8, 2.3), (0.2, 10., 1.9, 1.7)], Paint(140, 90, &jacket));
    let sock = |d: Dab| if d.p.z + saw(d.th * 2.) * 0.8 < 2.7 { hex(0x4a352b) } else { hex(FUR) };
    legs(k, Leg { x: 2., hip: 4.6, r: (1.75, 0.95), foot: v(1.35, 2.3, 0.8), c: FUR, toes: 0x4a352b }, Some(&sock));
    let sleeve = |d: Dab| if (0.62..0.67).contains(&d.v) || (0.74..0.79).contains(&d.v) { hex(CREAM) } else { hex(JEAN) };
    arms(k, Arm { from: v(2.6, 0., 9.), elbow: v(4.4, -0.3, 6.8), fist: v(3.8, 2.8, 6.2), r: (1.4, 1.15), c: JEAN, hand: 0x5a463c, size: 1.45 }, Some(&sleeve));
    k.tube(Body, &[(v(0., 0., 9.3), 2.5, 2.3), (v(0., -0.2, 10.4), 2.6, 2.4)], X, Flat(0xe4d6c2));
    let coat = |d: Dab| {
        let (x, z) = (d.p.x.abs(), d.p.z);
        let cheek = d.p.y > -0.6 && z + saw(z * 0.8) * 0.3 < 13.2 + (x - 1.6) * 0.42;
        Eye { x: 1.75, z: 14.4, rx: 1.3, rz: 1.15, brow: 0.35, slope: 0.45 }.on(if cheek { hex(0xf4e6d2) } else { hex(FUR) }, d.p)
    };
    head(k, v(0., 0.3, 13.7), v(4.2, 3.8, 3.4), 10.2, Paint(190, 100, &coat));
    muzzle(k, v(0., 3., 12.9), v(0., 7.7, 13.3), (2.1, 1.55), 0.72, FUR, 0xf4e6d2, DARK, 0.85);
    for s in PAIR {
        for (z, l) in [(13., 6.2), (11.7, 5.6)] {
            k.spike(Head, v(s * 3.1, -0.2, z), v(s * l, -0.8, z - 1.), 1.2, 0.8, Vec3::Z, if z < 12. { 0xf4e6d2 } else { FUR });
        }
    }
    ear(k, v(2.6, -0.2, 16.), v(4.2, -0.4, 21.6), 1.8, false, FUR, 0xf1e0cb);
    for s in PAIR {
        k.spike(Head, v(s * 3.75, -0.42, 19.3), v(s * 4.24, -0.45, 21.9), 0.82, 0.75, X, DARK);
    }
    let brush = |d: Dab| if d.v + saw(d.th * 1.6) * 0.14 > 0.74 { hex(0xf4e6d2) } else { hex(FUR) };
    tail(k, &[(v(0., -1.8, 4.6), 0.8), (v(0.3, -4.4, 3.8), 1.9), (v(0.9, -6.8, 6.2), 2.7), (v(1.2, -7.2, 9.6), 2.3), (v(0.7, -6.2, 13.4), 0.05)], Paint(100, 130, &brush));
    for (at, dir, r, c) in [(v(0.3, -4.4, 3.9), v(0., -1., 1.), 1.9, FUR), (v(0.9, -6.9, 6.8), v(0., 0., 1.7), 2.6, FUR), (v(1.2, -7.1, 9.8), v(0., 0., 1.8), 2.1, 0xf4e6d2)] {
        shag(k, Tail, at, dir, r, 8, c);
    }
    // карманы и пуговицы джинсовки
    for s in PAIR {
        k.blob(Body, v(s * 1.95, 2.1, 7.9), v(0.8, 0.3, 0.7), Quat::from_rotation_z(-s * 0.55), Flat(0x46759f));
        k.blob(Body, v(s * 1.95, 2.45, 8.2), Vec3::splat(0.2), NO, Flat(0xe0ab2e));
    }
    Crown(v(0., 0., 15.8), 3.7, 0.05)
}

fn blokha(k: &mut Clay) -> Crown {
    const FUR: u32 = 0xca955f;
    const BROWN: u32 = 0xa9693f;
    let coat = |d: Dab| {
        let front = d.p.y + saw(d.p.z * 0.6) * 1.1 > 0.4;
        let patch = d.p.y < 0. && oval(d.p.x - 1.1, d.p.z - 5.6 + saw(d.p.x * 0.8) * 0.4, 1.9, 1.7) < 0.;
        if front { hex(0xf3dfc2) } else if patch { hex(BROWN) } else { hex(FUR) }
    };
    trunk(k, &[(0., 3.2, 2.5, 2.3), (0.1, 5.2, 3.2, 2.9), (0., 7.6, 3., 2.7), (0.2, 9.8, 2.2, 2.1)], Paint(140, 90, &coat));
    for i in 0..7 {
        let a = 0.3 + i as f32 / 7. * TAU;
        k.spike(Body, v(a.cos() * 2.6, a.sin() * 2.3, 5.), v(a.cos() * 3.7, a.sin() * 3.3, 3.2), 0.9, 0.7, Vec3::Z.cross(v(a.cos(), a.sin(), 0.)), if a.sin() > 0.2 { 0xf3dfc2 } else { FUR });
    }
    legs(k, Leg { x: 2., hip: 4., r: (1.55, 1.1), foot: v(1.5, 2.1, 0.9), c: 0xf3dfc2, toes: 0xf3dfc2 }, None);
    let sleeve = |d: Dab| if d.v + saw(d.th * 1.6) * 0.12 > 0.55 { hex(0xf3dfc2) } else { hex(FUR) };
    arms(k, Arm { from: v(2.6, 0., 8.8), elbow: v(4.2, -0.3, 6.6), fist: v(3.6, 2.8, 6.), r: (1.25, 0.95), c: FUR, hand: 0xf3dfc2, size: 1.5 }, Some(&sleeve));
    k.tube(Body, &[(v(0., 0.1, 9.3), 2.6, 2.5), (v(0., 0.2, 10.3), 2.5, 2.4)], X, Flat(0xb9402f));
    k.blob(Body, v(0., 2.8, 9.7), v(0.95, 0.35, 0.8), NO, Flat(CREAM));
    let face = |d: Dab| {
        let (x, z) = (d.p.x.abs(), d.p.z);
        let blaze = (x < 1. + saw(z * 0.6) * 0.4 && z > 13.) || (z + saw(x * 0.9) * 0.5 < 12.4 && d.p.y > -0.5);
        Eye { x: 1.9, z: 14.6, rx: 1.3, rz: 1.2, brow: 0.35, slope: 0.4 }.on(if blaze { hex(0xf3dfc2) } else { hex(FUR) }, d.p)
    };
    head(k, v(0., 0.4, 13.8), v(4.3, 4., 3.7), 10.2, Paint(190, 104, &face));
    muzzle(k, v(0., 3.2, 12.6), v(0., 6.6, 13.), (2.5, 1.8), 1.3, 0xf3dfc2, 0xe6cfae, DARK, 1.15);
    for s in PAIR {
        k.spike(Head, v(s * 1.7, 4.4, 12.2), v(s * 3.4, 4., 11.), 1.1, 0.8, Vec3::Z, 0xf3dfc2);
        k.spike(Head, v(s * 0.7, 4.8, 11.6), v(s * 0.8, 4.6, 9.9), 1., 0.8, X, 0xf3dfc2);
        k.spike(Head, v(s * 3.2, -0.2, 12.), v(s * 5., -0.8, 10.6), 1.1, 0.8, Vec3::Z, FUR);
        // уши висят, переломившись
        k.tube(Head, &[(v(s * 2.6, -0.4, 16.8), 1.3, 0.6), (v(s * 4.6, -0.3, 18.4), 1.7, 0.6), (v(s * 6.2, 0., 16.6), 1.9, 0.55), (v(s * 6.8, 0.2, 13.8), 0.5, 0.35)], Y, Flat(BROWN));
        k.spike(Head, v(s * 0.5, 0., 17.), v(s * 1.2, -0.4, 19.6), 0.8, 0.7, X, 0xf3dfc2);
    }
    let tuft = |d: Dab| if d.v + saw(d.th * 1.6) * 0.12 > 0.7 { hex(0xf3dfc2) } else { hex(BROWN) };
    tail(k, &[(v(0., -2.2, 4.4), 0.8), (v(0.3, -4.4, 5.), 1.25), (v(0.7, -5.6, 7.6), 1.35), (v(0.4, -5., 10.6), 0.05)], Paint(64, 72, &tuft));
    shag(k, Tail, v(0.5, -5.2, 6.6), v(0., -0.3, 1.7), 1.3, 6, 0xf3dfc2);
    Crown(v(0., 0.1, 16.1), 3.8, 0.05)
}

fn mol(k: &mut Clay) -> Crown {
    const FLUFF: u32 = 0xf3e3c8;
    let coat = |d: Dab| if saw(d.p.z * 0.62 + saw(d.th * 3.4) * 0.45) > 0.94 { hex(0xc9b899) } else { hex(FLUFF) };
    trunk(k, &[(0., 2.8, 1.8, 1.7), (0., 4.8, 2.8, 2.6), (0., 7.2, 2.9, 2.6), (0.1, 9.4, 2.2, 2.)], Paint(140, 90, &coat));
    for (ring, z) in [(0., 9.), (0.4, 5.)] {
        for i in 0..9 {
            let a = ring + i as f32 / 9. * TAU;
            k.spike(Body, v(a.cos() * 2.2, a.sin() * 2., z), v(a.cos() * 3.9, a.sin() * 3.6, z - 1.9), 1.05, 0.7, Vec3::Z.cross(v(a.cos(), a.sin(), 0.)), FLUFF);
        }
    }
    legs(k, Leg { x: 1.7, hip: 3.4, r: (1.15, 0.75), foot: v(1.1, 1.9, 0.7), c: FLUFF, toes: FLUFF }, None);
    arms(k, Arm { from: v(2.4, 0.4, 8.), elbow: v(3.6, 0.4, 6.4), fist: v(2.8, 3., 6.), r: (0.95, 0.8), c: FLUFF, hand: FLUFF, size: 1.2 }, None);
    let face = |d: Dab| {
        let (x, z) = (d.p.x.abs(), d.p.z);
        if d.p.y < 0. {
            return coat(d);
        }
        let eye = oval(x - 1.75 - (z - 12.) * 0.18, z - 12., 1.15, 1.6);
        let shine = oval(x - 1.75, z - 12.8, 0.35, 0.42);
        let mouth = oval(x, z - 9.9, 0.6, 0.5).max(z - 10.1);
        if shine < 0. { hex(WHITE) } else if eye < 0. || mouth < 0. { hex(0x14100e) } else { coat(d) }
    };
    head(k, v(0., 0.3, 12.), v(3.9, 3.6, 3.4), 9.3, Paint(180, 100, &face));
    for i in 0..10 {
        let a = i as f32 / 10. * TAU;
        k.spike(Head, v(a.cos() * 2.9, a.sin() * 2.6 + 0.2, 10.2), v(a.cos() * 4.5, a.sin() * 4., 8.8), 1.05, 0.7, Vec3::Z.cross(v(a.cos(), a.sin(), 0.)), FLUFF);
    }
    let spots = |d: Dab| {
        let q = d.p;
        let a = oval(q.x.abs() - 5.4, q.z - 6.4, 1., 1.9);
        let b = oval(q.x.abs() - 7.8, q.z - 3.4, 0.9, 1.4);
        let c = oval(q.x.abs() - 3.4, q.z - 7., 0.6, 1.2);
        if a.min(b).min(c) < 0. { hex(0xa39488) } else if (saw(q.x.abs() * 0.42) < 0.07) && q.z < 5. { hex(0xc9b899) } else { hex(0xeee0c8) }
    };
    for s in PAIR {
        let j = wing(s);
        k.pivot[j as usize] = v(s * 1.2, -1.8, 9.);
        k.tube(j, &[(v(s * 1.2, -2., 9.), 1.1, 0.35), (v(s * 4.4, -2.8, 7.2), 2.8, 0.35), (v(s * 7., -3.3, 4.4), 3., 0.3), (v(s * 8.8, -3.5, 1.9), 1.2, 0.25)], v(s * 0.6, 0., 0.8), Paint(110, 90, &spots));
        k.tube(j, &[(v(s * 1., -2.4, 7.2), 1., 0.3), (v(s * 3.2, -3.2, 4.6), 2., 0.3), (v(s * 4.6, -3.6, 2.), 1.4, 0.25)], v(s * 0.7, 0., 0.6), Flat(0xdccdb4));
        // усы-пёрышки
        let comb = |d: Dab| if saw(d.v * 11. + (d.th.cos().abs()) * 0.8) < 0.24 { hex(0x7d6c58) } else { hex(FLUFF) };
        k.tube(Head, &[(v(s * 0.9, 0.2, 14.8), 0.3, 0.3), (v(s * 2.6, -0.1, 18.), 1., 0.25), (v(s * 5.4, -0.4, 19.6), 1.3, 0.25), (v(s * 8., -0.6, 18.2), 0.1, 0.1)], Y, Paint(48, 110, &comb));
    }
    Crown(v(0., 0.1, 14.), 3.4, 0.04)
}

fn krot(k: &mut Clay) -> Crown {
    const FUR: u32 = 0x5b5459;
    const SKIN: u32 = 0xdf9c91;
    let vest = |d: Dab| {
        let (x, z) = (d.p.x.abs(), d.p.z);
        let hole = oval(x - 4.6, z - 8.6, 1.3, 2.4) < 0.;
        if z < 4.4 { hex(0x4a454b) } else if (z - 4.5).abs() < 0.14 || (d.p.y > 0. && x < 0.12) { INK } else if hole || z > 10.8 { hex(FUR) } else if d.p.y > 0. && oval(x - 0.7, (z % 1.8) - 0.9, 0.24, 0.24) < 0. { hex(CREAM) } else if d.p.y < 0. && (z - 6.4).abs() < 0.1 && x < 1.6 { INK } else { hex(0x99683f) }
    };
    trunk(k, &[(0., 2.6, 3.4, 3.1), (0.2, 4.8, 4.5, 4.), (0., 7.8, 4.6, 4.), (0., 10.8, 3.9, 3.5)], Paint(170, 100, &vest));
    legs(k, Leg { x: 2.6, hip: 3.4, r: (2., 1.5), foot: v(1.7, 2.5, 0.85), c: 0x4a454b, toes: SKIN }, None);
    arms(k, Arm { from: v(4., 0., 9.4), elbow: v(5.8, -0.2, 7.), fist: v(4.8, 2.9, 5.6), r: (1.75, 1.4), c: FUR, hand: SKIN, size: 1.8 }, None);
    for s in PAIR {
        for i in 0..4 {
            let f = i as f32 - 1.5;
            k.spike(arm(s), v(s * 4.8 + f * 0.75, 4., 5.2), v(s * 4.6 + f * 1., 6.4, 3.9), 0.5, 0.8, X, 0xf0e2cf);
        }
    }
    let coat = |d: Dab| {
        let (x, z) = (d.p.x, d.p.z);
        let mouth = d.p.y > 0. && z < 10.9 + (x - 0.4).abs() * 0.32 && oval(x, z - 11.1, 2.3, 1.2) < 0.;
        if mouth { hex(WHITE) } else { hex(FUR) }
    };
    head(k, v(0., 0.5, 12.8), v(4.5, 4.2, 3.9), 9.8, Paint(170, 90, &coat));
    muzzle(k, v(0., 3.6, 12.6), v(0., 7.6, 13.2), (2., 1.6), 0.95, FUR, 0x6d666b, SKIN, 1.15);
    for s in PAIR {
        // очки: оправа, стекло, дужка до уха
        let ring: Vec<(Vec3, f32, f32)> = (0..=10).map(|i| i as f32 / 10. * TAU).map(|a| (v(s * 2. + a.cos() * 1.45, 4.35 - (a.cos() * s + 0.4).max(0.) * 0.7, 14.3 + a.sin() * 1.45), 0.26, 0.26)).collect();
        k.tube(Head, &ring, Y, Flat(0xf0e2cf));
        let lens = |d: Dab| Eye { x: 2., z: 14.3, rx: 1.3, rz: 1.3, brow: 0.3, slope: 0.35 }.on(hex(FUR), v(d.p.x, 1., d.p.z));
        k.blob(Head, v(s * 2., 3.5, 14.3), v(1.35, 0.7, 1.35), Quat::from_rotation_z(-s * 0.35), Paint(90, 60, &lens));
        k.tube(Head, &[(v(s * 3.4, 3.6, 14.4), 0.24, 0.24), (v(s * 4.7, 0.6, 14.2), 0.24, 0.24), (v(s * 4.4, -1., 13.6), 0.2, 0.2)], Vec3::Z, Flat(0xf0e2cf));
    }
    tail(k, &[(v(0., -3.4, 3.6), 0.7), (v(0., -5.2, 3.4), 0.5), (v(0., -6.6, 4.4), 0.1)], Flat(SKIN));
    shag(k, Body, v(0., 0.1, 10.9), v(0., 0., -1.2), 3.8, 11, FUR);
    // карман с цепочкой от часов
    k.tube(Body, &[(v(0.3, 4.1, 7.4), 0.14, 0.14), (v(1.6, 4.1, 6.4), 0.14, 0.14), (v(2.8, 3.4, 7.2), 0.14, 0.14)], X, Flat(0xe0ab2e));
    Crown(v(0., 0.1, 15.), 4.1, 0.04)
}

// ---------------------------------------------------------------- шапки

/// Шапка на голове; номера — `HATS`. Край в `c.0`, полуширина головы `c.1`.
fn hat(k: &mut Clay, j: Joint, hat: usize, c: &Crown) {
    let Crown(at, h, tip) = *c;
    let turn = Quat::from_rotation_x(tip);
    // место в долях полуширины головы: право, вперёд, вверх
    let p = |x: f32, y: f32, z: f32| at + turn * v(x, y, z) * h;
    let up = turn * Vec3::Z;
    let dome = |k: &mut Clay, keys: &[(f32, f32)], skin: Skin| {
        let keys: Vec<_> = keys.iter().map(|&(z, r)| (p(0., 0., z), r * h, r * h * 0.96)).collect();
        k.tube(j, &keys, X, skin);
    };
    let local = |d: Dab| turn.inverse() * (d.p - at) / h;
    let hoop = |k: &mut Clay, z: f32, r: f32, w: f32, skin: Skin| {
        let keys: Vec<_> = (0..=12).map(|i| i as f32 / 12. * TAU).map(|a| (p(a.cos() * r, a.sin() * r * 0.96, z), w * h, w * h * 0.75)).collect();
        k.tube(j, &keys, up, skin);
    };
    let peak = |k: &mut Clay, c: u32| k.tube(j, &[(p(0., 0.75, 0.12), h * 0.85, h * 0.1), (p(0., 1.3, 0.06), h * 0.8, h * 0.09), (p(0., 1.75, -0.08), h * 0.45, h * 0.06)], X, Flat(c));
    match hat {
        1 => {
            dome(k, &[(0., 1.02), (0.45, 1.05), (0.8, 0.78), (0.95, 0.35)], Flat(0x7d5238));
            hoop(k, 0.12, 1.02, 0.24, Flat(0xd8c49c));
            let star = |d: Dab| {
                let q = local(d);
                let (x, z) = (q.x, q.z - 0.42);
                let a = x.atan2(z);
                let r = 0.12 + 0.14 * (1. - saw(a / (TAU / 5.) + 0.5)).powf(1.3);
                if q.y > 0.6 && x.hypot(z) < r { hex(0xc23f2e) } else { hex(0xd8c49c) }
            };
            k.blob(j, p(0., 0.88, 0.42), v(0.78, 0.3, 0.42) * h, turn, Paint(120, 60, &star));
            for s in PAIR {
                k.tube(j, &[(p(s * 1.05, 0., 0.15), h * 0.5, h * 0.17), (p(s * 1.14, 0.02, -0.35), h * 0.46, h * 0.18), (p(s * 1.12, 0.05, -0.8), h * 0.24, h * 0.12)], Y, Flat(0xd8c49c));
                k.tube(j, &[(p(s * 1.17, 0., 0.05), h * 0.36, h * 0.17), (p(s * 1.25, 0.02, -0.35), h * 0.33, h * 0.17), (p(s * 1.22, 0.05, -0.68), h * 0.15, h * 0.1)], Y, Flat(0x7d5238));
            }
        }
        2 | 3 => {
            let cap = hat == 3;
            let cloth = |d: Dab| {
                let q = local(d);
                let a = q.y.atan2(q.x) / TAU;
                if saw(a * if cap { 6. } else { 8. }) < 0.05 && q.z > 0.12 {
                    return INK;
                }
                if cap {
                    let badge = q.y > 0.3 && q.x.abs() < 0.27 - (0.42 - q.z).max(0.) * 0.7 && (0.18..0.68).contains(&q.z);
                    return if badge { hex(0xf0e2c4) } else { hex(0x2f6350) };
                }
                // ёлочка
                let weave = saw(a * 48.) * 0.5 + q.z * 9.;
                if saw(weave) < 0.42 { hex(0xa07a42) } else { hex(0xd9b877) }
            };
            if cap {
                dome(k, &[(-0.05, 1.03), (0.35, 1.02), (0.7, 0.8), (0.92, 0.35)], Paint(200, 72, &cloth));
            } else {
                dome(k, &[(-0.02, 1.02), (0.2, 1.22), (0.42, 1.2), (0.62, 0.85), (0.72, 0.35)], Paint(200, 72, &cloth));
            }
            peak(k, if cap { 0x2a5746 } else { 0xb98f52 });
            k.blob(j, p(0., 0., if cap { 1.03 } else { 0.84 }), Vec3::splat(0.13) * h, NO, Flat(if cap { 0x2a5746 } else { 0xc9a261 }));
        }
        4 => {
            let tin = |d: Dab| {
                let q = local(d);
                let rust = (q.x * 9.3).sin() + (q.z * 7.1 + q.y * 5.).sin() + (q.x * 17. - q.y * 11.).sin() * 0.6;
                if rust > 1.75 { hex(0xb8552c) } else if (0.16..0.3).contains(&q.x) && q.y > 0. || (-0.4..-0.3).contains(&q.x) { hex(0x9cb8bd) } else { hex(0x55798a) }
            };
            k.tube(j, &[(p(0., 0., -0.1), h * 1.12, h * 1.1), (p(0., 0., 0.5), h * 0.98, h * 0.96), (p(0., 0., 1.15), h * 0.86, h * 0.84)], X, Paint(150, 72, &tin));
            hoop(k, -0.06, 1.12, 0.09, Flat(0x47687a));
            hoop(k, 1.2, 0.84, 0.08, Flat(0x7d98a0));
            for s in PAIR {
                k.blob(j, p(s * 1.18, 0., 0.05), Vec3::splat(0.14) * h, NO, Flat(0x9cb8bd));
            }
        }
        5 => {
            let gold = |d: Dab| if saw(local(d).z * 5.) < 0.16 { hex(0xb98524) } else { hex(0xecb93a) };
            k.tube(j, &[(p(0., 0., 0.02), h * 0.98, h * 0.94), (p(0., 0., 0.42), h * 1.04, h)], X, Paint(100, 48, &gold));
            for i in 0..8 {
                let a = i as f32 / 8. * TAU + 0.39;
                let (s, c) = a.sin_cos();
                k.spike(j, p(c * 0.98, s * 0.94, 0.34), p(c * 1.12, s * 1.08, 1.02), 0.42 * h, 0.22, turn * v(-s, c, 0.), 0xecb93a);
            }
        }
        6 => {
            let knit = |d: Dab| {
                let q = local(d);
                let a = q.y.atan2(q.x) / TAU;
                let zig = q.z - 0.5 - saw(a * 9.) * 0.2;
                if zig.abs() < 0.085 { hex(0xf0e0c4) } else if saw(a * 22.) < 0.12 { hex(0x8e2f26) } else { hex(0xc2483a) }
            };
            dome(k, &[(0., 1.), (0.4, 1.02), (0.75, 0.78), (0.95, 0.35)], Paint(200, 80, &knit));
            let rib = |d: Dab| if saw(d.v * 26.) < 0.2 { hex(0xb9a688) } else { hex(0xeedec2) };
            hoop(k, 0.08, 1.04, 0.22, Paint(24, 260, &rib));
            k.blob(j, p(0., 0., 1.18), Vec3::splat(0.36) * h, NO, Flat(0xf0e0c4));
            for i in 0..8 {
                let a = i as f32 * 0.785;
                k.blob(j, p(a.cos() * 0.24, a.sin() * 0.24, 1.18 + (i % 2) as f32 * 0.2 - 0.1), Vec3::splat(0.17) * h, NO, Flat(0xf0e0c4));
            }
        }
        7 => {
            let news = |d: Dab| {
                let q = local(d);
                let column = saw(q.x * 1.6 + 0.2) > 0.16;
                let word = ((q.x * 23.).sin() + (q.z * 40.).sin()) > -0.9;
                if column && word && saw(q.z * 6.5) < 0.42 { hex(0x8f8a80) } else { hex(0xefe3cb) }
            };
            k.tube(j, &[(p(0., 0., 0.1), h * 0.98, h * 0.8), (p(0., 0., 0.75), h * 0.55, h * 0.34), (p(0., 0., 1.4), h * 0.05, h * 0.05)], X, Paint(180, 72, &news));
            k.tube(j, &[(p(0., 0., -0.05), h * 1.12, h * 1.02), (p(0., 0., 0.36), h * 1.18, h * 0.94)], X, Paint(180, 48, &news));
        }
        _ => {}
    }
}
