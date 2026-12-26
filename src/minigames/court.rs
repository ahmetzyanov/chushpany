//! Двор у подъезда и спортивная площадка. У ближней кромки оставляем место боковой камере.
use bevy::prelude::*;
use super::{
    Game,
    balkon::{Prop, view::{cover, hedge, house, lay, leaf, tree}},
    yard::{Yard, decal, fence, lawn, quarter},
};
use crate::{palette, space::{Lay, Light, Shape}};

pub(super) const TEAM: [Color; 2] = [palette::PLAYER_COLORS[8], palette::RED];
const LAMPS: [Vec2; 4] = [Vec2::new(-141., 21.), Vec2::new(141., 21.), Vec2::new(-75., -115.), Vec2::new(75., -115.)];

pub(super) fn light() -> Light {
    Light::new(LAMPS.map(|p| p.extend(102.)).into_iter().chain([
        Vec3::new(0., 51., 95.), Vec3::new(0., -48., 112.), Vec3::new(-110., -52., 98.), Vec3::new(110., -52., 98.)
    ]), Vec2::new(355., 1100.))
}

pub(super) fn build(y: &mut Yard, game: Game, fixed: Shape) -> Handle<crate::space::Sheet3d> {
    let leaves = y.enter();
    let (a, b) = (Vec2::new(-210., -162.), Vec2::new(210., 82.));
    let mut ground = Shape::new(Vec2::ONE);
    lay(&mut ground, (a.x, b.x), (a.y, b.y), 0., [0., 0., 1., 1.], Vec2::new(280., 210.), 1.);
    ground.sky();
    y.build(game, ground, &leaves.1, light(), Lay::Solid);
    let mut s = Shape::new(leaf::LEAF);
    lawn(&mut s, a, b, 0.);
    quarter(&mut s, a, b);
    for (p, q) in [(a, Vec2::new(a.x, b.y)), (b, Vec2::new(b.x, a.y)), (Vec2::new(b.x, a.y), a)] {
        fence(&mut s, p, q);
    }
    house(&mut s, Vec2::new(0., b.y + 40.), (9, 80.), 0., 5, 1.);
    lay(&mut s, (a.x, b.x), (42., b.y), 0.06, leaf::SLABS, Vec2::new(48., 32.), 1.);
    for side in [-1., 1.] {
        tree(&mut s, Vec2::new(side * 170., 32.), 84., side * 3.7, 9);
        hedge(&mut s, Vec3::new(side * 84., 66., 0.), Vec3::new(55., 8., 16.), 0.);
        for x in [49., 101.].into_iter().filter(|&x| game != Game::Palych || x > 90.) {
            s.board(Vec3::new(side * x, 45., 0.), Vec3::new(40., 5., 23.), 0., leaf::BENCH, 1.);
        }
    }
    for p in LAMPS.into_iter().filter(|p| p.y > 0.) {
        s.board(p.extend(0.), Vec3::new(24., 1.4, 58.), 0., leaf::LAMP, 1.1);
    }
    let things = [(Prop::Car, Vec2::new(-182., -61.)), (Prop::Bins, Vec2::new(182., -26.))];
    for (prop, at) in things {
        cover(&mut s, prop, at);
    }
    decal(&mut s, Vec2::new(-89., 14.), Vec2::new(18., 48.), -0.23, 0.1, leaf::HOPSCOTCH);
    decal(&mut s, Vec2::new(114., -109.), Vec2::splat(13.), 0., 0.1, leaf::HATCH);
    decal(&mut s, Vec2::new(56., 12.), Vec2::new(27., 21.), 0.24, 0.1, leaf::CHALK);
    y.build(game, s, &leaves.0, light(), Lay::Whole);
    y.shade(game, [a, b], things.map(|(p, at)| (at, p.size())), &LAMPS.map(|p| (p, 0.4)));
    y.paint(game, fixed, light())
}

/// Полоса краски на асфальте.
pub(super) fn line(s: &mut Shape, a: Vec2, b: Vec2, wide: f32, color: Vec3) {
    let d = (b - a).normalize().perp() * (wide * 0.5);
    s.plain([a - d, a + d, b + d, b - d].map(|p| p.extend(0.12)), color);
}
