//! Фургон «Не глуши»: та же Газель, но четыре двери, капот, бардачок и лючок бака — настоящие, а за сиденьями пустой кузов.
//! Точки навески — в метрах, оси мира: вперёд, влево, вверх от земли. Сетки — в единицах `U`, как у всех машин,
//! и каждая подвижная — от своей оси: `кузов * Transform::from_translation(ось * U).with_rotation(поворот)`.
use super::{utility::{pane, ring}, *};
use zhiguli_tune::{BODY, RED, RUBBER, STEEL, Stuff, brick, face, glow, hexa, matte, rod, shiny, turned};

type P = [f32; 3];

pub(crate) const FLOOR: f32 = 0.61;
/// Задняя петля от середины; створка доходит до середины — столько же.
const HINGE: f32 = 0.69;
/// Низ створки: ниже — порог и бампер.
const LOW: f32 = 0.555;
/// Задний фонарь на стойке: середина от оси и полширины.
pub(super) const LAMP: (f32, f32) = (0.749, 0.05);
/// Вырез под горловину в левом борту: вдоль и по высоте.
pub(super) const FILLER: ([f32; 2], [f32; 2]) = ([0., 0.12], [0.818, 0.918]);
/// Бардачок поперёк.
pub(super) const GLOVE: [f32; 2] = [-0.66, -0.36];
/// Где кончается передок и начинается грузовой отсек.
pub(super) const FRONT: f32 = 0.2;
/// Начало отсека за задними стойками и потолок.
const BACK: f32 = -1.94;
const CEIL: f32 = 2.165;
/// Просвет между рамой окна снаружи и изнутри.
const DEEP: f32 = 0.04;

const PLY: Stuff = matte(0.33, 0.205, 0.105);
const PLY_DARK: Stuff = matte(0.27, 0.165, 0.083);
const TRIM: Stuff = matte(0.075, 0.09, 0.12);
const GREY: Stuff = matte(0.23, 0.24, 0.245);
const PALE: Stuff = matte(0.42, 0.42, 0.39);
const SOOT: Stuff = matte(0.03, 0.032, 0.035);
const PIT: Stuff = matte(0.008, 0.009, 0.01);

/// Дверь на петле. Ручки — от петли, при закрытой двери.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hung {
    pub hinge: Vec3,
    pub long: f32,
    /// Дальше упрётся в борт.
    pub far: f32,
    pub outer: Vec3,
    pub inner: Vec3,
    /// Середина полотна: за неё держат оторванную.
    pub middle: Vec3,
}

const fn hung(k: f32, hinge: [f32; 2], long: f32, far: f32, [outer, inner, middle]: [P; 3]) -> Hung {
    const fn v(k: f32, p: P) -> Vec3 {
        Vec3::new(p[0], p[1] * k, p[2])
    }
    Hung { hinge: Vec3::new(hinge[0], hinge[1] * k, 0.), long, far, outer: v(k, outer), inner: v(k, inner), middle: v(k, middle) }
}
const fn front(k: f32) -> Hung {
    hung(k, [1.29, 0.808], 1.02, 1.25, [[-0.845, 0.03, 1.116], [-0.54, -0.148, 1.04], [-0.51, -0.05, 1.37]])
}
const fn rear(k: f32) -> Hung {
    hung(k, [TAIL, HINGE], HINGE, 2.75, [[-0.04, -0.573, 1.1], [0.085, -0.573, 1.1], [0.03, -0.345, 1.24]])
}

/// Водительская, пассажирская, левая и правая задние створки.
pub(crate) const DOORS: [Hung; 4] = [front(1.), front(-1.), rear(1.), rear(-1.)];

impl Hung {
    /// Поворот двери, распахнутой наружу на `a`.
    pub fn turn(&self, a: f32) -> Quat {
        Quat::from_rotation_z(-a * self.hinge.y.signum())
    }

    /// Оторванная лежит на земле лицом вверх: серединой в нуле, на высоте ноль. Единицы — как у сетки.
    pub fn lying(&self, door: &Door) -> Transform {
        let turn = if self.hinge.x < 0. { Quat::from_rotation_y(PI / 2.) } else { Quat::from_rotation_x(PI / 2. * self.hinge.y.signum()) };
        let all = || door.panel.faces().flatten().map(|p| turn * p);
        let (lo, hi) = all().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), p| (a.min(p), b.max(p)));
        Transform::from_translation(-((lo + hi) * 0.5).with_z(lo.z)).with_rotation(turn)
    }
}

/// Капот: ось у лобового, открывается вверх на 0..1.2 — `lift`. Бардачок: ось снизу, откидывается к пассажиру на 0..1.2 — тоже `lift`.
pub(crate) const HOOD: Vec3 = Vec3::new(1.45, 0., 1.265);
pub(crate) const GLOVE_LID: Vec3 = Vec3::new(1.17, -0.51, 0.95);
/// Где в бардачке лежит пистолет.
pub(crate) const GLOVE_BOX: Vec3 = Vec3::new(1.24, -0.51, 0.99);
pub(crate) fn lift(a: f32) -> Quat {
    Quat::from_rotation_y(-a)
}

/// Ключ в замке и стрелки крутятся вокруг `x`, плюс — по часовой для водителя. Ключ: 0 — вынут, `KEY_ON` — заведено.
pub(crate) const KEY: Vec3 = Vec3::new(0.88, 0.2, 1.12);
pub(crate) const KEY_ON: f32 = 1.2;
/// Оси стрелок: бензин, скорость, температура. Угол — `needle`.
pub(crate) const DIALS: [Vec3; 3] = [Vec3::new(1.043, 0.45, 1.22), Vec3::new(1.043, 0.36, 1.22), Vec3::new(1.043, 0.27, 1.22)];
/// Насколько стрелка уходит от верха в обе стороны.
const SWEEP: [f32; 3] = [1.1, 2.1, 1.1];

/// Стрелка прибора `i`: 0 — пусто, стоим, холодный; 1 — полный бак, 120 км/ч, кипит.
pub(crate) fn needle(i: usize, level: f32) -> Quat {
    Quat::from_rotation_x(SWEEP[i] * (2. * level.clamp(0., 1.) - 1.))
}

/// Лампа `k` на козырьке приборов, слева направо для водителя: выше обода руля, ниже дороги.
pub(crate) fn warn(k: usize) -> Vec3 {
    Vec3::new(1.055, 0.36 + (3. - k as f32) * 0.044, 1.386)
}

/// Лючок бака: ось сзади, открывается на 0..2 — поворот вокруг `z` с плюсом. Горловина — куда льют.
pub(crate) const FLAP: Vec3 = Vec3::new(0., 0.808, 0.868);
pub(crate) const NECK: Vec3 = Vec3::new(0.06, 0.8, 0.868);
/// Пробка радиатора: отсюда валит пар, сюда льют воду.
pub(crate) const RADIATOR: Vec3 = Vec3::new(1.925, 0., 0.99);

/// Набор навесного: голая Газель. Он же — для колёс и огней.
pub(crate) fn kit() -> Kit {
    let mut kit = Kit::default();
    kit.body = Body::Gazelle;
    kit
}

pub(crate) struct VanParts {
    /// Кузов с пустым отсеком и мотором, без дверей; отдельно стёкла: изнутри их не рисуют.
    pub body: Shape,
    pub glass: Shape,
    /// Передок: торпеда, сиденья, приборы без стрелок. Руль — `helm(Body::Gazelle)`, место — `cab() * U` и `wheel_at()`.
    pub cabin: Shape,
    /// По порядку `DOORS`, каждая от своей петли.
    pub doors: [Door; 4],
    pub hood: Shape,
    pub glove: Shape,
    pub key: Shape,
    /// Одна на все приборы.
    pub needle: Shape,
    pub flap: Shape,
}

pub(crate) fn van() -> VanParts {
    let mut pair = Door::pair();
    let [mut body, glass] = hull(Some(&mut pair), &kit(), true);
    let mut cabin = lounge(Some(&mut pair), Body::Gazelle, true);
    stern(&mut body);
    cargo(&mut body);
    bay(&mut body);
    neck(&mut body);
    dash(&mut cabin);
    bench(&mut cabin);
    pocket(&mut body);
    ladder(&mut body);
    for (d, k) in pair.iter_mut().zip([1., -1.]) {
        thicken(&mut d.panel, k);
    }
    let [left, right] = pair;
    let mut doors = [left, right, leaf(1.), leaf(-1.)];
    for (d, h) in doors.iter_mut().zip(DOORS) {
        d.panel.turn(0, -h.hinge * U, 0.);
        d.glass.turn(0, -h.hinge * U, 0.);
    }
    VanParts { body, glass, cabin, doors, hood: hood(), glove: glove(), key: key(), needle: pointer(), flap: flap() }
}

fn new() -> Shape {
    Shape::new(CAR_LEAF)
}
/// Из осей кабины в оси машины.
fn cab([x, h, z]: P) -> P {
    let c = Body::Gazelle.cab();
    [x + c.x, h + c.z, z]
}
fn both(k: f32) -> impl Fn(f32, f32) -> [f32; 2] {
    move |a, b| [a * k, b * k]
}

/// Рама окна изнутри: та же, что снаружи, сдвинутая на `shift`, и откосы до стекла. `edges` — ещё и торцы полотна.
fn liner(s: &mut Shape, corners: [P; 4], shift: P, radius: f32, edges: bool, stuff: Stuff) {
    let (out, d) = (corners.map(at), at(shift));
    let near = out.map(|p| p + d);
    let (hole, rim) = (ring(near, radius, 0.055), ring(out, radius, 0.055));
    let mid = out.iter().sum::<Vec3>() * 0.25;
    let put = |s: &mut Shape, v: [Vec3; 4], look: Vec3| face(s, v.map(|p| [p.x / U, p.z / U, p.y / U]), look, stuff);
    for i in 0..8 {
        let j = (i + 1) % 8;
        put(s, [near[i / 2], near[j / 2], hole[j], hole[i]], d);
        put(s, [hole[i], hole[j], rim[j], rim[i]], mid - (rim[i] + rim[j]) * 0.5);
        if edges && i % 2 == 1 {
            put(s, [out[i / 2], out[j / 2], near[j / 2], near[i / 2]], (out[i / 2] + out[j / 2]) * 0.5 - mid);
        }
    }
}

/// Корма: стойки, порог и верх проёма.
fn stern(s: &mut Shape) {
    let f = Body::Gazelle.profile();
    let (wide, belt, rail) = (0.808, f.belt, f.rail);
    let sill = LOW - 0.005;
    let edge = TAIL + 0.058;
    face(s, [[TAIL, sill, HINGE], [TAIL, sill, -HINGE], [TAIL, 0.22, -HINGE], [TAIL, 0.22, HINGE]], -Vec3::X, BODY);
    face(s, [[TAIL, sill, HINGE], [TAIL, sill, -HINGE], [edge, sill, -HINGE], [edge, sill, HINGE]], Vec3::Z, SOOT);
    face(s, [[edge, sill, HINGE], [edge, sill, -HINGE], [edge, FLOOR, -HINGE], [edge, FLOOR, HINGE]], -Vec3::X, STEEL);
    let (peak, w) = (f.rear[1] + 0.08, f.width - 0.08);
    face(s, [[peak, Body::Gazelle.roof(), w], [peak, Body::Gazelle.roof(), -w], [f.rear[1], rail, -f.width], [f.rear[1], rail, f.width]], Vec3::Z - Vec3::X, BODY);
    face(s, [[f.rear[1], rail, 0.74], [f.rear[1], rail, -0.74], [BACK + DEEP, rail, -0.74], [BACK + DEEP, rail, 0.74]], -Vec3::Z, BODY);
    face(s, [[BACK + DEEP, rail, 0.716], [BACK + DEEP, rail, -0.716], [BACK + 0.08, CEIL, -0.66], [BACK + 0.08, CEIL, 0.66]], Vec3::X, PALE);
    // упор над створками
    brick(s, [f.rear[1] + 0.045, f.rear[1] + 0.065], [rail - 0.02, rail], [-HINGE, HINGE], RUBBER);
    for k in [1., -1.] {
        let side = both(k);
        let post = |t: f32, z: f32| f.pane(false, t, z * k);
        face(s, [[TAIL, belt, wide * k], [TAIL, belt, HINGE * k], [TAIL, 0.22, HINGE * k], [TAIL, 0.22, wide * k]], -Vec3::X, BODY);
        face(s, [[TAIL, belt, wide * k], [TAIL, belt, HINGE * k], post(0., HINGE), post(0., wide)], Vec3::Z, BODY);
        face(s, [post(0., wide), post(1., f.width), post(1., HINGE), post(0., HINGE)], -Vec3::X, BODY);
        // бок проёма и внутренняя сторона стойки
        let inner = |h: f32, x: f32, z: f32| [x, h, z * k];
        face(s, [inner(sill, TAIL, HINGE), inner(belt, TAIL, HINGE), inner(belt, BACK, HINGE), inner(sill, BACK, HINGE)], -Vec3::Y * k, BODY);
        face(s, [post(0., HINGE), post(1., HINGE), inner(rail, BACK + DEEP, HINGE), inner(belt, BACK, HINGE)], -Vec3::Y * k, BODY);
        face(s, [inner(FLOOR, BACK, HINGE), inner(belt, BACK, HINGE), inner(belt, BACK, 0.768), inner(FLOOR, BACK, 0.768)], Vec3::X, GREY);
        face(s, [inner(belt, BACK, HINGE), inner(rail, BACK + DEEP, HINGE), inner(rail, BACK + DEEP, 0.716), inner(belt, BACK, 0.768)], Vec3::X, GREY);
        // резиновый упор: по нему створка и встаёт на место
        let stop = |h: f32, x: f32| [[x, h, HINGE * k], [x + 0.02, h, HINGE * k], [x + 0.02, h, (HINGE - 0.02) * k], [x, h, (HINGE - 0.02) * k]];
        hexa(s, stop(FLOOR - 0.004, TAIL + 0.045), stop(belt - 0.003, TAIL + 0.045), RUBBER);
        hexa(s, stop(belt + 0.003, f.rear[0] + 0.045), stop(rail, f.rear[1] + 0.045), RUBBER);
        for h in [0.605, 1.215, 1.8] {
            let x = if h > belt { -1.975 } else { TAIL };
            for d in [-0.055, 0.035] {
                rod(s, [TAIL, h + d, HINGE * k], [TAIL, h + d + 0.02, HINGE * k], 0.014, STEEL);
                brick(s, [TAIL - 0.008, x], [h + d + 0.002, h + d + 0.018], side(HINGE, HINGE + 0.055), STEEL);
            }
        }
    }
}

/// Задняя створка: лист, обшивка, окно, ручки с обеих сторон; у левой — номер.
fn leaf(k: f32) -> Door {
    let [mut d, _] = Door::pair();
    let (s, f, side) = (&mut d.panel, Body::Gazelle.profile(), both(k));
    let (mid, edge) = (0.0035, HINGE - 0.004);
    brick(s, [TAIL, TAIL + DEEP], [LOW, f.belt], side(mid, edge), BODY);
    let c = |t: f32, z: f32| f.pane(false, t, z * k);
    let corners = [c(0.994, edge), c(0.994, mid), c(0., mid), c(0., edge)];
    pane(s, &mut d.glass, corners, -Vec3::X, 0.025);
    liner(s, corners, [DEEP, 0., 0.], 0.025, true, BODY);
    // молдинг продолжает бортовой
    brick(s, [TAIL - 0.014, TAIL], [0.855, 0.912], side(0.023, edge - 0.012), RUBBER);
    // обшивка: фанера в раме и карман
    let x = TAIL + DEEP;
    brick(s, [x, x + 0.007], [LOW + 0.04, f.belt - 0.03], side(0.035, edge - 0.04), TRIM);
    brick(s, [x + 0.006, x + 0.011], [LOW + 0.075, 1.02], side(0.075, edge - 0.08), PLY);
    for (h, z) in [(LOW + 0.1, 0.1), (LOW + 0.1, edge - 0.105), (0.99, 0.1), (0.99, edge - 0.105)] {
        turned(s, [x + 0.01, h, z * k], [1., h, z * k], &[[0.008, 0.], [0.006, 0.004], [0., 0.004]], 6, STEEL, 0.);
    }
    // ручка снаружи и поручень с защёлкой внутри
    let at_hand = HINGE - 0.573;
    brick(s, [TAIL - 0.007, TAIL], [1.065, 1.135], side(at_hand - 0.095, at_hand + 0.095), RUBBER);
    brick(s, [TAIL - 0.046, TAIL - 0.03], [1.084, 1.116], side(at_hand - 0.082, at_hand + 0.082), STEEL);
    for z in [at_hand - 0.07, at_hand + 0.07] {
        brick(s, [TAIL - 0.032, TAIL - 0.005], [1.088, 1.112], side(z - 0.012, z + 0.012), STEEL);
        rod(s, [x, 1.1, z * k], [x + 0.045, 1.1, z * k], 0.011, STEEL);
    }
    rod(s, [x + 0.045, 1.1, (at_hand - 0.085) * k], [x + 0.045, 1.1, (at_hand + 0.085) * k], 0.013, STEEL);
    brick(s, [x + 0.005, x + 0.018], [1.15, 1.19], side(at_hand - 0.05, at_hand + 0.03), STEEL);
    // запоры вверх и вниз по кромке
    for (a, b) in [(LOW + 0.01, LOW + 0.13), (f.belt - 0.1, f.belt - 0.01)] {
        rod(s, [x + 0.004, a, 0.02 * k], [x + 0.004, b, 0.02 * k], 0.008, STEEL);
    }
    for h in [0.605, 1.215, 1.8] {
        rod(s, [TAIL, h - 0.034, HINGE * k], [TAIL, h + 0.034, HINGE * k], 0.013, STEEL);
        let x = if h > f.belt { -1.972 } else { TAIL };
        brick(s, [TAIL - 0.008, x], [h - 0.02, h + 0.02], side(HINGE - 0.1, HINGE - 0.002), STEEL);
    }
    if k < 0. {
        // крепление запаски: плита, шпилька и барашек
        let c = [0.8, -(HINGE - 0.47 * HINGE)];
        brick(s, [TAIL - 0.026, TAIL], [c[0] - 0.09, c[0] + 0.09], [c[1] - 0.09, c[1] + 0.09], SOOT);
        rod(s, [TAIL - 0.02, c[0], c[1]], [TAIL - 0.19, c[0], c[1]], 0.012, STEEL);
        turned(s, [TAIL - 0.17, c[0], c[1]], [TAIL - 1., c[0], c[1]], &[[0.045, 0.], [0.045, 0.012], [0.018, 0.014], [0.018, 0.03], [0., 0.03]], 12, STEEL, 0.04);
    }
    if k > 0. {
        // стык створок закрывает планка на левой
        brick(s, [TAIL - 0.007, TAIL], [LOW, f.belt], [-0.014, 0.014], BODY);
        let v = |z: f32, y: f32| at([TAIL - 0.012, 0.69 + y, 0.345 + z]);
        brick(s, [TAIL - 0.01, TAIL], [0.62, 0.76], [0.068, 0.622], RUBBER);
        s.skin(
            [v(0.27, 0.063), v(-0.27, 0.063), v(-0.27, -0.063), v(0.27, -0.063)],
            [Vec2::new(300., 1088.), Vec2::new(473., 1088.), Vec2::new(473., 1128.), Vec2::new(300., 1128.)],
            -Vec3::X,
            Vec3::ONE,
            mark::CAR,
        );
        brick(s, [TAIL - 0.022, TAIL], [0.772, 0.79], [0.24, 0.45], RUBBER);
    }
    d
}

/// Передней двери, чтобы не была бумажной в руках и на земле: низ и рама окна изнутри.
fn thicken(s: &mut Shape, k: f32) {
    let f = Body::Gazelle.profile();
    let (post, hinge) = (Body::Gazelle.cab().x + POST, f.door_front());
    face(s, [[post, f.sill, 0.715 * k], [hinge[0], f.sill, 0.715 * k], [hinge[0], f.sill, 0.808 * k], [post, f.sill, 0.808 * k]], -Vec3::Z, RUBBER);
    liner(s, [f.side(post, 1., k), f.side(hinge[1], 1., k), f.side(hinge[0], 0., k), f.side(post, 0., k)], [0., 0., -DEEP * k], 0.012, true, TRIM);
}

/// Пустой кузов за сиденьями.
fn cargo(s: &mut Shape) {
    let f = Body::Gazelle.profile();
    let (post, belt, rail) = (Body::Gazelle.cab().x + POST, f.belt, f.rail);
    let start = TAIL + 0.058;
    // колёсная арка: пол и борта её обходят, иначе торчали бы в нише снаружи
    let bump = |i: usize| {
        let a = f32::lerp(PI - 0.815, 0.815, i as f32 / 8.);
        [-1.21 + a.cos() * 0.405, RIM + a.sin() * 0.405]
    };
    let above = |x: f32| {
        let d = (x + 1.21).abs();
        if d < 0.277 { RIM + (0.405 * 0.405 - d * d).sqrt() } else { FLOOR }
    };
    let (whole, sides) = ([[start, FRONT]], [[start, bump(0)[0]], [bump(8)[0], FRONT]]);
    // пол в продольных рёбрах
    let floor = |s: &mut Shape, [a, b]: [f32; 2], z: [f32; 2]| face(s, [[a, FLOOR, z[0]], [a, FLOOR, z[1]], [b, FLOOR, z[1]], [b, FLOOR, z[0]]], Vec3::Z, GREY);
    floor(s, whole[0], [-0.395, 0.395]);
    for i in 0..13 {
        let z = (i as f32 - 6.) * 0.105;
        for [a, b] in if z.abs() < 0.38 { &whole[..] } else { &sides[..] } {
            brick(s, [a + 0.03, b - 0.02], [FLOOR, FLOOR + 0.006], [z - 0.022, z + 0.022], GREY);
        }
    }
    brick(s, [FRONT - 0.02, FRONT + 0.01], [FLOOR, FLOOR + 0.008], [-0.7, 0.7], STEEL);
    // потолок
    let top = |x: f32, z: f32| [x, CEIL, z];
    face(s, [top(BACK + 0.08, 0.66), top(0.78, 0.66), top(0.78, -0.66), top(BACK + 0.08, -0.66)], -Vec3::Z, PALE);
    face(s, [top(0.78, 0.66), top(0.78, -0.66), [0.852, rail, -0.716], [0.852, rail, 0.716]], -Vec3::X, PALE);
    for x in [-1.42, -0.98, -0.32, 0.13] {
        brick(s, [x - 0.02, x + 0.02], [CEIL - 0.018, CEIL], [-0.655, 0.655], GREY);
    }
    // плафон
    brick(s, [-0.75, -0.55], [CEIL - 0.02, CEIL], [-0.075, 0.075], RUBBER);
    brick(s, [-0.735, -0.565], [CEIL - 0.038, CEIL - 0.018], [-0.06, 0.06], glow(1.5, 1.15, 0.7));
    for k in [1., -1.] {
        let (side, out) = (both(k), Vec3::Y * k);
        let wall = |x: f32, h: f32, z: f32| [x, h, z * k];
        // фанера между рёбрами, понизу жесть
        let ribs = [BACK + 0.03, -1.4, -0.88, -0.36, FRONT - 0.03];
        let mut cuts: Vec<f32> = ribs.into_iter().chain((0..=8).map(|i| bump(i)[0])).collect();
        cuts.sort_by(f32::total_cmp);
        for w in cuts.windows(2) {
            let i = ribs.iter().filter(|&&r| r < (w[0] + w[1]) * 0.5).count();
            face(s, [wall(w[0], belt, 0.715), wall(w[1], belt, 0.715), wall(w[1], above(w[1]), 0.715), wall(w[0], above(w[0]), 0.715)], -out, if i % 2 == 0 { PLY } else { PLY_DARK });
        }
        face(s, [wall(BACK, belt, 0.715), wall(ribs[0], belt, 0.715), wall(ribs[0], FLOOR, 0.715), wall(BACK, FLOOR, 0.715)], -out, GREY);
        face(s, [wall(ribs[4], belt, 0.715), wall(FRONT, belt, 0.715), wall(FRONT, FLOOR, 0.715), wall(ribs[4], FLOOR, 0.715)], -out, GREY);
        for x in ribs {
            brick(s, [x - 0.022, x + 0.022], [above(x - 0.022).max(above(x + 0.022)), belt + 0.004], side(0.697, 0.716), GREY);
        }
        for [a, b] in sides {
            floor(s, [a, b], side(0.395, 0.72));
            brick(s, [a.max(BACK), b], [FLOOR, FLOOR + 0.09], side(0.703, 0.716), GREY);
        }
        // подоконник, рамы окон, угол за последним окном, скос к потолку
        face(s, [wall(BACK, belt + 0.002, 0.7), wall(FRONT, belt + 0.002, 0.7), wall(FRONT, belt + 0.002, 0.77), wall(BACK, belt + 0.002, 0.77)], Vec3::Z, GREY);
        let quarter = [-1.89, -1.85];
        let divider = |i: usize| quarter.map(|v| f32::lerp(v, post, i as f32 / 2.));
        for i in 0..2 {
            let (l, r) = (divider(i), divider(i + 1));
            liner(s, [f.side(l[1], 1., k), f.side(r[1], 1., k), f.side(r[0], 0., k), f.side(l[0], 0., k)], [0., 0., -DEEP * k], 0.02, i == 1, GREY);
        }
        face(s, [wall(BACK, belt, 0.768), wall(BACK + DEEP, rail, 0.716), wall(quarter[1], rail, 0.716), wall(quarter[0], belt, 0.768)], -out, GREY);
        face(s, [wall(BACK + DEEP, rail, 0.716), wall(0.852, rail, 0.716), wall(0.78, CEIL, 0.66), wall(BACK + 0.08, CEIL, 0.66)], -out, PALE);
        // верх и порог дверного проёма
        face(s, [wall(post, rail, 0.716), wall(0.852, rail, 0.716), wall(0.852, rail, 0.756), wall(post, rail, 0.756)], -Vec3::Z, BODY);
        let door = f.door_front();
        face(s, [wall(post, f.sill - 0.002, 0.715), wall(door[0], f.sill - 0.002, 0.715), wall(door[0], f.sill - 0.002, 0.808), wall(post, f.sill - 0.002, 0.808)], Vec3::Z, RUBBER);
        // на волос впереди торца двери: в одной плоскости с ним стойка мерцала
        let gap = 0.004;
        face(s, [f.side(door[0] + gap, 0., k), f.side(door[1] + gap, 1., k), wall(door[1] + gap, rail, 0.716), wall(door[0] + gap, belt, 0.768)], -Vec3::X, BODY);
        // поручень вдоль окон: держаться на ходу
        rod(s, wall(BACK + 0.12, rail + 0.03, 0.675), wall(post - 0.1, rail + 0.03, 0.675), 0.013, STEEL);
        for x in [BACK + 0.16, -0.88, post - 0.14] {
            rod(s, wall(x, rail + 0.03, 0.675), wall(x, rail + 0.05, 0.72), 0.009, STEEL);
        }
        for i in 0..8 {
            let ([x, h], [y, g]) = (bump(i), bump(i + 1));
            face(s, [wall(x, h, 0.395), wall(y, g, 0.395), wall(y, g, 0.72), wall(x, h, 0.72)], Vec3::new((x + y) * 0.5 + 1.21, 0., 0.3), GREY);
            face(s, [wall(x, h, 0.395), wall(y, g, 0.395), wall(y, FLOOR, 0.395), wall(x, FLOOR, 0.395)], -out, GREY);
        }
    }
}

/// Под капотом: мотор, аккумулятор слева от него, радиатор с пробкой у самой решётки.
fn bay(s: &mut Shape) {
    let f = Body::Gazelle.profile();
    let (low, x0, x1, w) = (0.64, 1.452, 1.968, 0.745);
    let top = |x: f32| f32::lerp(f.hood, f.belt, (NOSE - x) / (NOSE - f.front[0])) - 0.03;
    let pan = low - 0.004;
    face(s, [[x0, pan, w], [x0, pan, -w], [x1, pan, -w], [x1, pan, w]], Vec3::Z, PIT);
    face(s, [[x0, low, w], [x0, low, -w], [x0, top(x0), -w], [x0, top(x0), w]], Vec3::X, SOOT);
    face(s, [[x1, low, w], [x1, low, -w], [x1, top(x1), -w], [x1, top(x1), w]], -Vec3::X, SOOT);
    face(s, [[x1, top(x1), 0.806], [x1, top(x1), -0.806], [NOSE - 0.001, top(NOSE), -0.806], [NOSE - 0.001, top(NOSE), 0.806]], Vec3::Z, BODY);
    for k in [1., -1.] {
        face(s, [[x0, low, w * k], [x1, low, w * k], [x1, top(x1), w * k], [x0, top(x0), w * k]], -Vec3::Y * k, SOOT);
        face(s, [[x0, top(x0), w * k], [x1, top(x1), w * k], [x1, top(x1), 0.806 * k], [x0, top(x0), 0.806 * k]], Vec3::Z, BODY);
        // чашка подвески
        turned(s, [1.55, low, 0.6 * k], [1.55, 1., 0.6 * k], &[[0.12, 0.], [0.1, 0.12], [0.04, 0.13], [0.04, 0.15], [0., 0.15]], 14, SOOT, 0.05);
    }
    // мотор
    let iron = matte(0.1, 0.105, 0.11);
    brick(s, [1.48, 1.85], [low, 0.96], [-0.24, 0.22], iron);
    brick(s, [1.48, 1.81], [0.96, 1.04], [-0.15, 0.13], shiny(0.36, 0.37, 0.38));
    for i in 0..4 {
        let x = 1.55 + i as f32 * 0.075;
        rod(s, [x, 0.93, -0.21], [x, 1.0, -0.26], 0.015, RUBBER);
        rod(s, [x, 0.995, -0.255], [x + 0.015, 1.02, -0.15], 0.008, shiny(0.5, 0.05, 0.02));
        // коллектор
        rod(s, [x, 0.9, 0.22], [x, 0.8, 0.36], 0.026, matte(0.17, 0.09, 0.055));
    }
    turned(s, [1.77, 1.04, -0.01], [1.77, 2., -0.01], &[[0.028, 0.], [0.028, 0.016], [0.02, 0.02], [0., 0.02]], 12, shiny(0.8, 0.55, 0.03), 0.05);
    // воздушный фильтр
    turned(s, [1.59, 1.03, 0.0], [1.59, 2., 0.0], &[[0.1, 0.], [0.115, 0.012], [0.115, 0.05], [0.1, 0.064], [0.014, 0.068], [0.014, 0.08], [0., 0.08]], 20, SOOT, 0.06);
    // щит: короб отопителя и жгут
    brick(s, [1.452, 1.5], [0.98, 1.16], [-0.62, -0.3], iron);
    rod(s, [1.462, 1.12, -0.2], [1.462, 1.12, 0.68], 0.012, RUBBER);
    rod(s, [1.47, 1.02, -0.34], [1.6, 0.9, -0.22], 0.02, RUBBER);
    // вентилятор и шкив
    turned(s, [1.83, 0.8, 0.], [2., 0.8, 0.], &[[0.055, 0.], [0.055, 0.03], [0.02, 0.035], [0., 0.035]], 14, STEEL, 0.05);
    for i in 0..5 {
        let a = i as f32 / 5. * 2. * PI;
        let v = |r: f32, da: f32, x: f32| [x, 0.8 + r * (a + da).cos(), r * (a + da).sin()];
        face(s, [v(0.03, 0.2, 1.862), v(0.15, 0.2, 1.858), v(0.15, -0.25, 1.874), v(0.03, -0.25, 1.87)], Vec3::X, shiny(0.7, 0.5, 0.05));
    }
    // радиатор: соты, бачок, пробка
    brick(s, [1.895, 1.945], [low, 0.92], [-0.4, 0.4], matte(0.05, 0.05, 0.052));
    brick(s, [1.888, 1.952], [0.92, 0.955], [-0.41, 0.41], matte(0.13, 0.12, 0.1));
    let cap = RADIATOR;
    turned(s, [cap.x, 0.955, cap.y], [cap.x, 2., cap.y], &[[0.022, 0.], [0.022, 0.014], [0.036, 0.016], [0.036, 0.03], [0., 0.034]], 14, shiny(0.75, 0.6, 0.12), 0.05);
    for i in 0..9 {
        let h = low + 0.03 + i as f32 * 0.03;
        brick(s, [1.89, 1.896], [h, h + 0.006], [-0.39, 0.39], GREY);
    }
    // патрубки
    for w in [[[1.89, 0.9, 0.3], [1.82, 0.95, 0.26]], [[1.82, 0.95, 0.26], [1.76, 0.94, 0.14]], [[1.89, 0.7, -0.3], [1.78, 0.69, -0.18]]] {
        rod(s, w[0], w[1], 0.026, RUBBER);
    }
    // аккумулятор: плюс красный
    brick(s, [1.62, 1.84], [low, 0.88], [-0.68, -0.44], matte(0.02, 0.021, 0.024));
    brick(s, [1.615, 1.845], [0.88, 0.905], [-0.685, -0.435], matte(0.17, 0.18, 0.19));
    for (z, c) in [(-0.63, RED), (-0.49, shiny(0.03, 0.1, 0.45))] {
        rod(s, [1.66, 0.9, z], [1.66, 0.93, z], 0.018, c);
        for (p, q) in [([1.66, 0.922, z], [1.59, 0.92, z]), ([1.59, 0.92, z], [1.54, 0.7, z + 0.03])] {
            rod(s, p, q, 0.009, c);
        }
    }
    // бачок омывателя
    brick(s, [1.66, 1.86], [low, 0.92], [0.46, 0.68], shiny(0.62, 0.64, 0.6));
    turned(s, [1.77, 0.92, 0.57], [1.77, 2., 0.57], &[[0.03, 0.], [0.03, 0.02], [0., 0.022]], 12, shiny(0.03, 0.16, 0.5), 0.05);
}

fn hood() -> Shape {
    let (mut s, f) = (new(), Body::Gazelle.profile());
    let v = |t: f32, z: f32, drop: f32| {
        let [x, h, z] = f.hood_at(t, z);
        [x, h - drop, z]
    };
    let sheet = |t: [f32; 2], w: f32, drop: f32| [v(t[0], w, drop), v(t[0], -w, drop), v(t[1], -w, drop), v(t[1], w, drop)];
    hexa(&mut s, sheet([0.004, 0.985], 0.8, 0.), sheet([0.004, 0.985], 0.8, 0.014), BODY);
    // изнанка: рама и косынки
    let brace = |s: &mut Shape, a: P, b: P| rod(s, a, b, 0.013, GREY);
    let q = [v(0.09, 0.7, 0.018), v(0.09, -0.7, 0.018), v(0.9, -0.7, 0.018), v(0.9, 0.7, 0.018)];
    for i in 0..4 {
        brace(&mut s, q[i], q[(i + 1) % 4]);
    }
    brace(&mut s, q[0], q[2]);
    brace(&mut s, q[1], q[3]);
    // две складки сверху, замок спереди
    for k in [1., -1.] {
        rod(&mut s, v(0.06, 0.36 * k, 0.003), v(0.93, 0.44 * k, 0.003), 0.009, BODY);
    }
    rod(&mut s, v(0.06, 0., 0.014), v(0.06, 0., 0.05), 0.012, STEEL);
    s.turn(0, -HOOD * U, 0.);
    s
}

/// Горловина в левом борту за водительской дверью.
fn neck(s: &mut Shape) {
    let ([a, b], [lo, hi]) = FILLER;
    let (z, deep) = (0.808, 0.745);
    let mid = [(a + b) * 0.5, (lo + hi) * 0.5];
    for (v, out) in [
        ([[a, lo, z], [b, lo, z], [b, lo, deep], [a, lo, deep]], Vec3::Z),
        ([[a, hi, z], [b, hi, z], [b, hi, deep], [a, hi, deep]], -Vec3::Z),
        ([[a, lo, z], [a, hi, z], [a, hi, deep], [a, lo, deep]], Vec3::X),
        ([[b, lo, z], [b, hi, z], [b, hi, deep], [b, lo, deep]], -Vec3::X),
        ([[a, lo, deep], [a, hi, deep], [b, hi, deep], [b, lo, deep]], Vec3::Y),
    ] {
        face(s, v, out, SOOT);
    }
    let [x, h] = mid;
    turned(s, [x, h, deep], [x, h, 1.], &[[0.036, 0.], [0.036, 0.045], [0.026, 0.045], [0.026, 0.004]], 16, STEEL, 0.04);
    turned(s, [x, h, deep + 0.004], [x, h, 1.], &[[0.027, 0.], [0., 0.001]], 16, PIT, 0.);
}

/// Лючок с пробкой на изнанке: открыл — и горловина свободна.
fn flap() -> Shape {
    let mut s = new();
    let ([a, b], [lo, hi]) = FILLER;
    brick(&mut s, [a + 0.003, b - 0.003], [lo + 0.003, hi - 0.003], [0.806, 0.813], BODY);
    brick(&mut s, [b - 0.03, b - 0.012], [0.855, 0.881], [0.812, 0.8145], RUBBER);
    let [x, h] = [(a + b) * 0.5, (lo + hi) * 0.5];
    turned(&mut s, [x, h, 0.806], [x, h, 0.], &[[0.033, 0.], [0.033, 0.013], [0., 0.013]], 14, RED, 0.04);
    rod(&mut s, [a, lo + 0.01, 0.806], [a, hi - 0.01, 0.806], 0.005, STEEL);
    s.turn(0, -FLAP * U, 0.);
    s
}

/// Приборы перед водителем, замок зажигания и нутро бардачка — к готовому салону.
fn dash(s: &mut Shape) {
    let cream = glow(0.75, 0.68, 0.5);
    let (hot, black) = (glow(1., 0.09, 0.03), matte(0.012, 0.014, 0.016));
    for (i, p) in DIALS.into_iter().enumerate() {
        let r = 0.041;
        let c = [p.x + 0.009, p.z, p.y];
        turned(s, [c[0], c[1], c[2]], [0., c[1], c[2]], &[[r + 0.004, -0.004], [r + 0.004, 0.005], [r, 0.005], [r, 0.001], [0., 0.001]], 24, black, 0.);
        turned(s, [c[0], c[1], c[2]], [0., c[1], c[2]], &[[r + 0.003, 0.0052], [r, 0.0056]], 24, STEEL, 0.);
        // риски: `k` — доля шкалы
        let dot = |s: &mut Shape, k: f32, r0: f32, r1: f32, w: f32, c: Stuff| {
            let a = SWEEP[i] * (2. * k - 1.);
            let v = |r: f32, w: f32| [p.x + 0.006, p.z + r * a.cos() + w * a.sin(), p.y - r * a.sin() + w * a.cos()];
            face(s, [v(r1, w), v(r1, -w), v(r0, -w), v(r0, w)], -Vec3::X, c);
        };
        let n = [4, 6, 4][i];
        for j in 0..=n {
            let k = j as f32 / n as f32;
            let bad = i == 0 && j == 0 || i == 2 && j == n;
            dot(s, k, r * 0.68, r * 0.92, if bad { 0.0022 } else { 0.0013 }, if bad { hot } else { cream });
        }
        if i != 1 {
            // красный край: пусто или кипит
            for j in 0..5 {
                let k = 0.02 + j as f32 * 0.034;
                dot(s, if i == 0 { k } else { 1. - k }, r * 0.84, r * 0.92, 0.0024, hot);
            }
        }
        // значок: колонка или градусник
        let v = |dz: f32, dh: f32| [p.x + 0.005, p.z - r * 0.5 + dh, p.y + dz];
        let bit = |s: &mut Shape, z: [f32; 2], h: [f32; 2], c: Stuff| face(s, [v(z[0], h[1]), v(z[1], h[1]), v(z[1], h[0]), v(z[0], h[0])], -Vec3::X, c);
        match i {
            0 => {
                bit(s, [-0.003, 0.006], [-0.007, 0.007], cream);
                bit(s, [-0.0075, -0.006], [-0.006, 0.005], cream);
                bit(s, [-0.006, -0.003], [-0.006, -0.0045], cream);
            }
            2 => {
                bit(s, [-0.0015, 0.0015], [-0.004, 0.008], cream);
                bit(s, [-0.004, 0.004], [-0.009, -0.003], cream);
                bit(s, [-0.006, -0.0025], [0.003, 0.0045], cream);
            }
            _ => {}
        }
    }
    // козырёк с лампами: сами лампы зажигает `neglushi_scene_view.rs`
    let (a, b) = (warn(6), warn(0));
    hexa(s, [[a.x + 0.004, 1.3, a.y - 0.034], [a.x + 0.004, a.z + 0.028, a.y - 0.034], [a.x + 0.004, a.z + 0.028, b.y + 0.034], [a.x + 0.004, 1.3, b.y + 0.034]],
        [[a.x + 0.07, 1.25, a.y - 0.05], [a.x + 0.05, a.z + 0.032, a.y - 0.04], [a.x + 0.05, a.z + 0.032, b.y + 0.04], [a.x + 0.07, 1.25, b.y + 0.05]], black);
    // замок зажигания
    let [x, h, z] = [KEY.x, KEY.z, KEY.y];
    hexa(s, [[x + 0.02, h - 0.022, z - 0.024], [x + 0.02, h + 0.022, z - 0.024], [x + 0.02, h + 0.022, z + 0.02], [x + 0.02, h - 0.022, z + 0.02]],
        [[x + 0.19, h - 0.03, z - 0.02], [x + 0.19, h + 0.05, z - 0.02], [x + 0.19, h + 0.05, z + 0.17], [x + 0.19, h - 0.03, z + 0.17]], matte(0.05, 0.053, 0.058));
    turned(s, [x + 0.022, h, z], [0., h, z], &[[0.019, 0.], [0.019, 0.016], [0.015, 0.02], [0.015, 0.016], [0., 0.016]], 16, STEEL, 0.04);
    // бардачок: ниша
    let v = |x: f32, h: f32, z: f32| cab([x, h, z]);
    let ([a, b], (x0, x1), (lo, hi)) = (GLOVE, (0.475, 0.73), (0.652, 0.852));
    for (q, out) in [
        ([v(x1, lo, a), v(x1, lo, b), v(x1, hi, b), v(x1, hi, a)], -Vec3::X),
        ([v(0.56, lo, a), v(0.56, lo, b), v(x1, lo, b), v(x1, lo, a)], Vec3::Z),
        ([v(x0, hi, a), v(x0, hi, b), v(x1, hi, b), v(x1, hi, a)], -Vec3::Z),
        ([v(x0, 0.78, a), v(x0, hi, a), v(x1, hi, a), v(x1, lo, a)], Vec3::Y),
        ([v(x0, 0.78, b), v(x0, hi, b), v(x1, hi, b), v(x1, lo, b)], -Vec3::Y),
        ([v(x0, 0.78, a), v(0.56, lo, a), v(x1, lo, a), v(x1, lo, a)], Vec3::Y),
        ([v(x0, 0.78, b), v(0.56, lo, b), v(x1, lo, b), v(x1, lo, b)], -Vec3::Y),
    ] {
        face(s, q, out, matte(0.045, 0.047, 0.05));
    }
}

/// Три сиденья за кабиной, спиной к ней: `crew::seat` в «Не глуши» — их середины.
fn bench(s: &mut Shape) {
    let cloth = Vec3::new(0.06, 0.135, 0.26);
    for z in [-0.47, 0., 0.47] {
        pad(s, [-0.3, 0.81, z], [0.25, 0.09, 0.21], 0., cloth);
        pad(s, [-0.025, 1.06, z], [0.06, 0.25, 0.2], -0.16, cloth);
        brick(s, [-0.5, -0.06], [FLOOR + 0.05, 0.735], [z - 0.17, z + 0.17], SOOT);
        for x in [-0.46, -0.1] {
            brick(s, [x - 0.015, x + 0.015], [FLOOR, FLOOR + 0.055], [z - 0.16, z + 0.16], STEEL);
        }
    }
}

/// Лестница на правом борту между дверью и аркой: где вдоль машины, вынос от оси, нижняя ступенька и шаг.
pub(crate) const LADDER: f32 = -0.36;
pub(crate) const LADDER_OUT: f32 = -0.905;
pub(crate) const STEP_LOW: f32 = 0.5;
pub(crate) const STEP_GAP: f32 = 0.27;
/// Настил на крыше: на нём стоят.
pub(crate) const ROOF: f32 = 2.24;

/// Лестница, а наверху — настил с поручнем: видно, что туда лезут и что там стоят.
fn ladder(s: &mut Shape) {
    let (y, half, top) = (LADDER_OUT, 0.16, ROOF + 0.13);
    for x in [LADDER - half, LADDER + half] {
        let line = [[x, STEP_LOW - 0.08, y], [x, 1.95, y], [x, top - 0.02, y + 0.09], [x, top, y + 0.2], [x, ROOF, y + 0.27]];
        for w in line.windows(2) {
            rod(s, w[0], w[1], 0.0145, STEEL);
        }
        for h in [STEP_LOW + 0.04, 1.12] {
            rod(s, [x, h, y], [x, h, -0.8], 0.01, STEEL);
        }
    }
    let mut h = STEP_LOW;
    while h < 2.2 {
        let z = y + 0.09 * ((h - 1.95) / 0.4).max(0.);
        rod(s, [LADDER - half, h, z], [LADDER + half, h, z], 0.0135, STEEL);
        h += STEP_GAP;
    }
    let (x, w) = ([-1.88, 0.68], 0.66);
    for i in 0..12 {
        let a = x[0] + 0.03 + i as f32 * 0.213;
        brick(s, [a, a + 0.15], [ROOF - 0.022, ROOF], [-w + 0.02, w - 0.02], if i % 2 == 0 { PLY } else { PLY_DARK });
    }
    for z in [-0.42, 0.42] {
        brick(s, [x[0] + 0.02, x[1] - 0.02], [Body::Gazelle.roof() - 0.01, ROOF - 0.022], [z - 0.02, z + 0.02], SOOT);
    }
    // поручень; у лестницы — проход
    let rail = ROOF + 0.12;
    let gap = [LADDER - half, LADDER + half];
    for (a, b) in [([x[0], w], [x[1], w]), ([x[0], -w], [gap[0], -w]), ([gap[1], -w], [x[1], -w]), ([x[0], -w], [x[0], w]), ([x[1], -w], [x[1], w])] {
        rod(s, [a[0], rail, a[1]], [b[0], rail, b[1]], 0.013, STEEL);
    }
    for z in [-w, w] {
        for px in [x[0], -1.1, gap[0], gap[1], x[1]] {
            rod(s, [px, ROOF - 0.03, z], [px, rail, z], 0.011, STEEL);
        }
    }
}

/// Кармашек на левом борту под пособие: брезент, сверху открыт.
fn pocket(s: &mut Shape) {
    let cloth = matte(0.11, 0.125, 0.07);
    let (x, h, z) = ([-1.245, -0.995], [0.925, 1.085], [0.64, 0.7]);
    brick(s, x, h, [z[0], z[0] + 0.008], cloth);
    brick(s, x, [h[0] - 0.008, h[0]], z, cloth);
    for a in [x[0], x[1] - 0.008] {
        brick(s, [a, a + 0.008], h, [z[0] + 0.008, z[1]], cloth);
    }
    // кант и две заклёпки: видно, что карман
    brick(s, [x[0] - 0.003, x[1] + 0.003], [h[1] - 0.014, h[1] + 0.002], [z[0] - 0.004, z[0] + 0.01], matte(0.4, 0.27, 0.05));
    for a in [x[0] + 0.025, x[1] - 0.025] {
        turned(s, [a, h[1] - 0.035, z[0]], [a, h[1] - 0.035, 0.], &[[0.008, 0.], [0.005, 0.004], [0., 0.004]], 8, STEEL, 0.);
    }
}

/// Центр отражения в начале координат. Стекло под ним видно с улицы и у снятого зеркала.
pub(crate) fn mirror() -> Shape {
    let mut s = new();
    let half = Body::Gazelle.mirrors()[1].1 * 0.5;
    let rim = |x: f32, d: f32| {
        let (w, h) = (half.x + d, half.y + d);
        let r = 0.014;
        [[x, h, -w + r], [x, h, w - r], [x, h - r, w], [x, -h + r, w],
         [x, -h, w - r], [x, -h, -w + r], [x, -h + r, -w], [x, h - r, -w]]
    };
    let rings = [rim(0.005, 0.003), rim(0.002, 0.012), rim(0.012, 0.016), rim(0.058, 0.013), rim(0.078, -0.005)];
    for i in 0..8 {
        let j = (i + 1) % 8;
        for (pair, ink) in rings.windows(2).zip([RUBBER, GREY, SOOT, TRIM]) {
            let q = [pair[0][i], pair[0][j], pair[1][j], pair[1][i]];
            let normal = q.map(at).into_iter().sum::<Vec3>() - Vec3::X * (0.04 * 4. * U);
            face(&mut s, q, normal, ink);
        }
        for (ring, n, ink) in [(rings[0], -Vec3::X, shiny(0.25, 0.4, 0.52)), (rings[4], Vec3::X, SOOT)] {
            let c = [ring[0][0], 0., 0.];
            face(&mut s, [c, ring[i], ring[j], c], n, ink);
        }
    }
    // Световозвращатель на тыльной стороне.
    brick(&mut s, [0.077, 0.081], [-0.043, -0.025], [-0.054, 0.054], shiny(0.94, 0.35, 0.025));
    s
}

/// Крышка бардачка: гнутая по торпеде, с ручкой.
pub(crate) fn glove() -> Shape {
    let mut s = new();
    let [a, b] = [GLOVE[0] + 0.004, GLOVE[1] - 0.004];
    let cut = |x: f32, h: f32, z: f32| cab([x, h, z]);
    let plate = |s: &mut Shape, [x, h]: [f32; 2], [y, g]: [f32; 2], c: Stuff| {
        let d = Vec2::new(g - h, x - y).normalize() * 0.012;
        let row = |x: f32, h: f32| [cut(x, h, a), cut(x, h, b), cut(x + d.x, h + d.y, b), cut(x + d.x, h + d.y, a)];
        hexa(s, row(x, h), row(y, g), c);
    };
    plate(&mut s, [0.473, 0.78], [0.468, 0.858], matte(0.15, 0.158, 0.166));
    plate(&mut s, [0.558, 0.643], [0.473, 0.78], matte(0.05, 0.053, 0.058));
    let [x, h, _] = cut(0.458, 0.835, 0.);
    brick(&mut s, [x, x + 0.012], [h, h + 0.014], [-0.56, -0.46], STEEL);
    s.turn(0, -GLOVE_LID * U, 0.);
    s
}

/// Ключ: вставлен вдоль `x`, головка к водителю.
fn key() -> Shape {
    let mut s = new();
    rod(&mut s, [0.004, 0., 0.], [-0.016, 0., 0.], 0.006, STEEL);
    turned(&mut s, [-0.034, 0., -0.0045], [-0.034, 0., 1.], &[[0., 0.], [0.02, 0.], [0.02, 0.009], [0., 0.009]], 14, RED, 0.03);
    turned(&mut s, [-0.041, 0., -0.0052], [-0.041, 0., 1.], &[[0.006, 0.], [0., 0.]], 8, PIT, 0.);
    s
}

/// Стрелка смотрит вверх, ось вдоль `x`.
fn pointer() -> Shape {
    let mut s = new();
    let c = glow(1.25, 0.32, 0.05);
    face(&mut s, [[-0.001, 0.036, 0.0007], [-0.001, 0.036, -0.0007], [-0.001, -0.008, -0.0022], [-0.001, -0.008, 0.0022]], -Vec3::X, c);
    turned(&mut s, [0., 0., 0.], [-1., 0., 0.], &[[0.0062, 0.], [0.0055, 0.004], [0., 0.0045]], 12, RUBBER, 0.);
    s
}

/// Для снимков: `CHUSHPANY_VAN=x,y,поворот,четыре двери,капот,бардачок,лючок,ключ,бак,домкрат` ставит фургон на паркинг, метры и радианы.
/// Чего не назвали, то закрыто; отрицательный угол двери — оторвана и лежит рядом.
pub(crate) fn stage(commands: &mut Commands, meshes: &mut Assets<Mesh>, sheet: Handle<crate::space::Sheet3d>, scope: impl Bundle + Clone) {
    use crate::car_entry::{LOW as DOWN, METRE, SCALE};
    let Ok(set) = std::env::var("CHUSHPANY_VAN") else { return };
    let set: Vec<f32> = set.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let get = |i: usize| set.get(i).copied().unwrap_or(0.);
    let road = Transform::from_xyz(get(0) * METRE, get(1) * METRE, 0.).with_rotation(Quat::from_rotation_z(get(2))).with_scale(Vec3::splat(SCALE));
    let body = Transform { translation: road.translation - Vec3::Z * DOWN, ..road };
    let hang = |axis: Vec3, turn: Quat| body * Transform::from_translation(axis * U).with_rotation(turn);
    let van = van();
    let mut all = vec![];
    for (i, (door, h)) in van.doors.into_iter().zip(DOORS).enumerate() {
        let a = get(3 + i);
        let tf = if a < 0. { road * Transform::from_xyz((h.hinge.x - 0.7) * U, h.hinge.y * 2.4 * U, 0.) * h.lying(&door) } else { hang(h.hinge, h.turn(a)) };
        all.extend([(door.panel, tf), (door.glass, tf)]);
    }
    all.extend([
        (van.body, body),
        (van.glass, body),
        (van.cabin, body),
        (van.hood, hang(HOOD, lift(get(7)))),
        (van.glove, hang(GLOVE_LID, lift(get(8)))),
        (van.flap, hang(FLAP, Quat::from_rotation_z(get(9)))),
        (van.key, hang(KEY, Quat::from_rotation_x(get(10)))),
        (helm(Body::Gazelle), body * Transform::from_translation(Body::Gazelle.cab() * U) * wheel_at()),
    ]);
    for (i, axis) in DIALS.into_iter().enumerate() {
        all.push((pointer(), hang(axis, needle(i, [get(11), 0.4, 0.8][i]))));
    }
    all.extend((0..4).map(|k| (zhiguli_tune::wheel(&kit()), body * wheel_on(&kit(), k, 0., 0.))));
    all.extend(props::show(get(12)).into_iter().map(|(s, p)| (s, road * Transform::from_translation(p * U))));
    let total: usize = all.iter().map(|(s, _)| s.len()).sum();
    println!("VAN {total} вершин на стенде");
    for (s, tf) in all {
        commands.spawn((Mesh2d(meshes.add(s.mesh())), MeshMaterial2d(sheet.clone()), tf, bevy::camera::visibility::NoFrustumCulling, scope.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Сколько граней протыкает луч, метры.
    fn hits(shapes: &[&Shape], from: Vec3, way: Vec3, far: f32) -> usize {
        let (from, way) = (from * U, way.normalize());
        shapes.iter().flat_map(|s| s.faces()).filter(|&[a, b, c]| {
            let (u, v) = (b - a, c - a);
            let n = u.cross(v);
            let d = n.dot(way);
            if n.length() < 1e-6 || d.abs() < 1e-6 {
                return false;
            }
            let t = n.dot(a - from) / d;
            let p = from + way * t;
            let inside = |a: Vec3, b: Vec3| (b - a).cross(p - a).dot(n) > 0.;
            t > 0. && t < far * U && inside(a, b) && inside(b, c) && inside(c, a)
        }).count()
    }

    /// Поставить дверь на место, повёрнутую на `a`.
    fn hang(mut s: Shape, h: Hung, a: f32) -> Shape {
        s.place(0, &Transform::from_translation(h.hinge * U).with_rotation(h.turn(a)));
        s
    }

    /// Две грани разного цвета в одной плоскости мерцают: ни одна не ближе. Грани рисуются с обеих сторон, поэтому и спина
    /// к спине — тоже беда. Считаем только то, что видно: снаружи, из салона, на распахнутой двери и там, где двери нет.
    #[test]
    fn van_faces_do_not_fight() {
        let v = van();
        let put = |mut s: Shape, at: Vec3| { s.turn(0, at * U, 0.); s };
        let body = [("кузов", v.body), ("салон", v.cabin), ("капот", put(v.hood, HOOD)), ("бардачок", put(v.glove, GLOVE_LID)), ("лючок", put(v.flap, FLAP))];
        let names = ["дверь водителя", "дверь пассажира", "левая створка", "правая створка"];
        let doors: Vec<(&str, Shape)> = v.doors.into_iter().zip(DOORS).zip(names).map(|((d, h), n)| (n, hang(d.panel, h, 0.))).collect();
        let bare: Vec<&(&str, Shape)> = body.iter().collect();
        let whole: Vec<&(&str, Shape)> = body.iter().chain(&doors).collect();
        let mut sets = vec![whole, bare];
        sets.extend(doors.iter().map(|d| vec![d]));
        let found: std::collections::BTreeSet<String> = std::thread::scope(|t| {
            let jobs: Vec<_> = sets.iter().map(|set| t.spawn(|| fights(set))).collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
        });
        found.iter().for_each(|f| println!("{f}"));
        assert!(found.is_empty(), "мерцает мест: {}", found.len());
    }

    fn fights(parts: &[&(&str, Shape)]) -> Vec<String> {
        let all: Vec<([Vec3; 3], [f32; 3], &str)> = parts.iter().flat_map(|(name, s)| s.faces().zip(s.tints()).map(move |(f, c)| (f.map(|p| p / U), c, *name))).collect();
        let plane = |f: &[Vec3; 3]| {
            let n = (f[1] - f[0]).cross(f[2] - f[0]).normalize_or_zero();
            let n = if [n.x, n.y, n.z].into_iter().find(|x| x.abs() > 1e-3).is_some_and(|x| x < 0.) { -n } else { n };
            (n, n.dot(f[0]))
        };
        let shapes: Vec<&Shape> = parts.iter().map(|p| &p.1).collect();
        // видно, если с какой-то стороны до точки хоть по одному лучу есть четверть метра пустоты
        let seen = |p: Vec3, n: Vec3| [n, -n].into_iter().any(|n| {
            let u = n.any_orthonormal_vector();
            [Vec3::ZERO, u, -u, n.cross(u), -n.cross(u)].into_iter().any(|t| hits(&shapes, p + n * 0.0012, n + t, 0.25) == 0)
        });
        let mut planes = std::collections::HashMap::<[i32; 4], Vec<usize>>::new();
        for (i, (f, _, _)) in all.iter().enumerate() {
            let (n, d) = plane(f);
            if n != Vec3::ZERO {
                planes.entry([(n.x * 200.).round() as i32, (n.y * 200.).round() as i32, (n.z * 200.).round() as i32, (d / 0.002).round() as i32]).or_default().push(i);
            }
        }
        let mut found = vec![];
        for (key, list) in &planes {
            // и соседний слой: граница могла пройти как раз между ними
            let near: Vec<usize> = [0, 1].iter().filter_map(|k| planes.get(&[key[0], key[1], key[2], key[3] + k])).flatten().copied().collect();
            for (&i, &j) in list.iter().flat_map(|i| near.iter().map(move |j| (i, j))).filter(|(i, j)| i < j) {
                let ((a, ca, na), (b, cb, nb)) = (&all[i], &all[j]);
                let ((n, d), (_, e)) = (plane(a), plane(b));
                if (d - e).abs() > 0.0006 || ca.iter().zip(cb).all(|(x, y)| (x - y).abs() < 0.012) {
                    continue;
                }
                let (u, w) = (n.any_orthonormal_vector(), n.cross(n.any_orthonormal_vector()));
                let flat = |f: &[Vec3; 3]| f.map(|p| Vec2::new(p.dot(u), p.dot(w)));
                let Some((area, mid)) = overlap(flat(a), flat(b)) else { continue };
                let mid = u * mid.x + w * mid.y + n * d;
                if area > 5e-5 && seen(mid, n) {
                    found.push(format!("{na} и {nb}: {:.0} см², плоскость {n:.2}, у {mid:.3}, цвета {ca:.2?} {cb:.2?}", area * 1e4));
                }
            }
        }
        found
    }

    /// Общая часть двух треугольников: площадь и середина.
    fn overlap(a: [Vec2; 3], b: [Vec2; 3]) -> Option<(f32, Vec2)> {
        let area = |p: &[Vec2]| (0..p.len()).map(|i| (p[i] - p[0]).perp_dot(p[(i + 1) % p.len()] - p[0])).sum::<f32>() * 0.5;
        let way = area(&b).signum();
        let mut poly = a.to_vec();
        for i in 0..3 {
            let (p, q) = (b[i], b[(i + 1) % 3]);
            let side = |v: Vec2| (q - p).perp_dot(v - p) * way;
            let old = std::mem::take(&mut poly);
            for k in 0..old.len() {
                let (v, w) = (old[k], old[(k + 1) % old.len()]);
                let (s, t) = (side(v), side(w));
                if s >= 0. {
                    poly.push(v);
                }
                if s * t < 0. {
                    poly.push(v.lerp(w, s / (s - t)));
                }
            }
        }
        (poly.len() > 2).then(|| (area(&poly).abs(), poly.iter().sum::<Vec2>() / poly.len() as f32))
    }

    #[test]
    fn van_rear_opening_is_open_and_doors_close_it() {
        let v = van();
        let fixed = [&v.body, &v.glass, &v.cabin];
        let [_, _, left, right] = v.doors;
        let grid: Vec<(f32, f32)> = (-6..=6).flat_map(|i| (0..8).map(move |j| (i as f32 * 0.105 + 0.013, 0.64 + j as f32 * 0.176))).collect();
        let shut = [(left, DOORS[2]), (right, DOORS[3])].map(|(d, h)| [hang(d.panel, h, 0.), hang(d.glass, h, 0.)]);
        for &(y, z) in &grid {
            let from = Vec3::new(-1.7, y, z);
            assert_eq!(hits(&fixed, from, -Vec3::X, 3.), 0, "проём занят: y {y}, z {z}");
            assert!(hits(&[&shut[0][0], &shut[0][1], &shut[1][0], &shut[1][1]], from, -Vec3::X, 3.) > 0, "щель: y {y}, z {z}");
        }
    }

    #[test]
    fn van_open_leaf_leaves_the_opening_and_clears_the_post() {
        for (d, h) in van().doors.into_iter().zip(DOORS).skip(2) {
            for a in [0.8, 1.6, 2.4, h.far] {
                let tip = h.hinge + h.turn(a) * Vec3::NEG_Y * h.hinge.y;
                assert!(tip.x < TAIL - 0.2, "створка внутри: {tip}");
                // полотно не заходит в кузов
                assert!(d.panel.faces().flatten().all(|p| (h.hinge * U + h.turn(a) * p).x < (TAIL + 0.08) * U), "{a}");
            }
        }
    }

    /// Из кузова во все стороны что-нибудь да видно: дыр в обшивке нет.
    #[test]
    fn van_cargo_has_no_holes() {
        let v = van();
        let doors: Vec<Shape> = v.doors.into_iter().zip(DOORS).flat_map(|(d, h)| [hang(d.panel, h, 0.), hang(d.glass, h, 0.)]).collect();
        let mut all = vec![&v.body, &v.glass, &v.cabin];
        all.extend(&doors);
        let n = 900;
        for from in [Vec3::new(-1.8, 0.5, 1.6), Vec3::new(-1.2, -0.3, 1.1), Vec3::new(-0.4, 0., 0.95), Vec3::new(0.3, 0., 1.5)] {
            for i in 0..n {
                let (h, a) = (1. - 2. * (i as f32 + 0.5) / n as f32, i as f32 * 2.399_963);
                let way = (Vec2::from_angle(a) * (1. - h * h).sqrt()).extend(h);
                assert!(hits(&all, from, way, 6.) > 0, "дыра: из {from} на {way}");
            }
        }
    }

    #[test]
    fn van_handles_are_on_their_doors() {
        for (d, h) in van().doors.into_iter().zip(DOORS) {
            for p in [h.outer, h.inner] {
                let near = d.panel.faces().flatten().map(|v| v.distance(p * U) / U).fold(f32::MAX, f32::min);
                assert!(near < 0.1, "до ручки {near} м");
            }
            let flat = h.lying(&d);
            let low = d.panel.faces().flatten().map(|p| flat.transform_point(p).z).fold(f32::MAX, f32::min);
            assert!(low.abs() < 0.01 && d.panel.faces().flatten().all(|p| flat.transform_point(p).z < 0.5 * U));
        }
    }

    #[test]
    fn van_is_light_enough() {
        let v = van();
        let doors: Vec<usize> = v.doors.iter().map(|d| d.panel.len() + d.glass.len()).collect();
        let parts = [("кузов", v.body.len()), ("стёкла", v.glass.len()), ("салон", v.cabin.len()), ("капот", v.hood.len()), ("бардачок", v.glove.len()), ("ключ", v.key.len()), ("стрелка", v.needle.len()), ("лючок", v.flap.len())];
        let total = parts.iter().map(|p| p.1).sum::<usize>() + doors.iter().sum::<usize>();
        println!("{parts:?}, двери {doors:?}, всего {total}");
        assert!(total < 60_000, "{total}");
    }
}
