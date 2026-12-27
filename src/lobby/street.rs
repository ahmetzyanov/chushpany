//! Один двор для окна подвала, лестницы, выезда и открытых ярусов.
use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;

use super::{LobbySim, plan::*};
use crate::{
    minigames::balkon::view::{house, lay, leaf, tree},
    space::{Light, Shape, mark},
};

const POSTS: [Vec3; 8] = [
    Vec3::new(127., 78., 36.), Vec3::new(162., -76., 31.),
    Vec3::new(-1410., 52., 0.), Vec3::new(-1400., -154., 0.),
    Vec3::new(-480., 430., 0.), Vec3::new(-990., 430., 0.),
    Vec3::new(-390., -791., 0.), Vec3::new(-910., -791., 0.),
];

pub fn light() -> Light {
    Light::new(POSTS.map(|p| p.with_z(135.)), Vec2::new(690., 2550.))
}

pub fn fixed() -> Shape {
    let mut s = Shape::new(leaf::LEAF);
    s.sky();
    let slabs = |s: &mut Shape, x, y, z, shade| lay(s, x, y, z, leaf::SLABS, Vec2::new(105., 70.), shade);
    slabs(&mut s, (-2300., 1200.), (-1750., 1480.), -1., 0.54);
    let west = PARK.min.x;
    slabs(&mut s, (west - 106., west), (RAMP.0, RAMP.1), 0., 0.88);
    slabs(&mut s, (west - 300., west - 206.), (-900., 600.), 1., 0.94);
    slabs(&mut s, (90., 191.), (-350., 50.), 30., 0.84);
    // левее лестницы за стеной — отражение подвала (`room::BEHIND`), там двора нет
    slabs(&mut s, (super::room::BEHIND.max.x, 191.), (50., 375.), 36., 0.94);
    slabs(&mut s, (191., 520.), (-490., 560.), 29., 0.51);
    for i in -14..=11 {
        let y = i as f32 * 62.;
        for (x, z) in [(west - 156., -0.7), (242., 29.3)] {
            s.bar(&Transform::from_xyz(x, y, z), Vec3::new(1.8, 28., 0.1), Vec3::splat(0.35), mark::CAST, 0.);
        }
    }
    // Взгляд из подвала проходит сквозь ближайшие ветки к окнам домов.
    for (x, y, h) in [(139., 32., 82.), (205., -84., 111.), (29., 137., 127.), (161., 140., 92.),
        (-1435., 103., 120.), (-1549., -83., 106.), (-1570., 24., 137.), (-1528., 214., 85.)] {
        let from = s.len();
        tree(&mut s, Vec2::new(x, y), h, x + y, 7);
        if x > 0. { s.turn(from, Vec3::Z * 30., 0.); }
    }
    for i in 0..5 {
        let x = -1650. + i as f32 * 465.;
        for (side, y, yaw) in [(1., 670., 0.), (-1., -1040., PI)] {
            let n = [9, 6, 12, 5, 10][i];
            house(&mut s, Vec2::new(x, y + side * (i % 2) as f32 * 95.), (9, 95.), yaw, n, 0.92);
            house(&mut s, Vec2::new(x + 210., y + side * 380.), (8, 90.), yaw, 22 - n, 0.7);
            tree(&mut s, Vec2::new(x + 30., y - side * 199.), 128., x, 6);
            tree(&mut s, Vec2::new(x + 141., y - side * 162.), 93., y, 6);
        }
    }
    for i in 0..3 {
        let y = -735. + i as f32 * 485.;
        house(&mut s, Vec2::new(-1715., y), (11, 98.), FRAC_PI_2, [12, 8, 13][i], 1.);
        house(&mut s, Vec2::new(-2050., y + 201.), (10, 95.), FRAC_PI_2, 17, 0.76);
        house(&mut s, Vec2::new(411., y + 105.), (10, 99.), -FRAC_PI_2, [9, 12, 7][i], 1.);
        house(&mut s, Vec2::new(824., y + 328.), (12, 93.), -FRAC_PI_2, 16, 0.82);
    }
    for at in POSTS {
        s.board(at, Vec3::new(32., 1.8, 80.), if at.x < west { FRAC_PI_2 } else { 0. }, leaf::LAMP, 1.2);
    }
    // Провода с провисом между фонарями.
    for [a, b] in [[POSTS[2], POSTS[3]], [POSTS[0], POSTS[1]], [POSTS[4], POSTS[5]], [POSTS[6], POSTS[7]]] {
        for h in [65., 68.] {
            let point = |i| {
                let t = i as f32 / 12.;
                a.lerp(b, t) + Vec3::Z * (h - 31. * t * (1. - t))
            };
            for i in 0..12 { s.rod(point(i), point(i + 1), (0.25, 0.25), 4, Vec3::splat(0.02), mark::SOLID, 0.); }
        }
    }
    s
}

#[derive(Component)]
pub(super) struct Passing(pub usize);

/// За шлагбаумом машины идут в обе стороны, из окна видна другая улица.
pub(super) fn traffic(sim: Res<LobbySim>, mut cars: Query<(&Passing, &mut Transform)>) {
    for (Passing(i), mut tf) in &mut cars {
        let side = if i % 2 == 0 { 1. } else { -1. };
        let (x, z) = if *i < 4 { (PARK.min.x - 156., -1.) } else { (242., 29.) };
        let y = (sim.clock * (100. + *i as f32 * 7.) + *i as f32 * 451.).rem_euclid(1760.) - 880.;
        *tf = Transform::from_xyz(x + side * 23., y * side, z).with_rotation(Quat::from_rotation_z(side * FRAC_PI_2)).with_scale(Vec3::splat(1.25));
    }
}
