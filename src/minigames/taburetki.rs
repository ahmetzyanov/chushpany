//! «Табуретки»: музыкальные стулья. Пока играет магнитола — гуляют по двору. Музыка стихла —
//! За каждое занятое к звонку место — очко. До звонка сидящего можно столкнуть.
use bevy::prelude::*;

use super::kit::*;
use super::{on_screen, playing, Game};
use crate::art::{self, Art, Sheet};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::scenery;

const G: Game = Game::Taburetki;
const SPEED: f32 = 62.0;
const MIN: Vec2 = Vec2::new(-150.0, -84.0);
const MAX: Vec2 = Vec2::new(150.0, -18.0);
const SIT_R: f32 = 7.0;
/// Сколько табуретка падает (видна тень).
const FALL_T: f32 = 0.5;
/// После падения столько, чтобы сесть.
const GRAB_T: f32 = 5.0;
const BELLS: usize = 3;
const REST_T: f32 = 1.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Music,
    Drop,
    Rest,
}

#[derive(Resource, Clone)]
struct St {
    phase: Phase,
    /// Время в фазе и её длина.
    t: f32,
    len: f32,
    seat: Vec<Option<usize>>,
    score: Vec<f32>,
    bells: usize,
    stools: Vec<Vec2>,
    taken: Vec<Option<usize>>,
    end: End,
    note: Handle<Image>,
}

#[derive(Component, Clone)]
struct Stool;
#[derive(Component, Clone)]
struct StoolBody;
#[derive(Component, Clone)]
struct Boombox;

#[derive(Resource, Default, Clone)]
struct Brains(Vec<Brain>);

#[derive(Clone, Default)]
struct Brain {
    home: Vec2,
    home_t: f32,
    react: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, (stool_fall, notes).in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut images: ResMut<Assets<Image>>, mut rng: ResMut<GameRng>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    scenery::backdrop(&mut commands, G.info().key, scope.clone());
    // магнитола на сцене гаража (field/0)
    commands.spawn((Boombox, art.prop(Sheet::Field, 0, 40.0), Transform::from_xyz(0.0, 12.0, 2.1), scope.clone()));
    for i in 0..n {
        let x = -120.0 + 240.0 * (i as f32 + 0.5) / n as f32;
        let y = -50.0 + if i % 2 == 0 { 12.0 } else { -12.0 };
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, y).round());
        commands.entity(e).insert((Body::new(i), scope.clone()));
    }
    let note = art::make(&mut images, &[".kk", ".k.", ".k.", "kk.", "kk."], &[('k', [0xff, 0xf1, 0xc4])]);
    commands.insert_resource(St { phase: Phase::Music, t: 0.0, len: rng.range(3.0, 4.0), seat: vec![None; n], score: vec![0.0; n], bells: 0, stools: vec![], taken: vec![], end: End::default(), note });
    commands.insert_resource(Brains(vec![Brain::default(); n]));
    hud.0 = "Играет магнитола — гуляем".into();
}

/// Места для табуреток: по всему двору, не впритык друг к другу.
fn place_stools(k: usize, rng: &mut GameRng) -> Vec<Vec2> {
    let mut v: Vec<Vec2> = vec![];
    for _ in 0..k {
        let mut best = Vec2::ZERO;
        for _ in 0..40 {
            let p = Vec2::new(rng.range(MIN.x + 14.0, MAX.x - 14.0), rng.range(MIN.y + 8.0, MAX.y - 6.0)).round();
            best = p;
            if v.iter().all(|q| q.distance(p) > 26.0) {
                break;
            }
        }
        v.push(best);
    }
    v
}

#[allow(clippy::too_many_arguments)]
fn logic(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<RoundClock>,
    intents: Res<Intents>,
    roster: Res<Roster>,
    mut st: ResMut<St>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut hud: ResMut<HudLine>,
    mut q: Query<(&mut Body, &mut Transform, &mut Critter)>,
    stools: Query<Entity, With<Stool>>,
    art: Res<Art>,
) {
    let dt = time.delta_secs().min(0.1);
    let mut list = sorted(&mut q);
    if st.end.over() {
        return;
    }
    if st.phase != Phase::Rest {
        for (b, _, _) in list.iter_mut() {
            if st.seat[b.i].is_none() && b.try_dash(&intents) {
                sfx.write(Sfx::Whoosh);
            }
        }
        walk(&mut list, &intents, dt, SPEED, MIN, MAX, |i, _| if st.seat[i].is_some() { 0.0 } else { 1.0 });
        for (attacker, victim) in shoves(&mut list) {
            if let Some(k) = st.seat[victim].take() {
                list[victim].0.cd = list[victim].0.cd.max(0.35);
                st.taken[k] = Some(attacker);
                st.seat[attacker] = Some(k);
            }
            sfx.write(Sfx::Hit);
        }
    }
    // сидящие приклеены к табуреткам
    for (b, tf, c) in list.iter_mut() {
        if let Some(k) = st.seat[b.i] {
            let p = st.stools[k] + Vec2::new(0.0, 5.0);
            tf.translation.x = p.x;
            tf.translation.y = p.y;
            b.knock = Vec2::ZERO;
            b.dash = 0.0;
            c.anim = if st.phase == Phase::Rest { Anim::Win } else { Anim::Idle };
        }
    }
    st.t += dt;
    match st.phase {
        Phase::Music if st.t >= st.len => {
            let k = roster.len() / 2;
            st.stools = place_stools(k, &mut rng);
            st.taken = vec![None; k];
            for (idx, &p) in st.stools.iter().enumerate() {
                commands
                    .spawn((Stool, Transform::from_xyz(p.x, p.y, 9.0), Visibility::default(), YSort { base: 9.5 }, DespawnOnExit(G)))
                    .with_children(|c| {
                        c.spawn((art.prop(Sheet::Field, 1, 25.6), Transform::from_xyz(0.0, 60.0 + idx as f32 * 4.0, 0.1), StoolBody));
                    });
            }
            st.phase = Phase::Drop;
            st.t = 0.0;
            st.len = FALL_T + GRAB_T;
            sfx.write(Sfx::Whoosh);
        }
        Phase::Drop => {
            if st.t >= FALL_T && st.t - dt < FALL_T {
                sfx.write(Sfx::Thud);
            }
            if st.t >= FALL_T {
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
            }
            if st.t >= st.len {
                st.bells += 1;
                for (b, _, c) in list.iter_mut() {
                    if st.seat[b.i].is_some() {
                        st.score[b.i] += 1.0;
                        c.anim = Anim::Win;
                    } else {
                        c.anim = Anim::Idle;
                    }
                }
                sfx.write(Sfx::Coin);
                st.phase = Phase::Rest;
                st.t = 0.0;
                st.len = REST_T;
            }
        }
        Phase::Rest if st.t >= st.len => {
            if st.bells == BELLS {
                st.end.mark(&clock);
            } else {
                for e in &stools {
                    commands.entity(e).despawn();
                }
                st.seat.iter_mut().for_each(|s| *s = None);
                st.stools.clear();
                st.taken.clear();
                st.phase = Phase::Music;
                st.t = 0.0;
                st.len = rng.range(3.0, 4.0);
            }
        }
        _ => {}
    }
    if clock.time_up() {
        st.end.mark(&clock);
    }
    if st.end.over() {
        let best = st.score.iter().copied().fold(0.0, f32::max);
        for (b, _, c) in list.iter_mut() {
            c.anim = if st.score[b.i] == best { Anim::Win } else { Anim::Idle };
        }
        sfx.write(Sfx::Win);
    }
    let points = roster.me().map(|i| st.score[i]).unwrap_or_default();
    hud.0 = match st.phase {
        Phase::Drop => format!("До звонка {:.1} · ★ {points}", st.len - st.t),
        _ => format!("Звонков {}/{BELLS} · ★ {points}", st.bells),
    };
}

fn finish(clock: Res<RoundClock>, mut st: ResMut<St>, mut out: MessageWriter<RoundOver>) {
    if st.end.due(&clock) {
        out.write(RoundOver::from_scores(&st.score));
    }
}

/// Табуретка падает с неба (пока FALL_T), тень под ней — сразу.
fn stool_fall(st: Option<Res<St>>, mut q: Query<&mut Transform, With<StoolBody>>) {
    let Some(st) = st else { return };
    let k = if st.phase == Phase::Drop { (1.0 - st.t / FALL_T).max(0.0) } else { 0.0 };
    for mut tf in &mut q {
        tf.translation.y = 3.0 + 70.0 * k * k;
    }
}

/// Ноты из магнитолы, пока она играет.
fn notes(mut commands: Commands, time: Res<Time>, st: Option<Res<St>>, mut fx: ResMut<FxRng>, q: Query<&Transform, With<Boombox>>, mut acc: Local<f32>) {
    let Some(st) = st else { return };
    *acc += time.delta_secs();
    if st.phase != Phase::Music || st.end.over() || *acc < 0.35 {
        return;
    }
    *acc = 0.0;
    for tf in &q {
        let v = Vec2::new(fx.0.range(-12.0, 12.0), fx.0.range(14.0, 22.0));
        commands.spawn((
            Particle { vel: v, life: 1.2, gravity: 0.0 },
            Sprite { image: st.note.clone(), ..default() },
            Transform::from_translation((tf.translation.truncate() + Vec2::new(fx.0.range(-5.0, 5.0), 6.0)).extend(30.0)),
        ));
    }
}

/// Боты предпочитают свободные места, а занятые отбивают рывком.
#[allow(clippy::too_many_arguments)]
fn bots(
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
    let mut all: Vec<(usize, Vec2, bool, f32)> = q.iter().map(|(b, tf)| (b.i, pos(tf), b.out || st.seat[b.i].is_some(), b.cd)).collect();
    all.sort_by_key(|x| x.0);
    for &(i, p, busy, cd) in &all {
        if !roster.players[i].is_bot {
            continue;
        }
        if busy || st.end.over() || st.phase == Phase::Rest {
            intents.set(i, Intent::default());
            continue;
        }
        let sk = skill.get(i);
        let b = &mut brains.0[i];
        b.home_t -= dt;
        if b.home_t <= 0.0 {
            b.home_t = rng.range(1.0, 2.5);
            b.home = Vec2::new(rng.range(MIN.x + 10.0, MAX.x - 10.0), rng.range(MIN.y + 6.0, MAX.y - 6.0));
        }
        let mut it = Intent::default();
        if st.phase == Phase::Music {
            b.react = 0.1 + (1.0 - sk) * 0.5 + rng.range(0.0, 0.2);
            it.mv = bot_steer(&mut rng, p, b.home, sk) * 0.7;
        } else {
            b.react -= dt;
            if b.react > 0.0 {
                it.mv = bot_steer(&mut rng, p, b.home, sk) * 0.7;
            } else {
                let rivals: Vec<Vec2> = all.iter().filter(|r| r.0 != i && !r.2).map(|r| r.1).collect();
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
                    let s = if occupied { s + Vec2::Y * 5.0 } else { s };
                    it.mv = bot_steer(&mut rng, p, s, sk);
                    let distance = p.distance(s);
                    let rival_near = rivals.iter().any(|r| r.distance(p) < 12.0 && r.distance(s) < p.distance(s));
                    let attack = occupied && distance <= 26.0;
                    it.action = cd <= 0.0 && (attack || ((distance > 85.0 || rival_near) && rng.chance(0.04 + 0.12 * sk)));
                }
            }
        }
        intents.set(i, it);
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Stool>();
    r.comp::<StoolBody>();
    r.comp::<Boombox>();
    r.res::<St>();
    r.res::<Brains>();
}
