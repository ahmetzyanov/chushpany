//! Канат из витых прядей, середина отмечена красным узлом.
use super::*;
use crate::{
    clay,
    minigames::{balkon::view::{Stage, eyes}, yard::{CREAM, GOLD, Painted, Scene, canvas, pin, rgb, show}},
    space::{Light, Shape, mark},
};

impl Stage for St {
    const GAME: Game = G;
    fn light(&self) -> Light { court::light() }
    fn armed(&self, _: usize) -> bool { false }
    fn aim(&self, _: usize) -> Option<Vec3> { None }
    fn vel(&self, i: usize) -> Vec2 { -Vec2::X * side(self.team[i]) }
    fn face(&self, i: usize) -> Vec2 { self.vel(i) }
    fn tint(&self, _: usize) -> LinearRgba { LinearRgba::WHITE }
    fn carries(&self, i: usize) -> Option<(usize, f32)> {
        self.winner.is_none().then(|| (clay::PUSH, 0.31 + self.power[i].min(4.) * 0.035))
    }
    fn lift(&self, i: usize) -> Vec3 {
        if self.winner.is_some() { return Vec3::ZERO }
        Vec3::X * side(self.team[i]) * self.power[i].min(4.) * 0.85
    }
}

impl Scene for St {
    fn shot(&self, _: Vec2) -> (Vec3, Vec3) {
        let focus = Vec3::new(self.rope * 0.58, GROUND, 10.);
        let half = GAP + (self.team.len().div_ceil(2) - 1) as f32 * STEP;
        let far = (half + 29.) * 1.3;
        (focus + Vec3::new(0., -0.93, 0.37) * far, focus)
    }
    fn over(&self) -> bool { self.end.over() }
    fn out(&self, i: usize) -> bool { self.winner.is_some_and(|w| w != self.team[i]) }
}

pub(super) fn ground() -> Shape {
    let mut s = canvas();
    for (r, z, color) in [(1.04, 0.08, Vec3::new(0.22, 0.32, 0.38)), (1., 0.12, Vec3::new(0.32, 0.66, 0.79))] {
        let mid = Vec3::new(0., GROUND, z);
        let edge = |i: usize| {
            let a = i as f32 * std::f32::consts::TAU / 64.;
            mid + (Vec2::from_angle(a) * Vec2::new(25., 20.) * r * (1. + 0.05 * (a * 5.).sin() + 0.04 * (a * 9.).cos())).extend(0.)
        };
        for i in 0..64 {
            s.plain([mid, edge(i), edge(i + 1), mid], color);
        }
    }
    for k in [-1., 1.] {
        let x = k * WIN_AT;
        court::line(&mut s, Vec2::new(x, GROUND - 21.), Vec2::new(x, GROUND + 21.), 1.5, CREAM);
        for i in 1..6 {
            let p = Vec2::new(k * i as f32 * WIN_AT / 6., GROUND - 23.);
            court::line(&mut s, p, p - Vec2::Y * 2., 1., CREAM);
        }
    }
    court::line(&mut s, Vec2::Y * (GROUND - 23.), Vec2::Y * (GROUND - 29.), 1.4, CREAM);
    s
}

fn rope(s: &mut Shape, mid: Vec3, left: f32, right: f32, t: f32) {
    let red = Vec3::new(0.97, 0.045, 0.025);
    for (i, tone) in [0.65, 1., 1.35].into_iter().enumerate() {
        let at = |x: f32| {
            let a = (x - mid.x) * 0.72 + i as f32 * std::f32::consts::TAU / 3.;
            Vec3::new(x, mid.y + 0.63 * a.cos(), mid.z + 0.63 * a.sin())
        };
        let mut x = left;
        while x < right {
            let b = (x + 1.5).min(right);
            s.rod(at(x), at(b), (0.74, 0.74), 5, Vec3::new(0.78, 0.46, 0.16) * tone, mark::SOLID, 0.);
            x = b;
        }
    }
    s.orb(mid, Vec3::new(2.6, 2., 2.), 8, red, mark::GLOSS, 0.3);
    for k in [-1., 1.] {
        let end = mid + Vec3::new(2.6 * k + (t * 7.).sin(), -1.5, -7.5);
        s.rod(mid, end, (1.35, 0.85), 5, red, mark::SOLID, 0.25);
    }
}

pub(super) fn paint(
    time: Res<Time>, roster: Res<Roster>, st: Res<St>, cam: Single<&Transform, With<Camera2d>>,
    players: Query<(&Puller, &Transform)>, mut bits: ResMut<Bits>, mut meshes: ResMut<Assets<Mesh>>, canvases: Query<&Mesh2d, With<Painted>>,
) {
    let mut s = canvas();
    let t = time.elapsed_secs();
    let r = st.rope.clamp(-WIN_AT - 6., WIN_AT + 6.);
    let (mut left, mut right) = (r - 9., r + 9.);
    for (p, tf) in &players {
        let at = tf.translation + st.lift(p.i);
        left = left.min(at.x - 9.);
        right = right.max(at.x + 9.);
        if p.i == eyes(&roster) && !st.end.over() {
            pin(&mut s, at + Vec3::Z * 26., 1.1, GOLD, t);
        }
    }
    let mid = Vec3::new(r, GROUND - 3., GRIP);
    rope(&mut s, mid, left, right, t);
    for k in [-1., 1.] {
        let x = k * WIN_AT;
        s.rod(Vec3::new(x, GROUND - 22., 0.), Vec3::new(x, GROUND - 22., 6.), (2.6, 0.65), 8, rgb(court::TEAM[(k > 0.) as usize]), mark::GLOSS, 0.3);
    }
    for (x, y, len) in [(-14., -10., 6.), (10., 11., 9.), (5., -14., 5.), (-6., 13., 4.)] {
        let p = Vec3::new(x + (t * 2. + y).sin(), GROUND + y, 0.32);
        s.rod(p, p + Vec3::X * len, (0.32, 0.15), 4, Vec3::new(0.63, 0.95, 1.), mark::HELD, 0.);
    }
    bits.step(time.delta_secs(), |p| p.distance(Vec2::Y * GROUND) < 22.);
    bits.draw(&mut s, *cam);
    show(s, &mut meshes, &canvases);
}
