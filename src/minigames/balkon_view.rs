//! Картинка «Балкона»: двор в объёме, три камеры (с балкона, из-за спины бегуна и его глазами), прицел мышью.
use super::*;
use crate::{
    effects::{Held, NONE},
    emote::Gesture,
    effects_view::{self, Glows, Hook, lids},
    art::{self, Art, ArtLoader, CHARACTERS, FOOT, HATS, Sheet},
    clay::{self, Clay, Hands, Model, Pose, Sway, Trick, doll::{Blow, Doll}},
    flow::AppState,
    minigames::{
        glide::view::Flight,
        moves::{Act, Moves, cadence, stance},
        on_screen,
        paintball::{DOWN, PITCH, view::Stride},
        tricks::Flair,
    },
    net::LocalInput,
    palette,
    space::{self, Cut, Depth3d, Eyes, Inside, Lay, Light, Shape, Sheet3d, Wires, mark},
    ui::Modal,
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    input::mouse::{AccumulatedMouseMotion, MouseWheel},
    window::{CursorOptions, PrimaryWindow},
};
use std::{
    collections::HashMap,
    f32::consts::{FRAC_PI_2, PI, TAU},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
};

/// Вырезки листа `balkon.webp`.
#[path = "balkon_art.rs"]
pub(crate) mod leaf;

/// Куда падают тени, на единицу высоты.
pub(in crate::minigames) const SUN: Vec2 = Vec2::new(0.72, -0.55);
/// Фонари вплотную к забору: на дороге в них не упираются.
const LAMPS: [Vec2; 4] = [Vec2::new(-139., 110.), Vec2::new(139., 210.), Vec2::new(-139., 340.), Vec2::new(139., 40.)];

/// Точки опоры кистей в мире уже с учётом качания и сглаживания картинки.
#[derive(Component, Clone, Default)]
pub(crate) struct HandTargets(pub Option<[Vec3; 2]>);

/// Взгляд этого экрана: на игру не влияет.
#[derive(Resource, Clone, Default)]
struct Sight {
    input: Vec2,
    /// Прицел у глаза; насколько винтовка уже вскинута (`lift`).
    zoom: bool,
    near: f32,
    cursor: Option<Vec2>,
    /// Где камера сейчас: глаз, точка взгляда, угол.
    cam: Option<(Vec3, Vec3, f32)>,
    /// Бегун из глаз: поворот (π/2 — к дому) и наклон головы, на какой высоте глаза, чьи они; мышь заперта в окне.
    look: Vec2,
    tall: f32,
    eyes: Option<usize>,
    held: bool,
    stride: Stride,
}

impl Sight {
    fn move_cursor(&mut self, p: Vec2, prefs: &crate::settings::Settings, filter: &mut Vec2, dt: f32) {
        use crate::settings::Opt;
        let prev = self.cursor.replace(p).unwrap_or(Vec2::splat(0.5));
        let speed = prefs.zoom_speed(self.near, true);
        // Мышь не заперта. При сниженной чувствительности добираем недостающий ход к краям окна.
        let gain = prefs.factor(Opt::Sense) * prefs.factor(Opt::Horizontal) * speed;
        let edge = 1. / gain.min(1.);
        let horizontal = |p: Vec2| {
            let x = 2. * p.x - 1.;
            x * 1f32.lerp(edge, smooth(x.abs()))
        };
        let delta = Vec2::new(horizontal(p) - horizontal(prev), 2. * (prev.y - p.y));
        self.input += prefs.motion(delta * speed, filter, dt);
    }

    /// В центре оставляем мелкий шаг для дальних целей, к краям плавно ускоряем поворот.
    fn aim(&self) -> Vec2 {
        let x = self.input.x;
        Vec2::new(x * (FINE_YAW / YAW).lerp(1., smooth(x * x)), self.input.y)
    }
}

/// Лицом к балкону.
const AHEAD: Vec2 = Vec2::new(FRAC_PI_2, 0.08);

/// Игра с лепными чушпанами: что о каждом нужно знать, чтобы одеть его (`dress`) и двигать (`act`).
pub(crate) trait Stage: Resource {
    const GAME: Game;
    /// Когда убрать фигуры: по умолчанию — вместе с игрой.
    fn scope(&self) -> impl Bundle + Clone {
        DespawnOnExit(Self::GAME)
    }
    fn light(&self) -> Light {
        Light::default()
    }
    fn rally_driver(&self) -> bool {
        false
    }
    fn armed(&self, i: usize) -> bool;
    fn weapon(&self, i: usize) -> Option<Weapon> {
        self.armed(i).then_some(Weapon::Rifle)
    }
    /// Всё, что при нём, включая оружие в лапах.
    fn inventory(&self, i: usize) -> [Option<Weapon>; 3] {
        [self.weapon(i), None, None]
    }
    fn flight(&self, _i: usize) -> Option<Flight> {
        None
    }
    /// Несёт что-то без ствола: из какого движения и мига взять лапы выше пояса.
    fn carries(&self, _i: usize) -> Option<(usize, f32)> {
        None
    }
    /// Поворот плеча при броске и доля возврата к обычной походке.
    fn throw_arm(&self, _i: usize) -> (Vec3, f32) {
        (Vec3::ZERO, 0.)
    }
    /// Привязка лап к точкам мира поверх шага и поворота корпуса.
    fn adjust(&self, _i: usize, _model: &Model, _base: &mut Transform, _pose: &mut Pose) {}
    /// Куда целится; `None` — смотрит, куда бежит.
    fn aim(&self, i: usize) -> Option<Vec3>;
    fn vel(&self, i: usize) -> Vec2;
    /// Куда смотрит, пока стоит; ноль — куда смотрел.
    fn face(&self, _i: usize) -> Vec2 {
        Vec2::ZERO
    }
    /// Подкаты, прыжки и наклоны — в играх, где они есть.
    fn moves(&self, _i: usize) -> Option<&Moves> {
        None
    }
    /// В режимах со стрельбой ноги модели следуют за тактом, на котором проверят выстрел.
    fn gait(&self, i: usize) -> Option<Footwork> {
        self.moves(i).filter(|_| matches!(Self::GAME, Game::Paintball | Game::None)).map(|m| m.gait)
    }
    fn low(&self, _i: usize) -> bool {
        false
    }
    /// Какая по счёту фигура у чушпана с номером `id`: в толпе «Двойников» их больше, чем игроков.
    fn figure(&self, id: usize) -> usize {
        id
    }
    /// Чужая личина, чушпан и шапка; `None` — выглядит собой.
    fn guise(&self, _i: usize, _roster: &Roster) -> Option<(usize, usize)> {
        None
    }
    /// Насколько фигура сдвинута от своего места на земле: сидит на табуретке, качается на воде.
    fn lift(&self, _i: usize) -> Vec3 {
        Vec3::ZERO
    }
    /// Убит, и чем его свалило: дальше фигура падает сама (`clay::doll`), обо что — говорит `boxes`.
    /// Оглушённый (`Anim::Fail` или подлянка) обмякает так же и потом встаёт — это во всех играх, просить не нужно.
    fn fallen(&self, _i: usize) -> Option<Blow> {
        None
    }
    fn boxes(&self) -> impl Iterator<Item = [Vec3; 2]> {
        std::iter::empty()
    }
    /// Убитого везёт машина или сносит вода: падает там, где стоял, дальше едет со своим местом.
    fn rides(&self) -> bool {
        false
    }
    fn tint(&self, i: usize) -> LinearRgba;
    /// Что на нём висит: знаки рисует `effects_view`.
    fn held<'a>(&'a self, i: usize, effects: &'a Effects) -> &'a Held {
        effects.of(i)
    }
    /// Прикинулся вещью: какого она размера. Рисует её игра.
    fn thing(&self, _i: usize) -> Option<Vec3> {
        None
    }
    /// Не отличить от соседей: на нём видно, только что лежит и что засекли.
    fn masked(&self, i: usize) -> bool {
        self.thing(i).is_some()
    }
    /// Насколько вскинул ствол на бегу, 0..1.
    fn run(&self, _i: usize) -> f32 {
        0.
    }
    /// На какой высоте лежит ствол, какого бы роста ни был стрелок; `None` — держит в лапах и бегает с ним.
    fn rail(&self) -> Option<f32> {
        None
    }
}

impl Stage for Arena {
    const GAME: Game = G;
    fn armed(&self, i: usize) -> bool {
        i == self.shooter && !self.end.over()
    }
    fn aim(&self, i: usize) -> Option<Vec3> {
        self.armed(i).then(|| aim_dir(self.aim))
    }
    fn vel(&self, i: usize) -> Vec2 {
        self.players[i].vel
    }
    fn gait(&self, i: usize) -> Option<Footwork> {
        (i != self.shooter).then(|| self.players[i].gait)
    }
    fn face(&self, i: usize) -> Vec2 {
        self.players[i].facing.normalize_or(Vec2::Y)
    }
    fn low(&self, i: usize) -> bool {
        self.players[i].low
    }
    fn tint(&self, _: usize) -> LinearRgba {
        LinearRgba::WHITE
    }
    fn rail(&self) -> Option<f32> {
        Some(STOREY.0 + 17.2)
    }
    fn fallen(&self, i: usize) -> Option<Blow> {
        let r = &self.players[i];
        r.out.map(|_| r.blow)
    }
    fn boxes(&self) -> impl Iterator<Item = [Vec3; 2]> {
        solids(&COVERS)
    }
}

/// Кто во что одет (чушпан, шапка, с стволом ли), как движется и где у него дуло.
#[derive(Resource, Clone, Default)]
pub(crate) struct Troupe {
    pub gait: Vec<Gait>,
    /// Его глазами смотрим: вместо фигуры — одни лапы на стволе.
    pub hide: Option<usize>,
    /// В гонке соперники проходят насквозь. Ближние не должны закрывать того, за кем едет камера.
    pub follow: Option<(usize, f32)>,
    pub pilot: Option<Vec3>,
    pub grip: Option<Grip>,
    daze: Daze,
}
/// Оглушили того, чьими глазами смотрим: насколько камера упала (0..1), сколько лежит, вправо или влево и куда толкнули.
#[derive(Clone, Copy, Default)]
struct Daze {
    k: f32,
    t: f32,
    on: bool,
    side: f32,
    way: Vec2,
    floor: f32,
}
impl Daze {
    /// `hit` — лежит ли сейчас: куда толкнуло и на какой высоте пол.
    fn step(&mut self, hit: Option<(Vec2, f32)>, cam: &Transform, dt: f32) {
        let Some((went, floor)) = hit else {
            // встаёт: управление уже есть
            self.on = false;
            self.k = if self.k < 0.01 { 0. } else { self.k * (-9. * dt).exp() };
            return;
        };
        if !self.on {
            let way = went.normalize_or_zero();
            *self = Daze { on: true, way, side: if cam.right().truncate().dot(way) < 0. { -1. } else { 1. }, ..*self };
            self.t = 0.;
        }
        (self.t, self.floor) = (self.t + dt, floor);
        // рухнул, один раз подпрыгнул и дальше лежит неподвижно: качка в глазах укачивает
        let u = self.t / THUMP;
        let to = if u < 1. { u * u } else { 1. - 0.12 * ((u - 1.) * PI).sin().max(0.) * (u < 2.) as u8 as f32 };
        self.k = if u < 1. { self.k.max(to) } else { to };
    }
    /// Камера у самой земли, завалена набок и смотрит чуть вверх, куда бы ни глядел до этого.
    fn drop(&self, cam: &mut Transform) {
        let (k, f) = (self.k, cam.forward());
        let pitch = f.z.clamp(-1., 1.).asin();
        let pitch = pitch + (0.16 - pitch) * k;
        cam.translation = (cam.translation.truncate() + self.way * 4. * k).extend(cam.translation.z.lerp(self.floor + 4.4, k));
        cam.look_to(f.truncate().normalize_or(Vec2::Y).extend(pitch.tan()), Vec3::Z);
        cam.rotate_local_z(-self.side * k * TILT);
    }
}
/// За сколько камера падает на землю.
const THUMP: f32 = 0.28;
/// Насколько она завалена: 24° — видно, что упал, а двор ещё читается.
const TILT: f32 = 0.42;
/// Ствол перед глазами: где стоит и что на нём делают лапы.
#[derive(Clone, Copy)]
pub(crate) struct Grip {
    pub at: Transform,
    pub hands: Hands,
    left: bool,
}
impl Grip {
    pub(crate) fn weapon_transform(&self) -> Transform {
        self.at * Transform::from_translation(-HELD_CENTER)
    }

    /// У оружия свой угол обзора. При вскидке сужаем его до того же окуляра, что и у камеры.
    fn view_scale(&self, fov: f32) -> Vec2 {
        let Some(gun) = self.hands.weapon else { return Vec2::ONE };
        let held = narrow(68_f32.to_radians(), gun, self.hands.ads, self.hands.pull);
        let k = (fov * 0.5).tan() / (held * 0.5).tan();
        Vec2::new(if self.left { -k } else { k }, k)
    }
}
/// От запястья до центра предмета в лапах. К этой точке также привязана петарда.
const HELD_CENTER: Vec3 = Vec3::new(0., 61. / 29.3, 56. / 29.3);

impl Troupe {
    pub fn new(n: usize) -> Self {
        Troupe { gait: vec![default(); n], ..default() }
    }
    pub fn clear_of_camera(&self, i: usize, feet: Vec3, eye: Vec3) -> bool {
        // В полёте соседи по бокам видны и на одной высоте с нами.
        if let Some(p) = self.pilot && self.follow.is_some_and(|(me, _)| me != i) {
            let d = (feet - p).abs();
            return eye.distance(feet) > 44. && (d.x > 34. || d.z > 23. || d.y > 68.);
        }
        let near = self.follow.filter(|&(me, _)| me != i).map_or(9.5, |(_, d)| d);
        eye.distance(feet + Vec3::Z * 13.) > near
    }
    /// Знаки эффектов тех, кого видно со стороны, и всех, кто отражается в зеркале.
    pub fn signs(&self) -> impl Iterator<Item = (Hook, &Glows)> {
        self.gait.iter().flat_map(|g| [g.hook, g.twin.and_then(|t| Some(g.outside.1?.moved(t)))].into_iter().flatten().map(|h| (h, &g.glows)))
    }
    /// То же с предметами жестов.
    pub fn props(&self) -> impl Iterator<Item = crate::emote::props::Prop> {
        self.gait.iter().flat_map(|g| [g.prop, g.twin.and_then(|t| Some(g.outside.0?.moved(t)))]).flatten()
    }
    pub fn nose(&self, i: usize) -> Option<Vec3> {
        self.gait.get(i)?.nose
    }
    /// Насколько низко можно опустить глаза: своими — до самых ног, если они там есть; со стороны и без них — как вверх.
    pub fn floor(&self) -> f32 {
        if self.hide.is_some() { -DOWN } else { -PITCH }
    }
    /// Каким его видно со стороны, даже если смотрим его глазами: отражение в зеркале.
    pub fn seen(&self, i: usize) -> Option<&(Pose, Transform)> {
        self.gait.get(i)?.last.as_ref()
    }
    /// Где лежит (или ещё падает) убитый.
    pub fn corpse(&self, i: usize) -> Option<Vec3> {
        self.gait.get(i).filter(|g| !g.dazed)?.doll.as_ref().map(|d| d.mid())
    }
    /// Над чем тень того, кто стоит в `at`: убитый мог отлететь, а убранный её не бросает.
    pub fn shade(&self, i: usize, at: Vec3) -> Option<Vec3> {
        match self.gait.get(i).filter(|g| !g.dazed).and_then(|g| g.doll.as_ref()) {
            Some(d) => (!d.gone()).then(|| d.mid().with_z(at.z)),
            None => Some(at),
        }
    }
}
pub(crate) type Look = (usize, usize, Option<Weapon>);
#[derive(Clone, Default)]
pub(crate) struct Gait {
    /// Насколько в подкате, нырке, на пузе и в воздухе.
    form: [f32; 4],
    pub nose: Option<Vec3>,
    pub prop: Option<crate::emote::props::Prop>,
    last_gesture: Option<crate::emote::Play>,
    pub kick: f32,
    /// Что лапы делают с оружием, что вышло в этом кадре и сколько раз уже просил покрутить.
    pub flair: Flair,
    pub trick: Trick,
    pub shows: u32,
    pub look: Option<Look>,
    pub inventory: [Option<Weapon>; 3],
    /// Сам и его контур.
    pub skins: [Handle<Clay>; 2],
    /// Вблизи, издали и дальний ворс.
    pub meshes: [Handle<Mesh>; 3],
    pub far: bool,
    pub yaw: Option<f32>,
    at: Vec2,
    anim: Anim,
    t: f32,
    /// Круги шага и часы покоя; доля бега и приседа; толчок — сколько идёт.
    step: f32,
    rest: f32,
    go: f32,
    low: f32,
    push: Option<f32>,
    pub sway: Sway,
    /// Каким его видели в последний раз живым и как быстро он двигался: с этого падает убитый.
    last: Option<(Pose, Transform)>,
    speed: Vec3,
    /// Куда повёрнут таз от груди: идёт боком, а смотрит вперёд.
    hip: f32,
    /// Насколько пустые лапы поднялись к глазам, 0..1: толчок и оружие их убирают.
    bare: f32,
    doll: Option<Box<Doll>>,
    /// Обмяк, но не убит; встаёт — как и где лежал и сколько уже встаёт.
    dazed: bool,
    rise: Option<(Pose, Transform, f32)>,
    /// Точка посередине тела и куда смотрит правый бок: слева направо он одинаковый, так его и отражает зеркало.
    pub half: (Vec3, Vec3),
    /// Что на нём висит и где у него голова, если его видно со стороны.
    glows: Glows,
    hook: Option<Hook>,
    /// Предмет жеста и место знаков, какими их видно со стороны, даже если смотрим его глазами.
    outside: (Option<crate::emote::props::Prop>, Option<Hook>),
    /// Как перенести фигуру за зеркало, если она в нём видна.
    pub twin: Option<Transform>,
}
impl Gait {
    pub(crate) fn shape(&self, fur: bool) -> &Handle<Mesh> {
        &self.meshes[if self.far { 1 + fur as usize } else { 0 }]
    }

    /// Позу — видеокарте, а сетку — по росту на экране; у самой границы она туда-сюда не скачет.
    /// `own` — свои лапы у самых глаз: рукав разрезан, и без изнанки в разрез видна тушь.
    pub(crate) fn show(&self, clays: &mut Assets<Clay>, pose: &Pose, tint: LinearRgba, own: bool) {
        for skin in &self.skins {
            if let Some(c) = clays.get_mut(skin) {
                Clay::animate(c, pose, tint, own);
            }
        }
    }
    fn size(&mut self, tall: f32) {
        self.far = tall < if self.far { FAR * 1.1 } else { FAR };
    }
}
/// Модели и готовые сетки: держим до итогов, чтобы не собирать каждый раунд заново.
#[derive(Resource, Clone, Default)]
pub(crate) struct Cast {
    wait: HashMap<&'static str, Handle<Image>>,
    pub models: HashMap<&'static str, Arc<Model>>,
    meshes: HashMap<(usize, usize, [Option<Weapon>; 3]), [Handle<Mesh>; 3]>,
    pub paws: HashMap<(usize, Option<Weapon>), Handle<Mesh>>,
    /// Туловище без лап, когда их рисует `paws`. Одно для всех видов оружия.
    trunks: HashMap<usize, Handle<Mesh>>,
    /// Тело с лапами по швам или на руле, в машине может быть с оружием.
    pub bodies: HashMap<(usize, Option<Weapon>), Handle<Mesh>>,
    /// Его же лапы отдельно: на бегу поднимаются к глазам.
    limbs: HashMap<usize, Handle<Mesh>>,
    wings: HashMap<usize, Handle<Mesh>>,
}
impl Cast {
    /// Попросить модель `key`: разберёт её `dress`.
    pub fn want(&mut self, key: &'static str, ld: &mut ArtLoader) {
        if !self.models.contains_key(key) {
            self.wait.entry(key).or_insert_with(|| ld.load(&format!("clay/{key}.png"), false));
        }
    }

    pub(crate) fn load_one(&mut self, images: &mut Assets<Image>) -> bool {
        let ready = self.wait.iter().find(|(_, h)| images.get(*h).is_some_and(|i| i.data.is_some())).map(|(k, h)| (*k, h.clone()));
        let Some((key, h)) = ready else { return false };
        let px = images.remove(&h).and_then(|i| i.data).unwrap_or_default();
        self.models.insert(key, Arc::new(Model::new(&px)));
        self.wait.remove(key);
        true
    }
}
/// Чей чушпан и второй ли это слой (тушь или ворс).
#[derive(Component, Clone)]
pub(crate) struct Skin(pub usize, pub bool);
/// Своё тело под глазами.
#[derive(Component, Clone)]
pub(crate) struct Trunk;
/// Листы двора и асфальта: держим от раунда к раунду, иначе следующий начинается без укрытий, пока они грузятся.
#[derive(Resource, Clone)]
pub(in crate::minigames) struct Leaves(pub Handle<Image>, pub Handle<Image>);
impl Leaves {
    pub fn load(ld: &mut ArtLoader) -> Self {
        Leaves(ld.load("balkon.webp", true), ld.load("balkon-asphalt.webp", true))
    }
}
/// Спрайты за бегуном: круг цвета игрока, тень, восклицание.
#[derive(Component, Clone)]
struct Tag(usize, Part);
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Ring,
    Shadow,
    Danger,
}
/// Куда смотрит стрелок: видно всем, кроме него.
#[derive(Component, Clone)]
struct Spot;
#[derive(Component, Clone)]
pub(crate) struct Flash(usize);
/// Лазер от дула до того места, куда целится стрелок, и блик у дула: видно, где он сидит и на кого смотрит.
#[derive(Component, Clone)]
struct Beam;
#[derive(Component, Clone)]
struct Glint;
/// Стрелка над подъездом.
#[derive(Component, Clone)]
struct Here;
#[derive(Component, Clone)]
pub(crate) struct Tracer;
// экран стрелка и полоса двора
#[derive(Component, Clone)]
pub(crate) struct Scope;
#[derive(Component, Clone)]
struct Cross;
#[derive(Component, Clone)]
struct Face(usize);

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Sight>();
    r.res::<Troupe>();
    r.res::<Cast>();
    r.comp::<HandTargets>();
    r.comp::<Skin>();
    r.comp::<Trunk>();
    r.comp::<Tag>();
    r.comp::<Spot>();
    r.comp::<Flash>();
    r.comp::<Beam>();
    r.comp::<Glint>();
    r.comp::<Here>();
    r.comp::<Tracer>();
    r.comp::<Scope>();
    r.comp::<Cross>();
    r.comp::<Face>();
}

pub(super) fn plugin(app: &mut App) {
    // в мире-тени (net::shadow) рисовать нечем
    if app.get_sub_app(bevy::render::RenderApp).is_some() {
        app.add_systems(Update, warm.run_if(in_state(AppState::Menu).and_then(bevy::time::common_conditions::once_after_delay(std::time::Duration::from_millis(1500)))));
    }
    app.add_systems(OnEnter(G), setup)
        .add_systems(OnEnter(AppState::Results), |mut commands: Commands| {
            commands.remove_resource::<Leaves>();
            commands.remove_resource::<Cast>();
        })
        .add_systems(OnExit(G), (space::leave, cleanup))
        .add_systems(PreUpdate, take_aim.after(crate::emote::wheel::choose).run_if(crate::emote::wheel::aiming).run_if(on_screen(G)))
        .add_systems(EachFrame, (camera, stand, hold, dress::<Arena>, act::<Arena>, flash, laser, fly, screen, hitboxes).chain().run_if(on_screen(G)));
}

/// Шейдер двора собираем в меню, а не на первой карточке правил (см. `luzha::view::warm`).
fn warm(mut commands: Commands, art: Res<Art>, mut meshes: ResMut<Assets<Mesh>>, mut sheets: ResMut<Assets<Sheet3d>>, mut depths: ResMut<Assets<Depth3d>>, mut clays: ResMut<Assets<Clay>>) {
    let mut dot = Shape::new(Vec2::ONE);
    dot.quad([Vec3::ZERO; 4], [0.; 4], Vec3::ONE);
    let (dot, image, scope) = (meshes.add(dot.mesh()), art.soft_shadow.clone(), DespawnOnExit(AppState::Menu));
    space::under(&mut commands, (&mut depths, &mut sheets), dot.clone(), Sheet3d::new(image.clone()), (NoFrustumCulling, scope.clone()));
    for lay in [Lay::Cut, Lay::Solid] {
        commands.spawn((Mesh2d(dot.clone()), MeshMaterial2d(sheets.add(Sheet3d { lay, ..Sheet3d::new(image.clone()) })), NoFrustumCulling, scope.clone()));
    }
    let (mesh, pose) = clay::blank();
    let mesh = meshes.add(mesh);
    // последний — полупрозрачный: таким чушпан бывает в «Жигулях»
    for (ink, open, veil) in [(false, false, 1.), (true, false, 1.), (false, true, 1.), (false, false, 0.75)] {
        let skin = clays.add(Clay { buffers: None, tint: LinearRgba::WHITE.with_alpha(veil), light: default(), pose: pose.clone(), ink, open, rally_driver: false });
        commands.spawn((Mesh2d(mesh.clone()), MeshMaterial2d(skin), NoFrustumCulling, scope.clone()));
    }
}

/// Чьими глазами смотрим; в автоигре «меня» нет — глазами первого.
pub(in crate::minigames) fn eyes(roster: &Roster) -> usize {
    roster.me().unwrap_or(0)
}

fn cleanup(mut commands: Commands, mut cursors: Query<&mut CursorOptions>) {
    for mut c in &mut cursors {
        crate::cursor::release(&mut c);
    }
    commands.remove_resource::<Arena>();
}

// ---------------------------------------------------------------- двор

/// Вырезка задом наперёд.
pub(in crate::minigames) fn flip(c: Cut) -> Cut {
    [c[2], c[1], c[0], c[3]]
}
/// Полоса вырезки: доли от левого верха.
pub(crate) fn part(c: Cut, x: (f32, f32), y: (f32, f32)) -> Cut {
    let (w, h) = (c[2] - c[0], c[3] - c[1]);
    [c[0] + w * x.0, c[1] + h * y.0, c[0] + w * x.1, c[1] + h * y.1]
}
/// Перед и зад, бока.
pub(in crate::minigames) fn around(front: Cut, side: Cut) -> [Cut; 4] {
    [front, front, side, side]
}
/// Зерно узора: 0..1, у одного места всегда одно и то же.
pub(in crate::minigames) fn chance(a: usize, b: usize, seed: f32) -> f32 {
    ((a as f32 * 12.98 + b as f32 * 78.23 + seed * 3.7).sin() * 43758.5).rem_euclid(1.)
}

/// Зерно надписей на стенах: каждый раунд своё, у всех за одной игрой общее.
static PAINT: AtomicU32 = AtomicU32::new(0);
/// Перед раундом: стены перекрашены. Ход случайностей не трогает — он общий по сети.
pub(crate) fn repaint(rng: &GameRng) {
    PAINT.store(rng.clone().int(0, 1000) as u32, Relaxed);
}
/// Жребий для надписи: `k` — номер вопроса, место — сколько уже построено.
fn lot(s: &Shape, k: usize) -> f32 {
    chance(s.len() % 997, k, PAINT.load(Relaxed) as f32)
}
/// Надпись на стене `v` (углы — как у `Shape::quad`, рисунок — `wall`): две грани в той же сетке, волосок перед стеной.
fn scrawl(s: &mut Shape, v: [Vec3; 4], wall: Cut, (cut, at): (Cut, Cut), shade: f32) {
    let (x, y) = ((v[1] - v[0]) / (wall[2] - wall[0]), (v[3] - v[0]) / (wall[3] - wall[1]));
    let from = v[0] + y.cross(x).normalize_or_zero() * 0.12;
    let p = |i: usize, j: usize| from + x * at[i] + y * at[j];
    s.quad([p(0, 1), p(2, 1), p(2, 3), p(0, 3)], cut, Vec3::splat(shade));
}
/// Коробка с контуром, у которой перед и зад исписаны — каждый своим или ничем.
pub(in crate::minigames) fn scrawled(s: &mut Shape, at: Vec3, size: Vec3, yaw: f32, faces: [Cut; 4], top: Cut, words: &[(Cut, Cut)]) {
    s.solid(at, size, yaw, faces, Some(top), 1.);
    for (k, side) in [1., -1.].into_iter().enumerate() {
        let Some(&word) = words.get((lot(s, k) * (words.len() + 1) as f32) as usize) else { continue };
        let v = |x: f32, z: f32| at + Vec2::from_angle(yaw).rotate(Vec2::new(x * size.x, -size.y) * 0.5 * side).extend(z * size.z);
        scrawl(s, [v(-1., 1.), v(1., 1.), v(1., 0.), v(-1., 0.)], faces[k], word, 1. - 0.06 * k as f32);
    }
}

/// Высота первого этажа, остальных и карниза.
const STOREY: (f32, f32, f32) = (48.75, 33.05, 15.5);
/// Шаг панели, из которых сложен дом: подъезд с балконами над ним — средняя из каждых трёх.
const PANEL: f32 = 40.;

/// Панелька, `wide` панелей по фасаду. `at` — середина низа.
pub(crate) fn house(s: &mut Shape, at: Vec2, (wide, thick): (usize, f32), yaw: f32, floors: usize, shade: f32) {
    let from = s.len();
    let seed = at.x * 0.37 + at.y * 0.11;
    let turn = Vec2::from_angle(yaw);
    let long = wide as f32 * PANEL;
    let deep = (thick / PANEL).round() as usize;
    // стены: перед, зад, бока; (угол, откуда считать панели, ширина, сколько, яркость)
    let v = |x: f32, y: f32, z: f32| (at + turn.rotate(Vec2::new(x, y))).extend(z);
    let (hx, hy) = (long * 0.5, thick * 0.5);
    // соседние надписи на одном доме не повторяются
    let mut word = (lot(s, 0) * leaf::SAYINGS.len() as f32) as usize;
    let walls = [(Vec2::new(-hx, -hy), Vec2::X, long, wide, 1.), (Vec2::new(hx, hy), -Vec2::X, long, wide, 0.9), (Vec2::new(hx, -hy), Vec2::Y, thick, deep, 0.72), (Vec2::new(-hx, hy), -Vec2::Y, thick, deep, 0.62)];
    for (w, (corner, along, len, n, light)) in walls.into_iter().enumerate() {
        for i in 0..n {
            let (a, b) = (corner + along * len * i as f32 / n as f32, corner + along * len * (i + 1) as f32 / n as f32);
            let face = |z0: f32, h: f32| [v(a.x, a.y, z0 + h), v(b.x, b.y, z0 + h), v(b.x, b.y, z0), v(a.x, a.y, z0)];
            let porch = w == 0 && i % 3 == 1;
            // исписана примерно каждая третья панель, кроме задней стены: её со двора не видно
            let tagged = !porch && w != 1 && lot(s, 1) < 0.36;
            if tagged {
                scrawl(s, face(0., STOREY.0), leaf::GROUND_NET, leaf::SAYINGS[word % leaf::SAYINGS.len()], shade * light);
                word += 1;
            }
            let mut put = |z0: f32, h: f32, cut: Cut| s.quad(face(z0, h), cut, Vec3::splat(shade * light));
            put(0., STOREY.0, if porch { leaf::ENTRY } else if tagged || (i + w) % 3 == 0 { leaf::GROUND_NET } else { leaf::GROUND_LIT });
            for f in 0..floors - 1 {
                let r = chance(i + w * 31, f, seed);
                let cut = match r {
                    // за спиной стрелка горит свет: его силуэт виден
                    _ if porch => if r < 0.3 || (f == 0 && i == wide / 2) { leaf::DOOR_LIT } else { leaf::DOOR_DARK },
                    ..0.4 => leaf::WALL_DARK,
                    ..0.56 => leaf::WALL_BLIND,
                    ..0.72 => leaf::WALL_LIT,
                    ..0.79 => leaf::WALL_CAT,
                    ..0.86 => leaf::WALL_FOIL,
                    ..0.94 => leaf::WALL_TV,
                    _ => leaf::WALL_MAN,
                };
                put(STOREY.0 + STOREY.1 * f as f32, STOREY.1, cut);
            }
            put(STOREY.0 + STOREY.1 * (floors - 1) as f32, STOREY.2, leaf::CORNICE);
        }
    }
    let top = STOREY.0 + STOREY.1 * (floors - 1) as f32 + STOREY.2;
    s.quad([v(-hx, hy, top), v(hx, hy, top), v(hx, -hy, top), v(-hx, -hy, top)], leaf::ROOF, Vec3::splat(shade));
    s.mark(from, mark::HOUSE);
}

/// Дерево: ствол и крона из рваных шаров.
pub(crate) fn tree(s: &mut Shape, at: Vec2, h: f32, seed: f32, belts: usize) {
    let color = [Vec3::new(0.62, 0.50, 0.25), Vec3::new(0.50, 0.55, 0.29), Vec3::new(0.70, 0.44, 0.20)][(seed.abs() * 3.) as usize % 3];
    for (x, y, z, r) in [(0., 0., 0.62, 0.30), (-0.22, 0.06, 0.50, 0.22), (0.23, -0.05, 0.52, 0.23), (0.05, 0.12, 0.84, 0.20), (-0.02, -0.2, 0.46, 0.2)] {
        let to = at + Vec2::from_angle(seed).rotate(Vec2::new(x, y)) * h;
        s.puff(to.extend(z * h), Vec3::new(1., 1., 0.86) * r * h, seed + z * 9., leaf::CROWN, color * (0.8 + z * 0.35), belts);
    }
    s.puff(at.extend(h * 0.15), Vec3::new(0.035, 0.035, 0.22) * h, seed, leaf::CROWN, Vec3::new(0.34, 0.26, 0.2), belts);
}

/// Машина на улице за окнами подвала.
pub(crate) fn passing_car() -> Shape {
    let mut s = Shape::new(leaf::LEAF);
    cover(&mut s, Prop::Car, Vec2::ZERO);
    s
}

/// Укрытие: габариты — как в правилах (`Prop::size`), форма — своя.
pub(in crate::minigames) fn cover(s: &mut Shape, p: Prop, at: Vec2) {
    let size = p.size();
    let from = s.len();
    let v = |x: f32, y: f32, z: f32| (at + Vec2::new(x, y)).extend(z);
    match p {
        Prop::Container => scrawled(s, v(0., 0., 0.), size, 0., around(leaf::BOX_SIDE, leaf::BOX_END), leaf::BOX_TOP, &leaf::BOX_SAYINGS),
        Prop::Blocks => s.solid(v(0., 0., 0.), size, 0., around(leaf::BLOCK_SIDE, leaf::BLOCK_END), Some(leaf::BLOCK_TOP), 1.),
        Prop::Cabinet => s.solid(v(0., 0., 0.), size, 0., around(leaf::CABINET, leaf::CABINET_SIDE), Some(leaf::CABINET_TOP), 1.),
        // каждый ящик отдельно; высокие — это два, один на другом
        Prop::Crates => {
            for (i, b) in p.boxes().iter().enumerate() {
                let box_ = Vec3::new(b[1] - b[0], b[3] - b[2], b[5] - b[4]);
                let n = (box_.z / box_.x).round().max(1.);
                for k in 0..n as usize {
                    let face = [leaf::CRATE_X, leaf::CRATE_UP, leaf::CRATE_Z][(i + k) % 3];
                    let z = b[4] + box_.z * k as f32 / n;
                    s.solid(v((b[0] + b[1]) * 0.5, (b[2] + b[3]) * 0.5, z), box_ / Vec3::new(1., 1., n), 0., around(face, leaf::CRATE_Z), Some(leaf::CRATE_Z), 1.);
                }
            }
        }
        // три бака, средний без крышки
        Prop::Bins => {
            let w = size.x / 3. - 0.5;
            for (i, x) in [-1., 0., 1.].into_iter().enumerate() {
                let x = x * size.x / 3.;
                let open = i == 1;
                let h = if open { size.z - 1.2 } else { size.z - 3.2 };
                s.solid(v(x, 0., 0.), Vec3::new(w, size.y - 0.8, h), 0., [leaf::BIN_FRONT; 4], Some(leaf::BIN_OPEN), 1.);
                if !open {
                    s.solid(v(x, 0., h), Vec3::new(w + 0.4, size.y, 3.2), 0., [part(leaf::BIN_LID, (0., 1.), (0.55, 1.)); 4], Some(leaf::BIN_LID), 1.);
                }
            }
        }
        // двускатные крыши
        Prop::Garage => {
            for (x, w, gate) in [(-15.6, 33., leaf::GATE_RED), (17., 30., leaf::GATE_BLUE)] {
                let from = s.len();
                let (h, top, d) = (21., size.z + 1.5, size.y * 0.5);
                s.block(v(x, 0., 0.), Vec3::new(w, size.y, h), 0., around(gate, leaf::TIN), None, 1.);
                for y in [-d, d] {
                    s.quad([v(x, y, top), v(x, y, top), v(x + w * 0.5, y, h), v(x - w * 0.5, y, h)], leaf::GABLE, Vec3::splat(0.95));
                }
                let (e, o) = (w * 0.5 + 1.4, d + 1.6);
                for (side, k) in [(-1., 1.12), (1., 0.9)] {
                    s.quad([v(x, -o, top + 0.5), v(x, o, top + 0.5), v(x + side * e, o, h - 0.9), v(x + side * e, -o, h - 0.9)], leaf::TIN_ROOF, Vec3::splat(k));
                }
                s.hull(from);
            }
        }
        Prop::Kiosk => {
            s.solid(v(0., 0., 0.), Vec3::new(size.x, size.y, size.z - 3.), 0., around(leaf::KIOSK_FRONT, leaf::KIOSK_SIDE), None, 1.);
            s.solid(v(0., 0., size.z - 3.), Vec3::new(size.x + 3., size.y + 2., 3.), 0., around(leaf::KIOSK_SIGN, part(leaf::KIOSK_SIGN, (0.72, 1.), (0., 1.))), Some(leaf::ROOF), 1.05);
            // козырёк над витриной с обеих сторон
            for side in [-1., 1.] {
                let (y, out) = (side * size.y * 0.5, side * (size.y * 0.5 + 6.5));
                let x = |k: f32| k * 28. * -side + 0.4;
                s.quad([v(x(-0.6), y, 25.), v(x(1.), y, 25.), v(x(1.), out, 18.), v(x(-0.6), out, 18.)], leaf::AWNING, Vec3::splat(1.12));
            }
        }
        // кузов, кабина с покатыми стёклами, колёса
        Prop::Car => {
            let (hx, hy) = (size.x * 0.5, size.y * 0.5);
            s.block(v(0., 0., 1.8), Vec3::new(size.x, size.y, 8.), 0., [leaf::CAR_SIDE, flip(leaf::CAR_SIDE), leaf::CAR_TAIL, leaf::CAR_FACE], None, 1.);
            for (x0, x1, c) in [(-hx, -9.5, leaf::CAR_HOOD), (17., hx, flip(leaf::CAR_HOOD))] {
                let (y, z) = (hy, 9.8);
                s.quad([v(x0, y, z), v(x1, y, z), v(x1, -y, z), v(x0, -y, z)], c, Vec3::splat(1.1));
            }
            let (a, b, c, d) = (-11.5, 18.5, -4.5, 13.5);
            let (z0, z1, i) = (9.6, 16.4, hy - 2.4);
            s.quad([v(c, -i, z1), v(d, -i, z1), v(b, -hy, z0), v(a, -hy, z0)], leaf::CAR_WINDOWS, Vec3::splat(1.));
            s.quad([v(d, i, z1), v(c, i, z1), v(a, hy, z0), v(b, hy, z0)], leaf::CAR_WINDOWS, Vec3::splat(0.94));
            s.quad([v(c, i, z1), v(d, i, z1), v(d, -i, z1), v(c, -i, z1)], leaf::CAR_ROOF, Vec3::splat(1.14));
            s.quad([v(c, i, z1), v(c, -i, z1), v(a, -hy, z0), v(a, hy, z0)], leaf::CAR_GLASS, Vec3::splat(1.1));
            s.quad([v(d, -i, z1), v(d, i, z1), v(b, hy, z0), v(b, -hy, z0)], leaf::CAR_GLASS, Vec3::splat(1.1));
            s.hull(from);
            for x in [-17.5, 14.5] {
                for y in [-hy + 0.6, hy - 0.6] {
                    wheel(s, v(x, y, 3.7), 3.7, 2.2);
                }
            }
        }
        // вкопанные шины, крашены через одну
        Prop::Tires => {
            for i in 0..5 {
                let from = s.len();
                tyre(s, v((i as f32 - 2.) * 8.4, 0., 4.2), 8., 2.5, if i % 2 == 0 { leaf::TYRE_PAINT } else { leaf::TYRE });
                s.hull(from);
            }
        }
        Prop::Bus => {
            s.block(v(0., 0., 1.4), Vec3::new(size.x, size.y, size.z - 2.8), 0., [leaf::BUS_SIDE, flip(leaf::BUS_SIDE), leaf::BUS_TAIL, leaf::BUS_FACE], None, 1.);
            // скруглённая крыша
            let (hx, hy, z) = (size.x * 0.5, size.y * 0.5, size.z - 1.4);
            s.quad([v(-hx + 1.6, hy - 2.4, z + 2.), v(hx - 1.6, hy - 2.4, z + 2.), v(hx - 1.6, -hy + 2.4, z + 2.), v(-hx + 1.6, -hy + 2.4, z + 2.)], leaf::BUS_ROOF, Vec3::splat(1.14));
            let rim = part(leaf::BUS_ROOF, (0.02, 0.98), (0.84, 0.97));
            for k in [-1., 1.] {
                s.quad([v(-hx + 1.6, k * (hy - 2.4), z + 2.), v(hx - 1.6, k * (hy - 2.4), z + 2.), v(hx, k * hy, z), v(-hx, k * hy, z)], rim, Vec3::splat(1.05));
                s.quad([v(k * (hx - 1.6), -hy + 2.4, z + 2.), v(k * (hx - 1.6), hy - 2.4, z + 2.), v(k * hx, hy, z), v(k * hx, -hy, z)], rim, Vec3::splat(0.8));
            }
            s.hull(from);
            for x in [-17., 20.5] {
                for y in [-hy + 0.4, hy - 0.4] {
                    wheel(s, v(x, y, 4.), 4., 2.2);
                }
            }
        }
        Prop::Carpet => s.board(v(0., 0., 0.), size, 0., leaf::CARPET, 1.),
    }
}

/// Нарисованное укрытие для теста: треугольники и дырки в их рисунке.
#[cfg(test)]
pub(super) struct Drawn(Vec<([Vec3; 3], [Vec2; 3])>, Image);

#[cfg(test)]
impl Drawn {
    pub fn new(p: Prop, at: Vec2) -> Self {
        let mut s = Shape::new(leaf::LEAF);
        cover(&mut s, p, at);
        let kind = bevy::image::ImageType::Extension("webp");
        let img = Image::from_buffer(art::file("balkon.webp"), kind, default(), true, default(), bevy::asset::RenderAssetUsages::MAIN_WORLD).unwrap();
        Drawn(s.triangles(), img)
    }

    pub fn hit(&self, from: Vec3, dir: Vec3) -> bool {
        self.0.iter().any(|(v, uv)| {
            let (a, b) = (v[1] - v[0], v[2] - v[0]);
            let q = dir.cross(b);
            let det = a.dot(q);
            if det.abs() < 1e-9 {
                return false;
            }
            let t = from - v[0];
            let (x, r) = (t.dot(q) / det, t.cross(a));
            let y = dir.dot(r) / det;
            if x < 0. || y < 0. || x + y > 1. || b.dot(r) / det < 0. {
                return false;
            }
            let p = (uv[0] + (uv[1] - uv[0]) * x + (uv[2] - uv[0]) * y) * leaf::LEAF;
            self.1.get_color_at((p.x as u32).min(self.1.width() - 1), (p.y as u32).min(self.1.height() - 1)).is_ok_and(|c| c.alpha() > 0.5)
        })
    }

    /// Углы того, что стоит ниже пояса.
    pub fn foot(&self) -> (Vec2, Vec2) {
        let low = self.0.iter().filter(|t| t.0.iter().any(|p| p.z < 8.)).flat_map(|t| t.0).map(|p| p.truncate());
        low.fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(a, b), p| (a.min(p), b.max(p)))
    }
}

/// Живая изгородь: спереди и сзади рисунок с рваным верхом, между ними листва, которую видно с балкона.
pub(in crate::minigames) fn hedge(s: &mut Shape, at: Vec3, size: Vec3, yaw: f32) {
    let core = part(leaf::HEDGE, (0.06, 0.94), (0.3, 0.62));
    s.block(at, size * Vec3::new(0.97, 0.9, 0.82), yaw, [core; 4], Some(core), 1.05);
    for y in [-0.5, 0.5] {
        s.board(at + Vec2::from_angle(yaw).rotate(Vec2::Y * y * size.y).extend(0.), size.with_y(0.5), yaw, leaf::HEDGE, 1.05);
    }
}

/// Колесо с диском, ось вдоль y.
fn wheel(s: &mut Shape, at: Vec3, r: f32, half: f32) {
    let hub = leaf::HUB;
    let c = Vec2::new(hub[0] + hub[2], hub[1] + hub[3]) * 0.5;
    let out = (hub[2] - hub[0]) * 0.49;
    for k in 0..16 {
        let [a, b] = [k, k + 1].map(|k| Vec2::from_angle(k as f32 / 16. * 2. * PI));
        let p = |d: Vec2, y: f32| at + Vec3::new(d.x * r, y, d.y * r);
        for y in [-half * 0.5, half * 0.5] {
            s.tri([at + Vec3::Y * y, p(a, y), p(b, y)], [c, c + a * Vec2::new(out, -out), c + b * Vec2::new(out, -out)], 1.);
        }
        s.quad([p(a, -half * 0.5), p(b, -half * 0.5), p(b, half * 0.5), p(a, half * 0.5)], part(leaf::TREAD, (0., 0.3), (0., 1.)), Vec3::splat(0.6 + 0.3 * a.y.max(0.)));
    }
}

/// Шина стоймя, ось вдоль y: бублик.
fn tyre(s: &mut Shape, at: Vec3, r: f32, half: f32, side: Cut) {
    const N: usize = 18;
    // поперёк: внутренний край, бок, протектор, бок, внутренний край
    let ring = [(0.56, -0.7, 0.42), (0.72, -1., 0.95), (0.94, -0.8, 1.), (1., 0., 0.8), (0.94, 0.8, 1.), (0.72, 1., 0.95), (0.56, 0.7, 0.42), (0.56, -0.7, 0.42)];
    let dark = Vec2::new(leaf::TYRE[0] + 6., leaf::TYRE[1] + 6.);
    for k in 0..N {
        let [a, b] = [k, k + 1].map(|k| Vec2::from_angle(k as f32 / N as f32 * 2. * PI));
        // внутри темно: шина вкопана
        for y in [-half * 0.55, half * 0.55] {
            let p = |d: Vec2| at + Vec3::new(d.x * r * 0.6, y, d.y * r * 0.6);
            s.tri([at + Vec3::Y * y, p(a), p(b)], [dark; 3], 0.42);
        }
        let from = (k % 6) as f32 / 6.;
        for (i, w) in ring.windows(2).enumerate() {
            let p = |d: Vec2, q: (f32, f32, f32)| at + Vec3::new(d.x * r * q.0, q.1 * half, d.y * r * q.0);
            let light = (0.8 + 0.3 * a.y.max(0.)) * (w[0].2 + w[1].2) * 0.5;
            // протектор: две грани по кругу
            let cut = if i == 2 || i == 3 { part(leaf::TREAD, (from, from + 1. / 6.), (0., 1.)) } else { part(side, (from, from + 1. / 6.), (0., 0.8)) };
            s.quad([p(a, w[0]), p(b, w[0]), p(b, w[1]), p(a, w[1])], cut, Vec3::splat(light));
        }
    }
}

/// Весь двор, кроме асфальта и неба.
fn yard() -> Shape {
    let mut yard = Shape::new(leaf::LEAF);
    let s = &mut yard;
    for (p, at) in COVERS {
        cover(s, p, at);
    }
    house(s, Vec2::new(0., DEEP + 40.), (9, 80.), 0., 5, 1.);
    // балконы: плита, ограждение спереди и с боков; у стрелка — красно-белое
    for (i, x) in [-120., 0., 120.].into_iter().enumerate() {
        for floor in 0..4 {
            let z = STOREY.0 + STOREY.1 * floor as f32;
            let rail = if i == 1 && floor == 0 { leaf::RAIL_NEST } else { [leaf::RAIL_SLATE, leaf::RAIL_BARS, leaf::RAIL_WOOD][(i + floor) % 3] };
            s.solid(Vec3::new(x, DEEP - 7.5, z), Vec3::new(40.3, 15., 2.1), 0., [leaf::SLAB; 4], Some(leaf::SLABS), 1.);
            let edge = part(rail, (0., 1.), (0., 0.07));
            s.block(Vec3::new(x, DEEP - 14.6, z + 1.65), Vec3::new(40.3, 0.8, 15.), 0., [rail; 4], Some(edge), 1.);
            for side in [-20., 20.] {
                s.block(Vec3::new(x + side, DEEP - 7.5, z + 1.65), Vec3::new(15., 0.8, 15.), FRAC_PI_2, [part(rail, (0., 0.375), (0., 1.)); 4], Some(edge), 0.8);
            }
        }
        s.solid(Vec3::new(x, DEEP - 8.5, 39.1), Vec3::new(50.4, 17., 4.5), 0., [leaf::CANOPY; 4], Some(leaf::ROOF), 1.);
    }
    // двор замкнут: дом за спиной старта, дома по бокам, за ними — соседние кварталы, тающие в дымке
    house(s, Vec2::new(0., -250.), (9, 60.), PI, 5, 0.9);
    for side in [-1., 1.] {
        for y in [DEEP - 20., 40., -330.] {
            house(s, Vec2::new(side * 300., y), (9, 60.), -side * FRAC_PI_2, 5, if side < 0. { 0.8 } else { 0.92 });
        }
        house(s, Vec2::new(side * 385., DEEP + 170.), (9, 70.), 0., 9, 0.8);
        house(s, Vec2::new(side * 420., -420.), (9, 70.), PI, 9, 0.8);
        for (x, y, n) in [(560., 330., 9), (600., -60., 12), (150., DEEP + 420., 12), (560., DEEP + 480., 9), (170., -640., 12), (620., -600., 9)] {
            house(s, Vec2::new(side * x, y), (9, 90.), if x > 555. && y < 400. { -side * FRAC_PI_2 } else if y > 0. { 0. } else { PI }, n, 0.8);
        }
        for i in 0..13 {
            let at = Vec3::new(side * (HALF + 12.), -186. + i as f32 * 48., 0.);
            s.solid(at, Vec3::new(48., 3., 21.), FRAC_PI_2, around(leaf::FENCE, part(leaf::FENCE, (0., 0.06), (0., 1.))), Some(part(leaf::FENCE, (0.03, 0.97), (0., 0.06))), 1.);
        }
        // между забором и домом: деревья, кусты, будки
        for (i, y) in [-150., -60., 44., 140., 236., 330., 408.].into_iter().enumerate() {
            tree(s, Vec2::new(side * (182. + (i * 37 % 23) as f32), y + side * 14.), 74. + (i * 29 % 24) as f32, i as f32 * 1.3 + side, 12);
        }
        for y in [0., 96., 290., 372.] {
            hedge(s, Vec3::new(side * 168., y, 0.), Vec3::new(52., 6., 21.), FRAC_PI_2);
        }
        // под окнами подъезда
        hedge(s, Vec3::new(side * 98., DEEP - 12., 0.), Vec3::new(42., 6., 17.), 0.);
        s.board(Vec3::new(side * 40., DEEP - 9., 0.), Vec3::new(20., 4., 11.), 0., leaf::BENCH, 1.05);
    }
    scrawled(s, Vec3::new(-206., 190., 0.), Vec3::new(60., 36., 34.), FRAC_PI_2, around(leaf::BOOTH, part(leaf::BOOTH, (0.4, 1.), (0., 1.))), leaf::ROOF, &leaf::BOOTH_SAYINGS);
    s.solid(Vec3::new(212., 66., 0.), Vec3::new(62., 36., 32.), -FRAC_PI_2, around(leaf::BOILER, part(leaf::BOILER, (0., 0.38), (0., 0.55))), Some(leaf::ROOF), 1.);
    s.solid(Vec3::new(220., 48., 32.), Vec3::new(9., 9., 30.), 0., [leaf::CHIMNEY; 4], None, 1.);
    for at in LAMPS {
        // столб у забора, плафон над двором
        s.board(at.extend(0.), Vec3::new(24., 1.4, 58.), 0., if at.x < 0. { leaf::LAMP } else { flip(leaf::LAMP) }, 1.1);
    }
    // детская площадка за стартом
    for (x, y, w, h, yaw, c) in [(-92., -120., 60., 42., 0.4, leaf::SLIDE), (92., -116., 60., 40., -0.3, leaf::SWING), (-36., -160., 34., 42., 0.1, leaf::ROCKET), (44., -158., 44., 30., -0.1, leaf::MUSHROOM)] {
        s.board(Vec3::new(x, y, 0.), Vec3::new(w, 2., h), yaw, c, 1.1);
    }
    s.board(Vec3::new(0., -104., 0.), Vec3::new(40., 5., 23.), 0., leaf::BENCH, 1.1);
    for x in [-128., 128.] {
        tree(s, Vec2::new(x, -150.), 84., x, 12);
    }
    lawns(s);
    // мел, люки и заплаты на асфальте
    for (at, size, turn, cut) in [
        (Vec2::new(-14., 48.), Vec2::new(18., 48.), 0.06, leaf::HOPSCOTCH),
        (Vec2::new(-106., 118.), Vec2::new(34., 26.), -0.1, leaf::CHALK),
        (Vec2::new(100., 206.), Vec2::new(34., 26.), 0.2, leaf::CHALK),
        (Vec2::new(-46., 306.), Vec2::new(18., 48.), -0.5, leaf::HOPSCOTCH),
        (Vec2::new(92., 88.), Vec2::splat(10.), 0.3, leaf::HATCH),
        (Vec2::new(-12., 194.), Vec2::splat(10.), 0., leaf::HATCH),
        (Vec2::new(50., 326.), Vec2::splat(10.), 0.7, leaf::HATCH),
        (Vec2::new(60., 118.), Vec2::new(46., 30.), 0.2, leaf::PATCH),
        (Vec2::new(-62., 160.), Vec2::new(40., 28.), -0.3, leaf::PATCH),
        (Vec2::new(8., 262.), Vec2::new(52., 28.), 1.5, leaf::PATCH),
    ] {
        let turn = Vec2::from_angle(turn);
        let v = [(-1., 1.), (1., 1.), (1., -1.), (-1., -1.)].map(|(x, y)| (at + turn.rotate(size * 0.5 * Vec2::new(x, y))).extend(0.14));
        s.quad(v, cut, Vec3::ONE);
    }
    yard
}

/// Земля плиткой `tile` одного рисунка.
pub(crate) fn lay(s: &mut Shape, x: (f32, f32), y: (f32, f32), z: f32, cut: Cut, tile: Vec2, shade: f32) {
    let n = Vec2::new((x.1 - x.0) / tile.x, (y.1 - y.0) / tile.y).ceil();
    for (i, j) in (0..n.x as i32).flat_map(|i| (0..n.y as i32).map(move |j| (i, j))) {
        let (a, b) = (x.0 + i as f32 * tile.x, y.0 + j as f32 * tile.y);
        let (c, d) = ((a + tile.x).min(x.1), (b + tile.y).min(y.1));
        // соседние плитки отражены, поэтому швов нет
        let (mut l, mut r) = (cut[0], cut[0] + (cut[2] - cut[0]) * (c - a) / tile.x);
        let (mut t, mut w) = (cut[1], cut[1] + (cut[3] - cut[1]) * (d - b) / tile.y);
        if i % 2 == 1 {
            (l, r) = (cut[2] - (l - cut[0]), cut[2] - (r - cut[0]));
        }
        if j % 2 == 1 {
            (t, w) = (cut[3] - (t - cut[1]), cut[3] - (w - cut[1]));
        }
        s.quad([Vec3::new(a, d, z), Vec3::new(c, d, z), Vec3::new(c, b, z), Vec3::new(a, b, z)], [l, w, r, t], Vec3::splat(shade));
    }
}

/// Земля вокруг асфальта: газоны, плитка у подъезда, бордюры.
fn lawns(s: &mut Shape) {
    let (grass, slabs) = (Vec2::splat(90.), Vec2::new(48., 32.));
    lay(s, (-1100., -HALF - 10.), (-1000., DEEP + 1000.), 0.1, leaf::GRASS, grass, 1.);
    lay(s, (HALF + 10., 1100.), (-1000., DEEP + 1000.), 0.1, leaf::GRASS, grass, 1.);
    lay(s, (-HALF - 10., HALF + 10.), (-1000., -60.), 0.1, leaf::GRASS, grass, 1.);
    lay(s, (-HALF - 10., HALF + 10.), (DEEP - 24., DEEP + 4.), 0.12, leaf::SLABS, slabs, 1.);
    lay(s, (-HALF - 10., HALF + 10.), (-60., -46.), 0.12, leaf::SLABS, slabs, 0.95);
    for y in [DEEP - 24.6, -45.4, -60.6] {
        for i in 0..20 {
            s.block(Vec3::new(-142.5 + i as f32 * 15., y, 0.), Vec3::new(14.7, 1.3, 1.), 0., [leaf::KERB; 4], Some(leaf::KERB), 1.);
        }
    }
}

/// Выстрел: резкий толчок и возврат за 0,2 с независимо от скорострельности.
pub(crate) fn recoil(age: f32) -> f32 {
    (1. - age * 5.).clamp(0., 1.).powi(2)
}

/// Вспышку разворачиваем к камере и привязываем к дулу уже после расчёта позы.
pub(crate) fn flashes(commands: &mut Commands, images: &mut Assets<Image>, scope: impl Bundle + Clone, shooters: impl IntoIterator<Item = usize>) {
    let fire = stamp(images, 96, 96, 255, |p| {
        let a = p.to_angle();
        let r = p.length() * (1. + 0.22 * (7. * a).sin() + 0.13 * (13. * a).cos());
        (1. - r).max(0.).powi(3) * 2.4
    });
    for i in shooters {
        commands.spawn((Flash(i), sprite(&fire, Vec2::ONE, Color::srgb(1., 0.86, 0.57)), Transform::default(), Visibility::Hidden, scope.clone()));
    }
}

pub(crate) fn flash(
    settings: Res<crate::settings::Settings>,
    troupe: Res<Troupe>,
    cams: Query<&Transform, With<Camera2d>>,
    mut fires: Query<(&Flash, &mut Transform, &mut Visibility), Without<Camera2d>>,
) {
    let Ok(cam) = cams.single() else { return };
    for (Flash(i), mut tf, mut vis) in &mut fires {
        let g = troupe.gait.get(*i);
        let nose = g.and_then(|g| Some((g.nose?, g.kick))).filter(|n| n.1 > 0.5 && !settings.dim_flashes());
        vis.set_if_neq(if nose.is_some() { Visibility::Visible } else { Visibility::Hidden });
        if let Some((at, kick)) = nose {
            // в прицеле вспышка прямо перед глазом: мельче, чтобы не закрывала цель
            let k = if troupe.hide == Some(*i) { troupe.grip.map_or(1., |g| g.at.scale.x * (1. - 0.6 * g.hands.ads)) } else { 1. };
            // каждая вспышка повёрнута по-своему
            let spin = Quat::from_rotation_z((at.x * 37. + at.y * 91.) % TAU);
            *tf = Transform::from_translation(at).with_rotation(cam.rotation * spin).with_scale(Vec3::splat(k * 6. * kick));
        }
    }
}

/// С этой доли вскидки глаз уже в трубе драгуновки: ствола не видно, дальше растёт только картинка.
pub(crate) const LENS: f32 = 0.7;
/// Обзор, при котором край трубы на экране (`tube`) ложится точно на край окуляра, и обзор в самой оптике.
const OPTIC: [f32; 2] = [0.67, 0.27];

pub(crate) fn smooth(k: f32) -> f32 {
    let k = k.clamp(0., 1.);
    k * k * (3. - 2. * k)
}

/// Вскидка к глазу, 0..1: пистолет быстрее всех, винтовка с оптикой дольше.
pub(crate) fn lift(ads: &mut f32, on: bool, gun: Weapon, dt: f32) {
    let long = match gun {
        Weapon::Pistol | Weapon::Knife => 0.17,
        Weapon::Ak => 0.24,
        Weapon::Rifle => 0.4,
    };
    let step = dt / long;
    *ads = (*ads + if on { step } else { -step }).clamp(0., 1.);
}

/// Обзор во время вскидки: у пистолета и калаша чуть уже, у драгуновки — оптика; `kick` — отдача, в трубе дёргается картинка.
pub(crate) fn narrow(fov: f32, gun: Weapon, ads: f32, kick: f32) -> f32 {
    match gun {
        Weapon::Knife => fov,
        Weapon::Pistol => fov * (1. - 0.2 * smooth(ads)),
        Weapon::Ak => fov * (1. - 0.35 * smooth(ads)),
        Weapon::Rifle if ads < LENS => fov.lerp(OPTIC[0], smooth(ads / LENS)),
        Weapon::Rifle => OPTIC[0].lerp(OPTIC[1], smooth((ads - LENS) / (1. - LENS))) * (1. + kick * 0.2),
    }
}

/// Как ствол вскидывают к глазу. Глаз и линия прицела — в осях ствола, числа — из `tools/guns.mjs`.
struct Raise {
    /// Где глаз: назад от рукояти и вверх, на оси стекла.
    eye: Vec2,
    /// Чем путь к глазу отличается от прямой: сдвиг и завал на полпути.
    arc: Vec3,
    roll: f32,
    /// Отдача в прицеле: подброс и откат.
    jump: f32,
    back: f32,
}

/// Где глаз, когда целится, — в осях ствола: назад от рукояти и вверх.
pub(crate) fn sight_line(gun: Weapon) -> Vec2 {
    to_eye(gun).eye
}

fn to_eye(gun: Weapon) -> Raise {
    match gun {
        // к груди и вперёд на вытянутых лапах; целится точкой в стекле на затворе
        Weapon::Pistol | Weapon::Knife => Raise { eye: Vec2::new(-9.5, 2.04), arc: Vec3::new(-0.3, -1.1, 1.7), roll: 0.16, jump: 0.11, back: 0.9 },
        // приклад ныряет в плечо
        Weapon::Ak => Raise { eye: Vec2::new(-4.2, 3.18), arc: Vec3::new(0.3, -0.7, 0.6), roll: -0.14, jump: 0.022, back: 0.45 },
        // тяжёлая: снизу вверх, окуляром к глазу
        Weapon::Rifle => Raise { eye: Vec2::new(-4.66, 2.98), arc: Vec3::new(0.5, -1.2, -0.6), roll: -0.24, jump: 0.05, back: 0.6 },
    }
}

/// Труба прицела на весь экран: круг, вокруг темно. Картинка вчетверо шире высоты — закрывает и узкое окно, и широкое.
pub(crate) fn tube(commands: &mut Commands, images: &mut Assets<Image>, scope: impl Bundle) {
    let tube = stamp(images, 1440, 360, 8, |p| {
        let line = if p.abs().min_element() < 0.004 && p.length() > 0.12 { 0.75 } else { 0. };
        ((p.length() - 0.84) * 60.).max(line)
    });
    let wide = Node { position_type: PositionType::Absolute, left: Val::Percent(50.), margin: UiRect::left(Val::Vh(-200.)), width: Val::Vh(400.), height: Val::Vh(100.), ..default() };
    commands.spawn((Scope, ImageNode::new(tube), wide, ZIndex(-2), Visibility::Hidden, scope));
}

/// Стойка от первого лица: ствол справа внизу, чуть завален и дышит. `size` — сколько в мире лепная единица: ближе и мельче —
/// та же картинка, зато в стену не уходит. `step` — покачивание, `drag` — отстал от рывка мыши; на бегу ствол ниже,
/// а вскинут (`Hands::ads`) — прицел точно посередине экрана.
pub(crate) fn aimed(cam: &Transform, view: &Eyes, size: f32, t: f32, hands: Hands, step: Vec2, drag: Vec2) -> Grip {
    // Смотрит под ноги — лапы ближе к глазу и мельче. При вскидке винтовки
    // возвращаем обычное расстояние, иначе ближняя плоскость срежет окуляр.
    let scope = hands.weapon == Some(Weapon::Rifle);
    let raise = smooth(if scope { hands.ads / LENS } else { hands.ads });
    let down = smooth((-cam.forward().z - 0.65) * 5.);
    let near = 1f32.lerp(0.62, if scope { down * (1. - raise) } else { down });
    let size = size * near;
    let (breath, Hands { pull: kick, run, swing, trick, .. }) = ((t * 1.7).sin(), hands);
    let long = matches!(hands.weapon, Some(Weapon::Ak | Weapon::Rifle));
    // короткий пистолет виден почти точно сзади: любой доворот на нём — уже перекос
    let [yaw, pitch, roll] = if long { [0.065, 0.12, -0.06] } else { [-0.06, 0.05, 0.] };
    let aim = Quat::from_euler(EulerRot::YXZ, yaw - drag.x * 0.4, pitch + kick * 0.16 + drag.y * 0.3 + breath * 0.007, roll - step.x * 0.08 + drag.x * 0.3);
    let up = if long {
        Quat::from_euler(EulerRot::YXZ, 0.14, -0.1 - swing * 0.045, -0.14)
    } else {
        Quat::from_euler(EulerRot::YXZ, -0.05 - drag.x * 0.4, -0.06 - swing * 0.05, swing * 0.04)
    };
    // Нож наготове, остриём к середине и вперёд.
    let knife = hands.weapon == Some(Weapon::Knife);
    let (aim, up) = if knife {
        let held = clay::knife_hold(trick.turn) * Quat::from_rotation_x(FRAC_PI_2);
        let sway = Quat::from_euler(EulerRot::YXZ, -drag.x * 0.4, drag.y * 0.3 + breath * 0.012, drag.x * 0.3 - step.x * 0.08);
        (sway * held, sway * Quat::from_euler(EulerRot::YXZ, -0.18 + swing * 0.15, -0.08, 0.15 + swing * 0.23) * held)
    } else {
        (aim, up)
    };
    let mut at = if long {
        Vec3::new(5.15, -5.35 + breath * 0.05, -10.7 + kick * 0.85).lerp(Vec3::new(5.3, -6.1, -10.4 + swing * 0.35), run)
    } else if knife {
        (crate::minigames::tricks::KNIFE + Vec3::new(0.06, 0.09, 0.) * breath)
            .lerp(Vec3::new(5.45 - swing * 0.65, -4.9 - swing * 0.7, -11. + swing * 1.8), run)
    } else {
        Vec3::new(4.9, -4.6 + breath * 0.05, -10.5 + kick * 1.3).lerp(Vec3::new(5.2, -5.4, -10. + swing * 0.6), run)
    } + (step + drag * Vec2::new(3.2, -2.3)).extend(0.);
    let (mut turn, mut shift) = (aim.slerp(up, run), view.hands * Vec3::new(1., 1., -1.) * near);
    if let Some(gun) = hands.weapon.filter(|_| !knife && hands.ads > 0.) {
        let r = to_eye(gun);
        let k = raise;
        // отдача крутит ствол вокруг глаза: стекло подпрыгнуло и вернулось в середину
        let own = Quat::from_euler(EulerRot::YXZ, -drag.x * 0.12, kick * r.jump + drag.y * 0.1, drag.x * 0.1);
        let sight = own * -Vec3::new(0., r.eye.y, -r.eye.x) + (step * 0.06).extend(kick * r.back);
        let mid = (k * PI).sin();
        at = at.lerp(sight, k) + r.arc * mid;
        turn = turn.slerp(own, k) * Quat::from_rotation_z(r.roll * mid);
        shift *= 1. - k;
    }
    at += trick.at;
    if view.left && hands.weapon.is_none() {
        at.x = -at.x;
    }
    if !knife {
        turn *= Quat::from_euler(EulerRot::YXZ, trick.turn.x, trick.turn.y, trick.turn.z);
    }
    // Из осей чушпана (+y вперёд, +z вверх) в оси камеры.
    let at = Transform { translation: at * size + shift, rotation: turn * Quat::from_rotation_x(-FRAC_PI_2), scale: Vec3::splat(size) };
    Grip { at: *cam * at * Transform::from_translation(HELD_CENTER), hands, left: view.left }
}

/// Пустые лапы у нижнего края экрана: стоит — дышат, идёт — машут.
pub(crate) fn bare(cam: &Transform, view: &Eyes, t: f32, stride: &Stride) -> Grip {
    let trick = Trick { at: Vec3::Y * ((t * 1.7).sin() * 0.12 - 1.3 * (1. - stride.go)), ..default() };
    aimed(cam, view, 0.41, 0., Hands { bare: true, swing: stride.hands(0.).1 * 1.8, trick, ..default() }, Vec2::ZERO, Vec2::ZERO)
}

/// Половина и середина света на асфальте.
const LIGHT: (Vec2, Vec2) = (Vec2::new(220., 260.), Vec2::new(0., 220.));

fn light() -> Image {
    let glows = [-120., 0., 120.].map(|x| (Vec2::new(x, DEEP - 28.), 0.5)).into_iter().chain(LAMPS.map(|l| (l + Vec2::new(-6. * l.x.signum(), -4.), 0.42))).chain([(Vec2::new(100., 286.), 0.35)]);
    shades(LIGHT.0, LIGHT.1, 1., COVERS.map(|(c, at)| (at, c.size())), &glows.collect::<Vec<_>>())
}

/// Тени предметов (середина низа и размер) и пятна фонарей (место и сила) одной картинкой: лежит на асфальте.
/// `half` и `mid` — половина и середина куска земли, `grain` — точек картинки на две единицы.
pub(in crate::minigames) fn shades(half: Vec2, mid: Vec2, grain: f32, things: impl IntoIterator<Item = (Vec2, Vec3)>, glows: &[(Vec2, f32)]) -> Image {
    let [w, h] = (half * grain).to_array().map(|v| v as usize);
    let step = half * 2. / Vec2::new(w as f32, h as f32);
    // в тени — если на пути к солнцу предмет: его след, протянутый от низа до тени верхушки
    let mut dark = vec![false; w * h];
    for (at, s) in things {
        for k in 0..=8 {
            let c = at + SUN * s.z * k as f32 / 8. - mid;
            let lo = ((c - s.truncate() * 0.5 + half) / step - 0.5).ceil().max(Vec2::ZERO).as_uvec2();
            let hi = ((c + s.truncate() * 0.5 + half) / step + 0.5).floor().max(Vec2::ZERO).as_uvec2();
            for y in lo.y as usize..(hi.y as usize).min(h) {
                let row = (h - 1 - y) * w;
                let x = (lo.x as usize).min(w)..(hi.x as usize).min(w);
                if !x.is_empty() {
                    dark[row + x.start..row + x.end].fill(true);
                }
            }
        }
    }
    let mut data = Vec::with_capacity(w * h * 4);
    for j in 0..h {
        for i in 0..w {
            let p = mid + half * Vec2::new((i as f32 + 0.5) / w as f32 * 2. - 1., 1. - (j as f32 + 0.5) / h as f32 * 2.);
            let dark = dark[j * w + i];
            let warm = glows.iter().map(|(g, a)| a * (1. - p.distance(*g) / 40.).max(0.).powi(2)).sum::<f32>().min(0.6);
            let shade = if dark { 0.45 } else { 0. };
            let a = shade + warm * (1. - shade);
            let c = if a > 0. { warm / a } else { 0. };
            data.extend([(255. * c) as u8, (158. * c) as u8, (51. * c) as u8, (a * 255.) as u8]);
        }
    }
    let mut img = art::rgba_image(w as u32, h as u32, data);
    img.sampler = bevy::image::ImageSampler::linear();
    img
}

/// Кружок `n`×`n`: прозрачность по расстоянию от середины (1 — у края) и по осям.
pub(crate) fn stamp(images: &mut Assets<Image>, w: usize, h: usize, rgb: u8, f: impl Fn(Vec2) -> f32) -> Handle<Image> {
    let half = Vec2::new(w as f32, h as f32) * 0.5;
    let data = (0..w * h)
        .flat_map(|k| {
            let p = (Vec2::new((k % w) as f32 + 0.5, (k / w) as f32 + 0.5) - half) / half.y;
            [rgb, rgb, rgb, (f(p).clamp(0., 1.) * 255.) as u8]
        })
        .collect();
    let mut img = art::rgba_image(w as u32, h as u32, data);
    img.sampler = bevy::image::ImageSampler::linear();
    images.add(img)
}

pub(crate) fn sprite(image: &Handle<Image>, size: Vec2, color: Color) -> Sprite {
    Sprite { image: image.clone(), custom_size: Some(size), color, ..default() }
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
    mut sheets: ResMut<Assets<Sheet3d>>,
    mut cams: Query<(Entity, &mut Projection), With<Camera2d>>,
    mut arrow: Query<&mut Visibility, With<YouArrow>>,
    (mut hud, leaves, cast, mut depths): (ResMut<crate::flow::HudLine>, Option<Res<Leaves>>, Option<Res<Cast>>, ResMut<Assets<Depth3d>>),
) {
    let Some(arena) = arena else { return };
    hud.0.clear();
    space::enter(&mut commands, &mut cams);
    for mut v in &mut arrow {
        *v = Visibility::Hidden;
    }
    commands.insert_resource(Sight { look: AHEAD, tall: BODY.y, ..default() });
    commands.insert_resource(Troupe::new(roster.len()));
    if cast.is_none() {
        commands.insert_resource(Cast::default());
    }
    let scope = DespawnOnExit(G);
    let leaves = leaves.map_or_else(|| Leaves::load(&mut ld), |l| l.clone());
    commands.insert_resource(leaves.clone());
    let yard = meshes.add(yard().mesh());
    space::under(&mut commands, (&mut depths, &mut sheets), yard, Sheet3d::new(leaves.0), (NoFrustumCulling, scope.clone()));
    // асфальт плиткой, через одну отражён; за ним небо
    let mut ground = Shape::new(Vec2::ONE);
    let tile = Vec2::new(280., 210.);
    for (i, j) in (-3..=3).flat_map(|i| (-2..=4).map(move |j| (i, j))) {
        let c = tile * Vec2::new(i as f32, j as f32);
        let (x, y) = (if i % 2 == 0 { 1. } else { -1. }, if j % 2 == 0 { 1. } else { -1. });
        let v = [(-x, y), (x, y), (x, -y), (-x, -y)].map(|(a, b)| (c + tile * 0.5 * Vec2::new(a, b)).extend(0.));
        ground.quad(v, [0., 0., 1., 1.], Vec3::ONE);
    }
    ground.sky();
    commands.spawn((Mesh2d(meshes.add(ground.mesh())), MeshMaterial2d(sheets.add(Sheet3d { lay: Lay::Solid, ..Sheet3d::new(leaves.1) })), NoFrustumCulling, scope.clone()));
    commands.spawn((sprite(&images.add(light()), LIGHT.0 * 2., Color::WHITE), Transform::from_translation(LIGHT.1.extend(0.2)), scope.clone()));

    let dot = stamp(&mut images, 64, 64, 255, |p| (1. - p.length()).max(0.).powf(0.7));
    let mark = stamp(&mut images, 128, 128, 255, |p| {
        let (r, a) = (p.length(), p.abs());
        let ring = 1. - ((r - 0.62).abs() - 0.05) * 30.;
        let ticks = if a.min_element() < 0.05 && r > 0.45 && r < 0.95 { 1. } else { 0. };
        ring.max(ticks)
    });
    let runners = roster.len() - 1;
    let gap = 34f32.min(260. / (runners.max(2) - 1) as f32);
    let me = Some(eyes(&roster));
    for i in roster.ids() {
        let shooter = i == arena.shooter;
        let k = i - (i > arena.shooter) as usize;
        let at = if shooter { NEST } else { Vec3::new((k as f32 - (runners as f32 - 1.) * 0.5) * gap, 2. + (k % 2) as f32 * 9., 0.) };
        let e = spawn_critter(&mut commands, &art, &roster, i, at.truncate());
        commands.entity(e).queue(flat_off);
        commands.entity(e).remove::<YSort>().insert((Body { out: shooter, ..Body::new(i) }, Transform::from_translation(at), scope.clone()));
        let color = roster.players[i].color;
        if shooter {
            continue;
        }
        let mine = me == Some(i);
        let ring = Vec2::splat(1.) * if mine { 19.5 } else { 14.5 };
        let hidden = || (Transform::default(), Visibility::Hidden, scope.clone());
        commands.spawn((Tag(i, Part::Ring), sprite(&art.ring_hd, ring, color.with_alpha(if mine { 1. } else { 0.75 })), hidden()));
        let shadow = Sprite { color: Color::BLACK.with_alpha(0.42), custom_size: Some(Vec2::new(art::CELL, art::CELL * 0.8)), ..art.chushpan(roster.players[i].character, 0) };
        commands.spawn((Tag(i, Part::Shadow), shadow, FOOT, hidden()));
        if mine {
            commands.spawn((Tag(i, Part::Danger), art.prop(Sheet::Signals, 7, 10.), hidden()));
        }
    }
    flashes(&mut commands, &mut images, DespawnOnExit(G), [arena.shooter]);
    // луч: поперёк — красное зарево, посередине раскалённая нитка
    let ray = stamp(&mut images, 4, 64, 255, |p| {
        let d = p.y.abs();
        (1. - d).powi(3) * 0.55 + (1. - d * 5.).clamp(0., 1.)
    });
    let red = Color::srgb(1., 0.13, 0.08);
    commands.spawn((Beam, sprite(&ray, Vec2::ONE, red), Transform::default(), scope.clone()));
    commands.spawn((Glint, sprite(&dot, Vec2::ONE, red), Transform::default(), scope.clone())).with_child((sprite(&dot, Vec2::ONE, Color::srgb(1., 0.9, 0.8)), Transform::from_xyz(0., 0., 0.01)));
    commands.spawn((Here, art.prop(Sheet::Signals, 8, 14.), Transform::default(), scope.clone()));
    if me != Some(arena.shooter) {
        commands.spawn((Spot, sprite(&mark, Vec2::splat(15.), Color::srgb(1., 0.3, 0.14)), Transform::default(), Visibility::Hidden, scope.clone()));
    } else {
        tube(&mut commands, &mut images, DespawnOnExit(G));
        let full = || Node { position_type: PositionType::Absolute, width: Val::Percent(100.), height: Val::Percent(100.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
        commands.spawn((full(), ZIndex(-1), scope.clone())).with_child((Cross, ImageNode::new(mark.clone()), Node::default()));
    }
    // двор сверху одной полосой: слева старт, справа подъезд, морды — кто где
    let bar = Node { position_type: PositionType::Absolute, top: Val::Px(86.), width: Val::Percent(100.), justify_content: JustifyContent::Center, ..default() };
    commands.spawn((bar, scope)).with_children(|c| {
        c.spawn((Node { width: Val::Px(460.), height: Val::Px(8.), border: UiRect::all(Val::Px(2.)), ..default() }, BorderColor::all(palette::INK), BackgroundColor(palette::CREAM.with_alpha(0.55)))).with_children(|c| {
            for i in roster.ids().filter(|&i| i != arena.shooter) {
                let size = if me == Some(i) { 42. } else { 30. };
                let node = Node { position_type: PositionType::Absolute, top: Val::Px(2. - size * 0.5), width: Val::Px(size), height: Val::Px(size), margin: UiRect::left(Val::Px(-size * 0.5)), border: UiRect::all(Val::Px(3.)), border_radius: BorderRadius::MAX, ..default() };
                c.spawn((Face(i), art.face(roster.players[i].character), node, BorderColor::all(roster.players[i].color), ZIndex((me == Some(i)) as i32)));
            }
        });
    });
}

/// След пули и искра в точке попадания живут несколько кадров.
const TRACE: f32 = 0.065;

pub(crate) fn bullet(commands: &mut Commands, art: &Art, scope: impl Bundle, who: usize, trace: Trace) {
    let hit = trace.to;
    let (size, color) = if trace.blocked {
        (8., Color::srgb(0.74, 0.81, 0.95))
    } else {
        (6., Color::srgb(1., 0.82, 0.45))
    };
    commands.spawn((
        Shot(who), trace,
        Particle { vel: Vec2::ZERO, life: TRACE, gravity: 0. },
        sprite(&art.soft_shadow, Vec2::splat(size), color),
        Transform::from_translation(hit),
        scope,
    )).with_child((Tracer, sprite(&art.soft_shadow, Vec2::ONE, Color::srgb(1., 0.88, 0.61)), Transform::default()));
}

/// Кадры и взгляд. На экране стрелка право и лево наоборот: он смотрит навстречу.
pub(super) fn display(clock: Res<RoundClock>, arena: Res<Arena>, roster: Res<Roster>, mut critters: Query<&mut Critter>) {
    let back = eyes(&roster) == arena.shooter;
    let now = clock.elapsed;
    for mut c in &mut critters {
        let Some(r) = arena.players.get(c.player) else { continue };
        if c.player == arena.shooter {
            c.facing_left = aim_dir(arena.aim).x < 0.;
            if !arena.end.over() {
                c.anim = if arena.load > arena.reload - 0.25 { Anim::Carry } else { Anim::Idle };
            }
            continue;
        }
        if r.vel.x.abs() > 4. {
            c.facing_left = (r.vel.x < 0.) != back;
        }
        if r.gone(now) {
            c.anim = Anim::Hidden;
        }
    }
}

// ---------------------------------------------------------------- прицел

/// Мышь, стрелки и стик ведут прицел, а бегуну из глаз крутят голову. Дальше всё едет как обычное нажатие, в том числе по сети.
#[allow(clippy::too_many_arguments)]
fn take_aim(
    arena: Option<Res<Arena>>,
    roster: Res<Roster>,
    state: Res<State<AppState>>,
    (modals, inside): (Query<(), With<Modal>>, Res<Inside>),
    time: Res<Time<Real>>,
    (prefs, mut filter): (Res<crate::settings::Settings>, Local<Vec2>),
    (mouse, motion, keys): (Res<ButtonInput<MouseButton>>, Res<AccumulatedMouseMotion>, Res<ButtonInput<KeyCode>>),
    pads: Query<&Gamepad>,
    mut wheel: MessageReader<MouseWheel>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut local: ResMut<LocalInput>,
    mut sight: ResMut<Sight>,
) {
    let Some(arena) = arena else { return };
    let me = eyes(&roster);
    let mine = me == arena.shooter;
    let live = !roster.players[me].is_bot && *state.get() == AppState::MiniGame && modals.is_empty() && !arena.end.over();
    let on = live && mine;
    let runner = live && !mine && !arena.players[me].done();
    let run = runner && inside.0;
    let window = windows.single_mut().ok();
    let mut cursor = None;
    if let Some((w, mut c)) = window {
        // У стрелка свой прицел вместо курсора, бегуну от первого лица нужен захват мыши, а со стороны курсор только сбивает.
        crate::cursor::sync(&mut c, run && w.focused, on || runner, mouse.just_pressed(MouseButton::Left), &mut sight.held);
        if run && !sight.held {
            *filter = Vec2::ZERO;
        }
        cursor = w.cursor_position().map(|p| p / w.size());
    }
    let roll: f32 = wheel.read().map(|w| w.y).sum();
    if run {
        let raw = local.it.mv;
        let turn = space::turn_head(&prefs, &mut filter, if sight.held { motion.delta } else { Vec2::ZERO }, &keys, &pads, &mut local.it, time.delta_secs());
        sight.look = Vec2::new((sight.look.x + turn.x).rem_euclid(2. * PI), (sight.look.y + turn.y).clamp(-0.8, 0.6));
        // W — туда, куда смотришь: по двору ходят, как и раньше, вдоль его осей
        if raw != Vec2::ZERO {
            local.it.mv = Vec2::from_angle(sight.look.x - FRAC_PI_2).rotate(local.it.mv);
        }
        return;
    }
    if !inside.0 {
        sight.look = AHEAD;
    }
    if !on {
        return;
    }
    if let Some(p) = cursor {
        sight.move_cursor(p, &prefs, &mut filter, time.delta_secs());
    }
    let rate = if sight.zoom { 0.35 } else { 1.1 };
    sight.input = (sight.input + local.it.mv * rate * time.delta_secs()).clamp(Vec2::NEG_ONE, Vec2::ONE);
    let it = &mut local.it;
    if prefs.pressed(crate::settings::Ctl::Aim, &keys, &mouse, &pads, true) { sight.zoom = !sight.zoom; }
    if roll != 0. { sight.zoom = roll > 0.; }
    (it.mv, it.aim) = (Vec2::ZERO, sight.aim());
}

// ---------------------------------------------------------------- каждый кадр

/// За кем камера и где он: свой, а когда он выбыл или дома — кто впереди.
fn follow(arena: &Arena, me: usize, now: f32, at: &[(usize, Vec2)]) -> Option<(usize, Vec2)> {
    if !arena.players[me].gone(now) {
        return at.iter().find(|x| x.0 == me).copied();
    }
    let live = at.iter().filter(|x| x.0 != arena.shooter && !arena.players[x.0].done());
    live.max_by(|a, b| a.1.y.total_cmp(&b.1.y)).copied()
}

#[allow(clippy::too_many_arguments)]
fn camera(
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    arena: Res<Arena>,
    effects: Res<Effects>,
    (view, inside): (Res<Eyes>, Res<Inside>),
    mut sight: ResMut<Sight>,
    critters: Query<(&Critter, &Transform), Without<Camera2d>>,
    mut cams: Query<(&mut Transform, &mut Projection), With<Camera2d>>,
) {
    let Ok((mut tf, mut lens)) = cams.single_mut() else { return };
    let dt = time.delta_secs();
    let ease = |rate: f32| 1. - (-rate * dt).exp();
    let me = eyes(&roster);
    sight.eyes = None;
    let (goal, k) = if me == arena.shooter {
        let zoom = sight.zoom;
        lift(&mut sight.near, zoom, Weapon::Rifle, dt);
        // У бота и оглушённого берём готовое направление, у игрока ведро путает стороны.
        let aim = if roster.players[me].is_bot || effects.has(me, Effect::Stun) { arena.aim } else if effects.has(me, Effect::Flip) { -sight.aim() } else { sight.aim() };
        // с балкона обзор на четыре градуса уже, чем во дворе
        let wide = (view.fov - 4.).to_radians();
        ((EYE, EYE + aim_dir(aim) * 100., narrow(wide, Weapon::Rifle, sight.near, recoil(arena.reload - arena.load))), 1.)
    } else {
        let at: Vec<(usize, Vec2)> = critters.iter().filter(|c| c.0.player < arena.players.len()).map(|(c, t)| (c.player, t.translation.truncate())).collect();
        let Some((who, p)) = follow(&arena, me, clock.elapsed, &at) else { return };
        // выбыл или добежал — смотрим на него со стороны
        if inside.0 && !arena.players[who].done() && !arena.end.over() {
            sight.eyes = Some(who);
        }
        if sight.eyes.is_some() {
            sight.stride.walk(arena.players[who].vel.length(), dt);
            sight.tall += (arena.players[who].tall() - sight.tall) * ease(14.);
            let eye = p.extend(sight.tall - 2.5);
            // куда смотрит чужой, не знаем: пусть на балкон
            let mine = who == me && !roster.players[me].is_bot;
            let dir = if mine { Vec2::from_angle(sight.look.x).extend(sight.look.y.tan()) } else { Vec3::new(p.x * 0.55, DEEP - 10., 44.) - eye };
            ((eye, eye + dir.normalize_or(Vec3::Y) * 100., view.fov.to_radians()), if mine { 1. } else { ease(16.) })
        } else {
            // сверху и сзади, строго вдоль двора: W на экране — прямо вперёд, балкон виден, укрытия не заслоняют
            let eye = Vec3::new(p.x * 0.9, p.y - 84., 62.);
            // у дома взгляд поднимается, чтобы стрелок не ушёл за край экрана
            let up = ((p.y - 220.) / (DEEP - 220.)).clamp(0., 1.);
            ((eye, Vec3::new(eye.x, p.y + 62., 19. + up * 22.), 0.9), ease(16.))
        }
    };
    let (eye, to, fov) = sight.cam.map_or(goal, |c| (c.0.lerp(goal.0, k), c.1.lerp(goal.1, k), c.2 + (goal.2 - c.2) * k));
    sight.cam = Some((eye, to, fov));
    *tf = Transform::from_translation(eye).looking_at(to, Vec3::Z);
    space::set_fov(&mut lens, fov);
    if let Projection::Perspective(p) = &mut *lens {
        p.near = if me == arena.shooter { 1.5 } else if sight.eyes.is_some() { 1. } else { 4. };
    }
}

/// Рисунок чушпана не нужен: вместо него фигура. Остаются звёздочки, дуга толчка и сам кадр — по нему падает тень.
pub(crate) fn flat_off(mut e: EntityWorldMut) {
    let kids: Vec<Entity> = e.get::<Children>().map(|c| c.iter().collect()).unwrap_or_default();
    e.world_scope(|w| {
        for k in kids {
            if w.get::<CritterBody>(k).is_some() {
                w.entity_mut(k).insert(Visibility::Hidden);
            } else if w.get::<ShoveArc>(k).is_none() {
                w.despawn(k);
            }
        }
    });
}

/// Одеваем: чушпан и шапка из картинок с числами, вместе одной сеткой. Качаем по нескольку сразу,
/// а разбираем за кадр что-то одно: сразу все — запинка в браузере.
#[allow(clippy::too_many_arguments)]
pub(crate) fn dress<A: Stage>(
    mut commands: Commands,
    roster: Res<Roster>,
    arena: Res<A>,
    effects: Res<Effects>,
    (mut troupe, mut cast, mut ld): (ResMut<Troupe>, ResMut<Cast>, ResMut<ArtLoader>),
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut clays: ResMut<Assets<Clay>>,
    (old, trunk): (Query<(Entity, &Skin)>, Query<(), With<Trunk>>),
    device: Option<Res<bevy::render::renderer::RenderDevice>>,
) {
    // под ведром своей шапки нет: из-под жести торчал бы помпон
    let pail: Vec<bool> = troupe.gait.iter().map(|g| g.glows[Effect::Flip].k() > 0.).collect();
    let look = |i: usize| {
        let (who, hat) = arena.guise(i, &roster).unwrap_or_else(|| (roster.players[i].character, roster.players[i].hat));
        let weapon = arena.weapon(i).filter(|_| arena.held(i, &effects).play.is_none() || arena.fallen(i).is_some());
        (who, if pail[i] { 0 } else { hat }, weapon)
    };
    let keys = |i| {
        let (who, hat, _) = look(i);
        std::iter::once(CHARACTERS[who].key).chain((hat > 0).then(|| HATS[hat].key))
            .chain(arena.inventory(i).iter().any(Option::is_some).then_some("guns"))
    };
    // больше четырёх разом не ждём: каждая картинка — до пяти мегабайт памяти, пока не разобрана
    for key in (0..troupe.gait.len()).flat_map(keys) {
        if cast.wait.len() < 4 {
            cast.want(key, &mut ld);
        }
    }
    if cast.load_one(&mut images) {
        return;
    }
    // Готовим крылья и для вида со стороны, чтобы V не запиналась на сборке сетки.
    let flying = troupe.follow.map(|(i, _)| i).filter(|&i| arena.flight(i).is_some());
    if let Some(i) = flying {
        let who = look(i).0;
        let key = CHARACTERS[who].key;
        if clay::winged(key) && !cast.wings.contains_key(&who) && let Some(m) = cast.models.get(key) {
            let wings = meshes.add(m.wings(key));
            cast.wings.insert(who, wings);
            return;
        }
    }
    if let Some((who, armed)) = troupe.hide.filter(|_| flying.is_none()).map(look).map(|l| (l.0, l.2)).filter(|w| !cast.paws.contains_key(w))
        && let Some(m) = cast.models.get(CHARACTERS[who].key)
        && (armed.is_none() || cast.models.contains_key("guns"))
    {
        let gun = armed.map(|g| (g, &*cast.models["guns"]));
        let paws = meshes.add(m.paws(gun));
        let body = meshes.add(m.body(true, gun));
        let trunk = (!cast.trunks.contains_key(&who)).then(|| meshes.add(m.body(false, None)));
        let limbs = armed.is_none().then(|| meshes.add(m.limbs()));
        cast.paws.insert((who, armed), paws);
        cast.bodies.insert((who, armed), body);
        cast.trunks.extend(trunk.map(|t| (who, t)));
        cast.limbs.extend(limbs.map(|l| (who, l)));
        return;
    }
    if let (true, Some(who)) = (trunk.is_empty(), troupe.hide.map(|i| look(i).0))
        && let Some(mesh) = cast.trunks.get(&who)
    {
        let (_, pose) = clay::blank();
        let skin = clays.add(Clay { open: true, ..Clay::figure(device.as_deref(), pose, arena.light()) });
        commands.spawn((Trunk, Mesh2d(mesh.clone()), MeshMaterial2d(skin), clay::bounds(), Transform::default(), Visibility::Hidden, arena.scope()));
    }
    // Одинаковые маски уже делят одну сетку. Не растягиваем появление толпы на сотню кадров,
    // но оставляем не больше одной новой сетки за кадр.
    let mut batch = None;
    let cast = &mut *cast;
    let mut dressed = 0;
    for (i, g) in troupe.gait.iter_mut().enumerate() {
        let look = look(i);
        let inventory = arena.inventory(i);
        // При смене хвата сетка та же: оружие переезжает с одной кости на другую.
        if g.inventory == inventory && g.look.is_some_and(|l| (l.0, l.1) == (look.0, look.1)) {
            g.look = Some(look);
            continue;
        }
        if !keys(i).all(|k| cast.models.contains_key(k)) {
            continue;
        }
        let key = (look.0, look.1, inventory);
        if batch.is_some_and(|first| first != key) {
            return;
        }
        let hat = look.1;
        let keys = [CHARACTERS[look.0].key, HATS[hat].key];
        let body = cast.models[keys[0]].clone();
        let worn = (hat > 0).then(|| cast.models[keys[1]].clone());
        g.inventory = inventory;
        g.meshes = cast.meshes.entry(key).or_insert_with(|| {
            let guns = inventory.into_iter().flatten().map(|gun| (gun, &*cast.models["guns"]));
            let ([near, far], coat) = body.layers(worn.as_ref().map(|w| (hat, &**w)), guns, true);
            let far = meshes.add(far);
            let coat = coat.map(|m| meshes.add(m)).unwrap_or_else(|| far.clone());
            [meshes.add(near), far, coat]
        }).clone();
        // взял другое оружие — те же фигуры с другой сеткой: заменить их новыми — чушпан на кадр пропадёт
        if g.look.replace(look).is_some() {
            return;
        }
        for (e, _) in old.iter().filter(|o| o.1.0 == i) {
            commands.entity(e).despawn();
        }
        let pose = body.pose(worn.as_ref().map(|w| (hat, &**w)), |_| Quat::IDENTITY, &[(clay::IDLE, 0., 1.)], None);
        let mut figure = Clay::figure(device.as_deref(), pose, arena.light());
        figure.rally_driver = arena.rally_driver();
        g.skins = figure.pair(&mut clays);
        for (layer, skin) in g.skins.iter().enumerate() {
            commands.spawn((Skin(i, layer == 1), Mesh2d(g.meshes[g.far as usize].clone()), MeshMaterial2d(skin.clone()), clay::bounds(), Transform::default(), Visibility::Hidden, arena.scope()));
        }
        dressed += 1;
        if dressed >= 8 {
            return;
        }
        batch = Some(key);
    }
}

const WIDE: f32 = 1.4;
/// За сколько оглушённый встаёт: управление у него уже есть, поэтому быстро.
const RISE: f32 = 0.3;
/// Чушпан ниже этой доли экрана — сетка попроще: разницы уже не видно, а рисовать впятеро меньше.
const FAR: f32 = 0.16;

/// Куда вешать знаки на фигуру, которая стоит в `base`.
fn hook(m: &Model, pose: &Pose, base: Transform, (run, step): (f32, f32), knock: f32) -> Hook {
    let (head, turn) = m.face(pose);
    Hook { base, head: base.transform_point(head), turn: base.rotation * turn, toe: base.transform_point(m.toe(pose)), girth: m.girth, eye: (m.eyes.y - m.eyes.x) * 0.5, run, step, knock }
}

/// Походка: куда повёрнут, как переставляет лапы.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn act<A: Stage>(
    time: Res<Time>,
    (arena, effects): (Res<A>, Res<Effects>),
    (look, settings): (Res<crate::look::Look>, Res<crate::settings::Settings>),
    cast: Res<Cast>,
    mut troupe: ResMut<Troupe>,
    mut clays: ResMut<Assets<Clay>>,
    mut cams: Query<(&mut Transform, &mut Projection), With<Camera2d>>,
    critters: Query<(Entity, &Critter, &Transform, Has<crate::common::YouMarker>, Option<&HandTargets>), Without<Camera2d>>,
    roster: Res<Roster>,
    mut sfx: MessageWriter<Sfx>,
    mut spatial: MessageWriter<crate::audio::SfxAt>,
    mut arcs: Query<(&ChildOf, &mut Sprite), With<ShoveArc>>,
    mut skins: Query<(&Skin, &mut Mesh2d, &mut Transform, &mut Visibility), (Without<Critter>, Without<Camera2d>)>,
    mut trunk: Query<(&mut Mesh2d, &mut Transform, &mut Visibility, &MeshMaterial2d<Clay>), (With<Trunk>, Without<Skin>, Without<Critter>, Without<Camera2d>)>,
) {
    let Ok((mut view, mut lens)) = cams.single_mut() else { return };
    let Projection::Perspective(lens) = &mut *lens else { return };
    #[cfg(all(feature = "dvoyniki-bench", target_arch = "wasm32"))]
    let _timer = super::super::dvoyniki::bench::Timer::new("animation");
    // Глаза садятся вместе с чушпаном. Прицел и рост в симуляции жест не меняет.
    if let Some(play) = troupe.hide.and_then(|i| arena.held(i, &effects).play).filter(|p| p.what == Gesture::Squat) {
        view.translation.z -= 3.4 * play.weight();
    }
    let (cam, dt) = (*view, time.delta_secs());
    let (mut hit, mut own, mut lifted) = (None, None, false);
    let mut places = vec![None; troupe.gait.len()];
    let (hide, grip, down) = (troupe.hide, troupe.grip, troupe.daze.k);
    let me = roster.me();
    for (e, c, tf, marked, targets) in &critters {
        let i = arena.figure(c.player);
        let visible = troupe.clear_of_camera(i, tf.translation, cam.translation);
        // своя дуга толчка — пятно поперёк глаз: вместо неё лапы
        if hide == Some(i) {
            arcs.iter_mut().filter(|a| a.0.parent() == e).for_each(|mut a| a.1.color = Color::NONE);
        }
        let Some(g) = troupe.gait.get_mut(i) else { continue };
        (g.prop, g.outside, g.twin) = default();
        let held = arena.held(i, &effects);
        let out = effects_view::out(c, held);
        let (thing, masked) = (arena.thing(i), arena.masked(i));
        let play = held.play.filter(|_| !out && thing.is_none() && c.anim != Anim::Hidden);
        if let Some(p) = play {
            p.sounds(g.last_gesture, |s| {
                if marked || Some(c.player) == me {
                    sfx.write(s);
                } else if !masked {
                    let delta = tf.translation.truncate() - cam.translation.truncate();
                    let gain = 0.68 / (1. + delta.length_squared() / 42_f32.powi(2));
                    if gain > 0.08 {
                        let pan = cam.right().truncate().dot(delta.normalize_or_zero());
                        spatial.write(crate::audio::SfxAt { s, gain, pan });
                    }
                }
            });
        }
        let stood_up = g.last_gesture.is_some_and(|p| p.what.looping()) && play.is_none();
        g.last_gesture = play;
        if masked {
            // звёзды над кастрюлей выдали бы, что она живая
            let down = thing.is_none() && (c.anim == Anim::Fail || held.has(Effect::Stun));
            g.glows.masked(held.has(Effect::Marked) && !out, down, dt);
        } else {
            g.glows.step(if out { &NONE } else { held }, dt);
        }
        let (glows, knock) = (g.glows, held.knock);
        g.hook = thing.filter(|size| hide != Some(i) && cam.translation.distance(tf.translation) > size.z + 6.).map(|size| Hook::thing(*tf, size, knock));
        // своими глазами — грудью туда, куда смотрит, а не куда бежит: иначе на повороте плечо лезет в кадр
        let mine = hide == Some(i) && grip.is_some();
        let aim = arena.aim(i).or(mine.then(|| *cam.forward()));
        if g.anim != c.anim {
            (g.anim, g.t) = (c.anim, 0.);
        }
        g.t += dt;
        let at = tf.translation.truncate();
        let went = at - g.at;
        let way = went.length().min(4.);
        g.at = at;
        let moves = arena.moves(i);
        // выглянул и присел: своё — из предсказания, оно едет в растяжке
        let (lean, sink) = if moves.is_some() { ((tf.scale.y - 1.) * 100., (tf.scale.z - 1.) * 20.) } else { (0., arena.low(i) as u8 as f32) };
        let flying = moves.filter(|m| m.act != Act::Walk && aim.is_some());
        let gait = arena.gait(i);
        let to = match c.shove {
            _ if gait.is_some() && moves.is_none() && c.anim != Anim::Win => arena.face(i),
            // едет и летит вперёд ногами или носом, а целится куда угодно — насколько повернётся
            _ if flying.is_some() => {
                let eye = aim.unwrap_or_default().truncate();
                flying.map_or(eye, |m| m.facing(eye))
            }
            _ if aim.is_some() => aim.unwrap_or_default().truncate(),
            Some((dir, _)) => dir,
            _ if c.anim == Anim::Win => cam.translation.truncate() - at,
            _ if matches!(c.anim, Anim::Run | Anim::Hidden) => arena.vel(i),
            _ if c.anim == Anim::Idle => arena.face(i),
            _ => Vec2::ZERO,
        };
        let goal = if to.length() > 0.1 { to.to_angle() - FRAC_PI_2 } else { g.yaw.unwrap_or(0.) };
        let now = g.yaw.unwrap_or(goal);
        let turn = (goal - now + PI).rem_euclid(2. * PI) - PI;
        let ease = |rate: f32| 1. - (-rate * dt).exp();
        let yaw = now + turn * if mine || gait.is_some() { 1. } else { ease(14.) };
        g.yaw = Some(yaw);
        if let Some(gait) = gait {
            (g.step, g.hip, g.go) = (gait.phase, gait.hip, gait.strength);
        } else {
            g.go += ((c.anim == Anim::Run) as u8 as f32 - g.go) * ease(12.);
        }
        let combat = moves.is_some() || A::GAME == Game::Balkon;
        g.low += (sink.min(1.) - g.low) * if combat { 1. } else { ease(14.) };
        g.form = moves.map_or([0.; 4], |m| m.form);
        g.rest += dt;
        // толчок в игре мгновенный: замах пропускаем, сразу выпад
        g.push = match (c.shove, g.push) {
            (Some((_, t)), None) if t < 0.1 => Some(0.),
            (_, p) => p.map(|t| t + dt).filter(|&t| t < 0.5),
        };
        let Some(look) = g.look else { continue };
        let hat = look.1;
        let m = &cast.models[CHARACTERS[look.0].key];
        let (who, cap) = (CHARACTERS[look.0].key, HATS[hat].key);
        let worn = (hat > 0).then(|| (hat, &*cast.models[cap]));
        let tall = |at: Vec3| 10. / (cam.translation.distance(at) * (lens.fov * 0.5).tan());
        if let Some(flight) = arena.flight(i) {
            let first = hide == Some(i);
            let beat = flight.beat(who, time.elapsed_secs(), i);
            let mut pose = m.glide(who, worn, |side| g.sway.swing(cap, who, side), beat, first);
            pose.lid = clay::blink(g.rest + i as f32 * 1.7);
            g.sway.step(m.head(&pose), turn * ease(14.) / dt.max(0.001), 0., dt);
            let base = flight.body(tf.translation);
            places[i] = if first {
                pose.view_scale = Vec2::splat((lens.fov * 0.5).tan());
                clay::winged(who).then(|| flight.tips(&cam, who))
            } else {
                (visible && c.anim != Anim::Hidden).then_some(base)
            };
            g.show(&mut clays, &pose, arena.tint(i), first);
            g.size(tall(base.translation));
            if !first && places[i].is_some() {
                g.hook = Some(hook(m, &pose, base, (0., 0.), knock));
            }
            continue;
        }
        // Со стороны и в зеркале всегда видна целая фигура. Отдельные лапы
        // перед глазами не должны менять мировую позу, даже при смене вида.
        let rest = |clip| m.frame(clip, g.rest + i as f32 * 1.7);
        let first_person = |play| {
            let hands = cam * Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)) * Transform::from_xyz(0., 0., -14.5);
            let mut pose = m.pose(None, |_| Quat::IDENTITY, &[(clay::IDLE, rest(clay::IDLE), 1.)], None);
            let prop = m.gesture(who, &mut pose, hands, play, true);
            (pose, hands, prop)
        };
        let dead = arena.fallen(i);
        let floor = tf.translation.z + arena.lift(i).z;
        let mut stun = c.anim != Anim::Hidden && (c.anim == Anim::Fail || held.has(Effect::Stun));
        // «Дохлик» использует ту же физику, пока не пора встать. Здоровье,
        // управление и состояние оглушения в симуляции остаются прежними.
        let pretend = play.filter(|p| p.what == Gesture::PlayDead && p.t >= 0.21 && p.t < p.what.duration() - RISE);
        // своими глазами себя не видно: вместо фигуры падает камера
        if hide == Some(i) {
            hit = ((stun || pretend.is_some()) && dead.is_none()).then_some((went, floor));
            // в подвале есть зеркало: там он падает, как все
            stun &= A::GAME == Game::None;
        }
        let fake = pretend.filter(|_| !stun && dead.is_none());
        let blow = dead.or_else(|| stun.then(|| Blow { push: (went / dt.max(0.001)).clamp_length_max(130.).extend(30.), head: false }));
        if let Some(blow) = blow.or_else(|| fake.map(|_| Blow::default())) {
            let dazed = dead.is_none();
            // Если ударили лежащего «Дохлика», падает уже от настоящего удара.
            if g.dazed && (!dazed || fake.is_none() && g.doll.as_ref().is_some_and(|d| d.pretending())) {
                g.doll = None;
            }
            (g.dazed, g.rise) = (dazed, None);
            let floor = if dazed { floor } else { 0. };
            let doll = g.doll.get_or_insert_with(|| {
                let (last, mut at) = g.last.take().unwrap_or_else(|| (m.pose(worn, |_| Quat::IDENTITY, &[(clay::IDLE, 0., 1.)], None), Transform::from_translation(tf.translation).with_rotation(Quat::from_rotation_z(yaw))));
                at.translation.z -= floor;
                let speed = if dazed || arena.rides() { Vec3::ZERO } else { g.speed };
                let mut doll = Doll::new(m, worn, look.2.map(|w| (w, &*cast.models["guns"])), &last, &at, speed, blow);
                if fake.is_some() {
                    doll.flop(at.rotation);
                }
                Box::new(doll)
            });
            g.nose = None;
            if dazed {
                doll.haul(at, went, floor, ease(12.));
            } else if arena.rides() {
                doll.carry(at, arena.lift(i).z, ease(20.));
            }
            let calm = doll.calm();
            doll.step(arena.boxes().map(|b| b.map(|v| v - Vec3::Z * floor)), dt);
            let base = doll.place();
            g.half = (doll.mid(), doll.side());
            // камера в самом теле — не рисуем, иначе экран чёрный
            places[i] = (!doll.gone() && (hide != Some(i) || dead.is_some()) && cam.translation.distance(doll.mid()) > 6.).then_some(base);
            // улёгся — видеокарта позу уже знает
            if !calm || dazed {
                let mut pose = doll.pose(m, worn, |side| g.sway.swing(cap, who, side));
                if let Some(p) = fake {
                    let peek = smooth((p.t - 1.27) / 0.26) * smooth((2.94 - p.t) / 0.19);
                    let (_, head) = m.face(&pose);
                    let forward = Quat::from_rotation_z(yaw) * Vec3::new(0., 0.87, 0.49).normalize();
                    let glance = Quat::from_rotation_arc(head * Vec3::Y, forward).to_scaled_axis().clamp_length_max(0.64);
                    m.bend(&mut pose, clay::NECK, Quat::from_scaled_axis(glance * peek));
                    // Открывается глаз, который дальше от пола.
                    pose.peek = (head * Vec3::X).z.signum() * peek * 0.84;
                } else if dazed {
                    // мёртвый закрыл глаза, а этот ещё моргает
                    let left = if masked || !held.has(Effect::Stun) { 1e3 } else { held.secs(Effect::Stun) };
                    pose.lid = lids(doll.age(), left);
                }
                g.sway.step(m.head(&pose), 0., 0., dt);
                m.stow(who, &mut pose, g.inventory, look.2);
                if let Some(play) = fake.filter(|_| hide == Some(i)) {
                    let (arms, hands, _) = first_person(play);
                    g.show(&mut clays, &arms, arena.tint(i), true);
                    places[i] = Some(hands);
                    lifted = true;
                } else {
                    g.show(&mut clays, &pose, arena.tint(i), hide == Some(i));
                }
                g.last = Some((pose, base));
            }
            g.size(tall(base.translation));
            if let Some((pose, _)) = g.last.as_ref().filter(|_| dazed) {
                g.outside.1 = Some(hook(m, pose, base, (0., g.step), knock));
                g.hook = g.outside.1.filter(|_| hide != Some(i) && places[i].is_some());
            }
            continue;
        }
        g.doll = None;
        if std::mem::take(&mut g.dazed) || stood_up {
            g.rise = g.last.take().map(|(pose, at)| (pose, at, 0.));
        }
        // есть куда целиться — держит ствол перед собой
        let armed = look.2.is_some() && aim.is_some();
        let gun = look.2.unwrap_or_default();
        if gait.is_none() {
            // круг шага в игре длиннее, чем на самом деле: иначе лап не разглядеть
            let round = m.stride[0] * 1.45 * (1. - g.low) + m.stride[1] * 2.1 * g.low;
            // смотрит в одну сторону, а идёт в другую: таз — по ходу, а пятится — лапы идут назад
            let go = arena.vel(i);
            let off = if aim.is_some() && flying.is_none() && (go.length() > 4. || mine && c.anim == Anim::Run) { (go.to_angle() - FRAC_PI_2 - yaw + PI).rem_euclid(TAU) - PI } else { 0. };
            let back = off.abs() > 1.75;
            let hip = if back { off - PI * off.signum() } else { off };
            g.hip += (hip.clamp(-1., 1.) - g.hip) * ease(11.);
            g.step += cadence(way / round / dt.max(0.001)) * dt * if back { -1. } else { 1. };
        }
        let push = g.push.map_or(0., |t| (t / 0.05).min((0.5 - t) / 0.18).clamp(0., 1.));
        let win = if c.anim == Anim::Win { (g.t * 8.).min(1.) } else { 0. };
        let calm = (1. - push) * (1. - win);
        // в подкате, нырке и прыжке лапы не бегут и не приседают: ноги ставит `stance`
        let shaped = g.form.iter().sum::<f32>().min(1.);
        let (go, low) = (g.go * (1. - shaped), g.low * (1. - shaped));
        let (stand, mut legs, level) = stance(g.form, lean);
        let gesture = play.filter(|_| look.2.is_none());
        let crouch = low;
        let low = if let Some(p) = gesture.filter(|p| p.what == Gesture::Squat) {
            low.lerp(1., p.weight() * (1. - go))
        } else if let Some(p) = gesture.filter(|p| p.what == Gesture::Dance) {
            let k = p.weight() * (1. - go);
            let kick = (p.t * 8.).sin();
            for (leg, side) in legs.iter_mut().zip([1., -1.]) {
                leg.x += (kick * side).max(0.) * k * 1.05;
                leg.y += (kick * side).max(0.) * k * 0.35;
            }
            low.lerp(0.50 + 0.46 * kick.abs(), k)
        } else { low };
        let mut mix = vec![];
        for (clip, at, w) in [
            (clay::IDLE, rest(clay::IDLE), calm * (1. - go) * (1. - low)),
            (clay::RUN, g.step * m.len(clay::RUN), calm * go * (1. - low)),
            (clay::SIT, rest(clay::SIT), calm * (1. - go) * low),
            (clay::SNEAK, g.step * m.len(clay::SNEAK), calm * go * low),
            (clay::PUSH, m.frame(clay::PUSH, 0.28 + g.push.unwrap_or(0.)), push * (1. - win)),
            (clay::JUMP, m.frame(clay::JUMP, g.t % 1.2), win),
        ] {
            if w > 0.004 {
                mix.push((clip, at, w));
            }
        }
        let run = arena.run(i);
        // с балкона целится стоя, во дворе — на бегу: ноги бегут, лапы держат ствол
        let rail = arena.rail().filter(|_| armed);
        let plain = mix.clone();
        if rail.is_some() || armed && gun != Weapon::Knife && go < 0.05 && low < 0.05 {
            mix = vec![(clay::AIM, rest(clay::AIM), 1.)];
        }
        let mut trick = g.trick;
        if rail.is_none() {
            // отдача: ствол толкнуло в плечо и подбросило
            (trick.at.z, trick.turn.y) = (trick.at.z + g.kick * 1.4, trick.turn.y + g.kick * 0.14);
        }
        let arms = if armed {
            Some(((clay::AIM, rest(clay::AIM)), run, look.2))
        } else {
            arena.carries(i).map(|(clip, t)| {
                let (turn, relax) = arena.throw_arm(i);
                trick.turn = turn;
                ((clip, m.frame(clip, t)), relax, None)
            })
        };
        let mut pose = m.posed(worn, |side| g.sway.swing(cap, who, side), &mix, arms, (legs, 1. + (WIDE - 1.) * go, g.hip * go), trick);
        if gait.is_some() && g.form[..3].iter().sum::<f32>() > 0.001 {
            m.level_aim(&mut pose, level);
        }
        pose.lid = clay::blink(g.rest + i as f32 * 1.7);
        // тяжело — сгорбился, под гипнозом качает головой, быстрый подался вперёд; со стволом грудь не трогаем: собьёт прицел
        let sign = |e: Effect| if hide == Some(i) || masked { 0. } else { glows[e].k() };
        let (slow, swap, fast) = (sign(Effect::Slow), sign(Effect::Swap), sign(Effect::Fast) * g.go * !armed as u8 as f32);
        if slow > 0. && !armed {
            m.bend(&mut pose, 1, Quat::from_rotation_x(-0.22 * slow));
        }
        if slow > 0. || swap > 0. {
            m.bend(&mut pose, clay::NECK, Quat::from_euler(EulerRot::XYZ, -0.26 * slow, 0.13 * swap * (g.rest * 2.4).sin(), 0.));
        }
        g.sway.step(m.head(&pose), turn * ease(14.) / dt.max(0.001), g.go * (1. - g.low), dt);
        // стрелок наклоняется вслед за стволом, бегун — вперёд
        let lean = aim.filter(|_| armed).map_or(0., |a| (a.z.max(-0.65) * 0.35).lerp(-0.12, run) + g.kick * 0.09) - 0.2 * fast;
        let lift = arena.lift(i) + Vec3::Z * effects.of(i).hop();
        let mut base = Transform::from_translation(tf.translation + lift).with_rotation(Quat::from_rotation_z(yaw)) * stand * Transform::from_rotation(Quat::from_rotation_x(lean));
        if combat && rail.is_none() {
            crate::minigames::moves::compress(&mut base, tf.translation + lift, crouch, g.form);
        }
        g.nose = armed.then(|| {
            // какого бы роста ни был стрелок, ствол лежит на перилах
            let at = base.transform_point(m.nose(&pose, gun));
            let up = rail.map_or(Vec3::ZERO, |z| Vec3::Z * (z - at.z));
            base.translation += up;
            at + up
        });
        g.rise = g.rise.take().map(|(from, lay, t)| (from, lay, t + dt)).filter(|r| r.2 < RISE);
        // своя лапа толкает из-под глаз, а не с пола
        let upright = (hide == Some(i) && g.rise.is_some()).then(|| pose.clone());
        let half = (base.translation, base.rotation * Vec3::X);
        if let Some((from, lay, t)) = &g.rise {
            let k = smooth(t / RISE);
            pose = m.rise(from, lay, &pose, &base, k);
            let side = half.1 * if half.1.dot(g.half.1) < 0. { -1. } else { 1. };
            // ponytail: догоняет от прошлого кадра, а не от начала: за 0,3 с разницы не видно
            g.half = (g.half.0.lerp(half.0, k), g.half.1.lerp(side, k).normalize_or(side));
        } else {
            g.half = half;
        }
        if let Some((_, was)) = g.last.as_ref().filter(|_| dt > 0.) {
            g.speed = g.speed.lerp((base.translation - was.translation) / dt, 0.5).clamp_length_max(200.);
        }
        if let Some(play) = gesture.filter(|p| p.what != Gesture::PlayDead || p.t < 0.21) {
            g.outside.0 = m.gesture(who, &mut pose, base, play, false);
            g.prop = g.outside.0.filter(|_| visible);
        }
        arena.adjust(i, m, &mut base, &mut pose);
        if let Some(points) = targets.and_then(|t| t.0) {
            let local = base.compute_affine().inverse();
            m.reach(&mut pose, points.map(|p| Some(local.transform_point3(p))));
        }
        m.stow(who, &mut pose, g.inventory, look.2);
        g.outside.1 = Some(hook(m, &pose, base, (g.go, g.step), knock));
        g.last = Some((pose.clone(), base));
        places[i] = if let Some(play) = gesture.filter(|_| hide == Some(i)) {
            let hands;
            (pose, hands, g.prop) = first_person(play);
            lifted = true;
            Some(hands)
        } else if hide == Some(i) {
            // с балкона смотрит вниз, в подкате и нырке глаза у самого живота: тело закрыло бы двор.
            // Встаёт после удара — тело уже стоит, а глаза ещё у земли: ждём, пока поднимутся
            if mine && hit.is_none() && down < 0.05 && rail.is_none() && g.form[..3].iter().sum::<f32>() < 0.05 {
                // Корпус не поворачиваем за оружием и не наклоняем вслед за взглядом.
                let body = m.posed(None, |_| Quat::IDENTITY, &plain, None, (legs, 1. + (WIDE - 1.) * go, g.hip * go), default());
                // На бегу грудь подаётся вперёд. Срез шеи должен остаться за глазом.
                let back = Vec2::from_angle(yaw + FRAC_PI_2) * (m.behind() + m.head(&body).y);
                let base = Transform { translation: (cam.translation.truncate() - back).extend(base.translation.z), rotation: Quat::from_rotation_z(yaw) * stand.rotation, ..base };
                own = Some(((look.0, look.2), body, base, g.skins.clone(), arena.tint(i)));
            }
            // пустые лапы опускаются на время толчка и пока в них оружие
            let up = push <= 0. && grip.is_some_and(|g| g.hands.bare);
            // настоящие висят по швам, как их видят другие, а к глазам поднимаются только на бегу
            let high = if moves.is_some() { run > 0.3 } else { g.go > 0.3 };
            g.bare = if up { g.bare + (high as u8 as f32 - g.bare) * ease(9.) } else { 0. };
            let (bare, step) = (g.bare, g.step);
            let up = up && (high || bare > 0.05);
            grip.filter(|g| up || !g.hands.bare).map(|mut g| {
                if up {
                    if own.is_none() {
                        g.hands.trick.at.y -= (1. - bare) * 5.;
                    }
                    // В такт ногам: левая впереди в начале круга (`clay::RUN`).
                    g.hands.swing = (TAU * (step - 0.06)).cos();
                }
                let tf = g.weapon_transform();
                let eye = tf.to_matrix().inverse() * cam.to_matrix() * Mat4::from_scale(tf.scale);
                pose = m.grip(rest(clay::AIM), eye, g.hands);
                // настоящие лапы не прячем: они сами поднимаются с боков
                if let Some((_, body, base, ..)) = own.as_ref().filter(|_| up) {
                    lifted = true;
                    m.lift(&mut pose, body, eye * cam.to_matrix().inverse() * base.to_matrix(), smooth(bare));
                }
                pose.view_scale = g.view_scale(lens.fov);
                tf
            })
            // пустые лапы видно, только когда толкает: вылетают из нижних углов экрана и опускаются туда же.
            // Плечи под глазом и за ним, поэтому лапа вытянута, а режется вплотную: иначе видно чёрную изнанку контура
            .or_else(|| (push > 0. && hit.is_none()).then(|| {
                lens.near = 0.25;
                if let Some(up) = upright {
                    pose = up;
                }
                let arm = Transform::from_xyz(0., -2.2 - 7. * (1. - push), 0.3).with_rotation(Quat::from_rotation_x(0.22 - FRAC_PI_2)).with_scale(Vec3::new(1., 1.35, 1.));
                cam * arm * Transform::from_translation(-m.lunge())
            }))
        } else {
            // сосед вплотную: камера у него в голове — не рисуем, иначе экран чёрный
            (c.anim != Anim::Hidden && visible).then_some(base)
        };
        if hide != Some(i) && places[i].is_some() {
            g.hook = g.outside.1;
        }
        if hide == Some(i) {
            // Дым и вспышка рисуются камерой мира. Совмещаем их со стволом на экране.
            g.nose = places[i].filter(|_| armed).map(|tf| {
                let tip = cam.rotation.inverse() * (tf.transform_point(m.nose(&pose, gun)) - cam.translation);
                cam.transform_point(tip * pose.view_scale.extend(1.))
            });
        }
        // пока ствол в воздухе, пальцы его не огибают
        if armed && gun != Weapon::Knife && trick.spin == Vec3::ZERO && trick.air == Vec3::ZERO {
            pose.gun = m.gun_index() * if gun == Weapon::Pistol { -1 } else { 1 };
        }
        pose.slide = pose.slide.max(0.92 * (g.kick - 0.32) / 0.68);
        g.show(&mut clays, &pose, arena.tint(i), hide == Some(i));
        g.size(tall(base.translation));
    }
    if hide.is_none() {
        troupe.daze = default();
    }
    troupe.daze.step(hit, &cam, dt);
    let daze = troupe.daze;
    if daze.k > 0. {
        daze.drop(&mut view);
        // лапы и ствол падают вместе с глазами
        let turn = view.rotation * cam.rotation.inverse();
        let fall = Transform::from_translation(view.translation - turn * cam.translation).with_rotation(turn);
        if let Some(at) = hide.and_then(|i| places.get_mut(i)?.as_mut()) {
            *at = fall * *at;
        }
    }
    let real = look.real(&settings);
    for (Skin(i, ink), mut mesh, mut tf, mut vis) in &mut skins {
        let g = &troupe.gait[*i];
        let shape = if hide != Some(*i) {
            Some(g.shape(real && *ink))
        } else if arena.flight(*i).is_some() {
            g.look.and_then(|l| cast.wings.get(&l.0))
        } else {
            g.look.and_then(|l| cast.limbs.get(&l.0).filter(|_| lifted).or_else(|| cast.paws.get(&(l.0, l.2))))
        };
        let shown = places[*i].zip(shape);
        vis.set_if_neq(if shown.is_some() { Visibility::Visible } else { Visibility::Hidden });
        if let Some((base, shape)) = shown {
            *tf = base;
            mesh.set_if_neq(Mesh2d(shape.clone()));
        }
    }
    for (mut mesh, mut tf, mut vis, skin) in &mut trunk {
        // лапы у глаз (`paws`) опущены — видно настоящие, по швам
        let hang = hide.is_some_and(|i| places[i].is_none());
        let shown = own.as_ref().and_then(|o| {
            let shape = if hang { cast.bodies.get(&o.0) } else { cast.trunks.get(&o.0.0) };
            shape.map(|mesh| (mesh, o))
        });
        vis.set_if_neq(if shown.is_some() { Visibility::Visible } else { Visibility::Hidden });
        let Some((shape, (_, pose, base, skins, tint))) = shown else { continue };
        mesh.set_if_neq(Mesh2d(shape.clone()));
        *tf = *base;
        let light = clays.get(&skins[0]).map(|c| c.light);
        if let Some(mut c) = clays.get_mut(&skin.0) {
            if let Some(light) = light {
                Clay::relight(&mut c, &light);
            }
            Clay::animate(c, pose, *tint, true);
        }
    }
}

/// Чушпаны лицом к камере, под ними круги и тени, ствол в лапах, красная метка прицела.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn stand(
    settings: Res<crate::settings::Settings>,
    time: Res<Time>,
    roster: Res<Roster>,
    arena: Res<Arena>,
    troupe: Res<Troupe>,
    cams: Query<&Transform, With<Camera2d>>,
    mut critters: Query<(&Critter, &mut Transform, &Children), Without<Camera2d>>,
    parts: Query<(&Sprite, Has<CritterBody>), With<ChildOf>>,
    mut extra: Query<(&Tag, &mut Transform, &mut Sprite, &mut Visibility), (Without<ChildOf>, Without<Critter>, Without<Camera2d>)>,
    mut spot: Query<(&mut Transform, &mut Sprite, &mut Visibility), (With<Spot>, Without<Tag>, Without<ChildOf>, Without<Critter>, Without<Camera2d>)>,
    mut here: Query<&mut Transform, (With<Here>, Without<Spot>, Without<Tag>, Without<ChildOf>, Without<Critter>, Without<Camera2d>)>,
) {
    let Ok(cam) = cams.single() else { return };
    let t = time.elapsed_secs();
    let from_nest = eyes(&roster) == arena.shooter;
    let turn = space::face(cam, if from_nest { 0.12 } else { 0.25 });
    let dir = aim_dir(arena.aim);
    let (far, on_cover) = ray(EYE, dir, 1500.);
    let hit = EYE + dir * far;
    // (место, номер кадра, отражён) каждого бегуна
    let mut seen = vec![None; arena.players.len()];
    for (c, mut tf, kids) in &mut critters {
        if c.player >= seen.len() {
            continue;
        }
        tf.rotation = turn;
        let mut look = (0, false);
        for k in kids.iter() {
            let Ok((s, body)) = parts.get(k) else { continue };
            if body {
                look = (s.texture_atlas.as_ref().map_or(0, |a| a.index), s.flip_x);
            }
        }
        if c.anim != Anim::Hidden && c.player != arena.shooter {
            seen[c.player] = Some((tf.translation, look));
        }
    }
    let sun = SUN.normalize();
    let cast = Quat::from_mat3(&Mat3::from_cols(-sun.perp().extend(0.), sun.extend(0.), Vec3::Z));
    for (Tag(i, part), mut tf, mut s, mut vis) in &mut extra {
        let r = &arena.players[*i];
        if *part == Part::Shadow && !settings.shadow(cam, tf.translation) {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        if let (Part::Shadow, Some(_), Some(p)) = (part, r.out, troupe.shade(*i, Vec3::Z * 0.4)) {
            // выбывшего со двора уже убрали, а тело ещё лежит
            vis.set_if_neq(Visibility::Visible);
            (tf.translation, tf.rotation) = (p, cast);
            continue;
        }
        let place = seen[*i].filter(|_| match part {
            Part::Shadow => true,
            Part::Ring => !r.done(),
            Part::Danger => !r.done() && !arena.end.over() && hit.truncate().distance(critters_at(&seen, *i)) < 21.,
        });
        vis.set_if_neq(if place.is_some() { Visibility::Visible } else { Visibility::Hidden });
        let Some((p, (frame, flip))) = place else { continue };
        match part {
            Part::Ring => tf.translation = p + Vec3::Z * 0.5,
            Part::Shadow => {
                (tf.translation, tf.rotation) = (p + Vec3::Z * 0.4, cast);
                tf.scale.y = r.tall() / BODY.y;
                s.flip_x = flip != from_nest;
                if let Some(a) = &mut s.texture_atlas {
                    a.index = frame;
                }
            }
            Part::Danger => (tf.translation, tf.rotation) = (p + Vec3::Z * (27.5 + (t * 16.).sin() * 0.6), turn),
        }
    }
    for (mut tf, mut s, mut vis) in &mut spot {
        vis.set_if_neq(if arena.end.over() { Visibility::Hidden } else { Visibility::Visible });
        *tf = if on_cover { Transform::from_translation(hit - dir * 1.5).with_rotation(cam.rotation) } else { Transform::from_translation(hit.truncate().extend(0.7)) };
        s.custom_size = Some(Vec2::splat(15. + (t * 9.).sin() * 0.8));
        s.color.set_alpha(if arena.load > 0.1 { 0.35 } else { 0.95 });
    }
    for mut tf in &mut here {
        *tf = Transform::from_xyz((DOOR.0 + DOOR.1) * 0.5, DEEP - 22., 30. + (t * 4.).sin() * 2.).with_rotation(turn * Quat::from_rotation_z(-FRAC_PI_2));
    }
}

/// У стрелка видны свои лапы, пока глаз не в прицеле.
#[allow(clippy::too_many_arguments)]
fn hold(
    (opts, mouse): (Res<crate::settings::Settings>, Res<ButtonInput<MouseButton>>),
    time: Res<Time>,
    roster: Res<Roster>,
    arena: Res<Arena>,
    view: Res<Eyes>,
    sight: Res<Sight>,
    mut troupe: ResMut<Troupe>,
    cams: Query<&Transform, With<Camera2d>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Ok(cam) = cams.single() else { return };
    let (nest, over, t) = (eyes(&roster) == arena.shooter, arena.end.over(), time.elapsed_secs());
    let kick = if over { 0. } else { recoil(arena.reload - arena.load) };
    troupe.hide = nest.then_some(arena.shooter).or(sight.eyes);
    let g = &mut troupe.gait[arena.shooter];
    g.kick = kick;
    // магазин меняет сам, и это видно со двора; крутит — только для себя
    if g.look.is_some() {
        let (trick, sound) = g.flair.step(time.delta_secs(), Weapon::Rifle, kick, nest && sight.near > 0. || over, nest && opts.active(crate::settings::Bind::Inspect, &keys, &mouse, true), rand::random());
        g.trick = trick;
        if let Some(sound) = sound.filter(|_| nest) {
            sfx.write(sound);
        }
    }
    let trick = g.trick;
    troupe.grip = if nest {
        // раунд кончился — ствола уже нет, и лапам держать нечего
        (opts.on(crate::settings::Opt::Model) && sight.near < LENS && !over).then(|| aimed(cam, &view, 0.63, t, Hands { weapon: Some(Weapon::Rifle), pull: kick, ads: sight.near, trick, ..default() }, Vec2::ZERO, Vec2::ZERO))
    } else {
        sight.eyes.map(|_| bare(cam, &view, t, &sight.stride))
    };
}

fn hitboxes(mut wires: Wires, arena: Res<Arena>, bodies: Query<(&Body, &Transform)>) {
    let boxes = solids(&COVERS);
    let live = bodies.iter().filter(|b| b.0.i != arena.shooter && !arena.players[b.0.i].done()).map(|b| arena.players[b.0.i].target(pos(b.1)));
    wires.draw(boxes, live, Some(arena.shooter), DespawnOnExit(G));
}

/// Лазер стрелка. Пока он перезаряжается, луч тускнеет: можно бежать.
#[allow(clippy::type_complexity)]
fn laser(
    time: Res<Time>,
    roster: Res<Roster>,
    arena: Res<Arena>,
    troupe: Res<Troupe>,
    cams: Query<&Transform, With<Camera2d>>,
    bodies: Query<(&Body, &Transform)>,
    mut beams: Query<(&mut Transform, &mut Sprite, &mut Visibility), (With<Beam>, Without<Glint>, Without<Camera2d>, Without<Body>)>,
    mut glints: Query<(&mut Transform, &mut Sprite, &mut Visibility, &Children), (With<Glint>, Without<Beam>, Without<Camera2d>, Without<Body>)>,
    mut cores: Query<&mut Sprite, (Without<Beam>, Without<Glint>)>,
) {
    let Ok(cam) = cams.single() else { return };
    let me = eyes(&roster);
    let dir = aim_dir(arena.aim);
    let hit = EYE + dir * ray(EYE, dir, 1500.).0;
    let mine = me == arena.shooter;
    let nose = troupe.nose(arena.shooter).unwrap_or(EYE + dir * 9.);
    let shown = if arena.end.over() || mine && troupe.grip.is_none() { Visibility::Hidden } else { Visibility::Visible };
    let ready = arena.load < 0.1;
    let beat = (time.elapsed_secs() * 23.).sin() * 0.5 + 0.5;
    if let Ok((mut tf, mut s, mut vis)) = beams.single_mut() {
        vis.set_if_neq(shown);
        let along = (hit - nose).normalize_or(dir);
        // полоса вдоль луча, шириной к камере
        let side = (cam.translation - nose).cross(along).normalize_or(Vec3::X);
        *tf = Transform::from_translation((nose + hit) * 0.5).with_rotation(Quat::from_mat3(&Mat3::from_cols(along, side, along.cross(side))));
        // своя рука у самого глаза: там луч тоньше
        let wide = if me == arena.shooter { 0.5 } else { 2.2 + beat * 0.3 };
        s.custom_size = Some(Vec2::new(nose.distance(hit), wide));
        s.color.set_alpha(if ready { 0.9 } else { 0.28 });
    }
    if let Ok((mut tf, mut s, mut vis, kids)) = glints.single_mut() {
        vis.set_if_neq(if me == arena.shooter { Visibility::Hidden } else { shown });
        // целятся в меня — блик разгорается
        let mine = bodies.iter().find(|b| b.0.i == me).map_or(f32::INFINITY, |b| b.1.translation.truncate().distance(hit.truncate()));
        let hot = (1. - mine / 45.).clamp(0., 1.);
        *tf = Transform::from_translation(nose + (cam.translation - nose).normalize_or(Vec3::NEG_Y) * 2.).with_rotation(cam.rotation);
        let size = (13. + hot * 16. + beat * 2.) * if ready { 1. } else { 0.55 };
        s.custom_size = Some(Vec2::splat(size));
        s.color.set_alpha(if ready { 0.85 } else { 0.4 });
        for k in kids.iter() {
            if let Ok(mut core) = cores.get_mut(k) {
                core.custom_size = Some(Vec2::splat(size * (0.3 + hot * 0.2)));
            }
        }
    }
}

fn critters_at(seen: &[Option<(Vec3, (usize, bool))>], i: usize) -> Vec2 {
    seen[i].map_or(Vec2::INFINITY, |s| s.0.truncate())
}

/// От дула до точки попадания. В оптике видно только саму искру.
#[allow(clippy::type_complexity)]
pub(crate) fn fly(
    troupe: Res<Troupe>,
    cams: Query<&Transform, With<Camera2d>>,
    mut hits: Query<(&Shot, &Particle, &mut Transform, &mut Sprite, &Children), Without<Camera2d>>,
    mut traces: Query<(&mut Transform, &mut Sprite), (With<Tracer>, Without<Shot>, Without<Camera2d>)>,
) {
    let Ok(cam) = cams.single() else { return };
    for (shot, p, mut tf, mut spark, kids) in &mut hits {
        tf.rotation = cam.rotation;
        spark.color.set_alpha(p.life / TRACE);
        for k in kids.iter() {
            let Ok((mut line, mut s)) = traces.get_mut(k) else { continue };
            let Some(from) = troupe.nose(shot.0) else {
                s.color.set_alpha(0.);
                continue;
            };
            let delta = tf.translation - from;
            let along = delta.normalize_or(Vec3::Y);
            let side = (cam.translation - from).cross(along).normalize_or(Vec3::X);
            line.translation = cam.rotation.inverse() * (-delta * 0.5);
            line.rotation = cam.rotation.inverse() * Quat::from_mat3(&Mat3::from_cols(along, side, along.cross(side)));
            let wide = if troupe.hide == Some(shot.0) { 0.32 } else { 1.3 };
            s.custom_size = Some(Vec2::new(delta.length(), wide));
            s.color.set_alpha(0.85 * p.life / TRACE);
        }
    }
}

/// Экран стрелка (перекрестье, труба, ствол) и полоса двора.
#[allow(clippy::type_complexity)]
fn screen(
    (options, reticles): (Res<crate::settings::Settings>, Res<crate::settings::reticle::Reticles>),
    arena: Res<Arena>,
    sight: Res<Sight>,
    bodies: Query<(&Body, &Transform)>,
    mut cross: Query<(&mut Node, &mut ImageNode), (With<Cross>, Without<Face>)>,
    mut tube: Query<&mut Visibility, With<Scope>>,
    mut faces: Query<(&Face, &mut Node, &mut ImageNode), Without<Cross>>,
) {
    let close = sight.near >= LENS;
    let load = (arena.load / arena.reload).clamp(0., 1.);
    for (mut n, mut img) in &mut cross {
        use crate::settings::Opt;
        let size = Val::Px(112. + if options.on(Opt::Dynamic) { load * 90. } else { 0. });
        (n.width, n.height) = (size, size);
        img.image = reticles.cross.clone();
        let alpha = if close && options.on(Opt::Hide) {
            0.
        } else if load > 0. {
            0.45
        } else {
            1.
        };
        img.color = Color::WHITE.with_alpha(alpha * options.factor(Opt::Opacity));
    }
    for mut v in &mut tube {
        v.set_if_neq(if close { Visibility::Visible } else { Visibility::Hidden });
    }
    for (Face(i), mut n, mut img) in &mut faces {
        let r = &arena.players[*i];
        let y = bodies.iter().find(|b| b.0.i == *i).map_or(0., |b| b.1.translation.y);
        n.left = Val::Percent(if r.home.is_some() { 100. } else { (y / DEEP).clamp(0., 1.) * 100. });
        let color = if r.out.is_some() { Color::srgba(0.35, 0.45, 0.6, 0.55) } else { Color::WHITE };
        if img.color != color {
            img.color = color;
        }
    }
}

/// Для проверки: щёлкнул левой и держит W, сколько нужно стрелке «влево», чтобы повернуть на четверть. Что уйдёт в игру.
#[cfg(test)]
pub(super) fn walk_once(w: &mut World, inside: bool, button: MouseButton) -> Intent {
    w.init_resource::<Effects>();
    let mut time = Time::<Real>::default();
    time.update_with_duration(default());
    time.update_with_duration(std::time::Duration::from_secs_f32(FRAC_PI_2 / 2.6));
    w.insert_resource(time);
    w.insert_resource(State::new(AppState::MiniGame));
    w.insert_resource(Inside(inside));
    w.insert_resource(Sight { look: AHEAD, tall: BODY.y, ..default() });
    let mut mouse = ButtonInput::default();
    mouse.press(button);
    w.insert_resource(mouse);
    w.init_resource::<crate::settings::Settings>();
    w.init_resource::<AccumulatedMouseMotion>();
    w.init_resource::<Messages<MouseWheel>>();
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::ArrowLeft);
    w.insert_resource(keys);
    let mut local = LocalInput::default();
    // кнопки мыши читает общий ввод, вид — только взгляд
    let read = |w: &World| crate::flow::keyboard_intent(w.resource(), &default(), w.resource());
    local.it = Intent { mv: Vec2::Y, ..read(w) };
    w.insert_resource(local);
    let id = w.register_system(take_aim);
    w.run_system(id).unwrap();
    w.resource::<LocalInput>().it
}

/// По одному пикселю от центра окна до обоих краёв. В оптике шаг мельче, углы всё ещё доступны.
#[cfg(test)]
#[test]
fn sniper_mouse_reaches_both_corners_even_in_scope() {
    use crate::settings::{Opt, Settings};
    let mut prefs = Settings::default();
    prefs.change(Opt::Scope, 25);
    for near in [0., 1.] {
        for side in [-1., 1.] {
            let mut sight = Sight { near, ..default() };
            let mut filter = Vec2::ZERO;
            let p = Vec2::new(-side * HALF, DEEP - 7.);
            let want = aim_at(p.extend(9.));
            let speed = prefs.zoom_speed(near, true);
            let mut last = 0.;
            let mut hit = false;
            for i in 1..640 {
                let cursor = Vec2::new(0.5 + side * i as f32 / 1280., 0.5 - want.y / (2. * speed));
                sight.move_cursor(cursor, &prefs, &mut filter, 1. / 60.);
                let aim = sight.aim();
                assert!(aim.x * side > last && aim.x.abs() <= 1.);
                last = aim.x * side;
                if i == 1 {
                    assert!((last * YAW * 640. - FINE_YAW * speed).abs() < 0.001);
                }
                hit |= touch(EYE, aim_dir(aim), p, BODY.y).is_some();
            }
            assert!(hit && last > want.x.abs(), "угол {p}, оптика {near}");
        }
    }
}

/// Медленно — лапы не скользят, быстро — не мельтешат, но быстрее бежит — чаще перебирает.
#[cfg(test)]
#[test]
fn legs_do_not_flicker() {
    assert_eq!(cadence(0.8), 0.8);
    assert!((1..50).all(|k| cadence(k as f32 * 0.1) > cadence(k as f32 * 0.1 - 0.1)) && cadence(5.) < 2.);
}

#[cfg(test)]
#[test]
fn weapon_framing_is_independent_of_world_fov() {
    assert_eq!(Eyes::default().fov, 90.);
    assert_eq!(crate::settings::Settings::default().val(crate::settings::Opt::Fov), 90);
    for gun in Weapon::ALL {
        for ads in [0., 0.35, LENS, 1.] {
            let hands = Hands { weapon: Some(gun), ads, ..default() };
            for left in [false, true] {
                let view = Eyes { left, ..default() };
                let grip = aimed(&Transform::IDENTITY, &view, 0.41, 0., hands, Vec2::ZERO, Vec2::ZERO);
                let screen = |degrees: f32| {
                    let fov = narrow(degrees.to_radians(), gun, ads, 0.);
                    grip.view_scale(fov) / (fov * 0.5).tan()
                };
                let target = screen(90.);
                assert_eq!(target.x, if left { -target.y } else { target.y });
                for degrees in 30..=110 {
                    assert!(screen(degrees as f32).distance(target) < 1e-5, "{gun:?} {ads} {degrees}°");
                }
            }
        }
    }
}

/// Вскинул — середина стекла (у винтовки — окуляр и объектив) на одной линии с перекрестьем, а обзор сужается без скачка и там, где ствол сменяет труба.
#[cfg(test)]
#[test]
fn sights_meet_the_crosshair() {
    for (gun, rear, front) in [
        (Weapon::Ak, Vec3::new(0., 1.95, 3.18), Vec3::new(0., 3.2, 3.18)),
        (Weapon::Pistol, Vec3::new(0., -0.24, 2.04), Vec3::new(0., 0.16, 2.04)),
        (Weapon::Rifle, Vec3::new(0., -1.75, 2.98), Vec3::new(0., 5.6, 2.98)),
    ] {
        let hands = Hands { weapon: Some(gun), ads: 1., ..default() };
        for down in [0., 0.85, DOWN, FRAC_PI_2] {
            let cam = Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2 - down));
            let grip = aimed(&cam, &Eyes::default(), 0.41, 0.3, hands, Vec2::ZERO, Vec2::ZERO);
            for p in [rear, front] {
                let p = cam.rotation.inverse() * grip.at.transform_point(p - HELD_CENTER);
                assert!(p.z < -1. && (p.truncate() / p.z).length() < 0.002, "{gun:?} {down}: прицел в стороне, {p}");
            }
        }
        // и с бедра, и на бегу ствол смотрит вперёд, а не вбок, и не завален
        for run in [0., 0.5, 1.] {
            let hip = aimed(&Transform::IDENTITY, &Eyes::default(), 0.41, 0., Hands { ads: 0., run, ..hands }, Vec2::ZERO, Vec2::ZERO).at.rotation;
            assert!((hip * Vec3::Y).x.abs() < 0.15 && (hip * Vec3::X).y.abs() < 0.15, "{gun:?}: стоит криво на {run}, {hip}");
        }
        let (mut ads, mut was) = (0., 1.05);
        while ads < 1. {
            lift(&mut ads, true, gun, 1. / 240.);
            let now = narrow(1.05, gun, ads, 0.);
            assert!(now <= was + 1e-4 && was - now < 0.06, "{gun:?}: обзор скачет на {ads}: {was} → {now}");
            was = now;
        }
        assert!(was < 0.9);
    }
}

/// Стены от раунда к раунду исписаны по-разному, а то и чистые, и сетке двора это ничего не стоит.
#[cfg(test)]
#[test]
fn walls_are_repainted_for_free() {
    let mut rng = GameRng(rand::SeedableRng::seed_from_u64(3));
    let (mut tags, mut clean) = (std::collections::HashSet::new(), 0);
    for _ in 0..60 {
        rng.f();
        repaint(&rng);
        let mut s = Shape::new(leaf::LEAF);
        house(&mut s, Vec2::ZERO, (9, 80.), 0., 5, 1.);
        // 22 панели по пять этажей с карнизом и крыша, остальное — надписи
        let n = s.len() / 4 - (22 * 6 + 1);
        assert!(n <= 10, "{n}");
        let spots: Vec<_> = s.triangles().iter().filter(|t| leaf::SAYINGS.iter().any(|(c, _)| t.1[0] * leaf::LEAF == Vec2::new(c[0], c[1]))).map(|t| (t.0[0].x as i32, t.1[0].to_array().map(f32::to_bits))).collect();
        clean += (n < 3) as usize;
        tags.insert(spots);
    }
    assert!(tags.len() > 50 && clean > 5, "{} {clean}", tags.len());
    let (all, tall) = (yard().len() / 4, leaf::LEAF.y);
    let said = yard().triangles().iter().filter(|t| leaf::SAYINGS.iter().chain(&leaf::BOX_SAYINGS).chain(&leaf::BOOTH_SAYINGS).any(|(c, _)| t.1.iter().any(|uv| (*uv * leaf::LEAF).distance(Vec2::new(c[0], c[1])) < 0.1))).count() / 2;
    println!("граней во дворе {all}, надписей {said}");
    assert!(said * 50 < all && tall <= 2688., "{said} из {all}");
}
