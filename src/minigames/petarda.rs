//! «Петарда»: горячая картошка. У одного в лапах горит петарда, касанием она переходит к соседу.
//! Фитиль скрытый; шарахнуло — держащий выбыл, новая петарда достаётся случайному.
use bevy::prelude::*;

use super::kit::*;
use super::{on_screen, playing, Game};
use crate::art::{self, Art};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;
use crate::scenery;

const G: Game = Game::Petarda;
const SPEED: f32 = 60.0;
/// Держащий чуть быстрее, иначе не догнать.
const HOLDER_BOOST: f32 = 1.15;
const MIN: Vec2 = Vec2::new(-150.0, -84.0);
const MAX: Vec2 = Vec2::new(150.0, -18.0);
const TAG_R: f32 = 10.0;
/// Сразу вернуть тому, кто передал, нельзя.
const NO_TAGBACK: f32 = 0.9;
const BETWEEN: f32 = 0.6;

#[derive(Resource, Clone)]
struct St {
    holder: Option<usize>,
    /// Сколько ещё гореть фитилю.
    fuse: f32,
    /// Кто передал и сколько ему ещё нельзя вернуть.
    giver: Option<(usize, f32)>,
    /// Пауза до новой петарды.
    next: f32,
    out_at: Vec<Option<f32>>,
    end: End,
    cracker: Handle<Image>,
}

impl St {
    fn alive(&self) -> Vec<usize> {
        (0..self.out_at.len()).filter(|&i| self.out_at[i].is_none()).collect()
    }
}

#[derive(Component, Clone)]
struct Cracker;

#[derive(Resource, Default, Clone)]
struct Brains(Vec<Brain>);

#[derive(Clone, Default)]
struct Brain {
    home: Vec2,
    home_t: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, cracker.in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut images: ResMut<Assets<Image>>, mut rng: ResMut<GameRng>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    scenery::spawn_yard_backdrop(&mut commands, scope.clone());
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let p = Vec2::new(0.0, -50.0) + Vec2::new(a.cos() * 80.0, a.sin() * 24.0);
        let e = spawn_critter(&mut commands, &art, &roster, i, p.round());
        commands.entity(e).insert((Body::new(i), scope.clone()));
    }
    let cracker = art::make(&mut images, &["..y.", "..k.", ".kk.", "krrk", "kwwk", "krrk", "krrk", ".kk."], &[('k', art::K), ('r', [0xd8, 0x40, 0x40]), ('w', [0xf0, 0xec, 0xe6]), ('y', [0xff, 0xd6, 0x6b])]);
    commands.spawn((Cracker, Sprite { image: cracker.clone(), ..default() }, Transform::from_xyz(0.0, 0.0, 40.0), Visibility::Hidden, scope));
    let holder = rng.int(0, n as i32) as usize;
    let fuse = fuse_for(n, &mut rng);
    commands.insert_resource(St { holder: Some(holder), fuse, giver: None, next: 0.0, out_at: vec![None; n], end: End::default(), cracker });
    commands.insert_resource(Brains(vec![Brain::default(); n]));
    hud.0 = String::new();
}

/// Фитиль: чем меньше осталось игроков, тем короче. На 10 игроках все фитили и паузы ~31 с (лимит 35).
fn fuse_for(alive: usize, rng: &mut GameRng) -> f32 {
    let base = 1.6 + alive as f32 * 0.2;
    rng.range(base * 0.7, base * 1.3)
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
    let holder = st.holder;
    walk(&mut list, &intents, dt, SPEED, MIN, MAX, |i, _| if Some(i) == holder { HOLDER_BOOST } else { 1.0 });
    for _ in shoves(&mut list) {
        sfx.write(Sfx::Hit);
    }
    if let Some((g, t)) = st.giver {
        st.giver = if t - dt > 0.0 { Some((g, t - dt)) } else { None };
    }
    if let Some(h) = st.holder {
        // передача касанием: ближайший живой, кроме того, кто только что передал
        let ph = pos(&list[h].1);
        let blocked = st.giver.map(|g| g.0);
        let to = list
            .iter()
            .filter(|(b, _, _)| b.i != h && !b.out && Some(b.i) != blocked)
            .map(|(b, tf, _)| (b.i, pos(tf).distance(ph)))
            .filter(|x| x.1 < TAG_R)
            .min_by(|a, c| a.1.total_cmp(&c.1));
        if let Some((t, _)) = to {
            st.holder = Some(t);
            st.giver = Some((h, NO_TAGBACK));
            sfx.write(Sfx::Cap);
        }
        st.fuse -= dt;
        if st.fuse <= 0.0 {
            let h = st.holder.unwrap_or(h);
            st.out_at[h] = Some(clock.elapsed);
            st.holder = None;
            st.giver = None;
            st.next = BETWEEN;
            let (b, tf, c) = &mut list[h];
            b.out = true;
            b.dash = 0.0;
            c.anim = Anim::Fail;
            let p = pos(tf) + Vec2::new(0.0, 10.0);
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
            st.holder = rng.pick(&alive);
            st.fuse = fuse_for(alive.len(), &mut rng);
            sfx.write(Sfx::Beep);
        }
    }
    if clock.time_up() {
        st.end.mark(&clock);
    }
    if st.end.over() {
        st.holder = None;
        for (b, _, c) in list.iter_mut() {
            if !b.out {
                c.anim = Anim::Win;
            }
        }
        sfx.write(Sfx::Win);
    }
    let me = roster.me();
    hud.0 = match (me, st.holder) {
        (Some(m), _) if st.out_at[m].is_some() => "Ты подорвался".into(),
        (Some(m), Some(h)) if m == h => "Петарда у тебя! Передай!".into(),
        (_, Some(h)) => format!("Петарда у: {}", roster.players[h].name),
        _ => format!("В игре: {}", st.alive().len()),
    };
}

fn finish(clock: Res<RoundClock>, roster: Res<Roster>, mut st: ResMut<St>, mut out: MessageWriter<RoundOver>) {
    if !st.end.due(&clock) {
        return;
    }
    let mut r = by_survival(&st.out_at, |_| 0.0);
    r.note = Some(format!("Целы: {}", names(&roster, st.alive())));
    out.write(r);
}

/// Петарда над головой держащего; ближе к взрыву искрит чаще.
fn cracker(
    mut commands: Commands,
    time: Res<Time>,
    st: Option<Res<St>>,
    mut fx: ResMut<FxRng>,
    critters: Query<(&Body, &Transform), Without<Cracker>>,
    mut q: Query<(&mut Transform, &mut Visibility), With<Cracker>>,
) {
    let Some(st) = st else { return };
    let Ok((mut tf, mut vis)) = q.single_mut() else { return };
    let Some((_, htf)) = st.holder.and_then(|h| critters.iter().find(|(b, _)| b.i == h)) else {
        *vis = Visibility::Hidden;
        return;
    };
    *vis = Visibility::Inherited;
    let shake = if st.fuse < 1.5 { (time.elapsed_secs() * 40.0).sin().signum() } else { 0.0 };
    tf.translation = (pos(htf) + Vec2::new(shake, 24.0)).round().extend(40.0);
    let rate = if st.fuse < 1.5 { 0.9 } else { 0.35 };
    if fx.0.chance(rate) {
        let v = Vec2::new(fx.0.range(-25.0, 25.0), fx.0.range(10.0, 40.0));
        spawn_particle(&mut commands, tf.translation.truncate() + Vec2::new(0.0, 4.0), v, palette::LAMP, 0.3, 60.0, 41.0, 1.0);
    }
}

/// Боты: держащий гонится за ближним (кроме того, кто передал) и делает рывок вблизи;
/// остальные убегают от петарды к свободному месту.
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
    let mut all: Vec<(usize, Vec2, bool, f32)> = q.iter().map(|(b, tf)| (b.i, pos(tf), b.out, b.cd)).collect();
    all.sort_by_key(|x| x.0);
    let hp = st.holder.and_then(|h| all.iter().find(|x| x.0 == h)).map(|x| x.1);
    for &(i, p, out, cd) in &all {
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
            b.home = Vec2::new(rng.range(MIN.x + 10.0, MAX.x - 10.0), rng.range(MIN.y + 6.0, MAX.y - 6.0));
        }
        let mut it = Intent::default();
        if st.holder == Some(i) {
            let blocked = st.giver.map(|g| g.0);
            let prey = all.iter().filter(|x| x.0 != i && !x.2 && Some(x.0) != blocked).min_by(|a, c| a.1.distance(p).total_cmp(&c.1.distance(p)));
            if let Some(&(_, tp, _, _)) = prey {
                it.mv = bot_steer(&mut rng, p, tp, sk);
                it.action = cd <= 0.0 && tp.distance(p) < 28.0 && rng.chance(0.05 + 0.15 * sk);
            }
        } else if let Some(h) = hp {
            let d = p - h;
            let dist = d.length().max(1.0);
            // от петарды, от стен, немного к своей точке
            let mut v = d / dist * (60.0 / dist).min(2.0);
            v.x += ((MIN.x + 20.0 - p.x).max(0.0) - (p.x - (MAX.x - 20.0)).max(0.0)) * 0.08;
            v.y += ((MIN.y + 12.0 - p.y).max(0.0) - (p.y - (MAX.y - 12.0)).max(0.0)) * 0.12;
            v += (b.home - p).normalize_or_zero() * 0.3;
            let wobble = (1.0 - sk) * 0.6;
            v += Vec2::new(rng.range(-wobble, wobble), rng.range(-wobble, wobble));
            it.mv = v.clamp_length_max(1.0);
            if dist > 70.0 {
                it.mv *= 0.5;
            }
            it.action = cd <= 0.0 && dist < 20.0 && rng.chance(0.03 + 0.1 * sk);
        }
        intents.set(i, it);
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Cracker>();
    r.res::<St>();
    r.res::<Brains>();
}
