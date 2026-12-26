//! Дворник у освещённого подъезда. Поворот виден по жилету, а если отвернуться — по глазу под часами.
use std::f32::consts::PI;

use super::*;
use crate::{
    art::Sheet,
    palette,
    minigames::{balkon::view::Stage, yard::{CREAM, GOLD, INK, Painted, Scene, canvas, show}},
    space::{Light, Shape, mark},
};

impl Stage for PState {
    const GAME: Game = G;
    fn light(&self) -> Light { court::light() }
    fn armed(&self, _: usize) -> bool { false }
    fn aim(&self, _: usize) -> Option<Vec3> { None }
    fn vel(&self, i: usize) -> Vec2 { self.face[i] }
    fn face(&self, i: usize) -> Vec2 { self.face[i] }
    fn tint(&self, _: usize) -> LinearRgba { LinearRgba::WHITE }
}

impl Scene for PState {
    fn gaze(&self, me: usize, p: Vec2) -> Vec2 {
        // Добежавший бот оглядывается на оставшихся во дворе.
        if self.finished.contains(&me) { Vec2::new(0., START_Y * 0.45) - p } else { PALYCH - p }
    }
    fn shot(&self, p: Vec2) -> (Vec3, Vec3) { (p.extend(14.), PALYCH.extend(18.)) }
    fn over(&self) -> bool { self.end_at.is_some() }
}

#[derive(Component, Clone)]
pub(super) struct Signal;
#[derive(Component, Clone)]
pub(super) struct Keeper;

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Signal>();
    r.comp::<Keeper>();
}

const COAT: Vec3 = Vec3::new(0.06, 0.14, 0.16);
const FUR: Vec3 = Vec3::new(0.25, 0.15, 0.09);
const SKIN: Vec3 = Vec3::new(0.9, 0.48, 0.23);
const VEST: Vec3 = Vec3::new(1., 0.21, 0.015);

pub(super) fn setup(y: &mut Yard) {
    let mut s = canvas();
    for y in [START_Y, FINISH_Y] {
        for i in -19..19 {
            let at = Vec2::new(i as f32 * 8., y);
            court::line(&mut s, at, at + Vec2::X * 5.5, 1.4, CREAM);
        }
    }
    for x in [-132., -88., -44., 44., 88., 132.] {
        for i in 1..7 {
            let p = Vec2::new(x, START_Y + i as f32 * 15.);
            for k in [-1., 1.] {
                court::line(&mut s, p, p + Vec2::new(2.5 * k, -3.), 0.75, CREAM);
            }
        }
    }
    for x in [-150., -100., -50., 50., 100., 150.] {
        s.rod(Vec3::new(x, FINISH_Y, 0.), Vec3::new(x, FINISH_Y, 7.), (3., 0.55), 9, VEST, mark::SOLID, 0.22);
        s.rod(Vec3::new(x, FINISH_Y, 3.), Vec3::new(x, FINISH_Y, 4.4), (2.1, 1.65), 9, CREAM, mark::HELD, 0.);
    }
    s.orb(PALYCH.extend(0.24), Vec3::new(14., 8., 0.14), 10, INK, mark::SOLID, 0.);
    let material = court::build(y, G, s);
    y.commands.spawn((Keeper, Mesh2d(y.meshes.add(keeper().mesh())), MeshMaterial2d(material), bevy::camera::visibility::NoFrustumCulling, DespawnOnExit(G)));
    let top = Node { position_type: PositionType::Absolute, left: Val::Percent(50.), margin: UiRect::left(Val::Px(94.)), top: Val::Px(14.), border_radius: BorderRadius::MAX, padding: UiRect::all(Val::Px(5.)), ..default() };
    let icon = Node { width: Val::Px(52.), height: Val::Px(52.), ..default() };
    y.commands.spawn((top, BackgroundColor(palette::INK.with_alpha(0.84)), DespawnOnExit(G))).with_child((Signal, y.art.prop_node(Sheet::Signals, 5), icon));
}

/// Палыч лицом к -Y. Неподвижные детали одной сеткой, руки следуют за черенком.
fn keeper() -> Shape {
    let mut s = Shape::new(Vec2::ONE);
    let boot = Vec3::new(0.055, 0.034, 0.024);
    for k in [-1., 1.] {
        let foot = Vec3::new(k * 4.7, 0., 0.);
        s.rod(foot + Vec3::Z * 2., foot + Vec3::Z * 10., (3.1, 3.6), 9, COAT * 0.55, mark::SOLID, 0.32);
        s.orb(foot + Vec3::new(0., -1.6, 2.), Vec3::new(3.55, 5., 2.1), 7, boot, mark::GLOSS, 0.32);
        s.rod(foot + Vec3::Z * 2., foot + Vec3::Z * 5.6, (3.3, 3.5), 10, boot, mark::SOLID, 0.26);
    }
    let body = Transform::from_scale(Vec3::new(1., 0.81, 1.));
    s.lathe(&body, &[(0., 7.), (10., 7.), (9., 17.), (7., 21.), (0., 22.)].map(Vec2::from), 16, COAT, mark::SOLID, 0.36);
    s.lathe(&body, &[(0., 9.), (10.2, 9.), (9.5, 17.), (7., 21.6), (0., 21.6)].map(Vec2::from), 16, VEST, mark::SOLID, 0.2);
    for z in [11., 15.] {
        let r = 10.5 - (z - 9.) * 0.09;
        s.lathe(&body, &[Vec2::new(r, z), Vec2::new(r - 0.15, z + 1.45)], 16, CREAM, mark::HELD, 0.);
    }
    s.orb(Vec3::new(0., -7., 15.), Vec3::new(2.1, 1.7, 6.8), 7, COAT, mark::SOLID, 0.22);
    // Нос, усы, сердитые брови.
    s.orb(Vec3::new(0., -1., 25.), Vec3::new(7.3, 6.8, 6.7), 10, SKIN, mark::SOLID, 0.34);
    for k in [-1., 1.] {
        let p = |x: f32, y, z| Vec3::new(k * x, y, z);
        s.orb(p(2.55, -7., 25.9), Vec3::new(2.15, 1.15, 2.1), 7, CREAM * 1.4, mark::SOLID, 0.22);
        s.orb(p(2., -8., 25.65), Vec3::new(0.73, 0.45, 1.), 5, INK, mark::GLOSS, 0.);
        s.rod(p(0.35, -8.3, 26.5), p(5.4, -7., 29.), (0.82, 0.65), 7, INK, mark::SOLID, 0.1);
        s.rod(p(0.4, -8., 23.4), p(6.9, -7., 21.2), (1.85, 0.67), 9, CREAM, mark::SOLID, 0.23);
        s.rod(p(5.7, -7., 21.9), p(8., -6.5, 22.4), (1., 0.05), 7, CREAM, mark::SOLID, 0.);
        s.orb(p(7.3, -0.4, 25.4), Vec3::new(2.1, 4.7, 5.3), 8, FUR, mark::SOLID, 0.35);
    }
    s.orb(Vec3::new(0., -8.6, 24.2), Vec3::new(2.3, 1.85, 1.58), 8, Vec3::new(0.94, 0.23, 0.13), mark::GLOSS, 0.22);
    s.orb(Vec3::Z * 30.6, Vec3::new(8.6, 7.9, 4.5), 9, COAT * 0.6, mark::SOLID, 0.33);
    s.orb(Vec3::new(0., -5.4, 30.9), Vec3::new(8.1, 3.7, 3.6), 9, FUR, mark::SOLID, 0.28);
    s
}

fn broom(s: &mut Shape, top: Vec3, foot: Vec3) {
    let neck = foot.lerp(top, 0.21);
    s.rod(top, neck, (0.77, 0.86), 8, FUR, mark::SOLID, 0.17);
    for i in -5..=5 {
        let tip = foot + Vec3::X * (i as f32 * 0.84);
        s.rod(neck, tip, (0.42, 0.6), 5, GOLD * (0.6 + 0.12 * (i % 3) as f32), mark::SOLID, 0.09);
    }
    s.rod(neck, neck.lerp(foot, 0.21), (1., 1.6), 7, COAT, mark::SOLID, 0.2);
}

fn sweep(s: &mut Shape, p: Vec2, t: f32) {
    if t < 0.7 {
        let k = (t / 0.3).min(1.);
        let at = PALYCH.extend(19.).lerp(p.extend(10.) + Vec3::Y * 10., k);
        let swing = k * PI * 2. + (t * 15.).sin() * 0.75;
        let d = Vec3::new(swing.sin(), 0., swing.cos());
        broom(s, at + d * 12., at - d * 9.);
    } else {
        let at = p.extend(0.6);
        s.bar(&Transform::from_translation(at), Vec3::new(18., 18., 1.), VEST, mark::SOLID, 0.25);
        for k in [-1., 1.] {
            s.bar(&Transform::from_translation(at + Vec3::new(k * 8.5, 0., 2.)), Vec3::new(1., 18., 4.), VEST, mark::SOLID, 0.2);
        }
        s.rod(at - Vec3::Y * 8., at - Vec3::Y * 19. + Vec3::Z * 5., (1.4, 1.), 8, VEST, mark::GLOSS, 0.2);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    time: Res<Time>, st: Res<PState>, mut icon: Single<&mut ImageNode, With<Signal>>,
    mut body: Single<&mut Transform, (With<Keeper>, Without<Camera2d>, Without<PPlayer>)>,
    cam: Single<&Transform, With<Camera2d>>, players: Query<(&PPlayer, &Transform)>,
    mut bits: ResMut<Bits>, mut meshes: ResMut<Assets<Mesh>>, canvases: Query<&Mesh2d, With<Painted>>,
) {
    let t = time.elapsed_secs();
    // Спиной к бегущему, метла сбоку. При развороте взгляд встречается с нашим.
    let face = (cam.translation.truncate() - PALYCH).to_angle() + PI * 0.5;
    let away = -PI + 0.58;
    let (turn, signal) = match st.phase {
        Phase::Sweep => (away + 0.12 * (t * 6.).sin(), 5),
        Phase::Grumble { .. } => (away + 0.98 * st.t / st.dur + 0.12 * (st.t * 46.).sin(), 6),
        Phase::Watch => ((away + 0.98) * (1. - st.t / GRACE).max(0.) + st.angry * (st.t * 42.).sin() * 0.09, if st.angry > 0. { 7 } else { 4 }),
        Phase::TurnBack => (away * st.t / st.dur, 5),
    };
    if let Some(atlas) = &mut icon.texture_atlas {
        atlas.index = signal;
    }
    **body = Transform::from_translation(PALYCH.extend(0.)).with_rotation(Quat::from_rotation_z(face + turn));
    let mut s = canvas();
    let start = s.len();
    let swing = if st.phase == Phase::Sweep { (t * 6.).sin() * 6. } else { 0. };
    let top = Vec3::new(-10., -10., 22.);
    let foot = Vec3::new(16. + swing, -10., 0.6);
    broom(&mut s, top, foot);
    for k in [-1., 1.] {
        let grip = top.lerp(foot, 0.36 + k * 0.2);
        let elbow = Vec3::new(k * 10., -5., 14.);
        s.rod(Vec3::new(k * 6.8, 0., 18.), elbow, (3., 2.7), 8, COAT, mark::SOLID, 0.26);
        s.rod(elbow, grip, (2.75, 2.), 8, COAT, mark::SOLID, 0.23);
        s.orb(grip, Vec3::splat(2.2), 6, SKIN, mark::SOLID, 0.23);
    }
    s.place(start, &body);
    for (pp, tf) in &players {
        if let Some(age) = pp.swept {
            sweep(&mut s, tf.translation.truncate(), age);
        }
    }
    bits.step(time.delta_secs(), |_| false);
    bits.draw(&mut s, *cam);
    show(s, &mut meshes, &canvases);
}
