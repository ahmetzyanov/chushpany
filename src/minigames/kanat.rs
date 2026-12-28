//! «Канат»: перетягивание над лужей, команда на команду. Каждое нажатие — рывок каната,
//! сила команды — средняя по её игрокам (нечётные команды честны). Проигравшие едут в лужу.
use bevy::prelude::*;

use super::kit::*;
use super::{on_screen, playing, Game};
use super::{court, yard::{self, Bits, Yard}};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;

#[path = "kanat_view.rs"]
mod view;

const G: Game = Game::Kanat;
const GROUND: f32 = -44.;
/// Канат перетянут, когда отметка ушла на столько.
const WIN_AT: f32 = 34.0;
/// Сила нажатия гаснет за ~1/DECAY с; скорость каната = разница сил × PULL.
const DECAY: f32 = 3.0;
const PULL: f32 = 7.0;
const GAP: f32 = 32.0;
const STEP: f32 = 19.0;
const GRIP: f32 = 9.;

#[derive(Resource, Clone)]
struct St {
    team: Vec<u8>,
    power: Vec<f32>,
    presses: Vec<u32>,
    /// Смещение каната: плюс — к правой команде (1).
    rope: f32,
    vel: f32,
    /// Кто выиграл: 0, 1 или None (ничья).
    winner: Option<u8>,
    end: End,
}

#[derive(Component, Clone)]
struct Puller {
    i: usize,
    /// Место в шеренге от лужи.
    k: usize,
}

#[derive(Resource, Default, Clone)]
struct Brains(Vec<f32>);

pub fn plugin(app: &mut App) {
    yard::plugin::<St, _>(app, view::paint);
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, place.in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn side(team: u8) -> f32 {
    if team == 0 { -1.0 } else { 1.0 }
}

fn setup(turn: Res<crate::flow::MatchState>, mut y: Yard, mut rng: ResMut<GameRng>) {
    let n = y.roster.len();
    court::build(&mut y, G, view::ground());
    let team = turn.teams_for(G, n, &mut rng);
    y.commands.insert_resource(Teams(team.clone()));
    for i in 0..n {
        let k = (0..i).filter(|&j| team[j] == team[i]).count();
        let p = Vec2::new(side(team[i]) * (GAP + k as f32 * STEP), GROUND);
        y.critter(G, i, p, Puller { i, k }, Some(court::TEAM[team[i] as usize]));
    }
    y.commands.insert_resource(St { team, power: vec![0.0; n], presses: vec![0; n], rope: 0.0, vel: 0.0, winner: None, end: End::default() });
    y.commands.insert_resource(Brains(vec![0.0; n]));
}

#[allow(clippy::too_many_arguments)]
fn logic(
    mut bits: ResMut<Bits>,
    time: Res<Time>,
    clock: Res<RoundClock>,
    intents: Res<Intents>,
    effects: Res<Effects>,
    roster: Res<Roster>,
    mut st: ResMut<St>,
    mut sfx: MessageWriter<Sfx>,
    mut hud: ResMut<HudLine>,
) {
    let dt = time.delta_secs().min(0.1);
    if st.end.over() {
        return;
    }
    let n = st.team.len();
    for i in 0..n {
        st.power[i] *= (-DECAY * dt).exp_x();
        if intents.get(i).action {
            st.power[i] += effects.of(i).item_pace();
            st.presses[i] += 1;
        }
    }
    let force = |t: u8, st: &St| -> f32 {
        let m: Vec<usize> = (0..n).filter(|&i| st.team[i] == t).collect();
        m.iter().map(|&i| st.power[i]).sum::<f32>() / m.len().max(1) as f32
    };
    // к звонку канат скользит (тяга до ×6): равные команды не стоят посередине до конца
    let late = (clock.elapsed / clock.limit).clamp(0.0, 1.0);
    let target = (force(1, &st) - force(0, &st)) * PULL * (1.0 + 5.0 * late);
    // канат тяжёлый: скорость догоняет силу не сразу
    st.vel += (target - st.vel) * (1.0 - (-4.0 * dt).exp_x());
    st.rope += st.vel * dt;
    if st.rope.abs() >= WIN_AT {
        st.winner = Some(if st.rope > 0.0 { 1 } else { 0 });
    } else if clock.time_up() {
        st.winner = if st.rope.abs() < 0.5 { None } else if st.rope > 0.0 { Some(1) } else { Some(0) };
    } else {
        let me = roster.me();
        let lead = if st.rope.abs() < 2.0 { "поровну".to_string() } else if (st.rope > 0.0) == (me.map(|m| st.team[m]) == Some(1)) { "мы ведём".into() } else { "нас тянут!".into() };
        hud.0 = match me {
            Some(m) => format!("Жми! {} · рывков: {}", lead, st.presses[m]),
            None => format!("Канат: {:+.0}", st.rope),
        };
        return;
    }
    st.end.mark(&clock);
    sfx.write(Sfx::Splash);
    sfx.write(Sfx::Win);
    let p = Vec2::new(st.rope.signum() * -8.0, GROUND);
    bits.splash(p);
    hud.0 = match st.winner {
        Some(w) => format!("Перетянули {}!", if w == 0 { "левые" } else { "правые" }),
        None => "Ничья!".into(),
    };
}

fn finish(clock: Res<RoundClock>, roster: Res<Roster>, mut st: ResMut<St>, mut out: MessageWriter<RoundOver>) {
    if !st.end.due(&clock) {
        return;
    }
    // победители выше, внутри команды — по числу рывков: беда самому ленивому из проигравших
    let scores: Vec<f32> = (0..st.team.len()).map(|i| if Some(st.team[i]) == st.winner { 10000.0 } else { 0.0 } + st.presses[i] as f32).collect();
    let mut r = RoundOver::from_scores(&scores);
    r.note = Some(match st.winner {
        Some(w) => format!("Перетянули: {}", names(&roster, (0..st.team.len()).filter(|&i| st.team[i] == w))),
        None => "Канат остался посередине".into(),
    });
    out.write(r);
}

/// Шеренги стоят по канату; проигравшие съезжают в лужу.
fn place(st: Option<Res<St>>, clock: Res<RoundClock>, mut q: Query<(&Puller, &mut Transform, &mut Critter)>) {
    let Some(st) = st else { return };
    let r = st.rope.clamp(-WIN_AT - 6.0, WIN_AT + 6.0);
    for (p, mut tf, mut c) in &mut q {
        let t = st.team[p.i];
        let lost = st.winner.is_some_and(|w| w != t);
        let x = r + side(t) * (GAP + p.k as f32 * STEP);
        let since = st.end.at.map(|a| clock.elapsed - a).unwrap_or(0.0);
        let (x, y) = if lost {
            // съезжают к луже
            let slide = (since * 3.0).min(1.0);
            let bank = side(t) * (p.k as f32 * 8.0 - 16.0);
            let depth = if p.k % 2 == 0 { -7.0 } else { 7.0 };
            (x + (bank - x) * slide, GROUND + depth * slide)
        } else {
            (x, GROUND)
        };
        tf.translation = Vec3::new(x, y, 0.);
        c.anim = if lost { Anim::Fail } else if st.winner.is_some() { Anim::Win } else if st.power[p.i] > 0.8 { Anim::Run } else { Anim::Idle };
    }
}

/// Боты жмут с частотой по умению (5–9 в секунду), иногда сбиваются.
fn bots(time: Res<Time>, roster: Res<Roster>, skill: Res<BotSkill>, st: Res<St>, mut brains: ResMut<Brains>, mut intents: ResMut<Intents>, mut rng: ResMut<GameRng>) {
    let dt = time.delta_secs();
    for i in roster.ids() {
        if !roster.players[i].is_bot {
            continue;
        }
        let sk = skill.get(i);
        let t = &mut brains.0[i];
        *t -= dt;
        let mut it = Intent::default();
        if *t <= 0.0 && !st.end.over() {
            let hz = 5.0 + 4.0 * sk;
            *t = rng.range(0.8, 1.25) / hz + if rng.chance((1.0 - sk) * 0.04) { 0.4 } else { 0.0 };
            it.action = true;
        }
        intents.set(i, it);
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Puller>();
    r.res::<St>();
    r.res::<Brains>();
}

#[test]
fn winning_pull_moves_the_other_team_into_the_water() {
    use bevy::ecs::system::RunSystemOnce;
    let mut w = World::new();
    w.init_resource::<Time>();
    w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(0.05));
    w.init_resource::<Bits>();
    let mut effects = Effects::new(2);
    effects.add(0, Effect::Fast, f32::INFINITY);
    effects.add(1, Effect::Slow, 5.);
    w.insert_resource(effects);
    w.init_resource::<Roster>();
    w.init_resource::<Messages<Sfx>>();
    w.init_resource::<HudLine>();
    w.insert_resource(RoundClock { limit: 30., ..default() });
    w.insert_resource(Intents(vec![Intent { action: true, ..default() }; 2]));
    w.insert_resource(St { team: vec![0, 1], power: vec![0.; 2], presses: vec![0; 2], rope: -WIN_AT + 0.01, vel: 0., winner: None, end: default() });
    let id = w.spawn((Puller { i: 1, k: 0 }, Transform::default(), Critter::test(1))).id();
    w.run_system_once(logic).unwrap();
    assert_eq!(w.resource::<St>().power, [1.25, 0.7]);
    assert_eq!(w.resource::<St>().winner, Some(0));
    w.resource_mut::<RoundClock>().elapsed = 0.5;
    w.run_system_once(place).unwrap();
    let p = w.get::<Transform>(id).unwrap().translation;
    assert!(p.truncate().distance(Vec2::Y * GROUND) < 22.);
    assert_eq!(p.z, 0.);
    assert_eq!(w.get::<Critter>(id).unwrap().anim, Anim::Fail);
}
