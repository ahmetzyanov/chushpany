//! Экран подвала: камера из глаз (V — со стороны), мышь, лапы со стволом, зеркало, перекрестье.
//! Комната — в `room.rs`, лепные чушпаны, оружие и прицел — те же, что в «Стрелке».
use bevy::{
    camera::{primitives::Aabb, visibility::{NoAutoAabb, NoFrustumCulling}},
    input::mouse::AccumulatedMouseMotion,
    window::{CursorOptions, PrimaryWindow},
};
use std::f32::consts::{FRAC_PI_2, TAU};

use super::{plan::*, *};
use crate::{
    art::ArtLoader,
    clay::{self, Clay, Hands},
    minigames::{
        Game,
        balkon::view::{Cast, Scope, Skin, Stage, Troupe, act, aimed, bare, dress, flash, flashes, fly, lift, narrow, recoil, smooth, sprite},
        paintball::{
            view::Stride,
            pack,
            view::{Aimer, Bit, Hud, away, bits as smoke, chase, converge, fiddle, head, puffs, shell, sights},
            wrap,
        },
        yard::{Bits, Painted, relight, show},
    },
    net::LocalInput,
    space::{self, Depth3d, Eyes, Light, Shape, Sheet3d},
};

/// Как стоит камера: в глазах, за спиной, кругом убитого, перед тем, кто переодевается.
#[derive(Clone, Copy, PartialEq, Default)]
enum Cam {
    #[default]
    Eyes,
    Back,
    Round,
    Dress,
}

/// Взгляд этого экрана: на игру не влияет. Те же части, что у `Sight` «Стрелки».
#[derive(Resource, Default)]
pub(super) struct Sight {
    pub look: Vec2,
    shot: Vec2,
    eye: Vec3,
    roll: f32,
    back: f32,
    /// Мышь заперта; смотрим со спины; V ещё держат.
    held: bool,
    pub behind: bool,
    v: bool,
    zoom: bool,
    pub ads: f32,
    slow: f32,
    how: Cam,
    pub cam: Transform,
    from: Transform,
    move_t: f32,
    stride: Stride,
    drag: Vec2,
    mark: f32,
    hits: u32,
    guarded_hits: u32,
    guarded: bool,
    heads: u32,
    head: bool,
    /// Сколько уже ходит вокруг убитого.
    since: f32,
    /// На что смотрит: этим можно воспользоваться.
    pub spot: Option<Spot>,
    /// В машине: куда повёрнута голова от носа, давно ли её не трогали, насколько камера ушла за корму и куда там смотрит.
    pub gaze: Vec2,
    pub rest: f32,
    pub chase: f32,
    pub yaw: f32,
}

/// Комната на экране: чем нарисована и что в ней движется.
#[derive(Resource, Default)]
pub(super) struct Scene {
    /// Стены подвала, то же за зеркалом и движущееся: свет на всех один. У паркинга — свой.
    sheets: Vec<Handle<Sheet3d>>,
    pub garage: Vec<Handle<Sheet3d>>,
    /// Какой свет уже роздан (подвала и паркинга) и кто из чушпанов под каким.
    lit: Option<([Light; 2], Vec<(bool, AssetId<Clay>)>)>,
    pub motion: room::Motion,
    /// Кто в каком порядке стоит в `Troupe`.
    slots: Vec<u8>,
    /// По каждому: давно ли стрелял и что делали ноги — для гильз и пыли.
    seen: Vec<(f32, Gait, bool)>,
    note: f32,
    /// Шкурки стволов на щите: гаснут вместе со светом.
    rack: Vec<Handle<Clay>>,
}

/// Стены подвала, то же за зеркалом и паркинг: лепятся один раз за запуск.
#[derive(Resource)]
pub(super) struct Walls([Handle<Mesh>; 5], Handle<Image>);

/// Стены паркинга (`true`) или подвала: чего в проём не видно, то и не рисуем.
#[derive(Component, Clone)]
pub(super) struct Hall(bool);

/// Под чушпаном: круг его цвета (`true`) или тень.
#[derive(Component)]
pub(super) struct Under(usize, bool);
/// Ствол на щите: какой, где висит и во сколько раз меньше настоящего.
#[derive(Component)]
pub(super) struct Hung(Weapon, Vec3, f32);
/// Отражение чушпана в зеркале: чьё, сам или контур.
#[derive(Component)]
pub(super) struct Twin(usize, usize);

impl Stage for LobbySim {
    const GAME: Game = Game::None;
    fn scope(&self) -> impl Bundle + Clone {
        DespawnOnExit(AppState::Lobby)
    }
    fn light(&self) -> Light {
        room::light(self, self.dark as u8 as f32, std::iter::empty())
    }
    fn armed(&self, i: usize) -> bool {
        self.players.get(i).is_some_and(|p| p.up && p.own > 0)
    }
    fn weapon(&self, i: usize) -> Option<Weapon> {
        // у убитого ствол падает рядом
        self.armed(i).then(|| self.players[i].arms.gun()).filter(|g| *g != Weapon::Knife || self.ride(self.players[i].slot).is_none())
    }
    fn aim(&self, i: usize) -> Option<Vec3> {
        self.players.get(i).filter(|p| !p.lying()).map(|p| look_dir(p.look))
    }
    fn vel(&self, i: usize) -> Vec2 {
        self.players[i].go
    }
    fn moves(&self, i: usize) -> Option<&Moves> {
        self.players.get(i).map(|p| &p.m)
    }
    fn figure(&self, id: usize) -> usize {
        id.checked_sub(SEAT).unwrap_or(usize::MAX)
    }
    fn guise(&self, i: usize, _: &Roster) -> Option<(usize, usize)> {
        Some(self.players.get(i).map_or((0, 0), |p| (p.character as usize, p.hat as usize)))
    }
    fn fallen(&self, i: usize) -> Option<Blow> {
        self.players.get(i).filter(|p| p.dead > 0.).map(|p| p.blow)
    }
    fn boxes(&self) -> impl Iterator<Item = [Vec3; 2]> {
        ALL.iter().copied()
    }
    fn tint(&self, _: usize) -> LinearRgba {
        LinearRgba::WHITE
    }
    fn held<'a>(&'a self, i: usize, effects: &'a Effects) -> &'a Held {
        // `usize::MAX` ни у кого нет: там и пусто
        self.players.get(i).map_or(effects.of(usize::MAX), |p| &p.held)
    }
    fn run(&self, i: usize) -> f32 {
        let p = &self.players[i];
        let load = p.arms.loading().map_or(0., |(_, k)| smooth((0.5 - (k - 0.5).abs()) * 8.));
        smooth(p.m.run / RAISE) * (1. - load)
    }
}

pub(super) fn plugin(app: &mut App) {
    let on = in_state(AppState::Lobby).and_then(resource_exists::<Scene>).and_then(resource_exists::<LobbySim>);
    app.add_systems(OnEnter(AppState::Lobby), setup)
        .add_systems(OnExit(AppState::Lobby), (space::leave, cleanup, |look: Option<ResMut<crate::look::Look>>| look.into_iter().for_each(|mut l| l.dim = 0.)))
        .add_systems(PreUpdate, take_aim.after(crate::emote::wheel::choose).run_if(crate::emote::wheel::aiming).run_if(on.clone()))
        // одним списком: во вложенных скобках `chain` порядок внутри не держит, и тело с лапами отстают от камеры
        .add_systems(EachFrame, (
            (seat, cars::outfit, cars::watch, camera, stand, rack, hold, dress::<LobbySim>, act::<LobbySim>, cars::seat, cars::place, cars::rubber).chain(),
            (flash, mirror, dim, sparks, smoke, fly, paint, hitboxes, screen, street::traffic, cars::hum, super::tags).chain(),
        ).chain().run_if(on));
}

/// Свет в подвале приглушён: на столько ступеней темнее, чем камера выбрала бы сама; на паркинге темнее, а погасили в подвале лампы — ещё темнее.
fn dim(sim: Option<Res<LobbySim>>, sight: Res<Sight>, look: Option<ResMut<crate::look::Look>>, time: Res<Time>) {
    if let (Some(sim), Some(mut look)) = (sim, look) {
        let to = if sight.cam.translation.x < PARK.max.x { 1.35 } else if sim.dark { 1.9 } else { 0.75 };
        look.dim += (to - look.dim) * (time.delta_secs() * 5.).min(1.);
    }
}

fn cleanup(mut commands: Commands, mut cursors: Query<&mut CursorOptions>) {
    for mut c in &mut cursors {
        crate::cursor::release(&mut c);
    }
    commands.remove_resource::<Scene>();
    commands.remove_resource::<Sight>();
    commands.remove_resource::<Bits>();
    commands.remove_resource::<Troupe>();
    commands.remove_resource::<cars::Fleet>();
}

#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    device: Option<Res<bevy::render::renderer::RenderDevice>>,
    art: Res<Art>,
    (sim, net): (Option<Res<LobbySim>>, Res<Net>),
    (cast, walls): (Option<Res<Cast>>, Option<Res<Walls>>),
    (mut ld, mut images, mut meshes): (ResMut<ArtLoader>, ResMut<Assets<Image>>, ResMut<Assets<Mesh>>),
    (mut sheets, mut depths, mut clays): (ResMut<Assets<Sheet3d>>, ResMut<Assets<Depth3d>>, ResMut<Assets<Clay>>),
    (sound, mut motors): (Option<Res<crate::audio::AudioSettings>>, Option<ResMut<Assets<crate::motor::Motors>>>),
    mut cams: Query<(Entity, &mut Projection), With<Camera2d>>,
    mut arrow: Query<&mut Visibility, With<YouArrow>>,
) {
    space::enter(&mut commands, &mut cams);
    for mut v in &mut arrow {
        *v = Visibility::Hidden;
    }
    let scope = DespawnOnExit(AppState::Lobby);
    let look = sim.as_ref().and_then(|s| s.player(net.slot)).map_or(Vec2::new(SPAWN_YAW, 0.), |p| p.look);
    commands.insert_resource(Sight { look, shot: look, slow: 1., move_t: 1., ..default() });
    commands.insert_resource(Bits::default());
    commands.insert_resource(Troupe::default());
    if cast.is_none() {
        commands.insert_resource(Cast::default());
    }
    cars::setup(&mut commands, &mut meshes, &mut sheets, &mut ld, &mut images, (&art.soft_shadow, motors.as_deref_mut().filter(|_| sound.is_some_and(|s| s.enabled))));
    let ([room, glass, garage, outside, passing], image) = match walls {
        Some(w) => (w.0.clone(), w.1.clone()),
        None => {
            let [room, glass] = room::fixed();
            let w = Walls([room, glass, garage::fixed(), street::fixed(), crate::minigames::balkon::view::passing_car()].map(|s| meshes.add(s.mesh())), ld.load("podval.webp", true));
            let both = (w.0.clone(), w.1.clone());
            commands.insert_resource(w);
            both
        }
    };
    let light = sim.as_ref().map_or_else(default, |s| s.light());
    let sheet = Sheet3d { light, ..Sheet3d::new(image) };
    let (_, room) = space::under(&mut commands, (&mut depths, &mut sheets), room, sheet.clone(), (Hall(false), Visibility::Visible, NoFrustumCulling, scope.clone()));
    let (_, garage) = space::under(&mut commands, (&mut depths, &mut sheets), garage, Sheet3d { light: garage::light(), ..sheet.clone() }, (Hall(true), Visibility::Visible, NoFrustumCulling, scope.clone()));
    let street = Sheet3d { light: street::light(), ..Sheet3d::new(ld.load("balkon.webp", true)) };
    space::under(&mut commands, (&mut depths, &mut sheets), outside, street.clone(), (NoFrustumCulling, scope.clone()));
    let traffic = sheets.add(street);
    for i in 0..6 {
        commands.spawn((street::Passing(i), Mesh2d(passing.clone()), MeshMaterial2d(traffic.clone()), scope.clone()));
    }
    // отражение — вторая комната за дырой в стене; нет зеркала в кадре — нет и её
    let pane = Aabb::from_min_max(Vec3::new(MIRROR.x - PANE.x, MIRROR.y, 0.), Vec3::new(MIRROR.x + PANE.x, MIRROR.y, PANE.y));
    let (_, glass) = space::under(&mut commands, (&mut depths, &mut sheets), glass, sheet.clone(), (pane, NoAutoAabb, scope.clone()));
    let sheet = sheets.add(sheet);
    commands.insert_resource(Scene { sheets: vec![room, glass, sheet.clone()], garage: vec![garage], ..default() });
    commands.spawn((Painted, Mesh2d(meshes.add(blank().mesh())), MeshMaterial2d(sheet), NoFrustumCulling, scope.clone()));
    let hidden = || (Transform::default(), Visibility::Hidden, scope.clone());
    let (_, pose) = clay::blank();
    let none = meshes.add(blank().mesh());
    for i in 0..MAX_PLAYERS {
        commands.spawn((Under(i, false), sprite(&art.soft_shadow, Vec2::splat(19.), Color::BLACK.with_alpha(0.55)), hidden()));
        commands.spawn((Under(i, true), sprite(&art.ring_hd, Vec2::splat(15.), palette::player_color(i).with_alpha(0.8)), hidden()));
        let pair = Clay::figure(device.as_deref(), pose.clone(), light).pair(&mut clays);
        for (ink, skin) in pair.into_iter().enumerate() {
            commands.spawn((Twin(i, ink), Mesh2d(none.clone()), MeshMaterial2d(skin), clay::bounds(), hidden()));
        }
    }
    flashes(&mut commands, &mut images, scope.clone(), 0..MAX_PLAYERS);
    sights(&mut commands, &mut images, &art, scope, Weapon::Ak, false);
}

/// Пустая лепка листа `podval.webp`: на сетку без вершин движок ругается.
fn blank() -> Shape {
    let mut s = Shape::new(leaf::LEAF);
    s.plain([Vec3::Z * -900.; 4], Vec3::ZERO);
    s
}

// ---------------------------------------------------------------- управление

/// Мышь (или правый стик, или стрелки) крутит головой, левая кнопка стреляет, толкает и пинает, правая — прицел, V меняет вид.
#[allow(clippy::too_many_arguments)]
fn take_aim(
    (sim, net, troupe): (Res<LobbySim>, Res<Net>, Res<Troupe>),
    modals: Query<(), With<Modal>>,
    wardrobe: Res<WardrobeUi>,
    time: Res<Time<Real>>,
    (prefs, mut filter): (Res<crate::settings::Settings>, Local<Vec2>),
    (mut wheel, mut zoom): (MessageReader<bevy::input::mouse::MouseWheel>, Local<(bool, bool)>),
    (mouse, motion, keys): (Res<ButtonInput<MouseButton>>, Res<AccumulatedMouseMotion>, Res<ButtonInput<KeyCode>>),
    pads: Query<&Gamepad>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut local: ResMut<LocalInput>,
    mut sight: ResMut<Sight>,
) {
    let Some(me) = sim.players.iter().position(|p| p.slot == net.slot) else { return };
    let on = modals.is_empty();
    if let Ok((w, mut c)) = windows.single_mut() {
        crate::cursor::sync(&mut c, on && w.focused, false, mouse.just_pressed(MouseButton::Left), &mut sight.held);
        if !sight.held {
            *filter = Vec2::ZERO;
        }
    }
    let v = prefs.view(&keys, &mouse, &pads);
    if on && v && !sight.v {
        sight.behind = !sight.behind;
    }
    sight.v = v;
    if sim.players[me].held.play.is_some_and(Play::fetch) {
        let to = sim.players[me].look;
        let k = 1. - (-10. * time.delta_secs()).exp();
        sight.look.x += wrap(to.x - sight.look.x) * k;
        sight.look.y += (to.y - sight.look.y) * k;
        sight.shot = sight.look;
        sight.zoom = false;
        local.it.aim = pack(sight.look);
        return;
    }
    let armed = sim.armed(me);
    let roll = wheel.read().map(|m| m.y).sum::<f32>();
    let aiming = on && armed;
    if !aiming {
        *zoom = default();
    }
    sight.zoom = aiming && prefs.aim_or_stab(&keys, &mouse, &pads, false, sim.weapon(me) == Some(Weapon::Knife), &mut zoom);
    let it = &mut local.it;
    if wardrobe.open {
        // переодевается — стоит лицом к камере, то есть спиной к зеркалу
        it.aim = pack(Vec2::new(-FRAC_PI_2, 0.));
    }
    if !on {
        return;
    }
    if let Some((k, e)) = sim.ride(net.slot) {
        // за рулём мышь вертит головой, а ход — это руль и педали; стрелки тоже рулят
        let (p, armed) = (&sim.players[me], armed && e.seated());
        let turn = space::turn_head(&prefs, &mut filter, if sight.held { motion.delta } else { Vec2::ZERO }, &default(), &pads, &mut Intent::default(), time.delta_secs())
            * sight.slow
            * prefs.zoom_speed(sight.ads, p.arms.gun() == Weapon::Rifle);
        // с оружием голова сама к дороге не возвращается: сбила бы прицел
        sight.rest = if armed || turn.length() > 1e-4 { 0. } else { sight.rest + time.delta_secs() };
        sight.gaze += turn;
        sight.gaze = if sight.behind { Vec2::new(wrap(sight.gaze.x), sight.gaze.y.clamp(-0.7, 0.2)) } else { sight.gaze.clamp(Vec2::new(-2.5, -0.95), Vec2::new(2.5, 0.5)) };
        // высунулся в своё окно — в чужое уже не смотрит; сзади камера ходит по кругу, поэтому доворачивает коротким путём
        let to = if sight.behind { e.limit(sight.gaze.x) } else { (sight.gaze.x * e.seat.side()).max(-0.68) * e.seat.side() };
        sight.gaze.x += wrap(to - sight.gaze.x) * sight.ads;
        if e.time < 0. {
            // При обходе держим машину в кадре, к концу смотрим на нужную ручку.
            let target = (crate::car_entry::HANDLE + crate::car_entry::HINGE + e.cab()).truncate();
            let to = target.with_y(target.y * e.seat.side()) - e.position().truncate();
            let yaw = sim.cars[k].car.yaw + to.to_angle();
            sight.look.x = wrap(sight.look.x + wrap(yaw - sight.look.x) * (1. - (-10. * time.delta_secs()).exp()));
        } else if e.time > 0.5 {
            // вылез — стоит лицом к двери
            sight.look = Vec2::new(wrap(sim.cars[k].car.yaw + parking::LOOK.x * e.seat.side()), parking::LOOK.y);
            sight.shot = sight.look;
        }
        // Ось хода уже вычла тормоз из газа. Пока за рулём, передаём обе педали отдельно.
        let held = |b| prefs.active(b, &keys, &mouse, false);
        let gas = held(crate::settings::Bind::Up) || pads.iter().any(|p| p.pressed(GamepadButton::RightTrigger2));
        let brake = held(crate::settings::Bind::Down) || pads.iter().any(|p| p.pressed(GamepadButton::LeftTrigger2));
        it.alt_held = gas && brake;
        if gas || brake {
            it.mv.y = if gas { 1. } else { -1. };
            if it.digital && it.mv.x != 0. {
                it.mv = Vec2::new(it.mv.x.signum(), it.mv.y).normalize();
            }
        }
        // ручник едет вместо приседа: огонь — отдельная кнопка (`parking::ride`)
        it.duck = prefs.active(crate::settings::Bind::Action, &keys, &mouse, false) || pads.iter().any(|p| p.pressed(GamepadButton::South));
        if e.seated() {
            fire(it, &prefs, &keys, &mouse, &pads);
        }
        it.ads = armed && sight.zoom;
        if armed {
            // нож в окне ни к чему
            p.arms.assist(it, &prefs, p.own & 3, roll);
            // глаз в салоне, а ствол за окном: сводим их на том, что под перекрестьем
            let way = *sight.cam.forward();
            let look = Vec2::new(way.y.atan2(way.x), way.z.clamp(-1., 1.).asin());
            sight.shot = converge(sim.muzzle(p, sight.ads), sight.cam.translation, look, |from, dir| sim.ray(me, from, dir).0);
        }

        it.aim = pack(sight.shot);
        return;
    }
    sight.gaze = Vec2::ZERO;
    let arms = &sim.players[me].arms;
    if armed {
        arms.assist(it, &prefs, sim.players[me].own, roll);
    }
    let turn = space::turn_head(&prefs, &mut filter, if sight.held { motion.delta } else { Vec2::ZERO }, &keys, &pads, it, time.delta_secs())
        * sight.slow
        * prefs.zoom_speed(sight.ads, arms.gun() == Weapon::Rifle);
    fire(it, &prefs, &keys, &mouse, &pads);
    it.ads = sight.zoom;
    // целится — не бежит
    it.alt_held &= !sight.zoom;
    sight.look = Vec2::new(wrap(sight.look.x + turn.x), (sight.look.y + turn.y).clamp(troupe.floor(), 0.7));
    sight.drag = (sight.drag + turn).clamp_length_max(0.35);
    sight.shot = if sight.behind { converge(sight.eye, chase(sight.eye, sight.look, sight.back).translation, sight.look, |from, dir| sim.ray(me, from, dir).0) } else { sight.look };
    it.aim = pack(sight.shot);
}

fn fire(it: &mut Intent, prefs: &crate::settings::Settings, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>, pads: &Query<&Gamepad>) {
    for pad in pads {
        it.action |= pad.just_pressed(GamepadButton::RightTrigger2);
        it.action_held |= pad.pressed(GamepadButton::RightTrigger2);
    }
    it.action |= prefs.active(crate::settings::Bind::Fire, keys, mouse, true);
    it.action_held |= prefs.active(crate::settings::Bind::Fire, keys, mouse, false);
}

// ---------------------------------------------------------------- каждый кадр

/// Кто-то пришёл или ушёл — фигуры остаются за своими чушпанами.
fn seat(mut commands: Commands, sim: Res<LobbySim>, mut scene: ResMut<Scene>, mut troupe: ResMut<Troupe>, mut skins: Query<(Entity, &mut Skin)>) {
    let now: Vec<u8> = sim.players.iter().map(|p| p.slot).collect();
    if now == scene.slots {
        return;
    }
    let was = std::mem::replace(&mut scene.slots, now.clone());
    let mut old = std::mem::take(&mut troupe.gait);
    let place = |list: &[u8], slot: u8| list.iter().position(|s| *s == slot);
    troupe.gait = now.iter().map(|&s| place(&was, s).map(|i| std::mem::take(&mut old[i])).unwrap_or_default()).collect();
    scene.seen = vec![(9., Gait::Walk, true); now.len()];
    for (e, mut skin) in &mut skins {
        match was.get(skin.0).and_then(|&s| place(&now, s)) {
            Some(i) => skin.0 = i,
            None => commands.entity(e).despawn(),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn camera(
    time: Res<Time>,
    (sim, net): (Res<LobbySim>, Res<Net>),
    (view, wardrobe, fleet): (Res<Eyes>, Res<WardrobeUi>, Res<cars::Fleet>),
    mut halls: Query<(&Hall, &mut Visibility)>,
    mut sight: ResMut<Sight>,
    mut troupe: ResMut<Troupe>,
    bodies: Query<(&Avatar, &Transform), Without<Camera2d>>,
    mut cams: Query<(&mut Transform, &mut Projection), With<Camera2d>>,
) {
    let Ok((mut tf, mut lens)) = cams.single_mut() else { return };
    let Some(me) = sim.players.iter().position(|p| p.slot == net.slot) else { return };
    let Some(body) = bodies.iter().find(|b| b.0.0 == net.slot).map(|b| *b.1) else { return };
    let (f, dt) = (&sim.players[me], time.delta_secs());
    let ease = |rate: f32| 1. - (-rate * dt).exp();
    let how = if f.dead > 0. {
        Cam::Round
    } else if wardrobe.open {
        Cam::Dress
    } else if sight.behind {
        Cam::Back
    } else {
        Cam::Eyes
    };
    let entry = sim.ride(net.slot);
    if how != sight.how {
        // В салоне при смене вида не летим камерой сквозь крышу.
        (sight.move_t, sight.how, sight.from, sight.since) = (if entry.is_some() { 1. } else { 0. }, how, sight.cam, 0.);
    }
    sight.since += dt;
    let p = body.translation.truncate();
    let eye = head(&body, sight.look.x);
    sight.eye = if sight.eye.distance(eye) > 40. { eye } else { eye.truncate().extend(sight.eye.z + (eye.z - sight.eye.z) * ease(28.)) };
    let eye = sight.eye;
    let dir = look_dir(sight.look);
    sight.spot = plan::spot(eye, look_dir(sight.shot)).filter(|_| entry.is_none() && !f.lying() && !sim.go);
    // завал: в подкате и нырке, а выглядывая — в ту сторону
    let tip = match f.m.act {
        Gait::Slide => 0.04,
        Gait::Dive => -0.03,
        Gait::Belly => 0.02,
        Gait::Walk => (body.scale.y - 1.) * 5.,
    };
    sight.roll += (tip - sight.roll) * ease(8.);
    // стена за спиной придвигает камеру сразу, а отъезжает та плавно
    let (back, long) = away(sight.look);
    let wall = strike(&ALL, eye + Vec3::Z * 3., back, long).map_or(long, |h| h.0);
    let far = wall.min(sim.camera_hit(eye + Vec3::Z * 3., back, long, None).unwrap_or(long));
    let far = if far < long { (far - 1.5).max(4.) } else { long };
    sight.back = if sight.back == 0. { far } else { far.min(sight.back + (far - sight.back) * ease(6.)) };
    sight.stride.walk(if f.m.act == Gait::Walk && f.m.ground { f.go.length() } else { 0. }, dt);
    let goal = match how {
        Cam::Back => chase(eye, sight.look, sight.back),
        Cam::Eyes => {
            let sway = sight.stride.eyes(sim.run(me), sight.ads);
            let side = dir.cross(Vec3::Z).normalize_or(Vec3::X);
            let mut at = Transform::from_translation(eye + side * sway.x + Vec3::Z * sway.y).looking_to(dir, Vec3::Z);
            at.rotation *= Quat::from_rotation_z(-sight.roll);
            at
        }
        // напротив переодевающегося: он левее, справа — окно гардероба, позади — зеркало со спиной
        Cam::Dress => {
            let from = (p + Vec2::new(4., -27.)).clamp(CELLAR.min + 4., CELLAR.max - 4.);
            Transform::from_translation(from.extend(15.)).looking_at(p.extend(11.) + Vec3::X * 7.5, Vec3::Z)
        }
        // вокруг своего тела, куда бы оно ни упало
        Cam::Round => {
            let a = sight.look.x + sight.since * 0.35 + 0.5;
            let at = troupe.corpse(me).map_or(p.extend(11.), |c| c + Vec3::Z * 3.);
            let back = Vec3::new(-a.cos(), -a.sin(), 0.55).normalize();
            let far = strike(&ALL, at, back, 48.).map_or(48., |h| (h.0 - 2.5).max(6.));
            Transform::from_translation(at + back * far).looking_at(at, Vec3::Z)
        }
    };
    let goal = match entry {
        Some(entry) => cars::camera(&sim, &fleet, &mut sight, entry, goal, dt),
        None => {
            sight.chase = 0.;
            goal
        }
    };
    sight.move_t = (sight.move_t + dt * 2.8).min(1.);
    let (k, from) = (smooth(sight.move_t), sight.from);
    sight.cam = Transform::from_translation(from.translation.lerp(goal.translation, k)).with_rotation(from.rotation.slerp(goal.rotation, k));
    // для снимков: `CHUSHPANY_CAM=откуда x,y,z,куда x,y,z;…` — по секунде на вид
    let shots = staged("CHUSHPANY_CAM");
    if let Some(&[x, y, z, a, b, c]) = shots.get(sim.clock as usize % shots.len().max(1)).map(|v| &v[..]) {
        sight.cam = Transform::from_xyz(x, y, z).looking_at(Vec3::new(a, b, c), Vec3::Z);
    }
    *tf = sight.cam;
    for (hall, mut vis) in &mut halls {
        vis.set_if_neq(if cars::seen(&sight.cam, hall.0) { Visibility::Visible } else { Visibility::Hidden });
    }
    // Вблизи глаз прячем голову, чтобы она не перекрывала обзор.
    let near = matches!(how, Cam::Eyes | Cam::Back) && sight.cam.translation.distance(eye) < 9.;
    let hide = if entry.is_some() { how == Cam::Eyes } else { near };
    troupe.hide = hide.then_some(me);
    // вскидывает, когда ствол опущен после бега; в нырке и на пузе не до прицела
    let gun = f.arms.gun();
    let up = gun != Weapon::Knife && sight.zoom && matches!(how, Cam::Eyes | Cam::Back) && f.m.run <= 0. && matches!(f.m.act, Gait::Walk | Gait::Slide) && f.arms.idle();
    lift(&mut sight.ads, up, gun, dt);
    // угол меняется, пока садится: от двери до сиденья
    let wide = view.fov.lerp(view.car, entry.map_or(0., |(_, e)| smooth((e.time - 1.) / 1.5))).to_radians();
    let fov = match how {
        Cam::Eyes => narrow(wide, gun, sight.ads, troupe.gait.get(me).map_or(0., |g| g.kick)),
        Cam::Dress => 0.8,
        _ => narrow(wide, Weapon::Ak, sight.ads, 0.),
    };
    sight.slow = if how == Cam::Dress { 1. } else { (fov * 0.5).tan() / (wide * 0.5).tan() };
    space::set_fov(&mut lens, fov);
    if let Projection::Perspective(p) = &mut *lens {
        p.near = if entry.is_some() { 0.3 } else { 1. };
    }
}

/// Круги и тени под чушпанами; оружие на щите: на которое смотришь, то подаётся навстречу.
#[allow(clippy::type_complexity)]
fn stand(
    settings: Res<crate::settings::Settings>,
    time: Res<Time>,
    (sim, sight, troupe): (Res<LobbySim>, Res<Sight>, Res<Troupe>),
    mut bodies: Query<(&Avatar, &mut Transform), Without<Camera2d>>,
    mut under: Query<(&Under, &mut Transform, &mut Visibility), (Without<Avatar>, Without<Camera2d>)>,
    mut hung: Query<(&Hung, &mut Transform), (Without<Under>, Without<Avatar>, Without<Camera2d>)>,
) {
    let turn = space::face(&sight.cam, 0.12);
    let mut at = vec![None; sim.players.len()];
    for (a, mut tf) in &mut bodies {
        tf.rotation = turn;
        if let Some(i) = sim.players.iter().position(|p| p.slot == a.0) {
            at[i] = Some(tf.translation);
        }
    }
    for (Under(i, ring), mut tf, mut vis) in &mut under {
        let place = at
            .get(*i)
            .copied()
            .flatten()
            .filter(|_| troupe.hide != Some(*i))
            .filter(|_| sim.ride(sim.players[*i].slot).is_none_or(|(_, e)| e.time < 1.65))
            .and_then(|p| if *ring { Some(p) } else { troupe.shade(*i, p).filter(|_| settings.shadow(&sight.cam, p)) })
            .filter(|_| !*ring || sim.players[*i].dead <= 0.);
        vis.set_if_neq(if place.is_some() { Visibility::Visible } else { Visibility::Hidden });
        if let Some(p) = place {
            // в прыжке остаются на полу
            let floor = road(p.truncate(), p.z);
            let k = (1. - (p.z - floor) / 60.).max(0.3);
            *tf = Transform::from_translation(p.with_z(floor + 0.95 + *ring as u8 as f32 * 0.1)).with_scale(Vec3::splat(k));
        }
    }
    for (Hung(gun, home, size), mut tf) in &mut hung {
        let on = sight.spot == Some(Spot::Gun(*gun));
        let k = 1. - (-12. * time.delta_secs()).exp();
        let to = if on { Vec3::X * 3.5 } else { Vec3::ZERO };
        tf.translation = tf.translation.lerp(*home + to, k);
        tf.scale = tf.scale.lerp(Vec3::splat(if on { size * 1.16 } else { *size }), k);
    }
}

/// Лепные стволы на щит тира — когда загрузится их модель.
fn rack(mut commands: Commands, sim: Res<LobbySim>, (mut scene, mut cast, mut ld): (ResMut<Scene>, ResMut<Cast>, ResMut<ArtLoader>), mut meshes: ResMut<Assets<Mesh>>, mut clays: ResMut<Assets<Clay>>) {
    if !scene.rack.is_empty() {
        return;
    }
    let Some(guns) = cast.models.get("guns").cloned() else { return cast.want("guns", &mut ld) };
    let (_, pose) = clay::blank();
    for ink in [false, true] {
        scene.rack.push(clays.add(Clay { buffers: None, tint: LinearRgba::WHITE, light: sim.light(), pose: pose.clone(), ink, open: !ink, rally_driver: false }));
    }
    for (spot, at) in SPOTS {
        let Spot::Gun(gun) = spot else { continue };
        let (mesh, [lo, hi]) = clay::alone(gun, &guns);
        let (mesh, mid, size) = (meshes.add(mesh), (lo + hi) * 0.5, hi - lo);
        // висит боком к комнате, дулом к мишеням; нож растёт вверх — его кладём
        let turn = Quat::from_rotation_z(std::f32::consts::PI) * if size.z > size.y { Quat::from_rotation_x(-FRAC_PI_2) } else { Quat::IDENTITY };
        let k = (16.5 / size.max_element()).min(0.85);
        commands.spawn((Hung(gun, at, k), Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(k)), Visibility::Visible, sim.scope())).with_children(|c| {
            for skin in &scene.rack {
                c.spawn((Mesh2d(mesh.clone()), MeshMaterial2d(skin.clone()), clay::bounds(), Transform::from_translation(-mid)));
            }
        });
    }
}

/// Лапы у меня перед глазами, со стволом или пустые; отдача и трюки — у всех.
fn hold(opts: Res<crate::settings::Settings>, (sim, net, view, time): (Res<LobbySim>, Res<Net>, Res<Eyes>, Res<Time>), mut sight: ResMut<Sight>, mut troupe: ResMut<Troupe>, mut sfx: MessageWriter<Sfx>) {
    let dt = time.delta_secs();
    for (i, (p, g)) in sim.players.iter().zip(&mut troupe.gait).enumerate() {
        g.kick = if p.dead > 0. || !p.up || p.arms.gun() == Weapon::Knife { 0. } else { recoil(p.shot) };
        if g.look.is_none() || p.lying() || sim.weapon(i).is_none() {
            (g.flair, g.trick) = default();
            continue;
        }
        let busy = p.m.run > 0. || p.arms.ads > 0. || p.m.act != Gait::Walk;
        if let Some(sound) = fiddle(g, &p.arms, busy, dt).filter(|_| p.slot == net.slot) {
            sfx.write(sound);
        }
    }
    sight.drag *= (-11. * dt).exp();
    troupe.grip = None;
    let Some((i, p)) = troupe.hide.and_then(|i| Some((i, sim.players.get(i)?))) else { return };
    let weapon = sim.weapon(i);
    // «Оружие в кадре» выключили — лапы без ствола видно, со стволом нет
    let gone = weapon.is_some() && !opts.on(crate::settings::Opt::Model);
    if gone || sight.how != Cam::Eyes || sight.move_t < 0.8 || p.lying() || sim.ride(p.slot).is_some() || troupe.gait[i].look.is_none() || weapon == Some(Weapon::Rifle) && sight.ads >= crate::minigames::balkon::view::LENS {
        return;
    }
    let (run, t) = (sim.run(i), time.elapsed_secs());
    troupe.grip = Some(if weapon.is_none() {
        bare(&sight.cam, &view, t, &sight.stride)
    } else {
        // шаг качает оружие, рывок мышью его заносит
        let (step, swing) = sight.stride.hands(run);
        let hands = Hands { weapon, pull: troupe.gait[i].kick, run, swing, ads: sight.ads, trick: troupe.gait[i].trick, ..default() };
        aimed(&sight.cam, &view, 0.41, t, hands, step, sight.drag)
    });
}

/// Чем перенести чушпана в зеркало, и всё, что при нём: сигару, банку, знаки над головой.
/// `mid` — точка посередине тела, `side` — куда смотрит его бок. Слева направо он одинаковый:
/// меняем бока местами и отражаем — выходит поворот, и сетка не выворачивается наизнанку.
fn beyond((mid, side): (Vec3, Vec3)) -> Transform {
    let m = |v: Vec3| v * Vec3::new(1., -1., 1.);
    let turn = |v: Vec3| m(v - 2. * v.dot(side) * side);
    let rotation = Quat::from_mat3(&Mat3::from_cols(turn(Vec3::X), turn(Vec3::Y), turn(Vec3::Z)));
    Transform { translation: m(mid) + Vec3::Y * 2. * MIRROR.y - rotation * mid, rotation, scale: Vec3::ONE }
}
#[cfg(test)]
#[test]
fn the_twin_stands_and_lies_like_its_owner() {
    use std::f32::consts::FRAC_PI_2;
    let stands = Quat::from_euler(EulerRot::ZYX, 0.7, 0., 0.3);
    for (name, rotation) in [("стоит", stands), ("на боку", stands * Quat::from_rotation_y(FRAC_PI_2)), ("на спине", Quat::from_rotation_z(2.) * Quat::from_rotation_x(FRAC_PI_2))] {
        let body = Transform { translation: Vec3::new(-22., -9., 4.), rotation, scale: Vec3::ONE };
        let by = beyond((body.translation, body.rotation * Vec3::X));
        // всё, что посередине, — голова, морда, сигара во рту — отражается честно, а бока меняются местами
        for (at, twin) in [(Vec3::new(0., 5., 12.), Vec3::new(0., 5., 12.)), (Vec3::new(3., 4., 9.), Vec3::new(-3., 4., 9.))] {
            let (seen, real) = (by * body.transform_point(at), body.transform_point(twin));
            assert!(seen.distance(Vec3::new(real.x, 2. * MIRROR.y - real.y, real.z)) < 0.001, "{name}: {seen}");
        }
    }
}

/// Кто стоит перед зеркалом — в зеркале, и сам себя видишь, хоть и смотришь из глаз.
fn mirror(sim: Res<LobbySim>, (sight, mut troupe): (Res<Sight>, ResMut<Troupe>), mut clays: ResMut<Assets<Clay>>, mut twins: Query<(&Twin, &mut Mesh2d, &mut Transform, &mut Visibility, &MeshMaterial2d<Clay>)>) {
    for (Twin(i, ink), mut mesh, mut tf, mut vis, skin) in &mut twins {
        let g = troupe.gait.get(*i).filter(|g| g.look.is_some());
        let seen = g.zip(troupe.seen(*i)).filter(|(_, (_, base))| reflected(sight.cam.translation, base.translation));
        vis.set_if_neq(if seen.is_some() { Visibility::Visible } else { Visibility::Hidden });
        let Some((g, (pose, base))) = seen else { continue };
        mesh.set_if_neq(Mesh2d(g.meshes[g.far as usize].clone()));
        let by = beyond(g.half);
        *tf = by * *base;
        let own = g.skins.get(*ink).and_then(|s| clays.get(s)).map(|c| c.light);
        if let Some(mut c) = clays.get_mut(&skin.0) {
            if let Some(light) = own {
                Clay::relight(&mut c, &light);
            }
            Clay::animate(c, pose, sim.tint(*i), false);
        }
        troupe.gait[*i].twin = Some(by);
    }
}

/// Дымок, гильзы, пыль из-под лап, ноты из магнитофона.
#[allow(clippy::too_many_arguments)]
fn sparks(
    mut commands: Commands,
    art: Res<Art>,
    time: Res<Time>,
    (sim, troupe): (Res<LobbySim>, Res<Troupe>),
    (mut scene, mut air): (ResMut<Scene>, ResMut<Bits>),
    mut rng: ResMut<FxRng>,
    bodies: Query<(&Avatar, &Transform)>,
) {
    let mut spray = |at: Vec3, look: Sprite, bit: Bit| {
        commands.spawn((bit, look, Transform::from_translation(at), DespawnOnExit(AppState::Lobby)));
    };
    let soft = |color: Color| sprite(&art.soft_shadow, Vec2::ZERO, color);
    let (r, dt) = (&mut rng.0, time.delta_secs());
    for (i, p) in sim.players.iter().enumerate() {
        let Some(tf) = bodies.iter().find(|b| b.0.0 == p.slot).map(|b| b.1) else { continue };
        let was = std::mem::replace(&mut scene.seen[i], (p.shot, p.m.act, p.m.ground));
        if p.dead > 0. {
            continue;
        }
        let gun = p.arms.gun();
        if let (true, Some(nose), Some(dir)) = (p.shot < was.0 && gun != Weapon::Knife, troupe.nose(i), sim.aim(i)) {
            let k = troupe.grip.filter(|_| troupe.hide == Some(i)).map_or(1., |g| g.at.scale.x);
            puffs(nose, dir, gun, k, r, |at, bit| {
                let look = if bit.fall > 0. { shell() } else { soft(Color::srgb(0.78, 0.76, 0.74)) };
                spray(at, look, bit);
            });
        }
        let land = p.m.ground && !was.2;
        let start = p.m.act != was.1 && p.m.act != Gait::Walk;
        let n = if land || start { 9 } else { (matches!(p.m.act, Gait::Slide | Gait::Belly) && r.chance(dt * 45.)) as u8 };
        for _ in 0..n {
            let a = Vec2::from_angle(r.range(0., TAU)) * r.range(6., 24.) - if land { Vec2::ZERO } else { p.m.dir * 16. };
            let dust = Bit { vel: a.extend(r.range(2., 11.)), fall: 0., size: [3., r.range(8., 14.)], age: 0., life: r.range(0.35, 0.7), alpha: 0.2, spin: 0. };
            spray(tf.translation + (a * 0.12).extend(1.2), soft(Color::srgb(0.62, 0.56, 0.52)), dust);
        }
    }
    scene.note -= dt;
    if scene.note <= 0. {
        scene.note = 0.9;
        air.note(Vec3::new(33., -104., 17.), crate::minigames::yard::GOLD);
    }
    air.step(dt, |_| false);
}

/// Что движется — лепим заново; свет меняется, только когда его гасят и пока темно.
#[allow(clippy::too_many_arguments)]
fn paint(
    time: Res<Time>,
    (sim, net): (Res<LobbySim>, Res<Net>),
    (sight, air, fleet): (Res<Sight>, Res<Bits>, Res<cars::Fleet>),
    mut scene: ResMut<Scene>,
    troupe: Res<Troupe>,
    ball: Query<&Transform, With<BallAt>>,
    painted: Query<&Mesh2d, With<Painted>>,
    (mut meshes, mut sheets, mut clays): (ResMut<Assets<Mesh>>, ResMut<Assets<Sheet3d>>, ResMut<Assets<Clay>>),
) {
    scene.motion.step(&sim, ball.single().map_or(sim.ball, |t| t.translation), time.delta_secs());
    let dark = scene.motion.dark;
    // в темноте выстрел освещает всё вокруг
    let sparks = sim.players.iter().filter(|p| p.up && p.shot < 0.07).map(|p| p.pos.extend(80.));
    let light = [room::light(&sim, dark, sparks), cars::light(&sim, &fleet, sight.cam.translation)];
    let who: Vec<_> = troupe.gait.iter().zip(&sim.players).map(|(g, p)| (p.pos.x < PARK.max.x, g.skins[0].id())).collect();
    // раздаём, только когда он сменился: погас, едут фары или кто-то вышел на паркинг
    if scene.lit.as_ref().is_none_or(|l| l.0 != light || l.1 != who) {
        relight(light[0], &scene.sheets, &troupe, &mut sheets, &mut clays);
        let below = troupe.gait.iter().zip(&who).filter(|(_, w)| w.0).flat_map(|(g, _)| &g.skins);
        for (h, light) in scene.rack.iter().map(|h| (h, light[0])).chain(below.map(|h| (h, light[1]))) {
            if let Some(mut c) = clays.get_mut(h) {
                Clay::relight(&mut c, &light);
            }
        }
        cars::shine(&fleet, &scene, light[1], &mut sheets);
        scene.lit = Some((light, who));
    }
    let mut s = blank();
    let t = time.elapsed_secs();
    room::moving(&mut s, &sim, &scene.motion, sim.clock, t);
    cars::tracks(&mut s, &fleet);
    let from = s.len();
    if sim.player(net.slot).is_some_and(|p| !p.ready) {
        room::way_out(&mut s, t);
    }
    air.draw(&mut s, &sight.cam);
    s.blank(from, room::WHITE);
    show(s, &mut meshes, &painted);
}

fn hitboxes(mut wires: space::Wires, sim: Res<LobbySim>, net: Res<Net>) {
    let live = sim.players.iter().filter(|p| p.slot != net.slot && p.dead <= 0.).map(|p| sim.target(p, 0));
    wires.draw(super::plan::ALL.iter().copied(), live, sim.players.iter().position(|p| p.slot == net.slot), sim.scope());
}

/// Перекрестье, метка попадания, патроны и жизни.
#[allow(clippy::type_complexity)]
fn screen(
    (options, reticles): (Res<crate::settings::Settings>, Res<crate::settings::reticle::Reticles>),
    time: Res<Time>,
    (sim, net): (Res<LobbySim>, Res<Net>),
    (troupe, windows): (Res<Troupe>, Query<(), With<Modal>>),
    mut sight: ResMut<Sight>,
    mut hud: Query<(&Hud, &mut Node, Option<&mut ImageNode>, Option<&mut Ico>, Option<&mut UiTransform>)>,
    mut scope: Query<&mut Visibility, (With<Scope>, Without<Hud>)>,
    mut ammo: Query<(&mut Text, &mut TextColor), With<Hud>>,
) {
    let Some((i, p)) = sim.players.iter().enumerate().find(|p| p.1.slot == net.slot) else { return };
    let hit = p.hits > sight.hits;
    let guarded = p.guarded_hits > sight.guarded_hits;
    if hit || guarded {
        sight.mark = 0.22;
        sight.head = hit && p.heads > sight.heads;
        sight.guarded = guarded && !hit;
    } else {
        sight.mark -= time.delta_secs();
    }
    (sight.hits, sight.heads, sight.guarded_hits) = (p.hits, p.heads, p.guarded_hits);
    let armed = sim.armed(i);
    let (ride, gunner) = (sim.ride(p.slot).is_some(), sim.gunner(p.slot).is_some());
    let here = matches!(sight.how, Cam::Eyes | Cam::Back) && sight.move_t > 0.8 && !p.lying() && windows.is_empty();
    let playing = here && (!ride || gunner && armed);
    let rim = palette::RED.with_alpha(((p.sore - HEAL + SORE) / SORE * 0.55).max((HP - p.hp) as f32 * 0.1).max(0.));
    let aimer = Aimer {
        arms: armed.then_some(&p.arms),
        playing,
        eyes: sight.how == Cam::Eyes,
        ads: sight.ads,
        kick: troupe.gait.get(i).map_or(0., |g| g.kick),
        shaky: p.shaky(),
        // не бежит, но и не достаёт: ствол так же задран, и перекрестья нет
        run: p.m.run > 0. || !sim.reach(p),
        on_foe: armed && playing && p.arms.ready() && matches!(sim.ray(i, if gunner { sim.muzzle(p, sight.ads) } else { sight.eye },
            look_dir(unpack(pack(sight.shot)).unwrap_or(sight.shot) + p.arms.next_offset(p.shaky()))).1, super::Mark::Man(_)),
        guarded: sight.guarded,
        mark: sight.mark,
        head: sight.head,
        hp: p.hp,
        rim,
        // в машине видно, что можно достать, — ножа там нет
        own: if playing && !ride { p.own } else if here && gunner { p.own & 3 } else { 0 },
    };
    for (mut t, mut c) in &mut ammo {
        aimer.count(&mut t, &mut c);
    }
    for mut v in &mut scope {
        v.set_if_neq(if aimer.scoped() { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (h, mut node, mut img, icon, turn) in &mut hud {
        if matches!(h, Hud::Life(_)) {
            // цел — сердец не видно
            let on = if p.hp < HP { Display::Flex } else { Display::None };
            if node.display != on {
                node.display = on;
            }
        }
        let color = aimer.part(&options, &reticles, h, &mut node, img.as_mut(), icon, turn);
        if let (Some(color), Some(mut img)) = (color, img.filter(|i| Some(i.color) != color)) {
            img.color = color;
        }
    }
}

/// Камера, потом лапы, потом тело: у кого порядок не задан, тот на бегу отстаёт от глаз на кадр.
#[cfg(test)]
#[test]
fn frame_goes_in_order() {
    use bevy::ecs::schedule::{LogLevel, ScheduleBuildSettings};
    let mut app = App::new();
    app.init_schedule(EachFrame);
    plugin(&mut app);
    let mut frame = app.world_mut().resource_mut::<Schedules>().remove(EachFrame).unwrap();
    frame.set_build_settings(ScheduleBuildSettings { ambiguity_detection: LogLevel::Error, ..default() });
    frame.initialize(app.world_mut()).unwrap();
}

/// В машине с оружием: левая кнопка стреляет, правая целится, пробел — ручник, 1 и 2 — оружие; одно не нажимает другое.
#[cfg(test)]
#[test]
fn car_keys_shoot_aim_and_brake_apart() {
    use crate::car_entry::{DURATION, Entry};
    let run = |key: Option<KeyCode>, button: Option<MouseButton>, set: fn(&mut Sight)| {
        let mut sim = LobbySim::new(Night { bots: 0, ..default() }, 9);
        sim.join(&Joined { slot: 0, name: "я".into(), character: 0, hat: 0 });
        parking::valet(&mut sim, 0);
        sim.cars[0].driver = Some((0, Entry { time: DURATION, ..Entry::new(Vec2::new(-7., 28.), sim.cars[0].body()) }));
        (sim.players[0].own, sim.players[0].up) = (7, true);
        let (mut keys, mut mouse) = (ButtonInput::default(), ButtonInput::default());
        key.into_iter().for_each(|k| keys.press(k));
        button.into_iter().for_each(|b| mouse.press(b));
        let prefs = crate::settings::Settings::default();
        let mut sight = Sight { slow: 1., ..default() };
        set(&mut sight);
        let mut w = World::new();
        w.insert_resource(LocalInput { it: crate::flow::keyboard_intent(Game::Paintball, &prefs, &keys, &mouse), ..default() });
        w.insert_resource(sim);
        w.insert_resource(prefs);
        w.insert_resource(keys);
        w.insert_resource(mouse);
        w.insert_resource(sight);
        w.init_resource::<Net>();
        w.init_resource::<Troupe>();
        w.init_resource::<WardrobeUi>();
        w.insert_resource(Time::<Real>::default());
        w.init_resource::<Messages<bevy::input::mouse::MouseWheel>>();
        w.init_resource::<AccumulatedMouseMotion>();
        let id = w.register_system(take_aim);
        w.run_system(id).unwrap();
        (w.resource::<LocalInput>().it, w.resource::<Sight>().gaze.x)
    };
    let keys = |key, button| {
        let it = run(key, button, |_| ()).0;
        [it.action_held, it.ads, it.duck, it.main, it.side]
    };
    assert_eq!(keys(None, Some(MouseButton::Left)), [true, false, false, false, false]);
    assert_eq!(keys(None, Some(MouseButton::Right)), [false, true, false, false, false]);
    assert_eq!(keys(Some(KeyCode::Space), None), [false, false, true, false, false]);
    assert_eq!(keys(Some(KeyCode::Digit1), None), [false, false, false, true, false]);
    assert_eq!(keys(Some(KeyCode::Digit2), None), [false, false, false, false, true]);
    // смотрел за корму с чужой стороны и прицелился — взгляд доворачивает рядом, а не через весь круг
    let back = run(None, Some(MouseButton::Right), |s| (s.behind, s.gaze.x, s.ads) = (true, -2.8, 0.5)).1;
    assert!(wrap(back + 2.8).abs() < 0.3, "{back}");
    // из глаз — к ближнему краю своего окна
    let own = run(None, Some(MouseButton::Right), |s| (s.gaze.x, s.ads) = (-2., 1.)).1;
    assert!((own + 0.68).abs() < 0.01, "{own}");
}
