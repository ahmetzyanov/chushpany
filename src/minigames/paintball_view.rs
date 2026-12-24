//! Картинка «Пейнтбола»: квартал в объёме, камера из глаз или со спины, мышь, краска на стенах и на очках.
//! Лепные чушпаны, предметы и пистолет — общие с «Балконом».
use super::*;
use crate::{
    art::{Art, ArtLoader, Sheet},
    clay::Hands,
    flow::AppState,
    minigames::{
        balkon::view::{Cast, Leaves, Stage, Troupe, act, aimed, around, chance, cover, dress, eyes, flat_off, gun, hedge, house, lay, leaf, part, shades, sprite, stamp, tree},
        on_screen,
    },
    net::LocalInput,
    palette,
    space::{self, Depth3d, Eyes, Inside, Light, Shape, Sheet3d, Wires},
    ui::{Ico, Icon, Modal, ico},
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    input::mouse::AccumulatedMouseMotion,
    sprite::Anchor,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Краска команд: на шариках, стенах и шкурах. Яркая — ночной двор её не должен глушить.
const PAINT: [Color; 4] = [Color::srgb(0.16, 0.8, 1.), Color::srgb(1., 0.8, 0.1), Color::srgb(1., 0.26, 0.68), Color::srgb(0.5, 1., 0.2)];
/// Сколько держится клякса на стене и на очках.
const DRY: f32 = 12.;
const WIPE: f32 = 2.6;
/// Сколько выбывший смотрит на себя со стороны.
const WAKE: f32 = 1.4;
/// Фонари у забора: место и куда свешены.
#[rustfmt::skip]
const LAMPS: [(Vec2, Vec2); 11] = [
    (Vec2::new(-330., 1.), Vec2::NEG_Y), (Vec2::new(-110., 1.), Vec2::NEG_Y), (Vec2::new(110., 1.), Vec2::NEG_Y), (Vec2::new(330., 1.), Vec2::NEG_Y),
    (Vec2::new(-220., -1.), Vec2::Y), (Vec2::new(0., -1.), Vec2::Y), (Vec2::new(220., -1.), Vec2::Y),
    (Vec2::new(-1., -74.), Vec2::X), (Vec2::new(-1., 90.), Vec2::X), (Vec2::new(1., -90.), Vec2::NEG_X), (Vec2::new(1., 74.), Vec2::NEG_X),
];

/// Середина плафона.
fn lamp((at, to): (Vec2, Vec2)) -> Vec2 {
    let wall = if to.y != 0. { Vec2::new(at.x, at.y * EDGE.y) } else { Vec2::new(at.x * EDGE.x, at.y) };
    wall + to * 14.
}

/// Как стоит камера: кругом выбывшего или победителя, в глазах, за спиной.
#[derive(Clone, Copy, PartialEq, Default)]
enum Cam {
    #[default]
    Round,
    Eyes,
    Back,
}

/// Взгляд этого экрана: на игру не влияет.
#[derive(Resource, Clone, Default)]
struct Sight {
    look: Vec2,
    /// Куда полетит шарик. Из глаз это взгляд, со спины — туда, где перекрестье (`converge`).
    shot: Vec2,
    /// Где меня нарисовали и насколько камера за спиной: стена её придвигает.
    at: Vec2,
    back: f32,
    /// Мышь у игры: курсор спрятан и заперт в окне.
    held: bool,
    /// За кем камера и как стоит, взгляд, где камера сейчас, откуда и сколько уже переезжает.
    who: (usize, Cam),
    soft: Vec2,
    cam: Transform,
    from: Transform,
    move_t: f32,
    /// Круги шага и разбег: качается взгляд; пистолет отстаёт от мыши.
    step: f32,
    go: f32,
    drag: Vec2,
    /// Сколько ещё видна метка попадания; сколько попаданий и жизней было.
    mark: f32,
    hits: u32,
    hp: u8,
    stain: [f32; 3],
}

impl Sight {
    /// Камера доехала до места: видно перекрестье, а из глаз — и лапы.
    fn aiming(&self) -> bool {
        self.who.1 != Cam::Round && self.move_t > 0.8
    }
}

impl Stage for Arena {
    const GAME: Game = G;
    fn light(&self) -> Light {
        light(&self.things)
    }
    fn armed(&self, _i: usize) -> bool {
        true
    }
    fn aim(&self, i: usize) -> Option<Vec3> {
        let f = &self.players[i];
        (f.out.is_none() && !self.end.over()).then(|| look_dir(f.look))
    }
    fn vel(&self, i: usize) -> Vec2 {
        self.players[i].vel
    }
    fn run(&self, i: usize) -> f32 {
        let k = self.players[i].run / RAISE;
        k * k * (3. - 2. * k)
    }
    /// Чем меньше жизней, тем больше на шкуре чужой краски.
    fn tint(&self, i: usize) -> LinearRgba {
        let f = &self.players[i];
        LinearRgba::WHITE.mix(&PAINT[f.paint].to_linear(), 0.28 * 3u8.saturating_sub(f.hp) as f32)
    }
}

/// Спрайты за чушпаном: круг и метка цвета команды, тень.
#[derive(Component, Clone)]
struct Tag(usize, Part);
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Ring,
    Shadow,
    Mate,
}
#[derive(Component, Clone)]
struct Gun;
/// Стена зоны.
#[derive(Component, Clone)]
struct Edge(Vec2);
/// Хвост шарика и откуда тот вылетел: у сопла шарик мал и растёт в полёте, а хвост не длиннее пути.
#[derive(Component, Clone)]
struct Tail(Vec3);
/// Клякса (сохнет) или брызги (разлетаются): сколько живёт.
#[derive(Component, Clone)]
struct Blot(f32, bool);
/// Экран: перекрестье, метка попадания, кляксы на очках, край зоны, стрелка к середине, жизни, морды.
#[derive(Component, Clone, PartialEq)]
enum Hud {
    Cross,
    Mark,
    Stain(usize),
    Burn,
    Home,
    Life(u8),
    Face(usize),
    Skull(usize),
}

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Sight>();
    r.comp::<Tag>();
    r.comp::<Gun>();
    r.comp::<Edge>();
    r.comp::<Tail>();
    r.comp::<Blot>();
    r.comp::<Hud>();
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(OnExit(G), (space::leave, cleanup))
        .add_systems(PreUpdate, take_aim.after(crate::flow::read_input).run_if(on_screen(G)))
        .add_systems(EachFrame, (camera, stand, hold, dress::<Arena>, act::<Arena>, fly, screen, hitboxes).chain().run_if(on_screen(G)));
}

fn cleanup(mut commands: Commands, mut cursors: Query<&mut CursorOptions>) {
    for mut c in &mut cursors {
        (c.visible, c.grab_mode) = (true, CursorGrabMode::None);
    }
    commands.remove_resource::<Arena>();
}

// ---------------------------------------------------------------- двор

fn light(things: &[Thing]) -> Light {
    let lamps = LAMPS.map(|l| lamp(l).extend(92.));
    let shops = things.iter().filter(|t| matches!(t.kind, Kind::Prop(Prop::Kiosk) | Kind::Boiler)).map(|t| t.at.extend(78.));
    Light::new(lamps.into_iter().chain([Vec3::new(0., 0., 84.)]).chain(shops).take(24), Vec2::new(420., 1300.))
}

fn raise(s: &mut Shape, t: &Thing) {
    let (from, size) = (s.len(), t.kind.size());
    match t.kind {
        Kind::Prop(p) => cover(s, p, Vec2::ZERO),
        Kind::Booth => s.solid(Vec3::ZERO, size, 0., around(leaf::BOOTH, part(leaf::BOOTH, (0.4, 1.), (0., 1.))), Some(leaf::ROOF), 1.),
        Kind::Boiler => {
            s.solid(Vec3::ZERO, size, 0., around(leaf::BOILER, part(leaf::BOILER, (0., 0.38), (0., 0.55))), Some(leaf::ROOF), 1.);
            s.solid(Vec3::new(18., 4., size.z), Vec3::new(9., 9., 26.), 0., [leaf::CHIMNEY; 4], None, 1.);
        }
        Kind::Hedge => hedge(s, Vec3::ZERO, size, 0.),
        Kind::Fence => slabs(s, Vec3::ZERO, size, 0.),
    }
    s.stretch(from, t.fit);
    s.turn(from, t.at.extend(0.), if t.turned { FRAC_PI_2 } else { 0. });
}

/// Секция бетонного забора.
fn slabs(s: &mut Shape, at: Vec3, size: Vec3, yaw: f32) {
    s.solid(at, size, yaw, around(leaf::FENCE, part(leaf::FENCE, (0., 0.06), (0., 1.))), Some(part(leaf::FENCE, (0.03, 0.97), (0., 0.06))), 1.);
}

/// Весь двор, кроме асфальта и неба.
fn scenery(things: &[Thing]) -> Shape {
    let mut yard = Shape::new(leaf::LEAF);
    let s = &mut yard;
    for t in things {
        raise(s, t);
    }
    for side in [-1., 1.] {
        for i in 0..18 {
            slabs(s, Vec3::new((i as f32 - 8.5) * 49.2, side * (EDGE.y + 2.), 0.), Vec3::new(49.2, 4., FENCE), 0.);
        }
        for i in 0..9 {
            slabs(s, Vec3::new(side * (EDGE.x + 2.), (i as f32 - 4.) * 50.2, 0.), Vec3::new(50.2, 4., FENCE), FRAC_PI_2);
        }
        // за забором деревья, дальше дома, за ними — соседние кварталы в дымке
        for i in 0..11 {
            let x = (i as f32 - 5.) * 86. + chance(i, 3, side) * 30.;
            tree(s, Vec2::new(x, side * (EDGE.y + 34. + chance(i, 1, side) * 16.)), 66. + chance(i, 2, side) * 34., i as f32 * 1.3 + side, 10);
        }
        for i in 0..5 {
            tree(s, Vec2::new(side * (EDGE.x + 38.), (i as f32 - 2.) * 96. + side * 20.), 70. + chance(i, 5, side) * 26., i as f32 * 2.1 + side, 10);
        }
        let back = if side > 0. { 0. } else { PI };
        for x in [-372., 0., 372.] {
            house(s, Vec2::new(x, side * (EDGE.y + 130.)), (9, 80.), back, 5, if side > 0. { 1. } else { 0.88 });
        }
        for y in [-190., 190.] {
            house(s, Vec2::new(side * (EDGE.x + 130.), y), (9, 80.), -side * FRAC_PI_2, 5, 0.9);
        }
        for (x, y, n) in [(-560., 330., 9), (-190., 390., 12), (230., 350., 9), (600., 420., 12)] {
            house(s, Vec2::new(x, side * (EDGE.y + y)), (9, 90.), back, n, 0.8);
        }
    }
    for l in LAMPS {
        let at = lamp(l) - l.1 * 3.;
        s.board(at.extend(0.), Vec3::new(24., 1.4, 58.), l.1.to_angle(), leaf::LAMP, 1.1);
    }
    let grass = Vec2::splat(90.);
    let out = EDGE + 4.;
    lay(s, (-1200., 1200.), (out.y, 1000.), 0.1, leaf::GRASS, grass, 1.);
    lay(s, (-1200., 1200.), (-1000., -out.y), 0.1, leaf::GRASS, grass, 1.);
    lay(s, (-1200., -out.x), (-out.y, out.y), 0.1, leaf::GRASS, grass, 1.);
    lay(s, (out.x, 1200.), (-out.y, out.y), 0.1, leaf::GRASS, grass, 1.);
    // мел, люки и заплаты там, где ничего не стоит
    let decals = [
        (leaf::HOPSCOTCH, Vec2::new(18., 48.)),
        (leaf::HATCH, Vec2::splat(10.)),
        (leaf::PATCH, Vec2::new(46., 30.)),
        (leaf::CHALK, Vec2::new(34., 26.)),
        (leaf::PATCH, Vec2::new(30., 44.)),
    ];
    for i in 0..60 {
        let (cut, size) = decals[i % decals.len()];
        let at = (Vec2::new(chance(i, 7, 1.), chance(i, 9, 2.)) - 0.5) * 2. * (EDGE - 30.);
        let free = at.length() > 90. && things.iter().all(|t| t.boxes().iter().all(|b| !Rect::from_corners(b[0].truncate(), b[1].truncate()).inflate(size.max_element() * 0.6).contains(at)));
        if free {
            let turn = Vec2::from_angle(chance(i, 11, 3.) * TAU);
            let v = [(-1., 1.), (1., 1.), (1., -1.), (-1., -1.)].map(|(x, y)| (at + turn.rotate(size * 0.5 * Vec2::new(x, y))).extend(0.1 + i as f32 * 0.002));
            s.quad(v, cut, Vec3::ONE);
        }
    }
    yard
}

#[allow(clippy::too_many_arguments)]
pub(super) fn setup(
    mut commands: Commands,
    roster: Res<Roster>,
    art: Res<Art>,
    arena: Option<Res<Arena>>,
    mut ld: ResMut<ArtLoader>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    (mut sheets, mut depths): (ResMut<Assets<Sheet3d>>, ResMut<Assets<Depth3d>>),
    mut cams: Query<(Entity, &mut Projection), With<Camera2d>>,
    mut arrow: Query<&mut Visibility, With<YouArrow>>,
    (mut hud, leaves, cast): (ResMut<crate::flow::HudLine>, Option<Res<Leaves>>, Option<Res<Cast>>),
) {
    let Some(arena) = arena else { return };
    hud.0.clear();
    space::enter(&mut commands, &mut cams);
    for mut v in &mut arrow {
        *v = Visibility::Hidden;
    }
    let me = eyes(&roster);
    let look = arena.players[me].look;
    commands.insert_resource(Sight { look, shot: look, who: (usize::MAX, Cam::Round), hp: 3, ..default() });
    commands.insert_resource(Troupe::new(roster.len()));
    if cast.is_none() {
        commands.insert_resource(Cast::default());
    }
    let leaves = leaves.map_or_else(|| Leaves::load(&mut ld), |l| l.clone());
    commands.insert_resource(leaves.clone());
    let scope = DespawnOnExit(G);
    let light = light(&arena.things);

    let yard = meshes.add(scenery(&arena.things).mesh());
    space::under(&mut commands, &mut depths, yard.clone(), leaves.0.clone(), (NoFrustumCulling, scope.clone()));
    commands.spawn((Mesh2d(yard), MeshMaterial2d(sheets.add(Sheet3d { light, ..Sheet3d::new(leaves.0) })), NoFrustumCulling, scope.clone()));
    let mut ground = Shape::new(Vec2::ONE);
    let out = EDGE + 4.;
    lay(&mut ground, (-out.x, out.x), (-out.y, out.y), 0., [0., 0., 1., 1.], Vec2::new(280., 210.), 1.);
    ground.sky();
    commands.spawn((Mesh2d(meshes.add(ground.mesh())), MeshMaterial2d(sheets.add(Sheet3d { light, ..Sheet3d::new(leaves.1) })), NoFrustumCulling, scope.clone()));
    let shadow = |t: &Thing| {
        let s = t.kind.size() * t.fit;
        (t.at, if t.turned { Vec3::new(s.y, s.x, s.z) } else { s })
    };
    let glows = LAMPS.map(|l| (lamp(l), 0.42));
    let shade = images.add(shades(out, Vec2::ZERO, 1.4, arena.things.iter().map(shadow), &glows));
    commands.spawn((sprite(&shade, out * 2., Color::WHITE), Transform::from_xyz(0., 0., 0.2), scope.clone()));
    // меловой круг развязки в середине
    let chalk = stamp(&mut images, 512, 512, 255, |p| (1. - ((p.length() - 0.96).abs() - 0.012) * 90.).clamp(0., 1.));
    commands.spawn((sprite(&chalk, Vec2::splat(116.), palette::CREAM.with_alpha(0.4)), Transform::from_xyz(0., 0., 0.22), scope.clone()));
    // стены зоны: внизу горят, кверху тают
    let glow = stamp(&mut images, 8, 64, 255, |p| ((p.y + 1.) * 0.5).powf(2.2) * 0.6 + (1. - (0.97 - p.y).abs() * 24.).max(0.));
    for d in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
        commands.spawn((Edge(d), sprite(&glow, Vec2::ONE, Color::srgb(1., 0.2, 0.12)), Transform::default(), Visibility::Hidden, scope.clone()));
    }

    let arrow = stamp(&mut images, 64, 64, 255, |p| ((0.5 - p.y * 0.5 - p.x.abs()) * 14.).min((p.y + 0.9) * 14.));
    for i in roster.ids() {
        let at = camp(&arena.team, i);
        let e = spawn_critter(&mut commands, &art, &roster, i, at);
        commands.entity(e).queue(flat_off);
        commands.entity(e).remove::<YSort>().insert((Body::new(i), Transform::from_translation(at.extend(0.)), scope.clone()));
        let color = PAINT[arena.team[i] as usize];
        let hidden = || (Transform::default(), Visibility::Hidden, scope.clone());
        commands.spawn((Tag(i, Part::Shadow), sprite(&art.soft_shadow, Vec2::splat(19.), Color::BLACK.with_alpha(0.6)), hidden()));
        commands.spawn((Tag(i, Part::Ring), sprite(&art.ring_hd, Vec2::splat(15.), color), hidden()));
        if i != me && arena.team[i] == arena.team[me] {
            commands.spawn((Tag(i, Part::Mate), sprite(&arrow, Vec2::splat(4.4), color), hidden()));
        }
    }
    let gun = meshes.add(gun().mesh());
    commands.spawn((Gun, Mesh2d(gun), MeshMaterial2d(sheets.add(Sheet3d::new(art.props[Sheet::Garden as usize].clone()))), NoFrustumCulling, scope.clone()));

    // ---- экран
    let ticks = stamp(&mut images, 128, 128, 255, |p| {
        let (r, a) = (p.length(), p.abs());
        let bar = |w: f32| if r > 0.42 { ((w - a.min_element()) * 40.).min((0.95 - r) * 20.) } else { 0. };
        bar(0.07).max((0.07 - r) * 40.)
    });
    let cross = stamp(&mut images, 96, 96, 255, |p| {
        let a = (Vec2::new(p.x + p.y, p.x - p.y) * std::f32::consts::FRAC_1_SQRT_2).abs();
        if p.length() > 0.4 { ((0.085 - a.min_element()) * 30.).min((0.95 - p.length()) * 20.) } else { 0. }
    });
    let rim = stamp(&mut images, 320, 180, 255, |p| ((p / Vec2::new(16. / 9., 1.)).length() - 0.55).max(0.).powf(1.5) * 1.1);
    let full = || Node { position_type: PositionType::Absolute, width: Val::Percent(100.), height: Val::Percent(100.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
    let none = Color::NONE;
    commands.spawn((Hud::Burn, ImageNode::new(rim).with_color(none), full(), ZIndex(-3), scope.clone()));
    commands.spawn((full(), ZIndex(-2), scope.clone())).with_children(|c| {
        for (k, (x, y, size)) in [(16., 12., 46.), (56., 42., 60.), (30., 50., 38.)].into_iter().enumerate() {
            let node = Node { position_type: PositionType::Absolute, left: Val::Percent(x), top: Val::Percent(y), width: Val::Vh(size), height: Val::Vh(size), ..default() };
            c.spawn((Hud::Stain(k), art.prop_node(Sheet::Fx, 3).with_color(none), node, UiTransform::from_rotation(Rot2::radians(k as f32 * 2.1))));
        }
    });
    commands.spawn((full(), ZIndex(-1), scope.clone())).with_child((Hud::Cross, ImageNode::new(ticks), Node::default()));
    commands.spawn((full(), ZIndex(-1), scope.clone())).with_child((Hud::Mark, ImageNode::new(cross).with_color(none), Node { width: Val::Px(62.), height: Val::Px(62.), ..default() }));
    commands.spawn((full(), ZIndex(-1), scope.clone())).with_child((Hud::Home, ico(Icon::Arrow, 54., palette::RED), UiTransform::default(), Visibility::Hidden));
    let row = |v: Val, bottom: bool| Node {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.),
        top: if bottom { Val::Auto } else { v },
        bottom: if bottom { v } else { Val::Auto },
        justify_content: JustifyContent::Center,
        column_gap: Val::Px(if bottom { 6. } else { 26. }),
        ..default()
    };
    commands.spawn((row(Val::Px(56.), true), ZIndex(-1), scope.clone())).with_children(|c| {
        for k in 0..3 {
            c.spawn((Hud::Life(k), ico(Icon::Heart, 40., palette::RED)));
        }
    });
    // кто ещё в игре: морды в кольцах цвета команды, своя команда первой; я — в светлом ободке
    let mut teams: Vec<u8> = arena.team.clone();
    teams.sort_by_key(|&t| (t != arena.team[me], t));
    teams.dedup();
    commands.spawn((row(Val::Px(84.), false), scope)).with_children(|c| {
        for t in teams {
            c.spawn(Node { column_gap: Val::Px(7.), ..default() }).with_children(|c| {
                for i in roster.ids().filter(|&i| arena.team[i] == t) {
                    let ring = Node { width: Val::Px(46.), height: Val::Px(46.), border: UiRect::all(Val::Px(3.5)), border_radius: BorderRadius::MAX, align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
                    let mut face = c.spawn((Hud::Face(i), art.face(roster.players[i].character), ring, BorderColor::all(PAINT[t as usize]), BackgroundColor(palette::INK)));
                    if i == me {
                        face.insert(Outline::new(Val::Px(2.5), Val::Px(1.), palette::CREAM));
                    }
                    face.with_child((Hud::Skull(i), ico(Icon::Skull, 26., palette::CREAM), Visibility::Hidden));
                }
            });
        }
    });
}

// ---------------------------------------------------------------- выстрел и краска

/// Вылетел шарик. Поворот — для своего выстрела, нарисованного раньше сервера: он виден только со спины.
pub(super) fn shot(commands: &mut Commands, art: &Art, pellet: Pellet, from: Vec3, team: usize) {
    let tf = Transform::from_translation(from).looking_to(pellet.dir, Vec3::Z);
    let who = Shot(pellet.owner);
    commands.spawn((pellet, who, sprite(&art.soft_shadow, Vec2::splat(4.4), PAINT[team]), tf, DespawnOnExit(G))).with_child((
        Tail(from),
        sprite(&art.soft_shadow, Vec2::new(30., 2.4), PAINT[team]),
        Anchor(Vec2::new(0.4, 0.)),
        Transform::default(),
    ));
}

/// Шарик лопнул о чушпана.
pub(super) fn splash(commands: &mut Commands, art: &Art, at: Vec3, team: usize) {
    let life = 0.35;
    let burst = Sprite { color: PAINT[team], ..art.prop(Sheet::Fx, 3, 8.) };
    commands.spawn((Particle { vel: Vec2::ZERO, life, gravity: 0. }, Blot(life, true), burst, Transform::from_translation(at), DespawnOnExit(G)));
}

/// Шарик лопнул о стену или асфальт: клякса остаётся.
pub(super) fn splat(commands: &mut Commands, art: &Art, at: Vec3, normal: Vec3, team: usize) {
    splash(commands, art, at + normal * 2., team);
    let seed = |k| chance(k, 0, at.x * 3.1 + at.y * 7.7 + at.z * 1.3);
    let blot = Sprite { color: PAINT[team], ..art.prop(Sheet::Fx, 3, 8. + seed(1) * 6.) };
    let turn = Quat::from_rotation_arc(Vec3::Z, normal) * Quat::from_rotation_z(seed(2) * TAU);
    // у каждой своя высота: наложенные не мерцают
    let tf = Transform::from_translation(at + normal * (0.3 + seed(3) * 0.25)).with_rotation(turn);
    commands.spawn((Particle { vel: Vec2::ZERO, life: DRY, gravity: 0. }, Blot(DRY, false), blot, tf, DespawnOnExit(G)));
}

// ---------------------------------------------------------------- управление

/// Мышь (или правый стик, или стрелки) крутит головой, левая кнопка стреляет. Дальше взгляд и ход едут вместе (`pack`).
#[allow(clippy::too_many_arguments)]
fn take_aim(
    arena: Option<Res<Arena>>,
    roster: Res<Roster>,
    state: Res<State<AppState>>,
    modals: Query<(), With<Modal>>,
    time: Res<Time<Real>>,
    (mouse, motion, keys): (Res<ButtonInput<MouseButton>>, Res<AccumulatedMouseMotion>, Res<ButtonInput<KeyCode>>),
    pads: Query<&Gamepad>,
    inside: Res<Inside>,
    bodies: Query<(&Body, &Transform)>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut local: ResMut<LocalInput>,
    mut sight: ResMut<Sight>,
) {
    let Some(arena) = arena else { return };
    let me = eyes(&roster);
    let on = !roster.players[me].is_bot && *state.get() == AppState::MiniGame && modals.is_empty() && !arena.end.over();
    if let Ok((w, mut c)) = windows.single_mut() {
        let hold = on && w.focused;
        // в браузере Esc отпускает мышь сам, поэтому щелчок запирает её заново
        if sight.held != hold || hold && mouse.just_pressed(MouseButton::Left) {
            (c.visible, c.grab_mode) = (!hold, if hold { CursorGrabMode::Locked } else { CursorGrabMode::None });
        }
        sight.held = hold;
    }
    if !on {
        return;
    }
    let dt = time.delta_secs();
    let it = &mut local.it;
    let turn = space::turn_head(if sight.held { motion.delta } else { Vec2::ZERO }, &keys, &pads, &mut it.mv, dt);
    for pad in &pads {
        it.action |= pad.just_pressed(GamepadButton::RightTrigger2);
        it.action_held |= pad.pressed(GamepadButton::RightTrigger2);
        it.alt_held |= pad.pressed(GamepadButton::LeftThumb);
    }
    // правая — второе действие: под гипнозом кнопки мыши меняются местами
    it.action |= mouse.just_pressed(MouseButton::Left);
    it.action_held |= mouse.pressed(MouseButton::Left);
    it.alt |= mouse.just_pressed(MouseButton::Right);
    it.alt_held |= mouse.pressed(MouseButton::Right);
    sight.look = Vec2::new(wrap(sight.look.x + turn.x), (sight.look.y + turn.y).clamp(-PITCH, PITCH));
    sight.drag = (sight.drag + turn).clamp_length_max(0.35);
    sight.shot = if inside.0 {
        sight.look
    } else {
        let foes = bodies.iter().filter(|b| !b.0.out && arena.team[b.0.i] != arena.team[me]).map(|b| (b.0.i, pos(b.1)));
        converge(sight.at, behind(sight.at, sight.look, sight.back).translation, sight.look, |from, dir| arena.gaze(from, dir, foes).0)
    };
    (it.aim, it.mv) = (pack(sight.shot, it.mv), Vec2::ZERO);
    local.moved = Vec2::ZERO;
}

// ---------------------------------------------------------------- каждый кадр

/// От головы до камеры за спиной: чушпан левее середины и не закрывает перекрестье.
fn away(look: Vec2) -> (Vec3, f32) {
    let dir = look_dir(look);
    let v = dir * -27. + dir.cross(Vec3::Z).normalize_or(Vec3::X) * 8. + Vec3::Z * 5.;
    (v.normalize(), v.length())
}

fn behind(p: Vec2, look: Vec2, back: f32) -> Transform {
    Transform::from_translation(p.extend(EYE + 3.) + away(look).0 * back).looking_to(look_dir(look), Vec3::Z)
}

/// Куда целиться чушпану в `p`, чтобы шарик попал туда, где перекрестье камеры со спины (`cam`).
/// `gaze` — сколько от точки до первого на пути. Ближе вытянутой лапы не сводим: пистолет уехал бы вбок.
fn converge(p: Vec2, cam: Vec3, look: Vec2, gaze: impl FnOnce(Vec3, Vec3) -> f32) -> Vec2 {
    let dir = look_dir(look);
    // что стоит между камерой и чушпаном, перекрестью не мешает
    let from = cam + dir * (eye_at(p) - cam).dot(dir).max(0.);
    let to = (from + dir * gaze(from, dir).max(24.) - eye_at(p)).normalize();
    Vec2::new(to.y.atan2(to.x), to.z.asin().clamp(-PITCH, PITCH))
}

/// Из глаз или со спины; выбывший сперва видит себя со стороны, потом смотрит глазами своих; в конце — победитель.
#[allow(clippy::too_many_arguments)]
fn camera(
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    arena: Res<Arena>,
    (view, inside): (Res<Eyes>, Res<Inside>),
    mut sight: ResMut<Sight>,
    mut troupe: ResMut<Troupe>,
    critters: Query<(&Critter, &Transform), Without<Camera2d>>,
    mut cams: Query<(&mut Transform, &mut Projection), With<Camera2d>>,
) {
    let Ok((mut tf, mut lens)) = cams.single_mut() else { return };
    let dt = time.delta_secs();
    let ease = |rate: f32| 1. - (-rate * dt).exp();
    let me = eyes(&roster);
    let fresh = arena.players[me].out.is_some_and(|t| clock.elapsed < t + WAKE);
    let how = if fresh || arena.end.over() { Cam::Round } else if inside.0 { Cam::Eyes } else { Cam::Back };
    let who = (if fresh { me } else { arena.eye(me) }, how);
    let Some(p) = critters.iter().find(|c| c.0.player == who.0).map(|c| c.1.translation.truncate()) else { return };
    let f = &arena.players[who.0];
    let mine = who.0 == me && !roster.players[me].is_bot;
    if who != sight.who {
        if who.0 != sight.who.0 {
            sight.soft = f.look;
            (sight.hits, sight.hp) = (f.hits, f.hp);
        }
        // первый кадр раунда — сразу на месте
        sight.move_t = if sight.who.0 == usize::MAX { 1. } else { 0. };
        (sight.who, sight.from) = (who, sight.cam);
    }
    // чужой взгляд приходит тактами, свой — сразу
    let turn = Vec2::new(wrap(f.look.x - sight.soft.x), f.look.y - sight.soft.y) * ease(18.);
    sight.soft = if mine { sight.look } else { Vec2::new(wrap(sight.soft.x + turn.x), sight.soft.y + turn.y) };
    sight.at = p;
    if !mine {
        sight.shot = sight.soft;
    }
    // стена за спиной придвигает камеру сразу, а отъезжает та плавно
    let (back, long) = away(sight.soft);
    let far = strike(&arena.boxes, p.extend(EYE + 3.), back, long).map_or(long, |h| (h.0 - 1.5).max(4.));
    sight.back = if sight.back == 0. { far } else { far.min(sight.back + (far - sight.back) * ease(6.)) };
    let fast = f.vel.length();
    sight.go += ((fast > 6.) as u8 as f32 - sight.go) * ease(10.);
    sight.step += fast * dt * 0.115;
    let goal = if who.1 == Cam::Back {
        behind(p, sight.soft, sight.back)
    } else if who.1 == Cam::Eyes {
        let dir = look_dir(sight.soft);
        let sway = Vec2::new(sight.step.sin() * 0.35, (sight.step * 2.).sin() * 0.3) * sight.go * (1. + arena.run(who.0) * 0.8);
        let side = dir.cross(Vec3::Z).normalize_or(Vec3::X);
        Transform::from_translation(eye_at(p) + side * sway.x + Vec3::Z * sway.y).looking_to(dir, Vec3::Z)
    } else {
        // со стороны: сзади-сверху, медленно вокруг; стена не заслоняет
        let since = clock.elapsed - f.out.or(arena.end.at).unwrap_or(clock.elapsed);
        let a = sight.soft.x + since * 0.35 + 0.5;
        let (head, back) = (p.extend(11.), Vec3::new(-a.cos(), -a.sin(), 0.55).normalize());
        let far = strike(&arena.boxes, head, back, 48.).map_or(48., |h| (h.0 - 2.5).max(6.));
        Transform::from_translation(head + back * far).looking_at(head, Vec3::Z)
    };
    sight.move_t = (sight.move_t + dt * 2.4).min(1.);
    let k = sight.move_t * sight.move_t * (3. - 2. * sight.move_t);
    let from = sight.from;
    sight.cam = Transform::from_translation(from.translation.lerp(goal.translation, k)).with_rotation(from.rotation.slerp(goal.rotation, k));
    *tf = sight.cam;
    // камера у самой головы — фигуру не рисуем: своими глазами себя не видно, а у стены она закрыла бы двор
    let near = who.1 != Cam::Round && sight.cam.translation.distance(eye_at(p)) < 9.;
    troupe.hide = near.then_some(who.0);
    space::set_fov(&mut lens, view.fov.to_radians());
    if let Projection::Perspective(p) = &mut *lens {
        p.near = 1.;
    }
}

/// Круги, тени, метки своих и стены зоны.
#[allow(clippy::type_complexity)]
fn stand(
    clock: Res<RoundClock>,
    arena: Res<Arena>,
    troupe: Res<Troupe>,
    cams: Query<&Transform, With<Camera2d>>,
    mut critters: Query<(&Critter, &mut Transform), Without<Camera2d>>,
    mut tags: Query<(&Tag, &mut Transform, &mut Visibility), (Without<Critter>, Without<Camera2d>)>,
    mut edges: Query<(&Edge, &mut Transform, &mut Sprite, &mut Visibility), (Without<Tag>, Without<Critter>, Without<Camera2d>)>,
) {
    let Ok(cam) = cams.single() else { return };
    let turn = space::face(cam, 0.12);
    let mut at = vec![Vec3::ZERO; arena.players.len()];
    for (c, mut tf) in &mut critters {
        if let Some(p) = at.get_mut(c.player) {
            tf.rotation = turn;
            *p = tf.translation;
        }
    }
    for (Tag(i, part), mut tf, mut vis) in &mut tags {
        let on = arena.players[*i].out.is_none() || *part == Part::Shadow;
        vis.set_if_neq(if on && troupe.hide != Some(*i) { Visibility::Visible } else { Visibility::Hidden });
        *tf = match part {
            Part::Shadow => Transform::from_translation(at[*i] + Vec3::Z * 0.6),
            Part::Ring => Transform::from_translation(at[*i] + Vec3::Z * 0.7),
            Part::Mate => Transform::from_translation(at[*i] + Vec3::Z * 25.).with_rotation(turn),
        };
    }
    let safe = bounds(arena.end.at.unwrap_or(clock.elapsed));
    const TALL: f32 = 84.;
    for (Edge(d), mut tf, mut s, mut vis) in &mut edges {
        vis.set_if_neq(if safe.x < EDGE.x - 2. { Visibility::Visible } else { Visibility::Hidden });
        let along = d.perp();
        tf.translation = (*d * safe).extend(TALL * 0.5);
        tf.rotation = Quat::from_mat3(&Mat3::from_cols(along.extend(0.), Vec3::Z, along.extend(0.).cross(Vec3::Z)));
        s.custom_size = Some(Vec2::new((along.abs() * safe * 2.).max_element(), TALL));
    }
}

/// Пистолет в лапах у того, чьими глазами смотрим.
#[allow(clippy::too_many_arguments)]
fn hold(
    arena: Res<Arena>,
    view: Res<Eyes>,
    time: Res<Time>,
    mut sight: ResMut<Sight>,
    mut troupe: ResMut<Troupe>,
    bodies: Query<&Body>,
    cams: Query<&Transform, With<Camera2d>>,
    mut guns: Query<(&mut Transform, &mut Visibility), (With<Gun>, Without<Camera2d>)>,
) {
    let (Ok(cam), Ok((mut tf, mut vis))) = (cams.single(), guns.single_mut()) else { return };
    let on = sight.who.1 == Cam::Eyes && sight.aiming() && troupe.hide.is_some_and(|i| arena.players[i].out.is_none());
    vis.set_if_neq(if on { Visibility::Visible } else { Visibility::Hidden });
    let load = troupe.hide.and_then(|i| bodies.iter().find(|b| b.i == i)).map_or(0., |b| (b.cd / RELOAD).min(1.));
    sight.drag *= (-11. * time.delta_secs()).exp();
    // шаг качает пистолет, рывок мышью его заносит
    let step = Vec2::new(sight.step.sin() * 0.36, -(sight.step * 2.).cos().abs() * 0.27) * sight.go;
    let run = troupe.hide.map_or(0., |i| arena.run(i));
    let hands = Hands { pull: load * load, run, swing: sight.step.sin() * sight.go, ..default() };
    let grip = aimed(cam, &view, 0.41, time.elapsed_secs(), hands, step * (1. + run), sight.drag);
    *tf = grip.at;
    troupe.grip = on.then_some(grip);
}

fn hitboxes(mut wires: Wires, arena: Res<Arena>, troupe: Res<Troupe>, bodies: Query<(&Body, &Transform)>) {
    let live = bodies.iter().filter(|b| !b.0.out && troupe.hide != Some(b.0.i)).map(|b| (pos(b.1), BODY));
    wires.draw(arena.boxes.iter().copied(), live, DespawnOnExit(G));
}

/// Шарики в полёте, брызги и кляксы.
#[allow(clippy::type_complexity)]
fn fly(
    cams: Query<&Transform, With<Camera2d>>,
    mut shots: Query<(&Pellet, &mut Transform, &Children), Without<Camera2d>>,
    mut tails: Query<(&Tail, &mut Transform), (Without<Pellet>, Without<Camera2d>)>,
    mut blots: Query<(&Blot, &Particle, &mut Transform, &mut Sprite), (Without<Tail>, Without<Pellet>, Without<Camera2d>)>,
) {
    let Ok(cam) = cams.single() else { return };
    for (shot, mut tf, kids) in &mut shots {
        tf.rotation = cam.rotation;
        // полоса вдоль полёта, шириной к камере
        let side = (cam.translation - tf.translation).cross(shot.dir).normalize_or(Vec3::X);
        let along = Quat::from_mat3(&Mat3::from_cols(shot.dir, side, shot.dir.cross(side)));
        for k in kids.iter() {
            if let Ok((from, mut t)) = tails.get_mut(k) {
                tf.scale = Vec3::splat((from.0.distance(tf.translation) / 27.).clamp(0.1, 1.));
                t.rotation = cam.rotation.inverse() * along;
            }
        }
    }
    for (Blot(life, burst), p, mut tf, mut s) in &mut blots {
        if *burst {
            tf.rotation = cam.rotation;
            s.custom_size = Some(Vec2::splat(6. + (life - p.life) * 34.));
            s.color.set_alpha((p.life / life).max(0.));
        } else if p.life < 3. {
            s.color.set_alpha((p.life / 3.).max(0.));
        }
    }
}

/// Перекрестье, метка попадания, краска на очках, жизни и кто ещё в игре.
#[allow(clippy::type_complexity)]
fn screen(
    time: Res<Time>,
    arena: Res<Arena>,
    mut sight: ResMut<Sight>,
    bodies: Query<(&Body, &Transform)>,
    mut hud: Query<(&Hud, &mut Node, Option<&mut ImageNode>, Option<&mut Ico>, Option<&mut UiTransform>, Option<&mut Visibility>)>,
) {
    let dt = time.delta_secs();
    let i = sight.who.0;
    let Some(f) = arena.players.get(i) else { return };
    let Some((body, tf)) = bodies.iter().find(|b| b.0.i == i) else { return };
    let playing = sight.aiming() && f.out.is_none() && !arena.end.over();
    sight.mark = if f.hits > sight.hits { 0.22 } else { sight.mark - dt };
    sight.hits = f.hits;
    for k in f.hp..sight.hp.max(f.hp) {
        sight.stain[k as usize % 3] = WIPE;
    }
    sight.hp = f.hp;
    sight.stain = sight.stain.map(|t| (t - dt).max(0.));
    let p = pos(tf);
    let foes = bodies.iter().filter(|b| !b.0.out && arena.team[b.0.i] != arena.team[i]).map(|b| (b.0.i, pos(b.1)));
    let on_foe = playing && arena.gaze(eye_at(p), look_dir(sight.shot), foes).1.is_some();
    let burn = if playing && f.burn > 0. { 0.55 + (time.elapsed_secs() * 9.).sin() * 0.2 } else { 0. };
    let show = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    for (h, mut node, img, icon, turn, vis) in &mut hud {
        let color = match h {
            Hud::Cross => {
                // перезарядка: перекрестье сходится
                let size = Val::Px(38. + (body.cd / RELOAD).min(1.) * 26.);
                (node.width, node.height) = (size, size);
                // на бегу не прицелиться: перекрестья нет
                if !playing || f.run > 0. { Color::NONE } else if on_foe { Color::srgb(1., 0.3, 0.14) } else { palette::CREAM }
            }
            Hud::Mark => Color::WHITE.with_alpha(if playing { (sight.mark / 0.12).clamp(0., 1.) } else { 0. }),
            Hud::Stain(k) => PAINT[f.paint].with_alpha((sight.stain[*k] / WIPE * 1.6).min(0.92)),
            Hud::Burn => palette::RED.with_alpha(burn),
            Hud::Home => {
                // за краем зоны: куда бежать, если смотреть перед собой
                if let (Some(mut t), Some(mut v)) = (turn, vis) {
                    v.set_if_neq(show(burn > 0.));
                    let a = -wrap((-p).to_angle() - sight.soft.x);
                    *t = UiTransform { translation: Val2::px(a.sin() * 120., -a.cos() * 120.), rotation: Rot2::radians(a), ..default() };
                }
                continue;
            }
            Hud::Life(k) => {
                let color = if *k < f.hp { palette::RED } else { palette::INK.with_alpha(0.6) };
                if let Some(mut ico) = icon.filter(|i| i.1 != color) {
                    ico.1 = color;
                }
                continue;
            }
            Hud::Face(i) => if arena.players[*i].out.is_some() { Color::srgb(0.42, 0.42, 0.48) } else { Color::WHITE },
            Hud::Skull(i) => {
                if let Some(mut v) = vis {
                    v.set_if_neq(show(arena.players[*i].out.is_some()));
                }
                continue;
            }
        };
        if let Some(mut img) = img.filter(|i| i.color != color) {
            img.color = color;
        }
    }
}

/// Со спины шарик прилетает туда, где перекрестье: у врага вплотную, вдали и у стены за ним.
#[cfg(test)]
#[test]
fn pellet_meets_the_crosshair() {
    let p = Vec2::new(40., -30.);
    for look in [Vec2::new(0.3, 0.), Vec2::new(2.8, 0.25), Vec2::new(-1.4, -0.2)] {
        let cam = behind(p, look, away(look).1).translation;
        let dir = look_dir(look);
        assert!((cam - eye_at(p)).dot(dir) < -20., "камера за спиной");
        for far in [24., 60., 200., 400.] {
            let mut hit = Vec3::ZERO;
            let shot = look_dir(converge(p, cam, look, |from, dir| {
                hit = from + dir * far;
                far
            }));
            let miss = (hit - eye_at(p)).cross(shot).length();
            assert!(miss < 0.1 && shot.dot(dir) > 0.9, "{look} {far}: мимо на {miss}");
        }
        // вплотную сводим не ближе 24: пистолет не выворачивает вбок
        assert!(look_dir(converge(p, cam, look, |_, _| 1.)).dot(dir) > 0.9);
    }
}
