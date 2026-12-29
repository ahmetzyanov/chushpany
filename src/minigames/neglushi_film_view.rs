//! Заставка «Не глуши»: казино, груз, лица, буря — и свои глаза. Клавишам она не учит: этому учит сам заезд (`Run::gather`, `Run::need`).
//! Не ролик, а тот же заезд понарошку: на время кадра `Run` подменяют отснятым (`roll`), правила, картинка и звук работают
//! как в игре, а в конце кадра настоящий возвращается (`cut`). Последний кадр снят ровно оттуда, где начинается игра:
//! склейки между заставкой и управлением нет.
use rand::SeedableRng;

use super::*;
use crate::{
    common::GameRng,
    flow::{IntroReady, StateTimer},
};

/// Кадры по порядку и сколько каждый идёт, с.
const SHOTS: [(Shot, f32); 6] = [
    (Shot::Hall, 3.), (Shot::Cases, 2.4), (Shot::Faces, 2.2),
    (Shot::Mirror, 1.3), (Shot::Wall, 1.7), (Shot::Eyes, 2.4),
];
/// Вся заставка и сколько темнеет перед стартом, если её оборвали, с.
pub const LONG: f32 = 13.;
const FADE: f32 = 0.45;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Shot {
    /// Неоновая семёрка над дорогой, за воротами светится зал.
    Hall,
    /// Пломбы в кузове. Водитель захлопывает створку.
    Cases,
    /// Экипаж оборачивается, один за другим. На что — ещё не видно.
    Faces,
    /// Буря за спиной видна в водительском зеркале.
    Mirror,
    /// Стена во всё небо, а под ней фургон.
    Wall,
    /// Своими глазами: оторвался от бури, обернулся к фургону — и дальше голова уже твоя.
    Eyes,
}

#[derive(Resource, Clone)]
pub(super) struct Film {
    /// Который кадр идёт и его заезд. Между `roll` и `cut` здесь лежит настоящий.
    shot: Option<usize>,
    run: Run,
    out: bool,
    /// Где стояло то, что двигает симуляция.
    was: Vec<(Entity, Transform)>,
    /// Куда глядит тот, чьими глазами снято.
    look: Vec2,
    /// Какая секунда кадра была в прошлый раз: по сети часы заставки идут тактами, а не кадрами экрана.
    u: f32,
    rng: GameRng,
}

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res_const::<Film>();
}

impl Film {
    pub fn new(run: &Run) -> Film {
        Film { shot: None, run: run.clone(), out: false, was: vec![], look: Vec2::ZERO, u: -1., rng: GameRng(rand::rngs::StdRng::seed_from_u64(7)) }
    }
}

pub(super) fn end(mut commands: Commands) {
    commands.remove_resource::<Film>();
}

type Moved<'a> = (Entity, &'a mut Transform, Option<&'a Leaf>, Option<&'a Body>);

/// Начало кадра: какой он по счёту, что в нём делают, и подмена заезда.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn roll(
    mut commands: Commands,
    (time, state, roster): (Res<Time>, Res<State<AppState>>, Res<Roster>),
    (troupe, ld): (Res<Troupe>, Res<ArtLoader>),
    intro: Query<(&StateTimer, &IntroReady)>,
    (mut run, mut film, mut sight, mut scene): (ResMut<Run>, ResMut<Film>, ResMut<Sight>, ResMut<Scene>),
    mut moved: Query<Moved, (Or<(With<Rig>, With<Leaf>, With<Body>)>, Without<Puppet>)>,
) {
    let (film, sight) = (&mut *film, &mut *sight);
    let clock = intro.single().ok().filter(|_| *state.get() == AppState::Intro);
    let Some((left, counting)) = clock else {
        if sight.film.take().is_some() {
            // конец: досмотрел — тем же взглядом с того же места, пропустил — из темноты
            *sight = Sight { bar: Vec2::splat(run.van.health), seen: run.count, who: sight.who, out: 0., black: sight.black, bars: sight.bars, pics: sight.pics.clone(), ..default() };
            aside(sight, &run);
            if sight.black > 0. {
                scene.cut(&mut commands, run.things.len());
            }
            film.shot = None;
        }
        return;
    };
    // автопрогону заставка не положена: его отсчёт идёт с первого кадра
    if film.shot.is_none() && sight.film.is_none() && counting.0 {
        return;
    }
    aside(sight, &run);
    sight.bars = 1.;
    // пропустили, пока грузилось: показывать нечего, сразу в кабину
    if film.shot.is_none() && counting.0 {
        sight.black = 1.;
        return;
    }
    let at = if counting.0 { f32::MAX } else { LONG - left.0 };
    let from = |k: usize| SHOTS[..k].iter().map(|s| s.1).sum::<f32>();
    let k = film.shot.filter(|_| counting.0).unwrap_or_else(|| (0..SHOTS.len()).rev().find(|&k| at >= from(k)).unwrap_or(0));
    if troupe.gait.iter().any(|g| g.look.is_none()) || !ld.idle() {
        // модели ещё едут: темно
        (sight.film, sight.black) = (Some(false), 1.);
        return;
    }
    let (shot, long) = SHOTS[k];
    let me = eyes(&roster).min(run.crew.len() - 1);
    let me = if run.crew[me].on { me } else { run.crew.iter().position(|m| m.on).unwrap_or(me) };
    if film.shot != Some(k) {
        shot.open(film, &run, me);
        (film.shot, film.u) = (Some(k), -1.);
        // пришёл к середине кадра (по сети заставка никого не ждёт) — всё, что в нём было, уже случилось
        for n in 0..(((at - from(k)).min(long) - 1. / 60.) * 60.).max(0.) as usize {
            let its = shot.play(film, me, n as f32 / 60.);
            film.run.tick(&its, &mut film.rng, 1. / 60.);
        }
        scene.cut(&mut commands, run.things.len());
        let keep = Sight { pics: sight.pics.clone(), bars: 1., seen: film.run.count, who: me, soft: film.look, bar: Vec2::splat(film.run.van.health), motor: sight.motor.clone(), ..default() };
        *sight = keep;
    }
    // насмотрелись — кадр замирает и темнеет
    let u = if counting.0 { film.u.max(0.) } else { at - from(k) };
    let dt = time.delta_secs().min(0.05);
    let inside = shot == Shot::Eyes;
    (sight.film, sight.out) = (Some(inside), if inside { 0. } else { 1. });
    // досмотрели до конца — темнеть незачем: кадр уже тот самый
    let done = inside && u > long - 0.1;
    let (rise, fall) = shot.fades();
    let fade = if done { 0. } else if counting.0 { sight.black.max(1. - left.0 / FADE) } else { (1. - u / rise).max(1. - (long - u) / fall) };
    sight.black = fade.clamp(0., 1.);
    // полосы расходятся: теперь смотришь сам
    sight.bars = if inside { 1. - smooth((u - long + 0.9) / 0.8) } else { 1. };

    let its = shot.play(film, me, u);
    film.run.tick(&its, &mut film.rng, dt);
    if shot != Shot::Hall {
        gust(&mut scene, &film.run.van, dt);
    }

    std::mem::swap(&mut *run, &mut film.run);
    film.out = true;
    film.was.clear();
    for (e, mut t, leaf, body) in &mut moved {
        film.was.push((e, *t));
        *t = match (leaf, body) {
            (Some(l), _) => hinge(&run, l.0),
            (_, Some(b)) => place(&run, b.i),
            _ => rig(&run),
        };
    }
}

/// Ветер перед бурей: пыль и сор стелются по дороге от неё к фургону и дальше.
fn gust(scene: &mut Scene, van: &Van, dt: f32) {
    for (rate, chip) in [(20., false), (9., true)] {
        if scene.roll() > rate * dt {
            continue;
        }
        let at = van.world(Vec2::new(-13. + 14. * scene.roll(), (scene.roll() - 0.5) * 11.));
        let low = scene.high(at);
        let vel = (dir(van.yaw) * (5. + 5. * scene.roll())).extend(0.);
        if chip {
            let up = 0.4 + scene.roll();
            scene.chips(at.extend(low + up), vel, 1, Vec3::new(0.21, 0.13, 0.05));
        } else {
            scene.dust(at.extend(low + 0.15), vel, 1, 0.8, Vec3::new(0.36, 0.23, 0.13));
        }
    }
}

/// Мышь во время заставки ничего не сдвигает: старт — лицом вперёд.
fn aside(sight: &mut Sight, run: &Run) {
    (sight.look, sight.base, sight.raw) = (Vec2::new(0., -0.05), run.van.yaw, Vec2::new(run.van.yaw, -0.05));
}

/// Конец кадра: всё на место.
pub(super) fn cut(mut run: ResMut<Run>, mut film: ResMut<Film>, mut moved: Query<&mut Transform, Or<(With<Rig>, With<Leaf>, With<Body>)>>) {
    if !std::mem::take(&mut film.out) {
        return;
    }
    std::mem::swap(&mut *run, &mut film.run);
    for (e, was) in film.was.drain(..) {
        if let Ok(mut t) = moved.get_mut(e) {
            *t = was;
        }
    }
}

impl Shot {
    /// Сколько светлеет в начале кадра и темнеет в конце, с. Внутри одной сцены склейки прямые.
    fn fades(self) -> (f32, f32) {
        match self {
            Shot::Hall => (0.6, 0.26),
            Shot::Cases => (0.14, 1e-3),
            _ => (1e-3, 1e-3),
        }
    }

    /// В кадре двигаем только копию экипажа и железа.
    fn stage(self, real: &Run) -> Run {
        let mut run = real.clone();
        if self == Shot::Hall {
            // фургона в кадре нет: он сзади и ещё далеко, но по нему считают, что уже ночь
            run.van = Van::new(&run.road, run.road.len - 75., run.hinges);
            run.storm = -3000.;
            run.foes.clear();
            // пешие отстали бы на всю дорогу, и их занесло бы песком
            run.crew.iter_mut().for_each(|m| (m.stand, m.pos) = (Stand::Aboard, Vec2::new(-0.6, 0.)));
        } else if self == Shot::Cases {
            for d in &mut run.van.doors[2..] {
                (d.angle, d.latched) = (1.66, false);
            }
            for (n, m) in run.crew.iter_mut().filter(|m| m.on).take(2).enumerate() {
                m.stand = Stand::Ground;
                m.pos = run.van.world(Vec2::new(-2.92, if n == 0 { 0.78 } else { -0.78 }));
            }
        }
        run
    }

    /// Склейка: расставить и сразу повернуть, куда глядят в начале кадра, — иначе головы доворачивались бы на глазах.
    fn open(self, film: &mut Film, real: &Run, me: usize) {
        film.run = self.stage(real);
        for (k, it) in self.play(film, me, 0.).into_iter().enumerate() {
            film.run.crew[k].look = unpack(it.aim).unwrap_or_default();
        }
    }

    /// Кто куда глядит на секунде `u`: к фургону, на бурю и обратно. Каждый оборачивается в свой срок.
    fn play(self, film: &mut Film, me: usize, u: f32) -> Vec<Intent> {
        if self == Shot::Cases {
            // Щелчок идёт через настоящую петлю: скорость, защёлка и звук как в игре.
            for (k, start) in [(3, 1.07), (2, 1.36)] {
                if film.u < start && u >= start {
                    let d = &mut film.run.van.doors[k];
                    let mut leaf = d.leaf();
                    leaf.click();
                    d.set(leaf);
                    if let Some(m) = film.run.crew.iter_mut().filter(|m| m.on).nth(k - 2) {
                        m.grip = Some(Hold::Handle(k as u8));
                    }
                }
            }
        } else if self == Shot::Mirror {
            film.run.storm = film.run.van.spot.d - 105. + u * 27.;
        }
        film.u = u;
        let yaw = film.run.van.yaw;
        // насколько обернулся к буре: не раньше `at`
        let turn = |at: f32, long: f32| smooth((u - at) / long);
        let look = |k: f32, side: f32| Vec2::new(wrap(yaw + PI * k * side), -0.05 + 0.27 * k);
        let mut order = 0;
        (0..film.run.crew.len())
            .map(|i| {
                let late = order as f32;
                order += film.run.crew[i].on as usize;
                // через то плечо, что ближе к дороге
                let side = if order % 2 == 0 { -1. } else { 1. };
                let k = match self {
                    Shot::Hall | Shot::Mirror | Shot::Cases => 0.,
                    Shot::Faces => turn(0.34 + 0.15 * late, 0.5),
                    Shot::Wall => 1.,
                    Shot::Eyes if i == me => 1. - turn(0.75, 1.),
                    Shot::Eyes => 1. - turn(0.35 + 0.15 * late, 0.5),
                };
                if i == me {
                    film.look = look(k, side);
                }
                let action_held = self == Shot::Cases && match order {
                    1 => (1.36..1.68).contains(&u),
                    2 => (1.07..1.39).contains(&u),
                    _ => false,
                };
                Intent { aim: paintball::pack(look(k, side)), action_held, ..default() }
            })
            .collect()
    }

    /// Откуда, куда и с каким углом обзора снято, в осях фургона, м; `None` — своими глазами.
    fn camera(self, u: f32) -> Option<(Vec3, Vec3, f32)> {
        let v = Vec3::new;
        Some(match self {
            Shot::Cases => {
                // Объектив проходит между створками прежде, чем захлопнется первая.
                let k = smooth((u - 0.32) / 0.87);
                (v(-1.87 - 1.74 * k, -0.09 + 0.1 * k, 1.17 + 0.04 * k), v(-0.85 - 1.18 * k, 0., 0.76 + 0.46 * k), 0.75 + 0.17 * k)
            }
            // снизу и со стороны бури: лица, за ними фургон и последний свет
            Shot::Faces => (v(-8.6 + 0.28 * u, 0.7, 0.62), v(-2., -0.1, 1.25), 0.60),
            // от земли, из-за спин: стена уходит за верх кадра. Со стороны, где нет проводов
            Shot::Wall => {
                let k = smooth(u / 1.7);
                (v(-0.6 + 1.4 * k, 4.3 + 0.7 * k, 0.45 + 0.9 * k), v(-12., -1.6, 3.9 + 0.5 * k), 1.02)
            }
            _ => return None,
        })
    }
}

/// Кадр не из глаз: камера стоит там, где скажут.
pub(super) fn lens((time, prefs): (Res<Time>, Res<crate::settings::Settings>), run: Res<Run>, film: Res<Film>, scene: Res<Scene>, mut mirrors: ResMut<crate::mirrors::Mirrors>, mut sight: ResMut<Sight>, mut cams: Query<(&mut Transform, &mut Projection), With<Camera2d>>) {
    let (Some(k), true, Ok((mut tf, mut lens))) = (film.shot, film.out, cams.single_mut()) else { return };
    let (u, shot) = (film.u.max(0.), SHOTS[k].0);
    let (eye, to, fov) = if shot == Shot::Hall {
        let yard = hall::Yard::finish(&run.road);
        let at = |x, y, z| scene.on(yard.on(x, y).extend(z));
        let k = smooth(u / 3.);
        (at(-17. + 5. * k, -4. - 0.6 * k, 2.36 - k), at(1. + 2. * k, 1., 4.5 + 0.3 * k), 0.77 + 0.14 * k)
    } else if shot == Shot::Mirror && prefs.val(crate::settings::Opt::Mirror) > 0 {
        let (p, size) = crate::zhiguli_car::Body::Gazelle.mirrors()[1];
        let at = scene.van.tf * Transform::from_translation(p * METRE);
        mirrors.back = crate::mirrors::Back { gap: run.gap(), night: run.night(), flash: scene.bolt.x };
        mirrors.set(1, at, size * METRE, 1.);
        (scene.van.at(p + Vec3::new(-0.55 + u * 0.07, 0.04, 0.015)), at.translation, 0.62)
    } else {
        let Some((eye, to, fov)) = (if shot == Shot::Mirror { Shot::Wall.camera(0.) } else { shot.camera(u) }) else { return };
        let on = |p: Vec3| scene.van.base.transform_point(p * METRE);
        (on(eye), on(to), fov)
    };
    sight.shake *= 0.9;
    let t = time.elapsed_secs();
    // с рук: чуть дышит, от удара вздрагивает
    let sway = Vec3::new((t * 1.3).sin(), (t * 1.7).cos(), (t * 1.1).sin()) * 0.012 + Vec3::new((t * 71.).sin(), (t * 83.).sin(), (t * 97.).sin()) * sight.shake * 0.08;
    *tf = Transform::from_translation(eye + sway * METRE * prefs.shake()).looking_at(to, Vec3::Z);
    (sight.cam, sight.fov, sight.eyes, sight.within) = (*tf, fov, false, false);
    space::set_fov(&mut lens, fov);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Сколько бы ни было народу: на бурю обернулись все, никто не сдвинулся, а последний кадр — ровно начало заезда.
    #[test]
    fn film_ends_where_the_run_begins() {
        assert!((SHOTS.iter().map(|s| s.1).sum::<f32>() - LONG).abs() < 1e-3);
        for n in 1..=8 {
            for seed in [1, 5, 9] {
                let mut rng = GameRng(rand::rngs::StdRng::seed_from_u64(seed));
                let mut real = Run::new(seed as u32, &vec![true; n], &mut rng);
                real.gather();
                let me = n / 2;
                let mut film = Film::new(&real);
                let dt = 1. / [120., 60., 30.][n % 3];
                for (shot, long) in SHOTS {
                    shot.open(&mut film, &real, me);
                    let turned = film.run.crew.iter().filter(|m| wrap(m.look.x - real.van.yaw).abs() > 3.).count();
                    assert_eq!(turned, if matches!(shot, Shot::Wall | Shot::Eyes) { n } else { 0 }, "{shot:?} на {n}: головы доворачиваются после склейки");
                    for k in 0..(long / dt) as usize {
                        let its = shot.play(&mut film, me, k as f32 * dt);
                        film.run.tick(&its, &mut film.rng, dt);
                    }
                    assert!(film.run.crew.iter().all(|m| m.on && !m.down && !m.away), "{shot:?} на {n}: кто-то упал");
                    let back = |m: &Mate| wrap(m.look.x - film.run.van.yaw).abs();
                    match shot {
                        Shot::Hall => assert!(film.run.night() > 0.95 && film.run.gap() > 1000.),
                        Shot::Cases => {
                            assert!(film.run.van.doors[2..].iter().all(|d| d.latched));
                            assert_eq!(film.run.manifest().boxes(), 3);
                        }
                        Shot::Mirror => assert!(film.run.gap() < 80.),
                        Shot::Faces | Shot::Wall => assert!(film.run.crew.iter().all(|m| back(m) > 3.), "{shot:?} на {n}: не обернулся"),
                        Shot::Eyes => {
                            assert!(film.look.distance(Vec2::new(film.run.van.yaw, -0.05)) < 1e-3 && film.run.crew.iter().all(|m| back(m) < 0.05));
                            assert!(film.run.van.pos.distance(real.van.pos) < 0.02 && film.run.storm == real.storm && !film.run.van.on);
                            assert!(film.run.crew.iter().zip(&real.crew).all(|(a, b)| a.pos.distance(b.pos) < 0.02), "{n}: сдвинулся");
                        }
                    }
                }
            }
        }
    }
}
