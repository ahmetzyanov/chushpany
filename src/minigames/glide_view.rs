//! Ночная гонка между панельками. Город неподвижен, на лету меняются только
//! ближайшие обручи, растяжки крыльев и следы за ними.
use super::*;
use crate::{
    art::CHARACTERS,
    clay,
    minigames::{
        balkon::view::{Cast, Leaves, Stage, Troupe, eyes, house, leaf},
        yard::{self, INK, Painted, Scene, Yard},
    },
    space::{Lay, Light, Shape, Sheet3d, mark},
};
use std::f32::consts::{FRAC_PI_2, TAU};

const GOLD: Vec3 = Vec3::new(1., 0.45, 0.025);
const MINT: Vec3 = Vec3::new(0.04, 0.88, 0.78);
const RED: Vec3 = Vec3::new(1., 0.065, 0.06);
const CREAM: Vec3 = Vec3::new(1., 0.89, 0.64);

#[derive(Clone, Copy)]
pub(crate) struct Flight {
    pub bank: f32,
    slope: f32,
    yaw: f32,
    rush: f32,
}

impl Flight {
    pub fn beat(self, who: &str, t: f32, i: usize) -> f32 {
        let freq = match who {
            "mol" => 5.4,
            "mysh" => 3.4,
            "chayka" => 1.25,
            _ => 1.8,
        };
        let effort = (0.27 + self.slope * 0.52).clamp(0.065, 0.46);
        (t * TAU * freq + i as f32 * 1.9).sin() * effort
    }

    pub fn body(self, at: Vec3) -> Transform {
        let turn = Quat::from_euler(EulerRot::ZXY, self.yaw, self.slope, self.bank);
        Transform::from_translation(at).with_rotation(turn * Quat::from_rotation_x(-1.18))
    }

    // Корни крыльев остаются за нижней границей экрана даже в вираже.
    pub fn tips(self, cam: &Transform, who: &str) -> Transform {
        let low = match who {
            "mysh" => 11.7,
            "mol" => 8.7,
            _ => 7.6,
        };
        *cam * Transform::from_xyz(0., -low, -5.).with_rotation(Quat::from_rotation_z(-self.bank * 0.28) * Quat::from_rotation_x(-FRAC_PI_2 - 1.18))
    }

    pub fn camera(self, at: Vec3, first: bool, fov: f32) -> (Vec3, Vec3, f32) {
        let forward = Vec3::new(-self.yaw * 0.44, 1., -DROP / GAP + (self.slope + DROP / GAP) * 0.48).normalize();
        if first {
            let eye = at + Vec3::Z * 2.;
            (eye, eye + forward * 100., fov.max(1.15) + self.rush)
        } else {
            let eye = at - forward * 61. + Vec3::Z * 14.;
            (eye, eye + forward * 100., 1.02 + self.rush)
        }
    }
}

impl Stage for Race {
    const GAME: Game = G;
    fn light(&self) -> Light {
        Light::new([], Vec2::new(310., 1690.))
    }
    fn armed(&self, _: usize) -> bool {
        false
    }
    fn aim(&self, _: usize) -> Option<Vec3> {
        None
    }
    fn vel(&self, i: usize) -> Vec2 {
        self.pilots[i].vel.truncate()
    }
    fn face(&self, i: usize) -> Vec2 {
        self.vel(i)
    }
    fn flight(&self, i: usize) -> Option<Flight> {
        let v = self.pilots[i].vel;
        Some(Flight { bank: v.x / CROSS * 0.68, slope: v.z.atan2(v.truncate().length()), yaw: -v.x.atan2(v.y), rush: ((v.y - CRUISE) * 0.0012).clamp(0., 0.11) })
    }
    fn tint(&self, _: usize) -> LinearRgba {
        LinearRgba::WHITE
    }
}

impl Scene for Race {
    fn over(&self) -> bool {
        self.sent
    }
    fn out(&self, i: usize) -> bool {
        self.pilots[i].finish.is_some()
    }
    fn afloat(&self, _: usize) -> bool {
        true
    }
    fn shot(&self, _: Vec2) -> (Vec3, Vec3) {
        let end = self.gates.last().unwrap().at;
        (end + Vec3::new(110., 305., 94.), end)
    }
}

#[derive(Component, Clone)]
pub(super) struct Block(f32);

#[derive(Component, Clone)]
pub(super) struct Sky;

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Sky>();
    r.comp::<Block>();
}

/// Начать грузить квартал и первые модели, пока идёт голосование за вид.
pub(super) fn preload(
    state: Res<MatchState>,
    roster: Res<Roster>,
    mut commands: Commands,
    mut ld: ResMut<crate::art::ArtLoader>,
    leaves: Option<Res<Leaves>>,
    cast: Option<Res<Cast>>,
) {
    if state.current() != G {
        return;
    }
    if leaves.is_none() {
        commands.insert_resource(Leaves::load(&mut ld));
        ld.hurry("balkon.webp");
    }
    if cast.is_none() {
        let mut cast = Cast::default();
        for p in roster.players.iter().take(4) {
            cast.want(crate::art::CHARACTERS[p.character].key, &mut ld);
        }
        commands.insert_resource(cast);
    }
}

fn skyline(y: &mut Yard, light: Light) {
    let mut sky = Shape::new(Vec2::ONE);
    sky.sky();
    sky.deep_sky();
    let mesh = y.meshes.add(sky.mesh());
    let sheet = y.sheets.add(Sheet3d { light, lay: Lay::Solid, ..Sheet3d::new(y.art.soft_shadow.clone()) });
    y.commands.spawn((Sky, Mesh2d(mesh), MeshMaterial2d(sheet), bevy::camera::visibility::NoFrustumCulling, DespawnOnExit(G)));
}

/// Проспект под трассой. Уклон повторяет общий спуск между кварталами.
fn avenue(s: &mut Shape, end: Vec3) {
    let p = |x, y, z| Vec3::new(x, y, -395. + y * end.z / end.y + z);
    let mut strip = |x: f32, y: f32, width: f32, len: f32, z: f32, c| {
        let a = x - width * 0.5;
        let b = x + width * 0.5;
        face(s, [p(a, y, z), p(b, y, z), p(b, y + len, z), p(a, y + len, z)], c);
    };
    let len = end.y + 4000.;
    strip(0., -2000., 5000., len, 0., Vec3::new(0.012, 0.023, 0.034));
    strip(0., -2000., 280., len, 1., INK);
    for side in [-1., 1.] {
        strip(side * 8., -2000., 3., len, 2., GOLD * 0.6);
        strip(side * 138., -2000., 3., len, 2., CREAM * 0.3);
        for k in 0..((end.y + 2400.) / 45.).ceil() as usize {
            let y = k as f32 * 45. - 1400.;
            strip(side * 72., y, 2., 23., 2., CREAM * 0.4);
            let x = side * if k % 3 == 0 { 44. } else { 105. };
            let y = y + 4. * (k % 5) as f32;
            let lights = if side > 0. { RED } else { CREAM };
            for dx in [-6., 6.] {
                strip(x + dx, y, 3., 15., 3., lights);
            }
            strip(side * 180., y, 10., 5., 1., GOLD);
        }
    }
}

pub(super) fn setup(mut y: Yard, race: Res<Race>) {
    let leaves = y.enter();
    let light = race.light();
    skyline(&mut y, light);
    let mut street = Shape::new(Vec2::ONE);
    let end = race.gates.last().unwrap().at;
    avenue(&mut street, end);
    let sheet = y.sheets.add(Sheet3d { light, lay: Lay::Solid, ..Sheet3d::new(leaves.0.clone()) });
    // Кварталы собраны один раз. Дальше тумана и за спиной камера их не рисует.
    for (k, gate) in race.gates.iter().enumerate() {
        let mut city = Shape::new(leaf::LEAF);
        let at = gate.at;
        let mut panel = |base: Vec3, size, yaw, floors, shade| {
            let from = city.len();
            house(&mut city, base.truncate(), size, yaw, floors, shade);
            city.turn(from, Vec3::Z * base.z, 0.);
        };
        let tower = gate.tower;
        panel(tower.base, (Tower::PANELS, Tower::DEPTH), 0., tower.floors, 1.18);
        let roof = tower.roof();
        let side = (at.x - tower.base.x).signum();
        let mast = roof + Vec3::X * (side * 65.);
        rod(&mut street, mast, mast + Vec3::Z * 62., 1.5, INK);
        for h in [37., 48., 55.] {
            let c = mast + Vec3::Z * h;
            rod(&mut street, c - Vec3::X * 14., c + Vec3::X * 14., 1., INK);
        }
        street.orb(mast + Vec3::Z * 63., Vec3::splat(3.4), 6, RED, mark::CAST, 0.);
        // Сдвоенные световые стрелки на фасаде указывают, с какой стороны его обходить.
        for dx in [43., 73.] {
            let tip = Vec3::new(tower.base.x + side * dx, at.y - Tower::DEPTH / 2. - 3., at.z);
            for z in [-1., 1.] {
                rod(&mut street, tip, tip + Vec3::new(-side * 19., 0., 23. * z), 4.2, GOLD);
            }
        }
        for s in [-1., 1.] {
            let seed = k * 7 + usize::from(s > 0.) * 5;
            let base = Vec3::new(s * (448. + (seed % 4) as f32 * 21.), at.y - 213. + s * 42., tower.base.z);
            panel(base, (7, 100.), -s * FRAC_PI_2, 11 + seed % 10, 1.);
            panel(base + Vec3::new(315. * s, 190., -70.), (9, 120.), -s * FRAC_PI_2, 18 + seed % 8, 0.72);
        }
        if k + 1 == race.gates.len() {
            for j in -3..=3 {
                panel(tower.base.with_x(245. * j as f32) + Vec3::Y * 640., (6, 90.), 0., 12 + (j * j) as usize, 0.84);
            }
        }
        let mesh = y.meshes.add(city.mesh());
        y.commands.spawn((Block(at.y), Mesh2d(mesh), MeshMaterial2d(sheet.clone()), bevy::camera::visibility::NoFrustumCulling, DespawnOnExit(G)));
    }
    y.paint(G, street, light);
    for (i, p) in race.pilots.iter().enumerate() {
        let player = &y.roster.players[i];
        y.figure(G, i, i, (player.character, player.hat), p.pos.truncate(), (), None);
    }
}

pub(super) fn start(race: Res<Race>, mut q: Query<(&Critter, &mut Transform)>) {
    for (c, mut tf) in &mut q {
        tf.translation = race.pilots[c.player].pos;
    }
}

fn rod(s: &mut Shape, a: Vec3, b: Vec3, radius: f32, color: Vec3) {
    s.rod(a, b, (radius, radius), 6, color, mark::CAST, 0.);
}

fn face(s: &mut Shape, v: [Vec3; 4], color: Vec3) {
    s.skin(v, [Vec2::ZERO; 4], Vec3::Z, color, mark::CAST);
}

fn hoop(s: &mut Shape, at: Vec3, active: bool, finish: bool, time: f32) {
    let hue = if active { GOLD } else { MINT };
    let dirs: [Vec3; 48] = std::array::from_fn(|n| {
        let (z, x) = (TAU * n as f32 / 48.).sin_cos();
        Vec3::new(x, 0., z)
    });
    let point = |n: usize, r: f32, y: f32| at + dirs[n % 48] * r + Vec3::Y * y;
    let outer = RADIUS + if finish { 17. } else { 10. };
    for j in 0..48 {
        let stripe = |r, h, y| [point(j, r, y), point(j + 1, r, y), point(j + 1, h, y), point(j, h, y)];
        let band = |r| [point(j, r, -3.), point(j + 1, r, -3.), point(j + 1, r, 3.), point(j, r, 3.)];
        face(s, band(RADIUS), hue * 0.62);
        face(s, band(outer), INK);
        face(s, stripe(RADIUS, outer, 3.), hue);
        if finish {
            let mid = (RADIUS + outer) * 0.5;
            let checks = if j % 2 == 0 { [INK, CREAM] } else { [CREAM, INK] };
            face(s, stripe(RADIUS, mid, -3.), checks[0]);
            face(s, stripe(mid, outer, -3.), checks[1]);
        } else {
            face(s, stripe(RADIUS, outer, -3.), if j % 4 == 0 { CREAM } else { hue });
        }
        face(s, stripe(outer, outer + 2., -3.), INK);
        if active && j % 12 < 8 {
            let r = outer + 7. + 2. * (time * 5.).sin();
            face(s, stripe(r, r + 2., -3.), GOLD);
        }
    }
}

// Каркас с лонжероном, цветной парус и две светлые полоски у законцовок.
fn sail(s: &mut Shape, body: Transform, side: f32, color: Vec3, flex: f32, eye: Option<f32>) {
    let p = |u: f32, v: f32| {
        if let Some(fov) = eye {
            // Из глаз держим планер в нижних углах. Загиб полотна повторяет крен и порывы ветра.
            let depth = 6. + 4. * u - v * 3.;
            let h = -1.18 + 0.57 * (u * 2.4).sin() + (flex - 1.6) * 0.09 - v * (1. - u);
            return body.transform_point(Vec3::new(side * (0.55 + 1.65 * u), h, -1. / (fov * 0.5).tan()) * depth);
        }
        let length = 11. * (1. - u * 0.86);
        body.transform_point(Vec3::new(side * (1. + 20. * u), -2.3 - u * flex - 1.4 * (u * std::f32::consts::PI).sin(), 3.2 - u * 6. - v * length))
    };
    let mut a = 0.;
    for (b, c) in [(0.12, INK), (0.38, color), (0.62, color * 0.82), (0.69, CREAM), (0.74, color), (0.81, CREAM), (1., color * 0.68)] {
        face(s, [p(a, 0.), p(b, 0.), p(b, 1.), p(a, 1.)], c);
        rod(s, p(a, 0.), p(b, 0.), 0.4, INK);
        rod(s, p(a, 1.), p(b, 1.), 0.21, INK);
        a = b;
    }
    rod(s, p(0.38, 0.), p(0.38, 1.), 0.17, INK);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    race: Res<Race>,
    roster: Res<Roster>,
    time: Res<Time>,
    troupe: Res<Troupe>,
    mut meshes: ResMut<Assets<Mesh>>,
    painted: Query<&Mesh2d, With<Painted>>,
    cams: Query<(&Transform, &Projection), With<Camera2d>>,
    mut sky: Query<&mut Transform, (With<Sky>, Without<Camera2d>)>,
    mut blocks: Query<(&Block, &mut Visibility)>,
    critters: Query<(&Critter, &Transform), Without<Sky>>,
) {
    let Ok((cam, Projection::Perspective(lens))) = cams.single() else { return };
    if let Ok(mut sky) = sky.single_mut() {
        sky.translation = cam.translation;
    }
    let me = eyes(&roster);
    // Только на финише камера разворачивается и показывает кварталы позади.
    let behind = if race.out(me) { 2250. } else { 480. };
    for (block, mut vis) in &mut blocks {
        let d = block.0 - cam.translation.y;
        vis.set_if_neq(if d >= -behind && d < 2600. { Visibility::Inherited } else { Visibility::Hidden });
    }
    let now = time.elapsed_secs();
    let mut s = yard::canvas();
    for (j, gate) in race.gates.iter().enumerate() {
        let d = gate.at.y - cam.translation.y;
        if d >= -behind && d < 1750. {
            hoop(&mut s, gate.at, j == race.pilots[me].passed, j + 1 == race.gates.len(), now);
        }
    }
    for (c, tf) in &critters {
        let i = c.player;
        let p = &race.pilots[i];
        let first = troupe.hide == Some(i);
        if p.finish.is_some() || (!first && !troupe.clear_of_camera(i, tf.translation, cam.translation)) {
            continue;
        }
        let flight = race.flight(i).unwrap();
        let who = CHARACTERS[roster.players[i].character].key;
        let color = yard::rgb(roster.players[i].color).lerp(GOLD, 0.14);
        let base = if first { *cam * Transform::from_rotation(Quat::from_rotation_z(-flight.bank * 0.15)) } else { flight.body(tf.translation) };
        for side in [-1., 1.] {
            if !clay::winged(who) {
                sail(&mut s, base, side, color, 1.6 + (now * 7. + i as f32).sin() * 0.55, first.then_some(lens.fov));
            }
            if !first {
                let tip = base.transform_point(Vec3::new(side * 7., -1., -6.));
                s.rod(tip, tip - p.vel.normalize() * (16. + p.boost * 0.4), (0.38, 0.), 4, CREAM, mark::CAST, 0.);
            }
        }
    }
    yard::show(s, &mut meshes, &painted);
}
