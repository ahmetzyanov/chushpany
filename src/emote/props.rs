//! Банка, сигара и дым. Места крышки и фильтра задаются той же позой, что и пальцы.
use super::{Gesture, POP, Play, ease};
use crate::space::{Shape, mark};
use bevy::prelude::*;
use std::f32::consts::TAU;

pub const STAND: Vec2 = Vec2::new(-6.5, -11.);
pub const SHELF: Vec3 = Vec3::new(-2., 1.8, 12.3);
/// Петля справа, ручка слева — где была нарисована.
pub const HINGE: Vec3 = Vec3::new(9., -0.4, 0.);
pub const HANDLE: Vec3 = Vec3::new(-11.6, -1.3, 13.9);

/// Взял банку — отступает от петли, чтобы дверца закрылась мимо лап.
pub fn stand(t: f32) -> Vec2 {
    STAND.lerp(Vec2::new(-10., -13.), ease(super::GRAB, 1.6, t))
}

pub fn door(t: f32) -> Transform {
    let open = ease(0.54, 1.03, t) * (1. - ease(1.49, super::FETCH, t));
    Transform::from_translation(HINGE).with_rotation(Quat::from_rotation_z(1.72 * open))
}

#[derive(Clone, Copy)]
pub struct Prop {
    pub play: Play,
    pub at: Transform,
    pub mouth: Vec3,
    pub forward: Vec3,
    pub seed: Option<Vec3>,
}

const TIN: Vec3 = Vec3::new(0.69, 0.76, 0.79);
const HONEY: Vec3 = Vec3::new(1., 0.43, 0.023);
const DARK: Vec3 = Vec3::new(0.024, 0.013, 0.009);
const RED: Vec3 = Vec3::new(0.68, 0.028, 0.008);
const CREAM: Vec3 = Vec3::new(1., 0.85, 0.52);

fn hoop(s: &mut Shape, at: Transform, radius: Vec2, tube: f32, color: Vec3) {
    let p = |k| at.transform_point((Vec2::from_angle(k as f32 * TAU / 14.) * radius).extend(0.));
    for k in 0..14 {
        s.rod(p(k), p(k + 1), (tube, tube), 5, color, mark::GLOSS, 0.);
    }
}

/// Ось банки — z. Носик к чушпану, язычок от него.
pub fn can(s: &mut Shape, tf: Transform, t: f32) {
    let start = s.len();
    let v = Vec2::new;
    let id = Transform::IDENTITY;
    s.lathe(&id, &[v(0., -2.26), v(1.02, -2.26), v(1.24, -1.92), v(1.24, 1.83), v(1.04, 2.17), v(0., 2.17)], 20, HONEY, mark::GLOSS, 0.07);
    for z in [-2.26, 2.17] {
        s.rod(Vec3::Z * z, Vec3::Z * (z + 0.13), (1.13, 1.13), 20, TIN, mark::GLOSS, 0.025);
    }
    for (z, h, color) in [(-1.7, 0.11, RED), (1.6, 0.11, RED), (-0.84, 1.68, RED), (0.84, 0.12, CREAM), (-0.96, 0.12, CREAM)] {
        s.lathe(&id, &[v(1.251, z), v(1.251, z + h)], 20, color, mark::SOLID, 0.);
    }
    // Колос на красной полосе с обеих сторон.
    for sign in [-1., 1.] {
        for j in -1..=1 {
            for side in [-1., 1.] {
                let a = Vec3::new(0., 1.26 * sign, 0.44 * j as f32 - 0.17);
                s.rod(a, a + Vec3::new(0.38 * side, -0.07 * sign, 0.33), (0.14, 0.04), 5, CREAM, mark::SOLID, 0.);
            }
        }
    }
    if t >= 0. {
        s.rod(Vec3::Z * 2.30, Vec3::Z * 2.32, (0.96, 0.96), 20, TIN * 0.56, mark::GLOSS, 0.);
        let pop = ease(POP - 0.18, POP + 0.02, t) * (1. - 0.85 * ease(POP + 0.06, POP + 0.28, t));
        let lid = Vec3::new(0., -0.52, 2.34);
        s.orb(lid, Vec3::new(0.46, 0.39, 0.03), 6, if t < POP { TIN } else { DARK }, mark::GLOSS, 0.);
        let pivot = Transform::from_xyz(0., 0., 2.4).with_rotation(Quat::from_rotation_x(1.5 * pop));
        hoop(s, pivot * Transform::from_xyz(0., 0.38, 0.), v(0.24, 0.37), 0.095, TIN);
        s.orb(Vec3::Z * 2.41, Vec3::new(0.16, 0.16, 0.08), 5, TIN, mark::GLOSS, 0.);
        let fizz = (t - POP) / 0.57;
        if (0. ..1.).contains(&fizz) {
            for k in 0..18 {
                let way = Vec2::from_angle(k as f32 * 2.4);
                let speed = 1.2 + (k % 5) as f32 * 0.5;
                let pos = lid + (way * fizz * speed).extend((speed * 6. - 17. * fizz) * fizz);
                s.orb(pos, Vec3::splat((0.19 + k as f32 * 0.004) * (1. - fizz)), 4, CREAM, mark::SIGN, 0.);
            }
        }
    }
    s.place(start, &tf);
}

impl Prop {
    /// Он же в лапах у двойника в зеркале; `by` размера не меняет.
    pub fn moved(self, by: Transform) -> Self {
        Prop { at: by * self.at, mouth: by * self.mouth, forward: by.rotation * self.forward, seed: self.seed.map(|p| by * p), ..self }
    }

    pub fn draw(self, s: &mut Shape) {
        if let Some(t) = self.play.beer_time() {
            can(s, self.at, t.max(0.));
        } else {
            match self.play.what {
                Gesture::Cigar => self.cigar(s),
                Gesture::Squat => self.seeds(s),
                Gesture::Innocent => self.whistle(s),
                _ => {}
            }
        }
    }

    fn whistle(self, s: &mut Shape) {
        let v = Vec3::new;
        for (at, side) in [(0.78, -1.), (1.43, 1.), (1.95, 1.)] {
            let k = (self.play.t - at) / 0.95;
            if !(0. ..1.).contains(&k) {
                continue;
            }
            let size = 0.9 * ease(0., 0.19, k) * (1. - ease(0.65, 1., k));
            if size < 0.03 {
                continue;
            }
            let origin = self.at.transform_point(v(side * (2.6 * k + 0.18 * (k * 9.).sin()), k * 3.6, 4.7 * k));
            let start = s.len();
            s.orb(Vec3::ZERO, v(0.59, 0.33, 0.45), 5, HONEY, mark::SIGN, 0.08);
            s.rod(v(0.46, 0., 0.), v(0.46, 0., 1.85), (0.14, 0.14), 6, HONEY, mark::SIGN, 0.06);
            s.rod(v(0.46, 0., 1.82), v(1.21, 0., 1.35), (0.22, 0.12), 6, HONEY, mark::SIGN, 0.06);
            s.place(
                start,
                &Transform::from_translation(origin)
                    .with_rotation(self.at.rotation * Quat::from_rotation_y(0.33 * side))
                    .with_scale(Vec3::splat(size)),
            );
        }
    }

    fn seeds(self, s: &mut Shape) {
        // Полосатый бумажный кулёк с семечками и две разлетающиеся половинки шелухи.
        let v = Vec2::new;
        s.lathe(&self.at, &[v(0., -2.25), v(1.43, 1.19), v(1.37, 1.27), v(0., 1.05)], 12, CREAM, mark::SOLID, 0.05);
        for i in 0..3 {
            let h = 1.24 + i as f32 * 0.81;
            s.lathe(&self.at, &[v(h * 0.42, h - 2.25), v((h + 0.34) * 0.42, h - 1.91)], 12, RED, mark::SOLID, 0.);
        }
        for i in 0..17 {
            let r = (i as f32).sqrt() * 0.26;
            let pos = (Vec2::from_angle(i as f32 * 2.4) * r).extend(1.47 - r * r * 0.18);
            let p = self.at.transform_point(pos);
            s.orb(p, Vec3::new(0.27, 0.23, 0.35), 4, DARK, mark::GLOSS, 0.02);
        }
        if let Some(p) = self.seed {
            s.orb(p, Vec3::new(0.22, 0.21, 0.39), 5, DARK, mark::GLOSS, 0.02);
            let at = p + self.at.rotation * Vec3::new(0., 0.21, 0.);
            s.rod(at - Vec3::Z * 0.22, at + Vec3::Z * 0.25, (0.043, 0.03), 4, CREAM, mark::SOLID, 0.);
        }
        let u = (self.play.seed_time() - super::CRACK - 0.34) / 0.68;
        if (0. ..1.).contains(&u) {
            for side in [-1., 1.] {
                let delta = Vec3::new(side * 2.3, 7. + side, 3.6 - u * 11.) * u;
                let p = self.mouth + self.at.rotation * delta;
                let tip = self.at.rotation * Vec3::new(side * 0.36, 0.18, (u * 18.).cos() * 0.29);
                let r = 0.15 * (1. - ease(0.65, 1., u));
                s.rod(p, p + tip, (r, 0.035), 5, DARK, mark::SOLID, 0.03);
            }
        }
    }

    fn cigar(self, s: &mut Shape) {
        let t = self.play.t;
        let at = |z| self.at.transform_point(Vec3::Z * z);
        let heat = ease(0.76, 1.24, t) * (1. - ease(1.41, 1.92, t));
        let mut tube = |a, b, r, color, m| s.rod(at(a), at(b), (r, r), 16, color, m, 0.03);
        tube(0., 6.2, 0.72, Vec3::new(0.30, 0.09, 0.026), mark::SOLID);
        tube(1.2, 2.4, 0.76, HONEY, mark::GLOSS);
        tube(1.39, 2.21, 0.78, RED, mark::SOLID);
        tube(5.77, 6.4, 0.74, DARK, mark::SOLID);
        tube(6.20, 6.48, 0.76, Vec3::new(1.4, 0.16, 0.005) * (1. + heat * 3.), mark::SIGN);
        let ash = Vec3::new(0.27, 0.23, 0.19);
        tube(6.48, 6.73, 0.69, ash, mark::SOLID);
        for k in 0..9 {
            let v = Vec2::from_angle(k as f32 * 2.4) * (0.15 * (k as f32).sqrt());
            let p = self.at.transform_point(v.extend(6.71 + (k % 3) as f32 * 0.04));
            s.orb(p, Vec3::splat(0.29), 4, ash * (0.42 + (k % 4) as f32 * 0.24), mark::SOLID, 0.);
        }
        let smoke = Vec3::new(0.67, 0.72, 0.75);
        let trail = |u: f32| {
            let a = 9. * u - t * 3.7;
            let p = at(6.85) + Vec3::new(a.sin() * u, a.cos() * u * 0.6, u * 5.7);
            (p, (0.08 + 0.18 * u) * (1. - ease(0.68, 1., u)))
        };
        for k in 0..16 {
            let (a, r) = trail(k as f32 / 16.);
            let (b, end) = trail((k + 1) as f32 / 16.);
            s.rod(a, b, (r, end), 6, smoke, mark::SIGN, 0.);
        }
        // Два расходящихся кольца выдоха.
        for delay in [super::EXHALE, super::EXHALE + 0.35] {
            let u = (t - delay) / 1.3;
            if !(0. ..1.).contains(&u) {
                continue;
            }
            let center = self.mouth + self.forward * (1.6 + 10. * u) + Vec3::Z * (u * u * 5.);
            let ring = Transform::from_translation(center).looking_to(self.forward, Vec3::Z);
            hoop(s, ring, Vec2::splat(0.45 + u * 2.45), 0.33 * (1. - u), smoke);
        }
    }
}
