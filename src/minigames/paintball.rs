//! «Пейнтбол» от первого лица. Команды сходятся из углов случайного квартала, зона сжимается к середине.
//! Квартал и ходьба — те же, что в «Зелёнке», но постройки стоят в объёме (`Thing`): шарики, взгляд и камера
//! бьются о те же коробки, что нарисованы. Картинка — в `paintball_view.rs`.
use super::{
    Game,
    balkon::{BODY, Prop, pierce, touch},
    kit::*,
    playing,
    zelenka::{self, HALF_BODY, START, Wall, ray, steer, yard},
};
use crate::{audio::Sfx, common::*};
use bevy::prelude::*;
use std::{
    f32::consts::{FRAC_1_SQRT_2, FRAC_PI_4, PI},
    sync::Arc,
};

#[path = "paintball_view.rs"]
mod view;

const G: Game = Game::Paintball;
const SPEED: f32 = 76.;
const PELLET: f32 = 900.;
const RELOAD: f32 = 0.3;
/// Бег на Shift: во сколько раз быстрее и сколько секунд пистолет вскидывают вверх, а потом обратно — пока не опущен, стрелять нельзя.
const SPRINT: f32 = 1.5;
const RAISE: f32 = 0.2;
/// Сколько после попадания новое не считается.
const SAFE: f32 = 0.3;
/// За краем зоны минус жизнь раз в столько секунд.
const BURN: f32 = 0.9;
/// Дальше боты никого не замечают.
const SIGHT: f32 = 230.;
/// Высота глаз и где от них дуло: вперёд, вправо, вниз — там же, где сопло перед глазами (`view::hold`).
const EYE: f32 = 14.5;
const MUZZLE: Vec3 = Vec3::new(6.4, 1.6, 1.2);
/// Насколько можно задрать или опустить голову.
const PITCH: f32 = 0.7;
/// Забор: три четверти двора «Зелёнки» по каждой стороне.
const EDGE: Vec2 = Vec2::new(441., 222.);
const FENCE: f32 = 26.;
/// Середина и полуразмер места старта в углу квартала.
const CAMP: Vec2 = Vec2::new(EDGE.x - 54., EDGE.y - 50.);
const CAMP_HALF: Vec2 = Vec2::new(45., 40.);
/// Углы старта команд. Сколько команд — решает `Game::team_count` (4, 3 или 2, строго поровну).
const CORNERS: [Vec2; 4] = [Vec2::new(-1., 1.), Vec2::new(1., -1.), Vec2::new(1., 1.), Vec2::new(-1., -1.)];

#[derive(Clone, Default)]
struct Fighter {
    hp: u8,
    immune: f32,
    /// Сколько уже стоит за краем зоны.
    burn: f32,
    out: Option<f32>,
    /// Взгляд: поворот (0 — вдоль x, против часовой) и наклон.
    look: Vec2,
    vel: Vec2,
    /// Бег: насколько вскинут пистолет, 0..`RAISE`. Щелчок на бегу ждёт в `cue`, пока тот опустится.
    run: f32,
    cue: bool,
    /// Чья краска на шкуре: команда.
    paint: usize,
    /// Сколько раз попал: по счётчику вспыхивает метка у прицела.
    hits: u32,
    // для ботов: куда идёт, в кого целится и насколько мажет, жмёт ли, когда думать снова
    dir: Vec2,
    target: Option<usize>,
    miss: Vec2,
    fire: bool,
    think_at: f32,
}

impl Fighter {
    /// Вскинуть или опустить пистолет: бегут только вперёд, а огонь важнее бега.
    fn hurry(&mut self, it: Intent, dt: f32) {
        let ahead = it.mv.dot(Vec2::new(self.look.x.cos_x(), self.look.x.sin_x())) > 0.3;
        self.cue |= it.action && self.run > 0.;
        let on = self.out.is_none() && it.alt_held && ahead && !it.action_held && !self.cue;
        self.run = (self.run + if on { dt } else { -dt }).clamp(0., RAISE);
    }
}

#[derive(Resource, Clone)]
struct Arena {
    walls: Arc<[Wall]>,
    things: Arc<[Thing]>,
    boxes: Arc<[[Vec3; 2]]>,
    roads: Roads,
    players: Vec<Fighter>,
    team: Vec<u8>,
    end: End,
}

/// Летящий шарик. `lag` — насколько в прошлом стрелок видел чужих, когда стрелял.
#[derive(Component, Clone)]
struct Pellet {
    owner: usize,
    dir: Vec3,
    lag: u8,
}

impl Arena {
    /// Чьими глазами досматривает раунд выбывший: своих, а если их нет — любого, кто ещё в игре.
    fn eye(&self, me: usize) -> usize {
        let alive = |i: &usize| self.players[*i].out.is_none();
        let all = 0..self.players.len();
        if alive(&me) {
            return me;
        }
        all.clone().filter(alive).find(|&i| self.team[i] == self.team[me]).or_else(|| all.clone().find(alive)).unwrap_or(me)
    }

    /// Куда попадёт взгляд: путь и чужой, если он на пути. `foes` — кто где стоит.
    fn gaze(&self, from: Vec3, dir: Vec3, foes: impl Iterator<Item = (usize, Vec2)>) -> (f32, Option<usize>) {
        let wall = strike(&self.boxes, from, dir, 400.).map_or(400., |h| h.0);
        let hit = foes.filter_map(|(i, p)| touch(from, dir, p, BODY.y).map(|t| (t, i))).min_by(|a, b| a.0.total_cmp(&b.0));
        hit.filter(|h| h.0 < wall).map_or((wall, None), |(t, i)| (t, Some(i)))
    }
}

fn eye_at(p: Vec2) -> Vec3 {
    p.extend(EYE)
}

fn look_dir(look: Vec2) -> Vec3 {
    Vec3::new(look.x.cos_x() * look.y.cos_x(), look.x.sin_x() * look.y.cos_x(), look.y.sin_x())
}

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(2. * PI) - PI
}

/// Взгляд и ход одним числом: по сети у прицела и хода общие байты (`Intent::aim`), а в игре от первого лица
/// нужно и то и другое. Поперёк — поворот, вдоль — наклон (177 ступеней) и один из девяти ходов.
/// `way` — куда идти относительно взгляда: вправо и вперёд.
/// ponytail: стик толкает только в полную силу и по восьми сторонам; для плавного хода нужны свои байты в протоколе.
fn pack(look: Vec2, way: Vec2) -> Vec2 {
    let step = if way.length() < 0.2 { 0. } else { (way.to_angle() / FRAC_PI_4).round().rem_euclid(8.) + 1. };
    let (x, y) = ((wrap(look.x) / PI * 800.).round(), (look.y / PITCH * 88.).round().clamp(-88., 88.) * 9. + step - 4.);
    // ноль занят: он значит «прицела нет»
    Vec2::new(if x == 0. && y == 0. { 1. } else { x }, y) / 800.
}

fn unpack(aim: Vec2) -> Option<(Vec2, Vec2)> {
    if aim == Vec2::ZERO {
        return None;
    }
    let (x, y) = ((aim.x * 800.).round(), (aim.y * 800.).round() as i32 + 4);
    let way = match y.rem_euclid(9) {
        0 => Vec2::ZERO,
        k => {
            let a = (k - 1) as f32 * FRAC_PI_4;
            Vec2::new(a.cos_x(), a.sin_x())
        }
    };
    Some((Vec2::new(x / 800. * PI, y.div_euclid(9) as f32 / 88. * PITCH), way))
}

fn bounds(t: f32) -> Vec2 {
    EDGE * ((41. - t) / 33.).clamp(0., 1.)
}

pub fn plugin(app: &mut App) {
    view::plugin(app);
    app.add_systems(OnEnter(G), setup.before(view::setup))
        .add_systems(Update, (people, bots).chain().in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, logic.in_set(GameSet::Logic).run_if(playing(G)));
}

// ---------------------------------------------------------------- квартал в объёме

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Prop(Prop),
    Booth,
    Boiler,
    Hedge,
    Fence,
}

impl Kind {
    /// Чем стала постройка «Зелёнки» (номер вырезки `zelenka::CELLS`) и какой она высоты.
    fn of(cell: usize) -> (Kind, f32) {
        match cell {
            0 => (Kind::Prop(Prop::Garage), 36.),
            1 => (Kind::Prop(Prop::Kiosk), 36.),
            2 => (Kind::Booth, 38.),
            3 => (Kind::Boiler, 40.),
            4 => (Kind::Prop(Prop::Car), 20.),
            5 | 6 => (Kind::Prop(Prop::Bus), 33.),
            7 | 13 => (Kind::Prop(Prop::Container), 30.),
            8 => (Kind::Prop(Prop::Bins), 20.),
            9 => (Kind::Hedge, 24.),
            10 => (Kind::Prop(Prop::Crates), 24.),
            11 => (Kind::Prop(Prop::Tires), 12.5),
            12 => (Kind::Fence, FENCE),
            14 => (Kind::Prop(Prop::Blocks), 12.),
            _ => (Kind::Prop(Prop::Carpet), 25.5),
        }
    }

    fn size(self) -> Vec3 {
        match self {
            Kind::Prop(p) => p.size(),
            Kind::Booth => Vec3::new(60., 36., 34.),
            Kind::Boiler => Vec3::new(62., 36., 32.),
            Kind::Hedge => Vec3::new(52., 9., 21.),
            Kind::Fence => Vec3::new(48., 4., 21.),
        }
    }
}

/// Предмет во дворе: что, где середина низа, повёрнут ли на четверть, во сколько раз растянут по своим осям.
#[derive(Clone, Copy, Debug)]
struct Thing {
    kind: Kind,
    at: Vec2,
    turned: bool,
    fit: Vec3,
}

impl Thing {
    /// Коробки, из которых он сложен: нижний и верхний угол.
    fn boxes(&self) -> Vec<[Vec3; 2]> {
        let s = self.kind.size();
        let whole = [[-s.x * 0.5, s.x * 0.5, -s.y * 0.5, s.y * 0.5, 0., s.z]];
        let list: &[[f32; 6]] = if let Kind::Prop(p) = self.kind { p.boxes() } else { &whole };
        list.iter()
            .map(|b| {
                let (lo, hi) = (Vec3::new(b[0], b[2], b[4]) * self.fit, Vec3::new(b[1], b[3], b[5]) * self.fit);
                let (lo, hi) = if self.turned { (Vec3::new(-hi.y, lo.x, lo.z), Vec3::new(-lo.y, hi.x, hi.z)) } else { (lo, hi) };
                [lo + self.at.extend(0.), hi + self.at.extend(0.)]
            })
            .collect()
    }
}

/// Постройка → предметы вдоль неё. Лишнюю толщину срезаем: в тонкую стену «Зелёнки» упирались бы перед ней.
fn build(w: &mut Wall) -> Vec<Thing> {
    let (kind, tall) = Kind::of(w.cell);
    let native = kind.size();
    let k = tall / native.z;
    let size = if w.vertical { w.rect.size().yx() } else { w.rect.size() };
    let size = size.with_y(size.y.min(native.y * k * 1.5));
    let mid = w.rect.center();
    w.rect = Rect::from_center_size(mid, if w.vertical { size.yx() } else { size });
    let n = (size.x / (native.x * k)).round().max(1.);
    let along = if w.vertical { Vec2::Y } else { Vec2::X };
    (0..n as usize)
        .map(|i| Thing {
            kind,
            at: mid + along * size.x * ((i as f32 + 0.5) / n - 0.5),
            turned: w.vertical,
            fit: Vec3::new(size.x / n / native.x, size.y / native.y, k),
        })
        .collect()
}

/// Квартал со свободными углами для команд и кругом в середине для развязки.
fn quarter(rng: &mut GameRng) -> (Vec<Wall>, Vec<Thing>) {
    let [a, b, c, d] = CORNERS.map(|c| Rect::from_center_half_size(c * CAMP, CAMP_HALF));
    let mut walls = yard(rng, EDGE, &[START, a, b, c, d]);
    let things = walls.iter_mut().flat_map(build).collect();
    (walls, things)
}

/// Все коробки двора вместе с забором вокруг.
fn boxes(things: &[Thing]) -> Vec<[Vec3; 2]> {
    let fence = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].map(|d| {
        let (mid, half) = (d * (EDGE + 2.), d.abs() * 2. + d.perp().abs() * (EDGE + 4.));
        [(mid - half).extend(0.), (mid + half).extend(FENCE)]
    });
    things.iter().flat_map(Thing::boxes).chain(fence).collect()
}

/// Первое на пути луча не длиннее `far`: сколько до него и куда смотрит его грань.
fn strike(boxes: &[[Vec3; 2]], from: Vec3, dir: Vec3, mut far: f32) -> Option<(f32, Vec3)> {
    let mut best = None;
    if dir.z < -1e-4 && -from.z / dir.z < far {
        far = -from.z / dir.z;
        best = Some((far, Vec3::Z));
    }
    for &[lo, hi] in boxes {
        if let Some((t, axis)) = pierce(from, dir, lo, hi, far) {
            far = t;
            best = Some((t, -Vec3::AXES[axis] * dir[axis].signum()));
        }
    }
    best
}

fn setup(mut commands: Commands, roster: Res<Roster>, mut rng: ResMut<GameRng>) {
    let (walls, things) = quarter(&mut rng);
    let team = split_into(roster.len(), G.team_count(roster.len()).unwrap_or(2), &mut rng);
    let players = team
        .iter()
        .map(|&t| {
            let dir = -CORNERS[t as usize];
            Fighter { hp: 3, dir: dir * FRAC_1_SQRT_2, look: Vec2::new((dir.y * EDGE.y).atan2_x(dir.x * EDGE.x), 0.), ..default() }
        })
        .collect();
    commands.insert_resource(Arena {
        roads: Roads::new(&walls),
        boxes: boxes(&things).into(),
        walls: walls.into(),
        things: things.into(),
        players,
        team,
        end: default(),
    });
}

/// Место старта: кучкой в углу, два ряда.
fn camp(team: &[u8], i: usize) -> Vec2 {
    let corner = CORNERS[team[i] as usize];
    let k = (0..i).filter(|&j| team[j] == team[i]).count();
    corner * (CAMP + Vec2::new(26., 20.)) - corner * Vec2::new((k / 2) as f32 * 16., (k % 2) as f32 * 14.)
}

// ---------------------------------------------------------------- боты

/// Дороги к середине для ботов: у каждой клетки — следующая по пути. Не меняется за раунд, копии дешёвые.
#[derive(Clone)]
struct Roads(Arc<[usize]>);

const CELL: f32 = 8.;
const COLS: usize = (EDGE.x * 2. / CELL) as usize;
const ROWS: usize = (EDGE.y * 2. / CELL) as usize;

fn cell_at(i: usize) -> Vec2 {
    (Vec2::new((i % COLS) as f32, (i / COLS) as f32) + 0.5) * CELL - EDGE
}

impl Roads {
    fn new(walls: &[Wall]) -> Self {
        let mut next = vec![usize::MAX; COLS * ROWS];
        let middle = ROWS / 2 * COLS + COLS / 2;
        next[middle] = middle;
        let mut queue = std::collections::VecDeque::from([middle]);
        while let Some(i) = queue.pop_front() {
            let (x, y) = (i % COLS, i / COLS);
            for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < COLS, i + 1), (y > 0, i.wrapping_sub(COLS)), (y + 1 < ROWS, i + COLS)] {
                if ok && next[j] == usize::MAX {
                    next[j] = i;
                    // у самой стены тоже знаем, куда отойти, но сквозь неё пути нет
                    if walls.iter().all(|w| !w.rect.inflate(HALF_BODY).contains(cell_at(j))) {
                        queue.push_back(j);
                    }
                }
            }
        }
        Self(next.into())
    }

    /// Направление к самой дальней точке пути, до которой можно пробежать по прямой.
    fn home(&self, walls: &[Wall], p: Vec2) -> Vec2 {
        let c = ((p + EDGE) / CELL).as_uvec2().min(UVec2::new(COLS as u32 - 1, ROWS as u32 - 1));
        let mut i = c.y as usize * COLS + c.x as usize;
        let mut to = p;
        for step in 0..12 {
            i = self.0.get(i).copied().unwrap_or(i);
            if i == usize::MAX {
                break;
            }
            let q = cell_at(i);
            if step == 0 || ray(walls, p, q - p, HALF_BODY - 0.01).0 == 1. {
                to = q;
            }
        }
        (to - p).normalize_or_zero()
    }
}

/// Куда боту бежать: из-под края зоны, вокруг врага на расстоянии выстрела или на поиски.
fn plan(walls: &[Wall], roads: &Roads, p: Vec2, dir: Vec2, enemy: Option<Vec2>, now: f32, rng: &mut GameRng) -> Vec2 {
    if p.abs().cmpgt(bounds(now + 3.) - 20.).any() {
        return roads.home(walls, p);
    }
    let goal = if let Some(q) = enemy {
        let to = (q - p).normalize_or_zero();
        let side = to.perp() * if to.perp().dot(dir) < 0. { -1. } else { 1. };
        to * ((q.distance(p) - 100.) / 40.).clamp(-1., 1.) + side * 0.6
    } else {
        dir + dir.perp() * rng.range(-0.55, 0.55) - p.normalize_or_zero() * 0.5
    };
    steer(walls, EDGE, p, dir, goal)
}

/// Куда целиться в того, кто стоит в `q`: по поясу, а если он за низким укрытием — в голову. `None` — не видно.
fn spot(boxes: &[[Vec3; 2]], p: Vec2, q: Vec2) -> Option<f32> {
    if p.distance(q) > SIGHT {
        return None;
    }
    [9., 15.].into_iter().find(|&z| {
        let to = q.extend(z) - eye_at(p);
        let far = to.length();
        far < 1. || strike(boxes, eye_at(p), to / far, far).is_none()
    })
}

/// Взгляд и ход людей из `Intent::aim`. Ход — уже во дворе, поэтому подлянки портят его, как в любой игре.
fn people(roster: Res<Roster>, mut arena: ResMut<Arena>, mut intents: ResMut<Intents>) {
    for i in roster.ids().filter(|&i| !roster.players[i].is_bot) {
        let it = intents.get(i);
        let f = &mut arena.players[i];
        let mut way = Vec2::ZERO;
        if let Some(it) = unpack(it.aim) {
            (f.look, way) = it;
        }
        let ahead = Vec2::new(f.look.x.cos_x(), f.look.x.sin_x());
        intents.set(i, Intent { mv: ahead * way.y - ahead.perp() * way.x, ..it });
    }
}

#[allow(clippy::too_many_arguments)]
fn bots(
    time: Res<Time>,
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    clock: Res<RoundClock>,
    mut arena: ResMut<Arena>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
    q: Query<(&Body, &Transform)>,
) {
    let (now, dt) = (clock.elapsed, time.delta_secs().min(0.1));
    let mut at: Vec<_> = q.iter().filter(|(b, _)| !b.out).map(|(b, t)| (b.i, pos(t))).collect();
    at.sort_by_key(|x| x.0);
    let Arena { walls, boxes, roads, players, team, .. } = &mut *arena;
    let vel: Vec<Vec2> = players.iter().map(|f| f.vel).collect();
    for &(i, p) in at.iter().filter(|x| roster.players[x.0].is_bot) {
        let f = &mut players[i];
        let sk = skill.get(i);
        if now >= f.think_at {
            // за спиной замечает только тех, кто рядом, или когда уже попали
            let ahead = Vec2::new(f.look.x.cos_x(), f.look.x.sin_x());
            let notice = |q: Vec2| f.immune > 0. || q.distance(p) < 45. || ahead.dot(q - p) > 0.;
            let foe = at
                .iter()
                .filter(|x| team[x.0] != team[i] && notice(x.1) && spot(boxes, p, x.1).is_some())
                .min_by(|a, b| a.1.distance_squared(p).total_cmp(&b.1.distance_squared(p)));
            f.dir = plan(walls, roads, p, f.dir, foe.map(|x| x.1), now, &mut rng);
            // только что заметил — сперва наводится
            f.fire = foe.is_some() && f.target == foe.map(|x| x.0) && rng.chance(0.15 + 0.5 * sk);
            f.target = foe.map(|x| x.0);
            f.miss = Vec2::new(rng.range(-1., 1.), rng.range(-1., 1.)) * (0.04 + 0.13 * (1. - sk));
            f.think_at = now + 0.35 - sk * 0.15;
        }
        let foe = f.target.and_then(|j| at.iter().find(|x| x.0 == j)).and_then(|&(j, q)| Some((q, spot(boxes, p, q)?, vel[j])));
        let want = match foe {
            Some((q, z, v)) => {
                // с упреждением: пока шарик долетит, враг сдвинется
                let to = (q + v * q.distance(p) / PELLET).extend(z) - eye_at(p);
                Vec2::new(to.y.atan2_x(to.x), to.z.atan2_x(to.truncate().length())) + f.miss
            }
            None => Vec2::new(f.dir.y.atan2_x(f.dir.x), 0.),
        };
        let rate = (3. + 4. * sk) * dt;
        let turn = wrap(want.x - f.look.x);
        f.look.x = wrap(f.look.x + turn.clamp(-rate, rate));
        f.look.y = (f.look.y + (want.y - f.look.y).clamp(-rate, rate)).clamp(-PITCH, PITCH);
        let action_held = f.fire && foe.is_some() && turn.abs() < 0.08;
        // никого не видно — бегом
        intents.set(i, Intent { mv: f.dir * (0.7 + 0.3 * sk), action_held, alt_held: foe.is_none(), ..default() });
    }
}

// ---------------------------------------------------------------- раунд

#[allow(clippy::too_many_arguments)]
fn logic(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    art: Res<crate::art::Art>,
    intents: Res<Intents>,
    mut arena: ResMut<Arena>,
    mut q: Query<(&mut Body, &mut Transform, &mut Critter)>,
    mut shots: Query<(Entity, &Pellet, &mut Transform), Without<Body>>,
    mut sfx: MessageWriter<Sfx>,
    mut out: MessageWriter<RoundOver>,
) {
    if arena.end.due(&clock) {
        let winner = sole_team(&arena.team, &arena.players);
        out.write(by_survival(&arena.players.iter().map(|p| p.out).collect::<Vec<_>>(), |i| {
            if Some(arena.team[i]) == winner { 1.0e7 } else { 0. }
        }));
    }
    if arena.end.over() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let mut list = sorted(&mut q);
    let before: Vec<Vec2> = list.iter().map(|(_, t, _)| pos(t)).collect();
    for (b, _, _) in &list {
        arena.players[b.i].hurry(intents.get(b.i), dt);
    }
    walk(&mut list, &intents, dt, SPEED, -EDGE, EDGE, |i, _| 1. + (SPRINT - 1.) * arena.players[i].run / RAISE);
    for ((b, t, _), from) in list.iter_mut().zip(before) {
        let p = zelenka::walk(&arena.walls, EDGE, from, pos(t) - from);
        t.translation = p.extend(0.);
        arena.players[b.i].vel = (p - from) / dt.max(0.001);
    }
    // кого задело: сам и чей шарик
    let mut hits = vec![None; roster.len()];
    for (e, shot, mut tf) in &mut shots {
        let (from, step) = (tf.translation, PELLET * dt);
        let paint = arena.team[shot.owner] as usize;
        let wall = strike(&arena.boxes, from, shot.dir, step);
        // своих шарик пролетает насквозь
        let victim = (0..list.len())
            .filter(|&k| !list[k].0.out && arena.team[list[k].0.i] != arena.team[shot.owner])
            .filter_map(|k| touch(from, shot.dir, seen(&list, k, shot.lag), BODY.y).filter(|&t| t <= step).map(|t| (list[k].0.i, t)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|v| wall.is_none_or(|w| v.1 < w.0));
        tf.translation += shot.dir * step;
        if let Some((i, t)) = victim {
            hits[i] = Some(shot.owner);
            view::splash(&mut commands, &art, from + shot.dir * t, paint);
        } else if let Some((t, normal)) = wall {
            view::splat(&mut commands, &art, from + shot.dir * t, normal, paint);
        }
        if victim.is_some() || wall.is_some() || pos(&tf).abs().cmpgt(EDGE + 200.).any() {
            commands.entity(e).despawn();
        }
    }
    let safe = bounds(clock.elapsed);
    for (b, t, c) in &mut list {
        if b.out {
            continue;
        }
        let f = &mut arena.players[b.i];
        f.immune = (f.immune - dt).max(0.);
        f.burn = if pos(t).abs().cmpge(safe).any() { f.burn + dt } else { 0. };
        let hit = hits[b.i].filter(|_| f.immune <= 0.);
        if hit.is_none() && f.burn < BURN {
            continue;
        }
        if f.burn >= BURN {
            f.burn = 0.;
        }
        f.hp = f.hp.saturating_sub(1);
        f.immune = SAFE;
        if f.hp == 0 {
            b.out = true;
            f.out = Some(clock.elapsed);
            f.vel = Vec2::ZERO;
            c.anim = Anim::Fail;
        }
        sfx.write(Sfx::Splat);
        if let Some(owner) = hit {
            arena.players[b.i].paint = arena.team[owner] as usize;
            arena.players[owner].hits += 1;
        }
    }
    for k in 0..list.len() {
        let (b, t, _) = &list[k];
        let (i, p, lag) = (b.i, pos(t), b.lag);
        let it = intents.get(i);
        let f = &mut arena.players[i];
        if b.out || b.cd > 0. || f.run > 0. || !(it.action || it.action_held || f.cue) {
            continue;
        }
        f.cue = false;
        list[k].0.cd = RELOAD;
        // дуло сбоку от глаз, а летит шарик туда, где перекрестье
        let look = arena.players[i].look;
        let (eye, dir) = (eye_at(p), look_dir(look));
        let foes = (0..list.len()).filter(|&j| !list[j].0.out && arena.team[list[j].0.i] != arena.team[i]).map(|j| (list[j].0.i, seen(&list, j, lag)));
        let (far, _) = arena.gaze(eye, dir, foes);
        let right = Vec3::new(look.x.sin_x(), -look.x.cos_x(), 0.);
        let from = eye + dir * MUZZLE.x + right * MUZZLE.y - right.cross(dir) * MUZZLE.z;
        let dir = (eye + dir * far.max(20.) - from).normalize();
        view::shot(&mut commands, &art, Pellet { owner: i, dir, lag }, from, arena.team[i] as usize);
        if roster.me() == Some(i) {
            sfx.write(Sfx::Click);
        }
    }
    let alive = list.iter().filter(|(b, _, _)| !b.out).count();
    if sole_team(&arena.team, &arena.players).is_some() || alive == 0 || clock.time_up() {
        for (b, _, c) in &mut list {
            if !b.out {
                c.anim = Anim::Win;
            }
        }
        arena.end.mark(&clock);
    }
}

/// Команда, которая одна осталась в игре.
fn sole_team(team: &[u8], players: &[Fighter]) -> Option<u8> {
    let mut alive = (0..team.len()).filter(|&i| players[i].out.is_none()).map(|i| team[i]);
    let first = alive.next()?;
    alive.all(|t| t == first).then_some(first)
}

pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Arena>();
    r.comp::<Pellet>();
    view::sim_types(r);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rng(seed: u64) -> GameRng {
        GameRng(rand::SeedableRng::seed_from_u64(seed))
    }

    #[test]
    fn closing_arena_and_last_team() {
        assert_eq!(bounds(0.), EDGE);
        assert_eq!(bounds(41.), Vec2::ZERO);
        let p = |out: Option<f32>| Fighter { out, ..default() };
        assert_eq!(sole_team(&[0, 1, 0], &[p(None), p(Some(1.)), p(None)]), Some(0));
        assert_eq!(sole_team(&[0, 1, 2], &[p(None), p(None), p(Some(1.))]), None);
    }

    #[test]
    fn sprint_is_forward_and_yields_to_fire() {
        let run = |f: &mut Fighter, it: Intent, n: usize| (0..n).for_each(|_| f.hurry(it, 0.05));
        let (mut f, ahead) = (Fighter::default(), Intent { mv: Vec2::X, alt_held: true, ..default() });
        run(&mut f, ahead, 9);
        assert_eq!(f.run, RAISE);
        // вбок, назад и без Shift — шагом, с огнём — тоже
        for it in [Intent { mv: Vec2::Y, ..ahead }, Intent { mv: -Vec2::X, ..ahead }, Intent { alt_held: false, ..ahead }, Intent { action_held: true, ..ahead }] {
            let mut f = f.clone();
            run(&mut f, it, 9);
            assert_eq!(f.run, 0.);
        }
        // щелчок на бегу не теряется: Shift ещё держат, а пистолет уже опускается
        f.hurry(Intent { action: true, ..ahead }, 0.05);
        run(&mut f, ahead, 9);
        assert!(f.run == 0. && f.cue);
    }

    /// Взгляд и ход доезжают вместе, ноль не выходит никогда: он значит «прицела нет».
    #[test]
    fn look_and_way_share_the_aim() {
        assert!(unpack(Vec2::ZERO).is_none());
        for a in -20..=20 {
            for b in -7..=7 {
                for way in [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::NEG_Y, Vec2::new(-FRAC_1_SQRT_2, FRAC_1_SQRT_2)] {
                    let look = Vec2::new(a as f32 / 20. * PI, b as f32 / 7. * PITCH);
                    let aim = pack(look, way);
                    assert!(aim != Vec2::ZERO && aim.abs().max_element() <= 1.);
                    // сеть возит восьмисотые
                    let (l, w) = unpack((aim * 800.).round() / 800.).unwrap();
                    assert!(wrap(l.x - look.x).abs() < 0.005 && (l.y - look.y).abs() < 0.005 && w.distance(way) < 0.001, "{look} {way} → {l} {w}");
                }
            }
        }
    }

    /// Постройки не вылезают за то, во что упираются лапы: шарик не бьётся о пустоту, а бегущий не проходит сквозь стену.
    #[test]
    fn things_stand_where_walls_are() {
        for seed in 0..16 {
            let (walls, things) = quarter(&mut rng(seed));
            for t in &things {
                for [lo, hi] in t.boxes() {
                    // козырьки и свесы крыш выше головы
                    let slack = if lo.z > BODY.y { 13. } else { 1. };
                    let foot = Rect::from_corners(lo.truncate(), hi.truncate());
                    assert!(walls.iter().any(|w| w.rect.inflate(slack).contains(foot.min) && w.rect.inflate(slack).contains(foot.max)), "{t:?}");
                }
            }
            let all = boxes(&things);
            for w in &walls {
                // между коврами на соседних стойках есть просвет: шарик в него пролетает, но сама стена не пустая
                let (size, mid) = (w.rect.size(), w.rect.center());
                let (along, out) = if size.x > size.y { (Vec2::X, Vec2::Y) } else { (Vec2::Y, Vec2::X) };
                let half = size.min_element() * 0.5;
                let hits = (-4..=4).filter(|&k| {
                    let from = mid + along * size.max_element() * k as f32 / 9. + out * (half + 9.);
                    strike(&all, from.extend(5.), -out.extend(0.), 30.).is_some_and(|h| h.0 < half + 9.)
                });
                assert!(hits.count() >= 6, "сквозь {w:?}");
            }
        }
    }

    /// Из любого угла бот добегает до середины раньше края зоны, а места старта свободны.
    #[test]
    fn bots_outrun_the_zone() {
        let (mut late, mut all) = (0, 0);
        for seed in 0..32 {
            let mut rng = rng(seed);
            let (walls, _) = quarter(&mut rng);
            let roads = Roads::new(&walls);
            for c in CORNERS {
                let camp = Rect::from_center_half_size(c * CAMP, CAMP_HALF);
                assert!(walls.iter().all(|w| w.rect.intersect(camp).is_empty()));
                let (mut p, mut dir, mut hurt) = (c * CAMP, -c * FRAC_1_SQRT_2, 0);
                for tick in 0..36 * 60 {
                    let now = tick as f32 / 60.;
                    if tick % 15 == 0 {
                        dir = plan(&walls, &roads, p, dir, None, now, &mut rng);
                    }
                    p = zelenka::walk(&walls, EDGE, p, dir * SPEED * 0.85 / 60.);
                    hurt += p.abs().cmpge(bounds(now)).any() as u32;
                }
                all += 1;
                late += (hurt > 60) as u32;
            }
        }
        assert!(late * 100 <= all, "зона догнала {late} из {all}");
    }
}
