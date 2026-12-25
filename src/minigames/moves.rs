//! Движение от первого лица: бег, подкат, прыжок, нырок рыбкой, присед и наклон из-за угла. Только логика, без картинки:
//! игра говорит, где стены и коробки (`Ground`), и зовёт `Moves::step` раз в такт.
//! Из-за угла чушпан выглядывает сам — кнопки для этого нет.
use super::{
    balkon::pierce,
    zelenka::{self, HALF_BODY, Wall},
};
use crate::{common::*, net::proto::{R, W}};
use bevy::prelude::*;
use std::sync::Arc;

/// Высота глаз стоящего.
pub(crate) const EYE: f32 = 14.5;
/// Шаг, единиц в секунду, — один на подвал и все игры в объёме, где ходят ногами. Рост чушпана — 17,5.
pub(crate) const SPEED: f32 = 70.;
/// Бег: во сколько раз быстрее и сколько секунд ствол вскидывают вверх, а потом обратно — пока не опущен, стрелять нельзя.
pub(crate) const SPRINT: f32 = 1.35;
pub(crate) const RAISE: f32 = 0.2;
const GRAVITY: f32 = 333.;
/// Прыжок с места: чуть выше колена, на низкое укрытие хватает. Нырок ниже, зато далеко.
const JUMP: f32 = 101.;
const DIVE: f32 = 92.;
/// Подкат: сколько длится, во сколько раз быстрее шага в начале и в конце, пауза до следующего.
pub(crate) const SLIDE_T: f32 = 0.75;
const SLIDE_V: [f32; 2] = [1.8, 0.75];
const SLIDE_REST: f32 = 0.35;
/// Нырок: во сколько раз быстрее шага летит и сколько потом лежит на пузе.
const DIVE_V: f32 = 1.65;
pub(crate) const BELLY_T: f32 = 0.42;
/// С какой доли разбега годится подкат и нырок.
const FAST: f32 = 0.6;
/// На сколько глаза ниже: присел, едет, летит, лежит. И как быстро опускаются и встают.
const SINK: [f32; 4] = [5., 7.4, 4.5, 9.8];
const SINK_V: f32 = 52.;
/// Наклон: на сколько выглядывают глаза, с какого расстояния до стены и за сколько секунд.
pub(crate) const LEAN: f32 = 6.5;
const LEAN_NEAR: f32 = 21.;
const LEAN_T: f32 = 0.16;
/// Укрытие не выше — низкое: через него перепрыгивают.
pub(crate) const LOW_WALL: f32 = 13.;

/// Что делает всем телом.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) enum Act {
    #[default]
    Walk,
    Slide,
    Dive,
    /// Приземлился на пузо и едет, потом встаёт.
    Belly,
}

/// Двор: по каким стенам ходят, где низкие (прямоугольник и верх) и обо что бьётся взгляд.
#[derive(Clone)]
pub(crate) struct Ground {
    walls: Arc<[Wall]>,
    /// Те же без низких: пока чушпан над ними.
    tall: Arc<[Wall]>,
    low: Arc<[(Rect, f32)]>,
    pub boxes: Arc<[[Vec3; 2]]>,
    pub edge: Vec2,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Moves {
    pub act: Act,
    /// Сколько уже длится.
    pub t: f32,
    /// Куда несёт в подкате и нырке; в прыжке из подката — остаток скорости.
    pub dir: Vec2,
    pub drift: Vec2,
    /// Ноги над землёй и скорость вверх.
    pub z: f32,
    pub vz: f32,
    /// Стоит на земле или на укрытии.
    pub ground: bool,
    /// Глаза ниже, чем стоя, на столько.
    pub sink: f32,
    /// Выглядывает: −1 влево, 1 вправо.
    pub lean: f32,
    /// Бег: насколько вскинут ствол, 0..`RAISE`.
    pub run: f32,
    pub duck: bool,
    pub rest: f32,
}

/// Что случилось в этом такте: игра добавит звук и пыль.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Beat {
    Slide,
    Jump,
    Dive,
    Land,
}

/// Расстояние до прямоугольника, внутри ноль.
fn away(r: &Rect, p: Vec2) -> f32 {
    let d = (r.min - p).max(p - r.max).max(Vec2::ZERO);
    d.x.hypot_x(d.y)
}

impl Ground {
    /// `top` — высота каждой стены.
    pub fn new(walls: Vec<Wall>, top: impl Fn(&Wall) -> f32, boxes: Vec<[Vec3; 2]>, edge: Vec2) -> Self {
        let low = walls.iter().filter(|w| top(w) <= LOW_WALL).map(|w| (w.rect, top(w))).collect();
        let tall = walls.iter().filter(|w| top(w) > LOW_WALL).cloned().collect();
        Self { walls: walls.into(), tall, low, boxes: boxes.into(), edge }
    }
    pub fn walls(&self) -> &[Wall] {
        &self.walls
    }

    /// Высота опоры: на укрытии — его верх, у края — скат. Слезая, чушпан съезжает по нему, а не застревает в стене.
    fn floor(&self, p: Vec2) -> f32 {
        self.low.iter().map(|(r, top)| top * ((HALF_BODY - away(r, p)) / 5.).clamp(0., 1.)).fold(0., f32::max)
    }

    /// Шаг со скольжением вдоль стен. Низкие не держат того, кто уже над ними или прыгнул выше (`spare` — сколько подбирает ноги).
    fn walk(&self, p: Vec2, delta: Vec2, z: f32, spare: f32) -> Vec2 {
        let over = self.low.iter().any(|(r, _)| away(r, p) < HALF_BODY - 0.01) || self.low.iter().filter(|(r, _)| away(r, p + delta) < HALF_BODY).all(|(_, top)| z + spare >= *top);
        zelenka::walk(if over { &self.tall } else { &self.walls }, self.edge, p, delta)
    }

    /// Свободен ли луч на `far`.
    fn free(&self, from: Vec3, dir: Vec3, far: f32) -> bool {
        self.boxes.iter().all(|&[lo, hi]| pierce(from, dir, lo, hi, far).is_none())
    }

    /// С какой стороны выглянуть: стена перед носом, а сбоку она кончилась. Обе годятся — где уже выглядывал.
    fn corner(&self, eye: Vec3, ahead: Vec2, was: f32) -> f32 {
        let fwd = ahead.extend(0.);
        if self.free(eye, fwd, LEAN_NEAR) {
            return 0.;
        }
        let right = Vec3::new(ahead.y, -ahead.x, 0.);
        let side = |s: f32| self.free(eye, right * s, LEAN + 2.) && self.free(eye + right * s * (LEAN + 1.), fwd, 60.);
        match (side(1.), side(-1.)) {
            (true, true) => if was < 0. { -1. } else { 1. },
            (true, _) => 1.,
            (_, true) => -1.,
            _ => 0.,
        }
    }
}

impl Moves {
    /// Снимок для новичка в подвале.
    pub fn save(&self, w: &mut W) {
        w.u8(self.act as u8).bool(self.ground).bool(self.duck);
        for v in [self.t, self.dir.x, self.dir.y, self.drift.x, self.drift.y, self.z, self.vz, self.sink, self.lean, self.run, self.rest] {
            w.f32(v);
        }
    }
    pub fn load(r: &mut R) -> Option<Self> {
        let act = *[Act::Walk, Act::Slide, Act::Dive, Act::Belly].get(r.u8()? as usize)?;
        let (ground, duck) = (r.bool()?, r.bool()?);
        let mut f = || r.f32();
        Some(Moves { act, ground, duck, t: f()?, dir: Vec2::new(f()?, f()?), drift: Vec2::new(f()?, f()?), z: f()?, vz: f()?, sink: f()?, lean: f()?, run: f()?, rest: f()? })
    }

    /// Бежит ли в полную силу: можно в подкат и в нырок.
    pub fn fast(&self) -> bool {
        self.run >= RAISE * FAST && self.ground && self.act == Act::Walk
    }

    /// Присел, 0..1.
    pub fn low(&self) -> f32 {
        (self.sink / SINK[0]).min(1.)
    }

    /// Рост: в него попадают.
    pub fn tall(&self, full: f32) -> f32 {
        match self.act {
            Act::Walk => full - self.sink * 1.3,
            Act::Slide => 9.,
            Act::Dive => 8.,
            Act::Belly => 7.,
        }
    }

    /// Во сколько раз медленнее идёт.
    pub fn pace(&self) -> f32 {
        1. - 0.45 * self.low()
    }

    /// На сколько тело сдвинуто от ног: выглянул.
    pub fn shift(&self, yaw: f32) -> Vec2 {
        Vec2::new(yaw.sin_x(), -yaw.cos_x()) * self.lean
    }

    pub fn eye(&self, p: Vec2, yaw: f32) -> Vec3 {
        (p + self.shift(yaw) * LEAN).extend(self.z + EYE - self.sink - self.lean.abs() * 0.8)
    }

    /// Один такт. `p` — где стоит, `stride` — куда унесла бы ходьба, `ahead` — куда смотрит, `speed` — шаг за секунду.
    /// Возвращает, где оказался и что случилось.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, on: &Ground, p: Vec2, stride: Vec2, ahead: Vec2, it: &Intent, speed: f32, dt: f32) -> (Vec2, Option<Beat>) {
        let (mut beat, press) = (None, it.duck && !self.duck);
        self.duck = it.duck;
        self.t += dt;
        self.rest = (self.rest - dt).max(0.);
        let way = it.mv.normalize_or(ahead);
        if it.jump && self.ground && matches!(self.act, Act::Walk | Act::Slide) {
            let dive = self.fast();
            // из подката — прыжок с его скоростью
            self.drift = if self.act == Act::Slide { self.dir * speed * self.haste() * 0.75 } else { Vec2::ZERO };
            self.vz = if dive { DIVE } else { JUMP };
            self.turn(if dive { Act::Dive } else { Act::Walk }, way);
            self.ground = false;
            beat = Some(if dive { Beat::Dive } else { Beat::Jump });
        } else if press && self.fast() && self.rest <= 0. {
            self.turn(Act::Slide, way);
            beat = Some(Beat::Slide);
        }
        let delta = match self.act {
            Act::Walk => stride + self.drift * dt,
            _ => self.dir * speed * self.haste() * dt,
        };
        // в нырке ноги подобраны: барьер пролетает животом
        let q = on.walk(p, delta, self.z, if self.act == Act::Dive { 5. } else { 1.5 });
        let stuck = (q - p).dot(self.dir) < speed * 0.25 * dt;
        // вверх-вниз
        let floor = on.floor(q);
        self.vz -= GRAVITY * dt;
        self.z += self.vz * dt;
        let step_down = self.ground && self.vz <= 0. && self.z > floor && self.z - floor < 1.5;
        if self.z <= floor || step_down {
            if !self.ground {
                beat = beat.or(Some(Beat::Land));
            }
            (self.z, self.vz, self.ground) = (floor, 0., true);
        } else {
            self.ground = false;
        }
        if self.ground {
            self.drift = Vec2::ZERO;
        }
        match self.act {
            Act::Slide if self.t >= SLIDE_T || stuck || !self.ground => {
                self.rest = SLIDE_REST;
                self.turn(Act::Walk, self.dir);
            }
            Act::Dive if self.ground => self.turn(Act::Belly, self.dir),
            Act::Belly if self.t >= BELLY_T => {
                self.rest = SLIDE_REST;
                self.turn(Act::Walk, self.dir);
            }
            _ => {}
        }
        // присед и наклон — пока идёт шагом
        let calm = self.act == Act::Walk && self.ground;
        let sink = match self.act {
            Act::Walk if calm && it.duck => SINK[0],
            Act::Walk => 0.,
            Act::Slide => SINK[1],
            Act::Dive => SINK[2],
            Act::Belly => SINK[3],
        };
        self.sink += (sink - self.sink).clamp(-SINK_V * dt, SINK_V * dt);
        let lean = if calm && self.run <= 0. { on.corner(q.extend(self.z + EYE - sink), ahead, self.lean) } else { 0. };
        self.lean += (lean - self.lean).clamp(-dt / LEAN_T, dt / LEAN_T);
        (q, beat)
    }

    fn turn(&mut self, act: Act, dir: Vec2) {
        (self.act, self.t, self.dir) = (act, 0., dir);
    }

    /// Во сколько раз быстрее шага несёт прямо сейчас.
    fn haste(&self) -> f32 {
        match self.act {
            Act::Walk => 1.,
            Act::Slide => {
                let k = (self.t / SLIDE_T).min(1.);
                SLIDE_V[0] + (SLIDE_V[1] - SLIDE_V[0]) * k * k
            }
            Act::Dive => DIVE_V,
            Act::Belly => DIVE_V * 0.7 * (1. - self.t / BELLY_T).max(0.),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1. / 60.;

    fn yard(size: Vec2, at: Vec2, top: f32) -> Ground {
        let rect = Rect::from_center_size(at, size);
        let boxes = vec![[rect.min.extend(0.), rect.max.extend(top)]];
        Ground::new(vec![Wall { rect, sprite: rect, cell: 0, vertical: false }], |_| top, boxes, Vec2::splat(400.))
    }

    /// Прогон `n` тактов вдоль x от `p`; `run` — с разбегом.
    fn go(on: &Ground, m: &mut Moves, p: &mut Vec2, it: Intent, run: bool, n: usize) -> Vec<Beat> {
        let mut beats = vec![];
        for k in 0..n {
            m.run = if run { RAISE } else { 0. };
            // нажатие — в первый такт
            let it = if k == 0 { it } else { it.held() };
            let pace = if run { SPRINT } else { 1. } * m.pace();
            let (q, beat) = m.step(on, *p, it.mv * SPEED * pace * DT, Vec2::X, &it, SPEED, DT);
            *p = q;
            beats.extend(beat);
        }
        beats
    }

    #[test]
    fn slides_dives_and_clears_low_walls() {
        let far = yard(Vec2::ONE, Vec2::new(0., 300.), 30.);
        let ahead = Intent { mv: Vec2::X, ..default() };
        let fresh = || (Moves { ground: true, ..default() }, Vec2::ZERO);
        // подкат: дальше, чем бегом, и ниже; без разбега Ctrl — просто присед; зажатый Ctrl второй раз не катит
        let ((mut m, mut p), slide) = (fresh(), Intent { duck: true, ..ahead });
        assert_eq!(go(&far, &mut m, &mut p, slide, true, 20), [Beat::Slide]);
        assert!(m.act == Act::Slide && p.x > SPEED * SPRINT * 20. * DT * 1.1 && m.tall(17.5) < 10., "{} {:?}", p.x, m.act);
        assert_eq!(go(&far, &mut m, &mut p, slide, true, 80), []);
        assert_eq!(m.act, Act::Walk);
        let (mut m, mut p) = fresh();
        go(&far, &mut m, &mut p, slide, false, 20);
        assert!(m.act == Act::Walk && m.low() == 1.);
        // нырок: летит, шлёпается на пузо, встаёт
        let ((mut m, mut p), jump) = (fresh(), Intent { jump: true, ..ahead });
        assert_eq!(go(&far, &mut m, &mut p, jump, true, 45), [Beat::Dive, Beat::Land]);
        assert_eq!(m.act, Act::Belly);
        go(&far, &mut m, &mut p, ahead, false, 40);
        assert!(m.act == Act::Walk && m.sink == 0. && m.z == 0., "{:?} {} {}", m.act, m.sink, m.z);
        // через покрышки: шагом упёрся, нырком пролетел, прыжком залез наверх и слез с другой стороны
        let tires = yard(Vec2::new(5., 60.), Vec2::new(60., 0.), 12.5);
        let (mut m, mut p) = fresh();
        go(&tires, &mut m, &mut p, ahead, false, 90);
        assert!(p.x < 50. && m.z == 0.);
        let (mut m, mut p) = (fresh().0, Vec2::X * 20.);
        go(&tires, &mut m, &mut p, jump, true, 60);
        assert!(p.x > 72., "нырок застрял на {}", p.x);
        let (mut m, mut p) = (fresh().0, Vec2::X * 32.);
        go(&tires, &mut m, &mut p, jump, false, 28);
        assert!(m.z > 9., "не запрыгнул: {} на {}", m.z, p.x);
        go(&tires, &mut m, &mut p, ahead, false, 60);
        assert!(p.x > 80. && m.z == 0., "{} {}", p.x, m.z);
        // высокую не перепрыгнуть
        let house = yard(Vec2::new(5., 60.), Vec2::new(60., 0.), 30.);
        let (mut m, mut p) = (fresh().0, Vec2::X * 20.);
        go(&house, &mut m, &mut p, jump, true, 60);
        assert!(p.x < 50.);
    }

    #[test]
    fn peeks_round_corners_and_stands_behind_low() {
        let still = Intent::default();
        let stand = |on: &Ground, p: Vec2, it: Intent, n: usize| {
            let (mut m, mut p) = (Moves { ground: true, ..default() }, p);
            go(on, &mut m, &mut p, it, false, n);
            m
        };
        // перед низким стоит в рост, пока не присядет сам игрок
        let tires = yard(Vec2::new(5., 60.), Vec2::new(60., 0.), 12.5);
        assert_eq!(stand(&tires, Vec2::X * 47., still, 20).low(), 0.);
        let m = stand(&tires, Vec2::X * 47., Intent { duck: true, ..still }, 20);
        assert!(m.low() == 1. && m.lean == 0. && m.eye(Vec2::ZERO, 0.).z < 12.5);
        // у угла высокой выглядывает в свою сторону, посреди стены и вдали от неё — нет; угол справа — глаза правее (−y)
        let house = yard(Vec2::new(5., 60.), Vec2::new(60., 0.), 30.);
        for (y, lean) in [(-27., 1.), (27., -1.), (0., 0.)] {
            let m = stand(&house, Vec2::new(46., y), still, 20);
            assert!(m.lean == lean && m.low() == 0., "{y}: {}", m.lean);
            assert!(m.shift(0.).distance(Vec2::NEG_Y * lean) < 1e-5);
        }
        assert_eq!(stand(&house, Vec2::new(20., -27.), still, 20).lean, 0.);
    }
}
