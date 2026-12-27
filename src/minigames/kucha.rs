//! «Куча песка»: царь горы. Кто стоит на макушке, тому капают очки (толпой — делят поровну).
//! Склон тормозит, рывком сталкивают соседей.
use bevy::prelude::*;

use super::kit::*;
use super::{on_screen, playing, Game};
use crate::art::{Art, Sheet};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::scenery;

const G: Game = Game::Kucha;
const SPEED: f32 = 64.0;
const MIN: Vec2 = Vec2::new(-150.0, -84.0);
const MAX: Vec2 = Vec2::new(150.0, -18.0);
const CENTER: Vec2 = Vec2::new(0.0, -50.0);
/// Куча: полуоси подножия и макушки.
const PILE: Vec2 = Vec2::new(46.0, 26.0);
const TOP: Vec2 = Vec2::new(13.0, 7.5);
const SLOPE: f32 = 0.6;

#[derive(Resource, Clone)]
struct St {
    score: Vec<f32>,
    end: End,
}

#[derive(Component, Clone)]
enum Meter {
    Sand(usize),
    Grain(usize),
    Crown(usize),
}

#[derive(Resource, Default, Clone)]
struct Brains(Vec<Brain>);

#[derive(Clone, Default)]
struct Brain {
    aim: Vec2,
    aim_t: f32,
}

/// Насколько точка внутри эллипса (1 — на краю).
fn ell(p: Vec2, r: Vec2) -> f32 {
    ((p - CENTER) / r).length()
}

fn on_top(p: Vec2) -> bool {
    ell(p, TOP) <= 1.0
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, meters.in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    scenery::backdrop(&mut commands, G.info().key, scope.clone());
    // В hill.svg обе границы концентричны. За подножием ещё по 6 единиц на тень и камни.
    let hill = Sprite { image: art.hill.clone(), custom_size: Some((PILE + Vec2::splat(6.0)) * 2.0), ..default() };
    commands.spawn((hill, Transform::from_translation(CENTER.extend(3.0)), scope.clone()));
    let rim = Sprite { image: art.ring_hd.clone(), color: crate::ui::KEY, custom_size: Some(TOP * 2.0), ..default() };
    commands.spawn((rim, Transform::from_translation(CENTER.extend(3.05)), scope.clone()));
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU + 0.3;
        let p = CENTER + Vec2::new(a.cos_x() * 120.0, a.sin_x() * 30.0);
        let e = spawn_critter(&mut commands, &art, &roster, i, p.clamp(MIN, MAX).round());
        commands.entity(e).insert((Body::new(i), scope.clone())).with_children(|p| {
            p.spawn((Sprite::from_color(crate::palette::INK, Vec2::new(24.0, 4.0)), Transform::from_xyz(0.0, 26.0, 20.0)));
            p.spawn((Meter::Sand(i), Sprite::from_color(crate::palette::LAMP, Vec2::new(1.0, 2.0)), Transform::from_xyz(-11.0, 26.0, 20.1)));
            p.spawn((Meter::Grain(i), Sprite::from_color(crate::palette::CREAM, Vec2::splat(2.0)), Transform::from_xyz(0.0, 30.0, 20.2), Visibility::Hidden));
            p.spawn((Meter::Crown(i), art.prop(Sheet::Wardrobe, 4, 11.0), Transform::from_xyz(0.0, 37.0, 20.3), Visibility::Hidden));
        });
    }
    commands.insert_resource(St { score: vec![0.0; n], end: End::default() });
    commands.insert_resource(Brains(vec![Brain::default(); n]));
    hud.0 = String::new();
}

#[allow(clippy::too_many_arguments)]
fn logic(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<RoundClock>,
    (effects, intents): (Res<Effects>, Res<Intents>),
    roster: Res<Roster>,
    mut st: ResMut<St>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut hud: ResMut<HudLine>,
    mut q: Query<(&mut Body, &mut Transform, &mut Critter)>,
) {
    let dt = time.delta_secs().min(0.1);
    let mut list = sorted(&mut q);
    if st.end.over() {
        return;
    }
    for (b, _, _) in list.iter_mut() {
        if b.try_dash(&intents) {
            sfx.write(Sfx::Whoosh);
        }
    }
    walk(&mut list, &effects, &intents, dt, SPEED, MIN, MAX, |_, p| {
        let e = ell(p, PILE);
        if e < 1.0 && !on_top(p) { SLOPE } else { 1.0 }
    });
    for (_, v) in shoves(&mut list) {
        sfx.write(Sfx::Hit);
        let p = pos(&list[v].1);
        burst(&mut commands, &mut rng, p + Vec2::new(0.0, 2.0), Color::srgb(0.88, 0.74, 0.49), 6, 40.0, 25.0);
    }
    let kings: Vec<usize> = list.iter().filter(|(_, tf, _)| on_top(pos(tf))).map(|(b, _, _)| b.i).collect();
    for &k in &kings {
        st.score[k] += dt / kings.len() as f32;
    }
    if clock.time_up() {
        st.end.mark(&clock);
        let best = st.score.iter().copied().fold(0.0, f32::max);
        for (b, _, c) in list.iter_mut() {
            c.anim = if st.score[b.i] >= best - 0.01 { Anim::Win } else { Anim::Idle };
        }
        sfx.write(Sfx::Win);
    }
    let lead = (0..st.score.len()).max_by(|&a, &c| st.score[a].total_cmp(&st.score[c]).then(c.cmp(&a))).unwrap_or(0);
    let king = if kings.len() == 1 { format!(" · царь: {}", roster.players[kings[0]].name) } else if kings.len() > 1 { " · на макушке толпа".into() } else { String::new() };
    hud.0 = match roster.me() {
        Some(m) => format!("Ты: {:.0} · лучший {:.0}{king}", st.score[m], st.score[lead]),
        None => format!("{} {:.0}{king}", roster.players[lead].name, st.score[lead]),
    };
}

fn finish(clock: Res<RoundClock>, roster: Res<Roster>, mut st: ResMut<St>, mut out: MessageWriter<RoundOver>) {
    if !st.end.due(&clock) {
        return;
    }
    let mut r = RoundOver::from_scores(&st.score);
    let best: Vec<usize> = roster.ids().filter(|&i| r.places[i] == 0).collect();
    r.note = Some(format!("Царь горы: {}", names(&roster, best)));
    out.write(r);
}

fn meters(clock: Res<RoundClock>, st: Option<Res<St>>, players: Query<(&Body, &Transform)>, mut q: Query<(&Meter, &mut Transform, &mut Visibility), Without<Body>>) {
    let Some(st) = st else { return };
    let best = st.score.iter().copied().fold(0.0, f32::max);
    for (meter, mut tf, mut vis) in &mut q {
        let show = match *meter {
            Meter::Sand(i) => {
                let width = 22.0 * st.score[i] / clock.limit;
                tf.scale.x = width;
                tf.translation.x = (width - 22.0) / 2.0;
                width > 0.0
            }
            Meter::Grain(i) => {
                tf.translation.y = 33.0 - (clock.elapsed * 3.0).fract() * 6.0;
                !st.end.over() && players.iter().any(|(b, t)| b.i == i && on_top(pos(t)))
            }
            Meter::Crown(i) => best > 0.0 && st.score[i] >= best - 1e-4,
        };
        *vis = if show { Visibility::Inherited } else { Visibility::Hidden };
    }
}

/// Боты: лезут на макушку; наверху сталкивают соседей, внизу — тех, кто занял макушку.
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
    let mut all: Vec<(usize, Vec2, f32)> = q.iter().map(|(b, tf)| (b.i, pos(tf), b.cd)).collect();
    all.sort_by_key(|x| x.0);
    for &(i, p, cd) in &all {
        if !roster.players[i].is_bot {
            continue;
        }
        if st.end.over() {
            intents.set(i, Intent::default());
            continue;
        }
        let sk = skill.get(i);
        let b = &mut brains.0[i];
        b.aim_t -= dt;
        if b.aim_t <= 0.0 {
            b.aim_t = rng.range(0.5, 1.5);
            b.aim = CENTER + Vec2::new(rng.range(-TOP.x, TOP.x), rng.range(-TOP.y, TOP.y)) * 0.6;
        }
        let mut it = Intent { mv: bot_steer(&mut rng, p, b.aim, sk), ..default() };
        // ближний соперник на макушке или рядом с ней
        let rival = all.iter().filter(|x| x.0 != i && ell(x.1, TOP) < 1.6).min_by(|a, c| a.1.distance(p).total_cmp(&c.1.distance(p)));
        if let Some(&(_, rp, _)) = rival {
            let d = rp.distance(p);
            if d < 22.0 && cd <= 0.0 && rng.chance(0.03 + 0.12 * sk) {
                it.mv = (rp - p).normalize_or_zero();
                it.action = true;
            } else if !on_top(p) && d < 40.0 {
                it.mv = bot_steer(&mut rng, p, rp, sk);
            }
        }
        // сонные иногда отвлекаются
        if rng.chance((1.0 - sk) * 0.02) {
            b.aim = p + Vec2::new(rng.range(-40.0, 40.0), rng.range(-15.0, 15.0));
            b.aim_t = rng.range(0.5, 1.0);
        }
        intents.set(i, it);
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Meter>();
    r.res::<St>();
    r.res::<Brains>();
}
