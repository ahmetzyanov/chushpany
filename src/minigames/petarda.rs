//! «Петарда»: горячая картошка. У одного в лапах горит петарда, касанием она переходит к соседу.
//! Фитиль виден и тикает; шарахнуло — держащий выбыл, новая прилетает тому, над кем прицел.
use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::kit::*;
use super::{on_screen, playing, Game};
use crate::art::{Art, Sheet};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;
use crate::scenery;

const G: Game = Game::Petarda;
const SPEED: f32 = 75.0;
/// Держащий чуть быстрее, иначе не догнать.
const HOLDER_BOOST: f32 = 1.15;
/// Двор — овал по бордюру (суперэллипс), а не полоса, как у карт «сбоку».
const C: Vec2 = Vec2::new(0.0, -12.0);
const R: Vec2 = Vec2::new(150.0, 72.0);
const MIN: Vec2 = Vec2::new(C.x - R.x, C.y - R.y);
const MAX: Vec2 = Vec2::new(C.x + R.x, C.y + R.y);
const TAG_R: f32 = 10.0;
/// Сразу вернуть тому, кто передал, нельзя.
const NO_TAGBACK: f32 = 0.9;
/// Фитиль одинаковый, чтобы ритм читался; в дуэли подольше.
const FUSE: f32 = 7.0;
const FUSE_DUEL: f32 = 9.0;
/// После взрыва: сначала прицел над следующим, потом петарда летит к нему.
const BETWEEN: f32 = 1.5;
const FLY_T: f32 = 0.5;
const WICK: f32 = 8.0;

#[derive(Resource, Clone)]
struct St {
    holder: Option<usize>,
    /// Сколько ещё гореть фитилю и сколько было всего.
    fuse: f32,
    fuse_len: f32,
    /// До следующего тика.
    tick: f32,
    /// Кто передал и сколько ему ещё нельзя вернуть.
    giver: Option<(usize, f32)>,
    /// Пауза до новой петарды, кому она и откуда летит.
    next: f32,
    next_holder: Option<usize>,
    from: Vec2,
    out_at: Vec<Option<f32>>,
    end: End,
}

impl St {
    fn alive(&self) -> Vec<usize> {
        (0..self.out_at.len()).filter(|&i| self.out_at[i].is_none()).collect()
    }
}

/// Всё нарисованное поверх: петарда, фитиль, кольца, прицел.
#[derive(Component, Clone, Copy, PartialEq)]
#[require(Rides)]
enum Fx {
    Cracker,
    Wick,
    Holder,
    Giver,
    Aim,
    Arrow,
}

#[derive(Resource, Default, Clone)]
struct Brains(Vec<Brain>);

#[derive(Clone, Default)]
struct Brain {
    home: Vec2,
    home_t: f32,
}

pub fn plugin(app: &mut App) {
    // играют в 3D-версию (`petarda3d`), плоская молчит
    let flat = || !super::petarda3d::on();
    app.add_systems(OnEnter(G), setup.run_if(flat))
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)).run_if(flat))
        .add_systems(Update, (logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)).run_if(flat))
        .add_systems(Update, visuals.in_set(GameSet::Visual).run_if(on_screen(G)).run_if(flat))
        .add_systems(EachFrame, sparks.run_if(on_screen(G)).run_if(flat));
}

/// Точку снаружи двора — обратно на бордюр по лучу из центра.
fn inside(p: Vec2) -> Vec2 {
    let k = edge(p);
    if k <= 1.0 { p } else { C + (p - C) / k }
}

/// 0 в центре двора, 1 на бордюре.
fn edge(p: Vec2) -> f32 {
    let d = (p - C) / R;
    (d.x.abs().powi(3) + d.y.abs().powi(3)).cbrt_x()
}

fn fuse_for(alive: usize) -> f32 {
    if alive <= 2 { FUSE_DUEL } else { FUSE }
}

/// Тиканье: раз в секунду в начале, к концу до 0.15 с.
fn tick_gap(left: f32, len: f32) -> f32 {
    0.15 + 0.85 * (left / len).clamp(0.0, 1.0)
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut rng: ResMut<GameRng>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    scenery::backdrop(&mut commands, G.info().key, scope.clone());
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let p = C + Vec2::new(a.cos_x() * 100.0, a.sin_x() * 40.0);
        let e = spawn_critter(&mut commands, &art, &roster, i, p.round());
        commands.entity(e).insert((Body::new(i), scope.clone()));
    }
    let ring = |color: Color| Sprite { image: art.ring_hd.clone(), color, custom_size: Some(Vec2::new(20.0, 7.0)), ..default() };
    commands
        .spawn((Fx::Cracker, art.prop(Sheet::Field, 2, 13.0), Transform::from_xyz(0.0, 0.0, 40.0), Visibility::Hidden, scope.clone()))
        .with_child((Fx::Wick, Sprite::from_color(palette::CREAM, Vec2::new(1.0, WICK)), Anchor(Vec2::new(0.0, -0.5)), Transform::from_xyz(2.5, 4.0, -0.1).with_rotation(Quat::from_rotation_z(-0.6))));
    commands.spawn((Fx::Holder, ring(palette::RED), YSort { base: 9.85 }, Transform::default(), Visibility::Hidden, scope.clone()));
    commands.spawn((Fx::Giver, ring(palette::CREAM), YSort { base: 9.85 }, Transform::default(), Visibility::Hidden, scope.clone()));
    commands.spawn((Fx::Aim, Sprite { image: art.soft_shadow.clone(), color: Color::srgba(0.0, 0.0, 0.0, 0.55), custom_size: Some(Vec2::new(22.0, 7.0)), ..default() }, YSort { base: 9.8 }, Transform::default(), Visibility::Hidden, scope.clone()));
    commands.spawn((Fx::Arrow, art.prop(Sheet::Signals, 8, 13.0), Transform::from_rotation(Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2)), Visibility::Hidden, scope));
    let holder = rng.int(0, n as i32) as usize;
    let fuse = fuse_for(n);
    commands.insert_resource(St { holder: Some(holder), fuse, fuse_len: fuse, tick: 1.0, giver: None, next: 0.0, next_holder: None, from: C, out_at: vec![None; n], end: End::default() });
    commands.insert_resource(Brains(vec![Brain::default(); n]));
    hud.0 = String::new();
}

#[allow(clippy::too_many_arguments)]
fn logic(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<RoundClock>,
    (mut effects, intents): (ResMut<Effects>, Res<Intents>),
    mut st: ResMut<St>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut q: Query<(&mut Body, &mut Transform, &mut Critter)>,
) {
    let dt = time.delta_secs().min(0.1);
    let mut list = sorted(&mut q);
    if st.end.over() {
        return;
    }
    for (b, _, _) in list.iter_mut() {
        if b.try_dash_alt(&intents) {
            sfx.write(Sfx::Whoosh);
        }
    }
    for (_, v) in pushes(&mut list, &mut effects, &intents, &[]) {
        burst(&mut commands, &mut rng, pos(&list[v].1) + Vec2::new(0.0, 14.0), palette::CREAM, 5, 40.0, 30.0);
        sfx.write(Sfx::Hit);
    }
    let holder = st.holder;
    walk(&mut list, &effects, &intents, dt, SPEED, MIN, MAX, |i, _| if Some(i) == holder { HOLDER_BOOST } else { 1.0 });
    for (b, tf, _) in list.iter_mut() {
        if !b.out {
            let p = inside(pos(tf));
            tf.translation.x = p.x;
            tf.translation.y = p.y;
        }
    }
    if let Some((g, t)) = st.giver {
        st.giver = if t - dt > 0.0 { Some((g, t - dt)) } else { None };
    }
    if let Some(h) = st.holder {
        // передача касанием: ближайший живой, кроме того, кто только что передал
        let (ph, lag) = (pos(&list[h].1), list[h].0.lag);
        let blocked = st.giver.map(|g| g.0);
        let to = list
            .iter()
            .filter(|(b, _, _)| b.i != h && !b.out && Some(b.i) != blocked)
            .map(|(b, tf, _)| (b.i, b.trail.seen(lag, pos(tf)).distance(ph)))
            .filter(|x| x.1 < TAG_R)
            .min_by(|a, c| a.1.total_cmp(&c.1));
        if let Some((t, _)) = to {
            st.holder = Some(t);
            st.giver = Some((h, NO_TAGBACK));
            sfx.write(Sfx::Cap);
        }
        st.fuse -= dt;
        st.tick -= dt;
        if st.tick <= 0.0 && st.fuse > 0.0 {
            st.tick = tick_gap(st.fuse, st.fuse_len);
            sfx.write(Sfx::Click);
        }
        if st.fuse <= 0.0 {
            let h = st.holder.unwrap_or(h);
            st.out_at[h] = Some(clock.elapsed);
            st.holder = None;
            st.giver = None;
            st.next = BETWEEN;
            let alive = st.alive();
            st.next_holder = rng.pick(&alive);
            let (b, tf, c) = &mut list[h];
            b.out = true;
            b.dash = 0.0;
            c.anim = Anim::Fail;
            let p = pos(tf) + Vec2::new(0.0, 10.0);
            st.from = p;
            burst(&mut commands, &mut rng, p, palette::LAMP, 14, 90.0, 30.0);
            burst(&mut commands, &mut rng, p, palette::INK, 10, 60.0, 30.0);
            sfx.write(Sfx::Thud);
            sfx.write(Sfx::Fail);
        }
    } else {
        st.next -= dt;
        let alive = st.alive();
        if alive.len() <= 1 {
            st.end.mark(&clock);
        } else if st.next <= 0.0 {
            st.holder = st.next_holder.take().or_else(|| rng.pick(&alive));
            st.fuse = fuse_for(alive.len());
            st.fuse_len = st.fuse;
            st.tick = 1.0;
            sfx.write(Sfx::Beep);
        }
    }
    if clock.time_up() {
        st.end.mark(&clock);
    }
    if st.end.over() {
        st.holder = None;
        st.next_holder = None;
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
    r.note = Some(format!("Целы: {}", names(&roster, st.alive())));
    out.write(r);
}

/// Петарда с горящим фитилём над держащим, кольца под ногами, прицел и полёт новой петарды.
fn visuals(
    time: Res<Time>,
    st: Option<Res<St>>,
    critters: Query<(&Body, &Transform), Without<Fx>>,
    mut q: Query<(&Fx, &mut Transform, &mut Visibility, &mut Sprite, &mut Rides), Without<Body>>,
) {
    let Some(st) = st else { return };
    let at = |i: Option<usize>| i.and_then(|i| critters.iter().find(|(b, _)| b.i == i)).map(|(_, tf)| pos(tf));
    let t = time.elapsed_secs();
    let holder = at(st.holder);
    let aim = at(st.next_holder).filter(|_| st.holder.is_none());
    let flying = aim.filter(|_| st.next < FLY_T);
    let left = st.fuse / st.fuse_len;
    let last = holder.is_some() && st.fuse < 1.0;
    // петарда над держащим или в полёте к следующему
    let cracker = holder.map(|h| h + Vec2::new(0.0, 26.0)).or_else(|| {
        flying.map(|to| {
            let k = 1.0 - st.next / FLY_T;
            st.from.lerp(to + Vec2::new(0.0, 26.0), k) + Vec2::Y * 30.0 * (k * std::f32::consts::PI).sin_x()
        })
    });
    let scale = if last { 1.0 + 0.3 * (1.0 - st.fuse) } else { 1.0 };
    for (kind, mut tf, mut vis, mut sprite, mut on) in &mut q {
        let shown = match kind {
            Fx::Cracker => cracker.inspect(|&p| {
                tf.translation = p.extend(40.0);
                tf.scale = Vec3::splat(scale);
                let blink = last && (t * 10.0) as i32 % 2 == 0;
                sprite.color = if blink { Color::srgb(1.0, 0.45, 0.4) } else { Color::WHITE };
            }),
            Fx::Wick => {
                sprite.custom_size = Some(Vec2::new(1.0, WICK * if holder.is_some() { left } else { 1.0 }));
                cracker
            }
            Fx::Holder => holder.inspect(|&p| {
                tf.translation.x = p.x;
                tf.translation.y = p.y;
                sprite.color = palette::RED.with_alpha(0.55 + 0.45 * (t * 8.0).sin_x().abs());
            }),
            Fx::Giver => at(st.giver.map(|g| g.0)).filter(|_| (t * 12.0) as i32 % 2 == 0).inspect(|&p| {
                tf.translation.x = p.x;
                tf.translation.y = p.y;
            }),
            Fx::Aim => aim.inspect(|&p| {
                tf.translation.x = p.x;
                tf.translation.y = p.y;
                let k = (1.0 - (st.next - FLY_T) / (BETWEEN - FLY_T)).clamp(0.3, 1.0);
                tf.scale = Vec3::splat(k);
            }),
            Fx::Arrow => aim.filter(|_| flying.is_none()).inspect(|&p| {
                tf.translation = (p + Vec2::new(0.0, 34.0 + 3.0 * (t * 8.0).sin_x())).extend(40.0);
            }),
        };
        *vis = if shown.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        let who = match kind {
            Fx::Cracker => st.holder.or(st.next_holder),
            Fx::Holder => st.holder,
            Fx::Giver => st.giver.map(|g| g.0),
            Fx::Aim | Fx::Arrow => st.next_holder,
            Fx::Wick => None,
        };
        on.0 = who.zip(at(who)).map(|(i, p)| (i, pos(&tf) - p));
    }
}

/// Искры с фитиля — оттуда, где петарда нарисована в этом кадре.
fn sparks(mut commands: Commands, time: Res<Time>, st: Option<Res<St>>, mut fx: ResMut<FxRng>, q: Query<(&Fx, &Transform)>) {
    let Some(st) = st.filter(|s| s.holder.is_some()) else { return };
    let Some((_, tf)) = q.iter().find(|(k, _)| **k == Fx::Cracker) else { return };
    let rate = if st.fuse < 1.0 { 54.0 } else { 21.0 };
    if fx.0.chance(rate * time.delta_secs()) {
        // фитиль — дочерний спрайт, повёрнут на 0.6 рад вправо от вертикали
        let dir = Vec2::new(0.6f32.sin_x(), 0.6f32.cos_x());
        let tip = pos(tf) + (Vec2::new(2.5, 4.0) + dir * WICK * st.fuse / st.fuse_len) * tf.scale.x;
        let v = Vec2::new(fx.0.range(-25.0, 25.0), fx.0.range(10.0, 40.0));
        spawn_particle(&mut commands, tip, v, palette::LAMP, 0.3, 60.0, 41.0, 1.0);
    }
}

/// Боты: держащий гонится за ближним (кроме того, кто передал) и делает рывок вблизи;
/// остальные убегают от петарды к свободному месту и отталкивают держащего, если он вплотную.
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
    let mut all: Vec<(usize, Vec2, bool, f32, f32)> = q.iter().map(|(b, tf)| (b.i, pos(tf), b.out, b.cd, b.push_cd)).collect();
    all.sort_by_key(|x| x.0);
    let hp = st.holder.and_then(|h| all.iter().find(|x| x.0 == h)).map(|x| x.1);
    for &(i, p, out, cd, pcd) in &all {
        if !roster.players[i].is_bot {
            continue;
        }
        if out || st.end.over() {
            intents.set(i, Intent::default());
            continue;
        }
        let sk = skill.get(i);
        let b = &mut brains.0[i];
        b.home_t -= dt;
        if b.home_t <= 0.0 {
            b.home_t = rng.range(1.0, 2.0);
            b.home = inside(C + Vec2::new(rng.range(-R.x, R.x), rng.range(-R.y, R.y)) * 0.85);
        }
        let mut it = Intent::default();
        if st.holder == Some(i) {
            let blocked = st.giver.map(|g| g.0);
            let prey = all.iter().filter(|x| x.0 != i && !x.2 && Some(x.0) != blocked).min_by(|a, c| a.1.distance(p).total_cmp(&c.1.distance(p)));
            if let Some(&(_, tp, _, _, _)) = prey {
                it.mv = bot_steer(&mut rng, p, tp, sk);
                it.alt = cd <= 0.0 && tp.distance(p) < 28.0 && rng.chance(0.05 + 0.15 * sk);
            }
        } else if let Some(h) = hp {
            let d = p - h;
            let dist = d.length().max(1.0);
            // от петарды, от бордюра, немного к своей точке
            let mut v = d / dist * (60.0 / dist).min(2.0);
            v -= ((p - C) / R).normalize_or_zero() * (edge(p) - 0.8).max(0.0) * 6.0;
            v += (b.home - p).normalize_or_zero() * 0.3;
            let wobble = (1.0 - sk) * 0.6;
            v += Vec2::new(rng.range(-wobble, wobble), rng.range(-wobble, wobble));
            it.mv = v.clamp_length_max(1.0);
            if dist > 70.0 {
                it.mv *= 0.5;
            }
            it.alt = cd <= 0.0 && dist < 20.0 && rng.chance(0.03 + 0.1 * sk);
            it.action = pcd <= 0.0 && dist < 14.0 && rng.chance(0.05 + 0.2 * sk);
        }
        intents.set(i, it);
    }
}

#[test]
fn fuse_leaves_time_for_all_nine_explosions() {
    let mut elapsed = 0.0;
    for alive in (2..=10).rev() {
        elapsed += fuse_for(alive) + BETWEEN;
    }
    assert!(elapsed < G.info().limit, "{elapsed}");
    assert!(tick_gap(FUSE, FUSE) > 0.9 && tick_gap(0.0, FUSE) < 0.2);
}

#[test]
fn yard_follows_the_curb() {
    // центр не сдвигается, точки за бордюром возвращаются на него
    assert_eq!(inside(C), C);
    assert_eq!(inside(Vec2::new(0.0, 0.0)), Vec2::new(0.0, 0.0));
    for p in [Vec2::new(-200.0, 0.0), Vec2::new(0.0, 120.0), Vec2::new(0.0, -150.0), Vec2::new(170.0, 40.0)] {
        assert!((edge(inside(p)) - 1.0).abs() < 1e-3, "{p}");
    }
    // старая невидимая стена на y = -18 больше не мешает: верх двора у +60
    assert_eq!(inside(Vec2::new(0.0, 40.0)), Vec2::new(0.0, 40.0));
    assert!((inside(Vec2::new(0.0, 100.0)).y - 60.0).abs() < 0.5);
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Fx>();
    r.res::<St>();
    r.res::<Brains>();
}
