//! Картинка «Табуреток»: дискотека у гаражей. Играет магнитола — мигает гирлянда и по ковру ползают цветные пятна;
//! стихла — всё гаснет, с неба летят табуретки.
use std::f32::consts::{FRAC_PI_2, PI};

use super::*;
use crate::{
    clay::doll::Blow,
    art::{Art, Sheet},
    minigames::{
        balkon::{
            Prop,
            view::{Leaves, Stage, Troupe, around, cover, eyes, flip, hedge, lay, leaf, part, sprite, stamp},
        },
        yard::{self, CREAM, GOLD, Painted, Scene, Sight, Yard, canvas, decal, fence, here, hoop, lawn, quarter, show},
    },
    palette,
    space::{Lay, Light, Shape, Sheet3d, mark},
};

const YARD: [Vec2; 2] = [Vec2::new(-182., -134.), Vec2::new(182., 122.)];
const LAMPS: [Vec2; 4] = [Vec2::new(-134., 58.), Vec2::new(134., 58.), Vec2::new(-134., -74.), Vec2::new(134., -74.)];
/// Магнитола на ящике перед открытым гаражом.
const BOOMBOX: Vec3 = Vec3::new(0., 66., 11.);
/// Высота табуретки.
const SEAT: f32 = 9.6;
/// Ударов музыки в секунду: под них прыгают, мигает гирлянда и вздрагивает магнитола.
const BEAT: f32 = 2.2;
/// Точек у колокола столько же, сколько секунд до звонка: гаснут под «тук».
const BELL_DOTS: usize = GRAB_T as usize;
/// Сколько колокол звенит.
const RING_T: f32 = 0.8;
/// Место занято насовсем.
const LOCKED: Vec3 = Vec3::new(0.16, 0.75, 0.22);
const COLORS: [Vec3; 5] = [Vec3::new(1., 0.13, 0.07), Vec3::new(1., 0.62, 0.06), Vec3::new(0.16, 0.75, 0.22), Vec3::new(0.10, 0.42, 1.), Vec3::new(0.95, 0.17, 0.62)];

impl St {
    fn music(&self) -> bool {
        self.phase == Phase::Music && !self.end.over()
    }
    /// 1 — в самом начале удара, к следующему гаснет.
    fn beat(&self) -> f32 {
        1. - (self.t * BEAT).fract()
    }
    /// Насколько табуретки ещё в небе: 1 — там, 0 — на земле.
    fn sky(&self) -> f32 {
        if self.phase == Phase::Music { ((MUSIC_T - self.t) / FALL_T).clamp(0., 1.) } else { 0. }
    }
}

impl Stage for St {
    const GAME: Game = G;
    fn light(&self) -> Light {
        Light::new(LAMPS.map(|l| l.extend(74.)).into_iter().chain([Vec3::new(0., 84., 66.), Vec3::new(0., -6., 84.)]), Vec2::new(420., 1300.))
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
    /// На табуретке сидят на корточках, пока не прозвенит.
    fn low(&self, i: usize) -> bool {
        self.seat[i].is_some() && self.phase == Phase::Grab
    }
    /// Под музыку подпрыгивают, каждый чуть по-своему.
    fn lift(&self, i: usize) -> Vec3 {
        if self.seat[i].is_some() {
            Vec3::Z * SEAT
        } else if self.music() && !self.out(i) {
            Vec3::Z * 1.7 * ((self.t * BEAT + (i % 3) as f32 * 0.08) * PI).sin().abs()
        } else {
            Vec3::ZERO
        }
    }
    /// Не хватило табуретки — ноги подкосились.
    fn fallen(&self, i: usize) -> Option<Blow> {
        self.out(i).then(Blow::default)
    }
    fn boxes(&self) -> impl Iterator<Item = [Vec3; 2]> {
        self.stools.iter().filter(|_| self.sky() == 0.).map(|p| [(*p - SEAT * 0.4).extend(0.), (*p + SEAT * 0.4).extend(SEAT)])
    }
    fn tint(&self, _i: usize) -> LinearRgba {
        LinearRgba::WHITE
    }
}

impl Scene for St {
    /// Табуретка упадёт где угодно, поэтому двор виден весь.
    fn shot(&self, p: Vec2) -> (Vec3, Vec3) {
        let to = Vec3::new(p.x * 0.3, p.y * 0.2 + 15., 4.);
        (to + Vec3::new(0., -0.84, 0.54) * 154., to)
    }
    fn over(&self) -> bool {
        self.end.over()
    }
    fn best(&self) -> Option<usize> {
        self.alive().first().copied()
    }
    fn out(&self, i: usize) -> bool {
        self.out_at[i].is_some()
    }
}

/// Тень табуретки (`true` — и круг-мишень) и цветное пятно на асфальте.
#[derive(Component, Clone)]
enum Spot {
    Stool(usize, bool),
    Disco(usize),
}
/// Плашка со звонком и сам колокол на ней (`true`), рядом точки: гаснут по одной.
#[derive(Component, Clone)]
struct Bell(bool);
#[derive(Component, Clone)]
struct BellDot(usize);
/// Магнитола вздрагивает: её лепим заново каждый кадр.
#[derive(Component, Clone)]
struct Boombox;

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Spot>();
    r.comp::<Bell>();
    r.comp::<BellDot>();
    r.comp::<Boombox>();
}

pub(super) fn plugin(app: &mut App) {
    yard::plugin::<St, _>(app, paint);
    app.add_systems(EachFrame, (spots, bell).run_if(on_screen(G))).add_systems(OnExit(G), |hush: Option<ResMut<Hush>>| {
        if let Some(mut h) = hush {
            h.0 = false;
        }
    });
}

/// Что стоит во дворе и бросает тень.
const THINGS: [(Prop, Vec2); 8] = [
    (Prop::Garage, Vec2::new(-60., 88.)),
    (Prop::Garage, Vec2::new(60., 88.)),
    (Prop::Garage, Vec2::new(-128., 88.)),
    (Prop::Garage, Vec2::new(128., 88.)),
    (Prop::Car, Vec2::new(-150., 26.)),
    (Prop::Bins, Vec2::new(150., 30.)),
    (Prop::Crates, Vec2::new(152., -26.)),
    (Prop::Tires, Vec2::new(-148., -46.)),
];

fn scenery() -> Shape {
    let mut yard = Shape::new(leaf::LEAF);
    let s = &mut yard;
    let [a, b] = YARD;
    for (p, at) in THINGS {
        cover(s, p, at);
    }
    // открытый гараж, внутри светло; перед ним ящик под магнитолу
    let (w, d) = (50., 34.);
    s.solid(Vec3::new(0., 88., 0.), Vec3::new(w, d, 27.), 0., [leaf::INSIDE, leaf::TIN, leaf::TIN, leaf::TIN], Some(leaf::TIN_ROOF), 1.06);
    s.solid(Vec3::new(BOOMBOX.x, BOOMBOX.y, 0.), Vec3::new(26., 11., BOOMBOX.z), 0., around(leaf::CRATE_X, leaf::CRATE_Z), Some(leaf::CRATE_Z), 1.);
    for at in LAMPS {
        s.board(at.extend(0.), Vec3::new(24., 1.4, 58.), 0., if at.x < 0. { leaf::LAMP } else { flip(leaf::LAMP) }, 1.1);
    }
    s.board(Vec3::new(-150., -14., 0.), Vec3::new(40., 5., 23.), FRAC_PI_2, leaf::BENCH, 1.1);
    s.board(Vec3::new(154., -84., 0.), Vec3::new(40., 5., 23.), -FRAC_PI_2, leaf::BENCH, 1.1);
    s.board(Vec3::new(-150., -96., 0.), Vec3::new(44., 2.4, 30.), 0.5, leaf::MUSHROOM, 1.1);
    for x in [-70., 0., 70.] {
        hedge(s, Vec3::new(x, a.y + 9., 0.), Vec3::new(56., 6., 17.), 0.);
    }
    for (p, q) in [(Vec2::new(a.x, b.y), b), (b, Vec2::new(b.x, a.y)), (Vec2::new(b.x, a.y), a), (a, Vec2::new(a.x, b.y))] {
        fence(s, p, q);
    }
    quarter(s, a, b);
    lawn(s, a, b, 0.);
    // ковры вынесли прямо на асфальт
    for (at, size, turn, cut) in [
        (Vec2::new(-52., 6.), Vec2::new(68., 44.), 0.12, leaf::RUG),
        (Vec2::new(48., -14.), Vec2::new(68., 44.), -0.16, leaf::RUG),
        (Vec2::new(-4., -42.), Vec2::splat(11.), 0.3, leaf::HATCH),
        (Vec2::new(-92., -30.), Vec2::new(18., 48.), 0.4, leaf::HOPSCOTCH),
        (Vec2::new(96., 34.), Vec2::new(34., 26.), 0.2, leaf::CHALK),
        (Vec2::new(4., 38.), Vec2::new(46., 30.), -0.1, leaf::PATCH),
        (Vec2::new(-20., -92.), Vec2::new(46., 30.), 0.3, leaf::PATCH),
    ] {
        decal(s, at, size, turn, 0.14, cut);
    }
    yard
}

fn boombox(jump: f32) -> Shape {
    let mut s = Shape::new(leaf::LEAF);
    let size = Vec3::new(33., 8.5, 17.7) * Vec3::new(1. + jump * 0.05, 1., 1. - jump * 0.07);
    s.solid(BOOMBOX + Vec3::Z * jump * 0.9, size, 0., around(leaf::BOOMBOX, leaf::BOOMBOX_SIDE), Some(part(leaf::BOOMBOX_SIDE, (0.2, 0.8), (0.3, 0.7))), 1.12);
    s
}

/// Провода гирлянды: от столба к столбу над гаражами и по бокам двора.
const WIRES: [(Vec3, Vec3); 5] = [
    (Vec3::new(-134., 58., 50.), Vec3::new(-46., 72., 47.), ),
    (Vec3::new(-46., 72., 47.), Vec3::new(46., 72., 47.)),
    (Vec3::new(46., 72., 47.), Vec3::new(134., 58., 50.)),
    (Vec3::new(-134., 58., 50.), Vec3::new(-134., -74., 50.)),
    (Vec3::new(134., 58., 50.), Vec3::new(134., -74., 50.)),
];
/// Точка провода: провисает.
fn sag((a, b): (Vec3, Vec3), k: f32) -> Vec3 {
    a.lerp(b, k) - Vec3::Z * 44. * k * (1. - k)
}

fn wires() -> Shape {
    let mut s = canvas();
    for w in WIRES {
        for i in 0..12 {
            s.rod(sag(w, i as f32 / 12.), sag(w, (i + 1) as f32 / 12.), (0.28, 0.28), 5, yard::INK, mark::SOLID, 0.);
        }
    }
    for x in [-46., 46.] {
        s.rod(Vec3::new(x, 72., 0.), Vec3::new(x, 72., 48.), (1., 0.8), 8, Vec3::new(0.30, 0.17, 0.08), mark::SOLID, 0.35);
    }
    s
}

/// Табуретка: крашеное сиденье, ножки врастопырку. `squash` — сплющило об асфальт.
fn stool(s: &mut Shape, at: Vec3, turn: Quat, squash: f32, color: Vec3) {
    let base = Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::new(1. + squash * 0.25, 1. + squash * 0.25, 1. - squash * 0.4));
    let wood = Vec3::new(0.62, 0.34, 0.13);
    let p = |x: f32, y: f32, z: f32| base.transform_point(Vec3::new(x, y, z));
    for (x, y) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
        s.rod(p(x * 4.5, y * 4.5, 0.), p(x * 3.5, y * 3.5, SEAT - 1.2), (0.62, 0.8), 6, wood, mark::SOLID, 0.32);
        // царга по кругу
        s.rod(p(x * 4.1, y * 4.1, 3.4), p(-y * 4.1, x * 4.1, 3.4), (0.42, 0.42), 5, wood * 0.8, mark::SOLID, 0.25);
    }
    s.bar(&(base * Transform::from_xyz(0., 0., SEAT - 0.8)), Vec3::new(10.6, 10.6, 1.5), color, mark::GLOSS, 0.32);
    // вырез-ручка посередине
    s.bar(&(base * Transform::from_xyz(0., 0., SEAT - 0.02)), Vec3::new(3.2, 1., 0.1), yard::INK, mark::SOLID, 0.);
}

pub(super) fn setup(mut y: Yard, st: Res<St>, art: Res<Art>) {
    let leaves = y.enter();
    let light = st.light();
    y.build(G, scenery(), &leaves.0, light, Lay::Whole);
    let [a, b] = YARD;
    let mut ground = Shape::new(Vec2::ONE);
    lay(&mut ground, (a.x, b.x), (a.y, b.y), 0., [0., 0., 1., 1.], Vec2::new(280., 210.), 1.);
    ground.sky();
    y.build(G, ground, &leaves.1, light, Lay::Solid);
    let glows = LAMPS.map(|l| (l, 0.42)).into_iter().chain([(Vec2::new(0., 62.), 0.5)]).collect::<Vec<_>>();
    y.shade(G, YARD, THINGS.map(|(p, at)| (at, p.size())).into_iter().chain([(Vec2::new(0., 88.), Vec3::new(50., 34., 27.)), (BOOMBOX.truncate(), Vec3::new(30., 11., 26.))]), &glows);
    y.paint(G, wires(), light);

    let scope = DespawnOnExit(G);
    let mesh = y.meshes.add(boombox(0.).mesh());
    let Leaves(sheet, _) = leaves;
    let sheet = y.sheets.add(Sheet3d { light, ..Sheet3d::new(sheet) });
    y.commands.spawn((Boombox, Mesh2d(mesh), MeshMaterial2d(sheet), bevy::camera::visibility::NoFrustumCulling, scope.clone()));
    let n = y.roster.len();
    let hidden = || (Transform::default(), Visibility::Hidden, scope.clone());
    // пятно ступенями, как свет фонаря, край волной
    let disco = stamp(&mut y.images, 160, 160, 255, |p| {
        let r = p.length() * (1. + 0.04 * (p.to_angle() * 5.).sin() + 0.025 * (p.to_angle() * 9.).cos());
        [0.52, 0.74, 0.94].into_iter().map(|edge| ((edge - r) * 60.).clamp(0., 1.) / 3.).sum()
    });
    for (k, c) in COLORS.into_iter().enumerate() {
        y.commands.spawn((Spot::Disco(k), sprite(&disco, Vec2::splat(74.), LinearRgba::new(c.x, c.y, c.z, 0.5).into()), hidden()));
    }
    for k in 0..n.saturating_sub(1) {
        y.commands.spawn((Spot::Stool(k, false), sprite(&art.soft_shadow, Vec2::splat(21.), Color::BLACK.with_alpha(0.75)), hidden()));
        y.commands.spawn((Spot::Stool(k, true), sprite(&art.ring_hd, Vec2::splat(20.), palette::LAMP), hidden()));
    }
    for i in 0..n {
        let body = Body { face: -Vec2::Y, ..Body::new(i) };
        y.critter(G, i, camp(i, n), body, None);
    }
    y.faces(G);

    // колокол под мордами: сколько осталось до звонка
    let row = Node { position_type: PositionType::Absolute, width: Val::Percent(100.), top: Val::Px(146.), justify_content: JustifyContent::Center, ..default() };
    y.commands.spawn((row, ZIndex(-1), scope)).with_children(|c| {
        let plate = Node { height: Val::Px(70.), padding: UiRect::axes(Val::Px(16.), Val::Px(4.)), column_gap: Val::Px(9.), align_items: AlignItems::Center, border: UiRect::all(Val::Px(4.)), border_radius: BorderRadius::all(Val::Px(18.)), ..default() };
        c.spawn((Bell(false), plate, BackgroundColor(palette::INK), BorderColor::all(palette::CREAM), UiTransform::default(), Visibility::Hidden)).with_children(|c| {
            c.spawn((Bell(true), art.prop_node(Sheet::Signals, 10), Node { width: Val::Px(62.), height: Val::Px(62.), ..default() }, UiTransform::default()));
            for k in 0..BELL_DOTS {
                let dot = Node { width: Val::Px(24.), height: Val::Px(24.), border: UiRect::all(Val::Px(3.)), border_radius: BorderRadius::MAX, ..default() };
                c.spawn((BellDot(k), dot, BackgroundColor(palette::LAMP), BorderColor::all(palette::CREAM)));
            }
        });
    });
}

/// Колокол, пока можно садиться и сгонять: точка в секунду гаснет, под конец он дрожит. Прозвенел — раскачался, точки зелёные.
fn bell(time: Res<Time>, st: Res<St>, mut bell: Query<(&Bell, &mut UiTransform, &mut Visibility)>, mut dots: Query<(&BellDot, &mut BackgroundColor)>) {
    let rings = st.phase == Phase::Rest && st.t < RING_T;
    let on = (st.phase == Phase::Grab || rings) && !st.end.over();
    let (t, left) = (time.elapsed_secs(), (st.len - st.t).max(0.));
    let loud = if rings { 1. - st.t / RING_T } else { 0. };
    for (Bell(icon), mut tf, mut vis) in &mut bell {
        vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        if *icon {
            tf.rotation = Rot2::radians(if rings { (t * 44.).sin() * 0.6 * loud } else if left < 1. { (t * 30.).sin() * 0.2 } else { 0. });
        } else {
            tf.scale = Vec2::splat(1. + 0.35 * loud);
        }
    }
    for (d, mut color) in &mut dots {
        color.0 = if rings { Color::linear_rgb(LOCKED.x, LOCKED.y, LOCKED.z) } else if (d.0 as f32) < left { palette::LAMP } else { palette::INK };
    }
}

/// Прозвенело: кто сел на эту табуретку, тот остаётся.
pub(super) fn locked(bits: &mut Bits, at: Vec2) {
    bits.paper(at.extend(SEAT + 8.), 12, &[LOCKED, CREAM, GOLD]);
}

/// Вокруг табуретки — сколько до звонка: дуга тает, в последнюю секунду красная; у свободной дышит — зовёт сесть.
/// Прозвенело — вокруг севшего защёлкивается зелёное кольцо.
fn dial(s: &mut Shape, st: &St, k: usize) {
    let (at, taken) = (st.stools[k], st.taken[k].is_some());
    match st.phase {
        Phase::Grab => {
            let left = (st.len - st.t).max(0.);
            // вздрагивает под каждый «тук»
            let knock = (-9. * (1. - left.fract())).exp();
            let r = 13. + if taken { 0. } else { 0.9 * (st.t * 9.).sin() };
            hoop(s, at, r, 2.4 + 1.6 * knock, left / GRAB_T, if left <= 1. { COLORS[0] } else { GOLD });
        }
        Phase::Rest if taken => {
            let k = (st.t / 0.14).min(1.);
            hoop(s, at, 24. - 11.5 * k, 2. + 1.6 * k, 1., LOCKED);
        }
        _ => {}
    }
}

/// Тени табуреток растут, круги-мишени сходятся. Под музыку по двору ползают цветные пятна.
fn spots(time: Res<Time>, st: Res<St>, mut q: Query<(&Spot, &mut Transform, &mut Sprite, &mut Visibility)>) {
    let t = time.elapsed_secs();
    let grown = st.shadow().unwrap_or(0.);
    for (spot, mut tf, mut s, mut vis) in &mut q {
        let show = match *spot {
            Spot::Disco(k) => {
                let a = t * (0.5 + k as f32 * 0.11) + k as f32 * 1.3;
                tf.translation = Vec3::new(a.sin() * 92., (a * 1.37 + k as f32).cos() * 40., 0.3);
                s.color.set_alpha(0.28 + 0.34 * st.beat());
                st.music()
            }
            Spot::Stool(k, ring) => match st.stools.get(k) {
                Some(p) if !ring => {
                    (tf.translation, tf.scale) = (p.extend(0.36), Vec3::splat(0.3 + 0.7 * grown));
                    true
                }
                Some(p) => {
                    (tf.translation, tf.scale) = (p.extend(0.44), Vec3::splat(1. + 1.6 * (1. - grown)));
                    s.color.set_alpha(grown);
                    // дальше — `dial`
                    st.phase == Phase::Music
                }
                _ => false,
            },
        };
        vis.set_if_neq(if show { Visibility::Visible } else { Visibility::Hidden });
    }
}

#[allow(clippy::too_many_arguments)]
fn paint(
    time: Res<Time>,
    roster: Res<Roster>,
    (st, sight, troupe, hush): (Res<St>, Res<Sight>, Res<Troupe>, Option<ResMut<Hush>>),
    mut bits: ResMut<Bits>,
    mut note: Local<f32>,
    mut meshes: ResMut<Assets<Mesh>>,
    critters: Query<(&Critter, &Transform), Without<Camera2d>>,
    cams: Single<&Transform, With<Camera2d>>,
    canvases: Query<&Mesh2d, With<Painted>>,
    boxes: Single<&Mesh2d, With<Boombox>>,
) {
    let (cam, dt) = (*cams, time.delta_secs());
    bits.step(dt, |_| false);
    // магнитола молчит, пока табуретки на земле
    if let Some(mut h) = hush {
        h.0 = st.phase != Phase::Music && !st.end.over();
    }
    let on = st.music();
    let beat = if on { st.beat() } else { 0. };
    let _ = meshes.insert(boxes.id(), boombox(beat * beat).mesh());
    *note += dt;
    if on && *note > 0.26 {
        *note = 0.;
        let k = (st.t * 7.) as usize;
        bits.note(BOOMBOX + Vec3::new([-11., 11., 0.][k % 3], -6., 14.), [CREAM, GOLD, COLORS[4] * 1.1][k % 3]);
    }

    let mut s = canvas();
    for (w, wire) in WIRES.into_iter().enumerate() {
        for i in 0..9 {
            let (k, at) = (i + w * 9, sag(wire, (i as f32 + 0.5) / 9.));
            // бегут через одну по удару; музыка стихла — едва тлеют
            let lit = on && (k + (st.t * BEAT) as usize) % 2 == 0;
            let c = COLORS[k % COLORS.len()] * if lit { 1.25 } else if on { 0.35 } else { 0.14 };
            s.orb(at - Vec3::Z * 1.9, Vec3::new(1.5, 1.5, 1.9) * if lit { 1.25 } else { 1. }, 6, c, mark::HELD, 0.32);
        }
    }
    let k = st.sky();
    if st.phase != Phase::Music || k < 1. {
        // упала — сплющилась и распрямилась
        let squash = if st.phase == Phase::Grab { (-9. * st.t).exp() * (st.t * 26.).cos() } else { 0. };
        for (i, p) in st.stools.iter().enumerate() {
            let yaw = i as f32 * 2.4;
            let turn = Quat::from_rotation_z(yaw) * Quat::from_euler(EulerRot::XYZ, k * 1.1 * yaw.sin(), k * 1.3 * yaw.cos(), k * 2.);
            dial(&mut s, &st, i);
            stool(&mut s, p.extend(k * (0.4 + 0.6 * k) * 130.), turn, squash, [COLORS[0] * 0.75, COLORS[3] * 0.7, CREAM, COLORS[2] * 0.7, COLORS[1] * 0.8][i % 5]);
        }
    }
    let me = eyes(&roster);
    for (_, tf) in critters.iter().filter(|c| c.0.player == me) {
        here(&mut s, &*st, &sight, &troupe, me, tf.translation, time.elapsed_secs());
    }
    bits.draw(&mut s, cam);
    show(s, &mut meshes, &canvases);
}
