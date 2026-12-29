//! «Скакалка»: двое крутят длинную скакалку, все прыгают в ряд. Верёвка проходит у ног —
//! кто в этот миг не в воздухе, тот выбыл. Крутят всё быстрее.
use bevy::prelude::*;

use super::kit::*;
use super::{on_screen, playing, Game};
use crate::art::{Art, CHARACTERS};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;
use crate::scenery;

const G: Game = Game::Skakalka;
const GROUND: f32 = -60.0;
const HANDS: Vec2 = Vec2::new(150.0, -44.0);
/// Радиус размаха: внизу верёвка у земли.
const SWING: f32 = HANDS.y - GROUND;
const JUMP_V: f32 = 100.0;
const GRAVITY: f32 = 480.0;
/// В воздухе, если выше этого.
const CLEAR: f32 = 2.5;
const SEGMENTS: usize = 72;
const PI: f32 = std::f32::consts::PI;
const TAU: f32 = std::f32::consts::TAU;

#[derive(Resource, Clone)]
struct St {
    /// Фаза верёвки: 0 — наверху, π — у ног.
    phase: f32,
    jumps: Vec<u32>,
    out_at: Vec<Option<f32>>,
    end: End,
}

impl St {
    /// Период оборота: с 1,5 с до 0,58 с (прыжок длится 0,42 с — успеть можно).
    fn period(elapsed: f32) -> f32 {
        if elapsed < 1.8 { 3.6 } else { (1.5 - (elapsed - 1.8) * 0.03).max(0.58) }
    }
}

#[derive(Component, Clone)]
struct Jumper {
    i: usize,
    x: f32,
    h: f32,
    vy: f32,
    hop: Early,
}

#[derive(Component, Clone)]
struct RopeBit(usize);

#[derive(Resource, Default, Clone)]
struct Brains(Vec<Brain>);

#[derive(Clone, Default)]
struct Brain {
    /// На каком обороте уже прыгнул.
    turn: i32,
    err: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, rope.in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    scenery::backdrop(&mut commands, G.info().key, scope.clone());
    // крутят двое со двора, не из игроков
    let used: Vec<usize> = roster.players.iter().map(|p| p.character).collect();
    let mut spare = (0..CHARACTERS.len()).filter(|c| !used.contains(c));
    let (a, b) = (spare.next().unwrap_or(0), spare.next().unwrap_or(1));
    for (c, s) in [(a, -1.0), (b, 1.0)] {
        let e = spawn_critter_look(&mut commands, &art, c, 0, 0, None, Vec2::new(s * (HANDS.x + 4.0), GROUND));
        commands.entity(e).insert(scope.clone()).remove::<YSort>();
        commands.entity(e).entry::<Critter>().and_modify(move |mut cr| cr.facing_left = s > 0.0);
        commands.entity(e).entry::<Transform>().and_modify(|mut t| t.translation.z = 10.0);
    }
    let spacing = (200.0 / n as f32).min(26.0);
    for i in 0..n {
        let x = ((i as f32 - (n as f32 - 1.0) / 2.0) * spacing).round();
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, GROUND));
        commands.entity(e).insert((Jumper { i, x, h: 0.0, vy: 0.0, hop: default() }, scope.clone())).remove::<YSort>();
        commands.entity(e).entry::<Critter>().and_modify(move |mut c| c.facing_left = i % 2 == 1);
    }
    for k in 0..SEGMENTS {
        commands
            .spawn((RopeBit(k), Sprite::from_color(Color::srgb(1.0, 0.61, 0.32), Vec2::new(1.0, 1.3)), Transform::default(), scope.clone()))
            .with_child((Sprite::from_color(palette::INK, Vec2::new(1.0, 2.6)), Transform::from_xyz(0.0, 0.0, -0.01)));
    }
    commands.insert_resource(St { phase: 0.0, jumps: vec![0; n], out_at: vec![None; n], end: End::default() });
    commands.insert_resource(Brains(vec![Brain { turn: -1, err: 0.0 }; n]));
    hud.0 = String::new();
}

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    intents: Res<Intents>,
    roster: Res<Roster>,
    mut st: ResMut<St>,
    mut sfx: MessageWriter<Sfx>,
    mut hud: ResMut<HudLine>,
    mut q: Query<(&mut Jumper, &mut Transform, &mut Critter)>,
) {
    let dt = time.delta_secs().min(0.1);
    let mut list: Vec<_> = q.iter_mut().collect();
    list.sort_by_key(|x| x.0.i);
    if st.end.over() {
        return;
    }
    for (j, tf, c) in list.iter_mut() {
        if st.out_at[j.i].is_some() {
            continue;
        }
        let it = intents.get(j.i);
        let j = &mut **j;
        if j.hop.take(it.tap(), j.h <= 0.0, dt) {
            j.vy = JUMP_V;
            sfx.write(Sfx::Jump);
        }
        if j.h > 0.0 || j.vy > 0.0 {
            j.vy -= GRAVITY * dt;
            j.h = (j.h + j.vy * dt).max(0.0);
            if j.h <= 0.0 {
                j.vy = 0.0;
            }
        }
        tf.translation.y = GROUND + j.h;
        c.anim = if j.h > 0.0 { Anim::Run } else { Anim::Idle };
    }
    let before = st.phase;
    st.phase += TAU / St::period(clock.elapsed) * dt;
    // верёвка прошла у ног
    let bottom = |p: f32| ((p - PI) / TAU).floor();
    if bottom(st.phase) > bottom(before) {
        let mut hit = false;
        for (j, _, c) in list.iter_mut() {
            if st.out_at[j.i].is_some() {
                continue;
            }
            if j.h < CLEAR {
                st.out_at[j.i] = Some(clock.elapsed);
                c.anim = Anim::Fail;
                hit = true;
            } else {
                st.jumps[j.i] += 1;
            }
        }
        sfx.write(if hit { Sfx::Fail } else { Sfx::Click });
    }
    let alive = st.out_at.iter().filter(|o| o.is_none()).count();
    if alive <= 1 && st.out_at.len() > 1 || clock.time_up() {
        st.end.mark(&clock);
        for (j, _, c) in list.iter_mut() {
            if st.out_at[j.i].is_none() {
                c.anim = Anim::Win;
            }
        }
        sfx.write(Sfx::Win);
    }
    hud.0 = match roster.me() {
        Some(m) if st.out_at[m].is_some() => format!("Ты запутался · в игре {alive}"),
        Some(m) => format!("Прыжков: {} · в игре {alive}", st.jumps[m]),
        None => format!("В игре: {alive}"),
    };
}

fn finish(clock: Res<RoundClock>, roster: Res<Roster>, mut st: ResMut<St>, mut out: MessageWriter<RoundOver>) {
    if !st.end.due(&clock) {
        return;
    }
    let mut r = by_survival(&st.out_at, |_| 0.0);
    let alive: Vec<usize> = roster.ids().filter(|&i| st.out_at[i].is_none()).collect();
    r.note = Some(if alive.is_empty() { "Запутались все".into() } else { format!("Допрыгал: {}", names(&roster, alive)) });
    out.write(r);
}

/// Верёвка: дуга от руки к руке, крутится вокруг оси; спереди — поверх зверьков, сзади — за ними.
fn rope(clock: Res<RoundClock>, st: Option<Res<St>>, mut q: Query<(&RopeBit, &mut Transform, &mut Sprite)>) {
    let Some(st) = st else { return };
    let (c, s) = (st.phase.cos_x(), st.phase.sin_x());
    let until = (PI - st.phase).rem_euclid(TAU) * St::period(clock.elapsed) / TAU;
    let jump = (0.04..=0.36).contains(&until);
    for (b, mut tf, mut sprite) in &mut q {
        sprite.color = if jump { Color::srgb(0.35, 1.0, 0.42) } else { Color::srgb(1.0, 0.61, 0.32) };
        let u = (b.0 as f32 + 0.5) / SEGMENTS as f32;
        let x = -HANDS.x + u * 2.0 * HANDS.x;
        // Все прыгуны стоят в пределах ±100. В нижней точке весь этот участок касается
        // земли одновременно, к рукам верёвка уходит по плавной дуге.
        let tip = (x.abs() - 100.0).max(0.0) / (HANDS.x - 100.0);
        let y = HANDS.y + SWING * (1.0 - tip * tip) * c;
        let seg = 2.0 * HANDS.x / SEGMENTS as f32;
        let slope = -2.0 * SWING * c * tip * x.signum() / (HANDS.x - 100.0);
        tf.translation = Vec3::new(x, y, if s > 0.0 { 15.0 } else { 5.0 });
        tf.rotation = Quat::from_rotation_z(slope.atan2_x(1.0));
        tf.scale.x = seg * (1.0 + slope * slope).sqrt() + 0.5;
        tf.scale.y = if jump { 1.9 } else { 0.9 + 0.26 * s };
    }
}

/// Боты прыгают, когда до низа остаётся полпрыжка, с ошибкой по умению.
fn bots(clock: Res<RoundClock>, roster: Res<Roster>, skill: Res<BotSkill>, st: Res<St>, mut brains: ResMut<Brains>, mut intents: ResMut<Intents>, mut rng: ResMut<GameRng>, q: Query<&Jumper>) {
    let w = TAU / St::period(clock.elapsed);
    let air = 2.0 * JUMP_V / GRAVITY;
    // сколько до ближайшего низа и какой это оборот
    let to_bottom = (PI - st.phase).rem_euclid(TAU) / w;
    let turn = ((st.phase - PI) / TAU).floor() as i32 + 1;
    for j in &q {
        let i = j.i;
        if !roster.players[i].is_bot {
            continue;
        }
        let mut it = Intent::default();
        if st.out_at[i].is_none() && !st.end.over() {
            let sk = skill.get(i);
            let b = &mut brains.0[i];
            if b.turn != turn && to_bottom > air * 0.9 {
                // новый оборот: ошибка на этот прыжок; иногда зевнул (чаще, когда крутят быстро)
                let blunder = (0.01 + (1.0 - sk) * 0.05) * 1.5 / St::period(clock.elapsed);
                b.err = if rng.chance(blunder) { 0.3 * if rng.chance(0.5) { 1.0 } else { -1.0 } } else { rng.range(-1.0, 1.0) * (0.02 + (1.0 - sk) * 0.08) };
            }
            if b.turn != turn && j.h <= 0.0 && to_bottom <= air * 0.5 + b.err {
                b.turn = turn;
                it.jump = true;
            }
        }
        intents.set(i, it);
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Jumper>();
    r.comp::<RopeBit>();
    r.res::<St>();
    r.res::<Brains>();
}
