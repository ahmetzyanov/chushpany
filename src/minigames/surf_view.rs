//! Крыши с металлическими швами, пролёты через кольца и финишная арка.
use std::f32::consts::{FRAC_PI_2, TAU};

use super::*;
use crate::{
    minigames::{
        balkon::view::{Cast, Leaves, Stage, Troupe, eyes, house, leaf},
        yard::{self, INK, Painted, Scene, Yard},
    },
    space::{Lay, Light, Shape, mark},
};

const MINT: Vec3 = Vec3::new(0.08, 0.92, 0.78);
const AMBER: Vec3 = Vec3::new(1.0, 0.48, 0.06);
const ROSE: Vec3 = Vec3::new(1.0, 0.16, 0.27);
const CHALK: Vec3 = Vec3::new(1., 0.89, 0.64);

impl Stage for Race {
    const GAME: Game = G;
    fn light(&self) -> Light {
        Light::new([], Vec2::new(320., 1780.))
    }
    fn armed(&self, _: usize) -> bool {
        false
    }
    fn aim(&self, _: usize) -> Option<Vec3> {
        None
    }
    fn vel(&self, i: usize) -> Vec2 {
        self.riders[i].vel.truncate().normalize_or(Vec2::Y)
    }
    fn face(&self, i: usize) -> Vec2 {
        self.vel(i)
    }
    fn lift(&self, _: usize) -> Vec3 {
        Vec3::Z * 2.
    }
    fn carries(&self, i: usize) -> Option<(usize, f32)> {
        self.riders[i].finish.is_none().then_some((crate::clay::JUMP, 0.22))
    }
    fn tint(&self, _: usize) -> LinearRgba {
        LinearRgba::WHITE
    }
}

impl Scene for Race {
    const FREE_LOOK: bool = true;
    const GHOSTS: bool = true;
    fn over(&self) -> bool {
        self.sent
    }
    fn out(&self, i: usize) -> bool {
        self.riders[i].finish.is_some()
    }
    fn afloat(&self, _: usize) -> bool {
        true
    }
    fn shot(&self, _: Vec2) -> (Vec3, Vec3) {
        let end = self.ramps.last().unwrap().end;
        (end + Vec3::new(170., 330., 96.), end - Vec3::Z * 30.)
    }
    fn chase(&self, at: Vec3, look: Vec2) -> Option<(Vec3, Vec3, f32)> {
        let forward = Vec2::from_angle(look.x);
        let focus = at + Vec3::Z * 12.;
        // Чушпан остаётся чуть ниже центра и когда игрок смотрит вниз с трамплина.
        let pitch = (look.y - 0.21).min(0.);
        let back = -forward.extend(pitch.tan()).normalize() * 92.;
        // При развороте камера не должна нырять под ближний скат.
        let mut distance = 1.0_f32;
        for r in self.ramps.iter() {
            if at.y + 92. < r.start.y || at.y - 92. > r.end.y {
                continue;
            }
            for f in &r.faces {
                if let Some(t) = f.hit(focus, back) {
                    distance = distance.min((t - 0.09).max(0.1));
                }
            }
        }
        let eye = focus + back * distance;
        Some((eye, eye + forward.extend((pitch + 0.21).tan()) * 100., 1.08))
    }
}

#[derive(Component, Clone)]
pub(super) struct Sky;

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Sky>();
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

pub(super) fn setup(mut y: Yard, race: Res<Race>) {
    let leaves = y.enter();
    let light = race.light();
    let mut sky = Shape::new(Vec2::ONE);
    sky.sky();
    sky.deep_sky();
    let mesh = y.meshes.add(sky.mesh());
    let sheet = y.sheets.add(crate::space::Sheet3d { light, lay: Lay::Solid, ..crate::space::Sheet3d::new(y.art.soft_shadow.clone()) });
    y.commands.spawn((Sky, Mesh2d(mesh), MeshMaterial2d(sheet), bevy::camera::visibility::NoFrustumCulling, DespawnOnExit(G)));

    let mut city = Shape::new(leaf::LEAF);
    let mut track = Shape::new(Vec2::ONE);
    for (k, r) in race.ramps.iter().enumerate() {
        let stripe = [MINT, AMBER, ROSE][(k / 5 + race.route) % 3];
        for &f in &r.faces {
            roof(&mut track, f, stripe, f.ridge.y == r.start.y);
        }
        block(&mut city, &mut track, r, k, stripe);
        if k % 5 == 4 && k + 1 < COUNT {
            for j in 0..3 {
                ring(&mut track, r.end + Vec3::new(0., 42. * j as f32, -40.), stripe);
            }
        }
    }
    let end = race.ramps.last().unwrap().end;
    // Квартал продолжается за клетчатой аркой.
    for j in -3_i32..=3 {
        let from = city.len();
        house(&mut city, Vec2::new(j as f32 * 292., end.y + 620. + (j % 2) as f32 * 78.), (7, 90.), 0., 14 + (j * 5).rem_euclid(9) as usize, 1.);
        city.turn(from, Vec3::Z * (end.z - 700.), 0.);
    }
    avenue(&mut track, end);
    finish(&mut track, end);
    y.build(G, city, &leaves.0, light, Lay::Solid);
    y.paint(G, track, light);
    for (i, rider) in race.riders.iter().enumerate() {
        let p = &y.roster.players[i];
        let look = (p.character, p.hat);
        y.figure(G, i, i, look, rider.pos.truncate(), (), None);
    }
}

pub(super) fn start(race: Res<Race>, mut q: Query<(&Critter, &mut Transform)>) {
    for (c, mut tf) in &mut q {
        tf.translation = race.riders[c.player].pos;
    }
}

fn tile(s: &mut Shape, v: [Vec3; 4], color: Vec3) {
    s.skin(v, [Vec2::ZERO; 4], Vec3::Z, color, mark::CAST);
}

fn roof(s: &mut Shape, f: Face, stripe: Vec3, first: bool) {
    let h = f.end - f.ridge.y;
    let w = f.width;
    let base = stripe * if f.side > 0. { 0.11 } else { 0.06 } + Vec3::new(0.011, 0.02, 0.039);
    let p = |u, y| f.point(u, y);
    // Швы — часть полотна, без двух копланарных полигонов.
    let rows = (h / 38.).round().max(1.);
    let cols = (w / 23.).round();
    for i in 0..cols as usize {
        let (a, b) = (w * i as f32 / cols, w * (i + 1) as f32 / cols);
        for j in 0..rows as usize {
            let (c, d) = (h * j as f32 / rows, h * (j + 1) as f32 / rows);
            let rect = |a, b, c, d| [p(a, d), p(b, d), p(b, c), p(a, c)];
            let shade = base * (1. - 0.38 * a / w + 0.035 * ((i * 7 + j) % 4) as f32);
            s.lit(rect(a, b - 0.42, c, d - 0.55), [Vec2::ZERO; 4], f.normal(), [shade, shade * 0.84, shade * 0.75, shade * 0.91], mark::CAST);
            tile(s, rect(b - 0.42, b, c, d), INK);
            tile(s, rect(a, b - 0.42, d - 0.55, d), base * 0.27);
        }
    }
    for (a, b, color) in [(0., 1.6, CHALK), (1.6, 4., stripe), (w - 4., w, stripe), (w - 7., w - 6., CHALK)] {
        tile(s, [p(a, h), p(b, h), p(b, 0.), p(a, 0.)].map(|v| v + Vec3::Z * 0.1), color);
    }
    let lower = Vec3::Z * 6.;
    for (a, b) in [(p(0., 0.), p(w, 0.)), (p(w, 0.), p(w, h)), (p(w, h), p(0., h))] {
        tile(s, [a - Vec3::Z * 1.7, b - Vec3::Z * 1.7, b - lower, a - lower], INK);
        tile(s, [a, b, b - Vec3::Z * 1.7, a - Vec3::Z * 1.7], stripe);
    }
    if first {
        for j in 0..3 {
            let y = h * 0.55 + 18. * j as f32;
            for sign in [-1., 1.] {
                let u = w * 0.44;
                let v = u + sign * 16.;
                tile(s, [p(u, y), p(v, y - 14.), p(v, y - 21.), p(u, y - 7.)].map(|v| v + Vec3::Z * 0.2), if j == 2 { CHALK } else { stripe });
            }
        }
    }
}

fn rod(s: &mut Shape, a: Vec3, b: Vec3, radius: f32, color: Vec3) {
    s.rod(a, b, (radius, radius), 6, color, mark::CAST, 0.);
}

/// Проспект под трассой. Уклон повторяет общий спуск между кварталами.
fn avenue(s: &mut Shape, end: Vec3) {
    let p = |x, y, z| Vec3::new(x, y, -395. + y * end.z / end.y + z);
    let mut strip = |x: f32, y: f32, width: f32, len: f32, z: f32, c| {
        let a = x - width * 0.5;
        let b = x + width * 0.5;
        tile(s, [p(a, y, z), p(b, y, z), p(b, y + len, z), p(a, y + len, z)], c);
    };
    let len = end.y + 4000.;
    strip(0., -2000., 5000., len, 0., Vec3::new(0.012, 0.023, 0.034));
    strip(0., -2000., 280., len, 1., INK);
    for side in [-1., 1.] {
        strip(side * 8., -2000., 3., len, 2., AMBER * 0.6);
        strip(side * 138., -2000., 3., len, 2., CHALK * 0.3);
        for k in 0..210 {
            let y = k as f32 * 45. - 1400.;
            strip(side * 72., y, 2., 23., 2., CHALK * 0.4);
            let x = side * if k % 3 == 0 { 44. } else { 105. };
            let y = y + 4. * (k % 5) as f32;
            let lights = if side > 0. { ROSE } else { CHALK };
            for dx in [-6., 6.] {
                strip(x + dx, y, 3., 15., 3., lights);
            }
            strip(side * 180., y, 10., 5., 1., AMBER);
        }
    }
}

fn block(city: &mut Shape, s: &mut Shape, ramp: &Ramp, k: usize, color: Vec3) {
    let mid = ramp.start.lerp(ramp.end, 0.5).with_x(0.);
    for side in [-1., 1.] {
        let seed = k * 7 + usize::from(side > 0.) * 3;
        let at = mid + Vec3::new(side * (460. + (seed % 4) as f32 * 55.), side * 86., -570.);
        let floors = 12 + seed % 9;
        let from = city.len();
        house(city, at.truncate(), (6, 120.), -side * FRAC_PI_2, floors, 1.2);
        city.turn(from, Vec3::Z * at.z, 0.);
        let top = at + Vec3::Z * (31.2 + floors as f32 * 33.05);
        rod(s, top, top + Vec3::Z * 74., 1.6, INK);
        for z in [50., 61., 68.] {
            let p = top + Vec3::Z * z;
            rod(s, p - Vec3::Y * 14., p + Vec3::Y * 14., 1.2, INK);
        }
        s.orb(top + Vec3::Z * 75., Vec3::splat(3.), 6, ROSE, mark::CAST, 0.);
        // В глубине квартала — трубы ТЭЦ, за ними дальний ряд окон.
        if seed % 3 == 0 {
            let p = at + Vec3::new(side * 245., 145., 0.);
            for j in 0..10 {
                let a = p + Vec3::Z * (j as f32 * 76.);
                rod(s, a, a + Vec3::Z * 76., 28., if j % 2 == 0 { ROSE * 0.42 } else { CHALK * 0.42 });
            }
        }
        let a = at + Vec3::new(side * 510., 120., -120.);
        let from = city.len();
        house(city, a.truncate(), (8, 120.), -side * FRAC_PI_2, 24, 0.8);
        city.turn(from, Vec3::Z * a.z, 0.);
        // Указатели на входе в следующий пролёт.
        let post = ramp.start + Vec3::new(side * (ramp.width + ramp.fork + 15.), 0., -175.);
        rod(s, post, post + Vec3::Z * 90., 2.4, INK);
        rod(s, post + Vec3::Z * 90., post + Vec3::Z * 210., 1.6, color);
        for j in 0..2 {
            let p = post + Vec3::Z * 200. + Vec3::X * (side * 15. * j as f32);
            for sign in [-1., 1.] {
                rod(s, p, p + Vec3::new(13. * side, 0., sign * 16.), 3., color);
            }
        }
    }
}

fn ring(s: &mut Shape, center: Vec3, color: Vec3) {
    let p = |i: usize| {
        let a = TAU * i as f32 / 24.;
        center + Vec3::new(234. * a.cos(), 0., 189. * a.sin())
    };
    for i in 0..24 {
        rod(s, p(i), p(i + 1), 4., if i % 3 == 0 { CHALK } else { color });
    }
}

fn finish(s: &mut Shape, end: Vec3) {
    for side in [-1., 1.] {
        let p = end + Vec3::X * (185. * side);
        rod(s, p - Vec3::Z * 210., p + Vec3::Z * 105., 5., AMBER);
    }
    for i in 0..24 {
        for j in 0..3 {
            let a = end + Vec3::new((i as f32 - 12.) * 16., 0., 60. + j as f32 * 16.);
            let (x, z) = (Vec3::X * 16., Vec3::Z * 16.);
            tile(s, [a, a + x, a + x + z, a + z], if (i + j) % 2 == 0 { INK } else { CHALK });
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    race: Res<Race>,
    roster: Res<Roster>,
    troupe: Res<Troupe>,
    mut meshes: ResMut<Assets<Mesh>>,
    painted: Query<&Mesh2d, With<Painted>>,
    cams: Query<&Transform, With<Camera2d>>,
    mut sky: Query<&mut Transform, (With<Sky>, Without<Camera2d>)>,
    critters: Query<(&Critter, &Transform), Without<Sky>>,
) {
    let Ok(cam) = cams.single() else { return };
    if let Ok(mut sky) = sky.single_mut() {
        sky.translation = cam.translation;
    }
    let mut s = yard::canvas();
    for (c, tf) in &critters {
        let i = c.player;
        let r = &race.riders[i];
        if troupe.hide == Some(i) || r.finish.is_some() || !troupe.clear_of_camera(i, tf.translation, cam.translation) {
            continue;
        }
        let p = tf.translation;
        let color = if i == eyes(&roster) { CHALK } else { yard::rgb(roster.players[i].color) };
        let dir = r.vel.normalize_or(Vec3::Y);
        for side in [-1., 1.] {
            let a = p + Vec3::new(side * 2., 0., 4.);
            s.rod(a, a - dir * 32., (0.85, 0.), 5, color, mark::CAST, 0.);
        }
    }
    // куда жать на скате: стрелки бегут к гребню, пока не проехал первые рампы
    let me = eyes(&roster);
    let r = &race.riders[me];
    if r.checkpoint < 2 && r.finish.is_none() {
        for f in &race.ramps[r.checkpoint].faces {
            let (u, y) = (f.side * (r.pos.x - f.ridge.x), r.pos.y + 46. - f.ridge.y);
            if !(6. ..f.width).contains(&u) || !(0. ..f.end - f.ridge.y).contains(&y) {
                continue;
            }
            for k in 0..3 {
                let u = u - 5. * k as f32 - (r.pos.y * 0.04).fract() * 5.;
                let at = |u: f32, dy: f32| f.point(u, y + dy) + f.normal() * 0.6;
                for dy in [-5., 5.] {
                    s.rod(at(u, 0.), at(u + 4., dy), (0.9, 0.9), 5, MINT, mark::CAST, 0.);
                }
            }
        }
    }
    yard::show(s, &mut meshes, &painted);
}
