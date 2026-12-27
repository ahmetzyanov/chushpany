//! «Домофон»: повторюшка (как «Саймон»). Домофон мигает кодом из стрелок, все набирают его
//! стрелками. Ошибся или не успел — выбыл. Каждый круг код на одну стрелку длиннее.
use bevy::prelude::*;

use super::kit::*;
use super::{on_screen, playing, Game};
use crate::art::{Art, Sheet};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;
use crate::scenery;

const G: Game = Game::Domofon;
const GROUND: f32 = -62.0;
const PANEL: Vec2 = Vec2::new(0.0, 18.0);
/// С пяти стрелок: с четырёх на 10 игроках к концу раунда оставалось трое-четверо живых.
const START_LEN: usize = 5;
const GAP: f32 = 0.15;
const REST: f32 = 1.3;
const DIRS: [Vec2; 4] = [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X];
const BAR_W: f32 = 20.0;
/// Размер домофона и центр его клавиатуры относительно центра (по рисунку field/8).
const DOMOFON: f32 = 86.0;
const KEYPAD: Vec2 = Vec2::new(10.0, -7.0);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Show,
    Input,
    Rest,
}

#[derive(Resource, Clone)]
struct St {
    phase: Phase,
    t: f32,
    code: Vec<u8>,
    progress: Vec<usize>,
    /// None — ещё в игре; иначе счёт для мест: пройдено кругов ×100 + стрелок в последнем.
    out: Vec<Option<f32>>,
    failed_now: Vec<bool>,
    done: Vec<bool>,
    armed: Vec<bool>,
    /// Своё последнее нажатие для подсветки (направление, сколько ещё светить).
    flash: Option<(u8, f32)>,
    rounds: u32,
    end: End,
}

impl St {
    fn on_time(&self) -> f32 {
        (0.5 - 0.02 * self.code.len() as f32).max(0.28)
    }
    fn show_len(&self) -> f32 {
        self.code.len() as f32 * (self.on_time() + GAP) + 0.3
    }
    fn input_len(&self) -> f32 {
        1.5 + 0.7 * self.code.len() as f32
    }
    fn in_game(&self, i: usize) -> bool {
        self.out[i].is_none()
    }
}

fn dir_of(mv: Vec2) -> Option<u8> {
    if mv.length() < 0.6 {
        return None;
    }
    Some(if mv.x.abs() > mv.y.abs() { if mv.x > 0.0 { 1 } else { 3 } } else if mv.y > 0.0 { 0 } else { 2 })
}

#[derive(Component, Clone)]
struct Key(u8);
#[derive(Component, Clone)]
struct Bar(usize, f32);
#[derive(Component, Clone)]
struct Pl(usize);

#[derive(Resource, Default, Clone)]
struct Brains(Vec<Brain>);

#[derive(Clone, Default)]
struct Brain {
    wait: f32,
    hold: f32,
    dir: u8,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, paint.in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut rng: ResMut<GameRng>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    scenery::backdrop(&mut commands, G.info().key, scope.clone());
    // домофон на двери; стрелки — на кнопках крестом его клавиатуры 3×3
    commands.spawn((art.prop(Sheet::Field, 8, DOMOFON), Transform::from_translation(PANEL.extend(20.0)), scope.clone()));
    for d in 0..4u8 {
        let dir = DIRS[d as usize];
        let p = PANEL + KEYPAD + dir * Vec2::new(11.5, 9.5);
        commands
            .spawn((Key(d), Sprite::from_color(Color::NONE, Vec2::new(8.0, 7.0)), Transform::from_translation(p.extend(20.3)), scope.clone()))
            .with_children(|c| {
                c.spawn((Sprite { color: palette::INK, ..art.prop(Sheet::Signals, 8, 9.0) }, Transform::from_xyz(0.0, 0.0, 0.1).with_rotation(Quat::from_rotation_z(dir.to_angle()))));
            });
    }
    let spacing = (280.0 / n as f32).min(36.0);
    for i in 0..n {
        let x = ((i as f32 - (n as f32 - 1.0) / 2.0) * spacing).round();
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, GROUND));
        commands.entity(e).insert((Pl(i), scope.clone()));
        commands.spawn((Sprite::from_color(palette::INK, Vec2::new(BAR_W + 2.0, 4.0)), Transform::from_xyz(x, GROUND + 28.0, 30.0), scope.clone()));
        commands.spawn((Bar(i, x), Sprite::from_color(palette::GRASS, Vec2::new(1.0, 2.0)), Transform::from_xyz(x, GROUND + 28.0, 30.1), scope.clone()));
    }
    let code = (0..START_LEN).map(|_| rng.int(0, 4) as u8).collect();
    commands.insert_resource(St {
        phase: Phase::Show,
        t: -0.6,
        code,
        progress: vec![0; n],
        out: vec![None; n],
        failed_now: vec![false; n],
        done: vec![false; n],
        armed: vec![true; n],
        flash: None,
        rounds: 0,
        end: End::default(),
    });
    commands.insert_resource(Brains(vec![Brain::default(); n]));
    hud.0 = String::new();
}

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    intents: Res<Intents>,
    roster: Res<Roster>,
    mut st: ResMut<St>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut hud: ResMut<HudLine>,
    mut q: Query<(&Pl, &mut Critter)>,
) {
    let dt = time.delta_secs().min(0.1);
    if st.end.over() {
        return;
    }
    let n = st.out.len();
    st.t += dt;
    if let Some((d, t)) = st.flash {
        st.flash = if t - dt > 0.0 { Some((d, t - dt)) } else { None };
    }
    let me = roster.me();
    match st.phase {
        Phase::Show => {
            let step = st.on_time() + GAP;
            let k = (st.t / step).floor();
            let prev = ((st.t - dt) / step).floor();
            if st.t >= 0.0 && k > prev && (k as usize) < st.code.len() {
                sfx.write(Sfx::Beep);
            }
            if st.t >= st.show_len() {
                st.phase = Phase::Input;
                st.t = 0.0;
                for i in 0..n {
                    st.progress[i] = 0;
                    st.done[i] = false;
                    st.failed_now[i] = false;
                }
                sfx.write(Sfx::Go);
            }
        }
        Phase::Input => {
            for i in 0..n {
                let d = dir_of(intents.get(i).mv);
                if d.is_none() {
                    st.armed[i] = true;
                }
                if !st.in_game(i) || st.done[i] || st.failed_now[i] {
                    continue;
                }
                let Some(d) = d.filter(|_| st.armed[i]) else { continue };
                st.armed[i] = false;
                if Some(i) == me {
                    st.flash = Some((d, 0.2));
                }
                if st.code[st.progress[i]] == d {
                    st.progress[i] += 1;
                    if st.progress[i] == st.code.len() {
                        st.done[i] = true;
                        sfx.write(Sfx::Coin);
                    } else if Some(i) == me {
                        sfx.write(Sfx::Click);
                    }
                } else {
                    st.failed_now[i] = true;
                    sfx.write(Sfx::Fail);
                }
            }
            let waiting = (0..n).any(|i| st.in_game(i) && !st.done[i] && !st.failed_now[i]);
            if !waiting || st.t >= st.input_len() {
                let rounds = st.rounds as f32;
                for i in 0..n {
                    if st.in_game(i) && !st.done[i] {
                        st.out[i] = Some(rounds * 100.0 + st.progress[i] as f32);
                    }
                }
                st.phase = Phase::Rest;
                st.t = 0.0;
            }
        }
        Phase::Rest if st.t >= REST => {
            st.rounds += 1;
            let alive = (0..n).filter(|&i| st.in_game(i)).count();
            if alive <= 1 || st.rounds >= 3 {
                st.end.mark(&clock);
            } else {
                let d = rng.int(0, 4) as u8;
                st.code.push(d);
                st.phase = Phase::Show;
                st.t = -0.4;
            }
        }
        _ => {}
    }
    if clock.time_up() {
        st.end.mark(&clock);
    }
    for (p, mut c) in &mut q {
        c.anim = if !st.in_game(p.0) {
            Anim::Fail
        } else if st.end.over() {
            Anim::Win
        } else if st.phase == Phase::Input && st.done[p.0] {
            Anim::Win
        } else {
            Anim::Idle
        };
    }
    if st.end.over() {
        sfx.write(Sfx::Win);
    }
    let len = st.code.len();
    hud.0 = match (st.phase, me) {
        (_, Some(m)) if !st.in_game(m) => "Дверь не открылась".into(),
        (Phase::Show, _) => format!("Запоминай код: {len} стрелок"),
        (Phase::Input, Some(m)) if st.done[m] => "Открыто! Ждём остальных".into(),
        (Phase::Input, Some(m)) => format!("Набирай! {}/{len}", st.progress[m]),
        (Phase::Input, None) => format!("Набирают код из {len}"),
        (Phase::Rest, _) => format!("В игре: {}", (0..n).filter(|&i| st.in_game(i)).count()),
    };
}

fn finish(clock: Res<RoundClock>, roster: Res<Roster>, mut st: ResMut<St>, mut out: MessageWriter<RoundOver>) {
    if !st.end.due(&clock) {
        return;
    }
    let scores: Vec<f32> = st.out.iter().map(|o| o.unwrap_or(1.0e6)).collect();
    let mut r = RoundOver::from_scores(&scores);
    let best: Vec<usize> = roster.ids().filter(|&i| r.places[i] == 0).collect();
    r.note = Some(format!("Код длиной {} помнит: {}", st.code.len(), names(&roster, best)));
    out.write(r);
}

/// Подсветка кнопок домофона и полоски «сколько набрал» над головами.
fn paint(st: Option<Res<St>>, mut keys: Query<(&Key, &mut Sprite), Without<Bar>>, mut bars: Query<(&Bar, &mut Sprite, &mut Transform), Without<Key>>) {
    let Some(st) = st else { return };
    let step = st.on_time() + GAP;
    let lit = if st.phase == Phase::Show && st.t >= 0.0 && (st.t % step) < st.on_time() { st.code.get((st.t / step) as usize).copied() } else { st.flash.map(|f| f.0) };
    for (k, mut s) in &mut keys {
        s.color = if Some(k.0) == lit { palette::LAMP } else { Color::NONE };
    }
    let len = st.code.len().max(1) as f32;
    for (b, mut s, mut tf) in &mut bars {
        let i = b.0;
        let k = if st.phase == Phase::Input || st.phase == Phase::Rest { st.progress[i] as f32 / len } else { 0.0 };
        let k = if st.done[i] && st.phase != Phase::Show { 1.0 } else { k };
        let w = (BAR_W * k).max(if st.in_game(i) { 0.0 } else { BAR_W });
        s.custom_size = Some(Vec2::new(w.max(0.01), 2.0));
        tf.translation.x = b.1 - BAR_W / 2.0 + w / 2.0;
        s.color = if !st.in_game(i) || st.failed_now[i] { palette::RED } else if st.done[i] { palette::GRASS } else { palette::LAMP };
    }
}

/// Боты набирают код с паузами по умению; ошибаются чаще на длинных кодах.
fn bots(mut effects: ResMut<Effects>, time: Res<Time>, roster: Res<Roster>, skill: Res<BotSkill>, st: Res<St>, mut brains: ResMut<Brains>, mut intents: ResMut<Intents>, mut rng: ResMut<GameRng>) {
    let dt = time.delta_secs();
    for i in roster.ids() {
        effects.set_paused(i, st.phase != Phase::Input || st.done[i] || st.failed_now[i]);
        if !roster.players[i].is_bot {
            continue;
        }
        let sk = skill.get(i);
        let b = &mut brains.0[i];
        let mut it = Intent::default();
        if st.phase != Phase::Input {
            b.wait = rng.range(0.25, 0.7) + (1.0 - sk) * 0.4;
            b.hold = 0.0;
        } else if st.in_game(i) && !st.done[i] && !st.failed_now[i] {
            if b.hold > 0.0 {
                b.hold -= dt;
                it.mv = DIRS[b.dir as usize];
            } else {
                b.wait -= dt;
                if b.wait <= 0.0 {
                    let err = 0.01 + 0.012 * st.code.len() as f32 * (1.0 - sk);
                    let right = st.code[st.progress[i]];
                    b.dir = if rng.chance(err) { (right + rng.int(1, 4) as u8) % 4 } else { right };
                    b.hold = 0.08;
                    b.wait = rng.range(0.15, 0.3) + (1.0 - sk) * 0.25;
                    it.mv = DIRS[b.dir as usize];
                }
            }
        }
        intents.set(i, it);
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Key>();
    r.comp::<Bar>();
    r.comp::<Pl>();
    r.res::<St>();
    r.res::<Brains>();
}

#[test]
fn showing_the_code_does_not_consume_the_players_effects() {
    use bevy::ecs::system::RunSystemOnce;
    let mut w = World::new();
    w.init_resource::<Time>();
    w.init_resource::<BotSkill>();
    w.init_resource::<GameRng>();
    w.init_resource::<Brains>();
    w.init_resource::<Intents>();
    let human = PlayerInfo { name: "x".into(), character: 0, hat: 0, is_bot: false, caps: 0, mess: 0, color: Color::NONE, slot: Some(0), you: true };
    w.insert_resource(Roster { players: vec![human] });
    w.insert_resource(St {
        phase: Phase::Show, t: 0., code: vec![0; START_LEN], progress: vec![0], out: vec![None], failed_now: vec![false],
        done: vec![false], armed: vec![true], flash: None, rounds: 0, end: default(),
    });
    let mut fx = Effects::new(1);
    fx.add(0, Effect::Stun, 1.);
    fx.of_mut(0).unwrap().later(Effect::Stun, 1., crate::effects::When::At(3.));
    w.insert_resource(fx);
    let mut input = Intents(vec![Intent { mv: Vec2::X, ..default() }]);
    w.run_system_once(bots).unwrap();
    let mut fx = w.resource_mut::<Effects>();
    assert!(!fx.step(&mut input, 3.65, 3.65));
    assert_eq!(fx.of(0).secs(Effect::Stun), 1.);
    w.resource_mut::<St>().phase = Phase::Input;
    w.run_system_once(bots).unwrap();
    let mut fx = w.resource_mut::<Effects>();
    fx.step(&mut input, 4.65, 1.);
    assert!(!fx.has(0, Effect::Stun));
    assert!(!fx.step(&mut input, 5.65, 1.));
    assert!(fx.step(&mut input, 6.66, 0.01));
}
