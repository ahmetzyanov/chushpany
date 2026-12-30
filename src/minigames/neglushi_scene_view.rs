//! Что едет, лежит, светит и летит в «Не глуши»: фургон по частям, вещи, шлагбаумы, свет дороги, пыль, грязь и искры.
use bevy::{camera::visibility::NoFrustumCulling, image::Image};

use super::land::{self, SLAB, dice};
use super::*;
use crate::{
    clay,
    mirrors::{self, Mirrors},
    minigames::{
        balkon::view::{sprite, stamp},
        yard::relight,
    },
    zhiguli_car::{
        self as car, Body as Model,
        props::{self, BARE_RIM, FLAT, THICK},
        van::{self as hull, DOORS, FLAP, GLOVE_LID, HOOD, KEY, KEY_ON, NECK, RADIATOR},
    },
    zhiguli_tune as tune,
};

/// Шаг, с которым сдвигается начало отсчёта картинки: вдали от нуля f32 дрожит.
const ORIGIN: f32 = 16384.;
/// Сколько земли держим позади и впереди, м.
const BEHIND: f32 = 190.;
const AHEAD: f32 = 370.;
/// Частиц разом.
const SPECKS: usize = 170;
/// Метры машины → единицы её сетки.
const U: f32 = car::U;

/// Фургон, каким он виден в этом кадре.
#[derive(Clone, Default)]
pub(super) struct Seen {
    /// Кузов: место и поворот вместе с креном, без растяжки. Точка `p` в метрах машины — `tf * (p * METRE)`.
    pub tf: Transform,
    /// То же без крена и тряски: на нём стоят колёса.
    pub base: Transform,
    pub yaw: f32,
    pub helm: f32,
    pub roll: [f32; 4],
    pub doors: [f32; 4],
    pub hood: f32,
    pub speed: f32,
    /// Ход вдоль носа, м/с.
    pub along: f32,
    pub acc: Vec2,
    /// Насколько кузов приподняли рессоры, м, и дорога под каждым колесом.
    heave: f32,
    rise: [f32; 4],
    /// Толчок от удара двери или мотора: сдвиг кузова, м, и его скорость; дрожь от мотора и дороги, 0..1.
    pub hop: Vec2,
    pub buzz: f32,
    key: f32,
    glove: f32,
    needles: [f32; 3],
    lean: Vec2,
    flap: f32,
    pub lever: crate::car_entry::Lever,
}

/// Сколько оборотов затянуто: с этого затянутой гайку считают и правила (`Hold::Nuts`).
fn turns(tight: f32) -> usize {
    ((tight.clamp(0., 1.) * (props::NUTS * props::TURNS) as f32 + 0.3).ceil() as usize).min(props::NUTS * props::TURNS) * (tight > 0.) as usize
}

/// Гайки колеса `w` смотрят наружу.
fn outward(w: usize) -> Quat {
    Quat::from_rotation_z(if Van::hub(w).y < 0. { PI } else { 0. })
}

impl Seen {
    pub fn at(&self, p: Vec3) -> Vec3 {
        self.tf.transform_point(p * METRE)
    }
    /// Баллонный ключ на колесе `w`: крест стоит торчком к гайке и крутится вместе с ней.
    pub fn wrench(&self, v: &Van, w: usize) -> Transform {
        let (hub, tight) = (Van::hub(w), v.wheels[w].nuts);
        // на той гайке, которую крутят сейчас
        let nut = Quat::from_rotation_y(self.roll[w]) * outward(w) * props::nut_at(((tight * props::NUTS as f32 - 0.01).max(0.) as usize).min(props::NUTS - 1));
        let at = Vec3::new(hub.x, hub.y + 0.27 * hub.y.signum(), super::van::RIM) + nut;
        let turn = Quat::from_rotation_y(tight * 26. * hub.y.signum()) * Quat::from_rotation_z(FRAC_PI_2);
        self.tf * Transform::from_translation(at * METRE).with_rotation(turn).with_scale(Vec3::splat(METRE / U))
    }
}

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res_const::<Scene>();
}

/// Деталь фургона, у каждой своя сущность.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Part {
    Panel(super::cabin_view::Detail),
    Body,
    Glass,
    Cabin,
    Helm,
    Brake,
    Door(u8),
    Pane(u8),
    Hood,
    Glove,
    Key,
    Needle(u8),
    Flap,
    Tyre(u8),
    Disc(u8),
    /// Шпильки и гайки: сколько затянуто, видно.
    Nuts(u8),
    Jack,
    /// Баллонный ключ на колесе, пока его крутят.
    Wrench(u8),
    /// Дырки от пуль и содранная краска.
    Scars,
    Leads,
    Shadow,
    /// Грязь на лобовом, пятна на фарах, огни.
    Dirt,
    Splat(u8),
    Lamp(u8),
    Tail(u8),
    Bulb,
    /// Лампа на приборке.
    Warn(u8),
    Arm(u8),
    Spikes(u8),
    /// Игровой автомат: рычаг и барабан.
    Lever(u8),
    Reel(u8, u8),
    Sky,
}

#[derive(Clone, Default)]
struct Kit {
    whole: Handle<Mesh>,
    flat: Handle<Mesh>,
    rim: Handle<Mesh>,
    /// По числу затянутых оборотов.
    nuts: Vec<Handle<Mesh>>,
    can: Handle<Mesh>,
    water: Handle<Mesh>,
    jack: Handle<Mesh>,
    ammo: Handle<Mesh>,
    medkit: Handle<Mesh>,
    book: Handle<Mesh>,
    cases: [Handle<Mesh>; 3],
    stock: Vec<(Ware, Handle<Mesh>)>,
    mirror: Handle<Mesh>,
    /// Стопки монет: от одной до восьми. И картинки барабанов, по порядку `slots::SEVEN`…
    coins: Vec<Handle<Mesh>>,
    faces: Vec<Handle<Image>>,
    /// Раскрытая: сетка меняется, пока листают, и на какой странице она сейчас собрана.
    open: Handle<Mesh>,
    leafed: (f32, f32),
    doors: [Handle<Mesh>; 4],
    panes: [Handle<Mesh>; 4],
    /// Как лежит оторванная дверь.
    lying: [Transform; 4],
    guns: Vec<(Weapon, Handle<Mesh>, Vec3)>,
    skins: Vec<Handle<Clay>>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Mote {
    /// Клуб пыли или пара: растёт и тает.
    Puff,
    /// Капля или комок: летит дугой.
    Drop,
    /// Искра и след пули: светится и вытянута по ходу.
    Spark,
    /// Щепка, лист, осколок.
    Chip,
}

#[derive(Clone, Copy)]
struct Speck {
    kind: Mote,
    /// Метры мира, м/с.
    at: Vec3,
    vel: Vec3,
    age: f32,
    life: f32,
    /// Поперечник в начале и в конце, м.
    size: Vec2,
    color: Vec3,
    alpha: f32,
    spin: f32,
}

#[derive(Resource, Clone, Default)]
pub(super) struct Scene {
    pub origin: Vec2,
    road: Arc<Road>,
    slabs: Vec<(i32, Vec2, [Entity; 5])>,
    wrecks: Vec<(Entity, Vec2, f32)>,
    yard: (Handle<Depth3d>, Handle<Sheet3d>, Handle<Sheet3d>),
    ground: Handle<Sheet3d>,
    way: Handle<Sheet3d>,
    paint: Handle<Sheet3d>,
    /// Вещи и ржавые машины — тем же листом, но без краски фургона.
    pub(super) bare: Handle<Sheet3d>,
    pages: Handle<Sheet3d>,
    rust: Handle<Sheet3d>,
    parts: Vec<(Part, Entity)>,
    /// Ключ модели и все её части. После отката тот же номер может принадлежать другой вещи.
    things: Vec<(Ware, Vec<Entity>)>,
    kit: Kit,
    pub van: Seen,
    pub light: Light,
    /// Насколько вокруг темно, 0..1, и цвет воздуха: спрайты сами света не ловят.
    pub night: f32,
    pub air: Vec3,
    specks: Vec<Entity>,
    motes: Vec<Speck>,
    dirt: Handle<Image>,
    dirty: f32,
    /// Каким нарисован домкрат.
    jack: f32,
    /// Капот донора в осях машины. Строим провода заново, только пока катимся.
    lead_end: Option<Vec3>,
    /// Отметины на кузове: где, в осях машины, и насколько велика.
    scars: Vec<(Vec3, f32)>,
    fresh: bool,
    /// Перенеслись далеко: достелить землю сразу, а не по куску за кадр.
    pub hurry: bool,
    /// Где вещи тех, кто их несёт: ставит `folk`.
    pub held: Vec<Option<Transform>>,
    /// Молния: сколько ещё горит, где и когда следующая.
    pub bolt: Vec3,
    /// Песчаный ветер у глаз: насколько занесло, 0..1, и сколько он пролетел.
    pub sand: f32,
    blown: f32,
    clock: f32,
    luck: i32,
}

impl Scene {
    /// Из метров мира в картинку.
    pub fn world(&self, p: Vec3) -> Vec3 {
        p * METRE - self.origin.extend(0.)
    }
    /// То же, но `z` — от земли в этом месте.
    pub fn on(&self, p: Vec3) -> Vec3 {
        self.world(p + Vec3::Z * self.road.up(p.truncate()))
    }
    pub fn high(&self, p: Vec2) -> f32 {
        self.road.up(p)
    }
    /// Ноги чушпана симуляции: на машине его место — в её осях (`place` в `neglushi.rs`).
    pub fn feet(&self, tf: &Transform) -> Vec3 {
        if tf.scale.x > 1.5 { self.van.tf.transform_point(tf.translation) } else { self.on(tf.translation / METRE) }
    }
    fn trim_things(&mut self, commands: &mut Commands, keep: usize) {
        for e in self.things.drain(keep.min(self.things.len())..).flat_map(|(_, parts)| parts) {
            commands.entity(e).despawn();
        }
    }
    /// Склейка заставки: фургон на новом месте, пыль и вмятины прежнего кадра ни при чём, лишние вещи убраны.
    pub fn cut(&mut self, commands: &mut Commands, things: usize) {
        self.trim_things(commands, things);
        self.motes.clear();
        self.fresh |= !self.scars.is_empty();
        self.scars.clear();
        (self.van, self.hurry) = (default(), true);
        // молния — вскоре после начала кадра
        self.bolt.z = self.bolt.z.min(0.6);
    }
    pub fn roll(&mut self) -> f32 {
        self.luck = self.luck.wrapping_add(1);
        dice(self.luck, 777)
    }
    fn any(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.roll()
    }
    /// Во все стороны, вверх охотнее.
    pub fn burst(&mut self) -> Vec3 {
        let (a, z) = (self.roll() * TAU, self.any(-0.2, 1.));
        (Vec2::from_angle(a) * (1. - z * z).max(0.).sqrt()).extend(z)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn throw(&mut self, kind: Mote, at: Vec3, vel: Vec3, life: f32, size: Vec2, color: Vec3, alpha: f32) {
        let spin = self.any(-3., 3.);
        if self.motes.len() >= SPECKS {
            self.motes.remove(0);
        }
        self.motes.push(Speck { kind, at, vel, age: 0., life, size, color, alpha, spin });
    }
    pub fn sparks(&mut self, at: Vec3, along: Vec3, n: usize) {
        for _ in 0..n {
            let v = along + self.burst() * self.any(1.5, 5.5);
            let life = self.any(0.18, 0.55);
            self.throw(Mote::Spark, at, v, life, Vec2::new(0.035, 0.012), Vec3::new(6., 2.7, 0.7), 1.);
        }
    }
    pub fn dust(&mut self, at: Vec3, vel: Vec3, n: usize, size: f32, color: Vec3) {
        for _ in 0..n {
            let v = vel + self.burst() * self.any(0.2, 1.4);
            let (life, k) = (self.any(0.6, 1.7), self.any(0.7, 1.3));
            self.throw(Mote::Puff, at, v, life, Vec2::new(0.35, 1.7) * size * k, color, 0.42);
        }
    }
    pub fn chips(&mut self, at: Vec3, vel: Vec3, n: usize, color: Vec3) {
        for _ in 0..n {
            let v = vel + self.burst() * self.any(1., 4.5);
            let (life, r, tone) = (self.any(0.6, 1.4), self.any(0.03, 0.1), self.any(0.6, 1.3));
            self.throw(Mote::Chip, at, v, life, Vec2::splat(r), color * tone, 1.);
        }
    }
    pub fn drops(&mut self, at: Vec3, vel: Vec3, n: usize, color: Vec3) {
        for _ in 0..n {
            let v = vel + self.burst() * self.any(0.6, 2.6);
            let (life, r) = (self.any(0.4, 0.9), self.any(0.03, 0.09));
            self.throw(Mote::Drop, at, v, life, Vec2::splat(r), color, 0.95);
        }
    }
    /// Кузов помнит, где ему досталось: `p` — в мире, `hard` 0 — дырка от пули, больше — содранный бок.
    pub fn scar(&mut self, van: &Van, p: Vec3, hard: f32) {
        if self.scars.len() >= 40 {
            self.scars.remove(0);
        }
        self.scars.push((van.inside(p), hard));
        self.fresh = true;
    }
    /// След пули: короткая светлая черта пролетает весь путь.
    pub fn tracer(&mut self, from: Vec3, to: Vec3) {
        let (way, far) = ((to - from).normalize_or(Vec3::X), to.distance(from));
        const V: f32 = 260.;
        self.throw(Mote::Spark, from, way * V, far / V, Vec2::new(0.05, 0.05), Vec3::new(7., 4.6, 1.8), 1.);
    }
    /// Сколько света на точке мира: заря, ночь и фары.
    fn lit(&self, p: Vec3) -> Vec3 {
        let nose = self.light.beam[0];
        let q = self.world(p);
        let d = q.truncate() - nose.xy();
        let along = d.dot(nose.zw());
        let far = d.length().max(1.);
        let lamp = if along > 0. { ((along / far - 0.55) / 0.45).clamp(0., 1.) * 1.1 / (1. + (far / self.light.day.y.max(1.)).powi(2)) } else { 0. };
        let stop = self.light.beam[1];
        let red = stop.w * 260. / (q.distance_squared(stop.xyz()) + 260.);
        self.air + Vec3::new(1., 0.86, 0.64) * lamp + Vec3::new(1., 0.06, 0.02) * red * 0.5
    }
}

// ---------------------------------------------------------------- вход

#[allow(clippy::too_many_arguments)]
pub(super) fn build(
    commands: &mut Commands,
    run: &Run,
    art: &Art,
    leaves: &Leaves,
    pics: &Pics,
    ld: &mut ArtLoader,
    images: &mut Assets<Image>,
    meshes: &mut Assets<Mesh>,
    (sheets, depths): (&mut Assets<Sheet3d>, &mut Assets<Depth3d>),
) -> Scene {
    let scope = DespawnOnExit(G);
    let light = Light::new([], Vec2::new(900., 5200.));
    let car = ld.load("zhiguli-car.webp", true);
    let mut sheet = |lay: Lay, image: &Handle<Image>, tint: LinearRgba| sheets.add(Sheet3d { lay, light, tint, ..Sheet3d::new(image.clone()) });
    let mut scene = Scene {
        origin: ((run.van.pos * METRE) / ORIGIN).round() * ORIGIN,
        road: run.road.clone(),
        yard: (depths.add(Depth3d::new(leaves.0.clone())), sheet(Lay::Whole, &leaves.0, LinearRgba::WHITE), sheet(Lay::Edge, &leaves.0, LinearRgba::WHITE)),
        ground: sheet(Lay::Solid, &leaves.0, LinearRgba::WHITE),
        way: sheet(Lay::Solid, &leaves.1, LinearRgba::WHITE),
        paint: sheet(Lay::Cut, &car, LinearRgba::from(Color::srgb_u8(255, 240, 206))),
        bare: sheet(Lay::Cut, &car, LinearRgba::WHITE),
        pages: sheet(Lay::Cut, &ld.load("manual.webp", true), LinearRgba::WHITE),
        rust: sheet(Lay::Cut, &car, LinearRgba::new(0.20, 0.075, 0.032, 1.)),
        jack: -1.,
        dirt: images.add(blank(MUD)),
        dirty: -1.,
        bolt: Vec3::new(0., 0., 6.),
        held: vec![None; run.crew.len()],
        light,
        ..default()
    };

    // ---- фургон
    let mut van = hull::van();
    brand_view::livery(&mut van);
    let mut add = |mut s: Shape| {
        s.smooth_matte();
        meshes.add(s.mesh())
    };
    let mut solid = vec![(Part::Body, add(van.body)), (Part::Glass, add(van.glass)), (Part::Cabin, add(van.cabin)), (Part::Hood, add(van.hood)), (Part::Glove, add(van.glove)), (Part::Key, add(van.key)), (Part::Flap, add(van.flap)), (Part::Helm, add(car::helm(Model::Gazelle))), (Part::Brake, add(car::brake()))];
    scene.kit.mirror = super::cabin_view::build(&mut solid, &mut add);
    let needle = add(van.needle);
    solid.extend((0..3).map(|i| (Part::Needle(i), needle.clone())));
    for (k, (d, h)) in van.doors.into_iter().zip(DOORS).enumerate() {
        scene.kit.lying[k] = h.lying(&d);
        (scene.kit.doors[k], scene.kit.panes[k]) = (add(d.panel), add(d.glass));
        solid.extend([(Part::Door(k as u8), scene.kit.doors[k].clone()), (Part::Pane(k as u8), scene.kit.panes[k].clone())]);
    }
    let kit = &mut scene.kit;
    kit.cases = [1, 2, 3].map(|n| add(brand_view::prop(Ware::Case(1, n))));
    kit.stock = brand_view::STOCK.into_iter().map(|w| (w, add(brand_view::prop(w)))).collect();
    (kit.whole, kit.flat, kit.rim) = (add(tune::wheel(&hull::kit())), add(props::flat()), add(props::rim()));
    kit.nuts = (0..=props::NUTS * props::TURNS).map(|n| add(props::nuts(n))).collect();
    (kit.can, kit.water, kit.jack, kit.ammo, kit.book, kit.medkit) = (add(props::jerrycan()), add(props::water()), add(props::jack(0.12)), add(props::cartridges()), add(props::manual()), add(props::medkit()));
    (kit.open, kit.leafed) = (add(manual::book(0., -1.)), (0., -1.));
    solid.extend((0..4).flat_map(|w| [(Part::Tyre(w), kit.whole.clone()), (Part::Disc(w), kit.rim.clone()), (Part::Nuts(w), kit.nuts[0].clone())]));
    let cross = add(props::wrench());
    solid.extend((0..4).map(|w| (Part::Wrench(w), cross.clone())));
    for (part, mesh) in solid {
        let paint = matches!(part, Part::Body | Part::Glass | Part::Hood | Part::Door(_) | Part::Pane(_) | Part::Flap | Part::Cabin);
        let sheet = if paint { &scene.paint } else { &scene.bare };
        let e = commands.spawn((Mesh2d(mesh), MeshMaterial2d(sheet.clone()), NoFrustumCulling, Transform::default(), Visibility::Hidden, scope.clone())).id();
        scene.parts.push((part, e));
    }
    // домкрат под машиной лепится заново, пока его крутят, отметины — когда прибавилась новая
    for part in [Part::Jack, Part::Scars, Part::Leads] {
        let live = meshes.reserve_handle();
        let e = commands.spawn((Mesh2d(live), MeshMaterial2d(scene.bare.clone()), NoFrustumCulling, Transform::default(), Visibility::Hidden, scope.clone())).id();
        scene.parts.push((part, e));
    }

    scene.kit.coins = (1..=8).map(|n| meshes.add(land::coins(n).mesh())).collect();
    scene.kit.faces = pics.faces.clone();

    // ---- спрайты
    let soft = &art.soft_shadow;
    let mut flat = |part: Part, image: &Handle<Image>, size: Vec2, color: Color| {
        let e = commands.spawn((sprite(image, size, color), NoFrustumCulling, Transform::default(), Visibility::Hidden, scope.clone())).id();
        scene.parts.push((part, e));
    };
    flat(Part::Shadow, soft, Vec2::new(6.2, 3.1) * METRE, Color::BLACK.with_alpha(0.85));
    flat(Part::Dirt, &scene.dirt, Vec2::new(1.62, 0.92) * METRE, Color::WHITE);
    let glare = stamp(images, 64, 64, 255, |p| (1. - p.length()).max(0.).powf(2.2));
    for k in 0..2 {
        flat(Part::Splat(k), soft, Vec2::splat(0.36) * METRE, Color::NONE);
        flat(Part::Lamp(k), &glare, Vec2::splat(1.1) * METRE, Color::NONE);
        flat(Part::Tail(k), &glare, Vec2::splat(0.55) * METRE, Color::NONE);
    }
    flat(Part::Bulb, &glare, Vec2::splat(0.5) * METRE, Color::NONE);
    for (k, image) in pics.signs.iter().take(manual::LAMPS).enumerate() {
        flat(Part::Warn(k as u8), image, Vec2::splat(0.041) * METRE, Color::NONE);
    }
    // клуб: белый, рваный по краю; цвет даёт частица
    let puff = stamp(images, 64, 64, 255, |p| {
        let ragged = (p.x * 7. + 1.).sin() * (p.y * 6. + 2.).sin() * 0.11 + (p.x * 15.).sin() * (p.y * 13. + 1.).cos() * 0.05;
        ((0.92 - p.length() + ragged) * 1.5).clamp(0., 1.).powf(1.4)
    });
    let puff = sprite(&puff, Vec2::ONE, Color::NONE);
    for _ in 0..SPECKS {
        scene.specks.push(commands.spawn((puff.clone(), NoFrustumCulling, Transform::default(), Visibility::Hidden, scope.clone())).id());
    }
    let mut sky = Shape::new(Vec2::ONE);
    sky.sky();
    let e = commands.spawn((Mesh2d(meshes.add(sky.mesh())), MeshMaterial2d(scene.way.clone()), NoFrustumCulling, Transform::default(), Visibility::Visible, scope.clone())).id();
    scene.parts.push((Part::Sky, e));

    add_roadside(&mut scene, run, commands, meshes);
    // сразу вся земля вокруг: дальше — по куску за кадр
    while scene.lay(run, run.van.pos.x, commands, meshes) {}
    scene
}

fn add_roadside(scene: &mut Scene, run: &Run, commands: &mut Commands, meshes: &mut Assets<Mesh>) {
    let scope = DespawnOnExit(G);
    // ---- шлагбаумы и шипы
    let (arm, teeth) = (meshes.add(barrier().mesh()), meshes.add(spikes().mesh()));
    for (k, c) in run.road.posts.iter().enumerate() {
        for (part, mesh) in [(Part::Arm(k as u8), Some(&arm)), (Part::Spikes(k as u8), c.spikes.map(|_| &teeth))] {
            let Some(mesh) = mesh else { continue };
            let e = commands.spawn((Mesh2d(mesh.clone()), MeshMaterial2d(scene.bare.clone()), NoFrustumCulling, Transform::default(), Visibility::Visible, scope.clone())).id();
            scene.parts.push((part, e));
        }
    }

    // ---- игровые автоматы
    let handle = meshes.add(land::lever().mesh());
    for k in 0..run.slots.len() as u8 {
        let e = commands.spawn((Mesh2d(handle.clone()), MeshMaterial2d(scene.bare.clone()), NoFrustumCulling, Transform::default(), Visibility::Hidden, scope.clone())).id();
        scene.parts.push((Part::Lever(k), e));
    }
    for k in 0..run.slots.len() as u8 {
        for j in 0..3 {
            let reel = sprite(&scene.kit.faces[0], Vec2::splat(0.15) * METRE, Color::NONE);
            let e = commands.spawn((reel, NoFrustumCulling, Transform::default(), Visibility::Hidden, scope.clone())).id();
            scene.parts.push((Part::Reel(k, j), e));
        }
    }
    // ---- ржавые машины на кирпичах
    let bodies = [Model::Zhiguli, Model::Niva].map(|body| {
        let mut kit = tune::Kit::default();
        kit.body = body;
        let [shell, _] = car::shell(None, &kit);
        meshes.add(shell.mesh())
    });
    for s in land::wrecks(&run.road) {
        let e = commands.spawn((Mesh2d(bodies[(s.seed * 7.) as usize % 2].clone()), MeshMaterial2d(scene.rust.clone()), Transform::default(), scope.clone())).id();
        scene.wrecks.push((e, s.at, s.t.to_angle()));
    }
}

/// В том числе при откате предсказания. Сетки кабины, вмятины и царапины остаются у машины.
pub(super) fn roadside(
    mut commands: Commands,
    run: Res<Run>,
    mut scene: ResMut<Scene>,
    mut sight: ResMut<Sight>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    if Arc::ptr_eq(&scene.road, &run.road) { return; }
    scene.road = run.road.clone();
    scene.parts.retain(|(part, entity)| {
        if matches!(part, Part::Arm(_) | Part::Spikes(_) | Part::Reel(..) | Part::Lever(_)) {
            commands.entity(*entity).despawn();
            return false;
        }
        true
    });
    for (_, _, all) in scene.slabs.drain(..) {
        for e in all { commands.entity(e).despawn(); }
    }
    for (e, ..) in scene.wrecks.drain(..) { commands.entity(e).despawn(); }
    scene.trim_things(&mut commands, 0);
    scene.motes.clear();
    scene.hurry = true;
    scene.van = default();
    sight.black = 1.;
    sight.wheel = default();
    sight.slots = default();
    sight.stand = None;
    sight.slide = Vec3::ZERO;
    sight.base = 0.;
    sight.look = run.crew[sight.who].look;
    sight.raw = sight.look;
    add_roadside(&mut scene, &run, &mut commands, &mut meshes);
}

/// Пара провисающих проводов с медными зажимами по концам.
fn leads(end: Vec3) -> Shape {
    let mut s = Shape::new(car::CAR_LEAF);
    let start = push::TERMINALS + Vec3::Z * 0.075;
    let across = (end - start).truncate().perp().normalize_or(Vec2::Y).extend(0.);
    for (side, color) in [(1., Vec3::new(0.94, 0.035, 0.012)), (-1., Vec3::splat(0.035))] {
        let point = |t: f32| {
            let dip = 4. * t * (1. - t);
            let gap = Vec3::NEG_Y.lerp(across, t) * side * (0.07 + dip * 0.05);
            start.lerp(end, t) + gap - Vec3::Z * dip * (0.32 + side * 0.05)
        };
        for j in 0..12 {
            let (a, b) = (point(j as f32 / 12.), point((j + 1) as f32 / 12.));
            if a.distance_squared(b) > 1e-6 {
                s.rod(a, b, (0.015, 0.015), 6, color, mark::SOLID, 0.);
            }
        }
        for p in [point(0.), point(1.)] {
            s.rod(p - Vec3::Z * 0.09, p, (0.02, 0.036), 6, Vec3::new(0.98, 0.52, 0.14), mark::SOLID, 0.);
            s.rod(p, p + Vec3::Z * 0.07, (0.035, 0.024), 6, color, mark::SOLID, 0.);
        }
    }
    s
}

/// Дырки и ссадины одной сеткой, в метрах машины. Каждая ложится на ближний к ней борт.
fn wounds(all: &[(Vec3, f32)]) -> Shape {
    let mut s = Shape::new(car::CAR_LEAF);
    for (n, &(p, hard)) in all.iter().enumerate() {
        let n = n as i32 * 40 + (p.x * 97.) as i32;
        // куда смотрит борт: вбок, вперёд или назад; крыша не страдает
        let (out, at) = if p.x > 1.95 || p.x < -1.95 {
            (Vec3::X * p.x.signum(), Vec3::new(if p.x > 0. { 2.075 } else { -2.045 }, p.y.clamp(-0.72, 0.72), p.z.clamp(0.45, 1.05)))
        } else {
            (Vec3::Y * p.y.signum(), Vec3::new(p.x, 0.822 * p.y.signum(), p.z.clamp(0.45, 1.1)))
        };
        let side = Vec3::Z.cross(out);
        let mut quad = |c: Vec2, half: Vec2, tilt: f32, lift: f32, tone: Vec3| {
            let v = |x: f32, y: f32| {
                let q = c + Vec2::from_angle(tilt).rotate(Vec2::new(x, y) * half);
                at + side * q.x + Vec3::Z * q.y + out * lift
            };
            s.skin([v(-1., 1.), v(1., 1.), v(1., -1.), v(-1., -1.)], [Vec2::ZERO; 4], out, tone, mark::SOLID);
        };
        if hard <= 0. {
            for (r, lift, tone) in [(0.032, 0.003, 0.42), (0.019, 0.005, 0.012)] {
                quad(Vec2::ZERO, Vec2::splat(r), 0.6, lift, Vec3::splat(tone));
                quad(Vec2::ZERO, Vec2::splat(r), 0.6 + PI * 0.25, lift + 0.0005, Vec3::splat(tone));
            }
        } else {
            for k in 0..(4. + hard * 9.) as i32 {
                let c = Vec2::new((dice(n, k) - 0.5) * (0.3 + 0.7 * hard), (dice(n, k + 60) - 0.5) * 0.42);
                let half = Vec2::new(0.06 + 0.24 * dice(n, k + 120) * (0.4 + hard), 0.006 + 0.022 * dice(n, k + 180));
                // грунтовка, голое железо и ржавчина
                let tone = [Vec3::new(0.16, 0.055, 0.028), Vec3::splat(0.36), Vec3::new(0.10, 0.09, 0.085)][k as usize % 3];
                quad(c, half, (dice(n, k + 240) - 0.5) * 0.5, 0.003 + 0.0006 * k as f32, tone);
            }
        }
    }
    s
}

/// Стрела шлагбаума: от стойки вдоль −y, полосатая.
fn barrier() -> Shape {
    let mut s = Shape::new(car::CAR_LEAF);
    let long = 2. * HALF + 0.75;
    let n = 9;
    for i in 0..n {
        let c = if i % 2 == 0 { Vec3::new(0.62, 0.05, 0.025) } else { Vec3::splat(0.75) };
        let y = -(i as f32 + 0.5) / n as f32 * long;
        s.bar(&Transform::from_xyz(0., y * METRE, 0.), Vec3::new(1.5, long / n as f32 * METRE, 2.4), c, mark::SOLID, 0.);
    }
    s.bar(&Transform::from_xyz(0., 0.42 * METRE, -1.), Vec3::new(5., 7., 6.), Vec3::splat(0.05), mark::SOLID, 0.);
    s
}

/// Полоса шипов поперёк дороги: цепь и ежи.
fn spikes() -> Shape {
    let mut s = Shape::new(car::CAR_LEAF);
    let (x, y) = (super::road::SPIKES.x, super::road::SPIKES.y);
    s.bar(&Transform::from_xyz(0., 0., 0.7), Vec3::new(x * 1.1, y * 2., 0.) * METRE + Vec3::Z * 0.8, Vec3::splat(0.05), mark::SOLID, 0.);
    for i in 0..34 {
        let (u, v) = (dice(i, 1) - 0.5, (i as f32 + 0.5) / 17. - 1.);
        let at = Vec3::new(u * x * 1.7 * METRE, v * y * METRE, 0.8);
        let tip = at + Vec3::new((dice(i, 2) - 0.5) * 2.4, (dice(i, 3) - 0.5) * 2.4, 3.4);
        s.rod(at, tip, (0.55, 0.06), 4, Vec3::new(0.62, 0.62, 0.58), mark::SOLID, 0.);
    }
    s
}

const MUD: (u32, u32) = (176, 100);

fn blank((width, height): (u32, u32)) -> Image {
    use bevy::{
        asset::RenderAssetUsages,
        render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    };
    let mut img = Image::new_fill(Extent3d { width, height, depth_or_array_layers: 1 }, TextureDimension::D2, &[255, 255, 255, 0], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::all());
    img.sampler = bevy::image::ImageSampler::linear();
    img
}

/// Насколько в этой точке стекла густо, когда грязи `k`: сначала отдельные брызги с потёками, под конец — сплошная корка.
fn splat(x: f32, y: f32, k: f32) -> f32 {
    let soft = |p: Vec2| {
        let (i, f) = (p.floor(), p - p.floor());
        let w = f * f * (3. - 2. * f);
        let at = |a: i32, b: i32| dice(i.x as i32 + a, i.y as i32 + b + 900);
        (at(0, 0).lerp(at(1, 0), w.x)).lerp(at(0, 1).lerp(at(1, 1), w.x), w.y)
    };
    let p = Vec2::new(x, y);
    // потёки вниз: по вертикали шум вытянут
    let n = soft(p * Vec2::new(0.10, 0.10)) * 0.40 + soft(p * Vec2::new(0.24, 0.13)) * 0.33 + soft(p * Vec2::new(0.6, 0.45)) * 0.27;
    // дворников нет: чище всего нижняя середина, куда бьёт встречный воздух
    let rim = ((x / MUD.0 as f32 - 0.5).abs() * 0.28 + (0.5 - y / MUD.1 as f32) * 0.05).max(0.);
    ((n + rim - (0.88 - 0.78 * k)) * 7.).clamp(0., 1.)
}

// ---------------------------------------------------------------- земля

impl Scene {
    /// Подвезти один кусок земли, убрать уехавшие. `true` — ещё есть что лепить.
    fn lay(&mut self, run: &Run, x: f32, commands: &mut Commands, meshes: &mut Assets<Mesh>) -> bool {
        let (a, b) = (((x - BEHIND) / SLAB).floor() as i32, ((x + AHEAD) / SLAB).floor() as i32);
        self.slabs.retain(|(k, _, all)| {
            let keep = (a - 1..=b + 1).contains(k);
            if !keep {
                all.iter().for_each(|&e| commands.entity(e).despawn());
            }
            keep
        });
        let near = (x / SLAB).floor() as i32;
        let Some(k) = (a..=b).filter(|k| self.slabs.iter().all(|s| s.0 != *k)).min_by_key(|k| (k - near).abs()) else { return false };
        let (mid, [ground, way, things]) = land::slab(&run.road, k);
        let tf = Transform::from_translation(self.world(mid.extend(0.)));
        let scope = DespawnOnExit(G);
        let mut put = |s: Shape| {
            let bounds = clip(&s);
            (Mesh2d(meshes.add(s.mesh())), bounds)
        };
        let (ground, way, things) = (put(ground), put(way), put(things));
        let all = [
            commands.spawn((ground, MeshMaterial2d(self.ground.clone()), tf, scope.clone())).id(),
            commands.spawn((way, MeshMaterial2d(self.way.clone()), tf, scope.clone())).id(),
            commands.spawn((things.clone(), MeshMaterial2d(self.yard.0.clone()), tf, scope.clone())).id(),
            commands.spawn((things.clone(), MeshMaterial2d(self.yard.1.clone()), tf, scope.clone())).id(),
            commands.spawn((things, MeshMaterial2d(self.yard.2.clone()), tf, scope)).id(),
        ];
        self.slabs.push((k, mid, all));
        true
    }
}

/// Границы сетки: по ним куски за спиной не рисуются.
fn clip(s: &Shape) -> bevy::camera::primitives::Aabb {
    let (lo, hi) = s.faces().flatten().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), p| (a.min(p), b.max(p)));
    bevy::camera::primitives::Aabb::from_min_max(lo, hi)
}

// ---------------------------------------------------------------- каждый кадр

fn go(x: &mut f32, to: f32, step: f32) {
    *x += (to - *x).clamp(-step, step);
}

/// Где фургон в этом кадре. Место сглаживает сеть, остальное — здесь.
pub(super) fn watch(time: Res<Time>, run: Res<Run>, mut scene: ResMut<Scene>, rigs: Query<&Transform, With<Rig>>, leaves: Query<(&Leaf, &Transform), Without<Rig>>) {
    let Ok(rig) = rigs.single() else { return };
    let dt = time.delta_secs();
    let ease = |rate: f32| 1. - (-rate * dt).exp();
    let scene = &mut *scene;
    let origin = (rig.translation.truncate() / ORIGIN).round() * ORIGIN;
    // начало отсчёта едет следом с запасом: узор луж при этом прыгает, поэтому редко
    if (rig.translation.truncate() - scene.origin).abs().max_element() > ORIGIN * 0.75 {
        scene.origin = origin;
    }
    let (v, s) = (&run.van, &mut scene.van);
    let at = rig.translation.truncate();
    let yaw = (rig.rotation * Vec3::X).truncate().to_angle();
    let fresh = s.base.scale != Vec3::ONE || s.base.translation.truncate().distance(at - scene.origin) > 200. || time.elapsed_secs() == 0. || s.yaw == 0. && s.speed == 0. && s.helm == 0.;
    s.yaw = if fresh { yaw } else { wrap(s.yaw + wrap(yaw - s.yaw) * ease(35.)) };
    let nose = Vec2::from_angle(s.yaw);
    (s.speed, s.along) = (v.speed(), v.vel.dot(nose));
    s.acc += (v.acc - s.acc) * ease(10.);
    s.helm += (rig.translation.z / 10. * 3.4 - s.helm) * ease(16.);
    let lean = rig.scale.truncate() - 1.;
    s.lean += (lean - s.lean) * ease(26.);
    // Для замены и прикуривания поднимают исправный капот, как лючок при заправке.
    let service = v.wired.is_some() || !v.on && v.speed() < 0.5 && run.crew.iter().enumerate().any(|(i, m)| {
        m.on && m.stand == Stand::Ground && m.pos.distance_squared(v.terminals()) < 1.6 * 1.6
            && matches!(run.ware(i), Some(Ware::Battery | Ware::Wires))
    });
    let hood = if service && v.shut { 1.1 } else { rig.scale.z - 1. };
    s.hood += (hood - s.hood) * ease(if service { 8. } else { 30. });
    for (l, t) in &leaves {
        let (a, k) = (t.translation.x / 10., l.0 as usize);
        s.doors[k] = if (a - s.doors[k]).abs() > 0.8 { a } else { s.doors[k] + (a - s.doors[k]) * ease(45.) };
    }
    for w in 0..4 {
        let t = &v.wheels[w];
        s.roll[w] = (s.roll[w] + (s.along + t.spin * 7.) * dt / super::van::RIM).rem_euclid(TAU);
        s.rise[w] += (t.rise - s.rise[w]) * ease(40.);
    }
    // бугры кузов отработал в симуляции, здесь — мелкие толчки изнутри
    s.heave += (v.bob.x - s.heave) * ease(40.);
    let hop = &mut s.hop;
    hop.y += (-210. * hop.x - 13. * hop.y) * dt;
    hop.x = (hop.x + hop.y * dt).clamp(-0.07, 0.09);
    let ride: [f32; 4] = std::array::from_fn(|w| v.ride(w));
    let height = ride.iter().sum::<f32>() * 0.25;
    let pitch = ((ride[0] + ride[1] - ride[2] - ride[3]) * 0.25 / super::van::AXLE.x).atan();
    let roll = ((ride[0] + ride[2] - ride[1] - ride[3]) * 0.25 / super::van::AXLE.y).atan();
    let rough = match v.spot.ground {
        Soil::Asphalt => 0.1,
        Soil::Verge => 0.7,
        _ => 0.5,
    };
    let t = time.elapsed_secs();
    s.buzz += ((v.on as u8 as f32 * 0.22 + rough * (s.speed / 10.).min(1.2)) - s.buzz) * ease(6.);
    // холостой мотор раскачивает кузов вбок, на ходу он дрожит чаще
    let idle = v.on as u8 as f32 * (1. - (s.speed / 6.).min(1.)) * 0.0045 * (t * 24.).sin();
    let shake = Vec2::new((t * 41.).sin() + (t * 67.).sin(), (t * 37.).sin() + (t * 59.).cos()) * 0.0014 * s.buzz;
    // машина лежит на склоне, а качается на рессорах уже от этого
    let (lift, slope) = super::van::lie(&run.road, at / METRE, s.yaw);
    let turn = Quat::from_mat3(&super::van::axes(s.yaw, slope));
    s.base = Transform::from_translation((at - scene.origin).extend(lift * METRE)).with_rotation(turn);
    s.tf = Transform::from_translation(s.base.translation + turn * Vec3::Z * (height + s.heave + s.hop.x) * METRE)
        .with_rotation(turn * Quat::from_rotation_y(-(pitch + s.lean.y) + shake.x) * Quat::from_rotation_x(roll - s.lean.x + shake.y + idle));
    s.key += (if v.on { KEY_ON } else { v.key * KEY_ON } - s.key) * ease(18.);
    s.lever.step(v.hand, dt);
    s.glove += (v.glove * 1.2 - s.glove) * ease(18.);
    let pour = run.crew.iter().any(|m| m.on && m.grip == Some(Hold::Filler));
    go(&mut s.flap, if pour || run.crew.iter().any(|m| m.on && m.item.is_some_and(|k| matches!(run.things[k as usize].ware, Ware::Can(_))) && !m.rides()) { 1.9 } else { 0. }, dt * 4.);
    let on = v.on as u8 as f32;
    for (n, to) in s.needles.iter_mut().zip([v.fuel, s.speed * 3.6 / 120., 0.12 + 0.83 * (v.heat / super::van::STEAM).min(1.05)]) {
        *n += (to * on - *n) * ease(5.);
    }
    if on == 0. {
        s.needles[1] = 0.;
    }
}

/// Свет дороги: заря, фары, стоп-сигналы, плафон и буря за спиной.
#[allow(clippy::too_many_arguments)]
pub(super) fn shine(
    time: Res<Time>,
    (run, sight): (Res<Run>, Res<Sight>),
    troupe: Res<Troupe>,
    mut scene: ResMut<Scene>,
    mut look: ResMut<crate::look::Look>,
    mut sheets: ResMut<Assets<Sheet3d>>,
    mut clays: ResMut<Assets<Clay>>,
    mut clear: ResMut<ClearColor>,
    mut thunder: MessageWriter<Thunder>,
) {
    let scene = &mut *scene;
    let (dt, t) = (time.delta_secs(), time.elapsed_secs());
    scene.clock += dt;
    let (v, s, night) = (&run.van, scene.van.clone(), run.night());
    scene.night = night;
    scene.air = Vec3::new(0.34, 0.215, 0.165).lerp(Vec3::new(0.016, 0.020, 0.031), night);
    // молния внутри бури: чем ближе, тем чаще
    let gap = run.gap();
    scene.bolt.x = (scene.bolt.x - dt * 3.4).max(0.);
    scene.bolt.z -= dt * if gap < 160. { 2.2 } else { 1. };
    if scene.bolt.z <= 0. {
        let (where_, next) = ((scene.roll() * 5.).floor() - 2., 2.5 + 7. * scene.roll());
        scene.bolt = Vec3::new(1., where_, next);
        thunder.write(Thunder(gap));
    }
    let flash = scene.bolt.x * (0.6 + 0.4 * (t * 61.).sin().abs());
    let l = &mut scene.light;
    let tired = if v.on { 1. } else { 0.42 };
    l.fog = Vec4::new(900., 9000f32.lerp(6500., night), scene.clock, 0.);
    let high = run.cab.lights == 3;
    let beam = run.cab.lights >= 2;
    l.day = Vec4::new(1. + night, if high { 1120. } else { 640. } * tired, v.lamps[0], v.lamps[1]);
    let nose = s.at(Vec3::new(2.05, 0., 0.78));
    let way = if beam { Vec2::from_angle(s.yaw) } else { Vec2::ZERO };
    l.beam[0] = Vec4::new(nose.x, nose.y, way.x, way.y);
    l.decks = Vec4::new(nose.z - 15., high as u8 as f32, 0., 0.);
    let tail = s.at(Vec3::new(-2.2, 0., 0.9));
    l.beam[1] = tail.extend(if v.brake && v.on { 2.6 } else if run.cab.lights != 0 { 0.22 } else { 0. });
    // плафон моргает на кочках
    let blink = if (s.hop.y.abs() > 0.5 || v.jolt.abs() > 5.) && (t * 47.).sin() > 0.2 { 0.35 } else { 1. };
    l.beam[2] = s.at(Vec3::new(-0.85, 0., 2.0)).extend((0.16 + 0.42 * night) * blink * tired);
    let front = run.road.pose(0, run.storm.max(run.road.paths[0][0].d), 0.).0.x - (run.road.paths[0][0].d - run.storm).max(0.);
    let pitch = (s.tf.rotation * Vec3::X).z;
    l.storm = Vec4::new(front * METRE - scene.origin.x, 0.0021, scene.bolt.y + flash.clamp(0., 0.99), pitch);
    // густеет не рывком, хоть бы машину разбило в тот же миг; забрала буря и он уже на новом месте — песок оседает;
    // снаружи после конца виден силуэт
    let want = run.sand(sight.who) * if sight.out > 0. { 0.55 } else { 1. };
    scene.sand += (want - scene.sand).clamp(-dt * 0.7, dt * 0.7);
    // полная слепота — чуть раньше самой гибели, чтобы её успели понять
    let k = (scene.sand * 1.07).min(1.);
    scene.blown = if k > 0. { scene.blown + (22. + 16. * k) * METRE * dt } else { 0. };
    // в кабине сперва чисто, под конец песок и там
    let room = if sight.within { 2.2 * smooth((0.97 - k) / 0.4) } else { 0. };
    l.sand = if k > 0. { Vec4::new(smooth(k / 0.12) / (murk(k) * METRE), room * METRE, scene.blown, (k * 6.).min(1.)) } else { Vec4::ZERO };
    look.murk = l.sand.xy();
    look.road = s.base.translation.extend(1.);
    // лампочки в ближних домах
    let eye = sight.cam.translation;
    let mut near: Vec<Vec4> = scene.road.sites.iter().map(land::bulb).map(|(at, z)| (at.extend(scene.road.up(at) + z) * METRE - scene.origin.extend(0.)).extend(0.95)).filter(|p| p.truncate().distance(eye) < 260. * METRE).collect();
    let hall = hall_view::lamps(&run, scene.origin, eye, &mut near);
    near.sort_by(|a, b| a.truncate().distance(eye).total_cmp(&b.truncate().distance(eye)));
    l.rooms(&near);
    let light = *l;
    let list = [&scene.ground, &scene.way, &scene.yard.1, &scene.yard.2, &scene.paint, &scene.bare, &scene.rust, &scene.pages].map(|h| h.clone());
    relight(light, &list, &troupe, &mut sheets, &mut clays);
    for h in &scene.kit.skins {
        if let Some(mut c) = clays.get_mut(h) {
            Clay::relight(&mut c, &light);
        }
    }
    // автоэкспозиция вытянула бы ночь в сумерки
    // Глаза привыкают к освещённому двору. Заставку снимаем уже с этой экспозицией.
    let home = 0.6 * night * if sight.film == Some(false) { 1. } else { hall };
    look.dim = 0.35 + 0.85 * night - home + 0.35 * smooth(scene.sand / 0.2);
    clear.0 = Color::linear_rgb(scene.air.x * 0.5, scene.air.y * 0.5, scene.air.z * 0.5);
}

/// Сколько от точки `p` видно сквозь песок `Light::sand`: спрайты сами в нём не тонут.
fn through(sand: Vec4, eye: Vec3, p: Vec3) -> f32 {
    (-(eye.distance(p) - sand.y).max(0.) * sand.x).exp()
}

/// Докуда видно в песке, м: на краю бури — метров двадцать пять, на единице — не дальше собственного носа.
fn murk(k: f32) -> f32 {
    25. * (1. - k).powf(2.2) + 0.08
}

/// Гроза: далеко ли она сейчас, м.
#[derive(Message, Clone, Copy)]
pub(super) struct Thunder(pub f32);

type Thing3d<'a> = (&'a mut Transform, &'a mut Visibility, Option<&'a mut Sprite>, Option<&'a mut Mesh2d>);

/// Расставить фургон, двери, шлагбаумы, огни, землю и небо.
#[allow(clippy::too_many_arguments)]
pub(super) fn place(
    mut commands: Commands,
    (run, sight, troupe): (Res<Run>, Res<Sight>, Res<Troupe>),
    (mut scene, mut mirrors): (ResMut<Scene>, ResMut<Mirrors>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut still: Query<&mut Transform, (Without<NoFrustumCulling>, Without<Critter>, Without<Camera2d>, Without<Rig>, Without<Leaf>, Without<Skin>)>,
    mut q: Query<Thing3d, With<NoFrustumCulling>>,
) {
    let scene = &mut *scene;
    let was = scene.origin;
    // земля — вокруг того, чьими глазами смотрим: отставший голосует за километр от машины
    let m = &run.crew[sight.who];
    let x = if m.rides() || sight.out > 0. { run.van.pos.x } else { m.pos.x };
    scene.hurry |= scene.slabs.iter().all(|s| s.0 != (x / SLAB).floor() as i32);
    while scene.lay(&run, x, &mut commands, &mut meshes) && scene.hurry {}
    scene.hurry = false;
    for (_, mid, all) in &scene.slabs {
        let at = scene.world(mid.extend(0.));
        for &e in all {
            if let Ok(mut t) = still.get_mut(e) && t.translation != at {
                t.translation = at;
            }
        }
    }
    for &(e, at, yaw) in &scene.wrecks {
        if let Ok(mut t) = still.get_mut(e) {
            // без колёс, на кирпичах, чуть набок
            *t = Transform::from_translation(scene.on(at.extend(0.02))).with_rotation(Quat::from_rotation_z(yaw) * Quat::from_rotation_x(0.05) * Quat::from_rotation_y(0.03)).with_scale(Vec3::splat(METRE / U));
        }
    }
    debug_assert_eq!(was, scene.origin);
    let (v, s, cam) = (&run.van, scene.van.clone(), sight.cam);
    let size = Vec3::splat(METRE / U);
    let body = s.tf.with_scale(size);
    let cab = body * Transform::from_translation(Model::Gazelle.cab() * U);
    let hang = |axis: Vec3, turn: Quat| body * Transform::from_translation(axis * U).with_rotation(turn);
    let kit = hull::kit();
    let inside = troupe.hide.is_some() && sight.within;
    if (v.glass - scene.dirty).abs() > 0.012 {
        scene.dirty = v.glass;
        if let Some(mut img) = images.get_mut(&scene.dirt) && let Some(data) = &mut img.data {
            for (i, px) in data.chunks_exact_mut(4).enumerate() {
                let (x, y) = (i as u32 % MUD.0, i as u32 / MUD.0);
                let a = splat(x as f32, y as f32, v.glass);
                px[3] = (a * (0.90 + 0.09 * dice(i as i32, 5)) * 255.) as u8;
            }
        }
    }
    if inside {
        mirrors.sat = matches!(run.crew[sight.who].stand, Stand::Seat(0 | 1));
        mirrors.back = mirrors::Back { gap: run.gap(), night: scene.night, flash: scene.bolt.x };
        for (k, (mid, size)) in Model::Gazelle.mirrors().into_iter().enumerate() {
            let at = match k {
                0 => s.tf * Transform::from_translation(mid * METRE),
                _ => {
                    let (at, present) = super::cabin_view::Detail::Mirror(k - 1).place(&run, &s, body);
                    if !present {
                        continue;
                    }
                    at
                }
            };
            mirrors.set(k, at, size * METRE, through(scene.light.sand, cam.translation, at.translation));
        }
    }
    // свои фары на лобовое не светят: ночью грязь тёмная, её только чуть подсвечивает отблеск дороги
    let dirt_tone = scene.lit(v.out(Vec3::new(1.4, 0., 1.2))) + Vec3::new(0.05, 0.044, 0.035) * run.night();
    let vis = |on: bool| if on { Visibility::Visible } else { Visibility::Hidden };
    let sand = scene.light.sand;
    let through = |p: Vec3| through(sand, cam.translation, p);
    for &(part, e) in &scene.parts {
        let Ok((mut tf, mut show, art, mesh)) = q.get_mut(e) else { continue };
        let color = |c: Vec3, a: f32, art: Option<Mut<Sprite>>| {
            if let Some(mut a_) = art {
                a_.color = Color::linear_rgba(c.x, c.y, c.z, a);
            }
        };
        let (place, on) = match part {
            Part::Body | Part::Cabin => (body, true),
            Part::Glass => (body, !inside),
            Part::Helm => (cab * car::wheel_at() * Transform::from_rotation(Quat::from_rotation_x(-s.helm)), true),
            Part::Brake => (cab * car::brake_at(Model::Gazelle, s.lever.up), true),
            Part::Door(k) | Part::Pane(k) => {
                let (d, h) = (&v.doors[k as usize], &DOORS[k as usize]);
                // незапертая гремит, на усталых петлях провисла
                let rattle = if d.rattles() { 0.02 + 0.02 * (scene.clock * 53. + k as f32).sin() * (s.speed / 4.).min(1.) } else { 0. };
                let sag = if d.sags() { (30. - d.hinge) / 30. * 0.07 } else { 0. };
                let droop = if h.hinge.x < 0. { Quat::from_rotation_x(sag * h.hinge.y.signum()) } else { Quat::from_rotation_y(-sag) };
                (hang(h.hinge, h.turn(s.doors[k as usize] + rattle) * droop), d.on && (matches!(part, Part::Door(_)) || !inside || s.doors[k as usize] > 0.4))
            }
            Part::Hood => {
                let flutter = if v.shut { 0. } else { 0.05 * (scene.clock * 31.).sin() * (s.speed / 9.).min(1.) };
                (hang(HOOD, hull::lift((s.hood + flutter).max(0.))), true)
            }
            Part::Glove => (hang(GLOVE_LID, hull::lift(s.glove + super::cabin_view::bounce(run.cab.flex[0]))), run.cab.lid),
            Part::Panel(d) => d.place(&run, &s, body),
            Part::Key => (hang(KEY, Quat::from_rotation_x(s.key)), true),
            Part::Needle(i) => (hang(hull::DIALS[i as usize], hull::needle(i as usize, s.needles[i as usize])), true),
            Part::Flap => (hang(FLAP, Quat::from_rotation_z(s.flap)), true),
            Part::Tyre(w) | Part::Disc(w) | Part::Nuts(w) => {
                let k = w as usize;
                let tyre = v.wheels[k].tyre;
                let (tread, nuts) = (matches!(part, Part::Tyre(_)), matches!(part, Part::Nuts(_)));
                let steer = if w < 2 { s.helm / 3.4 } else { 0. };
                let still = tread && tyre == Some(Tyre::Flat);
                // колёса стоят на дороге прямо, без стенса, а качается только кузов
                let mut tf = Transform::from_translation(kit.wheel(k).0.extend(0.) * U).with_rotation(Quat::from_rotation_z(steer) * Quat::from_rotation_y(if still { 0. } else { s.roll[k] }));
                tf.translation.z = match tyre {
                    Some(Tyre::Rim) => BARE_RIM,
                    Some(Tyre::Flat) => FLAT,
                    _ => super::van::RIM,
                } * U
                    + (v.jack.filter(|j| j.wheel == w).map_or(0., |j| j.lift) * 0.12 - 0.13 * v.wheels[k].sink + s.rise[k]) * U;
                if nuts {
                    // у голого диска чашка глубже, чем у колеса
                    let deep = if matches!(tyre, Some(Tyre::Flat | Tyre::Rim)) { -0.03 } else { 0. };
                    tf = tf * Transform::from_rotation(outward(k)) * Transform::from_xyz(0., deep * U, 0.);
                }
                if let Some(mut m) = mesh.filter(|_| tread || nuts) {
                    let want = if nuts { &scene.kit.nuts[turns(v.wheels[k].nuts)] } else if tyre == Some(Tyre::Flat) { &scene.kit.flat } else { &scene.kit.whole };
                    if m.0 != *want {
                        m.0 = want.clone();
                    }
                }
                (s.base.with_scale(size) * tf, if nuts { true } else if tread { matches!(tyre, Some(Tyre::Whole | Tyre::Flat)) } else { matches!(tyre, Some(Tyre::Flat | Tyre::Rim)) })
            }
            Part::Jack => {
                if let Some(j) = v.jack {
                    if let Some(m) = mesh && (scene.jack - j.lift).abs() > 0.004 {
                        scene.jack = j.lift;
                        let _ = meshes.insert(m.0.id(), props::jack(j.lift).mesh());
                    }
                    let hub = Van::hub(j.wheel as usize);
                    let at = Vec3::new(hub.x - 0.42 * hub.x.signum(), hub.y * 0.93, 0.) * METRE;
                    (s.base * Transform::from_translation(at).with_rotation(Quat::from_rotation_z(if hub.x > 0. { PI } else { 0. })).with_scale(size), true)
                } else {
                    (Transform::default(), false)
                }
            }
            Part::Wrench(w) => {
                let busy = run.crew.iter().any(|m| m.on && m.grip == Some(Hold::Nuts(w)));
                (s.wrench(v, w as usize), busy)
            }
            Part::Leads => {
                let end = v.wired.and_then(|_| run.road.donor_at(v.terminals())).map(|p| v.inside(p));
                if let (Some(end), Some(m)) = (end, mesh) && scene.lead_end.is_none_or(|was| was.distance_squared(end) > 0.0001) {
                    let _ = meshes.insert(m.0.id(), leads(end).mesh());
                    scene.lead_end = Some(end);
                }
                (s.tf.with_scale(Vec3::splat(METRE)), end.is_some())
            }
            Part::Scars => {
                if std::mem::take(&mut scene.fresh) && let Some(m) = mesh {
                    let _ = meshes.insert(m.0.id(), wounds(&scene.scars).mesh());
                }
                (s.tf.with_scale(Vec3::splat(METRE)), !scene.scars.is_empty())
            }
            Part::Shadow => {
                color(Vec3::ZERO, 0.85 * through(s.base.translation), art);
                (s.base * Transform::from_xyz(0., 0., 0.5), true)
            }
            Part::Dirt => {
                // чуть внутри стекла, лицом к водителю
                let (lo, hi) = (Vec3::new(1.40, 0., 1.27), Vec3::new(0.86, 0., 1.915));
                let up = (hi - lo).normalize();
                let turn = Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Y, up, Vec3::NEG_Y.cross(up)));
                color(Vec3::new(0.21, 0.135, 0.078) * (dirt_tone * 0.9 + 0.01), through(s.at((lo + hi) * 0.5)), art);
                (s.tf * Transform::from_translation((lo + hi) * 0.5 * METRE).with_rotation(turn), v.glass > 0.01)
            }
            Part::Splat(k) => {
                let side = if k == 0 { 1. } else { -1. };
                color(Vec3::new(0.14, 0.085, 0.05) * (scene.air + 0.02), (v.lamps[k as usize] * 1.25).min(1.) * through(s.at(Vec3::new(2.075, 0.57 * side, 0.75))), art);
                let turn = Quat::from_mat3(&Mat3::from_cols(Vec3::Y, Vec3::Z, Vec3::X));
                (s.tf * Transform::from_translation(Vec3::new(2.075, 0.57 * side, 0.75) * METRE).with_rotation(turn), v.lamps[k as usize] > 0.03)
            }
            Part::Lamp(k) | Part::Tail(k) => {
                let (front, side) = (matches!(part, Part::Lamp(_)), if k == 0 { 1. } else { -1. });
                let p = s.at(if front { Vec3::new(2.09, 0.57 * side, 0.75) } else { Vec3::new(-2.09, 0.749 * side, 0.9) });
                let see = (cam.translation - p).normalize_or_zero();
                let open = (see.dot(s.tf.rotation * Vec3::X) * if front { 1. } else { -1. }).clamp(0., 1.);
                let (c, a, wide) = if front {
                    let (glow, size) = [(0., 0.), (0.36, 0.24), (0.7, 0.62), (1., 1.04)][run.cab.lights as usize];
                    let level = glow * if v.on { 1. } else { 0.42 };
                    (Vec3::new(1.3, 1.06, 0.74), open * open * (1. - v.lamps[k as usize]) * level, size)
                } else if v.brake && v.on {
                    (Vec3::new(1.9, 0.11, 0.04), open.sqrt() * 0.85, 1.15)
                } else {
                    (Vec3::new(0.8, 0.03, 0.012), open.sqrt() * if run.cab.lights == 0 { 0. } else { 0.6 }, 0.6)
                };
                let a = a * through(p);
                color(c, a, art);
                (Transform::from_translation(p + see * 2.).with_rotation(crate::space::face(&cam, 1.)).with_scale(Vec3::splat(wide)), a > 0.01)
            }
            Part::Bulb => {
                let p = s.at(Vec3::new(-0.85, 0., 1.98));
                color(Vec3::new(3., 1.9, 0.9), (0.2 + 0.8 * scene.night) * if v.on { 1. } else { 0.4 } * through(p), art);
                (Transform::from_translation(p).with_rotation(crate::space::face(&cam, 1.)), true)
            }
            Part::Warn(k) => {
                let k = k as usize;
                // горит только для того, кто за рулём: остальным скажет он
                let lit = if inside && run.crew[sight.who].stand == Stand::Seat(0) {
                    // ручник — не беда: горит ровно
                    if k == manual::Sign::Brake as usize {
                        v.hand as u8 as f32
                    } else if k == manual::Sign::Battery as usize && v.flash > 0. {
                        1.6
                    } else {
                        manual::blink(sight.lamps[k])
                    }
                } else {
                    0.
                };
                color(Vec3::splat(0.05).lerp(manual::GLOW[k], lit), 0.35 + 0.65 * lit, art);
                let turn = Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Y, Vec3::Z, Vec3::NEG_X));
                (s.tf * Transform::from_translation(hull::warn(k) * METRE).with_rotation(turn), true)
            }
            Part::Arm(k) => {
                let (c, b) = (&run.road.posts[k as usize], &run.bars[k as usize]);
                let yaw = c.t.to_angle() + if c.side < 0. { PI } else { 0. };
                let at = c.at + c.t.perp() * c.side * (HALF + 0.3);
                if b.broken {
                    // снесли: лежит на обочине
                    let p = at + c.t * 4.5 + c.t.perp() * c.side * 1.2;
                    (Transform::from_translation(scene.on(p.extend(0.09))).with_rotation(Quat::from_rotation_z(yaw + 1.2)), true)
                } else {
                    (Transform::from_translation(scene.on(at.extend(0.84))).with_rotation(Quat::from_rotation_z(yaw) * Quat::from_rotation_x(-b.up * 1.35)), true)
                }
            }
            Part::Spikes(k) => {
                let c = &run.road.posts[k as usize];
                let at = c.spikes.unwrap_or_default();
                (Transform::from_translation(scene.on(at.extend(0.))).with_rotation(Quat::from_rotation_z(c.t.to_angle())), !run.bars[k as usize].used)
            }
            Part::Lever(k) | Part::Reel(k, _) => {
                let ((at, face), slot) = (run.road.slots[k as usize], run.slots[k as usize]);
                let base = Transform::from_translation(scene.on(at.extend(0.))).with_rotation(Quat::from_rotation_z(face.to_angle()));
                let near = base.translation.distance(cam.translation) < 60. * METRE;
                // сколько прошло с рывка
                let u = if slot.t > 0. { slots::SPIN - slot.t } else { 9. };
                if let Part::Reel(_, j) = part {
                    let stop = 1.2 + 0.6 * j as f32;
                    let roll = u * 15. + j as f32 * 2.3;
                    let (n, slide) = if u < stop { ((roll as usize * 5 + j as usize) % slots::FACES as usize, roll.fract() - 0.5) } else { (slot.reels[j as usize] as usize, 0.) };
                    if let Some(mut a) = art {
                        a.image = scene.kit.faces[n].clone();
                        let c = [Vec3::new(0.75, 0.02, 0.01), Vec3::new(0.80, 0.40, 0.02), Vec3::new(0.03, 0.24, 0.06), Vec3::new(0.45, 0.20, 0.03), Vec3::splat(0.03), Vec3::new(0.03, 0.05, 0.10)][n];
                        a.color = Color::linear_rgba(c.x, c.y, c.z, through(base.translation) * if u < stop { 0.7 } else { 1. });
                    }
                    let turn = Quat::from_mat3(&Mat3::from_cols(Vec3::Y, Vec3::Z, Vec3::X));
                    let p = land::reel(j as usize) - Vec3::Z * slide * 0.06;
                    (base * Transform::from_translation(p * METRE).with_rotation(turn).with_scale(Vec3::new(1., 1. - 0.5 * slide.abs(), 1.)), near)
                } else {
                    let pull = if u < 0.25 { u / 0.25 } else { (1. - (u - 0.25) / 0.45).max(0.) };
                    (base * Transform::from_translation(land::LEVER * METRE).with_rotation(Quat::from_rotation_y(1.5 * smooth(pull))), near)
                }
            }
            Part::Sky => (Transform::from_translation(cam.translation), true),
        };
        *tf = place;
        show.set_if_neq(vis(on));
    }
}

/// На вид не влияют остаток жидкости, патронов, прочность петель и номер рейса.
fn model_key(ware: Ware) -> Ware {
    match ware {
        Ware::Can(_) => Ware::Can(1.),
        Ware::Water(_) => Ware::Water(1.),
        Ware::Door(n, _) => Ware::Door(n, 0.),
        Ware::Gun(gun, _) => Ware::Gun(gun, 0),
        Ware::Case(_, n) => Ware::Case(1, n),
        Ware::Mirror(_) => Ware::Mirror(0),
        other => other,
    }
}

/// Вещи: лежат, катятся, едут в кузове, в руках.
#[allow(clippy::too_many_arguments)]
pub(super) fn things(
    mut commands: Commands,
    (run, sight): (Res<Run>, Res<Sight>),
    mut scene: ResMut<Scene>,
    (mut cast, mut ld): (ResMut<Cast>, ResMut<ArtLoader>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut clays: ResMut<Assets<Clay>>,
    mut q: Query<(&mut Transform, &mut Visibility, Option<&mut Mesh2d>), With<NoFrustumCulling>>,
) {
    let scene = &mut *scene;
    let scope = DespawnOnExit(G);
    if scene.kit.guns.is_empty() {
        let Some(guns) = cast.models.get("guns").cloned() else { return cast.want("guns", &mut ld) };
        let (_, pose) = clay::blank();
        for ink in [false, true] {
            scene.kit.skins.push(clays.add(Clay { buffers: None, tint: LinearRgba::WHITE, light: scene.light, pose: pose.clone(), ink, open: !ink, rally_driver: false }));
        }
        for gun in Weapon::ALL {
            let (mesh, [lo, hi]) = clay::alone(gun, &guns);
            scene.kit.guns.push((gun, meshes.add(mesh), (lo + hi) * 0.5));
        }
    }
    scene.trim_things(&mut commands, run.things.len());
    for (i, t) in run.things.iter().enumerate() {
        let model = model_key(t.ware);
        // При откате предсказанной покупки или удара меняются только затронутые вещи.
        if let Some((shown, parts)) = scene.things.get(i) && *shown == model && (t.bolts <= 0. || parts.len() == 3) {
            continue;
        }
        let kit = &scene.kit;
        let gone = || (Transform::default(), Visibility::Hidden, NoFrustumCulling, scope.clone());
        let mut spawn = |m: &Handle<Mesh>, sheet: &Handle<Sheet3d>| commands.spawn((Mesh2d(m.clone()), MeshMaterial2d(sheet.clone()), gone())).id();
        let all = match model {
            Ware::Can(_) => vec![spawn(&kit.can, &scene.bare)],
            Ware::Water(_) => vec![spawn(&kit.water, &scene.bare)],
            Ware::Jack => vec![spawn(&kit.jack, &scene.bare)],
            Ware::Coins(n) => vec![spawn(&kit.coins[(n.clamp(1, 8) - 1) as usize], &scene.bare)],
            Ware::Ammo => vec![spawn(&kit.ammo, &scene.bare)],
            Ware::Medkit => vec![spawn(&kit.medkit, &scene.bare)],
            Ware::Book => vec![spawn(&kit.book, &scene.bare), spawn(&kit.open, &scene.pages)],
            // на снятом гаек нет, а у донора они с обеих сторон: подойти можно с любой
            Ware::Wheel(Tyre::Whole) if t.bolts > 0. => vec![spawn(&kit.whole, &scene.bare), spawn(&kit.nuts[0], &scene.bare), spawn(&kit.nuts[0], &scene.bare)],
            Ware::Wheel(Tyre::Whole) => vec![spawn(&kit.whole, &scene.bare)],
            Ware::Wheel(Tyre::Flat) => vec![spawn(&kit.flat, &scene.bare), spawn(&kit.rim, &scene.bare)],
            Ware::Wheel(Tyre::Rim) => vec![spawn(&kit.rim, &scene.bare)],
            Ware::Door(k, _) => {
                let mut door = vec![spawn(&kit.doors[k as usize], &scene.paint), spawn(&kit.panes[k as usize], &scene.paint)];
                if k < 2 { door.push(spawn(&kit.mirror, &scene.bare)); }
                door
            }
            Ware::Case(_, n) => vec![spawn(&kit.cases[n as usize - 1], &scene.bare)],
            Ware::Battery | Ware::Hose | Ware::Wires | Ware::Food | Ware::Trinket | Ware::Mirror(_) | Ware::Lid =>
                vec![spawn(&scene.sample(model).expect("модель предмета"), &scene.bare)],
            Ware::Gun(gun, _) => {
                let mesh = kit.guns.iter().find(|g| g.0 == gun).map(|g| g.1.clone()).unwrap_or_default();
                kit.skins.iter().map(|skin| commands.spawn((Mesh2d(mesh.clone()), MeshMaterial2d(skin.clone()), gone())).id()).collect()
            }
        };
        if let Some(old) = scene.things.get_mut(i) {
            for e in std::mem::replace(old, (model, all)).1 { commands.entity(e).despawn(); }
        } else {
            scene.things.push((model, all));
        }
    }
    // чужую книгу видно раскрытой, а на какой странице — знает только тот, кто листает
    if let Some(i) = run.things.iter().find_map(|t| if let (Ware::Book, At::Hands(i)) = (t.ware, t.at) { Some(i as usize) } else { None }) {
        let now = if sight.eyes && sight.who == i { sight.pages.shown(sight.look.x) } else { (1., -1.) };
        if now != scene.kit.leafed {
            scene.kit.leafed = now;
            let _ = meshes.insert(scene.kit.open.id(), manual::book(now.0, now.1).mesh());
        }
    }
    let size = Vec3::splat(METRE / U);
    for (k, (t, (_, all))) in run.things.iter().zip(&scene.things).enumerate() {
        let on_side = Quat::from_rotation_x(FRAC_PI_2);
        // как стоит сама по себе: середина низа в нуле
        let rest = match t.ware {
            Ware::Wheel(_) if t.bolts > 0. => Transform::from_xyz(0., 0., super::van::RIM * METRE).with_scale(size),
            // катится на ребре, остановилось — легло
            Ware::Wheel(_) if t.vel.length() > 0.7 && t.at == At::World => Transform::from_xyz(0., 0., super::van::RIM * METRE).with_rotation(Quat::from_rotation_y(t.roll)).with_scale(size),
            Ware::Wheel(_) => Transform::from_xyz(0., 0., THICK * METRE).with_rotation(on_side).with_scale(size),
            Ware::Door(k, _) => Transform::from_scale(size) * scene.kit.lying[k as usize],
            // Кофр переваливается вокруг середины. У самой земли доворачивается на донышко.
            Ware::Case(..) if t.z > 0. && !t.still && matches!(t.at, At::World | At::Cargo) => {
                let lift = (t.z / 0.22).min(1.);
                let tilt = Quat::from_rotation_y((t.roll * 0.5).sin() * 0.68 * lift) * Quat::from_rotation_x((t.roll * 0.37).sin() * 0.28 * lift);
                let pivot = Vec3::Z * (0.13 * METRE);
                Transform::from_translation(pivot - tilt * pivot).with_rotation(tilt).with_scale(size)
            }
            Ware::Gun(gun, _) => {
                // боком на земле
                let mid = scene.kit.guns.iter().find(|g| g.0 == gun).map_or(Vec3::ZERO, |g| g.2);
                Transform::from_xyz(0., 0., 1.).with_rotation(Quat::from_rotation_y(FRAC_PI_2)).with_scale(Vec3::splat(0.62)) * Transform::from_translation(-mid)
            }
            Ware::Coins(_) => Transform::IDENTITY,
            _ => Transform::from_scale(size),
        };
        let yaw = if matches!(t.ware, Ware::Wheel(_)) && t.vel.length() > 0.7 { t.vel.to_angle() } else { t.yaw };
        let place = match t.at {
            At::World => Some(Transform::from_translation(scene.on(t.pos.extend(t.z))).with_rotation(Quat::from_rotation_z(yaw)) * rest),
            At::Cargo => Some(scene.van.tf * Transform::from_translation(t.pos.extend(super::van::FLOOR + 0.015 + t.z) * METRE).with_rotation(Quat::from_rotation_z(t.yaw)) * rest),
            At::Rack(super::crew::POCKET) => Some(scene.van.tf * Transform::from_translation((super::crew::POCKET_AT - Vec3::Z * 0.11) * METRE) * rest),
            // запаска ходит вместе со створкой
            At::Rack(n) => {
                let (h, (part, out, z)) = (&DOORS[n as usize], super::crew::SPARE_AT);
                let p = Vec3::new(-out, -h.hinge.y * part, z);
                Some(scene.van.tf * Transform::from_translation(h.hinge * METRE).with_rotation(h.turn(scene.van.doors[n as usize])) * Transform::from_translation(p * METRE).with_rotation(Quat::from_rotation_z(FRAC_PI_2)).with_scale(size))
            }
            // в слоте вещь не видна
            At::Hands(i) => scene.held[i as usize].filter(|_| run.crew[i as usize].item == Some(k as u16)).map(|h| match t.ware {
                Ware::Door(k, _) => h * Transform::from_rotation(Quat::from_rotation_y(-FRAC_PI_2)) * Transform::from_scale(size) * scene.kit.lying[k as usize],
                Ware::Wheel(_) => h * Transform::from_scale(size),
                Ware::Book => h * Transform::from_scale(Vec3::splat(METRE)),
                // ствол в лапах рисует сама фигура
                Ware::Gun(..) => Transform::from_scale(Vec3::ZERO),
                _ => h * rest,
            }),
            At::Gone => None,
        };
        for (n, &e) in all.iter().enumerate() {
            let nuts = t.ware == Ware::Wheel(Tyre::Whole) && n > 0;
            let place = match t.ware {
                // У оторванной двери остаётся своё, по-прежнему отрегулированное зеркало.
                Ware::Door(k, _) if n == 2 => place.zip(super::cabin_view::mirror(t.mirror, k as usize, 0.)).map(|(door, mirror)| door * mirror),
                _ => place,
            };
            let shape = match t.ware {
                Ware::Book => (n == 1) == matches!(t.at, At::Hands(_)),
                _ => !nuts || t.bolts > 0.,
            };
            if let Ok((mut tf, mut vis, mesh)) = q.get_mut(e) {
                vis.set_if_neq(if shape && place.is_some_and(|p| p.scale.x > 0.) { Visibility::Visible } else { Visibility::Hidden });
                if let Some(mut m) = mesh.filter(|_| nuts) {
                    m.set_if_neq(Mesh2d(scene.kit.nuts[turns(t.bolts)].clone()));
                }
                if let Some(p) = place {
                    *tf = if nuts { p * Transform::from_rotation(Quat::from_rotation_z(PI * (n - 1) as f32)) } else { p };
                }
            }
        }
    }
}

/// Что летит само, пока едем: пыль и грязь из-под колёс, пар, дым, искры от голого диска, песок перед бурей.
pub(super) fn trail(time: Res<Time>, prefs: Res<crate::settings::Settings>, run: Res<Run>, mut scene: ResMut<Scene>, mut left: Local<[f32; 9]>) {
    let dt = time.delta_secs();
    let many = [0.35, 0.7, 1.][prefs.effects() as usize];
    let scene = &mut *scene;
    let (v, s) = (&run.van, scene.van.clone());
    // сколько штук за кадр при `rate` в секунду
    let mut due = |k: usize, rate: f32| {
        left[k] += rate * many * dt;
        let n = left[k] as usize;
        left[k] -= n as f32;
        n
    };
    let nose = Vec2::from_angle(s.yaw);
    let fast = (s.speed / 9.).min(1.3);
    for w in 0..4 {
        let hub = v.out(Van::hub(w).extend(0.));
        let ground = run.road.find(hub.truncate()).ground;
        let slip = v.wheels[w].spin;
        let back = (-nose * (0.15 * s.speed + slip * 3.)).extend(0.5 + slip);
        match ground {
            Soil::Mud(deep) => {
                for _ in 0..due(w, (18. * fast + 45. * slip) * (0.3 + deep)) {
                    let at = hub + Vec3::Z * 0.12 - (nose * 0.25).extend(0.);
                    let up = 1.2 + 2.6 * (fast + slip);
                    scene.drops(at, back * 1.4 + Vec3::Z * up + (nose * s.along * 0.5).extend(0.), 1, Vec3::new(0.115, 0.068, 0.036));
                }
            }
            Soil::Water(deep) => {
                for _ in 0..due(w, 40. * fast * (0.4 + deep)) {
                    let side = nose.perp() * Van::hub(w).y.signum();
                    scene.drops(hub + Vec3::Z * 0.4, (side * 2.4 * fast + nose * s.along * 0.6).extend(2.6 * fast), 1, Vec3::new(0.33, 0.36, 0.38));
                }
            }
            Soil::Asphalt => {
                if v.wheels[w].tyre == Some(Tyre::Rim) && s.speed > 0.6 {
                    let n = due(w, 60. * fast);
                    scene.sparks(hub + Vec3::Z * 0.02 - (nose * 0.1).extend(0.), (-nose * 1.5).extend(1.2), n);
                }
            }
            _ => {
                let n = due(w, 15. * fast * fast);
                scene.dust(hub + Vec3::Z * 0.12, back, n, 0.7, Vec3::new(0.36, 0.27, 0.18));
            }
        }
    }
    // мотор: выхлоп, пар, дым
    if v.on {
        for _ in 0..due(4, 7. + 9. * v.gas.abs()) {
            let at = v.out(Vec3::new(-2.1, -0.55, 0.32));
            let vel = (v.vel * 0.7 - nose * 0.9).extend(0.25);
            scene.throw(Mote::Puff, at, vel, 0.9, Vec2::new(0.12, 0.6), Vec3::splat(0.30), 0.16);
        }
    }
    let hot = ((v.heat - super::van::STEAM * 0.55) / (super::van::STEAM * 0.45)).clamp(0., 1.2);
    if hot > 0. || v.lock > 0. {
        let k = hot.max((v.lock / 30.).min(1.));
        for _ in 0..due(5, 26. * k) {
            let p = if v.hood > 0.15 { RADIATOR } else { Vec3::new(1.95, (scene.roll() - 0.5) * 1.1, 1.02) };
            let at = v.out(p);
            let up = 1.1 + 1.4 * scene.roll();
            scene.throw(Mote::Puff, at, (v.vel * 0.45).extend(up), 1.5, Vec2::new(0.22, 1.5), Vec3::splat(0.85), 0.36 * k.min(1.));
        }
    }
    if v.health < 45. && (v.on || v.health <= 0.) {
        let k = 1. - v.health / 45.;
        for _ in 0..due(6, 6. + 22. * k) {
            let y = (scene.roll() - 0.5) * 1.2;
            let at = v.out(Vec3::new(1.7, y, 1.05));
            scene.throw(Mote::Puff, at, (v.vel * 0.5).extend(1.4), 1.8, Vec2::new(0.25, 1.9), Vec3::splat(0.05), 0.3 + 0.4 * k);
        }
        if v.health < 20. {
            for _ in 0..due(7, 26.) {
                let y = (scene.roll() - 0.5) * 1.1;
                let at = v.out(Vec3::new(1.75, y, 1.0));
                scene.throw(Mote::Spark, at, (v.vel * 0.9).extend(1.6), 0.35, Vec2::new(0.16, 0.03), Vec3::new(5., 1.7, 0.3), 0.9);
            }
        }
    }
    // песок летит впереди бури и обгоняет машину
    let near = ((240. - run.gap()) / 240.).clamp(0., 1.);
    if near > 0. && !hall::Yard::finish(&run.road).crossed(v.pos) {
        for _ in 0..due(8, 70. * near * near) {
            let (x, y, z) = (scene.any(-16., 10.), scene.any(-13., 13.), scene.any(0.1, 4.5));
            let at = v.pos + nose * x + nose.perp() * y;
            let z = z + scene.road.up(at);
            let vel = Vec3::new(19. + 8. * scene.roll(), scene.any(-2.5, 2.5), scene.any(-0.6, 1.4));
            if scene.roll() > 0.45 {
                scene.throw(Mote::Puff, at.extend(z), vel, 0.8, Vec2::new(0.5, 1.8), Vec3::new(0.30, 0.19, 0.11), 0.15 + 0.2 * near);
            } else {
                scene.throw(Mote::Chip, at.extend(z), vel, 1., Vec2::splat(0.045), Vec3::new(0.20, 0.13, 0.06), 1.);
            }
        }
    }
    // струя из канистры
    if run.stream.0 > 0. {
        for (i, m) in run.crew.iter().enumerate().filter(|(_, m)| m.on) {
            let Some(goal) = (match m.grip {
                Some(Hold::Filler) => Some(NECK),
                Some(Hold::Radiator) => Some(RADIATOR),
                _ => None,
            }) else { continue };
            let Some(h) = scene.held[i] else { continue };
            // мимо — льётся по борту
            let miss = if run.stream.1 { Vec3::ZERO } else { Vec3::new(-0.05, 0.1 * goal.y.signum(), -0.35) };
            let spout = if goal == NECK { props::SPOUT } else { props::BOTTLE_NECK };
            let from = (h.transform_point(spout * METRE) + scene.origin.extend(0.)) / METRE;
            let to = v.out(goal + miss);
            let water = m.grip == Some(Hold::Radiator);
            let c = if water { Vec3::new(0.45, 0.52, 0.56) } else { Vec3::new(0.52, 0.40, 0.16) };
            for k in 0..3 {
                let t = 0.24;
                let vel = (to - from) / t + Vec3::Z * 4.9 * t + v.vel.extend(0.);
                scene.throw(Mote::Drop, from + vel * (k as f32 * 0.005), vel, t, Vec2::splat(0.035), c, 0.9);
            }
        }
    }
}

/// Частицы на экран.
pub(super) fn specks(time: Res<Time>, sight: Res<Sight>, run: Res<Run>, mut scene: ResMut<Scene>, mut q: Query<(&mut Transform, &mut Visibility, &mut Sprite), With<NoFrustumCulling>>) {
    let dt = time.delta_secs().min(0.05);
    let scene = &mut *scene;
    let wind = Vec3::X * if scene.sand > 0. { 16. } else if run.gap() < 260. { 5. } else { 0.8 };
    let road = scene.road.clone();
    scene.motes.retain_mut(|m| {
        m.age += dt;
        m.at += m.vel * dt;
        match m.kind {
            Mote::Puff => m.vel += (wind - m.vel) * (1. - (-2.2 * dt).exp()),
            Mote::Drop => m.vel.z -= 9.8 * dt,
            Mote::Chip => {
                m.vel.z -= 9.8 * dt;
                m.vel *= 1. - 0.6 * dt;
            }
            Mote::Spark => m.vel.z -= if m.vel.length_squared() > 1e4 { 0. } else { 7. * dt },
        }
        if m.kind != Mote::Puff && m.at.z < road.up(m.at.truncate()) + 0.02 {
            m.at.z = road.up(m.at.truncate()) + 0.02;
            m.vel = m.vel * Vec3::new(0.5, 0.5, -0.3);
            if m.kind == Mote::Drop {
                m.life = m.life.min(m.age + 0.05);
            }
        }
        m.age < m.life
    });
    let cam = sight.cam;
    let all: Vec<Speck> = scene.motes.clone();
    for (i, &e) in scene.specks.iter().enumerate() {
        let Ok((mut tf, mut vis, mut art)) = q.get_mut(e) else { continue };
        let Some(m) = all.get(i) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let k = m.age / m.life;
        let at = scene.world(m.at);
        let away = at.distance(cam.translation) / METRE;
        let r = m.size.x + (m.size.y - m.size.x) * k.sqrt();
        // вплотную к глазам клуб не закрывает экран
        let fade = ((away - 0.35) / 1.1).clamp(0., 1.) * through(scene.light.sand, cam.translation, at);
        let alpha = m.alpha * fade * if m.kind == Mote::Puff { (1. - k) * (k * 9.).min(1.) } else { ((1. - k) * 5.).min(1.) };
        let see = (cam.translation - at).normalize_or(Vec3::Z);
        let (turn, size) = if matches!(m.kind, Mote::Spark | Mote::Drop) {
            let way = m.vel.normalize_or(Vec3::Z);
            let n = (see - way * see.dot(way)).normalize_or(way.any_orthonormal_vector());
            // след вытянут на столько, сколько пролетает за сотую долю секунды
            let long = r + m.vel.length() * if m.kind == Mote::Spark { 0.016 } else { 0.008 };
            (Quat::from_mat3(&Mat3::from_cols(way, n.cross(way), n)), Vec2::new(long, r))
        } else {
            (crate::space::face(&cam, 1.) * Quat::from_rotation_z(m.spin * (1. + m.age)), Vec2::splat(r))
        };
        let c = if m.kind == Mote::Spark { m.color } else { m.color * scene.lit(m.at) * 1.7 };
        *tf = Transform::from_translation(at).with_rotation(turn);
        art.custom_size = Some(size * METRE);
        art.color = Color::linear_rgba(c.x, c.y, c.z, alpha);
        vis.set_if_neq(if alpha > 0.004 { Visibility::Visible } else { Visibility::Hidden });
    }
}

impl Scene {
    /// Витрина казино использует те же модели, что и кузов или лапы.
    pub(super) fn sample(&self, w: Ware) -> Option<Handle<Mesh>> {
        let kit = &self.kit;
        Some(match w {
            Ware::Can(_) => kit.can.clone(),
            Ware::Water(_) => kit.water.clone(),
            Ware::Jack => kit.jack.clone(),
            Ware::Medkit => kit.medkit.clone(),
            Ware::Ammo => kit.ammo.clone(),
            Ware::Wheel(_) => kit.whole.clone(),
            Ware::Door(n, _) => kit.doors[n as usize].clone(),
            _ => kit.stock.iter().find(|(ware, _)| *ware == w)?.1.clone(),
        })
    }

    pub(super) fn showroom_gun(&self, gun: Weapon) -> Option<(Handle<Mesh>, Handle<Clay>, Vec3)> {
        let (_, mesh, center) = self.kit.guns.iter().find(|g| g.0 == gun)?;
        Some((mesh.clone(), self.kit.skins.first()?.clone(), *center))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrected_purchases_replace_the_mesh_but_consuming_supplies_does_not() {
        assert_ne!(model_key(Ware::Battery), model_key(Ware::Wires));
        assert_ne!(model_key(Ware::Door(0, 0.)), model_key(Ware::Door(2, 0.)));
        assert_ne!(model_key(Ware::Case(1, 1)), model_key(Ware::Case(1, 2)));
        assert_eq!(model_key(Ware::Case(1, 1)), model_key(Ware::Case(2, 1)));
        assert_eq!(model_key(Ware::Can(0.3)), model_key(Ware::Can(1.)));
        assert_eq!(model_key(Ware::Gun(Weapon::Pistol, 8)), model_key(Ware::Gun(Weapon::Pistol, 4)));
    }

    /// Чистое стекло прозрачно, заляпанное закрывает почти всё, и между ними — постепенно.
    #[test]
    fn mud_covers_the_glass_gradually() {
        let share = |k: f32| {
            let n = (0..MUD.0 * MUD.1).map(|i| splat((i % MUD.0) as f32, (i / MUD.0) as f32, k)).sum::<f32>();
            n / (MUD.0 * MUD.1) as f32
        };
        let all: Vec<f32> = [0., 0.25, 0.5, 0.75, 1.].map(share).into();
        println!("закрыто: {all:?}");
        assert!(all[0] < 0.02 && all[4] > 0.9 && all.windows(2).all(|w| w[1] > w[0] + 0.05));
    }
}
