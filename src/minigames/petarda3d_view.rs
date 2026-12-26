//! Картинка «Петарды»: двор из предметов «Балкона», лепные чушпаны, бомба на лапках, мини-карта, мышь и звуки со стороны.
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    input::mouse::AccumulatedMouseMotion,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

use super::*;
use crate::{
    art::{Art, ArtLoader, CHARACTERS},
    audio::SfxAt,
    clay::{self, Hands},
    flow::AppState,
    minigames::{
        balkon::{
            solids,
            view::{Cast, Leaves, Stage, Troupe, act, aimed, around, cover, dress, eyes, flat_off, house, lay, leaf, part, shades, sprite, stamp, bare, tree},
        },
        on_screen,
        paintball::{
            view::Stride,
            pack, strike,
            view::{away, behind},
        },
    },
    net::LocalInput,
    palette,
    settings::Ctl,
    space::{self, Depth3d, Eyes, Lay, Light, Shape, Sheet3d, mark},
    ui::{self, Cue, Icon, Modal, Press, cue_big, ico},
};

/// Высота глаз.
const EYE: f32 = 14.5;
const FENCE: f32 = 24.;
const LAMPS: [Vec2; 5] = [Vec2::new(-140., 85.), Vec2::new(140., -85.), Vec2::new(0., 0.), Vec2::new(-125., -90.), Vec2::new(130., 95.)];
/// Сколько выбывший смотрит на себя со стороны.
const WAKE: f32 = 1.6;
/// Меньше этой доли запаса — пыхтит.
const PUFF: f32 = 0.4;

impl Stage for Arena {
    const GAME: Game = G;
    fn light(&self) -> Light {
        Light::new(LAMPS.map(|l| l.extend(95.)), Vec2::new(420., 1300.))
    }
    fn armed(&self, _i: usize) -> bool {
        false
    }
    /// Пока бомба в лапах или на лице, смотрит туда же, куда мышь.
    fn aim(&self, i: usize) -> Option<Vec3> {
        (self.who == Some(i)).then(|| dir(self.players[i].look.x).extend(0.))
    }
    fn carries(&self, i: usize) -> Option<(usize, f32)> {
        match self.s {
            _ if self.players[i].follow.is_some() => Some((clay::JUMP, OVERHEAD)),
            _ if self.who != Some(i) => None,
            // отдирает — лапы перед мордой, отодрал — над головой
            S::Hand | S::Throw => Some((clay::JUMP, OVERHEAD)),
            _ => (self.rip > 0.).then_some((clay::AIM, 0.)),
        }
    }
    fn throw_arm(&self, i: usize) -> (Vec3, f32) {
        let after = self.players[i].follow;
        let u = if after.is_some() { 1. } else if self.s == S::Throw && self.who == Some(i) { self.arc.stroke(self.t) } else { 0. };
        let t = after.unwrap_or(0.);
        let arc = ease(u * 0.85) + 0.39 * ease(t / 0.14);
        let turn = v(0.35 * (PI * u).sin() - 1.32 * arc, -0.28 * arc, 0.35 * arc);
        (turn, ease((t - 0.08) / (RECOVER - 0.08)))
    }
    fn vel(&self, i: usize) -> Vec2 {
        self.players[i].vel
    }
    fn fallen(&self, i: usize) -> Option<Blow> {
        let f = &self.players[i];
        f.out.map(|_| f.blow)
    }
    fn boxes(&self) -> impl Iterator<Item = [Vec3; 2]> {
        boxes().iter().copied()
    }
    fn tint(&self, _i: usize) -> LinearRgba {
        LinearRgba::WHITE
    }
}
/// Миг прыжка, когда лапы выше всего.
const OVERHEAD: f32 = 0.55;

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
    held: bool,
    /// Где меня нарисовали и насколько камера за спиной: стена её придвигает.
    at: Vec2,
    back: f32,
    /// За кем камера и как стоит, взгляд, где камера сейчас, откуда и сколько уже переезжает.
    who: (usize, Cam),
    soft: Vec2,
    cam: Transform,
    from: Transform,
    move_t: f32,
    /// Походка: качается взгляд.
    stride: Stride,
    catch: Option<Catch>,
    /// Мировая поза в момент разжима. Дальше поворот камеры бомбу за собой не тянет.
    release: Option<(Transform, Limbs)>,
    /// Последний кадр полёта до захвата цели в радиусе GRAB.
    arrival: Option<(Transform, Limbs)>,
}

impl Sight {
    /// Смотрим его глазами: бомба на его лице — на экране.
    fn inside(&self, i: Option<usize>) -> bool {
        self.who.1 == Cam::Eyes && Some(self.who.0) == i && self.move_t > 0.8
    }
}

#[derive(Component, Clone)]
struct BombMesh;
/// Спрайты на земле: тень чушпана и кольцо его цвета, тень бомбы (`None`).
#[derive(Component, Clone)]
struct Tag(Option<usize>, bool);
/// Экран: вспышка, зарево с края, где бомба, прицел, «жми», мини-карта и я на ней, морды.
#[derive(Component, Clone, PartialEq)]
enum Hud {
    Flash,
    Side(f32),
    Cross,
    Prompt(bool),
    Button,
    Progress(u8),
    Map,
    Dot,
    Face(usize),
    Skull(usize),
}

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Sight>();
    r.comp::<BombMesh>();
    r.comp::<Tag>();
    r.comp::<Hud>();
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup.run_if(on))
        .add_systems(OnExit(G), (space::leave, cleanup).run_if(on))
        .add_systems(PreUpdate, take_aim.after(crate::flow::read_input).run_if(on_screen(G)).run_if(on))
        .add_systems(Update, stun_stars.in_set(GameSet::Visual).run_if(on_screen(G)).run_if(on))
        .add_systems(EachFrame, (camera, stand, dress::<Arena>, act::<Arena>, bomb, screen, noise).chain().run_if(on_screen(G)).run_if(on));
}

fn cleanup(mut commands: Commands, mut cursors: Query<&mut CursorOptions>) {
    for mut c in &mut cursors {
        (c.visible, c.grab_mode) = (true, CursorGrabMode::None);
    }
    commands.remove_resource::<Arena>();
}

/// Во что упирается камера и взгляд: укрытия и забор.
fn boxes() -> &'static [[Vec3; 2]] {
    static ALL: std::sync::OnceLock<Vec<[Vec3; 2]>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let fence = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].map(|d| {
            let (mid, half) = (d * (YARD + 2.), d.abs() * 2. + d.perp().abs() * (YARD + 4.));
            [(mid - half).extend(0.), (mid + half).extend(FENCE)]
        });
        solids(&COVERS).chain(fence).collect()
    })
}

fn scenery() -> Shape {
    let mut yard = Shape::new(leaf::LEAF);
    let s = &mut yard;
    for (p, at) in COVERS {
        cover(s, p, at);
    }
    let fence = around(leaf::FENCE, part(leaf::FENCE, (0., 0.06), (0., 1.)));
    let top = Some(part(leaf::FENCE, (0.03, 0.97), (0., 0.06)));
    for side in [-1., 1.] {
        for i in 0..7 {
            s.solid(Vec3::new((i as f32 - 3.) * 49.2, side * (YARD.y + 2.), 0.), Vec3::new(49.2, 4., FENCE), 0., fence, top, 1.);
        }
        for i in 0..5 {
            s.solid(Vec3::new(side * (YARD.x + 2.), (i as f32 - 2.) * 46.8, 0.), Vec3::new(46.8, 4., FENCE), PI * 0.5, fence, top, 1.);
        }
        for i in 0..5 {
            tree(s, Vec2::new((i as f32 - 2.) * 80., side * (YARD.y + 36.)), 74., i as f32 * 1.3 + side, 10);
        }
        let back = if side > 0. { 0. } else { PI };
        house(s, Vec2::new(0., side * (YARD.y + 120.)), (9, 80.), back, 5, 0.9);
        house(s, Vec2::new(side * (YARD.x + 130.), 0.), (9, 80.), -side * PI * 0.5, 5, 0.9);
    }
    let out = YARD + 4.;
    let grass = Vec2::splat(90.);
    lay(s, (-900., 900.), (out.y, 700.), 0.1, leaf::GRASS, grass, 1.);
    lay(s, (-900., 900.), (-700., -out.y), 0.1, leaf::GRASS, grass, 1.);
    lay(s, (-900., -out.x), (-out.y, out.y), 0.1, leaf::GRASS, grass, 1.);
    lay(s, (out.x, 900.), (-out.y, out.y), 0.1, leaf::GRASS, grass, 1.);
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
    let (me, n) = (eyes(&roster), roster.len());
    commands.insert_resource(Sight { look: arena.players[me].look, who: (usize::MAX, Cam::Round), ..default() });
    commands.insert_resource(Troupe::new(n));
    if cast.is_none() {
        commands.insert_resource(Cast::default());
    }
    let leaves = leaves.map_or_else(|| Leaves::load(&mut ld), |l| l.clone());
    commands.insert_resource(leaves.clone());
    let scope = DespawnOnExit(G);
    let light = arena.light();

    let yard = meshes.add(scenery().mesh());
    space::under(&mut commands, (&mut depths, &mut sheets), yard, Sheet3d { light, ..Sheet3d::new(leaves.0) }, (NoFrustumCulling, scope.clone()));
    let mut ground = Shape::new(Vec2::ONE);
    let out = YARD + 4.;
    lay(&mut ground, (-out.x, out.x), (-out.y, out.y), 0., [0., 0., 1., 1.], Vec2::new(280., 210.), 1.);
    ground.sky();
    commands.spawn((Mesh2d(meshes.add(ground.mesh())), MeshMaterial2d(sheets.add(Sheet3d { lay: Lay::Solid, light, ..Sheet3d::new(leaves.1) })), NoFrustumCulling, scope.clone()));
    let glows = LAMPS.map(|l| (l, 0.42));
    let shade = images.add(shades(out, Vec2::ZERO, 1.4, COVERS.map(|(c, at)| (at, c.size())), &glows));
    commands.spawn((sprite(&shade, out * 2., Color::WHITE), Transform::from_xyz(0., 0., 0.2), scope.clone()));

    // бомба крашена без рисунков: лист — одна белая точка
    let white = images.add(Image::new_fill(Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, TextureDimension::D2, &[255; 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD));
    commands.spawn((BombMesh, Mesh2d(meshes.add(Shape::new(Vec2::ONE).mesh())), MeshMaterial2d(sheets.add(Sheet3d { light, ..Sheet3d::new(white) })), NoFrustumCulling, scope.clone()));
    commands.spawn((Spot, Transform::default(), scope.clone()));

    let hidden = || (Transform::default(), Visibility::Hidden, scope.clone());
    let shadow = || sprite(&art.soft_shadow, Vec2::splat(19.), Color::BLACK.with_alpha(0.6));
    commands.spawn((Tag(None, false), shadow(), hidden()));
    for i in roster.ids() {
        let at = camp(i, n);
        let e = spawn_critter(&mut commands, &art, &roster, i, at);
        commands.entity(e).queue(flat_off);
        commands.entity(e).remove::<YSort>().insert((Body::new(i), Transform::from_translation(at.extend(0.)), scope.clone()));
        add_stun_stars(&mut commands, &art, e);
        commands.spawn((Tag(Some(i), false), shadow(), hidden()));
        commands.spawn((Tag(Some(i), true), sprite(&art.ring_hd, Vec2::splat(15.), roster.players[i].color), hidden()));
    }

    // ---- экран
    let full = || Node { position_type: PositionType::Absolute, width: Val::Percent(100.), height: Val::Percent(100.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
    commands.spawn((Hud::Flash, full(), BackgroundColor(Color::NONE), ZIndex(-3), scope.clone()));
    let glow = stamp(&mut images, 64, 8, 255, |p| (0.5 - p.x / 16.).clamp(0., 1.).powf(2.2));
    for side in [-1., 1.] {
        let node = Node { position_type: PositionType::Absolute, width: Val::Percent(16.), height: Val::Percent(100.), left: if side < 0. { Val::Px(0.) } else { Val::Auto }, right: if side > 0. { Val::Px(0.) } else { Val::Auto }, ..default() };
        commands.spawn((Hud::Side(side), ImageNode { flip_x: side > 0., image_mode: NodeImageMode::Stretch, ..ImageNode::new(glow.clone()) }.with_color(Color::NONE), node, ZIndex(-3), scope.clone()));
    }
    let ticks = stamp(&mut images, 128, 128, 255, |p| {
        let (r, a) = (p.length(), p.abs());
        let bar = if r > 0.42 { ((0.07 - a.min_element()) * 40.).min((0.95 - r) * 20.) } else { 0. };
        bar.max((0.07 - r) * 40.)
    });
    commands.spawn((full(), ZIndex(-1), scope.clone())).with_child((Hud::Cross, ImageNode::new(ticks).with_color(Color::NONE), Node { width: Val::Px(44.), height: Val::Px(44.), ..default() }));
    // Ниже прицела. Клавиша меняется вместе с настройками и устройством ввода.
    for ready in [false, true] {
        let accent = if ready { ui::STAMP } else { ui::INK };
        let panel = Node { align_self: AlignSelf::Center, ..ui::scrap_box(10.) };
        let tilt = UiTransform::from_rotation(Rot2::degrees(if ready { 1.5 } else { -1.5 }));
        let anchor = Node { top: Val::Percent(68.), height: Val::Auto, ..full() };
        commands.spawn((anchor, ZIndex(-1), scope.clone())).with_children(|c| {
            c.spawn((Hud::Prompt(ready), panel, ui::Scrap, tilt, Visibility::Hidden)).with_children(|c| {
                c.spawn((Hud::Button, cue_big(Press::Do(Ctl::Fire), 1.3), UiTransform::default()));
                c.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(5.), ..default() }).with_children(|c| {
                    c.spawn(ui::big(if ready { "Отпусти — бросить" } else { "Держи — отодрать" }, 20., accent));
                    if !ready {
                        c.spawn(Node { column_gap: Val::Px(4.), ..default() }).with_children(|c| {
                            for j in 0..4 {
                                let bar = Node { height: Val::Px(7.), flex_grow: 1., flex_basis: Val::ZERO, ..default() };
                                c.spawn((bar, BackgroundColor(ui::INK)))
                                    .with_child((Hud::Progress(j), Node::default(), BackgroundColor(ui::T_ORANGE)));
                            }
                        });
                    }
                });
            });
        });
    }
    // кто ещё цел; я — в светлом ободке
    let row = Node { position_type: PositionType::Absolute, width: Val::Percent(100.), top: Val::Px(84.), justify_content: JustifyContent::Center, column_gap: Val::Px(7.), ..default() };
    commands.spawn((row, ZIndex(-1), scope.clone())).with_children(|c| {
        for i in roster.ids() {
            let ring = Node { width: Val::Px(46.), height: Val::Px(46.), border: UiRect::all(Val::Px(3.5)), border_radius: BorderRadius::MAX, align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
            let mut face = c.spawn((Hud::Face(i), art.face(roster.players[i].character), ring, UiTransform::default(), BorderColor::all(roster.players[i].color), BackgroundColor(palette::INK)));
            if i == me {
                face.insert(Outline::new(Val::Px(2.5), Val::Px(1.), palette::CREAM));
            }
            face.with_child((Hud::Skull(i), ico(Icon::Skull, 26., palette::CREAM), Visibility::Hidden));
        }
    });
    // мини-карта: стены и ты, без бомбы и соседей
    let place = |at: Vec2, size: Vec2| Node { position_type: PositionType::Absolute, left: Val::Px((at.x - size.x * 0.5 + YARD.x) * MAP), top: Val::Px((YARD.y - at.y - size.y * 0.5) * MAP), width: Val::Px(size.x * MAP), height: Val::Px(size.y * MAP), ..default() };
    let map = Node { position_type: PositionType::Absolute, right: Val::Px(16.), bottom: Val::Px(16.), width: Val::Px(YARD.x * 2. * MAP), height: Val::Px(YARD.y * 2. * MAP), border: UiRect::all(Val::Px(2.)), border_radius: BorderRadius::all(Val::Px(8.)), ..default() };
    commands.spawn((Hud::Map, map, BackgroundColor(palette::INK.with_alpha(0.75)), BorderColor::all(palette::CREAM), ZIndex(-1), scope)).with_children(|c| {
        for (p, at) in COVERS {
            let low = p.size().z < EYE;
            c.spawn((place(at, p.size().truncate()), BackgroundColor(if low { Color::srgb(1., 0.42, 0.18) } else { Color::srgb(0.73, 0.82, 0.8) })));
        }
        c.spawn((Hud::Dot, Node { position_type: PositionType::Absolute, width: Val::Px(9.), height: Val::Px(9.), border_radius: BorderRadius::MAX, ..default() }, UiTransform::default(), BackgroundColor(Color::srgb(1., 0.75, 0.26))))
            .with_child((Node { position_type: PositionType::Absolute, left: Val::Px(3.), top: Val::Px(-7.), width: Val::Px(3.), height: Val::Px(9.), ..default() }, BackgroundColor(Color::srgb(1., 0.75, 0.26))));
    });
}
/// Точек экрана на единицу двора.
const MAP: f32 = 0.6;

/// Мышь крутит головой, левая кнопка отдирает, бросает и толкает. Взгляд и ход едут вместе (`pack`).
#[allow(clippy::too_many_arguments)]
fn take_aim(
    arena: Option<Res<Arena>>,
    roster: Res<Roster>,
    state: Res<State<AppState>>,
    modals: Query<(), With<Modal>>,
    time: Res<Time<Real>>,
    (prefs, mut filter): (Res<crate::settings::Settings>, Local<Vec2>),
    (mouse, motion, keys): (Res<ButtonInput<MouseButton>>, Res<AccumulatedMouseMotion>, Res<ButtonInput<KeyCode>>),
    pads: Query<&Gamepad>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut local: ResMut<LocalInput>,
    mut sight: ResMut<Sight>,
) {
    let Some(arena) = arena else { return };
    let on = !roster.players[eyes(&roster)].is_bot && *state.get() == AppState::MiniGame && modals.is_empty() && !arena.end.over();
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
    let it = &mut local.it;
    let turn = space::turn_head(&prefs, &mut filter, if sight.held { motion.delta } else { Vec2::ZERO }, &keys, &pads, &mut it.mv, time.delta_secs());
    it.action |= prefs.active(crate::settings::Bind::Fire, &keys, &mouse, true);
    it.action_held |= prefs.active(crate::settings::Bind::Fire, &keys, &mouse, false);
    for pad in &pads {
        it.action |= pad.just_pressed(GamepadButton::RightTrigger2);
        it.action_held |= pad.pressed(GamepadButton::RightTrigger2);
        it.alt_held |= pad.pressed(GamepadButton::LeftThumb);
    }
    sight.look = Vec2::new(wrap(sight.look.x + turn.x), (sight.look.y + turn.y).clamp(-PITCH, PITCH));
    (it.aim, it.mv) = (pack(sight.look, it.mv), Vec2::ZERO);
    local.moved = Vec2::ZERO;
}

fn look_dir(look: Vec2) -> Vec3 {
    (dir(look.x) * look.y.cos()).extend(look.y.sin())
}

/// Всегда из глаз; выбывший сперва видит себя со стороны, потом из-за спины смотрит за тем, кому хуже всех; в конце — победитель.
#[allow(clippy::too_many_arguments)]
fn camera(
    settings: Res<crate::settings::Settings>,
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    arena: Res<Arena>,
    view: Res<Eyes>,
    mut sight: ResMut<Sight>,
    mut troupe: ResMut<Troupe>,
    critters: Query<(&Critter, &Transform), Without<Camera2d>>,
    mut cams: Query<(&mut Transform, &mut Projection), With<Camera2d>>,
) {
    let Ok((mut tf, mut lens)) = cams.single_mut() else { return };
    let dt = time.delta_secs();
    let smooth = |rate: f32| 1. - (-rate * dt).exp();
    let me = eyes(&roster);
    let alive = |i: usize| arena.players.get(i).is_some_and(|f| f.out.is_none());
    let fresh = arena.players[me].out.is_some_and(|t| clock.elapsed < t + WAKE);
    let whom = if fresh || alive(me) { me } else if alive(sight.who.0) { sight.who.0 } else { arena.who.or(arena.prey).filter(|&i| alive(i)).or_else(|| roster.ids().find(|&i| alive(i))).unwrap_or(me) };
    let how = if fresh || arena.end.over() { Cam::Round } else if whom == me { Cam::Eyes } else { Cam::Back };
    let who = (whom, how);
    let Some(p) = critters.iter().find(|c| c.0.player == who.0).map(|c| c.1.translation.truncate()) else { return };
    let f = &arena.players[who.0];
    let mine = who.0 == me && !roster.players[me].is_bot;
    if who != sight.who {
        if who.0 != sight.who.0 {
            sight.soft = f.look;
        }
        // первый кадр раунда — сразу на месте
        sight.move_t = if sight.who.0 == usize::MAX { 1. } else { 0. };
        (sight.who, sight.from) = (who, sight.cam);
    }
    // чужой взгляд приходит тактами, свой — сразу
    let turn = Vec2::new(wrap(f.look.x - sight.soft.x), f.look.y - sight.soft.y) * smooth(if mine { 18. } else { 6. });
    sight.soft = if mine { sight.look } else { Vec2::new(wrap(sight.soft.x + turn.x), sight.soft.y + turn.y) };
    sight.at = p;
    // стена за спиной придвигает камеру сразу, а отъезжает та плавно
    let (back, long) = away(sight.soft);
    let far = strike(boxes(), p.extend(EYE + 3.), back, long).map_or(long, |h| (h.0 - 1.5).max(4.));
    sight.back = if sight.back == 0. { far } else { far.min(sight.back + (far - sight.back) * smooth(6.)) };
    sight.stride.walk(f.vel.length(), dt);
    let goal = match who.1 {
        Cam::Back => behind(p, sight.soft, sight.back),
        Cam::Eyes => {
            let bob = sight.stride.eyes(0., 0.).y;
            Transform::from_translation(p.extend(EYE + bob)).looking_to(look_dir(sight.soft), Vec3::Z)
        }
        Cam::Round => {
            // со стороны: сзади-сверху, медленно вокруг; стена не заслоняет
            let since = clock.elapsed - f.out.or(arena.end.at).unwrap_or(clock.elapsed);
            let a = sight.soft.x + since * 0.35 + 0.5;
            // смотрит на своё тело, куда бы оно ни отлетело
            let head = troupe.corpse(who.0).map_or(p.extend(11.), |c| c + Vec3::Z * 3.);
            let back = Vec3::new(-a.cos(), -a.sin(), 0.55).normalize();
            let far = strike(boxes(), head, back, 48.).map_or(48., |h| (h.0 - 2.5).max(6.));
            Transform::from_translation(head + back * far).looking_at(head, Vec3::Z)
        }
    };
    sight.move_t = (sight.move_t + dt * 2.4).min(1.);
    let k = sight.move_t * sight.move_t * (3. - 2. * sight.move_t);
    let from = sight.from;
    sight.cam = Transform::from_translation(from.translation.lerp(goal.translation, k)).with_rotation(from.rotation.slerp(goal.rotation, k));
    // рядом рвануло или отдирают с лица — трясёт
    let boom = if arena.s == S::Gone { (1. - arena.t / 0.5).max(0.) * (1. - arena.at.truncate().distance(p) / 160.).max(0.) } else { 0. };
    let tug = (sight.inside(arena.who) && arena.pull) as u8 as f32 * 0.12;
    let t = time.elapsed_secs();
    let shake = Vec3::new((t * 71.).sin(), (t * 83.).sin(), (t * 97.).sin()) * (boom * 1.6 + tug);
    *tf = Transform { translation: sight.cam.translation + shake * settings.shake(), ..sight.cam };
    // камера у самой головы — фигуру не рисуем
    let near = who.1 != Cam::Round && sight.cam.translation.distance(p.extend(EYE)) < 9.;
    troupe.hide = near.then_some(who.0);
    sight.catch = match arena.s {
        S::Face => Some(struggle(&arena, t)),
        S::Hand => Some(wind_up(arena.t, t, None)),
        S::Throw => Some(swing(arena.arc, arena.t, t, None)),
        _ => None,
    };
    let own = sight.catch.filter(|_| sight.inside(arena.who));
    let follow = f.follow.filter(|_| who.1 == Cam::Eyes && own.is_none());
    let fists = own.map(|c| c.fists).or_else(|| follow.map(follow_through));
    troupe.grip = if let Some(fists) = fists {
        let grasp = fists.map(|p| v(p.x, p.z, -p.y));
        let open = follow.map_or(0., |u| ease(u / 0.055));
        let hands = Hands { grasp: Some(grasp), open, ..default() };
        Some(aimed(&tf, &view, IN_HAND, t, hands, Vec2::ZERO, Vec2::ZERO))
    } else {
        (who.1 == Cam::Eyes && near).then(|| bare(&tf, &view, t, &sight.stride))
    };
    let eyes = who.1 == Cam::Eyes;
    // из глаз пошире: бомба на лице закрывает почти всё, но не всё
    space::set_fov(&mut lens, if eyes { view.fov.to_radians().max(1.2) } else { view.fov.to_radians() });
    if let Projection::Perspective(p) = &mut *lens {
        p.near = 0.5;
    }
}

/// Тени и кольца под чушпанами, тень бомбы.
fn stand(
    arena: Res<Arena>,
    troupe: Res<Troupe>,
    cams: Query<&Transform, With<Camera2d>>,
    mut critters: Query<(&Critter, &mut Transform), Without<Camera2d>>,
    spot: Query<&Transform, (With<Spot>, Without<Critter>, Without<Camera2d>)>,
    mut tags: Query<(&Tag, &mut Transform, &mut Visibility), (Without<Critter>, Without<Camera2d>, Without<Spot>)>,
) {
    let (Ok(cam), Ok(spot)) = (cams.single(), spot.single()) else { return };
    let turn = space::face(cam, 0.12);
    let mut at = vec![Vec3::ZERO; arena.players.len()];
    for (c, mut tf) in &mut critters {
        if let Some(p) = at.get_mut(c.player) {
            tf.rotation = turn;
            *p = tf.translation;
        }
    }
    for (Tag(i, ring), mut tf, mut vis) in &mut tags {
        let shade = i.filter(|_| !ring).and_then(|i| troupe.shade(i, at[i]));
        let on = match i {
            Some(i) => troupe.hide != Some(*i) && (arena.players[*i].out.is_none() || shade.is_some()),
            None => arena.s != S::Gone && !arena.held(),
        };
        vis.set_if_neq(if on { Visibility::Visible } else { Visibility::Hidden });
        let p = shade.unwrap_or(i.map_or(spot.translation, |i| at[i]));
        *tf = Transform::from_translation(p.truncate().extend(if *ring { 0.7 } else { 0.6 })).with_scale(Vec3::splat(if i.is_none() { 0.7 } else { 1. }));
    }
}

// ---------------------------------------------------------------- бомба

/// Позы лапок. Оси бомбы: x вправо, y вперёд (куда смотрит морда), z вверх, ноль в центре шара.
/// Конечности: правая рука, левая, правая нога, левая; у каждой сустав и кончик.
type Limbs = [[Vec3; 2]; 4];
/// Откуда растут.
const ROOT: [Vec3; 4] = [Vec3::new(3.6, 0., 0.6), Vec3::new(-3.6, 0., 0.6), Vec3::new(1.8, 0., -3.3), Vec3::new(-1.8, 0., -3.3)];

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
/// Лапа слева — зеркало правой.
fn pose(ar: [Vec3; 2], al: [Vec3; 2], lr: [Vec3; 2], ll: [Vec3; 2]) -> Limbs {
    let m = |a: [Vec3; 2]| a.map(|p| p * v(-1., 1., 1.));
    [ar, m(al), lr, m(ll)]
}

const SIDE: [Vec3; 2] = [v(7., 0., -1.), v(8.5, 1., -3.)];
const LEG: [Vec3; 2] = [v(3.5, 1., -5.), v(3., 1., -9.)];
const BENT: [Vec3; 2] = [v(6.5, 2., -1.), v(3., 3.5, -5.5)];
const HUG_A: [Vec3; 2] = [v(8.5, 2., 3.5), v(5.5, 9., 2.)];
const HUG_L: [Vec3; 2] = [v(4.7, 2., -5.), v(1.9, 8.5, -5.5)];

fn mix(a: Limbs, b: Limbs, k: f32) -> Limbs {
    std::array::from_fn(|i| [a[i][0].lerp(b[i][0], k), a[i][1].lerp(b[i][1], k)])
}
/// При опоре кед идёт ровно назад со скоростью земли. В воздухе пятка
/// подскакивает к спине, затем нога выбрасывается вперёд почти прямой.
fn running(mut at: Transform, step: f32) -> (Transform, Limbs) {
    let phase = step * TAU;
    let bounce = 0.5 + 0.5 * (2. * phase + 0.9).cos();
    let height = 8.6 + bounce * 1.35;
    let lean = Quat::from_euler(EulerRot::ZXY, 0.18 * phase.cos(), -0.085 - 0.095 * bounce, 0.19 * phase.sin());
    at.translation.z += height;
    at.rotation *= lean;
    let limbs = std::array::from_fn(|i| {
        let side = if i % 2 == 0 { 1. } else { -1. };
        if i < 2 {
            // Локоть ведёт, кисть запаздывает.
            let swing = -side * (phase - 0.45).cos();
            let wrist = -side * (phase - 0.95).cos();
            return [
                v(side * (6.5 + 0.6 * swing), swing * 3.1 - 1.4, -0.9 + 1.55 * swing),
                v(side * (7.5 - swing), 4.4 * wrist + 0.5, 1.2 + 3.2 * wrist + 1.1 * bounce),
            ];
        }
        let u = (step + if i == 2 { 0. } else { 0.5 }).fract();
        let support = 0.36;
        let flight = ((u - support) / (1. - support)).max(0.);
        let lift = (PI * flight).sin();
        let reach = STRIDE * (support * 0.5 - u + ease(flight));
        let foot = v(side * (2.4 + lift), reach, 0.96 - height + lift * lift * (4. - 2. * (flight * TAU).sin()));
        let knee = v(side * (3.1 + lift), reach * 0.45 + 1.4 + lift * 2.2, -5.7 + 2.4 * lift);
        [lean.inverse() * knee, lean.inverse() * foot]
    });
    (at, limbs)
}
fn kicking(t: f32) -> Limbs {
    let high: [Vec3; 2] = [v(7., 1., 3.), v(8., 3., 7.)];
    let low: [Vec3; 2] = [v(6.5, 2., -2.), v(9., 4., -1.)];
    let a: [Vec3; 2] = [v(3., 4., -5.), v(2., 7., -7.)];
    let b: [Vec3; 2] = [v(3., -1., -6.), v(4., -4., -9.)];
    // Короткие серии пинков с передышкой. Свободная лапа машет не в такт ногам.
    let beat = t * 8.2 + 0.58 * (t * 5.3).sin();
    let wave = beat * 0.73 + 0.22 * (t * 8.).sin();
    let alternate = |x: [Vec3; 2], y: [Vec3; 2], phase: f32| {
        let k = 0.5 - 0.5 * (PI * phase).cos();
        [x[0].lerp(y[0], k), x[1].lerp(y[1], k)]
    };
    pose(alternate(high, low, wave), alternate(low, high, wave), alternate(a, b, beat), alternate(b, a, beat))
}

/// В осях головы, +y от глаз вперёд. Поза общая у бомбы и лап чушпана.
#[derive(Clone, Copy)]
struct Catch {
    body: Transform,
    limbs: Limbs,
    fists: [Vec3; 2],
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// Лапа, которую чушпан перехватывает правым кулаком. Морда смотрит на игрока.
const WRIST: Vec3 = v(-7.4, 0.55, -0.6);
const REACH: [Vec3; 2] = [v(-5.4, 0.8, 0.55), WRIST];
const IN_HAND: f32 = 0.24;

fn struggle(a: &Arena, t: f32) -> Catch {
    let r = a.rip;
    let face = Quat::from_rotation_z(PI);
    let free = kicking(t);
    // Четыре рывка с короткой отдачей, между ними бомба тянет назад.
    let strain = (PI * r * 4.).sin().powi(2);
    let twitch = if a.pull { 0.11 } else { 0.035 };
    let center = v(0., 9.5, 0.6);
    let o = center + v(
        (r * TAU * 2.).sin() * 0.5 + twitch * (t * 39.).sin(),
        4.6 * r - 0.52 * strain,
        0.27 * strain + twitch * (t * 32.).cos() - 0.6 * r,
    );
    let rot = face * Quat::from_rotation_y(0.15 * (TAU * 2. * r).sin() + 0.03 * (t * 8.).sin() * (1. - r));
    let body = Transform::from_translation(o).with_rotation(rot);
    let grip = ease((r - 0.44) / 0.17);
    let hug = pose(HUG_A, HUG_A, HUG_L, HUG_L);
    let limbs = std::array::from_fn(|i| {
        // Пока присоска на лице, при растяжении выпрямляется локоть. Потом лапа отскакивает.
        let tip = rot.inverse() * (center + face * hug[i][1] - o);
        let joint = hug[i][0].lerp((ROOT[i] + tip) * 0.5, r * 0.86);
        let pop = ease((r * 4. - [2., 1., 3., 0.][i] - 0.68) / 0.32);
        let away = if i == 1 { REACH } else { free[i] };
        [joint.lerp(away[0], pop), tip.lerp(away[1], pop)]
    });
    let fists = [1., -1.].map(|side| {
        let brace = body.transform_point(v(-side * 3.65, 1.85, -0.75 + side * strain * 0.48));
        let grab = if side > 0. { brace.lerp(body.transform_point(WRIST), grip) } else { brace };
        v(side * 6., 6., -7.).lerp(grab, ease(a.t / 0.18))
    });
    Catch { body, limbs, fists }
}

/// Положение кулаков в момент выпуска и наклон зажатой лапы.
const RELEASE: Vec3 = v(4.05, 10.6, -1.55);
const BRACE: Vec3 = v(-7., 9., -5.);
const GRIP_TILT: f32 = 0.68;

fn wind_up(elapsed: f32, t: f32, outside: Option<Vec3>) -> Catch {
    orbit(elapsed, spin_angle(elapsed), 0., t, outside)
}

fn swing(arc: ThrowArc, elapsed: f32, t: f32, outside: Option<Vec3>) -> Catch {
    orbit(arc.spun + elapsed, arc.angle(elapsed), arc.stroke(elapsed), t, outside)
}

/// Обороты и бросок идут по одной дуге. Кулак служит осью, а плоскость
/// вращения качается медленнее, чем бомба, и выравнивается к выпуску.
fn orbit(elapsed: f32, angle: f32, stroke: f32, t: f32, outside: Option<Vec3>) -> Catch {
    let k = ease(elapsed / 0.28);
    let (sin, cos) = angle.sin_cos();
    let (sway, lift) = (angle * 0.37).sin_cos();
    let accent = (angle * 0.61 + 0.8).sin();
    let drive = ease(stroke);
    let back = (PI * stroke).sin().powi(2);
    let face = Quat::from_rotation_z(PI);
    let start = v(0., 14.1, 0.) + face * WRIST;
    let pivot = outside.unwrap_or_else(|| {
        let at = v(
            10.65 - 0.65 * cos + sway * 0.46,
            13.65 + 0.6 * cos + 0.38 * accent,
            -2.25 + 0.74 * sin + lift * 0.52,
        );
        let pull = v(0.5 + 0.36 * sway, -1.45 + 0.38 * lift, 2.2 + 0.52 * accent);
        let reach = stroke * stroke * (2.4 - 1.4 * stroke);
        start.lerp(at, k).lerp(RELEASE, reach) + pull * back
    });
    let tilt = (-0.74 + 0.09 * accent).lerp(-GRIP_TILT, drive) * k;
    let yaw = (-0.24 + 0.11 * sway).lerp(-0.15, drive) * k;
    // Со стороны круг проходит над плечом, нижняя точка не задевает землю.
    let pitch = if outside.is_some() { 0.62 } else { 0.065 + 0.08 * lift };
    let plane = Quat::from_rotation_x(pitch.lerp(0.09, drive) * k) * Quat::from_rotation_z(yaw);
    let rot = plane * Quat::from_rotation_y(angle) * Quat::from_rotation_z(tilt) * face;
    let mut limbs = kicking(t);
    limbs[1] = [REACH[0].lerp(ROOT[1].lerp(WRIST, 0.5), k), WRIST];
    let body = Transform::from_translation(pivot - rot * WRIST).with_rotation(rot);
    let counter = v(-6. + 0.46 * lift, 7. + 0.42 * sway, -6. + 0.35 * sin - 0.45 * accent);
    let left = v(-3.65, 12.25, -0.75).lerp(counter, k).lerp(BRACE, drive) + v(-1.2, 2., 1.7) * back;
    Catch { body, limbs, fists: [pivot, left] }
}

/// Обратный поворот хвата даёт ось последнего оборота в осях самой бомбы.
fn tumble(release: Quat, elapsed: f32) -> Quat {
    let axis = Quat::from_rotation_z(GRIP_TILT - PI) * Vec3::Y;
    release * Quat::from_axis_angle(axis, elapsed * TUMBLE)
}

/// Кисть продолжает дугу вниз, локоть сгибается и уходит за край кадра.
fn follow_through(t: f32) -> [Vec3; 2] {
    let u = (t / RECOVER).clamp(0., 1.);
    let arc = 1. - (1. - u).powi(6);
    let down = ease((u - 0.22) / 0.78);
    let right = RELEASE.lerp(v(1.3, 11.1, -4.3), arc).lerp(v(5., 7., -10.), down);
    let left = BRACE.lerp(v(-5., 7., -10.), ease(u));
    [right, left]
}

/// Что рисуется: сюда складываются шары и палочки в мире.
struct Paint<'a> {
    s: &'a mut Shape,
    /// Ось бомбы в мире.
    at: Transform,
    /// Поправка на свет фонарика в центре кадра.
    exposure: f32,
}

const INK: Vec3 = Vec3::new(0.0039, 0.0026, 0.0021);
const CREAM: Vec3 = Vec3::new(1., 0.92, 0.76);
const SHELL: Vec3 = Vec3::new(0.055, 0.105, 0.18);
const RED: Vec3 = Vec3::new(0.82, 0.05, 0.03);
const WHITE: Vec3 = Vec3::ONE;
const GOLD: Vec3 = Vec3::new(1., 0.5, 0.05);

impl Paint<'_> {
    fn orb(&mut self, c: Vec3, r: f32, color: Vec3, ink: f32) {
        self.oval(c, Vec3::splat(r), color, ink);
    }
    fn oval(&mut self, c: Vec3, size: Vec3, color: Vec3, ink: f32) {
        let from = self.s.len();
        let rings = if size.max_element() > 1.15 { 14 } else { 8 };
        self.s.orb(c, size, rings, color * self.exposure, mark::SOLID, ink);
        self.s.place(from, &self.at);
    }
    fn stick(&mut self, a: Vec3, b: Vec3, r: f32, color: Vec3, ink: f32) {
        let k = self.at.scale.x;
        let (a, b) = (self.at.transform_point(a), self.at.transform_point(b));
        self.s.rod(a, b, (r * k, r * k), 10, color * self.exposure, mark::SOLID, ink * k);
    }
    /// У ботинок толстые подошвы, у лапок красные манжеты. Тонкие палочки
    /// оставляют между корпусом и лапами просвет даже на дальнем плане.
    fn bomb(&mut self, limbs: Limbs, heat: f32, t: f32, panic: f32) {
        for (i, (root, [joint, tip])) in ROOT.into_iter().zip(limbs).enumerate() {
            self.stick(root, joint, 0.35, CREAM, 0.23);
            self.stick(joint, tip, 0.35, CREAM, 0.23);
            self.orb(joint, 0.37, CREAM, 0.21);
            if i < 2 {
                self.stick(tip.lerp(joint, 0.1), tip.lerp(joint, 0.32), 0.62, RED, 0.16);
                self.orb(tip, 0.86, CREAM, 0.2);
                self.orb(tip + v(if i == 0 { -0.65 } else { 0.65 }, 0., 0.24), 0.39, CREAM, 0.12);
            } else {
                self.oval(tip + v(0., 0.53, 0.), v(1., 1.67, 0.74), RED, 0.18);
                self.oval(tip + v(0., 0.6, -0.5), v(1.04, 1.7, 0.35), CREAM, 0.14);
            }
        }
        let pulse = ease((heat - 0.67) * 3.) * (0.48 + 0.36 * (t * 17.).sin());
        let shell = SHELL.lerp(v(0.3, 0.028, 0.039), heat * heat).lerp(RED, pulse);
        let from = self.s.len();
        self.s.orb(Vec3::ZERO, v(4.28, 3.92, 4.), 18, shell * self.exposure, mark::SOLID.lerp(mark::GLOSS, 0.3), 0.24);
        self.s.place(from, &self.at);
        // Блик на эмали, медный воротник, короткий обгоревший шнур.
        self.oval(v(2.82, 1.28, 2.68), v(0.52, 0.31, 0.26), v(0.36, 0.54, 0.65), 0.);
        self.orb(v(3.37, 1.16, 2.15), 0.16, CREAM, 0.);
        self.stick(v(0., 0., 3.56), v(0., 0., 4.66), 1.38, v(0.48, 0.18, 0.045), 0.17);
        self.oval(v(0., 0., 4.61), v(1.49, 1.49, 0.34), GOLD, 0.14);
        self.oval(v(0., 0., 4.9), v(0.78, 0.78, 0.24), INK, 0.);
        self.expression(t, panic);
        self.fuse(t, heat);
    }

    fn expression(&mut self, t: f32, panic: f32) {
        // Глаза чуть разного размера. Когда отрывают, зрачки съезжаются,
        // брови взлетают, из-под стиснутых зубов показывается язык.
        for side in [-1., 1.] {
            let eye = v(side * 1.31, 3.57, 0.62 + side * 0.09);
            let tall = 1.26 + side * 0.09 + 0.17 * panic;
            self.oval(eye, v(1.17, 0.72, tall), CREAM, 0.14);
            let pupil = eye + v(-side * (0.22 + 0.14 * panic), 0.66, -0.07 + panic * (t * 23.).sin() * 0.14);
            self.oval(pupil, v(0.49, 0.23, 0.62) * (1. - 0.28 * panic), INK, 0.);
            self.orb(pupil + v(0.13, 0.2, 0.19), 0.14, WHITE * 1.5, 0.);
            let outer = v(side * 2.55, 3.05, 2.18 + side * 0.22 - panic * 0.42);
            let inner = v(side * 0.34, 4.15, 1.26 + panic * 0.98);
            self.stick(outer, inner, 0.28, RED, 0.14);
            for p in [outer, inner] {
                self.orb(p, 0.28, RED, 0.14);
            }
        }
        let mouth = v(0., 3.61, -1.39);
        let height = 0.69 + panic * 0.34;
        self.oval(mouth, v(1.8, 0.52, height), INK, 0.);
        self.grin(mouth, height, panic);
        self.oval(mouth + v(0.14, 0.37, -0.46 - panic * 0.17), v(0.79, 0.11, 0.14 + 0.14 * panic), RED, 0.);
    }

    /// Единый оскал по поверхности рта. Снизу два скола, при испуге
    /// верхняя губа уходит вверх и открывает язык.
    fn grin(&mut self, mouth: Vec3, height: f32, panic: f32) {
        let from = self.s.len();
        let edge = |u: f32, row: f32| {
            let notch = |at: f32| (1. - (u - at).abs() * 16.).max(0.);
            let chip = 0.21 * notch(-0.125) + 0.15 * notch(0.5);
            let top = height * 0.82 * (1. - u * u * 0.92).sqrt();
            let bottom = -0.13 + 0.37 * panic - u * u * 0.19 + chip;
            let z = top.lerp(bottom.lerp(top, ease((u.abs() - 0.84) / 0.16)), row);
            let x = 1.56 * u;
            let y = 0.52 * (1. - (x / 1.8).powi(2) - (z / height).powi(2)).max(0.).sqrt();
            mouth + v(x, y + 0.035 + 0.04 * (PI * row).sin(), z)
        };
        for i in -16..16 {
            let (lo, hi) = (i as f32 / 16., (i + 1) as f32 / 16.);
            for j in 0..4 {
                let (a, b) = (j as f32 / 4., (j + 1) as f32 / 4.);
                let q = [edge(lo, a), edge(hi, a), edge(hi, b), edge(lo, b)];
                self.s.skin(q, [Vec2::ZERO; 4], Vec3::Y, CREAM * self.exposure, mark::SOLID);
            }
        }
        self.s.place(from, &self.at);
    }

    fn fuse(&mut self, t: f32, heat: f32) {
        let cord = |u: f32| {
            let drift = (t * 13. - u * 2.).sin() * 0.2;
            v(u * (2.5 * u + drift), -u * 0.7, 5. + u * (4.2 - u * 2.2 + drift))
        };
        let mut tip = cord(0.);
        for i in 1..=6 {
            let end = cord(i as f32 / 6. * (1. - 0.87 * heat));
            self.stick(tip, end, 0.26, if i % 2 == 0 { GOLD } else { CREAM }, 0.11);
            tip = end;
        }
        let tip = self.at.transform_point(tip);
        let k = self.at.scale.x;
        self.s.orb(tip, Vec3::splat(0.48 * k), 7, GOLD * 2., mark::HELD, 0.);
        for i in 0..8 {
            let u = (t * 4. + i as f32 * 0.37).fract();
            let a = i as f32 * 2.4 + t * 1.3;
            let ray = v(a.cos(), (a * 2.).sin() * 0.62, a.sin());
            let ray = self.at.rotation * ray * k;
            let color = if i % 2 == 0 { GOLD * 2. } else { WHITE * 3. };
            self.s.rod(tip + ray * (0.2 + u), tip + ray * (1.2 + 0.92 * u), (0.16 * (1. - u) * k, 0.), 5, color, mark::HELD, 0.);
        }
    }
}

/// Где бомба и в какой позе, пар изо рта у выдохшихся — и заново их сетка.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn bomb(
    time: Res<Time>,
    arena: Res<Arena>,
    mut sight: ResMut<Sight>,
    troupe: Res<Troupe>,
    cast: Res<Cast>,
    look: Res<crate::look::Look>,
    mut meshes: ResMut<Assets<Mesh>>,
    cams: Query<(&Transform, Has<bevy::camera::Hdr>), With<Camera2d>>,
    critters: Query<(&Critter, &Transform), Without<Camera2d>>,
    spot: Query<&Transform, (With<Spot>, Without<Critter>, Without<Camera2d>)>,
    q: Query<&Mesh2d, With<BombMesh>>,
) {
    let (Ok((cam, hdr)), Ok(mesh), Ok(spot)) = (cams.single(), q.single(), spot.single()) else { return };
    let (a, t, here) = (&*arena, time.elapsed_secs(), spot.translation);
    let mut s = Shape::new(Vec2::ONE);
    // стоит в мире: морда по `yaw` (у фигуры она вдоль +y)
    let stand = |yaw: f32, at: Vec3| Transform::from_translation(at).with_rotation(Quat::from_rotation_z(yaw - PI * 0.5));
    let feet = |i: usize| critters.iter().find(|c| c.0.player == i).map(|c| c.1.translation.truncate());
    let in_front = Transform { translation: cam.translation, rotation: cam.rotation * Quat::from_rotation_x(-FRAC_PI_2), scale: Vec3::splat(IN_HAND) };
    let (at, limbs) = match a.s {
        S::Hunt if a.alert > 0. || a.prey.is_none() => {
            // выбирает, за кем бежать: крутит башкой
            (stand(a.yaw + (a.alert / ALERT * TAU).sin() * 0.9, here + Vec3::Z * 9.), pose(SIDE, SIDE, LEG, LEG))
        }
        S::Hunt => running(stand(a.yaw, here), a.step),
        S::Crouch => {
            // Гасит последний шаг, подбирает ноги и распрямляется перед прыжком.
            let (mut at, stride) = running(stand(a.yaw, here), a.step);
            let down = ease(a.t / 0.12);
            let spring = ease((a.t - CROUCH + 0.08) / 0.08);
            let height = 6.1 + 2.9 * spring - (a.t * 36.).sin() * 0.17;
            at.translation.z = at.translation.z.lerp(here.z + height, down);
            at.rotation = at.rotation.slerp(stand(a.yaw, here).rotation, down);
            let ready = mix(pose(SIDE, SIDE, BENT, BENT), pose(HUG_A, HUG_A, LEG, LEG), spring);
            (at, mix(stride, ready, down))
        }
        S::Leap => {
            let hand: [Vec3; 2] = [v(6., 4., 3.), v(5., 9., 4.)];
            let foot: [Vec3; 2] = [v(4., -3., -4.), v(4., -8., -5.)];
            (stand(a.yaw, here + Vec3::Z * 9.), pose(hand, hand, foot, foot))
        }
        S::Fly => {
            let mut at = stand(a.yaw, here + Vec3::Z * 4.);
            at.rotation *= Quat::from_rotation_x(a.t * 14.);
            if let Some((from, limbs)) = sight.release.filter(|_| a.giver.is_some()) {
                // Меняем расстояние и размер вместе, иначе бомба сперва
                // уменьшается, а затем раздувается в полёте.
                let k = ease(a.t / 0.19);
                let start = from.translation + a.fly * (a.t * from.scale.x);
                at.translation = start.lerp(at.translation, k);
                at.scale = from.scale.lerp(at.scale, k);
                at.rotation = tumble(from.rotation, a.t);
                (at, mix(limbs, kicking(t), ease(a.t / 0.12)))
            } else {
                (at, kicking(t))
            }
        }
        S::Daze => {
            // лежит на боку, под конец встаёт
            let up = ease((a.t - a.daze + 0.25) / 0.25);
            let mut at = stand(a.yaw, here + Vec3::Z * (4. + 5. * up));
            at.rotation *= Quat::from_rotation_y((1.35 + (t * 9.).sin() * 0.05) * (1. - up));
            let flat: [Vec3; 2] = [v(7., 0., 3.), v(10., 1., 5.)];
            let splay: [Vec3; 2] = [v(5., 1., -5.), v(8., 2., -8.)];
            (at, mix(pose(flat, SIDE, splay, LEG), pose(SIDE, SIDE, LEG, LEG), up))
        }
        S::Face | S::Hand | S::Throw => {
            let Some(mut catch) = sight.catch else { return };
            let head = if sight.inside(a.who) {
                in_front
            } else {
                let Some(i) = a.who else { return };
                let head = stand(a.players[i].look.x, feet(i).unwrap_or(here.truncate()).extend(EYE + 1.));
                if matches!(a.s, S::Hand | S::Throw) {
                    let fist = troupe.seen(i).and_then(|(pose, base)| {
                        let key = CHARACTERS[troupe.gait[i].look?.0].key;
                        Some(base.transform_point(cast.models.get(key)?.fist(pose)))
                    });
                    let hand = fist.map_or(v(5., 1., 7.), |p| head.rotation.inverse() * (p - head.translation));
                    catch = if a.s == S::Throw { swing(a.arc, a.t, t, Some(hand)) } else { wind_up(a.t, t, Some(hand)) };
                }
                head
            };
            if a.s == S::Throw {
                let hand = (!sight.inside(a.who)).then_some(catch.fists[0]);
                let end = swing(a.arc, a.arc.duration, t, hand);
                sight.release = Some((head * end.body, end.limbs));
            } else {
                sight.release = None;
            }
            (head * catch.body, catch.limbs)
        }
        S::Gone => (stand(a.yaw, here.with_z(here.z.max(10.))), pose(SIDE, SIDE, LEG, LEG)),
    };
    // Симуляция засчитывает попадание в радиусе GRAB. Оставшийся просвет
    // до лица проходим по инерции, затем лапки обхватывают голову.
    let (at, limbs) = match (a.s, sight.arrival) {
        (S::Fly, _) => {
            sight.arrival = Some((at, limbs));
            (at, limbs)
        }
        (S::Face, Some((from, free))) if a.t < 0.09 => {
            let u = (a.t / 0.09).clamp(0., 1.);
            let k = 1. - (1. - u).powi(2);
            let body = Transform {
                translation: from.translation.lerp(at.translation, k),
                rotation: from.rotation.slerp(at.rotation, k),
                scale: from.scale.lerp(at.scale, k),
            };
            (body, mix(free, limbs, ease(u)))
        }
        _ => {
            sight.arrival = None;
            (at, limbs)
        }
    };
    // Вблизи фонарик выбеливает эмаль, особенно когда петарда бежит в лоб.
    // Ослабляем только отражённый свет в пятне, искры светятся сами.
    let exposure = if hdr && look.torch && a.s != S::Gone {
        let to = at.translation - cam.translation;
        let cone = ease((cam.forward().dot(to.normalize_or_zero()) - 0.86) / 0.12);
        let d = to.length();
        1. / (1. + cone * ease((d - 6.) / 18.) * 21000. / (1500. + d * d))
    } else {
        1.
    };
    let mut paint = Paint { s: &mut s, at, exposure };
    // крупинка под землёй: на пустую сетку движок ругается каждый кадр
    paint.orb(v(0., 0., -900.), 0.01, RED, 0.);
    if a.s != S::Gone {
        let panic = match a.s {
            S::Face => ease(a.rip * 1.8),
            S::Hand | S::Throw | S::Fly => 1.,
            _ => 0.,
        };
        paint.bomb(limbs, a.heat(), t, panic);
        if a.s == S::Hunt && a.alert > 0. {
            // заметила другого
            paint.at = stand(cam.rotation.to_euler(EulerRot::ZXY).0 + PI * 0.5, here + Vec3::Z * 9.);
            paint.stick(v(0., 0., 11.), v(0., 0., 16.), 0.9, GOLD * 1.5, 0.45);
            paint.orb(v(0., 0., 8.8), 1., GOLD * 1.5, 0.45);
        }
    } else if a.t < 0.45 {
        // взрыв: разлетающиеся шары
        let k = a.t / 0.45;
        for i in 0..22 {
            let (w, u) = (i as f32 * 2.4, (i % 7) as f32 / 3. - 1.);
            paint.orb(v(w.cos() * 24. * k, w.sin() * 24. * k, u * 14. * k), 5. * (1. - k) + 0.2, if i % 3 == 0 { RED } else { GOLD * 1.5 }, 0.4);
        }
    }
    // пар изо рта: запас бега на исходе
    paint.at = Transform::IDENTITY;
    paint.exposure = 1.;
    for (c, tf) in &critters {
        let Some(f) = a.players.get(c.player).filter(|f| f.out.is_none() && (f.tired || f.stam < STAMINA * PUFF)) else { continue };
        let own = troupe.hide == Some(c.player);
        if own && (!sight.inside(Some(c.player)) || a.who == Some(c.player)) {
            continue;
        }
        for j in 0..3 {
            let k = (t * 1.1 + j as f32 / 3.).fract();
            let r = (k * PI).sin();
            let (p, r) = if own {
                (cam.transform_point(v((j as f32 - 1.) * 0.5, -3.4 + k * 1.6, -6.)), r * 0.28)
            } else {
                let to = dir(f.look.x);
                ((tf.translation.truncate() + to * (6. + k * 6.)).extend(EYE - 2. + k * 5.), r * 1.1)
            };
            paint.orb(p, r, WHITE * 0.9, if own { 0.05 } else { 0.2 });
        }
    }
    let _ = meshes.insert(mesh.id(), s.mesh());
}

/// Вспышка и темнота одышки, зарево с той стороны, откуда бежит бомба, прицел, «держи», мини-карта и кто ещё цел.
#[allow(clippy::type_complexity)]
fn screen(
    settings: Res<crate::settings::Settings>,
    time: Res<Time>,
    arena: Res<Arena>,
    sight: Res<Sight>,
    spot: Query<&Transform, With<Spot>>,
    mut hud: Query<(&Hud, &mut Node, Option<&mut ImageNode>, Option<&mut BackgroundColor>, Option<&mut UiTransform>, Option<&mut Visibility>, Option<&mut Cue>)>,
) {
    let (a, t, i) = (&*arena, time.elapsed_secs(), sight.who.0);
    let (Some(f), Ok(spot)) = (a.players.get(i), spot.single()) else { return };
    let playing = f.out.is_none() && !a.end.over();
    let mine = sight.inside(a.who) && playing;
    let to = spot.translation.truncate() - sight.at;
    // бомба бежит за мной, а я её не вижу: слева, справа или с обеих сторон, если за спиной
    let side = wrap(to.to_angle() - sight.soft.x);
    let near = if playing && a.prey == Some(i) && a.s == S::Hunt && side.abs() > 0.9 { (1. - to.length() / 150.).clamp(0.15, 1.) } else { 0. };
    let show = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    for (h, mut node, img, back, turn, vis, cue) in &mut hud {
        let mut shown = None;
        let mut color = None;
        match h {
            Hud::Flash => {
                let gone = f.out.is_some() && a.s == S::Gone;
                let c = if !settings.dim_flashes() && a.s == S::Gone && a.t < 0.7 {
                    let k = if gone { 0.85 } else { 0.35 * (1. - to.length() / 200.).max(0.) };
                    Color::srgba(1., 0.35, 0.1, k * (1. - a.t / 0.7))
                } else if f.tired && playing {
                    Color::BLACK.with_alpha(0.18 + 0.1 * (t * 9.).sin())
                } else {
                    Color::NONE
                };
                if let Some(mut b) = back {
                    b.0 = c;
                }
            }
            Hud::Side(s) => {
                // за самой спиной горят оба края
                let k = if side.abs() > 2.6 || side * s < 0. { near } else { 0. };
                color = Some(Color::srgb(1., 0.32, 0.08).with_alpha(k * (0.6 + 0.4 * (t * 17.).sin())));
            }
            Hud::Cross => color = Some(if mine && a.s == S::Hand { palette::CREAM } else { Color::NONE }),
            Hud::Prompt(ready) => shown = Some(mine && a.s != S::Throw && *ready == (a.s == S::Hand)),
            Hud::Progress(j) => {
                node.width = Val::Percent((a.rip * 4. - *j as f32).clamp(0., 1.) * 100.);
            }
            Hud::Button => {
                let down = a.pull || a.s == S::Hand;
                if let Some(mut c) = cue.filter(|c| c.down != down) {
                    c.down = down;
                }
                if let Some(mut u) = turn {
                    u.scale = Vec2::splat(if down { 1. } else { 1. + 0.09 * (t * 9.).sin() });
                }
            }
            Hud::Map => shown = Some(sight.who.1 == Cam::Eyes),
            Hud::Dot => {
                node.left = Val::Px((sight.at.x + YARD.x) * MAP - 4.5);
                node.top = Val::Px((YARD.y - sight.at.y) * MAP - 4.5);
                if let Some(mut u) = turn {
                    u.rotation = Rot2::radians(PI * 0.5 - sight.soft.x);
                }
            }
            Hud::Face(j) => {
                color = Some(if a.players[*j].out.is_some() { Color::srgb(0.42, 0.42, 0.48) } else { Color::WHITE });
                // у кого бомба — того трясёт
                let hot = a.who == Some(*j);
                if let Some(mut u) = turn {
                    u.scale = Vec2::splat(if hot { 1.25 } else { 1. });
                    u.rotation = Rot2::radians(if hot { (t * 30.).sin() * 0.12 } else { 0. });
                }
                if let Some(mut b) = back {
                    b.set_if_neq(BackgroundColor(if hot { palette::RED } else { palette::INK }));
                }
            }
            Hud::Skull(j) => shown = Some(a.players[*j].out.is_some()),
        }
        if let (Some(on), Some(mut v)) = (shown, vis) {
            v.set_if_neq(show(on));
        }
        if let (Some(c), Some(mut img)) = (color, img)
            && img.color != c
        {
            img.color = c;
        }
    }
}

/// Что из звуков бомбы уже слышали.
#[derive(Default)]
struct Ears {
    s: S,
    step: u32,
    popped: u32,
    tick: f32,
    hiss: f32,
    pant: f32,
}

/// Топот, тиканье, шипение и взрыв — с той стороны, где бомба, и тем громче, чем она ближе.
fn noise(time: Res<Time>, arena: Res<Arena>, sight: Res<Sight>, spot: Query<&Transform, With<Spot>>, mut ears: Local<Ears>, mut out: MessageWriter<SfxAt>) {
    let (a, dt) = (&*arena, time.delta_secs());
    let Ok(spot) = spot.single() else { return };
    let to = spot.translation.with_z(EYE) - sight.cam.translation;
    let far = to.length();
    // вплотную — в обоих ушах
    let pan = if sight.inside(a.who) { 0. } else { sight.cam.right().dot(to) / far.max(12.) };
    let mut say = |s: Sfx, gain: f32| {
        out.write(SfxAt { s, pan: pan * 0.85, gain: gain / (1. + (far / 55.).powi(2)) });
    };
    let new = ears.s != a.s;
    ears.s = a.s;
    if new {
        match a.s {
            S::Crouch => say(Sfx::Screech, 1.),
            S::Leap => say(Sfx::Jump, 0.8),
            S::Face => say(Sfx::Splat, 1.2),
            S::Daze => say(Sfx::Thud, 1.),
            // слышно всему двору
            S::Gone if a.t < 0.3 => say(Sfx::Boom, 1.2 + (far / 55.).powi(2) * 0.4),
            _ => {}
        }
    }
    if a.s == S::Gone || a.end.over() {
        return;
    }
    // топает дважды за круг
    let step = (a.step * 2.) as u32;
    if a.s == S::Hunt && step != ears.step {
        say(Sfx::Patter, 1.3);
    }
    if a.popped > ears.popped {
        say(Sfx::Rip, 1.);
    }
    (ears.step, ears.popped) = (step, a.popped);
    ears.tick -= dt;
    if ears.tick <= 0. {
        ears.tick = 0.13 + 0.8 * (1. - a.heat());
        say(Sfx::Click, 1.6);
    }
    ears.hiss -= dt;
    if ears.hiss <= 0. {
        ears.hiss = 0.25;
        say(Sfx::Hiss, 0.5 + 0.5 * a.heat());
    }
    ears.pant -= dt;
    let f = a.players.get(sight.who.0).filter(|f| f.out.is_none() && (f.tired || f.stam < STAMINA * PUFF));
    if f.is_some() && ears.pant <= 0. {
        ears.pant = 0.55;
        out.write(SfxAt { s: Sfx::Pant, pan: 0., gain: 0.8 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wind_up_keeps_wrist_in_fist_and_aim_clear() {
        let a = Arena { s: S::Face, rip: 1., t: RIP, ..default() };
        let released = struggle(&a, 0.);
        let start = wind_up(0., 0., None);
        assert!(released.body.translation.distance(start.body.translation) < 0.1);
        assert!(released.fists[0].distance(start.fists[0]) < 0.1);
        for i in 0..240 {
            let t = i as f32 / 60.;
            for outside in [None, Some(v(4., 2., 7.))] {
                let c = wind_up(t, t, outside);
                assert!(c.body.transform_point(c.limbs[1][1]).distance(c.fists[0]) < 0.001);
                if outside.is_none() && t >= 0.28 {
                    let p = c.body.translation;
                    assert!(p.xz().length() > 4.5 && p.y > 5., "{p}");
                }
            }
        }
    }

    #[test]
    fn consecutive_turns_vary_the_grip_and_tempo() {
        let mut peaks = vec![];
        let mut prev = 0.;
        for i in 1..=300 {
            let t = i as f32 / 60.;
            let angle = spin_angle(t);
            if (angle / TAU).floor() > (prev / TAU).floor() {
                peaks.push((t, wind_up(t, t, None).fists[0]));
            }
            prev = angle;
        }
        assert!(peaks.windows(2).any(|p| p[0].1.distance(p[1].1) > 0.7));
        assert!(peaks.windows(3).any(|p| (p[2].0 - 2. * p[1].0 + p[0].0).abs() > 0.04));
    }

    #[test]
    fn swing_keeps_contact_until_release_at_any_spin_phase() {
        for frame in 0..120 {
            let spun = frame as f32 / 60.;
            let arc = ThrowArc::new(spun);
            for outside in [None, Some(v(4., 2., 7.))] {
                let mut prev = wind_up(spun, 0., outside);
                for step in 0..=60 {
                    let t = arc.duration * step as f32 / 60.;
                    let c = swing(arc, t, t, outside);
                    assert!(c.body.transform_point(c.limbs[1][1]).distance(c.fists[0]) < 0.001);
                    assert!(c.body.rotation.angle_between(prev.body.rotation) < 0.3);
                    if outside.is_none() {
                        assert!(c.fists[0].y < 15., "кисть слишком далеко от плеча");
                    }
                    if step == 0 {
                        assert!(c.body.translation.distance(prev.body.translation) < 0.001);
                    }
                    prev = c;
                }
                // По обе стороны разжима угловые скорости почти совпадают.
                let before = swing(arc, arc.duration - 0.001, 0., outside).body.rotation;
                let release = prev.body.rotation;
                let after = tumble(release, 0.001);
                let into = (release * before.inverse()).to_scaled_axis();
                let out = (after * release.inverse()).to_scaled_axis();
                assert!(into.distance(out) < 0.0004);
                if outside.is_none() {
                    for (a, b) in prev.fists.into_iter().zip(follow_through(0.)) {
                        assert!(a.distance(b) < 0.001);
                    }
                    assert!(prev.body.translation.y > RELEASE.y + 4.5);
                }
            }
        }
        assert!(follow_through(0.1)[0].x < RELEASE.x - 1.5);
        assert!(follow_through(RECOVER)[0].z < -8.);
    }

    #[test]
    fn planted_foot_stays_put_as_body_runs_past() {
        for foot in [2, 3] {
            let step = if foot == 2 { 0. } else { 0.5 };
            let at = |u: f32| {
                let (body, limbs) = running(Transform::from_xyz(0., u * STRIDE, 0.), step + u);
                body.transform_point(limbs[foot][1])
            };
            for i in 1..=35 {
                assert!(at(i as f32 / 100.).distance(at(0.)) < 0.001);
            }
        }
    }
}
