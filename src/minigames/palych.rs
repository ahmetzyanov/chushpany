//! «Палыч проснулся»: «тише едешь» во дворе. Дворник Палыч метёт у подъезда спиной к двору.
//! Перед разворотом ворчит и дёргается, потом смотрит. Кто двигается, пока он смотрит, —
//! того заметают в совок и отправляют обратно на старт. Цель — добежать до подъезда.
use bevy::prelude::*;

use super::{on_screen, playing, Game};
use crate::art::{rgba_image, Art, Sheet};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;
use crate::scenery;

// ---------------------------------------------------------------- константы

/// Линия старта и финиша (y ног).
const START_Y: f32 = -80.0;
const FINISH_Y: f32 = 29.0;
const XMIN: f32 = -150.0;
const XMAX: f32 = 150.0;
/// Скорость зверька, пикселей в секунду.
const SPEED: f32 = 11.0;
/// Прощение после разворота.
const GRACE: f32 = 0.15;
/// Порог «двигается».
const MOVE_EPS: f32 = 0.12;
/// Где стоит Палыч (ноги).
const PALYCH: Vec2 = Vec2::new(34.0, 38.0);
const R: f32 = 4.5;
const END_PAUSE: f32 = 1.3;
/// Скорость «заметания» обратно.
const SWEEP_BACK: f32 = 150.0;

// ---------------------------------------------------------------- данные

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Phase {
    /// Метёт спиной к двору.
    #[default]
    Sweep,
    /// Ворчит и дёргается (телеграф). `fake` — обманка, не повернётся.
    Grumble { fake: bool },
    /// Смотрит на двор.
    Watch,
    /// Отворачивается обратно.
    TurnBack,
}

#[derive(Resource, Default, Clone)]
struct PState {
    phase: Phase,
    /// Время в фазе и её длительность.
    t: f32,
    dur: f32,
    /// Номер смены фазы (для ботов).
    seq: u32,
    /// Мигание «!» после поимки.
    angry: f32,
    sent: bool,
    end_at: Option<f32>,
    finished: Vec<usize>,
    places: Vec<u32>,
}

impl PState {
    fn watching(&self) -> bool {
        self.phase == Phase::Watch
    }
}

#[derive(Component, Clone)]
struct PPlayer {
    i: usize,
    finished: bool,
    /// Куда идти после финиша (место на крыльце).
    slot: Option<Vec2>,
    /// Заметают: время с поимки.
    swept: Option<f32>,
    /// Своя дорожка по x на старте.
    lane_x: f32,
    times_caught: u32,
}

#[derive(Component, Clone)]
struct PalychBody;
#[derive(Component, Clone)]
struct PalychBroom;
#[derive(Component, Clone)]
struct PalychIcon;
#[derive(Component, Clone)]
struct VisionCone;

/// Метла с совком, которые заметают пойманного.
#[derive(Component, Clone)]
#[require(Rides)]
struct SweepFx {
    player: usize,
    t: f32,
    from: Vec2,
}


#[derive(Clone, Default)]
struct BotMind {
    seq: u32,
    /// Остановиться в этот момент (по телеграфу).
    stop_at: Option<f32>,
    /// Снова идти с этого момента.
    go_at: f32,
    /// Дёрнется во время взгляда в этот момент.
    fidget_at: Option<f32>,
}

#[derive(Resource, Default, Clone)]
struct Bots(Vec<BotMind>);

// ---------------------------------------------------------------- рисунок

/// Размер Палыча (ячейка actors2) и где центр ячейки относительно ног.
const PALYCH_SIZE: f32 = 52.0;
const PALYCH_UP: f32 = 18.0;

/// Конус взгляда от Палыча вниз на весь двор: мягкий золотой клин.
fn cone_image() -> Image {
    let (cw, ch) = (160u32, 64u32);
    let mut d = vec![0u8; (cw * ch * 4) as usize];
    let apex = (PALYCH.x + 160.0) / 2.0;
    for y in 0..ch {
        let half = 3.0 + y as f32;
        for x in 0..cw {
            let dx = (x as f32 + 0.5 - apex).abs();
            let edge = (half - dx).clamp(0.0, 1.5) / 1.5;
            let a = edge * (0.08 + 0.1 * (1.0 - y as f32 / ch as f32));
            let i = ((y * cw + x) * 4) as usize;
            d[i..i + 4].copy_from_slice(&[255, 191, 66, (a * 255.0) as u8]);
        }
    }
    let mut img = rgba_image(cw, ch, d);
    img.sampler = bevy::image::ImageSampler::linear();
    img
}

// ---------------------------------------------------------------- плагин

pub fn plugin(app: &mut App) {
    let g = Game::Palych;
    app.add_systems(OnEnter(g), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(g)))
        .add_systems(Update, (palych_logic, move_players, sweep_fx, end_check).chain().in_set(GameSet::Logic).run_if(playing(g)))
        .add_systems(Update, palych_visual.in_set(GameSet::Visual).run_if(on_screen(g)));
}

fn setup(
    mut commands: Commands,
    art: Res<Art>,
    roster: Res<Roster>,
    mut images: ResMut<Assets<Image>>,
    mut rng: ResMut<GameRng>,
) {
    let g = Game::Palych;
    let scope = DespawnOnExit(g);
    let n = roster.len();
    commands.insert_resource(PState { phase: Phase::Sweep, t: 0.0, dur: rng.range(2.2, 3.4), ..default() });
    commands.insert_resource(Bots(vec![BotMind::default(); n]));
    draw_scene(&mut commands, scope.clone());

    // Палыч
    commands
        .spawn((
            Transform::from_xyz(PALYCH.x, PALYCH.y, 10.0),
            Visibility::default(),
            YSort { base: 10.0 },
            scope.clone(),
        ))
        .with_children(|p| {
            p.spawn((Sprite { image: art.soft_shadow.clone(), color: Color::srgba(0.02, 0.05, 0.06, 0.6), custom_size: Some(Vec2::new(22.0, 6.0)), ..default() }, Transform::from_xyz(0.0, 0.0, -0.2)));
            p.spawn((PalychBody, art.prop(Sheet::Actors2, 0, PALYCH_SIZE), Transform::from_xyz(0.0, PALYCH_UP, 0.0)));
            p.spawn((PalychBroom, Transform::default(), Visibility::Hidden));
            p.spawn((PalychIcon, art.prop(Sheet::Signals, 5, 19.0), Transform::from_xyz(0.0, 44.0, 30.0)));
        });
    commands.spawn((
        VisionCone,
        Sprite { image: images.add(cone_image()), custom_size: Some(Vec2::new(320.0, 128.0)), ..default() },
        Transform::from_xyz(0.0, FINISH_Y + 6.0 - 64.0, 3.0),
        Visibility::Hidden,
        scope.clone(),
    ));

    // зверьки на старте, каждый в своей «дорожке»
    for i in 0..n {
        let x = (-112.0 + 224.0 * (i as f32 + 0.5) / n as f32).round();
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, START_Y));
        commands.entity(e).insert((PPlayer { i, finished: false, slot: None, swept: None, lane_x: x, times_caught: 0 }, scope.clone()));
    }
}

/// Двор у подъезда — карта; поверх меловые линии старта и финиша.
fn draw_scene(commands: &mut Commands, s: DespawnOnExit<Game>) {
    scenery::backdrop(commands, "palych", s.clone());
    for (y, a) in [(FINISH_Y, 0.9), (START_Y - 1.0, 0.6)] {
        let mut x = -158.0;
        while x < 160.0 {
            commands.spawn((Sprite::from_color(Color::srgba(1.0, 0.84, 0.55, a), Vec2::new(5.0, 0.8)), Transform::from_xyz(x + 2.5, y, 0.86), s.clone()));
            x += 8.0;
        }
    }
}

// ---------------------------------------------------------------- Палыч

fn palych_logic(
    time: Res<Time>,
    mut st: ResMut<PState>,
    mut rng: ResMut<GameRng>,
    clock: Res<RoundClock>,
    mut sfx: MessageWriter<Sfx>,
) {
    let dt = time.delta_secs();
    st.angry = (st.angry - dt).max(0.0);
    if st.end_at.is_some() {
        return;
    }
    st.t += dt;
    if st.t < st.dur {
        return;
    }
    let late = (clock.elapsed / clock.limit).clamp(0.0, 1.0);
    let next = match st.phase {
        Phase::Sweep => {
            sfx.write(Sfx::Thud);
            (Phase::Grumble { fake: rng.chance(0.2) }, rng.range(0.35, 0.75))
        }
        Phase::Grumble { fake: true } => (Phase::Sweep, rng.range(0.8, 1.8)),
        Phase::Grumble { fake: false } => {
            sfx.write(Sfx::Whoosh);
            // иногда короткий обманный взгляд
            let d = if rng.chance(0.22) { rng.range(0.6, 0.9) } else { rng.range(1.5, 3.0) };
            (Phase::Watch, d)
        }
        Phase::Watch => (Phase::TurnBack, 0.2),
        Phase::TurnBack => (Phase::Sweep, rng.range(0.9 - 0.2 * late, 2.6 - 0.6 * late)),
    };
    st.phase = next.0;
    st.dur = next.1;
    st.t = 0.0;
    st.seq += 1;
}

fn palych_visual(
    time: Res<Time>,
    st: Option<Res<PState>>,
    art: Res<Art>,
    mut body: Query<(&mut Sprite, &mut Transform), (With<PalychBody>, Without<PalychBroom>, Without<PalychIcon>)>,
    mut broom: Query<(&mut Transform, &mut Visibility), (With<PalychBroom>, Without<PalychBody>, Without<PalychIcon>)>,
    mut icon: Query<(&mut Sprite, &mut Transform, &mut Visibility), (With<PalychIcon>, Without<PalychBody>, Without<PalychBroom>)>,
    mut cone: Query<&mut Visibility, (With<VisionCone>, Without<PalychBroom>, Without<PalychIcon>)>,
) {
    let Some(st) = st else { return };
    let tt = time.elapsed_secs();
    let Ok((mut bs, mut btf)) = body.single_mut() else { return };
    let Ok((_, mut brvis)) = broom.single_mut() else { return };
    let Ok((mut is, mut itf, mut ivis)) = icon.single_mut() else { return };
    btf.translation.x = 0.0;
    btf.rotation = Quat::IDENTITY;
    *brvis = Visibility::Hidden;
    *ivis = Visibility::Inherited;
    itf.translation.y = 44.0;
    let mut cone_on = false;
    match st.phase {
        Phase::Sweep | Phase::TurnBack => {
            art.set_prop(&mut bs, Sheet::Actors2, if st.phase == Phase::TurnBack { 1 } else { 0 });
            // метёт: качается в такт метле
            btf.rotation = Quat::from_rotation_z((tt * 7.0).sin_x() * 0.05);
            art.set_prop(&mut is, Sheet::Signals, 5);
        }
        Phase::Grumble { .. } => {
            art.set_prop(&mut bs, Sheet::Actors2, if st.t > st.dur * 0.6 { 1 } else { 0 });
            // дёргается
            btf.translation.x = if ((st.t * 14.0) as i32) % 2 == 0 { 1.0 } else { -1.0 };
            art.set_prop(&mut is, Sheet::Signals, 6);
            itf.translation.y = 45.0 + if ((st.t * 8.0) as i32) % 2 == 0 { 0.0 } else { 1.0 };
        }
        Phase::Watch => {
            art.set_prop(&mut bs, Sheet::Actors2, 2);
            if st.angry > 0.0 {
                btf.translation.x = if ((st.angry * 20.0) as i32) % 2 == 0 { 1.0 } else { -1.0 };
            }
            art.set_prop(&mut is, Sheet::Signals, if st.angry > 0.0 { 7 } else { 4 });
            cone_on = true;
        }
    }
    if let Ok(mut cv) = cone.single_mut() {
        *cv = if cone_on { Visibility::Inherited } else { Visibility::Hidden };
    }
}

// ---------------------------------------------------------------- игроки

#[allow(clippy::too_many_arguments)]
fn move_players(
    mut commands: Commands,
    time: Res<Time>,
    intents: Res<Intents>,
    art: Res<Art>,
    mut st: ResMut<PState>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut q: Query<(&mut PPlayer, &mut Transform, &mut Critter)>,
) {
    let dt = time.delta_secs().min(0.1);
    let spotting = st.watching() && st.t > GRACE && st.end_at.is_none();
    let mut caught_any = false;
    for (mut pp, mut tf, mut c) in &mut q {
        let mut p = tf.translation.truncate();
        if pp.finished {
            // идём на своё место у подъезда
            if let Some(slot) = pp.slot {
                let d = slot - p;
                if d.length() > 1.0 {
                    p += d.clamp_length_max(40.0 * dt);
                    c.anim = Anim::Run;
                    c.facing_left = d.x < 0.0;
                } else if c.anim == Anim::Run {
                    c.anim = Anim::Idle;
                    c.facing_left = false;
                }
            }
            tf.translation.x = p.x;
            tf.translation.y = p.y;
            continue;
        }
        if let Some(t) = pp.swept {
            let t = t + dt;
            pp.swept = Some(t);
            c.anim = Anim::Fail;
            if t > 0.7 {
                // едет обратно на старт
                p.y = (p.y - SWEEP_BACK * dt).max(START_Y);
                p.x += (pp.lane_x - p.x).clamp(-SWEEP_BACK * dt * 0.5, SWEEP_BACK * dt * 0.5);
                if rng.chance(0.5) {
                    spawn_particle(&mut commands, p + Vec2::new(rng.range(-5.0, 5.0), 2.0), Vec2::new(0.0, 12.0), palette::CURB, 0.4, 0.0, 25.0, 1.0);
                }
                if p.y <= START_Y + 0.01 {
                    pp.swept = None;
                    c.anim = Anim::Idle;
                }
            }
            tf.translation.x = p.x;
            tf.translation.y = p.y;
            continue;
        }
        let it = intents.get(pp.i);
        let mv = it.mv.clamp_length_max(1.3);
        let moving = mv.length() > MOVE_EPS;
        if spotting && moving {
            // заметил!
            pp.swept = Some(0.0);
            pp.times_caught += 1;
            c.anim = Anim::Fail;
            caught_any = true;
            commands.spawn((
                SweepFx { player: pp.i, t: 0.0, from: PALYCH + Vec2::new(10.0, 12.0) },
                art.prop(Sheet::Rigging, 7, 22.0),
                Transform::from_translation((PALYCH + Vec2::new(10.0, 12.0)).extend(28.0)),
                DespawnOnExit(Game::Palych),
            ));
            continue;
        }
        p += mv * SPEED * dt;
        p.x = p.x.clamp(XMIN, XMAX);
        p.y = p.y.clamp(START_Y - 4.0, FINISH_Y + 2.0);
        if moving {
            c.anim = Anim::Run;
            if mv.x.abs() > 0.2 {
                c.facing_left = mv.x < 0.0;
            }
        } else {
            c.anim = Anim::Idle;
        }
        tf.translation.x = p.x;
        tf.translation.y = p.y;
        if p.y >= FINISH_Y {
            pp.finished = true;
            let k = st.finished.len();
            st.finished.push(pp.i);
            // места на крыльце: слева от двери
            pp.slot = Some(Vec2::new(-16.0 - 13.0 * k as f32, FINISH_Y + 8.0));
            sfx.write(Sfx::Coin);
            burst(&mut commands, &mut rng, p + Vec2::new(0.0, 8.0), palette::LAMP, 10, 60.0, 25.0);
        }
    }
    if caught_any {
        st.angry = 0.8;
        sfx.write(Sfx::Fail);
        sfx.write(Sfx::Whoosh);
    }
    // толкотня тех, кто бежит
    let mut pts: Vec<(Vec2, f32)> = Vec::new();
    for (pp, tf, _) in &q {
        if !pp.finished && pp.swept.is_none() {
            pts.push((tf.translation.truncate(), R));
        }
    }
    separate(&mut pts);
    let mut k = 0;
    for (pp, mut tf, _) in &mut q {
        if !pp.finished && pp.swept.is_none() {
            if let Some((p, _)) = pts.get(k) {
                tf.translation.x = p.x.clamp(XMIN, XMAX);
                tf.translation.y = p.y.clamp(START_Y - 4.0, FINISH_Y + 2.0);
            }
            k += 1;
        }
    }
}

/// Метла летит к пойманному, метёт, совок увозит его вниз.
fn sweep_fx(
    mut commands: Commands,
    time: Res<Time>,
    art: Res<Art>,
    mut fx: Query<(Entity, &mut SweepFx, &mut Transform, &mut Sprite, &mut Rides), Without<PPlayer>>,
    players: Query<(&PPlayer, &Transform), Without<SweepFx>>,
) {
    let dt = time.delta_secs();
    for (e, mut f, mut tf, mut sp, mut on) in &mut fx {
        f.t += dt;
        let Some((pp, ptf)) = players.iter().find(|(pp, _)| pp.i == f.player) else {
            commands.entity(e).despawn();
            continue;
        };
        let target = ptf.translation.truncate();
        if pp.swept.is_none() {
            commands.entity(e).despawn();
            continue;
        }
        if f.t < 0.3 {
            // летит, крутясь
            let k = f.t / 0.3;
            let p = f.from.lerp(target + Vec2::new(8.0, 10.0), k);
            tf.translation.x = p.x;
            tf.translation.y = p.y;
            tf.rotation = Quat::from_rotation_z(f.t * 20.0);
        } else {
            // метёт рядом, а потом сверху — совок
            let a = ((f.t - 0.3) * 18.0).sin_x() * 0.6;
            tf.translation.x = target.x + 7.0;
            tf.translation.y = target.y + 10.0;
            tf.rotation = Quat::from_rotation_z(a + 0.3);
            if f.t > 0.7 {
                art.set_prop(&mut sp, Sheet::Actors2, 3);
            }
            if f.t > 0.7 {
                tf.rotation = Quat::IDENTITY;
                tf.translation.x = target.x;
                tf.translation.y = target.y - 3.0;
            }
        }
        on.0 = Some((f.player, tf.translation.truncate() - target));
    }
}

// ---------------------------------------------------------------- конец раунда

fn end_check(
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    mut st: ResMut<PState>,
    mut hud: ResMut<HudLine>,
    mut out: MessageWriter<RoundOver>,
    mut sfx: MessageWriter<Sfx>,
    mut players: Query<(&PPlayer, &Transform, &mut Critter)>,
) {
    let n = roster.len();
    let done = st.finished.len();
    let phase_txt = match st.phase {
        Phase::Sweep | Phase::TurnBack => "Палыч метёт — беги!",
        Phase::Grumble { .. } => "Палыч ворчит…",
        Phase::Watch => "СМОТРИТ! Замри!",
    };
    hud.0 = format!("{phase_txt}  Дошли: {done}/{n}");
    if st.sent {
        return;
    }
    let now = clock.elapsed;
    if st.end_at.is_none() && (done >= n || n.saturating_sub(done) <= 1 || clock.time_up()) {
        st.end_at = Some(now);
        // дошедшие по порядку прихода, остальные по пройденному пути
        let mut scores = vec![0.0f32; n];
        for (pp, tf, _) in &players {
            if pp.i >= n {
                continue;
            }
            scores[pp.i] = if pp.finished {
                let pos = st.finished.iter().position(|&j| j == pp.i).unwrap_or(0);
                1000.0 - pos as f32
            } else if pp.swept.is_some() {
                // заметаемый считается стоящим на старте
                0.0
            } else {
                (tf.translation.y - START_Y).max(0.0).round()
            };
        }
        let r = RoundOver::from_scores(&scores);
        st.places = r.places;
        sfx.write(Sfx::Win);
    }
    if let Some(t0) = st.end_at {
        let maxp = st.places.iter().copied().max().unwrap_or(0);
        for (pp, _, mut c) in &mut players {
            let pl = st.places.get(pp.i).copied().unwrap_or(0);
            if pl == 0 {
                c.anim = Anim::Win;
            } else if pl == maxp && maxp > 0 {
                c.anim = Anim::Fail;
            } else if pp.swept.is_none() && c.anim == Anim::Run && !pp.finished {
                c.anim = Anim::Idle;
            }
        }
        if now - t0 >= clock.pause(END_PAUSE) {
            st.sent = true;
            let note = st.finished.first().and_then(|&w| roster.players.get(w)).map(|p| format!("{} первым юркнул в подъезд", p.name));
            out.write(RoundOver { places: st.places.clone(), note });
        }
    }
}

// ---------------------------------------------------------------- боты

#[allow(clippy::too_many_arguments)]
fn bots(
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    st: Res<PState>,
    mut minds: ResMut<Bots>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
    players: Query<(&PPlayer, &Transform)>,
) {
    let now = clock.elapsed;
    for (pp, tf) in &players {
        let i = pp.i;
        if i >= roster.len() || !roster.players[i].is_bot {
            continue;
        }
        if minds.0.len() <= i {
            minds.0.resize(i + 1, BotMind::default());
        }
        if pp.finished || pp.swept.is_some() || st.end_at.is_some() {
            intents.set(i, Intent::default());
            continue;
        }
        let sk = skill.get(i);
        let m = &mut minds.0[i];
        if m.seq != st.seq {
            m.seq = st.seq;
            match st.phase {
                Phase::Grumble { .. } => {
                    // реакция по умению; жадные тянут ещё чуть-чуть
                    let mut react = (0.58 - 0.4 * sk) + rng.range(0.0, 0.15);
                    if rng.chance(0.1 + (1.0 - sk) * 0.28) {
                        react += rng.range(0.2, 0.5);
                    }
                    m.stop_at = Some(now + react);
                    m.fidget_at = None;
                }
                Phase::Watch => {
                    // сонный может дёрнуться посреди взгляда
                    if rng.chance((1.0 - sk) * 0.12) {
                        m.fidget_at = Some(now + rng.range(0.3, 1.2));
                    }
                }
                Phase::Sweep => {
                    m.stop_at = None;
                    m.fidget_at = None;
                    m.go_at = now + rng.range(0.05, 0.15) + (1.0 - sk) * rng.range(0.0, 0.35);
                }
                Phase::TurnBack => {}
            }
        }
        let go = match st.phase {
            Phase::Sweep => now >= m.go_at,
            Phase::Grumble { .. } | Phase::Watch => m.stop_at.map(|s| now < s).unwrap_or(false),
            Phase::TurnBack => false,
        };
        let fidget = st.phase == Phase::Watch && m.fidget_at.map(|f| now >= f && now < f + 0.25).unwrap_or(false);
        let p = tf.translation.truncate();
        let mv = if go || fidget {
            let target = Vec2::new(pp.lane_x, FINISH_Y + 6.0);
            let d = bot_steer(&mut rng, p, target, sk);
            // в основном вверх, по x — к своей дорожке
            Vec2::new(d.x * 0.6, d.y.max(0.6)).clamp_length_max(1.0)
        } else {
            Vec2::ZERO
        };
        intents.set(i, Intent { mv, ..default() });
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<PPlayer>();
    r.comp::<PalychBody>();
    r.comp::<PalychBroom>();
    r.comp::<PalychIcon>();
    r.comp::<VisionCone>();
    r.comp::<SweepFx>();
    r.res::<PState>();

    r.res::<Bots>();
}
