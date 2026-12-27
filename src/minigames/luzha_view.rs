//! Картинка «Лужи»: островок асфальта посреди залитого двора, в воде — дома, фонари и луна вверх ногами.
use std::f32::consts::{PI, TAU};

use bevy::{
    camera::visibility::NoFrustumCulling,
    mesh::MeshVertexBufferLayoutRef,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError},
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, Material2dPlugin},
};

use super::*;
use crate::{
    clay::doll::Blow,
    art::Art,
    flow::AppState,
    minigames::{
        balkon::{
            Prop,
            view::{Stage, Troupe, chance, cover, eyes, flip, leaf, part},
        },
        yard::{self, CREAM, INK, Painted, Scene, Sight, Yard, canvas, decal, fence, here, lawn, quarter, show},
    },
    space::{self, Lay, Light, Shape, Sheet3d, mark},
};

/// Вода чуть ниже асфальта.
const LEVEL: f32 = -1.2;
/// Забор вокруг двора: юго-запад и северо-восток.
const YARD: [Vec2; 2] = [Vec2::new(-206., -208.), Vec2::new(206., 150.)];
const LAMPS: [Vec2; 6] = [Vec2::new(-150., 52.), Vec2::new(150., 34.), Vec2::new(6., 124.), Vec2::new(-104., -128.), Vec2::new(112., -126.), Vec2::new(-190., 140.)];
/// Кусок асфальта, что помещается на лист: островок всегда внутри.
const TILE: (Vec2, Vec2) = (Vec2::new(0., -6.), Vec2::new(280., 210.));

impl Stage for Puddle {
    const GAME: Game = G;
    fn light(&self) -> Light {
        Light::new(LAMPS.map(|l| l.extend(92.)), Vec2::new(420., 1300.))
    }
    fn armed(&self, _i: usize) -> bool {
        false
    }
    fn aim(&self, _i: usize) -> Option<Vec3> {
        None
    }
    fn vel(&self, i: usize) -> Vec2 {
        self.face[i]
    }
    /// Поскользнулся сам: никто не толкал.
    fn fallen(&self, i: usize) -> Option<Blow> {
        self.out(i).then(Blow::default)
    }
    fn rides(&self) -> bool {
        true
    }
    /// Упал — качается на воде.
    fn lift(&self, i: usize) -> Vec3 {
        if self.out(i) { Vec3::Z * (LEVEL - 1.4 + 0.5 * (self.t * 1.9 + i as f32 * 1.7).sin()) } else { Vec3::ZERO }
    }
    fn tint(&self, i: usize) -> LinearRgba {
        if self.out(i) { LinearRgba::rgb(0.55, 0.74, 0.95) } else { LinearRgba::WHITE }
    }
}

impl Scene for Puddle {
    fn shot(&self, p: Vec2) -> (Vec3, Vec3) {
        // суша меньше — камера ближе
        let to = self.center.lerp(p, 0.35).extend(4.);
        (to + Vec3::new(0., -0.87, 0.5) * (62. + 1.35 * self.radius.max(20.)), to)
    }
    fn over(&self) -> bool {
        self.done_at.is_some()
    }
    fn best(&self) -> Option<usize> {
        self.out_at.iter().position(|o| o.is_none())
    }
    fn out(&self, i: usize) -> bool {
        self.out_at[i].is_some()
    }
    fn afloat(&self, i: usize) -> bool {
        self.out(i)
    }
}

/// Берег и круги на воде для шейдера: тот же `Pool`, что в `space.wesl`.
#[derive(ShaderType, Clone, Copy, Default)]
struct Pool {
    dry: Vec4,
    wave: Vec4,
    rings: [Vec4; 8],
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(super) struct Water {
    /// Асфальт: у берега видно дно.
    #[texture(0)]
    #[sampler(1)]
    image: Handle<Image>,
    #[uniform(2)]
    tint: LinearRgba,
    #[uniform(3)]
    light: Light,
    #[uniform(4)]
    pool: Pool,
}

impl Material2d for Water {
    fn fragment_shader() -> ShaderRef {
        space::shader()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
    fn specialize(_: &Material2dPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: Material2dKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(f) = &mut d.fragment {
            f.shader_defs.push("WATER".into());
        }
        Ok(())
    }
}

/// Что меняется каждый кадр: вода, листы с отражениями, островок и рисунки на нём.
#[derive(Resource, Clone)]
struct Pond {
    water: Handle<Water>,
    sheets: Vec<Handle<Sheet3d>>,
    land: Handle<Mesh>,
    chalk: Handle<Mesh>,
}

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Pond>();
}

pub(super) fn plugin(app: &mut App) {
    // Тест первого шага собирает сцену без RenderApp.
    #[cfg(test)]
    app.init_resource::<Assets<Water>>();
    // в мире-тени (net::shadow) рисовать нечем
    if app.get_sub_app(bevy::render::RenderApp).is_some() {
        app.add_plugins(Material2dPlugin::<Water>::default());
        app.add_systems(Update, warm.run_if(in_state(AppState::Menu).and_then(bevy::time::common_conditions::once_after_delay(std::time::Duration::from_millis(500)))));
    }
    yard::plugin::<Puddle, _>(app, paint);
}

/// Шейдер воды браузер собирает при первом показе, и карточка правил замирала бы. Собираем в меню, где ничего
/// не движется: точка нулевого размера. На заставке нельзя: меню открывалось бы на столько же позже.
fn warm(mut commands: Commands, art: Res<Art>, mut meshes: ResMut<Assets<Mesh>>, mut waters: ResMut<Assets<Water>>) {
    let water = waters.add(Water { image: art.soft_shadow.clone(), tint: LinearRgba::WHITE, light: default(), pool: default() });
    commands.spawn((Mesh2d(meshes.add(canvas().mesh())), MeshMaterial2d(water), NoFrustumCulling, DespawnOnExit(AppState::Menu)));
}

/// Всё, что стоит в воде, и то же самое вверх ногами под ней.
fn scenery() -> Shape {
    let mut yard = Shape::new(leaf::LEAF);
    let s = &mut yard;
    let [a, b] = YARD;
    for (p, q) in [(Vec2::new(a.x, b.y), b), (b, Vec2::new(b.x, a.y)), (Vec2::new(b.x, a.y), a), (a, Vec2::new(a.x, b.y))] {
        fence(s, p, q);
    }
    quarter(s, a, b);
    for at in LAMPS {
        s.board(at.extend(0.), Vec3::new(24., 1.4, 58.), 0., if at.x < 0. { leaf::LAMP } else { flip(leaf::LAMP) }, 1.1);
    }
    // площадку затопило
    for (x, y, w, h, yaw, c) in [(-84., 116., 60., 42., 0.12, leaf::SLIDE), (70., 114., 60., 40., -0.1, leaf::SWING), (-140., 100., 30., 37., 0.2, leaf::ROCKET), (138., 92., 40., 27., -0.2, leaf::MUSHROOM), (-172., -62., 40., 23., 1.2, leaf::BENCH), (20., -176., 40., 23., PI, leaf::BENCH)] {
        s.board(Vec3::new(x, y, 0.), Vec3::new(w, 2.4, h), yaw, c, 1.1);
    }
    cover(s, Prop::Car, Vec2::new(172., -46.));
    cover(s, Prop::Tires, Vec2::new(-56., -150.));
    cover(s, Prop::Bins, Vec2::new(-176., 8.));
    s.turn(0, Vec3::Z * LEVEL, 0.);
    s.mirror(0, LEVEL);
    lawn(s, a, b, LEVEL + 0.1);
    yard
}

pub(super) fn setup(mut y: Yard, pud: Res<Puddle>, mut waters: ResMut<Assets<Water>>) {
    let leaves = y.enter();
    let light = pud.light();
    let wet = light.water(LEVEL, 0.);
    let (_, yard) = y.build(G, scenery(), &leaves.0, wet, Lay::Whole);
    let mut heaven = Shape::new(Vec2::ONE);
    heaven.sky();
    heaven.deep_sky();
    let (_, heaven) = y.build(G, heaven, &leaves.1, wet, Lay::Solid);
    let (land, _) = y.build(G, island(&pud), &leaves.1, light, Lay::Solid);
    let (chalk, _) = y.build(G, chalks(&pud), &leaves.0, light, Lay::Cut);
    let bits = y.paint(G, canvas(), wet);

    let [a, b] = YARD;
    let mut plane = Shape::new(Vec2::ONE);
    plane.quad([Vec3::new(a.x, b.y, 0.), b.extend(0.), Vec3::new(b.x, a.y, 0.), a.extend(0.)], [0.; 4], Vec3::ONE);
    let water = waters.add(Water { image: leaves.1, tint: LinearRgba::WHITE, light, pool: default() });
    let mesh = y.meshes.add(plane.mesh());
    y.commands.spawn((Mesh2d(mesh), MeshMaterial2d(water.clone()), Transform::from_xyz(0., 0., LEVEL), NoFrustumCulling, DespawnOnExit(G)));
    y.commands.insert_resource(Pond { water, sheets: vec![yard, heaven, bits], land, chalk });

    let n = y.roster.len();
    for i in 0..n {
        y.critter(G, i, camp(pud.center, i, n), Pl::new(i, pud.face[i]), None);
    }
    y.faces(G);
}

/// Точка берега острова `(c, r)` под углом `a`, отступ `inset` от края внутрь.
fn rim(pud: &Puddle, (c, r): (Vec2, f32), a: f32, inset: f32) -> Vec2 {
    c + Vec2::from_angle(a) * Vec2::new(ASPECT, 1.) * (r * pud.wobble(a, pud.t) - inset).max(0.)
}

/// Островок: сухая середина, к воде асфальт всё мокрее, по краю — обрыв до воды.
fn island(pud: &Puddle) -> Shape {
    const N: usize = 144;
    let mut s = Shape::new(TILE.1);
    // по кругу: куда, сколько до берега и насколько рвётся мокрая кромка
    let round: Vec<(Vec2, f32, f32)> = (0..=N)
        .map(|k| (k % N) as f32 * TAU / N as f32)
        .map(|a| (Vec2::from_angle(a) * Vec2::new(ASPECT, 1.), pud.radius * pud.wobble(a, pud.t), 1. + 0.32 * (7. * a + pud.phases[1]).sin() + 0.2 * (17. * a + pud.phases[0]).sin()))
        .collect();
    let rings = [(1e3, 0., Vec3::ONE), (10., 0., Vec3::new(0.62, 0.70, 0.74)), (5.2, 0., Vec3::new(0.36, 0.45, 0.50)), (1.6, 0., Vec3::new(0.16, 0.21, 0.24)), (0., 0., Vec3::splat(0.05)), (-0.7, LEVEL, Vec3::ONE)];
    for k in round.windows(2) {
        for w in rings.windows(2) {
            let p = |(dir, far, torn): (Vec2, f32, f32), (inset, z, _): (f32, f32, Vec3)| (pud.center + dir * (far - inset * if inset > 0. { torn } else { 1. }).max(0.)).extend(z);
            let v = [p(k[0], w[0]), p(k[1], w[0]), p(k[1], w[1]), p(k[0], w[1])];
            let uv = v.map(|p| (p.truncate() - TILE.0) * Vec2::new(1., -1.) + TILE.1 * 0.5);
            s.skin(v, uv, Vec3::Z, w[0].2, 1.);
        }
    }
    s
}

/// Мел, люк и заплаты на островке: что затопило, того уже не видно.
fn chalks(pud: &Puddle) -> Shape {
    let mut s = Shape::new(leaf::LEAF);
    decal(&mut s, Vec2::ZERO, Vec2::ZERO, 0., -900., [0.; 4]);
    for (at, size, turn, cut) in [
        (Vec2::new(-52., -2.), Vec2::new(18., 48.), 0.5, leaf::HOPSCOTCH),
        (Vec2::new(46., 22.), Vec2::new(34., 26.), -0.14, leaf::CHALK),
        (Vec2::new(4., -44.), Vec2::new(46., 30.), 0.2, leaf::PATCH),
        (Vec2::new(10., 6.), Vec2::splat(11.), 0.3, leaf::HATCH),
        (Vec2::new(-20., 44.), Vec2::new(40., 28.), -0.3, leaf::PATCH),
        (Vec2::new(78., -26.), Vec2::new(18., 48.), 1.2, leaf::HOPSCOTCH),
    ] {
        let n = (size / 4.).ceil();
        for (i, j) in (0..n.x as usize).flat_map(|i| (0..n.y as usize).map(move |j| (i as f32, j as f32))) {
            let c = at + Vec2::from_angle(turn).rotate((Vec2::new(i + 0.5, n.y - j - 0.5) / n - 0.5) * size);
            if pud.water(c) < -4.5 {
                decal(&mut s, c, size / n, turn, 0.14, part(cut, (i / n.x, (i + 1.) / n.x), (j / n.y, (j + 1.) / n.y)));
            }
        }
    }
    s
}

fn duck(s: &mut Shape, at: Vec3, yaw: f32, nod: f32) {
    let from = s.len();
    let yellow = Vec3::new(1., 0.62, 0.05);
    s.orb(Vec3::new(0., 0., 1.4), Vec3::new(4., 3., 2.4), 7, yellow, mark::GLOSS, 0.4);
    s.orb(Vec3::new(-3.6, 0., 2.6), Vec3::new(1.5, 1.3, 1.), 5, yellow, mark::GLOSS, 0.35);
    s.orb(Vec3::new(2.2 + nod, 0., 5.2), Vec3::splat(2.15), 7, yellow, mark::GLOSS, 0.4);
    s.orb(Vec3::new(4.5 + nod, 0., 4.8), Vec3::new(1.2, 1.1, 0.55), 5, Vec3::new(1., 0.2, 0.03), mark::GLOSS, 0.3);
    for y in [-1.2, 1.2] {
        s.orb(Vec3::new(3.6 + nod, y, 5.9), Vec3::splat(0.42), 4, INK, mark::GLOSS, 0.);
    }
    s.turn(from, at, yaw);
}

/// Бумажный кораблик.
fn boat(s: &mut Shape, at: Vec3, yaw: f32, color: Vec3) {
    let from = s.len();
    let uv = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
    for y in [-1., 1.] {
        // борта высокие, нос и корма задраны; посередине — складка домиком
        let (top, keel) = (Vec3::new(0., y * 3.4, 3.4), Vec3::new(0., y * 1.7, -0.4));
        for x in [-1., 1.] {
            s.skin([Vec3::new(x * 8.4, 0., 5.2), top, keel, Vec3::new(x * 4.8, 0., -0.4)], uv, Vec3::new(x * 0.2, y, -0.3), color, mark::SOLID);
            s.skin([Vec3::new(x * 3., 0., 3.), Vec3::new(0., 0., 8.4), Vec3::new(0., 0., 8.4), Vec3::new(0., y * 2.4, 3.)], uv, Vec3::new(x * 0.3, y, 0.2), color, mark::SOLID);
            // дно внутри: сверху кораблик не дырявый
            s.skin([Vec3::new(x * 8.4, 0., 5.2), top, Vec3::new(0., 0., 1.8), Vec3::new(0., 0., 1.8)], uv, Vec3::Z, color * 0.5, mark::SOLID);
        }
    }
    s.outline(from, 0.4);
    s.turn(from, at, yaw);
}

#[allow(clippy::too_many_arguments)]
fn paint(
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    pud: Res<Puddle>,
    (pond, sight, troupe): (Res<Pond>, Res<Sight>, Res<Troupe>),
    mut bits: ResMut<Bits>,
    critters: Query<(&Critter, &Transform), Without<Camera2d>>,
    cams: Query<&Transform, With<Camera2d>>,
    canvases: Query<&Mesh2d, With<Painted>>,
    (mut meshes, mut sheets, mut waters): (ResMut<Assets<Mesh>>, ResMut<Assets<Sheet3d>>, ResMut<Assets<Water>>),
) {
    let Ok(cam) = cams.single() else { return };
    let (t, dt) = (pud.t, time.delta_secs());
    bits.step(dt, |p| pud.water(p) > 0.);
    let _ = meshes.insert(pond.land.id(), island(&pud).mesh());
    let _ = meshes.insert(pond.chalk.id(), chalks(&pud).mesh());

    let mut s = canvas();
    // пунктиром — докуда дойдёт вода
    if pud.shrinking.is_some() || pud.warning(clock.elapsed) {
        let wide = 0.55 + 0.75 * (t * 7.).sin().abs();
        let next = (pud.to_c, pud.to_r);
        let n = (pud.to_r * 1.1).max(14.) as usize;
        for k in 0..n {
            let (a, b) = (k as f32 * TAU / n as f32, (k as f32 + 0.58) * TAU / n as f32);
            // линия, которую уже залило, не висит над водой
            if pud.water(rim(&pud, next, a, 0.)) > -2. {
                continue;
            }
            for (grow, z, color) in [(0.45, 0.2, INK), (0., 0.26, Vec3::new(1., 0.23, 0.05))] {
                let (a, b, w) = (a - grow * 0.03, b + grow * 0.03, wide + grow);
                let mid = (a + b) * 0.5;
                for (a, b) in [(a, mid), (mid, b)] {
                    let v = [rim(&pud, next, a, w), rim(&pud, next, b, w), rim(&pud, next, b, -w), rim(&pud, next, a, -w)].map(|p| p.extend(z));
                    s.skin(v, [Vec2::ZERO; 4], Vec3::Z, color, mark::HELD);
                }
            }
        }
    }
    // уточки и кораблики подплывают к берегу вслед за водой
    let from = s.len();
    for k in 0..9 {
        let (a0, far) = (chance(k, 1, 0.) * TAU, 15. + 34. * chance(k, 2, 0.));
        let way = if k % 2 == 0 { 1. } else { -1. };
        let at = |t: f32| rim(&pud, (pud.center, pud.radius), a0 + way * t * 0.022, -far - 5. * (t * 0.3 + a0).sin()).clamp(YARD[0] + 14., YARD[1] - 14.);
        let (p, q) = (at(t), at(t + 0.6));
        let yaw = (q - p).to_angle() + 0.3 * (t * 0.7 + a0).sin();
        let z = LEVEL + 0.35 * (t * 1.6 + a0).sin();
        if k % 3 == 1 {
            boat(&mut s, p.extend(z - 0.2), yaw, [CREAM, Vec3::new(0.70, 0.80, 0.82), Vec3::new(0.88, 0.42, 0.24)][k / 3]);
        } else {
            duck(&mut s, p.extend(z), yaw, 0.25 * (t * 3. + a0).sin());
        }
    }
    s.mirror(from, LEVEL);
    let me = eyes(&roster);
    for (c, tf) in &critters {
        let p = tf.translation.truncate();
        // от плавающего расходятся круги
        let beat = |t: f32| (t * 0.45 + c.player as f32 * 0.37).floor();
        if pud.out(c.player) && beat(t) != beat(t - dt) && bits.rings.len() < 6 {
            bits.ring(p, 0.5);
        }
        if c.player == me {
            here(&mut s, &*pud, &sight, &troupe, me, tf.translation, time.elapsed_secs());
        }
    }
    bits.draw(&mut s, cam);
    show(s, &mut meshes, &canvases);

    let wet = pud.light().water(LEVEL, t);
    for h in &pond.sheets {
        if let Some(mut m) = sheets.get_mut(h) {
            m.light = wet;
        }
    }
    if let Some(mut w) = waters.get_mut(&pond.water) {
        let rise = pud.shrinking.map_or(0., |k| (k * PI).sin());
        w.pool = Pool { dry: Vec4::new(pud.center.x, pud.center.y, pud.radius, t), wave: Vec4::new(pud.phases[0], pud.phases[1], pud.phases[2], rise), rings: default() };
        for (to, r) in w.pool.rings.iter_mut().zip(&bits.rings) {
            *to = *r;
        }
    }
}
