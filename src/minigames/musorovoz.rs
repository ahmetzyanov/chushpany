//! «Мусоровоз»: вид сверху на двор. Мусоровоз едет по полосам, перед проездом
//! полоса мигает. Кто в полосе и не спрятался в тени укрытия — уезжает в кузове.
//! Укрытия (бачки, лавки, блоки, кусок гаража) трескаются и ломаются от ударов.
use bevy::prelude::*;

use super::kit::{add_stun_stars, pos, pushes, sorted, stun_stars, walk, Body};
use super::{on_screen, playing, Game};
use crate::art::{Art, Sheet};
use bevy::sprite::Anchor;
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;
use crate::scenery;

// ---------------------------------------------------------------- константы

/// Границы двора (ноги зверьков).
const YX0: f32 = -150.0;
const YX1: f32 = 150.0;
const YY0: f32 = -82.0;
const YY1: f32 = 62.0;
/// Полуширина полосы мусоровоза.
const LANE_HALF: f32 = 22.0;
/// Длина и ширина грузовика.
const TRUCK_LEN: f32 = 72.0;
/// Длина тени укрытия (за ним безопасно).
const SHADOW_LEN: f32 = 26.0;
/// Скорость зверька.
const SPEED: f32 = 52.0;
/// Радиус зверька для толкотни.
const R: f32 = 4.5;
/// Сколько секунд пойманный «барахтается» у кузова, прежде чем скрыться.
const CAUGHT_SHOW: f32 = 0.4;
/// Пауза после решающего события.
const END_PAUSE: f32 = 1.3;

// ---------------------------------------------------------------- данные

/// Полоса проезда: горизонтальная (едет по x) или вертикальная (по y).
#[derive(Clone, Copy, Debug)]
struct Lane {
    horiz: bool,
    /// Поперечная координата центра полосы.
    c: f32,
    /// Направление движения вдоль оси: +1 или -1.
    dir: f32,
}

impl Lane {
    fn d(&self) -> Vec2 {
        if self.horiz {
            Vec2::new(self.dir, 0.0)
        } else {
            Vec2::new(0.0, self.dir)
        }
    }
    /// Поворот спрайта машины: на картинке кабина смотрит влево, ставим её по ходу.
    fn face(&self) -> f32 {
        let d = -self.d();
        d.y.atan2_x(d.x)
    }
    /// Координата вдоль движения (растёт по ходу машины).
    fn s(&self, p: Vec2) -> f32 {
        p.dot(self.d())
    }
    /// Поперечная координата.
    fn lat(&self, p: Vec2) -> f32 {
        if self.horiz {
            p.y
        } else {
            p.x
        }
    }
    fn half_along(&self, half: Vec2) -> f32 {
        if self.horiz {
            half.x
        } else {
            half.y
        }
    }
    fn half_lat(&self, half: Vec2) -> f32 {
        if self.horiz {
            half.y
        } else {
            half.x
        }
    }
    /// Точка по (s, lat).
    fn point(&self, s: f32, lat: f32) -> Vec2 {
        if self.horiz {
            Vec2::new(s * self.dir, lat)
        } else {
            Vec2::new(lat, s * self.dir)
        }
    }
    fn contains(&self, p: Vec2, margin: f32) -> bool {
        (self.lat(p) - self.c).abs() < LANE_HALF + margin
    }
    /// Откуда въезжает (s входа) — за краем экрана.
    fn s_start(&self) -> f32 {
        let edge = if self.horiz { HALF_W } else { HALF_H };
        -edge - 6.0
    }
    fn s_end(&self) -> f32 {
        let edge = if self.horiz { HALF_W } else { HALF_H };
        edge + TRUCK_LEN + 10.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CoverKind {
    Bin,
    Bench,
    Block,
    Garage,
}

impl CoverKind {
    fn idx(self) -> usize {
        match self {
            CoverKind::Bin => 0,
            CoverKind::Bench => 1,
            CoverKind::Block => 2,
            CoverKind::Garage => 3,
        }
    }
    fn hp(self) -> i32 {
        match self {
            CoverKind::Bin => 2,
            CoverKind::Bench | CoverKind::Block | CoverKind::Garage => 3,
        }
    }
    /// Половины размеров тела (без контура).
    fn half(self) -> Vec2 {
        match self {
            CoverKind::Bin => Vec2::new(6.0, 6.0),
            CoverKind::Bench => Vec2::new(12.0, 4.0),
            CoverKind::Block => Vec2::new(7.0, 6.0),
            CoverKind::Garage => Vec2::new(14.0, 7.0),
        }
    }
}

#[derive(Component, Clone)]
struct Cover {
    kind: CoverKind,
    pos: Vec2,
    hp: i32,
    /// Номер машины, которая ударила последней (укрытие защищает в этот проезд, даже если сломалось).
    hit_by: u32,
    shake: f32,
}

impl Cover {
    fn half(&self) -> Vec2 {
        self.kind.half()
    }
}

#[derive(Component, Clone)]
struct MPlayer {
    i: usize,
    alive: bool,
    /// Сколько секунд назад поймали (None — свободен).
    caught_t: Option<f32>,
    truck: Option<Entity>,
}

#[derive(Component, Clone)]
struct Truck {
    id: u32,
    lane: Lane,
    /// Положение заднего (ведущего) края вдоль полосы.
    lead: f32,
    speed: f32,
    /// Игроки, которых эта машина уже «проехала».
    passed: Vec<usize>,
    passengers: usize,
    /// Сколько поймано (ещё барахтаются у кузова или уже внутри).
    caught: usize,
    bump: f32,
}

/// Предупреждение о проезде.
#[derive(Component, Clone)]
struct Warn {
    lane: Lane,
    t: f32,
    dur: f32,
    wave: u32,
}

#[derive(Component, Clone)]
struct WarnBand;
#[derive(Component, Clone)]
struct WarnArrow(f32);
#[derive(Component, Clone)]
struct Passenger;
#[derive(Component, Clone)]
struct PawSprite {
    t: f32,
}

#[derive(Resource, Default, Clone)]
struct MState {
    sent: bool,
    end_at: Option<f32>,
    next_wave_at: f32,
    idle: bool,
    wave: u32,
    truck_id: u32,
    beep_t: f32,
    /// Номер волны, в которой игрок выбыл.
    out_wave: Vec<Option<u32>>,
    places: Vec<u32>,
}

#[derive(Clone, Default)]
struct BotMind {
    seen_wave: u32,
    react_at: f32,
    plan: Option<Vec2>,
    replan_t: f32,
    wander: Option<Vec2>,
    wander_t: f32,
    /// Ошибся с выбором в этой волне.
    sloppy: bool,
}

#[derive(Resource, Default, Clone)]
struct Bots(Vec<BotMind>);

impl CoverKind {
    /// Целое, побитое и обломки — ячейки листов реквизита.
    fn looks(self, dmg: usize) -> (Sheet, usize) {
        let k = self.idx();
        if dmg == 0 { (Sheet::Street, [1, 2, 3, 4][k]) } else { (Sheet::Teams, 4 + k) }
    }
    fn rubble(self) -> (Sheet, usize) {
        (Sheet::Signals, self.idx())
    }
    /// Сторона квадрата ячейки в мире: предмет занимает ~80 % ячейки по ширине.
    fn size(self) -> f32 {
        self.half().x * 2.0 / 0.8
    }
}

// ---------------------------------------------------------------- плагин

pub fn plugin(app: &mut App) {
    let g = Game::Musorovoz;
    app.add_systems(OnEnter(g), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(g)))
        .add_systems(
            Update,
            (move_players, waves, trucks, caught_follow, covers_fx, warn_fx, end_check).chain().in_set(GameSet::Logic).run_if(playing(g)),
        )
        .add_systems(Update, stun_stars.in_set(GameSet::Visual).run_if(on_screen(g)));
}

fn setup(
    mut commands: Commands,
    art: Res<Art>,
    roster: Res<Roster>,
    mut rng: ResMut<GameRng>,
) {
    let g = Game::Musorovoz;
    let scope = DespawnOnExit(g);
    let n = roster.len();
    commands.insert_resource(MState { next_wave_at: 1.6, out_wave: vec![None; n], ..default() });
    commands.insert_resource(Bots(vec![BotMind::default(); n]));
    scenery::backdrop(&mut commands, "musorovoz", scope.clone());

    // укрытия: не всем хватит
    let count = 3 + n / 2 + usize::from(n >= 7);
    let mut spots: Vec<Vec2> = Vec::new();
    let mut tries = 0;
    while spots.len() < count && tries < 400 {
        tries += 1;
        let p = Vec2::new(rng.range(YX0 + 22.0, YX1 - 22.0), rng.range(YY0 + 16.0, YY1 - 14.0)).round();
        if spots.iter().all(|s| s.distance(p) > 46.0) && p.length() > 20.0 {
            spots.push(p);
        }
    }
    for (k, p) in spots.iter().enumerate() {
        let kind = match (k + rng.int(0, 4) as usize) % 4 {
            0 => CoverKind::Bin,
            1 => CoverKind::Bench,
            2 => CoverKind::Block,
            _ => CoverKind::Garage,
        };
        // центр спрайта: тело симметрично, контур +1 со всех сторон
        commands.spawn((
            Cover { kind, pos: *p, hp: kind.hp(), hit_by: u32::MAX, shake: 0.0 },
            { let (sh, cell) = kind.looks(0); art.prop(sh, cell, kind.size()) },
            Anchor(Vec2::new(0.0, -0.18)),
            Transform::from_xyz(p.x, p.y, 10.0),
            YSort { base: 10.0 - kind.half().y * 0.01 },
            scope.clone(),
        ));
    }

    // зверьки по кругу в центре
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU + 0.3;
        let mut p = Vec2::new(a.cos_x() * 60.0, a.sin_x() * 34.0 - 8.0);
        // не внутри укрытия
        for s in &spots {
            if (p - *s).abs().cmplt(Vec2::new(18.0, 12.0)).all() {
                p.y += 16.0;
            }
        }
        let e = spawn_critter(&mut commands, &art, &roster, i, p.round());
        commands.entity(e).insert((MPlayer { i, alive: true, caught_t: None, truck: None }, Body::new(i), scope.clone()));
        add_stun_stars(&mut commands, &art, e);
    }
}

// ---------------------------------------------------------------- общая геометрия

/// Укрытия как (позиция, половины, годно ли для защиты).
fn cover_list(covers: &Query<&Cover>, truck_id: Option<u32>) -> Vec<(Vec2, Vec2, bool)> {
    covers.iter().map(|c| (c.pos, c.half(), c.hp > 0 || Some(c.hit_by) == truck_id)).collect()
}

/// Прикрыта ли точка от машины на этой полосе тенью какого-нибудь укрытия.
fn shielded(p: Vec2, lane: &Lane, covers: &[(Vec2, Vec2, bool)]) -> bool {
    let sp = lane.s(p);
    let lp = lane.lat(p);
    covers.iter().any(|(pos, half, ok)| {
        if !*ok {
            return false;
        }
        let lc = lane.lat(*pos);
        let hl = lane.half_lat(*half);
        if lp < lc - hl - 2.0 || lp > lc + hl + 2.0 {
            return false;
        }
        let down = lane.s(*pos) + lane.half_along(*half);
        sp > down - 3.0 && sp < down + SHADOW_LEN
    })
}

/// Выталкивает круг из прямоугольников целых укрытий.
fn push_out(mut p: Vec2, covers: &[(Vec2, Vec2, i32)]) -> Vec2 {
    for (pos, half, hp) in covers {
        if *hp <= 0 {
            continue;
        }
        let d = p - *pos;
        let ext = *half + Vec2::splat(R - 1.0);
        if d.x.abs() < ext.x && d.y.abs() < ext.y {
            let ox = ext.x - d.x.abs();
            let oy = ext.y - d.y.abs();
            if ox < oy {
                p.x += ox * if d.x >= 0.0 { 1.0 } else { -1.0 };
            } else {
                p.y += oy * if d.y >= 0.0 { 1.0 } else { -1.0 };
            }
        }
    }
    p
}

fn clamp_yard(p: Vec2) -> Vec2 {
    Vec2::new(p.x.clamp(YX0, YX1), p.y.clamp(YY0, YY1))
}

// ---------------------------------------------------------------- движение игроков

/// Ходьба, рывок (Shift) и толчок (Пробел) — как в остальных играх; укрытия выталкивают.
#[allow(clippy::too_many_arguments)]
fn move_players(
    mut commands: Commands,
    time: Res<Time>,
    intents: Res<Intents>,
    st: Res<MState>,
    covers: Query<&Cover>,
    players: Query<&MPlayer>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut q: Query<(&mut Body, &mut Transform, &mut Critter)>,
) {
    if st.end_at.is_some() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let cl: Vec<(Vec2, Vec2, i32)> = covers.iter().map(|c| (c.pos, c.half(), c.hp)).collect();
    let caught: Vec<usize> = players.iter().filter(|m| !m.alive).map(|m| m.i).collect();
    let mut list = sorted(&mut q);
    for (b, _, _) in list.iter_mut() {
        b.out = caught.contains(&b.i);
        if b.try_dash_alt(&intents) {
            sfx.write(Sfx::Whoosh);
        }
    }
    for (_, v) in pushes(&mut list, &intents) {
        burst(&mut commands, &mut rng, pos(&list[v].1) + Vec2::new(0.0, 14.0), palette::CREAM, 5, 40.0, 30.0);
        sfx.write(Sfx::Hit);
    }
    walk(&mut list, &intents, dt, SPEED, Vec2::new(YX0, YY0), Vec2::new(YX1, YY1), |_, _| 1.0);
    for (b, tf, _) in list.iter_mut() {
        if !b.out {
            let p = clamp_yard(push_out(pos(tf), &cl));
            tf.translation.x = p.x;
            tf.translation.y = p.y;
        }
    }
}

// ---------------------------------------------------------------- волны

fn waves(
    mut commands: Commands,
    clock: Res<RoundClock>,
    time: Res<Time>,
    art: Res<Art>,
    mut st: ResMut<MState>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    covers: Query<&Cover>,
    players: Query<(&MPlayer, &Transform)>,
    mut warns: Query<(Entity, &mut Warn)>,
    trucks: Query<&Truck>,
) {
    let now = clock.elapsed;
    let dt = time.delta_secs();
    let k = (now / 60.0).clamp(0.0, 1.0);

    // предупреждения тикают, по окончании выезжает машина
    let mut any_warn = false;
    for (e, mut w) in &mut warns {
        any_warn = true;
        w.t += dt;
        if w.t >= w.dur {
            commands.entity(e).despawn();
            if w.wave == u32::MAX {
                continue;
            }
            st.truck_id += 1;
            let lane = w.lane;
            let lead = lane.s_start();
            let center = lane.point(lead - TRUCK_LEN / 2.0, lane.c);
            let ang = lane.face();
            commands.spawn((
                Truck { id: st.truck_id, lane, lead, speed: 215.0 + 50.0 * k, passed: Vec::new(), passengers: 0, caught: 0, bump: 0.0 },
                // кабиной по ходу, колёсами вниз на любой полосе
                Sprite { flip_y: lane.horiz && lane.dir > 0.0, ..art.prop(Sheet::Street, 0, 86.0) },
                Transform::from_xyz(center.x, center.y, 30.0).with_rotation(Quat::from_rotation_z(ang)),
                DespawnOnExit(Game::Musorovoz),
            ));
            sfx.write(Sfx::Honk);
        }
    }
    // «пип-пип»
    if any_warn {
        st.beep_t -= dt;
        if st.beep_t <= 0.0 {
            st.beep_t = 0.32;
            sfx.write(Sfx::Beep);
        }
    }
    if st.end_at.is_some() {
        return;
    }
    let idle = !any_warn && trucks.is_empty();
    if idle && !st.idle {
        st.idle = true;
        st.next_wave_at = st.next_wave_at.max(now + 1.2 - 0.8 * k);
    }
    if !idle || now < st.next_wave_at {
        return;
    }
    st.idle = false;
    st.wave += 1;
    let wave = st.wave;
    st.beep_t = 0.0;

    let alive: Vec<Vec2> = players.iter().filter(|(m, _)| m.alive).map(|(_, t)| t.translation.truncate()).collect();
    let intact: Vec<Vec2> = covers.iter().filter(|c| c.hp > 0).map(|c| c.pos).collect();
    let lanes_n = match wave {
        1 => 1,
        2 => 2,
        _ => 3,
    };
    // вдвоём-втроём одна ошибка решает раунд — даём чуть больше времени
    let few = players.iter().count() <= 3;
    let dur = 1.5 - 0.7 * k + if few { 0.2 } else { 0.0 };
    // первые секунды машина не целится в зверьков
    let aim = if now < 8.0 { 0.0 } else if few { 0.45 } else { 0.65 };
    let mut lanes: Vec<Lane> = Vec::new();
    while lanes.len() < lanes_n {
        let horiz = match lanes.as_slice() {
            [a, b] if a.horiz == b.horiz => !a.horiz,
            _ => rng.chance(0.55),
        };
        let dir = if rng.chance(0.5) { 1.0 } else { -1.0 };
        let roll = rng.f();
        let target = if roll < 0.15 && !intact.is_empty() {
            rng.pick(&intact).unwrap_or_default() + Vec2::splat(rng.range(-7.0, 7.0))
        } else if roll < 0.15 + aim && !alive.is_empty() {
            rng.pick(&alive).unwrap_or_default() + Vec2::splat(rng.range(-9.0, 9.0))
        } else {
            Vec2::new(rng.range(YX0, YX1), rng.range(YY0, YY1))
        };
        let (lo, hi) = if horiz { (YY0 + LANE_HALF - 8.0, YY1 - LANE_HALF + 8.0) } else { (YX0 + LANE_HALF - 8.0, YX1 - LANE_HALF + 8.0) };
        let mut c = (if horiz { target.y } else { target.x }).clamp(lo, hi).round();
        // Пара едет параллельно, третья машина пересекает обе полосы.
        let mut lane = Lane { horiz, c, dir };
        if let Some(first) = lanes.iter().find(|l| l.horiz == horiz) {
            lane.dir = first.dir;
            let gap = LANE_HALF * 2.0;
            if (first.c - c).abs() < gap || rng.chance(0.25) {
                c = if first.c < (lo + hi) * 0.5 { first.c + gap } else { first.c - gap };
                lane.c = c;
            }
        }
        lanes.push(lane);
    }
    let cl = cover_list(&covers, None);
    for lane in lanes {
        spawn_warn(&mut commands, &art, lane, dur, wave, &cl);
    }
}

/// Предупреждающая полоса: мигающая заливка, пунктир по краям, стрелки, тени укрытий, «!» у въезда.
fn spawn_warn(commands: &mut Commands, art: &Art, lane: Lane, dur: f32, wave: u32, covers: &[(Vec2, Vec2, bool)]) {
    let len = if lane.horiz { W } else { H };
    let center = lane.point(0.0, lane.c);
    let size = if lane.horiz { Vec2::new(len, LANE_HALF * 2.0) } else { Vec2::new(LANE_HALF * 2.0, len) };
    let ang = lane.d().y.atan2_x(lane.d().x);
    commands
        .spawn((
            Warn { lane, t: 0.0, dur, wave },
            Transform::from_xyz(center.x, center.y, 4.0),
            Visibility::default(),
            DespawnOnExit(Game::Musorovoz),
        ))
        .with_children(|p| {
            p.spawn((WarnBand, Sprite::from_color(palette::RED.with_alpha(0.22), size), Transform::from_xyz(0.0, 0.0, 0.0)));
            // пунктир по краям
            let mut s = -len / 2.0;
            while s < len / 2.0 {
                for side in [-1.0, 1.0] {
                    let pos = lane.point(s * lane.dir, side * LANE_HALF) - lane.point(0.0, 0.0);
                    let sz = if lane.horiz { Vec2::new(5.0, 1.0) } else { Vec2::new(1.0, 5.0) };
                    p.spawn((Sprite::from_color(palette::LAMP, sz), Transform::from_xyz(pos.x.round(), pos.y.round(), 0.2)));
                }
                s += 9.0;
            }
            // стрелки по ходу машины
            let mut s = -len / 2.0;
            while s < len / 2.0 {
                p.spawn((
                    WarnArrow(s),
                    art.prop(Sheet::Signals, 8, 10.0),
                    Transform::from_xyz(0.0, 0.0, 0.3).with_rotation(Quat::from_rotation_z(ang)),
                ));
                s += 30.0;
            }
            // «!» у въезда
            let entry = lane.point(lane.s_start() + 14.0, 0.0);
            let entry = if lane.horiz { Vec2::new(entry.x, 0.0) } else { Vec2::new(0.0, entry.y) };
            p.spawn((art.prop(Sheet::Signals, 11, 14.0), Transform::from_xyz(entry.x.round(), entry.y.round(), 0.5)));
        });
    // тени укрытий в этой полосе — где можно спрятаться
    for (pos, half, ok) in covers {
        if !*ok {
            continue;
        }
        let lc = lane.lat(*pos);
        let hl = lane.half_lat(*half);
        let lo = (lc - hl).max(lane.c - LANE_HALF);
        let hi = (lc + hl).min(lane.c + LANE_HALF);
        if hi - lo < 2.0 {
            continue;
        }
        let down = lane.s(*pos) + lane.half_along(*half);
        let mid = lane.point(down + SHADOW_LEN / 2.0, (lo + hi) / 2.0);
        let sz = if lane.horiz { Vec2::new(SHADOW_LEN, hi - lo) } else { Vec2::new(hi - lo, SHADOW_LEN) };
        commands.spawn((
            Warn { lane, t: 0.0, dur, wave: u32::MAX },
            Sprite::from_color(palette::INK.with_alpha(0.45), sz),
            Transform::from_xyz(mid.x.round(), mid.y.round(), 4.1),
            DespawnOnExit(Game::Musorovoz),
        ));
    }
}

fn warn_fx(
    clock: Res<RoundClock>,
    warns: Query<(&Warn, &Children)>,
    mut bands: Query<&mut Sprite, With<WarnBand>>,
    mut arrows: Query<(&WarnArrow, &mut Transform)>,
) {
    for (w, children) in &warns {
        let blink = ((w.t * 6.0) as i32) % 2 == 0;
        let len = if w.lane.horiz { W } else { H };
        for ch in children.iter() {
            if let Ok(mut s) = bands.get_mut(ch) {
                s.color = palette::RED.with_alpha(if blink { 0.32 } else { 0.16 });
            }
            if let Ok((a, mut tf)) = arrows.get_mut(ch) {
                let s = (a.0 + len / 2.0 + clock.elapsed * 40.0).rem_euclid(len) - len / 2.0;
                let p = w.lane.point(s, 0.0);
                let p = if w.lane.horiz { Vec2::new(p.x, 0.0) } else { Vec2::new(0.0, p.y) };
                tf.translation.x = p.x;
                tf.translation.y = p.y;
            }
        }
    }
}

// ---------------------------------------------------------------- машины

#[allow(clippy::too_many_arguments)]
fn trucks(
    mut commands: Commands,
    time: Res<Time>,
    art: Res<Art>,
    mut st: ResMut<MState>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut tq: Query<(Entity, &mut Truck, &mut Transform), Without<MPlayer>>,
    mut covers: Query<(&mut Cover, &mut Sprite)>,
    mut players: Query<(&mut MPlayer, &Transform, &mut Critter), Without<Truck>>,
) {
    let dt = time.delta_secs().min(0.1);
    for (e, mut t, mut tf) in &mut tq {
        // с добычей в кузове машина сбавляет ход: видно, кто уезжает и машет лапкой
        let slow = if t.passengers > 0 || t.caught > 0 { 0.55 } else { 1.0 };
        t.lead += t.speed * slow * dt;
        t.bump = (t.bump - dt).max(0.0);
        let lane = t.lane;
        let truck_lo = lane.c - LANE_HALF + 3.0;
        let truck_hi = lane.c + LANE_HALF - 3.0;
        // удары по укрытиям
        for (mut c, mut sprite) in &mut covers {
            if c.hp <= 0 {
                continue;
            }
            let lc = lane.lat(c.pos);
            // задело краем — не считается, бьёт только когда укрытие прямо на пути
            if lc < truck_lo || lc > truck_hi {
                continue;
            }
            let up = lane.s(c.pos) - lane.half_along(c.half());
            if t.lead >= up && c.hit_by != t.id {
                c.hit_by = t.id;
                c.hp -= 1;
                c.shake = 0.35;
                t.bump = 0.15;
                let kind = c.kind;
                if c.hp <= 0 {
                    let (sh, cell) = kind.rubble();
                    *sprite = art.prop(sh, cell, kind.size());
                    sfx.write(Sfx::Hit);
                    burst(&mut commands, &mut rng, c.pos, palette::CURB, 14, 70.0, 25.0);
                    let col = match kind {
                        CoverKind::Bin => palette::BIN_GREEN,
                        CoverKind::Bench => palette::AMBER,
                        CoverKind::Block => palette::PANEL,
                        CoverKind::Garage => palette::RUST,
                    };
                    burst(&mut commands, &mut rng, c.pos, col, 12, 80.0, 25.0);
                } else {
                    let dmg = (kind.hp() - c.hp) as usize;
                    let (sh, cell) = kind.looks(dmg);
                    *sprite = art.prop(sh, cell, kind.size());
                    sfx.write(Sfx::Thud);
                    burst(&mut commands, &mut rng, c.pos, palette::CURB, 6, 50.0, 25.0);
                }
            }
        }
        // кого проехали
        let cl: Vec<(Vec2, Vec2, bool)> = covers.iter().map(|(c, _)| (c.pos, c.half(), c.hp > 0 || c.hit_by == t.id)).collect();
        for (mut mp, ptf, mut crit) in &mut players {
            if !mp.alive || t.passed.contains(&mp.i) {
                continue;
            }
            let p = ptf.translation.truncate();
            if !lane.contains(p, 1.0) {
                continue;
            }
            // ещё не доехал или хвост уже проехал — за машиной полоса безопасна
            if t.lead < lane.s(p) - R || t.lead - TRUCK_LEN > lane.s(p) + R {
                continue;
            }
            t.passed.push(mp.i);
            if st.end_at.is_some() || shielded(p, &lane, &cl) {
                continue;
            }
            // в кузов!
            mp.alive = false;
            mp.caught_t = Some(0.0);
            mp.truck = Some(e);
            t.caught += 1;
            crit.anim = Anim::Fail;
            if mp.i < st.out_wave.len() {
                st.out_wave[mp.i] = Some(st.wave);
            }
            sfx.write(Sfx::Fail);
            burst(&mut commands, &mut rng, p, palette::CREAM, 8, 60.0, 25.0);
        }
        let shake = if t.bump > 0.0 { if ((t.bump * 40.0) as i32) % 2 == 0 { 1.0 } else { -1.0 } } else { 0.0 };
        let center = lane.point(t.lead - TRUCK_LEN / 2.0, lane.c + shake);
        tf.translation.x = center.x;
        tf.translation.y = center.y;
        if t.lead > lane.s_end() {
            commands.entity(e).despawn();
        }
    }
}

/// Пойманные тащатся за машиной, потом скрываются, а в кузове появляется зверёк, машущий лапкой.
fn caught_follow(
    mut commands: Commands,
    time: Res<Time>,
    art: Res<Art>,
    mut tq: Query<(&mut Truck, &Transform), Without<MPlayer>>,
    mut players: Query<(&mut MPlayer, &mut Transform, &mut Critter), Without<Truck>>,
    mut paws: Query<(&mut PawSprite, &mut Transform), (Without<MPlayer>, Without<Truck>)>,
) {
    let dt = time.delta_secs();
    for (mut mp, mut tf, mut crit) in &mut players {
        let Some(ct) = mp.caught_t else { continue };
        let ct = ct + dt;
        mp.caught_t = Some(ct);
        let truck = mp.truck.and_then(|e| tq.get_mut(e).ok().map(|(t, _)| (e, t)));
        match truck {
            Some((e, mut t)) => {
                if ct < CAUGHT_SHOW {
                    let lane = t.lane;
                    let p = lane.point(t.lead + 2.0, lane.lat(tf.translation.truncate()));
                    tf.translation.x = p.x;
                    tf.translation.y = p.y;
                    crit.anim = Anim::Fail;
                } else {
                    crit.anim = Anim::Hidden;
                    mp.caught_t = None;
                    // пассажир в бункере
                    let k = t.passengers as f32;
                    t.passengers += 1;
                    let inv = Quat::from_rotation_z(-t.lane.face());
                    // локальный +x теперь к кузову (назад по ходу)
                    let local = Vec3::new(TRUCK_LEN / 2.0 - 8.0, -6.0 + (k * 6.0) % 14.0, 0.5 + k * 0.01);
                    let info = crit.character;
                    commands.entity(e).with_children(|p| {
                        p.spawn((
                            Passenger,
                            art.chushpan(info, crate::art::frame::WIN),
                            Transform::from_translation(local).with_rotation(inv),
                        ));
                        p.spawn((
                            PawSprite { t: k * 0.07 },
                            art.prop(Sheet::Rigging, 10, 9.0),
                            Transform::from_translation(local + inv * Vec3::new(6.0, 8.0, 0.1)).with_rotation(inv),
                        ));
                    });
                }
            }
            None => {
                crit.anim = Anim::Hidden;
                mp.caught_t = None;
            }
        }
    }
    // лапки машут
    for (mut pw, mut tf) in &mut paws {
        pw.t += dt;
        let up = ((pw.t / 0.15) as i32) % 2 == 0;
        tf.scale = Vec3::new(if up { 1.0 } else { -1.0 }, 1.0, 1.0);
    }
}

fn covers_fx(time: Res<Time>, mut q: Query<(&mut Cover, &mut Transform)>) {
    let dt = time.delta_secs();
    for (mut c, mut tf) in &mut q {
        c.shake = (c.shake - dt).max(0.0);
        let off = if c.shake > 0.0 && c.hp > 0 { if ((c.shake * 30.0) as i32) % 2 == 0 { 1.0 } else { -1.0 } } else { 0.0 };
        tf.translation.x = c.pos.x + off;
        tf.translation.y = c.pos.y;
    }
}

// ---------------------------------------------------------------- конец раунда

fn end_check(
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    mut st: ResMut<MState>,
    mut hud: ResMut<HudLine>,
    mut out: MessageWriter<RoundOver>,
    mut sfx: MessageWriter<Sfx>,
    mut players: Query<(&MPlayer, &mut Critter)>,
) {
    let n = roster.len();
    let alive = players.iter().filter(|(m, _)| m.alive).count();
    let human = roster.me();
    let human_out = human.map(|h| players.iter().any(|(m, _)| m.i == h && !m.alive)).unwrap_or(false);
    hud.0 = if human_out { format!("Ты в кузове. Во дворе: {alive}/{n}") } else { format!("Во дворе: {alive}/{n}") };
    if st.sent {
        return;
    }
    let now = clock.elapsed;
    if st.end_at.is_none() && (alive <= 1 || clock.time_up()) {
        st.end_at = Some(now);
        // места: выжившие делят первое, остальные по порядку выбывания (одна волна — одно место)
        let mut places = vec![0u32; n];
        for i in 0..n {
            let wi = st.out_wave.get(i).copied().flatten();
            places[i] = match wi {
                None => 0,
                Some(w) => (0..n)
                    .filter(|&j| match st.out_wave.get(j).copied().flatten() {
                        None => true,
                        Some(wj) => wj > w,
                    })
                    .count() as u32,
            };
        }
        st.places = places;
        sfx.write(Sfx::Win);
        for (m, mut c) in &mut players {
            if m.alive {
                c.anim = Anim::Win;
            }
        }
    }
    if let Some(t0) = st.end_at {
        for (m, mut c) in &mut players {
            if m.alive {
                c.anim = Anim::Win;
            }
        }
        if now - t0 >= clock.pause(END_PAUSE) {
            st.sent = true;
            let survivors = players.iter().filter(|(m, _)| m.alive).count();
            let note = if survivors == 0 {
                Some("Мусоровоз забрал всех!".to_string())
            } else if survivors == 1 {
                players.iter().find(|(m, _)| m.alive).and_then(|(m, _)| roster.players.get(m.i)).map(|p| format!("{} остался во дворе один", p.name))
            } else {
                Some(format!("Уцелели: {survivors}"))
            };
            out.write(RoundOver { places: st.places.clone(), note });
        }
    }
}

// ---------------------------------------------------------------- боты

/// Опасные полосы: предупреждения и машины, ещё не доехавшие до конца.
fn danger(warns: &Query<&Warn>, trucks: &Query<&Truck>) -> Vec<(Lane, f32)> {
    let mut v: Vec<(Lane, f32)> = Vec::new();
    for w in warns.iter() {
        if w.wave == u32::MAX {
            continue;
        }
        v.push((w.lane, w.lead_time()));
    }
    for t in trucks.iter() {
        v.push((t.lane, t.lead));
    }
    v
}

impl Warn {
    /// Условная «позиция» машины, ещё стоящей за экраном (для оценки, сколько времени осталось).
    fn lead_time(&self) -> f32 {
        self.lane.s_start() - (self.dur - self.t).max(0.0) * 230.0
    }
}

#[allow(clippy::too_many_arguments)]
fn bots(
    clock: Res<RoundClock>,
    time: Res<Time>,
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    st: Res<MState>,
    mut minds: ResMut<Bots>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
    covers: Query<&Cover>,
    warns: Query<&Warn>,
    trucks: Query<&Truck>,
    players: Query<(&MPlayer, &Transform, &Body)>,
) {
    let now = clock.elapsed;
    let dt = time.delta_secs();
    let dl = danger(&warns, &trucks);
    let cl = cover_list(&covers, None);
    let solid: Vec<(Vec2, Vec2, i32)> = covers.iter().map(|c| (c.pos, c.half(), c.hp)).collect();
    let others: Vec<Vec2> = players.iter().filter(|(m, _, _)| m.alive).map(|(_, t, _)| t.translation.truncate()).collect();
    for (mp, tf, body) in &players {
        let i = mp.i;
        if i >= roster.len() || !roster.players[i].is_bot {
            continue;
        }
        if minds.0.len() <= i {
            minds.0.resize(i + 1, BotMind::default());
        }
        if !mp.alive || st.end_at.is_some() {
            intents.set(i, Intent::default());
            continue;
        }
        let sk = skill.get(i);
        let p = tf.translation.truncate();
        let m = &mut minds.0[i];
        if m.seen_wave != st.wave {
            m.seen_wave = st.wave;
            m.react_at = now + (0.85 - 0.65 * sk) + rng.range(0.0, 0.3);
            // сонный иногда «залипает»
            if now > 10.0 && rng.chance((1.0 - sk) * 0.25) {
                m.react_at += 0.5;
            }
            m.plan = None;
            m.replan_t = 0.0;
            m.sloppy = rng.chance((1.0 - sk) * 0.35);
        }
        let aware = now >= m.react_at && !dl.is_empty();
        let in_danger: Vec<&(Lane, f32)> = dl.iter().filter(|(l, lead)| l.contains(p, R + 2.0) && *lead < l.s(p) + R).collect();
        let mut target: Option<Vec2> = None;
        let mut speed = 1.0;
        if aware && !in_danger.is_empty() {
            m.replan_t -= dt;
            if m.plan.is_none() || m.replan_t <= 0.0 {
                m.replan_t = 0.3;
                m.plan = plan_spot(p, &dl, &cl, &others, sk, m.sloppy, &mut rng);
            }
            target = m.plan;
        } else if aware && !dl.is_empty() {
            // вне опасной полосы — стоим и не лезем в неё
            m.plan = None;
            if dl.iter().any(|(l, _)| l.contains(p, R + 6.0)) {
                // у самого края — отойти на шаг
                if let Some((l, _)) = dl.iter().find(|(l, _)| l.contains(p, R + 6.0)) {
                    let side = if l.lat(p) >= l.c { 1.0 } else { -1.0 };
                    target = Some(l.point(l.s(p), l.c + side * (LANE_HALF + R + 9.0)));
                }
            }
        } else {
            // спокойное время: бродим у укрытий
            m.wander_t -= dt;
            if m.wander.is_none() || m.wander_t <= 0.0 {
                m.wander_t = rng.range(2.0, 4.5);
                let intact: Vec<(Vec2, Vec2)> = covers.iter().filter(|c| c.hp > 0).map(|c| (c.pos, c.half())).collect();
                m.wander = if !intact.is_empty() && rng.chance(0.4 + 0.5 * sk) {
                    let (cp, h) = rng.pick(&intact).unwrap_or_default();
                    let side = rng.int(0, 4);
                    let off = match side {
                        0 => Vec2::new(h.x + 7.0, rng.range(-h.y, h.y)),
                        1 => Vec2::new(-h.x - 7.0, rng.range(-h.y, h.y)),
                        2 => Vec2::new(rng.range(-h.x, h.x), h.y + 7.0),
                        _ => Vec2::new(rng.range(-h.x, h.x), -h.y - 7.0),
                    };
                    Some(clamp_yard(cp + off))
                } else {
                    Some(Vec2::new(rng.range(YX0 + 10.0, YX1 - 10.0), rng.range(YY0 + 8.0, YY1 - 8.0)))
                };
            }
            target = m.wander;
            speed = 0.6;
        }
        let mv = match target {
            Some(t) if t.distance(p) > 2.0 => avoid(p, bot_steer(&mut rng, p, t, sk), t, &solid) * speed,
            _ => Vec2::ZERO,
        };
        // спасаясь: далеко до места — рывок; место занято — столкнуть того, кто там
        let rush = aware && !in_danger.is_empty();
        let alt = rush && body.cd <= 0.0 && target.is_some_and(|t| t.distance(p) > 40.0) && rng.chance(0.05 + 0.15 * sk);
        let blocker = target.is_some_and(|t| others.iter().any(|o| o.distance(t) < 8.0 && o.distance(p) < 13.0 && o.distance(p) > 0.5));
        let action = rush && body.push_cd <= 0.0 && blocker && rng.chance(0.05 + 0.2 * sk);
        intents.set(i, Intent { mv, action, alt, ..default() });
    }
}

/// Куда бежать: выйти из полосы вбок или встать в тень укрытия. Выбираем ближайшее, учитывая толкотню.
fn plan_spot(p: Vec2, dl: &[(Lane, f32)], cl: &[(Vec2, Vec2, bool)], others: &[Vec2], sk: f32, sloppy: bool, rng: &mut GameRng) -> Option<Vec2> {
    let safe = |q: Vec2| -> bool {
        dl.iter().all(|(l, lead)| !l.contains(q, R + 1.0) || *lead > l.s(q) + R || shielded(q, l, cl))
    };
    let inside_cover = |q: Vec2| cl.iter().any(|(c, h, ok)| *ok && (q - *c).abs().cmplt(*h + Vec2::splat(R)).all());
    let mut cands: Vec<(Vec2, f32)> = Vec::new();
    for (l, lead) in dl {
        if !l.contains(p, R + 2.0) {
            continue;
        }
        // сколько осталось до машины, примерно
        let t_left = ((l.s(p) - *lead) / 230.0).max(0.05);
        // вбок
        for side in [-1.0, 1.0] {
            for k in 0..3 {
                let q = clamp_yard(l.point(l.s(p), l.c + side * (LANE_HALF + R + 4.0 + k as f32 * LANE_HALF * 2.0)));
                if safe(q) && !inside_cover(q) {
                    cands.push((q, q.distance(p) / SPEED - t_left));
                    break;
                }
            }
        }
        // в тень укрытия
        for (c, h, ok) in cl {
            if !*ok {
                continue;
            }
            let lc = l.lat(*c);
            let hl = l.half_lat(*h);
            if (lc - l.c).abs() > LANE_HALF + hl {
                continue;
            }
            let down = l.s(*c) + l.half_along(*h);
            for k in 0..2 {
                let lat = (l.lat(p)).clamp(lc - hl + 1.0, lc + hl - 1.0);
                let q = clamp_yard(l.point(down + R + 2.0 + k as f32 * 9.0, lat));
                if safe(q) {
                    cands.push((q, q.distance(p) / SPEED - t_left));
                }
            }
        }
    }
    if cands.is_empty() {
        return None;
    }
    if sloppy {
        return rng.pick(&cands).map(|c| c.0);
    }
    // толкотня: чем больше соседей у точки, тем хуже
    let best = cands
        .iter()
        .map(|(q, cost)| {
            let crowd = others.iter().filter(|o| o.distance(*q) < 8.0 && o.distance(p) > 1.0).count() as f32;
            let late = if *cost > 0.0 { 3.0 + *cost * 4.0 } else { 0.0 };
            (*q, *cost + crowd * 0.15 * sk + late)
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    Some(best.0)
}

/// Обход укрытий: если впереди препятствие, скользим вдоль него.
fn avoid(p: Vec2, dir: Vec2, target: Vec2, solid: &[(Vec2, Vec2, i32)]) -> Vec2 {
    if dir.length() < 0.01 {
        return dir;
    }
    let ahead = p + dir.normalize() * 7.0;
    for (c, h, hp) in solid {
        if *hp <= 0 {
            continue;
        }
        let ext = *h + Vec2::splat(R + 1.0);
        let d = ahead - *c;
        if d.x.abs() < ext.x && d.y.abs() < ext.y {
            // цель за препятствием — идём по касательной в сторону цели
            let n = p - *c;
            let tang = if (n.x / ext.x).abs() > (n.y / ext.y).abs() { Vec2::new(0.0, 1.0) } else { Vec2::new(1.0, 0.0) };
            let s = if tang.dot(target - p) >= 0.0 { 1.0 } else { -1.0 };
            return (tang * s + dir * 0.2).clamp_length_max(1.0);
        }
    }
    dir
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Cover>();
    r.comp_mapped::<MPlayer>(|m, map| m.truck = m.truck.and_then(|e| map.get(&e).copied()));
    r.comp::<Truck>();
    r.comp::<Warn>();
    r.comp::<WarnBand>();
    r.comp::<WarnArrow>();
    r.comp::<Passenger>();
    r.comp::<PawSprite>();
    r.res::<MState>();
    r.res::<Bots>();
}
