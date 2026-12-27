//! Картинка «Зелёнки»: ночной квартал, светло только вокруг меня, за углом — тень. В середине лопается пузырёк,
//! зелёные протягивают лапы, капают и оставляют следы; кто позеленел сам, видит всё зелёным.
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::*;
use crate::{
    clay::{self, Clay},
    minigames::{
        balkon::{
            Prop,
            view::{Skin, Stage, Troupe, chance, cover, eyes, flip, house, lay, leaf, smooth, tree},
        },
        on_screen,
        paintball::{Kind, Thing, view::raise},
        yard::{self, Bits, CREAM, INK, Painted, STEEL, Scene, Sight, Yard, canvas, decal, fence, here, lawn, show},
    },
    space::{Cut, LOOKS, Lay, Light, Shape, Sheet3d, mark},
};

const LIME: Vec3 = Vec3::new(0.22, 1., 0.05);
const GOO: Vec3 = Vec3::new(0.035, 0.44, 0.045);
/// Свет гаснет чуть дальше, чем видно чушпанов.
const LAMP: f32 = SIGHT + 16.;
/// Фонари вдоль забора: место и куда свешены.
#[rustfmt::skip]
const LAMPS: [(Vec2, Vec2); 12] = [
    (Vec2::new(-460., 1.), Vec2::NEG_Y), (Vec2::new(-155., 1.), Vec2::NEG_Y), (Vec2::new(155., 1.), Vec2::NEG_Y), (Vec2::new(460., 1.), Vec2::NEG_Y),
    (Vec2::new(-310., -1.), Vec2::Y), (Vec2::new(0., -1.), Vec2::Y), (Vec2::new(310., -1.), Vec2::Y), (Vec2::new(520., -1.), Vec2::Y),
    (Vec2::new(-1., -110.), Vec2::X), (Vec2::new(-1., 110.), Vec2::X), (Vec2::new(1., -110.), Vec2::NEG_X), (Vec2::new(1., 110.), Vec2::NEG_X),
];
fn lamp((at, to): (Vec2, Vec2)) -> Vec2 {
    (if to.y != 0. { Vec2::new(at.x, at.y * EDGE.y) } else { Vec2::new(at.x * EDGE.x, at.y) }) + to * 11.
}

impl Stage for Arena {
    const GAME: Game = G;
    fn light(&self) -> Light {
        let shops = self.things.iter().filter(|t| matches!(t.kind, Kind::Prop(Prop::Kiosk) | Kind::Boiler)).map(|t| t.at.extend(74.));
        Light::new(LAMPS.map(|l| lamp(l).extend(96.)).into_iter().chain([Vec3::new(0., 0., 92.)]).chain(shops).take(24), Vec2::new(430., 1300.))
    }
    fn armed(&self, _i: usize) -> bool {
        false
    }
    fn aim(&self, _i: usize) -> Option<Vec3> {
        None
    }
    /// Зелёный бежит, вытянув лапы.
    fn carries(&self, i: usize) -> Option<(usize, f32)> {
        let p = &self.players[i];
        (p.zombie && p.sick > 1. && !self.end.over()).then_some((clay::PUSH, 0.33))
    }
    fn vel(&self, i: usize) -> Vec2 {
        self.players[i].face
    }
    fn tint(&self, i: usize) -> LinearRgba {
        let p = &self.players[i];
        let k = if p.zombie { smooth((p.sick - 0.1) / 0.4) } else { 0. };
        LinearRgba::rgb(1. - 0.62 * k, 1. + 0.45 * k, 1. - 0.74 * k)
    }
}

impl Scene for Arena {
    const CRAMPED: bool = true;
    /// Круче, чем в других дворах: стена не прячет того, кто за ней.
    fn shot(&self, p: Vec2) -> (Vec3, Vec3) {
        let far = EDGE - Vec2::new(120., 62.);
        let to = p.clamp(-far, far).extend(6.);
        (to + yard::over_walls(p, 1.6, self.walls.iter().map(|w| (w.rect, Kind::of(w.cell).1))) * 186., to)
    }
    fn over(&self) -> bool {
        self.end.over()
    }
    fn best(&self) -> Option<usize> {
        (0..self.players.len()).find(|&i| self.wins(i))
    }
    fn green(&self, i: usize) -> bool {
        self.players[i].zombie
    }
}

/// Клякса или след: где, размер, сколько ещё живёт, зерно.
#[derive(Clone)]
struct Blot(Vec2, f32, f32, f32);

/// Что видит этот экран: на игру не влияет.
#[derive(Resource, Clone, Default)]
struct Look {
    sheets: Vec<Handle<Sheet3d>>,
    blots: Vec<Blot>,
    /// По каждому: зелёный ли уже был и где оставил последний след.
    seen: Vec<(bool, Vec2)>,
    /// Пузырёк лопнул; докуда виден двор — после звонка весь.
    burst: bool,
    far: f32,
    left: bool,
}

/// Зелёнка, что течёт по экрану, когда облили меня.
#[derive(Component, Clone)]
struct Splash;
/// Капля под мордой: столько он заразил.
#[derive(Component, Clone)]
struct Pip(usize, u32);

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Look>();
    r.comp::<Splash>();
    r.comp::<Pip>();
}

pub(super) fn plugin(app: &mut App) {
    yard::plugin::<Arena, _>(app, paint);
    app.add_systems(EachFrame, screen.run_if(on_screen(G)));
}

// ---------------------------------------------------------------- квартал

fn scenery(things: &[Thing]) -> Shape {
    let mut yard = Shape::new(leaf::LEAF);
    let s = &mut yard;
    let e = EDGE + 2.;
    things.iter().for_each(|t| raise(s, t));
    for (a, b) in [(Vec2::new(-e.x, e.y), e), (-e, Vec2::new(e.x, -e.y)), (-e, Vec2::new(-e.x, e.y)), (Vec2::new(e.x, -e.y), e)] {
        fence(s, a, b);
    }
    lawn(s, -e - 1.5, e + 1.5, 0.1);
    for l in LAMPS {
        s.board((lamp(l) - l.1 * 3.).extend(0.), Vec3::new(24., 1.4, 58.), l.1.to_angle(), leaf::LAMP, 1.1);
    }
    // за забором деревья и дома; на юге — только низкое: оттуда смотрит камера
    for i in 0..13 {
        let x = (i as f32 - 6.) * 94. + chance(i, 3, 1.) * 34.;
        tree(s, Vec2::new(x, e.y + 36. + chance(i, 1, 1.) * 18.), 70. + chance(i, 2, 1.) * 34., i as f32 * 1.3, 10);
        if i % 3 == 0 {
            cover(s, [Prop::Garage, Prop::Bins, Prop::Garage, Prop::Kiosk, Prop::Crates][i / 3], Vec2::new(x, -e.y - 34.));
        }
    }
    for x in [-440., 0., 440.] {
        house(s, Vec2::new(x, e.y + 136.), (9, 80.), 0., 5, 1.);
        house(s, Vec2::new(x + 60., -e.y - 250.), (9, 80.), PI, 5, 0.88);
        house(s, Vec2::new(x - 170., e.y + 390.), (9, 90.), 0., 9 + (x > 0.) as usize * 3, 0.8);
    }
    for side in [-1., 1.] {
        for i in 0..5 {
            tree(s, Vec2::new(side * (e.x + 40.), (i as f32 - 1.6) * 112. + side * 20.), 70. + chance(i, 5, side) * 26., i as f32 * 2.1 + side, 10);
        }
        for y in [-190., 190.] {
            house(s, Vec2::new(side * (e.x + 136.), y), (9, 80.), -side * FRAC_PI_2, 5, 0.9);
        }
    }
    // мел, люки и заплаты там, где ничего не стоит
    let decals = [(leaf::HOPSCOTCH, Vec2::new(18., 48.)), (leaf::HATCH, Vec2::splat(11.)), (leaf::PATCH, Vec2::new(46., 30.)), (leaf::CHALK, Vec2::new(34., 26.)), (flip(leaf::PATCH), Vec2::new(30., 44.))];
    for i in 0..90 {
        let (cut, size) = decals[i % decals.len()];
        let at = (Vec2::new(chance(i, 7, 1.), chance(i, 9, 2.)) - 0.5) * 2. * (EDGE - 30.);
        if at.length() > 34. && things.iter().all(|t| t.at.distance(at) > 24. + size.max_element() * 0.6) {
            decal(s, at, size, chance(i, 11, 3.) * TAU, 0.1 + i as f32 * 0.001, cut);
        }
    }
    yard
}

pub(super) fn setup(mut y: Yard, arena: Res<Arena>) {
    let leaves = y.enter();
    let light = arena.light();
    let mut sheets = vec![y.build(G, scenery(&arena.things), &leaves.0, light, Lay::Whole).1];
    let mut ground = Shape::new(Vec2::ONE);
    lay(&mut ground, (-EDGE.x - 4., EDGE.x + 4.), (-EDGE.y - 4., EDGE.y + 4.), 0., [0., 0., 1., 1.] as Cut, Vec2::new(280., 210.), 1.);
    ground.sky();
    sheets.push(y.build(G, ground, &leaves.1, light, Lay::Solid).1);
    let tall = arena.walls.iter().map(|w| (w.rect.center(), w.rect.size().extend(Kind::of(w.cell).1)));
    y.shade(G, [-EDGE, EDGE], tall, &[]);
    sheets.push(y.paint(G, canvas(), light));
    let seen = arena.players.iter().map(|p| (p.zombie, p.pos)).collect();
    y.commands.insert_resource(Look { sheets, seen, far: 620., ..default() });
    for (i, p) in arena.players.iter().enumerate() {
        y.critter(G, i, p.pos, (), None);
    }
    y.faces(G);

    // под мордами — ряд капель, у каждого свой
    let row = |gap: f32| Node { position_type: PositionType::Absolute, width: Val::Percent(100.), top: Val::Px(134.), justify_content: JustifyContent::Center, column_gap: Val::Px(gap), ..default() };
    let n = arena.players.len();
    y.commands.spawn((row(7.), ZIndex(-1), DespawnOnExit(G))).with_children(|c| {
        for i in 0..n {
            c.spawn(Node { width: Val::Px(46.), flex_wrap: FlexWrap::Wrap, justify_content: JustifyContent::Center, column_gap: Val::Px(2.), row_gap: Val::Px(2.), ..default() }).with_children(|c| {
                for k in 0..n as u32 - 1 {
                    let dot = Node { width: Val::Px(14.), height: Val::Px(14.), border: UiRect::all(Val::Px(2.)), border_radius: BorderRadius::MAX, display: Display::None, ..default() };
                    c.spawn((Pip(i, k), dot, BackgroundColor(Color::srgb(0.45, 1., 0.25)), BorderColor::all(crate::palette::INK)));
                }
            });
        }
    });
    // кляксы по краям экрана с потёками вниз
    let spill = y.images.add(spill());
    let full = Node { position_type: PositionType::Absolute, width: Val::Percent(100.), height: Val::Percent(126.), ..default() };
    y.commands.spawn((Splash, ImageNode::new(spill).with_color(Color::NONE), full, ZIndex(-2), DespawnOnExit(G)));
}

/// Зелёнка на стекле: кляксы по краям экрана, от них тянутся капли; обводка тушью и блик.
fn spill() -> Image {
    const N: UVec2 = UVec2::new(480, 270);
    let drops: [_; 26] = std::array::from_fn(|k| {
        let [turn, out, r, long] = [1, 2, 3, 4].map(|j| chance(k, j, 0.7));
        let at = Vec2::from_angle((k as f32 + turn) * TAU / 26.) * Vec2::new(1.84, 1.06) * (0.8 + 0.3 * out);
        (at, 0.05 + 0.17 * r * r, 0.06 + 0.4 * long * long, turn * 9.)
    });
    let mut data = Vec::with_capacity((N.x * N.y * 4) as usize);
    for i in 0..N.x * N.y {
        let p = (Vec2::new((i % N.x) as f32, (i / N.x) as f32) + 0.5 - N.as_vec2() * 0.5) / (N.y as f32 * 0.5);
        // насколько внутри и насколько в стороне света
        let (mut deep, mut shine) = (-1f32, 0f32);
        for &(at, r, long, seed) in drops.iter().filter(|d| (d.0.x - p.x).abs() < d.1 * 1.35 + 0.05) {
            let end = at + Vec2::Y * (r + long);
            let stem = Vec2::new(at.x, p.y.clamp(at.y, end.y));
            // край кляксы неровный, а потёк от неё сужается к капле
            let a = (p - at).to_angle();
            let ragged = r * (1. + 0.13 * (a * 3. + seed).sin() + 0.1 * (a * 5. - seed * 2.).sin() + 0.07 * (a * 8. + seed).cos());
            let thin = r * (0.13 + 0.62 * (-7. * (p.y - at.y).max(0.) / (r + long)).exp());
            for (c, r, shiny) in [(at, ragged, true), (stem, thin, false), (end, 0.012 + r * 0.17, true)] {
                let d = r - p.distance(c);
                // соседние кляксы стекаются
                let near = (1. - (deep - d).abs() / 0.035).max(0.);
                deep = deep.max(d) + near * near * 0.009;
                if shiny && d > r * 0.1 && r > 0.02 {
                    shine = shine.max(smooth(1. - (p - c + Vec2::new(0.42, 0.46) * r).length() / (r * 0.3)));
                }
            }
        }
        let fill = smooth(deep * 90.);
        let rgb = Vec3::new(8., 12., 10.).lerp(Vec3::new(24., 142., 44.).lerp(Vec3::new(190., 255., 150.), shine), fill);
        data.extend([rgb.x as u8, rgb.y as u8, rgb.z as u8, (smooth((deep + 0.016) * 110.) * 255.) as u8]);
    }
    let mut image = crate::art::rgba_image(N.x, N.y, data);
    image.sampler = bevy::image::ImageSampler::linear();
    image
}

// ---------------------------------------------------------------- лепка

/// Пузырёк аптечной зелёнки с крестом: `t` — часы, `fuss` 0..1 — как сильно его трясёт.
fn bottle(s: &mut Shape, t: f32, fuss: f32) {
    let beat = (t * TAU).cos().max(0.).powi(6) * 0.08 * (1. + fuss);
    let sway = Quat::from_euler(EulerRot::XYZ, (t * 31.).sin() * 0.09 * fuss, (t * 27.).cos() * 0.09 * fuss, t * 0.4);
    let tf = Transform::from_xyz(0., 0., (t * 23.).sin().abs() * 1.6 * fuss).with_rotation(sway).with_scale(Vec3::new(1. + beat, 1. + beat, 1. - beat * 0.6) * 1.5);
    let v = |x: f32, y: f32| Vec2::new(x, y);
    s.lathe(&tf, &[v(0., 0.), v(6.6, 0.), v(7.2, 0.9), v(7.2, 13.), v(5.8, 16.), v(3., 17.6), v(3., 20.)], 20, GOO * 1.5, mark::GLOSS, 0.4);
    s.lathe(&tf, &[v(7.3, 3.2), v(7.3, 11.6)], 20, CREAM, mark::SOLID, 0.);
    let up = 1.4 * fuss * (t * 19.).sin().abs();
    s.lathe(&tf, &[v(0., 19.6 + up), v(3.7, 19.6 + up), v(3.7, 23.4 + up), v(0., 23.4 + up)], 14, STEEL * 1.4, mark::GLOSS, 0.4);
    for k in 0..4 {
        let side = tf * Transform::from_rotation(Quat::from_rotation_z(k as f32 * FRAC_PI_2)) * Transform::from_xyz(7.1, 0., 7.4);
        s.bar(&side, Vec3::new(0.9, 1.7, 5.4), LIME * 0.7, mark::HELD, 0.);
        s.bar(&side, Vec3::new(0.9, 5.4, 1.7), LIME * 0.7, mark::HELD, 0.);
    }
}

/// Плоская клякса с тушью под ней; большая — гладкая лужа с тёмным краем и бликом.
fn blot(s: &mut Shape, Blot(at, r, _, seed): &Blot, k: f32, z: f32) {
    let big = *r > 6.;
    let n = if big { 48 } else { 8 };
    let rim = |i: usize, part: f32, grow: f32| {
        let a = i as f32 / n as f32 * TAU;
        let wavy = 0.88 + 0.13 * (a * 3. + seed * 5.).sin() + 0.10 * (a * 5. - seed * 3.).sin() + 0.06 * (a * 9. + seed).sin();
        *at + Vec2::from_angle(a) * (r * k * part * if big { wavy } else { 1. } + grow)
    };
    let layers = [(1., if big { 0.7 } else { 0. }, INK), (1., 0., if big { GOO * 0.75 } else { GOO * 1.3 }), (0.88, 0., GOO * 1.3)];
    for (j, &(part, grow, color)) in layers.iter().take(if big { 3 } else { 2 }).enumerate() {
        let z = z + j as f32 * 0.05;
        for i in (0..n).step_by(2) {
            let q = [at.extend(z), rim(i, part, grow).extend(z), rim(i + 1, part, grow).extend(z), rim(i + 2, part, grow).extend(z)];
            s.skin(q, [Vec2::ZERO; 4], Vec3::Z, color, mark::SOLID);
        }
    }
    // блик дугой с той стороны, откуда свет, и точка за ней
    for i in if big { 15..23 } else { 0..0 } {
        let wide = |i: usize| if i > 21 { 0.05 } else { 0.07 * ((i - 15) as f32 / 6. * PI).sin().max(0.) };
        let q = [rim(i, 0.68 + wide(i), 0.), rim(i + 1, 0.68 + wide(i + 1), 0.), rim(i + 1, 0.68 - wide(i + 1), 0.), rim(i, 0.68 - wide(i), 0.)];
        if i != 21 {
            s.skin(q.map(|p| p.extend(z + 0.15)), [Vec2::ZERO; 4], Vec3::Z, Vec3::new(0.62, 1., 0.45), mark::SOLID);
        }
    }
}

/// Зелёный череп над головой: по нему зелёного не спутать с жабой.
fn skull(s: &mut Shape, cam: &Transform, at: Vec3, r: f32) {
    let (x, y, out) = (cam.right().as_vec3() * r, cam.up().as_vec3() * r, -cam.forward().as_vec3() * r);
    let jaw = Transform::from_translation(at - y * 0.85).with_rotation(cam.rotation);
    s.bar(&jaw, Vec3::new(1.15, 0.8, 1.) * r, LIME, mark::HELD, 0.3);
    s.orb(at, Vec3::splat(r), 6, LIME, mark::HELD, 0.4);
    for side in [-0.38, 0.38] {
        s.orb(at + x * side - y * 0.12 + out * 0.8, Vec3::splat(r * 0.29), 5, INK, mark::HELD, 0.);
    }
    for k in [-0.28, 0., 0.28] {
        s.bar(&Transform::from_translation(at + x * k - y * 1.05 + out * 0.5).with_rotation(cam.rotation), Vec3::new(0.09, 0.4, 0.1) * r, INK, mark::HELD, 0.);
    }
}

/// Стрелка к ближайшему чистому: три уголка бегут от ног.
fn hint(s: &mut Shape, at: Vec3, dir: Vec2, t: f32) {
    let side = dir.perp();
    for k in 0..3 {
        let far = 17. + k as f32 * 9. + (t * 3.).fract() * 3.;
        for (grow, z, color) in [(0.8, 0., INK), (0., 0.1, LIME)] {
            let p = |x: f32, y: f32| at + (dir * (far + x) + side * y).extend(z);
            for w in [-1., 1.] {
                s.skin([p(4. + grow * 1.4, 0.), p(-3. - grow, w * (7. + grow)), p(-6.5 - grow, w * (7. + grow)), p(-0.5 - grow, 0.)], [Vec2::ZERO; 4], Vec3::Z, color, mark::HELD);
            }
        }
    }
}

/// Во что упирается взгляд из `at` по кругу. Своя сторона стены светлая, тень — за дальней.
fn reach(walls: &[Wall], at: Vec2, far: f32) -> [Vec4; LOOKS / 4] {
    let near: Vec<_> = walls.iter().filter(|w| w.rect.inflate(far).contains(at)).cloned().collect();
    let look = |i: usize| match ray(&near, at, Vec2::from_angle(i as f32 / LOOKS as f32 * TAU) * far, 0.).1 {
        1. => 1e4,
        k => k * far,
    };
    std::array::from_fn(|i| Vec4::from_array(std::array::from_fn(|j| look(i * 4 + j))))
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn paint(
    prefs: Res<crate::settings::Settings>,
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    (arena, sight, troupe): (Res<Arena>, Res<Sight>, Res<Troupe>),
    (mut look, mut bits): (ResMut<Look>, ResMut<Bits>),
    (mut meshes, mut sheets, mut clays): (ResMut<Assets<Mesh>>, ResMut<Assets<Sheet3d>>, ResMut<Assets<Clay>>),
    critters: Query<(&Critter, &Transform), (Without<Camera2d>, Without<Skin>)>,
    mut cams: Single<&mut Transform, With<Camera2d>>,
    canvases: Query<&Mesh2d, With<Painted>>,
) {
    let (dt, now, t) = (time.delta_secs(), clock.elapsed, time.elapsed_secs());
    let me = eyes(&roster);
    let mine = &arena.players[me];
    let look = &mut *look;
    let Some(eye) = critters.iter().find(|c| c.0.player == me).map(|c| c.1.translation) else { return };

    // темнота сходится вокруг меня, а после звонка расступается
    let far = if arena.end.over() { 900. } else { LAMP };
    look.far += (far - look.far) * (1. - (-2.6 * dt).exp());
    let mut light = arena.light();
    let green = arena.tint(me).green - 1.;
    light.veil = Vec4::new(eye.x, eye.y, look.far, green / 0.45);
    // стены бросают тень, пока вокруг темно
    light.reach = if look.far < LAMP * 1.6 { reach(&arena.walls, eye.truncate(), LAMP * 1.6) } else { [Vec4::splat(1e4); LOOKS / 4] };
    yard::relight(light, &look.sheets, &troupe, &mut sheets, &mut clays);

    bits.step(dt, |_| false);
    let mut s = canvas();
    if now + EPS < SCATTER {
        bottle(&mut s, now, smooth(now / SCATTER));
    } else if !look.burst {
        look.burst = true;
        bits.goo(Vec3::Z * 16., 90, 1., GOO * 1.4);
        bits.chips(Vec3::Z * 14., 16, GOO * 2.);
        look.blots.push(Blot(Vec2::ZERO, 26., 1e4, 0.4));
        for k in 0..9 {
            let [a, b, c] = [1, 2, 3].map(|j| chance(k, j, 5.));
            look.blots.push(Blot(Vec2::from_angle((k as f32 + a) * 0.7) * (30. + 20. * b), 2.6 + 3. * c, 1e4, a));
        }
    }

    for (c, tf) in &critters {
        let (i, at) = (c.player, tf.translation.truncate());
        let p = &arena.players[i];
        let shown = c.anim != Anim::Hidden;
        let was = &mut look.seen[i];
        if p.zombie && !was.0 {
            *was = (true, at);
            look.blots.push(Blot(at, 13., 16., i as f32 + 0.3));
            for k in 0..5 {
                look.blots.push(Blot(at + Vec2::from_angle(k as f32 * 1.3 + i as f32) * (15. + 6. * chance(k, i, 1.)), 1.6 + 2. * chance(k, i, 2.), 16., 0.));
            }
            if shown {
                bits.goo(at.extend(20.), 34, 0.7, GOO * 1.4);
            }
        } else if p.zombie && was.1.distance(at) > 9. {
            // следы двойками: левая, правая
            let way = (at - was.1).normalize_or(Vec2::X);
            was.1 = at;
            look.left = !look.left;
            let side = way.perp() * if look.left { 2.6 } else { -2.6 };
            look.blots.push(Blot(at + side, 1.9, 5., way.to_angle()));
            look.blots.push(Blot(at + side + way * 2.4, 1.1, 5., way.to_angle()));
            if shown {
                bits.goo(at.extend(11.), 1, 0.16, GOO * 1.4);
            }
        }
        // первого облило прямо из пузырька
        if p.zombie && p.sick < 0.35 && now < SCATTER + HEADSTART {
            let k = p.sick / 0.35;
            let at = Vec3::Z * 16. + (tf.translation + Vec3::Z * 12. - Vec3::Z * 16.) * k + Vec3::Z * 34. * (k * PI).sin();
            s.orb(at, Vec3::splat(5.), 7, GOO * 1.7, mark::GLOSS, 0.4);
            bits.goo(at, 2, 0.15, GOO * 1.4);
        }
        if p.zombie && p.sick > 0.4 && shown && i != me && !arena.end.over() {
            skull(&mut s, &cams, tf.translation + Vec3::Z * (32. + (t * 3. + i as f32).sin()), 3.4);
        }
    }
    if look.blots.len() > 260 {
        let extra = look.blots.len() - 260;
        // большие кляксы держатся дольше следов
        let mut left = extra;
        look.blots.retain(|b| b.1 > 6. || left == 0 || { left -= 1; false });
    }
    look.blots.retain_mut(|b| {
        b.2 -= dt;
        b.2 > 0.
    });
    for (k, b) in look.blots.iter().enumerate() {
        blot(&mut s, b, smooth(b.2 / 1.6), 0.24 + (k % 40) as f32 * 0.004);
    }

    if now < mine.hint_until && mine.zombie && !arena.end.over() {
        // из глаз уголки висят перед самой камерой: стрелка под ногами не видна
        let at = if sight.eyes.is_some() { cams.translation + (cams.forward().as_vec3() * Vec3::new(1., 1., 0.)).normalize_or_zero() * 34. - Vec3::Z * 11. } else { eye + Vec3::Z * 1.2 };
        hint(&mut s, at, mine.hint, t);
    }
    here(&mut s, &*arena, &sight, &troupe, me, eye, t);
    bits.draw(&mut s, &cams);
    show(s, &mut meshes, &canvases);

    // тряхнуло: лопнул пузырёк или облили меня
    let hit = if mine.zombie { (-5. * mine.sick).exp() * 1.6 } else { 0. };
    let pop = if now + EPS >= SCATTER { (-6. * (now - SCATTER)).exp() } else { 0. };
    let sway = cams.right() * (t * 71.).sin() + cams.up() * (t * 93.).cos();
    cams.translation += sway * prefs.shake() * hit.max(pop);
}

/// Зелёнка на экране и капли под мордами.
fn screen(roster: Res<Roster>, arena: Res<Arena>, mut spill: Query<(&mut ImageNode, &mut Node), With<Splash>>, mut pips: Query<(&Pip, &mut Node), Without<Splash>>) {
    let mine = &arena.players[eyes(&roster)];
    for (mut img, mut node) in &mut spill {
        let k = if mine.zombie { smooth(mine.sick / 0.12) * (1. - smooth((mine.sick - 0.6) / 1.2)) } else { 0. };
        img.color = Color::WHITE.with_alpha(k);
        node.top = Val::Percent(-12. + 12. * smooth(mine.sick / 2.));
    }
    for (Pip(i, k), mut node) in &mut pips {
        let on = if arena.players[*i].tags > *k { Display::Flex } else { Display::None };
        if node.display != on {
            node.display = on;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Кто стоит за автобусом, тот виден поверх него.
    #[test]
    fn camera_looks_over_walls() {
        for (h, gap) in [(33., 8.), (33., 14.), (21., 7.), (40., 10.)] {
            let dir = yard::over_walls(Vec2::ZERO, 1.6, [(Rect::new(-30., -40., 30., -gap), h)].into_iter());
            let top = 24. - dir.z / dir.y * gap;
            assert!(top > h, "стена {h} в {gap}: взгляд проходит на {top}");
        }
        assert_eq!(yard::over_walls(Vec2::ZERO, 1.6, std::iter::empty()), Vec3::new(0., -1., 1.6).normalize());
        // и не прыгает, когда он обходит автобус кругом
        let see = |p| yard::over_walls(p, 1.6, [(Rect::new(-30., -15., 30., 15.), 33.)].into_iter());
        let way = |k: i32| (Vec2::from_angle(k as f32 * 0.01) * 80.).clamp(Vec2::new(-37., -22.), Vec2::new(37., 22.));
        for k in 0..629 {
            let turn = see(way(k)).angle_between(see(way(k + 1)));
            assert!(turn < 0.06, "рывок {turn} в {}", way(k));
        }
    }

    /// Тень на экране начинается там же, где игра перестаёт видеть чушпанов.
    #[test]
    fn dark_is_where_nobody_is_seen() {
        let rect = Rect::new(20., -15., 40., 15.);
        let walls = [Wall { rect, sprite: rect, cell: 0, vertical: false }];
        let r = reach(&walls, Vec2::ZERO, 200.);
        let look = |k: usize| r[k / 4][k % 4];
        assert!((look(0) - 40.).abs() < 0.1, "за дальней стеной тень: {}", look(0));
        assert_eq!(look(LOOKS / 2), 1e4);
        for k in 0..LOOKS {
            let to = Vec2::from_angle(k as f32 / LOOKS as f32 * TAU) * 90.;
            assert_eq!(sees(&walls, Vec2::ZERO, to), look(k) > 90., "{k}");
        }
    }
}
