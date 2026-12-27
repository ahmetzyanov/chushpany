//! «На крыльях». Вперёд по проспекту +Y, вверх +Z. Кольца и стены общие для физики и картинки.
use bevy::prelude::*;
use std::sync::Arc;

use super::{Game, playing};
use crate::{
    audio::Sfx,
    common::*,
    flow::{HudLine, MatchState},
};

#[path = "glide_view.rs"]
pub(crate) mod view;

const G: Game = Game::Glide;
const STEP: f32 = 1. / 120.;
const GAP: f32 = 440.;
const DROP: f32 = 58.;
const RADIUS: f32 = 88.;
const CRUISE: f32 = 202.;
const CROSS: f32 = 163.;
const LIFT: f32 = 116.;

#[derive(Clone, Copy)]
struct Tower {
    base: Vec3,
    floors: usize,
}

impl Tower {
    const PANELS: usize = 5;
    const DEPTH: f32 = 104.;

    fn roof(self) -> Vec3 {
        self.base + Vec3::Z * (31.2 + 33.05 * self.floors as f32)
    }

    fn hits(self, p: Vec3) -> bool {
        let d = (p - self.base).abs();
        d.x < Self::PANELS as f32 * 20. + 6. && d.y < Self::DEPTH * 0.5 + 6. && p.z < self.roof().z + 6.
    }
}

struct Gate {
    at: Vec3,
    tower: Tower,
}

// Шестёрки стыкуются над серединой проспекта. Меняются и виражи, и перепады высоты.
fn course(repeats: usize, variant: usize) -> Vec<Gate> {
    const STREETS: [[(i16, i16); 6]; 3] = [
        [(0, 0), (146, -64), (90, 56), (-98, 110), (-164, -18), (0, 0)],
        [(-155, 48), (28, -56), (178, -108), (8, 42), (-158, 12), (0, 0)],
        [(124, -28), (180, 104), (-20, 15), (-172, -99), (-88, 28), (0, 0)],
    ];
    let mut gates = Vec::new();
    for section in variant..variant + repeats.max(1) {
        let mirror = if section % 2 == 0 { 1. } else { -1. };
        for (x, z) in STREETS[section % 3] {
            let n = (gates.len() + 1) as f32;
            let at = Vec3::new(mirror * x as f32, n * GAP, z as f32 - n * DROP);
            // Торец дома заходит на прямую от старта, оставляя запас для разворота за кольцом.
            let side = if x == 0 { mirror } else { -at.x.signum() };
            let base = Vec3::new(at.x + side * 247., at.y, -425. - n * DROP);
            gates.push(Gate { at, tower: Tower { base, floors: 17 + (gates.len() + section) % 4 } });
        }
    }
    gates
}

#[derive(Clone, Default)]
struct Pilot {
    remainder: f32,
    pos: Vec3,
    vel: Vec3,
    passed: usize,
    best: f32,
    finish: Option<f32>,
    resets: usize,
    boost: f32,
}

impl Pilot {
    fn launch(&mut self, gates: &[Gate], i: usize) {
        let offset = i.div_ceil(2) as f32 * if i % 2 == 0 { -14. } else { 14. };
        self.pos = if self.passed == 0 { Vec3::X * offset } else { gates[self.passed - 1].at };
        self.vel = Vec3::new(0., CRUISE, -CRUISE * DROP / GAP);
        self.boost = 0.;
    }

    fn reset(&mut self, gates: &[Gate], i: usize) {
        self.resets += 1;
        self.launch(gates, i);
    }

    // Темп меняет количество шагов, а не физику полёта или чувствительность руля.
    fn advance(&mut self, gates: &[Gate], i: usize, mv: Vec2, pace: f32, now: f32, dt: f32) {
        self.remainder += dt * pace;
        while self.remainder >= STEP && self.finish.is_none() {
            self.remainder -= STEP;
            self.step(gates, i, mv, now - self.remainder / pace);
        }
    }

    fn step(&mut self, gates: &[Gate], i: usize, mv: Vec2, now: f32) {
        let Some(gate) = gates.get(self.passed) else { return };
        // Скорость отклика одна на клавишах, мыши и стике. В пикировании набираем ход,
        // на подъёме тратим его. Бонус за точное попадание в центр постепенно затухает.
        self.boost = (self.boost - 38. * STEP).max(0.);
        self.vel.x += (mv.x * CROSS - self.vel.x) * (5. * STEP);
        self.vel.z += (mv.y * LIFT - self.vel.y * DROP / GAP - self.vel.z) * (5. * STEP);
        let target = CRUISE - (self.vel.z + CRUISE * DROP / GAP) * 0.48 + self.boost;
        self.vel.y += (target - self.vel.y) * (2. * STEP);
        let from = self.pos;
        self.pos += self.vel * STEP;
        let p = self.pos;
        let height = p.z + p.y * DROP / GAP;
        if p.x.abs() > 362. || height.abs() > 255. || gates[self.passed.saturating_sub(1)..=self.passed].iter().any(|g| g.tower.hits(p)) {
            self.reset(gates, i);
            return;
        }
        if p.y >= gate.at.y {
            // Пересечение плоскости, даже если на этом кадре уже пролетели обод.
            let k = (gate.at.y - from.y) / (p.y - from.y);
            let miss = from.lerp(p, k).distance(gate.at);
            if miss > RADIUS {
                self.reset(gates, i);
                return;
            }
            self.passed += 1;
            self.boost = 65. * (1. - miss / RADIUS);
            if self.passed == gates.len() {
                self.finish = Some(now - STEP * (1. - k));
            }
        }
        self.best = self.best.max(p.y);
    }

    fn score(&self, length: f32, limit: f32) -> f32 {
        self.finish.map_or(self.best - length, |t| 1. + limit - t)
    }
}

#[derive(Resource, Clone)]
struct Race {
    gates: Arc<[Gate]>,
    pilots: Vec<Pilot>,
    sent: bool,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(crate::flow::AppState::View), view::preload)
        .add_systems(OnEnter(G), (setup, view::setup, view::start).chain())
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, logic.in_set(GameSet::Logic).run_if(playing(G)));
    super::yard::plugin::<Race, _>(app, view::paint);
}

fn setup(mut commands: Commands, roster: Res<Roster>, state: Res<MatchState>) {
    let gates = course(state.repeats, state.round);
    let mut pilots = vec![Pilot::default(); roster.len()];
    for (i, p) in pilots.iter_mut().enumerate() {
        p.launch(&gates, i);
    }
    commands.insert_resource(Race { gates: gates.into(), pilots, sent: false });
}

fn steer(p: &Pilot, gates: &[Gate], i: usize, skill: f32) -> Vec2 {
    let Some(gate) = gates.get(p.passed) else { return Vec2::ZERO };
    // У каждого бота своя линия через кольцо. Учитываем инерцию при смене виража.
    let angle = i as f32 * 2.4 + p.passed as f32 * 1.7;
    let aim = Vec2::new(angle.cos_x(), angle.sin_x()) * (9. + (1. - skill) * 48. + (i * 7 % 19) as f32);
    let d = gate.at - p.pos;
    let t = (d.y / p.vel.y).max(0.18);
    let delta = Vec2::new(d.x, d.z + d.y * DROP / GAP) + aim;
    let drift = Vec2::new(p.vel.x, p.vel.z + p.vel.y * DROP / GAP);
    ((delta - drift * 0.16) / ((t - 0.22).max(0.16) * Vec2::new(CROSS, LIFT))).clamp_length_max(1.)
}

fn bots(race: Res<Race>, roster: Res<Roster>, skill: Res<BotSkill>, mut intents: ResMut<Intents>) {
    for i in roster.ids().filter(|&i| roster.players[i].is_bot) {
        intents.set(i, Intent { mv: steer(&race.pilots[i], &race.gates, i, skill.get(i)), ..default() });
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
    let prev = race.pilots[me].clone();
    for (i, p) in race.pilots.iter_mut().enumerate() {
        if p.finish.is_none() && intents.get(i).reload {
            p.reset(&race.gates, i);
        }
        p.advance(&race.gates, i, intents.get(i).mv, effects.of(i).pace(), clock.elapsed, time.delta_secs());
    }
    for (mut tf, mut c) in &mut critters {
        let p = &race.pilots[c.player];
        tf.translation = p.pos;
        c.anim = if p.finish.is_some() { Anim::Hidden } else { Anim::Idle };
    }
    let p = &race.pilots[me];
    if p.finish != prev.finish {
        sfx.write(Sfx::Win);
    } else if p.resets != prev.resets {
        sfx.write(Sfx::Slip);
    } else if p.passed != prev.passed {
        sfx.write(Sfx::Whoosh);
    }
    hud.0 = match p.finish {
        Some(t) => format!("Финиш   {t:.2} с"),
        None => format!("Кольца   {} / {}\n{:.0} u/s", p.passed, race.gates.len(), p.vel.length() * effects.of(me).pace() * 4.),
    };
    if clock.time_up() || race.pilots.iter().all(|p| p.finish.is_some()) {
        race.sent = true;
        let length = race.gates.last().unwrap().at.y;
        let scores: Vec<_> = race.pilots.iter().map(|p| p.score(length, clock.limit)).collect();
        let mut result = RoundOver::from_scores(&scores);
        result.note = race.pilots.iter().filter_map(|p| p.finish).reduce(f32::min).map(|t| format!("Лучшее время — {t:.2} с"));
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
    fn all_lines_clear_the_towers_and_finish_in_time() {
        for variant in 0..6 {
            for repeats in [1, 3, 9] {
                let gates = course(repeats, variant);
                assert_eq!(gates.len(), 6 * repeats);
                for i in 0..10 {
                    let mut p = Pilot::default();
                    p.launch(&gates, i);
                    for tick in 0..(G.info().limit * repeats as f32 * 60.) as usize {
                        let mv = steer(&p, &gates, i, 0.25);
                        for j in 1..=2 {
                            p.step(&gates, i, mv, (tick * 2 + j) as f32 * STEP);
                        }
                        assert_eq!(p.resets, 0, "трасса {variant}, игрок {i}, кольцо {}", p.passed + 1);
                        if p.finish.is_some() {
                            break;
                        }
                    }
                    assert_eq!(p.passed, gates.len());
                    assert!(p.finish.is_some());
                }
            }
        }
    }

    #[test]
    fn keyboard_can_clear_every_section() {
        // Дискретные клавиши и реакция раз в десятую секунды, без мыши.
        for variant in 0..6 {
            let gates = course(1, variant);
            let mut p = Pilot::default();
            p.launch(&gates, 0);
            for tick in 0..320 {
                if p.finish.is_some() {
                    break;
                }
                let d = gates[p.passed].at - p.pos;
                let x = d.x - p.vel.x * 0.23;
                let z = d.z + d.y * DROP / GAP - (p.vel.z + p.vel.y * DROP / GAP) * 0.23;
                let key = |a: f32| if a.abs() > 10. { a.signum() } else { 0. };
                let mv = Vec2::new(key(x), key(z)).clamp_length_max(1.);
                for j in 1..=12 {
                    p.step(&gates, 0, mv, (tick * 12 + j) as f32 * STEP);
                }
            }
            assert!(p.finish.is_some() && p.resets == 0, "маршрут {variant}, кольцо {}", p.passed);
        }
    }

    #[test]
    fn speed_items_change_flight_time_without_changing_the_course() {
        let dt = 1. / 60.;
        for v in 0..6 {
            let gates = course(1, v);
            let [normal, fast, slow] = [1., 1.25, 0.7].map(|rate| {
                let mut p = Pilot::default();
                p.launch(&gates, 0);
                for tick in 1..=1920 {
                    let now = tick as f32 * dt;
                    let pace = if rate < 1. && now >= 5. { 1. } else { rate };
                    p.advance(&gates, 0, steer(&p, &gates, 0, 0.6), pace, now, dt);
                    if p.finish.is_some() { break; }
                }
                assert_eq!(p.resets, 0);
                p.finish.unwrap()
            });
            assert!((fast * 1.25 - normal).abs() < 0.1);
            assert!((slow - normal - 1.5).abs() < 0.1);
        }
    }

    #[test]
    fn only_a_crossing_inside_the_next_ring_counts() {
        let gates = course(1, 0);
        let mut p = Pilot::default();
        p.launch(&gates, 0);
        let through = |offset: f32| {
            let mut p = p.clone();
            p.pos = gates[0].at + Vec3::new(-offset, -0.4, 0.);
            p.step(&gates, 0, Vec2::ZERO, 1.);
            p
        };
        let miss = through(RADIUS + 1.);
        assert_eq!((miss.passed, miss.resets, miss.pos), (0, 1, Vec3::ZERO));
        let edge = through(RADIUS - 1.);
        let mut center = through(0.);
        assert_eq!((edge.passed, center.passed), (1, 1));
        assert!(center.boost > edge.boost);
        let best = center.best;
        center.pos = gates[1].tower.roof() - Vec3::Z * 25.;
        center.step(&gates, 0, Vec2::ZERO, 3.);
        assert_eq!((center.resets, center.passed, center.pos, center.best), (1, 1, gates[0].at, best));
    }

    #[test]
    fn diving_trades_height_for_speed_and_finishing_beats_distance() {
        let gates = course(1, 0);
        let mut dive = Pilot::default();
        dive.launch(&gates, 0);
        let mut climb = dive.clone();
        for _ in 0..90 {
            dive.step(&gates, 0, -Vec2::Y, 1.);
            climb.step(&gates, 0, Vec2::Y, 1.);
        }
        assert!(dive.pos.z < climb.pos.z && dive.vel.y > CRUISE && climb.vel.y < CRUISE);
        let length = gates.last().unwrap().at.y;
        let score = |finish| Pilot { finish, best: length - 0.01, ..default() }.score(length, 32.);
        assert!(score(None) < score(Some(32.)) && score(Some(22.)) > score(Some(25.)));
    }
}
