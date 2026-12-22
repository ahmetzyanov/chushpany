//! «Канат»: перетягивание над лужей, команда на команду. Каждое нажатие — рывок каната,
//! сила команды — средняя по её игрокам (нечётные команды честны). Проигравшие едут в лужу.
use bevy::prelude::*;

use super::kit::*;
use super::{on_screen, playing, Game};
use crate::art::{Art, Sheet};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;
use crate::scenery;

const G: Game = Game::Kanat;
const GROUND: f32 = -62.0;
/// Канат перетянут, когда отметка ушла на столько.
const WIN_AT: f32 = 34.0;
/// Сила нажатия гаснет за ~1/DECAY с; скорость каната = разница сил × PULL.
const DECAY: f32 = 3.0;
const PULL: f32 = 7.0;
const PUDDLE_W: f32 = 40.0;
const GAP: f32 = 32.0;
const STEP: f32 = 19.0;
const GRIP: f32 = GROUND + 7.5;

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

#[derive(Component, Clone)]
struct Rope;
#[derive(Component, Clone)]
struct Ribbon;

#[derive(Resource, Default, Clone)]
struct Brains(Vec<f32>);

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, place.in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn side(team: u8) -> f32 {
    if team == 0 { -1.0 } else { 1.0 }
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut rng: ResMut<GameRng>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    scenery::backdrop(&mut commands, G.info().key, scope.clone());
    // лужа посередине и отметки мелом
    commands.spawn((art.prop(Sheet::Field, 5, PUDDLE_W * 1.45), Transform::from_xyz(0.0, GROUND - 2.0, 2.0), scope.clone()));
    for s in [-1.0, 1.0] {
        commands.spawn((Sprite::from_color(palette::CREAM, Vec2::new(1.0, 10.0)), Transform::from_xyz(s * WIN_AT, GROUND - 3.0, 2.2), scope.clone()));
    }
    // Неподвижная середина и флажок, привязанный за верхний шнур к канату.
    for i in -3..=4 {
        commands.spawn((Sprite::from_color(crate::ui::PAPER, Vec2::new(0.8, 2.8)), Transform::from_xyz(0.0, GRIP + i as f32 * 5.0, 2.2), scope.clone()));
    }
    let length = 2.0 * GAP + n.saturating_sub(2) as f32 * STEP + 16.0;
    commands.spawn((Rope, art.rope(length), Transform::from_xyz(0.0, GRIP, 20.0), scope.clone()));
    commands.spawn((Ribbon, art.prop(Sheet::Teams, 9, 18.0), Transform::from_xyz(0.0, GRIP - 5.6, 21.0), scope.clone()));
    let team = split_teams(n, &mut rng);
    for i in 0..n {
        let k = (0..i).filter(|&j| team[j] == team[i]).count();
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(side(team[i]) * (GAP + k as f32 * STEP), GROUND));
        commands.entity(e).insert((Puller { i, k }, scope.clone())).remove::<YSort>();
        let right = team[i] == 1;
        commands.entity(e).entry::<Critter>().and_modify(move |mut c| c.facing_left = right);
    }
    commands.insert_resource(St { team, power: vec![0.0; n], presses: vec![0; n], rope: 0.0, vel: 0.0, winner: None, end: End::default() });
    commands.insert_resource(Brains(vec![0.0; n]));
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
) {
    let dt = time.delta_secs().min(0.1);
    if st.end.over() {
        return;
    }
    let n = st.team.len();
    for i in 0..n {
        st.power[i] *= (-DECAY * dt).exp_x();
        if intents.get(i).action {
            st.power[i] += 1.0;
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
    burst(&mut commands, &mut rng, p, palette::PUDDLE_LIGHT, 18, 80.0, 25.0);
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
fn place(st: Option<Res<St>>, clock: Res<RoundClock>, mut q: Query<(&Puller, &mut Transform, &mut Critter)>, mut rope: Query<(&mut Transform, &mut Sprite), (With<Rope>, Without<Puller>, Without<Ribbon>)>, mut ribbon: Query<&mut Transform, (With<Ribbon>, Without<Puller>, Without<Rope>)>) {
    let Some(st) = st else { return };
    let r = st.rope.clamp(-WIN_AT - 6.0, WIN_AT + 6.0);
    let mut span = (f32::INFINITY, f32::NEG_INFINITY);
    for (p, mut tf, mut c) in &mut q {
        let t = st.team[p.i];
        let lost = st.winner.is_some_and(|w| w != t);
        let x = r + side(t) * (GAP + p.k as f32 * STEP);
        let since = st.end.at.map(|a| clock.elapsed - a).unwrap_or(0.0);
        let (x, y) = if lost {
            // съезжают к луже
            let slide = (since * 3.0).min(1.0);
            let bank = side(t) * (p.k as f32 * 8.0 - 12.0);
            let depth = if p.k % 2 == 0 { -5.0 } else { 3.0 };
            (x + (bank - x) * slide, GROUND + depth * slide)
        } else {
            (x, GROUND)
        };
        tf.translation = Vec3::new(x, y, 10.0 + p.k as f32 * 0.1);
        c.anim = if lost { Anim::Fail } else if st.winner.is_some() { Anim::Win } else if st.power[p.i] > 0.8 { Anim::Run } else { Anim::Idle };
        span.0 = span.0.min(x - 8.0);
        span.1 = span.1.max(x + 8.0);
    }
    if let Ok((mut tf, mut sprite)) = rope.single_mut() {
        tf.translation.x = (span.0 + span.1) * 0.5;
        let width = span.1 - span.0;
        sprite.custom_size = Some(Vec2::new(width, 3.5));
        sprite.rect = Some(Rect::new(0.0, 0.0, width * 8.0, 28.0));
    }
    if let Ok(mut tf) = ribbon.single_mut() {
        tf.translation.x = r;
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
    r.comp::<Rope>();
    r.comp::<Ribbon>();
    r.res::<St>();
    r.res::<Brains>();
}
