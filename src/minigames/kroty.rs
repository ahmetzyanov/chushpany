//! «Кроты»: бей крота. На грядках вылезают кроты: подбеги и стукни. Крот +1, золотой +3,
//! ёжик колется (−1 и оглушает). Кто больше настучал, тот и молодец.
use bevy::prelude::*;

use super::kit::*;
use super::shashlyk::Canvas;
use super::{on_screen, playing, Game};
use crate::art::{self, Art};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;
use crate::scenery;

const G: Game = Game::Kroty;
const SPEED: f32 = 72.0;
const MIN: Vec2 = Vec2::new(-150.0, -86.0);
const MAX: Vec2 = Vec2::new(150.0, -20.0);
const COLS: usize = 5;
const ROWS: usize = 3;
const WHACK_R: f32 = 10.0;
const WHACK_CD: f32 = 0.35;
const POINTS: [i32; 4] = [0, 1, 3, -1];
const STUN: f32 = 1.0;

/// Нора: кто сидит (0 никто, 1 крот, 2 золотой, 3 ёжик), сколько ему ещё и сколько уже.
#[derive(Clone, Copy, Default)]
struct Hole {
    kind: u8,
    left: f32,
    age: f32,
}

#[derive(Resource, Clone)]
struct St {
    holes: Vec<Hole>,
    score: Vec<i32>,
    spawn_t: f32,
    end: End,
    imgs: [Handle<Image>; 3],
}

fn hole_pos(k: usize) -> Vec2 {
    let (c, r) = (k % COLS, k / COLS);
    Vec2::new(-112.0 + 56.0 * c as f32 + if r == 1 { 14.0 } else { 0.0 }, -76.0 + 22.0 * r as f32)
}

#[derive(Component, Clone)]
struct Mole(usize);

#[derive(Resource, Default, Clone)]
struct Brains(Vec<Brain>);

#[derive(Clone, Default)]
struct Brain {
    think: f32,
    goal: Option<usize>,
    home: Vec2,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (holes, logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, moles.in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut images: ResMut<Assets<Image>>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    scenery::spawn_yard_backdrop(&mut commands, scope.clone());
    // огород: земля и борозды
    commands.spawn((Sprite::from_color(palette::MUD, Vec2::new(312.0, 72.0)), Transform::from_xyz(0.0, -52.0, 1.5), scope.clone()));
    for r in 0..ROWS {
        let y = hole_pos(r * COLS).y;
        commands.spawn((Sprite::from_color(Color::srgb(0.36, 0.29, 0.23), Vec2::new(300.0, 3.0)), Transform::from_xyz(0.0, y - 4.0, 1.6), scope.clone()));
        for x in (-148..150).step_by(9) {
            commands.spawn((Sprite::from_color(palette::GRASS, Vec2::new(2.0, 3.0)), Transform::from_xyz(x as f32 + (r * 3) as f32, y + 6.0, 1.7), scope.clone()));
        }
    }
    let mut c = Canvas::new(13, 6);
    c.ellipse(6, 3, 6, 2, [0x2a, 0x20, 0x1a]);
    let hole = c.image(&mut images);
    let mole = art::make(&mut images, &[".kkkk.", "kbbbbk", "kbwbwk", "kbppbk", "kbbbbk"], &[('k', art::K), ('b', [0x5a, 0x48, 0x52]), ('w', [0xff, 0xff, 0xff]), ('p', [0xf5, 0xb3, 0xa6])]);
    let gold = art::make(&mut images, &[".kkkk.", "kyyyyk", "kywywk", "kyppyk", "kyyyyk"], &[('k', art::K), ('y', [0xff, 0xd6, 0x6b]), ('w', [0xff, 0xff, 0xff]), ('p', [0xf5, 0xb3, 0xa6])]);
    let hedgehog = art::make(&mut images, &["k.k.k.", "kkkkkk", "kssssk", "kswsbk", "kssspk"], &[('k', art::K), ('s', [0x7a, 0x6a, 0x5a]), ('w', [0xff, 0xff, 0xff]), ('b', [0x1e, 0x1a, 0x22]), ('p', [0xf5, 0xb3, 0xa6])]);
    for k in 0..COLS * ROWS {
        let p = hole_pos(k);
        commands.spawn((Sprite { image: hole.clone(), ..default() }, Transform::from_translation(p.extend(1.8)), scope.clone()));
        commands.spawn((Mole(k), Sprite { image: mole.clone(), ..default() }, Transform::from_translation((p + Vec2::new(0.0, 3.0)).extend(1.9)), Visibility::Hidden, scope.clone()));
    }
    for i in 0..n {
        let x = -130.0 + 260.0 * (i as f32 + 0.5) / n as f32;
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, -64.0 + (i % 2) as f32 * 20.0).round());
        commands.entity(e).insert((Body::new(i), scope.clone()));
    }
    commands.insert_resource(St { holes: vec![Hole::default(); COLS * ROWS], score: vec![0; n], spawn_t: 0.4, end: End::default(), imgs: [mole, gold, hedgehog] });
    commands.insert_resource(Brains(vec![Brain::default(); n]));
    hud.0 = String::new();
}

/// Кроты вылезают и прячутся; со временем чаще и быстрее.
fn holes(time: Res<Time>, clock: Res<RoundClock>, roster: Res<Roster>, mut st: ResMut<St>, mut rng: ResMut<GameRng>) {
    let dt = time.delta_secs().min(0.1);
    if st.end.over() {
        return;
    }
    for h in st.holes.iter_mut() {
        if h.kind != 0 {
            h.left -= dt;
            h.age += dt;
            if h.left <= 0.0 {
                *h = Hole::default();
            }
        }
    }
    let k = (clock.elapsed / clock.limit).clamp(0.0, 1.0);
    st.spawn_t -= dt;
    if st.spawn_t <= 0.0 && clock.left() > 1.0 {
        st.spawn_t = (0.55 - 0.25 * k) / (0.6 + 0.12 * roster.len() as f32) * rng.range(0.7, 1.3);
        let empty: Vec<usize> = (0..st.holes.len()).filter(|&h| st.holes[h].kind == 0).collect();
        if let Some(h) = rng.pick(&empty) {
            let roll = rng.f();
            let kind = if roll < 0.1 { 2 } else if roll < 0.3 { 3 } else { 1 };
            st.holes[h] = Hole { kind, left: rng.range(1.0, 1.6) - 0.35 * k, age: 0.0 };
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn logic(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<RoundClock>,
    intents: Res<Intents>,
    roster: Res<Roster>,
    mut effects: ResMut<Effects>,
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
    walk(&mut list, &intents, dt, SPEED, MIN, MAX, |_, _| 1.0);
    for (b, tf, c) in list.iter_mut() {
        if effects.stunned(b.i) {
            c.anim = Anim::Fail;
        }
        if !intents.get(b.i).action || b.cd > 0.0 {
            continue;
        }
        b.cd = WHACK_CD;
        let p = pos(tf);
        let near = (0..st.holes.len()).filter(|&h| st.holes[h].kind != 0).map(|h| (h, hole_pos(h).distance(p))).filter(|x| x.1 < WHACK_R).min_by(|a, b| a.1.total_cmp(&b.1));
        let swing = p + Vec2::new(if c.facing_left { -6.0 } else { 6.0 }, 6.0);
        match near {
            Some((h, _)) => {
                let kind = st.holes[h].kind;
                st.score[b.i] += POINTS[kind as usize];
                st.holes[h] = Hole::default();
                if kind == 3 {
                    effects.stun(b.i, STUN);
                    sfx.write(Sfx::Hit);
                } else {
                    sfx.write(if kind == 2 { Sfx::Coin } else { Sfx::Thud });
                    burst(&mut commands, &mut rng, hole_pos(h) + Vec2::new(0.0, 4.0), palette::LAMP, 6, 50.0, 25.0);
                }
            }
            None => {
                sfx.write(Sfx::Click);
                burst(&mut commands, &mut rng, swing, palette::MUD, 3, 30.0, 25.0);
            }
        }
    }
    if clock.time_up() {
        st.end.mark(&clock);
        let best = st.score.iter().copied().max().unwrap_or(0);
        for (b, _, c) in list.iter_mut() {
            c.anim = if st.score[b.i] == best { Anim::Win } else { Anim::Idle };
        }
        sfx.write(Sfx::Win);
    }
    let best = st.score.iter().copied().max().unwrap_or(0);
    hud.0 = match roster.me() {
        Some(m) => format!("Кротов: {} · лучший {best}", st.score[m]),
        None => format!("Лучший: {best}"),
    };
}

fn finish(clock: Res<RoundClock>, roster: Res<Roster>, mut st: ResMut<St>, mut out: MessageWriter<RoundOver>) {
    if !st.end.due(&clock) {
        return;
    }
    let scores: Vec<f32> = st.score.iter().map(|&s| s as f32).collect();
    let mut r = RoundOver::from_scores(&scores);
    let best: Vec<usize> = roster.ids().filter(|&i| r.places[i] == 0).collect();
    r.note = Some(format!("Гроза кротов: {} ({})", names(&roster, best), st.score.iter().max().unwrap_or(&0)));
    out.write(r);
}

/// Кто вылез — виден, первые 0,1 с поднимается из норы.
fn moles(st: Option<Res<St>>, mut q: Query<(&Mole, &mut Sprite, &mut Transform, &mut Visibility)>) {
    let Some(st) = st else { return };
    for (m, mut s, mut tf, mut vis) in &mut q {
        let h = st.holes[m.0];
        if h.kind == 0 {
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Inherited;
        s.image = st.imgs[h.kind as usize - 1].clone();
        let rise = (h.age / 0.1).min(1.0).min(h.left / 0.1);
        tf.translation.y = (hole_pos(m.0).y - 3.0 + 6.0 * rise).round();
    }
}

/// Боты: к кроту, до которого успеют (ценность / время), стучат вблизи. Ёжика обходят,
/// но сонные иногда путают.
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
        b.think -= dt;
        if b.think <= 0.0 {
            b.think = rng.range(0.08, 0.18) + (1.0 - sk) * 0.15;
            let react = 0.12 + (1.0 - sk) * 0.35;
            let confuse = rng.chance((1.0 - sk) * 0.2);
            b.goal = (0..st.holes.len())
                .filter(|&h| {
                    let o = st.holes[h];
                    o.kind != 0 && (o.kind != 3 || confuse) && o.age >= react && hole_pos(h).distance(p) / SPEED < o.left
                })
                .map(|h| {
                    let d = hole_pos(h).distance(p);
                    let rival = all.iter().any(|&(j, q, _)| j != i && q.distance(hole_pos(h)) + 6.0 < d);
                    let v = POINTS[st.holes[h].kind.min(2) as usize] as f32 / (d / SPEED + 0.3) * if rival { 0.4 } else { 1.0 };
                    (h, v)
                })
                .max_by(|a, c| a.1.total_cmp(&c.1))
                .map(|x| x.0);
            if b.goal.is_none() && rng.chance(0.3) {
                b.home = Vec2::new(rng.range(-110.0, 110.0), rng.range(-70.0, -36.0));
            }
        }
        let mut it = Intent::default();
        match b.goal.filter(|&h| st.holes[h].kind != 0) {
            Some(h) => {
                let hp = hole_pos(h);
                it.mv = bot_steer(&mut rng, p, hp, sk);
                if hp.distance(p) < WHACK_R - 2.0 && cd <= 0.0 {
                    it.action = true;
                    it.mv = Vec2::ZERO;
                }
            }
            None => it.mv = bot_steer(&mut rng, p, b.home, sk) * 0.5,
        }
        intents.set(i, it);
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Mole>();
    r.res::<St>();
    r.res::<Brains>();
}
