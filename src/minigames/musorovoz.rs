//! «Мусоровоз»: по двору полосами носятся мусоровозы, перед проездом полоса горит. Кто в полосе и не спрятался
//! за укрытием — уезжает в кузове. Укрытия разваливаются от ударов. Картинка — `view`.
use bevy::prelude::*;

use super::kit::{pos, pushes, sorted, walk, Body, End};
use super::moves::SPEED;
use super::yard::Bits;
use super::{on_screen, playing, Game};
use crate::audio::Sfx;
use crate::common::*;

#[path = "musorovoz_view.rs"]
mod view;

const G: Game = Game::Musorovoz;

// ---------------------------------------------------------------- константы

/// Границы двора (лапы чушпанов).
const YX0: f32 = -150.0;
const YX1: f32 = 150.0;
const YY0: f32 = -82.0;
const YY1: f32 = 62.0;
/// Полуширина полосы мусоровоза.
const LANE_HALF: f32 = 22.0;
/// Длина машины.
const TRUCK_LEN: f32 = 72.0;
/// Длина тени укрытия (за ним безопасно).
const SHADOW_LEN: f32 = 26.0;
/// Скорость чушпана.
/// Радиус чушпана для толкотни.
const R: f32 = 4.5;
/// Сколько пойманный летит в кузов.
const FLY: f32 = 0.55;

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CoverKind {
    Bin,
    Sofa,
    Block,
    Shed,
}

impl CoverKind {
    fn hp(self) -> i32 {
        if self == CoverKind::Bin { 2 } else { 3 }
    }
    /// Половины размеров.
    fn half(self) -> Vec2 {
        match self {
            CoverKind::Bin => Vec2::new(6.0, 6.0),
            CoverKind::Sofa => Vec2::new(12.0, 4.0),
            CoverKind::Block => Vec2::new(7.0, 6.0),
            CoverKind::Shed => Vec2::new(14.0, 7.0),
        }
    }
}

#[derive(Clone)]
struct Cover {
    kind: CoverKind,
    pos: Vec2,
    hp: i32,
    /// Номер машины, которая ударила последней (укрытие защищает в этот проезд, даже если сломалось), и когда.
    hit_by: u32,
    hit_at: f32,
}

impl Cover {
    fn half(&self) -> Vec2 {
        self.kind.half()
    }
    /// Защищает от машины `truck`.
    fn holds(&self, truck: Option<u32>) -> bool {
        self.hp > 0 || Some(self.hit_by) == truck
    }
}

#[derive(Clone)]
struct Truck {
    id: u32,
    lane: Lane,
    /// Где вдоль полосы её морда.
    lead: f32,
    speed: f32,
    /// Кого эта машина уже проехала.
    passed: Vec<usize>,
    /// Сколько поймала.
    caught: usize,
}

impl Truck {
    /// Место на земле: насколько позади морды и насколько вбок от середины полосы.
    fn at(&self, back: f32, side: f32) -> Vec2 {
        self.lane.point(self.lead - back, self.lane.c + side)
    }
}

/// Предупреждение о проезде.
#[derive(Clone)]
struct Warn {
    lane: Lane,
    t: f32,
    dur: f32,
}

/// Едет в кузове: чья машина, каким по счёту попался, сколько прошло и где стоял: позади морды и вбок.
#[derive(Clone)]
struct Ride {
    truck: u32,
    seat: usize,
    t: f32,
    from: Vec2,
}

impl Ride {
    /// Сколько пролетел до кузова, 0..1.
    fn flown(&self) -> f32 {
        (self.t / FLY).min(1.0)
    }
    /// Где сейчас: позади морды и вбок. Сидят в кузове парами.
    fn spot(&self) -> Vec2 {
        let seat = Vec2::new(32.0 + (self.seat / 2) as f32 * 7.5, if self.seat % 2 == 0 { -6.5 } else { 6.5 });
        self.from.lerp(seat, self.flown())
    }
}

#[derive(Clone, Default)]
struct Runner {
    at: Vec2,
    /// Куда смотрит: туда повёрнута фигура.
    face: Vec2,
    /// Номер волны, в которой забрали.
    out: Option<u32>,
    ride: Option<Ride>,
}

#[derive(Resource, Default, Clone)]
struct St {
    covers: Vec<Cover>,
    warns: Vec<Warn>,
    trucks: Vec<Truck>,
    players: Vec<Runner>,
    end: End,
    next_wave_at: f32,
    idle: bool,
    wave: u32,
    truck_id: u32,
    beep_t: f32,
}

impl St {
    fn alive(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.players.len()).filter(|&i| self.players[i].out.is_none())
    }
    /// Укрытия как (место, половины, годно ли против машины).
    fn cover_list(&self, truck: Option<u32>) -> Vec<(Vec2, Vec2, bool)> {
        self.covers.iter().map(|c| (c.pos, c.half(), c.holds(truck))).collect()
    }
    /// Целые укрытия: в них упираются.
    fn solid(&self) -> Vec<(Vec2, Vec2, i32)> {
        self.covers.iter().map(|c| (c.pos, c.half(), c.hp)).collect()
    }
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
    /// За кем гонится, чтобы толкнуть; сколько после толчка ещё не задирается.
    prey: Option<usize>,
    rest: f32,
}

#[derive(Resource, Default, Clone)]
struct Bots(Vec<BotMind>);

// ---------------------------------------------------------------- плагин

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), (setup, view::setup).chain())
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (move_players, waves, trucks, riders, finish).chain().in_set(GameSet::Logic).run_if(playing(G)));
    view::plugin(app);
}

fn setup(mut commands: Commands, roster: Res<Roster>, mut rng: ResMut<GameRng>) {
    let n = roster.len();
    // укрытия: не всем хватит
    let count = 3 + n / 2 + usize::from(n >= 7);
    let mut covers: Vec<Cover> = Vec::new();
    let mut tries = 0;
    while covers.len() < count && tries < 400 {
        tries += 1;
        let p = Vec2::new(rng.range(YX0 + 22.0, YX1 - 22.0), rng.range(YY0 + 16.0, YY1 - 14.0)).round();
        if covers.iter().all(|c| c.pos.distance(p) > 46.0) && p.length() > 20.0 {
            covers.push(Cover { kind: CoverKind::Bin, pos: p, hp: 0, hit_by: u32::MAX, hit_at: -9.0 });
        }
    }
    for (k, c) in covers.iter_mut().enumerate() {
        c.kind = [CoverKind::Bin, CoverKind::Sofa, CoverKind::Block, CoverKind::Shed][(k + rng.int(0, 4) as usize) % 4];
        c.hp = c.kind.hp();
    }
    // чушпаны по кругу в середине
    let players = (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU + 0.3;
            let mut p = Vec2::new(a.cos_x() * 60.0, a.sin_x() * 34.0 - 8.0);
            // не внутри укрытия
            for c in &covers {
                if (p - c.pos).abs().cmplt(Vec2::new(18.0, 12.0)).all() {
                    p.y += 16.0;
                }
            }
            Runner { at: p.round(), face: -Vec2::Y, ..default() }
        })
        .collect();
    commands.insert_resource(St { covers, players, next_wave_at: 1.6, ..default() });
    commands.insert_resource(Bots(vec![BotMind::default(); n]));
}

// ---------------------------------------------------------------- общая геометрия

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

/// Ходьба, рывок и толчок — как в остальных играх; укрытия выталкивают.
#[allow(clippy::too_many_arguments)]
fn move_players(time: Res<Time>, (mut effects, intents): (ResMut<Effects>, Res<Intents>), mut st: ResMut<St>, mut bits: Option<ResMut<Bits>>, mut sfx: MessageWriter<Sfx>, mut q: Query<(&mut Body, &mut Transform, &mut Critter)>) {
    if st.end.over() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let solid = st.solid();
    let mut list = sorted(&mut q);
    for (b, _, _) in list.iter_mut() {
        b.out = st.players[b.i].out.is_some();
        if b.try_dash_alt(&intents) {
            sfx.write(Sfx::Whoosh);
        }
    }
    for (_, v) in pushes(&mut list, &mut effects, &intents, &[]) {
        if let Some(b) = &mut bits {
            b.stars(pos(&list[v].1));
        }
        sfx.write(Sfx::Hit);
    }
    walk(&mut list, &effects, &intents, dt, SPEED, Vec2::new(YX0, YY0), Vec2::new(YX1, YY1), |_, _| 1.0);
    for (b, tf, _) in list.iter_mut() {
        if !b.out {
            let p = clamp_yard(push_out(pos(tf), &solid));
            tf.translation.x = p.x;
            tf.translation.y = p.y;
            (st.players[b.i].at, st.players[b.i].face) = (p, b.face);
        }
    }
}

// ---------------------------------------------------------------- волны

fn waves(clock: Res<RoundClock>, time: Res<Time>, mut st: ResMut<St>, mut rng: ResMut<GameRng>, mut sfx: MessageWriter<Sfx>) {
    let now = clock.elapsed;
    let dt = time.delta_secs();
    let k = (now / 60.0).clamp(0.0, 1.0);
    let st = &mut *st;

    // предупреждения тикают, по окончании выезжает машина
    let any_warn = !st.warns.is_empty();
    for w in &mut st.warns {
        w.t += dt;
        if w.t >= w.dur {
            st.truck_id += 1;
            st.trucks.push(Truck { id: st.truck_id, lane: w.lane, lead: w.lane.s_start(), speed: 215.0 + 50.0 * k, passed: vec![], caught: 0 });
            sfx.write(Sfx::Honk);
        }
    }
    st.warns.retain(|w| w.t < w.dur);
    // «пип-пип»
    if any_warn {
        st.beep_t -= dt;
        if st.beep_t <= 0.0 {
            st.beep_t = 0.32;
            sfx.write(Sfx::Beep);
        }
    }
    if st.end.over() {
        return;
    }
    let idle = !any_warn && st.trucks.is_empty();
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

    let alive: Vec<Vec2> = st.alive().map(|i| st.players[i].at).collect();
    let intact: Vec<Vec2> = st.covers.iter().filter(|c| c.hp > 0).map(|c| c.pos).collect();
    let lanes_n = match wave {
        1 => 1,
        2 => 2,
        _ => 3,
    };
    // вдвоём-втроём одна ошибка решает раунд — даём чуть больше времени
    let few = st.players.len() <= 3;
    let dur = 1.5 - 0.7 * k + if few { 0.2 } else { 0.0 };
    // первые секунды машина не целится в чушпанов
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
    st.warns = lanes.into_iter().map(|lane| Warn { lane, t: 0.0, dur }).collect();
}

// ---------------------------------------------------------------- машины

fn trucks(clock: Res<RoundClock>, time: Res<Time>, mut st: ResMut<St>, mut bits: Option<ResMut<Bits>>, mut sfx: MessageWriter<Sfx>) {
    let dt = time.delta_secs().min(0.1);
    let St { covers, trucks, players, end, wave, .. } = &mut *st;
    for t in trucks.iter_mut() {
        // с добычей в кузове машина сбавляет ход: видно, кто уезжает
        t.lead += t.speed * if t.caught > 0 { 0.55 } else { 1.0 } * dt;
        let lane = t.lane;
        let (lo, hi) = (lane.c - LANE_HALF + 3.0, lane.c + LANE_HALF - 3.0);
        for c in covers.iter_mut().filter(|c| c.hp > 0 && c.hit_by != t.id) {
            // задело краем — не считается, бьёт только когда укрытие прямо на пути
            let lc = lane.lat(c.pos);
            if lc < lo || lc > hi || t.lead < lane.s(c.pos) - lane.half_along(c.half()) {
                continue;
            }
            c.hit_by = t.id;
            c.hit_at = clock.elapsed;
            c.hp -= 1;
            sfx.write(if c.hp <= 0 { Sfx::Hit } else { Sfx::Thud });
            if let Some(b) = &mut bits {
                view::crash(b, c);
            }
        }
        // кого проехали
        let shields: Vec<(Vec2, Vec2, bool)> = covers.iter().map(|c| (c.pos, c.half(), c.holds(Some(t.id)))).collect();
        for (i, p) in players.iter_mut().enumerate() {
            if p.out.is_some() || t.passed.contains(&i) || !lane.contains(p.at, 1.0) {
                continue;
            }
            // ещё не доехал или хвост уже проехал — за машиной полоса безопасна
            let s = lane.s(p.at);
            if t.lead < s - R || t.lead - TRUCK_LEN > s + R {
                continue;
            }
            t.passed.push(i);
            if end.over() || shielded(p.at, &lane, &shields) {
                continue;
            }
            // в кузов!
            p.out = Some(*wave);
            p.ride = Some(Ride { truck: t.id, seat: t.caught, t: 0.0, from: Vec2::new(t.lead - s, lane.lat(p.at) - lane.c) });
            t.caught += 1;
            sfx.write(Sfx::Fail);
            if let Some(b) = &mut bits {
                b.stars(p.at);
                b.dust(p.at, 8);
            }
        }
    }
    trucks.retain(|t| t.lead <= t.lane.s_end());
}

/// Пойманные летят в кузов и уезжают вместе с машиной; машина уехала — их не видно.
fn riders(time: Res<Time>, mut st: ResMut<St>, mut q: Query<(&mut Body, &mut Transform, &mut Critter)>) {
    let St { trucks, players, .. } = &mut *st;
    for (b, mut tf, mut c) in &mut q {
        let p = &mut players[b.i];
        if p.out.is_none() {
            continue;
        }
        let truck = p.ride.as_ref().and_then(|r| trucks.iter().find(|t| t.id == r.truck));
        let (Some(t), Some(r)) = (truck, &mut p.ride) else {
            p.ride = None;
            c.anim = Anim::Hidden;
            continue;
        };
        r.t += time.delta_secs();
        let spot = r.spot();
        p.at = t.at(spot.x, spot.y);
        (tf.translation.x, tf.translation.y) = (p.at.x, p.at.y);
        c.anim = Anim::Fail;
    }
}

// ---------------------------------------------------------------- конец раунда

fn finish(clock: Res<RoundClock>, roster: Res<Roster>, mut st: ResMut<St>, mut out: MessageWriter<RoundOver>, mut sfx: MessageWriter<Sfx>, mut critters: Query<&mut Critter>) {
    let left: Vec<usize> = st.alive().collect();
    if !st.end.over() && (left.len() <= 1 || clock.time_up()) {
        st.end.mark(&clock);
        sfx.write(Sfx::Win);
    }
    if !st.end.over() {
        return;
    }
    for mut c in &mut critters {
        if left.contains(&c.player) {
            c.anim = Anim::Win;
        }
    }
    if st.end.due(&clock) {
        // места: выжившие делят первое, остальные по порядку выбывания (одна волна — одно место)
        let wave = |i: usize| st.players[i].out.unwrap_or(u32::MAX);
        let n = st.players.len();
        let places = (0..n).map(|i| (0..n).filter(|&j| wave(j) > wave(i)).count() as u32).collect();
        let note = match left[..] {
            [] => "Мусоровоз забрал всех!".to_string(),
            [i] => format!("{} остался во дворе один", roster.players[i].name),
            _ => format!("Уцелели: {}", left.len()),
        };
        out.write(RoundOver { places, note: Some(note) });
    }
}

// ---------------------------------------------------------------- боты

/// Опасные полосы: предупреждения и машины, ещё не доехавшие до конца; у каждой — где машина. Ту, что ещё не выехала,
/// считаем стоящей дальше: так видно, сколько осталось времени.
fn danger(st: &St) -> Vec<(Lane, f32)> {
    let warns = st.warns.iter().map(|w| (w.lane, w.lane.s_start() - (w.dur - w.t).max(0.0) * 230.0));
    warns.chain(st.trucks.iter().map(|t| (t.lane, t.lead))).collect()
}

#[allow(clippy::too_many_arguments)]
fn bots(
    (clock, time): (Res<RoundClock>, Res<Time>),
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    (st, effects): (Res<St>, Res<Effects>),
    mut minds: ResMut<Bots>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
    bodies: Query<&Body>,
) {
    let now = clock.elapsed;
    let dt = time.delta_secs();
    let dl = danger(&st);
    let cl = st.cover_list(None);
    let solid = st.solid();
    let others: Vec<Vec2> = st.alive().map(|i| st.players[i].at).collect();
    let mut list: Vec<&Body> = bodies.iter().collect();
    list.sort_by_key(|b| b.i);
    // кто где и лежит ли уже
    let foes: Vec<(usize, Vec2, bool)> = list.iter().filter(|b| st.players[b.i].out.is_none()).map(|b| (b.i, st.players[b.i].at, effects.has(b.i, Effect::Stun))).collect();
    // проедут ли здесь вот-вот
    let hot = |q: Vec2, margin: f32| dl.iter().any(|(l, lead)| l.contains(q, margin) && *lead < l.s(q) + R);
    // первые секунды и машины ни в кого не целятся (`waves`)
    let cruel = now > 8.0;
    for body in list {
        let i = body.i;
        if !roster.players[i].is_bot {
            continue;
        }
        if st.players[i].out.is_some() || st.end.over() {
            intents.set(i, Intent::default());
            continue;
        }
        let sk = skill.get(i);
        let p = st.players[i].at;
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
        m.rest = (m.rest - dt).max(0.0);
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
            // рядом кто-то стоит у самой полосы — зайти со спины, чтобы столкнуть под колёса
            if cruel && m.rest <= 0.0 {
                let behind = |q: Vec2| {
                    dl.iter().find(|(l, _)| l.contains(q, 20.0)).and_then(|(l, _)| {
                        let side = if l.lat(q) >= l.c { 1.0 } else { -1.0 };
                        let spot = clamp_yard(l.point(l.s(q), l.lat(q) + side * 9.0));
                        ((l.lat(p) - l.c) * side > 0.0 && !hot(spot, R + 6.0) && !hot(p.lerp(spot, 0.5), R + 6.0)).then_some(spot)
                    })
                };
                let near = foes.iter().filter(|f| f.0 != i && !f.2 && !hot(f.1, 0.0) && f.1.distance(p) < 60.0).filter_map(|f| behind(f.1));
                target = near.min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).or(target);
            }
        } else {
            // спокойное время: бродим у укрытий или гоняемся за кем-нибудь
            m.wander_t -= dt;
            if m.wander.is_none() || m.wander_t <= 0.0 {
                m.wander_t = rng.range(2.0, 4.5);
                let others: Vec<usize> = foes.iter().map(|f| f.0).filter(|&j| j != i).collect();
                m.prey = if rng.chance(0.45 + 0.4 * sk) { rng.pick(&others) } else { None };
                let intact: Vec<(Vec2, Vec2)> = st.covers.iter().filter(|c| c.hp > 0).map(|c| (c.pos, c.half())).collect();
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
            let prey = foes.iter().find(|f| m.rest <= 0.0 && Some(f.0) == m.prey).map(|f| f.1);
            target = prey.or(m.wander);
            speed = if prey.is_some() { 1.0 } else { 0.6 };
        }
        let mv = match target {
            Some(t) if t.distance(p) > 2.0 => avoid(p, bot_steer(&mut rng, p, t, sk), t, &solid) * speed,
            _ => Vec2::ZERO,
        };
        // спасаясь: далеко до места — рывок; место занято — столкнуть того, кто там; в покое толкаем любого, кто под лапой,
        // а у полосы — если улетит на неё. Лежачего не бьют, и после толчка передышка: иначе не дадут встать
        let rush = aware && !in_danger.is_empty();
        let alt = rush && body.cd <= 0.0 && target.is_some_and(|t| t.distance(p) > 40.0) && rng.chance(0.05 + 0.15 * sk);
        let blocker = target.is_some_and(|t| others.iter().any(|o| o.distance(t) < 8.0 && o.distance(p) < 13.0 && o.distance(p) > 0.5));
        let near = foes.iter().filter(|f| f.0 != i).map(|f| (f.1 - p, f.2)).filter(|(d, _)| d.length() < 13.0 && (d.length() < 9.5 || d.dot(body.face) > 0.0));
        let near = near.min_by(|a, b| a.0.length().total_cmp(&b.0.length())).filter(|n| !n.1).map(|n| n.0);
        let eager = match near {
            _ if rush => if blocker { 0.05 + 0.2 * sk } else { 0.0 },
            Some(d) if aware && cruel && hot(p + d + d.normalize_or_zero() * 20.0, 0.0) => 0.02 + 0.04 * sk,
            Some(_) if !aware && m.rest <= 0.0 => 0.06 + 0.12 * sk,
            _ => 0.0,
        };
        let action = body.push_cd <= 0.0 && !effects.has(i, Effect::Stun) && eager > 0.0 && rng.chance(eager);
        if action {
            m.rest = rng.range(0.6, 1.6);
        }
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
    r.res::<St>();
    r.res::<Bots>();
    view::sim_types(r);
}

#[cfg(test)]
mod tests {
    use super::{super::kit::STUN, *};

    /// Боты задираются весь раунд, а не только спасаясь, и под колёса иногда попадают от толчка; но двор не пустеет сразу.
    #[test]
    fn bots_push_each_other() {
        let (mut hits, mut doomed, mut lived, mut left, mut length) = (0, 0, 0.0f32, 0.0f32, 0.0f32);
        const ROUNDS: u64 = 24;
        let step = |mut fx: ResMut<Effects>, mut it: ResMut<Intents>, t: Res<Time>| _ = fx.step(&mut it, 0.0, t.delta_secs());
        for seed in 0..ROUNDS {
            let n = [3, 5, 8, 10][seed as usize % 4];
            let mut app = App::new();
            let player = |i: usize| PlayerInfo { name: String::new(), character: i, hat: 0, is_bot: true, caps: 0, mess: 0, color: Color::WHITE, slot: None, you: false };
            app.add_message::<Sfx>().add_message::<RoundOver>();
            app.insert_resource(Roster { players: (0..n).map(player).collect() })
                .insert_resource(BotSkill { skill: (0..n).map(|i| 0.3 + 0.6 * i as f32 / n as f32).collect() })
                .insert_resource(GameRng(rand::SeedableRng::seed_from_u64(seed)))
                .insert_resource(RoundClock { limit: G.info().limit, ..default() })
                .init_resource::<Intents>()
                .insert_resource(Effects::new(n))
                .init_resource::<Time>()
                .add_systems(Startup, setup)
                .add_systems(Update, (bots, step, move_players, waves, trucks, riders, finish).chain());
            app.update();
            for i in 0..n {
                let at = app.world().resource::<St>().players[i].at;
                app.world_mut().spawn((Body::new(i), Transform::from_translation(at.extend(0.)), Critter::test(i)));
            }
            let (mut felt, mut at12) = (vec![-9.0f32; n], None);
            while !app.world().resource::<St>().end.over() {
                app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
                app.world_mut().resource_mut::<RoundClock>().elapsed += 1.0 / 60.0;
                app.update();
                let now = app.world().resource::<RoundClock>().elapsed;
                let down: Vec<f32> = (0..n).map(|i| app.world().resource::<Effects>().of(i).secs(Effect::Stun)).collect();
                let st = app.world().resource::<St>();
                for (i, stun) in down.into_iter().enumerate() {
                    if stun > STUN - 1.5 / 60.0 {
                        (felt[i], hits) = (now, hits + 1);
                    }
                    if st.players[i].out.is_some() && felt[i] > -9.0 {
                        doomed += (now - felt[i] < 2.0) as u32;
                        felt[i] = -9.0;
                    }
                }
                let share = st.alive().count() as f32 / n as f32;
                lived += share * n as f32 / 60.0;
                if now >= 12.0 {
                    at12.get_or_insert(share);
                }
            }
            left += at12.unwrap_or(0.0) / ROUNDS as f32;
            length += app.world().resource::<RoundClock>().elapsed / ROUNDS as f32;
        }
        let rate = hits as f32 * 60.0 / lived;
        println!("толчков на живого бота в минуту {rate:.1}, под колёса после толчка {doomed}, на 12-й секунде цело {left:.2}, раунд {length:.0} с");
        assert!(rate > 6.0, "боты не толкаются: {rate:.1} в минуту");
        assert!(doomed > 0, "под колёса никого не столкнули");
        assert!(left > 0.4, "двор пустеет слишком рано: на 12-й секунде цело {left:.2}");
    }
}
