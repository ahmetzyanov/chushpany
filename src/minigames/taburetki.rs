//! «Табуретки»: музыкальные стулья. Пока играет магнитола — гуляют по двору; к концу музыки на асфальте
//! растут тени, музыка обрывается — в тени падают табуретки, на одну меньше, чем живых. До звонка сидящего
//! можно согнать толчком. Не сел к звонку — выбыл и лежит до конца. Последний на табуретке победил.
use bevy::prelude::*;

use super::kit::*;
use super::{on_screen, playing, Game};
use crate::art::{self, Art, Sheet};
use crate::audio::{Hush, Sfx};
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;
use crate::scenery;

const G: Game = Game::Taburetki;
const SPEED: f32 = 62.0;
const MIN: Vec2 = Vec2::new(-150.0, -84.0);
const MAX: Vec2 = Vec2::new(150.0, -18.0);
const SIT_R: f32 = 7.0;
/// Музыка, и сколько в её конце растут тени (из них последние `FALL_T` падают табуретки).
const MUSIC_T: f32 = 3.0;
const SHADOW_T: f32 = 1.5;
const FALL_T: f32 = 0.5;
/// До звонка; заняли все табуретки — остаётся `LAST_CALL`, чтобы успеть согнать.
const GRAB_T: f32 = 4.0;
const LAST_CALL: f32 = 1.5;
const REST_T: f32 = 1.0;
/// Табуретки не падают на лежащих.
const CORPSE_R: f32 = 14.0;
/// Колокол: точки по кругу гаснут по одной.
const BELL_AT: Vec2 = Vec2::new(0.0, 40.0);
const BELL_DOTS: usize = 8;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Music,
    Grab,
    Rest,
}

#[derive(Resource, Clone)]
struct St {
    phase: Phase,
    /// Время в фазе и её длина.
    t: f32,
    len: f32,
    seat: Vec<Option<usize>>,
    out_at: Vec<Option<f32>>,
    stools: Vec<Vec2>,
    taken: Vec<Option<usize>>,
    end: End,
    note: Handle<Image>,
}

impl St {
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

#[derive(Component, Clone)]
struct Stool;
#[derive(Component, Clone)]
struct StoolBody;
#[derive(Component, Clone)]
struct StoolShadow;
#[derive(Component, Clone)]
struct Boombox;
#[derive(Component, Clone)]
struct Bell;
#[derive(Component, Clone)]
struct BellDot(usize);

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
        .add_systems(OnExit(G), |hush: Option<ResMut<Hush>>| {
            if let Some(mut h) = hush {
                h.0 = false;
            }
        })
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, (stool_fall, notes, bell, stun_stars).in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut images: ResMut<Assets<Image>>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    scenery::backdrop(&mut commands, G.info().key, scope.clone());
    // магнитола на сцене гаража (field/0), над ней колокол до звонка
    commands.spawn((Boombox, art.prop(Sheet::Field, 0, 40.0), Transform::from_xyz(0.0, 12.0, 2.1), scope.clone()));
    commands
        .spawn((Bell, Transform::from_translation(BELL_AT.extend(30.0)), Visibility::Hidden, scope.clone()))
        .with_children(|p| {
            p.spawn((art.prop(Sheet::Signals, 10, 15.0), Transform::default()));
            for k in 0..BELL_DOTS {
                let a = k as f32 / BELL_DOTS as f32 * std::f32::consts::TAU;
                p.spawn((BellDot(k), Sprite::from_color(palette::LAMP, Vec2::splat(2.0)), Transform::from_xyz(a.sin_x() * 11.0, a.cos_x() * 11.0, 0.1)));
            }
        });
    for i in 0..n {
        let x = -120.0 + 240.0 * (i as f32 + 0.5) / n as f32;
        let y = -50.0 + if i % 2 == 0 { 12.0 } else { -12.0 };
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, y).round());
        commands.entity(e).insert((Body::new(i), scope.clone()));
        add_stun_stars(&mut commands, &art, e);
    }
    let note = art::make(&mut images, &[".kk", ".k.", ".k.", "kk.", "kk."], &[('k', [0xff, 0xf1, 0xc4])]);
    commands.insert_resource(St { phase: Phase::Music, t: 0.0, len: MUSIC_T, seat: vec![None; n], out_at: vec![None; n], stools: vec![], taken: vec![], end: End::default(), note });
    commands.insert_resource(Brains(vec![Brain::default(); n]));
    hud.0 = String::new();
}

/// Места для табуреток: по всему двору, не впритык друг к другу и не на лежащих.
fn place_stools(k: usize, corpses: &[Vec2], rng: &mut GameRng) -> Vec<Vec2> {
    let mut v: Vec<Vec2> = vec![];
    for _ in 0..k {
        let mut best = Vec2::ZERO;
        for _ in 0..60 {
            let p = Vec2::new(rng.range(MIN.x + 14.0, MAX.x - 14.0), rng.range(MIN.y + 8.0, MAX.y - 6.0)).round();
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
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<RoundClock>,
    intents: Res<Intents>,
    mut st: ResMut<St>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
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
            if st.seat[b.i].is_none() && b.try_dash_alt(&intents) {
                sfx.write(Sfx::Whoosh);
            }
        }
        for (attacker, victim) in pushes(&mut list, &intents) {
            // согнали с табуретки: место толкнувшему, если он сам ещё не сидит
            if let Some(k) = st.seat[victim].take() {
                let free = st.seat[attacker].is_none();
                st.taken[k] = free.then_some(attacker);
                if free {
                    st.seat[attacker] = Some(k);
                }
            }
            burst(&mut commands, &mut rng, pos(&list[victim].1) + Vec2::new(0.0, 14.0), palette::CREAM, 5, 40.0, 30.0);
            sfx.write(Sfx::Hit);
        }
        walk(&mut list, &intents, dt, SPEED, MIN, MAX, |i, _| if st.seat[i].is_some() { 0.0 } else { 1.0 });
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
        Phase::Music => {
            // к концу музыки на асфальте появляются тени будущих табуреток
            if st.stools.is_empty() && st.t >= MUSIC_T - SHADOW_T {
                let k = st.alive().len().saturating_sub(1);
                let corpses: Vec<Vec2> = list.iter().filter(|(b, _, _)| b.out).map(|(_, tf, _)| pos(tf)).collect();
                st.stools = place_stools(k, &corpses, &mut rng);
                st.taken = vec![None; k];
                for (idx, &p) in st.stools.iter().enumerate() {
                    commands
                        .spawn((Stool, Transform::from_xyz(p.x, p.y, 9.0), Visibility::default(), YSort { base: 9.5 }, DespawnOnExit(G)))
                        .with_children(|c| {
                            c.spawn((StoolShadow, Sprite { image: art.soft_shadow.clone(), color: Color::srgba(0.0, 0.0, 0.0, 0.6), custom_size: Some(Vec2::new(20.0, 7.0)), ..default() }, Transform::from_xyz(0.0, 0.0, -0.3).with_scale(Vec3::ZERO)));
                            c.spawn((art.prop(Sheet::Field, 1, 25.6), Transform::from_xyz(0.0, 70.0 + idx as f32 * 4.0, 0.1), Visibility::Hidden, StoolBody));
                        });
                }
            }
            if st.t >= MUSIC_T {
                st.phase = Phase::Grab;
                st.t = 0.0;
                st.len = GRAB_T;
                sfx.write(Sfx::Slip);
                sfx.write(Sfx::Thud);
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
            // все расселись — звонок скоро, последний шанс согнать
            if st.taken.iter().all(|t| t.is_some()) {
                st.len = st.len.min(st.t + LAST_CALL);
            }
            let left = st.len - st.t;
            if left > 0.0 && left <= 3.0 && (left + dt).ceil() > left.ceil() {
                sfx.write(Sfx::Beep);
            }
            if st.t >= st.len {
                // звонок: кому не хватило — выбыл и лежит, где стоял
                for (b, _, c) in list.iter_mut() {
                    if b.out {
                        continue;
                    }
                    if st.seat[b.i].is_some() {
                        c.anim = Anim::Win;
                    } else {
                        b.out = true;
                        b.dash = 0.0;
                        b.knock = Vec2::ZERO;
                        st.out_at[b.i] = Some(clock.elapsed);
                        c.anim = Anim::Fail;
                        sfx.write(Sfx::Fail);
                    }
                }
                sfx.write(Sfx::Coin);
                st.phase = Phase::Rest;
                st.t = 0.0;
                st.len = REST_T;
            }
        }
        Phase::Rest if st.t >= st.len => {
            if st.alive().len() <= 1 {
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

/// Тень растёт, пока играет музыка; в последние `FALL_T` в неё падает табуретка. И магнитола молчит,
/// пока табуретки на земле.
fn stool_fall(
    st: Option<Res<St>>,
    hush: Option<ResMut<Hush>>,
    mut bodies: Query<(&mut Transform, &mut Visibility), (With<StoolBody>, Without<StoolShadow>)>,
    mut shadows: Query<&mut Transform, (With<StoolShadow>, Without<StoolBody>)>,
) {
    let Some(st) = st else { return };
    if let Some(mut h) = hush {
        h.0 = st.phase != Phase::Music && !st.end.over();
    }
    let g = st.shadow().unwrap_or(0.0);
    for mut tf in &mut shadows {
        tf.scale = Vec3::splat(0.3 + 0.7 * g);
    }
    // 1 — ещё в небе, 0 — на земле
    let k = if st.phase == Phase::Music { ((MUSIC_T - st.t) / FALL_T).clamp(0.0, 1.0) } else { 0.0 };
    for (mut tf, mut vis) in &mut bodies {
        tf.translation.y = 3.0 + 70.0 * k * k;
        *vis = if k < 1.0 { Visibility::Inherited } else { Visibility::Hidden };
    }
}

/// Колокол над магнитолой, пока можно садиться: точки по кругу гаснут, к концу он качается.
fn bell(time: Res<Time>, st: Option<Res<St>>, mut bell: Query<(&mut Transform, &mut Visibility), With<Bell>>, mut dots: Query<(&BellDot, &mut Visibility), Without<Bell>>) {
    let Some(st) = st else { return };
    let Ok((mut tf, mut vis)) = bell.single_mut() else { return };
    let on = st.phase == Phase::Grab && !st.end.over();
    *vis = if on { Visibility::Inherited } else { Visibility::Hidden };
    let left = (st.len - st.t).max(0.0);
    let swing = if left < 1.5 { (time.elapsed_secs() * 30.0).sin_x() * 0.3 } else { 0.0 };
    tf.rotation = Quat::from_rotation_z(swing);
    let lit = (left / GRAB_T * BELL_DOTS as f32).ceil() as usize;
    for (d, mut v) in &mut dots {
        *v = if d.0 < lit { Visibility::Inherited } else { Visibility::Hidden };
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

/// Боты идут к теням, как только те появились, предпочитают свободные места, занятые отбивают толчком;
/// сидящий отталкивает того, кто лезет на его табуретку.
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
    let mut all: Vec<(usize, Vec2, bool, bool, f32, f32)> = q.iter().map(|(b, tf)| (b.i, pos(tf), b.out, st.seat[b.i].is_some(), b.cd, b.push_cd)).collect();
    all.sort_by_key(|x| x.0);
    for &(i, p, out, seated, cd, pcd) in &all {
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
                    let s = if occupied { s + Vec2::Y * 5.0 } else { s };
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
    let corpses = [Vec2::new(0.0, -50.0), Vec2::new(-60.0, -40.0), Vec2::new(70.0, -60.0)];
    for _ in 0..20 {
        let v = place_stools(5, &corpses, &mut rng);
        assert_eq!(v.len(), 5);
        assert!(v.iter().all(|s| corpses.iter().all(|c| c.distance(*s) > CORPSE_R)));
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Stool>();
    r.comp::<StoolBody>();
    r.comp::<StoolShadow>();
    r.comp::<Boombox>();
    r.comp::<Bell>();
    r.comp::<BellDot>();
    r.res::<St>();
    r.res::<Brains>();
}
