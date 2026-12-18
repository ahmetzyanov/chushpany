//! «Дуэль»: кто быстрее (как «Quick Draw»). Ждут сигнала: зажглось окно — стреляй из водяного
//! пистолета по своей банке. Кошка в окне — обман. Раньше сигнала — фальстарт. Пять выстрелов.
use bevy::prelude::*;

use super::kit::*;
use super::{on_screen, playing, Game};
use crate::art::{self, Art};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;
use crate::scenery;

const G: Game = Game::Duel;
const GROUND: f32 = -68.0;
const FENCE_Y: f32 = -40.0;
const WINDOW: Vec2 = Vec2::new(0.0, 24.0);
const SHOTS: u32 = 5;
/// После сигнала ждём выстрелов столько.
const FIRE_T: f32 = 1.5;
const REST_T: f32 = 1.6;
const FAKE_T: f32 = 0.6;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Wait,
    Fire,
    Rest,
}

#[derive(Resource, Clone)]
struct St {
    phase: Phase,
    t: f32,
    fire_at: f32,
    fake_at: Option<f32>,
    shot: u32,
    /// В этом выстреле: время реакции или фальстарт.
    took: Vec<Option<f32>>,
    foul: Vec<bool>,
    score: Vec<i32>,
    best: Vec<Option<f32>>,
    end: End,
}

impl St {
    fn fake_on(&self) -> bool {
        self.phase == Phase::Wait && self.fake_at.is_some_and(|f| self.t >= f && self.t < f + FAKE_T)
    }
}

#[derive(Component, Clone)]
struct Shooter(usize);
#[derive(Component, Clone)]
struct Can(usize);
#[derive(Component, Clone)]
struct Light;
#[derive(Component, Clone)]
struct Cat;

#[derive(Resource, Default, Clone)]
struct Brains(Vec<Brain>);

#[derive(Clone, Default)]
struct Brain {
    react: f32,
    /// Купится на кошку / нажмёт раньше времени в этот момент ожидания.
    jumpy: Option<f32>,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, look.in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn new_shot(st: &mut St, rng: &mut GameRng) {
    st.phase = Phase::Wait;
    st.t = 0.0;
    st.fire_at = rng.range(1.5, 4.0);
    st.fake_at = (st.fire_at > 2.0 && rng.chance(0.45)).then(|| rng.range(0.8, st.fire_at - FAKE_T - 0.3));
    st.took.iter_mut().for_each(|t| *t = None);
    st.foul.iter_mut().for_each(|f| *f = false);
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut images: ResMut<Assets<Image>>, mut rng: ResMut<GameRng>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    scenery::spawn_yard_backdrop(&mut commands, scope.clone());
    // окно бабы Зины: рама, тёмное стекло, свет, кошка
    commands.spawn((Sprite::from_color(palette::PANEL, Vec2::new(44.0, 34.0)), Transform::from_translation(WINDOW.extend(5.0)), scope.clone()));
    commands.spawn((Sprite::from_color(palette::INK, Vec2::new(36.0, 26.0)), Transform::from_translation(WINDOW.extend(5.1)), scope.clone()));
    commands.spawn((Light, Sprite::from_color(palette::LAMP, Vec2::new(32.0, 22.0)), Transform::from_translation(WINDOW.extend(5.2)), Visibility::Hidden, scope.clone()));
    commands.spawn((Sprite::from_color(palette::PANEL, Vec2::new(2.0, 26.0)), Transform::from_translation(WINDOW.extend(5.3)), scope.clone()));
    let cat = art::make(
        &mut images,
        &["k......k", "kk....kk", "kkkkkkkk", "kgkkkkgk", "kkkkkkkk", ".kkkkkk.", "..kkkk..", ".kkkkkk.", "kkkkkkkk"],
        &[('k', [0x0e, 0x0c, 0x10]), ('g', [0x8f, 0xd0, 0x7a])],
    );
    commands.spawn((Cat, Sprite { image: cat, ..default() }, Transform::from_translation((WINDOW + Vec2::new(-8.0, -5.0)).extend(5.4)), Visibility::Hidden, scope.clone()));
    // забор с банками
    commands.spawn((Sprite::from_color(Color::srgb(0.55, 0.42, 0.32), Vec2::new(300.0, 4.0)), Transform::from_xyz(0.0, FENCE_Y, 6.0), scope.clone()));
    for x in (-148..150).step_by(12) {
        commands.spawn((Sprite::from_color(Color::srgb(0.45, 0.34, 0.27), Vec2::new(3.0, 14.0)), Transform::from_xyz(x as f32, FENCE_Y - 6.0, 5.9), scope.clone()));
    }
    let spacing = (270.0 / n as f32).min(36.0);
    for i in 0..n {
        let x = ((i as f32 - (n as f32 - 1.0) / 2.0) * spacing).round();
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, GROUND));
        commands.entity(e).insert((Shooter(i), scope.clone()));
        commands.spawn((Can(i), Sprite { image: art.can.clone(), ..default() }, Transform::from_xyz(x, FENCE_Y + 4.0, 6.5), scope.clone()));
    }
    let mut st = St { phase: Phase::Wait, t: 0.0, fire_at: 0.0, fake_at: None, shot: 0, took: vec![None; n], foul: vec![false; n], score: vec![0; n], best: vec![None; n], end: End::default() };
    new_shot(&mut st, &mut rng);
    commands.insert_resource(st);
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
    mut q: Query<(&Shooter, &Transform, &mut Critter)>,
) {
    let dt = time.delta_secs().min(0.1);
    if st.end.over() {
        return;
    }
    let n = st.score.len();
    st.t += dt;
    let mut list: Vec<_> = q.iter_mut().collect();
    list.sort_by_key(|x| x.0 .0);
    match st.phase {
        Phase::Wait => {
            for (s, tf, c) in list.iter_mut() {
                let i = s.0;
                if intents.get(i).action && !st.foul[i] {
                    // фальстарт: облился сам
                    st.foul[i] = true;
                    st.score[i] -= 1;
                    c.anim = Anim::Fail;
                    burst(&mut commands, &mut rng, pos(tf) + Vec2::new(0.0, 14.0), palette::SKY_BLUE, 10, 50.0, 25.0);
                    sfx.write(Sfx::Splash);
                }
            }
            if st.t >= st.fire_at {
                st.phase = Phase::Fire;
                st.t = 0.0;
                sfx.write(Sfx::Go);
            }
        }
        Phase::Fire => {
            for (s, tf, c) in list.iter_mut() {
                let i = s.0;
                if intents.get(i).action && !st.foul[i] && st.took[i].is_none() {
                    st.took[i] = Some(st.t);
                    c.anim = Anim::Win;
                    // струя к своей банке
                    let from = pos(tf) + Vec2::new(0.0, 12.0);
                    for k in 0..5 {
                        let v = Vec2::new(0.0, 160.0) + Vec2::new(rng.range(-6.0, 6.0), k as f32 * 6.0);
                        spawn_particle(&mut commands, from, v, palette::SKY_BLUE, 0.18, 0.0, 26.0, 1.0);
                    }
                    sfx.write(Sfx::Splat);
                }
            }
            let waiting = (0..n).any(|i| !st.foul[i] && st.took[i].is_none());
            if !waiting || st.t >= FIRE_T {
                // очки: за место по скорости среди успевших (одинаковое время — одинаково)
                for i in 0..n {
                    let Some(t) = st.took[i] else { continue };
                    let faster = (0..n).filter(|&j| st.took[j].is_some_and(|u| u < t)).count();
                    st.score[i] += (n - faster) as i32;
                    st.best[i] = Some(st.best[i].map_or(t, |b| b.min(t)));
                }
                st.phase = Phase::Rest;
                st.t = 0.0;
            }
        }
        Phase::Rest => {
            if st.t >= REST_T {
                st.shot += 1;
                for (_, _, c) in list.iter_mut() {
                    c.anim = Anim::Idle;
                }
                if st.shot >= SHOTS {
                    st.end.mark(&clock);
                } else {
                    new_shot(&mut st, &mut rng);
                }
            }
        }
    }
    if clock.time_up() {
        st.end.mark(&clock);
    }
    if st.end.over() {
        let best = st.score.iter().copied().max().unwrap_or(0);
        for (s, _, c) in list.iter_mut() {
            c.anim = if st.score[s.0] == best { Anim::Win } else { Anim::Idle };
        }
        sfx.write(Sfx::Win);
    }
    let shot = (st.shot + 1).min(SHOTS);
    hud.0 = match roster.me() {
        Some(m) => {
            let last = match (st.phase, st.took[m], st.foul[m]) {
                (_, _, true) => " · фальстарт!".to_string(),
                (Phase::Rest, Some(t), _) => format!(" · {:.0} мс", t * 1000.0),
                _ => String::new(),
            };
            format!("Выстрел {shot}/{SHOTS} · очки {}{last}", st.score[m])
        }
        None => format!("Выстрел {shot}/{SHOTS}"),
    };
}

fn finish(clock: Res<RoundClock>, roster: Res<Roster>, mut st: ResMut<St>, mut out: MessageWriter<RoundOver>) {
    if !st.end.due(&clock) {
        return;
    }
    // ничья по очкам — у кого лучшая реакция
    let scores: Vec<f32> = (0..st.score.len()).map(|i| st.score[i] as f32 + st.best[i].map_or(0.0, |b| 0.5 / (1.0 + b))).collect();
    let mut r = RoundOver::from_scores(&scores);
    let fast = (0..st.best.len()).filter_map(|i| st.best[i].map(|b| (i, b))).min_by(|a, b| a.1.total_cmp(&b.1));
    r.note = fast.map(|(i, b)| format!("Самый быстрый выстрел: {} — {:.0} мс", roster.players[i].name, b * 1000.0));
    out.write(r);
}

/// Окно горит после сигнала, кошка — во время обмана; сбитые банки падают.
fn look(st: Option<Res<St>>, mut light: Query<&mut Visibility, (With<Light>, Without<Cat>)>, mut cat: Query<&mut Visibility, (With<Cat>, Without<Light>)>, mut cans: Query<(&Can, &mut Transform)>) {
    let Some(st) = st else { return };
    if let Ok(mut v) = light.single_mut() {
        *v = if st.phase != Phase::Wait { Visibility::Inherited } else { Visibility::Hidden };
    }
    if let Ok(mut v) = cat.single_mut() {
        *v = if st.fake_on() { Visibility::Inherited } else { Visibility::Hidden };
    }
    for (c, mut tf) in &mut cans {
        let hit = st.phase != Phase::Wait && st.took[c.0].is_some();
        tf.translation.y = if hit { FENCE_Y - 6.0 } else { FENCE_Y + 4.0 };
        tf.rotation = if hit { Quat::from_rotation_z(1.4) } else { Quat::IDENTITY };
    }
}

/// Боты: реакция по умению; иногда покупаются на кошку или нервничают.
fn bots(roster: Res<Roster>, skill: Res<BotSkill>, st: Res<St>, mut brains: ResMut<Brains>, mut intents: ResMut<Intents>, mut rng: ResMut<GameRng>) {
    for i in roster.ids() {
        if !roster.players[i].is_bot {
            continue;
        }
        let sk = skill.get(i);
        let b = &mut brains.0[i];
        let mut it = Intent::default();
        match st.phase {
            Phase::Rest => b.jumpy = None,
            Phase::Wait => {
                if b.jumpy.is_none() {
                    b.react = 0.16 + (1.0 - sk) * 0.25 + rng.range(0.0, 0.1);
                    // этот выстрел: купится ли на обман и через сколько после него
                    let fooled = st.fake_at.is_some() && rng.chance(0.04 + (1.0 - sk) * 0.3);
                    let nervous = rng.chance(0.02 * (1.0 - sk));
                    b.jumpy = if fooled { st.fake_at.map(|f| f + b.react) } else if nervous { Some(rng.range(0.5, st.fire_at)) } else { Some(f32::MAX) };
                }
                if b.jumpy.is_some_and(|j| st.t >= j) && !st.foul[i] {
                    it.action = true;
                    b.jumpy = Some(f32::MAX);
                }
            }
            Phase::Fire => {
                if st.t >= b.react && st.took[i].is_none() && !st.foul[i] {
                    it.action = true;
                }
            }
        }
        intents.set(i, it);
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Shooter>();
    r.comp::<Can>();
    r.comp::<Light>();
    r.comp::<Cat>();
    r.res::<St>();
    r.res::<Brains>();
}
