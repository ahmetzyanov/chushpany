//! Картинка «Стрелки»: квартал в объёме, камера из глаз или со спины, мышь, прицел.
//! Лепные чушпаны, предметы и оружие — общие с «Балконом».
use super::*;
use crate::{
    art::{Art, ArtLoader, gun_rect},
    clay::{Hands, doll::Blow},
    flow::AppState,
    minigames::{
        tricks,
        weapons::SWAP,
        balkon::view::{Cast, Gait, Leaves, Stage, Troupe, act, aimed, around, chance, cover, dress, eyes, flash, flashes, flat_off, fly, hedge, house, lay, leaf, lift, narrow, part, recoil, scrawled, shades, smooth, sprite, stamp, tree, tube, LENS, Scope},
        on_screen,
    },
    net::LocalInput,
    palette,
    settings::{Ctl, Opt, Settings},
    space::{self, Depth3d, Eyes, Inside, Lay, Light, Shape, Sheet3d, Wires},
    ui::{self, Ico, Icon, Modal, Press, ico},
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    input::mouse::AccumulatedMouseMotion,
    window::{CursorOptions, PrimaryWindow},
};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Цвета команд на кольцах и портретах.
const TEAM_COLORS: [Color; 4] = [Color::srgb(0.16, 0.8, 1.), Color::srgb(1., 0.8, 0.1), Color::srgb(1., 0.26, 0.68), Color::srgb(0.5, 1., 0.2)];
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
    /// Мои глаза в мире и завал головы.
    eye: Vec3,
    roll: f32,
    back: f32,
    /// Мышь у игры: курсор спрятан и заперт в окне.
    held: bool,
    /// Держит прицел; насколько ствол уже у глаза; во сколько раз из-за этого медленнее мышь.
    zoom: bool,
    restored: bool,
    ads: f32,
    slow: f32,
    /// За кем камера и как стоит, взгляд, где камера сейчас, откуда и сколько уже переезжает.
    who: (usize, Cam),
    soft: Vec2,
    cam: Transform,
    from: Transform,
    move_t: f32,
    /// Походка: качается взгляд; пистолет отстаёт от мыши.
    stride: Stride,
    drag: Vec2,
    /// Сколько ещё видна метка попадания; сколько попаданий было.
    mark: f32,
    hits: u32,
    heads: u32,
    /// Последнее попадание — в голову.
    head: bool,
    /// По каждому: какой выстрел уже дымил, что делали ноги — для гильз и пыли.
    seen: Vec<(f32, Act, bool)>,
    /// По каждому: где было острие ножа кадр назад — от него тянется след.
    tips: Vec<Option<Vec3>>,
}

impl Sight {
    /// Камера доехала до места: видно перекрестье, а из глаз — и лапы.
    fn aiming(&self) -> bool {
        self.who.1 != Cam::Round && self.move_t > 0.8
    }
    /// Глаз в трубе драгуновки.
    fn scoped(&self, gun: Weapon) -> bool {
        gun == Weapon::Rifle && self.who.1 == Cam::Eyes && self.ads >= LENS
    }
}

impl Stage for Arena {
    const GAME: Game = G;
    fn light(&self) -> Light {
        light(&self.things)
    }
    fn armed(&self, i: usize) -> bool {
        self.players[i].out.is_none() && !self.end.over()
    }
    fn weapon(&self, i: usize) -> Option<Weapon> {
        // у выбывшего ствол падает рядом
        (self.armed(i) || self.players[i].out.is_some()).then(|| self.players[i].arms.gun())
    }
    fn aim(&self, i: usize) -> Option<Vec3> {
        let f = &self.players[i];
        self.armed(i).then(|| look_dir(f.look))
    }
    fn vel(&self, i: usize) -> Vec2 {
        self.players[i].vel
    }
    /// Насколько ствол опущен на бегу. Перезаряжает и на бегу перед собой.
    fn run(&self, i: usize) -> f32 {
        let f = &self.players[i];
        let load = f.arms.loading().map_or(0., |(_, k)| smooth((0.5 - (k - 0.5).abs()) * 8.));
        smooth(f.m.run / RAISE) * (1. - load)
    }
    fn moves(&self, i: usize) -> Option<&Moves> {
        Some(&self.players[i].m)
    }
    fn fallen(&self, i: usize) -> Option<Blow> {
        let f = &self.players[i];
        f.out.map(|_| f.blow)
    }
    fn boxes(&self) -> impl Iterator<Item = [Vec3; 2]> {
        self.boxes.iter().copied()
    }
    fn tint(&self, _: usize) -> LinearRgba {
        LinearRgba::WHITE
    }
}

/// Спрайты за чушпаном: круг цвета команды и тень.
#[derive(Component, Clone)]
struct Tag(usize, Part);
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Ring,
    Shadow,
}
/// Метка над своим: на экране, поэтому видна сквозь стены.
#[derive(Component, Clone)]
struct Mate(usize);
/// Стена зоны.
#[derive(Component, Clone)]
struct Edge(Vec2);
/// Мелочь в воздухе: пыль, дым из ствола, гильзы. Летит, растёт, тает.
#[derive(Component, Clone)]
pub(crate) struct Bit {
    pub vel: Vec3,
    /// Тянет вниз; гильза от земли отскакивает.
    pub fall: f32,
    pub size: [f32; 2],
    pub age: f32,
    pub life: f32,
    pub alpha: f32,
    pub spin: f32,
}
/// Экран: перекрестье, метка попадания, край зоны, стрелка к середине, жизни, патроны, морды.
#[derive(Component, Clone, PartialEq)]
pub(crate) enum Hud {
    Cross,
    /// Красная точка в коллиматоре.
    Dot,
    Mark,
    Burn,
    Home,
    Life(u8),
    /// Патроны в магазине: сколько — числом и каждый по отдельности.
    Ammo,
    Round(u8),
    /// Ствол в столбике: основной, пистолет и нож (`Arms::hand`). Который в лапах — ярче и крупнее.
    Gun(u8),
    /// Строка столбика: клавиша и ствол.
    Slot(u8),
    Face(usize),
    Skull(usize),
}

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Sight>();
    r.comp::<Tag>();
    r.comp::<Edge>();
    r.comp::<Mate>();
    r.comp::<Bit>();
    r.comp::<Hud>();
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(OnExit(G), (space::leave, cleanup))
        .add_systems(PreUpdate, take_aim.after(crate::emote::wheel::choose).run_if(crate::emote::wheel::aiming).run_if(on_screen(G)))
        .add_systems(EachFrame, (camera, stand, hold, dress::<Arena>, act::<Arena>, flash, sparks, bits, fly, screen, mates, hitboxes).chain().run_if(on_screen(G)));
}

fn cleanup(mut commands: Commands, mut cursors: Query<&mut CursorOptions>) {
    for mut c in &mut cursors {
        crate::cursor::release(&mut c);
    }
    commands.remove_resource::<Arena>();
}

// ---------------------------------------------------------------- двор

fn light(things: &[Thing]) -> Light {
    let lamps = LAMPS.map(|l| lamp(l).extend(92.));
    let shops = things.iter().filter(|t| matches!(t.kind, Kind::Prop(Prop::Kiosk) | Kind::Boiler)).map(|t| t.at.extend(78.));
    Light::new(lamps.into_iter().chain([Vec3::new(0., 0., 84.)]).chain(shops).take(24), Vec2::new(420., 1300.))
}

pub(in crate::minigames) fn raise(s: &mut Shape, t: &Thing) {
    let (from, size) = (s.len(), t.kind.size());
    match t.kind {
        Kind::Prop(p) => cover(s, p, Vec2::ZERO),
        Kind::Booth => scrawled(s, Vec3::ZERO, size, 0., around(leaf::BOOTH, part(leaf::BOOTH, (0.4, 1.), (0., 1.))), leaf::ROOF, &leaf::BOOTH_SAYINGS),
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
    commands.insert_resource(Sight { look, shot: look, slow: 1., who: (usize::MAX, Cam::Round), ..default() });
    commands.insert_resource(Troupe::new(roster.len()));
    if cast.is_none() {
        commands.insert_resource(Cast::default());
    }
    let leaves = leaves.map_or_else(|| Leaves::load(&mut ld), |l| l.clone());
    commands.insert_resource(leaves.clone());
    let scope = DespawnOnExit(G);
    let light = light(&arena.things);

    let yard = meshes.add(scenery(&arena.things).mesh());
    space::under(&mut commands, (&mut depths, &mut sheets), yard, Sheet3d { light, ..Sheet3d::new(leaves.0) }, (NoFrustumCulling, scope.clone()));
    let mut ground = Shape::new(Vec2::ONE);
    let out = EDGE + 4.;
    lay(&mut ground, (-out.x, out.x), (-out.y, out.y), 0., [0., 0., 1., 1.], Vec2::new(280., 210.), 1.);
    ground.sky();
    commands.spawn((Mesh2d(meshes.add(ground.mesh())), MeshMaterial2d(sheets.add(Sheet3d { lay: Lay::Solid, light, ..Sheet3d::new(leaves.1) })), NoFrustumCulling, scope.clone()));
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
        let at = arena.home[i];
        let e = spawn_critter(&mut commands, &art, &roster, i, at);
        commands.entity(e).queue(flat_off);
        commands.entity(e).remove::<YSort>().insert((Body::new(i), Transform::from_translation(at.extend(0.)), scope.clone()));
        let color = TEAM_COLORS[arena.team[i] as usize];
        let hidden = || (Transform::default(), Visibility::Hidden, scope.clone());
        commands.spawn((Tag(i, Part::Shadow), sprite(&art.soft_shadow, Vec2::splat(19.), Color::BLACK.with_alpha(0.6)), hidden()));
        commands.spawn((Tag(i, Part::Ring), sprite(&art.ring_hd, Vec2::splat(15.), color), hidden()));
        if i != me && arena.team[i] == arena.team[me] {
            let node = Node { position_type: PositionType::Absolute, width: Val::Px(MARK), height: Val::Px(MARK), ..default() };
            commands.spawn((Mate(i), ImageNode::new(arrow.clone()).with_color(color), node, ZIndex(-2), Visibility::Hidden, scope.clone()));
        }
    }
    flashes(&mut commands, &mut images, DespawnOnExit(G), roster.ids());

    // ---- экран
    let arms = &arena.players[me].arms;
    sights(&mut commands, &mut images, &art, scope.clone(), arms.main, arena.range != Range::Off);
    commands.spawn((full(), ZIndex(-1), scope.clone())).with_child((Hud::Home, ico(Icon::Arrow, 54., palette::RED), UiTransform::default(), Visibility::Hidden));
    // кто ещё в игре: морды в кольцах цвета команды, своя команда первой; я — в светлом ободке
    let mut teams: Vec<u8> = arena.team.clone();
    teams.sort_by_key(|&t| (t != arena.team[me], t));
    teams.dedup();
    commands.spawn((Node { position_type: PositionType::Absolute, width: Val::Percent(100.), top: Val::Px(84.), justify_content: JustifyContent::Center, column_gap: Val::Px(26.), ..default() }, scope)).with_children(|c| {
        for t in teams {
            c.spawn(Node { column_gap: Val::Px(7.), ..default() }).with_children(|c| {
                for i in roster.ids().filter(|&i| arena.team[i] == t) {
                    let ring = Node { width: Val::Px(46.), height: Val::Px(46.), border: UiRect::all(Val::Px(3.5)), border_radius: BorderRadius::MAX, align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
                    let mut face = c.spawn((Hud::Face(i), art.face(roster.players[i].character), ring, BorderColor::all(TEAM_COLORS[t as usize]), BackgroundColor(palette::INK)));
                    if i == me {
                        face.insert(Outline::new(Val::Px(2.5), Val::Px(1.), palette::CREAM));
                    }
                    face.with_child((Hud::Skull(i), ico(Icon::Skull, 26., palette::CREAM), Visibility::Hidden));
                }
            });
        }
    });
}

fn full() -> Node {
    Node { position_type: PositionType::Absolute, width: Val::Percent(100.), height: Val::Percent(100.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }
}

/// Экран стрелка: перекрестье, труба, метка попадания, жизни, стволы и патроны. Дальше ими заведует `aimer`.
/// `buy` — основной ствол меняют в окне: показать клавишу.
pub(crate) fn sights(commands: &mut Commands, images: &mut Assets<Image>, art: &Art, scope: impl Bundle + Clone, main: Weapon, buy: bool) {
    tube(commands, images, scope.clone());
    let rim = stamp(images, 320, 180, 255, |p| ((p / Vec2::new(16. / 9., 1.)).length() - 0.55).max(0.).powf(1.5) * 1.1);
    let none = Color::NONE;
    commands.spawn((Hud::Burn, ImageNode::new(rim).with_color(none), full(), ZIndex(-3), scope.clone()));
    commands.spawn((full(), ZIndex(-1), scope.clone())).with_child((Hud::Cross, ImageNode::default(), Node::default()));
    let dot = stamp(images, 32, 32, 255, |p| (0.9 - p.length()) * 8.);
    commands.spawn((full(), ZIndex(-1), scope.clone())).with_child((Hud::Dot, ImageNode::new(dot).with_color(none), Node { width: Val::Px(6.5), height: Val::Px(6.5), ..default() }));
    commands.spawn((full(), ZIndex(-1), scope.clone())).with_child((Hud::Mark, ImageNode::default().with_color(none), Node { width: Val::Px(62.), height: Val::Px(62.), ..default() }));
    let row = Node { position_type: PositionType::Absolute, width: Val::Percent(100.), bottom: Val::Px(56.), justify_content: JustifyContent::Center, column_gap: Val::Px(6.), ..default() };
    commands.spawn((row, ZIndex(-1), scope.clone())).with_children(|c| {
        for k in 0..3 {
            c.spawn((Hud::Life(k), ico(Icon::Heart, 40., palette::RED)));
        }
    });
    // магазин справа внизу: патроны стоят в ряд, пустые места темнеют
    let shell = stamp(images, 24, 64, 255, |p| {
        // p.y вниз: сверху пуля, ниже гильза с проточкой
        let half = if p.y < -0.25 { 0.29 * (1. - ((-0.25 - p.y) / 0.7).powi(2)).max(0.).sqrt() } else if (0.7..0.78).contains(&p.y) { 0.24 } else { 0.33 };
        ((half - p.x.abs()) * 20.).min((0.95 - p.y.abs()) * 20.).min(((p.y + 0.25).abs() - 0.03) * 30.)
    });
    let corner = Node { position_type: PositionType::Absolute, right: Val::Px(26.), bottom: Val::Px(60.), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, row_gap: Val::Px(2.), ..default() };
    commands.spawn((corner, ZIndex(-1), scope)).with_children(|c| {
        // стволы столбиком: клавиша слева, картинка прижата вправо, без подложек
        for (side, key, gun) in [(0, Ctl::Main, main), (1, Ctl::Side, Weapon::Pistol), (2, Ctl::Knife, Weapon::Knife)] {
            c.spawn((Hud::Slot(side), ui::hbox(8.))).with_children(|c| {
                if side == 0 && buy {
                    // на полигоне основной ствол меняют (`debug::buy`)
                    ui::key(c, "B".into(), 0.8, false, false);
                    c.spawn(ico(Icon::Undo, 20., palette::CREAM));
                }
                c.spawn(ui::cue_big(Press::Do(key), 0.8));
                let r = gun_rect(gun);
                let pic = Node { width: Val::Px(52. * r.width() / r.height()), height: Val::Px(52.), ..default() };
                c.spawn(Node { width: Val::Px(140.), justify_content: JustifyContent::FlexEnd, ..default() })
                    .with_child((Hud::Gun(side), ImageNode { rect: Some(r), ..ImageNode::new(art.guns.clone()) }, pic, UiTransform::default()));
            });
        }
        c.spawn((Hud::Ammo, ui::big("", 46., palette::CREAM), ui::shadow(32., palette::INK)));
        c.spawn(Node { column_gap: Val::Px(1.), ..default() }).with_children(|c| {
            for k in 0..30 {
                c.spawn((Hud::Round(k), ImageNode::new(shell.clone()), Node { width: Val::Px(8.), height: Val::Px(21.), ..default() }));
            }
        });
    });
}

// ---------------------------------------------------------------- управление

/// Мышь (или правый стик, или стрелки) крутит головой, левая кнопка стреляет, правая вскидывает ствол к глазу. Дальше взгляд и ход едут вместе (`pack`).
#[allow(clippy::too_many_arguments)]
fn take_aim(
    arena: Option<Res<Arena>>,
    roster: Res<Roster>,
    state: Res<State<AppState>>,
    modals: Query<(), With<Modal>>,
    time: Res<Time<Real>>,
    (mut prefs, mut filter): (ResMut<crate::settings::Settings>, Local<Vec2>),
    (mut wheel, mut zoom): (MessageReader<bevy::input::mouse::MouseWheel>, Local<(bool, bool)>),
    (mouse, motion, keys): (Res<ButtonInput<MouseButton>>, Res<AccumulatedMouseMotion>, Res<ButtonInput<KeyCode>>),
    pads: Query<&Gamepad>,
    (inside, effects, troupe): (Res<Inside>, Res<Effects>, Res<Troupe>),
    bodies: Query<(&Body, &Transform)>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut local: ResMut<LocalInput>,
    mut sight: ResMut<Sight>,
) {
    let Some(arena) = arena else { return };
    let me = eyes(&roster);
    let on = !roster.players[me].is_bot && *state.get() == AppState::MiniGame && modals.is_empty() && !arena.end.over();
    if let Ok((w, mut c)) = windows.single_mut() {
        crate::cursor::sync(&mut c, on && w.focused, false, mouse.just_pressed(MouseButton::Left), &mut sight.held);
        if !sight.held {
            *filter = Vec2::ZERO;
        }
    }
    // под гипнозом кнопки мыши меняются местами: стреляет правая — она же второе действие, целится левая
    let swap = effects.has(me, Effect::Swap);
    let roll = wheel.read().map(|m| m.y).sum::<f32>();
    let aiming = on;
    if !aiming {
        *zoom = default();
    }
    sight.zoom = aiming && crate::settings::hold(&mut zoom, prefs.aim(&keys, &mouse, &pads, swap), prefs.on(crate::settings::Opt::Zoom));
    if !on {
        return;
    }
    let dt = time.delta_secs();
    let it = &mut local.it;
    let arms = &arena.players[me].arms;
    if !sight.restored {
        sight.restored = true;
        if prefs.on(crate::settings::Opt::Remember) && !it.main && !it.knife && !it.side {
            (it.main, it.side, it.knife) = (prefs.last_hand == 0, prefs.last_hand == 1, prefs.last_hand == 2);
        }
    }
    if prefs.on(crate::settings::Opt::Remember) && arms.idle() && prefs.last_hand != arms.hand && !it.main && !it.side && !it.knife {
        prefs.last_hand = arms.hand;
    }
    arms.assist(it, &prefs, 7, roll);
    let turn = space::turn_head(&prefs, &mut filter, if sight.held { motion.delta } else { Vec2::ZERO }, &keys, &pads, it, dt)
        * sight.slow
        * prefs.zoom_speed(sight.ads, arms.gun() == Weapon::Rifle);
    // Отправляем обе физические кнопки отдельно от бега. Перестановка в Effects
    // одинакова для человека, сетевого игрока и бота. Учитываем режим прицела «по нажатию».
    use crate::settings::Bind;
    it.action |= prefs.active(Bind::Fire, &keys, &mouse, true);
    it.alt |= prefs.active(Bind::Aim, &keys, &mouse, true);
    for pad in &pads {
        it.action |= pad.just_pressed(GamepadButton::RightTrigger2);
        it.alt |= pad.just_pressed(GamepadButton::LeftTrigger2);
    }
    let fire = prefs.active(if swap { Bind::Aim } else { Bind::Fire }, &keys, &mouse, false)
        || pads.iter().any(|p| p.pressed(if swap { GamepadButton::LeftTrigger2 } else { GamepadButton::RightTrigger2 }));
    (it.action_held, it.ads) = if swap { (sight.zoom, fire) } else { (fire, sight.zoom) };
    it.alt_held &= !sight.zoom;
    sight.look = Vec2::new(wrap(sight.look.x + turn.x), (sight.look.y + turn.y).clamp(troupe.floor(), PITCH));
    sight.drag = (sight.drag + turn).clamp_length_max(0.35);
    sight.shot = if inside.0 {
        sight.look
    } else {
        let foes = bodies.iter().filter(|b| !b.0.out && arena.team[b.0.i] != arena.team[me]).map(|b| (b.0.i, pos(b.1)));
        converge(sight.eye, chase(sight.eye, sight.look, sight.back).translation, sight.look, |from, dir| arena.gaze(from, dir, foes, 0).0)
    };
    it.aim = pack(sight.shot);
}

// ---------------------------------------------------------------- каждый кадр

/// От головы до камеры за спиной: чушпан левее середины и не закрывает перекрестье.
pub(crate) fn away(look: Vec2) -> (Vec3, f32) {
    let dir = look_dir(look);
    let v = dir * -27. + dir.cross(Vec3::Z).normalize_or(Vec3::X) * 8. + Vec3::Z * 5.;
    (v.normalize(), v.length())
}

pub(crate) fn behind(p: Vec2, look: Vec2, back: f32) -> Transform {
    Transform::from_translation(p.extend(EYE + 3.) + away(look).0 * back).looking_to(look_dir(look), Vec3::Z)
}

/// То же для чушпана, чьи глаза в `eye`: камера садится и выглядывает вместе с ним.
pub(crate) fn chase(eye: Vec3, look: Vec2, back: f32) -> Transform {
    let mut cam = behind(eye.truncate(), look, back);
    cam.translation.z += eye.z - EYE;
    cam
}

/// Глаза чушпана: высота, наклон и присед едут в его `Transform`, поэтому своё движение — без ожидания сервера.
pub(crate) fn head(tf: &Transform, yaw: f32) -> Vec3 {
    Moves { z: tf.translation.z, lean: (tf.scale.y - 1.) * 100., sink: (tf.scale.z - 1.) * 100., ..default() }.eye(pos(tf), yaw)
}

/// Походка от первого лица: шаг качает камеру и оружие. Одна на все игры «из глаз».
/// Размах идёт за скоростью, без порога: у стены и с места не дёргает, а на бегу почти не растёт — не укачивает.
#[derive(Clone, Copy, Default)]
pub(crate) struct Stride {
    /// Насколько разошёлся, 0..1.
    pub go: f32,
    step: f32,
}

impl Stride {
    /// `fast` — с какой скоростью идёт; в воздухе, подкате и нырке — ноль.
    pub fn walk(&mut self, fast: f32, dt: f32) {
        self.go += ((fast / SPEED).min(1.) - self.go) * (1. - (-7. * dt).exp());
        self.step += fast * dt * 0.085;
    }
    /// На сколько сдвинуты глаза: вбок и вверх.
    pub fn eyes(&self, run: f32, ads: f32) -> Vec2 {
        Vec2::new(self.step.sin() * 0.16, (self.step * 2.).sin() * 0.13) * self.go * (1. + run * 0.25 - ads * 0.6)
    }
    /// На сколько сдвинуто оружие и как оно качается, −1..1.
    pub fn hands(&self, run: f32) -> (Vec2, f32) {
        (Vec2::new(self.step.sin() * 0.2, (self.step * 2.).cos() * -0.1) * self.go * (1. + run * 0.3), self.step.sin() * self.go * 0.5)
    }
}

/// Куда целиться чушпану с глазами в `eye`, чтобы шарик попал туда, где перекрестье камеры со спины (`cam`).
/// `gaze` — сколько от точки до первого на пути. Ближе вытянутой лапы не сводим: пистолет уехал бы вбок.
pub(crate) fn converge(eye: Vec3, cam: Vec3, look: Vec2, gaze: impl FnOnce(Vec3, Vec3) -> f32) -> Vec2 {
    let dir = look_dir(look);
    // что стоит между камерой и чушпаном, перекрестью не мешает
    let from = cam + dir * (eye - cam).dot(dir).max(0.);
    let to = (from + dir * gaze(from, dir).max(24.) - eye).normalize();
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
    let Some(body) = critters.iter().find(|c| c.0.player == who.0).map(|c| *c.1) else { return };
    let p = body.translation.truncate();
    let f = &arena.players[who.0];
    let mine = who.0 == me && !roster.players[me].is_bot;
    if who != sight.who {
        if who.0 != sight.who.0 {
            sight.soft = f.look;
            (sight.hits, sight.heads) = (f.hits, f.heads);
            sight.ads = 0.;
        }
        // первый кадр раунда — сразу на месте
        sight.move_t = if sight.who.0 == usize::MAX { 1. } else { 0. };
        (sight.who, sight.from) = (who, sight.cam);
    }
    // чужой взгляд приходит тактами, свой — сразу
    let turn = Vec2::new(wrap(f.look.x - sight.soft.x), f.look.y - sight.soft.y) * ease(18.);
    sight.soft = if mine { sight.look } else { Vec2::new(wrap(sight.soft.x + turn.x), sight.soft.y + turn.y) };
    sight.at = p;
    let eye = head(&body, sight.soft.x);
    // высоту чужих такты отдают ступеньками — сглаживаем
    sight.eye = if sight.eye.distance(eye) > 40. || sight.move_t == 0. { eye } else { eye.truncate().extend(sight.eye.z + (eye.z - sight.eye.z) * ease(28.)) };
    let eye = sight.eye;
    // завал: в подкате и нырке, а выглядывая — в ту сторону
    let tip = match f.m.act {
        Act::Slide => 0.04,
        Act::Dive => -0.03,
        Act::Belly => 0.02,
        Act::Walk => (body.scale.y - 1.) * 5.,
    };
    sight.roll += (tip - sight.roll) * ease(8.);
    if !mine {
        sight.shot = sight.soft;
    }
    // стена за спиной придвигает камеру сразу, а отъезжает та плавно
    let (back, long) = away(sight.soft);
    let far = strike(&arena.boxes, eye + Vec3::Z * 3., back, long).map_or(long, |h| (h.0 - 1.5).max(4.));
    sight.back = if sight.back == 0. { far } else { far.min(sight.back + (far - sight.back) * ease(6.)) };
    sight.stride.walk(if f.m.act == Act::Walk && f.m.ground { f.vel.length() } else { 0. }, dt);
    let goal = if who.1 == Cam::Back {
        chase(eye, sight.soft, sight.back)
    } else if who.1 == Cam::Eyes {
        let dir = look_dir(sight.soft);
        let sway = sight.stride.eyes(arena.run(who.0), sight.ads);
        let side = dir.cross(Vec3::Z).normalize_or(Vec3::X);
        let mut at = Transform::from_translation(eye + side * sway.x + Vec3::Z * sway.y).looking_to(dir, Vec3::Z);
        at.rotation *= Quat::from_rotation_z(-sight.roll);
        at
    } else {
        // со стороны: сзади-сверху, медленно вокруг; стена не заслоняет
        let since = clock.elapsed - f.out.or(arena.end.at).unwrap_or(clock.elapsed);
        let a = sight.soft.x + since * 0.35 + 0.5;
        // смотрит на своё тело, куда бы оно ни упало
        let head = troupe.corpse(who.0).map_or(p.extend(11.), |c| c + Vec3::Z * 3.);
        let back = Vec3::new(-a.cos(), -a.sin(), 0.55).normalize();
        let far = strike(&arena.boxes, head, back, 48.).map_or(48., |h| (h.0 - 2.5).max(6.));
        Transform::from_translation(head + back * far).looking_at(head, Vec3::Z)
    };
    sight.move_t = (sight.move_t + dt * 2.4).min(1.);
    let k = sight.move_t * sight.move_t * (3. - 2. * sight.move_t);
    let from = sight.from;
    sight.cam = Transform::from_translation(from.translation.lerp(goal.translation, k)).with_rotation(from.rotation.slerp(goal.rotation, k));
    *tf = sight.cam;
    // камера у самой головы — фигуру не рисуем: своими глазами себя не видно, а у стены она закрыла бы двор
    let near = who.1 != Cam::Round && sight.cam.translation.distance(eye) < 9.;
    troupe.hide = near.then_some(who.0);
    // вскидывает, когда ствол опущен после бега; в нырке и на пузе не до прицела
    let gun = f.arms.gun();
    let up = gun != Weapon::Knife && sight.zoom && how != Cam::Round && f.m.run <= 0. && matches!(f.m.act, Act::Walk | Act::Slide) && f.arms.idle();
    if mine {
        lift(&mut sight.ads, up, gun, dt);
    } else {
        sight.ads = f.arms.ads;
    }
    let wide = view.fov.to_radians();
    let fov = match how {
        Cam::Eyes => narrow(wide, gun, sight.ads, troupe.gait[who.0].kick),
        // со спины ствола у глаза нет: камера просто ближе
        _ => narrow(wide, Weapon::Ak, sight.ads, 0.),
    };
    sight.slow = (fov * 0.5).tan() / (wide * 0.5).tan();
    space::set_fov(&mut lens, fov);
    if let Projection::Perspective(p) = &mut *lens {
        p.near = 1.;
    }
}

/// Круги, тени, метки своих и стены зоны.
#[allow(clippy::type_complexity)]
fn stand(
    settings: Res<crate::settings::Settings>,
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
        let shade = troupe.shade(*i, at[*i]).filter(|_| *part == Part::Shadow);
        let on = (arena.players[*i].out.is_none() || shade.is_some()) && (*part != Part::Shadow || settings.shadow(cam, at[*i]));
        vis.set_if_neq(if on && troupe.hide != Some(*i) { Visibility::Visible } else { Visibility::Hidden });
        *tf = match part {
            Part::Shadow => Transform::from_translation(shade.unwrap_or(at[*i]).with_z(0.6)),
            Part::Ring => Transform::from_translation(at[*i] + Vec3::Z * 0.7),
        };
    }
    let safe = arena.zone(arena.end.at.unwrap_or(clock.elapsed));
    const TALL: f32 = 84.;
    for (Edge(d), mut tf, mut s, mut vis) in &mut edges {
        vis.set_if_neq(if safe.x < EDGE.x - 2. { Visibility::Visible } else { Visibility::Hidden });
        let along = d.perp();
        tf.translation = (*d * safe).extend(TALL * 0.5);
        tf.rotation = Quat::from_mat3(&Mat3::from_cols(along.extend(0.), Vec3::Z, along.extend(0.).cross(Vec3::Z)));
        s.custom_size = Some(Vec2::new((along.abs() * safe * 2.).max_element(), TALL));
    }
}

/// Ширина метки своего на экране.
const MARK: f32 = 28.;

/// Метки своих: над головой, где бы тот ни стоял.
fn mates(
    arena: Res<Arena>,
    sight: Res<Sight>,
    (ui_scale, look): (Res<UiScale>, Res<crate::look::Look>),
    cams: Query<&Camera, With<Camera2d>>,
    bodies: Query<(&Body, &Transform)>,
    mut marks: Query<(&Mate, &mut Node, &mut Visibility)>,
) {
    let Ok(cam) = cams.single() else { return };
    // камеру этого кадра ещё не разнесли по `GlobalTransform`
    let from = GlobalTransform::from(sight.cam);
    let k = ui_scale.0.max(0.01);
    for (Mate(i), mut node, mut vis) in &mut marks {
        let shown = *i != sight.who.0 && arena.players[*i].out.is_none() && !arena.end.over();
        let at = bodies.iter().find(|b| b.0.i == *i).filter(|_| shown).and_then(|b| cam.world_to_viewport(&from, pos(b.1).extend(26.)).ok());
        vis.set_if_neq(if at.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let (Some(v), Some(screen)) = (at, cam.logical_viewport_size()) {
            let v = look.bent(v, screen);
            (node.left, node.top) = (Val::Px(v.x / k - MARK * 0.5), Val::Px(v.y / k - MARK));
        }
    }
}

/// Что лапы чушпана делают со стволом: перезаряжают, меняют, режут, крутят от скуки. Кладёт в `Gait::trick` — его видно
/// и своими глазами, и со стороны, — а звук отдаёт: свой слышно, чужие нет.
pub(crate) fn fiddle(g: &mut Gait, arms: &Arms, busy: bool, dt: f32) -> Option<Sfx> {
    let gun = arms.gun();
    // В середине смены ствол уже новый — даём доиграть его доставание.
    let stowing = arms.swap > SWAP * 0.5;
    // меньше стало — оружие другое, счёт заново
    let ask = arms.shows > std::mem::replace(&mut g.shows, arms.shows);
    // от скуки не перезаряжает: патроны настоящие
    g.flair.shots = 0;
    let (mut k, sound) = match arms.loading() {
        Some((l, k)) => g.flair.reload(gun, (l.dry, l.n, k)),
        None => match arms.cut {
            Some((kind, t)) if arms.swap <= 0. && t < tricks::cut_len(kind) => (g.flair.strike(gun, kind, t), None),
            _ => g.flair.step(dt, gun, g.kick, busy || stowing, ask, rand::random()),
        },
    };
    // при смене один ствол уходит вниз, а другой достаёт уже трюк
    if stowing {
        let down = tricks::stow(2. - arms.swap / SWAP * 2.);
        if gun == Weapon::Knife {
            k.palm += down.at * 0.7;
            k.turn += down.turn * 0.45;
        } else {
            k.turn += down.turn;
        }
        k.at += down.at;
    }
    g.trick = k;
    sound
}

/// Ствол в лапах у того, чьими глазами смотрим; трюки — у всех.
#[allow(clippy::too_many_arguments)]
fn hold(
    opts: Res<Settings>,
    arena: Res<Arena>,
    view: Res<Eyes>,
    time: Res<Time>,
    mut sight: ResMut<Sight>,
    mut troupe: ResMut<Troupe>,
    bodies: Query<&Body>,
    cams: Query<&Transform, With<Camera2d>>,
    (clock, mut sfx): (Res<RoundClock>, MessageWriter<Sfx>),
) {
    let Ok(cam) = cams.single() else { return };
    let (dt, over) = (time.delta_secs(), arena.end.over());
    let on = sight.who.1 == Cam::Eyes && sight.aiming() && !sight.scoped(arena.players[sight.who.0].arms.gun()) && troupe.hide.is_some_and(|i| arena.players[i].out.is_none());
    for b in &bodies {
        let (f, g) = (&arena.players[b.i], &mut troupe.gait[b.i]);
        g.kick = if b.out || over || f.arms.gun() == Weapon::Knife { 0. } else { f.last_shot.map_or(0., |t| recoil(clock.elapsed - t)) };
        if f.out.is_some() {
            (g.flair, g.trick) = default();
            continue;
        }
        // трюк начинается, когда лапы уже видно, а не пока грузится модель или летит камера
        let mine = b.i == sight.who.0;
        if g.look.is_none() || mine && sight.who.1 == Cam::Eyes && !on {
            g.trick = default();
            continue;
        }
        let busy = f.m.run > 0. || f.arms.ads > 0. || f.m.act != Act::Walk || over;
        if let Some(sound) = fiddle(g, &f.arms, busy, dt).filter(|_| mine) {
            sfx.write(sound);
        }
    }
    sight.drag *= (-11. * dt).exp();
    troupe.grip = troupe.hide.filter(|_| on && opts.on(Opt::Model)).map(|i| {
        let (run, g) = (arena.run(i), &troupe.gait[i]);
        // шаг качает оружие, рывок мышью его заносит
        let (step, swing) = sight.stride.hands(run);
        let hands = Hands { weapon: arena.weapon(i), pull: g.kick, run, swing, ads: sight.ads, trick: g.trick, ..default() };
        aimed(cam, &view, 0.41, time.elapsed_secs(), hands, step, sight.drag)
    });
}

/// Дымок у дула и гильза из окна; `k` — во сколько раз мельче ствол перед глазами.
pub(crate) fn puffs(nose: Vec3, dir: Vec3, gun: Weapon, k: f32, r: &mut GameRng, mut spray: impl FnMut(Vec3, Bit)) {
    let (right, big) = (dir.cross(Vec3::Z).normalize_or(Vec3::X), if gun == Weapon::Rifle { 1.6 } else { 1. });
    for _ in 0..3 {
        let v = dir * r.range(8., 26.) + Vec3::new(r.range(-5., 5.), r.range(-5., 5.), r.range(1., 8.));
        let puff = Bit { vel: v * k, fall: 0., size: [1.6 * big * k, 6.5 * big * k], age: 0., life: r.range(0.25, 0.5) * big, alpha: 0.24, spin: r.range(0., TAU) };
        spray(nose, puff);
    }
    // от дула до окна гильзы
    let port = nose - dir * k * match gun {
        Weapon::Pistol | Weapon::Knife => 4.6,
        Weapon::Ak => 13.4,
        Weapon::Rifle => 14.8,
    };
    let v = right * r.range(20., 34.) + Vec3::Z * r.range(16., 28.) - dir * r.range(0., 9.);
    let shell = Bit { vel: v * k.max(0.6), fall: 110., size: [0.24 * big * k; 2], age: 0., life: 0.8, alpha: 1., spin: 18. };
    spray(port + right * 0.5 * k, shell);
}
pub(crate) fn shell() -> Sprite {
    Sprite::from_color(Color::srgb(0.86, 0.6, 0.22), Vec2::ZERO)
}

/// Чего нет в игре, а видно: дымок у дула, гильза из окна, пыль из-под лап.
#[allow(clippy::too_many_arguments)]
fn sparks(mut commands: Commands, art: Res<Art>, time: Res<Time>, arena: Res<Arena>, troupe: Res<Troupe>, mut sight: ResMut<Sight>, mut rng: ResMut<FxRng>, bodies: Query<(&Body, &Transform)>) {
    let mut spray = |at: Vec3, look: Sprite, bit: Bit| {
        commands.spawn((bit, look, Transform::from_translation(at), DespawnOnExit(G)));
    };
    let soft = |color: Color| sprite(&art.soft_shadow, Vec2::ZERO, color);
    let r = &mut rng.0;
    sight.seen.resize(arena.players.len(), (-1., Act::Walk, true));
    sight.tips.resize(arena.players.len(), None);
    for (b, tf) in &bodies {
        let (f, was) = (&arena.players[b.i], sight.seen[b.i]);
        // по сети такт могут переиграть: тот же выстрел второй раз не дымит
        let shot = f.last_shot.filter(|t| (t - was.0).abs() > 0.03);
        sight.seen[b.i] = (shot.unwrap_or(was.0), f.m.act, f.m.ground);
        // след за клинком, пока идёт взмах: дугой от прошлого кадра, чтобы не рвалась
        let tip = f.arms.cut.filter(|&(kind, t)| f.arms.gun() == Weapon::Knife && tricks::swinging(kind, t)).and_then(|c| Some((c.0, troupe.nose(b.i)?)));
        if let (Some((kind, nose)), Some(was)) = (tip, sight.tips[b.i]) {
            let k = troupe.grip.filter(|_| troupe.hide == Some(b.i)).map_or(1., |g| g.at.scale.x);
            let color = if kind == crate::minigames::weapons::STAB { Color::srgb(1., 0.25, 0.15) } else { Color::srgb(0.75, 0.92, 1.) };
            for n in 0..8 {
                // у глаза мелкое гаснет (`bits`), поэтому ярче обычного
                spray(was.lerp(nose, n as f32 / 8.), soft(color), Bit { vel: Vec3::ZERO, fall: 0., size: [1.6 * k, 0.2 * k], age: 0., life: 0.11, alpha: 1.5, spin: 0. });
            }
        }
        sight.tips[b.i] = tip.map(|t| t.1);
        if let (Some(_), Some(nose), Some(dir), Some(gun)) = (shot.filter(|_| f.arms.gun() != Weapon::Knife), troupe.nose(b.i), arena.aim(b.i), arena.weapon(b.i)) {
            // перед глазами ствол мельче: и дым, и гильза тоже
            let k = troupe.grip.filter(|_| troupe.hide == Some(b.i)).map_or(1., |g| g.at.scale.x);
            puffs(nose, dir, gun, k, r, |at, bit| {
                let look = if bit.fall > 0. { shell() } else { soft(Color::srgb(0.78, 0.76, 0.74)) };
                spray(at, look, bit);
            });
        }
        // оттолкнулся, приземлился, едет
        let (m, land) = (&f.m, f.m.ground && !was.2);
        let start = m.act != was.1 && m.act != Act::Walk;
        let n = if land || start { 9 } else { (matches!(m.act, Act::Slide | Act::Belly) && r.chance(time.delta_secs() * 45.)) as u8 };
        for _ in 0..if b.out { 0 } else { n } {
            let a = Vec2::from_angle(r.range(0., TAU)) * r.range(6., 24.) - if land { Vec2::ZERO } else { m.dir * 16. };
            let dust = Bit { vel: a.extend(r.range(2., 11.)), fall: 0., size: [3., r.range(8., 14.)], age: 0., life: r.range(0.35, 0.7), alpha: 0.2, spin: 0. };
            spray(tf.translation + (a * 0.12).extend(1.2), soft(Color::srgb(0.62, 0.56, 0.52)), dust);
        }
    }
}

pub(crate) fn bits(
    settings: Res<crate::settings::Settings>,
    mut commands: Commands,
    time: Res<Time>,
    cams: Query<&Transform, With<Camera2d>>,
    mut list: Query<(Entity, &mut Bit, &mut Transform, &mut Sprite), Without<Camera2d>>,
) {
    let Ok(cam) = cams.single() else { return };
    let dt = time.delta_secs();
    for (e, mut b, mut tf, mut s) in &mut list {
        b.age += dt;
        if b.age >= b.life || !settings.particle(e) {
            commands.entity(e).despawn();
            continue;
        }
        let (k, shell) = (b.age / b.life, b.fall > 0.);
        b.vel.z -= b.fall * dt;
        // пыль и дым вязнут в воздухе
        if !shell {
            b.vel *= (-3.5 * dt).exp();
        }
        tf.translation += b.vel * dt;
        if shell && tf.translation.z < 0.5 {
            tf.translation.z = 0.5;
            b.vel *= Vec3::new(0.5, 0.5, -0.45);
        }
        tf.rotation = cam.rotation * Quat::from_rotation_z((1. + b.age) * b.spin);
        let size = b.size[0] + (b.size[1] - b.size[0]) * (1. - (1. - k) * (1. - k));
        // гильза — палочкой
        s.custom_size = Some(Vec2::new(size, if shell { size * 3.4 } else { size }));
        // сквозь облако проходят, а не смотрят в него
        let near = if shell { 1. } else { ((tf.translation.distance(cam.translation) - 1.5) / 12.).clamp(0.12, 1.) };
        s.color.set_alpha(b.alpha * near * if shell { ((1. - k) * 5.).min(1.) } else { 1. - k });
    }
}

fn hitboxes(mut wires: Wires, roster: Res<Roster>, arena: Res<Arena>, troupe: Res<Troupe>, bodies: Query<(&Body, &Transform)>) {
    let live = bodies.iter().filter(|b| !b.0.out && troupe.hide != Some(b.0.i))
        .map(|b| arena.players[b.0.i].target_at(pos(b.1), 0));
    wires.draw(arena.boxes.iter().copied(), live, roster.me(), DespawnOnExit(G));
}

/// Что показать на экране стрелка. Общее у «Стрелки» и подвала: там без ствола (`arms` — `None`) одна точка взгляда.
pub(crate) struct Aimer<'a> {
    pub arms: Option<&'a Arms>,
    /// Не до экрана: выбыл, камера в пути.
    pub playing: bool,
    /// Камера из глаз; насколько ствол уже у глаза; отдача, 0..1.
    pub eyes: bool,
    pub ads: f32,
    pub kick: f32,
    /// Разброс (`shaky`), бежит ли, на чужом ли перекрестье.
    pub shaky: f32,
    pub run: bool,
    pub on_foe: bool,
    /// Метка попадания: сколько ещё видна, в голову ли.
    pub mark: f32,
    pub head: bool,
    pub guarded: bool,
    pub hp: u8,
    /// Ободок по краям экрана.
    pub rim: Color,
    /// Какие стволы есть — биты.
    pub own: u8,
}

impl Aimer<'_> {
    fn gun(&self) -> Option<Weapon> {
        self.arms.map(|a| a.gun())
    }
    /// Глаз в трубе драгуновки.
    pub fn scoped(&self) -> bool {
        self.playing && self.eyes && self.gun() == Some(Weapon::Rifle) && self.ads >= LENS
    }
    /// Сколько патронов показать: новые видны, когда магазин уже встал.
    fn left(&self) -> (u8, u8) {
        let Some(arms) = self.arms.filter(|a| self.playing && a.gun() != Weapon::Knife) else { return (0, 0) };
        let mag = make(arms.gun()).mag;
        (arms.loading().filter(|l| l.1 > 0.7).map_or(arms.left(), |l| (mag as f32 * ((l.1 - 0.7) / 0.2).min(1.)) as u8).max(arms.left()), mag)
    }
    /// Число патронов.
    pub fn count(&self, t: &mut Mut<Text>, c: &mut Mut<TextColor>) {
        let (left, mag) = self.left();
        let s = if mag > 0 { left.to_string() } else { String::new() };
        if t.0 != s {
            t.0 = s;
        }
        // последняя четверть — пора менять
        c.set_if_neq(TextColor(if left * 4 <= mag { palette::RED } else { palette::CREAM }));
    }
    /// Одна часть экрана: размер, поворот, картинка — и цвет, если его надо сменить.
    pub fn part(
        &self,
        options: &crate::settings::Settings,
        reticles: &crate::settings::reticle::Reticles,
        h: &Hud,
        node: &mut Mut<Node>,
        img: Option<&mut Mut<ImageNode>>,
        icon: Option<Mut<Ico>>,
        turn: Option<Mut<UiTransform>>,
    ) -> Option<Color> {
        let gun = self.gun();
        let (blade, playing) = (gun == Some(Weapon::Knife), self.playing);
        use crate::settings::Opt;
        // с калашом и пистолетом у глаза целятся точкой в стекле, а не перекрестьем
        let irons = if self.eyes && gun != Some(Weapon::Rifle) { self.ads } else { 0. };
        let mut square = |size: f32| (node.width, node.height) = (Val::Px(size), Val::Px(size));
        Some(match h {
            Hud::Cross => {
                let Some(arms) = self.arms else { return Some(Color::NONE) };
                if let Some(img) = img
                    && img.image != reticles.cross
                {
                    img.image = reticles.cross.clone();
                }
                let spread = if options.on(Opt::Dynamic) && !blade { arms.wide(self.shaky) * 15. } else { 0. };
                square(112. * (1. + spread));
                let opacity = options.factor(Opt::Opacity) * if options.on(Opt::Hide) { 1. - self.ads } else { 1. };
                if !playing || self.run || arms.swap > 0. { Color::NONE }
                else if arms.loading().is_some() { Color::srgb(1., 0.72, 0.25).with_alpha(opacity * 0.65) }
                else if arms.left() == 0 { palette::RED.with_alpha(opacity) }
                else { Color::WHITE.with_alpha(opacity * if arms.ready() { 1. } else { 0.55 }) }
            }
            Hud::Dot if gun.is_none() => {
                square(6.);
                palette::CREAM.with_alpha(if playing { 0.75 } else { 0. })
            }
            Hud::Dot => {
                // отдача подбросила пистолет — точка гаснет, пока тот не вернётся; у калаша стекло почти на месте, а очередь
                // чаще отдачи: точки не было бы видно вовсе
                let lost = if gun == Some(Weapon::Pistol) { self.kick * 4. } else { 0. };
                // красная точка коллиматора; на чужом разгорается
                square(if self.on_foe { 11. } else { 7. });
                Color::srgb(1., 0.1, 0.05).with_alpha(if playing { ((irons - 0.8) * 5.).min(1. - lost).max(0.) } else { 0. })
            }
            Hud::Mark => {
                let mark = if self.guarded { &reticles.guard } else { &reticles.marks[self.head as usize] };
                if let Some(img) = img
                    && img.image != *mark
                {
                    img.image = mark.clone();
                }
                square(if self.head { 88. } else { 62. });
                Color::WHITE.with_alpha(if playing { (self.mark / 0.12).clamp(0., 1.) } else { 0. })
            }
            Hud::Slot(side) => {
                let on = if self.own >> side & 1 > 0 { Display::Flex } else { Display::None };
                if node.display != on {
                    node.display = on;
                }
                return None;
            }
            Hud::Gun(side) => {
                // меняет — светлеет сразу тот, что достаёт
                let on = self.arms.is_some_and(|a| *side == if a.swap > SWAP * 0.5 { a.want } else { a.hand });
                if let Some(mut t) = turn {
                    // меньше становится к правому краю
                    let k = if on { 1. } else { 0.76 };
                    t.set_if_neq(UiTransform { scale: Vec2::splat(k), translation: Val2::percent((1. - k) * 50., 0.), ..default() });
                }
                if let (Some(arms), Some(img)) = (self.arms, img) {
                    let rect = Some(gun_rect([arms.main, Weapon::Pistol, Weapon::Knife][*side as usize]));
                    if img.rect != rect {
                        img.rect = rect;
                    }
                }
                Color::WHITE.with_alpha(if on { 1. } else { 0.5 })
            }
            Hud::Round(k) => {
                let (left, mag) = self.left();
                let on = if *k < mag { Display::Flex } else { Display::None };
                if node.display != on {
                    node.display = on;
                }
                if *k < left { Color::srgb(0.95, 0.72, 0.3) } else { palette::INK.with_alpha(0.55) }
            }
            Hud::Burn => self.rim,
            Hud::Life(k) => {
                let color = if *k < self.hp { palette::RED } else { palette::INK.with_alpha(0.6) };
                if let Some(mut ico) = icon.filter(|i| i.1 != color) {
                    ico.1 = color;
                }
                return None;
            }
            _ => return None,
        })
    }
}

/// Перекрестье, метка попадания, жизни и кто ещё в игре.
#[allow(clippy::type_complexity)]
fn screen(
    (options, reticles): (Res<crate::settings::Settings>, Res<crate::settings::reticle::Reticles>),
    time: Res<Time>,
    arena: Res<Arena>,
    troupe: Res<Troupe>,
    mut sight: ResMut<Sight>,
    bodies: Query<(&Body, &Transform)>,
    mut hud: Query<(&Hud, &mut Node, Option<&mut ImageNode>, Option<&mut Ico>, Option<&mut UiTransform>, Option<&mut Visibility>)>,
    mut scope: Query<&mut Visibility, (With<Scope>, Without<Hud>)>,
    mut ammo: Query<(&mut Text, &mut TextColor), With<Hud>>,
) {
    let i = sight.who.0;
    let Some(f) = arena.players.get(i) else { return };
    let Some((_, tf)) = bodies.iter().find(|b| b.0.i == i) else { return };
    let playing = sight.aiming() && f.out.is_none() && !arena.end.over();
    sight.mark = if f.hits > sight.hits { 0.22 } else { sight.mark - time.delta_secs() };
    if f.hits > sight.hits {
        sight.head = f.heads > sight.heads;
    }
    (sight.hits, sight.heads) = (f.hits, f.heads);
    let p = pos(tf);
    let foes = bodies.iter().filter(|b| !b.0.out && arena.team[b.0.i] != arena.team[i]).map(|b| (b.0.i, pos(b.1)));
    let burn = if playing && f.burn > 0. { 0.55 + (time.elapsed_secs() * 9.).sin() * 0.2 } else { 0. };
    let show = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    let aimer = Aimer {
        arms: Some(&f.arms),
        playing,
        eyes: sight.who.1 == Cam::Eyes,
        ads: sight.ads,
        kick: troupe.gait[i].kick,
        shaky: f.shaky(),
        run: f.m.run > 0.,
        on_foe: playing && f.arms.ready() && arena.gaze(head(tf, sight.soft.x),
            look_dir(unpack(pack(sight.shot)).unwrap_or(sight.shot) + f.arms.next_offset(f.shaky())), foes, 0).1.is_some(),
        guarded: false,
        mark: sight.mark,
        head: sight.head,
        hp: f.hp,
        rim: palette::RED.with_alpha(burn.max(f.sore / SORE * 0.55)),
        own: 7,
    };
    for (mut t, mut c) in &mut ammo {
        aimer.count(&mut t, &mut c);
    }
    for mut v in &mut scope {
        v.set_if_neq(show(aimer.scoped()));
    }
    for (h, mut node, mut img, icon, turn, vis) in &mut hud {
        let color = match h {
            Hud::Home => {
                // за краем зоны: куда бежать, если смотреть перед собой
                if let (Some(mut t), Some(mut v)) = (turn, vis) {
                    v.set_if_neq(show(burn > 0.));
                    let a = -wrap((-p).to_angle() - sight.soft.x);
                    *t = UiTransform { translation: Val2::px(a.sin() * 120., -a.cos() * 120.), rotation: Rot2::radians(a), ..default() };
                }
                continue;
            }
            Hud::Face(i) => Some(if arena.players[*i].out.is_some() { Color::srgb(0.42, 0.42, 0.48) } else { Color::WHITE }),
            Hud::Skull(i) => {
                if let Some(mut v) = vis {
                    v.set_if_neq(show(arena.players[*i].out.is_some()));
                }
                continue;
            }
            _ => aimer.part(&options, &reticles, h, &mut node, img.as_mut(), icon, turn),
        };
        if let (Some(color), Some(mut img)) = (color, img.filter(|i| Some(i.color) != color)) {
            img.color = color;
        }
    }
}

/// Со спины шарик прилетает туда, где перекрестье: у врага вплотную, вдали и у стены за ним.
#[cfg(test)]
#[test]
fn bullet_meets_the_crosshair() {
    let p = Vec2::new(40., -30.);
    for look in [Vec2::new(0.3, 0.), Vec2::new(2.8, 0.25), Vec2::new(-1.4, -0.2)] {
        let cam = behind(p, look, away(look).1).translation;
        let dir = look_dir(look);
        assert!((cam - eye_at(p)).dot(dir) < -20., "камера за спиной");
        for far in [24., 60., 200., 400.] {
            let mut hit = Vec3::ZERO;
            let aim = converge(eye_at(p), cam, look, |from, dir| {
                hit = from + dir * far;
                far
            });
            let shot = look_dir(unpack(pack(aim)).unwrap());
            let direct = look_dir(unpack(pack(look)).unwrap());
            assert!(direct.cross(dir).length() * far < 0.05, "из глаз {look} {far}");
            let miss = (hit - eye_at(p)).cross(shot).length();
            assert!(miss < 0.1 && shot.dot(dir) > 0.9, "{look} {far}: мимо на {miss}");
        }
        // вплотную сводим не ближе 24: пистолет не выворачивает вбок
        assert!(look_dir(converge(eye_at(p), cam, look, |_, _| 1.)).dot(dir) > 0.9);
    }
}

/// Правая кнопка целится и не даёт бежать; под гипнозом кнопки меняются местами: стреляет правая, целится левая.
#[cfg(test)]
#[test]
fn right_button_aims() {
    use super::super::moves::Ground;
    let run = |button: MouseButton, swap: f32| {
        let player = PlayerInfo { name: "x".into(), character: 0, hat: 0, is_bot: false, caps: 0, mess: 0, color: Color::NONE, slot: None, you: true };
        let mut w = World::new();
        w.insert_resource(Arena {
            weapon: Weapon::Ak, walls: default(), things: default(), boxes: default(), roads: Roads::new(&[]), players: vec![Fighter::default()], team: vec![0], home: default(),
            range: Range::Off,
            end: default(),
            on: Ground::new(vec![], |_| 0., vec![], EDGE),
        });
        w.insert_resource(Roster { players: vec![player] });
        w.insert_resource(State::new(AppState::MiniGame));
        w.insert_resource(Time::<Real>::default());
        w.insert_resource(Inside(true));
        w.init_resource::<Troupe>();
        let mut effects = Effects::new(1);
        effects.add(0, Effect::Swap, swap);
        w.insert_resource(effects);
        w.insert_resource(Sight { slow: 1., ..default() });
        w.init_resource::<Messages<bevy::input::mouse::MouseWheel>>();
        w.init_resource::<crate::settings::Settings>();
        w.init_resource::<AccumulatedMouseMotion>();
        w.init_resource::<ButtonInput<KeyCode>>();
        let mut mouse = ButtonInput::default();
        mouse.press(button);
        w.insert_resource(mouse);
        // Shift зажат
        w.insert_resource(LocalInput { it: Intent { alt_held: true, ..default() }, ..default() });
        let id = w.register_system(take_aim);
        w.run_system(id).unwrap();
        let mut intents = Intents(vec![w.resource::<LocalInput>().it]);
        let mut effects = w.resource_mut::<Effects>();
        effects.of_mut(0).unwrap().control = crate::effects::Control::Paintball;
        effects.step(&mut intents, 0., 0.01);
        let it = intents.get(0);
        assert_eq!(it.ads, w.resource::<Sight>().zoom);
        (it.ads, it.action_held, it.alt_held)
    };
    assert_eq!(run(MouseButton::Right, 0.), (true, false, false));
    assert_eq!(run(MouseButton::Left, 0.), (false, true, true));
    assert_eq!(run(MouseButton::Middle, 1.), (false, false, true));
    assert_eq!(run(MouseButton::Right, 1.), (false, true, true));
    assert_eq!(run(MouseButton::Left, 1.), (true, false, false));
}
