//! «Шелковица»: лови падающее (как «поймай фрукты»). С дерева сыплются ягоды, вид сбоку:
//! ягода +1, гроздь +3, майский жук оглушает. Тень на земле показывает, куда упадёт.
use bevy::prelude::*;

use super::kit::*;
use super::shashlyk::Canvas;
use super::{on_screen, playing, Game};
use crate::art::{self, Art};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::scenery;

const G: Game = Game::Shelkovitsa;
const GROUND: f32 = -70.0;
const SPEED: f32 = 78.0;
const GRAV: f32 = 150.0;
/// Голова: где ловится ягода (над ногами).
const HEAD: (f32, f32) = (8.0, 20.0);
const CATCH_X: f32 = 8.0;
const STUN: f32 = 1.0;
const X_MAX: f32 = 150.0;
const POINTS: [i32; 3] = [1, 3, 0];

#[derive(Resource, Clone)]
struct St {
    score: Vec<i32>,
    spawn_t: f32,
    end: End,
    imgs: [Handle<Image>; 3],
    splat: Handle<Image>,
}

/// Падающее: 0 ягода, 1 гроздь, 2 жук.
#[derive(Component, Clone)]
struct Fall {
    kind: u8,
    vy: f32,
    age: f32,
}

#[derive(Component, Clone)]
struct FallShadow;

#[derive(Component, Clone)]
struct Picker(usize);

#[derive(Resource, Default, Clone)]
struct Brains(Vec<Brain>);

#[derive(Clone, Default)]
struct Brain {
    think: f32,
    goal: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (spawn, logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, shadows.in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut images: ResMut<Assets<Image>>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    scenery::spawn_yard_backdrop(&mut commands, scope.clone());
    // шелковица: ствол и крона во весь верх, ягоды в листве
    commands.spawn((Sprite::from_color(scenery_bark(), Vec2::new(14.0, 70.0)), Transform::from_xyz(0.0, GROUND + 35.0, 3.0), scope.clone()));
    let mut c = Canvas::new(330, 70);
    let mut r = scenery::Lcg(9);
    for k in 0..26 {
        let x = (k as f32 * 13.0 + r.next() * 8.0) as i32;
        let y = 28 + (r.next() * 14.0) as i32;
        let rad = 16 + (r.next() * 10.0) as i32;
        c.ellipse(x, y, rad, rad * 2 / 3, [0x2f, 0x55, 0x38]);
    }
    for _ in 0..500 {
        let (x, y) = ((r.next() * 330.0) as i32, (r.next() * 70.0) as i32);
        if c.alpha(x, y) > 0 {
            c.set(x, y, if r.next() < 0.8 { [0x3f, 0x7d, 0x5a] } else { [0x4a, 0x24, 0x48] });
        }
    }
    c.outline(art::K);
    commands.spawn((Sprite { image: c.image(&mut images), ..default() }, Transform::from_xyz(0.0, 55.0, 4.0), scope.clone()));
    let berry = art::make(&mut images, &[".k.", "kpk", "kpk", ".k."], &[('k', art::K), ('p', [0x5a, 0x24, 0x58])]);
    let bunch = art::make(&mut images, &["..k..", ".kpk.", "kpppk", "kpppk", ".kpk.", "..k.."], &[('k', art::K), ('p', [0x8a, 0x3a, 0x88])]);
    let bug = art::make(&mut images, &["k...k", ".kbk.", "kbbbk", "kbbbk", ".kkk."], &[('k', art::K), ('b', [0x8a, 0x5a, 0x2a])]);
    let splat = art::make(&mut images, &["p.p.p", ".ppp.", "pp.pp"], &[('p', [0x5a, 0x24, 0x58])]);
    let spacing = (260.0 / n as f32).min(36.0);
    for i in 0..n {
        let x = ((i as f32 - (n as f32 - 1.0) / 2.0) * spacing).round();
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, GROUND));
        commands.entity(e).insert((Picker(i), scope.clone())).remove::<YSort>();
        commands.entity(e).entry::<Transform>().and_modify(move |mut t| t.translation.z = 10.0 + i as f32 * 0.05);
    }
    commands.insert_resource(St { score: vec![0; n], spawn_t: 0.6, end: End::default(), imgs: [berry, bunch, bug], splat });
    commands.insert_resource(Brains(vec![Brain::default(); n]));
    hud.0 = String::new();
}

fn scenery_bark() -> Color {
    Color::srgb(0.36, 0.26, 0.22)
}

/// Время, за которое падающее с (y, vy) опустится до высоты `to`.
fn time_to(y: f32, vy: f32, to: f32) -> f32 {
    if y <= to {
        return 0.0;
    }
    (vy + (vy * vy + 2.0 * GRAV * (y - to)).sqrt()) / GRAV
}

fn spawn(mut commands: Commands, time: Res<Time>, clock: Res<RoundClock>, roster: Res<Roster>, mut st: ResMut<St>, mut rng: ResMut<GameRng>) {
    if st.end.over() || clock.left() < 1.2 {
        return;
    }
    st.spawn_t -= time.delta_secs();
    if st.spawn_t > 0.0 {
        return;
    }
    let k = (clock.elapsed / clock.limit).clamp(0.0, 1.0);
    let per_sec = (1.2 + 0.35 * roster.len() as f32) * (1.0 + 0.5 * k);
    st.spawn_t = rng.range(0.6, 1.4) / per_sec;
    let roll = rng.f();
    let kind = if roll < 0.08 { 1 } else if roll < 0.22 { 2 } else { 0 };
    let x = rng.range(-X_MAX + 6.0, X_MAX - 6.0).round();
    let y = rng.range(32.0, 46.0).round();
    commands
        .spawn((Fall { kind, vy: 0.0, age: 0.0 }, Sprite { image: st.imgs[kind as usize].clone(), ..default() }, Transform::from_xyz(x, y, 20.0), DespawnOnExit(G)))
        .with_children(|c| {
            c.spawn((FallShadow, Sprite::from_color(Color::srgba(0.07, 0.05, 0.09, 0.5), Vec2::new(5.0, 1.0)), Transform::from_xyz(0.0, GROUND - y, -15.0)));
        });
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
    mut pickers: Query<(&Picker, &mut Transform, &mut Critter), Without<Fall>>,
    mut falls: Query<(Entity, &mut Fall, &mut Transform), Without<Picker>>,
) {
    let dt = time.delta_secs().min(0.1);
    if st.end.over() {
        return;
    }
    let mut list: Vec<_> = pickers.iter_mut().collect();
    list.sort_by_key(|x| x.0 .0);
    for (p, tf, c) in list.iter_mut() {
        let mv = intents.get(p.0).mv.x;
        tf.translation.x += mv * SPEED * dt;
        c.anim = if effects.stunned(p.0) { Anim::Fail } else if mv.abs() > 0.1 { Anim::Run } else { Anim::Idle };
        if mv.abs() > 0.1 {
            c.facing_left = mv < 0.0;
        }
    }
    let mut pts: Vec<(Vec2, f32)> = list.iter().map(|(_, tf, _)| (Vec2::new(tf.translation.x, GROUND), 5.0)).collect();
    separate(&mut pts);
    for (k, (_, tf, _)) in list.iter_mut().enumerate() {
        tf.translation.x = pts[k].0.x.clamp(-X_MAX, X_MAX);
    }
    let mut fl: Vec<_> = falls.iter_mut().collect();
    fl.sort_by_key(|x| (x.2.translation.x.to_bits(), x.2.translation.y.to_bits()));
    for (e, f, tf) in fl.iter_mut() {
        f.age += dt;
        f.vy -= GRAV * dt;
        let y0 = tf.translation.y;
        tf.translation.y += f.vy * dt;
        let (x, y) = (tf.translation.x, tf.translation.y);
        // поймал головой: первый по номеру среди тех, под кем прошло
        let catcher = list.iter().filter(|(p, ptf, _)| (ptf.translation.x - x).abs() < CATCH_X && !effects.stunned(p.0) && y <= GROUND + HEAD.1 && y0 >= GROUND + HEAD.0).map(|(p, _, _)| p.0).next();
        if let Some(i) = catcher {
            commands.entity(*e).despawn();
            if f.kind == 2 {
                effects.stun(i, STUN);
                sfx.write(Sfx::Hit);
            } else {
                st.score[i] += POINTS[f.kind as usize];
                sfx.write(if f.kind == 1 { Sfx::Coin } else { Sfx::Cap });
                burst(&mut commands, &mut rng, Vec2::new(x, y), Color::srgb(0.55, 0.2, 0.55), 4, 30.0, 25.0);
            }
            continue;
        }
        if y <= GROUND {
            commands.entity(*e).despawn();
            if f.kind != 2 {
                commands.spawn((Particle { vel: Vec2::ZERO, life: 2.0, gravity: 0.0 }, Sprite { image: st.splat.clone(), ..default() }, Transform::from_xyz(x, GROUND - 1.0, 3.5)));
                sfx.write(Sfx::Splat);
            }
        }
    }
    if clock.time_up() {
        st.end.mark(&clock);
        let best = st.score.iter().copied().max().unwrap_or(0);
        for (p, _, c) in list.iter_mut() {
            c.anim = if st.score[p.0] == best { Anim::Win } else { Anim::Idle };
        }
        sfx.write(Sfx::Win);
    }
    let best = st.score.iter().copied().max().unwrap_or(0);
    hud.0 = match roster.me() {
        Some(m) => format!("Ягод: {} · лучший {best}", st.score[m]),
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
    r.note = Some(format!("Больше всех ягод: {} ({})", names(&roster, best), st.score.iter().max().unwrap_or(&0)));
    out.write(r);
}

/// Тень на земле растёт, когда падающее близко.
fn shadows(falls: Query<(&Transform, &Children), With<Fall>>, mut q: Query<(&mut Transform, &mut Sprite), (With<FallShadow>, Without<Fall>)>) {
    for (tf, children) in &falls {
        let h = tf.translation.y - GROUND;
        for c in children.iter() {
            if let Ok((mut stf, mut s)) = q.get_mut(c) {
                stf.translation.y = -h;
                let w = (9.0 - h / 14.0).clamp(3.0, 9.0).round();
                s.custom_size = Some(Vec2::new(w, 1.0));
            }
        }
    }
}

/// Боты: бегут к самому выгодному, до чего успевают (ценность / время), и уходят из-под жуков.
#[allow(clippy::too_many_arguments)]
fn bots(
    time: Res<Time>,
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    st: Res<St>,
    mut brains: ResMut<Brains>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
    pickers: Query<(&Picker, &Transform)>,
    falls: Query<(&Fall, &Transform)>,
) {
    let dt = time.delta_secs();
    let mut ps: Vec<(usize, f32)> = pickers.iter().map(|(p, tf)| (p.0, tf.translation.x)).collect();
    ps.sort_by_key(|x| x.0);
    let mut fs: Vec<(u8, f32, f32, f32, f32)> = falls.iter().map(|(f, tf)| (f.kind, tf.translation.x, tf.translation.y, f.vy, f.age)).collect();
    fs.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2)));
    for &(i, x) in &ps {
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
            b.think = rng.range(0.08, 0.16) + (1.0 - sk) * 0.12;
            let react = 0.1 + (1.0 - sk) * 0.4;
            let mut best = (0.0f32, x);
            for &(kind, fx, fy, vy, age) in &fs {
                if kind == 2 || age < react {
                    continue;
                }
                let t = time_to(fy, vy, GROUND + (HEAD.0 + HEAD.1) / 2.0);
                let reach = (fx - x).abs() / SPEED;
                if reach > t + 0.05 {
                    continue;
                }
                // соперник ближе — шансов меньше
                let rival = ps.iter().any(|&(j, rx)| j != i && (rx - fx).abs() + 4.0 < (x - fx).abs());
                let v = POINTS[kind as usize] as f32 / (t + 0.3) * if rival { 0.4 } else { 1.0 };
                if v > best.0 {
                    best = (v, fx);
                }
            }
            b.goal = best.1;
            // жук скоро упадёт рядом — в сторону
            for &(kind, fx, fy, vy, age) in &fs {
                if kind == 2 && age > react && (fx - b.goal).abs() < 9.0 && time_to(fy, vy, GROUND + HEAD.1) < 0.6 {
                    b.goal = fx + if x < fx { -16.0 } else { 16.0 };
                }
            }
            b.goal += rng.range(-1.0, 1.0) * (1.0 - sk) * 6.0;
        }
        let d = b.goal - x;
        let mv = if d.abs() < 2.0 { 0.0 } else { d.signum() * (d.abs() / 6.0).min(1.0) };
        intents.set(i, Intent { mv: Vec2::new(mv, 0.0), ..default() });
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Fall>();
    r.comp::<FallShadow>();
    r.comp::<Picker>();
    r.res::<St>();
    r.res::<Brains>();
}
