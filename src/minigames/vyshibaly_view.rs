//! Две половины площадки, боковая камера и полосатые резиновые мячи.
use super::*;
use crate::{
    clay,
    minigames::{balkon::view::{Stage, eyes}, yard::{CREAM, GOLD, INK, Painted, Scene, canvas, hoop, pin, rgb, show}},
    space::{Light, Shape, mark},
};

impl Stage for St {
    const GAME: Game = G;
    fn light(&self) -> Light { court::light() }
    fn armed(&self, _: usize) -> bool { false }
    fn aim(&self, _: usize) -> Option<Vec3> { None }
    fn vel(&self, i: usize) -> Vec2 { self.face[i] }
    fn face(&self, i: usize) -> Vec2 { self.face[i] }
    fn tint(&self, i: usize) -> LinearRgba {
        if self.out(i) { LinearRgba::rgb(0.54, 0.56, 0.65) } else { LinearRgba::WHITE }
    }
    fn carries(&self, i: usize) -> Option<(usize, f32)> {
        (self.hold[i] > 0. && !self.out(i)).then_some((clay::PUSH, 0.31))
    }
}

impl Scene for St {
    fn shot(&self, _: Vec2) -> (Vec3, Vec3) {
        let mid = Vec3::new((self.span.x + self.span.y) * 0.5, -45., 6.);
        let far = (0.62 * (self.span.y - self.span.x) + 54.).max(122.);
        (mid + Vec3::new(0., -0.82, 0.58) * far, mid)
    }
    fn over(&self) -> bool { self.end.over() }
    fn out(&self, i: usize) -> bool { self.out_at[i].is_some() }
}

pub(super) fn court_lines() -> Shape {
    let mut s = canvas();
    let mid = (MIN + MAX) * 0.5;
    let chalk = Vec3::new(0.98, 0.93, 0.8);
    for k in [-1., 1.] {
        let x = k * MAX.x;
        let color = rgb(court::TEAM[(k > 0.) as usize]).powf(0.45);
        for y in [MIN.y, MAX.y] {
            let p = Vec2::new(0., y);
            court::line(&mut s, p, Vec2::new(x, y), 1.2, chalk);
            let border = p + Vec2::Y * (y - mid.y).signum() * 2.6;
            court::line(&mut s, border, border + Vec2::X * x, 2.4, color);
        }
        court::line(&mut s, Vec2::new(x, MIN.y), Vec2::new(x, MAX.y), 1.5, chalk);
        for i in 0..8 {
            let p = Vec2::new(k * LINE_GAP, MIN.y + i as f32 * 8.);
            court::line(&mut s, p, p + Vec2::Y * 4., 0.9, color);
        }
        hoop(&mut s, mid + Vec2::X * (30. * k), 8., 0.8, 1., color);
    }
    court::line(&mut s, Vec2::new(0., MIN.y), Vec2::new(0., MAX.y), 1.7, chalk);
    s
}

fn rubber(s: &mut Shape, at: Vec3, spin: f32) {
    s.orb(at, Vec3::splat(4.), 10, Vec3::new(1., 0.21, 0.025), mark::GLOSS, 0.46);
    let turn = Quat::from_rotation_y(spin);
    for i in 0..24 {
        let p = |i: usize, z: f32| {
            let v = Vec2::from_angle(std::f32::consts::TAU * i as f32 / 24.);
            at + turn * (v * 4.04).extend(z)
        };
        s.skin([p(i, -0.75), p(i, 0.75), p(i+1, 0.75), p(i+1, -0.75)], [Vec2::ZERO; 4], p(i, 0.) - at, CREAM, mark::HELD);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    time: Res<Time>, roster: Res<Roster>, st: Res<St>, cam: Single<&Transform, With<Camera2d>>,
    players: Query<(&Body, &Transform)>, balls: Query<(&BallC, &Transform)>,
    mut bits: ResMut<Bits>, mut meshes: ResMut<Assets<Mesh>>, canvases: Query<&Mesh2d, With<Painted>>,
) {
    let mut s = canvas();
    let t = time.elapsed_secs();
    for (b, tf) in &players {
        if !b.out && b.i == eyes(&roster) {
            pin(&mut s, tf.translation + Vec3::Z * 26., 1.25, GOLD, t);
            hoop(&mut s, pos(tf), 11., 1.4, 1., GOLD);
        }
    }
    for (b, tf) in &balls {
        let p = pos(tf);
        let h = match b.st {
            Ball::Fly { t, .. } => 4. + 6. * (1. - t / FLY_T) + 5. * (t * std::f32::consts::PI / FLY_T).sin(),
            Ball::Held(_) => 10.,
            Ball::Free => 4.,
        };
        let at = p.extend(h);
        s.orb(p.extend(0.24), Vec3::new(4.4, 4.4, 0.1), 6, INK, mark::SOLID, 0.);
        match b.st {
            Ball::Free => hoop(&mut s, p, 6.1, 1., 1., CREAM),
            Ball::Fly { by, t } => {
                let tail = at - (b.vel * t.min(0.1)).extend(0.);
                if t > 0. {
                    s.rod(tail, at, (0.1, 2.6), 7, rgb(court::TEAM[st.team[by] as usize]), mark::HELD, 0.);
                }
            }
            Ball::Held(i) => {
                // Над головой держателя видно, у кого мяч, даже в толпе.
                if let Some((_, player)) = players.iter().find(|(b, _)| b.i == i) {
                    let top = player.translation + Vec3::Z * 25.;
                    if i != eyes(&roster) {
                        pin(&mut s, top, 0.88, Vec3::new(1., 0.24, 0.02), t);
                    }
                }
            }
        }
        rubber(&mut s, at, p.x * 0.25);
    }
    bits.step(time.delta_secs(), |_| false);
    bits.draw(&mut s, *cam);
    show(s, &mut meshes, &canvases);
}
