//! «Стрелка». Команды сходятся из углов случайного квартала, зона сжимается к середине.
//! Квартал и ходьба — те же, что в «Зелёнке», но постройки стоят в объёме (`Thing`): пули, взгляд и камера
//! бьются о те же коробки, что нарисованы. Картинка — в `paintball_view.rs`.
use super::{
    Game,
    balkon::{BODY, Prop, pierce, touch},
    kit::*,
    moves::{Act, Beat, EYE, Ground, LOW_WALL, Moves, RAISE, SPEED, SPRINT},
    playing,
    weapons::{Arms, make},
    zelenka::{HALF_BODY, START, Wall, ray, steer, yard},
};
use crate::{audio::Sfx, clay::doll::Blow, common::*};
use bevy::prelude::*;
use std::{
    f32::consts::{FRAC_1_SQRT_2, FRAC_PI_4, PI},
    sync::Arc,
};

#[path = "paintball_view.rs"]
pub(crate) mod view;

const G: Game = Game::Paintball;
/// Сколько после попадания экран красный, а бот помнит, что досталось. Неуязвимости нет: каждая пуля снимает жизнь.
const SORE: f32 = 0.3;
/// Сколько лежит упавший на полигоне.
const REST: f32 = 2.;
/// Выше этой доли роста — голова.
const HEAD: f32 = 0.74;
/// За краем зоны минус жизнь раз в столько секунд.
const BURN: f32 = 0.9;
/// Докуда достаёт нож и насколько в сторону от взгляда.
const REACH: f32 = 24.;
const ARC: f32 = 0.3;
/// Дальше боты никого не замечают.
const SIGHT: f32 = 230.;
/// Насколько можно задрать или опустить голову.
pub(crate) const PITCH: f32 = 0.7;
/// Вниз, до своих ног. Не отвесно: иначе не понять, куда повёрнут.
pub(crate) const DOWN: f32 = 1.4;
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
    sore: f32,
    /// Сколько уже стоит за краем зоны.
    burn: f32,
    out: Option<f32>,
    /// Последняя пуля: куда и как сильно толкнула. От неё падает тело, на игру не влияет.
    blow: Blow,
    /// Взгляд: поворот (0 — вдоль x, против часовой) и наклон.
    look: Vec2,
    vel: Vec2,
    /// Бег, подкат, нырок, присед и наклон. Щелчок на бегу ждёт в `cue`, пока ствол опустится.
    m: Moves,
    cue: bool,
    arms: Arms,
    last_shot: Option<f32>,
    /// Сколько раз попал и сколько из них в голову: по счётчикам вспыхивает метка у прицела.
    hits: u32,
    heads: u32,
    // для ботов: куда идёт, в кого целится и насколько мажет, жмёт ли, когда думать снова
    dir: Vec2,
    target: Option<usize>,
    miss: Vec2,
    fire: bool,
    think_at: f32,
    /// Задумал трюк: подкат или нырок с разбега, `Act::Walk` — присесть. До какого часа и когда следующий.
    stunt: Option<Act>,
    till: f32,
    trick_at: f32,
}

impl Fighter {
    fn ahead(&self) -> Vec2 {
        Vec2::new(self.look.x.cos_x(), self.look.x.sin_x())
    }

    /// Вскинуть или опустить ствол: бегут только вперёд, а огонь и присед важнее бега.
    fn hurry(&mut self, it: Intent, dt: f32) {
        self.cue |= it.action && self.m.run > 0.;
        let calm = !(it.action_held || self.cue || it.duck) && self.m.act == Act::Walk;
        let on = self.out.is_none() && it.alt_held && it.mv.dot(self.ahead()) > 0.3 && calm;
        self.m.run = (self.m.run + if on { dt } else { -dt }).clamp(0., RAISE);
    }

    /// Во сколько раз хуже летит: на ходу, на лету; сидя — кучнее.
    fn shaky(&self) -> f32 {
        if self.m.act != Act::Walk || !self.m.ground { 1.7 } else { 1. + self.vel.length() / SPEED * 0.6 - self.m.low() * 0.35 }
    }

    /// Бот задумывает трюк: враг на виду — ещё и присесть, без врага — только на бегу. Досталось — сразу, иначе по очереди.
    fn dodge(&mut self, now: f32, foe: bool, pause: f32, rng: &mut GameRng) {
        if self.trick_at == 0. {
            // чтобы на старте не нырнули все разом
            self.trick_at = now + rng.range(0.5, 3.);
        }
        if self.stunt.is_some() || self.m.act != Act::Walk || now < self.trick_at && self.sore <= 0. {
            return;
        }
        let odd = rng.range(0., if foe { 1. } else { 0.6 });
        let (act, long) = if odd < 0.35 { (Act::Dive, 1.3) } else if odd < 0.6 { (Act::Slide, 1.3) } else { (Act::Walk, rng.range(0.7, 1.5)) };
        (self.stunt, self.till) = (Some(act), now + long);
        self.trick_at = self.till + rng.range(1., 3.) * pause;
    }

    /// Бот делает, что задумал: разбегается ли, приседает ли (с разбега — подкат), прыгает ли. `clear` — впереди есть место.
    fn trick(&mut self, now: f32, clear: bool) -> (bool, bool, bool) {
        self.stunt = self.stunt.filter(|_| now < self.till);
        match self.stunt {
            Some(Act::Walk) => (false, true, false),
            Some(act) if clear && self.m.run >= RAISE && self.m.rest <= 0. && self.m.fast() => {
                self.stunt = None;
                (true, act == Act::Slide, act == Act::Dive)
            }
            dash => (dash.is_some(), false, false),
        }
    }

    /// Такт: `shots` жизней сняли пули, `outside` — стоит за краем зоны. true — досталось.
    fn hurt(&mut self, shots: u8, outside: bool, dt: f32) -> bool {
        self.sore = (self.sore - dt).max(0.);
        self.burn = if outside { self.burn + dt } else { 0. };
        let burnt = self.burn >= BURN;
        if burnt {
            self.burn = 0.;
        }
        let lost = shots + burnt as u8;
        if lost > 0 {
            self.hp = self.hp.saturating_sub(lost);
            self.sore = SORE;
        }
        lost > 0
    }

    fn eye(&self, p: Vec2) -> Vec3 {
        self.m.eye(p, self.look.x)
    }

    /// Во что попадают: ноги (выглянул — тело сдвинуто) и рост.
    fn body(&self, p: Vec2) -> (Vec3, f32) {
        ((p + self.m.shift(self.look.x) * 4.5).extend(self.m.z), self.m.tall(BODY.y))
    }
}

#[derive(Resource, Clone)]
struct Arena {
    /// Мой основной ствол из отладки: сменили — перевооружаюсь.
    weapon: Weapon,
    walls: Arc<[Wall]>,
    things: Arc<[Thing]>,
    boxes: Arc<[[Vec3; 2]]>,
    roads: Roads,
    on: Ground,
    players: Vec<Fighter>,
    team: Vec<u8>,
    /// Кто где начинает.
    home: Vec<Vec2>,
    /// На полигоне стрелок — команда 0, мишени — 1.
    range: Range,
    end: End,
}

impl Arena {
    /// До куда ещё можно ходить: зона сжимается, на полигоне её нет.
    fn zone(&self, t: f32) -> Vec2 {
        if self.range == Range::Off { bounds(t) } else { EDGE * 2. }
    }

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
        let wall = strike(&self.boxes, from, dir, 1100.).map_or(1100., |h| h.0);
        let hit = foes.filter_map(|(i, p)| self.touch(from, dir, i, p).map(|t| (t, i))).min_by(|a, b| a.0.total_cmp(&b.0));
        hit.filter(|h| h.0 < wall).map_or((wall, None), |(t, i)| (t, Some(i)))
    }

    /// На высоте `z` у чушпана `i` уже голова.
    fn head(&self, i: usize, z: f32) -> bool {
        let (feet, tall) = self.players[i].body(Vec2::ZERO);
        z - feet.z > tall * HEAD
    }

    /// Путь луча до чушпана `i`, стоящего в `p`.
    /// ponytail: по сети назад отматывается только место (`Trail`), а высота и присед — нынешние; мешает — класть в `Trail` и их.
    fn touch(&self, from: Vec3, dir: Vec3, i: usize, p: Vec2) -> Option<f32> {
        let (feet, tall) = self.players[i].body(p);
        touch(from - Vec3::Z * feet.z, dir, feet.truncate(), tall)
    }
}

/// Откуда бот высматривает врага: над укрытием, даже если сейчас присел.
fn eye_at(p: Vec2) -> Vec3 {
    p.extend(EYE)
}

pub(crate) fn look_dir(look: Vec2) -> Vec3 {
    Vec3::new(look.x.cos_x() * look.y.cos_x(), look.x.sin_x() * look.y.cos_x(), look.y.sin_x())
}

pub(crate) fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(2. * PI) - PI
}

/// Взгляд и ход одним числом: по сети у прицела и хода общие байты (`Intent::aim`), а в игре от первого лица
/// нужно и то и другое. Поперёк — поворот, вдоль — наклон (177 ступеней до `PITCH`
/// и 25 грубых ниже, под ноги) и один из девяти ходов.
/// `way` — куда идти относительно взгляда: вправо и вперёд.
/// ponytail: стик толкает только в полную силу и по восьми сторонам; для плавного хода нужны свои байты в протоколе.
pub(crate) fn pack(look: Vec2, way: Vec2) -> Vec2 {
    let step = if way.length() < 0.2 { 0. } else { (way.to_angle() / FRAC_PI_4).round().rem_euclid(8.) + 1. };
    let tilt = if look.y < -PITCH { -88. - (look.y + PITCH) / (PITCH - DOWN) * 25. } else { look.y / PITCH * 88. };
    let (x, y) = ((wrap(look.x) / PI * 800.).round(), tilt.round().clamp(-113., 88.) * 9. + step - 4.);
    // ноль занят: он значит «прицела нет»
    Vec2::new(if x == 0. && y == 0. { 1. } else { x }, y) / 800.
}

pub(crate) fn unpack(aim: Vec2) -> Option<(Vec2, Vec2)> {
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
    let tilt = (y.div_euclid(9) as f32).min(88.);
    let tilt = if tilt < -88. { (tilt + 88.) / 25. * (DOWN - PITCH) - PITCH } else { tilt / 88. * PITCH };
    Some((Vec2::new(x / 800. * PI, tilt), way))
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
pub(super) enum Kind {
    Prop(Prop),
    Booth,
    Boiler,
    Hedge,
    Fence,
}

impl Kind {
    /// Чем стала постройка «Зелёнки» (номер вырезки `zelenka::CELLS`) и какой она высоты.
    pub(super) fn of(cell: usize) -> (Kind, f32) {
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
pub(super) struct Thing {
    pub(super) kind: Kind,
    pub(super) at: Vec2,
    pub(super) turned: bool,
    pub(super) fit: Vec3,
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
pub(super) fn build(w: &mut Wall) -> Vec<Thing> {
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
pub(crate) fn strike(boxes: &[[Vec3; 2]], from: Vec3, dir: Vec3, mut far: f32) -> Option<(f32, Vec3)> {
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

fn setup(mut commands: Commands, roster: Res<Roster>, clock: Res<RoundClock>, view: Option<Res<crate::space::Eyes>>, mut rng: ResMut<GameRng>) {
    let (walls, things) = quarter(&mut rng);
    // полигон — только когда часов нет: обычный бой с забытой в отладочном окне строкой им не станет
    let range = view.as_ref().map_or(Range::Off, |v| v.range);
    let range = if clock.limit.is_finite() { Range::Off } else { range };
    let shooter = roster.ids().find(|&i| !roster.players[i].is_bot).unwrap_or(0);
    let mut team = split_into(roster.len(), G.team_count(roster.len()).unwrap_or(2), &mut rng);
    if range != Range::Off {
        team = roster.ids().map(|i| (i != shooter) as u8).collect();
    }
    // у всех калаш и пистолет; другой основной — только у меня, из отладки и на полигоне (`people`), а они без сети
    let weapon = view.map_or(Weapon::Ak, |v| v.gun);
    let me = roster.index_of(0);
    let players = team
        .iter()
        .enumerate()
        .map(|(i, &t)| {
            let dir = -CORNERS[t as usize];
            let m = Moves { ground: true, ..default() };
            Fighter { hp: 3, m, dir: dir * FRAC_1_SQRT_2, look: Vec2::new((dir.y * EDGE.y).atan2_x(dir.x * EDGE.x), 0.), arms: Arms::new(if me == Some(i) { weapon } else { Weapon::Ak }), ..default() }
        })
        .collect();
    let on = Ground::new(walls.clone(), |w| Kind::of(w.cell).1, boxes(&things), EDGE);
    let home = roster.ids().map(|i| match range {
        Range::Off => camp(&team, i),
        _ if i == shooter => Vec2::ZERO,
        _ => target(&walls, &boxes(&things), Vec2::ZERO, &mut rng),
    });
    commands.insert_resource(Arena {
        home: home.collect(),
        range,
        weapon,
        roads: Roads::new(&walls),
        on,
        boxes: boxes(&things).into(),
        walls: walls.into(),
        things: things.into(),
        players,
        team,
        end: default(),
    });
}

/// Куда встать мишени: свободное место, которое видно с места стрелка, — не вплотную.
fn target(walls: &[Wall], boxes: &[[Vec3; 2]], from: Vec2, rng: &mut GameRng) -> Vec2 {
    let side = EDGE - 14.;
    let mut free = Vec2::ZERO;
    for _ in 0..80 {
        let p = Vec2::new(rng.range(-side.x, side.x), rng.range(-side.y, side.y));
        if p.distance(from) < 50. || walls.iter().any(|w| w.rect.inflate(HALF_BODY + 2.).contains(p)) {
            continue;
        }
        free = p;
        if spot(boxes, eye_at(from), (p.extend(0.), BODY.y)).is_some() {
            break;
        }
    }
    free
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
fn plan(walls: &[Wall], roads: &Roads, p: Vec2, dir: Vec2, enemy: Option<Vec2>, zone: Vec2, rng: &mut GameRng) -> Vec2 {
    if p.abs().cmpgt(zone - 20.).any() {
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

/// Куда из `eye` целиться в того, чьи ноги в `at` и кто ростом `tall`: по поясу, а если он за низким укрытием — в голову.
/// `None` — не видно.
fn spot(boxes: &[[Vec3; 2]], eye: Vec3, (at, tall): (Vec3, f32)) -> Option<f32> {
    let q = at.truncate();
    if eye.truncate().distance(q) > SIGHT {
        return None;
    }
    [0.5, 0.86].into_iter().map(|k| at.z + tall * k).find(|&z| {
        let to = q.extend(z) - eye;
        let far = to.length();
        far < 1. || strike(boxes, eye, to / far, far).is_none()
    })
}

/// Взгляд и ход людей из `Intent::aim`. Ход — уже во дворе, поэтому подлянки портят его, как в любой игре.
fn people(roster: Res<Roster>, view: Option<Res<crate::space::Eyes>>, mut arena: ResMut<Arena>, mut intents: ResMut<Intents>) {
    if let Some(v) = view {
        if arena.weapon != v.gun {
            arena.weapon = v.gun;
            if let Some(me) = roster.index_of(0) {
                arena.players[me].arms = Arms::new(v.gun);
            }
        }
        if arena.range != Range::Off && v.range != Range::Off {
            arena.range = v.range;
        }
    }
    for i in roster.ids().filter(|&i| !roster.players[i].is_bot) {
        let it = intents.get(i);
        let f = &mut arena.players[i];
        let mut way = Vec2::ZERO;
        if let Some(it) = unpack(it.aim) {
            (f.look, way) = it;
        }
        let ahead = f.ahead();
        intents.set(i, Intent { mv: ahead * way.y - ahead.perp() * way.x, alt: false, ..it });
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
    let zone = arena.zone(now + 3.);
    let Arena { walls, boxes, roads, players, team, range, .. } = &mut *arena;
    let mut body = vec![(Vec3::ZERO, 0.); players.len()];
    for &(i, p) in &at {
        body[i] = players[i].body(p);
    }
    for &(i, p) in at.iter().filter(|x| roster.players[x.0].is_bot) {
        let f = &mut players[i];
        let sk = skill.get(i);
        if now >= f.think_at {
            // за спиной замечает только тех, кто рядом, или когда уже попали; с кем дрался — помнит
            let ahead = f.ahead();
            let notice = |q: Vec2| f.sore > 0. || q.distance(p) < 45. || ahead.dot(q - p) > 0.;
            let foe = at
                .iter()
                .filter(|x| team[x.0] != team[i] && (f.target == Some(x.0) || notice(x.1)) && spot(boxes, eye_at(p), body[x.0]).is_some())
                .min_by(|a, b| a.1.distance_squared(p).total_cmp(&b.1.distance_squared(p)));
            f.dir = plan(walls, roads, p, f.dir, foe.map(|x| x.1), zone, &mut rng);
            f.dodge(now, foe.is_some(), 1.6 - 0.6 * sk, &mut rng);
            // только что заметил — сперва наводится
            f.fire = foe.is_some() && f.target == foe.map(|x| x.0) && rng.chance(0.15 + 0.5 * sk);
            f.target = foe.map(|x| x.0);
            f.miss = Vec2::new(rng.range(-1., 1.), rng.range(-1., 1.)) * (0.04 + 0.13 * (1. - sk));
            f.think_at = now + 0.35 - sk * 0.15;
        }
        let foe = f.target.and_then(|j| at.iter().find(|x| x.0 == j)).and_then(|&(j, q)| Some((q, spot(boxes, eye_at(p), body[j])?)));
        // нырком перелетает низкое, подкатом — нет
        let knee = if f.stunt == Some(Act::Dive) { LOW_WALL + 1. } else { 5. };
        let clear = f.m.run >= RAISE && strike(boxes, p.extend(knee), f.dir.extend(0.), 60.).is_none();
        let (dash, duck, jump) = f.trick(now, clear);
        // присел за укрытием — врага не видно, не стреляет
        let hidden = f.m.sink > 0. && f.target.is_some_and(|j| spot(boxes, f.eye(p), body[j]).is_none());
        // перед трюком разбегается: смотрит, куда бежит
        let want = match foe.filter(|_| !dash) {
            Some((q, z)) => {
                let to = q.extend(z) - f.eye(p);
                Vec2::new(to.y.atan2_x(to.x), to.z.atan2_x(to.truncate().length())) + f.miss
            }
            None => Vec2::new(f.dir.y.atan2_x(f.dir.x), 0.),
        };
        let rate = (3. + 4. * sk) * dt;
        let turn = wrap(want.x - f.look.x);
        f.look.x = wrap(f.look.x + turn.clamp(-rate, rate));
        f.look.y = (f.look.y + (want.y - f.look.y).clamp(-rate, rate)).clamp(-PITCH, PITCH);
        let action_held = f.fire && foe.is_some() && !dash && !hidden && turn.abs() < 0.08;
        let (a, far) = (&f.arms, foe.map(|x| x.0.distance(p)));
        // магазин пуст, а враг рядом — за пистолет; никого — обратно
        let swap = a.swap <= 0. && if a.side() { far.is_none() && a.load.is_none() } else { a.left() == 0 && far.is_some_and(|d| d < 120.) };
        let reload = far.is_none() && a.left() * 2 < make(a.gun()).mag;
        // вплотную и без патронов — за нож, разошлись — обратно
        let blade = a.gun() == Weapon::Knife;
        let knife = a.swap <= 0. && !blade && a.left() == 0 && far.is_some_and(|d| d < REACH * 1.5);
        let back = a.swap <= 0. && blade && far.is_none_or(|d| d > REACH * 2.);
        let swap = swap && !blade && !knife;
        let ads = far.is_some_and(|d| d > 110.) && sk > 0.4 && !dash;
        // никого не видно — бегом
        let it = Intent { mv: f.dir * (0.7 + 0.3 * sk), action_held, alt_held: foe.is_none() || dash, duck, jump, reload, main: swap || back, side: swap, knife, ads: ads && !blade, ..default() };
        intents.set(i, match range {
            Range::Still if team[i] == 1 => default(),
            Range::Moving if team[i] == 1 => Intent { action_held: false, main: false, side: false, knife: false, ads: false, ..it },
            _ => it,
        });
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
    (intents, effects): (Res<Intents>, Res<Effects>),
    mut rng: ResMut<GameRng>,
    mut arena: ResMut<Arena>,
    mut q: Query<(&mut Body, &mut Transform, &mut Critter)>,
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
    walk(&mut list, &effects, &intents, dt, SPEED, -EDGE, EDGE, |i, _| {
        let m = &arena.players[i].m;
        (1. + (SPRINT - 1.) * m.run / RAISE) * m.pace()
    });
    let Arena { on, players, .. } = &mut *arena;
    for ((b, t, _), from) in list.iter_mut().zip(before) {
        if b.out {
            continue;
        }
        let (f, it) = (&mut players[b.i], intents.get(b.i));
        let (p, beat) = f.m.step(on, from, pos(t) - from, f.ahead(), &it, SPEED, dt);
        t.translation = p.extend(f.m.z);
        f.vel = (p - from) / dt.max(0.001);
        // присед и наклон едут в растяжке: предсказание возвращает экрану только `Transform`, а спрайта у чушпана тут нет
        t.scale = Vec3::new(1., 1. + f.m.lean * 0.01, 1. + f.m.sink * 0.01);
        if roster.me() == Some(b.i) && let Some(beat) = beat {
            sfx.write(match beat {
                Beat::Slide | Beat::Dive => Sfx::Whoosh,
                Beat::Jump => Sfx::Jump,
                Beat::Land => Sfx::Thud,
            });
        }
    }
    // Выстрелы одного такта одновременны. Точка под перекрестьем учитывает укрытия и задержку стрелка.
    // Кого задело: чья пуля, сколько жизней сняла, в голову ли.
    let mut hits: Vec<Vec<(usize, u8, bool)>> = vec![vec![]; roster.len()];
    for k in 0..list.len() {
        let (b, t, _) = &list[k];
        let (i, p, lag) = (b.i, pos(t), b.lag);
        if b.out {
            continue;
        }
        let mut it = intents.get(i);
        let f = &mut arena.players[i];
        // в нырке и на пузе не до прицела
        it.ads &= matches!(f.m.act, Act::Walk | Act::Slide);
        let free = f.m.run <= 0.;
        let cue = f.cue && free;
        f.cue &= !free;
        if !f.arms.tick(&it, cue, free, dt, roster.players[i].is_bot) {
            continue;
        }
        f.last_shot = Some(clock.elapsed);
        let (gun, off) = (f.arms.gun(), f.arms.spread(f.shaky()));
        let (eye, dir) = (f.eye(p), look_dir(f.look + off));
        let (hurt, look) = (f.arms.hurt(), f.look);
        let foes: Vec<_> = (0..list.len()).filter(|&j| !list[j].0.out && arena.team[list[j].0.i] != arena.team[i]).map(|j| (list[j].0.i, seen(&list, j, lag))).collect();
        // ножом прощаем промах вбок
        let knife = gun == Weapon::Knife;
        let fan = if knife { [0., ARC, -ARC].as_slice() } else { &[0.] };
        let (dir, far, victim) = fan
            .iter()
            .map(|&a| {
                let dir = look_dir(look + off + Vec2::new(a, 0.));
                let (far, victim) = arena.gaze(eye, dir, foes.clone().into_iter());
                (dir, far, victim.filter(|_| !knife || far < REACH))
            })
            .reduce(|a, b| if a.2.is_some() { a } else { b })
            .map_or((dir, 0., None), |h| h);
        if let Some(j) = victim {
            let head = arena.head(j, eye.z + dir.z * far);
            hits[j].push((i, hurt + head as u8, head));
            arena.players[j].blow = Blow { push: dir * shove(gun), head };
        }
        if knife {
            if roster.me() == Some(i) {
                sfx.write(Sfx::Slash);
            }
            continue;
        }
        super::balkon::view::bullet(&mut commands, &art, DespawnOnExit(G), i, eye + dir * far);
        sfx.write(if roster.me() == Some(i) { Sfx::Shot(gun) } else { Sfx::FarShot(gun) });
    }
    let safe = arena.zone(clock.elapsed);
    let shooter = list.iter().find(|(b, _, _)| arena.team[b.i] == 0).map_or(Vec2::ZERO, |(_, t, _)| pos(t));
    for (b, t, c) in &mut list {
        if b.out {
            // на полигоне упавший встаёт в новом месте, у стрелка на виду
            if arena.range != Range::Off && arena.players[b.i].out.is_some_and(|at| clock.elapsed > at + REST) {
                let p = target(&arena.walls, &arena.boxes, shooter, &mut rng);
                let f = &mut arena.players[b.i];
                *f = Fighter { hp: 3, m: Moves { ground: true, ..default() }, look: f.look, dir: f.dir, arms: Arms::new(f.arms.main), hits: f.hits, heads: f.heads, ..default() };
                t.translation = p.extend(0.);
                (b.out, c.anim) = (false, Anim::Idle);
            }
            continue;
        }
        let f = &mut arena.players[b.i];
        if !f.hurt(hits[b.i].iter().map(|h| h.1).sum(), pos(t).abs().cmpge(safe).any(), dt) {
            continue;
        }
        if f.hp == 0 {
            b.out = true;
            f.out = Some(clock.elapsed);
            // добила зона — никто не толкал
            f.blow = if hits[b.i].is_empty() { default() } else { f.blow };
            f.vel = Vec2::ZERO;
            f.m = default();
            (t.translation.z, t.scale) = (0., Vec3::ONE);
            c.anim = Anim::Fail;
        }
        sfx.write(Sfx::Thud);
        for &(owner, _, head) in &hits[b.i] {
            arena.players[owner].hits += 1;
            arena.players[owner].heads += head as u32;
        }
    }
    let alive = list.iter().filter(|(b, _, _)| !b.out).count();
    if arena.range == Range::Off && (sole_team(&arena.team, &arena.players).is_some() || alive == 0 || clock.time_up()) {
        for (b, _, c) in &mut list {
            if !b.out {
                c.anim = Anim::Win;
            }
        }
        arena.end.mark(&clock);
    }
}

/// Как сильно пуля толкает убитого, единиц в секунду.
pub(crate) fn shove(gun: Weapon) -> f32 {
    match gun {
        Weapon::Rifle => 140.,
        Weapon::Ak => 95.,
        Weapon::Pistol => 80.,
        Weapon::Knife => 55.,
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
    view::sim_types(r);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rng(seed: u64) -> GameRng {
        GameRng(rand::SeedableRng::seed_from_u64(seed))
    }

    #[test]
    fn bullet_hits_nearest_target_before_cover() {
        let a = Arena {
            weapon: Weapon::Ak, walls: default(), things: default(), roads: Roads::new(&[]), players: vec![Fighter::default(); 4], team: vec![], home: vec![], range: Range::Off, end: default(),
            boxes: Arc::from([[Vec3::new(60., -5., 0.), Vec3::new(70., 5., 22.)]]),
            on: Ground::new(vec![], |_| 0., vec![], EDGE),
        };
        let shoot = |foes: &[(usize, f32)]| a.gaze(eye_at(Vec2::ZERO), Vec3::X, foes.iter().map(|&(i, x)| (i, Vec2::X * x)));
        assert_eq!(shoot(&[(1, 90.)]), (60., None));
        assert_eq!(shoot(&[(1, 90.), (2, 40.), (3, 20.)]), (20., Some(3)));
    }

    /// В голову — на жизнь больше: снайперка валит с одного, а в туловище с двух; присевшему голова ниже.
    #[test]
    fn headshots_and_calibre() {
        let mut a = Arena {
            weapon: Weapon::Rifle, walls: default(), things: default(), roads: Roads::new(&[]), players: vec![Fighter { hp: 3, ..default() }; 2], team: vec![], home: vec![], range: Range::Off, end: default(),
            boxes: default(), on: Ground::new(vec![], |_| 0., vec![], EDGE),
        };
        assert!(a.head(1, BODY.y * 0.9) && !a.head(1, BODY.y * 0.6));
        a.players[1].m.sink = 1.;
        assert!(a.head(1, a.players[1].body(Vec2::ZERO).1 * 0.9) && a.players[1].body(Vec2::ZERO).1 < BODY.y);
        let shots = |gun: Weapon, head: bool| {
            let mut f = Fighter { hp: 3, ..default() };
            (1..).find(|_| f.hurt(make(gun).hurt + head as u8, false, 0.1) && f.hp == 0).unwrap()
        };
        assert_eq!([Weapon::Rifle, Weapon::Ak, Weapon::Pistol].map(|g| (shots(g, false), shots(g, true))), [(2, 1), (3, 2), (3, 2)]);
    }

    /// Очередь калаша в упор: каждая пуля снимает жизнь, и две в один такт — тоже две.
    #[test]
    fn every_bullet_of_a_burst_counts() {
        let dt = 1. / 60.;
        let mut f = Fighter { hp: 3, ..default() };
        for left in [2, 1, 0] {
            assert!(f.hurt(1, false, dt));
            assert_eq!(f.hp, left);
            for _ in 0..(make(Weapon::Ak).every / dt) as usize {
                assert!(!f.hurt(0, false, dt));
            }
        }
        let mut f = Fighter { hp: 3, ..default() };
        assert!(f.hurt(2, false, dt) && f.hp == 1);
        // за краем зоны жизнь уходит раз в `BURN`
        let burnt = (0..120).filter(|_| Fighter::hurt(&mut f, 0, true, dt)).count();
        assert_eq!(burnt, (120. * dt / BURN) as usize);
    }

    /// Полигон: мишень встаёт на свободное место и на виду, зоны нет.
    #[test]
    fn range_puts_targets_in_sight() {
        for seed in 0..20 {
            let mut r = rng(seed);
            let (walls, things) = quarter(&mut r);
            let all = boxes(&things);
            for _ in 0..20 {
                let p = target(&walls, &all, Vec2::ZERO, &mut r);
                assert!(p.length() >= 50. && walls.iter().all(|w| !w.rect.inflate(HALF_BODY).contains(p)), "{p}");
                assert!(spot(&all, eye_at(Vec2::ZERO), (p.extend(0.), BODY.y)).is_some(), "{p}");
            }
        }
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
        assert_eq!(f.m.run, RAISE);
        // вбок, назад и без Shift — шагом, с огнём — тоже
        for it in [Intent { mv: Vec2::Y, ..ahead }, Intent { mv: -Vec2::X, ..ahead }, Intent { alt_held: false, ..ahead }, Intent { action_held: true, ..ahead }] {
            let mut f = f.clone();
            run(&mut f, it, 9);
            assert_eq!(f.m.run, 0.);
        }
        // щелчок на бегу не теряется: Shift ещё держат, а ствол уже опускается
        f.hurry(Intent { action: true, ..ahead }, 0.05);
        run(&mut f, ahead, 9);
        assert!(f.m.run == 0. && f.cue);
    }

    /// Взгляд и ход доезжают вместе, ноль не выходит никогда: он значит «прицела нет».
    #[test]
    fn look_and_way_share_the_aim() {
        assert!(unpack(Vec2::ZERO).is_none());
        for a in -20..=20 {
            for b in -7..=7 {
                for way in [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::NEG_Y, Vec2::new(-FRAC_1_SQRT_2, FRAC_1_SQRT_2)] {
                    let look = Vec2::new(a as f32 / 20. * PI, b as f32 / 7. * if b < 0 { DOWN } else { PITCH });
                    let aim = pack(look, way);
                    assert!(aim != Vec2::ZERO && aim.abs().max_element() <= 1.28);
                    // сеть возит восьмисотые
                    let (l, w) = unpack((aim * 800.).round() / 800.).unwrap();
                    assert!(wrap(l.x - look.x).abs() < 0.005 && (l.y - look.y).abs() < if look.y < -PITCH { 0.016 } else { 0.005 } && w.distance(way) < 0.001, "{look} {way} → {l} {w}");
                }
            }
        }
    }

    /// Постройки не вылезают за то, во что упираются лапы: пуля не бьётся о пустоту, а бегущий не проходит сквозь стену.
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
                // между коврами на соседних стойках есть просвет: пуля в него пролетает, но сама стена не пустая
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
                        dir = plan(&walls, &roads, p, dir, None, bounds(now + 3.), &mut rng);
                    }
                    p = crate::minigames::zelenka::walk(&walls, EDGE, p, dir * SPEED * 0.85 / 60.);
                    hurt += p.abs().cmpge(bounds(now)).any() as u32;
                }
                all += 1;
                late += (hurt > 60) as u32;
            }
        }
        assert!(late * 100 <= all, "зона догнала {late} из {all}");
    }
}
