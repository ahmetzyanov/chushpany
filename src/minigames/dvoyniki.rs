//! «Двойники»: прятки в толпе (как Hidden in Plain Sight). По двору бродят одинаковые болванчики, среди них
//! игроки в той же маске. Стукнул настоящего — он выбыл, стукнул болванчика — над тобой «!» на весь двор.
//! Толпа по колокольчику собирается на площадке и понемногу расходится по домам; под конец остаются
//! только настоящие, и все они видны.
//!
//! Двор — в `dvoyniki_town.rs`. Кто где, решает `Yard`, сущности только показывают.
use super::{Game, kit::End, playing};
use crate::{audio::Sfx, common::*, flow::HudLine};
use bevy::prelude::*;
use std::sync::Arc;

#[path = "dvoyniki_town.rs"]
mod town;
use town::{C, HALF, Kind, Theme, Town};

const G: Game = Game::Dvoyniki;
/// Номера болванчиков в `Critter::player`: с сотни, чтобы не спутать с игроками.
const CROWD_ID: usize = 100;
/// Сколько всего фигур на старте вместе с игроками.
const DOLLS: usize = 28;
const SPEED: f32 = 100.;
const RUN: f32 = 150.;
const GHOST: f32 = 230.;
/// Первые секунды не стукаемся: дать разойтись.
const PEACE: f32 = 3.;
const REACH: f32 = 18.;
/// Вплотную достаём и того, кто сбоку.
const CLOSE: f32 = 9.;
/// Промах или болванчик: столько не стукнуть. После верного удара бьём сразу.
const HIT_CD: f32 = 1.2;
/// Ошибся: столько над тобой «!».
const EXPOSED: f32 = 5.;
/// И столько от скорости остаётся, пока он горит.
const LIMP: f32 = 0.8;
const DOWN: f32 = 2.4;
/// Колокольчик: толпа тянется на одну площадку.
const BELLS: [f32; 3] = [9., 23., 37.];
const GATHER: f32 = 10.;
/// Толпа расходится по домам между этими секундами.
const LEAVE: (f32, f32) = (17., 43.);
/// Все настоящие на виду.
const FINAL: f32 = 50.;
const EPS: f32 = 0.001;

const D: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Направление с клавиатуры, ближайшее к `d`: болванчик ходит ровно так же, как игрок.
fn eight(d: Vec2) -> Vec2 {
    let a = d.abs();
    let s = Vec2::new(d.x.signum(), d.y.signum());
    if a.max_element() < 0.01 {
        Vec2::ZERO
    } else if a.y < a.x * 0.414 {
        Vec2::new(s.x, 0.)
    } else if a.x < a.y * 0.414 {
        Vec2::new(0., s.y)
    } else {
        s * D
    }
}

/// Походка болванчика: от места к месту, там постоял — и дальше. Ею же притворяются боты.
#[derive(Clone, Default)]
struct Walker {
    spot: Option<usize>,
    /// Остановиться, не доходя столько (цена пути): толпа стоит вокруг места, а не в одной точке.
    near: u16,
    wait: f32,
    next: Option<(Vec2, f32)>,
    dir: Vec2,
    /// Свой ряд на дорожке: не ходят след в след.
    lane: Vec2,
    /// На какой по счёту колокольчик уже откликнулся.
    bell: usize,
}

impl Walker {
    fn new(rng: &mut GameRng) -> Self {
        Walker { wait: rng.range(0., 4.), dir: Vec2::X, lane: Vec2::new(rng.int(-2, 3) as f32, rng.int(-2, 3) as f32), ..default() }
    }

    /// Шаг по полю расстояний. `None` — пришли.
    fn follow(&mut self, town: &Town, field: &[u16], near: u16, p: Vec2, now: f32) -> Option<Vec2> {
        if let Some((to, until)) = self.next
            && now < until
            && (to - p).dot(self.dir) > 0.8
        {
            return Some(self.dir);
        }
        self.next = None;
        if town.cost(field, p) <= near {
            return None;
        }
        let to = town::center(town.next(field, p, self.dir)?) + self.lane;
        self.dir = eight(to - p);
        self.next = Some((to, now + 0.8));
        Some(self.dir)
    }

    fn think(&mut self, town: &Town, p: Vec2, now: f32, bell: Option<(usize, usize)>, home: bool, rng: &mut GameRng) -> Vec2 {
        // колокольчик слышат не все сразу, а кто-то и вовсе не идёт
        if let Some((count, lot)) = bell
            && self.bell < count
            && !home
        {
            self.bell = count;
            if rng.chance(0.88) {
                self.spot = pick_spot(town, p, Some(lot), rng);
                self.near = rng.int(0, 26) as u16;
                self.wait = now + rng.range(0.2, 1.8);
                self.next = None;
            }
        }
        if now < self.wait {
            return Vec2::ZERO;
        }
        if home {
            return self.follow(town, &town.home, 0, p, now).unwrap_or_default();
        }
        let Some(spot) = self.spot else {
            // кто пришёл на сбор, топчется там до конца
            let here = bell.map(|b| b.1).filter(|&l| town.lots[l].rect().inflate(3. * C).contains(p));
            self.spot = pick_spot(town, p, here, rng);
            self.near = 0;
            return Vec2::ZERO;
        };
        let fresh = self.next.is_none();
        match self.follow(town, &town.spots[spot].field, self.near, p, now) {
            None => {
                self.spot = None;
                self.wait = now + rng.range(1.2, 5.);
                Vec2::ZERO
            }
            // иногда встаёт посреди дороги: замерший игрок не выдаёт себя сразу
            Some(_) if fresh && rng.chance(0.12) => {
                self.wait = now + rng.range(0.3, 1.4);
                self.next = None;
                Vec2::ZERO
            }
            Some(d) => d,
        }
    }
}

/// Куда теперь: на площадку по колокольчику или к одному из мест, чаще к ближнему.
fn pick_spot(town: &Town, p: Vec2, lot: Option<usize>, rng: &mut GameRng) -> Option<usize> {
    let all: Vec<usize> = (0..town.spots.len()).filter(|&i| lot.is_none() || town.spots[i].lot == lot).collect();
    let (a, b) = (rng.pick(&all)?, rng.pick(&all)?);
    let cost = |i: usize| town.cost(&town.spots[i].field, p);
    Some(if lot.is_none() && cost(b) < cost(a) { b } else { a })
}

/// Фигура в маске: игрок (номера 0..n) или болванчик.
#[derive(Clone, Default)]
struct Doll {
    pos: Vec2,
    face: Vec2,
    moving: bool,
    running: bool,
    down_until: f32,
    /// Ушёл домой или выбыл.
    gone: bool,
    leave_at: f32,
    walker: Walker,
    /// Замахнулся в этом такте — для показа.
    swing: bool,
    trail: Trail,
}

/// То, что есть только у настоящих.
#[derive(Clone, Default)]
struct Real {
    out: Option<f32>,
    found: u32,
    /// Где упал.
    fell: Vec2,
    ready: f32,
    exposed: f32,
    /// Насколько ведёт себя не как болванчик. Копится у всех одинаково, боты смотрят только на тех, кого видят.
    odd: f32,
    still: f32,
    turned: f32,
    last: Vec2,
    bot: Bot,
}

#[derive(Clone, Default)]
struct Bot {
    prey: Option<(usize, f32)>,
    path: Vec<u16>,
    path_at: f32,
    look_at: f32,
    /// Рука уже занесена: стукнет в этот миг.
    strike_at: Option<f32>,
    /// Промах мимо роли: побежал или застыл.
    slip_at: f32,
    dash_until: f32,
    freeze_until: f32,
}

#[derive(Resource, Clone)]
struct Yard {
    town: Arc<Town>,
    dolls: Vec<Doll>,
    reals: Vec<Real>,
    /// Площадки трёх колокольчиков.
    hot: [usize; 3],
    end: End,
}

/// Что случилось за такт — для звуков.
#[derive(Default)]
struct News {
    found: Vec<usize>,
    fooled: Vec<Vec2>,
    swings: Vec<Vec2>,
}

fn sees(a: Vec2, b: Vec2) -> bool {
    let d = (a - b).abs();
    d.x < W * 0.5 && d.y < H * 0.5
}

impl Yard {
    fn new(n: usize, rng: &mut GameRng) -> Self {
        let town = Town::new(rng);
        let mut hot: Vec<usize> = (0..town.lots.len()).collect();
        rng.shuffle(&mut hot);
        // Все начинают у случайных мест вперемешку: по старту игрока не отличить.
        let mut start: Vec<usize> = (0..town.spots.len()).collect();
        rng.shuffle(&mut start);
        let crowd = DOLLS.max(n) - n;
        let dolls = (0..n + crowd)
            .map(|i| {
                let walker = Walker::new(rng);
                let spot = &town.spots[start[i % start.len()]];
                let k = (i + 1).saturating_sub(n) as f32 / crowd.max(1) as f32;
                Doll {
                    pos: town::center(spot.cell) + walker.lane,
                    face: if spot.left { Vec2::NEG_X } else { Vec2::X },
                    leave_at: LEAVE.0 + (LEAVE.1 - LEAVE.0) * k,
                    walker,
                    ..default()
                }
            })
            .collect();
        let reals = (0..n)
            .map(|_| Real { bot: Bot { slip_at: rng.range(7., 16.), look_at: PEACE + rng.range(3., 8.), ..default() }, ..default() })
            .collect();
        Yard { town: Arc::new(town), dolls, reals, hot: [hot[0], hot[1], hot[2]], end: default() }
    }

    fn alive(&self) -> usize {
        self.reals.iter().filter(|r| r.out.is_none()).count()
    }

    /// Который колокольчик прозвенел и куда зовёт, пока сбор не кончился.
    fn bell(&self, now: f32) -> Option<(usize, usize)> {
        let k = BELLS.iter().rposition(|&t| now + EPS >= t)?;
        (now < BELLS[k] + GATHER).then_some((k + 1, self.hot[k]))
    }

    fn exposed(&self, i: usize, now: f32) -> bool {
        self.reals[i].out.is_none() && (now < self.reals[i].exposed || now + EPS >= FINAL)
    }

    /// Кого достанет `i`: ближайший перед мордой, вплотную — любой. `lag` — насколько в прошлом он видит других.
    fn target(&self, i: usize, now: f32, lag: u8) -> Option<usize> {
        let me = &self.dolls[i];
        self.dolls
            .iter()
            .enumerate()
            .filter(|&(j, d)| j != i && !d.gone && now >= d.down_until)
            .map(|(j, d)| (j, d.trail.seen(lag, d.pos) - me.pos))
            .filter(|(_, d)| d.length_squared() < REACH * REACH && (d.length_squared() < CLOSE * CLOSE || d.dot(me.face) > 0.))
            .min_by(|a, b| a.1.length_squared().total_cmp(&b.1.length_squared()))
            .map(|(j, _)| j)
    }

    fn result(&self) -> RoundOver {
        let scores: Vec<f32> = self.reals.iter().map(|r| r.out.unwrap_or(1000. + r.found as f32)).collect();
        RoundOver::from_scores(&scores)
    }

    fn advance(&mut self, now: f32, dt: f32, intents: &Intents, rng: &mut GameRng) -> News {
        let mut news = News::default();
        let n = self.reals.len();
        let bell = self.bell(now);
        let town = self.town.clone();
        for (i, d) in self.dolls.iter_mut().enumerate() {
            d.swing = false;
            d.trail.record(d.pos);
            let out = i < n && self.reals[i].out.is_some();
            if out {
                // призрак летает сквозь стены
                let mv = intents.get(i).mv;
                d.pos = (d.pos + mv * GHOST * dt).clamp(-HALF, HALF);
                d.moving = mv.length_squared() > 0.04;
                if d.moving {
                    d.face = mv.normalize();
                }
                continue;
            }
            if d.gone || now < d.down_until {
                d.moving = false;
                continue;
            }
            let (mv, run) = if i < n {
                let it = intents.get(i);
                (it.mv, it.alt_held)
            } else {
                let home = now >= d.leave_at;
                if home && town.cost(&town.home, d.pos) == 0 {
                    d.gone = true;
                    continue;
                }
                (d.walker.think(&town, d.pos, now, bell, home, rng), false)
            };
            let old = d.pos;
            let limp = if i < n && now < self.reals[i].exposed { LIMP } else { 1. };
            d.pos = town.walk(old, mv * if run { RUN } else { SPEED } * limp * dt);
            d.moving = old.distance_squared(d.pos) > 0.0001;
            d.running = run && d.moving;
            if mv.length_squared() > 0.04 {
                d.face = mv.normalize();
            }
        }
        self.strikes(now, intents, &mut news);
        for i in 0..n {
            self.watch(i, now, dt, bell);
        }
        news
    }

    /// Все замахи такта сразу: двое могут стукнуть друг друга.
    fn strikes(&mut self, now: f32, intents: &Intents, news: &mut News) {
        if now < PEACE {
            return;
        }
        let n = self.reals.len();
        let hits: Vec<(usize, Option<usize>)> = (0..n)
            .filter(|&i| self.reals[i].out.is_none() && now >= self.reals[i].ready && intents.get(i).action)
            .map(|i| (i, self.target(i, now, intents.get(i).lag)))
            .collect();
        for &(i, target) in &hits {
            if target.is_none_or(|j| j >= n) {
                self.reals[i].ready = now + HIT_CD;
            }
            self.reals[i].odd += 1.6;
            self.dolls[i].swing = true;
            let Some(j) = target else {
                news.swings.push(self.dolls[i].pos);
                continue;
            };
            let toward = self.dolls[j].pos - self.dolls[i].pos;
            self.dolls[i].face = toward.normalize_or(self.dolls[i].face);
            if j >= n {
                self.dolls[j].down_until = now + DOWN;
                self.reals[i].exposed = now + EXPOSED;
                news.fooled.push(self.dolls[j].pos);
                continue;
            }
            self.reals[i].found += 1;
            if self.reals[j].out.is_none() {
                self.reals[j].out = Some(now);
                self.reals[j].fell = self.dolls[j].pos;
                self.dolls[j].gone = true;
                news.found.push(j);
            }
        }
    }

    /// Приметы живого: бежит, машет, дёргается, стоит посреди дороги, не пошёл на колокольчик.
    fn watch(&mut self, i: usize, now: f32, dt: f32, bell: Option<(usize, usize)>) {
        let d = &self.dolls[i];
        let r = &mut self.reals[i];
        r.odd = (r.odd - 0.25 * dt).max(0.);
        if d.running {
            r.odd += 2. * dt;
        }
        let dir = if d.moving { d.face } else { Vec2::ZERO };
        if dir.distance_squared(r.last) > 0.01 {
            if now - r.turned < 0.3 {
                r.odd += 0.3;
            }
            r.turned = now;
            r.last = dir;
        }
        r.still = if d.moving { 0. } else { r.still + dt };
        if r.still > 3. && self.town.spots.iter().all(|s| town::center(s.cell).distance_squared(d.pos) > 26. * 26.) {
            r.odd += 0.8 * dt;
        }
        if let Some((k, lot)) = bell
            && now > BELLS[k - 1] + 7.
            && !self.town.lots[lot].rect().inflate(3. * C).contains(d.pos)
        {
            r.odd += 0.35 * dt;
        }
        if now < r.exposed || now + EPS >= FINAL {
            r.odd = r.odd.max(6.);
        }
        r.odd = r.odd.min(8.);
    }

    /// Бот: ходит, как болванчик, присматривается, подкрадывается к подозрительному. И сам иногда прокалывается.
    fn bot(&mut self, i: usize, now: f32, skill: f32, rng: &mut GameRng) -> Intent {
        if self.reals[i].out.is_some() {
            return Intent::default();
        }
        let town = self.town.clone();
        let p = self.dolls[i].pos;
        let last = now + EPS >= FINAL;
        if now >= self.reals[i].bot.look_at {
            self.reals[i].bot.look_at = now + 0.3 + rng.range(0., 0.3);
            let doubt = if last { 0. } else { 4.4 - skill * 1.6 };
            let seen = (0..self.reals.len())
                .filter(|&j| j != i && self.reals[j].out.is_none() && (last || sees(p, self.dolls[j].pos)))
                .filter(|&j| self.reals[j].odd >= doubt)
                .min_by_key(|&j| self.dolls[j].pos.distance_squared(p).to_bits());
            if self.reals[i].bot.prey.is_none() || last {
                self.reals[i].bot.prey = seen.map(|j| (j, now + 7.));
            }
            // слабый бот хватает первого попавшегося
            if self.reals[i].bot.prey.is_none() && rng.chance((1. - skill) * 0.03) {
                let near: Vec<usize> =
                    (0..self.dolls.len()).filter(|&j| j != i && !self.dolls[j].gone && self.dolls[j].pos.distance_squared(p) < 60. * 60.).collect();
                self.reals[i].bot.prey = rng.pick(&near).map(|j| (j, now + 4.));
            }
        }
        if now >= self.reals[i].bot.slip_at {
            let b = &mut self.reals[i].bot;
            b.slip_at = now + rng.range(8., 18.) * (0.6 + skill);
            if rng.chance(0.55) {
                b.dash_until = now + rng.range(0.5, 1.3);
            } else {
                b.freeze_until = now + rng.range(3., 6.);
            }
        }
        // засветился — удирает и снова прячется
        if now < self.reals[i].exposed && !last {
            let b = &mut self.reals[i].bot;
            b.prey = None;
            b.freeze_until = 0.;
            b.dash_until = b.dash_until.max(now + 0.1);
        }
        if let Some((j, until)) = self.reals[i].bot.prey {
            let lost = self.dolls[j].gone || now >= until || now < self.dolls[j].down_until;
            if !lost {
                return self.hunt(i, j, now, skill, last, rng);
            }
            let b = &mut self.reals[i].bot;
            b.prey = None;
            b.strike_at = None;
            // после погони выжидает: кто спешит, того и находят
            b.look_at = now + if last { 0.2 } else { rng.range(3., 7.) };
            self.dolls[i].walker.next = None;
        }
        if now < self.reals[i].bot.freeze_until {
            return Intent::default();
        }
        let bell = self.bell(now);
        let run = now < self.reals[i].bot.dash_until;
        let mut walker = std::mem::take(&mut self.dolls[i].walker);
        if run {
            walker.wait = walker.wait.min(now);
        }
        let mv = walker.think(&town, p, now, bell, false, rng);
        self.dolls[i].walker = walker;
        Intent { mv, alt_held: run && mv != Vec2::ZERO, ..default() }
    }

    fn hunt(&mut self, i: usize, j: usize, now: f32, skill: f32, last: bool, rng: &mut GameRng) -> Intent {
        let (p, q) = (self.dolls[i].pos, self.dolls[j].pos);
        let near = p.distance_squared(q) < (REACH - 4.) * (REACH - 4.);
        let b = &mut self.reals[i].bot;
        let mut action = false;
        if near {
            let at = *b.strike_at.get_or_insert(now + 0.12 + (1. - skill) * rng.range(0.2, 0.7));
            action = now >= at && now >= self.reals[i].ready && now >= PEACE;
        } else {
            b.strike_at = None;
        }
        let b = &mut self.reals[i].bot;
        if now >= b.path_at {
            b.path_at = now + 0.3;
            b.path = self.town.field(&[town::cell(q)]);
            self.dolls[i].walker.next = None;
        }
        let path = std::mem::take(&mut self.reals[i].bot.path);
        let town = self.town.clone();
        // в одной клетке с добычей поле кончилось — прямо на неё
        let mv = match self.dolls[i].walker.follow(&town, &path, 0, p, now) {
            _ if near => eight(q - p),
            Some(d) => d,
            None => eight(q - p),
        };
        self.reals[i].bot.path = path;
        // бежит, только если добыча уже раскрыта: иначе выдаст себя
        let run = !near && (last || self.dolls[j].running || j < self.reals.len() && now < self.reals[j].exposed && skill > 0.5);
        Intent { mv, action, alt_held: run, ..default() }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), view::setup)
        .add_systems(OnExit(G), view::cleanup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, view::display).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(EachFrame, view::camera.run_if(super::on_screen(G)));
}

pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Yard>();
    view::sim_types(r);
}

fn bots(roster: Res<Roster>, skill: Res<BotSkill>, clock: Res<RoundClock>, mut yard: ResMut<Yard>, mut intents: ResMut<Intents>, mut rng: ResMut<GameRng>) {
    if yard.end.over() {
        return;
    }
    for i in roster.ids().filter(|&i| roster.players[i].is_bot) {
        let it = yard.bot(i, clock.elapsed, skill.get(i), &mut rng);
        intents.set(i, it);
    }
}

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    intents: Res<Intents>,
    roster: Res<Roster>,
    mut yard: ResMut<Yard>,
    mut rng: ResMut<GameRng>,
    mut hud: ResMut<HudLine>,
    mut sfx: MessageWriter<Sfx>,
    mut out: MessageWriter<RoundOver>,
) {
    if yard.end.due(&clock) {
        out.write(yard.result());
    }
    if yard.end.over() {
        return;
    }
    let (now, dt) = (clock.elapsed, time.delta_secs().min(0.1));
    let me = roster.me().unwrap_or(0);
    let news = if now + EPS < clock.limit { yard.advance(now, dt, &intents, &mut rng) } else { News::default() };
    let ear = yard.dolls[me].pos;
    if news.found.contains(&me) {
        sfx.write(Sfx::Fail);
    } else if !news.found.is_empty() {
        sfx.write(Sfx::Hit);
    } else if news.fooled.iter().any(|&p| sees(ear, p)) {
        sfx.write(Sfx::Thud);
    } else if news.swings.iter().any(|&p| sees(ear, p)) {
        sfx.write(Sfx::Whoosh);
    }
    if BELLS.iter().any(|&t| now + EPS >= t && now + EPS - dt < t) {
        sfx.write(Sfx::Beep);
    }
    if now + EPS >= FINAL && now + EPS - dt < FINAL {
        sfx.write(Sfx::Go);
    }
    // сколько осталось, видно по лицам под часами
    hud.0.clear();
    if yard.alive() <= 1 || now + EPS >= clock.limit {
        yard.end.mark(&clock);
    }
}

mod view {
    use super::*;
    use crate::{
        art::{self, Art, ArtLoader, CHARACTERS, HATS, Sheet},
        palette, ui,
    };
    use bevy::{image::ImageSampler, sprite::Anchor};

    /// Дом над двором: рисунок шириной в полдвора.
    const HOUSE: Vec2 = Vec2::new(HALF.x, HALF.x * 430. / 1536.);
    /// Сколько видно за краем двора.
    const RIM: f32 = 14.;
    const DARK: Color = Color::srgb(0.02, 0.055, 0.065);

    #[derive(Component, Clone)]
    pub(super) struct Mask(usize);
    /// Настоящий чушпан под маской.
    #[derive(Component, Clone)]
    pub(super) struct Face(usize);
    /// «!» и красный круг над раскрытым.
    #[derive(Component, Clone)]
    pub(super) struct Alarm(usize);
    /// Кольцо под настоящим — видит только призрак.
    #[derive(Component, Clone)]
    pub(super) struct Reveal(usize);
    /// Кого сейчас достанешь.
    #[derive(Component, Clone)]
    #[require(Rides)]
    pub(super) struct Aim;
    /// Свет площадки, куда зовёт колокольчик.
    #[derive(Component, Clone)]
    pub(super) struct Hot;
    /// Стрелка у края экрана: 0 — колокольчик, дальше — раскрытые.
    #[derive(Component, Clone)]
    pub(super) struct Pointer(usize);
    /// Лицо под часами.
    #[derive(Component, Clone)]
    pub(super) struct Portrait(usize);

    pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
        r.comp::<Mask>();
        r.comp::<Face>();
        r.comp::<Alarm>();
        r.comp::<Reveal>();
        r.comp::<Aim>();
        r.comp::<Hot>();
        r.comp::<Pointer>();
        r.comp::<Portrait>();
    }

    #[derive(Clone, Copy)]
    enum Page {
        Props,
        Street,
        Zelenka,
    }

    /// Рисунок предмета: лист, вырез в пикселях (x, y, ширина, высота) и ширина в мире.
    #[rustfmt::skip]
    fn pic(kind: Kind) -> (Page, [f32; 4], f32) {
        use Kind::*;
        use Page::*;
        match kind {
            Slide => (Props, [49., 20., 290., 226.], 42.),
            Swing => (Props, [421., 31., 321., 212.], 50.),
            Sandbox => (Props, [838., 18., 251., 225.], 40.),
            Carousel => (Props, [1218., 40., 256., 203.], 42.),
            Linen => (Props, [29., 303., 328., 173.], 64.),
            Domino => (Props, [440., 291., 272., 196.], 36.),
            Flowers => (Props, [831., 285., 256., 211.], 38.),
            Dovecote => (Props, [1269., 290., 152., 194.], 26.),
            Bread => (Props, [39., 522., 304., 219.], 54.),
            Stall => (Props, [400., 538., 353., 202.], 64.),
            News => (Props, [826., 530., 271., 212.], 42.),
            Kvass => (Props, [1193., 541., 286., 209.], 38.),
            Cabbage => (Props, [15., 816., 354., 177.], 62.),
            Greenhouse => (Props, [422., 795., 308., 202.], 56.),
            Carpet => (Props, [806., 798., 307., 200.], 38.),
            Tree => (Props, [1236., 802., 211., 190.], 42.),
            Lamp => (Street, [147., 453., 108., 269.], 18.),
            Bench => (Street, [421., 517., 310., 176.], 32.),
            Urn => (Street, [876., 505., 136., 187.], 12.),
            Hedge => (Street, [1142., 531., 376., 147.], 49.),
            Fence => (Street, [19., 812., 350., 154.], 49.),
            Tyres => (Street, [484., 754., 183., 229.], 16.),
            Hoop => (Street, [854., 733., 181., 283.], 28.),
            Transformer => (Street, [1204., 765., 265., 241.], 32.),
            Garages => (Zelenka, [10., 72., 367., 222.], 80.),
            Sedan => (Zelenka, [18., 359., 347., 182.], 60.),
            Van => (Zelenka, [789., 350., 352., 198.], 60.),
            Dumpsters => (Zelenka, [8., 606., 357., 169.], 62.),
            Crates => (Zelenka, [780., 619., 360., 151.], 48.),
            Container => (Zelenka, [391., 838., 368., 167.], 80.),
            Pipes => (Zelenka, [1157., 862., 377., 136.], 64.),
        }
    }

    /// Глубина по нижнему краю — та же, что у чушпанов (`YSort`).
    fn depth(y: f32) -> f32 {
        10. + (100. - y) * 0.01
    }

    fn glow_image(images: &mut Assets<Image>) -> Handle<Image> {
        const N: u32 = 96;
        let mut data = Vec::with_capacity((N * N * 4) as usize);
        for i in 0..N * N {
            let d = (Vec2::new((i % N) as f32, (i / N) as f32) + 0.5) * (2. / N as f32) - Vec2::ONE;
            data.extend([255, 255, 255, (255. * (1. - d.length_squared()).max(0.).powi(3)) as u8]);
        }
        let mut image = art::rgba_image(N, N, data);
        image.sampler = ImageSampler::linear();
        images.add(image)
    }

    fn soft(glow: &Handle<Image>, color: Color, size: Vec2) -> Sprite {
        Sprite { image: glow.clone(), color, custom_size: Some(size), ..default() }
    }

    fn cut(image: &Handle<Image>, x: f32, y: f32, w: f32, h: f32, size: Vec2) -> Sprite {
        // полпикселя внутрь: соседняя клетка не просвечивает по шву
        Sprite { image: image.clone(), rect: Some(Rect::new(x + 0.5, y + 0.5, x + w - 0.5, y + h - 0.5)), custom_size: Some(size), ..default() }
    }

    fn scenery(commands: &mut Commands, ld: &mut ArtLoader, glow: &Handle<Image>, town: &Town) {
        let scope = DespawnOnExit(G);
        let own = ld.load("dvoyniki-props.webp", true);
        let street = ld.load("dvoyniki-street.webp", true);
        let ground = ld.load("dvoyniki-ground.webp", true);
        let asphalt = ld.load("zelenka-asphalt.webp", true);
        let zelenka = ld.load("zelenka-props.webp", true);
        commands.spawn((Sprite::from_color(DARK, HALF * 2. + Vec2::splat(400.)), Transform::from_xyz(0., 0., 0.), scope.clone()));
        // асфальт улиц: четыре отражённых куска, шва не видно
        let tile = HALF + Vec2::new(RIM, RIM);
        for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
            let sprite = Sprite { image: asphalt.clone(), custom_size: Some(tile), flip_x: x > 0., flip_y: y > 0., ..default() };
            commands.spawn((sprite, Transform::from_xyz(x * tile.x, y * tile.y, 0.05), scope.clone()));
        }
        for lot in &town.lots {
            let rect = lot.rect().inflate(5.);
            let (mid, size) = (rect.center(), rect.size());
            let quarter = match lot.theme {
                Theme::Playground | Theme::Sport => Some((0., 0.)),
                Theme::Laundry | Theme::Square => Some((768., 0.)),
                Theme::Market => Some((0., 512.)),
                Theme::Garden => Some((768., 512.)),
                Theme::Parking | Theme::Dump => None,
            };
            // бордюр светлым кантом: участок читается сразу
            commands.spawn((Sprite::from_color(DARK.with_alpha(0.8), size + 5.), Transform::from_xyz(mid.x, mid.y - 1., 0.1), scope.clone()));
            commands.spawn((Sprite::from_color(Color::srgb(0.36, 0.42, 0.42), size + 2.5), Transform::from_xyz(mid.x, mid.y, 0.12), scope.clone()));
            let sprite = match quarter {
                Some((x, y)) => cut(&ground, x, y, (size.x * 2.7).min(768.), (size.y * 2.7).min(512.), size),
                None => Sprite { color: Color::srgb(0.62, 0.68, 0.72), ..cut(&asphalt, 60., 60., size.x * 3., size.y * 3., size) },
            };
            commands.spawn((sprite, Transform::from_xyz(mid.x, mid.y, 0.15), scope.clone()));
            if lot.theme == Theme::Sport {
                let line = palette::CREAM.with_alpha(0.28);
                let field = rect.inflate(-9.);
                let (c, s) = (field.center(), field.size());
                for (at, size) in [
                    (Vec2::new(c.x, field.min.y), Vec2::new(s.x, 1.2)),
                    (Vec2::new(c.x, field.max.y), Vec2::new(s.x, 1.2)),
                    (Vec2::new(field.min.x, c.y), Vec2::new(1.2, s.y)),
                    (Vec2::new(field.max.x, c.y), Vec2::new(1.2, s.y)),
                    (c, Vec2::new(1.2, s.y)),
                ] {
                    commands.spawn((Sprite::from_color(line, size), Transform::from_translation(at.extend(0.2)), scope.clone()));
                }
            }
        }
        for p in &town.props {
            let (page, [x, y, w, h], wide) = pic(p.kind);
            let image = match page {
                Page::Props => &own,
                Page::Street => &street,
                Page::Zelenka => &zelenka,
            };
            let size = Vec2::new(wide, wide * h / w);
            let foot = p.kind.foot();
            let base = Vec2::new(foot.0 as f32, foot.1 as f32) * C;
            commands.spawn((
                soft(glow, Color::BLACK.with_alpha(0.62), base * Vec2::new(1.5, 1.7)),
                Transform::from_xyz(p.at.x, p.at.y + base.y * 0.4, 1.),
                scope.clone(),
            ));
            let light = match p.kind {
                Kind::Lamp => Some((Vec2::new(130., 95.), 0.2)),
                Kind::Bread | Kind::News | Kind::Stall => Some((Vec2::new(110., 70.), 0.18)),
                Kind::Greenhouse => Some((Vec2::new(110., 80.), 0.13)),
                _ => None,
            };
            if let Some((size, alpha)) = light {
                commands.spawn((soft(glow, palette::AMBER.with_alpha(alpha), size), Transform::from_xyz(p.at.x, p.at.y - 4., 1.1), scope.clone()));
            }
            commands.spawn((cut(image, x, y, w, h, size), Anchor::BOTTOM_CENTER, Transform::from_xyz(p.at.x, p.at.y, depth(p.at.y + 4.)), scope.clone()));
        }
        // дом с подъездами сверху, свет из дверей
        for side in [-0.5, 0.5] {
            let sprite = cut(&street, 0., 9., 1536., 430., HOUSE);
            commands.spawn((sprite, Anchor::BOTTOM_CENTER, Transform::from_xyz(side * HOUSE.x, HALF.y - 3., depth(HALF.y)), scope.clone()));
        }
        for &x in &town::DOORS {
            let p = town::center((x, town::GH - 1));
            commands.spawn((soft(glow, palette::AMBER.with_alpha(0.3), Vec2::new(64., 60.)), Transform::from_xyz(p.x, p.y, 1.1), scope.clone()));
        }
        // снизу забор с калитками, по бокам — деревья в темноте
        for k in 0..town::GW {
            let x = town::center((k, 0)).x;
            if k % 3 == 0 && town::GATES.iter().all(|&g| (g - k - 1).abs() > 2) {
                let sprite = cut(&street, 19., 812., 350., 154., Vec2::new(49., 21.6));
                commands.spawn((sprite, Anchor::BOTTOM_CENTER, Transform::from_xyz(x + C, -HALF.y - 12., depth(-HALF.y - 9.)), scope.clone()));
            }
        }
        for &x in &town::GATES {
            let p = town::center((x, 0));
            commands.spawn((soft(glow, palette::AMBER.with_alpha(0.3), Vec2::new(70., 60.)), Transform::from_xyz(p.x, p.y - 6., 1.1), scope.clone()));
        }
        for k in 0..9 {
            for side in [-1., 1.] {
                let y = HALF.y - 20. - k as f32 * 49. - if side > 0. { 20. } else { 0. };
                let sprite = Sprite { color: Color::srgb(0.6, 0.66, 0.7), ..cut(&own, 1236., 802., 211., 190., Vec2::new(54., 48.6)) };
                commands.spawn((sprite, Anchor::BOTTOM_CENTER, Transform::from_xyz(side * (HALF.x + 12.), y, depth(y)), scope.clone()));
            }
        }
    }

    pub(super) fn setup(
        mut commands: Commands,
        roster: Res<Roster>,
        art: Res<Art>,
        mut ld: ResMut<ArtLoader>,
        mut images: ResMut<Assets<Image>>,
        mut rng: ResMut<GameRng>,
    ) {
        let yard = Yard::new(roster.len(), &mut rng);
        let glow = &glow_image(&mut images);
        scenery(&mut commands, &mut ld, glow, &yard.town);
        // маска одна на всех, каждый раунд другая
        let (character, hat) = (rng.int(0, CHARACTERS.len() as i32) as usize, rng.int(1, HATS.len() as i32) as usize);
        let me = roster.me().unwrap_or(0);
        for (k, d) in yard.dolls.iter().enumerate() {
            let real = k < roster.len();
            let id = if real { k } else { CROWD_ID + k };
            let e = spawn_critter_look(&mut commands, &art, character, hat, 0, Some((id, Color::WHITE)), d.pos);
            commands.entity(e).insert((Mask(k), Disguised, DespawnOnExit(G)));
            if real {
                commands.entity(e).with_children(|c| {
                    c.spawn((Alarm(k), soft(glow, palette::RED.with_alpha(0.55), Vec2::new(52., 40.)), Transform::from_xyz(0., 5., -3.), Visibility::Hidden));
                    c.spawn((Alarm(k), art.prop(Sheet::Signals, 7, 15.), Transform::from_xyz(if k == me { 13. } else { 0. }, 29., 2.), Visibility::Hidden));
                    let ring = Sprite { image: art.ring_hd.clone(), color: roster.players[k].color, custom_size: Some(Vec2::new(22., 11.)), ..default() };
                    c.spawn((Reveal(k), ring, Transform::from_xyz(0., 1., -0.3), Visibility::Hidden));
                });
                let p = &roster.players[k];
                let e = spawn_critter_look(&mut commands, &art, p.character, p.hat, p.mess, None, d.pos);
                commands.entity(e).insert((Face(k), DespawnOnExit(G))).entry::<Critter>().and_modify(|mut c| c.anim = Anim::Hidden);
            }
        }
        let ring = Sprite { image: art.ring_hd.clone(), color: palette::CREAM.with_alpha(0.75), custom_size: Some(Vec2::new(20., 10.)), ..default() };
        commands.spawn((Aim, ring, Transform::from_xyz(0., 0., 2.), Visibility::Hidden, DespawnOnExit(G)));
        commands
            .spawn((Hot, soft(glow, palette::LAMP.with_alpha(0.26), Vec2::new(340., 260.)), Transform::from_xyz(0., 0., 1.2), Visibility::Hidden, DespawnOnExit(G)))
            .with_child((art.prop(Sheet::Signals, 10, 26.), Transform::from_xyz(0., 0., 30.)));
        for k in 0..6 {
            let arrow = Sprite { color: if k == 0 { palette::LAMP } else { palette::RED }, ..art.prop(Sheet::Signals, 8, 13.) };
            commands.spawn((Pointer(k), arrow, Transform::from_xyz(0., 0., 55.), Visibility::Hidden, DespawnOnExit(G)));
        }
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(80.),
                    width: Val::Percent(100.),
                    justify_content: JustifyContent::Center,
                    ..ui::hbox(6.)
                },
                DespawnOnExit(G),
            ))
            .with_children(|c| {
                for (i, p) in roster.players.iter().enumerate() {
                    c.spawn((Portrait(i), art.face(p.character), Node { width: Val::Px(34.), height: Val::Px(34.), ..default() }, Outline::new(Val::Px(2.), Val::ZERO, p.color)))
                        .with_children(|c| {
                            // найденного перечёркивает череп
                            let at = Node { position_type: PositionType::Absolute, width: Val::Px(22.), height: Val::Px(22.), left: Val::Px(6.), top: Val::Px(6.), ..default() };
                            c.spawn((Portrait(i), ui::Ico(ui::Icon::Skull, ui::T_RED), at, Visibility::Hidden));
                        });
                }
            });
        commands.insert_resource(yard);
    }

    pub(super) fn cleanup(mut commands: Commands, mut cameras: Query<&mut Transform, With<Camera2d>>) {
        for mut t in &mut cameras {
            t.translation.x = 0.;
            t.translation.y = 0.;
        }
        commands.remove_resource::<Yard>();
    }

    type Shown<'w, 's, M> = Query<'w, 's, (&'static M, &'static mut Visibility), (Without<Aim>, Without<Hot>)>;

    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    pub(super) fn display(
        clock: Res<RoundClock>,
        yard: Res<Yard>,
        roster: Res<Roster>,
        mut masks: Query<(&Mask, &mut Critter, &mut Transform, &Children), Without<Face>>,
        mut faces: Query<(&Face, &mut Critter, &mut Transform), Without<Mask>>,
        mut sprites: Query<&mut Sprite, Or<(With<CritterBody>, With<CritterHat>)>>,
        mut alarms: Shown<Alarm>,
        mut reveals: Query<(&Reveal, &mut Visibility), (Without<Alarm>, Without<Aim>, Without<Hot>)>,
        intents: Res<Intents>,
        mut aim: Query<(&mut Transform, &mut Visibility, &mut Rides), (With<Aim>, Without<Critter>, Without<Hot>)>,
        mut hot: Query<(&mut Transform, &mut Visibility), (With<Hot>, Without<Critter>, Without<Aim>)>,
        mut portraits: Query<(&Portrait, Option<&mut ImageNode>, &mut Visibility, Has<ui::Ico>), (Without<Alarm>, Without<Reveal>, Without<Aim>, Without<Hot>)>,
    ) {
        let me = roster.me().unwrap_or(0);
        let now = clock.elapsed;
        let over = yard.end.over();
        let ghost = yard.reals[me].out.is_some();
        for (&Mask(k), mut c, mut t, kids) in &mut masks {
            let d = &yard.dolls[k];
            let out = yard.reals.get(k).is_some_and(|r| r.out.is_some());
            t.translation.x = d.pos.x;
            t.translation.y = d.pos.y;
            if d.moving && d.face.x.abs() > 0.1 {
                c.facing_left = d.face.x < 0.;
            }
            if d.swing {
                c.shove(d.face);
            }
            c.anim = if out && k == me && !over {
                // свой призрак видит только сам игрок
                if d.moving { Anim::Run } else { Anim::Idle }
            } else if d.gone || (over && k < yard.reals.len()) {
                Anim::Hidden
            } else if now < d.down_until {
                Anim::Fail
            } else if d.moving && !over {
                Anim::Run
            } else {
                Anim::Idle
            };
            if out && k == me {
                for kid in kids {
                    if let Ok(mut s) = sprites.get_mut(*kid) {
                        s.color = Color::srgba(0.7, 1., 1., 0.4);
                    }
                }
            }
        }
        for (&Face(k), mut c, mut t) in &mut faces {
            let r = &yard.reals[k];
            let p = if r.out.is_some() { r.fell } else { yard.dolls[k].pos };
            t.translation.x = p.x;
            t.translation.y = p.y;
            c.facing_left = yard.dolls[k].face.x < 0.;
            // маска слетает, когда нашли и когда всё кончилось
            c.anim = match (r.out, over) {
                (Some(_), _) => Anim::Fail,
                (None, true) => Anim::Win,
                (None, false) => Anim::Hidden,
            };
        }
        let set = |v: &mut Mut<Visibility>, on: bool| {
            v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        };
        for (&Alarm(k), mut v) in &mut alarms {
            set(&mut v, yard.exposed(k, now));
        }
        for (&Reveal(k), mut v) in &mut reveals {
            set(&mut v, ghost && k != me && yard.reals[k].out.is_none());
        }
        for (mut t, mut v, mut on) in &mut aim {
            let target = (!ghost && !over && now >= PEACE && now >= yard.reals[me].ready).then(|| yard.target(me, now, intents.get(me).lag)).flatten();
            set(&mut v, target.is_some());
            if let Some(j) = target {
                t.translation = (yard.dolls[j].pos + Vec2::Y).extend(2.);
                on.0 = Some((if j < yard.reals.len() { j } else { CROWD_ID + j }, Vec2::Y));
            }
        }
        for (mut t, mut v) in &mut hot {
            let bell = yard.bell(now).filter(|_| !over);
            set(&mut v, bell.is_some());
            if let Some((_, lot)) = bell {
                t.translation = yard.town.lots[lot].rect().center().extend(1.2);
            }
        }
        for (&Portrait(k), image, mut v, skull) in &mut portraits {
            let out = yard.reals[k].out.is_some();
            if skull {
                set(&mut v, out);
            } else if let Some(mut image) = image {
                let color = if out { Color::srgba(0.4, 0.4, 0.45, 0.6) } else { Color::WHITE };
                if image.color != color {
                    image.color = color;
                }
            }
        }
    }

    #[allow(clippy::type_complexity)]
    pub(super) fn camera(
        clock: Res<RoundClock>,
        roster: Res<Roster>,
        yard: Res<Yard>,
        masks: Query<(&Mask, &Transform), Without<Camera2d>>,
        mut cameras: Query<&mut Transform, With<Camera2d>>,
        mut pointers: Query<(&Pointer, &mut Transform, &mut Visibility), (Without<Camera2d>, Without<Mask>)>,
    ) {
        let me = roster.me().unwrap_or(0);
        let Some((_, tf)) = masks.iter().find(|(m, _)| m.0 == me) else { return };
        let screen = Vec2::new(HALF_W, HALF_H);
        let (min, max) = (-HALF - RIM + screen, HALF + Vec2::new(RIM, HOUSE.y - 6.) - screen);
        let center = (tf.translation.truncate() + Vec2::Y * 8.).clamp(min, max);
        for mut t in &mut cameras {
            t.translation = center.extend(t.translation.z);
        }
        let now = clock.elapsed;
        let mut to: Vec<Option<Vec2>> = vec![yard.bell(now).map(|(_, lot)| yard.town.lots[lot].rect().center())];
        to.extend((0..yard.reals.len()).filter(|&i| i != me && yard.exposed(i, now)).map(|i| Some(yard.dolls[i].pos)));
        for (&Pointer(k), mut t, mut v) in &mut pointers {
            let far = to.get(k).copied().flatten().map(|p| p - center).filter(|d| !yard.end.over() && (d.x.abs() > HALF_W || d.y.abs() > HALF_H));
            v.set_if_neq(if far.is_some() { Visibility::Inherited } else { Visibility::Hidden });
            if let Some(d) = far {
                // на границу экрана, чуть внутрь
                // сверху ниже часов и лиц, снизу выше подсказок
                let edge = screen - Vec2::new(12., if d.y > 0. { 38. } else { 22. });
                let k = (edge / d.abs().max(Vec2::splat(0.01))).min_element();
                t.translation = (center + d * k).extend(55.);
                t.rotation = Quat::from_rotation_z(d.to_angle());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    const DT: f32 = 1. / 60.;

    fn rng(seed: u64) -> GameRng {
        GameRng(rand::rngs::StdRng::seed_from_u64(seed))
    }

    /// Раунд одних ботов. Возвращает двор и время конца.
    fn play(n: usize, seed: u64) -> (Yard, f32) {
        let mut rng = rng(seed);
        let mut y = Yard::new(n, &mut rng);
        let mut intents = Intents::default();
        let mut now = 0.;
        while now < 60. && y.alive() > 1 {
            now += DT;
            for i in 0..n {
                let it = y.bot(i, now, 0.35 + 0.5 * i as f32 / n as f32, &mut rng);
                intents.set(i, it);
            }
            y.advance(now, DT, &intents, &mut rng);
        }
        (y, now)
    }

    fn hit(i: usize) -> Intents {
        let mut it = Intents::default();
        it.set(i, Intent { action: true, ..default() });
        it
    }

    #[test]
    fn striking_real_and_fake() {
        let mut rng = rng(1);
        let mut y = Yard::new(3, &mut rng);
        for (k, d) in y.dolls.iter_mut().enumerate() {
            d.gone = k > 3;
        }
        let at = town::center(y.town.spots[0].cell);
        for (k, dx) in [0., 6., 200., 12.].into_iter().enumerate() {
            y.dolls[k].pos = at + Vec2::X * dx;
            y.dolls[k].face = Vec2::X;
        }
        let mut news = News::default();
        // первые секунды мирные
        y.strikes(PEACE - 0.1, &hit(0), &mut news);
        assert!(news.found.is_empty() && y.reals[0].ready == 0.);
        // ближний — настоящий: выбыл, «!» нет
        y.strikes(5., &hit(0), &mut news);
        assert_eq!((news.found.as_slice(), y.reals[0].found, y.alive()), (&[1][..], 1, 2));
        assert!(!y.exposed(0, 5.));
        // за верный удар штрафа нет
        assert_eq!(y.reals[0].ready, 0.);
        // болванчик: лежит и встанет, обидчик ждёт, и над ним «!»
        y.strikes(7., &hit(0), &mut news);
        assert_eq!(y.reals[0].ready, 7. + HIT_CD);
        assert_eq!(y.dolls[3].down_until, 7. + DOWN);
        assert!(y.exposed(0, 7. + EXPOSED - 0.1) && !y.exposed(0, 7. + EXPOSED + 0.1));
        assert_eq!(y.result().places, [0, 2, 1]);
        assert!(y.exposed(2, FINAL));
        // пока горит «!», он на пятую часть медленнее
        let mut step = |now: f32| {
            y.dolls[0].pos = at;
            let mut go = Intents::default();
            go.set(0, Intent { mv: Vec2::X, ..default() });
            y.advance(now, 0.01, &go, &mut rng);
            y.dolls[0].pos.x - at.x
        };
        let (slow, usual) = (step(7.1), step(7. + EXPOSED + 0.1));
        assert!((slow / usual - LIMP).abs() < 0.01, "{slow} {usual}");
    }

    #[test]
    fn two_can_find_each_other() {
        let mut y = Yard::new(2, &mut rng(4));
        for d in &mut y.dolls[2..] {
            d.gone = true;
        }
        let at = town::center(y.town.spots[0].cell);
        (y.dolls[0].pos, y.dolls[1].pos) = (at, at + Vec2::X * 5.);
        let mut both = hit(0);
        both.set(1, Intent { action: true, ..default() });
        y.strikes(8., &both, &mut News::default());
        assert_eq!(y.alive(), 0);
        assert_eq!(y.result().places, [0, 0]);
    }

    #[test]
    fn crowd_gathers_then_goes_home() {
        for seed in 0..12 {
            let mut rng = rng(seed);
            let mut y = Yard::new(2, &mut rng);
            let mut now = 0.;
            let mut came = 0;
            while now < FINAL {
                now += DT;
                y.advance(now, DT, &Intents::default(), &mut rng);
                if (now - BELLS[0] - GATHER + 0.5).abs() < DT * 0.5 {
                    let hot = y.town.lots[y.hot[0]].rect().inflate(2.5 * C);
                    came = y.dolls[2..].iter().filter(|d| hot.contains(d.pos)).count();
                }
            }
            assert!(came * 5 > (y.dolls.len() - 2) * 2, "{seed}: на площадку пришли {came}");
            let late = y.dolls[2..].iter().filter(|d| !d.gone).count();
            assert!(late <= 2, "{seed}: к финалу не ушли {late}");
        }
    }

    #[test]
    fn dummies_never_look_alive() {
        // болванчик в роли игрока: по приметам бота его не поймать
        let mut rng = rng(9);
        let mut y = Yard::new(6, &mut rng);
        let (mut now, mut worst) = (0., 0f32);
        let mut intents = Intents::default();
        while now < 45. {
            now += DT;
            let bell = y.bell(now);
            for i in 0..6 {
                let town = y.town.clone();
                let d = &mut y.dolls[i];
                let mv = d.walker.think(&town, d.pos, now, bell, false, &mut rng);
                intents.set(i, Intent { mv, ..default() });
            }
            y.advance(now, DT, &intents, &mut rng);
            worst = y.reals.iter().fold(worst, |w, r| w.max(r.odd));
        }
        assert!(worst < 2.6, "болванчик подозрителен на {worst}");
    }

    #[test]
    fn bot_rounds_end_and_repeat() {
        let (mut early, mut total) = (0., 0.);
        for n in [2, 3, 5, 8, 10] {
            for seed in 0..12 {
                let (y, t) = play(n, seed);
                assert_eq!(y.result().places, play(n, seed).0.result().places);
                let outs: Vec<i32> = y.reals.iter().filter_map(|r| r.out).map(|t| t as i32).collect();
                println!("{n} {seed}: {t:.0} с, живых {}, выбыли {outs:?}", y.alive());
                early += outs.iter().filter(|&&t| t < 15).count() as f32;
                total += outs.len() as f32;
                assert!(y.alive() < n, "{n}/{seed}: никого не нашли");
            }
        }
        assert!(early / total < 0.35, "слишком многих находят сразу: {early} из {total}");
    }
}
