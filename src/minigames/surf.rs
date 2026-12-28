//! Гонка над кварталами. Вдоль трассы +Y, высота Z. Модель движения — воздушный
//! стрейф и скольжение по крутой плоскости, без наземного трения и автоповорота.
use bevy::prelude::*;

use super::{Game, playing};
use crate::{
    audio::Sfx,
    common::*,
    flow::{HudLine, MatchState},
};

#[path = "surf_view.rs"]
mod view;

const G: Game = Game::Surf;
const UNIT: f32 = 0.25;
const GRAVITY: f32 = 800. * UNIT;
const BANK: f32 = 1.25;
const RIDGE_EPS: f32 = 0.001;
const EDGE_TOLERANCE: f32 = 1.;
const STEP: f32 = 1. / 120.;
const COUNT: usize = 15;
/// Во сколько раз шире разрывы после второй рампы. Растёт и перепад высоты, иначе до следующей не долететь.
const SPREAD: f32 = 1.4;

/// Прямой участок ската. У соседних граней совпадают рёбра, в том числе на загибе трамплина.
#[derive(Clone, Copy)]
struct Face {
    ridge: Vec3,
    end: f32,
    side: f32,
    width: f32,
    slope: f32,
}

impl Face {
    fn point(self, u: f32, y: f32) -> Vec3 {
        self.ridge + Vec3::new(self.side * u, y, self.slope * y - BANK * u)
    }

    fn normal(self) -> Vec3 {
        Vec3::new(self.side * BANK, -self.slope, 1.).normalize()
    }

    /// Доля шага, на которой ноги пересекают скат сверху. Снизу под рампой можно пролететь.
    fn hit(self, p: Vec3, step: Vec3) -> Option<f32> {
        let n = self.normal();
        let toward = -step.dot(n);
        let height = (p - self.ridge).dot(n);
        if toward <= 0. || height < -0.002 || height > toward {
            return None;
        }
        let t = height.max(0.) / toward;
        let at = p + step * t;
        let u = self.side * (at.x - self.ridge.x);
        (u >= -RIDGE_EPS && u <= self.width && at.y >= self.ridge.y - 0.001 && at.y <= self.end + 0.001).then_some(t)
    }

    /// Доля шага до касания и подъём ног на полотно при зацепе за переднюю кромку.
    fn landing(self, p: Vec3, step: Vec3, start: f32) -> Option<(f32, f32)> {
        let entering = self.ridge.y == start && p.y < start && p.y + step.y >= start;
        if entering && step.z < 0. && step.dot(self.normal()) < 0. {
            let t = ((start - p.y) / step.y).min(1.);
            let at = p + step * t;
            let u = self.side * (at.x - self.ridge.x);
            let lift = self.ridge.z - BANK * u - at.z;
            if (0. ..=self.width).contains(&u) && (0. ..=EDGE_TOLERANCE).contains(&lift) {
                return Some((t, lift));
            }
        }
        self.hit(p, step).map(|t| (t, 0.))
    }
}

#[derive(Clone)]
struct Ramp {
    start: Vec3,
    end: Vec3,
    fork: f32,
    width: f32,
    faces: Vec<Face>,
}

// Поперечное положение гребней. Развилки, длина разрывов, крутизна спуска
// и места вылетов у каждого маршрута свои.
const ROUTES: [[i16; COUNT]; 3] = [
    [0, 42, 75, 20, -52, -90, -25, 54, 110, 50, -36, -98, -48, 28, 0],
    [0, -68, 0, 78, 8, -76, 0, 85, 0, -85, -12, 85, 0, -70, 0],
    [0, 12, -58, -120, -95, -22, 64, 135, 116, 46, -38, -105, -100, -32, 0],
];
const NAMES: [&str; 3] = ["Волна", "Зигзаг", "Каскад"];

fn course(variant: usize) -> Vec<Ramp> {
    let route = variant % ROUTES.len();
    let mirror = if variant / ROUTES.len() % 2 == 0 { 1. } else { -1. };
    let (mut y, mut z) = (0., 0.);
    let mut ramps = Vec::new();
    for (i, &x) in ROUTES[route].iter().enumerate() {
        // В длинной серии после зеркальных заездов меняются и сами трамплины.
        let kind = (i + 2 * route + variant / 6) % 5;
        let fork = if i > 0 && i + 1 < COUNT && kind == 3 { 93. } else { 0. };
        let width = if fork > 0. { 93. } else { [155., 128., 145., 130., 168.][kind] };
        let start = Vec3::new(mirror * x as f32, y, z);
        let mut faces = Vec::new();
        let len = [310., 248., 365., 300., 235.][kind];
        let drop = [0.24, 0.12, 0.32, 0.20, 0.08][kind];
        let kick = [0.04, 0.10, 0.16, 0.06, 0.14][kind];
        for j in 0..=4 {
            let dy = if j == 0 { len - 80. } else { 20. };
            let slope = -drop + (drop + kick) * j as f32 * 0.25;
            for offset in [-fork, fork].into_iter().take(if fork > 0. { 2 } else { 1 }) {
                for side in [-1., 1.] {
                    faces.push(Face { ridge: Vec3::new(start.x + offset, y, z), end: y + dy, side, width, slope });
                }
            }
            y += dy;
            z += slope * dy;
        }
        ramps.push(Ramp { start, end: Vec3::new(start.x, y, z), fork, width, faces });
        let gap = if i == 0 { 1. } else { SPREAD };
        y += [75., 110., 135., 85., 100.][kind] * gap;
        z -= [62., 72., 78., 70., 69.][kind] * gap;
    }
    ramps
}

#[derive(Clone, Default)]
struct Rider {
    remainder: f32,
    pos: Vec3,
    vel: Vec3,
    checkpoint: usize,
    best: f32,
    finish: Option<f32>,
    resets: usize,
}

impl Rider {
    fn launch(&mut self, ramps: &[Ramp], i: usize) {
        let r = &ramps[self.checkpoint];
        let side = if (i + self.resets) % 2 == 0 { 1. } else { -1. };
        let offset = 28. + (i / 2) as f32 * 6.;
        self.pos = r.start + Vec3::new(side * (offset - r.fork), 0., 36. - BANK * offset);
        self.vel = Vec3::Y * 165.;
    }

    fn reset(&mut self, ramps: &[Ramp], i: usize) {
        self.resets += 1;
        self.launch(ramps, i);
    }

    fn slide(&mut self, mut face: Face, i: usize) {
        // На гребне пересекаются допуски двух скатов. Выходим из них по ходу
        // стрейфа, а при отвесном падении разводим игроков по разным сторонам.
        if (self.pos.x - face.ridge.x).abs() <= RIDGE_EPS {
            face.side = if self.vel.x != 0. {
                self.vel.x.signum()
            } else if i % 2 == 0 {
                1.
            } else {
                -1.
            };
            self.pos = face.point(2. * RIDGE_EPS, self.pos.y - face.ridge.y);
        }
        let n = face.normal();
        self.vel -= n * self.vel.dot(n).min(0.);
        self.pos += n * 0.0005;
    }

    // Темп меняет количество шагов, а не физику полёта или чувствительность руля.
    fn advance(&mut self, ramps: &[Ramp], i: usize, mv: Vec2, pace: f32, now: f32, dt: f32) {
        self.remainder += dt * pace;
        while self.remainder >= STEP && self.finish.is_none() {
            self.remainder -= STEP;
            self.step(ramps, i, mv, now - self.remainder / pace);
        }
    }

    fn step(&mut self, ramps: &[Ramp], i: usize, mv: Vec2, now: f32) {
        if self.finish.is_some() {
            return;
        }
        // Половина силы тяжести до движения и половина после.
        self.vel.z -= GRAVITY * STEP * 0.5;
        accelerate(&mut self.vel, mv);
        let mut left = STEP;
        for _ in 0..4 {
            let delta = self.vel * left;
            let mut hit = None;
            let mut first = 1.;
            for (k, ramp) in ramps.iter().enumerate() {
                if self.pos.y.min(self.pos.y + delta.y) > ramp.end.y || self.pos.y.max(self.pos.y + delta.y) < ramp.start.y {
                    continue;
                }
                for face in &ramp.faces {
                    if let Some((t, lift)) = face.landing(self.pos, delta, ramp.start.y)
                        && t <= first
                    {
                        first = t;
                        hit = Some((k, *face, lift));
                    }
                }
            }
            self.pos += delta * first;
            let Some((k, face, lift)) = hit else { break };
            self.pos.z += lift;
            self.slide(face, i);
            left *= 1. - first;
            self.checkpoint = self.checkpoint.max(k);
            self.best = self.best.max(self.pos.y);
        }
        self.vel.z -= GRAVITY * STEP * 0.5;
        let end = ramps.last().unwrap().end;
        // При перелёте через рампу граница падения следует за трассой.
        // Точка возврата при этом меняется только после касания.
        let section = ramps.partition_point(|r| r.start.y <= self.pos.y).saturating_sub(1);
        // Финиш — вся плоскость арки: выше, ниже и сбоку от неё тоже.
        if self.pos.y >= end.y {
            self.finish = Some(now);
            self.vel = Vec3::ZERO;
        } else if self.pos.z < ramps[section].end.z - 365. || self.pos.y < ramps[self.checkpoint].start.y - 15. || self.pos.x.abs() > 365. {
            self.reset(ramps, i);
        }
    }

    fn score(&self, limit: f32, distance: f32) -> f32 {
        self.finish.map_or(self.best - distance, |t| limit - t + 1.)
    }
}

/// Ограничена проекция скорости на нажатое направление, а не сама скорость.
/// Как на surf-серверах с airaccelerate 100, для силы берётся полная желаемая
/// скорость, для предела — только 30 единиц в секунду.
fn accelerate(v: &mut Vec3, mv: Vec2) {
    let wish = mv.extend(0.).normalize_or_zero();
    let speed = 250. * UNIT * mv.length();
    let add = speed.min(30. * UNIT) - v.dot(wish);
    if add > 0. {
        *v += wish * add.min(100. * speed * STEP);
    }
}

#[derive(Resource, Clone)]
pub(crate) struct Race {
    route: usize,
    ramps: std::sync::Arc<[Ramp]>,
    riders: Vec<Rider>,
    sent: bool,
}

impl Race {
    pub(crate) fn marker(&self, from: Vec3, dir: Vec3) -> f32 {
        self.ramps.iter().flat_map(|r| &r.faces).filter_map(|f| f.hit(from, dir * 1000.)).reduce(f32::min).map_or(300., |t| t * 1000.)
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(crate::flow::AppState::View), view::preload)
        .add_systems(OnEnter(G), (setup, view::setup, view::start).chain())
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, logic.in_set(GameSet::Logic).run_if(playing(G)));
    super::yard::plugin::<Race, _>(app, view::paint);
}

fn setup(mut commands: Commands, roster: Res<Roster>, state: Res<MatchState>) {
    let variant = (state.round * state.repeats + state.sub) % 9;
    let ramps = course(variant);
    let mut riders = vec![Rider::default(); roster.len()];
    for (i, rider) in riders.iter_mut().enumerate() {
        rider.launch(&ramps, i);
    }
    commands.insert_resource(Race { route: variant % ROUTES.len(), ramps: ramps.into(), riders, sent: false });
}

fn steer(r: &Rider, ramps: &[Ramp]) -> Vec2 {
    if r.finish.is_some() {
        return Vec2::ZERO;
    }
    let ramp = &ramps[r.checkpoint];
    let next = &ramps[(r.checkpoint + 1).min(COUNT - 1)];
    let flying = r.pos.y >= ramp.end.y;
    let aim = if flying { next } else { ramp };
    // До смены ската чушпана ещё несёт вбок. Целимся с поправкой на снос,
    // иначе на зигзаге успеваем перелететь за гребень ещё до смены клавиши.
    let x = r.pos.x + r.vel.x * 0.3 - aim.start.x;
    let side = if x >= 0. { 1. } else { -1. };
    let across = x - side * aim.fork;
    if flying {
        // Повернуть голову при стрейфе, затем погасить поперечную скорость у гребня.
        let target = (-across * 2.).clamp(-86., 86.);
        let turn = (target - r.vel.x).signum();
        Vec2::new(turn, (7.5 - target * turn) / r.vel.y).normalize()
    } else if across.abs() < 8. && r.vel.x.abs() < 10. {
        Vec2::ZERO
    } else {
        -Vec2::X * across.signum()
    }
}

fn bots(race: Res<Race>, roster: Res<Roster>, mut intents: ResMut<Intents>) {
    for i in roster.ids().filter(|&i| roster.players[i].is_bot) {
        intents.set(i, Intent { mv: steer(&race.riders[i], &race.ramps), ..default() });
    }
}

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    intents: Res<Intents>,
    effects: Res<Effects>,
    mut race: ResMut<Race>,
    mut critters: Query<(&mut Transform, &mut Critter)>,
    mut hud: ResMut<HudLine>,
    mut out: MessageWriter<RoundOver>,
    mut sfx: MessageWriter<Sfx>,
) {
    let race = &mut *race;
    if race.sent {
        return;
    }
    let me = roster.me().unwrap_or(0);
    let prev = race.riders[me].clone();
    for (i, r) in race.riders.iter_mut().enumerate() {
        if r.finish.is_none() && intents.get(i).reload {
            r.reset(&race.ramps, i);
        }
        r.advance(&race.ramps, i, intents.get(i).mv, effects.of(i).pace(), clock.elapsed, time.delta_secs());
    }
    for (mut tf, mut c) in &mut critters {
        let r = &race.riders[c.player];
        tf.translation = r.pos;
        c.anim = if r.finish.is_some() { Anim::Win } else { Anim::Idle };
    }
    let r = &race.riders[me];
    if r.resets != prev.resets {
        sfx.write(Sfx::Slip);
    } else if r.finish != prev.finish {
        sfx.write(Sfx::Win);
    } else if r.checkpoint != prev.checkpoint {
        sfx.write(Sfx::Whoosh);
    }
    let speed = r.vel.truncate().length() * effects.of(me).pace() / UNIT;
    hud.0 = match r.finish {
        Some(t) => format!("Финиш   {t:.2} с"),
        None => format!("{}   {} / {COUNT}\n{speed:.0} u/s", NAMES[race.route], r.checkpoint + 1),
    };
    if clock.time_up() || race.riders.iter().all(|r| r.finish.is_some()) {
        race.sent = true;
        let scores: Vec<_> = race.riders.iter().map(|r| r.score(clock.limit, race.ramps.last().unwrap().end.y)).collect();
        let mut result = RoundOver::from_scores(&scores);
        result.note = race.riders.iter().filter_map(|r| r.finish).reduce(f32::min).map(|t| format!("Лучшее время — {t:.2} с"));
        out.write(result);
    }
}

pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Race>();
    view::sim_types(r);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strafe_caps_only_the_wish_component() {
        let mut v = Vec3::new(0., 240., -50.);
        accelerate(&mut v, Vec2::Y);
        assert_eq!(v, Vec3::new(0., 240., -50.));
        accelerate(&mut v, Vec2::X);
        accelerate(&mut v, Vec2::X);
        assert_eq!(v, Vec3::new(7.5, 240., -50.));
        accelerate(&mut v, -Vec2::X);
        assert_eq!(v, Vec3::new(-7.5, 240., -50.));
    }

    #[test]
    fn both_banks_catch_fast_falls_only_from_above() {
        let ramps = course(0);
        for f in ramps[0].faces.iter().take(2) {
            let p = f.point(31., 80.);
            let down = -Vec3::Z * 100.;
            assert!((f.hit(p - down * 0.5, down).unwrap() - 0.5).abs() < 0.0001);
            assert!(f.hit(p + down, -down * 2.).is_none());
            assert!(f.hit(f.point(f.width + 1., 50.) + Vec3::Z, down).is_none());
            assert!(f.normal().z < 0.7);
        }
    }

    // На «Волне» жмём A со старта, затем переключаемся на D без поворота камеры.
    fn wave_run(ramps: &[Ramp], switch: usize, steps: usize) -> Rider {
        let mut r = Rider::default();
        r.launch(ramps, 0);
        for tick in 0..steps {
            let mv = if tick < switch { -Vec2::X } else { Vec2::X };
            r.step(ramps, 0, mv, tick as f32 * STEP);
            assert_eq!(r.resets, 0, "шаг {tick}");
        }
        r
    }

    #[test]
    fn skipping_a_ramp_does_not_reset_before_landing() {
        let ramps = course(0);
        // С третьей рампы перелетаем через развилку на пятую.
        let mut r = wave_run(&ramps, 198, 857);
        assert!(r.pos.y > ramps[4].start.y && r.pos.z < ramps[2].end.z - 365.);
        assert_eq!(r.checkpoint, 2);
        for tick in 857..880 {
            r.step(&ramps, 0, Vec2::X, tick as f32 * STEP);
        }
        assert_eq!(r.resets, 0);
        assert_eq!(r.checkpoint, 4);
    }

    #[test]
    fn near_miss_at_front_edge_lands_on_the_bank() {
        let ramps = course(0);
        // В первом заезде ноги на входе на 0.108 ниже полотна, во втором — на 0.037 выше.
        for switch in [132, 134] {
            let r = wave_run(&ramps, switch, 260);
            assert_eq!(r.checkpoint, 1, "смена на шаге {switch}");
            let f = ramps[1].faces[1];
            assert!((r.pos - f.ridge).dot(f.normal()) >= -0.002);
        }
    }

    #[test]
    fn edge_assist_preserves_underpasses_and_misses() {
        let ramps = course(0);
        let f = ramps[1].faces[1];
        for (u, y, depth, vz) in [
            (30., 0., 2., -60.),                 // ниже кромки
            (30., 0., 0.1, 60.),                 // летим снизу вверх
            (f.width + 1., 0., 0.1, -60.),       // за боковым краем
            (30., f.end - f.ridge.y, 0.1, -40.), // под стыком граней
        ] {
            let incoming = Vec3::new(0., 200., vz);
            let pos = f.point(u, y) - Vec3::Z * depth - incoming * (STEP * 0.5);
            let vel = incoming + Vec3::Z * (GRAVITY * STEP * 0.5);
            let mut r = Rider { pos, vel, ..default() };
            r.step(&ramps, 0, Vec2::ZERO, 0.);
            assert_eq!((r.checkpoint, r.resets), (0, 0), "u={u}, y={y}, depth={depth}, vz={vz}");
        }
    }

    #[test]
    fn slow_landings_do_not_reset_on_the_lip() {
        let ramps = course(0);
        let lip = *ramps[0].faces.last().unwrap();
        for u in [0., 30.] {
            let pos = lip.point(u, 4.) + Vec3::Z * 0.4;
            let mut r = Rider { pos, vel: Vec3::new(0., 16., -100.), ..default() };
            for _ in 0..12 {
                r.step(&ramps, 0, Vec2::ZERO, 0.);
                assert_eq!(r.resets, 0, "u={u}");
            }
            assert!(r.pos.y > pos.y && r.vel.y < 15.);
            assert!(r.pos.x > pos.x);
        }
    }

    #[test]
    fn ridge_sends_rider_down_one_bank_even_on_forks() {
        let ramps = course(0);
        for (k, ramp) in ramps.iter().enumerate() {
            for face in ramp.faces.iter().filter(|f| f.ridge.y == ramp.start.y && f.side < 0.) {
                let ridge = face.point(0., 40.);
                for (i, vx, side) in [(0, 0., 1.), (1, 0., -1.), (0, -20., -1.), (1, 20., 1.)] {
                    // Попадаем в гребень на середине шага.
                    let incoming = Vec3::new(vx, 165., -120.);
                    let pos = ridge - incoming * (STEP * 0.5);
                    let vel = incoming + Vec3::Z * (GRAVITY * STEP * 0.5);
                    let mut r = Rider { pos, vel, checkpoint: k, ..default() };
                    r.step(&ramps, i, Vec2::ZERO, 0.);
                    assert_eq!(r.resets, 0);
                    assert!((r.pos.x - ridge.x) * side > 0.1 && r.vel.x * side > 0., "k={k}, i={i}, vx={vx}");
                    assert!(r.vel.y >= 165.);
                }
            }
        }
    }

    #[test]
    fn holding_into_the_bank_keeps_momentum_through_the_lip() {
        let ramps = course(0);
        for i in 0..2 {
            let mut r = Rider::default();
            r.launch(&ramps, i);
            let input = -Vec2::X * r.pos.x.signum();
            for _ in 0..360 {
                if r.pos.y >= ramps[0].end.y {
                    break;
                }
                r.step(&ramps, i, input, 0.);
                assert_eq!(r.resets, 0);
            }
            assert!(r.pos.y >= ramps[0].end.y);
            assert!(r.vel.y > 210.);
            assert!(r.vel.z > 0.);
        }
    }

    #[test]
    fn series_has_nine_distinct_playable_layouts() {
        let mut layouts = Vec::new();
        for v in 0..9 {
            let ramps = course(v);
            let layout: Vec<_> = ramps.iter().map(|r| (r.start, r.fork)).collect();
            assert!(!layouts.contains(&layout));
            layouts.push(layout);
            for i in 0..10 {
                let mut r = Rider::default();
                r.launch(&ramps, i);
                for tick in 0..3600 {
                    let mv = steer(&r, &ramps);
                    for j in 0..2 {
                        r.step(&ramps, i, mv, (tick * 2 + j) as f32 * STEP);
                    }
                    if r.finish.is_some() {
                        break;
                    }
                }
                assert!(r.finish.is_some(), "вариант {v}, игрок {i}, рампа {}, возвратов {}", r.checkpoint, r.resets);
            }
        }
    }

    #[test]
    fn no_mouse_needed_to_finish() {
        for v in 0..9 {
            let ramps = course(v);
            let mut r = Rider::default();
            r.launch(&ramps, 0);
            for tick in 0..3600 {
                // Только A или D, без добавки от поворота головы.
                let mv = Vec2::X * steer(&r, &ramps).x.signum();
                for j in 0..2 {
                    r.step(&ramps, 0, mv, (tick * 2 + j) as f32 * STEP);
                }
                if r.finish.is_some() {
                    break;
                }
            }
            assert!(r.finish.is_some(), "вариант {v}");
        }
    }

    #[test]
    fn speed_items_keep_every_course_playable() {
        let dt = 1. / 60.;
        for v in 0..9 {
            let ramps = course(v);
            for rate in [1.25, 0.7] {
                for i in 0..=10 {
                    // Десять стартовых мест ботов и проезд с клавишами без мыши.
                    let keyboard = i == 10;
                    let player = if keyboard { 0 } else { i };
                    let mut r = Rider::default();
                    r.launch(&ramps, player);
                    for tick in 1..=3600 {
                        let now = tick as f32 * dt;
                        let mv = steer(&r, &ramps);
                        let mv = if keyboard { Vec2::X * mv.x.signum() } else { mv };
                        let pace = if rate < 1. && now >= 5. { 1. } else { rate };
                        r.advance(&ramps, player, mv, pace, now, dt);
                        if r.finish.is_some() { break; }
                    }
                    assert!(r.finish.is_some(), "трасса {v}, место {i}, темп {rate}");
                }
            }
        }
    }

    #[test]
    fn fall_preserves_progress_and_whole_wall_wins() {
        let ramps = course(1);
        let mut r = Rider { pos: ramps[4].end - Vec3::Z * 400., checkpoint: 4, best: ramps[4].end.y, ..default() };
        r.step(&ramps, 0, Vec2::ZERO, 1.);
        assert_eq!(r.resets, 1);
        assert_eq!(r.pos.y, ramps[4].start.y);
        assert_eq!(r.best, ramps[4].end.y);
        let end = ramps.last().unwrap().end;
        // Стена финиша засчитывается целиком, даже мимо арки и без касания последних рамп.
        for off in [Vec3::ZERO, Vec3::Z * 600., Vec3::new(300., 0., 90.), Vec3::new(-300., 0., -200.)] {
            let mut r = Rider { pos: end + off - Vec3::Y, vel: Vec3::Y * 240., ..r.clone() };
            r.checkpoint = COUNT - 3;
            r.step(&ramps, 0, Vec2::ZERO, 2.);
            assert_eq!(r.finish, Some(2.), "{off}");
        }
        let score = |t| Rider { finish: t, ..r }.score(60., end.y);
        assert!(score(None) < score(Some(59.)) && score(Some(20.)) > score(Some(30.)));
    }
}
