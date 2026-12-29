//! Машины для гонки и парковки. Размеры в метрах, геометрия в единицах двора. Что на них навешано — `zhiguli_tune.rs`.
use crate::{art, minigames::balkon::view::stamp, space::{Shape, mark}, zhiguli_tune::{self, DROP, Kit, flash}};
use bevy::prelude::*;
use std::f32::consts::PI;

mod body;
mod interior;
pub(crate) mod props;
mod utility;
pub(crate) mod van;
pub use body::Body;
pub use interior::{brake, brake_at, brake_grip};

pub const U: f32 = 12.;
const DARK: Vec3 = Vec3::new(0.10, 0.11, 0.12);

/// Радиус колеса — в метрах, как в развёртке `tools/zhiguli.html`. Где они стоят — `Kit::wheel`.
pub const RIM: f32 = 0.315;

/// Краски. Их не меньше, чем машин на паркинге; белая — первая, с мигалкой бывает только она.
#[rustfmt::skip]
const PAINT: [u32; 20] = [
    0xf4f2ec, // белый
    0x8b929a, // серый
    0x131418, // чёрный
    0xe794a2, // розовый
    0x5b4db0, // фиолетовый
    0xb5258a, // фуксия
    0x6a1024, // вишнёвый
    0xc4142c, // красный
    0xf0d61e, // жёлтый, лимонный
    0x249fe0, // голубой, лазурный
    0x173fb4, // синий
    0x98d420, // лаймовый
    0x0cae9c, // бирюзовый
    0x3b4048, // мокрый асфальт
    0x596245, // защитный
    0xcaba92, // песочный
    0x83a6af, // серо-голубой
    0xc0c5c6, // светло-серый
    0xefad25, // жёлтый маршрутки
    0x274a73, // тёмно-синий
];
pub const PAINTS: u8 = PAINT.len() as u8;

pub fn enamel(paint: u8) -> Color {
    let [_, r, g, b] = PAINT[paint as usize].to_be_bytes();
    Color::srgb_u8(r, g, b)
}

/// Раздать краски без повторов; `dice` — от 0 до 1. С мигалкой — белая, и тогда у остальных белой нет.
pub fn deal(kits: &[u16], mut dice: impl FnMut() -> f32) -> Vec<u8> {
    let mut paints = vec![0; kits.len()];
    let mut used = [false; PAINT.len()];
    let mut order = vec![];
    for (i, &seed) in kits.iter().enumerate() {
        if Kit::roll(seed).beacon(1.).is_some() {
            used[0] = true;
        } else {
            order.push(i);
        }
    }
    // Сначала узкие палитры. Даже без белой хватит разных красок
    // для четырёх Буханок и четырёх Газелей.
    order.sort_by_key(|&i| Body::of(kits[i]).palette().len());
    for i in order {
        let palette = Body::of(kits[i]).palette();
        let mut deck = palette.iter().copied().filter(|&p| !used[p as usize]);
        let n = deck.clone().count();
        let draw = dice();
        let paint = deck.nth((draw * n as f32) as usize)
            .unwrap_or_else(|| palette[1 + (draw * (palette.len() - 1) as f32) as usize]);
        used[paint as usize] = true;
        paints[i] = paint;
    }
    paints
}

/// Огни машины: фара и задний фонарь (с какой стороны), красный отсвет на асфальте за кормой и клин света перед носом;
/// у тюнингованных — мигалка, стробоскопы и подсветка днища. Одни и те же в гонке и на паркинге.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fire {
    Lamp(f32),
    Tail(f32),
    Glow,
    /// Своя машина светит по-настоящему, в шейдере (`Light::beam`), клин — только у чужих.
    Beam,
    Beacon(f32),
    Strobe(f32),
    Neon,
}

impl Fire {
    pub const ALL: [Fire; 11] = [Fire::Lamp(-1.), Fire::Lamp(1.), Fire::Tail(-1.), Fire::Tail(1.), Fire::Glow, Fire::Beam, Fire::Beacon(-1.), Fire::Beacon(1.), Fire::Strobe(-1.), Fire::Strobe(1.), Fire::Neon];

    /// Есть ли такой огонь на машине с этим набором.
    pub fn on(self, kit: &Kit) -> bool {
        match self {
            Fire::Beacon(side) => kit.beacon(side).is_some(),
            Fire::Strobe(side) => kit.strobe(side).is_some(),
            Fire::Neon => kit.neon().is_some(),
            _ => true,
        }
    }

    /// Картинка огня: клин фар — тремя ступенями, как в шейдере, остальное — яркая середина с мягким ореолом.
    pub fn image(self, images: &mut Assets<Image>) -> Handle<Image> {
        if self != Fire::Beam {
            return stamp(images, 64, 64, 255, |p| (1. - p.length()).max(0.).powf(1.8));
        }
        stamp(images, 256, 128, 255, |p| {
            let along = (p.x + 2.) / 4.;
            let w = (1. - p.y.abs() / (0.22 + along * 0.7)).min((1. - along) * 1.3);
            [0.03, 0.3, 0.58].iter().map(|k| ((w - k) * 30.).clamp(0., 1.) * 0.33).sum()
        })
    }

    /// Размер пятна и его цвет.
    pub fn look(self, kit: &Kit) -> (Vec2, Color) {
        match self {
            Fire::Lamp(_) => (Vec2::splat(9.), Color::srgb(1., 0.9, 0.62)),
            Fire::Tail(_) => (Vec2::splat(9.), Color::srgb(1., 0.10, 0.05)),
            Fire::Glow => (Vec2::new(46., 40.), Color::srgb(0.62, 0.07, 0.03)),
            Fire::Beam => (Vec2::new(190., 95.), Color::srgb(1., 0.86, 0.55)),
            Fire::Beacon(side) => (Vec2::splat(15.), kit.beacon(side).map_or(Color::NONE, |b| b.1)),
            Fire::Strobe(side) => (Vec2::splat(13.), kit.strobe(side).map_or(Color::NONE, |b| b.1)),
            Fire::Neon => (Vec2::new(86., 52.), kit.neon().unwrap_or(Color::NONE)),
        }
    }

    /// Где горит на кузове `body` и насколько ярко. Габариты горят всегда; `stop` — ярче и шире: тормозит. `t` — часы вспышек.
    pub fn burn(self, body: &Transform, cam: &Transform, stop: bool, kit: &Kit, t: f32) -> (Transform, f32) {
        let size = body.scale.x;
        let nose = (body.rotation * Vec3::X).truncate().normalize_or(Vec2::X);
        // выше следов шин, иначе они проступают клочьями
        let flat = |along: f32, z: f32| Transform::from_translation((body.translation.truncate() + nose * along * size).extend(z)).with_rotation(Quat::from_rotation_z(nose.to_angle())).with_scale(body.scale);
        // огонь видно, только если он повёрнут к нам
        let dot = |p: [f32; 3], front: f32, wide: f32| {
            let p = body.transform_point(at(p));
            let see = (cam.translation - p).normalize_or_zero();
            let tf = Transform::from_translation(p + see * 3. * size).with_rotation(crate::space::face(cam, 1.)).with_scale(body.scale * wide);
            (tf, (see.truncate().dot(nose) * front).clamp(0., 1.))
        };
        match self {
            Fire::Lamp(side) => {
                let (h, z) = kit.body.headlight();
                let (tf, open) = dot([2.06, h, side * z], 1., 1.);
                (tf, open * 0.7)
            }
            Fire::Tail(side) => {
                let (h, z) = kit.body.taillight();
                let (tf, open) = dot([-2.1, h, side * z], -3., if stop { 1.5 } else { 0.8 });
                (tf, open * if stop { 1. } else { 0.6 })
            }
            Fire::Glow => (flat(-2.9 * U, 0.56), if stop { 0.4 } else { 0.09 }),
            Fire::Beam => (flat(2. * U + 92., 0.5), 0.26),
            // мигалку видно со всех сторон
            Fire::Beacon(side) => (dot(kit.beacon(side).map_or([0.; 3], |b| b.0), 0., 1.).0, 0.12 + 0.88 * flash(t, side)),
            Fire::Strobe(side) => {
                let (tf, open) = dot(kit.strobe(side).map_or([0.; 3], |b| b.0), 2., 1.);
                (tf, open * flash(t, side))
            }
            Fire::Neon => (flat(0., 0.54), 0.75),
        }
    }
}

/// Точка машины (вперёд, вверх, влево), метры → мир.
pub fn at(p: [f32; 3]) -> Vec3 {
    Vec3::new(p[0], p[2], p[1]) * U
}

pub const NOSE: f32 = 2.;
pub const TAIL: f32 = -2.03;
const ARCH: f32 = 0.385;
/// Верх крыла сбоку: вдоль, высота.
const TOPLINE: [(f32, f32); 6] = [(NOSE, 0.8), (1.95, 0.845), (0.8, 0.94), (-1.42, 0.94), (-1.98, 0.905), (TAIL, 0.86)];

/// Полуширина кузова на высоте `h`.
pub fn wide(h: f32) -> f32 {
    if h < 0.5 {
        f32::lerp(0.765, 0.8, (h - 0.22) / 0.28)
    } else if h < 0.66 {
        f32::lerp(0.8, 0.815, (h - 0.5) / 0.16)
    } else {
        f32::lerp(0.815, 0.785, (h - 0.66) / 0.28)
    }
}

/// С какой стороны нарисована грань: проекция прямая, поэтому рисунок нигде не тянется.
#[derive(Clone, Copy)]
enum Side {
    Flank,
    Nose,
    Tail,
    Top,
    /// Без рисунка.
    Bare,
}

fn leaf_uv(side: Side, [x, h, z]: [f32; 3]) -> Vec2 {
    let px = 320.;
    match side {
        Side::Flank => Vec2::new((x + 2.1) * px, (1.5 - h) * px),
        Side::Nose => Vec2::new(1376. + (z + 0.85) * px, (1.5 - h) * px),
        Side::Tail => Vec2::new(1376. + (0.85 - z) * px, 512. + (1.5 - h) * px),
        Side::Top => Vec2::new((x + 2.1) * px, 512. + (z + 0.85) * px),
        Side::Bare => BARE,
    }
}

pub const CAR_LEAF: Vec2 = Vec2::splat(2048.);
/// Белая точка листа: цвет — у вершины.
pub const BARE: Vec2 = Vec2::new(1340., 1100.);

/// Свет в салоне и на руле: три ступени по повороту грани.
fn tone(n: Vec3) -> f32 {
    let k = n.normalize_or_zero().dot(Vec3::new(-0.62, -0.2, 0.76));
    if k > 0.45 { 1. } else if k > -0.15 { 0.66 } else { 0.4 }
}

/// Кирпич: бампер, зеркало, труба; `mark` — `CAR` снаружи, `PLAIN` в салоне.
fn brick(s: &mut Shape, x: [f32; 2], h: [f32; 2], z: [f32; 2], c: Vec3, mark: f32) {
    let from = s.len();
    let mid = at([(x[0] + x[1]) * 0.5, (h[0] + h[1]) * 0.5, (z[0] + z[1]) * 0.5]);
    let v = |i: usize, j: usize, k: usize| at([x[i], h[j], z[k]]);
    for i in [0, 1] {
        for f in [[v(i, 1, 0), v(i, 1, 1), v(i, 0, 1), v(i, 0, 0)], [v(0, 1, i), v(1, 1, i), v(1, 0, i), v(0, 0, i)], [v(0, i, 0), v(1, i, 0), v(1, i, 1), v(0, i, 1)]] {
            let out = (f[0] + f[2]) * 0.5 - mid;
            s.skin(f, [leaf_uv(Side::Bare, [0.; 3]); 4], out, if mark == mark::PLAIN { c * tone(out) } else { c }, mark);
        }
    }
    s.outline(from, 0.16);
}

/// Грань с окнами: рама — в `s`, стёкла — в `glass`. `to` — точка грани по месту вдоль неё и высоте, `ends` — края грани
/// у низа и у верха, `h` — низ грани, низ и верх стёкол, верх грани; у стекла — края внизу и вверху.
fn window(s: &mut Shape, glass: &mut Shape, side: Side, to: impl Fn(f32, f32) -> [f32; 3], ends: ([f32; 2], [f32; 2]), h: [f32; 4], holes: &[[[f32; 2]; 2]]) {
    let put = |s: &mut Shape, a: [f32; 2], b: [f32; 2], low: f32, high: f32, mark: f32| {
        let v = [to(a[1], high), to(b[1], high), to(b[0], low), to(a[0], low)];
        let mid = v.map(at).iter().sum::<Vec3>() * 0.25;
        s.skin(v.map(at), v.map(|p| leaf_uv(side, p)), mid - Vec3::new(mid.x.clamp(-0.7 * U, 0.1 * U), 0., 0.9 * U), Vec3::ONE, mark);
    };
    // край грани на высотах окна
    let cut = |e: [f32; 2]| [h[1], h[2]].map(|z| f32::lerp(e[0], e[1], (z - h[0]) / (h[3] - h[0])));
    let (a, b) = (cut(ends.0), cut(ends.1));
    put(s, [ends.0[0], a[0]], [ends.1[0], b[0]], h[0], h[1], mark::CAR);
    put(s, [a[1], ends.0[1]], [b[1], ends.1[1]], h[2], h[3], mark::CAR);
    let mut from = a;
    for [l, r] in holes {
        put(s, from, *l, h[1], h[2], mark::CAR);
        put(glass, *l, *r, h[1], h[2], mark::PANE);
        from = *r;
    }
    put(s, from, b, h[1], h[2], mark::CAR);
}

// Швы и ручка на развёртке tools/zhiguli.html.
pub const POST: f32 = -0.34;
pub const HINGE_X: f32 = 0.68;
pub const HANDLE: [f32; 3] = [-0.165, 0.806, 0.838];
pub const PULL: [f32; 3] = [0.14, 0.73, 0.66];

pub type Doors = [Door; 2];

pub struct Door {
    pub panel: Shape,
    pub glass: Shape,
}

impl Door {
    pub fn pair() -> Doors {
        std::array::from_fn(|_| Self { panel: Shape::new(CAR_LEAF), glass: Shape::new(CAR_LEAF) })
    }
}

/// В гонке борт цельный. Для посадки выделяем одну и ту же часть кузова и обшивки.
fn panels(s: &mut Shape, door: Option<&mut Door>, a: f32, b: f32, draw: impl Fn(&mut Shape, f32, f32)) {
    if let Some(d) = door {
        draw(s, a, POST);
        draw(&mut d.panel, POST, HINGE_X);
        draw(s, HINGE_X, b);
    } else {
        draw(s, a, b);
    }
}

/// Общая геометрия кузова, дверей и окон для стрельбы и отрисовки.
fn frame(mut doors: Option<&mut Doors>, outline: bool, model: Body, cargo: bool) -> [Shape; 2] {
    if model != Body::Zhiguli {
        return utility::frame(doors, model, outline, cargo);
    }
    let mut s = Shape::new(CAR_LEAF);
    let face = |s: &mut Shape, side: Side, v: [[f32; 3]; 4]| {
        let w = v.map(at);
        let mid = (w[0] + w[1] + w[2] + w[3]) * 0.25;
        s.skin(w, v.map(|p| leaf_uv(side, p)), mid - Vec3::new(mid.x.clamp(-1.2 * U, 1.2 * U), 0., 0.55 * U), Vec3::ONE, mark::CAR);
    };
    let edge = 0.74;
    // крыша: низ стёкол, верх, верх крыши; по ширине и вдоль спереди и сзади
    let (base, rail, roof) = (0.955, 1.37, 1.425);
    let (zb, zr, zt) = (0.735, 0.59, 0.5);
    let (front, rear) = ([0.8, 0.22, 0.1], [-1.42, -0.96, -0.84]);
    for k in [1., -1.] {
        let mut door = doors.as_deref_mut().map(|pair| &mut pair[(k < 0.) as usize]);
        for (a, b) in [(0.22, 0.5), (0.5, 0.66)] {
            panels(&mut s, door.as_deref_mut(), TAIL, NOSE, |s, x, y| {
                face(s, Side::Flank, [[x, b, k * wide(b)], [y, b, k * wide(b)], [y, a, k * wide(a)], [x, a, k * wide(a)]]);
            });
        }
        for w in TOPLINE.windows(2) {
            let (p, q) = (w[0], w[1]);
            let cut = if q.0 == rear[0] { door.as_deref_mut() } else { None };
            panels(&mut s, cut, q.0, p.0, |s, x, y| {
                face(s, Side::Flank, [[x, q.1, k * wide(q.1)], [y, p.1, k * wide(p.1)], [y, 0.66, k * wide(0.66)], [x, 0.66, k * wide(0.66)]]);
                face(s, Side::Top, [[x, q.1, k * wide(q.1)], [y, p.1, k * wide(p.1)], [y, p.1 + 0.015, k * edge], [x, q.1 + 0.015, k * edge]]);
            });
        }
        face(&mut s, Side::Top, [[rear[2], roof, k * zt], [front[2], roof, k * zt], [front[1], rail, k * zr], [rear[1], rail, k * zr]]);
    }
    for w in TOPLINE.windows(2) {
        let (p, q) = (w[0], w[1]);
        // между капотом и багажником — салон
        if q.0 == rear[0] {
            continue;
        }
        face(&mut s, Side::Top, [[q.0, q.1 + 0.015, edge], [p.0, p.1 + 0.015, edge], [p.0, p.1 + 0.015, -edge], [q.0, q.1 + 0.015, -edge]]);
    }
    for (side, x, top) in [(Side::Nose, NOSE, 0.8), (Side::Tail, TAIL, 0.86)] {
        for (a, b) in [(0.22, 0.5), (0.5, 0.66), (0.66, top)] {
            face(&mut s, side, [[x, b, -wide(b)], [x, b, wide(b)], [x, a, wide(a)], [x, a, -wide(a)]]);
        }
        face(&mut s, Side::Top, [[x, top, -wide(top)], [x, top, wide(top)], [x, top + 0.015, edge], [x, top + 0.015, -edge]]);
    }
    for x in [front, rear] {
        face(&mut s, Side::Top, [[x[2], roof, -zt], [x[2], roof, zt], [x[1], rail, zr], [x[1], rail, -zr]]);
    }
    face(&mut s, Side::Top, [[rear[2], roof, -zt], [front[2], roof, -zt], [front[2], roof, zt], [rear[2], roof, zt]]);
    if outline {
        s.outline(0, 0.34);
        for d in doors.iter_mut().flat_map(|pair| pair.iter_mut()) {
            d.panel.outline(0, 0.34);
        }
    }
    // окна — после контура: он закрыл бы их изнутри
    let mut glass = Shape::new(CAR_LEAF);
    let up = |h: f32| (h - base) / (rail - base);
    for k in [1., -1.] {
        // передняя дверь, задняя дверь
        let holes = [[[0.61, 0.185], [-0.32, -0.32]], [[-0.4, -0.4], [-1.09, -0.89]]];
        let to = |x: f32, h: f32| [x, h, k * f32::lerp(zb, zr, up(h))];
        let heights = [base, 1.005, 1.315, rail];
        let (a, b) = ([front[0], front[1]], [rear[0], rear[1]]);
        if let Some(pair) = doors.as_deref_mut() {
            let d = &mut pair[(k < 0.) as usize];
            let frame = [HINGE_X, 0.16];
            window(&mut s, &mut glass, Side::Flank, to, (a, frame), heights, &[]);
            window(&mut d.panel, &mut d.glass, Side::Flank, to, (frame, [POST; 2]), heights, &holes[..1]);
            window(&mut s, &mut glass, Side::Flank, to, ([POST; 2], b), heights, &holes[1..]);
        } else {
            window(&mut s, &mut glass, Side::Flank, to, (a, b), heights, &holes);
        }
    }
    for (side, x, low, high) in [(Side::Nose, front, 1.0, 1.32), (Side::Tail, rear, 1.012, 1.312)] {
        let to = |z: f32, h: f32| [f32::lerp(x[0], x[1], up(h)), h, z];
        let z = [low, high].map(|h| f32::lerp(zb, zr, up(h)) - 0.075);
        window(&mut s, &mut glass, side, to, ([zb, zr], [-zb, -zr]), [base, low, high, rail], &[[z, z.map(|z| -z)]]);
    }
    [s, glass]
}

/// Без стёкол, контура, наклеек и тюнинга. Двери проверяются отдельно вокруг своих петель.
pub fn metal(model: Body) -> [Vec<[Vec3; 3]>; 3] {
    let mut doors = Door::pair();
    let [body, _] = frame(Some(&mut doors), false, model, false);
    let [left, right] = doors;
    [body, left.panel, right.panel].map(|s| s.faces().collect())
}

/// Кузов со всем, что на него навешано, и отдельно его стёкла.
pub fn shell(doors: Option<&mut Doors>, kit: &Kit) -> [Shape; 2] {
    hull(doors, kit, false)
}

/// `cargo` — без кормы, капота и куска борта под горловину: их ставит `van.rs`.
fn hull(mut doors: Option<&mut Doors>, kit: &Kit, cargo: bool) -> [Shape; 2] {
    let [mut s, mut glass] = frame(doors.as_deref_mut(), true, kit.body, cargo);
    // колёсные ниши и днище с вырезами под колёса
    let black = |k: f32| Vec3::new(0.012, 0.015, 0.014) * k;
    let bare = [leaf_uv(Side::Bare, [0.; 3]); 4];
    for k in [1., -1.] {
        for x in [1.21, -1.21] {
            let p = |i: usize, z: f32| {
                let a = i as f32 / 12. * PI * 1.16 - PI * 0.08;
                at([x + a.cos() * ARCH, RIM + a.sin() * ARCH, k * z])
            };
            for i in 0..12 {
                s.skin([p(i, 0.81), p(i + 1, 0.81), p(i + 1, 0.42), p(i, 0.42)], bare, at([x, RIM, k * 0.6]) - p(i, 0.6), black(1.6), mark::CAR);
                let hub = at([x, RIM, k * 0.42]);
                s.skin([p(i, 0.42), p(i + 1, 0.42), hub, hub], bare, Vec3::Y * k, black(1.), mark::CAR);
            }
        }
        if kit.body != Body::Zhiguli { continue; }
        // зеркала
        let z = |a: f32, b: f32| if k > 0. { [a, b] } else { [-b, -a] };
        let mirror = doors.as_deref_mut().map_or(&mut s, |pair| &mut pair[(k < 0.) as usize].panel);
        brick(mirror, [0.56, 0.62], [0.99, 1.08], z(0.8, 0.95), Vec3::splat(0.2), mark::CAR);
        brick(mirror, [0.57, 0.61], [0.965, 0.995], z(0.74, 0.84), Vec3::splat(0.2), mark::CAR);
    }
    for (a, b, w) in [(TAIL, NOSE, 0.42), (TAIL, -1.6, 0.76), (-0.82, 0.82, 0.76), (1.6, NOSE, 0.76)] {
        s.skin([at([a, 0.225, w]), at([b, 0.225, w]), at([b, 0.225, -w]), at([a, 0.225, -w])], bare, -Vec3::Z, black(0.8), mark::CAR);
    }
    if kit.body == Body::Zhiguli {
        bumpers(&mut s, doors.is_none());
    } else {
        utility::fittings(&mut s, doors.as_deref_mut(), kit.body, cargo);
    }
    brick(&mut s, [TAIL - 0.1, TAIL + 0.3], [0.215, 0.26], [-0.52, -0.47], Vec3::splat(0.14), mark::CAR);
    zhiguli_tune::dress(&mut s, doors.as_deref_mut(), kit);
    zhiguli_tune::tinted(&mut glass, kit);
    for d in doors.into_iter().flatten() {
        zhiguli_tune::tinted(&mut d.glass, kit);
    }
    [s, glass]
}

fn bumpers(s: &mut Shape, handle: bool) {
    let black = |k: f32| Vec3::new(0.012, 0.015, 0.014) * k;
    // бамперы с резиной и клыками
    let chrome = Vec3::new(0.6, 0.6, 0.58);
    for (x, k) in [(NOSE, 1.), (TAIL, -1.)] {
        let to = |a: f32, b: f32| if k > 0. { [x + a, x + b] } else { [x - b, x - a] };
        brick(s, to(0., 0.1), [0.37, 0.485], [-0.83, 0.83], chrome, mark::CAR);
        brick(s, to(0.1, 0.115), [0.41, 0.445], [-0.8, 0.8], black(1.), mark::CAR);
        for z in [[0.42, 0.47], [-0.47, -0.42]] {
            brick(s, to(0.09, 0.135), [0.345, 0.51], z, chrome, mark::CAR);
        }
        // заходит на борта
        for z in [[0.79, 0.835], [-0.835, -0.79]] {
            brick(s, to(-0.24, 0.02), [0.385, 0.47], z, chrome, mark::CAR);
        }
    }
    fittings(s, handle);
    let plate = [[0.49, -0.27], [0.49, 0.27], [0.365, 0.27], [0.365, -0.27]].map(|[h, z]| at([NOSE + 0.12, h, z]));
    s.skin(plate, [Vec2::new(300., 1088.), Vec2::new(473., 1088.), Vec2::new(473., 1128.), Vec2::new(300., 1128.)], Vec3::X, Vec3::ONE, mark::CAR);
}

/// Навесное, что на развёртке только нарисовано: фары, рамка решётки, фонари, ручки, дворники. `handle` — и ручка
/// передней двери: на паркинге у каждой двери своя.
fn fittings(s: &mut Shape, handle: bool) {
    use zhiguli_tune::{RED, RUBBER, STEEL, brick, rod, shiny, turned};
    for z in [-0.63, -0.42, 0.42, 0.63] {
        // ободок и выпуклое стекло
        turned(s, [NOSE, 0.672, z], [NOSE + 1., 0.672, z], &[[0.097, 0.], [0.097, 0.03], [0.088, 0.036], [0.078, 0.02]], 18, STEEL, 0.08);
        turned(s, [NOSE, 0.672, z], [NOSE + 1., 0.672, z], &[[0.08, 0.018], [0.055, 0.032], [0.025, 0.038], [0., 0.04]], 18, shiny(0.92, 0.86, 0.66), 0.);
    }
    for (h, z) in [([0.545, 0.56], [-0.765, 0.765]), ([0.782, 0.797], [-0.765, 0.765]), ([0.545, 0.797], [-0.765, -0.75]), ([0.545, 0.797], [0.75, 0.765])] {
        brick(s, [NOSE - 0.01, NOSE + 0.022], h, z, STEEL);
    }
    brick(s, [NOSE, NOSE + 0.02], [0.655, 0.71], [-0.05, 0.05], RED);
    let amber = shiny(0.95, 0.3, 0.03);
    for k in [1., -1.] {
        let side = |a: f32, b: f32| if k > 0. { [a, b] } else { [-b, -a] };
        brick(s, [NOSE, NOSE + 0.02], [0.503, 0.542], side(0.54, 0.7), amber);
        // задний фонарь: белый, красный, жёлтый
        for (a, b, c) in [(0.405, 0.487, shiny(0.8, 0.78, 0.7)), (0.492, 0.647, RED), (0.652, 0.767, amber)] {
            brick(s, [TAIL - 0.03, TAIL], [0.624, 0.786], side(a, b), c);
        }
        for x in [HANDLE[0], -0.885] {
            if handle || x != HANDLE[0] {
                brick(s, [x - 0.075, x + 0.075], [0.79, 0.822], side(0.79, 0.828), STEEL);
            }
        }
    }
    for z in [-0.42, 0.12] {
        rod(s, [0.772, 0.985, z], [0.68, 1.05, z + 0.36], 0.007, RUBBER);
    }
}

/// Руль: где ступица, радиус обода, завал назад. Глаз водителя и где сидит он сам: вдоль, высота, влево.
pub const HELM: [f32; 3] = [0.27, 0.9, 0.36];
pub const RING: f32 = 0.165;
const RAKE: f32 = 0.45;
pub const SEAT: f32 = -0.1;
/// Приборы: где середина, радиус. Первый — спидометр, второй — тахометр, дальше бензин и вода.
pub const DIALS: [([f32; 3], f32); 4] = [([0.445, 0.935, 0.433], 0.062), ([0.445, 0.935, 0.287], 0.062), ([0.443, 0.9, -0.087], 0.034), ([0.443, 0.9, -0.177], 0.034)];

impl Body {
    pub fn eye(self) -> Vec3 {
        at([-0.24, if self.van() { 1.205 } else { 1.15 }, 0.36])
    }

    pub fn dial(self, i: usize) -> [f32; 3] {
        if self == Self::Bukhanka {
            [0.431, 0.92, [0.36, -0.104, -0.236, -0.338][i]]
        } else {
            DIALS[i].0
        }
    }
}

/// Подушка: скруглённый кирпич, `turn` — завал назад; середина светлее, как чехол.
fn pad(s: &mut Shape, mid: [f32; 3], half: [f32; 3], turn: f32, c: Vec3) {
    let (from, n, m) = (s.len(), 14, 8);
    let soft = |x: f32| x.signum() * x.abs().powf(0.45);
    let p = |i: usize, j: usize| {
        let (a, b) = (i as f32 / n as f32 * 2. * PI, (j as f32 / m as f32 - 0.5) * PI);
        Vec3::new(soft(b.cos()) * soft(a.cos()), soft(b.cos()) * soft(a.sin()), soft(b.sin()))
    };
    let (size, spin) = (Vec3::new(half[0], half[2], half[1]) * U, Quat::from_rotation_y(-turn));
    for (i, j) in (0..n).flat_map(|i| (0..m).map(move |j| (i, j))) {
        let v = [p(i, j + 1), p(i + 1, j + 1), p(i + 1, j), p(i, j)];
        let out = v.iter().sum::<Vec3>() * 0.25;
        let trim = if out.y.abs() < 0.62 { 1.5 } else { 1. };
        s.skin(v.map(|p| at(mid) + spin * (p * size)), [leaf_uv(Side::Bare, [0.; 3]); 4], spin * (out / size), c * trim * tone(spin * (out / size)), mark::PLAIN);
    }
    s.outline(from, 0.14);
}

/// Салон: обшивка, торпеда, сиденья.
pub fn cabin(doors: Option<&mut Doors>, model: Body) -> Shape {
    lounge(doors, model, false)
}

/// `cargo` — только передок: за сиденьями пусто, грузовой отсек, приборы и бардачок ставит `van.rs`.
fn lounge(mut doors: Option<&mut Doors>, model: Body, cargo: bool) -> Shape {
    let mut s = Shape::new(CAR_LEAF);
    let bare = [leaf_uv(Side::Bare, [0.; 3]); 4];
    let soot = Vec3::new(0.022, 0.024, 0.026);
    let (vinyl, cloth, wood) = match model {
        Body::Zhiguli => (Vec3::new(0.10, 0.062, 0.045), Vec3::new(0.23, 0.045, 0.04), Vec3::new(0.30, 0.13, 0.05)),
        Body::Bukhanka => (Vec3::new(0.13, 0.16, 0.10), Vec3::new(0.11, 0.12, 0.08), Vec3::new(0.28, 0.31, 0.20)),
        Body::Gazelle => (Vec3::new(0.09, 0.11, 0.15), Vec3::new(0.06, 0.135, 0.26), Vec3::new(0.2, 0.21, 0.22)),
        Body::Niva => (Vec3::new(0.085, 0.079, 0.063), Vec3::new(0.275, 0.172, 0.088), Vec3::new(0.125, 0.12, 0.11)),
    };
    let offset = model.cab() * U;
    let back = if cargo { van::FRONT - model.cab().x } else if model == Body::Zhiguli { -1.36 } else { -1.935 - model.cab().x };
    let ceiling = model.roof() - model.cab().z - 0.015;
    let bottom = if model.van() { model.profile().sill - model.cab().z } else { 0.3 };
    for k in [1., -1.] {
        let mut door = doors.as_deref_mut().map(|pair| &mut pair[(k < 0.) as usize]);
        let start = door.as_ref().map_or(0, |d| d.panel.len());
        let z = 0.715 * k;
        panels(&mut s, door.as_deref_mut(), back, 0.8, |s, x, y| {
            let out = Vec3::Y * -k;
            for (a, b, c) in [(bottom, 0.72, vinyl), (0.72, 0.8, cloth), (0.8, 0.955, vinyl * 1.5)] {
                s.skin([[x, b, z], [y, b, z], [y, a, z], [x, a, z]].map(at), bare, out, c * tone(out), mark::PLAIN);
            }
            let w = if model == Body::Zhiguli { 0.75 } else { 0.81 };
            s.skin([[x, 0.957, z], [y, 0.957, z], [y, 0.957, w * k], [x, 0.957, w * k]].map(at), bare, Vec3::Z, soot, mark::PLAIN);
        });
        if let Some(d) = door.as_deref_mut() {
            let side = |a: f32, b: f32| [a * k, b * k];
            brick(&mut s, [0.495, 0.79], [0.65, 0.94], side(0.695, 0.71), soot, mark::PLAIN);
            // Торцы полотна и проёма между краской и обшивкой.
            let width = |h| if model == Body::Zhiguli { wide(h) } else { 0.808 };
            for x in [POST, HINGE_X] {
                for (a, b) in [(bottom, 0.53), (0.53, 0.66), (0.66, 0.94)] {
                    // торец двери — на волос внутрь от проёма: в одной плоскости они мерцают
                    let edge = |x: f32| [[x, b, 0.715], [x, b, width(b)], [x, a, width(a)], [x, a, 0.715]].map(|[x, h, z]| at([x, h, z * k]));
                    d.panel.plain(edge(if x == POST { x + 0.003 } else { x - 0.003 }), vinyl);
                    s.plain(edge(x), soot);
                }
            }
            brick(&mut s, [POST, HINGE_X], [0.22, bottom - 0.001], side(0.715, 0.768), soot, mark::PLAIN);
        }
        let separate = door.is_some();
        let moving = door.as_deref_mut().map_or(&mut s, |d| &mut d.panel);
        interior::door(moving, k, model, vinyl, soot, separate);
        if let Some(d) = door {
            d.panel.turn(start, offset, 0.);
        }
    }
    brick(&mut s, [0.77, 0.8], [0.303, 0.955], [-0.712, 0.712], soot, mark::PLAIN);
    let mut wall = |v: [[f32; 3]; 4], out: Vec3, c: Vec3| s.skin(v.map(at), bare, out, c * tone(out), mark::PLAIN);
    wall([[back, 0.3, -0.72], [0.8, 0.3, -0.72], [0.8, 0.3, 0.72], [back, 0.3, 0.72]], Vec3::Z, soot);
    if !cargo {
        wall([[back, 0.955, -0.72], [back, 0.955, 0.72], [back, 0.3, 0.72], [back, 0.3, -0.72]], Vec3::X, soot);
    }
    if !model.van() {
        wall([[back, 0.955, -0.73], [-1.1, 0.955, -0.73], [-1.1, 0.955, 0.73], [back, 0.955, 0.73]], Vec3::Z, soot * 1.6);
    }
    let length = if model.van() { back + 0.18 } else if model == Body::Niva { -1.46 } else { -0.84 };
    if !cargo {
        wall([[length, ceiling, -0.5], [0.1, ceiling, -0.5], [0.1, ceiling, 0.5], [length, ceiling, 0.5]], -Vec3::Z, Vec3::splat(0.5));
    }
    // торпеда: верх, козырёк, доска «под дерево», низ
    let from = s.len();
    let shape = [(0.8, 0.945), (0.5, 0.96), (0.455, 0.94), (0.47, 0.86), (0.475, 0.78), (0.56, 0.64), (0.8, 0.64)];
    for (i, (w, c)) in shape.windows(2).zip([soot * 1.5, soot * 2., soot * 1.5, wood, soot, soot]).enumerate() {
        let ((a, b), (d, e)) = (w[0], w[1]);
        let out = Vec3::new(b - e, 0., d - a) * -1.;
        // в доске и под ней — вырез под настоящий бардачок
        let spans: &[[f32; 2]] = if cargo && (i == 3 || i == 4) { &[[-0.71, van::GLOVE[0]], [van::GLOVE[1], 0.71]] } else { &[[-0.71, 0.71]] };
        for &[l, r] in spans {
            s.skin([[a, b, l], [a, b, r], [d, e, r], [d, e, l]].map(at), bare, out, c * tone(out), mark::PLAIN);
        }
    }
    s.outline(from, 0.14);
    let p = mark::PLAIN;
    interior::dashboard(&mut s, model, wood, soot, cargo);
    // зеркало: в нём закат
    brick(&mut s, [0.2, 0.22], [1.245, 1.325], [-0.12, 0.12], soot, p);
    for (x, z, low, wide, tall) in [(0.199, 0., 1.253, 0.112, 0.064), (0.557, 0.875, 0.997, 0.066, 0.076), (0.557, -0.875, 0.997, 0.066, 0.076)] {
        if z != 0. && model != Body::Zhiguli { continue; }
        let mirror = doors.as_deref_mut().filter(|_| z != 0.).map_or(&mut s, |pair| &mut pair[(z < 0.) as usize].panel);
        for (a, b, c) in [(0., 0.35, Vec3::new(0.06, 0.08, 0.09)), (0.35, 0.5, Vec3::new(0.5, 0.24, 0.1)), (0.5, 1., Vec3::new(0.13, 0.22, 0.28))] {
            let v = |h: f32, z: f32| at([x, low + h * tall, z]);
            mirror.skin([v(b, z - wide), v(b, z + wide), v(a, z + wide), v(a, z - wide)], bare, -Vec3::X, c, p);
        }
    }
    interior::details(&mut s, model, ceiling, cloth, soot, cargo);
    // передние сиденья и диван сзади
    for z in [0.36, -0.36] {
        pad(&mut s, [-0.12, 0.5, z], [0.25, 0.09, 0.24], 0., cloth);
        pad(&mut s, [-0.39, 0.76, z], [0.07, 0.25, 0.23], 0.18, cloth);
    }
    if !cargo {
        pad(&mut s, [-0.95, 0.5, 0.], [0.24, 0.1, 0.66], 0., cloth);
        pad(&mut s, [-1.2, 0.74, 0.], [0.08, 0.22, 0.66], 0.25, cloth);
    }
    s.turn(0, offset, 0.);
    s
}

/// Руль: ступица в нуле, ось вдоль x, водитель — со стороны минуса.
pub fn helm(model: Body) -> Shape {
    let mut s = Shape::new(CAR_LEAF);
    let bare = [leaf_uv(Side::Bare, [0.; 3]); 4];
    let (n, m) = (32, 8);
    let fat = match model {
        Body::Bukhanka => 0.0125,
        Body::Gazelle => 0.019,
        _ => 0.0165,
    };
    let p = |i: usize, j: usize| {
        let ((sin, cos), (y, x)) = ((i as f32 / n as f32 * 2. * PI).sin_cos(), (j as f32 / m as f32 * 2. * PI).sin_cos());
        (at([x * fat, (RING + y * fat) * cos, (RING + y * fat) * sin]), Vec3::new(x, y * sin, y * cos))
    };
    for (i, j) in (0..n).flat_map(|i| (0..m).map(move |j| (i, j))) {
        let v = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)];
        let out = v[0].1 + v[2].1;
        // метка сверху: видно, насколько повёрнут
        let c = if i == 0 || i == n - 1 { Vec3::new(0.8, 0.16, 0.05) } else { Vec3::new(0.05, 0.05, 0.052) };
        s.skin(v.map(|v| v.0), bare, out, c * tone(out), mark::PLAIN);
    }
    s.outline(0, 0.09);
    let (steel, soot) = (Vec3::splat(0.32), Vec3::new(0.045, 0.045, 0.048));
    let (angles, w, color): (&[f32], f32, Vec3) = match model {
        Body::Zhiguli => (&[1.95, -1.95], 0.017, steel),
        Body::Bukhanka => (&[1.62, -1.62], 0.012, soot),
        Body::Gazelle => (&[1.67, -1.67, 2.53, -2.53], 0.028, soot * 1.4),
        Body::Niva => (&[1.76, -1.76, PI], 0.022, steel),
    };
    for &a in angles {
        let from = s.len();
        let along = |r: f32, w: f32| at([0.004, r * a.cos() - w * a.sin(), r * a.sin() + w * a.cos()]);
        s.skin([along(0.02, w), along(RING, w * 0.7), along(RING, -w * 0.7), along(0.02, -w)], bare, -Vec3::X, color, mark::PLAIN);
        s.outline(from, 0.08);
        if model == Body::Niva {
            for r in [0.067, 0.099, 0.131] {
                let (h, z) = (r * a.cos(), r * a.sin());
                zhiguli_tune::turned(&mut s, [0.003, h, z], [-1., h, z], &[[0.009, 0.], [0., 0.]], 8, zhiguli_tune::RUBBER, 0.);
            }
        }
    }
    if matches!(model, Body::Bukhanka | Body::Niva) {
        use zhiguli_tune::{RUBBER, STEEL, turned};
        turned(&mut s, [0.014, 0., 0.], [-1., 0., 0.], &[[0.045, 0.], [0.045, 0.027], [0.036, 0.034], [0., 0.034]], 20, STEEL, 0.05);
        turned(&mut s, [-0.02, 0., 0.], [-1., 0., 0.], &[[0.033, 0.], [0.03, 0.007], [0., 0.009]], 20, RUBBER, 0.05);
    } else {
        let size = if model == Body::Gazelle { [0.022, 0.056, 0.081] } else { [0.022, 0.036, 0.066] };
        pad(&mut s, [0., -0.006, 0.], size, 0., soot);
        brick(&mut s, [-0.0245, -0.02], [-0.016, 0.006], [-0.02, 0.02], Vec3::splat(0.6), mark::PLAIN);
    }
    s
}

/// Ёлочка-вонючка: висит вниз от нуля.
pub fn pine() -> Shape {
    let mut s = Shape::new(CAR_LEAF);
    let v = |x: f32, h: f32| at([0., h, x]);
    s.plain([v(-0.001, 0.), v(0.001, 0.), v(0.001, -0.05), v(-0.001, -0.05)], Vec3::splat(0.7));
    for (grow, c, x) in [(0.005, DARK, 0.03), (0., Vec3::new(0.24, 0.66, 0.30), 0.)] {
        for (top, low, w) in [(-0.045, -0.075, 0.02), (-0.06, -0.098, 0.028), (-0.08, -0.125, 0.036)] {
            let v = |z: f32, h: f32| v(z, h) + Vec3::X * x;
            s.plain([v(-0.002 - grow, top + grow), v(0.002 + grow, top + grow), v(w + grow * 1.4, low - grow), v(-w - grow * 1.4, low - grow)], c);
        }
    }
    s
}

/// Прибор без цифр: риски, красная зона справа.
pub fn gauge() -> Image {
    let n = 128;
    let data = (0..n * n)
        .flat_map(|k| {
            let p = (Vec2::new((k % n) as f32 + 0.5, (k / n) as f32 + 0.5) / n as f32 - 0.5) * 2.;
            // доля шкалы: от левого низа по часовой
            let (r, a) = (p.length(), (p.to_angle() - PI * 0.75).rem_euclid(2. * PI) / (PI * 1.5));
            let tick = a < 1.02 && r > 0.6 && ((a * 8.).fract() - 0.5).abs() > 0.43;
            let c = if r > 0.86 { Vec3::new(217., 207., 174.) } else if r > 0.8 { Vec3::new(12., 20., 18.) } else if tick { Vec3::new(255., 234., 192.) } else if a > 0.8 && a < 1. && r > 0.64 { Vec3::new(192., 67., 47.) } else { Vec3::new(20., 44., 36.) + 26. * (1. - r) };
            [c.x as u8, c.y as u8, c.z as u8, ((1. - r) * 50.).clamp(0., 1.).mul_add(255., 0.) as u8]
        })
        .collect();
    let mut img = art::rgba_image(n as u32, n as u32, data);
    img.sampler = bevy::image::ImageSampler::linear();
    img
}

/// Заводская штамповка: ось вдоль y, середина в нуле.
pub fn wheel() -> Shape {
    let mut s = Shape::new(CAR_LEAF);
    let (n, half) = (20, 0.1);
    let uv = |a: f32, r: f32| Vec2::new(120. + a.cos() * r, 1198. - a.sin() * r);
    for i in 0..n {
        let [a, b] = [i, i + 1].map(|i| i as f32 / n as f32 * 2. * PI);
        let p = |a: f32, r: f32, z: f32| at([a.cos() * r, a.sin() * r, z]);
        for k in [1., -1.] {
            let hub = at([0., 0., half * 0.8 * k]);
            s.skin([p(a, RIM * 0.9, half * k), p(b, RIM * 0.9, half * k), hub, hub], [uv(a, 104.), uv(b, 104.), uv(a, 0.), uv(a, 0.)], Vec3::Y * k, Vec3::splat(0.9), mark::CAR);
            s.skin([p(a, RIM, half * 0.7 * k), p(b, RIM, half * 0.7 * k), p(b, RIM * 0.9, half * k), p(a, RIM * 0.9, half * k)], [leaf_uv(Side::Bare, [0.; 3]); 4], p(a, 1., 0.) + Vec3::Y * k, Vec3::splat(0.035), mark::CAR);
        }
        s.skin([p(a, RIM, half * 0.7), p(b, RIM, half * 0.7), p(b, RIM, -half * 0.7), p(a, RIM, -half * 0.7)], [leaf_uv(Side::Bare, [0.; 3]); 4], p(a, 1., 0.), Vec3::splat(if i % 2 == 0 { 0.028 } else { 0.05 }), mark::CAR);
    }
    s.outline(0, 0.2);
    s
}

/// Место колеса `k` на кузове: он опущен, а колёса стоят на земле.
pub fn wheel_on(kit: &Kit, k: usize, steer: f32, roll: f32) -> Transform {
    let (p, camber) = kit.wheel(k);
    Transform::from_translation(p.extend(RIM + DROP) * U).with_rotation(Quat::from_rotation_z(steer) * camber * Quat::from_rotation_y(roll))
}

/// Где руль в машине, без его поворота.
pub fn wheel_at() -> Transform {
    Transform::from_translation(at(HELM)).with_rotation(Quat::from_rotation_y(RAKE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    /// Краски не повторяются, белая с мигалкой — только у машин с мигалкой. Хватает и на полный паркинг.
    #[test]
    fn zhiguli_paints_do_not_repeat() {
        for from in 0..300u16 {
            let mut kits: Vec<u16> = (0..14).map(|i| (from * 14 + i).wrapping_mul(40503)).collect();
            Body::distribute(&mut kits);
            for group in kits.chunks_exact(4) {
                assert!(Body::ALL.iter().all(|b| group.iter().any(|&seed| Body::of(seed) == *b)));
            }
            let mut x = from as f32 * 0.37;
            let paints = deal(&kits, || {
                x = (x * 7.13 + 0.219).fract();
                x
            });
            for (&seed, &paint) in kits.iter().zip(&paints) {
                assert!(Body::of(seed).palette().contains(&paint));
                assert_eq!(Body::of(seed), Kit::roll(seed).body);
            }
            let siren = |i: usize| Kit::roll(kits[i]).beacon(1.).is_some();
            let mut plain: Vec<u8> = (0..14).filter(|&i| !siren(i)).map(|i| paints[i]).collect();
            assert!((0..14).all(|i| !siren(i) || paints[i] == 0 && !plain.contains(&0)));
            plain.sort();
            assert!(plain.windows(2).all(|w| w[0] < w[1]), "{paints:?}");
        }
    }

    /// Фургон «Не глуши» собирается из тех же функций: гонка, ралли и паркинг не должны сдвинуться ни на бит.
    /// Меняешь сами машины нарочно — впиши новое число. Синусы на других системах округляются иначе.
    #[test]
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    fn cars_of_other_games_are_the_same_to_the_bit() {
        let mut print = 0xcbf2_9ce4_8422_2325u64;
        let mut add = |s: Shape| {
            for (_, v) in s.mesh().attributes() {
                v.get_bytes().iter().for_each(|&b| print = (print ^ b as u64).wrapping_mul(0x100_0000_01b3));
            }
        };
        for model in Body::ALL {
            for kit in [Kit::rally(model), Kit::roll(model.with_seed(1)), Kit::roll(model.with_seed(9))] {
                shell(None, &kit).into_iter().for_each(&mut add);
                add(cabin(None, model));
                let mut pair = Door::pair();
                shell(Some(&mut pair), &kit).into_iter().for_each(&mut add);
                add(cabin(Some(&mut pair), model));
                pair.into_iter().for_each(|d| [d.panel, d.glass].into_iter().for_each(&mut add));
            }
            add(helm(model));
        }
        assert_eq!(print, 9576932381043797549);
    }

    #[test]
    fn parking_only_the_moving_door_covers_the_opening() {
        for model in Body::ALL {
            check_door(model);
        }
    }

    fn check_door(model: Body) {
        let offset = model.cab();
        // Проверяем поперечное сечение у середины двери. В нём не должно оставаться
        // неподвижного металла, обивки или стекла на месте подвижной детали.
        let covers = |shape: Shape, height: f32| {
            let height = height + offset.z;
            let mesh = shape.mesh();
            let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
            pos.chunks_exact(4).any(|q| {
                q.iter().all(|p| p[1].abs() > 0.56 * U && p[1].signum() == q[0][1].signum())
                    && q.iter().any(|p| p[0] < offset.x * U) && q.iter().any(|p| p[0] > offset.x * U)
                    && q.iter().any(|p| p[2] < height * U) && q.iter().any(|p| p[2] > height * U)
            })
        };
        let kit = Kit::roll(model.with_seed(1));
        let [body, glass] = shell(None, &kit);
        assert!(covers(body, 0.6) && covers(glass, 1.15) && covers(cabin(None, kit.body), 0.6));
        let mut door = Door::pair();
        let [body, glass] = shell(Some(&mut door), &kit);
        let trim = cabin(Some(&mut door), kit.body);
        assert!(!covers(body, 0.6) && !covers(glass, 1.15) && !covers(trim, 0.6));
        for d in door {
            assert!(covers(d.panel, 0.6) && covers(d.glass, 1.15));
        }
    }
}
