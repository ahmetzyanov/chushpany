//! «Куча песка»: царь горы. Кто стоит на макушке, тому капают очки (толпой — делят поровну).
//! Склон тормозит, рывком сталкивают соседей.
use bevy::prelude::*;

use super::kit::*;
use super::shashlyk::Canvas;
use super::{on_screen, playing, Game};
use crate::art::{self, Art};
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
struct Crown;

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
        .add_systems(Update, crown.in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut images: ResMut<Assets<Image>>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    scenery::spawn_yard_backdrop(&mut commands, scope.clone());
    // куча: кольца песка от тёмного к светлому, крапинки
    let (w, h) = (PILE.x as i32 * 2 + 3, PILE.y as i32 * 2 + 3);
    let mut c = Canvas::new(w, h);
    let rings: [(f32, [u8; 3]); 4] = [(1.0, [0xb8, 0x93, 0x5a]), (0.75, [0xcf, 0xa9, 0x6a]), (0.5, [0xe0, 0xbd, 0x7c]), (TOP.x / PILE.x, [0xf0, 0xd2, 0x92])];
    for (k, col) in rings {
        c.ellipse(w / 2, h / 2, (PILE.x * k) as i32, (PILE.y * k) as i32, col);
    }
    let mut r = scenery::Lcg(5);
    for _ in 0..120 {
        let a = r.next() * std::f32::consts::TAU;
        let d = r.next().sqrt() * 0.95;
        c.set(w / 2 + (a.cos() * d * PILE.x) as i32, h / 2 + (a.sin() * d * PILE.y) as i32, [0x9a, 0x78, 0x48]);
    }
    commands.spawn((Sprite { image: c.image(&mut images), ..default() }, Transform::from_translation(CENTER.extend(3.0)), scope.clone()));
    // совок и ведёрко на макушке
    let shovel = art::make(&mut images, &["..k", ".k.", "rr.", "rr."], &[('k', art::K), ('r', [0xd8, 0x40, 0x40])]);
    commands.spawn((Sprite { image: shovel, ..default() }, Transform::from_translation((CENTER + Vec2::new(6.0, 2.0)).extend(3.1)), scope.clone()));
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU + 0.3;
        let p = CENTER + Vec2::new(a.cos() * 120.0, a.sin() * 30.0);
        let e = spawn_critter(&mut commands, &art, &roster, i, p.clamp(MIN, MAX).round());
        commands.entity(e).insert((Body::new(i), scope.clone()));
    }
    let crown_img = art::make(&mut images, &["y.y.y", "yyyyy", "kkkkk"], &[('k', art::K), ('y', [0xff, 0xd6, 0x6b])]);
    commands.spawn((Crown, Sprite { image: crown_img, ..default() }, Transform::from_xyz(0.0, 0.0, 40.0), Visibility::Hidden, scope));
    commands.insert_resource(St { score: vec![0.0; n], end: End::default() });
    commands.insert_resource(Brains(vec![Brain::default(); n]));
    hud.0 = String::new();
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
    walk(&mut list, &intents, dt, SPEED, MIN, MAX, |_, p| {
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

/// Корона над тем, кто один на макушке.
fn crown(critters: Query<(&Body, &Transform), Without<Crown>>, mut q: Query<(&mut Transform, &mut Visibility), With<Crown>>) {
    let Ok((mut tf, mut vis)) = q.single_mut() else { return };
    let kings: Vec<Vec2> = critters.iter().map(|(_, t)| pos(t)).filter(|&p| on_top(p)).collect();
    if let [k] = kings[..] {
        tf.translation = (k + Vec2::new(0.0, 26.0)).round().extend(40.0);
        *vis = Visibility::Inherited;
    } else {
        *vis = Visibility::Hidden;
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
    r.comp::<Crown>();
    r.res::<St>();
    r.res::<Brains>();
}
