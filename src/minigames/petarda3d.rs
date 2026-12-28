//! «Петарда»: горячая картошка с ногами. Живая бомба бежит к ближайшему, прыгает на лицо; зажал — отдираешь,
//! отпустил после отрыва — бросил в соседа. Фитиль горит, только пока она на ком-то: догорел — тот и выбыл.
//! Картинка — в `petarda3d_view.rs`. Прежняя плоская «Петарда» (`petarda.rs`) — по `CHUSHPANY_PETARDA2D=1`.
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::balkon::Prop;
use super::kit::*;
use super::moves::{SPEED, SPRINT};
use super::paintball::unpack;
use super::{playing, Game};
use crate::audio::Sfx;
use crate::clay::doll::Blow;
use crate::common::*;

#[path = "petarda3d_view.rs"]
mod view;

const G: Game = Game::Petarda;

/// Играем в объёме; плоская — только по переменной окружения.
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CHUSHPANY_PETARDA2D").is_none())
}

/// Половина двора.
const YARD: Vec2 = Vec2::new(170., 115.);

pub(crate) fn marker(from: Vec3, dir: Vec3) -> f32 {
    super::balkon::strike(from, dir, 300., &COVERS).0
}

/// Укрытия из «Балкона»: что и где середина низа.
#[rustfmt::skip]
const COVERS: [(Prop, Vec2); 12] = [
    (Prop::Garage, Vec2::new(-105., 58.)), (Prop::Kiosk, Vec2::new(108., -58.)),
    (Prop::Blocks, Vec2::new(0., 34.)), (Prop::Blocks, Vec2::new(0., -34.)),
    (Prop::Cabinet, Vec2::new(-52., 2.)), (Prop::Cabinet, Vec2::new(52., -2.)),
    (Prop::Cabinet, Vec2::new(0., 82.)), (Prop::Cabinet, Vec2::new(0., -82.)),
    (Prop::Bins, Vec2::new(100., 56.)), (Prop::Crates, Vec2::new(-100., -56.)),
    (Prop::Cabinet, Vec2::new(-132., 0.)), (Prop::Cabinet, Vec2::new(132., 0.)),
];
/// Куда падает новая бомба: в первое место, где до ближайшего не меньше `ROOM`.
const DROPS: [Vec2; 7] = [Vec2::new(0., 8.), Vec2::new(-80., -20.), Vec2::new(80., 20.), Vec2::new(-50., 85.), Vec2::new(50., -85.), Vec2::new(150., 95.), Vec2::new(-150., -95.)];
const ROOM: f32 = 60.;
// Числа игры — крутить здесь.
/// Запас бега, секунды.
const STAMINA: f32 = 2.5;
/// Сколько запаса возвращается за секунду шага.
const REST: f32 = 0.35;
/// Во сколько раз бомба быстрее шага: шаг < бомба < бег.
const BOMB: f32 = 1.2;
/// Пауза после взрыва.
const BETWEEN: f32 = 1.5;
/// Сколько секунд держать ЛКМ, чтобы отодрать.
const RIP: f32 = 1.2;
/// Длина полного цикла бега. Опорная нога проходит часть этого пути по земле.
const STRIDE: f32 = 24.;
const CROUCH: f32 = 0.35;
const LEAP_T: f32 = 0.3;
const LEAP_FROM: f32 = 28.;
/// Дальше не допрыгнет: от неё можно убежать, если есть силы, а шагом — нет. Держится за `SPEED`.
const LEAP_FAR: f32 = 71.;
const DAZE: f32 = 1.;
/// Бросившего не замечает столько секунд после того, как встала.
const IGNORE: f32 = 1.5;
const RECOVER: f32 = 0.42;
const THROW: f32 = 120.;
const THROW_UP: f32 = 38.;
const GRAVITY: f32 = 150.;
/// Летящая и прыгнувшая цепляется к тому, кто не дальше.
const GRAB: f32 = 8.;
/// Меняет жертву, только если новая во столько раз ближе, и не чаще; столько стоит и крутит башкой.
const CLOSER: f32 = 0.75;
const FICKLE: f32 = 0.5;
const ALERT: f32 = 0.3;
const PITCH: f32 = 0.7;
const BODY_R: f32 = 5.;

/// Вращение без сброса угла на границе круга. Медленные акценты смещаются
/// относительно оборотов. Время выпуска должно совпадать на всех машинах.
fn spin_angle(t: f32) -> f32 {
    let a = t * TAU * 1.27 * (1. - 0.78 * (-t * 5.).exp_x());
    a + 0.28 * (0.37 * a).sin_x() + 0.14 * (0.81 * a).sin_x() + 0.09 * a.sin_x()
}

const SWING: f32 = 0.18;
const RELEASE_ANGLE: f32 = 0.76;
const TUMBLE: f32 = 13.;

#[derive(Clone, Copy, Default)]
struct ThrowArc {
    spun: f32,
    travel: f32,
    duration: f32,
}

impl ThrowArc {
    fn new(spun: f32) -> Self {
        // Если на взмах уже не остаётся места, проходим ещё круг.
        const MIN_ARC: f32 = 1.3;
        let extra = (RELEASE_ANGLE - spin_angle(spun) - MIN_ARC).rem_euclid(TAU);
        Self { spun, travel: MIN_ARC + extra, duration: SWING + extra * 0.045 }
    }

    /// Начинаем с текущей скорости, заканчиваем со скоростью кувырка в полёте.
    fn angle(self, elapsed: f32) -> f32 {
        let u = (elapsed / self.duration).clamp(0., 1.);
        let start = spin_angle(self.spun);
        let coast = spin_angle(self.spun + elapsed) - start;
        start + coast * (1. - u).powi(2) + self.travel * u * u * (3. - 2. * u)
            - TUMBLE * self.duration * u * u * (1. - u)
    }

    /// Плечо идёт вперёд только на последнем участке дуги.
    fn stroke(self, elapsed: f32) -> f32 {
        (1. - (self.duration - elapsed) / SWING).clamp(0., 1.)
    }
}

/// Сколько горит фитиль: толпой быстрее, иначе раунд затянется, в дуэли дольше.
fn fuse_for(alive: usize) -> f32 {
    match alive {
        0..=2 => 9.,
        3..=4 => 7.5,
        5..=6 => 6.,
        _ => 5.,
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum S {
    Hunt,
    Crouch,
    Leap,
    Face,
    Hand,
    Throw,
    Fly,
    Daze,
    #[default]
    Gone,
}

#[derive(Clone, Default)]
struct Fighter {
    /// Взгляд: поворот (0 — вдоль x, против часовой) и наклон.
    look: Vec2,
    vel: Vec2,
    stam: f32,
    tired: bool,
    run: bool,
    out: Option<f32>,
    /// Куда отбросило взрывом.
    blow: Blow,
    /// Инерция руки не обрывается при попадании в упор.
    follow: Option<f32>,
    // для ботов: куда идёт, насколько мажет, когда думать снова
    dir: Vec2,
    miss: f32,
    think_at: f32,
}

#[derive(Resource, Clone, Default)]
struct Arena {
    players: Vec<Fighter>,
    end: End,
    /// До новой бомбы.
    next: f32,
    s: S,
    /// Сколько уже в этом состоянии.
    t: f32,
    at: Vec3,
    fly: Vec3,
    arc: ThrowArc,
    yaw: f32,
    from: Vec2,
    aim: Vec2,
    /// Сколько ещё гореть и сколько было всего.
    fuse: f32,
    len: f32,
    /// На ком сидит или у кого в лапах.
    who: Option<usize>,
    /// За кем бежит, давно ли его выбрала, сколько ещё озирается.
    prey: Option<usize>,
    since: f32,
    alert: f32,
    /// Кто бросил и сколько его ещё не видит.
    giver: Option<(usize, f32)>,
    daze: f32,
    /// Насколько отодрана, 0..1, и сколько лап уже отпустило.
    rip: f32,
    popped: u32,
    /// Отдирают прямо сейчас: лапы и бомба дрожат.
    pull: bool,
    /// Круги шага бомбы.
    step: f32,
    goal: Vec2,
    think: f32,
}

/// Живой: номер и где стоит.
type Alive = (usize, Vec2);

impl Arena {
    fn new(n: usize) -> Self {
        let players = (0..n)
            .map(|i| {
                // лицом к середине
                let d = -camp(i, n);
                Fighter { look: Vec2::new(d.y.atan2_x(d.x), -0.05), dir: d.normalize(), stam: STAMINA, ..default() }
            })
            .collect();
        Arena { players, next: 0.4, t: 9., ..default() }
    }
    fn to(&mut self, s: S) {
        (self.s, self.t) = (s, 0.);
    }
    /// Сидит на лице или в лапах.
    fn held(&self) -> bool {
        matches!(self.s, S::Face | S::Hand | S::Throw)
    }
    /// Насколько догорел фитиль, 0..1.
    fn heat(&self) -> f32 {
        (1. - self.fuse / self.len.max(0.01)).clamp(0., 1.)
    }
    fn drop_new(&mut self, alive: &[Alive]) {
        let near = |p: Vec2| alive.iter().map(|a| a.1.distance(p)).fold(1e6, f32::min);
        let p = DROPS.into_iter().find(|&p| near(p) >= ROOM).unwrap_or_else(|| DROPS.into_iter().max_by(|a, b| near(*a).total_cmp(&near(*b))).unwrap_or_default());
        let len = fuse_for(alive.len());
        *self = Arena { players: std::mem::take(&mut self.players), end: self.end, at: p.extend(70.), yaw: -FRAC_PI_2, fuse: len, len, daze: 0.6, ..default() };
        self.to(S::Fly);
    }
    /// Ближайший, кроме бросившего; прежнего меняет неохотно.
    fn choose(&mut self, alive: &[Alive]) {
        let p = self.at.truncate();
        let ok = |i: usize| self.giver.is_none_or(|g| g.0 != i);
        let best = alive.iter().filter(|a| ok(a.0)).map(|a| (a.1.distance(p), a.0)).min_by(|a, b| a.0.total_cmp(&b.0));
        let old = self.prey.filter(|&i| ok(i)).and_then(|i| alive.iter().find(|a| a.0 == i)).map(|a| (a.1.distance(p), a.0));
        let new = match (old, best) {
            (Some(o), Some(b)) if b.0 >= o.0 * CLOSER || self.since < FICKLE => o.1,
            (_, Some(b)) => b.1,
            _ => {
                self.prey = None;
                return;
            }
        };
        if self.prey != Some(new) {
            self.alert = if self.prey.is_some() { ALERT } else { 0. };
            (self.prey, self.since, self.think) = (Some(new), 0., 0.);
        }
    }
    fn grab(&mut self, i: usize) {
        (self.who, self.prey, self.giver, self.rip, self.popped) = (Some(i), None, None, 0., 0);
        self.to(S::Face);
    }
    /// Кого достала бомба в полёте или прыжке.
    fn caught(&self, alive: &[Alive]) -> Option<usize> {
        let p = self.at.truncate();
        alive.iter().filter(|a| self.giver.is_none_or(|g| g.0 != a.0)).map(|a| (a.1.distance(p), a.0)).filter(|a| a.0 < GRAB).min_by(|a, b| a.0.total_cmp(&b.0)).map(|a| a.1)
    }
    /// Легла. Попала в низкое укрытие — соскочила рядом, иначе застрянет в нём.
    fn land(&mut self) {
        let p = self.at.truncate();
        let mut near = (0..30 * 16).map(|k| p + dir(k as f32 * TAU / 16.) * (k / 16) as f32);
        self.at = near.find(|q| q.abs().cmple(YARD - 4.).all() && !solid(*q, 3.6, 0.)).unwrap_or(p).extend(0.);
        self.to(S::Daze);
    }
    /// Выпала из лап под ноги.
    fn fumble(&mut self) {
        (self.who, self.giver, self.daze) = (None, None, DAZE);
        self.to(S::Daze);
    }

    /// Такт бомбы. `held` — держит ли кнопку тот, на ком она. Возвращает, кого взорвала.
    fn tick(&mut self, alive: &[Alive], held: bool, dt: f32) -> Option<usize> {
        for f in &mut self.players {
            f.follow = f.follow.map(|t| t + dt).filter(|&t| t < RECOVER);
        }
        self.t += dt;
        self.pull = false;
        if self.s == S::Gone {
            self.next -= dt;
            if self.next <= 0. {
                self.drop_new(alive);
            }
            return None;
        }
        // на бегу не горит: каждый взрыв кого-то да выбивает
        if matches!(self.s, S::Face | S::Hand) {
            self.fuse -= dt;
        }
        self.since += dt;
        let p = self.at.truncate();
        let turn = |a: &mut Self, d: Vec2| {
            let diff = wrap(d.y.atan2_x(d.x) - a.yaw);
            a.yaw += diff * (dt * 12.).min(1.);
        };
        let place = |i: Option<usize>| i.and_then(|i| alive.iter().find(|a| a.0 == i)).map(|a| a.1);
        match self.s {
            S::Hunt => {
                self.giver = self.giver.map(|(g, t)| (g, t - dt)).filter(|g| g.1 > 0.);
                self.choose(alive);
                self.alert -= dt;
                if let (Some(q), true) = (place(self.prey), self.alert <= 0.) {
                    self.think -= dt;
                    if self.think <= 0. {
                        self.think = 0.15;
                        self.goal = route(p, q);
                    }
                    let way = (self.goal - p).normalize_or_zero();
                    // злее с каждым выбывшим, с фитилём и чем дольше гонится
                    let gone = (self.players.len() - alive.len()) as f32;
                    let speed = SPEED * BOMB * (1. + 0.3 * self.heat() + (self.t * 0.05).min(0.4) + (gone * 0.06).min(0.3));
                    self.at = slide(p, way * speed * dt, 3.5).extend(0.);
                    self.step += self.at.truncate().distance(p) / STRIDE;
                    turn(self, way);
                    if p.distance(q) < LEAP_FROM && clear(p, q, 12.) {
                        self.to(S::Crouch);
                    }
                }
            }
            S::Crouch => match place(self.prey) {
                Some(q) => {
                    turn(self, q - p);
                    if self.t >= CROUCH {
                        // метит туда, где ты будешь, если не свернёшь: свернул или рванул бегом — мимо
                        let v = self.prey.map_or(Vec2::ZERO, |i| self.players[i].vel);
                        (self.from, self.aim) = (p, p + (q + v * LEAP_T - p + (q - p).normalize_or_zero() * 3.).clamp_length_max(LEAP_FAR));
                        self.to(S::Leap);
                    }
                }
                None => self.to(S::Hunt),
            },
            S::Leap => {
                let k = (self.t / LEAP_T).min(1.);
                let next = self.from.lerp(self.aim, k);
                if !solid(next, 2., 12.) {
                    self.at = next.extend(0.);
                }
                self.at.z = (k * PI * 0.7).sin_x() * 18.;
                if let Some(i) = self.caught(alive).filter(|_| k > 0.45) {
                    self.grab(i);
                } else if k >= 1. {
                    self.daze = DAZE * 0.5;
                    self.land();
                }
            }
            S::Face => {
                self.at = place(self.who).unwrap_or(p).extend(0.);
                self.pull = held;
                self.rip = (self.rip + if held { dt / RIP } else { -dt * 2.5 / RIP }).clamp(0., 1.);
                // лапы отпускают по одной
                self.popped = (self.rip * 4.) as u32;
                if self.rip >= 1. {
                    self.pull = false;
                    self.to(S::Hand);
                }
            }
            S::Hand => {
                let me = place(self.who).unwrap_or(p);
                self.at = me.extend(0.);
                if let Some(i) = self.who.filter(|_| !held) {
                    let look = self.players[i].look;
                    self.arc = ThrowArc::new(self.t);
                    self.yaw = look.x;
                    self.fly = (dir(look.x) * THROW).extend(THROW_UP + look.y.sin_x() * THROW);
                    self.to(S::Throw);
                }
            }
            S::Throw => {
                let me = place(self.who).unwrap_or(p);
                self.at = me.extend(0.);
                if let Some(i) = self.who.filter(|_| self.t >= self.arc.duration) {
                    let from = me + dir(self.yaw) * 9.;
                    self.at = if solid(from, 3., 17.) { me } else { from }.extend(17.);
                    self.players[i].follow = Some(0.);
                    (self.giver, self.who, self.daze) = (Some((i, IGNORE)), None, DAZE);
                    self.to(S::Fly);
                }
            }
            S::Fly => {
                self.fly.z -= GRAVITY * dt;
                for i in 0..2 {
                    let mut next = self.at.truncate();
                    next[i] += self.fly[i] * dt;
                    if next[i].abs() > YARD[i] - 4. || solid(next, 3., self.at.z) {
                        self.fly[i] *= -0.4;
                    } else {
                        self.at = next.extend(self.at.z);
                    }
                }
                self.at.z += self.fly.z * dt;
                // попал в чушпана — сразу на лицо; упавшая с неба — нет
                let thrown = self.giver.is_some();
                if let Some(i) = self.caught(alive).filter(|_| thrown && (2.0..24.).contains(&self.at.z)) {
                    self.grab(i);
                    return self.burnt();
                }
                let here = self.at.truncate();
                let floor = COVERS
                    .iter()
                    .flat_map(|&(c, at)| c.boxes().iter().map(move |b| (b, here - at)))
                    .filter(|(b, q)| q.x > b[0] - 2. && q.x < b[1] + 2. && q.y > b[2] - 2. && q.y < b[3] + 2.)
                    .fold(0.0f32, |z, (b, _)| z.max(b[5]));
                if self.at.z <= floor && self.fly.z < 0. {
                    if floor > 0. {
                        // на крыше не остаётся: соскакивает в сторону двора
                        (self.at.z, self.fly) = (floor, Vec3::new(-here.x.signum() * 30., -here.y.signum() * 40., 30.));
                    } else {
                        self.land();
                    }
                }
            }
            S::Daze if self.t >= self.daze => self.to(S::Hunt),
            _ => {}
        }
        self.burnt()
    }

    /// Догорел ли фитиль и на ком.
    fn burnt(&mut self) -> Option<usize> {
        // Отпускание на последнем такте по-прежнему спасает бросившего.
        if self.fuse > 0. || self.s == S::Throw {
            return None;
        }
        // кинул в последний миг — рванёт у того, кому прилетит
        let hit = self.who.take()?;
        (self.prey, self.giver, self.next) = (None, None, BETWEEN);
        self.to(S::Gone);
        Some(hit)
    }
}

/// Где начинает `i`-й из `n`: по кругу у забора, в проходах; круг повёрнут так, чтобы никто не стоял носом в шкаф.
fn camp(i: usize, n: usize) -> Vec2 {
    let spot = |i: usize, turn: f32| {
        let mut p = dir((i as f32 + turn) / n as f32 * TAU) * (YARD - 14.);
        // к середине, пока не свободно
        while solid(p, BODY_R + 2., 0.) {
            p *= 0.94;
        }
        p
    };
    let blocked = |turn: f32| (0..n).filter(|&i| !open(spot(i, turn), spot(i, turn) - spot(i, turn).normalize() * 45.)).count();
    spot(i, (0..16).map(|k| k as f32 / 16.).min_by_key(|&t| blocked(t)).unwrap_or_default())
}

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// Есть ли в кружке коробка выше `over`, в которую упрётся тот, кто ростом от земли до 14.
fn solid(p: Vec2, r: f32, over: f32) -> bool {
    COVERS.iter().any(|&(c, at)| c.boxes().iter().any(|b| b[4] < 14. && b[5] > over && (p.x - at.x - (b[0] + b[1]) * 0.5).abs() < (b[1] - b[0]) * 0.5 + r && (p.y - at.y - (b[2] + b[3]) * 0.5).abs() < (b[3] - b[2]) * 0.5 + r))
}

/// Кружок не заходит в коробки и за забор: по осям порознь, вдоль стены скользит.
fn slide(mut p: Vec2, d: Vec2, r: f32) -> Vec2 {
    let lim = YARD - r;
    let x = Vec2::new((p.x + d.x).clamp(-lim.x, lim.x), p.y);
    if !solid(x, r, 0.) {
        p = x;
    }
    let y = Vec2::new(p.x, (p.y + d.y).clamp(-lim.y, lim.y));
    if !solid(y, r, 0.) {
        p = y;
    }
    p
}

/// Свободен ли прямой путь шириной в бомбу.
fn clear(a: Vec2, b: Vec2, over: f32) -> bool {
    let n = (a.distance(b) / 3.).ceil().max(1.) as usize;
    (1..=n).all(|i| !solid(a.lerp(b, i as f32 / n as f32), 3.5, over))
}

const CELL: f32 = 8.;
const COLS: i32 = (YARD.x * 2. / CELL) as i32;
const ROWS: i32 = (YARD.y * 2. / CELL) as i32;

/// Куда бежать бомбе из `from` к `to`: прямо, а если мешает — по волне из клеток от цели.
fn route(from: Vec2, to: Vec2) -> Vec2 {
    if clear(from, to, 0.) {
        return to;
    }
    let cell = |p: Vec2| (((p.x + YARD.x) / CELL) as i32).clamp(0, COLS - 1) + COLS * (((p.y + YARD.y) / CELL) as i32).clamp(0, ROWS - 1);
    let centre = |i: i32| Vec2::new((i % COLS) as f32 + 0.5, (i / COLS) as f32 + 0.5) * CELL - YARD;
    let free = |x: i32, y: i32| x >= 0 && y >= 0 && x < COLS && y < ROWS && !solid(centre(x + y * COLS), 3.5, 0.);
    let around = |i: i32| {
        let (x, y) = (i % COLS, i / COLS);
        [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)].into_iter().filter(move |&(a, b)| free(x + a, y + b) && (a == 0 || b == 0 || free(x + a, y) && free(x, y + b))).map(move |(a, b)| x + a + (y + b) * COLS)
    };
    let mut dist = vec![i32::MAX; (COLS * ROWS) as usize];
    let mut queue = vec![cell(to)];
    dist[queue[0] as usize] = 0;
    let mut k = 0;
    while k < queue.len() {
        let i = queue[k];
        k += 1;
        for j in around(i) {
            if dist[j as usize] == i32::MAX {
                dist[j as usize] = dist[i as usize] + 1;
                queue.push(j);
            }
        }
    }
    around(cell(from)).filter(|&j| dist[j as usize] < i32::MAX).min_by_key(|&j| dist[j as usize]).map_or(to, centre)
}

/// Пройдёт ли чушпан по прямой.
fn open(a: Vec2, b: Vec2) -> bool {
    (1..=6).all(|i| !solid(a.lerp(b, i as f32 / 6.), BODY_R, 0.))
}

fn dir(a: f32) -> Vec2 {
    Vec2::new(a.cos_x(), a.sin_x())
}

pub fn plugin(app: &mut App) {
    view::plugin(app);
    app.add_systems(OnEnter(G), setup.run_if(on).before(view::setup))
        .add_systems(Update, (people, bots).chain().in_set(GameSet::Bots).run_if(playing(G)).run_if(on))
        .add_systems(Update, logic.in_set(GameSet::Logic).run_if(playing(G)).run_if(on));
}

fn setup(mut commands: Commands, roster: Res<Roster>) {
    commands.insert_resource(Arena::new(roster.len()));
}

/// Место бомбы: по нему её сглаживают между тактами и предсказывают по сети, рисует `view`.
#[derive(Component, Clone)]
struct Spot;

/// Взгляд и ход из `Intent::aim`, как в «Стрелке».
fn people(roster: Res<Roster>, mut arena: ResMut<Arena>, mut intents: ResMut<Intents>) {
    for i in roster.ids().filter(|&i| !roster.players[i].is_bot) {
        let it = intents.get(i);
        let mut way = Vec2::ZERO;
        let f = &mut arena.players[i];
        if let Some(look) = unpack(it.aim) {
            (f.look, way) = (look, it.mv);
        }
        let ahead = dir(f.look.x);
        intents.set(i, Intent { mv: ahead * way.y - ahead.perp() * way.x, look: 0, ..it });
    }
}

/// Бот: с бомбой — к ближайшему и кинуть; гонится за ним — уводит кругом и уворачивается от прыжка; иначе гуляет.
#[allow(clippy::too_many_arguments)]
fn bots(
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    mut arena: ResMut<Arena>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
    q: Query<(&Body, &Transform)>,
) {
    let (now, dt) = (clock.elapsed, time.delta_secs().min(0.1));
    let mut at: Vec<Alive> = q.iter().filter(|(b, _)| !b.out).map(|(b, t)| (b.i, pos(t))).collect();
    at.sort_by_key(|x| x.0);
    let a = &mut *arena;
    let carrier = a.who.and_then(|w| at.iter().find(|x| x.0 == w)).map(|x| x.1);
    // от чего держаться подальше
    let danger = carrier.or_else(|| (a.s != S::Gone).then(|| a.at.truncate()));
    for &(i, p) in at.iter().filter(|x| roster.players[x.0].is_bot) {
        if a.end.over() {
            intents.set(i, Intent::default());
            continue;
        }
        let sk = skill.get(i);
        let mine = a.who == Some(i);
        let near = |far: f32| at.iter().filter(|x| x.0 != i && x.1.distance(p) < far).min_by(|a, b| a.1.distance(p).total_cmp(&b.1.distance(p))).copied();
        // в кого кидать: сперва тот, до кого долетит, и туда, где он будет
        let aim = at.iter().filter(|x| x.0 != i && clear(p, x.1, 17.)).min_by(|a, b| a.1.distance(p).total_cmp(&b.1.distance(p))).copied().or_else(|| near(1e6));
        let hunted = a.prey == Some(i) && matches!(a.s, S::Hunt | S::Crouch | S::Leap);
        let jump = hunted && matches!(a.s, S::Crouch | S::Leap);
        let from = danger.filter(|_| !mine);
        let gap = from.map_or(1e6, |d| d.distance(p));
        let (s, t, fuse) = (a.s, a.t, a.fuse);
        let lead = aim.map(|(j, q)| q + a.players[j].vel * (q.distance(p) / THROW).min(0.8) * (0.4 + 0.6 * sk));
        let f = &mut a.players[i];
        if now >= f.think_at {
            f.think_at = now + 0.3 - 0.15 * sk;
            f.miss = rng.range(-1., 1.) * 0.3 * (1. - sk);
            let lost = rng.range(0., 18.);
            let jump = jump && rng.chance(0.15 + 0.5 * sk);
            f.dir = if let (true, Some((_, q))) = (mine, aim) {
                (route(p, q) - p).normalize_or(f.dir)
            } else {
                let score = |k: usize, luck: f32| {
                    let d = dir(k as f32 * TAU / 16.);
                    let to = p + d * 26.;
                    if to.abs().cmpgt(YARD - BODY_R).any() || !open(p, to) {
                        return -1e6;
                    }
                    let edge = (YARD - to.abs()).min_element().min(35.) * 0.4;
                    let away = from.map_or(0., |b| (to.distance(b) - gap) * if gap < 90. { 1.4 } else { 0.2 });
                    let side = if jump { from.map_or(0., |b| d.dot((p - b).normalize_or_zero().perp()).abs() * 40. * sk) } else { 0. };
                    // в кучу не сбиваются
                    let crowd: f32 = at.iter().filter(|x| x.0 != i).map(|x| (30. - (p + d * 14.).distance(x.1)).max(0.)).sum();
                    d.dot(f.dir) * 9. + edge + away + side + luck - crowd * 0.7
                };
                let best = (0..16).map(|k| (score(k, (k as f32 * 5.3 + lost).rem_euclid(7.) * (1.4 - sk)), k)).max_by(|a, b| a.0.total_cmp(&b.0));
                best.filter(|b| b.0 > -1e5).map_or(-f.dir, |b| dir(b.1 as f32 * TAU / 16.))
            };
        }
        let target = lead.filter(|_| mine && matches!(s, S::Hand | S::Throw));
        let face = target.map_or(f.dir, |q| q - p);
        let want = face.y.atan2_x(face.x) + if target.is_some() { f.miss } else { 0. };
        let turn = wrap(want - f.look.x);
        let rate = (5. + 6. * sk) * dt;
        f.look = Vec2::new(wrap(f.look.x + turn.clamp(-rate, rate)), 0.);
        let throw = target.is_some_and(|q| turn.abs() < 0.12 && t > 0.35 && (q.distance(p) < 60. && clear(p, q, 17.) || fuse < 0.8));
        let shove = !mine && a.s == S::Hunt && gap < 70. && near(12.).is_some() && rng.chance(0.01 + 0.04 * sk);
        let calm = !mine && gap > 100.;
        intents.set(i, Intent {
            mv: f.dir * if calm { 0.6 } else { 1. },
            action: shove,
            action_held: mine && match s {
                S::Face => t > 0.25 + 0.9 * (1. - sk),
                S::Hand => !throw,
                _ => false,
            },
            alt_held: hunted && gap < 60. || !mine && carrier.is_some() && gap < 70. || mine && s == S::Hand,
            ..default()
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    (roster, intents, mut effects): (Res<Roster>, Res<Intents>, ResMut<Effects>),
    mut a: ResMut<Arena>,
    mut q: Query<(&mut Body, &mut Transform, &mut Critter), Without<Spot>>,
    mut spot: Query<&mut Transform, With<Spot>>,
    mut sfx: MessageWriter<Sfx>,
    mut over: MessageWriter<RoundOver>,
) {
    let a = &mut *a;
    if a.end.due(&clock) {
        over.write(by_survival(&a.players.iter().map(|p| p.out).collect::<Vec<_>>(), |_| 0.));
    }
    if a.end.over() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let mut list = sorted(&mut q);
    let before: Vec<Vec2> = list.iter().map(|(_, t, _)| pos(t)).collect();
    // толкают только пустыми лапами и туда, куда смотрят
    let mut paws = intents.clone();
    if let Some(i) = a.who {
        paws.set(i, Intent { action: false, ..intents.get(i) });
    }
    for (b, _, _) in &mut list {
        let (it, face) = (intents.get(b.i), a.s == S::Face && a.who == Some(b.i));
        let f = &mut a.players[b.i];
        b.face = dir(f.look.x);
        if f.stam <= 0. {
            f.tired = true;
        } else if f.stam > STAMINA * 0.4 {
            f.tired = false;
        }
        f.run = it.alt_held && !b.out && !f.tired && !face && it.mv.dot(b.face) > 0.3;
        f.stam = (f.stam + if f.run { -dt } else { dt * REST }).clamp(0., STAMINA);
    }
    for (_, v) in pushes_facing(&mut list, &mut effects, &paws, &[]) {
        sfx.write(Sfx::Hit);
        // толкнули — выронил
        if a.s == S::Hand && a.who == Some(v) {
            a.fumble();
        }
    }
    let (who, face) = (a.who, a.s == S::Face);
    walk(&mut list, &effects, &intents, dt, SPEED, -YARD, YARD, |i, _| match who {
        // с бомбой на лице идёшь медленнее, а пока отдираешь — еле-еле
        Some(w) if w == i && face => if intents.get(i).action_held { 0.45 } else { 0.75 },
        _ if a.players[i].run => effects.of(i).extra(SPRINT - 1.),
        _ => 1.,
    });
    for ((b, t, _), from) in list.iter_mut().zip(before) {
        let p = slide(from, pos(t) - from, BODY_R);
        t.translation = p.extend(0.);
        a.players[b.i].vel = (p - from) / dt.max(0.001);
    }
    let alive: Vec<Alive> = list.iter().filter(|(b, _, _)| !b.out).map(|(b, t, _)| (b.i, pos(t))).collect();
    let hold = who.filter(|&w| !effects.has(w, Effect::Stun)).map_or_else(Intent::default, |w| intents.get(w));
    let was = a.s;
    let hit = a.tick(&alive, hold.action_held, dt);
    if was == S::Throw && a.s == S::Fly {
        sfx.write(Sfx::Whoosh);
    }
    for (b, _, c) in &mut list {
        if hit == Some(b.i) {
            (b.out, c.anim) = (true, Anim::Fail);
            let f = &mut a.players[b.i];
            f.out = Some(clock.elapsed);
            f.vel = Vec2::ZERO;
            // рвануло перед мордой — летит назад и вверх
            f.blow = Blow { push: (dir(f.look.x) * -130.).extend(190.), head: true };
            if roster.me() == Some(b.i) {
                sfx.write(Sfx::Fail);
            }
        }
    }
    for mut t in &mut spot {
        t.translation = a.at;
    }
    if alive.len() - hit.iter().len() <= 1 || clock.time_up() {
        a.end.mark(&clock);
        sfx.write(Sfx::Win);
        for (b, _, c) in &mut list {
            if !b.out {
                c.anim = Anim::Win;
            }
        }
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`).
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Arena>();
    r.comp::<Spot>();
    view::sim_types(r);
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1. / 60.;

    fn hunting(n: usize, at: Vec2) -> Arena {
        Arena { s: S::Hunt, at: at.extend(0.), fuse: 99., len: 99., ..Arena::new(n) }
    }

    #[test]
    fn bomb_finds_the_way_around() {
        // напрямик нельзя: между ними гараж; по волне доходит
        let (mut p, to) = (Vec2::new(-105., 90.), Vec2::new(-105., 20.));
        assert!(!clear(p, to, 0.));
        for _ in 0..600 {
            p = slide(p, (route(p, to) - p).normalize_or_zero(), 3.5);
        }
        assert!(p.distance(to) < 10., "{p}");
    }

    #[test]
    fn everyone_starts_in_the_open() {
        for n in 2..=10 {
            let at: Vec<Vec2> = (0..n).map(|i| camp(i, n)).collect();
            for (i, p) in at.iter().enumerate() {
                assert!(!solid(*p, BODY_R, 0.) && p.abs().cmple(YARD - BODY_R).all(), "{n}: {p}");
                assert!(at[..i].iter().all(|q| q.distance(*p) > 25.), "{n}: тесно");
            }
            println!("{n}: носом в стенку {}", at.iter().filter(|p| !open(**p, **p - p.normalize() * 45.)).count());
        }
        assert!(DROPS.iter().all(|&p| !solid(p, 5., 0.)));
    }

    /// Бежит к ближайшему; чуть более близкий её не сманит, заметно близкий — да, но не сразу.
    #[test]
    fn prey_changes_only_for_someone_clearly_closer() {
        let mut a = hunting(3, Vec2::new(-150., -20.));
        let far = |x: f32| (0, Vec2::new(-150. + x, -20.));
        let other = |x: f32| (1, Vec2::new(-150., -20. - x));
        a.choose(&[far(80.), other(90.)]);
        assert_eq!(a.prey, Some(0));
        a.since = 1.;
        a.choose(&[far(80.), other(70.)]);
        assert_eq!(a.prey, Some(0));
        a.since = 0.1;
        a.choose(&[far(80.), other(40.)]);
        assert_eq!(a.prey, Some(0), "только что выбрала");
        a.since = 1.;
        a.choose(&[far(80.), other(40.)]);
        assert_eq!((a.prey, a.alert), (Some(1), ALERT));
        // бросившего не видит, пока есть другие и пока не прошло время
        a.giver = Some((1, IGNORE));
        a.choose(&[far(80.), other(40.)]);
        assert_eq!(a.prey, Some(0));
    }

    /// Куда бы ни упала, хоть на ящики, — встанет и дойдёт.
    #[test]
    fn never_stuck_in_a_cover() {
        let to = Vec2::new(-150., 100.);
        for (_, at) in COVERS {
            for d in [Vec2::ZERO, Vec2::new(4., -5.), Vec2::new(-9., 2.)] {
                let mut a = hunting(1, at + d);
                a.land();
                let from = a.at.truncate();
                assert!(!solid(from, 3.5, 0.), "{from}");
                for _ in 0..1500 {
                    a.tick(&[(0, to)], false, DT);
                }
                assert_eq!(a.s, S::Face, "застряла: {at} + {d}, стоит {}", a.at);
            }
        }
    }

    /// Прыгает на лицо, её отдирают, бросок в соседа сажает её ему на лицо, а догорев, она выбивает его.
    #[test]
    fn face_rip_throw_face_boom() {
        let me = Vec2::new(-150., -20.);
        let alive = [(0, me), (1, me + Vec2::Y * 60.)];
        let mut a = hunting(2, me - Vec2::Y * 40.);
        a.players[0].look = Vec2::new(FRAC_PI_2, 0.);
        let run = |a: &mut Arena, hold: bool, until: S| {
            for k in 0..600 {
                a.tick(&alive, hold, DT);
                if a.s == until {
                    return k as f32 * DT;
                }
            }
            panic!("{:?} вместо {until:?}", a.s);
        };
        run(&mut a, false, S::Face);
        assert_eq!(a.who, Some(0));
        let t = run(&mut a, true, S::Hand);
        assert!((t - RIP).abs() < 0.05, "{t}");
        run(&mut a, false, S::Face);
        assert_eq!(a.who, Some(1), "бросок в лицо");
        a.fuse = 0.;
        assert_eq!(a.tick(&alive, false, DT), Some(1));
        assert_eq!((a.s, a.who), (S::Gone, None));
        // пауза — и новая падает с неба, никого по дороге не задев
        run(&mut a, false, S::Daze);
        assert!(a.fuse > 8.);
    }

    #[test]
    fn release_always_finishes_the_turn_forward() {
        for frame in 0..1080 {
            let spun = frame as f32 / 120.;
            let arc = ThrowArc::new(spun);
            assert!((SWING..0.47).contains(&arc.duration));
            let mut last = spin_angle(spun);
            assert_eq!(arc.angle(0.), last);
            for step in 1..=120 {
                let now = arc.angle(arc.duration * step as f32 / 120.);
                assert!(now > last, "обратный ход при отпускании на {spun}");
                last = now;
            }
            assert!(wrap(last - RELEASE_ANGLE).abs() < 0.0001);
            let speed = (last - arc.angle(arc.duration - 0.001)) * 1000.;
            assert!((speed - TUMBLE).abs() < 0.2);
        }
    }

    #[test]
    fn hold_to_aim_release_to_throw() {
        let alive = [(0, Vec2::new(-150., -20.))];
        for extra in [0, 120] {
            let mut a = hunting(1, alive[0].1);
            a.grab(0);
            for _ in 0..90 {
                a.tick(&alive, true, DT);
                if a.s == S::Hand {
                    break;
                }
            }
            assert_eq!(a.s, S::Hand);
            for _ in 0..extra {
                a.tick(&alive, true, DT);
                assert_eq!(a.s, S::Hand);
            }
            a.players[0].look = Vec2::new(FRAC_PI_2, 0.);
            a.tick(&alive, false, DT);
            assert_eq!((a.s, a.who), (S::Throw, Some(0)));
            let fuse = a.fuse;
            a.players[0].look = Vec2::ZERO;
            for _ in 0..(a.arc.duration / DT).ceil() as usize {
                a.tick(&alive, true, DT);
            }
            assert_eq!(a.fuse, fuse);
            assert_eq!((a.s, a.who), (S::Fly, None));
            assert!((a.fly.y - THROW).abs() < 0.001);
        }
    }

    #[test]
    fn last_tick_throw_and_point_blank_hit() {
        let me = Vec2::new(-150., -20.);
        let alive = [(0, me), (1, me + Vec2::Y * 12.)];
        let mut a = hunting(2, me);
        a.grab(0);
        a.to(S::Hand);
        a.players[0].look = Vec2::new(FRAC_PI_2, 0.);
        a.fuse = DT * 0.5;
        assert_eq!(a.tick(&alive, false, DT), None);
        for _ in 0..(a.arc.duration / DT).ceil() as usize {
            assert_eq!(a.tick(&alive, false, DT), None);
        }
        assert_eq!(a.s, S::Fly);
        assert_eq!(a.tick(&alive, false, DT), Some(1));
        assert!(a.players[0].follow.is_some());
        for _ in 0..(RECOVER / DT).ceil() as usize {
            a.tick(&alive, false, DT);
        }
        assert!(a.players[0].follow.is_none());
    }

    /// Мимо броска не прилипает; отпустил ЛКМ — вцепилась обратно; от прыжка можно шагнуть в сторону.
    #[test]
    fn misses_and_slips() {
        let me = Vec2::new(-150., -20.);
        let mut a = hunting(1, me);
        a.grab(0);
        for _ in 0..40 {
            a.tick(&[(0, me)], true, DT);
        }
        assert!(a.rip > 0.4 && a.popped > 0);
        for _ in 0..40 {
            a.tick(&[(0, me)], false, DT);
        }
        assert_eq!((a.rip, a.popped, a.s), (0., 0, S::Face));
        let mut a = hunting(1, me - Vec2::Y * 26.);
        let mut p = me;
        for _ in 0..200 {
            a.tick(&[(0, p)], false, DT);
            if a.s == S::Leap {
                p.x += SPEED * SPRINT * DT * 1.5;
            }
            if a.s == S::Daze {
                return;
            }
        }
        panic!("прыжок не увильнуть: {:?}", a.s);
    }

    /// Боты доигрывают раунд до одного целого, и бомба по дороге ходит из лап в лапы.
    #[test]
    fn bots_play_whole_rounds() {
        let (mut passes, mut long) = (0, 0.0f32);
        for (seed, n) in [(1, 2), (2, 4), (3, 6), (4, 10), (5, 10), (6, 3), (7, 4), (8, 6), (9, 8), (10, 2), (11, 5), (12, 10)] {
            let mut app = App::new();
            let player = |i: usize| PlayerInfo { name: String::new(), character: i, hat: 0, is_bot: true, caps: 0, mess: 0, color: Color::WHITE, slot: None, you: false };
            app.add_message::<Sfx>().add_message::<RoundOver>();
            app.insert_resource(Roster { players: (0..n).map(player).collect() })
                .insert_resource(BotSkill { skill: (0..n).map(|i| 0.3 + 0.6 * i as f32 / n as f32).collect() })
                .insert_resource(GameRng(rand::SeedableRng::seed_from_u64(seed)))
                .insert_resource(RoundClock { limit: G.info().limit, ..default() })
                .insert_resource(Arena::new(n))
                .insert_resource(Effects::new(n))
                .init_resource::<Intents>()
                .init_resource::<Time>();
            for i in 0..n {
                app.world_mut().spawn((Body::new(i), Transform::from_translation(camp(i, n).extend(0.)), Critter::test(i)));
            }
            let daze = |mut fx: ResMut<Effects>, mut intents: ResMut<Intents>, clock: Res<RoundClock>| _ = fx.step(&mut intents, clock.elapsed, DT);
            app.add_systems(Update, (bots, daze, logic).chain());
            let mut who = None;
            let (mut faces, mut boom, mut throws, mut hits) = (0, 0, 0, 0);
            let mut spent = [0f32; S::Gone as usize + 1];
            let mut s = S::Gone;
            while !app.world().resource::<Arena>().end.over() {
                app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(DT));
                app.world_mut().resource_mut::<RoundClock>().elapsed += DT;
                app.update();
                let a = app.world().resource::<Arena>();
                if a.who.is_some() && a.who != who {
                    faces += 1;
                    passes += who.is_some() as u32;
                    who = a.who;
                }
                spent[a.s as usize] += DT;
                throws += (s == S::Throw && a.s == S::Fly) as u32;
                hits += (s == S::Fly && a.s == S::Face) as u32;
                if a.s == S::Gone && s != S::Gone {
                    (boom, who) = (boom + 1, None);
                }
                s = a.s;
            }
            let a = app.world().resource::<Arena>();
            let left = a.players.iter().filter(|p| p.out.is_none()).count();
            let t = app.world().resource::<RoundClock>().elapsed;
            println!("{n} ботов: {t:.0} с, взрывов {boom}, на лицах {faces}, бросков {throws}, из них в лицо {hits}, целых {left}; Hunt Crouch Leap Face Hand Throw Fly Daze Gone {spent:.0?}");
            // вдесятером звонок может застать двоих: победу делят
            long = long.max(t * (left > if n > 8 { 2 } else { 1 }) as u8 as f32);
        }
        println!("передач {passes}");
        assert_eq!(long, 0., "раунд не доиграли");
        assert!(passes > 10, "бомбу почти не перекидывают: {passes}");
    }
}
