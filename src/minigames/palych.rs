//! «Палыч проснулся»: «тише едешь» во дворе. Дворник Палыч метёт у подъезда спиной к двору.
//! Перед разворотом ворчит и дёргается, потом смотрит. Кто двигается, пока он смотрит, —
//! того заметают в совок и отправляют обратно на старт. Цель — добежать до подъезда.
use bevy::prelude::*;

use super::{court, playing, Game, yard::{self, Bits, Yard}};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;

#[path = "palych_view.rs"]
mod view;

const G: Game = Game::Palych;

// ---------------------------------------------------------------- константы

/// Линия старта и финиша (y ног).
const START_Y: f32 = -80.0;
const FINISH_Y: f32 = 29.0;
const XMIN: f32 = -150.0;
const XMAX: f32 = 150.0;
/// Скорость чушпана, единиц двора в секунду.
const SPEED: f32 = 11.0;
/// Прощение после разворота.
const GRACE: f32 = 0.15;
/// Порог «двигается».
const MOVE_EPS: f32 = 0.12;
/// Где стоит Палыч (ноги).
const PALYCH: Vec2 = Vec2::new(0., 61.);
const R: f32 = 4.5;
const END_PAUSE: f32 = 1.3;
/// Скорость «заметания» обратно.
const SWEEP_BACK: f32 = 150.0;

// ---------------------------------------------------------------- данные

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Phase {
    /// Метёт спиной к двору.
    #[default]
    Sweep,
    /// Ворчит и дёргается (телеграф). `fake` — обманка, не повернётся.
    Grumble { fake: bool },
    /// Смотрит на двор.
    Watch,
    /// Отворачивается обратно.
    TurnBack,
}

#[derive(Resource, Default, Clone)]
struct PState {
    phase: Phase,
    /// Время в фазе и её длительность.
    t: f32,
    dur: f32,
    /// Номер смены фазы (для ботов).
    seq: u32,
    /// Мигание «!» после поимки.
    angry: f32,
    sent: bool,
    end_at: Option<f32>,
    finished: Vec<usize>,
    places: Vec<u32>,
    face: Vec<Vec2>,
}

impl PState {
    fn watching(&self) -> bool {
        self.phase == Phase::Watch
    }
}

#[derive(Component, Clone)]
struct PPlayer {
    i: usize,
    finished: bool,
    /// Куда идти после финиша (место на крыльце).
    slot: Option<Vec2>,
    /// Заметают: время с поимки.
    swept: Option<f32>,
    /// Своя дорожка по x на старте.
    lane_x: f32,
    times_caught: u32,
}

#[derive(Clone, Default)]
struct BotMind {
    seq: u32,
    /// Остановиться в этот момент (по телеграфу).
    stop_at: Option<f32>,
    /// Снова идти с этого момента.
    go_at: f32,
    /// Дёрнется во время взгляда в этот момент.
    fidget_at: Option<f32>,
}

#[derive(Resource, Default, Clone)]
struct Bots(Vec<BotMind>);

pub fn plugin(app: &mut App) {
    yard::plugin::<PState, _>(app, view::paint);
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (palych_logic, move_players, end_check).chain().in_set(GameSet::Logic).run_if(playing(G)));
}

fn setup(mut y: Yard, mut rng: ResMut<GameRng>) {
    let n = y.roster.len();
    view::setup(&mut y);
    y.commands.insert_resource(PState { dur: rng.range(2.2, 3.4), face: vec![Vec2::Y; n], ..default() });
    y.commands.insert_resource(Bots(vec![BotMind::default(); n]));
    for i in 0..n {
        let x = (i as f32 - (n - 1) as f32 * 0.5) * 16.;
        y.critter(G, i, Vec2::new(x, START_Y), PPlayer { i, finished: false, slot: None, swept: None, lane_x: x, times_caught: 0 }, None);
    }
}

fn palych_logic(
    time: Res<Time>,
    mut st: ResMut<PState>,
    mut rng: ResMut<GameRng>,
    clock: Res<RoundClock>,
    mut sfx: MessageWriter<Sfx>,
) {
    let dt = time.delta_secs();
    st.angry = (st.angry - dt).max(0.0);
    if st.end_at.is_some() {
        return;
    }
    st.t += dt;
    if st.t < st.dur {
        return;
    }
    let late = (clock.elapsed / clock.limit).clamp(0.0, 1.0);
    let next = match st.phase {
        Phase::Sweep => {
            sfx.write(Sfx::Thud);
            (Phase::Grumble { fake: rng.chance(0.2) }, rng.range(0.35, 0.75))
        }
        Phase::Grumble { fake: true } => (Phase::Sweep, rng.range(0.8, 1.8)),
        Phase::Grumble { fake: false } => {
            sfx.write(Sfx::Whoosh);
            // иногда короткий обманный взгляд
            let d = if rng.chance(0.22) { rng.range(0.6, 0.9) } else { rng.range(1.5, 3.0) };
            (Phase::Watch, d)
        }
        Phase::Watch => (Phase::TurnBack, 0.2),
        Phase::TurnBack => (Phase::Sweep, rng.range(0.9 - 0.2 * late, 2.6 - 0.6 * late)),
    };
    st.phase = next.0;
    st.dur = next.1;
    st.t = 0.0;
    st.seq += 1;
}

// ---------------------------------------------------------------- игроки

#[allow(clippy::too_many_arguments)]
fn move_players(
    mut bits: ResMut<Bits>,
    time: Res<Time>,
    intents: Res<Intents>,
    mut st: ResMut<PState>,
    mut sfx: MessageWriter<Sfx>,
    mut q: Query<(&mut PPlayer, &mut Transform, &mut Critter)>,
) {
    let dt = time.delta_secs().min(0.1);
    let spotting = st.watching() && st.t > GRACE && st.end_at.is_none();
    let mut caught_any = false;
    for (mut pp, mut tf, mut c) in &mut q {
        let mut p = tf.translation.truncate();
        if pp.finished {
            // идём на своё место у подъезда
            if let Some(slot) = pp.slot {
                let d = slot - p;
                if d.length() > 1.0 {
                    p += d.clamp_length_max(40.0 * dt);
                    c.anim = Anim::Run;
                    st.face[pp.i] = d.normalize();
                } else if c.anim == Anim::Run {
                    c.anim = Anim::Idle;
                    st.face[pp.i] = -Vec2::Y;
                }
            }
            tf.translation.x = p.x;
            tf.translation.y = p.y;
            continue;
        }
        if let Some(t) = pp.swept {
            let t = t + dt;
            pp.swept = Some(t);
            c.anim = Anim::Fail;
            if t > 0.7 {
                // едет обратно на старт
                p.y = (p.y - SWEEP_BACK * dt).max(START_Y);
                p.x += (pp.lane_x - p.x).clamp(-SWEEP_BACK * dt * 0.5, SWEEP_BACK * dt * 0.5);
                bits.dust(p, 1);
                if p.y <= START_Y + 0.01 {
                    pp.swept = None;
                    c.anim = Anim::Idle;
                }
            }
            tf.translation.x = p.x;
            tf.translation.y = p.y;
            continue;
        }
        let it = intents.get(pp.i);
        let mv = it.mv.clamp_length_max(1.3);
        let moving = mv.length() > MOVE_EPS;
        if spotting && moving {
            // заметил!
            pp.swept = Some(0.0);
            pp.times_caught += 1;
            c.anim = Anim::Fail;
            caught_any = true;
            bits.stars(p);
            continue;
        }
        p += mv * SPEED * dt;
        p.x = p.x.clamp(XMIN, XMAX);
        p.y = p.y.clamp(START_Y - 4.0, FINISH_Y + 2.0);
        if moving {
            c.anim = Anim::Run;
            st.face[pp.i] = mv.normalize();
        } else {
            c.anim = Anim::Idle;
        }
        tf.translation.x = p.x;
        tf.translation.y = p.y;
        if p.y >= FINISH_Y {
            pp.finished = true;
            st.finished.push(pp.i);
            // За финишем остаёмся у своей дорожки: из глаз не проезжаем сквозь соседей.
            pp.slot = Some(Vec2::new(pp.lane_x, FINISH_Y + 12.));
            sfx.write(Sfx::Coin);
            bits.paper(p.extend(10.), 20, &[yard::GOLD, yard::CREAM]);
        }
    }
    if caught_any {
        st.angry = 0.8;
        sfx.write(Sfx::Fail);
        sfx.write(Sfx::Whoosh);
    }
    // толкотня тех, кто бежит
    let mut pts: Vec<(Vec2, f32)> = Vec::new();
    for (pp, tf, _) in &q {
        if !pp.finished && pp.swept.is_none() {
            pts.push((tf.translation.truncate(), R));
        }
    }
    separate(&mut pts);
    let mut k = 0;
    for (pp, mut tf, _) in &mut q {
        if !pp.finished && pp.swept.is_none() {
            if let Some((p, _)) = pts.get(k) {
                tf.translation.x = p.x.clamp(XMIN, XMAX);
                tf.translation.y = p.y.clamp(START_Y - 4.0, FINISH_Y + 2.0);
            }
            k += 1;
        }
    }
}

// ---------------------------------------------------------------- конец раунда

fn end_check(
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    mut st: ResMut<PState>,
    mut hud: ResMut<HudLine>,
    mut out: MessageWriter<RoundOver>,
    mut sfx: MessageWriter<Sfx>,
    mut players: Query<(&PPlayer, &Transform, &mut Critter)>,
) {
    let n = roster.len();
    let done = st.finished.len();
    let phase_txt = match st.phase {
        Phase::Sweep | Phase::TurnBack => "Палыч метёт — беги!",
        Phase::Grumble { .. } => "Палыч ворчит…",
        Phase::Watch => "СМОТРИТ! Замри!",
    };
    hud.0 = format!("{phase_txt}  Дошли: {done}/{n}");
    if st.sent {
        return;
    }
    let now = clock.elapsed;
    if st.end_at.is_none() && (done >= n || n.saturating_sub(done) <= 1 || clock.time_up()) {
        st.end_at = Some(now);
        // дошедшие по порядку прихода, остальные по пройденному пути
        let mut scores = vec![0.0f32; n];
        for (pp, tf, _) in &players {
            if pp.i >= n {
                continue;
            }
            scores[pp.i] = if pp.finished {
                let pos = st.finished.iter().position(|&j| j == pp.i).unwrap_or(0);
                1000.0 - pos as f32
            } else if pp.swept.is_some() {
                // заметаемый считается стоящим на старте
                0.0
            } else {
                (tf.translation.y - START_Y).max(0.0).round()
            };
        }
        let r = RoundOver::from_scores(&scores);
        st.places = r.places;
        sfx.write(Sfx::Win);
    }
    if let Some(t0) = st.end_at {
        let maxp = st.places.iter().copied().max().unwrap_or(0);
        for (pp, _, mut c) in &mut players {
            let pl = st.places.get(pp.i).copied().unwrap_or(0);
            if pl == 0 {
                c.anim = Anim::Win;
            } else if pl == maxp && maxp > 0 {
                c.anim = Anim::Fail;
            } else if pp.swept.is_none() && c.anim == Anim::Run && !pp.finished {
                c.anim = Anim::Idle;
            }
        }
        if now - t0 >= clock.pause(END_PAUSE) {
            st.sent = true;
            let note = st.finished.first().and_then(|&w| roster.players.get(w)).map(|p| format!("{} первым юркнул в подъезд", p.name));
            out.write(RoundOver { places: st.places.clone(), note });
        }
    }
}

// ---------------------------------------------------------------- боты

#[allow(clippy::too_many_arguments)]
fn bots(
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    st: Res<PState>,
    mut minds: ResMut<Bots>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
    players: Query<(&PPlayer, &Transform)>,
) {
    let now = clock.elapsed;
    for (pp, tf) in &players {
        let i = pp.i;
        if i >= roster.len() || !roster.players[i].is_bot {
            continue;
        }
        if minds.0.len() <= i {
            minds.0.resize(i + 1, BotMind::default());
        }
        if pp.finished || pp.swept.is_some() || st.end_at.is_some() {
            intents.set(i, Intent::default());
            continue;
        }
        let sk = skill.get(i);
        let m = &mut minds.0[i];
        if m.seq != st.seq {
            m.seq = st.seq;
            match st.phase {
                Phase::Grumble { .. } => {
                    // реакция по умению; жадные тянут ещё чуть-чуть
                    let mut react = (0.58 - 0.4 * sk) + rng.range(0.0, 0.15);
                    if rng.chance(0.1 + (1.0 - sk) * 0.28) {
                        react += rng.range(0.2, 0.5);
                    }
                    m.stop_at = Some(now + react);
                    m.fidget_at = None;
                }
                Phase::Watch => {
                    // сонный может дёрнуться посреди взгляда
                    if rng.chance((1.0 - sk) * 0.12) {
                        m.fidget_at = Some(now + rng.range(0.3, 1.2));
                    }
                }
                Phase::Sweep => {
                    m.stop_at = None;
                    m.fidget_at = None;
                    m.go_at = now + rng.range(0.05, 0.15) + (1.0 - sk) * rng.range(0.0, 0.35);
                }
                Phase::TurnBack => {}
            }
        }
        let go = match st.phase {
            Phase::Sweep => now >= m.go_at,
            Phase::Grumble { .. } | Phase::Watch => m.stop_at.map(|s| now < s).unwrap_or(false),
            Phase::TurnBack => false,
        };
        let fidget = st.phase == Phase::Watch && m.fidget_at.map(|f| now >= f && now < f + 0.25).unwrap_or(false);
        let p = tf.translation.truncate();
        let mv = if go || fidget {
            let target = Vec2::new(pp.lane_x, FINISH_Y + 6.0);
            let d = bot_steer(&mut rng, p, target, sk);
            // в основном вверх, по x — к своей дорожке
            Vec2::new(d.x * 0.6, d.y.max(0.6)).clamp_length_max(1.0)
        } else {
            Vec2::ZERO
        };
        intents.set(i, Intent { mv, ..default() });
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<PPlayer>();
    view::sim_types(r);
    r.res::<PState>();
    r.res::<Bots>();
}

#[test]
fn looking_around_is_safe_but_a_step_sends_you_back() {
    use bevy::ecs::system::RunSystemOnce;
    let mut w = World::new();
    w.init_resource::<Time>();
    w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(0.05));
    w.init_resource::<Bits>();
    w.init_resource::<Messages<Sfx>>();
    w.insert_resource(PState { phase: Phase::Watch, t: GRACE + 0.01, face: vec![Vec2::Y], ..default() });
    let runner = PPlayer { i: 0, finished: false, slot: None, swept: None, lane_x: 8., times_caught: 0 };
    let id = w.spawn((runner, Transform::from_xyz(8., 0., 0.), Critter::test(0))).id();
    let step = |w: &mut World, mv| {
        w.insert_resource(Intents(vec![Intent { mv, look: Intent::look(1.), ..default() }]));
        w.run_system_once(move_players).unwrap();
    };
    step(&mut w, Vec2::ZERO);
    assert_eq!(w.get::<PPlayer>(id).unwrap().swept, None);
    step(&mut w, Vec2::Y);
    assert_eq!(w.get::<PPlayer>(id).unwrap().swept, Some(0.));
    for _ in 0..30 {
        step(&mut w, Vec2::ZERO);
    }
    assert_eq!(w.get::<Transform>(id).unwrap().translation, Vec3::new(8., START_Y, 0.));
    assert_eq!(w.get::<PPlayer>(id).unwrap().swept, None);
    w.resource_mut::<PState>().phase = Phase::Sweep;
    step(&mut w, Vec2::Y);
    assert!(w.get::<Transform>(id).unwrap().translation.y > START_Y);
}
