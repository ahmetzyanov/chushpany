//! «Семь вёрст». Геометрия в метрах двора. У всех одна разметка и одна
//! рулетка, в том числе у тех, кто смотрит на игру через плечо.
use super::super::hall::{self, BAY, CLERKS, Desk, EXIT, FELT, HALF_BAY, PICKUP, SHUT, TABLE, Yard};
use super::{
    brand_view::{chip, sign},
    *,
};
use crate::zhiguli_car::{self as car, props};
use bevy::camera::visibility::NoFrustumCulling;

const WINE: Vec3 = Vec3::new(0.13, 0.012, 0.032);
const CREAM: Vec3 = Vec3::new(1., 0.87, 0.62);
const GOLD: Vec3 = Vec3::new(0.91, 0.48, 0.047);
const BRASS: Vec3 = Vec3::new(0.48, 0.24, 0.045);
const NIGHT: Vec3 = Vec3::new(0.016, 0.018, 0.03);
const WOOD: Vec3 = Vec3::new(0.12, 0.049, 0.024);
const RED: Vec3 = Vec3::new(0.65, 0.018, 0.036);
const GREEN: Vec3 = Vec3::new(0.01, 0.44, 0.23);
const NEON: Vec3 = Vec3::new(3.3, 0.07, 0.22);
const BULB: Vec3 = Vec3::new(3.8, 1.85, 0.48);
const TOP: f32 = 0.54;
const V: fn(f32, f32, f32) -> Vec3 = Vec3::new;

fn nearby(run: &Run, eye: Vec2) -> Option<(Yard, u32, bool)> {
    let end = Yard::finish(&run.road);
    if eye.distance_squared(end.origin) < 355. * 355. {
        return Some((end, run.shift.order, false));
    }
    if run.shift.order > 1 {
        let start = Yard::start(&run.road);
        if eye.distance_squared(start.origin) < 230. * 230. {
            return Some((start, run.shift.order - 1, true));
        }
    }
    None
}

/// В шейдере шесть источников. Внутри двора все шесть остаются на своих местах.
/// Возвращает поправку экспозиции, плавно нарастает на подъезде к воротам.
pub(super) fn lamps(run: &Run, origin: Vec2, eye: Vec3, near: &mut Vec<Vec4>) -> f32 {
    let at = (eye.truncate() + origin) / METRE;
    let Some((yard, _, _)) = nearby(run, at) else { return 0. };
    let z = run.road.up(yard.origin);
    for (x, y, h, power) in [(-0.9, 0., 3.3, 1.8), (6., 2.7, 2., 1.2), (15.6, 2.7, 2., 1.2), (4., 9., 2., 1.5), (10., 8.8, 2., 1.2), (16., 9., 2., 1.5)] {
        let p = yard.on(x, y).extend(z + h) * METRE - origin.extend(0.);
        near.push(p.extend(power));
    }
    smooth((34. - at.distance(yard.on(10., 4.))) / 20.)
}

/// Отдельные сетки только у того, что движется, и у моделей из машины.
#[derive(Clone, Copy)]
enum Part {
    Fixed(Transform),
    Gun(Transform),
    Arm(f32),
    Guide,
    Disc,
    Ball,
    Lights(u8),
    Head(usize),
    Tokens,
}

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Hall>();
}

#[derive(Component, Clone)]
pub(super) struct Hall {
    number: u32,
    part: Part,
}

fn at(p: Vec3) -> Transform {
    Transform::from_translation(p)
}

fn pose(part: Part, run: &Run, open: bool, t: f32) -> Transform {
    match part {
        Part::Fixed(tf) | Part::Gun(tf) => tf,
        Part::Arm(side) => {
            let rise = if open { smooth(run.t * 0.8) * 1.48 } else { 0. };
            at(V(SHUT, 3.9 * side, 1.)).with_rotation(Quat::from_rotation_x(-side * rise) * Quat::from_rotation_z(if side < 0. { PI } else { 0. }))
        }
        Part::Guide => {
            let shoulder = V(CLERKS[1].1 - 0.15, 4.65, 0.63);
            let (yaw, lift) = if run.shift.paid
                && let Some(k) = run.blocked_bay()
            {
                let target = Yard::finish(&run.road).local(run.van.world(casino::BAYS[k]));
                let angle = (target - shoulder.truncate()).to_angle() + FRAC_PI_2;
                (angle, 0.53 + 0.13 * (t * 5.).sin())
            } else {
                (-0.42, 0.)
            };
            at(shoulder).with_rotation(Quat::from_rotation_z(yaw) * Quat::from_rotation_x(-lift))
        }
        Part::Disc => at(wheel()).with_rotation(Quat::from_rotation_z(-run.table.wheel().0)),
        Part::Ball => {
            let (_, ball, radius) = run.table.wheel();
            at(wheel() + (Vec2::from_angle(FRAC_PI_2 - ball) * radius * RADIUS).extend(0.032))
        }
        Part::Lights(j) => at(Vec3::X * if (t * 6.) as u32 % 3 == j as u32 { -0.025 } else { 0.15 }),
        Part::Head(i) => {
            let face = if i == 2 { TABLE + Vec2::Y * 1.27 } else { Vec2::new(CLERKS[i].1, 4.65) };
            let phase = t * 1.9 + 2.2 * i as f32;
            let watch = i == 2 && run.table.busy();
            let nod = if watch { -0.28 } else { 0.06 * phase.sin() };
            at(face.extend(0.93 + 0.014 * phase.sin())).with_rotation(Quat::from_rotation_z(0.32 * (phase * 0.45).cos()) * Quat::from_rotation_x(-nod))
        }
        Part::Tokens => Transform::IDENTITY,
    }
}

#[derive(Default, PartialEq)]
pub(super) struct Stacks {
    chips: Vec<(usize, Vec2, u32)>,
    history: [Option<u8>; 7],
    places: [Option<usize>; 8],
}
type Display<'a> = (Entity, &'a Hall, &'a mut Transform, &'a Mesh2d);

/// Смена дороги переносит всю сцену одним преобразованием, включая товары и
/// вращающийся диск. При удалении по дороге освобождаются и сами сетки.
pub(super) fn watch(
    mut commands: Commands,
    run: Res<Run>,
    scene: Res<Scene>,
    sight: Res<Sight>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut display: Query<Display>,
    mut last: Local<Stacks>,
) {
    let eye = (sight.cam.translation.truncate() + scene.origin) / METRE;
    let Some((yard, number, open)) = nearby(&run, eye) else {
        for (e, ..) in &mut display {
            commands.entity(e).despawn();
        }
        return;
    };
    let root = at(scene.on(yard.origin.extend(0.))).with_rotation(Quat::from_rotation_z(yard.axis.to_angle())).with_scale(Vec3::splat(METRE));
    let draw = |part| root * pose(part, &run, open, time.elapsed_secs());
    let mut stacks = Stacks { chips: run.table.stacks().collect(), history: std::array::from_fn(|k| run.table.history.get(k).copied()), ..default() };
    for (i, &seat) in run.shift.seats.iter().enumerate() {
        if let Some(k) = seat
            && run.table.seated(i)
        {
            stacks.places[k as usize] = Some(i);
        }
    }
    let (mut found, mut armed) = (false, false);
    for (e, hall, mut tf, mesh) in &mut display {
        if hall.number != number {
            commands.entity(e).despawn();
            continue;
        }
        found = true;
        armed |= matches!(hall.part, Part::Gun(_));
        tf.set_if_neq(draw(hall.part));
        if matches!(hall.part, Part::Tokens) && *last != stacks {
            let _ = meshes.insert(mesh.0.id(), bets(&stacks).mesh());
        }
    }
    let spawn = |part| (Hall { number, part }, draw(part), NoFrustumCulling, DespawnOnExit(G));
    // Модели оружия подгружаются отдельно. Не задерживаем из-за них первый кадр зала.
    let display_at = |i| {
        let (p, out) = hall::shelf(i);
        at(p.extend(TOP + 0.015)).with_rotation(Quat::from_rotation_z(out.perp().to_angle()))
    };
    if !armed {
        for (i, &(_, _, item)) in casino::GOODS.iter().enumerate() {
            if let Some(Ware::Gun(gun, _)) = item
                && let Some((mesh, skin, mid)) = scene.showroom_gun(gun)
            {
                let rest = at(Vec3::Z * 0.17).with_rotation(Quat::from_rotation_z(FRAC_PI_2)).with_scale(Vec3::splat(0.87 / METRE));
                commands.spawn((spawn(Part::Gun(display_at(i as u8) * rest * at(-mid))), Mesh2d(mesh), MeshMaterial2d(skin)));
            }
        }
    }
    if found {
        *last = stacks;
        return;
    }
    let mut put = |part, shape: Shape| {
        commands.spawn((spawn(part), Mesh2d(meshes.add(shape.mesh())), MeshMaterial2d(scene.bare.clone())));
    };
    put(Part::Fixed(Transform::IDENTITY), house(number));
    put(Part::Guide, pointing());
    put(Part::Disc, rotor());
    let mut ball = blank();
    orb(&mut ball, Vec3::ZERO, Vec3::splat(0.026), CREAM * 2., mark::LAMP);
    put(Part::Ball, ball);
    for side in [-1., 1.] {
        put(Part::Arm(side), barrier());
    }
    for i in 0..3 {
        put(Part::Lights(i), bulbs(i));
        put(Part::Head(i as usize), clerk(i));
    }
    put(Part::Tokens, bets(&stacks));
    *last = stacks;

    for (i, &(_, _, item)) in casino::GOODS.iter().enumerate() {
        let rest = match item {
            Some(Ware::Gun(_, _)) => continue,
            Some(Ware::Wheel(_)) => at(Vec3::Z * van::RIM),
            Some(Ware::Mirror(_)) => at(Vec3::Z * 0.12).with_rotation(Quat::from_rotation_x(1.)),
            Some(Ware::Door(..)) => at(V(-0.22, 0., -0.14)).with_rotation(Quat::from_rotation_z(PI)).with_scale(Vec3::splat(0.44)),
            None => at(Vec3::Z * 0.13).with_rotation(Quat::from_rotation_y(-0.47)),
            _ => Transform::IDENTITY,
        };
        let tf = display_at(i as u8) * rest * Transform::from_scale(Vec3::splat(1. / car::U));
        let mesh = item.and_then(|w| scene.sample(w)).unwrap_or_else(|| meshes.add(props::wrench().mesh()));
        commands.spawn((spawn(Part::Fixed(tf)), Mesh2d(mesh), MeshMaterial2d(scene.bare.clone())));
    }
}

fn blank() -> Shape {
    Shape::new(car::CAR_LEAF)
}
fn bar(s: &mut Shape, p: Vec3, size: Vec3, color: Vec3) {
    s.bar(&at(p), size, color, mark::SOLID, 0.);
}
fn tube(s: &mut Shape, p: Vec3, size: Vec3, color: Vec3) {
    s.bar(&at(p), size, color, mark::LAMP, 0.);
}
fn orb(s: &mut Shape, p: Vec3, size: Vec3, color: Vec3, how: f32) {
    s.orb(p, size, 5, color, how, 0.);
}
fn line(s: &mut Shape, a: Vec3, b: Vec3, r: f32, color: Vec3) {
    s.rod(a, b, (r, r), 8, color, mark::SOLID, 0.);
}
fn tile(s: &mut Shape, p: Vec3, size: Vec2, color: Vec3) {
    let q = |x, y| p + (size * Vec2::new(x, y) * 0.5).extend(0.);
    s.skin([q(-1., 1.), q(1., 1.), q(1., -1.), q(-1., -1.)], [Vec2::ZERO; 4], Vec3::Z, color, mark::SOLID);
}

fn house(number: u32) -> Shape {
    let mut s = blank();
    gate(&mut s, number);
    apron(&mut s);
    building(&mut s, number);
    inside(&mut s);
    desks(&mut s);
    shop(&mut s);
    table(&mut s);
    s
}

/// Два крыла арки оставляют свободный вид на зал и площадку.
fn gate(s: &mut Shape, number: u32) {
    for side in [-1., 1.] {
        let y = side * 4.4;
        bar(s, V(0., y, 2.5), V(0.8, 0.82, 5.), WINE);
        for z in [0.16, 0.55, 3.48, 4.7] {
            bar(s, V(0., y, z), V(0.89, 0.92, 0.18), BRASS);
        }
        for dy in [-0.27, 0.27] {
            tube(s, V(-0.415, y + dy, 2.04), V(0.045, 0.055, 2.7), BULB);
        }
        for i in 0..3 {
            let n = i as f32;
            bar(s, V(0., side * (4.4 - 0.30 * n), 5.11 + 0.25 * n), V(0.76, 0.3, 1.2), WINE);
            tube(s, V(-0.39, side * (4.4 - 0.30 * n), 5.11 + 0.25 * n), V(0.07, 0.05, 1.1), NEON);
        }
    }
    bar(s, V(0., 0., 4.3), V(0.66, 9.8, 1.2), WINE);
    for z in [3.74, 4.86] {
        tube(s, V(-0.36, 0., z), V(0.08, 9.8, 0.084), NEON);
    }
    // Над воротами видна семёрка, даже когда остальное ещё тонет в дымке.
    let axis = Vec3::NEG_X;
    for i in 0..3 {
        let k = i as f32;
        for side in [-1., 1.] {
            bar(s, V(0., side * (1.85 + 0.54 * k), 5.47 - 0.22 * k), V(0.37, 0.57, 1.28 - k * 0.44), BRASS);
            tube(s, V(-0.22, side * (1.85 + 0.54 * k), 5.47 - 0.22 * k), V(0.041, 0.50, 1.12 - k * 0.44), BULB);
        }
    }
    let badge = V(-0.04, 0., 6.76);
    s.rod(badge - axis * 0.19, badge + axis * 0.19, (1.87, 1.87), 48, WINE, mark::SOLID, 0.);
    s.rod(badge + axis * 0.19, badge + axis * 0.24, (1.81, 1.81), 48, NEON, mark::LAMP, 0.);
    chip(s, badge + axis * 0.25, Vec3::NEG_Y * 3.46, Vec3::Z * 3.46, true);
    sign(s, "СЕМЬ ВЁРСТ", V(-0.365, 0., 4.29), Vec3::NEG_Y * 5.82, Vec3::Z * 0.76, CREAM * 1.5, true);
    sign(s, &format!("{number:02}"), V(-0.47, -4.4, 2.), Vec3::NEG_Y * 0.48, Vec3::Z * 0.32, BULB, true);
}

fn bulbs(set: u8) -> Shape {
    let mut s = blank();
    for i in (set as usize..42).step_by(3) {
        let a = i as f32 * TAU / 42.;
        let p = V(-0.25, a.cos() * 1.78, 6.76 + a.sin() * 1.78);
        orb(&mut s, p, Vec3::splat(0.055), CREAM * 4., mark::LAMP);
        for side in [-1., 1.] {
            orb(&mut s, V(-0.4, side * 4.4, 0.85 + i as f32 * 0.058), Vec3::splat(0.035), BULB, mark::LAMP);
        }
    }
    s
}

fn barrier() -> Shape {
    let mut s = blank();
    for i in 0..12 {
        let y = -(i as f32 + 0.5) * 0.32;
        bar(&mut s, V(0., y, 0.), V(0.085, 0.32, 0.14), if i % 2 == 0 { RED } else { CREAM });
        if i % 2 == 0 {
            tube(&mut s, V(-0.048, y, 0.), V(0.015, 0.26, 0.034), NEON);
        }
    }
    s
}

fn apron(s: &mut Shape) {
    // Площадка без осевой линии. Фактический приём прямо по золотой рамке.
    tile(s, V(10., -0.4, 0.024), Vec2::new(20., 11.), V(0.068, 0.065, 0.069));
    tile(s, BAY.extend(0.029), HALF_BAY * 2., V(0.115, 0.083, 0.083));
    for side in [-1., 1.] {
        let p = BAY + HALF_BAY * side;
        tile(s, V(BAY.x, p.y, 0.034), Vec2::new(8., 0.105), GOLD);
        for i in -3..=3 {
            tile(s, V(p.x, i as f32 * 0.68, 0.034), Vec2::new(0.1, 0.42), GOLD);
        }
        for i in 0..9 {
            tube(s, V(6. + i as f32, side * HALF_BAY.y, 0.04), V(0.22, 0.10, 0.01), BULB);
        }
        bar(s, V(SHUT, 3.9 * side, 0.59), V(0.54, 0.54, 1.18), WINE);
        tube(s, V(SHUT, 3.9 * side, 1.19), V(0.58, 0.58, 0.07), BULB);
        for x in [1.4, 2.6, 3.8, 5.] {
            let from = s.len();
            tile(s, Vec3::ZERO, Vec2::new(0.96, 0.135), GOLD);
            s.turn(from, V(x, side * 0.34, 0.034), -side * 0.82);
        }
    }
    chip(s, BAY.extend(0.037), Vec3::NEG_Y * 2.6, Vec3::X * 2.6, false);
    // Конец смены: светящееся таксофонное окно в стороне от проезда.
    let p = EXIT.extend(0.);
    bar(s, p + Vec3::Z * 0.92, V(1.1, 0.55, 1.84), NIGHT);
    tube(s, p + V(0., 0., 1.79), V(1.18, 0.6, 0.06), NEON);
    sign(s, "ПОДВАЛ", p + V(0., 0.282, 1.51), Vec3::NEG_X * 0.96, Vec3::Z * 0.21, CREAM, true);
    bar(s, p + V(0., 0.28, 0.91), V(0.86, 0.08, 0.69), WINE * 1.8);
    for side in [-1., 1.] {
        line(s, p + V(side * 0.22, 0.36, 0.91), p + V(0., 0.36, 0.73), 0.033, GOLD);
    }
    line(s, p + V(0., 0.36, 1.13), p + V(0., 0.36, 0.74), 0.033, GOLD);
}

fn building(s: &mut Shape, number: u32) {
    // Ступенчатый карниз и выступающий козырёк над открытыми кассами.
    bar(s, V(10., 9., 3.38), V(18.5, 8.45, 0.26), NIGHT);
    bar(s, V(10., 13., 1.68), V(18.05, 0.2, 3.36), WINE);
    bar(s, V(10., 4.33, 2.45), V(18.75, 1.94, 0.19), WINE);
    for z in [2.42, 3.32] {
        let y = if z < 3. { 3.35 } else { 4.76 };
        tube(s, V(10., y, z), V(18.74, 0.043, 0.06), if z < 3. { BULB } else { NEON });
    }
    bar(s, V(10., 5., 2.9), V(18., 0.24, 0.77), WINE);
    sign(s, "КАЗИНО", V(10., 4.855, 2.89), Vec3::X * 2.9, Vec3::Z * 0.55, BULB, true);
    for side in [-1., 1.] {
        let x = 10. + 9. * side;
        bar(s, V(x, 9., 1.68), V(0.2, 8., 3.36), WINE);
        tube(s, V(x + side * 0.14, 9., 3.31), V(0.37, 8.36, 0.095), NEON);
        let face = V(x + side * 0.113, 9., 2.13);
        let right = Vec3::Y * side;
        sign(s, "СЕМЬ ВЁРСТ", face, right * 5.9, Vec3::Z * 0.73, BULB, true);
        sign(s, &format!("КАЗИНО {number:02}"), face - Vec3::Z * 0.81, right * 3.5, Vec3::Z * 0.45, CREAM, true);
        let mid = 10. + 5.25 * side;
        bar(s, V(mid, 5., 0.26), V(7.5, 0.2, 0.52), WOOD);
        bar(s, V(mid, 5., 2.16), V(7.5, 0.2, 0.56), WINE);
        bar(s, V(mid, 5., 0.54), V(7.5, 0.28, 0.08), BRASS);
        // Горящее витражное окно с золочёными переплётами, изнутри видны двор и фургон.
        for k in 0..=6 {
            let p = V(10. + side * (1.5 + k as f32 * 1.25), 5., 1.22);
            bar(s, p, V(0.09, 0.21, 1.43), BRASS);
            if k < 6 {
                let q = p + Vec3::X * (side * 0.625);
                tube(s, q + Vec3::Z * 0.51, V(1.15, 0.1, 0.11), CREAM * 0.88);
                for sign in [-1., 1.] {
                    line(s, q + V(0., 0., 0.3), q + V(0.58 * sign, 0., 0.5), 0.019, GOLD);
                }
            }
        }
        for k in 0..4 {
            let p = V(10. + side * (1.6 + k as f32 * 0.17), 4.89, 1.17);
            tube(s, p, V(0.05, 0.09, 2.32), if k == 0 { BULB } else { NEON });
        }
        for k in 0..16 {
            let p = V(10. + side * (0.28 + k as f32 * 0.57), 3.56, 2.34);
            s.rod(p, p - Vec3::Z * 0.036, (0.064, 0.064), 8, BULB, mark::LAMP, 0.);
        }
    }
    // Шатёр на крыше и две большие фишки на портике.
    for (i, w) in [8., 6.7, 5.5].into_iter().enumerate() {
        let p = V(10., 5.8, 3.64 + i as f32 * 0.3);
        bar(s, p, V(w, 1.5, 0.3), WINE);
        tube(s, p - Vec3::Y * 0.76, V(w, 0.04, 0.05), BULB);
    }
    for x in [4.7, 15.3] {
        chip(s, V(x, 4.84, 2.88), Vec3::X * 0.65, Vec3::Z * 0.65, true);
    }
    let p = V(10., 5., 4.48);
    s.rod(p, p - Vec3::Y * 0.16, (1.27, 1.27), 36, WINE, mark::SOLID, 0.);
    chip(s, p - Vec3::Y * 0.17, Vec3::X * 2.45, Vec3::Z * 2.45, true);
}

fn inside(s: &mut Shape) {
    // Мрамор и вишнёвая дорожка от порога к столу.
    for i in 0..24 {
        for j in 0..11 {
            let base = if (i + j) % 2 == 0 { NIGHT * 1.4 } else { V(0.27, 0.225, 0.196) };
            let p = V(1.375 + i as f32 * 0.75, 5.36 + j as f32 * 0.727, 0.032);
            tile(s, p, Vec2::new(0.75, 0.728), base * (0.86 + 0.23 * road::dice(i, j)));
        }
    }
    for (p, size) in [(Vec2::new(10., 5.38), Vec2::new(2.42, 5.86)), (TABLE, Vec2::new(7., 4.55))] {
        for (n, color) in [WINE, BRASS, WINE * 1.5].into_iter().enumerate() {
            tile(s, p.extend(0.04 + 0.002 * n as f32), size - n as f32 * 0.095, color);
        }
    }
    for side in [-1., 1.] {
        for k in 0..10 {
            let p = V(6.95 + k as f32 * 0.677, TABLE.y + side * 1.93, 0.046);
            let from = s.len();
            tile(s, Vec3::ZERO, Vec2::splat(0.105), GOLD);
            s.turn(from, p, PI / 4.);
        }
    }
    for x in [4., 10., 16.] {
        let at = V(x, 8.8, 3.28);
        for (r, h) in [(0.76, 0.55), (0.52, 0.75), (0.31, 0.93)] {
            let p = at - Vec3::Z * h;
            s.rod(p, p + Vec3::Z * 0.045, (r, r), 24, BRASS, mark::GLOSS, 0.);
            for j in 0..12 {
                let q = p + (Vec2::from_angle(j as f32 * TAU / 12.) * r).extend(0.);
                line(s, q, q + Vec3::Z * h, 0.012, BRASS);
                orb(s, q, V(0.055, 0.055, 0.127), CREAM * 1.7, mark::LAMP);
            }
        }
    }
    // За креслом крупье — табло последних семи розыгрышей и расходящиеся лучи.
    let p = V(10.37, 12.8, 1.81);
    bar(s, p, V(3.53, 0.15, 0.62), NIGHT);
    for side in [-1., 1.] {
        tube(s, p + Vec3::Z * (side * 0.3), V(3.58, 0.16, 0.024), BULB);
        for k in 1..6 {
            let a = k as f32 * 0.257;
            let ray = V(side * a.sin(), 0., a.cos());
            let q = p + V(0., 0., 0.36);
            line(s, q + ray * 0.33, q + ray * (1. + 0.12 * (k % 2) as f32), 0.023, BRASS);
        }
    }
    chip(s, p + V(0., -0.045, 0.73), Vec3::X * 0.73, Vec3::Z * 0.73, true);
    sign(s, "СЕМЬ ВЁРСТ", p - Vec3::Z * 0.57, Vec3::X * 2.48, Vec3::Z * 0.264, GOLD, true);
}

fn counter(s: &mut Shape, p: Vec2, size: Vec2) {
    bar(s, p.extend(0.27), (size - 0.06).extend(0.5), WOOD);
    bar(s, p.extend(0.11), (size - 0.03).extend(0.04), BRASS);
    bar(s, p.extend(0.48), size.extend(0.041), GOLD);
    bar(s, p.extend(0.52), (size + 0.03).extend(0.04), NIGHT);
}

fn desks(s: &mut Shape) {
    for (desk, x) in CLERKS {
        let money = desk == Desk::Receive;
        let title = if money { "КАССА" } else { "РЕЙС" };
        counter(s, Vec2::new(x, 4.42), Vec2::new(2.4, 1.));
        let p = V(x, 4.12, 1.66);
        bar(s, p, V(2.36, 0.17, 0.5), WINE);
        sign(s, title, p - Vec3::Y * 0.096, Vec3::X * 1.53, Vec3::Z * 0.32, BULB, true);
        for side in [-1., 1.] {
            line(s, p + V(side * 1.08, 0., -0.89), p + V(side * 1.08, 0., 0.73), 0.045, BRASS);
        }
        // Накладная, печать и вмонтированный в стойку звонок.
        let at = V(x, 4.13, TOP);
        bar(s, at + Vec3::Z * 0.016, V(0.45, 0.36, 0.028), CREAM);
        chip(s, at + V(-0.14, 0.082, 0.032), Vec3::X * 0.13, Vec3::Y * 0.13, false);
        for i in 0..3 {
            let y = -0.14 + 0.047 * i as f32;
            tile(s, at + V(0., y, 0.033), Vec2::new(0.37, 0.011), WINE);
        }
        let stamp = at + V(0.37, 0., 0.);
        bar(s, stamp + Vec3::Z * 0.02, V(0.13, 0.07, 0.04), WINE);
        line(s, stamp + Vec3::Z * 0.03, stamp + Vec3::Z * 0.12, 0.018, WOOD);
        orb(s, stamp + Vec3::Z * 0.13, V(0.042, 0.042, 0.026), WOOD, mark::GLOSS);
        let bell = at - Vec3::X * 0.62;
        line(s, bell, bell + Vec3::Z * 0.032, 0.10, NIGHT);
        orb(s, bell + Vec3::Z * 0.04, V(0.086, 0.086, 0.069), GOLD, mark::GLOSS);
        line(s, bell + Vec3::Z * 0.11, bell + Vec3::Z * 0.14, 0.021, BRASS);
        if money {
            for k in 0..4 {
                let at = at + V(0.62 + 0.11 * k as f32, 0.1, 0.);
                pile(s, at, GOLD, 4 + k % 3);
            }
        } else {
            let p = at + V(0.75, 0.07, 0.);
            bar(s, p + V(0., 0., 0.086), V(0.29, 0.24, 0.17), WOOD * 1.6);
            for i in [-1., 1.] {
                bar(s, p + V(i * 0.082, 0., 0.09), V(0.035, 0.244, 0.175), BRASS);
            }
            chip(s, p + V(0., -0.124, 0.09), Vec3::X * 0.1, Vec3::Z * 0.1, true);
        }
        suit(s, Vec2::new(x, 4.65), false, !money);
    }
}

/// Смена конторы: кладовщик, диспетчер и крупье. Головы на шарнирах.
fn suit(s: &mut Shape, p: Vec2, dealer: bool, guide: bool) {
    let jacket = if dealer { NIGHT } else { WINE };
    let c = p.extend(0.54);
    orb(s, c, V(0.197, 0.16, 0.27), jacket, mark::SOLID);
    orb(s, c + V(0., -0.08, 0.04), V(0.11, 0.11, 0.17), CREAM, mark::SOLID);
    for side in [-1., 1.] {
        if !(guide && side < 0.) {
            let a = c + V(side * 0.15, 0., 0.09);
            let b = c + V(side * 0.27, -0.24, 0.069);
            let paw = c + V(side * 0.31, -0.38, 0.063);
            line(s, a, b, 0.076, jacket);
            line(s, b, paw, 0.069, CREAM);
            orb(s, paw, V(0.078, 0.084, 0.054), V(0.3, 0.235, 0.173), mark::SOLID);
        }
        orb(s, c + V(side * 0.045, -0.168, 0.17), V(0.054, 0.026, 0.037), if dealer { RED } else { GOLD }, mark::SOLID);
        let leg = p + Vec2::X * 0.086 * side;
        line(s, leg.extend(0.07), leg.extend(0.45), 0.084, NIGHT);
        orb(s, leg.extend(0.08), V(0.088, 0.135, 0.07), WOOD, mark::SOLID);
    }
}

fn pointing() -> Shape {
    let mut s = blank();
    let elbow = V(-0.04, -0.243, -0.021);
    let wrist = V(0., -0.42, -0.016);
    let coat = V(0.3, 0.235, 0.173);
    line(&mut s, Vec3::ZERO, elbow, 0.076, WINE);
    line(&mut s, elbow, wrist, 0.069, CREAM);
    orb(&mut s, wrist, V(0.078, 0.084, 0.054), coat, mark::SOLID);
    line(&mut s, wrist, wrist + V(0., -0.15, 0.014), 0.025, coat);
    s
}

fn clerk(i: u8) -> Shape {
    let mut s = blank();
    let coat = [V(0.48, 0.34, 0.17), V(0.73, 0.16, 0.042), V(0.32, 0.3, 0.36)][i as usize];
    orb(&mut s, Vec3::ZERO, V(0.207, 0.175, 0.166), coat, mark::SOLID);
    for side in [-1., 1.] {
        let p = V(0.151 * side, 0., 0.12);
        if i == 0 {
            orb(&mut s, p, V(0.068, 0.045, 0.074), coat, mark::SOLID);
            orb(&mut s, p - Vec3::Y * 0.02, V(0.05, 0.036, 0.05), RED * 0.6, mark::SOLID);
        } else {
            s.rod(p - Vec3::Z * 0.076, p + V(0.037 * side, 0., 0.105), (0.075, 0.013), 7, coat, mark::SOLID, 0.);
        }
        let eye = V(0.084 * side, -0.147, 0.02);
        if i == 2 {
            orb(&mut s, eye, V(0.113, 0.042, 0.082), NIGHT, mark::SOLID);
        }
        orb(&mut s, eye - Vec3::Y * 0.03, V(0.041, 0.026, 0.051), CREAM, mark::SOLID);
        orb(&mut s, eye - Vec3::Y * 0.049, V(0.022, 0.019, 0.034), NIGHT, mark::SOLID);
        orb(&mut s, eye + V(-0.009, -0.063, 0.019), Vec3::splat(0.009), CREAM, mark::LAMP);
        orb(&mut s, V(0.049 * side, -0.149, -0.057), V(0.081, 0.074, 0.06), CREAM * 0.86, mark::SOLID);
    }
    orb(&mut s, V(0., -0.215, -0.032), V(0.042, 0.034, 0.029), if i == 0 { RED } else { NIGHT }, mark::GLOSS);
    line(&mut s, Vec3::Z * 0.155, Vec3::Z * 0.175, 0.164, NIGHT);
    line(&mut s, Vec3::Z * 0.163, Vec3::Z * if i == 2 { 0.31 } else { 0.218 }, 0.114, if i == 2 { NIGHT } else { WINE });
    line(&mut s, Vec3::Z * 0.18, Vec3::Z * 0.20, 0.118, GOLD);
    s
}

fn shop(s: &mut Shape) {
    for side in [-1., 1.] {
        counter(s, Vec2::new(10. + side * 8.4, 9.), Vec2::new(1., 6.5));
    }
    counter(s, Vec2::new(7.225, 12.35), Vec2::new(5.4, 1.1));
    counter(s, Vec2::new(PICKUP.x, 12.35), Vec2::new(2.4, 1.1));
    for (name, p, right, w) in [
        ("МЕД", V(1.13, 6.4, 1.9), Vec3::Y, 0.94),
        ("СКЛАД", V(1.13, 9.65, 1.9), Vec3::Y, 2.2),
        ("ОРУЖИЕ", V(7.1, 12.87, 1.9), Vec3::X, 2.2),
        ("РЕМОНТ", V(18.87, 9., 1.9), Vec3::NEG_Y, 2.2),
        ("ВЫДАЧА", V(PICKUP.x, 12.87, 1.9), Vec3::X, 2.2),
    ] {
        sign(s, name, p, right * w, Vec3::Z * 0.38, CREAM * 1.25, true);
        for side in [-1., 1.] {
            let c = p + Vec3::Z * (side * 0.29);
            line(s, c - right * (w * 0.5), c + right * (w * 0.5), 0.019, BRASS);
        }
    }
    // Ящик на выдаче.
    let box_at = PICKUP.extend(TOP);
    bar(s, box_at + Vec3::Z * 0.145, V(0.6, 0.45, 0.29), WOOD * 1.9);
    for side in [-1., 1.] {
        bar(s, box_at + Vec3::Z * 0.145 + Vec3::X * 0.18 * side, V(0.046, 0.46, 0.3), BRASS);
    }
    chip(s, box_at + V(0., -0.231, 0.145), Vec3::X * 0.21, Vec3::Z * 0.21, true);
    for (k, &(_, price, _)) in casino::GOODS.iter().enumerate() {
        let (p, out) = hall::shelf(k as u8);
        let from = s.len();
        let tag = V(0., -0.46, 0.33);
        bar(s, tag, V(0.48, 0.054, 0.21), WINE);
        let txt = format!("{price}");
        sign(s, &txt, tag + V(-0.05, -0.029, 0.), Vec3::X * (0.103 * txt.len() as f32), Vec3::Z * 0.127, CREAM, true);
        chip(s, tag + V(0.138, -0.029, 0.), Vec3::X * 0.12, Vec3::Z * 0.12, true);
        tile(s, Vec3::Z * (TOP + 0.002), Vec2::new(0.89, 0.67), WINE);
        let light = if k == 0 { GREEN * 1.8 } else { BULB };
        // Секции с задней стенкой и тёплой подсветкой не сливаются с соседними товарами.
        bar(s, V(0., 0.434, 0.93), V(1.01, 0.023, 0.80), if (5..=8).contains(&k) { NIGHT } else { WOOD });
        for side in [-1., 1.] {
            line(s, V(side * 0.50, 0.415, TOP), V(side * 0.50, 0.415, 1.315), 0.015, BRASS);
        }
        bar(s, V(0., 0.386, 1.32), V(1.02, 0.12, 0.054), BRASS);
        tube(s, V(0., 0.34, 1.28), V(0.88, 0.054, 0.045), light);
        if k == 0 {
            tube(s, V(0., 0.42, 1.065), V(0.095, 0.048, 0.31), light);
            tube(s, V(0., 0.42, 1.065), V(0.31, 0.048, 0.095), light);
        }
        s.turn(from, p.extend(0.), out.perp().to_angle());
    }
}

const RADIUS: f32 = 0.56;
const CLOTH: f32 = 0.548;
/// Из тех же точек сукна, по которым принимается ставка, в метры.
fn felt(p: Vec2) -> Vec2 {
    TABLE + (p / roulette::SIZE - 0.5) * Vec2::new(3.28, -1.80)
}
fn wheel() -> Vec3 {
    felt(Vec2::new(340., 408.)).extend(CLOTH + 0.028)
}
fn tint(n: u8) -> Vec3 {
    if n == 0 || n == 37 {
        GREEN
    } else if roulette::red(n) {
        RED
    } else {
        NIGHT
    }
}
fn number(n: u8) -> String {
    if n == 37 { "00".into() } else { n.to_string() }
}

fn table(s: &mut Shape) {
    let center = TABLE.extend(0.);
    counter(s, TABLE, FELT - 0.14);
    // Сукно утоплено под кожаный кант, просветов при виде сбоку нет.
    bar(s, center + Vec3::Z * (CLOTH - 0.016), FELT.extend(0.03), WINE * 1.4);
    for side in [-1., 1.] {
        for (p, size) in [(V(side * 1.76, 0., CLOTH), V(0.08, 2., 0.078)), (V(0., side * 0.96, CLOTH), V(3.51, 0.08, 0.078))] {
            bar(s, center + p, size, NIGHT * 1.8);
            tile(s, center + p + Vec3::Z * 0.041, size.truncate() * Vec2::new(if p.y == 0. { 0.2 } else { 1. }, if p.y == 0. { 1. } else { 0.2 }), BRASS);
        }
    }
    use roulette::Field::*;
    for (field, rect) in roulette::tiles() {
        let p = felt(rect.center()).extend(CLOTH);
        let size = (felt(rect.max) - felt(rect.min)).abs();
        let (color, label) = match field {
            Number(n) => (tint(n), number(n)),
            Red => (RED, String::new()),
            Black => (NIGHT, String::new()),
            Column(_) => (WINE, "2:1".into()),
            Dozen(k) => (WINE, format!("{}-{}", k * 12 + 1, k * 12 + 12)),
            Low => (WINE, "1-18".into()),
            High => (WINE, "19-36".into()),
            Even => (WINE, "ЧЁТ".into()),
            Odd => (WINE, "НЕЧЁТ".into()),
        };
        tile(s, p + Vec3::Z * 0.001, size, CREAM);
        tile(s, p + Vec3::Z * 0.003, size - 0.008, color);
        if !label.is_empty() {
            let width = (size.x - 0.02).min(0.041 * label.chars().count() as f32);
            sign(s, &label, p + Vec3::Z * 0.005, Vec3::X * width, Vec3::Y * 0.061, CREAM, false);
        }
    }
    for i in 0..8 {
        let p = hall::edge(i).extend(CLOTH + 0.04);
        line(s, p, p + Vec3::Z * 0.006, 0.045, GOLD);
        sign(s, &(i + 1).to_string(), p + Vec3::Z * 0.008, Vec3::X * 0.034, Vec3::Y * 0.049, NIGHT, false);
    }
    chip(s, center + V(0.1, -0.58, CLOTH + 0.004), Vec3::X * 0.39, Vec3::Y * 0.39, false);
    sign(s, "СЕМЬ ВЁРСТ", center + V(0.99, -0.57, CLOTH + 0.005), Vec3::X * 1.04, Vec3::Y * 0.12, GOLD, false);
    // Лоток банка и крупье.
    bar(s, center + V(0.85, 0.71, CLOTH + 0.016), V(1.16, 0.21, 0.032), WOOD);
    for i in 0..10 {
        pile(s, center + V(0.37 + i as f32 * 0.106, 0.71, CLOTH + 0.035), [RED, CREAM, GREEN, NIGHT, GOLD][i % 5], 3 + i % 4);
    }
    suit(s, TABLE + Vec2::Y * 1.27, true, false);
}

fn rotor() -> Shape {
    let mut s = blank();
    let r = RADIUS;
    s.lathe(
        &Transform::IDENTITY,
        &[Vec2::new(0., -0.023), Vec2::new(r, -0.024), Vec2::new(r, 0.044), Vec2::new(r - 0.036, 0.044), Vec2::new(r - 0.065, 0.), Vec2::ZERO],
        64,
        WOOD,
        mark::GLOSS,
        0.,
    );
    for (j, n) in roulette::SECTORS.into_iter().enumerate() {
        let a = FRAC_PI_2 - j as f32 * roulette::ARC;
        let cut = |k: f32, sign: f32| (Vec2::from_angle(a + sign * roulette::ARC * 0.48) * (r * k)).extend(0.004);
        s.skin([cut(0.55, 1.), cut(0.80, 1.), cut(0.80, -1.), cut(0.55, -1.)], [Vec2::ZERO; 4], Vec3::Z, tint(n), mark::SOLID);
        let up = Vec2::from_angle(a).extend(0.);
        sign(&mut s, &number(n), up * (r * 0.73) + Vec3::Z * 0.006, up.cross(Vec3::Z) * 0.044, up * 0.029, CREAM, false);
        line(&mut s, cut(0.53, 1.), cut(0.65, 1.), 0.003, BRASS);
    }
    s.rod(Vec3::ZERO, Vec3::Z * 0.072, (0.30, 0.06), 32, BRASS, mark::GLOSS, 0.);
    line(&mut s, Vec3::Z * 0.05, Vec3::Z * 0.18, 0.024, GOLD);
    for k in 0..4 {
        let tip = (Vec2::from_angle(k as f32 * FRAC_PI_2) * 0.146).extend(0.131);
        line(&mut s, Vec3::Z * 0.131, tip, 0.012, GOLD);
        orb(&mut s, tip, Vec3::splat(0.021), GOLD, mark::GLOSS);
    }
    s
}

fn pile(s: &mut Shape, p: Vec3, c: Vec3, count: usize) {
    let cap = p + Vec3::Z * (count as f32 * 0.013);
    s.rod(p, cap, (0.036, 0.036), 12, c, mark::SOLID, 0.);
    s.rod(cap, cap + Vec3::Z * 0.002, (0.024, 0.024), 12, CREAM, mark::SOLID, 0.);
    for k in 0..4 {
        let at = p + (Vec2::from_angle(k as f32 * FRAC_PI_2) * 0.029).extend(0.);
        bar(s, at + Vec3::Z * ((cap.z - p.z) * 0.5), V(0.016, 0.016, cap.z - p.z + 0.002), CREAM);
    }
}

fn bets(state: &Stacks) -> Shape {
    let mut s = blank();
    for (i, &result) in state.history.iter().enumerate() {
        let p = V(10.37 + (i as f32 - 3.) * 0.49, 12.72, 1.81);
        bar(&mut s, p, V(0.46, 0.035, 0.49), result.map_or(NIGHT, tint));
        let text = result.map_or_else(|| "-".into(), number);
        sign(&mut s, &text, p - Vec3::Y * 0.02, Vec3::X * (0.153 * text.len() as f32), Vec3::Z * 0.209, if i == 0 { BULB } else { CREAM }, true);
    }
    let result = state.history[0];
    let p = TABLE + Vec2::new(1.34, 0.7);
    let at = p.extend(CLOTH + 0.16);
    bar(&mut s, at, V(0.31, 0.12, 0.32), result.map_or(NIGHT, tint));
    sign(&mut s, &result.map_or_else(|| "-".into(), number), at - Vec3::Y * 0.063, Vec3::X * 0.22, Vec3::Z * 0.153, CREAM, true);
    let rim = |i| crate::palette::player_color(i).to_linear().to_vec4().truncate();
    for (k, who) in state.places.iter().enumerate() {
        let Some(i) = *who else { continue };
        let p = hall::edge(k as u8);
        let right = hall::inward(k as u8).perp();
        for side in [-1., 1.] {
            let q = (p + right * side * 0.118).extend(CLOTH + 0.043);
            let size = (Vec2::splat(0.041) + right.abs() * 0.075).extend(0.008);
            tube(&mut s, q, size, rim(i) * 1.8);
        }
    }
    for &(i, uv, amount) in &state.chips {
        let at = felt(roulette::Table::location(uv));
        let offset = Vec2::from_angle(i as f32 * TAU / 8.) * 0.027;
        pile(&mut s, (at + offset).extend(CLOTH + 0.007), rim(i), amount.clamp(1, 10) as usize);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_chips_and_clicks_share_the_same_grid() {
        for (k, (_, rect)) in roulette::tiles().enumerate() {
            let q = rect.center() / roulette::SIZE * 2. - 1.;
            assert_eq!(roulette::hit(q), Some(k));
            let p = felt(rect.center()) - TABLE;
            assert!(p.abs().cmplt(FELT * 0.5).all());
            assert!(felt(rect.center()).distance(wheel().truncate()) > RADIUS);
        }
    }

    #[test]
    fn hall_mesh_is_finite_and_bounded() {
        for s in [house(7), rotor(), bets(&Stacks { history: [Some(37); 7], ..default() })] {
            assert!(!s.is_empty() && s.len() < 140_000, "{}", s.len());
            assert!(s.faces().flatten().all(|p| p.is_finite() && p.abs().max_element() < 22.));
        }
    }
}
