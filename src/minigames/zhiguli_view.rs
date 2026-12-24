//! Картинка «Жигулей»: вечерний двор вокруг трассы, машины с водителями, камера за кормой или из салона, приборы и финиш.
//! На игру не влияет: после своего финиша время на этом экране замедляется, а гонка идёт как шла.
use super::*;
use crate::{
    art::{self, Art, ArtLoader, CHARACTERS, HATS, Sheet},
    audio::AudioSettings,
    clay::{self, Clay, Drive},
    flow::{AppState, Paused},
    minigames::{
        balkon::{
            Prop,
            view::{self as cast, Cast, Skin, Stage, Troupe, around, cover, hedge, house, lay, leaf, part, sprite, stamp, tree},
        },
        on_screen,
    },
    motor::{Gearbox, Mix, Motors, Tone},
    space::{self, Depth3d, Light, Shape, Sheet3d, mark},
    ui::{self, HUD_TEXT, Icon, T_GOLD, T_INK, T_ORANGE, T_RED},
};
use bevy::{audio::{AudioPlayer, AudioSink, AudioSinkPlayback, PlaybackSettings, Volume}, asset::RenderAssetUsages, camera::visibility::NoFrustumCulling, color::Mix as _, mesh::Mesh2d, ui::{UiTransform, Val2}};
use std::collections::VecDeque;
use std::f32::consts::FRAC_PI_2;

/// Ось колёс от середины, борт от оси машины, радиус — в метрах, как в развёртке `tools/zhiguli.html`.
const WHEELS: [Vec2; 4] = [Vec2::new(1.21, 0.69), Vec2::new(1.21, -0.69), Vec2::new(-1.21, 0.69), Vec2::new(-1.21, -0.69)];
const RIM: f32 = 0.315;
/// Как долго после финиша время почти стоит и когда выезжает таблица.
const FREEZE: f32 = 1.7;
const TABLE: f32 = 2.4;
/// Следы шин: кусков сетки и полос в каждом. Старые затирает новыми.
const CHUNKS: usize = 16;
const STRIPS: usize = 96;

/// Листы держим от раунда к раунду, иначе следующий начинается с пустого двора.
#[derive(Resource, Clone)]
pub(super) struct Leaves([Handle<Image>; 5]);

/// Смотрим из салона: переключает V, держится до выхода из игры.
/// CHUSHPANY_CAB=1 — сразу из салона: посмотреть в автоигре, где нажимать некому.
#[derive(Resource, Clone)]
struct Inside(bool);
impl Default for Inside {
    fn default() -> Self {
        Inside(std::env::var_os("CHUSHPANY_CAB").is_some())
    }
}

/// Водителей одевает и держит та же труппа, что на «Балконе», а сажает за руль `seat`.
impl Stage for Race {
    const GAME: Game = G;
    fn light(&self) -> Light {
        light()
    }
    fn armed(&self, _: usize) -> bool {
        false
    }
    fn aim(&self, _: usize) -> Option<Vec3> {
        None
    }
    fn vel(&self, i: usize) -> Vec2 {
        self.cars[i].vel
    }
    fn tint(&self, _: usize) -> LinearRgba {
        LinearRgba::WHITE
    }
}

/// Машина, какой она видна в этом кадре.
#[derive(Clone, Default)]
struct Look {
    at: Vec2,
    rot: Quat,
    steer: f32,
    vel: Vec2,
    /// Ускорение вдоль и влево: водителя мотает.
    acc: Vec2,
    beta: f32,
    slip: f32,
    skid: f32,
    hit: f32,
    off: bool,
    stop: bool,
    /// Для мотора: скорость вдоль машины, газ, выжато ли сцепление, буксует ли.
    along: f32,
    gas: f32,
    free: bool,
    spin: f32,
    /// Прозрачность: 1 — обычная.
    veil: f32,
}

/// Что помнит экран.
#[derive(Resource, Default)]
struct Show {
    /// Часы экрана и время, которое он показывает: после финиша отстаёт и догоняет.
    now: f32,
    seen: f32,
    past: VecDeque<(f32, Vec<Look>)>,
    cars: Vec<Look>,
    /// Сколько прошло после своего финиша (или конца времени).
    fin: Option<f32>,
    /// Как быстро идёт показ.
    rate: f32,
    /// Насколько повернулись передние и задние колёса.
    roll: Vec<Vec2>,
    // камера: курс, угол зрения, тряска, облёт перед стартом (1 — облёт, 0 — за кормой)
    yaw: f32,
    fov: f32,
    shake: f32,
    orbit: f32,
    /// Камера в салоне; куда повёрнута голова.
    cab: bool,
    gaze: f32,
    /// Насколько повёрнуты рули, радианы (плюс — влево), и как раскачалась ёлочка: угол и скорость.
    helm: Vec<f32>,
    pine: [Vec2; 2],
    /// Кто сидит (чушпан, шапка) и где у него макушка.
    crown: Vec<((usize, usize), f32)>,
    // следы шин: где каждое колесо чертило, вершины, куда писать дальше
    last: Vec<[Option<Vec2>; 4]>,
    ink: Vec<Vec<[f32; 3]>>,
    next: usize,
    puff: f32,
    /// Осенний лист; какой удар уже отмечен звездой.
    leaf: Handle<Image>,
    bump: Vec<f32>,
    needle: f32,
    lap: i32,
    pop: f32,
    motors: Vec<Gearbox>,
}

#[derive(Component, Clone)]
struct Bit(usize, What);
#[derive(Clone, Copy, PartialEq)]
enum What {
    Shell,
    /// Стёкла: изнутри своих не видно.
    Glass,
    Cabin,
    /// Руль.
    Helm,
    /// Приборы и их стрелки на своей торпеде, ёлочка под зеркалом.
    Dial(usize),
    Hand(usize),
    Pine,
    Wheel(usize),
    Shadow,
    /// Красный отсвет стоп-сигналов на асфальте.
    Glow,
    /// Клин света перед чужой машиной (своя светит по-настоящему, в шейдере).
    Beam,
    /// Фара и стоп-сигнал: слева или справа.
    Lamp(f32),
    Stop(f32),
}
/// Всё, что освещают фары.
#[derive(Component, Clone)]
struct Lit;
#[derive(Component, Clone)]
struct Marks(usize);
/// Клуб дыма или пыли, звезда удара: сколько жить, размер.
#[derive(Component, Clone)]
struct Puff(f32, f32);
/// Осенний лист из-под колёс: сколько жить, как кувыркается.
#[derive(Component, Clone)]
struct Flake(f32, Vec3);
/// Болельщик за оградой.
#[derive(Component, Clone)]
struct Fan(usize, Vec2);
// приборы
#[derive(Component, Clone)]
struct Dash(bool);
/// Спидометр в углу: из салона он не нужен, там свой.
#[derive(Component, Clone)]
struct Gauge;
/// Радар соседей и машина на нём.
#[derive(Component, Clone)]
struct Radar;
#[derive(Component, Clone)]
struct Blip(usize);
#[derive(Component, Clone)]
struct Face(usize);
#[derive(Component, Clone)]
struct Pin(usize);
#[derive(Component, Clone)]
struct Needle;
#[derive(Component, Clone)]
struct Speed;
#[derive(Component, Clone)]
struct Brake;
#[derive(Component, Clone)]
struct LapNum;
#[derive(Component, Clone)]
struct LapBar(i32);
// финиш
#[derive(Component, Clone)]
struct Medal;
#[derive(Component, Clone)]
struct Board;
#[derive(Component, Clone)]
struct Line(usize, Cell);
#[derive(Clone, Copy, PartialEq)]
enum Cell {
    Row,
    Place,
    Time,
    Gap,
    Road,
    Way,
    Lost,
}

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Bit>();
    r.comp::<Lit>();
    r.comp::<Marks>();
    r.comp::<Puff>();
    r.comp::<Flake>();
    r.comp::<Fan>();
    r.comp::<Dash>();
    r.comp::<Gauge>();
    r.comp::<Radar>();
    r.comp::<Blip>();
    r.comp::<Face>();
    r.comp::<Pin>();
    r.comp::<Needle>();
    r.comp::<Speed>();
    r.comp::<Brake>();
    r.comp::<LapNum>();
    r.comp::<LapBar>();
    r.comp::<Medal>();
    r.comp::<Board>();
    r.comp::<Line>();
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Show>()
        .init_resource::<Inside>()
        .add_systems(OnEnter(G), setup)
        .add_systems(OnEnter(AppState::Results), |mut commands: Commands| commands.remove_resource::<Leaves>())
        .add_systems(OnExit(G), space::leave)
        .add_systems(EachFrame, (peek, watch, camera, dress, cast::dress::<Race>, seat, trail, smoke, cheer, hum, dash, radar, finish).chain().run_if(on_screen(G)));
}

/// Краска машины — масть чушпана, в порядке `CHARACTERS`.
#[rustfmt::skip]
const PAINT: [u32; art::CHARACTERS.len()] = [
    0x8b98a8, // Шнырь: серая шерсть
    0x4f8fc4, // Батон: сизый
    0xe794a2, // Сёма: розовые уши
    0x5b4db0, // Карга: вороной с синим отливом
    0x7fae45, // Зина: зелёный
    0xf4f0e8, // Дохлик: белый
    0xf5c02e, // Базар: жёлтый клюв
    0x9c3b66, // Висяк: сливовый
    0xee6a24, // Фифа: рыжий
    0xb5763c, // Блоха: подпалины
    0xe8d29a, // Пушок: кремовый
    0x44424e, // Очкарик: чёрный бархат
];

/// Двое одинаковых чушпанов: второму — его цвет игрока, иначе машины не различить.
fn paint(roster: &Roster, i: usize) -> Color {
    let who = roster.players[i].character;
    if roster.players[..i].iter().any(|p| p.character == who) {
        return roster.players[i].color;
    }
    let [_, r, g, b] = PAINT[who].to_be_bytes();
    Color::srgb_u8(r, g, b)
}

/// Чьими глазами смотрим; в автоигре «меня» нет — глазами первого.
fn eyes(roster: &Roster) -> usize {
    roster.me().unwrap_or(0)
}

/// Место у трассы в единицах мира: метр пути, сдвиг влево от осевой.
fn spot(d: f32, lane: f32) -> (Vec2, f32) {
    let (p, way) = track().pose(d, lane);
    (p * U, way.to_angle())
}

/// Зерно: 0..1, у одного номера всегда одно и то же.
fn chance(i: usize, seed: f32) -> f32 {
    ((i as f32 * 12.98 + seed * 78.23).sin() * 43758.5).rem_euclid(1.)
}

// ---------------------------------------------------------------- двор

/// Фонари вдоль трассы: метр пути и сторона (плюс — слева). Стоят внутри поворота, светят на дорогу.
fn lamps() -> impl Iterator<Item = (f32, f32)> {
    (0..18).map(|i| (i as f32 + 0.35) * track().lap / 18.).map(|d| (d, if track().curve(d) > 0. { 1. } else { -1. }))
}

fn light() -> Light {
    Light::new(lamps().map(|(d, side)| spot(d, side * (WALL - 4.2)).0.extend(122.)), Vec2::new(900., 3000.))
}

/// Далеко ли от осевой, метров.
fn off_road(p: Vec2) -> f32 {
    track().p.iter().map(|q| q.distance_squared(p)).fold(f32::MAX, f32::min).sqrt()
}

/// Асфальт: полоса вдоль осевой, рисунок туда и обратно, поэтому без швов.
fn road(s: &mut Shape) {
    let n = track().p.len();
    let u = |i: usize| ((i as f32 * 18. / n as f32 + 1.).rem_euclid(2.) - 1.).abs();
    for i in 0..n {
        let [a, b] = [i, i + 1].map(|i| i as f32 * track().ds);
        let v = [(a, ROAD), (b, ROAD), (b, -ROAD), (a, -ROAD)].map(|(d, l)| spot(d, l).0.extend(0.25));
        s.quad(v, [u(i), 0.02, u(i + 1), 0.78], Vec3::splat(1.1));
    }
}

const RED: Vec3 = Vec3::new(0.80, 0.27, 0.19);
const CREAM: Vec3 = Vec3::new(0.95, 0.88, 0.72);
const DARK: Vec3 = Vec3::new(0.10, 0.11, 0.12);

/// Поперёк дороги: клетчатая черта и ворота с флажками.
fn gate(s: &mut Shape) {
    let on = |d: f32, l: f32, z: f32| spot(d, l).0.extend(z);
    let n = 22;
    for i in 0..n {
        let [a, b] = [i, i + 1].map(|i| ROAD - 0.35 - i as f32 * (2. * ROAD - 0.7) / n as f32);
        for k in 0..3 {
            let (c, d) = (k as f32 * 0.6, k as f32 * 0.6 + 0.6);
            s.plain([on(d, a, 0.4), on(d, b, 0.4), on(c, b, 0.4), on(c, a, 0.4)], if (i + k) % 2 == 0 { DARK } else { CREAM });
        }
    }
    let (mid, yaw) = spot(1.8, 0.);
    let from = s.len();
    let wide = (WALL + 0.5) * U;
    for side in [-1., 1.] {
        s.solid(Vec3::new(side * wide, 0., 0.), Vec3::new(9., 9., 84.), 0., [leaf::BLOCK_END; 4], None, 1.05);
        s.solid(Vec3::new(side * wide, 0., 0.), Vec3::new(17., 17., 9.), 0., [leaf::SLABS; 4], Some(leaf::SLABS), 0.9);
        s.solid(Vec3::new(side * wide, 0., 84.), Vec3::new(13., 13., 5.), 0., [leaf::SLAB; 4], Some(leaf::ROOF), 1.);
    }
    // полотно в клетку с двух сторон, по краям — лампочки, как у ларька
    let (z0, z1, m) = (59., 80., 26);
    let box_ = s.len();
    s.block(Vec3::new(0., 0., z0), Vec3::new(wide * 2., 4., z1 - z0), 0., [leaf::SLAB; 4], Some(leaf::SLAB), 0.8);
    s.hull(box_);
    for i in 0..m {
        let [a, b] = [i, i + 1].map(|i| -wide + 6. + i as f32 * (wide * 2. - 12.) / m as f32);
        for k in 0..3 {
            let [lo, hi] = [k, k + 1].map(|k| z0 + 1.2 + k as f32 * (z1 - z0 - 2.4) / 3.);
            for y in [-2.2, 2.2] {
                s.plain([Vec3::new(a, y, hi), Vec3::new(b, y, hi), Vec3::new(b, y, lo), Vec3::new(a, y, lo)], if (i + k) % 2 == 0 { DARK } else { CREAM });
            }
        }
    }
    let bulbs = part(leaf::KIOSK_SIGN, (0.015, 0.3), (0., 1.));
    for z in [z0 - 4., z1] {
        for i in 0..6 {
            let w = (wide * 2. - 9.) / 6.;
            s.solid(Vec3::new((i as f32 - 2.5) * w, 0., z), Vec3::new(w, 5.4, 4.), 0., [bulbs; 4], Some(leaf::SLAB), 1.15);
        }
    }
    s.turn(from, mid.extend(0.), yaw + FRAC_PI_2);
}

/// Верёвка с флажками поперёк дороги.
fn bunting(s: &mut Shape, d: f32, turn: f32) {
    let (a, b) = (spot(d, WALL + 0.6).0.extend(66.), spot(d + turn, -WALL - 0.6).0.extend(66.));
    for p in [a, b] {
        s.solid(p.with_z(0.), Vec3::new(3., 3., 67.), 0., [leaf::CHIMNEY; 4], None, 0.8);
    }
    let sag = |t: f32| a.lerp(b, t) - Vec3::Z * 4. * t * (1. - t) * 17.;
    let n = 20;
    for i in 0..n {
        let (p, q) = (sag(i as f32 / n as f32), sag((i + 1) as f32 / n as f32));
        s.plain([p, q, q - Vec3::Z * 0.7, p - Vec3::Z * 0.7], DARK);
        let (l, r) = (p.lerp(q, 0.12), p.lerp(q, 0.88));
        let tip = p.lerp(q, 0.5) - Vec3::Z * 12.;
        // тушь по краю: тёмный флажок чуть больше и чуть позади с обеих сторон
        let back = (b - a).cross(Vec3::Z).normalize() * 0.25;
        for k in [-1., 1.] {
            s.plain([l - (r - l) * 0.09 + back * k, r + (r - l) * 0.09 + back * k, tip - Vec3::Z * 1.8 + back * k, tip - Vec3::Z * 1.8 + back * k], DARK);
            s.plain([l + back * k * 2., r + back * k * 2., tip + back * k * 2., tip + back * k * 2.], [RED, Vec3::new(0.93, 0.68, 0.26), CREAM, Vec3::new(0.30, 0.56, 0.62)][i % 4]);
        }
    }
}

/// Двор нарезан на участки: что за спиной, то не рисуется.
const CELLS: usize = 12;
const CELL: f32 = 450.;
/// Кроны грубее, чем в «Балконе»: деревьев полсотни, и мимо них летят.
const BELTS: usize = 6;
fn cell(p: Vec2) -> usize {
    ((p.x / CELL + 3.).clamp(0., 5.)) as usize * 2 + (p.y > 0.) as usize
}

/// Весь двор, кроме асфальта и неба. Второе — тени под предметами: где и какого размера.
fn yard() -> (Vec<Shape>, Vec<(Vec2, Vec2, f32)>) {
    let (t, mut yard, mut shades) = (track(), (0..CELLS).map(|_| Shape::new(leaf::LEAF)).collect::<Vec<_>>(), vec![]);
    // поребрик: камень через камень красный, со стороны дороги виден бок
    let n = t.p.len();
    for i in 0..n {
        let [a, b] = [i, i + 1].map(|i| i as f32 * t.ds);
        let s = &mut yard[cell(spot(a, 0.).0)];
        let paint = if i % 2 == 0 { Vec3::new(1.02, 0.36, 0.26) } else { Vec3::new(1.25, 1.2, 1.06) };
        for side in [-1., 1.] {
            let v = |d: f32, l: f32, z: f32| spot(d, side * l).0.extend(z);
            let (inner, outer, top) = (ROAD - 0.3, ROAD + 0.42, 1.5);
            s.quad([v(a, outer, top), v(b, outer, top), v(b, inner, top), v(a, inner, top)], leaf::KERB, paint);
            s.quad([v(a, inner, top), v(b, inner, top), v(b, inner, 0.), v(a, inner, 0.)], leaf::KERB, paint * 0.62);
            // щель между камнями и тень у асфальта
            s.plain([v(b - 0.05, outer, top + 0.05), v(b, outer, top + 0.05), v(b, inner, top + 0.05), v(b - 0.05, inner, top + 0.05)], DARK);
            s.plain([v(a, inner, 0.32), v(b, inner, 0.32), v(b, inner - 0.1, 0.32), v(a, inner - 0.1, 0.32)], DARK);
        }
        // осевая: штрихи краской, стёртые по-разному
        if i % 4 < 2 {
            let w = 0.07 + 0.03 * chance(i, 3.);
            let v = |d: f32, l: f32| spot(d, l).0.extend(0.38);
            s.plain([v(a, w), v(b, w), v(b, -w), v(a, -w)], Vec3::new(0.78, 0.66, 0.44) * (0.75 + 0.25 * chance(i, 5.)));
        }
    }
    gate(&mut yard[cell(spot(0., 0.).0)]);
    // люки, заплаты и мел на дороге
    for (d, lane, size, cut) in [
        (22., 2.6, Vec2::new(46., 30.), leaf::PATCH), (47., -3., Vec2::splat(11.), leaf::HATCH), (88., -2.4, Vec2::new(40., 28.), leaf::PATCH),
        (118., 3.2, Vec2::splat(11.), leaf::HATCH), (150., 2., Vec2::new(52., 30.), leaf::PATCH), (196., -3.4, Vec2::new(18., 48.), leaf::HOPSCOTCH),
        (236., 2.8, Vec2::splat(11.), leaf::HATCH), (268., -1.8, Vec2::new(46., 30.), leaf::PATCH), (312., 3., Vec2::new(34., 26.), leaf::CHALK),
        (344., -3.2, Vec2::splat(11.), leaf::HATCH), (386., 1.6, Vec2::new(44., 30.), leaf::PATCH),
    ] {
        let (at, yaw) = spot(d, lane);
        let turn = Vec2::from_angle(yaw + lane * 0.07);
        yard[cell(at)].quad([(-1., 1.), (1., 1.), (1., -1.), (-1., -1.)].map(|(x, y)| (at + turn.rotate(size * 0.5 * Vec2::new(x, y))).extend(0.33)), cut, Vec3::ONE);
    }
    // ограда: снаружи поворота — полосатые блоки, на прочем — бетонный забор и кусты
    for side in [-1., 1.] {
        let mut d = 0.;
        while d < t.lap - 0.5 {
            let k = t.curve(d) * side;
            let turn = k < -0.012;
            let green = !turn && (d / 34.) as i32 % 3 == 1;
            let size = if turn { Vec3::new(46., 9., 11.5) } else if green { Vec3::new(52., 7., 15.) } else { Vec3::new(48., 3., 17.) };
            // по внешней стороне путь длиннее, чем по осевой
            let step = (size.x / U / (1. - k * WALL)).min(t.lap - d);
            let (at, yaw) = spot(d + step * 0.5, side * (WALL + size.y * 0.5 / U));
            let yaw = yaw + if side > 0. { 0. } else { std::f32::consts::PI };
            let s = &mut yard[cell(at)];
            if turn {
                s.solid(at.extend(0.), size, yaw, around(leaf::BLOCK_SIDE, leaf::BLOCK_END), Some(leaf::BLOCK_TOP), 1.);
            } else if green {
                hedge(s, at.extend(0.), size, yaw);
            } else {
                s.solid(at.extend(0.), size, yaw, around(leaf::FENCE, part(leaf::FENCE, (0., 0.06), (0., 1.))), Some(part(leaf::FENCE, (0.03, 0.97), (0., 0.06))), 1.);
            }
            d += step;
        }
    }
    // двор замкнут домами, за ними — кварталы повыше, тающие в дымке
    let mut home = |at: Vec2, size, yaw, floors, k| house(&mut yard[cell(at)], at, size, yaw, floors, k);
    for (i, x) in (-3..=3).enumerate() {
        let x = x as f32 * 372.;
        home(Vec2::new(x, 736. + 26. * chance(i, 1.)), (9, 60.), 0., 4 + (i * 5) % 3, 0.95);
        home(Vec2::new(x + 40., -752. - 26. * chance(i, 2.)), (9, 60.), std::f32::consts::PI, 4 + (i * 7 + 1) % 3, 0.9);
        home(Vec2::new(x * 1.25 + 90., 1180.), (9, 80.), 0., 9 + i % 4, 0.8);
        home(Vec2::new(x * 1.25 - 60., -1200.), (9, 80.), std::f32::consts::PI, 9 + (i * 3) % 4, 0.8);
    }
    for side in [-1., 1.] {
        for (i, y) in [-396., 0., 396.].into_iter().enumerate() {
            home(Vec2::new(side * 1370., y), (9, 60.), -side * FRAC_PI_2, 5 + i % 2, if side < 0. { 0.84 } else { 0.94 });
            home(Vec2::new(side * 1840., y * 1.5 + 70.), (9, 80.), -side * FRAC_PI_2, 10 + i, 0.8);
        }
    }
    // фонари и флажки
    for (d, side) in lamps() {
        let (at, yaw) = spot(d, side * (WALL + 0.75));
        yard[cell(at)].board(at.extend(0.), Vec3::new(27., 1.6, 66.), yaw - side * FRAC_PI_2, leaf::LAMP, 1.1);
        shades.push((at, Vec2::splat(20.), 0.5));
    }
    for (d, turn) in [(52., 2.), (163., -3.), (262., 2.), (372., -2.)] {
        bunting(&mut yard[cell(spot(d, 0.).0)], d, turn);
    }
    // во дворе: гаражи, ларёк, автобус, площадка, деревья — где хватает места, лицом к трассе
    enum Thing {
        Cover(Prop),
        Board(space::Cut, Vec3),
        Boiler,
        Tree(f32),
    }
    use Thing::*;
    let things = [
        Cover(Prop::Garage), Tree(92.), Cover(Prop::Kiosk), Board(leaf::SLIDE, Vec3::new(60., 2., 42.)), Cover(Prop::Bus), Tree(84.), Cover(Prop::Container), Board(leaf::SWING, Vec3::new(60., 2., 40.)),
        Tree(98.), Cover(Prop::Car), Boiler, Board(leaf::ROCKET, Vec3::new(34., 2., 42.)), Cover(Prop::Bins), Tree(88.), Cover(Prop::Garage), Board(leaf::MUSHROOM, Vec3::new(44., 2., 30.)), Cover(Prop::Crates),
        Tree(80.), Cover(Prop::Carpet), Board(leaf::BENCH, Vec3::new(40., 4., 22.)), Cover(Prop::Tires),
    ];
    let mut put: Vec<(Vec2, f32)> = vec![];
    for i in 0..1400 {
        let at = Vec2::new((i as f32 * 61.803).rem_euclid(200.) - 100., (i as f32 * 38.196).rem_euclid(104.) - 52.);
        let k = put.len();
        let thing = &things[k % things.len()];
        let r = match thing {
            Cover(p) => p.size().truncate().length() * 0.5 / U,
            Board(_, size) => size.x * 0.5 / U,
            Boiler => 3.4,
            Tree(_) => 2.2,
        };
        // за последним рядом фонарей дома: не втыкаем в них
        if at.y.abs() > 56. || off_road(at) < WALL + r + 1.4 || put.iter().any(|o| o.0.distance(at) < o.1 + r + 1.2) {
            continue;
        }
        put.push((at, r));
        let near = t.p.iter().min_by(|a, b| a.distance_squared(at).total_cmp(&b.distance_squared(at))).unwrap();
        let yaw = (*near - at).to_angle() + FRAC_PI_2 + (chance(i, 4.) - 0.5) * 0.5;
        let s = &mut yard[cell(at * U)];
        let from = s.len();
        match *thing {
            Cover(p) => cover(s, p, Vec2::ZERO),
            Board(cut, size) => s.board(Vec3::ZERO, size, 0., cut, 1.1),
            Boiler => s.solid(Vec3::ZERO, Vec3::new(62., 36., 32.), 0., around(leaf::BOILER, part(leaf::BOILER, (0., 0.38), (0., 0.55))), Some(leaf::ROOF), 1.),
            Tree(h) => tree(s, Vec2::ZERO, h, k as f32 * 1.3, BELTS),
        }
        s.turn(from, (at * U).extend(0.), if let Tree(_) = thing { 0. } else { yaw });
        shades.push((at * U, Vec2::splat(r * 2.9 * U), if let Tree(_) = thing { 0.6 } else { 0.5 }));
    }
    // деревья вдоль домов
    for i in 0..26 {
        let side = if i % 2 == 0 { 1. } else { -1. };
        let at = Vec2::new(-1240. + i as f32 * 100. + 40. * chance(i, 7.), side * (610. + 34. * chance(i, 8.)));
        if off_road(at / U) > WALL + 3. {
            tree(&mut yard[cell(at)], at, 86. + 30. * chance(i, 9.), i as f32 * 0.9, BELTS);
            shades.push((at, Vec2::splat(72.), 0.6));
        }
    }
    // земля последней: что ею перекрыто, то уже нарисовано и второй раз не красится
    for i in 0..6 {
        let edge = |k: i32| if k.abs() == 3 { k.signum() as f32 * 2500. } else { k as f32 * CELL };
        for (k, y) in [(-1800., 0.), (0., 1800.)].into_iter().enumerate() {
            lay(&mut yard[i * 2 + k], (edge(i as i32 - 3), edge(i as i32 - 2)), y, 0., leaf::GRASS, Vec2::splat(90.), 0.94);
        }
    }
    (yard, shades)
}

// ---------------------------------------------------------------- машина

/// Точка машины (вперёд, вверх, влево), метры → мир.
fn at(p: [f32; 3]) -> Vec3 {
    Vec3::new(p[0], p[2], p[1]) * U
}

const NOSE: f32 = 2.;
const TAIL: f32 = -2.03;
const ARCH: f32 = 0.385;
/// Верх крыла сбоку: вдоль, высота.
const TOPLINE: [(f32, f32); 6] = [(NOSE, 0.8), (1.95, 0.845), (0.8, 0.94), (-1.42, 0.94), (-1.98, 0.905), (TAIL, 0.86)];

/// Полуширина кузова на высоте `h`.
fn wide(h: f32) -> f32 {
    if h < 0.5 {
        mix(0.765, 0.8, (h - 0.22) / 0.28)
    } else if h < 0.66 {
        mix(0.8, 0.815, (h - 0.5) / 0.16)
    } else {
        mix(0.815, 0.785, (h - 0.66) / 0.28)
    }
}

/// С какой стороны нарисована грань: проекция прямая, поэтому рисунок нигде не тянется.
#[derive(Clone, Copy)]
enum Side {
    Flank,
    Nose,
    Tail,
    Top,
    /// Без рисунка.
    Bare,
}

fn leaf_uv(side: Side, [x, h, z]: [f32; 3]) -> Vec2 {
    let px = 320.;
    match side {
        Side::Flank => Vec2::new((x + 2.1) * px, (1.5 - h) * px),
        Side::Nose => Vec2::new(1376. + (z + 0.85) * px, (1.5 - h) * px),
        Side::Tail => Vec2::new(1376. + (0.85 - z) * px, 512. + (1.5 - h) * px),
        Side::Top => Vec2::new((x + 2.1) * px, 512. + (z + 0.85) * px),
        Side::Bare => Vec2::new(1340., 1100.),
    }
}

const CAR_LEAF: Vec2 = Vec2::new(2048., 1344.);

/// Свет в салоне и на руле: три ступени по повороту грани.
fn tone(n: Vec3) -> f32 {
    let k = n.normalize_or_zero().dot(Vec3::new(-0.62, -0.2, 0.76));
    if k > 0.45 { 1. } else if k > -0.15 { 0.66 } else { 0.4 }
}

/// Кирпич: бампер, зеркало, труба; `mark` — `CAR` снаружи, `PLAIN` в салоне.
fn brick(s: &mut Shape, x: [f32; 2], h: [f32; 2], z: [f32; 2], c: Vec3, mark: f32) {
    let from = s.len();
    let mid = at([(x[0] + x[1]) * 0.5, (h[0] + h[1]) * 0.5, (z[0] + z[1]) * 0.5]);
    let v = |i: usize, j: usize, k: usize| at([x[i], h[j], z[k]]);
    for i in [0, 1] {
        for f in [[v(i, 1, 0), v(i, 1, 1), v(i, 0, 1), v(i, 0, 0)], [v(0, 1, i), v(1, 1, i), v(1, 0, i), v(0, 0, i)], [v(0, i, 0), v(1, i, 0), v(1, i, 1), v(0, i, 1)]] {
            let out = (f[0] + f[2]) * 0.5 - mid;
            s.skin(f, [leaf_uv(Side::Bare, [0.; 3]); 4], out, if mark == mark::PLAIN { c * tone(out) } else { c }, mark);
        }
    }
    s.outline(from, 0.16);
}

/// Грань с окнами: рама — в `s`, стёкла — в `glass`. `to` — точка грани по месту вдоль неё и высоте, `ends` — края грани
/// у низа и у верха, `h` — низ грани, низ и верх стёкол, верх грани; у стекла — края внизу и вверху.
fn window(s: &mut Shape, glass: &mut Shape, side: Side, to: impl Fn(f32, f32) -> [f32; 3], ends: ([f32; 2], [f32; 2]), h: [f32; 4], holes: &[[[f32; 2]; 2]]) {
    let put = |s: &mut Shape, a: [f32; 2], b: [f32; 2], low: f32, high: f32, mark: f32| {
        let v = [to(a[1], high), to(b[1], high), to(b[0], low), to(a[0], low)];
        let mid = v.map(at).iter().sum::<Vec3>() * 0.25;
        s.skin(v.map(at), v.map(|p| leaf_uv(side, p)), mid - Vec3::new(mid.x.clamp(-0.7 * U, 0.1 * U), 0., 0.9 * U), Vec3::ONE, mark);
    };
    // край грани на высотах окна
    let cut = |e: [f32; 2]| [h[1], h[2]].map(|z| mix(e[0], e[1], (z - h[0]) / (h[3] - h[0])));
    let (a, b) = (cut(ends.0), cut(ends.1));
    put(s, [ends.0[0], a[0]], [ends.1[0], b[0]], h[0], h[1], mark::CAR);
    put(s, [a[1], ends.0[1]], [b[1], ends.1[1]], h[2], h[3], mark::CAR);
    let mut from = a;
    for [l, r] in holes {
        put(s, from, *l, h[1], h[2], mark::CAR);
        put(glass, *l, *r, h[1], h[2], mark::PANE);
        from = *r;
    }
    put(s, from, b, h[1], h[2], mark::CAR);
}

/// Кузов и отдельно его стёкла.
fn shell() -> [Shape; 2] {
    let mut s = Shape::new(CAR_LEAF);
    let face = |s: &mut Shape, side: Side, v: [[f32; 3]; 4]| {
        let w = v.map(at);
        let mid = (w[0] + w[1] + w[2] + w[3]) * 0.25;
        s.skin(w, v.map(|p| leaf_uv(side, p)), mid - Vec3::new(mid.x.clamp(-1.2 * U, 1.2 * U), 0., 0.55 * U), Vec3::ONE, mark::CAR);
    };
    let edge = 0.74;
    // крыша: низ стёкол, верх, верх крыши; по ширине и вдоль спереди и сзади
    let (base, rail, roof) = (0.955, 1.37, 1.425);
    let (zb, zr, zt) = (0.735, 0.59, 0.5);
    let (front, rear) = ([0.8, 0.22, 0.1], [-1.42, -0.96, -0.84]);
    for k in [1., -1.] {
        for (a, b) in [(0.22, 0.5), (0.5, 0.66)] {
            face(&mut s, Side::Flank, [[TAIL, b, k * wide(b)], [NOSE, b, k * wide(b)], [NOSE, a, k * wide(a)], [TAIL, a, k * wide(a)]]);
        }
        for w in TOPLINE.windows(2) {
            let (p, q) = (w[0], w[1]);
            face(&mut s, Side::Flank, [[q.0, q.1, k * wide(q.1)], [p.0, p.1, k * wide(p.1)], [p.0, 0.66, k * wide(0.66)], [q.0, 0.66, k * wide(0.66)]]);
            // скруглённое плечо
            face(&mut s, Side::Top, [[q.0, q.1, k * wide(q.1)], [p.0, p.1, k * wide(p.1)], [p.0, p.1 + 0.015, k * edge], [q.0, q.1 + 0.015, k * edge]]);
        }
        face(&mut s, Side::Top, [[rear[2], roof, k * zt], [front[2], roof, k * zt], [front[1], rail, k * zr], [rear[1], rail, k * zr]]);
    }
    for w in TOPLINE.windows(2) {
        let (p, q) = (w[0], w[1]);
        // между капотом и багажником — салон
        if q.0 == rear[0] {
            continue;
        }
        face(&mut s, Side::Top, [[q.0, q.1 + 0.015, edge], [p.0, p.1 + 0.015, edge], [p.0, p.1 + 0.015, -edge], [q.0, q.1 + 0.015, -edge]]);
    }
    for (side, x, top) in [(Side::Nose, NOSE, 0.8), (Side::Tail, TAIL, 0.86)] {
        for (a, b) in [(0.22, 0.5), (0.5, 0.66), (0.66, top)] {
            face(&mut s, side, [[x, b, -wide(b)], [x, b, wide(b)], [x, a, wide(a)], [x, a, -wide(a)]]);
        }
        face(&mut s, Side::Top, [[x, top, -wide(top)], [x, top, wide(top)], [x, top + 0.015, edge], [x, top + 0.015, -edge]]);
    }
    for x in [front, rear] {
        face(&mut s, Side::Top, [[x[2], roof, -zt], [x[2], roof, zt], [x[1], rail, zr], [x[1], rail, -zr]]);
    }
    face(&mut s, Side::Top, [[rear[2], roof, -zt], [front[2], roof, -zt], [front[2], roof, zt], [rear[2], roof, zt]]);
    s.outline(0, 0.34);
    // окна — после контура: он закрыл бы их изнутри
    let mut glass = Shape::new(CAR_LEAF);
    let up = |h: f32| (h - base) / (rail - base);
    for k in [1., -1.] {
        // передняя дверь, задняя дверь
        let holes = [[[0.61, 0.185], [-0.32, -0.32]], [[-0.4, -0.4], [-1.09, -0.89]]];
        let to = |x: f32, h: f32| [x, h, k * mix(zb, zr, up(h))];
        window(&mut s, &mut glass, Side::Flank, to, ([front[0], front[1]], [rear[0], rear[1]]), [base, 1.005, 1.315, rail], &holes);
    }
    for (side, x, low, high) in [(Side::Nose, front, 1.0, 1.32), (Side::Tail, rear, 1.012, 1.312)] {
        let to = |z: f32, h: f32| [mix(x[0], x[1], up(h)), h, z];
        let z = [low, high].map(|h| mix(zb, zr, up(h)) - 0.075);
        window(&mut s, &mut glass, side, to, ([zb, zr], [-zb, -zr]), [base, low, high, rail], &[[z, z.map(|z| -z)]]);
    }
    // колёсные ниши и днище с вырезами под колёса
    let black = |k: f32| Vec3::new(0.012, 0.015, 0.014) * k;
    let bare = [leaf_uv(Side::Bare, [0.; 3]); 4];
    for k in [1., -1.] {
        for x in [1.21, -1.21] {
            let p = |i: usize, z: f32| {
                let a = i as f32 / 12. * PI * 1.16 - PI * 0.08;
                at([x + a.cos() * ARCH, RIM + a.sin() * ARCH, k * z])
            };
            for i in 0..12 {
                s.skin([p(i, 0.81), p(i + 1, 0.81), p(i + 1, 0.42), p(i, 0.42)], bare, at([x, RIM, k * 0.6]) - p(i, 0.6), black(1.6), mark::CAR);
                let hub = at([x, RIM, k * 0.42]);
                s.skin([p(i, 0.42), p(i + 1, 0.42), hub, hub], bare, Vec3::Y * k, black(1.), mark::CAR);
            }
        }
        // зеркала
        let z = |a: f32, b: f32| if k > 0. { [a, b] } else { [-b, -a] };
        brick(&mut s, [0.56, 0.62], [0.99, 1.08], z(0.8, 0.95), Vec3::splat(0.2), mark::CAR);
        brick(&mut s, [0.57, 0.61], [0.965, 0.995], z(0.74, 0.84), Vec3::splat(0.2), mark::CAR);
    }
    for (a, b, w) in [(TAIL, NOSE, 0.42), (TAIL, -1.6, 0.76), (-0.82, 0.82, 0.76), (1.6, NOSE, 0.76)] {
        s.skin([at([a, 0.225, w]), at([b, 0.225, w]), at([b, 0.225, -w]), at([a, 0.225, -w])], bare, -Vec3::Z, black(0.8), mark::CAR);
    }
    // бамперы с резиной и клыками
    let chrome = Vec3::new(0.72, 0.68, 0.55);
    for (x, k) in [(NOSE, 1.), (TAIL, -1.)] {
        let to = |a: f32, b: f32| if k > 0. { [x + a, x + b] } else { [x - b, x - a] };
        brick(&mut s, to(0., 0.1), [0.37, 0.485], [-0.83, 0.83], chrome, mark::CAR);
        brick(&mut s, to(0.1, 0.115), [0.41, 0.445], [-0.8, 0.8], black(1.), mark::CAR);
        for z in [[0.42, 0.47], [-0.47, -0.42]] {
            brick(&mut s, to(0.09, 0.135), [0.345, 0.51], z, chrome, mark::CAR);
        }
    }
    let plate = [[0.49, -0.27], [0.49, 0.27], [0.365, 0.27], [0.365, -0.27]].map(|[h, z]| at([NOSE + 0.12, h, z]));
    s.skin(plate, [Vec2::new(300., 1088.), Vec2::new(473., 1088.), Vec2::new(473., 1128.), Vec2::new(300., 1128.)], Vec3::X, Vec3::ONE, mark::CAR);
    brick(&mut s, [TAIL - 0.1, TAIL + 0.3], [0.215, 0.26], [-0.52, -0.47], Vec3::splat(0.14), mark::CAR);
    [s, glass]
}

/// Руль: где ступица, радиус обода, завал назад. Глаз водителя и где сидит он сам: вдоль, высота, влево.
const HELM: [f32; 3] = [0.27, 0.9, 0.36];
const RING: f32 = 0.165;
const RAKE: f32 = 0.45;
const EYE: [f32; 3] = [-0.24, 1.15, 0.36];
const SEAT: f32 = -0.1;
/// Приборы: где середина, радиус. Первый — спидометр, второй — тахометр, дальше бензин и вода.
const DIALS: [([f32; 3], f32); 4] = [([0.452, 0.935, 0.433], 0.062), ([0.452, 0.935, 0.287], 0.062), ([0.452, 0.9, 0.1], 0.034), ([0.452, 0.9, 0.01], 0.034)];

/// Подушка: скруглённый кирпич, `turn` — завал назад; середина светлее, как чехол.
fn pad(s: &mut Shape, mid: [f32; 3], half: [f32; 3], turn: f32, c: Vec3) {
    let (from, n, m) = (s.len(), 14, 8);
    let soft = |x: f32| sign(x) * x.abs().powf(0.45);
    let p = |i: usize, j: usize| {
        let (a, b) = (i as f32 / n as f32 * 2. * PI, (j as f32 / m as f32 - 0.5) * PI);
        Vec3::new(soft(b.cos()) * soft(a.cos()), soft(b.cos()) * soft(a.sin()), soft(b.sin()))
    };
    let (size, spin) = (Vec3::new(half[0], half[2], half[1]) * U, Quat::from_rotation_y(-turn));
    for (i, j) in (0..n).flat_map(|i| (0..m).map(move |j| (i, j))) {
        let v = [p(i, j + 1), p(i + 1, j + 1), p(i + 1, j), p(i, j)];
        let out = v.iter().sum::<Vec3>() * 0.25;
        let trim = if out.y.abs() < 0.62 { 1.5 } else { 1. };
        s.skin(v.map(|p| at(mid) + spin * (p * size)), [leaf_uv(Side::Bare, [0.; 3]); 4], spin * (out / size), c * trim * tone(spin * (out / size)), mark::PLAIN);
    }
    s.outline(from, 0.14);
}

/// Салон: обшивка, торпеда, сиденья.
fn cabin() -> Shape {
    let mut s = Shape::new(CAR_LEAF);
    let bare = [leaf_uv(Side::Bare, [0.; 3]); 4];
    let (vinyl, soot, cloth, wood) = (Vec3::new(0.10, 0.062, 0.045), Vec3::new(0.022, 0.024, 0.026), Vec3::new(0.23, 0.045, 0.04), Vec3::new(0.30, 0.13, 0.05));
    let mut wall = |v: [[f32; 3]; 4], out: Vec3, c: Vec3| s.skin(v.map(at), bare, out, c * tone(out), mark::PLAIN);
    for k in [1., -1.] {
        let z = 0.715 * k;
        let door = |a: f32, b: f32| [[-1.36, b, z], [0.8, b, z], [0.8, a, z], [-1.36, a, z]];
        wall(door(0.3, 0.72), Vec3::Y * -k, vinyl);
        wall(door(0.72, 0.8), Vec3::Y * -k, cloth);
        wall(door(0.8, 0.955), Vec3::Y * -k, vinyl * 1.5);
        // подоконник
        wall([[-1.42, 0.957, z], [0.8, 0.957, z], [0.8, 0.957, 0.75 * k], [-1.42, 0.957, 0.75 * k]], Vec3::Z, soot);
    }
    wall([[-1.36, 0.3, -0.72], [0.8, 0.3, -0.72], [0.8, 0.3, 0.72], [-1.36, 0.3, 0.72]], Vec3::Z, soot);
    wall([[-1.36, 0.955, -0.72], [-1.36, 0.955, 0.72], [-1.36, 0.3, 0.72], [-1.36, 0.3, -0.72]], Vec3::X, soot);
    wall([[-1.42, 0.955, -0.73], [-1.1, 0.955, -0.73], [-1.1, 0.955, 0.73], [-1.42, 0.955, 0.73]], Vec3::Z, soot * 1.6);
    wall([[-0.84, 1.41, -0.5], [0.1, 1.41, -0.5], [0.1, 1.41, 0.5], [-0.84, 1.41, 0.5]], -Vec3::Z, Vec3::splat(0.5));
    // торпеда: верх, козырёк, доска «под дерево», низ
    let from = s.len();
    let shape = [(0.8, 0.945), (0.5, 0.96), (0.455, 0.94), (0.47, 0.86), (0.475, 0.78), (0.56, 0.64), (0.8, 0.64)];
    for (w, c) in shape.windows(2).zip([soot * 1.5, soot * 2., soot * 1.5, wood, soot, soot]) {
        let ((a, b), (d, e)) = (w[0], w[1]);
        let out = Vec3::new(b - e, 0., d - a) * -1.;
        s.skin([[a, b, -0.71], [a, b, 0.71], [d, e, 0.71], [d, e, -0.71]].map(at), bare, out, c * tone(out), mark::PLAIN);
    }
    s.outline(from, 0.14);
    let p = mark::PLAIN;
    // щиток приборов с козырьком, рулевая колонка
    brick(&mut s, [0.46, 0.62], [0.86, 1.005], [0.21, 0.51], soot * 1.4, p);
    brick(&mut s, [0.425, 0.62], [1.0, 1.016], [0.2, 0.52], soot * 2., p);
    brick(&mut s, [0.29, 0.5], [0.83, 0.88], [0.335, 0.385], soot * 1.5, p);
    // приёмник, решётки печки, бардачок
    brick(&mut s, [0.462, 0.5], [0.79, 0.85], [-0.045, 0.155], soot * 1.4, p);
    brick(&mut s, [0.459, 0.47], [0.815, 0.838], [-0.015, 0.125], Vec3::new(1.9, 0.8, 0.16), p);
    for z in [-0.12, -0.24] {
        brick(&mut s, [0.452, 0.48], [0.875, 0.925], [z - 0.05, z + 0.05], soot, p);
        for h in [0.888, 0.903] {
            brick(&mut s, [0.449, 0.46], [h, h + 0.005], [z - 0.045, z + 0.045], Vec3::splat(0.16), p);
        }
    }
    brick(&mut s, [0.468, 0.48], [0.79, 0.855], [-0.62, -0.2], wood * 0.7, p);
    brick(&mut s, [0.458, 0.47], [0.835, 0.845], [-0.45, -0.37], Vec3::splat(0.5), p);
    // зеркало: в нём закат
    brick(&mut s, [0.2, 0.22], [1.245, 1.325], [-0.12, 0.12], soot, p);
    for (x, z, low, wide, tall) in [(0.199, 0., 1.253, 0.112, 0.064), (0.557, 0.875, 0.997, 0.066, 0.076), (0.557, -0.875, 0.997, 0.066, 0.076)] {
        for (a, b, c) in [(0., 0.35, Vec3::new(0.06, 0.08, 0.09)), (0.35, 0.5, Vec3::new(0.5, 0.24, 0.1)), (0.5, 1., Vec3::new(0.13, 0.22, 0.28))] {
            let v = |h: f32, z: f32| at([x, low + h * tall, z]);
            s.skin([v(b, z - wide), v(b, z + wide), v(a, z + wide), v(a, z - wide)], bare, -Vec3::X, c, p);
        }
    }
    // передние сиденья и диван сзади
    for z in [0.36, -0.36] {
        pad(&mut s, [-0.12, 0.5, z], [0.25, 0.09, 0.24], 0., cloth);
        pad(&mut s, [-0.39, 0.76, z], [0.07, 0.25, 0.23], 0.18, cloth);
    }
    pad(&mut s, [-0.95, 0.5, 0.], [0.24, 0.1, 0.66], 0., cloth);
    pad(&mut s, [-1.2, 0.74, 0.], [0.08, 0.22, 0.66], 0.25, cloth);
    s
}

/// Руль: ступица в нуле, ось вдоль x, водитель — со стороны минуса.
fn helm() -> Shape {
    let mut s = Shape::new(CAR_LEAF);
    let bare = [leaf_uv(Side::Bare, [0.; 3]); 4];
    let (n, m, fat) = (32, 8, 0.0165);
    let p = |i: usize, j: usize| {
        let ((sin, cos), (y, x)) = ((i as f32 / n as f32 * 2. * PI).sin_cos(), (j as f32 / m as f32 * 2. * PI).sin_cos());
        (at([x * fat, (RING + y * fat) * cos, (RING + y * fat) * sin]), Vec3::new(x, y * sin, y * cos))
    };
    for (i, j) in (0..n).flat_map(|i| (0..m).map(move |j| (i, j))) {
        let v = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)];
        let out = v[0].1 + v[2].1;
        // метка сверху: видно, насколько повёрнут
        let c = if i == 0 || i == n - 1 { Vec3::new(0.8, 0.16, 0.05) } else { Vec3::new(0.05, 0.05, 0.052) };
        s.skin(v.map(|v| v.0), bare, out, c * tone(out), mark::PLAIN);
    }
    s.outline(0, 0.09);
    // две спицы вниз наискось и ступица с ладьёй
    let (steel, soot) = (Vec3::splat(0.32), Vec3::new(0.045, 0.045, 0.048));
    for k in [1., -1.] {
        let (from, a): (usize, f32) = (s.len(), 1.95 * k);
        let along = |r: f32, w: f32| at([0.004, r * a.cos() - w * a.sin(), r * a.sin() + w * a.cos()]);
        s.skin([along(0.02, 0.017), along(RING, 0.012), along(RING, -0.012), along(0.02, -0.017)], bare, -Vec3::X, steel, mark::PLAIN);
        s.outline(from, 0.08);
    }
    pad(&mut s, [0., -0.006, 0.], [0.022, 0.036, 0.066], 0., soot);
    brick(&mut s, [-0.0245, -0.02], [-0.016, 0.006], [-0.02, 0.02], Vec3::splat(0.6), mark::PLAIN);
    s
}

/// Ёлочка-вонючка: висит вниз от нуля.
fn pine() -> Shape {
    let mut s = Shape::new(CAR_LEAF);
    let v = |x: f32, h: f32| at([0., h, x]);
    s.plain([v(-0.001, 0.), v(0.001, 0.), v(0.001, -0.05), v(-0.001, -0.05)], Vec3::splat(0.7));
    for (grow, c, x) in [(0.005, DARK, 0.03), (0., Vec3::new(0.24, 0.66, 0.30), 0.)] {
        for (top, low, w) in [(-0.045, -0.075, 0.02), (-0.06, -0.098, 0.028), (-0.08, -0.125, 0.036)] {
            let v = |z: f32, h: f32| v(z, h) + Vec3::X * x;
            s.plain([v(-0.002 - grow, top + grow), v(0.002 + grow, top + grow), v(w + grow * 1.4, low - grow), v(-w - grow * 1.4, low - grow)], c);
        }
    }
    s
}

/// Прибор без цифр: риски, красная зона справа.
fn gauge() -> Image {
    let n = 128;
    let data = (0..n * n)
        .flat_map(|k| {
            let p = (Vec2::new((k % n) as f32 + 0.5, (k / n) as f32 + 0.5) / n as f32 - 0.5) * 2.;
            // доля шкалы: от левого низа по часовой
            let (r, a) = (p.length(), (p.to_angle() - PI * 0.75).rem_euclid(2. * PI) / (PI * 1.5));
            let tick = a < 1.02 && r > 0.6 && ((a * 8.).fract() - 0.5).abs() > 0.43;
            let c = if r > 0.86 { Vec3::new(217., 207., 174.) } else if r > 0.8 { Vec3::new(12., 20., 18.) } else if tick { Vec3::new(255., 234., 192.) } else if a > 0.8 && a < 1. && r > 0.64 { Vec3::new(192., 67., 47.) } else { Vec3::new(20., 44., 36.) + 26. * (1. - r) };
            [c.x as u8, c.y as u8, c.z as u8, ((1. - r) * 50.).clamp(0., 1.).mul_add(255., 0.) as u8]
        })
        .collect();
    let mut img = art::rgba_image(n as u32, n as u32, data);
    img.sampler = bevy::image::ImageSampler::linear();
    img
}

/// Колесо: ось вдоль y, середина в нуле.
fn wheel() -> Shape {
    let mut s = Shape::new(CAR_LEAF);
    let (n, half) = (20, 0.1);
    let uv = |a: f32, r: f32| Vec2::new(120. + a.cos() * r, 1198. - a.sin() * r);
    for i in 0..n {
        let [a, b] = [i, i + 1].map(|i| i as f32 / n as f32 * 2. * PI);
        let p = |a: f32, r: f32, z: f32| at([a.cos() * r, a.sin() * r, z]);
        for k in [1., -1.] {
            let hub = at([0., 0., half * 0.8 * k]);
            s.skin([p(a, RIM * 0.9, half * k), p(b, RIM * 0.9, half * k), hub, hub], [uv(a, 104.), uv(b, 104.), uv(a, 0.), uv(a, 0.)], Vec3::Y * k, Vec3::splat(0.9), mark::CAR);
            s.skin([p(a, RIM, half * 0.7 * k), p(b, RIM, half * 0.7 * k), p(b, RIM * 0.9, half * k), p(a, RIM * 0.9, half * k)], [leaf_uv(Side::Bare, [0.; 3]); 4], p(a, 1., 0.) + Vec3::Y * k, Vec3::splat(0.035), mark::CAR);
        }
        s.skin([p(a, RIM, half * 0.7), p(b, RIM, half * 0.7), p(b, RIM, -half * 0.7), p(a, RIM, -half * 0.7)], [leaf_uv(Side::Bare, [0.; 3]); 4], p(a, 1., 0.), Vec3::splat(if i % 2 == 0 { 0.028 } else { 0.05 }), mark::CAR);
    }
    s.outline(0, 0.2);
    s
}

// ---------------------------------------------------------------- вход

#[allow(clippy::too_many_arguments)]
pub(super) fn setup(
    mut commands: Commands,
    roster: Res<Roster>,
    art: Res<Art>,
    race: Option<Res<Race>>,
    leaves: Option<Res<Leaves>>,
    mut ld: ResMut<ArtLoader>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut sheets: ResMut<Assets<Sheet3d>>,
    mut cams: Query<(Entity, &mut Projection), With<Camera2d>>,
    mut arrow: Query<&mut Visibility, With<YouArrow>>,
    (settings, mut motors, mut depths, troupe): (Res<AudioSettings>, ResMut<Assets<Motors>>, ResMut<Assets<Depth3d>>, Option<Res<Cast>>),
) {
    let Some(race) = race else { return };
    space::enter(&mut commands, &mut cams);
    for mut v in &mut arrow {
        *v = Visibility::Hidden;
    }
    let scope = DespawnOnExit(G);
    let leaves = leaves.map_or_else(|| Leaves(["balkon", "balkon-asphalt", "zhiguli-car", "zhiguli-dial", "zhiguli-needle"].map(|f| ld.load(&format!("{f}.webp"), true))), |l| l.clone());
    commands.insert_resource(leaves.clone());
    let [props, asphalt, car, dial, needle] = leaves.0;
    let n = roster.len();
    let me = eyes(&roster);
    let light = light();
    commands.insert_resource(Troupe::new(n));
    if troupe.is_none() {
        commands.insert_resource(Cast::default());
    }

    let (yard, shades) = yard();
    let mut ground = Shape::new(Vec2::ONE);
    road(&mut ground);
    ground.sky();
    let sheet = sheets.add(Sheet3d { light, ..Sheet3d::new(props.clone()) });
    for shape in yard {
        let mesh = meshes.add(shape.mesh());
        space::under(&mut commands, &mut depths, mesh.clone(), props.clone(), scope.clone());
        commands.spawn((Lit, Mesh2d(mesh), MeshMaterial2d(sheet.clone()), scope.clone()));
    }
    let sheet = sheets.add(Sheet3d { light, ..Sheet3d::new(asphalt) });
    commands.spawn((Lit, Mesh2d(meshes.add(ground.mesh())), MeshMaterial2d(sheet), NoFrustumCulling, scope.clone()));
    let dot = stamp(&mut images, 64, 64, 255, |p| (1. - p.length()).max(0.).powf(0.7));
    // лист с прожилкой
    let leaf = stamp(&mut images, 48, 32, 255, |p| ((0.9 * (1. - (p.x / 1.45).powi(2)) - p.y.abs()) * 12.).clamp(0., 1.) * if p.y.abs() < 0.07 { 0.5 } else { 1. });
    for (p, size, k) in shades {
        commands.spawn((sprite(&dot, size, Color::srgba(0.01, 0.02, 0.03, k)), Transform::from_translation(p.extend(0.2)), scope.clone()));
    }

    // следы шин: пустые сетки, полосы дописываются на ходу
    let ink = vec![vec![[0f32; 3]; STRIPS * 4]; CHUNKS];
    let rubber = sheets.add(Sheet3d { tint: LinearRgba::WHITE.with_alpha(0.75), light, ..Sheet3d::new(art.soft_shadow.clone()) });
    for k in 0..CHUNKS {
        let mesh = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, ink[k].clone())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0f32; 3]; STRIPS * 4])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0f32; 2]; STRIPS * 4])
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.018, 0.02, 0.022, mark::PLAIN]; STRIPS * 4])
            .with_inserted_indices(bevy::mesh::Indices::U32((0..STRIPS as u32 * 4).step_by(4).flat_map(|a| [a, a + 2, a + 1, a, a + 3, a + 2]).collect()));
        commands.spawn((Marks(k), Mesh2d(meshes.add(mesh)), MeshMaterial2d(rubber.clone()), NoFrustumCulling, scope.clone()));
    }

    // машины
    let [body, glass, cabin, helm, tire] = shell().into_iter().chain([cabin(), helm(), wheel()]).map(|s| meshes.add(s.mesh())).collect::<Vec<_>>().try_into().unwrap();
    // клин фар: три ступени, край ровный
    let beam = stamp(&mut images, 256, 128, 255, |p| {
        let along = (p.x + 2.) / 4.;
        let w = (1. - p.y.abs() / (0.22 + along * 0.7)).min((1. - along) * 1.3);
        [0.03, 0.3, 0.58].iter().map(|k| ((w - k) * 30.).clamp(0., 1.) * 0.33).sum()
    });
    for i in roster.ids() {
        let color = paint(&roster, i);
        let paint = sheets.add(Sheet3d { image: car.clone(), tint: color.into(), light });
        let hidden = || (Transform::default(), Visibility::Hidden, scope.clone());
        let mut solid = |what: What, mesh: &Handle<Mesh>| {
            commands.spawn((Bit(i, what), Mesh2d(mesh.clone()), MeshMaterial2d(paint.clone()), NoFrustumCulling, hidden()));
        };
        for (what, mesh) in [(What::Shell, &body), (What::Glass, &glass), (What::Cabin, &cabin), (What::Helm, &helm)] {
            solid(what, mesh);
        }
        for k in 0..4 {
            solid(What::Wheel(k), &tire);
        }
        if i == me {
            solid(What::Pine, &meshes.add(pine().mesh()));
            let blank = images.add(gauge());
            for (k, (_, r)) in DIALS.iter().enumerate() {
                let size = Vec2::splat(r * 2. * U);
                commands.spawn((Bit(i, What::Dial(k)), sprite(if k == 0 { &dial } else { &blank }, size, Color::WHITE), hidden()));
                commands.spawn((Bit(i, What::Hand(k)), sprite(&needle, size, Color::WHITE), hidden()));
            }
        }
        commands.spawn((Bit(i, What::Shadow), sprite(&dot, Vec2::new(74., 38.), Color::BLACK), hidden()));
        commands.spawn((Bit(i, What::Glow), sprite(&dot, Vec2::new(46., 40.), Color::srgb(1., 0.13, 0.05)), hidden()));
        if i != me {
            commands.spawn((Bit(i, What::Beam), sprite(&beam, Vec2::new(190., 95.), Color::srgb(1., 0.86, 0.55)), hidden()));
        }
        for side in [-1., 1.] {
            commands.spawn((Bit(i, What::Lamp(side)), sprite(&dot, Vec2::splat(9.), Color::srgb(1., 0.9, 0.62)), hidden()));
            commands.spawn((Bit(i, What::Stop(side)), sprite(&dot, Vec2::splat(9.), Color::srgb(1., 0.16, 0.08)), hidden()));
        }
    }
    // болельщики: у ворот и на поворотах, за оградой
    for (k, d) in [-11f32, -7.6, -4.2, 5.4, 8.6, 12.2, -9.4, -5.6, 6.8, 10.6, 70., 73., 76.4, 205., 208.6, 212., 330., 333., 336.4].into_iter().enumerate() {
        let side = if d.abs() < 20. { if k < 6 { 1. } else { -1. } } else if track().curve(d) > 0. { -1. } else { 1. };
        let at = spot(d, side * (WALL + 1.3 + 0.7 * chance(k, 6.))).0;
        let who = Sprite { color: Color::srgb(0.86, 0.78, 0.74), ..art.chushpan((k * 5 + 2) % art.cast.len(), art::frame::IDLE) };
        commands.spawn((Fan(k, at), who, art::FOOT, Transform::from_translation(at.extend(0.)), scope.clone()));
    }

    if settings.enabled {
        commands.spawn((AudioPlayer(motors.add(Motors::default())), PlaybackSettings::ONCE.with_volume(Volume::SILENT), scope));
    }
    commands.insert_resource(Show { motors: vec![Gearbox::default(); n], cars: vec![Look::default(); n], roll: vec![Vec2::ZERO; n], helm: vec![0.; n], crown: vec![((usize::MAX, 0), 0.); n], last: vec![[None; 4]; n], bump: vec![0.; n], leaf, ink, orbit: 1., rate: 1., ..default() });
    panel(&mut commands, &art, &roster, race.laps, &mut images, [dial, needle]);
}

// ---------------------------------------------------------------- каждый кадр

/// V (на геймпаде Y) — в салон и обратно.
fn peek(keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, modals: Query<(), With<ui::Modal>>, mut held: Local<bool>, mut inside: ResMut<Inside>) {
    // кадр экрана может пройти без свежих нажатий или дважды с одними, поэтому край ловим сами
    let now = crate::settings::view_held(&keys, &pads);
    if now && !*held && modals.is_empty() {
        inside.0 = !inside.0;
    }
    *held = now;
}

/// Что показываем: обычно — то, что есть; после своего финиша — прошлое, всё медленнее и потом вдогонку.
fn watch(
    time: Res<Time>,
    clock: Res<RoundClock>,
    state: Res<State<AppState>>,
    roster: Res<Roster>,
    race: Res<Race>,
    q: Query<(&Critter, &Transform)>,
    mut show: ResMut<Show>,
) {
    let dt = time.delta_secs();
    let show = &mut *show;
    let me = eyes(&roster);
    let racing = *state.get() == AppState::MiniGame;
    if show.cars.len() != race.cars.len() {
        return;
    }
    show.now += dt;
    let first = show.past.is_empty();
    let mut live = show.past.back().map_or_else(|| show.cars.clone(), |p| p.1.clone());
    for (c, tf) in &q {
        let (Some(l), Some(car)) = (live.get_mut(c.player), race.cars.get(c.player)) else { continue };
        // место сглаживает сеть, поворот — мы
        let rot = if first { tf.rotation } else { l.rot.slerp(tf.rotation, 1. - (-35. * dt).exp()) };
        let u = car.pedals;
        let ahead = car.vel.dot(Vec2::from_angle(car.yaw));
        let base = if c.player == me { 0.75 } else { 0.5 };
        *l = Look {
            at: tf.translation.truncate(),
            rot,
            steer: car.steer,
            vel: car.vel,
            acc: car.acc,
            beta: car.beta,
            slip: car.slip,
            skid: car.skid,
            hit: car.hit,
            off: car.off(),
            along: ahead,
            gas: u.gas,
            free: u.hand || !racing,
            spin: car.burn.min(1.),
            stop: !racing || u.hand || (u.gas < 0. && ahead > 1.),
            veil: match clock.elapsed {
                _ if !car.ghost => 1.,
                t if t > GHOST - BLINK && t < GHOST => if (t * 5.) as i32 % 2 == 1 { 1. } else { 0.25 },
                _ => base,
            },
        };
    }
    show.past.push_back((show.now, live));
    if racing && (race.cars[me].done.is_some() || race.over.is_some()) {
        *show.fin.get_or_insert(0.) += dt;
    }
    let late = show.now - show.seen;
    show.rate = match show.fin {
        None => 1.,
        Some(t) if t < FREEZE => 0.16,
        Some(t) => (0.16 + (t - FREEZE) * 0.9).min(1. + late * 0.35),
    };
    show.seen = if show.fin.is_none() { show.now } else { (show.seen + dt * show.rate).min(show.now) };
    while show.past.len() > 2 && show.past[1].0 <= show.seen {
        show.past.pop_front();
    }
    let (a, b) = (&show.past[0], &show.past[show.past.len().min(2) - 1]);
    let k = if b.0 > a.0 { ((show.seen - a.0) / (b.0 - a.0)).clamp(0., 1.) } else { 1. };
    let mix2: Vec<Look> = a.1.iter().zip(&b.1).map(|(p, q)| Look { at: p.at.lerp(q.at, k), rot: p.rot.slerp(q.rot, k), steer: mix(p.steer, q.steer, k), ..q.clone() }).collect();
    for ((roll, was), now) in show.roll.iter_mut().zip(&show.cars).zip(&mix2) {
        let nose = (now.rot * Vec3::X).truncate();
        let path = (now.at - was.at).dot(nose) / U;
        if path.abs() < 3. {
            // ручник держит задние колёса
            *roll += Vec2::new(path, if now.stop && now.slip > 0.7 { 0. } else { path * (1. + now.slip) }) / RIM;
        }
    }
    show.cars = mix2;
    // рули, моторы и ёлочка идут с той же скоростью, что и показ
    let dt = dt * show.rate;
    for ((c, m), turn) in show.cars.iter().zip(&mut show.motors).zip(&mut show.helm) {
        m.step(dt, c.along, c.gas, c.free, c.spin);
        *turn += (c.steer * 3.4 - *turn) * (1. - (-16. * dt).exp());
    }
    let [at, speed] = &mut show.pine;
    let (h, c) = (dt.min(0.03), &show.cars[me]);
    *speed += ((Vec2::new(-c.acc.x, -c.acc.y) * 0.07 - *at) * 70. - *speed * 2.2) * h;
    *at = (*at + *speed * h).clamp(Vec2::splat(-1.1), Vec2::splat(1.1));
}

/// За кормой: смотрим туда, куда машина летит, а не куда повёрнут нос, — занос видно сбоку.
/// До старта — медленный облёт, после финиша — облёт вокруг своей машины. Из салона — только сама гонка.
#[allow(clippy::too_many_arguments)]
fn camera(time: Res<Time>, state: Res<State<AppState>>, roster: Res<Roster>, race: Res<Race>, inside: Res<Inside>, mut troupe: ResMut<Troupe>, mut show: ResMut<Show>, mut cams: Query<(&mut Transform, &mut Projection), With<Camera2d>>) {
    let Ok((mut tf, mut lens)) = cams.single_mut() else { return };
    let dt = time.delta_secs();
    let ease = |rate: f32| 1. - (-rate * dt).exp();
    let me = eyes(&roster);
    let show = &mut *show;
    let (Some(c), Some(car)) = (show.cars.get(me).cloned(), race.cars.get(me)) else { return };
    let (at, v) = (c.at / U, c.vel.length());
    let nose = (c.rot * Vec3::X).truncate().to_angle();
    let to = if v > 3. && c.beta.abs() > 0. { nose + c.beta * 0.62 } else { nose };
    show.yaw = if show.fov == 0. { nose } else { show.yaw + wrap(to - show.yaw) * ease(5.5) };
    show.fov = if show.fov == 0. { 0.98 } else { show.fov + (0.98 + v * 0.0085 - show.fov) * ease(4.) };
    show.shake = (show.shake * (-7. * dt).exp()).max(c.hit);
    if *state.get() == AppState::MiniGame {
        show.orbit += (0. - show.orbit) * ease(4.5);
    }
    let jolt = Vec3::new((show.now * 71.).sin(), (show.now * 83.).sin(), (show.now * 97.).sin()) * show.shake * 0.14;
    // облёт: до старта вокруг стоящей машины, после финиша — от кормы к морде
    let fin = show.fin.map_or(0., |t| 1. - (-t * 1.1).exp());
    let k = show.orbit.max(fin);
    let side = if car.lane > 0. { 1. } else { -1. };
    let turn = show.orbit * (2.5 + (show.now * 0.35).sin() * 0.35) + side * (2.3 * fin + show.fin.unwrap_or(0.) * 0.05);
    let dist = mix(6.1 + v * 0.045, 5.6, k);
    let mut eye = at - Vec2::from_angle(show.yaw + turn) * dist;
    // в погоне камера выше ограды и может заглянуть за неё, в облёте — нет
    let (_, lane, way) = track().locate(eye, car.d);
    let over = lane.abs() - (WALL + mix(1.2, -0.8, k));
    if over > 0. {
        eye -= way.perp() * sign(lane) * over;
    }
    let ahead = at + Vec2::from_angle(show.yaw) * 5. * (1. - k);
    let eye = (eye.extend(mix(2.3, 1.3, k)) + jolt) * U;
    *tf = Transform::from_translation(eye).looking_at(ahead.extend(mix(1.1, 0.85, k)) * U, Vec3::Z);
    // справа выезжает таблица — машину сдвигаем влево
    let aside = ((show.fin.unwrap_or(0.) - TABLE + 0.4) / 0.9).clamp(0., 1.);
    tf.rotate_local_y(-0.36 * aside * aside * (3. - 2. * aside));
    space::set_fov(&mut lens, mix(show.fov, 0.8, k));

    show.cab = inside.0 && *state.get() == AppState::MiniGame && show.fin.is_none();
    troupe.hide = show.cab.then_some(me);
    show.gaze += (c.glance() - show.gaze) * ease(6.);
    if show.cab {
        let body = c.body();
        let sway = Vec3::new(-c.acc.x * 0.003, -c.acc.y * 0.004, 0.).clamp_length_max(0.06);
        let buzz = Vec3::Z * ((show.now * 47.).sin() + (show.now * 31.).sin()) * 0.0012 * (v / 12.).min(1.) * if c.off { 4. } else { 1. };
        let dir = Quat::from_rotation_z(show.gaze) * Vec3::new(1., 0., -0.13);
        *tf = Transform::from_translation(body.transform_point(self::at(EYE) + (sway + buzz + jolt * 0.35) * U)).looking_to(c.rot * dir, c.rot * Vec3::Z);
        space::set_fov(&mut lens, 1.02 + v * 0.004);
    }
    if let Projection::Perspective(p) = &mut *lens {
        p.near = if show.cab { 0.7 } else { 1.5 };
    }
}

impl Look {
    fn body(&self) -> Transform {
        Transform::from_translation(self.at.extend(0.3)).with_rotation(self.rot)
    }

    /// Куда из салона повернуть голову относительно носа: на ходу — в поворот, в заносе — туда, куда машина летит.
    /// Считаем по пути машины, а не по рулю: на малой скорости колёса вывернуты сильно, а едет она почти прямо,
    /// и голова моталась бы от каждой поправки. Поэтому медленно — смотрим ровно по носу.
    fn glance(&self) -> f32 {
        let v = self.along.max(1.);
        let brisk = ((v - 5.) / 7.).clamp(0., 1.);
        // как быстро загибается путь, рад/с; удары сюда не входят
        let bend = self.acc.y / v;
        // занос — только то, на что сорвало зад: в повороте без заноса середина машины и так идёт чуть боком
        let slide = self.beta - REAR * bend / v;
        let to = bend * 0.3 + slide * 0.95;
        // мелкие поправки почти не видны, большие проходят целиком
        let to = to * to.abs() / (to.abs() + 0.03);
        (to * brisk * brisk * (3. - 2. * brisk)).clamp(-0.6, 0.6)
    }
}

/// Где руль в машине, без его поворота.
fn wheel_at() -> Transform {
    Transform::from_translation(at(HELM)).with_rotation(Quat::from_rotation_y(RAKE))
}

/// Перехват: пока руль повёрнут меньше `hold`, кулак едет с ободом, дальше отпускает его, возвращается на полтора часа назад и
/// снова держит. Где кулак относительно своего места и насколько он сейчас в воздухе.
fn regrip(turn: f32, hold: f32) -> (f32, f32) {
    let k = ((turn - hold) / 0.5).clamp(0., 1.);
    (turn - 1.15 * k * k * (3. - 2. * k), (k * PI).sin())
}

/// Водители: сидят под самой крышей, держат руль, смотрят в поворот, их мотает; у того, чьими глазами смотрим, видны одни лапы.
#[allow(clippy::too_many_arguments)]
fn seat(
    roster: Res<Roster>,
    cast: Res<Cast>,
    time: Res<Time>,
    mut show: ResMut<Show>,
    mut troupe: ResMut<Troupe>,
    mut clays: ResMut<Assets<Clay>>,
    cams: Query<&Transform, (With<Camera2d>, Without<Skin>)>,
    mut skins: Query<(&Skin, &mut Mesh2d, &mut Transform, &mut Visibility)>,
) {
    let Ok(cam) = cams.single() else { return };
    let (me, show) = (eyes(&roster), &mut *show);
    let dt = time.delta_secs() * show.rate;
    let mut places = vec![None; troupe.gait.len()];
    let hide = troupe.hide;
    for (i, (g, c)) in troupe.gait.iter_mut().zip(&show.cars).enumerate() {
        let Some((who, cap, _)) = g.look else { continue };
        // за сорок метров водитель — три точки на экране
        if cam.translation.truncate().distance(c.at) > 40. * U {
            continue;
        }
        let m = &cast.models[CHARACTERS[who].key];
        let hat = (cap > 0).then(|| (cap, &*cast.models[HATS[cap].key]));
        if show.crown[i].0 != (who, cap) {
            show.crown[i] = ((who, cap), m.crown(hat));
        }
        // макушка под крышей; высокая шапка — чушпан мельче, чтобы глаза остались в окне
        let (tall, eyes) = (show.crown[i].1, m.crown(None) - 4.5);
        let (roof, sill) = (1.385 * U, 1.1 * U);
        let size = ((roof - sill) / (tall - eyes)).min(0.62);
        // из салона плечи ниже и дальше: край лап не виден, а кулаки всё равно на руле
        let back = if hide == Some(i) { Vec3::new(-0.12, 0., -0.14) * U } else { Vec3::ZERO };
        let base = Transform::from_translation(Vec3::new(SEAT * U, HELM[2] * U, roof - tall * size) + back).with_rotation(Quat::from_rotation_z(-FRAC_PI_2)).with_scale(Vec3::splat(size));
        let (wheel, turn, back) = (wheel_at(), show.helm[i], base.to_matrix().inverse());
        let hands = [-1f32, 1.].map(|side| {
            // со стороны поворота перехватывают раньше
            let (slip, lift) = regrip(turn.abs(), if side * turn > 0. { 0.75 } else { 1.35 });
            let a = side * 1.2 + slip * sign(turn);
            let rim = |r: f32, x: f32| wheel.transform_point(at([x, r * a.cos(), r * a.sin()]));
            let up = wheel.rotation * Vec3::new(0., a.cos(), -a.sin()) * -side;
            // кулак заходит снаружи обода
            let on = wheel.rotation * Vec3::X;
            let on = Quat::from_axis_angle(up, side * 0.45) * on;
            let fist = Quat::from_mat3(&Mat3::from_cols(on.cross(up), on, up)) * Quat::from_rotation_x(0.338);
            (back.transform_point3(rim(RING + 0.03 * lift, -0.05 * lift)), Quat::from_rotation_z(FRAC_PI_2) * fist)
        });
        let roll = (c.acc.y * 0.022).clamp(-0.24, 0.24);
        let drive = Drive {
            hands,
            lean: Quat::from_rotation_y(roll) * Quat::from_rotation_x((c.acc.x * 0.014).clamp(-0.12, 0.12) - 0.1),
            look: Quat::from_rotation_z((c.steer * 0.9 + c.beta * 0.7).clamp(-0.75, 0.75)) * Quat::from_rotation_y(-roll * 0.6),
            wind: 1.15 + 0.12 * (show.now * 9. + i as f32).sin() * (c.vel.length() / 15.).min(1.),
        };
        let key = HATS[cap].key;
        let t = show.now + i as f32 * 1.7;
        let mut pose = m.drive(hat, |side| g.sway.swing(key, CHARACTERS[who].key, side), m.frame(clay::IDLE, t), &drive);
        pose.lid = clay::blink(t);
        g.sway.step(m.head(&pose), c.acc.y * 0.4, (c.vel.length() / 25.).min(0.6), dt);
        let body = c.body() * base;
        g.far = i != me && cam.translation.distance(body.translation) > 7. * U;
        let veil = show.veil(i, me);
        for skin in &g.skins {
            if let Some(mut s) = clays.get_mut(skin) {
                (s.pose, s.tint.alpha) = (pose.clone(), veil);
            }
        }
        places[i] = (veil > 0.1).then_some(body);
    }
    for (Skin(i), mut mesh, mut tf, mut vis) in &mut skins {
        let g = &troupe.gait[*i];
        let shape = if hide == Some(*i) { g.look.and_then(|l| cast.paws.get(&l.0)) } else { Some(&g.meshes[g.far as usize]) };
        let shown = places[*i].zip(shape);
        vis.set_if_neq(if shown.is_some() { Visibility::Visible } else { Visibility::Hidden });
        if let Some((body, shape)) = shown {
            *tf = body;
            mesh.set_if_neq(Mesh2d(shape.clone()));
        }
    }
}

impl Show {
    /// Насколько видна машина: чужие прозрачные тают, когда сидят в моей, — иначе у нас один салон на всех.
    fn veil(&self, i: usize, me: usize) -> f32 {
        let c = &self.cars[i];
        if i == me {
            return if self.cab || self.fin.is_some() { 1. } else { c.veil };
        }
        if c.veil == 1. {
            return 1.;
        }
        let (near, far) = if self.cab { (2.4, 4.2) } else { (0.5, 1.8) };
        // четвертями, как точки сглаживания
        (c.veil * ((c.at.distance(self.cars[me].at) / U - near) / (far - near)).clamp(0., 1.) * 4.).round() / 4.
    }
}

/// Расставить машины, колёса, тени и огни; фары своей машины светят на двор.
#[allow(clippy::type_complexity)]
fn dress(
    roster: Res<Roster>,
    show: Res<Show>,
    cams: Query<&Transform, With<Camera2d>>,
    mut sheets: ResMut<Assets<Sheet3d>>,
    lit: Query<&MeshMaterial2d<Sheet3d>, With<Lit>>,
    mut bits: Query<(&Bit, &mut Transform, &mut Visibility, Option<&mut Sprite>, Option<&MeshMaterial2d<Sheet3d>>), (Without<Camera2d>, Without<Critter>)>,
    cars: Query<(&Critter, &Transform, &Children), Without<Camera2d>>,
    mut badges: Query<&mut Transform, (With<Sprite>, Without<Bit>, Without<Critter>, Without<Camera2d>)>,
) {
    let Ok(cam) = cams.single() else { return };
    let me = eyes(&roster);
    let face = space::face(cam, 1.);
    for (Bit(i, what), mut tf, mut vis, sprite, paint) in &mut bits {
        let Some(c) = show.cars.get(*i) else { continue };
        let nose = (c.rot * Vec3::X).truncate().normalize_or(Vec2::X);
        let flat = Quat::from_rotation_z(nose.to_angle());
        // со старта все стоят в одной точке: чужие на волос меньше, поэтому видна своя, а не рябь
        let size = if *i == me { 1.004 } else { 1. - *i as f32 * 0.0015 };
        let body = c.body().with_scale(Vec3::splat(size));
        let veil = show.veil(*i, me);
        let fade = |a: f32| {
            if let Some(mut s) = sprite {
                s.color.set_alpha(a * veil);
            }
        };
        // своё стекло из салона — лишняя рябь, а приборы не тают вместе с машиной
        let shut = match what {
            What::Glass => *i == me && show.cab,
            What::Dial(_) | What::Hand(_) => veil < 1.,
            _ => false,
        };
        vis.set_if_neq(if veil < 0.1 || shut { Visibility::Hidden } else { Visibility::Visible });
        match what {
            What::Shell => {
                *tf = body;
                if let Some(m) = paint
                    && sheets.get(&m.0).is_some_and(|s| s.tint.alpha != veil)
                    && let Some(mut s) = sheets.get_mut(&m.0)
                {
                    s.tint.alpha = veil;
                }
            }
            What::Glass | What::Cabin => *tf = body,
            What::Helm => *tf = body * wheel_at() * Transform::from_rotation(Quat::from_rotation_x(-show.helm[*i])),
            What::Pine => {
                let [swing, _] = show.pine;
                *tf = body * Transform::from_translation(at([0.19, 1.245, 0.])).with_rotation(Quat::from_rotation_x(swing.y) * Quat::from_rotation_y(-swing.x));
            }
            What::Dial(k) | What::Hand(k) => {
                let (p, _) = DIALS[*k];
                let hand = matches!(what, What::Hand(_));
                let turn = match k {
                    0 => show.needle / 120.,
                    1 => show.motors[me].rpm / 7000.,
                    2 => 0.62,
                    _ => 0.5,
                };
                let turn = if hand { -PI * 0.75 - PI * 1.5 * turn.clamp(0., 1.03) } else { 0. };
                // лицом к водителю
                let face = Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Y, Vec3::Z, Vec3::NEG_X));
                *tf = body * Transform::from_translation(at(p) - Vec3::X * if hand { 0.12 } else { 0. }).with_rotation(face * Quat::from_rotation_z(turn));
            }
            What::Wheel(k) => {
                let w = WHEELS[*k];
                let (steer, roll) = if *k < 2 { (c.steer, show.roll[*i].x) } else { (0., show.roll[*i].y) };
                let place = (c.at + nose * w.x * U + nose.perp() * w.y * U).extend(RIM * U + 0.1);
                *tf = Transform::from_translation(place).with_rotation(flat * Quat::from_rotation_z(steer) * Quat::from_rotation_y(roll)).with_scale(Vec3::splat(size));
            }
            What::Shadow => {
                *tf = Transform::from_translation(c.at.extend(0.42)).with_rotation(flat);
                fade(0.85);
            }
            What::Glow => {
                // выше следов шин, иначе они проступают клочьями
                *tf = Transform::from_translation((c.at - nose * 2.9 * U).extend(0.56)).with_rotation(flat);
                fade(if c.stop { 0.4 } else { 0.08 });
            }
            What::Beam => {
                *tf = Transform::from_translation((c.at + nose * (2. * U + 92.)).extend(0.5)).with_rotation(flat);
                fade(0.26);
            }
            What::Lamp(side) | What::Stop(side) => {
                let front = matches!(what, What::Lamp(_));
                let p = if front { at([2.06, 0.68, side * 0.52]) } else { at([-2.1, 0.7, side * 0.58]) };
                let p = body.transform_point(p);
                let see = (cam.translation - p).normalize_or_zero();
                // огонь видно, только если он повёрнут к нам
                let open = (see.truncate().dot(nose) * if front { 1. } else { -1. } * 3.).clamp(0., 1.);
                *tf = Transform::from_translation(p + see * 3.).with_rotation(face);
                fade(open * if front { 0.7 } else if c.stop { 0.85 } else { 0.12 });
            }
        }
    }
    // значки подлянок — над крышей, лицом к камере
    for (c, tf, kids) in &cars {
        let n = kids.len() as f32;
        let back = tf.rotation.inverse();
        for (k, kid) in kids.iter().enumerate() {
            if let Ok(mut b) = badges.get_mut(kid) {
                let up = Vec3::Z * 27. + face * Vec3::X * (k as f32 - (n - 1.) * 0.5) * 11.;
                (b.translation, b.rotation) = (back * up, back * face);
            }
        }
        if c.player == me
            && let Some(l) = show.cars.get(me)
        {
            let nose = (l.rot * Vec3::X).truncate();
            let beam = (l.at + nose * 2. * U).extend(nose.x).extend(nose.y);
            for m in &lit {
                if let Some(mut s) = sheets.get_mut(&m.0) {
                    s.light.beam = beam;
                }
            }
        }
    }
}

/// Следы шин и клубы из-под колёс.
fn trail(
    mut commands: Commands,
    time: Res<Time>,
    art: Res<Art>,
    mut rng: ResMut<FxRng>,
    mut show: ResMut<Show>,
    mut meshes: ResMut<Assets<Mesh>>,
    marks: Query<(&Marks, &Mesh2d)>,
    puffs: Query<(), With<Puff>>,
) {
    let show = &mut *show;
    let dt = time.delta_secs() * show.rate;
    let mut dirty = [false; CHUNKS];
    show.puff += dt;
    let blow = show.puff > 0.07;
    if blow {
        show.puff = 0.;
    }
    let mut room = 120usize.saturating_sub(puffs.iter().len());
    // удар: звезда между машинами, а у ограды — у борта
    for (i, c) in show.cars.iter().enumerate() {
        if c.hit > show.bump[i] + 0.12 {
            let near = show.cars.iter().enumerate().filter(|&(j, o)| j != i && o.veil == 1.).map(|(_, o)| o.at).min_by(|a, b| a.distance(c.at).total_cmp(&b.distance(c.at)));
            let at = near.filter(|p| p.distance(c.at) < 4.6 * U).map_or(c.at - (c.rot * c.acc.extend(0.)).truncate().normalize_or_zero() * U, |p| p.midpoint(c.at));
            let size = 9. + 11. * c.hit;
            commands.spawn((Particle { vel: c.vel * U * 0.6, life: 0.22, gravity: 0. }, Puff(0.22, size), art.prop(Sheet::Fx, 0, size), Transform::from_translation(at.extend(9.)), DespawnOnExit(G)));
        }
        show.bump[i] = c.hit;
    }
    for (c, last) in show.cars.iter().zip(&mut show.last) {
        let nose = (c.rot * Vec3::X).truncate().normalize_or(Vec2::X);
        let v = c.vel.length();
        for (k, w) in WHEELS.into_iter().enumerate() {
            let p = c.at + (nose * w.x + nose.perp() * w.y) * U;
            let s = if k < 2 { c.skid } else { c.slip };
            if s > 0.12 && v > 0.6 {
                match last[k] {
                    None => last[k] = Some(p),
                    Some(from) if from.distance(p) > 4. => {
                        if from.distance(p) < 40. {
                            let side = (p - from).normalize().perp() * (0.7 + 0.5 * s);
                            // разная высота, чтобы полосы не рябили друг на друге
                            let z = 0.44 + (show.next % 7) as f32 * 0.012;
                            let q = [from + side, p + side, p - side, from - side].map(|p| p.extend(z).to_array());
                            let (chunk, at) = (show.next / STRIPS % CHUNKS, show.next % STRIPS * 4);
                            show.ink[chunk][at..at + 4].copy_from_slice(&q);
                            dirty[chunk] = true;
                            show.next += 1;
                        }
                        last[k] = Some(p);
                    }
                    _ => {}
                }
            } else {
                last[k] = None;
            }
            let dust = c.off && v > 4.;
            if k > 1 && blow && room > 0 && c.veil == 1. && rng.0.chance((v - 6.) * if c.off { 0.03 } else { 0.012 }) {
                room -= 1;
                let life = rng.0.range(0.9, 1.6);
                let color = rng.0.pick(&[Color::srgb(0.93, 0.62, 0.16), Color::srgb(0.85, 0.38, 0.12), Color::srgb(0.7, 0.62, 0.2)]).unwrap();
                let vel = c.vel * U * rng.0.range(0.15, 0.4) + Vec2::new(rng.0.range(-22., 22.), rng.0.range(-22., 22.));
                let spin = Vec3::new(rng.0.range(-9., 9.), rng.0.range(-9., 9.), rng.0.range(-5., 5.));
                commands.spawn((Particle { vel, life, gravity: 0. }, Flake(life, spin), sprite(&show.leaf, Vec2::new(3.4, 2.2), color), Transform::from_translation(p.extend(1.)), DespawnOnExit(G)));
            }
            if k > 1 && blow && room > 0 && (dust && rng.0.chance(0.6) || s > 0.3 && rng.0.chance(s)) {
                room -= 1;
                let life = rng.0.range(0.35, 0.65);
                let vel = c.vel * U * 0.16 + Vec2::new(rng.0.range(-9., 9.), rng.0.range(-9., 9.));
                let color = if dust { Color::srgb(0.62, 0.52, 0.34) } else { Color::srgb(0.86, 0.88, 0.9) };
                let size = rng.0.range(8., 12.) * (0.7 + 0.5 * s.max(0.4));
                let mut puff = art.prop(Sheet::Fx, 2, size);
                puff.color = color;
                puff.flip_x = rng.0.chance(0.5);
                commands.spawn((Particle { vel, life, gravity: 0. }, Puff(life, size), puff, Transform::from_translation(p.extend(3.)), DespawnOnExit(G)));
            }
        }
    }
    for (Marks(k), mesh) in &marks {
        if dirty[*k]
            && let Some(mut m) = meshes.get_mut(&mesh.0)
        {
            m.insert_attribute(Mesh::ATTRIBUTE_POSITION, show.ink[*k].clone());
        }
    }
}

#[allow(clippy::type_complexity)]
fn smoke(cams: Query<&Transform, With<Camera2d>>, mut q: Query<(&Particle, &Puff, &mut Transform, &mut Sprite), Without<Camera2d>>, mut flakes: Query<(&Particle, &Flake, &mut Transform, &mut Sprite), (Without<Camera2d>, Without<Puff>)>) {
    let Ok(cam) = cams.single() else { return };
    let face = space::face(cam, 1.);
    for (p, Puff(life, size), mut tf, mut s) in &mut q {
        let k = 1. - (p.life / life).clamp(0., 1.);
        s.custom_size = Some(Vec2::splat(size * (0.7 + k * 1.7)));
        s.color.set_alpha((1.3 * (1. - k)).min(0.7));
        tf.translation.z = 3. + k * 15.;
        tf.rotation = face;
    }
    // листья взлетают, кувыркаются и ложатся
    for (p, Flake(life, spin), mut tf, mut s) in &mut flakes {
        let k = 1. - (p.life / life).clamp(0., 1.);
        tf.translation.z = 0.8 + (k * PI).sin() * (5. + spin.x.abs());
        tf.rotation = Quat::from_scaled_axis(*spin * *life * k * (1.6 - k));
        s.color.set_alpha(((1. - k) * 6.).min(1.));
    }
}

/// Болельщики подпрыгивают, когда мимо едут.
fn cheer(show: Res<Show>, cams: Query<&Transform, With<Camera2d>>, mut q: Query<(&Fan, &mut Transform, &mut Sprite), Without<Camera2d>>) {
    let Ok(cam) = cams.single() else { return };
    let face = space::face(cam, 0.);
    let start = show.fin.is_none() && show.cars.iter().all(|c| c.vel.length() < 0.5);
    for (Fan(k, home), mut tf, mut s) in &mut q {
        let near = show.cars.iter().map(|c| c.at.distance(*home)).fold(f32::MAX, f32::min);
        let glad = near < 260. && !start;
        let hop = if glad { ((show.now * 7.5 + *k as f32 * 1.9).sin()).max(0.) * 6. } else { 0. };
        tf.translation = home.extend(6. + hop);
        tf.rotation = face;
        let frame = if glad { art::frame::WIN } else { art::frame::IDLE };
        if let Some(a) = &mut s.texture_atlas
            && a.index != frame
        {
            a.index = frame;
        }
    }
}

/// Моторы: свой — в полный голос, чужие — по расстоянию, стороне и встречному ходу. В замедлении всё басит.
fn hum(
    roster: Res<Roster>,
    settings: Res<AudioSettings>,
    paused: Res<Paused>,
    motors: Res<Assets<Motors>>,
    cams: Query<&Transform, With<Camera2d>>,
    mut show: ResMut<Show>,
    mut q: Query<(&AudioPlayer<Motors>, &mut AudioSink)>,
) {
    let (Ok((player, mut sink)), Ok(cam)) = (q.single_mut(), cams.single()) else { return };
    let Some(motors) = motors.get(&player.0) else { return };
    let show = &mut *show;
    let me = eyes(&roster);
    let Some(mine) = show.cars.get(me) else { return };
    let tune = 0.45 + 0.55 * show.rate.min(1.);
    let right = (cam.rotation * Vec3::X).truncate();
    let cars = show.cars.iter().zip(&show.motors).enumerate().map(|(i, (c, m))| {
        let tone = Tone { rpm: m.rpm * tune, load: m.load, vol: 0.62, side: 0. };
        if i == me {
            return tone;
        }
        let gap = (c.at - mine.at) / U;
        let far = gap.length() + 0.01;
        let away = (c.vel - mine.vel).dot(gap) / far;
        // у каждой машины свой голос
        let own = 1. + 0.013 * ((i * 3 % 8) as f32 - 3.5);
        Tone { rpm: tone.rpm * own * (1. - away / 340.), vol: 0.34 / (1. + (far / 8.) * (far / 8.)), side: (gap.dot(right) / (far + 4.)).clamp(-0.8, 0.8), ..tone }
    });
    let v = mine.vel.length();
    let squeal = if mine.off { 0. } else { mine.slip.max(mine.skid * 0.7) * (v / 5. + mine.spin).min(1.) * show.rate.min(1.) };
    let vol = if show.fin.is_some_and(|t| t > TABLE) { 0.22 } else { 0.8 };
    let mix = Mix { cars: cars.collect(), speed: v * tune, squeal, vol };
    if let Ok(mut m) = motors.0.lock() {
        *m = mix;
    }
    sink.set_volume(Volume::Linear(if paused.0 { 0. } else { settings.gain(settings.sfx) }));
}

// ---------------------------------------------------------------- приборы

/// Карта: точек картинки на метр, размер на экране.
const MAP: (f32, Vec2) = (3., Vec2::new(310., 151.));

/// Место на карте, доли от её размера.
fn on_map(p: Vec2) -> Vec2 {
    let half = MAP.1 / MAP.1.x * 98.;
    Vec2::new(0.5 + (p.x + 3.) / half.x * 0.5, 0.5 - p.y / half.y * 0.5)
}

/// Трасса, нарисованная кистью: тень, светлый край, асфальт, клетчатая черта.
fn map() -> Image {
    let size = Vec2::new(196., 196. * MAP.1.y / MAP.1.x) * MAP.0;
    let (w, h) = (size.x as usize, size.y as usize);
    let mut far = vec![99f32; w * h];
    let t = track();
    for i in 0..t.p.len() * 3 {
        let p = on_map(t.pose(i as f32 * t.ds / 3., 0.).0) * size;
        for y in (p.y as usize).saturating_sub(26)..(p.y as usize + 26).min(h) {
            for x in (p.x as usize).saturating_sub(26)..(p.x as usize + 26).min(w) {
                let d = &mut far[y * w + x];
                *d = d.min(p.distance(Vec2::new(x as f32 + 0.5, y as f32 + 0.5)));
            }
        }
    }
    let (start, way) = t.pose(0., 0.);
    let (start, way) = (on_map(start) * size, Vec2::new(way.x, -way.y));
    let mut data = Vec::with_capacity(w * h * 4);
    for (k, d) in far.iter().enumerate() {
        let p = Vec2::new((k % w) as f32, (k / w) as f32);
        // рука дрожит
        let d = d + ((p.x * 0.11).sin() + (p.y * 0.13).cos()) * 0.7;
        let on = |r: f32| (r - d + 0.5).clamp(0., 1.);
        let (ink, edge, tar) = (on(18.), on(12.5), on(8.));
        let mut c = Vec3::new(9., 20., 22.).lerp(Vec3::new(255., 234., 192.), edge).lerp(Vec3::new(52., 66., 70.), tar);
        let q = p - start;
        let (a, b) = (q.dot(way), q.dot(way.perp()));
        if a.abs() < 5. && b.abs() < 12. {
            c = if ((a / 5.).floor() + (b / 5.).floor()) as i32 % 2 == 0 { Vec3::splat(20.) } else { Vec3::splat(250.) };
        }
        data.extend([c.x as u8, c.y as u8, c.z as u8, (ink * 235.) as u8]);
    }
    let mut img = art::rgba_image(w as u32, h as u32, data);
    img.sampler = bevy::image::ImageSampler::linear();
    img
}

fn corner(left: Option<f32>, right: Option<f32>, top: Option<f32>, bottom: Option<f32>) -> Node {
    let px = |v: Option<f32>| v.map_or(Val::Auto, Val::Px);
    Node { position_type: PositionType::Absolute, left: px(left), right: px(right), top: px(top), bottom: px(bottom), ..default() }
}

fn panel(commands: &mut Commands, art: &Art, roster: &Roster, laps: i32, images: &mut Assets<Image>, [dial, needle]: [Handle<Image>; 2]) {
    let me = eyes(roster);
    let part = |early: bool| (Dash(early), DespawnOnExit(G), Visibility::Hidden);
    let scope = part(false);
    let round = |size: f32| Node { width: Val::Px(size), height: Val::Px(size), border: UiRect::all(Val::Px(3.)), border_radius: BorderRadius::MAX, position_type: PositionType::Absolute, ..default() };
    // слева: морды по порядку, первый сверху
    commands.spawn((corner(Some(16.), None, Some(92.), None), scope.clone())).with_children(|c| {
        for i in roster.ids() {
            let size = if i == me { 48. } else { 34. };
            c.spawn((Face(i), art.face(roster.players[i].character), round(size), BorderColor::all(paint(roster, i)), BackgroundColor(T_INK.with_alpha(0.55)), ZIndex((i == me) as i32)));
        }
    });
    // справа сверху: карта и круги
    commands.spawn((Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(2.), ..corner(None, Some(14.), Some(12.), None) }, part(true))).with_children(|c| {
        c.spawn((ui::Brush(T_INK.with_alpha(0.62)), Node { position_type: PositionType::Absolute, left: Val::Px(-14.), right: Val::Px(-26.), top: Val::Px(-14.), bottom: Val::Px(-6.), ..default() }));
        c.spawn((ImageNode::new(images.add(map())), Node { width: Val::Px(MAP.1.x), height: Val::Px(MAP.1.y), ..default() })).with_children(|c| {
            for i in roster.ids() {
                let size = if i == me { 20. } else { 13. };
                let edge = if i == me { Color::WHITE } else { T_INK };
                c.spawn((Pin(i), Node { margin: UiRect { left: Val::Px(-size * 0.5), top: Val::Px(-size * 0.5), ..default() }, ..round(size) }, BackgroundColor(paint(roster, i)), BorderColor::all(edge), ZIndex((i == me) as i32)));
            }
        });
        c.spawn(ui::hbox(12.)).with_children(|c| {
            c.spawn(Node { align_items: AlignItems::Baseline, ..ui::hbox(3.) }).with_children(|c| {
                c.spawn((LapNum, ui::hud_title("1", 46., T_GOLD), UiTransform::default()));
                c.spawn(ui::hud_title(format!("/{laps}"), 26., HUD_TEXT));
            });
            // деления делят одну и ту же длину, сколько бы ни было кругов
            let gap = if laps > 10 { 2. } else { 5. };
            let width = ((167. + gap) / laps as f32 - gap).min(60.);
            c.spawn(ui::hbox(gap)).with_children(|c| {
                for k in 0..laps {
                    c.spawn((Node { width: Val::Px(width), height: Val::Px(13.), border: UiRect::all(Val::Px(2.)), ..default() }, BorderColor::all(T_INK), BackgroundColor(T_INK.with_alpha(0.6))))
                        .with_child((LapBar(k), Node { width: Val::Percent(0.), height: Val::Percent(100.), ..default() }, BackgroundColor(T_GOLD)));
                }
            });
        });
    });
    // под часами: кто сбоку и сзади, если смотрим из салона. Своя машина у верхнего края: вперёд и так видно
    let (wide, tall, me_at) = (150., 150., 50.);
    let plate = Node { width: Val::Px(wide), height: Val::Px(tall), left: Val::Percent(50.), top: Val::Px(84.), margin: UiRect::left(Val::Px(-wide * 0.5)), border_radius: BorderRadius::all(Val::Px(24.)), position_type: PositionType::Absolute, ..default() };
    commands.spawn((Radar, plate, BackgroundColor(Color::NONE), DespawnOnExit(G), Visibility::Hidden)).with_children(|c| {
        // картинка вдвое длиннее ширины, вокруг неё — место под свечение
        let (car, glow) = (Vec2::new(4.35, 2.18) * SCAN, Vec2::new(4., 1.));
        let (full, half) = (car + glow * 2., car * 0.5 + glow);
        for i in roster.ids() {
            let place = Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.),
                top: Val::Px(me_at),
                width: Val::Px(full.x),
                height: Val::Px(full.y),
                margin: UiRect { left: Val::Px(-half.x), top: Val::Px(-half.y), ..default() },
                padding: UiRect::axes(Val::Px(glow.x), Val::Px(glow.y)),
                border_radius: BorderRadius::all(Val::Px(6.)),
                ..default()
            };
            c.spawn((Blip(i), place, BackgroundColor(Color::NONE), UiTransform::default(), ZIndex((i == me) as i32)))
                .with_child((ImageNode::new(art.sedan.clone()), Node { width: Val::Percent(100.), height: Val::Percent(100.), ..default() }));
        }
    });
    // справа снизу: спидометр
    let size = 178.;
    commands.spawn((Node { width: Val::Px(size), height: Val::Px(size), ..corner(None, Some(14.), None, Some(12.)) }, ImageNode::new(dial), Gauge, scope)).with_children(|c| {
        let full = || Node { position_type: PositionType::Absolute, width: Val::Percent(100.), height: Val::Percent(100.), ..default() };
        c.spawn((Needle, ImageNode::new(needle), full(), UiTransform::default()));
        c.spawn(Node { justify_content: JustifyContent::Center, top: Val::Percent(66.), height: Val::Auto, ..full() }).with_child((Speed, ui::hud_title("0", 27., HUD_TEXT)));
        // лампа ручника
        c.spawn((Brake, Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, left: Val::Percent(41.), top: Val::Percent(27.), ..round(32.) }, BorderColor::all(T_INK), BackgroundColor(T_RED), Visibility::Hidden))
            .with_child((Text::new("P"), ui::display(17.), TextColor(Color::WHITE)));
    });
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn dash(
    time: Res<Time>,
    state: Res<State<AppState>>,
    roster: Res<Roster>,
    race: Res<Race>,
    mut show: ResMut<Show>,
    mut roots: Query<(&Dash, &mut Visibility, Has<Gauge>), Without<Brake>>,
    mut faces: Query<(&Face, &mut Node), (Without<Pin>, Without<LapBar>)>,
    mut pins: Query<(&Pin, &mut Node), (Without<Face>, Without<LapBar>)>,
    mut bars: Query<(&LapBar, &mut Node), (Without<Face>, Without<Pin>)>,
    mut needle: Query<&mut UiTransform, (With<Needle>, Without<LapNum>)>,
    mut num: Query<(&mut Text, &mut UiTransform), (With<LapNum>, Without<Speed>)>,
    mut speed: Query<&mut Text, (With<Speed>, Without<LapNum>)>,
    mut brake: Query<&mut Visibility, (With<Brake>, Without<Dash>)>,
) {
    let dt = time.delta_secs();
    let me = eyes(&roster);
    let on = *state.get() == AppState::MiniGame && show.fin.is_none_or(|t| t < TABLE - 0.35);
    for (Dash(early), mut v, gauge) in &mut roots {
        // карта с числом кругов видна уже рядом с правилами
        v.set_if_neq(if on && !(gauge && show.cab) || (*early && *state.get() == AppState::Intro) { Visibility::Inherited } else { Visibility::Hidden });
    }
    let (Some(car), Some(look)) = (race.cars.get(me), show.cars.get(me).cloned()) else { return };
    let scores = race.scores();
    let rank = |i: usize| scores.iter().enumerate().filter(|&(j, s)| *s > scores[i] || (*s == scores[i] && j < i)).count();
    let mine = rank(me);
    let gap = if race.cars.len() > 8 { 37. } else { 41. };
    for (Face(i), mut node) in &mut faces {
        let r = rank(*i);
        // своя морда крупнее: соседи ниже сдвигаются
        let y = r as f32 * gap + if r > mine { 13. } else { 0. };
        let was = if let Val::Px(y) = node.top { y } else { y };
        node.top = Val::Px(was + (y - was) * (1. - (-9. * dt).exp()));
        node.left = Val::Px(if *i == me { 0. } else { 7. });
    }
    for (Pin(i), mut node) in &mut pins {
        let p = on_map(show.cars[*i].at / U);
        (node.left, node.top) = (Val::Percent(p.x * 100.), Val::Percent(p.y * 100.));
    }
    let way = car.d.max(0.) / track().lap;
    let lap = (way as i32).min(race.laps - 1);
    if lap != show.lap {
        (show.lap, show.pop) = (lap, 1.);
    }
    show.pop *= (-5. * dt).exp();
    if let Ok((mut t, mut tf)) = num.single_mut() {
        let s = (lap + 1).to_string();
        if t.0 != s {
            t.0 = s;
        }
        tf.scale = Vec2::splat(1. + show.pop * 0.9);
    }
    for (LapBar(k), mut node) in &mut bars {
        node.width = Val::Percent(((way - *k as f32) * 100.).clamp(0., 100.).floor());
    }
    let kmh = look.vel.length() * 3.6;
    show.needle += (kmh - show.needle) * (1. - (-12. * dt).exp());
    if let Ok(mut n) = needle.single_mut() {
        n.rotation = Rot2::radians(PI * 0.75 + PI * 1.5 * (show.needle / 120.).clamp(0., 1.03));
    }
    if let Ok(mut t) = speed.single_mut() {
        let s = (show.needle.round() as i32).to_string();
        if t.0 != s {
            t.0 = s;
        }
    }
    if let Ok(mut v) = brake.single_mut() {
        v.set_if_neq(if car.pedals.hand { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Пикселей радара в метре.
const SCAN: f32 = 10.;

/// Сосед на радаре, где вверх — это вперёд: место в пикселях от середины, поворот картинки и зазор между кузовами, м.
/// ponytail: зазор считаем, будто машины стоят вровень, — на радаре разницы не видно.
fn scan(my: &Look, c: &Look) -> (Vec2, f32, f32) {
    let [nose, other] = [my, c].map(|l| (l.rot * Vec3::X).truncate().normalize_or(Vec2::X));
    let d = (c.at - my.at) / U;
    let (ahead, left) = (d.dot(nose), nose.perp_dot(d));
    let gap = (Vec2::new(ahead, left).abs() - HULL * 2.).max(Vec2::ZERO).length();
    (Vec2::new(-left, -ahead) * SCAN, -FRAC_PI_2 - nose.angle_to(other), gap)
}

/// Насколько сосед проступил: ближе 4,5 м — всё ярче, а кто уходит вперёд — гаснет, его видно в лобовое.
fn seen((at, _, gap): (Vec2, f32, f32)) -> f32 {
    let ahead = -at.y / SCAN;
    ((4.5 - gap) / 2.5).clamp(0., 1.) * ((3.2 - ahead) / 1.6).clamp(0., 1.)
}

/// Из салона не видно, кто сбоку и сзади. Ближе полутора метров сосед светится: от жёлтого к красному.
/// Пока машины прозрачные, толкнуть никого нельзя, поэтому радар включается, когда они замигают.
fn radar(
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    show: Res<Show>,
    mut disc: Query<(&mut Visibility, &mut BackgroundColor), (With<Radar>, Without<Blip>)>,
    mut blips: Query<(&Blip, &mut UiTransform, &mut BackgroundColor, &Children)>,
    mut icons: Query<&mut ImageNode>,
) {
    let Ok((mut vis, mut back)) = disc.single_mut() else { return };
    let me = eyes(&roster);
    let most = match show.cars.get(me) {
        Some(my) if show.cab && clock.elapsed > GHOST - BLINK => show.cars.iter().enumerate().filter(|c| c.0 != me).map(|(_, c)| seen(scan(my, c))).fold(0., f32::max),
        _ => 0.,
    };
    vis.set_if_neq(if most > 0. { Visibility::Inherited } else { Visibility::Hidden });
    if most <= 0. {
        return;
    }
    back.0 = T_INK.with_alpha(0.6 * most);
    for (Blip(i), mut tf, mut glow, kids) in &mut blips {
        let Some(c) = show.cars.get(*i) else { continue };
        let spot @ (at, turn, gap) = scan(&show.cars[me], c);
        let (alpha, hot) = if *i == me { (most, 0.) } else { (seen(spot), (1. - gap / 1.5).max(0.)) };
        *tf = UiTransform { translation: Val2::px(at.x, at.y), rotation: Rot2::radians(turn), ..default() };
        glow.0 = T_GOLD.mix(&T_RED, hot).with_alpha((hot * 4.).min(1.) * alpha);
        if let Some(mut icon) = kids.first().and_then(|&k| icons.get_mut(k).ok()) {
            icon.color = paint(&roster, *i).with_alpha(alpha);
        }
    }
}

// ---------------------------------------------------------------- финиш

fn stopwatch(t: f32) -> String {
    let t = (t * 10.).round() as i32;
    format!("{}:{:02}.{}", t / 600, t / 10 % 60, t % 10)
}

const ROW: f32 = 46.;

/// Своё место крупно, потом таблица: кто за сколько доехал, кто ещё в пути.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn finish(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    art: Res<Art>,
    race: Res<Race>,
    show: Res<Show>,
    mut medal: Query<(&mut Node, &mut UiTransform), (With<Medal>, Without<Board>, Without<Line>)>,
    mut board: Query<&mut Node, (With<Board>, Without<Medal>, Without<Line>)>,
    mut lines: Query<(&Line, &mut Node, &mut Visibility, Option<&mut Text>), (Without<Medal>, Without<Board>)>,
) {
    let Some(t) = show.fin else { return };
    let me = eyes(&roster);
    let n = race.cars.len();
    let scores = race.scores();
    let rank = |i: usize| scores.iter().enumerate().filter(|&(j, s)| *s > scores[i] || (*s == scores[i] && j < i)).count();
    let scope = DespawnOnExit(G);
    if medal.is_empty() {
        let place = rank(me) + 1;
        let color = match place {
            1 => T_GOLD,
            2 => Color::srgb(0.87, 0.91, 0.93),
            3 => Color::srgb(0.91, 0.63, 0.42),
            _ => ui::CHALK,
        };
        let full = Node { position_type: PositionType::Absolute, width: Val::Percent(100.), justify_content: JustifyContent::Center, ..default() };
        commands.spawn((Medal, Node { top: Val::Percent(30.), ..full }, UiTransform::default(), GlobalZIndex(4), scope.clone())).with_children(|c| {
            c.spawn(Node { align_items: AlignItems::Center, padding: UiRect::axes(Val::Px(56.), Val::Px(4.)), ..ui::hbox(14.) }).with_children(|c| {
                c.spawn((ui::Brush(T_ORANGE), Node { position_type: PositionType::Absolute, left: Val::Px(0.), right: Val::Px(0.), top: Val::Percent(4.), bottom: Val::Percent(4.), ..default() }));
                if race.cars[me].done.is_some() {
                    c.spawn((Text::new(place.to_string()), ui::display(190.), TextColor(color), TextShadow { offset: Vec2::splat(8.), color: T_INK }));
                    c.spawn((Text::new("МЕСТО"), ui::display(54.), TextColor(ui::CHALK), TextShadow { offset: Vec2::splat(4.), color: T_INK }));
                } else {
                    c.spawn(ui::ico(Icon::Skull, 170., T_INK));
                }
            });
        });
        // таблица ждёт за правым краем
        let (mut node, look) = ui::panel(560.);
        node.position_type = PositionType::Absolute;
        node.top = Val::Percent(23.);
        node.left = Val::Percent(130.);
        commands.spawn((Board, node, look, GlobalZIndex(4), scope)).with_child(Node { height: Val::Px(n as f32 * ROW), ..default() }).with_children(|c| {
            for i in roster.ids() {
                let p = &roster.players[i];
                let row = Node { position_type: PositionType::Absolute, left: Val::Px(30.), right: Val::Px(30.), height: Val::Px(ROW), top: Val::Px(20. + rank(i) as f32 * ROW), ..ui::hbox(12.) };
                c.spawn((Line(i, Cell::Row), row, Visibility::Inherited)).with_children(|c| {
                    if i == me {
                        c.spawn((ui::Brush(T_ORANGE), Node { position_type: PositionType::Absolute, left: Val::Px(-18.), right: Val::Px(-18.), top: Val::Px(0.), bottom: Val::Px(0.), ..default() }));
                    }
                    c.spawn(Node { width: Val::Px(30.), justify_content: JustifyContent::Center, ..default() }).with_child((Line(i, Cell::Place), ui::hud_title("", 25., if i == me { ui::CHALK } else { T_GOLD }), Visibility::Inherited));
                    c.spawn((art.face(p.character), Node { width: Val::Px(38.), height: Val::Px(38.), flex_shrink: 0., ..default() }));
                    c.spawn((ImageNode::new(art.sedan.clone()).with_color(paint(&roster, i)), Node { width: Val::Px(62.), height: Val::Px(31.), flex_shrink: 0., ..default() }));
                    c.spawn((ui::text(p.name.clone(), 17., ui::CHALK), TextLayout::no_wrap()));
                    c.spawn(ui::grow());
                    // ещё едет — полоска пройденного
                    c.spawn((Line(i, Cell::Road), Node { width: Val::Px(120.), height: Val::Px(10.), border: UiRect::all(Val::Px(2.)), ..default() }, BorderColor::all(T_INK), BackgroundColor(T_INK.with_alpha(0.6)), Visibility::Inherited))
                        .with_child((Line(i, Cell::Way), Node { width: Val::Percent(0.), height: Val::Percent(100.), ..default() }, BackgroundColor(paint(&roster, i)), Visibility::Inherited));
                    c.spawn((Line(i, Cell::Lost), ui::ico(Icon::Skull, 26., if i == me { T_INK } else { T_RED }), Visibility::Inherited));
                    c.spawn((Line(i, Cell::Gap), ui::text("", 15., if i == me { ui::CHALK } else { ui::PANEL_DIM }), Visibility::Inherited));
                    c.spawn((Line(i, Cell::Time), Text::default(), ui::display(20.), TextColor(ui::CHALK), Visibility::Inherited));
                });
            }
        });
        return;
    }
    let ease = |t: f32| 1. - (1. - t.clamp(0., 1.)).powi(3);
    if let Ok((mut node, mut tf)) = medal.single_mut() {
        // шлёпается на экран печатью, потом уезжает наверх, уступая место таблице
        let hit = ease(t / 0.28);
        let up = ease((t - TABLE + 0.3) / 0.6);
        tf.scale = Vec2::splat(mix(2.6, 1., hit) * mix(1., 0.62, up));
        tf.rotation = Rot2::radians(mix(-0.25, -0.045, hit));
        node.top = Val::Percent(mix(30., 5., up));
        node.left = Val::Percent(mix(0., -25., up));
    }
    if let Ok(mut node) = board.single_mut() {
        node.left = Val::Percent(mix(130., 71., ease((t - TABLE) / 0.55)));
        node.margin.left = Val::Px(-280.);
        // десять строк не влезают под медаль — поднимаем
        node.top = Val::Percent(if n > 8 { 19. } else { 23. });
    }
    let lead = race.cars.iter().filter_map(|c| c.done).fold(f32::MAX, f32::min);
    let late = clock.elapsed > clock.limit;
    let step = 1. - (-9. * time.delta_secs()).exp();
    for (Line(i, cell), mut node, mut vis, text) in &mut lines {
        let car = &race.cars[*i];
        let r = rank(*i);
        let driving = car.done.is_none() && !late;
        let say = |text: Option<Mut<Text>>, s: String| {
            if let Some(mut t) = text
                && t.0 != s
            {
                t.0 = s;
            }
        };
        let mut show = |on: bool| {
            node.display = if on { Display::Flex } else { Display::None };
            vis.set_if_neq(Visibility::Inherited);
        };
        match cell {
            Cell::Row => {
                let y = 20. + r as f32 * ROW;
                let was = if let Val::Px(y) = node.top { y } else { y };
                node.top = Val::Px(was + (y - was) * step);
            }
            Cell::Place => say(text, (r + 1).to_string()),
            Cell::Time => {
                show(car.done.is_some());
                say(text, car.done.map_or(String::new(), stopwatch));
            }
            Cell::Gap => {
                show(car.done.is_some_and(|t| t > lead));
                say(text, car.done.map_or(String::new(), |t| format!("+{:.1}", t - lead)));
            }
            Cell::Road => show(driving),
            Cell::Way => node.width = Val::Percent((car.d / (track().lap * race.laps as f32) * 100.).clamp(0., 100.)),
            Cell::Lost => show(car.done.is_none() && late),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Радар повёрнут по своей машине: кто слева — слева, кто впереди — сверху, где бы ни был север.
    #[test]
    fn radar_turns_with_the_car() {
        for yaw in [0f32, 1., 2.5, -2.] {
            let (nose, me) = (Vec2::from_angle(yaw), Vec2::new(300., -90.));
            let car = |ahead: f32, left: f32, turn: f32| Look { at: me + (nose * ahead + nose.perp() * left) * U, rot: Quat::from_rotation_z(yaw + turn), ..default() };
            let my = car(0., 0., 0.);
            assert!((scan(&my, &my).1 + FRAC_PI_2).abs() < 1e-3, "своя носом вверх");
            let (at, _, gap) = scan(&my, &car(0., 2.64, 0.));
            assert!(at.x < -20. && at.y.abs() < 0.1 && (gap - 1.).abs() < 0.01, "слева: {at} {gap}");
            let (at, turn, gap) = scan(&my, &car(6.22, 0., 0.3));
            assert!(at.y < -50. && at.x.abs() < 0.1 && (gap - 2.).abs() < 0.01, "спереди: {at} {gap}");
            // повёрнут влево — на экране против часовой
            assert!((turn + FRAC_PI_2 + 0.3).abs() < 1e-3, "{turn}");
            // сбоку и сзади виден целиком, перед носом — нет, обогнавший гаснет плавно
            let see = |ahead: f32, left: f32| seen(scan(&my, &car(ahead, left, 0.)));
            assert!(see(0., 1.7) == 1. && see(-4.5, 0.) == 1. && see(-1., -2.) == 1.);
            assert!(see(4.3, 0.) == 0. && see(3.3, 1.7) == 0. && (0.2..0.8).contains(&see(2.4, 1.7)));
        }
    }

    /// Из салона вид не мотает: медленно он поворачивает вместе с машиной, на ходу голова чуть ведёт в поворот,
    /// а в заносе держится за путь, а не за нос.
    #[test]
    fn head_follows_the_road_not_the_wheel() {
        // руль влево на `hold` секунд; самый большой поворот головы, насколько вид забежал за итоговый курс, быстрота вида и машины
        let run = |v: f32, hold: f32, hand: bool| {
            let (mut c, h) = (Car::new(0., 0.), 1. / 120.);
            c.vel = dir(c.yaw) * v;
            let (from, mut gaze) = (c.yaw, 0f32);
            let (mut peak, mut top, mut fast) = (0f32, 0f32, Vec2::ZERO);
            for k in 0..300 {
                let on = (k as f32) * h < hold;
                let (yaw, was) = (c.yaw, gaze);
                c.step(Pedals { wheel: on as i32 as f32, gas: if c.vel.length() < v { 0.5 } else { 0. }, hand: hand && on }, h);
                let l = Look { along: c.vel.dot(dir(c.yaw)), acc: c.acc, beta: c.beta, ..default() };
                gaze += (l.glance() - gaze) * (1. - (-6. * h).exp());
                peak = if gaze.abs() > peak.abs() { gaze } else { peak };
                top = top.max(wrap(c.yaw + gaze - from));
                let turn = wrap(c.yaw - yaw);
                fast = fast.max(Vec2::new(turn + gaze - was, turn).abs() / h);
            }
            [peak, top - wrap(c.yaw - from), fast.x, fast.y].map(f32::to_degrees)
        };
        for (v, hold) in [(2., 0.12), (4., 0.12), (6., 0.12), (2., 0.3), (4., 0.3), (6., 0.3), (4., 1.5), (6., 1.5)] {
            let r @ [peak, over, view, car] = run(v, hold, false);
            assert!(peak.abs() < 3. && over < 1.5 && view < car * 1.15, "{v} м/с, руль {hold} с: {r:?}");
        }
        for v in [13., 18.] {
            let r @ [peak, over, ..] = run(v, 1.5, false);
            assert!((3. ..9.).contains(&peak) && over < 6., "{v} м/с, поворот: {r:?}");
            let r @ [peak, over, view, car] = run(v, 0.6, true);
            assert!(peak < -7. && over < 3. && view < car, "{v} м/с, ручник: {r:?}");
        }
    }

    /// Лапа на руле не прыгает: перехват плавный, в начале и в конце кулак на ободе.
    #[test]
    fn paws_regrip_smoothly() {
        for hold in [0.75, 1.35] {
            let at = |k: i32| regrip(k as f32 * 0.01, hold);
            assert!(at(0) == (0., 0.) && at(250).1 < 0.01);
            for k in 1..=250 {
                let (a, b) = (at(k - 1), at(k));
                assert!((a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.08 && (-1e-6..=1.).contains(&b.1) && b.0 < 1.6, "{k}: {a:?} {b:?}");
            }
        }
    }

    /// V — в салон, ещё раз — обратно; пока держат, вид один.
    #[test]
    fn v_toggles_the_view() {
        let mut w = World::new();
        w.insert_resource(Inside(false));
        w.init_resource::<ButtonInput<KeyCode>>();
        let id = w.register_system(peek);
        let mut seen = vec![];
        for down in [false, true, true, false, false, true] {
            let mut keys = w.resource_mut::<ButtonInput<KeyCode>>();
            if down { keys.press(KeyCode::KeyV) } else { keys.release(KeyCode::KeyV) }
            w.run_system(id).unwrap();
            seen.push(w.resource::<Inside>().0);
        }
        assert_eq!(seen, [false, true, true, true, true, false]);
    }
}
