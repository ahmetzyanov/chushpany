//! Общая картинка игр во дворе без оружия: «Лужа», «Футбол», «Табуретки», «Мусоровоз», «Зелёнка», «Двойники». Камера со стороны и из глаз, мышь,
//! тени и круги под чушпанами, морды тех, кто ещё в игре, брызги, пыль и конфетти. Своё у игры — `Scene`.
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    ecs::system::SystemParam,
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    window::{CursorOptions, PrimaryWindow},
};

use super::{
    Game,
    balkon::view::{Cast, Leaves, SUN, Stage, Troupe, act, around, dress, eyes, flat_off, house, lay, leaf, part, shades, sprite, bare, tree},
    on_screen,
};
use crate::{
    art::{self, Art, ArtLoader, FOOT},
    clay::Clay,
    common::*,
    flow::AppState,
    net::LocalInput,
    palette,
    space::{self, Depth3d, Eyes, Inside, Lay, Light, Shape, Sheet3d, mark},
    settings::Ctl,
    ui::{Icon, Modal, Press, ico},
};

/// Высота глаз и забора.
const EYE: f32 = 14.;
/// Глаза чуть позади середины тела: сосед вплотную не заезжает головой в камеру.
const BACK: f32 = 3.5;
pub(super) const FENCE: f32 = 21.;
/// Угол обзора камеры со стороны.
const FOV: f32 = 0.9;

/// Что общей картинке нужно знать об игре.
pub(super) trait Scene: Stage {
    /// Двор заставлен: победителя показываем сверху, а не облётом — камера врезалась бы в навес.
    const CRAMPED: bool = false;
    /// На трассе мышь рулит и за спиной, а камера следует за высотой ног.
    const FREE_LOOK: bool = false;
    /// Соседи проезжают сквозь нас: тех, кто вплотную к камере, прячем.
    const GHOSTS: bool = false;
    fn waiting(&self) -> bool { false }
    fn eye_height(&self) -> f32 { EYE }
    fn chase(&self, _at: Vec3, _look: Vec2) -> Option<(Vec3, Vec3, f32)> {
        None
    }
    /// Камера со стороны, когда я в `p`: откуда и куда. Всегда вдоль двора: W на экране — вперёд.
    fn shot(&self, p: Vec2) -> (Vec3, Vec3);
    /// Начальное направление взгляда и куда смотрит бот.
    fn gaze(&self, me: usize, _p: Vec2) -> Vec2 {
        self.vel(me)
    }
    fn over(&self) -> bool;
    /// Кого показать крупно в конце.
    fn best(&self) -> Option<usize> {
        None
    }
    /// Выбыл: из его глаз не смотрим, круга под ним нет.
    fn out(&self, _i: usize) -> bool {
        false
    }
    /// На воде тени нет.
    fn afloat(&self, _i: usize) -> bool {
        false
    }
    /// Перекрасили («Зелёнка»): морда в ряду зелёная.
    fn green(&self, _i: usize) -> bool {
        false
    }
    /// Цвет команды; `None` — свой цвет игрока.
    fn team(&self, _i: usize) -> Option<Color> {
        None
    }
}

/// Взгляд этого экрана: на игру не влияет.
#[derive(Resource, Clone, Default)]
pub(super) struct Sight {
    pub look: Vec2,
    held: bool,
    steer: Vec2,
    /// Чьими глазами смотрим.
    pub eyes: Option<usize>,
    /// Насколько пригнулся: сидит под машиной.
    dip: f32,
    cam: Option<(Vec3, Vec3, f32)>,
    /// Обход победителя; походка и где был: качается взгляд.
    spin: f32,
    stride: super::paintball::view::Stride,
    at: Vec2,
}

/// Под чушпаном: круг его цвета (`true`) или тень.
#[derive(Component, Clone)]
pub(super) struct Tag(usize, bool);
/// Морда в ряду тех, кто ещё в игре, и череп на ней.
#[derive(Component, Clone)]
pub(super) struct Face(usize);
#[derive(Component, Clone)]
pub(super) struct Skull(usize);
/// Сетка, которую игра лепит заново каждый кадр (`show`).
#[derive(Component, Clone)]
pub(crate) struct Painted;

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Sight>();
    r.res::<Bits>();
    r.comp::<Tag>();
    r.comp::<Face>();
    r.comp::<Skull>();
    r.comp::<Recharge>();
    r.comp::<Painted>();
}

/// Цвет для лепных вещей.
pub(crate) fn rgb(c: Color) -> Vec3 {
    let c = c.to_linear();
    Vec3::new(c.red, c.green, c.blue)
}
pub(crate) const INK: Vec3 = Vec3::new(0.011, 0.0075, 0.0065);
pub(crate) const CREAM: Vec3 = Vec3::new(0.86, 0.75, 0.54);
pub(crate) const GOLD: Vec3 = Vec3::new(1., 0.52, 0.07);
pub(crate) const STEEL: Vec3 = Vec3::new(0.27, 0.34, 0.35);

// ---------------------------------------------------------------- вход и выход

/// Всё, из чего игра собирает свой двор.
#[derive(SystemParam)]
pub(super) struct Yard<'w, 's> {
    pub commands: Commands<'w, 's>,
    pub art: Res<'w, Art>,
    pub roster: Res<'w, Roster>,
    pub images: ResMut<'w, Assets<Image>>,
    pub meshes: ResMut<'w, Assets<Mesh>>,
    pub sheets: ResMut<'w, Assets<Sheet3d>>,
    pub ld: ResMut<'w, ArtLoader>,
    depths: ResMut<'w, Assets<Depth3d>>,
    cams: Query<'w, 's, (Entity, &'static mut Projection), With<Camera2d>>,
    arrow: Query<'w, 's, &'static mut Visibility, With<YouArrow>>,
    hud: ResMut<'w, crate::flow::HudLine>,
    leaves: Option<Res<'w, Leaves>>,
    cast: Option<Res<'w, Cast>>,
}

impl Yard<'_, '_> {
    /// Камера в объём, чушпаны — лепные. Возвращает листы двора и асфальта.
    pub fn enter(&mut self) -> Leaves {
        self.hud.0.clear();
        space::enter(&mut self.commands, &mut self.cams);
        for mut v in &mut self.arrow {
            *v = Visibility::Hidden;
        }
        self.commands.insert_resource(Sight { look: Vec2::new(FRAC_PI_2, -0.12), ..default() });
        self.commands.insert_resource(Bits::default());
        self.commands.insert_resource(Troupe::new(self.roster.len()));
        if self.cast.is_none() {
            self.commands.insert_resource(Cast::default());
        }
        let leaves = self.leaves.as_ref().map_or_else(|| Leaves::load(&mut self.ld), |l| (**l).clone());
        self.commands.insert_resource(leaves.clone());
        leaves
    }

    /// Сетка с одного листа; `Whole` — предметы стоят в несколько рядов (`space::under`).
    pub fn build(&mut self, game: Game, shape: Shape, image: &Handle<Image>, light: Light, lay: Lay) -> (Handle<Mesh>, Handle<Sheet3d>) {
        let mesh = self.meshes.add(shape.mesh());
        let sheet = Sheet3d { lay, light, ..Sheet3d::new(image.clone()) };
        let scope = (NoFrustumCulling, DespawnOnExit(game));
        if lay == Lay::Whole {
            let (_, sheet) = space::under(&mut self.commands, (&mut self.depths, &mut self.sheets), mesh.clone(), sheet, scope);
            return (mesh, sheet);
        }
        let sheet = self.sheets.add(sheet);
        self.commands.spawn((Mesh2d(mesh.clone()), MeshMaterial2d(sheet.clone()), scope));
        (mesh, sheet)
    }

    /// Лепное без рисунков: `fixed` стоит, остальное игра рисует каждый кадр в `Painted`.
    pub fn paint(&mut self, game: Game, fixed: Shape, light: Light) -> Handle<Sheet3d> {
        self.clay(game, fixed, light, Lay::Cut)
    }
    /// То же; `Lay::Solid` — если дыр в лепном нет: видеокарта отбросит закрытое до расчёта света.
    pub fn clay(&mut self, game: Game, fixed: Shape, light: Light, lay: Lay) -> Handle<Sheet3d> {
        let white = self.images.add(Image::new_fill(Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, TextureDimension::D2, &[255; 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD));
        let (_, sheet) = self.build(game, fixed, &white, light, lay);
        let mesh = self.meshes.add(canvas().mesh());
        self.commands.spawn((Painted, Mesh2d(mesh), MeshMaterial2d(sheet.clone()), NoFrustumCulling, DespawnOnExit(game)));
        sheet
    }

    /// Тени предметов (середина низа и размер) и пятна света на земле двора `a`…`b`.
    pub fn shade(&mut self, game: Game, [a, b]: [Vec2; 2], things: impl IntoIterator<Item = (Vec2, Vec3)>, glows: &[(Vec2, f32)]) {
        let (half, mid) = ((b - a) * 0.5, (a + b) * 0.5);
        let image = self.images.add(shades(half, mid, 1.4, things, glows));
        self.commands.spawn((sprite(&image, half * 2., Color::WHITE), Transform::from_translation(mid.extend(0.2)), DespawnOnExit(game)));
    }

    /// Чушпан игрока `i`: фигура, тень, круг под ногами и звёздочки. `body` — его место в логике.
    pub fn critter(&mut self, game: Game, i: usize, at: Vec2, body: impl Bundle, team: Option<Color>) {
        let p = &self.roster.players[i];
        self.figure(game, i, i, (p.character, p.hat), at, body, Some((team.unwrap_or(p.color), eyes(&self.roster) == i)));
    }

    /// То же для любой фигуры: `id` — номер в `Critter`, `i` — место в `Troupe`, `ring` — цвет круга и мой ли он.
    #[allow(clippy::too_many_arguments)]
    pub fn figure(&mut self, game: Game, id: usize, i: usize, (character, hat): (usize, usize), at: Vec2, body: impl Bundle, ring: Option<(Color, bool)>) {
        let scope = DespawnOnExit(game);
        let e = spawn_critter_look(&mut self.commands, &self.art, character, hat, 0, Some((id, Color::WHITE)), at);
        self.commands.entity(e).queue(flat_off);
        self.commands.entity(e).remove::<YSort>().insert((body, Transform::from_translation(at.extend(0.)), scope.clone()));
        let hidden = || (Transform::default(), Visibility::Hidden, scope.clone());
        if let Some((color, mine)) = ring {
            let ring = sprite(&self.art.ring_hd, Vec2::splat(if mine { 19.5 } else { 15. }), color.with_alpha(if mine { 1. } else { 0.8 }));
            self.commands.spawn((Tag(i, true), ring, hidden()));
        }
        let shadow = Sprite { color: Color::BLACK.with_alpha(0.42), custom_size: Some(Vec2::new(art::CELL, art::CELL * 0.8)), ..self.art.chushpan(character, 0) };
        self.commands.spawn((Tag(i, false), shadow, FOOT, hidden()));
    }

    /// Ряд морд сверху: кто ещё в игре; я — в светлом ободке.
    pub fn faces(&mut self, game: Game) {
        let (me, roster, art) = (eyes(&self.roster), &self.roster, &self.art);
        let row = Node { position_type: PositionType::Absolute, width: Val::Percent(100.), top: Val::Px(84.), justify_content: JustifyContent::Center, column_gap: Val::Px(7.), ..default() };
        self.commands.spawn((row, ZIndex(-1), DespawnOnExit(game))).with_children(|c| {
            for i in roster.ids() {
                let ring = Node { width: Val::Px(46.), height: Val::Px(46.), border: UiRect::all(Val::Px(3.5)), border_radius: BorderRadius::MAX, align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
                let mut face = c.spawn((Face(i), art.face(roster.players[i].character), ring, BorderColor::all(roster.players[i].color), BackgroundColor(palette::INK)));
                if i == me {
                    face.insert(Outline::new(Val::Px(2.5), Val::Px(1.), palette::CREAM));
                }
                face.with_child((Skull(i), ico(Icon::Skull, 26., palette::CREAM), Visibility::Hidden));
            }
        });
    }
}

#[derive(Component, Clone)]
struct Recharge(bool);

/// Одна шкала у рывка во дворе и в плоских играх. Толчок показываем там, где у него своя кнопка.
pub(super) fn cooldowns(app: &mut App) {
    if app.get_sub_app(bevy::render::RenderApp).is_none() { return; }
    for game in [Game::Luzha, Game::Taburetki, Game::Musorovoz, Game::Futbol, Game::Kucha, Game::Shelkovitsa, Game::Pochta, Game::Nozhichki] {
        app.add_systems(OnEnter(game), move |mut commands: Commands, roster: Res<Roster>| {
            if roster.me().is_none() { return; }
            let row = Node { position_type: PositionType::Absolute, right: Val::Px(28.), bottom: Val::Px(82.), column_gap: Val::Px(9.), align_items: AlignItems::FlexEnd, ..default() };
            commands.spawn((row, DespawnOnExit(game), ZIndex(-1))).with_children(|parent| {
                for dash in [false, true] {
                    if dash && game == Game::Futbol { continue; }
                    if !dash && !matches!(game, Game::Luzha | Game::Taburetki | Game::Musorovoz | Game::Futbol) { continue; }
                    let tile = Node { width: Val::Px(48.), height: Val::Px(48.), border_radius: BorderRadius::all(Val::Px(12.)),
                        justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() };
                    // где умение одно, оно на лапе
                    let key = if dash && !matches!(game, Game::Kucha | Game::Shelkovitsa | Game::Pochta) { Ctl::Fast } else { Ctl::Paw };
                    parent.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(5.), ..default() }).with_children(|parent| {
                        parent.spawn((crate::ui::hbox(0.), crate::flow::HudKey(key))).with_child(crate::ui::cue(Press::Do(key)));
                        parent.spawn((tile, BackgroundColor(palette::INK.with_alpha(0.78)))).with_children(|c| {
                            c.spawn(ico(if dash { Icon::Bolt } else { Icon::Push }, 26., palette::CREAM));
                            let bar = Node { position_type: PositionType::Absolute, bottom: Val::Px(4.), height: Val::Px(3.),
                                border_radius: BorderRadius::MAX, ..default() };
                            c.spawn((Recharge(dash), bar, BackgroundColor(palette::CREAM)));
                        });
                    });
                }
            });
        });
    }
    app.add_systems(EachFrame, recharge.run_if(bevy::ecs::schedule::common_conditions::any_with_component::<Recharge>));
}

fn recharge(
    roster: Res<Roster>, effects: Res<Effects>, clock: Res<RoundClock>,
    bodies: Query<&super::kit::Body>, wet: Query<&super::luzha::Pl>,
    mail: Query<&super::pochta::Pl>, knives: Option<Res<super::nozhichki::Arena>>, seats: Option<Res<super::taburetki::St>>,
    mut bars: Query<(&Recharge, &mut Node, &mut BackgroundColor)>,
) {
    let Some(me) = roster.me() else { return };
    let timers = bodies.iter().find(|b| b.i == me && !b.out).map(|b| (b.push_cd, b.cd))
        .or_else(|| wet.iter().find_map(|p| p.cooldowns(me)))
        .or_else(|| mail.iter().find_map(|p| p.dash_left(me)).map(|d| (0., d)))
        .or_else(|| knives.as_ref()?.dash_left(me).map(|d| (0., d)));
    let enabled = !effects.has(me, Effect::Stun) && !clock.time_up();
    for (bar, mut node, mut color) in &mut bars {
        let left = timers.map_or(1., |(push, dash)| if bar.0 { dash } else { push });
        let ready = left <= 0. && enabled && seats.as_ref().is_none_or(|s| s.available(me, bar.0));
        node.width = Val::Px(32. * (1. - left).clamp(0., 1.));
        color.0 = if ready { Color::srgb(0.4, 1., 0.74) } else { palette::CREAM.with_alpha(0.6) };
    }
}

/// Общие системы; свою картинку игра рисует `paint` — последней, когда камера и фигуры уже на местах.
pub(super) fn plugin<A: Scene, M>(app: &mut App, paint: impl IntoSystem<(), (), M>) {
    app.add_systems(OnExit(A::GAME), (space::leave, cleanup::<A>))
        .add_systems(PreUpdate, take_aim::<A>.after(crate::emote::wheel::choose).run_if(crate::emote::wheel::aiming).run_if(on_screen(A::GAME)))
        .add_systems(EachFrame, (camera::<A>, stand::<A>, dress::<A>, act::<A>, IntoSystem::into_system(paint)).chain().run_if(on_screen(A::GAME)));
}

fn cleanup<A: Scene>(mut commands: Commands, mut cursors: Query<&mut CursorOptions>) {
    for mut c in &mut cursors {
        crate::cursor::release(&mut c);
    }
    commands.remove_resource::<A>();
    commands.remove_resource::<Bits>();
}

// ---------------------------------------------------------------- двор

/// Бетонный забор от `a` до `b`.
pub(super) fn fence(s: &mut Shape, a: Vec2, b: Vec2) {
    let n = (a.distance(b) / 48.).round().max(1.);
    let (step, yaw) = ((b - a) / n, (b - a).to_angle());
    for i in 0..n as usize {
        let at = a + step * (i as f32 + 0.5);
        s.solid(at.extend(0.), Vec3::new(step.length(), 3., FENCE), yaw, around(leaf::FENCE, part(leaf::FENCE, (0., 0.06), (0., 1.))), Some(part(leaf::FENCE, (0.03, 0.97), (0., 0.06))), 1.);
    }
}

/// Квартал вокруг двора `a`…`b`: пятиэтажки, деревья, за ними девятиэтажки. На северо-западе просвет — там луна.
pub(super) fn quarter(s: &mut Shape, a: Vec2, b: Vec2) {
    let (mid, half) = ((a + b) * 0.5, (b - a) * 0.5);
    house(s, Vec2::new(mid.x + 66., b.y + 142.), (9, 80.), 0., 5, 1.);
    house(s, Vec2::new(mid.x - 420., b.y + 150.), (6, 80.), 0., 5, 0.85);
    house(s, Vec2::new(mid.x, a.y - 142.), (9, 80.), PI, 5, 0.9);
    for side in [-1., 1.] {
        house(s, Vec2::new(mid.x + side * (half.x + 144.), mid.y + 19.), (9, 80.), -side * FRAC_PI_2, 5, 0.9);
        house(s, Vec2::new(mid.x + side * 480., b.y + 410.), (6, 90.), 0., 9, 0.8);
        for (k, (y, h)) in [(-0.5, 92.), (0.38, 80.), (1.15, 96.)].into_iter().enumerate() {
            tree(s, Vec2::new(mid.x + side * (half.x + 44. + k as f32 * 7. % 12.), mid.y + y * half.y), h, side * (k as f32 + 0.7) + 4., 12);
        }
    }
    for (x, h) in [(-110., 82.), (-22., 96.), (74., 84.), (150., 90.)] {
        tree(s, Vec2::new(mid.x + x, b.y + 40. + x.abs() * 0.1), h, x * 0.13, 12);
    }
}

/// Газон всюду, кроме двора `a`…`b`.
pub(super) fn lawn(s: &mut Shape, a: Vec2, b: Vec2, z: f32) {
    for (x, y) in [((-1200., 1200.), (b.y, 1400.)), ((-1200., 1200.), (-1100., a.y)), ((-1200., a.x), (a.y, b.y)), ((b.x, 1200.), (a.y, b.y))] {
        lay(s, x, y, z, leaf::GRASS, Vec2::splat(90.), 1.);
    }
}

/// Рисунок на земле: середина, размер, поворот.
pub(super) fn decal(s: &mut Shape, at: Vec2, size: Vec2, turn: f32, z: f32, cut: space::Cut) {
    let turn = Vec2::from_angle(turn);
    s.quad([(-1., 1.), (1., 1.), (1., -1.), (-1., -1.)].map(|(x, y)| (at + turn.rotate(size * 0.5 * Vec2::new(x, y))).extend(z)), cut, Vec3::ONE);
}

// ---------------------------------------------------------------- мышь и камера

/// Из глаз мышь крутит головой, а W ведёт туда, куда смотришь. Кнопки уже прочёл `flow::keyboard_intent`.
#[allow(clippy::too_many_arguments)]
fn take_aim<A: Scene>(
    arena: Option<Res<A>>,
    roster: Res<Roster>,
    state: Res<State<AppState>>,
    (modals, inside): (Query<(), With<Modal>>, Res<Inside>),
    time: Res<Time<Real>>,
    (prefs, mut filter): (Res<crate::settings::Settings>, Local<Vec2>),
    (mouse, motion, keys): (Res<ButtonInput<MouseButton>>, Res<AccumulatedMouseMotion>, Res<ButtonInput<KeyCode>>),
    pads: Query<&Gamepad>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut local: ResMut<LocalInput>,
    mut sight: ResMut<Sight>,
) {
    let Some(arena) = arena else { return };
    let me = eyes(&roster);
    let live = !roster.players[me].is_bot && *state.get() == AppState::MiniGame && modals.is_empty() && !arena.over() && !arena.out(me);
    let flying = arena.flight(me).is_some();
    let peek = live && (A::FREE_LOOK || flying || A::GAME.fixed_view().unwrap_or(inside.0));
    if let Ok((w, mut c)) = windows.single_mut() {
        // курсора в раунде нет: бьют туда, куда бегут, а не куда показывает мышь
        crate::cursor::sync(&mut c, peek && w.focused, live, mouse.just_pressed(MouseButton::Left), &mut sight.held);
        if !sight.held {
            *filter = Vec2::ZERO;
        }
    }
    if !peek {
        return;
    }
    let raw = local.it.mv;
    let turn = space::turn_head(&prefs, &mut filter, if sight.held { motion.delta } else { Vec2::ZERO }, &keys, &pads, &mut local.it, time.delta_secs());
    if flying {
        // В полёте мышь отклоняет крылья, а направление камеры задаёт скорость.
        sight.steer = (sight.steer * (-6. * time.delta_secs()).exp() + Vec2::new(-turn.x, turn.y) * 3.).clamp_length_max(1.);
        local.it.mv = (local.it.mv + sight.steer).clamp_length_max(1.);
        return;
    }
    sight.look = Vec2::new((sight.look.x + turn.x).rem_euclid(TAU), (sight.look.y + turn.y).clamp(-0.9, 0.6));
    if raw != Vec2::ZERO {
        local.it.mv = Vec2::from_angle(sight.look.x - FRAC_PI_2).rotate(local.it.mv);
    }
    local.it.look = Intent::look(sight.look.x);
}

/// Со стороны, из глаз, а в конце — вокруг победителя.
#[allow(clippy::too_many_arguments)]
fn camera<A: Scene>(
    time: Res<Time>,
    roster: Res<Roster>,
    arena: Res<A>,
    (view, inside, effects): (Res<Eyes>, Res<Inside>, Res<Effects>),
    mut sight: ResMut<Sight>,
    mut troupe: ResMut<Troupe>,
    critters: Query<(&Critter, &Transform), Without<Camera2d>>,
    mut cams: Query<(&mut Transform, &mut Projection), With<Camera2d>>,
) {
    let Ok((mut tf, mut lens)) = cams.single_mut() else { return };
    let dt = time.delta_secs();
    let ease = |rate: f32| 1. - (-rate * dt).exp();
    let me = eyes(&roster);
    let at = |i: usize| critters.iter().find(|c| c.0.player == i).map(|c| c.1.translation);
    let Some(feet) = at(me) else { return };
    let p = feet.truncate();
    let travel = sight.at.distance(p);
    let run = travel.min(3.);
    sight.at = p;
    sight.stride.walk(run / dt.max(0.001), dt);
    // в глаза — туда же, куда смотрит сам
    let fixed = A::GAME.fixed_view();
    if (!fixed.unwrap_or(inside.0) && !A::FREE_LOOK) || sight.cam.is_none() || (A::FREE_LOOK && travel > 80.) {
        sight.look = Vec2::new(arena.gaze(me, p).to_angle(), if A::FREE_LOOK { -0.39 } else { -0.12 });
    }
    let peek = !arena.waiting() && fixed.unwrap_or(inside.0 && !arena.over() && !arena.out(me));
    sight.eyes = peek.then_some(me);
    troupe.hide = sight.eyes;
    let winner = arena.best().filter(|_| arena.over()).and_then(|w| at(w).map(|p| p.truncate().extend(0.) + arena.lift(w)));
    let flight = arena.flight(me).filter(|_| !arena.out(me));
    troupe.follow = (A::GHOSTS || flight.is_some()).then_some((me, if peek { 36. } else { 104. }));
    troupe.pilot = flight.filter(|_| !peek).map(|_| feet);
    let (goal, k) = if let Some(flight) = flight {
        (flight.camera(feet, peek, view.fov.to_radians()), 1.)
    } else if !peek && !arena.out(me) && let Some(chase) = arena.chase(feet, sight.look) {
        (chase, 1.)
    } else if peek {
        if roster.players[me].is_bot {
            // автоигра: голову ведёт туда, куда бежит
            let turn = (arena.gaze(me, p).to_angle() - sight.look.x + PI).rem_euclid(TAU) - PI;
            sight.look.x += turn * ease(5.);
        }
        let bob = if A::FREE_LOOK { feet.z } else { sight.stride.eyes(0., 0.).y };
        let flat = Vec2::from_angle(sight.look.x);
        let low = if arena.low(me) { 4.5 } else { 0. };
        sight.dip += (low - sight.dip) * ease(if low > sight.dip { 26. } else { 9. });
        // в подкате глаза у земли: насколько, едет в растяжке (`Moves::sink`)
        let slide = arena.moves(me).and_then(|_| critters.iter().find(|c| c.0.player == me)).map_or(0., |c| (c.1.scale.z - 1.) * 100.);
        let eye = (p - flat * BACK).extend(arena.eye_height() + bob - sight.dip - slide + effects.of(me).hop()) + arena.lift(me);
        let dir = flat.extend(sight.look.y.tan() + sight.dip * 0.028);
        ((eye, eye + dir.normalize_or(Vec3::Y) * 100., view.fov.to_radians()), 1.)
    } else if let Some(w) = winner {
        sight.spin += dt * 0.3;
        let from = if A::CRAMPED {
            let (eye, to) = arena.shot(w.truncate());
            Quat::from_rotation_z((sight.spin * 2.).sin() * 0.15) * (eye - to).normalize() * 74. + Vec3::Z * 10.
        } else {
            (Vec2::from_angle(-FRAC_PI_2 + sight.spin) * 46.).extend(27.)
        };
        ((w + from, w + Vec3::Z * 10., 0.8), ease(3.2))
    } else {
        let (eye, to) = arena.shot(p);
        // В боковых играх обе команды должны помещаться и в узком окне.
        let fov = match &*lens {
            Projection::Perspective(lens) if fixed == Some(false) => {
                let ratio = (16. / 9. / lens.aspect_ratio).max(1.);
                2. * ((FOV * 0.5).tan() * ratio).atan()
            }
            _ => FOV,
        };
        ((eye, to, fov), ease(9.))
    };
    let (eye, to, fov) = sight.cam.map_or(goal, |c| (c.0.lerp(goal.0, k), c.1.lerp(goal.1, k), c.2 + (goal.2 - c.2) * k));
    sight.cam = Some((eye, to, fov));
    *tf = Transform::from_translation(eye).looking_at(to, Vec3::Z);
    if let Some(flight) = flight {
        tf.rotate_local_z(-flight.bank * 0.16);
    }
    troupe.grip = (peek && flight.is_none()).then(|| bare(&tf, &view, time.elapsed_secs(), &sight.stride));
    space::set_fov(&mut lens, fov);
    if let Projection::Perspective(p) = &mut *lens {
        p.near = if peek { 1. } else { 4. };
    }
}

/// Плавно от 0 до 1.
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// С какой стороны смотреть на того, кто в `p`: обычно под наклоном `tilt`, а из-за высокого — круче, поверх него.
/// `things` — след и высота того, что стоит во дворе.
pub(super) fn over_walls(p: Vec2, tilt: f32, things: impl Iterator<Item = (Rect, f32)>) -> Vec3 {
    let tan = things.map(|(r, h)| {
        let (gap, aside) = (p.y - r.max.y, (r.min.x - p.x).max(p.x - r.max.x));
        // подходит сбоку — камера поднимается заранее и плавно
        let k = smooth((30. - aside) / 24.) * smooth((gap + 4.) / 9.);
        tilt + (((h - 8.) / gap.max(5.)).clamp(tilt, 4.5) - tilt) * k
    });
    Vec3::new(0., -1., tan.fold(tilt, f32::max)).normalize()
}

/// Чушпаны лицом к камере, под ними тени и круги; кто выбыл — с черепом.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn stand<A: Scene>(
    settings: Res<crate::settings::Settings>,
    arena: Res<A>,
    troupe: Res<Troupe>,
    cams: Query<&Transform, With<Camera2d>>,
    mut critters: Query<(&Critter, &mut Transform, &Children), Without<Camera2d>>,
    parts: Query<(&Sprite, Has<CritterBody>), With<ChildOf>>,
    mut tags: Query<(&Tag, &mut Transform, &mut Sprite, &mut Visibility), (Without<ChildOf>, Without<Critter>, Without<Camera2d>)>,
    mut faces: Query<(&Face, &mut ImageNode)>,
    mut skulls: Query<(&Skull, &mut Visibility), (Without<Tag>, Without<Critter>)>,
) {
    let Ok(cam) = cams.single() else { return };
    let turn = space::face(cam, 0.25);
    let mut seen = vec![None; troupe.gait.len()];
    for (c, mut tf, kids) in &mut critters {
        let Some(place) = seen.get_mut(arena.figure(c.player)) else { continue };
        tf.rotation = turn;
        let look = kids.iter().filter_map(|k| parts.get(k).ok()).find(|p| p.1).map_or((0, false), |(s, _)| (s.texture_atlas.as_ref().map_or(0, |a| a.index), s.flip_x));
        if c.anim != Anim::Hidden {
            *place = Some((tf.translation, look));
        }
    }
    let sun = SUN.normalize();
    let cast = Quat::from_mat3(&Mat3::from_cols(-sun.perp().extend(0.), sun.extend(0.), Vec3::Z));
    for (Tag(i, ring), mut tf, mut s, mut vis) in &mut tags {
        let place =
            seen[*i].filter(|(p, _)| if *ring { !arena.out(*i) } else { !arena.afloat(*i) && settings.shadow(cam, *p) }).and_then(|(p, look)| Some((troupe.shade(*i, p)?, look)));
        vis.set_if_neq(if place.is_some() { Visibility::Visible } else { Visibility::Hidden });
        let Some((p, (frame, flip))) = place else { continue };
        if *ring {
            tf.translation = p + Vec3::Z * 0.5;
        } else {
            (tf.translation, tf.rotation) = (p + Vec3::Z * 0.4, cast);
            s.flip_x = flip;
            if let Some(a) = &mut s.texture_atlas {
                a.index = frame;
            }
        }
    }
    for (Face(i), mut img) in &mut faces {
        let color = if arena.out(*i) { Color::srgb(0.42, 0.42, 0.48) } else if arena.green(*i) { Color::srgb(0.35, 1., 0.3) } else { Color::WHITE };
        if img.color != color {
            img.color = color;
        }
    }
    for (Skull(i), mut vis) in &mut skulls {
        vis.set_if_neq(if arena.out(*i) { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Новый свет на листы двора и на самих чушпанов.
pub(crate) fn relight(light: Light, list: &[Handle<Sheet3d>], troupe: &Troupe, sheets: &mut Assets<Sheet3d>, clays: &mut Assets<Clay>) {
    for h in list {
        if let Some(mut s) = sheets.get_mut(h) && s.light != light {
            s.light = light;
        }
    }
    for skin in troupe.gait.iter().flat_map(|g| &g.skins) {
        if let Some(mut c) = clays.get_mut(skin) {
            Clay::relight(&mut c, &light);
        }
    }
}

// ---------------------------------------------------------------- лепка каждый кадр

/// Пустой лист для лепки: крупинка под землёй, на пустую сетку движок ругается каждый кадр.
pub(crate) fn canvas() -> Shape {
    let mut s = Shape::new(Vec2::ONE);
    s.plain([Vec3::Z * -900.; 4], Vec3::ZERO);
    s
}

/// Плоское кольцо на земле в тушевой обводке: `share` — какая доля дуги видна, от верха по часовой.
pub(super) fn hoop(s: &mut Shape, at: Vec2, r: f32, wide: f32, share: f32, color: Vec3) {
    let n = (share.clamp(0., 1.) * 40.).ceil() as usize;
    for (grow, z, color) in [(0.55, 0.2, INK), (0., 0.3, color)] {
        let [a, b] = [r - wide * 0.5 - grow, r + wide * 0.5 + grow];
        for i in 0..n {
            let [p, q] = [i as f32, (i + 1) as f32].map(|i| Vec2::from_angle(FRAC_PI_2 - (i / 40.).min(share) * TAU));
            s.skin([p * a, p * b, q * b, q * a].map(|v| (at + v).extend(z)), [Vec2::ZERO; 4], Vec3::Z, color, mark::HELD);
        }
    }
}

/// Стрелка «это ты» над своим чушпаном, пока смотрим не из глаз: всю игру, и над лежащим тоже.
pub(super) fn here(s: &mut Shape, arena: &impl Scene, sight: &Sight, troupe: &Troupe, me: usize, at: Vec3, t: f32) {
    if let Some(p) = troupe.shade(me, at + arena.lift(me)).filter(|_| sight.eyes.is_none()) {
        let up = if troupe.corpse(me).is_some() { 15. } else { 27. };
        pin(s, p + Vec3::Z * up, 1.25, GOLD, t);
    }
}
/// Стрелка остриём вниз: висит и крутится.
pub(crate) fn pin(s: &mut Shape, at: Vec3, size: f32, color: Vec3, t: f32) {
    let tf = Transform::from_translation(at + Vec3::Z * (t * 4.).sin()).with_rotation(Quat::from_rotation_z(t * 1.5)).with_scale(Vec3::splat(size));
    s.lathe(&tf, &[Vec2::ZERO, Vec2::new(2.6, 4.2), Vec2::new(0., 4.2)], 4, color, mark::HELD, 0.5);
}

/// Звезда лицом к камере, с обводкой.
fn star(s: &mut Shape, cam: &Transform, at: Vec3, r: f32, spin: f32, color: Vec3) {
    let (x, y, back) = (cam.right().as_vec3(), cam.up().as_vec3(), cam.forward().as_vec3());
    for (r, at, color) in [(r * 1.4, at + back * 0.4, INK), (r, at, color)] {
        let p = |k: usize| {
            let (a, r) = (spin + k as f32 * PI / 5., if k % 2 == 0 { r } else { r * 0.45 });
            at + x * a.sin() * r + y * a.cos() * r
        };
        for k in (0..10).step_by(2) {
            s.skin([at, p(k + 9), p(k), p(k + 1)], [Vec2::ZERO; 4], -back, color, mark::HELD);
        }
    }
}

/// Капля: снизу шар, сверху остриё.
const TEAR: [(f32, f32); 7] = [(0., -1.), (0.5, -0.87), (0.87, -0.5), (1., 0.), (0.87, 0.5), (0.45, 1.2), (0., 1.9)];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Drop,
    Puff,
    Star,
    Paper,
    Note,
    /// Дым и обломки.
    Smoke,
    Chip,
}

#[derive(Clone)]
struct Bit {
    kind: Kind,
    at: Vec3,
    vel: Vec3,
    /// Прожила и сколько ей жить.
    t: f32,
    life: f32,
    r: f32,
    color: Vec3,
    /// Зерно: поворот и покачивание.
    seed: f32,
}

/// Брызги, пыль, звёздочки, конфетти и ноты. Бросает их логика, но на игру они не влияют: случайность своя.
#[derive(Resource, Clone, Default)]
pub(crate) struct Bits {
    list: Vec<Bit>,
    /// Круги на воде: место, возраст 0..1, сила.
    pub rings: Vec<Vec4>,
    seed: u32,
}

impl Bits {
    fn roll(&mut self, a: f32, b: f32) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        a + (b - a) * (self.seed >> 8) as f32 / 16_777_216.
    }
    fn throw(&mut self, kind: Kind, at: Vec3, vel: Vec3, life: f32, r: f32, color: Vec3) {
        let seed = self.roll(0., TAU);
        // ponytail: больше трёхсот разом не бывает нужно, лишнее отбрасываем
        if self.list.len() < 300 {
            self.list.push(Bit { kind, at, vel, t: 0., life, r, color, seed });
        }
    }
    fn any_way(&mut self) -> Vec2 {
        let a = self.roll(0., TAU);
        Vec2::from_angle(a)
    }
    pub fn ring(&mut self, at: Vec2, force: f32) {
        if self.rings.len() == 8 {
            self.rings.remove(0);
        }
        self.rings.push(at.extend(0.).extend(force));
    }
    /// Плюхнулся в воду: корона брызг и круги.
    pub fn splash(&mut self, at: Vec2) {
        self.ring(at, 1.);
        for k in 0..30 {
            let (dir, out, up) = (self.any_way(), self.roll(6., 34.), self.roll(38., 92.));
            let (r, blue) = (self.roll(0.3, 1.05), self.roll(0., 1.));
            let color = Vec3::new(0.24, 0.52, 0.60).lerp(Vec3::new(0.62, 0.86, 0.88), blue);
            self.throw(Kind::Drop, (at + dir * (2. + k as f32 * 0.12)).extend(0.), (dir * out).extend(up), 2., r, color);
        }
    }
    /// Густые капли цвета `color` во все стороны; `force` 1 — плюхнулся целый пузырёк.
    pub fn goo(&mut self, at: Vec3, n: usize, force: f32, color: Vec3) {
        for _ in 0..n {
            let (dir, out, up) = (self.any_way(), self.roll(8., 70.) * force, self.roll(20., 105.) * force);
            let (r, tone) = (self.roll(0.4, 1.5) * (0.5 + 0.5 * force), self.roll(0.7, 1.4));
            self.throw(Kind::Drop, at, (dir * out).extend(up), 2., r, color * tone);
        }
    }
    /// Брызги из-под лап.
    pub fn spray(&mut self, at: Vec2, back: Vec2) {
        let (side, up, r) = (self.any_way() * 9., self.roll(12., 30.), self.roll(0.35, 0.8));
        self.throw(Kind::Drop, at.extend(0.6), (back * 22. + side).extend(up), 1.2, r, Vec3::new(0.40, 0.66, 0.70));
    }
    /// Пыль от удара о землю.
    pub fn dust(&mut self, at: Vec2, n: usize) {
        for _ in 0..n {
            let (dir, out, r, life) = (self.any_way(), self.roll(16., 38.), self.roll(1.6, 3.1), self.roll(0.35, 0.65));
            self.throw(Kind::Puff, (at + dir * 5.).extend(1.4), (dir * out).extend(self.seed as f32 % 7.), life, r, Vec3::new(0.74, 0.68, 0.54));
        }
    }
    /// Искры от толчка.
    pub fn stars(&mut self, at: Vec2) {
        for _ in 0..7 {
            let (dir, out, up, r) = (self.any_way(), self.roll(18., 42.), self.roll(-6., 34.), self.roll(1., 1.9));
            self.throw(Kind::Star, at.extend(12.), (dir * out).extend(up), 0.5, r, GOLD * 1.1);
        }
    }
    pub fn paper(&mut self, at: Vec3, n: usize, colors: &[Vec3]) {
        for k in 0..n {
            let (dir, out, up, life) = (self.any_way(), self.roll(8., 58.), self.roll(46., 104.), self.roll(1.6, 3.));
            let r = self.roll(0.8, 1.5);
            self.throw(Kind::Paper, at, (dir * out).extend(up), life, r, colors[k % colors.len()]);
        }
    }
    /// Обломки цвета `color`: разлетаются и скачут.
    pub fn chips(&mut self, at: Vec3, n: usize, color: Vec3) {
        for _ in 0..n {
            let (dir, out, up) = (self.any_way(), self.roll(14., 62.), self.roll(40., 96.));
            let (r, tone, life) = (self.roll(0.7, 1.9), self.roll(0.7, 1.25), self.roll(1., 1.8));
            self.throw(Kind::Chip, at, (dir * out).extend(up), life, r, color * tone);
        }
    }
    pub fn smoke(&mut self, at: Vec3) {
        let (dir, up, r, grey) = (self.any_way() * 5., self.roll(14., 26.), self.roll(2., 3.4), self.roll(0.06, 0.14));
        self.throw(Kind::Smoke, at, dir.extend(up), 0.9, r, Vec3::new(1., 1., 1.12) * grey);
    }
    pub fn note(&mut self, at: Vec3, color: Vec3) {
        let (dir, up) = (self.any_way() * 7., self.roll(11., 17.));
        self.throw(Kind::Note, at, dir.extend(up), 2., 1., color);
    }

    /// Летят и гаснут; капля, упавшая в воду (`wet`), оставляет круг.
    pub fn step(&mut self, dt: f32, wet: impl Fn(Vec2) -> bool) {
        let mut fell = vec![];
        self.list.retain_mut(|b| {
            b.t += dt;
            b.at += b.vel * dt;
            match b.kind {
                Kind::Drop => b.vel.z -= 190. * dt,
                Kind::Puff => b.vel *= 1. - (4.5 * dt).min(1.),
                Kind::Star => b.vel *= 1. - (3. * dt).min(1.),
                Kind::Paper => {
                    b.vel *= 1. - (1.5 * dt).min(1.);
                    b.vel.z = (b.vel.z - 60. * dt).max(-15.);
                    b.at.x += (b.t * 5. + b.seed).sin() * 7. * dt;
                    b.at.z = b.at.z.max(0.5);
                }
                Kind::Note => b.at.x += (b.t * 5. + b.seed).sin() * 9. * dt,
                Kind::Smoke => {}
                Kind::Chip => {
                    b.vel.z -= 190. * dt;
                    if b.at.z < b.r && b.vel.z < 0. {
                        (b.at.z, b.vel) = (b.r, b.vel * Vec3::new(0.5, 0.5, -0.35));
                    }
                }
            }
            let down = b.kind == Kind::Drop && b.at.z < -1.;
            if down && b.r > 0.8 && wet(b.at.truncate()) {
                fell.push(b.at.truncate());
            }
            b.t < b.life && !down
        });
        for at in fell.into_iter().take(2) {
            if self.rings.len() < 7 {
                self.ring(at, 0.45);
            }
        }
        self.rings.retain_mut(|r| {
            r.z += dt / 1.9;
            r.z < 1.
        });
    }

    pub fn draw(&self, s: &mut Shape, cam: &Transform) {
        // то, что вплотную к глазам, закрыло бы весь экран
        for b in self.list.iter().filter(|b| b.at.distance(cam.translation) > 14.) {
            let k = b.t / b.life;
            match b.kind {
                Kind::Drop => {
                    // капля вытянута вдоль полёта
                    let fast = 1. + b.vel.length() * 0.008;
                    let tf = Transform::from_translation(b.at).with_rotation(Quat::from_rotation_arc(Vec3::Z, b.vel.normalize_or(Vec3::Z))).with_scale(Vec3::new(1., 1., fast) * b.r);
                    s.lathe(&tf, &TEAR.map(Vec2::from), 8, b.color, mark::GLOSS, 0.3 / b.r);
                }
                Kind::Puff | Kind::Smoke => {
                    let r = b.r * (0.5 + 1.4 * k) * (1. - k * k).max(0.05);
                    s.orb(b.at + Vec3::Z * r * 0.5, Vec3::splat(r), 6, b.color, mark::SOLID, 0.);
                }
                Kind::Chip => {
                    let turn = Quat::from_euler(EulerRot::ZXY, b.seed, b.t * 11. * (1. - k), b.t * 7. * (1. - k));
                    let size = Vec3::new(1.6, 1.1, 0.9) * b.r * (1. - k * k * k);
                    s.bar(&Transform::from_translation(b.at).with_rotation(turn), size, b.color, mark::SOLID, 0.16);
                }
                Kind::Star => star(s, cam, b.at, b.r * (1. - k * k), b.seed + b.t * 9., b.color),
                Kind::Paper => {
                    let turn = Quat::from_euler(EulerRot::ZXY, b.seed, b.t * (4. + b.seed), b.t * 3.);
                    let turn = if b.at.z < 0.7 { Quat::from_rotation_z(b.seed) } else { turn };
                    let q = [(-1., 0.6), (1., 0.6), (1., -0.6), (-1., -0.6)].map(|(x, y)| b.at + turn * Vec3::new(x, y, 0.) * b.r * (1. - k * k * k));
                    let out = turn * Vec3::Z;
                    // к камере — светлой стороной: конфетти не чернеет
                    let out = if out.dot(cam.translation - b.at) < 0. { -out } else { out };
                    s.skin(q, [Vec2::ZERO; 4], out + Vec3::Z * 0.01, b.color, mark::SOLID);
                }
                Kind::Note => {
                    let r = (1. - (2. * k - 1.).powi(4)).max(0.) * 1.5;
                    if r > 0.05 {
                        let (x, y) = (cam.right().as_vec3(), Vec3::Z);
                        let lean = (b.t * 5. + b.seed).cos() * 0.25;
                        let (x, y) = (x * lean.cos() + y * lean.sin(), y * lean.cos() - x * lean.sin());
                        let (o, up) = (b.at, b.at + x * r + y * 4.6 * r);
                        s.orb(o, Vec3::new(1.25, 0.9, 1.) * r, 6, b.color, mark::HELD, 0.35);
                        s.rod(o + x * r, up, (0.24 * r, 0.24 * r), 5, b.color, mark::HELD, 0.3);
                        s.rod(up, up + x * 1.7 * r - y * 1.5 * r, (0.5 * r, 0.2 * r), 5, b.color, mark::HELD, 0.3);
                    }
                }
            }
        }
    }
}

/// Готовую лепку — на экран.
pub(crate) fn show(s: Shape, meshes: &mut Assets<Mesh>, q: &Query<&Mesh2d, With<Painted>>) {
    if let Ok(m) = q.single() {
        let _ = meshes.insert(m.id(), s.mesh());
    }
}
