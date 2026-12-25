//! «Лужа»: двор после ливня. Сухой пятачок ступенчато сжимается, чушпаны толкаются рывками.
//! Кто ногами в воде — выбыл. Последний сухой — первый. Картинка — `view`.
use bevy::prelude::*;

use super::kit::{StunStars, STUN};
use super::moves::SPEED;
use super::yard::Bits;
use super::{on_screen, playing, Game};
use crate::audio::Sfx;
use crate::common::*;

#[path = "luzha_view.rs"]
mod view;

const G: Game = Game::Luzha;

/// Пятачок — эллипс, по x шире во столько раз.
const ASPECT: f32 = 1.55;
/// Скорость бега.
/// Рывок: длительность, скорость, откат.
const DASH_T: f32 = 0.2;
const DASH_V: f32 = 165.0;
const COOLDOWN: f32 = 1.0;
/// Скорость отлёта того, в кого врезались.
const KNOCK: f32 = 135.0;
/// Проскальзывание после промаха.
const SLIDE: f32 = 75.0;
/// Трение для отлёта/скольжения (1/с).
const FRICTION: f32 = 4.5;
/// Радиус тела для толкотни.
const BODY_R: f32 = 5.0;
/// Толчок (Пробел): дотягивается до соседа перед мордой, откат.
const PUSH_R: f32 = 15.0;
const PUSH_CD: f32 = STUN;
/// Пауза после решающего события.
const END_PAUSE: f32 = 1.3;

/// Шаги сжатия: когда начинается сжатие и до какого радиуса (по y). Последний — к ~31 с при лимите 35.
const STEPS: [(f32, f32); 9] = [
    (3.0, 66.0),
    (6.0, 56.0),
    (10.0, 47.0),
    (13.0, 39.0),
    (17.0, 32.0),
    (20.0, 25.0),
    (24.0, 19.0),
    (27.0, 14.0),
    (31.0, 10.0),
];
const START_R: f32 = 78.0;
/// Предупреждение перед шагом и длительность самого сжатия.
const WARN: f32 = 2.0;
const SHRINK: f32 = 1.2;

#[derive(Resource, Clone)]
struct Puddle {
    center: Vec2,
    radius: f32,
    from_c: Vec2,
    from_r: f32,
    to_c: Vec2,
    to_r: f32,
    /// Индекс следующего шага.
    step: usize,
    /// Идёт сжатие: прогресс 0..1.
    shrinking: Option<f32>,
    phases: [f32; 3],
    /// Часы воды: край острова дышит (и на заставке).
    t: f32,
    /// Скоро шаг: край будущего острова уже виден.
    warn: bool,
    /// Куда смотрит каждый: туда повёрнута фигура.
    face: Vec<Vec2>,
    /// Время выбывания каждого игрока.
    out_at: Vec<Option<f32>>,
    done_at: Option<f32>,
    sent: bool,
}

impl Puddle {
    /// Неровный край: множитель радиуса для угла. Та же формула — в `space.wesl` (`shore`).
    fn wobble(&self, a: f32, t: f32) -> f32 {
        1.0 + 0.07 * (3.0 * a + self.phases[0]).sin_x() + 0.05 * (5.0 * a + self.phases[1]).sin_x() + 0.025 * (9.0 * a + self.phases[2] + t * 0.9).sin_x()
    }
    /// Насколько точка за краем (в пикселях по y): > 0 — вода.
    fn edge(&self, p: Vec2, c: Vec2, r: f32) -> f32 {
        let d = p - c;
        let q = Vec2::new(d.x / ASPECT, d.y);
        let a = q.y.atan2_x(q.x);
        q.length() - r * self.wobble(a, self.t)
    }
    fn water(&self, p: Vec2) -> f32 {
        self.edge(p, self.center, self.radius)
    }
    /// Доля от центра до края (0 центр, 1 край) для безопасной зоны (следующего шага, если он близко).
    fn safe_ratio(&self, p: Vec2, now: f32) -> f32 {
        let (c, r) = self.safe_zone(now);
        let d = p - c;
        let q = Vec2::new(d.x / ASPECT, d.y);
        let a = q.y.atan2_x(q.x);
        q.length() / (r * self.wobble(a, self.t)).max(1.0)
    }
    fn warning(&self, now: f32) -> bool {
        self.shrinking.is_none() && STEPS.get(self.step).map(|s| now >= s.0 - WARN).unwrap_or(false)
    }
    fn safe_zone(&self, now: f32) -> (Vec2, f32) {
        if self.shrinking.is_some() || self.warning(now) { (self.to_c, self.to_r) } else { (self.center, self.radius) }
    }
}

#[derive(Component, Clone)]
struct Pl {
    i: usize,
    vel: Vec2,
    dash: f32,
    dash_dir: Vec2,
    cd: f32,
    /// Потеря управления после удара/промаха.
    lock: f32,
    /// Оглушён толчком: стоит, пока не пройдёт.
    stun: f32,
    push_cd: f32,
    face: Vec2,
    out: bool,
    trail: Trail,
}

/// Память ботов.
#[derive(Resource, Default, Clone)]
struct Brains(Vec<Brain>);

#[derive(Clone, Default)]
struct Brain {
    offset: Vec2,
    offset_t: f32,
    react: f32,
    react_need: f32,
    goof: f32,
    goof_dir: Vec2,
    think: f32,
    last_mv: Vec2,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), (setup, view::setup).chain())
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (puddle_step, logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, (waves, stars).in_set(GameSet::Visual).run_if(on_screen(G)));
    view::plugin(app);
}

fn setup(mut commands: Commands, roster: Res<Roster>, mut rng: ResMut<GameRng>) {
    let n = roster.len();
    let center = Vec2::new(0.0, -6.0);
    let mut pud = Puddle {
        center,
        radius: START_R,
        from_c: center,
        from_r: START_R,
        to_c: center,
        to_r: START_R,
        step: 0,
        shrinking: None,
        phases: [rng.range(0.0, 6.28), rng.range(0.0, 6.28), rng.range(0.0, 6.28)],
        t: 0.0,
        warn: false,
        face: (0..n).map(|i| (center - camp(center, i, n)).normalize_or(Vec2::X)).collect(),
        out_at: vec![None; n],
        done_at: None,
        sent: false,
    };
    plan_step(&mut pud, &mut rng);
    commands.insert_resource(pud);
    commands.insert_resource(Brains(vec![Brain::default(); n]));
}

/// Начинают по кругу.
fn camp(center: Vec2, i: usize, n: usize) -> Vec2 {
    let a = std::f32::consts::TAU * i as f32 / n as f32 + 0.4;
    (center + Vec2::new(a.cos_x() * START_R * 0.5 * ASPECT, a.sin_x() * START_R * 0.5)).round()
}

impl Pl {
    fn new(i: usize, face: Vec2) -> Self {
        Pl { i, vel: Vec2::ZERO, dash: 0.0, dash_dir: face, cd: 0.5, lock: 0.0, stun: 0.0, push_cd: 0.0, face, out: false, trail: Trail::default() }
    }
}

/// Край острова дышит и на заставке: от этих часов зависит, кто промок, поэтому идут они у всех одинаково.
fn waves(time: Res<Time>, mut pud: ResMut<Puddle>) {
    pud.t += time.delta_secs();
}

/// Готовит следующий шаг: новый центр внутри текущего пятна.
fn plan_step(p: &mut Puddle, rng: &mut GameRng) {
    let Some(&(_, r)) = STEPS.get(p.step) else { return };
    let slack = (p.radius - r).max(0.0) * 0.6;
    let a = rng.range(0.0, std::f32::consts::TAU);
    let k = rng.range(0.0, 1.0);
    let mut c = p.center + Vec2::new(a.cos_x() * slack * ASPECT, a.sin_x() * slack) * k;
    // не вылезать за экран
    let mx = 150.0 - r * ASPECT * 1.15;
    c.x = c.x.clamp(-mx.max(0.0), mx.max(0.0));
    c.y = c.y.clamp(-84.0 + r * 1.15, 70.0 - r * 1.15);
    p.to_c = c;
    p.to_r = r;
}

fn puddle_step(time: Res<Time>, clock: Res<RoundClock>, mut pud: ResMut<Puddle>, mut rng: ResMut<GameRng>, mut sfx: MessageWriter<Sfx>) {
    let dt = time.delta_secs();
    let now = clock.elapsed;
    if let Some(k) = pud.shrinking {
        let k = (k + dt / SHRINK).min(1.0);
        // плавно, но ступенькой
        let e = k * k * (3.0 - 2.0 * k);
        pud.center = pud.from_c.lerp(pud.to_c, e);
        pud.radius = pud.from_r + (pud.to_r - pud.from_r) * e;
        if k >= 1.0 {
            pud.shrinking = None;
            pud.step += 1;
            plan_step(&mut pud, &mut rng);
        } else {
            pud.shrinking = Some(k);
        }
    } else if let Some(&(at, _)) = STEPS.get(pud.step) {
        if now >= at {
            pud.shrinking = Some(0.0);
            pud.from_c = pud.center;
            pud.from_r = pud.radius;
            sfx.write(Sfx::Splash);
        }
    }
    let w = pud.warning(now);
    if w && !pud.warn {
        sfx.write(Sfx::Beep);
    }
    pud.warn = w;
}

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    intents: Res<Intents>,
    mut pud: ResMut<Puddle>,
    mut sfx: MessageWriter<Sfx>,
    mut bits: Option<ResMut<Bits>>,
    mut q: Query<(&mut Pl, &mut Transform, &mut Critter)>,
) {
    let dt = time.delta_secs().min(0.1);
    if pud.done_at.is_some() {
        for (mut pl, _, mut c) in &mut q {
            pl.vel = Vec2::ZERO;
            pl.dash = 0.0;
            if !pl.out {
                c.anim = Anim::Win;
            }
        }
        return;
    }
    let mut list: Vec<_> = q.iter_mut().collect();
    // движение
    for (pl, tf, c) in list.iter_mut() {
        pl.trail.record(tf.translation.truncate());
        if pl.out {
            continue;
        }
        let dazed = pl.stun > 0.0;
        let it = if dazed { Intent::default() } else { intents.get(pl.i) };
        pl.stun = (pl.stun - dt).max(0.0);
        pl.cd = (pl.cd - dt).max(0.0);
        pl.push_cd = (pl.push_cd - dt).max(0.0);
        pl.lock = (pl.lock - dt).max(0.0);
        if it.mv.length() > 0.2 && pl.lock <= 0.0 {
            pl.face = it.mv.normalize();
        }
        pl.face = it.facing().unwrap_or(pl.face);
        // рывок — Shift: только перемещение, в конце проскальзывает
        if it.alt && pl.cd <= 0.0 && pl.dash <= 0.0 && pl.lock <= 0.0 {
            let dir = if it.mv.length() > 0.2 { it.mv.normalize() } else { pl.face };
            pl.dash = DASH_T;
            pl.dash_dir = dir;
            c.shove(dir);
            pl.cd = COOLDOWN;
            sfx.write(Sfx::Whoosh);
        }
        let v = if pl.dash > 0.0 {
            pl.dash -= dt;
            if pl.dash <= 0.0 {
                // мокрый асфальт: после рывка проскальзываем
                pl.vel = pl.dash_dir * SLIDE;
                pl.lock = 0.3;
            }
            if let Some(b) = &mut bits {
                b.spray(tf.translation.truncate(), -pl.dash_dir);
            }
            pl.dash_dir * DASH_V
        } else {
            let ctrl = if pl.lock > 0.0 { 0.25 } else { 1.0 };
            it.mv * SPEED * ctrl + pl.vel
        };
        pl.vel *= (-FRICTION * dt).exp_x();
        tf.translation.x += v.x * dt;
        tf.translation.y += v.y * dt;
        c.anim = if pl.stun > 0.0 { Anim::Fail } else if v.length() > 6.0 { Anim::Run } else { Anim::Idle };
        if v.x.abs() > 4.0 && !dazed {
            c.facing_left = v.x < 0.0;
        }
    }
    // толчок — Пробел: ближайший перед мордой отлетает и замирает
    let n = list.len();
    for a in 0..n {
        let pl = &list[a].0;
        if pl.out || pl.stun > 0.0 || pl.push_cd > 0.0 || !intents.get(pl.i).action {
            continue;
        }
        let (pa, face, lag) = (list[a].1.translation.truncate(), pl.face, intents.get(pl.i).lag);
        let hit = (0..n)
            .filter(|&b| b != a && !list[b].0.out)
            .map(|b| (b, list[b].0.trail.seen(lag, list[b].1.translation.truncate()) - pa))
            .filter(|(_, d)| d.length() < PUSH_R && (d.length() < BODY_R * 2.0 || d.dot(face) > 0.0))
            .min_by(|x, y| x.1.length().total_cmp(&y.1.length()));
        list[a].0.push_cd = PUSH_CD;
        list[a].2.shove(face);
        if let Some((b, d)) = hit {
            let tb = &mut list[b].0;
            tb.vel = d.normalize_or(face) * KNOCK;
            tb.stun = STUN;
            tb.dash = 0.0;
            sfx.write(Sfx::Hit);
            if let Some(b) = &mut bits {
                b.stars(pa + d * 0.5);
            }
        }
    }
    // толкотня и края двора
    let mut pts: Vec<(Vec2, f32)> = list.iter().map(|(pl, tf, _)| (tf.translation.truncate(), if pl.out { 0.0 } else { BODY_R })).collect();
    let alive_idx: Vec<usize> = (0..n).filter(|&k| !list[k].0.out).collect();
    let mut sub: Vec<(Vec2, f32)> = alive_idx.iter().map(|&k| pts[k]).collect();
    separate(&mut sub);
    for (j, &k) in alive_idx.iter().enumerate() {
        pts[k] = sub[j];
    }
    for (k, (pl, tf, _)) in list.iter_mut().enumerate() {
        if pl.out {
            continue;
        }
        let p = pts[k].0.clamp(Vec2::new(-154.0, -87.0), Vec2::new(154.0, 76.0));
        tf.translation.x = p.x;
        tf.translation.y = p.y;
    }
    // кто в воде
    let now = clock.elapsed;
    for (pl, tf, c) in list.iter_mut() {
        let p = tf.translation.truncate();
        pud.face[pl.i] = pl.face;
        if pl.out {
            // если сухое пятно наползло — сползает дальше в воду
            let w = pud.water(p);
            if w < 9.0 {
                let d = (p - pud.center).normalize_or(Vec2::Y);
                tf.translation.x += d.x * 20.0 * dt;
                tf.translation.y += d.y * 20.0 * dt;
            }
            continue;
        }
        if pud.water(p) > 0.8 {
            debug!("luzha: {} в воде в {:.1} c, точка {:?}, скорость {:?}, рывок {:.2}, центр {:?} r {:.1}", pl.i, now, p, pl.vel, pl.dash, pud.center, pud.radius);
            pl.out = true;
            pl.vel = Vec2::ZERO;
            pl.dash = 0.0;
            if let Some(slot) = pud.out_at.get_mut(pl.i) {
                *slot = Some(now);
            }
            c.anim = Anim::Fail;
            sfx.write(Sfx::Splash);
            sfx.write(Sfx::Fail);
            if let Some(b) = &mut bits {
                b.splash(p);
            }
        }
    }
    let alive = list.iter().filter(|x| !x.0.out).count();
    if alive <= 1 || clock.time_up() {
        pud.done_at = Some(now);
        for (pl, _, c) in list.iter_mut() {
            if !pl.out {
                c.anim = Anim::Win;
            }
        }
        if alive >= 1 {
            sfx.write(Sfx::Win);
        }
    }
}

fn finish(clock: Res<RoundClock>, roster: Res<Roster>, mut pud: ResMut<Puddle>, mut out: MessageWriter<RoundOver>) {
    let Some(at) = pud.done_at else { return };
    if pud.sent || clock.elapsed < at + clock.pause(END_PAUSE) {
        return;
    }
    pud.sent = true;
    let n = roster.len();
    let scores: Vec<f32> = (0..n).map(|i| pud.out_at.get(i).copied().flatten().unwrap_or(1.0e6)).collect();
    let mut r = RoundOver::from_scores(&scores);
    let dry: Vec<String> = (0..n).filter(|&i| scores[i] >= 1.0e6).map(|i| roster.players[i].name.clone()).collect();
    r.note = Some(match dry.len() {
        0 => "Все искупались!".to_string(),
        1 => format!("{} остался сухим", dry[0]),
        _ => format!("Сухими остались: {}", dry.join(", ")),
    });
    out.write(r);
}

/// Боты: держатся у центра, толкают соседей у края, уворачиваются от рывков.
fn bots(
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    pud: Res<Puddle>,
    mut brains: ResMut<Brains>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
    q: Query<(&Pl, &Transform)>,
) {
    let dt = time.delta_secs();
    let now = clock.elapsed;
    let all: Vec<(usize, Vec2, bool, f32, Vec2, f32)> = q.iter().map(|(pl, tf)| (pl.i, tf.translation.truncate(), pl.out, pl.dash, pl.dash_dir, pl.lock)).collect();
    let (sc, sr) = pud.safe_zone(now);
    for &(i, p, out, _, _, _) in &all {
        if i >= roster.len() || !roster.players[i].is_bot {
            continue;
        }
        if brains.0.len() <= i {
            brains.0.resize(i + 1, Brain::default());
        }
        if out || pud.done_at.is_some() {
            intents.set(i, Intent::default());
            continue;
        }
        let sk = skill.get(i);
        let me_cd = q.iter().find(|(pl, _)| pl.i == i).map(|(pl, _)| (pl.cd, pl.dash, pl.lock, pl.push_cd)).unwrap_or((1.0, 0.0, 0.0, 1.0));
        let b = &mut brains.0[i];
        b.offset_t -= dt;
        if b.offset_t <= 0.0 {
            b.offset_t = rng.range(1.5, 3.5);
            let a = rng.range(0.0, std::f32::consts::TAU);
            b.offset = Vec2::new(a.cos_x(), a.sin_x()) * rng.range(0.15, 0.4 + (1.0 - sk) * 0.3);
        }
        // цель: внутри безопасной зоны
        let target = sc + Vec2::new(b.offset.x * sr * ASPECT, b.offset.y * sr);
        let ratio = pud.safe_ratio(p, now);
        let mut mv = bot_steer(&mut rng, p, target, sk);
        // не жаться к соседям: в куче легко вытолкнут
        let mut away = Vec2::ZERO;
        for &(j, pj, oj, _, _, _) in &all {
            if j != i && !oj {
                let d = p - pj;
                let l = d.length();
                if l > 0.1 && l < 22.0 {
                    away += d / l * (22.0 - l) / 22.0;
                }
            }
        }
        if away != Vec2::ZERO {
            mv = (mv + away * 1.6).clamp_length_max(1.0);
        }
        if ratio > 0.7 {
            // срочно к центру
            mv = bot_steer(&mut rng, p, sc, 0.5 + sk * 0.5) * 1.0;
        } else if (p - target).length() < 10.0 {
            mv *= 0.4;
        }
        // ошибки сонных: бредут куда-то
        if b.goof > 0.0 {
            b.goof -= dt;
            mv = b.goof_dir * 0.8;
        } else if rng.chance((1.0 - sk) * 0.18 * dt) {
            b.goof = rng.range(0.3, 0.8);
            let a = rng.range(0.0, std::f32::consts::TAU);
            b.goof_dir = Vec2::new(a.cos_x(), a.sin_x());
        }
        // угроза: кто-то летит рывком в меня
        let mut threat: Option<Vec2> = None;
        for &(j, pj, oj, dj, dirj, _) in &all {
            if j == i || oj || dj <= 0.0 {
                continue;
            }
            let rel = p - pj;
            let d = rel.length();
            if d < 36.0 && d > 0.1 && dirj.dot(rel / d) > 0.7 {
                threat = Some(dirj);
            }
        }
        // ещё и предугадывают: сосед готовится (стоит близко и смотрит на меня) — злые держат дистанцию
        if let Some(dir) = threat {
            if b.react == 0.0 {
                b.react_need = (0.3 - 0.27 * sk).max(0.02) + rng.range(0.0, 0.08);
            }
            b.react += dt;
            if b.react >= b.react_need {
                let perp = Vec2::new(-dir.y, dir.x);
                let to_c = sc - p;
                let side = if perp.dot(to_c) >= 0.0 { perp } else { -perp };
                mv = (side + to_c.normalize_or(Vec2::ZERO) * 0.3).normalize_or(side);
            }
        } else {
            b.react = 0.0;
        }
        // атака: толкнуть соседа у края наружу
        let (mut action, mut alt) = (false, false);
        b.think -= dt;
        if me_cd.1 <= 0.0 && me_cd.2 <= 0.0 && threat.is_none() && b.think <= 0.0 {
            b.think = rng.range(0.08, 0.2);
            let mut best: Option<(f32, Vec2, f32)> = None;
            for &(j, pj, oj, _, _, _) in &all {
                if j == i || oj {
                    continue;
                }
                let d = pj - p;
                let dist = d.length();
                if !(4.0..28.0).contains(&dist) {
                    continue;
                }
                let dir = d / dist;
                let outv = {
                    let o = pj - sc;
                    Vec2::new(o.x / (ASPECT * ASPECT), o.y).normalize_or(dir)
                };
                let rj = pud.safe_ratio(pj, now);
                let score = dir.dot(outv) * (0.3 + rj);
                if score > 0.3 && rj > 0.3 && best.map(|x| score > x.0).unwrap_or(true) {
                    best = Some((score, dir, dist));
                }
            }
            if let Some((score, dir, dist)) = best {
                // чем злее, тем чаще и аккуратнее
                let rate = (0.5 + 1.2 * sk) * score.min(1.2);
                // неточность прицела
                let err = (1.0 - sk) * 0.5;
                let a = dir.y.atan2_x(dir.x) + rng.range(-err, err);
                let aim = Vec2::new(a.cos_x(), a.sin_x());
                if dist < PUSH_R - 2.0 {
                    // рядом: развернуться и толкнуть
                    if me_cd.3 <= 0.0 && rng.chance(rate * 0.25) {
                        mv = aim;
                        action = true;
                    }
                } else if me_cd.0 <= 0.0 && rng.chance(rate * 0.1) {
                    // далеко: подскочить рывком, если сам не улечу в воду
                    let land = p + dir * (DASH_V * DASH_T + SLIDE / FRICTION);
                    let risky = pud.water(land) > -2.0;
                    if !risky || rng.chance((1.0 - sk) * 0.5) {
                        mv = aim;
                        alt = true;
                    }
                }
            }
        }
        // сглаживание
        if !action && !alt {
            mv = b.last_mv.lerp(mv, (dt * 10.0).min(1.0));
        }
        b.last_mv = mv;
        intents.set(i, Intent { mv, action, action_held: action, alt, alt_held: alt, ..default() });
    }
}

/// Звёздочки над оглушённым толчком.
fn stars(time: Res<Time>, q: Query<(&Pl, &Children)>, mut stars: Query<(&mut Transform, &mut Visibility), With<StunStars>>) {
    for (pl, kids) in &q {
        for &k in kids {
            if let Ok((mut tf, mut vis)) = stars.get_mut(k) {
                *vis = if pl.stun > 0.0 && !pl.out { Visibility::Inherited } else { Visibility::Hidden };
                tf.rotation = Quat::from_rotation_z(time.elapsed_secs() * 8.0);
            }
        }
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Pl>();
    r.res::<Puddle>();
    r.res::<Brains>();
    view::sim_types(r);
}
