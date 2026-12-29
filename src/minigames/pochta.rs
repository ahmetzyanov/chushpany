//! «Голубиная почта»: вид сверху. Над двором летают стаи голубей, на асфальте растут
//! тени-мишени, потом шлёп. Толкай соседей под тени. Меньше попаданий — лучше.
use bevy::prelude::*;

use super::{on_screen, playing, Game};
use crate::art::{Art, Sheet};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;

const G: Game = Game::Pochta;

const SPEED: f32 = 55.0;
const DASH_T: f32 = 0.18;
const DASH_V: f32 = 160.0;
const COOLDOWN: f32 = 1.0;
const KNOCK: f32 = 125.0;
const SLIDE: f32 = 70.0;
const FRICTION: f32 = 5.0;
const BODY_R: f32 = 5.0;
const HIT_DIST: f32 = 11.0;
const STUN: f32 = 0.6;
const END_PAUSE: f32 = 1.3;

/// Пятно попадания: полуоси эллипса вокруг точки ног.
const SPOT_RX: f32 = 10.0;
const SPOT_RY: f32 = 7.0;
/// Высота полёта голубей (сдвиг спрайта над тенью).
const ALT: f32 = 34.0;

/// Поле: где могут стоять ноги.
const FIELD_MIN: Vec2 = Vec2::new(-152.0, -86.0);
const FIELD_MAX: Vec2 = Vec2::new(152.0, 70.0);

#[derive(Resource, Clone)]
struct Pochta {
    hits: Vec<u32>,
    single_t: f32,
    flock_t: f32,
    /// Моменты ковровых налётов.
    carpets: Vec<f32>,
    carpet_banner: f32,
    done_at: Option<f32>,
    sent: bool,
}

/// Размер голубя (actors2/8–9) и пятна помёта (fx/3).
const PIGEON: f32 = 22.0;
const SPLAT: f32 = 12.0;

#[derive(Component, Clone)]
pub(super) struct Pl {
    i: usize,
    vel: Vec2,
    dash: f32,
    dash_dir: Vec2,
    queue: DashQueue,
    dashed: bool,
    cd: f32,
    lock: f32,
    face: Vec2,
    spots: u32,
}

impl Pl {
    pub(super) fn dash_left(&self, me: usize) -> Option<f32> {
        (self.i == me).then_some(self.cd.max(self.lock) / COOLDOWN)
    }
}

/// Подарок: тень растёт, потом шлёп.
#[derive(Component, Clone)]
struct DropSpot {
    age: f32,
    dur: f32,
}

/// Падающая капля над тенью.
#[derive(Component, Clone)]
struct Blob;

/// Пятно на асфальте после шлепка.
#[derive(Component, Clone)]
struct GroundSplat {
    t: f32,
}

/// Белое пятнышко на зверьке (дочерний спрайт), смещение от центра тела.
#[derive(Component, Clone)]
struct BodySpot {
    off: Vec2,
}

#[derive(Component, Clone)]
struct Pigeon {
    vel: Vec2,
    /// Через сколько следующий подарок; None — больше не сбрасывает.
    next: Option<f32>,
    /// Сколько ещё подарков.
    left: u32,
    /// Пауза между подарками.
    every: f32,
    dur: f32,
    flap: f32,
}

#[derive(Component, Clone)]
struct PigeonBody;

#[derive(Resource, Default, Clone)]
struct Brains(Vec<Brain>);

#[derive(Clone, Default)]
struct Brain {
    home: Vec2,
    home_t: f32,
    think: f32,
    mv: Vec2,
    goof: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (spawner, pigeons, drops, logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, (body_spots, splats, idle_pigeons).in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

#[allow(clippy::too_many_arguments)]
fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut rng: ResMut<GameRng>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    crate::scenery::backdrop(&mut commands, "pochta", scope.clone());

    // зверьки
    let cols = n.div_ceil(2).max(1);
    for i in 0..n {
        let row = i / cols;
        let col = i % cols;
        let x = -110.0 + 220.0 * (col as f32 + 0.5) / cols as f32 + if row == 1 { 14.0 } else { 0.0 };
        let y = if n <= 3 { -10.0 } else if row == 0 { 14.0 } else { -36.0 };
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, y).round());
        commands.entity(e).insert((Pl { i, vel: Vec2::ZERO, dash: 0.0, queue: default(), dash_dir: Vec2::X, dashed: false, cd: 0.5, lock: 0.0, face: Vec2::X, spots: 0 }, scope.clone()));
    }
    // голуби на газоне до начала: сидят и клюют
    for k in 0..3 {
        let x = -40.0 + k as f32 * 30.0 + rng.range(-6.0, 6.0);
        commands.spawn((
            IdlePigeon { t: rng.range(0.0, 3.0) },
            Sprite { flip_x: k % 2 == 0, ..art.prop(Sheet::Actors2, 9, PIGEON * 0.8) },
            Transform::from_xyz(x.round(), 82.0, 2.5),
            scope.clone(),
        ));
    }
    let a = rng.range(7.0, 9.0);
    let b = rng.range(15.0, 17.0);
    commands.insert_resource(Pochta {
        hits: vec![0; n],
        single_t: 1.0,
        flock_t: 1.8,
        carpets: vec![a, b, rng.range(22.0, 24.0)],
        carpet_banner: 0.0,
        done_at: None,
        sent: false,
    });
    commands.insert_resource(Brains(vec![Brain::default(); n]));
    hud.0 = "Попаданий: 0".to_string();
}

/// Голуби на газоне, которые взлетают с началом игры.
#[derive(Component, Clone)]
struct IdlePigeon {
    t: f32,
}

fn idle_pigeons(mut commands: Commands, art: Res<Art>, time: Res<Time>, clock: Res<RoundClock>, st: Option<Res<Pochta>>, mut q: Query<(Entity, &mut IdlePigeon, &mut Transform, &mut Sprite)>) {
    if st.is_none() {
        return;
    }
    let dt = time.delta_secs();
    for (e, mut p, mut tf, mut s) in &mut q {
        p.t += dt;
        if clock.elapsed > 0.2 {
            // взлетают
            art.set_prop(&mut s, Sheet::Actors2, 8 + ((p.t * 8.0) as usize) % 2);
            tf.translation.y += 60.0 * dt;
            tf.translation.x += if s.flip_x { -40.0 } else { 40.0 } * dt;
            if tf.translation.y > 110.0 {
                commands.entity(e).despawn();
            }
        } else {
            // клюёт: подпрыгивает
            tf.translation.y = 82.0 + if (p.t * 2.0).fract() < 0.2 { -1.0 } else { 0.0 };
        }
    }
}

/// Предсказание, где окажется точка (для одиночных прицельных подарков).
fn field_clamp(p: Vec2) -> Vec2 {
    p.clamp(FIELD_MIN, FIELD_MAX)
}

fn spawn_drop(commands: &mut Commands, art: &Art, target: Vec2, dur: f32) {
    let t = target.round();
    commands
        .spawn((
            DropSpot { age: 0.0, dur },
            Sprite { image: art.soft_shadow.clone(), color: Color::srgba(0.12, 0.1, 0.14, 0.5), custom_size: Some(Vec2::ZERO), ..default() },
            Transform::from_xyz(t.x, t.y, 4.0),
            DespawnOnExit(G),
        ))
        .with_children(|p| {
            p.spawn((Blob, art.prop(Sheet::Fx, 3, 7.0), Transform::from_xyz(0.0, 60.0, 30.0), Visibility::Hidden));
        });
}

#[allow(clippy::too_many_arguments)]
fn spawn_pigeon(commands: &mut Commands, art: &Art, ground: Vec2, vel: Vec2, drops: u32, every: f32, first: f32, dur: f32) {
    commands
        .spawn((
            Pigeon { vel, next: if drops > 0 { Some(first) } else { None }, left: drops, every, dur, flap: ground.x * 0.1 },
            Transform::from_xyz(ground.x, ground.y, 0.0),
            Visibility::default(),
            DespawnOnExit(G),
        ))
        .with_children(|p| {
            p.spawn((Sprite { flip_x: vel.x < 0.0, ..art.prop(Sheet::Actors2, 8, PIGEON) }, Transform::from_xyz(0.0, ALT, 40.0), PigeonBody));
            p.spawn((Sprite { image: art.soft_shadow.clone(), color: Color::srgba(0.02, 0.05, 0.06, 0.35), custom_size: Some(Vec2::new(SPOT_RX, SPOT_RY)), ..default() }, Transform::from_xyz(0.0, 0.0, 3.5)));
        });
}

/// Расписание: одиночные капли, стаи с линиями, редкий ковровый налёт. Со временем плотнее.
#[allow(clippy::too_many_arguments)]
fn spawner(mut commands: Commands, art: Res<Art>, time: Res<Time>, clock: Res<RoundClock>, roster: Res<Roster>, mut st: ResMut<Pochta>, mut rng: ResMut<GameRng>, mut sfx: MessageWriter<Sfx>, players: Query<(&Pl, &Transform)>) {
    if st.done_at.is_some() || clock.limit - clock.elapsed < 1.3 {
        return;
    }
    let dt = time.delta_secs();
    let n = roster.len() as f32;
    let k = (clock.elapsed / clock.limit).clamp(0.0, 1.0);
    // одиночные: рядом со случайным игроком
    st.single_t -= dt;
    if st.single_t <= 0.0 {
        let base = 1.1 - 0.78 * k;
        st.single_t = base / (0.4 + 0.15 * n) * rng.range(0.7, 1.3);
        let list: Vec<Vec2> = players.iter().map(|(_, tf)| tf.translation.truncate()).collect();
        if let Some(&p) = list.get(rng.int(0, list.len() as i32) as usize) {
            // иногда очередь из 2–3 подарков вокруг цели
            let count = if rng.chance(0.22 + 0.36 * k) { rng.int(2, 4) } else { 1 };
            for _ in 0..count {
                let off = Vec2::new(rng.range(-8.0, 8.0), rng.range(-5.0, 5.0));
                let target = field_clamp(p + off);
                spawn_drop(&mut commands, &art, target, rng.range(1.0, 1.15) - 0.28 * k);
            }
        }
    }
    // стая
    st.flock_t -= dt;
    if st.flock_t <= 0.0 {
        st.flock_t = (5.0 - 2.6 * k) * rng.range(0.8, 1.2);
        let from_left = rng.chance(0.5);
        let sx = if from_left { -185.0 } else { 185.0 };
        let y0 = rng.range(-70.0, 55.0);
        let y1 = (y0 + rng.range(-50.0, 50.0)).clamp(-75.0, 60.0);
        let dir = (Vec2::new(-sx, y1) - Vec2::new(sx, y0)).normalize();
        let speed = rng.range(75.0, 100.0);
        let count = rng.int(3, 6 + (k * 3.0) as i32);
        let liner = rng.int(0, count);
        let side = Vec2::new(-dir.y, dir.x);
        for j in 0..count {
            // клин
            let back = (j as f32 * 0.5).ceil() * 12.0;
            let lat = if j % 2 == 0 { 1.0 } else { -1.0 } * (j as f32 * 0.5).ceil() * 10.0;
            let g = Vec2::new(sx, y0) - dir * back + side * lat;
            let (drops, every) = if j == liner && rng.chance(0.5 + k * 0.4) { (rng.int(4, 8) as u32, 0.28) } else { (rng.int(0, 3) as u32, rng.range(0.5, 1.2)) };
            let first = rng.range(0.6, 1.6);
            spawn_pigeon(&mut commands, &art, g, dir * speed, drops, every, first, 1.0);
        }
        sfx.write(Sfx::Whoosh);
    }
    // ковровый налёт: колонна голубей поперёк двора, с парой просветов
    if st.carpets.first().map(|&t| clock.elapsed >= t).unwrap_or(false) {
        st.carpets.remove(0);
        st.carpet_banner = 2.5;
        let from_left = rng.chance(0.5);
        let sx = if from_left { -190.0 } else { 190.0 };
        let dir = Vec2::new(if from_left { 1.0 } else { -1.0 }, 0.0);
        let rows = 11;
        let gap = rng.int(1, rows - 2);
        let gap2 = rng.int(0, rows);
        for r in 0..rows {
            if r == gap || r == gap + 1 || r == gap2 {
                continue;
            }
            let y = FIELD_MIN.y + 6.0 + r as f32 * (FIELD_MAX.y - FIELD_MIN.y - 12.0) / (rows - 1) as f32;
            let g = Vec2::new(sx - rng.range(0.0, 14.0), y);
            spawn_pigeon(&mut commands, &art, g, dir * 80.0, 12, rng.range(0.38, 0.5), rng.range(0.3, 0.6), 1.2);
        }
        sfx.write(Sfx::Honk);
    }
}

#[allow(clippy::too_many_arguments)]
fn pigeons(mut commands: Commands, art: Res<Art>, time: Res<Time>, st: Res<Pochta>, mut q: Query<(Entity, &mut Pigeon, &mut Transform, &Children)>, mut bodies: Query<&mut Sprite, With<PigeonBody>>, mut sfx: MessageWriter<Sfx>, mut rng: ResMut<GameRng>) {
    let dt = time.delta_secs();
    for (e, mut p, mut tf, children) in &mut q {
        p.flap += dt;
        let g = tf.translation.truncate() + p.vel * dt;
        tf.translation.x = g.x;
        tf.translation.y = g.y;
        for ch in children.iter() {
            if let Ok(mut s) = bodies.get_mut(ch) {
                art.set_prop(&mut s, Sheet::Actors2, 8 + ((p.flap * 7.0) as usize) % 2);
            }
        }
        if g.x.abs() > 210.0 || g.y.abs() > 160.0 {
            commands.entity(e).despawn();
            continue;
        }
        if let Some(t) = p.next {
            let t = t - dt;
            if t <= 0.0 && st.done_at.is_none() {
                // подарок падает туда, где тень голубя будет через dur
                let target = g + p.vel * p.dur;
                let inside = target.x > FIELD_MIN.x - 4.0 && target.x < FIELD_MAX.x + 4.0 && target.y > FIELD_MIN.y - 4.0 && target.y < FIELD_MAX.y + 4.0;
                if inside {
                    spawn_drop(&mut commands, &art, field_clamp(target), p.dur);
                    p.left = p.left.saturating_sub(1);
                    if rng.chance(0.15) {
                        sfx.write(Sfx::Click);
                    }
                }
                p.next = if p.left > 0 { Some(p.every) } else { None };
            } else {
                p.next = Some(t);
            }
        }
    }
}

/// Тени растут, в конце шлёп: попадание по тем, кто в пятне.
#[allow(clippy::too_many_arguments)]
fn drops(
    mut commands: Commands,
    art: Res<Art>,
    time: Res<Time>,
    mut st: ResMut<Pochta>,
    mut effects: ResMut<Effects>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut q: Query<(Entity, &mut DropSpot, &mut Sprite, &Transform, &Children), Without<Blob>>,
    mut blobs: Query<(&mut Transform, &mut Visibility), (With<Blob>, Without<DropSpot>)>,
    mut players: Query<(Entity, &mut Pl, &Transform), (Without<DropSpot>, Without<Blob>)>,
) {
    let dt = time.delta_secs();
    for (e, mut d, mut s, tf, children) in &mut q {
        if st.done_at.is_some() {
            commands.entity(e).despawn();
            continue;
        }
        d.age += dt;
        let k = (d.age / d.dur).clamp(0.0, 1.0);
        s.custom_size = Some(Vec2::new(SPOT_RX, SPOT_RY) * 2.0 * (0.15 + 0.85 * k));
        let left = d.dur - d.age;
        s.color = if left < 0.35 && (d.age * 14.0) as i32 % 2 == 0 {
            Color::srgba(1.0, 0.44, 0.35, 0.9)
        } else {
            Color::srgba(0.06, 0.05, 0.08, 0.6 + 0.35 * k)
        };
        for ch in children.iter() {
            if let Ok((mut btf, mut bvis)) = blobs.get_mut(ch) {
                if left < 0.3 {
                    *bvis = Visibility::Inherited;
                    btf.translation.y = left.max(0.0) / 0.3 * 70.0 + 2.0;
                } else {
                    *bvis = Visibility::Hidden;
                }
            }
        }
        if d.age >= d.dur {
            let c = tf.translation.truncate();
            commands.entity(e).despawn();
            commands.spawn((GroundSplat { t: 0.0 }, art.prop(Sheet::Fx, 3, SPLAT), Transform::from_xyz(c.x, c.y, 4.5), DespawnOnExit(G)));
            burst(&mut commands, &mut rng, c + Vec2::new(0.0, 1.0), Color::srgb(0.97, 0.96, 0.93), 5, 35.0, 24.0);
            for (pe, mut pl, ptf) in &mut players {
                let dp = ptf.translation.truncate() - c;
                let r = (dp.x / SPOT_RX).hypot_x(dp.y / SPOT_RY);
                if r <= 1.0 {
                    let i = pl.i;
                    if let Some(h) = st.hits.get_mut(i) {
                        *h += 1;
                    }
                    effects.add(i, Effect::Stun, STUN);
                    pl.dash = 0.0;
                    pl.vel *= 0.3;
                    sfx.write(Sfx::Splat);
                    burst(&mut commands, &mut rng, ptf.translation.truncate() + Vec2::new(0.0, 10.0), Color::srgb(0.97, 0.96, 0.93), 10, 55.0, 25.0);
                    // белое пятнышко на шерсти
                    if pl.spots < 14 {
                        pl.spots += 1;
                        let off = Vec2::new(rng.range(-5.0, 5.0).round(), rng.range(-4.0, 5.0).round());
                        let ch = commands.spawn((BodySpot { off }, art.prop(Sheet::Fx, 3, 5.0), Transform::from_xyz(off.x, off.y + 8.0, 0.25))).id();
                        commands.entity(pe).add_child(ch);
                    }
                }
            }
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
    effects: Res<Effects>,
    mut st: ResMut<Pochta>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut hud: ResMut<HudLine>,
    mut q: Query<(&mut Pl, &mut Transform, &mut Critter)>,
) {
    let dt = time.delta_secs().min(0.1);
    st.carpet_banner = (st.carpet_banner - dt).max(0.0);
    if st.done_at.is_some() {
        return;
    }
    let mut list: Vec<_> = q.iter_mut().collect();
    for (pl, tf, c) in list.iter_mut() {
        let it = intents.get(pl.i);
        pl.cd = (pl.cd - dt).max(0.0);
        if it.mv.length() > 0.2 && pl.lock <= 0.0 {
            pl.face = it.mv.normalize();
        }
        let dir = if it.mv.length() > 0.2 { it.mv.normalize() } else { pl.face };
        let blocked = pl.dash > 0. || pl.lock > 0. || effects.has(pl.i, Effect::Stun);
        let cd = pl.cd;
        if let Some(dir) = pl.queue.take(it.action || it.alt, dir, cd, blocked) {
            pl.dash = DASH_T;
            pl.dash_dir = dir;
            pl.cd = COOLDOWN;
            sfx.write(Sfx::Whoosh);
        }
        if pl.dash > 0. {
            if rng.chance(0.5) {
                spawn_particle(&mut commands, tf.translation.truncate(), -pl.dash_dir * 15.0, palette::CURB, 0.3, 0.0, 9.0, 1.0);
            }
        }
        pl.dashed = pl.dash > 0.;
        let p = &mut **pl;
        let delta = skid(&mut p.dash, &mut p.lock, &mut p.vel, p.dash_dir, it.mv * SPEED, DASH_V, SLIDE, FRICTION, dt);
        let v = delta / dt.max(1e-6);
        tf.translation += delta.extend(0.);
        let stun = effects.of(pl.i).secs(Effect::Stun);
        c.anim = if stun > 0.12 {
            Anim::Fail
        } else if v.length() > 6.0 {
            Anim::Run
        } else {
            Anim::Idle
        };
        if v.x.abs() > 4.0 {
            c.facing_left = v.x < 0.0;
        }
    }
    // попадания рывком
    let n = list.len();
    for a in 0..n {
        if !list[a].0.dashed {
            continue;
        }
        let pa = list[a].1.translation.truncate();
        let dir = list[a].0.dash_dir;
        let mut hit: Option<usize> = None;
        let mut best = HIT_DIST;
        for b in 0..n {
            if b == a {
                continue;
            }
            let d = list[b].1.translation.truncate().distance(pa);
            if d < best {
                best = d;
                hit = Some(b);
            }
        }
        if let Some(b) = hit {
            let pb = list[b].1.translation.truncate();
            let push = (dir * 0.75 + (pb - pa).normalize_or(dir) * 0.25).normalize_or(dir);
            {
                let tb = &mut list[b].0;
                tb.vel = push * KNOCK;
                tb.lock = 0.45;
                tb.dash = 0.0;
                tb.dashed = false;
            }
            {
                let ta = &mut list[a].0;
                ta.dash = 0.0;
                ta.vel = -dir * 25.0;
                ta.lock = 0.15;
            }
            sfx.write(Sfx::Hit);
            burst(&mut commands, &mut rng, (pa + pb) * 0.5 + Vec2::new(0.0, 8.0), palette::CREAM, 6, 50.0, 25.0);
        }
    }
    // толкотня и края
    let mut pts: Vec<(Vec2, f32)> = list.iter().map(|(_, tf, _)| (tf.translation.truncate(), BODY_R)).collect();
    separate(&mut pts);
    for (k, (pl, tf, _)) in list.iter_mut().enumerate() {
        let p = pts[k].0;
        let cl = field_clamp(p);
        if cl.x != p.x {
            pl.vel.x = -pl.vel.x * 0.3;
        }
        if cl.y != p.y {
            pl.vel.y = -pl.vel.y * 0.3;
        }
        tf.translation.x = cl.x;
        tf.translation.y = cl.y;
    }
    let human = roster.me();
    let mine = human.and_then(|h| st.hits.get(h).copied());
    let banner = if st.carpet_banner > 0.0 { " · КОВРОВЫЙ НАЛЁТ!" } else { "" };
    hud.0 = match mine {
        Some(h) => format!("Попаданий: {h}{banner}"),
        None => {
            let best = st.hits.iter().copied().min().unwrap_or(0);
            format!("Меньше всех: {best}{banner}")
        }
    };
    if clock.time_up() {
        st.done_at = Some(clock.elapsed);
        let lo = st.hits.iter().copied().min().unwrap_or(0);
        let hi = st.hits.iter().copied().max().unwrap_or(0);
        for (pl, _, c) in list.iter_mut() {
            let h = st.hits.get(pl.i).copied().unwrap_or(0);
            pl.vel = Vec2::ZERO;
            pl.dash = 0.0;
            c.anim = if h == lo { Anim::Win } else if h == hi && hi > lo { Anim::Fail } else { Anim::Idle };
        }
        sfx.write(Sfx::Win);
    }
}

fn finish(clock: Res<RoundClock>, roster: Res<Roster>, mut st: ResMut<Pochta>, mut out: MessageWriter<RoundOver>) {
    let Some(at) = st.done_at else { return };
    if st.sent || clock.elapsed < at + clock.pause(END_PAUSE) {
        return;
    }
    st.sent = true;
    let n = roster.len();
    let scores: Vec<f32> = (0..n).map(|i| -(st.hits.get(i).copied().unwrap_or(0) as f32)).collect();
    debug!("pochta: попадания {:?}", st.hits);
    let mut r = RoundOver::from_scores(&scores);
    let hi = st.hits.iter().copied().max().unwrap_or(0);
    let worst: Vec<String> = (0..n).filter(|&i| st.hits.get(i).copied().unwrap_or(0) == hi).map(|i| roster.players[i].name.clone()).collect();
    r.note = Some(if hi == 0 {
        "Голуби промахнулись по всем!".to_string()
    } else if worst.len() == 1 {
        format!("{} весь в белых пятнах ({})", worst[0], hi)
    } else {
        format!("Все в пятнах: {} (по {})", worst.join(", "), hi)
    });
    out.write(r);
}

/// Пятнышки держатся на теле: повторяем смещение/поворот тела из общей анимации.
fn body_spots(critters: Query<(&Critter, &Children)>, mut spots: Query<(&BodySpot, &mut Transform, &mut Sprite)>) {
    for (c, children) in &critters {
        let frame = (c.t / 0.13) as i32;
        let flip = c.facing_left;
        let (mut body, mut rot) = (Vec2::new(0.0, 8.0), 0.0f32);
        match c.anim {
            Anim::Idle => body.y += if frame % 8 < 4 { 0.0 } else { -1.0 },
            Anim::Run => body.y += (frame % 2) as f32,
            Anim::Carry => body.y += if frame % 4 < 2 { 0.0 } else { -1.0 },
            Anim::Fail => {
                if c.t < 0.5 {
                    body.x += if frame % 2 == 0 { 1.0 } else { -1.0 };
                } else {
                    rot = if flip { -1.0 } else { 1.0 } * std::f32::consts::FRAC_PI_2;
                    body.y = 7.0;
                }
            }
            Anim::Win => {
                let hop = [0., 3., 5., 6., 6., 5., 3., 0., 0., 0.];
                body.y += hop[(frame.rem_euclid(10)) as usize];
            }
            Anim::Sleep => {
                rot = std::f32::consts::FRAC_PI_2;
                body.y = 7.0;
            }
            Anim::Hidden => {}
        }
        for ch in children.iter() {
            if let Ok((sp, mut tf, mut s)) = spots.get_mut(ch) {
                let o = Vec2::new(if flip { -sp.off.x } else { sp.off.x }, sp.off.y);
                let r = Vec2::from_angle(rot).rotate(o);
                tf.translation.x = body.x + r.x;
                tf.translation.y = body.y + r.y;
                tf.rotation = Quat::from_rotation_z(rot);
                s.flip_x = flip;
            }
        }
    }
}

fn splats(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut GroundSplat, &mut Sprite)>) {
    let dt = time.delta_secs();
    for (e, mut g, mut s) in &mut q {
        g.t += dt;
        if g.t > 4.0 {
            commands.entity(e).despawn();
        } else if g.t > 2.5 {
            s.color = Color::srgba(1.0, 1.0, 1.0, 1.0 - (g.t - 2.5) / 1.5);
        }
    }
}

/// Боты: уходят из теней (с реакцией по умению), иногда толкают соседа под тень.
#[allow(clippy::too_many_arguments)]
fn bots(
    time: Res<Time>,
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    st: Res<Pochta>,
    mut brains: ResMut<Brains>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
    players: Query<(&Pl, &Transform)>,
    drops: Query<(&DropSpot, &Transform)>,
) {
    let dt = time.delta_secs();
    let all: Vec<(usize, Vec2, f32, f32, f32)> = players.iter().map(|(pl, tf)| (pl.i, tf.translation.truncate(), pl.cd, pl.dash, pl.lock)).collect();
    let ds: Vec<(Vec2, f32, f32)> = drops.iter().map(|(d, tf)| (tf.translation.truncate(), d.age, d.dur - d.age)).collect();
    for &(i, p, cd, dash, lock) in &all {
        if i >= roster.len() || !roster.players[i].is_bot {
            continue;
        }
        if brains.0.len() <= i {
            brains.0.resize(i + 1, Brain::default());
        }
        if st.done_at.is_some() {
            intents.set(i, Intent::default());
            continue;
        }
        let sk = skill.get(i);
        let react = 0.7 - 0.5 * sk;
        let b = &mut brains.0[i];
        b.home_t -= dt;
        if b.home_t <= 0.0 {
            b.home_t = rng.range(2.0, 5.0);
            b.home = Vec2::new(rng.range(-120.0, 120.0), rng.range(-70.0, 55.0));
        }
        // видимые угрозы
        // невнимательные замечают часть теней только когда те мигают красным
        let attention = 0.2 + 0.65 * sk;
        let seen: Vec<(Vec2, f32)> = ds
            .iter()
            .filter(|d| {
                // по месту капли, а не по номеру сущности: номера у игроков по сети разные, и боты расходились
                let noticed = hash(d.0.x as i32 * 4096 + d.0.y as i32, i as i32 * 7919) < attention;
                if noticed { d.1 >= react } else { d.2 < 0.1 }
            })
            .map(|d| (d.0, d.2))
            .collect();
        b.think -= dt;
        let mut action = false;
        if b.think <= 0.0 {
            b.think = rng.range(0.06, 0.12) + (1.0 - sk) * 0.1;
            // выбор направления по стоимости
            let danger = |q: Vec2| -> f32 {
                let mut c = 0.0;
                for &(t, left) in &seen {
                    let dp = q - t;
                    let r = (dp.x / (SPOT_RX + 1.5)).hypot_x(dp.y / (SPOT_RY + 1.5));
                    if r < 1.0 {
                        c += 3.0 + 2.0 / (left.max(0.0) + 0.2);
                    } else if r < 1.4 {
                        c += 0.6;
                    }
                }
                c
            };
            let mut best = (f32::MAX, Vec2::ZERO);
            for k in 0..17 {
                let dir = if k == 16 { Vec2::ZERO } else { Vec2::from_angle(k as f32 / 16.0 * std::f32::consts::TAU) };
                let q1 = p + dir * SPEED * 0.18;
                let q2 = p + dir * SPEED * 0.38;
                let mut cost = danger(q2) + danger(q1) * 0.5;
                if q2.x < FIELD_MIN.x + 4.0 || q2.x > FIELD_MAX.x - 4.0 || q2.y < FIELD_MIN.y + 4.0 || q2.y > FIELD_MAX.y - 4.0 {
                    cost += 2.0;
                }
                for &(j, pj, _, _, _) in &all {
                    if j != i && pj.distance(q2) < 14.0 {
                        cost += 0.25;
                    }
                }
                cost += q2.distance(b.home) * 0.004;
                if k == 16 {
                    cost -= 0.05;
                }
                cost += rng.range(0.0, 0.3 * (1.0 - sk));
                if cost < best.0 {
                    best = (cost, dir);
                }
            }
            b.mv = best.1;
            // сонные иногда зевают и стоят
            if b.goof > 0.0 || rng.chance((1.0 - sk) * 0.06) {
                if b.goof <= 0.0 {
                    b.goof = rng.range(0.2, 0.5);
                }
                b.mv = Vec2::ZERO;
            }
            // толкнуть соседа под тень
            if cd <= 0.0 && dash <= 0.0 && lock <= 0.0 && danger(p) < 0.5 {
                for &(j, pj, _, _, _) in &all {
                    if j == i {
                        continue;
                    }
                    let d = pj - p;
                    let dist = d.length();
                    if !(5.0..24.0).contains(&dist) {
                        continue;
                    }
                    let dir = d / dist;
                    let land = pj + dir * (KNOCK / FRICTION * 0.8);
                    let good = seen.iter().any(|&(t, left)| {
                        let dp = land - t;
                        left > 0.25 && left < 0.9 && (dp.x / SPOT_RX).hypot_x(dp.y / SPOT_RY) < 1.1
                    });
                    let wanted = if good { 0.3 + 0.6 * sk } else { 0.02 };
                    if rng.chance(wanted) {
                        let err = (1.0 - sk) * 0.4;
                        b.mv = Vec2::from_angle(dir.to_angle() + rng.range(-err, err));
                        action = true;
                        break;
                    }
                }
            }
        }
        if b.goof > 0.0 {
            b.goof -= dt;
        }
        intents.set(i, Intent { mv: b.mv, action, action_held: action, ..default() });
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Pl>();
    r.comp::<DropSpot>();
    r.comp::<Blob>();
    r.comp::<GroundSplat>();
    r.comp::<BodySpot>();
    r.comp::<Pigeon>();
    r.comp::<PigeonBody>();
    r.comp::<IdlePigeon>();
    r.res::<Pochta>();
    r.res::<Brains>();
}
