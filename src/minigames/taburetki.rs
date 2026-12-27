//! «Табуретки»: музыкальные стулья. Пока играет магнитола — гуляют по двору; к концу музыки на асфальте
//! растут тени, музыка обрывается — в тени падают табуретки, на одну меньше, чем живых. До звонка сидящего
//! можно согнать толчком. Не сел к звонку — выбыл и лежит до конца. Последний на табуретке победил. Картинка — `view`.
use bevy::prelude::*;

use super::kit::*;
use super::moves::SPEED;
use super::yard::Bits;
use super::{on_screen, playing, Game};
use crate::audio::{Hush, Sfx};
use crate::common::*;

#[path = "taburetki_view.rs"]
mod view;

const G: Game = Game::Taburetki;
const MIN: Vec2 = Vec2::new(-112.0, -50.0);
const MAX: Vec2 = Vec2::new(112.0, 50.0);
const SIT_R: f32 = 7.0;
/// Музыка, и сколько в её конце растут тени (из них последние `FALL_T` падают табуретки).
const MUSIC_T: f32 = 3.0;
const SHADOW_T: f32 = 1.5;
const FALL_T: f32 = 0.5;
/// От падения табуреток до звонка: всегда ровно «три, два, один», расселись все или нет, — к звонку можно подгадать.
const GRAB_T: f32 = 3.0;
const REST_T: f32 = 1.0;
/// Табуретки не падают на лежащих.
const CORPSE_R: f32 = 14.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Music,
    Grab,
    Rest,
}

#[derive(Resource, Clone)]
pub(super) struct St {
    phase: Phase,
    /// Время в фазе и её длина.
    t: f32,
    len: f32,
    seat: Vec<Option<usize>>,
    out_at: Vec<Option<f32>>,
    stools: Vec<Vec2>,
    taken: Vec<Option<usize>>,
    /// Куда смотрит каждый: туда повёрнута фигура.
    face: Vec<Vec2>,
    end: End,
}

impl St {
    pub(super) fn available(&self, i: usize, dash: bool) -> bool {
        self.phase != Phase::Rest && !self.end.over() && (!dash || self.seat.get(i).is_some_and(Option::is_none))
    }

    fn alive(&self) -> Vec<usize> {
        (0..self.out_at.len()).filter(|&i| self.out_at[i].is_none()).collect()
    }
    /// Растут ли тени: доля от 0 до 1, None — табуреток нет.
    fn shadow(&self) -> Option<f32> {
        match self.phase {
            _ if self.stools.is_empty() => None,
            Phase::Music => Some(((self.t - (MUSIC_T - SHADOW_T)) / SHADOW_T).clamp(0.0, 1.0)),
            _ => Some(1.0),
        }
    }
}

#[derive(Resource, Default, Clone)]
struct Brains(Vec<Brain>);

#[derive(Clone, Default)]
struct Brain {
    home: Vec2,
    home_t: f32,
    react: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), (setup, view::setup).chain())
        .add_systems(OnExit(G), |hush: Option<ResMut<Hush>>| {
            if let Some(mut h) = hush {
                h.0 = false;
            }
        })
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)));
    view::plugin(app);
}

fn setup(mut commands: Commands, roster: Res<Roster>) {
    let n = roster.len();
    commands.insert_resource(St {
        phase: Phase::Music,
        t: 0.0,
        len: MUSIC_T,
        seat: vec![None; n],
        out_at: vec![None; n],
        stools: vec![],
        taken: vec![],
        face: vec![-Vec2::Y; n],
        end: End::default(),
    });
    commands.insert_resource(Brains(vec![Brain::default(); n]));
}

/// Начинают в два ряда, лицом к зрителю.
fn camp(i: usize, n: usize) -> Vec2 {
    Vec2::new(-95.0 + 190.0 * (i as f32 + 0.5) / n as f32, if i % 2 == 0 { 14.0 } else { -14.0 }).round()
}

/// Места для табуреток: по всему двору, не впритык друг к другу и не на лежащих.
fn place_stools(k: usize, corpses: &[Vec2], rng: &mut GameRng) -> Vec<Vec2> {
    let mut v: Vec<Vec2> = vec![];
    for _ in 0..k {
        let mut best = Vec2::ZERO;
        for _ in 0..60 {
            let p = Vec2::new(rng.range(MIN.x + 8.0, MAX.x - 8.0), rng.range(MIN.y + 8.0, MAX.y - 8.0)).round();
            best = p;
            if v.iter().all(|q| q.distance(p) > 26.0) && corpses.iter().all(|q| q.distance(p) > CORPSE_R) {
                break;
            }
        }
        v.push(best);
    }
    v
}

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    (mut effects, intents): (ResMut<Effects>, Res<Intents>),
    mut st: ResMut<St>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut bits: Option<ResMut<Bits>>,
    mut q: Query<(&mut Body, &mut Transform, &mut Critter)>,
) {
    let dt = time.delta_secs().min(0.1);
    let mut list = sorted(&mut q);
    if st.end.over() {
        return;
    }
    if st.phase != Phase::Rest {
        for (b, _, _) in list.iter_mut() {
            if !st.available(b.i, true) {
                b.queue = default();
            } else if b.try_dash_alt(&intents) {
                sfx.write(Sfx::Whoosh);
            }
        }
        for (attacker, victim) in pushes(&mut list, &mut effects, &intents, &[]) {
            // согнали с табуретки: место толкнувшему, если он сам ещё не сидит
            if let Some(k) = st.seat[victim].take() {
                let free = st.seat[attacker].is_none();
                st.taken[k] = free.then_some(attacker);
                if free {
                    st.seat[attacker] = Some(k);
                }
            }
            if let Some(b) = &mut bits {
                b.stars(pos(&list[victim].1));
            }
            sfx.write(Sfx::Hit);
        }
        walk(&mut list, &effects, &intents, dt, SPEED, MIN, MAX, |i, _| if st.seat[i].is_some() { 0.0 } else { 1.0 });
    }
    // сидящие приклеены к табуреткам
    for (b, tf, c) in list.iter_mut() {
        st.face[b.i] = b.face;
        if let Some(k) = st.seat[b.i] {
            let p = st.stools[k];
            tf.translation.x = p.x;
            tf.translation.y = p.y;
            b.knock = Vec2::ZERO;
            b.dash = 0.0;
            c.anim = if st.phase == Phase::Rest { Anim::Win } else { Anim::Idle };
        }
    }
    st.t += dt;
    match st.phase {
        Phase::Music => {
            // к концу музыки на асфальте появляются тени будущих табуреток
            if st.stools.is_empty() && st.t >= MUSIC_T - SHADOW_T {
                let k = st.alive().len().saturating_sub(1);
                let corpses: Vec<Vec2> = list.iter().filter(|(b, _, _)| b.out).map(|(_, tf, _)| pos(tf)).collect();
                st.stools = place_stools(k, &corpses, &mut rng);
                st.taken = vec![None; k];
            }
            if st.t >= MUSIC_T {
                st.phase = Phase::Grab;
                st.t = 0.0;
                st.len = GRAB_T;
                sfx.write(Sfx::Slip);
                sfx.write(Sfx::Thud);
                if let Some(b) = &mut bits {
                    st.stools.iter().for_each(|&p| b.dust(p, 9));
                }
            }
        }
        Phase::Grab => {
            for (b, tf, _) in list.iter() {
                if b.out || st.seat[b.i].is_some() {
                    continue;
                }
                let p = pos(tf);
                if let Some(k) = (0..st.stools.len()).find(|&k| st.taken[k].is_none() && st.stools[k].distance(p) < SIT_R) {
                    st.taken[k] = Some(b.i);
                    st.seat[b.i] = Some(k);
                    sfx.write(Sfx::Cap);
                }
            }
            let left = st.len - st.t;
            if left > 0.0 && (left + dt).ceil() > left.ceil() {
                sfx.write(Sfx::Beep);
            }
            if st.t >= st.len {
                // звонок: кому не хватило — выбыл и лежит, где стоял
                for (b, _, c) in list.iter_mut() {
                    if b.out {
                        continue;
                    }
                    b.queue = default();
                    if let Some(k) = st.seat[b.i] {
                        c.anim = Anim::Win;
                        if let Some(b) = &mut bits {
                            view::locked(b, st.stools[k]);
                        }
                    } else {
                        b.out = true;
                        b.dash = 0.0;
                        b.knock = Vec2::ZERO;
                        st.out_at[b.i] = Some(clock.elapsed);
                        c.anim = Anim::Fail;
                        sfx.write(Sfx::Fail);
                    }
                }
                sfx.write(Sfx::Bell);
                st.phase = Phase::Rest;
                st.t = 0.0;
                st.len = REST_T;
            }
        }
        Phase::Rest if st.t >= st.len => {
            if st.alive().len() <= 1 {
                st.end.mark(&clock);
            } else {
                st.seat.iter_mut().for_each(|s| *s = None);
                st.stools.clear();
                st.taken.clear();
                st.phase = Phase::Music;
                st.t = 0.0;
                st.len = MUSIC_T;
            }
        }
        Phase::Rest => {}
    }
    if clock.time_up() {
        st.end.mark(&clock);
    }
    if st.end.over() {
        for (b, _, c) in list.iter_mut() {
            if !b.out {
                c.anim = Anim::Win;
            }
        }
        sfx.write(Sfx::Win);
    }
}

fn finish(clock: Res<RoundClock>, roster: Res<Roster>, mut st: ResMut<St>, mut out: MessageWriter<RoundOver>) {
    if !st.end.due(&clock) {
        return;
    }
    let mut r = by_survival(&st.out_at, |_| 0.0);
    r.note = Some(format!("Усидел: {}", names(&roster, st.alive())));
    out.write(r);
}

/// Боты идут к теням, как только те появились, предпочитают свободные места, занятые отбивают толчком;
/// сидящий отталкивает того, кто лезет на его табуретку.
#[allow(clippy::too_many_arguments)]
fn bots(
    mut effects: ResMut<Effects>,
    time: Res<Time>,
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    st: Res<St>,
    mut brains: ResMut<Brains>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
    q: Query<(&Body, &Transform)>,
) {
    let dt = time.delta_secs();
    let mut all: Vec<(usize, Vec2, bool, bool, f32, f32)> = q.iter().map(|(b, tf)| (b.i, pos(tf), b.out, st.seat[b.i].is_some(), b.cd, b.push_cd)).collect();
    all.sort_by_key(|x| x.0);
    for &(i, p, out, seated, cd, pcd) in &all {
        effects.set_paused(i, st.phase == Phase::Rest);
        if !roster.players[i].is_bot {
            continue;
        }
        if out || st.end.over() || st.phase == Phase::Rest {
            intents.set(i, Intent::default());
            continue;
        }
        let sk = skill.get(i);
        let rivals: Vec<Vec2> = all.iter().filter(|r| r.0 != i && !r.2 && !r.3).map(|r| r.1).collect();
        let mut it = Intent::default();
        if seated {
            it.action = pcd <= 0.0 && rivals.iter().any(|r| r.distance(p) < 13.0) && rng.chance(0.04 + 0.12 * sk);
            intents.set(i, it);
            continue;
        }
        let b = &mut brains.0[i];
        b.home_t -= dt;
        if b.home_t <= 0.0 {
            b.home_t = rng.range(1.0, 2.5);
            b.home = Vec2::new(rng.range(MIN.x + 10.0, MAX.x - 10.0), rng.range(MIN.y + 6.0, MAX.y - 6.0));
        }
        if st.stools.is_empty() {
            b.react = 0.1 + (1.0 - sk) * 0.5 + rng.range(0.0, 0.2);
            it.mv = bot_steer(&mut rng, p, b.home, sk) * 0.7;
        } else {
            b.react -= dt;
            if b.react > 0.0 {
                it.mv = bot_steer(&mut rng, p, b.home, sk) * 0.7;
            } else {
                let target = (0..st.stools.len())
                    .map(|k| {
                        let s = st.stools[k];
                        let my = p.distance(s);
                        let rival = rivals.iter().map(|r| r.distance(s)).fold(f32::MAX, f32::min);
                        (k, my + if st.taken[k].is_some() { 25.0 } else if rival + 8.0 < my { 40.0 } else { 0.0 })
                    })
                    .min_by(|a, c| a.1.total_cmp(&c.1))
                    .map(|x| (st.stools[x.0], st.taken[x.0].is_some()));
                if let Some((s, occupied)) = target {
                    it.mv = bot_steer(&mut rng, p, s, sk);
                    let distance = p.distance(s);
                    let rival_near = rivals.iter().any(|r| r.distance(p) < 12.0 && r.distance(s) < p.distance(s));
                    // табуретки ещё в небе — толкаться у тени можно, садиться нельзя
                    it.action = pcd <= 0.0 && ((occupied && distance <= 15.0) || (rival_near && rng.chance(0.05 + 0.15 * sk)));
                    it.alt = cd <= 0.0 && distance > 60.0 && rng.chance(0.04 + 0.12 * sk);
                }
            }
        }
        intents.set(i, it);
    }
}

#[test]
fn ten_chushpany_fit_the_limit() {
    // 10 живых: 9 звонков, каждый в худшем случае без досрочного звонка
    let worst = 9.0 * (MUSIC_T + GRAB_T + REST_T);
    assert!(worst + END_PAUSE < G.info().limit, "{worst}");
}

#[test]
fn stools_avoid_corpses() {
    let mut rng = GameRng::default();
    let corpses = [Vec2::new(0.0, -30.0), Vec2::new(-60.0, 20.0), Vec2::new(70.0, 0.0)];
    for _ in 0..20 {
        let v = place_stools(5, &corpses, &mut rng);
        assert_eq!(v.len(), 5);
        assert!(v.iter().all(|s| corpses.iter().all(|c| c.distance(*s) > CORPSE_R)));
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<St>();
    r.res::<Brains>();
    view::sim_types(r);
}
