//! «Жигули» и «Ралли»: машины с водителями, камера за кормой или из салона, приборы и финиш.
//! На игру не влияет: после своего финиша время на этом экране замедляется, а гонка идёт как шла.
use super::*;
use crate::zhiguli_car::{Body, *};
use crate::zhiguli_tune::{self, DROP, Kit};
use crate::{
    art::{self, Art, ArtLoader, CHARACTERS, HATS, Sheet},
    audio::AudioSettings,
    car_entry::{SCALE, SHOULDER},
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
    space::{self, Depth3d, Lay, Light, Shape, Sheet3d, mark},
    ui::{self, HUD_TEXT, Icon, T_GOLD, T_INK, T_ORANGE, T_RED},
};
use bevy::{audio::{AudioPlayer, AudioSink, AudioSinkPlayback, PlaybackSettings, Volume}, asset::RenderAssetUsages, camera::visibility::NoFrustumCulling, color::Mix as _, mesh::Mesh2d, ui::{UiTransform, Val2}};
use std::collections::VecDeque;
use std::f32::consts::FRAC_PI_2;

#[path = "rally_view.rs"]
mod forest;

/// Как долго после финиша время почти стоит и когда выезжает таблица.
const FREEZE: f32 = 1.7;
const TABLE: f32 = 2.4;
/// Следы шин: кусков сетки и полос в каждом. Старые затирает новыми.
const CHUNKS: usize = 16;
const STRIPS: usize = 96;

/// Листы держим от раунда к раунду, иначе следующий начинается с пустого двора.
#[derive(Resource, Clone)]
pub(super) struct Leaves([Handle<Image>; 5]);

/// Водителей одевает и держит та же труппа, что на «Балконе», а сажает за руль `seat`.
impl Stage for Race {
    const GAME: Game = G;
    fn scope(&self) -> impl Bundle + Clone {
        DespawnOnExit(self.road.game)
    }
    fn light(&self) -> Light {
        self.road.light()
    }
    fn rally_driver(&self) -> bool {
        self.road.rally()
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
    wheel_rates: Vec2,
    vel: Vec2,
    /// Ускорение вдоль и влево: водителя мотает.
    acc: Vec2,
    beta: f32,
    slip: f32,
    skid: f32,
    hit: f32,
    off: bool,
    /// Глубина грязи под каждым колесом в кадре повтора.
    mud: [f32; 4],
    tread: [f32; 4],
    stop: bool,
    /// Для мотора: скорость вдоль машины, газ, выжато ли сцепление, буксует ли.
    along: f32,
    gas: f32,
    free: bool,
    hand: bool,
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
    kits: Vec<Kit>,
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
    levers: Vec<crate::car_entry::Lever>,
    pine: [Vec2; 2],
    /// Кто сидит (чушпан, шапка) и где у него макушка: в шапке и без. Считается по всем вершинам — не каждый кадр.
    crown: Vec<((usize, usize), [f32; 2])>,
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
    Brake,
    /// Приборы и их стрелки на своей торпеде, ёлочка под зеркалом.
    Dial(usize),
    Hand(usize),
    Pine,
    Wheel(usize),
    Shadow,
    Fire(Fire),
}
/// Всё, что освещают фары.
#[derive(Component, Clone)]
struct Lit;
#[derive(Component, Clone)]
struct Marks(usize);
/// Клуб дыма или пыли, звезда удара: сколько жить, размер.
#[derive(Component, Clone)]
struct Puff(f32, f32);
/// Лист или комок грязи из-под колёс, время полёта и вращение.
#[derive(Component, Clone)]
struct Flake { life: f32, spin: Vec3, mud: bool }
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
        .add_systems(OnEnter(AppState::Results), |mut commands: Commands| commands.remove_resource::<Leaves>())
        .add_systems(EachFrame, (watch, camera, dress, cast::dress::<Race>, seat, trail, smoke, cheer, hum, dash, radar, finish).chain().run_if(on_screen(G).or_else(on_screen(Game::Rally))));
}

/// Чьими глазами смотрим; в автоигре «меня» нет — глазами первого.
fn eyes(roster: &Roster) -> usize {
    roster.me().unwrap_or(0)
}

impl Track {
    /// Место у трассы в единицах мира: метр пути, сдвиг влево от осевой.
    fn spot(&self, d: f32, lane: f32) -> (Vec2, f32) {
        let (p, way) = self.pose(d, lane);
        (p * U, way.to_angle())
    }

    /// Фонари с внутренней стороны поворотов.
    fn lamps(&self) -> impl Iterator<Item = (f32, f32)> {
        (0..18).map(|i| (i as f32 + 0.35) * self.lap / 18.).map(|d| (d, if self.curve(d) > 0. { 1. } else { -1. }))
    }

    fn light(&self) -> Light {
        Light::new(self.lamps().map(|(d, side)| self.spot(d, side * (WALL - 4.2)).0.extend(122.)), Vec2::new(900., 3000.))
    }
}

/// Зерно: 0..1, у одного номера всегда одно и то же.
fn chance(i: usize, seed: f32) -> f32 {
    ((i as f32 * 12.98 + seed * 78.23).sin() * 43758.5).rem_euclid(1.)
}

// ---------------------------------------------------------------- двор

/// Далеко ли от осевой, метров.
fn off_road(t: &Track, p: Vec2) -> f32 {
    t.p.iter().map(|q| q.distance_squared(p)).fold(f32::MAX, f32::min).sqrt()
}

/// Асфальт: полоса вдоль осевой, рисунок туда и обратно, поэтому без швов.
fn road(s: &mut Shape, t: &Track) {
    let n = t.p.len();
    let u = |i: usize| ((i as f32 * 18. / n as f32 + 1.).rem_euclid(2.) - 1.).abs();
    for i in 0..n {
        let [a, b] = [i, i + 1].map(|i| i as f32 * t.ds);
        let v = [(a, ROAD), (b, ROAD), (b, -ROAD), (a, -ROAD)].map(|(d, l)| t.spot(d, l).0.extend(0.25));
        s.quad(v, [u(i), 0.02, u(i + 1), 0.78], Vec3::splat(1.1));
    }
}

const RED: Vec3 = Vec3::new(0.80, 0.27, 0.19);
const CREAM: Vec3 = Vec3::new(0.95, 0.88, 0.72);
const DARK: Vec3 = Vec3::new(0.10, 0.11, 0.12);

/// Поперёк дороги: клетчатая черта и ворота с флажками.
fn gate(s: &mut Shape, t: &Track) {
    let spot = |d, l| t.spot(d, l);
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
fn bunting(s: &mut Shape, t: &Track, d: f32, turn: f32) {
    let spot = |d, l| t.spot(d, l);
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
fn yard(t: &Track) -> (Vec<Shape>, Vec<(Vec2, Vec2, f32)>) {
    let (mut yard, mut shades) = ((0..CELLS).map(|_| Shape::new(leaf::LEAF)).collect::<Vec<_>>(), vec![]);
    let spot = |d, l| t.spot(d, l);
    if t.rally() {
        forest::woods(t, &mut yard, &mut shades);
    } else {
        city(t, &mut yard, &mut shades);
    }
    gate(&mut yard[cell(spot(0., 0.).0)], t);
    // фонари и флажки
    for (d, side) in t.lamps() {
        let (at, yaw) = spot(d, side * (WALL + 0.75));
        yard[cell(at)].board(at.extend(0.), Vec3::new(27., 1.6, 66.), yaw - side * FRAC_PI_2, leaf::LAMP, 1.1);
        shades.push((at, Vec2::splat(20.), 0.5));
    }
    for (d, turn) in [(52., 2.), (163., -3.), (262., 2.), (372., -2.)] {
        bunting(&mut yard[cell(spot(d, 0.).0)], t, d, turn);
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

fn city(t: &Track, yard: &mut [Shape], shades: &mut Vec<(Vec2, Vec2, f32)>) {
    let spot = |d, l| t.spot(d, l);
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
        if at.y.abs() > 56. || off_road(t, at) < WALL + r + 1.4 || put.iter().any(|o| o.0.distance(at) < o.1 + r + 1.2) {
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
        if off_road(t, at / U) > WALL + 3. {
            tree(&mut yard[cell(at)], at, 86. + 30. * chance(i, 9.), i as f32 * 0.9, BELTS);
            shades.push((at, Vec2::splat(72.), 0.6));
        }
    }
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
    let scope = DespawnOnExit(race.road.game);
    let leaves = leaves.map_or_else(|| Leaves(["balkon", "balkon-asphalt", "zhiguli-car", "zhiguli-dial", "zhiguli-needle"].map(|f| ld.load(&format!("{f}.webp"), true))), |l| l.clone());
    commands.insert_resource(leaves.clone());
    let [props, asphalt, car, dial, needle] = leaves.0;
    let n = roster.len();
    let me = eyes(&roster);
    let light = race.light();
    let rally = race.road.rally();
    commands.insert_resource(Troupe::new(n));
    if troupe.is_none() {
        commands.insert_resource(Cast::default());
    }

    let (yard, shades) = yard(race.road);
    let mut ground = Shape::new(Vec2::ONE);
    if race.road.rally() {
        forest::road(&mut ground, race.road);
    } else {
        road(&mut ground, race.road);
    }
    ground.sky();
    for shape in yard {
        let (yard, _) = space::under(&mut commands, (&mut depths, &mut sheets), meshes.add(shape.mesh()), Sheet3d { light, rally, ..Sheet3d::new(props.clone()) }, scope.clone());
        commands.entity(yard).insert(Lit);
    }
    let sheet = sheets.add(Sheet3d { lay: Lay::Solid, light, rally, ..Sheet3d::new(asphalt) });
    commands.spawn((Lit, Mesh2d(meshes.add(ground.mesh())), MeshMaterial2d(sheet), NoFrustumCulling, scope.clone()));
    let dot = stamp(&mut images, 64, 64, 255, |p| (1. - p.length()).max(0.).powf(0.7));
    // лист с прожилкой
    let leaf = stamp(&mut images, 48, 32, 255, |p| ((0.9 * (1. - (p.x / 1.45).powi(2)) - p.y.abs()) * 12.).clamp(0., 1.) * if p.y.abs() < 0.07 { 0.5 } else { 1. });
    for (p, size, k) in shades {
        commands.spawn((sprite(&dot, size, Color::srgba(0.01, 0.02, 0.03, k)), Transform::from_translation(p.extend(0.2)), scope.clone()));
    }

    // следы шин: пустые сетки, полосы дописываются на ходу
    let ink = vec![vec![[0f32; 3]; STRIPS * 4]; CHUNKS];
    let rubber = sheets.add(Sheet3d { tint: LinearRgba::WHITE.with_alpha(0.75), light, rally, ..Sheet3d::new(art.soft_shadow.clone()) });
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
    let mut cabins = std::collections::HashMap::new();
    let kits: Vec<Kit> = race.cars.iter().map(|c| if race.road.rally() { Kit::rally(c.body()) } else { Kit::roll(c.kit) }).collect();
    let mut shells = std::collections::HashMap::new();
    let lever = meshes.add(brake().mesh());
    let fires = Fire::ALL.map(|f| (f, f.image(&mut images)));
    for i in roster.ids() {
        let kit = &kits[i];
        let (interior, wheel_mesh) = cabins.entry(kit.body).or_insert_with(|| {
            (meshes.add(cabin(None, kit.body).mesh()), meshes.add(helm(kit.body).mesh()))
        });
        let (body, glass, tire) = shells.entry(race.cars[i].kit).or_insert_with(|| {
            let [body, glass] = shell(None, kit).map(|s| meshes.add(s.mesh()));
            (body, glass, meshes.add(zhiguli_tune::wheel(kit).mesh()))
        });
        let color = enamel(race.paints[i]);
        let material = Sheet3d { tint: color.into(), light, rally, ..Sheet3d::new(car.clone()) };
        // В плотной группе детали нескольких машин попадают на одни и те же точки.
        // Рисуем глубину раньше дорогого света, на тех же сетках и с теми же позами.
        let depth = rally.then(|| sheets.add(Sheet3d { lay: Lay::CarDepth, ..material.clone() }));
        let paint = sheets.add(material);
        let hidden = || (Transform::default(), Visibility::Hidden, scope.clone());
        let mut solid = |what: What, mesh: &Handle<Mesh>| {
            for sheet in depth.iter().chain([&paint]) {
                commands.spawn((Bit(i, what), Mesh2d(mesh.clone()), MeshMaterial2d(sheet.clone()), NoFrustumCulling, hidden()));
            }
        };
        for (what, mesh) in [(What::Shell, &*body), (What::Glass, &*glass), (What::Cabin, &*interior), (What::Helm, &*wheel_mesh), (What::Brake, &lever)] {
            solid(what, mesh);
        }
        for k in 0..4 {
            solid(What::Wheel(k), tire);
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
        for (fire, image) in fires.iter().filter(|f| f.0.on(kit) && (i != me || f.0 != Fire::Beam)) {
            let (size, color) = fire.look(kit);
            commands.spawn((Bit(i, What::Fire(*fire)), sprite(image, size, color), hidden()));
        }
    }
    // болельщики: у ворот и на поворотах, за оградой
    for (k, d) in [-11f32, -7.6, -4.2, 5.4, 8.6, 12.2, -9.4, -5.6, 6.8, 10.6, 70., 73., 76.4, 205., 208.6, 212., 330., 333., 336.4].into_iter().enumerate() {
        let side = if d.abs() < 20. { if k < 6 { 1. } else { -1. } } else if race.road.curve(d) > 0. { -1. } else { 1. };
        let at = race.road.spot(d, side * (WALL + 1.3 + 0.7 * chance(k, 6.))).0;
        let who = Sprite { color: Color::srgb(0.86, 0.78, 0.74), ..art.chushpan((k * 5 + 2) % art.cast.len(), art::frame::IDLE) };
        commands.spawn((Fan(k, at), who, art::FOOT, Transform::from_translation(at.extend(0.)), scope.clone()));
    }

    if settings.enabled {
        commands.spawn((AudioPlayer(motors.add(Motors::default())), PlaybackSettings::ONCE.with_volume(Volume::SILENT), scope));
    }
    commands.insert_resource(Show { motors: vec![Gearbox::default(); n], cars: vec![Look::default(); n], kits, roll: vec![Vec2::ZERO; n], helm: vec![0.; n], levers: vec![default(); n], crown: vec![((usize::MAX, 0), [0.; 2]); n], last: vec![[None; 4]; n], bump: vec![0.; n], leaf, ink, orbit: 1., rate: 1., ..default() });
    panel(&mut commands, &art, &roster, &race, &mut images, [dial, needle]);
}

// ---------------------------------------------------------------- каждый кадр

/// Что показываем: обычно — то, что есть; после своего финиша — прошлое, всё медленнее и потом вдогонку.
fn watch(
    time: Res<Time>,
    clock: Res<RoundClock>,
    state: Res<State<AppState>>,
    roster: Res<Roster>,
    race: Res<Race>,
    q: Query<(&Critter, &Transform)>,
    mut show: ResMut<Show>,
    mut out: MessageWriter<Sfx>,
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
            wheel_rates: car.wheel_rates(),
            vel: car.vel,
            acc: car.acc,
            beta: car.beta,
            slip: car.slip,
            skid: car.skid,
            hit: car.hit,
            off: car.off(),
            mud: car.mud,
            tread: car.tread,
            along: ahead,
            gas: u.gas,
            free: u.hand || !racing,
            hand: u.hand,
            spin: car.burn.min(1.),
            stop: !racing || car.stop(),
            veil: match clock.elapsed {
                _ if !car.ghost => 1.,
                t if t > race.road.ghost() - BLINK && t < race.road.ghost() => if (t * 5.) as i32 % 2 == 1 { 1. } else { 0.25 },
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
            *roll += now.wheel_rates * (path / RIM);
        }
    }
    show.cars = mix2;
    // рули, моторы и ёлочка идут с той же скоростью, что и показ
    let dt = dt * show.rate;
    for ((c, m), turn) in show.cars.iter().zip(&mut show.motors).zip(&mut show.helm) {
        m.step(dt, c.along, c.gas, c.free, c.spin);
        *turn += (c.steer * 3.4 - *turn) * (1. - (-16. * dt).exp());
    }
    for (i, (c, lever)) in show.cars.iter().zip(&mut show.levers).enumerate() {
        if lever.step(c.hand, dt) && i == me && racing {
            out.write(Sfx::Van(crate::van_sound::VanSfx::Latch));
        }
    }
    let [at, speed] = &mut show.pine;
    let (h, c) = (dt.min(0.03), &show.cars[me]);
    *speed += ((Vec2::new(-c.acc.x, -c.acc.y) * 0.07 - *at) * 70. - *speed * 2.2) * h;
    *at = (*at + *speed * h).clamp(Vec2::splat(-1.1), Vec2::splat(1.1));
}

/// За кормой: смотрим туда, куда машина летит, а не куда повёрнут нос, — занос видно сбоку.
/// До старта — медленный облёт, после финиша — облёт вокруг своей машины. Из салона — только сама гонка.
#[allow(clippy::too_many_arguments)]
fn camera(
    settings: Res<crate::settings::Settings>,
    time: Res<Time>,
    state: Res<State<AppState>>,
    roster: Res<Roster>,
    race: Res<Race>,
    (view, inside): (Res<space::Eyes>, Res<space::Inside>),
    mut troupe: ResMut<Troupe>,
    mut show: ResMut<Show>,
    mut cams: Query<(&mut Transform, &mut Projection), With<Camera2d>>,
) {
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
    let jolt = Vec3::new((show.now * 71.).sin(), (show.now * 83.).sin(), (show.now * 97.).sin()) * show.shake * 0.14 * settings.shake();
    // облёт: до старта вокруг стоящей машины, после финиша — от кормы к морде
    let fin = show.fin.map_or(0., |t| 1. - (-t * 1.1).exp());
    let k = show.orbit.max(fin);
    let side = if car.lane > 0. { 1. } else { -1. };
    let turn = show.orbit * (2.5 + (show.now * 0.35).sin() * 0.35) + side * (2.3 * fin + show.fin.unwrap_or(0.) * 0.05);
    let dist = mix(6.1 + v * 0.045, 5.6, k);
    let mut eye = at - Vec2::from_angle(show.yaw + turn) * dist;
    // в погоне камера выше ограды и может заглянуть за неё, в облёте — нет
    let (_, lane, way) = race.road.locate(eye, car.d);
    let over = lane.abs() - (WALL + mix(1.2, -0.8, k));
    if over > 0. {
        eye -= way.perp() * sign(lane) * over;
    }
    let ahead = at + Vec2::from_angle(show.yaw) * 5. * (1. - k);
    let lift = show.kits[me].body.roof() - Body::Zhiguli.roof();
    // В ралли видно обе колеи за багажником с запасками даже с крыши Газели.
    let chase = if race.road.rally() { 3.45 } else { 2.3 };
    let eye = (eye.extend(mix(chase, 1.3, k) + lift) + jolt) * U;
    *tf = Transform::from_translation(eye).looking_at(ahead.extend(mix(1.1, 0.85, k) + lift * (1. - k * 0.5)) * U, Vec3::Z);
    // справа выезжает таблица — машину сдвигаем влево
    let aside = ((show.fin.unwrap_or(0.) - TABLE + 0.4) / 0.9).clamp(0., 1.);
    tf.rotate_local_y(-0.36 * aside * aside * (3. - 2. * aside));
    space::set_fov(&mut lens, mix(show.fov, 0.8, k));

    show.cab = inside.0 && *state.get() == AppState::MiniGame && show.fin.is_none();
    troupe.hide = show.cab.then_some(me);
    show.gaze += (c.glance(car.handling().rear) - show.gaze) * ease(6.);
    if show.cab {
        let body = c.body();
        let sway = Vec3::new(-c.acc.x * 0.003, -c.acc.y * 0.004, 0.).clamp_length_max(0.06);
        let buzz = Vec3::Z * ((show.now * 47.).sin() + (show.now * 31.).sin()) * 0.0012 * (v / 12.).min(1.) * if c.off { 4. } else { 1. };
        let dir = Quat::from_rotation_z(show.gaze) * Vec3::new(1., 0., -0.13);
        *tf = Transform::from_translation(body.transform_point(show.kits[me].body.eye() + (show.kits[me].body.cab() + sway + buzz + jolt * 0.35) * U)).looking_to(c.rot * dir, c.rot * Vec3::Z);
        space::set_fov(&mut lens, view.car.to_radians() + v * 0.004);
    }
    if let Projection::Perspective(p) = &mut *lens {
        p.near = if show.cab { 0.7 } else { 1.5 };
    }
}

impl Look {
    fn body(&self) -> Transform {
        Transform::from_translation(self.at.extend(0.3 - DROP * U)).with_rotation(self.rot)
    }

    /// Куда из салона повернуть голову относительно носа: на ходу — в поворот, в заносе — туда, куда машина летит.
    /// Считаем по пути машины, а не по рулю: на малой скорости колёса вывернуты сильно, а едет она почти прямо,
    /// и голова моталась бы от каждой поправки. Поэтому медленно — смотрим ровно по носу.
    fn glance(&self, rear: f32) -> f32 {
        let v = self.along.max(1.);
        let brisk = ((v - 5.) / 7.).clamp(0., 1.);
        // как быстро загибается путь, рад/с; удары сюда не входят
        let bend = self.acc.y / v;
        // занос — только то, на что сорвало зад: в повороте без заноса середина машины и так идёт чуть боком
        let slide = self.beta - rear * bend / v;
        let to = bend * 0.3 + slide * 0.95;
        // мелкие поправки почти не видны, большие проходят целиком
        let to = to * to.abs() / (to.abs() + 0.03);
        (to * brisk * brisk * (3. - 2. * brisk)).clamp(-0.6, 0.6)
    }
}

/// Перехват: пока руль повёрнут меньше `hold`, кулак едет с ободом, дальше отпускает его, возвращается на полтора часа назад и
/// снова держит. Где кулак относительно своего места и насколько он сейчас в воздухе.
pub(crate) fn regrip(turn: f32, hold: f32) -> (f32, f32) {
    let k = ((turn - hold) / 0.5).clamp(0., 1.);
    (turn - 1.15 * k * k * (3. - 2. * k), (k * PI).sin())
}

/// Водители: сидят под самой крышей, держат руль, смотрят в поворот, их мотает; у того, чьими глазами смотрим, видны одни лапы.
#[allow(clippy::too_many_arguments)]
fn seat(
    roster: Res<Roster>,
    (look, settings): (Res<crate::look::Look>, Res<crate::settings::Settings>),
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
            show.crown[i] = ((who, cap), [m.crown(hat), m.crown(None)]);
        }
        // макушка под крышей; высокая шапка — чушпан мельче, чтобы глаза остались в окне
        let [tall, bare] = show.crown[i].1;
        let eyes = bare - 4.5;
        let cab = show.kits[i].body.cab() * U;
        let (roof, sill) = (1.385 * U, 1.1 * U);
        let size = ((roof - sill) / (tall - eyes)).min(0.62);
        let base = Transform::from_translation(cab + Vec3::new(SEAT * U, HELM[2] * U, roof - tall * size)).with_rotation(Quat::from_rotation_z(-FRAC_PI_2)).with_scale(Vec3::splat(size));
        let (wheel, turn, back) = (Transform::from_translation(cab) * wheel_at(), show.helm[i], base.to_matrix().inverse());
        let mut hands = [-1f32, 1.].map(|side| {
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
        // правая дёргает ручник
        let lever = show.levers[i];
        hands[0].0 = hands[0].0.lerp(back.transform_point3(brake_grip(show.kits[i].body, lever.up) * U), lever.hold);
        let roll = (c.acc.y * 0.022).clamp(-0.24, 0.24);
        let drive = Drive {
            hands,
            lean: Quat::from_rotation_y(roll) * Quat::from_rotation_x((c.acc.x * 0.014).clamp(-0.12, 0.12) - 0.1),
            look: Quat::from_rotation_z((c.steer * 0.9 + c.beta * 0.7).clamp(-0.75, 0.75)) * Quat::from_rotation_y(-roll * 0.6),
            wind: 1.15 + 0.12 * (show.now * 9. + i as f32).sin() * (c.vel.length() / 15.).min(1.),
            ..default()
        };
        let key = HATS[cap].key;
        let t = show.now + i as f32 * 1.7;
        let mut pose = m.drive(hat, |side| g.sway.swing(key, CHARACTERS[who].key, side), m.frame(clay::IDLE, t), &drive);
        if hide == Some(i) {
            // машина тут мельче, чем на паркинге
            let shoulder = |side: f32| show.kits[i].body.eye() + cab + base.rotation * (SHOULDER * Vec3::new(side, 1., 1.)) / SCALE;
            m.sleeves(&mut pose, [1., -1.].map(|side| back.transform_point3(shoulder(side))));
        }
        pose.lid = clay::blink(t);
        g.sway.step(m.head(&pose), c.acc.y * 0.4, (c.vel.length() / 25.).min(0.6), dt);
        let body = c.body() * base;
        g.far = i != me && cam.translation.distance(body.translation) > 7. * U;
        let veil = show.veil(i, me);
        g.show(&mut clays, &pose, LinearRgba::WHITE.with_alpha(veil), false);
        places[i] = (veil > 0.1).then_some(body);
    }
    let real = look.real(&settings);
    for (Skin(i, ink), mut mesh, mut tf, mut vis) in &mut skins {
        let g = &troupe.gait[*i];
        let shape = if hide == Some(*i) { g.look.and_then(|l| cast.paws.get(&(l.0, l.2))) } else { Some(g.shape(real && *ink)) };
        let shown = places[*i].zip(shape);
        vis.set_if_neq(if shown.is_some() { Visibility::Visible } else { Visibility::Hidden });
        if let Some((body, shape)) = shown {
            *tf = body;
            mesh.set_if_neq(Mesh2d(shape.clone()));
        }
    }
}

impl Show {
    /// Горят ли у машины фары и габариты: сел за руль — включились сами.
    fn lit(&self, i: usize) -> bool {
        self.now > 0.9 + 0.17 * (i * 5 % 8) as f32
    }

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
    race: Res<Race>,
    (look, settings): (Res<crate::look::Look>, Res<crate::settings::Settings>),
    (show, mut mirrors): (Res<Show>, ResMut<crate::mirrors::Mirrors>),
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
    let prepass = race.road.rally() && look.real(&settings);
    if let Some(c) = show.cars.get(me).filter(|_| show.cab) {
        mirrors.sat = true;
        for (k, (mid, size)) in show.kits[me].body.mirrors().into_iter().enumerate() {
            // своя машина нарисована на волос крупнее, см. `size` ниже
            mirrors.set(k, c.body() * Transform::from_translation(mid * U * 1.004), size * U * 1.004, 1.);
        }
    }
    for (Bit(i, what), mut tf, mut vis, sprite, paint) in &mut bits {
        let Some(c) = show.cars.get(*i) else { continue };
        let layer = paint.and_then(|m| sheets.get(&m.0)).map(|s| s.lay);
        if layer == Some(Lay::CarDepth) && !prepass {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let nose = (c.rot * Vec3::X).truncate().normalize_or(Vec2::X);
        let flat = Quat::from_rotation_z(nose.to_angle());
        // со старта все стоят в одной точке: чужие на волос меньше, поэтому видна своя, а не рябь
        let size = if *i == me { 1.004 } else { 1. - *i as f32 * 0.0015 };
        let body = c.body().with_scale(Vec3::splat(size));
        let cab = body * Transform::from_translation(show.kits[*i].body.cab() * U);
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
                // Кузов, стёкла, салон и колёса делят один материал на каждый проход.
                let lay = if layer == Some(Lay::CarDepth) { Lay::CarDepth } else if prepass { Lay::Whole } else { Lay::Cut };
                if let Some(m) = paint
                    && sheets.get(&m.0).is_some_and(|s| s.tint.alpha != veil || s.lay != lay)
                    && let Some(mut s) = sheets.get_mut(&m.0)
                {
                    s.tint.alpha = veil;
                    s.lay = lay;
                }
            }
            What::Glass | What::Cabin => *tf = body,
            What::Helm => *tf = cab * wheel_at() * Transform::from_rotation(Quat::from_rotation_x(-show.helm[*i])),
            What::Brake => *tf = cab * brake_at(show.kits[*i].body, show.levers[*i].up),
            What::Pine => {
                let [swing, _] = show.pine;
                *tf = cab * Transform::from_translation(at([0.19, 1.245, 0.])).with_rotation(Quat::from_rotation_x(swing.y) * Quat::from_rotation_y(-swing.x));
            }
            What::Dial(k) | What::Hand(k) => {
                let p = show.kits[*i].body.dial(*k);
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
                *tf = cab * Transform::from_translation(at(p) - Vec3::X * if hand { 0.12 } else { 0. }).with_rotation(face * Quat::from_rotation_z(turn));
            }
            What::Wheel(k) => {
                let (w, camber) = show.kits[*i].wheel(*k);
                let (steer, roll) = if *k < 2 { (c.steer, show.roll[*i].x) } else { (0., show.roll[*i].y) };
                let place = (c.at + nose * w.x * U + nose.perp() * w.y * U).extend(RIM * U + 0.1);
                *tf = Transform::from_translation(place).with_rotation(flat * Quat::from_rotation_z(steer) * camber * Quat::from_rotation_y(roll)).with_scale(Vec3::splat(size));
            }
            What::Shadow => {
                *tf = Transform::from_translation(c.at.extend(0.42)).with_rotation(flat);
                fade(0.85);
            }
            What::Fire(fire) => {
                let (place, bright) = fire.burn(&body, cam, c.stop, &show.kits[*i], show.now + *i as f32 * 0.37);
                *tf = place;
                // водители сели — фары загораются, одни за другими
                fade(if show.lit(*i) { bright } else { 0. });
            }
        }
    }
    // значки подлянок — над крышей, лицом к камере
    for (c, tf, kids) in &cars {
        let n = kids.len() as f32;
        let back = tf.rotation.inverse();
        for (k, kid) in kids.iter().enumerate() {
            if let Ok(mut b) = badges.get_mut(kid) {
                let up = Vec3::Z * (27. + (show.kits[c.player].body.roof() - Body::Zhiguli.roof()) * U) + face * Vec3::X * (k as f32 - (n - 1.) * 0.5) * 11.;
                (b.translation, b.rotation) = (back * up, back * face);
            }
        }
        if c.player == me
            && let Some(l) = show.cars.get(me)
        {
            let nose = (l.rot * Vec3::X).truncate();
            let beam = if show.lit(me) { (l.at + nose * 2. * U).extend(nose.x).extend(nose.y) } else { Vec4::ZERO };
            for m in &lit {
                if let Some(mut s) = sheets.get_mut(&m.0) {
                    s.light.beam[0] = beam;
                }
            }
        }
    }
}

/// Следы шин и клубы из-под колёс.
fn trail(
    mut commands: Commands,
    race: Res<Race>,
    time: Res<Time>,
    art: Res<Art>,
    mut rng: ResMut<FxRng>,
    mut show: ResMut<Show>,
    mut meshes: ResMut<Assets<Mesh>>,
    marks: Query<(&Marks, &Mesh2d)>,
    puffs: Query<(), Or<(With<Puff>, With<Flake>)>>,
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
            commands.spawn((Particle { vel: c.vel * U * 0.6, life: 0.22, gravity: 0. }, Puff(0.22, size), art.prop(Sheet::Fx, 0, size), Transform::from_translation(at.extend(9.)), DespawnOnExit(race.road.game)));
        }
        show.bump[i] = c.hit;
    }
    for ((c, kit), last) in show.cars.iter().zip(&show.kits).zip(&mut show.last) {
        let nose = (c.rot * Vec3::X).truncate().normalize_or(Vec2::X);
        let v = c.vel.length();
        for k in 0..4 {
            let (w, _) = kit.wheel(k);
            let p = c.at + (nose * w.x + nose.perp() * w.y) * U;
            let s = if k < 2 { c.skid } else { c.slip };
            let mud = c.mud[k];
            // Загрязнённая шина ещё несколько метров печатает след на асфальте.
            if (s > 0.12 || c.tread[k] > 0.04 && k >= 2) && v > 0.6 {
                match last[k] {
                    None => last[k] = Some(p),
                    Some(from) if from.distance(p) > 4. => {
                        if from.distance(p) < 40. {
                            let side = (p - from).normalize().perp() * (0.7 + 0.5 * s + 0.55 * c.tread[k]);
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
            if mud > 0. {
                if blow && room > 0 && v > 1. && (k >= 2 || mud > 0.4) {
                    // Комья летят из-под колеса назад и наружу. В глубокой луже выше и гуще.
                    let count = if mud > 0.5 { 3 } else { 1 };
                    for _ in 0..count.min(room) {
                        room -= 1;
                        let life = rng.0.range(0.26, 0.48) + mud * 0.18;
                        let vel = (c.vel * 0.33 - nose * (s * 4.) + nose.perp() * w.y.signum() * rng.0.range(0.7, 3.8)) * U;
                        let spin = Vec3::new(rng.0.range(-7., 7.), rng.0.range(-6., 6.), 8.);
                        let color = Color::srgb(0.51, 0.28, 0.14).mix(&Color::srgb(0.18, 0.09, 0.04), rng.0.f());
                        let size = Vec2::new(1.3, 0.92) * rng.0.range(0.6, 2.1);
                        commands.spawn((Particle { vel, life, gravity: 0. }, Flake { life, spin, mud: true }, sprite(&show.leaf, size, color), Transform::from_translation(p.extend(1.)), DespawnOnExit(race.road.game)));
                    }
                }
                continue;
            }
            let dust = c.off && v > 4.;
            if k > 1 && blow && room > 0 && c.veil == 1. && rng.0.chance((v - 6.) * if c.off { 0.03 } else { 0.012 }) {
                room -= 1;
                let life = rng.0.range(0.9, 1.6);
                let color = rng.0.pick(&[Color::srgb(0.93, 0.62, 0.16), Color::srgb(0.85, 0.38, 0.12), Color::srgb(0.7, 0.62, 0.2)]).unwrap();
                let vel = c.vel * U * rng.0.range(0.15, 0.4) + Vec2::new(rng.0.range(-22., 22.), rng.0.range(-22., 22.));
                let spin = Vec3::new(rng.0.range(-9., 9.), rng.0.range(-9., 9.), rng.0.range(-5., 5.));
                commands.spawn((Particle { vel, life, gravity: 0. }, Flake { life, spin, mud: false }, sprite(&show.leaf, Vec2::new(3.4, 2.2), color), Transform::from_translation(p.extend(1.)), DespawnOnExit(race.road.game)));
            }
            if (k > 1 || c.wheel_rates.x > 1.) && blow && room > 0 && (dust && rng.0.chance(0.6) || s > 0.3 && rng.0.chance(s)) {
                room -= 1;
                let life = rng.0.range(0.35, 0.65);
                let vel = c.vel * U * 0.16 + Vec2::new(rng.0.range(-9., 9.), rng.0.range(-9., 9.));
                let color = if dust { Color::srgb(0.62, 0.52, 0.34) } else { Color::srgb(0.86, 0.88, 0.9) };
                let size = rng.0.range(8., 12.) * (0.7 + 0.5 * s.max(0.4));
                let mut puff = art.prop(Sheet::Fx, 2, size);
                puff.color = color;
                puff.flip_x = rng.0.chance(0.5);
                commands.spawn((Particle { vel, life, gravity: 0. }, Puff(life, size), puff, Transform::from_translation(p.extend(3.)), DespawnOnExit(race.road.game)));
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
    // Листья планируют, комья летят по параболе.
    for (p, &Flake { life, spin, mud }, mut tf, mut s) in &mut flakes {
        let k = 1. - (p.life / life).clamp(0., 1.);
        tf.translation.z = 0.8 + if mud {
            0.5 * 9.81 * U * p.life * (life - p.life)
        } else {
            (k * PI).sin() * (5. + spin.x.abs())
        };
        tf.rotation = Quat::from_scaled_axis(spin * life * k * (1.6 - k));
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
    let squeal = if mine.off || mine.mud.iter().any(|&d| d > 0.) { 0. } else { mine.slip.max(mine.skid * 0.7) * (v / 5. + mine.spin).min(1.) * show.rate.min(1.) };
    let vol = if show.fin.is_some_and(|t| t > TABLE) { 0.22 } else { 0.8 };
    let mix = Mix { cars: cars.collect(), speed: v * tune, squeal, vol };
    if let Ok(mut m) = motors.0.lock() {
        *m = mix;
    }
    sink.set_volume(Volume::Linear(if paused.0 { 0. } else { settings.gain(settings.sfx * settings.ambient) }));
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
fn map(t: &Track) -> Image {
    let size = Vec2::new(196., 196. * MAP.1.y / MAP.1.x) * MAP.0;
    let (w, h) = (size.x as usize, size.y as usize);
    let mut far = vec![99f32; w * h];
    let mut mud = vec![false; w * h];
    for i in 0..t.p.len() * 3 {
        let at = i as f32 * t.ds / 3.;
        let p = on_map(t.pose(at, 0.).0) * size;
        let soft = t.rally() && matches!(rally::surface(t, at, 0.), rally::Surface::Mud(_));
        for y in (p.y as usize).saturating_sub(26)..(p.y as usize + 26).min(h) {
            for x in (p.x as usize).saturating_sub(26)..(p.x as usize + 26).min(w) {
                let d = &mut far[y * w + x];
                let gap = p.distance(Vec2::new(x as f32 + 0.5, y as f32 + 0.5));
                if gap < *d {
                    *d = gap;
                    mud[y * w + x] = soft;
                }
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
        let road = if mud[k] { Vec3::new(192., 102., 43.) } else { Vec3::new(52., 66., 70.) };
        let mut c = Vec3::new(9., 20., 22.).lerp(Vec3::new(255., 234., 192.), edge).lerp(road, tar);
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

/// Цвет машины на карте, радаре и в таблице: чуть светлее краски, чтобы чёрная не терялась на тёмном.
fn tag(race: &Race, i: usize) -> Color {
    enamel(race.paints[i]).mix(&Color::WHITE, 0.18)
}

fn panel(commands: &mut Commands, art: &Art, roster: &Roster, race: &Race, images: &mut Assets<Image>, [dial, needle]: [Handle<Image>; 2]) {
    let (me, laps) = (eyes(roster), race.laps);
    let part = |early: bool| (Dash(early), DespawnOnExit(race.road.game), Visibility::Hidden);
    let scope = part(false);
    let round = |size: f32| Node { width: Val::Px(size), height: Val::Px(size), border: UiRect::all(Val::Px(3.)), border_radius: BorderRadius::MAX, position_type: PositionType::Absolute, ..default() };
    // слева: морды по порядку, первый сверху
    commands.spawn((corner(Some(16.), None, Some(92.), None), scope.clone())).with_children(|c| {
        for i in roster.ids() {
            let size = if i == me { 48. } else { 34. };
            c.spawn((Face(i), art.face(roster.players[i].character), round(size), BorderColor::all(tag(race, i)), BackgroundColor(T_INK.with_alpha(0.55)), ZIndex((i == me) as i32)));
        }
    });
    // справа сверху: карта и круги
    commands.spawn((Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(2.), ..corner(None, Some(14.), Some(12.), None) }, part(true))).with_children(|c| {
        c.spawn((ui::Brush(T_INK.with_alpha(0.62)), Node { position_type: PositionType::Absolute, left: Val::Px(-14.), right: Val::Px(-26.), top: Val::Px(-14.), bottom: Val::Px(-6.), ..default() }));
        c.spawn((ImageNode::new(images.add(map(race.road))), Node { width: Val::Px(MAP.1.x), height: Val::Px(MAP.1.y), ..default() })).with_children(|c| {
            for i in roster.ids() {
                let size = if i == me { 20. } else { 13. };
                let edge = if i == me { Color::WHITE } else { T_INK };
                c.spawn((Pin(i), Node { margin: UiRect { left: Val::Px(-size * 0.5), top: Val::Px(-size * 0.5), ..default() }, ..round(size) }, BackgroundColor(tag(race, i)), BorderColor::all(edge), ZIndex((i == me) as i32)));
            }
        });
        if let Some(spec) = race.rally {
            c.spawn(ui::hud_title(spec.name, 21., HUD_TEXT));
        }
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
    commands.spawn((Radar, plate, BackgroundColor(Color::NONE), DespawnOnExit(race.road.game), Visibility::Hidden)).with_children(|c| {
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
                .with_child((ImageNode::new(art.sedan.clone()).with_color(tag(race, i)), Node { width: Val::Percent(100.), height: Val::Percent(100.), ..default() }));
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
    let way = car.d.max(0.) / race.road.lap;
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
    race: Res<Race>,
    roster: Res<Roster>,
    show: Res<Show>,
    mut disc: Query<(&mut Visibility, &mut BackgroundColor), (With<Radar>, Without<Blip>)>,
    mut blips: Query<(&Blip, &mut UiTransform, &mut BackgroundColor, &Children)>,
    mut icons: Query<&mut ImageNode>,
) {
    let Ok((mut vis, mut back)) = disc.single_mut() else { return };
    let me = eyes(&roster);
    let most = match show.cars.get(me) {
        Some(my) if show.cab && clock.elapsed > race.road.ghost() - BLINK => show.cars.iter().enumerate().filter(|c| c.0 != me).map(|(_, c)| seen(scan(my, c))).fold(0., f32::max),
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
            icon.color.set_alpha(alpha);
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
    let scope = DespawnOnExit(race.road.game);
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
                    c.spawn((ImageNode::new(art.sedan.clone()).with_color(tag(&race, i)), Node { width: Val::Px(62.), height: Val::Px(31.), flex_shrink: 0., ..default() }));
                    c.spawn((ui::text(p.name.clone(), 17., ui::CHALK), TextLayout::no_wrap()));
                    c.spawn(ui::grow());
                    // ещё едет — полоска пройденного
                    c.spawn((Line(i, Cell::Road), Node { width: Val::Px(120.), height: Val::Px(10.), border: UiRect::all(Val::Px(2.)), ..default() }, BorderColor::all(T_INK), BackgroundColor(T_INK.with_alpha(0.6)), Visibility::Inherited))
                        .with_child((Line(i, Cell::Way), Node { width: Val::Percent(0.), height: Val::Percent(100.), ..default() }, BackgroundColor(tag(&race, i)), Visibility::Inherited));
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
            Cell::Way => node.width = Val::Percent((car.d / (race.road.lap * race.laps as f32) * 100.).clamp(0., 100.)),
            Cell::Lost => show(car.done.is_none() && late),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rally_shader_covers_every_lamp_and_surface() {
        use bevy::mesh::VertexAttributeValues;

        // Вариант RALLY в space.wesl берёт пять четвёрок фонарей и не рисует комнаты.
        let road = rally::course();
        assert!(road.lamps().count() <= 5 * 4);
        let check = |shape: Shape, car: bool| {
            let mesh = shape.mesh();
            let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) else { panic!() };
            for &[_, _, _, m] in colors {
                assert!(!(m > 0.97 && m < 0.978), "поверхность помещения {m}");
                if car {
                    // Для этих материалов глубина повторяет покрытие цветного прохода.
                    assert!([0.7, mark::CAR, mark::PANE, mark::PLAIN, mark::SOLID, mark::GLOSS].contains(&m), "материал машины {m}");
                }
            }
        };
        for part in yard(road).0 {
            check(part, false);
        }
        for model in [Body::Niva, Body::Gazelle, Body::Bukhanka] {
            let kit = Kit::rally(model);
            for shape in shell(None, &kit).into_iter().chain([cabin(None, model), helm(model), zhiguli_tune::wheel(&kit), pine()]) {
                check(shape, true);
            }
        }
    }

    /// Радар повёрнут по своей машине: кто слева — слева, кто впереди — сверху, где бы ни был север.
    #[test]
    fn radar_turns_with_the_car() {
        for yaw in [0f32, 1., 2.5, -2.] {
            let (nose, me) = (Vec2::from_angle(yaw), Vec2::new(300., -90.));
            let car = |ahead: f32, left: f32, turn: f32| Look { at: me + (nose * ahead + nose.perp() * left) * U, rot: Quat::from_rotation_z(yaw + turn), ..default() };
            let my = car(0., 0., 0.);
            assert!((scan(&my, &my).1 + FRAC_PI_2).abs() < 1e-3, "своя носом вверх");
            let (at, _, gap) = scan(&my, &car(0., 2. * HULL.y + 1., 0.));
            assert!(at.x < -20. && at.y.abs() < 0.1 && (gap - 1.).abs() < 0.01, "слева: {at} {gap}");
            let (at, turn, gap) = scan(&my, &car(2. * HULL.x + 2., 0., 0.3));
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
            let (mut c, h) = (Car::new(track(), 0, 0., 0.), 1. / 120.);
            c.vel = dir(c.yaw) * v;
            let (from, mut gaze) = (c.yaw, 0f32);
            let (mut peak, mut top, mut fast) = (0f32, 0f32, Vec2::ZERO);
            for k in 0..300 {
                let on = (k as f32) * h < hold;
                let (yaw, was) = (c.yaw, gaze);
                c.step(Pedals { wheel: on as i32 as f32, gas: if c.vel.length() < v { 0.5 } else { 0. }, hand: hand && on }, h);
                let l = Look { along: c.vel.dot(dir(c.yaw)), acc: c.acc, beta: c.beta, ..default() };
                gaze += (l.glance(c.handling().rear) - gaze) * (1. - (-6. * h).exp());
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
}
