//! Общее для мини-игр второй волны: зверёк-«тело» вида сверху, ходьба с толкотнёй и рывком,
//! конец раунда с паузой. Порядок тел — по номеру игрока: по сети он у всех один.
use bevy::prelude::*;

use crate::common::*;

/// Пауза после решающего события последнего раунда: видно, что случилось, потом итоги (`RoundClock::pause`).
pub(super) const END_PAUSE: f32 = 1.3;
const DASH_T: f32 = 0.18;
const DASH_V: f32 = 165.0;
const DASH_CD: f32 = 1.0;
const KNOCK: f32 = 130.0;
const FRICTION: f32 = 5.0;
const BODY_R: f32 = 5.0;
const HIT_DIST: f32 = 11.0;
/// Толчок без разбега: дотягивается до соседа перед мордой.
const PUSH_R: f32 = 15.0;
const PUSH_CD: f32 = STUN;
/// Толкнутый падает и столько лежит.
pub(super) const STUN: f32 = 1.0;

/// Конец раунда: когда случилось решающее событие и отправлены ли итоги.
#[derive(Default, Clone, Copy)]
pub(super) struct End {
    pub at: Option<f32>,
    sent: bool,
}

impl End {
    pub fn over(&self) -> bool {
        self.at.is_some()
    }
    pub fn mark(&mut self, clock: &RoundClock) {
        self.at.get_or_insert(clock.elapsed);
    }
    /// true ровно один раз: пауза после конца прошла, пора писать `RoundOver`.
    pub fn due(&mut self, clock: &RoundClock) -> bool {
        let due = !self.sent && self.at.is_some_and(|t| clock.elapsed >= t + clock.pause(END_PAUSE));
        self.sent |= due;
        due
    }
}

/// Зверёк игрока в мини-игре вида сверху.
#[derive(Component, Clone, Default)]
pub(super) struct Body {
    pub i: usize,
    /// Отлёт от толчка, гаснет трением.
    pub knock: Vec2,
    pub face: Vec2,
    /// Выбыл: стоит в сторонке, не ходит.
    pub out: bool,
    pub dash: f32,
    pub dash_dir: Vec2,
    pub dashed: bool,
    pub(super) queue: DashQueue,
    /// То же для лапы.
    pub(super) paw: DashQueue,
    pub cd: f32,
    pub push_cd: f32,
    /// Где стоял в последних тактах и насколько в прошлом видит чужих сам: толчки честны при пинге.
    pub trail: Trail,
    pub lag: u8,
}

impl Body {
    pub fn new(i: usize) -> Self {
        Body { i, face: Vec2::X, cd: 0.5, ..default() }
    }
    /// Рывок — единственное умение, им же и сбивают: годятся и лапа, и «быстрее». true — рванул.
    pub fn try_dash(&mut self, intents: &Intents) -> bool {
        let it = intents.get(self.i);
        self.dash_on(it.action || it.alt, it.mv, it.facing())
    }
    /// Рывок там, где лапа толкает сама по себе.
    pub fn try_dash_alt(&mut self, intents: &Intents) -> bool {
        let it = intents.get(self.i);
        self.dash_on(it.alt, it.mv, it.facing())
    }
    fn dash_on(&mut self, pressed: bool, mv: Vec2, look: Option<Vec2>) -> bool {
        let dir = if mv.length() > 0.2 { mv.normalize() } else { look.unwrap_or(self.face) };
        let Some(dir) = self.queue.take(pressed, dir, self.cd, self.dash > 0. || self.out) else { return false };
        self.dash = DASH_T;
        self.dash_dir = dir;
        self.cd = DASH_CD;
        true
    }
}

pub(super) type Bodies<'a> = Vec<(Mut<'a, Body>, Mut<'a, Transform>, Mut<'a, Critter>)>;

/// Все тела по номеру игрока. Звать раз в такт, в начале логики: заодно запоминает, кто где стоял.
pub(super) fn sorted<'a, F: bevy::ecs::query::QueryFilter>(q: &'a mut Query<(&mut Body, &mut Transform, &mut Critter), F>) -> Bodies<'a> {
    let mut v: Bodies = q.iter_mut().collect();
    v.sort_by_key(|b| b.0.i);
    for (b, tf, _) in &mut v {
        b.trail.record(pos(tf));
    }
    v
}

/// Где тело `j` видел игрок, у которого чужие отстают на `lag` тактов.
pub(super) fn seen(list: &Bodies, j: usize, lag: u8) -> Vec2 {
    list[j].0.trail.seen(lag, pos(&list[j].1))
}

pub(super) fn pos(t: &Transform) -> Vec2 {
    t.translation.truncate()
}

/// Ходьба: намерение × скорость (`speed_of(игрок, место)` — множитель, например склон) + отлёт и рывок,
/// толкотня кругами, границы поля, анимация бега. Выбывшие не трогаются.
#[allow(clippy::too_many_arguments)]
pub(super) fn walk(list: &mut Bodies, effects: &Effects, intents: &Intents, dt: f32, speed: f32, min: Vec2, max: Vec2, speed_of: impl Fn(usize, Vec2) -> f32) {
    for (b, tf, c) in list.iter_mut() {
        b.cd = (b.cd - dt).max(0.0);
        b.push_cd = (b.push_cd - dt).max(0.0);
        b.lag = intents.get(b.i).lag;
        let dazed = effects.has(b.i, Effect::Stun);
        if b.out || dazed {
            (b.queue, b.paw) = default();
        }
        if b.out {
            continue;
        }
        // толкнули в этом же такте — его намерения ещё не погашены (`effects::apply`)
        let it = if dazed { Intent::default() } else { intents.get(b.i) };
        b.face = it.direction(b.face);
        if b.dash == DASH_T { c.shove(b.dash_dir); }
        let burst = consume_time(&mut b.dash, dt);
        b.dashed = burst > 0.;
        let free = dt - burst;
        let delta = b.dash_dir * (DASH_V * burst) + it.mv * (speed * speed_of(b.i, pos(tf)) * free)
            + coast(&mut b.knock, FRICTION, free);
        let v = delta / dt.max(1e-6);
        tf.translation += delta.extend(0.);
        // оглушённый лежит, даже пока скользит от толчка: иначе кажется, что он бежит дальше
        c.anim = if dazed { Anim::Fail } else if v.length() > 6.0 { Anim::Run } else { Anim::Idle };
        if v.x.abs() > 4.0 && !dazed {
            c.facing_left = v.x < 0.0;
        }
    }
    let mut pts: Vec<(Vec2, f32)> = list.iter().map(|(b, tf, _)| (pos(tf), if b.out { 0.0 } else { BODY_R })).collect();
    separate(&mut pts);
    for (k, (b, tf, _)) in list.iter_mut().enumerate() {
        if b.out {
            continue;
        }
        let p = pts[k].0.clamp(min, max);
        tf.translation.x = p.x;
        tf.translation.y = p.y;
    }
}

/// Рывок в соседа отталкивает его. Возвращает пары (кто, кого).
pub(super) fn shoves(list: &mut Bodies) -> Vec<(usize, usize)> {
    let mut hits = vec![];
    let n = list.len();
    for a in 0..n {
        if !list[a].0.dashed || list[a].0.out {
            continue;
        }
        let pa = pos(&list[a].1);
        let (dir, lag) = (list[a].0.dash_dir, list[a].0.lag);
        let target = (0..n)
            .filter(|&b| b != a && !list[b].0.out)
            .map(|b| (b, seen(list, b, lag).distance(pa)))
            .filter(|x| x.1 < HIT_DIST)
            .min_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((b, _)) = target {
            let pb = seen(list, b, lag);
            let push = (dir * 0.75 + (pb - pa).normalize_or(dir) * 0.25).normalize_or(dir);
            list[b].0.knock = push * KNOCK;
            list[b].0.dash = 0.0;
            list[b].0.dashed = false;
            list[a].0.dash = 0.0;
            list[a].0.dashed = false;
            list[a].0.knock = -dir * 25.0;
            hits.push((list[a].0.i, list[b].0.i));
        }
    }
    hits
}

/// Толчок без разбега (лапа): ближайший перед мордой отлетает и на `STUN` замирает, свой (`team`, если есть
/// команды) — вдвое короче. Кто в домике, того с места не сдвинуть. Промах тоже тратит перезарядку.
/// Возвращает пары (кто, кого).
pub(super) fn pushes(list: &mut Bodies, effects: &mut Effects, intents: &Intents, team: &[u8]) -> Vec<(usize, usize)> {
    for (body, _, _) in list.iter_mut() {
        if !body.out && !effects.has(body.i, Effect::Stun) {
            body.face = intents.get(body.i).direction(body.face);
        }
    }
    pushes_facing(list, effects, intents, team)
}

/// Машет ли лапой в этом такте: нажал сейчас или чуть раньше, чем она перезарядилась.
pub(super) fn swings(b: &mut Body, effects: &Effects, intents: &Intents) -> bool {
    let blocked = b.out || effects.has(b.i, Effect::Stun);
    b.paw.take(intents.get(b.i).action, Vec2::ZERO, b.push_cd, blocked).is_some()
}

/// Для режимов с собственным выбором направления, например в «Петарде» смотрят вдоль ствола.
pub(super) fn pushes_facing(list: &mut Bodies, effects: &mut Effects, intents: &Intents, team: &[u8]) -> Vec<(usize, usize)> {
    let mut hits = vec![];
    for a in 0..list.len() {
        if !swings(&mut list[a].0, effects, intents) {
            continue;
        }
        let b = &list[a].0;
        let (pa, face, lag) = (pos(&list[a].1), b.face, intents.get(b.i).lag);
        let target = (0..list.len())
            .filter(|&v| v != a && !list[v].0.out)
            .map(|v| (v, seen(list, v, lag) - pa))
            .filter(|(_, d)| d.length() < PUSH_R && (d.length() < BODY_R * 2.0 || d.dot(face) > 0.0))
            .min_by(|x, y| x.1.length().total_cmp(&y.1.length()));
        let who = b.i;
        list[a].0.push_cd = PUSH_CD;
        list[a].2.shove(face);
        if let Some((v, d)) = target
            && !effects.guard(list[v].0.i)
        {
            let victim = &mut list[v].0;
            (victim.queue, victim.paw) = default();
            victim.knock = d.normalize_or(face) * KNOCK;
            victim.dash = 0.0;
            let mate = team.get(who).is_some_and(|t| *t == team[victim.i]);
            effects.add(victim.i, Effect::Stun, if mate { STUN * 0.5 } else { STUN });
            hits.push((who, victim.i));
        }
    }
    hits
}

/// Места по «прожил до»: `out_at[i]` — когда выбыл, None — дожил до конца (делят первое место).
pub(super) fn by_survival(out_at: &[Option<f32>], extra: impl Fn(usize) -> f32) -> RoundOver {
    let scores: Vec<f32> = out_at.iter().enumerate().map(|(i, t)| t.unwrap_or(1.0e6) + extra(i)).collect();
    RoundOver::from_scores(&scores)
}

/// Имена через запятую.
pub(super) fn names(roster: &Roster, who: impl IntoIterator<Item = usize>) -> String {
    who.into_iter().map(|i| roster.players[i].name.clone()).collect::<Vec<_>>().join(", ")
}

/// Цвет в байты для `art::make`.
pub(super) fn rgb(c: Color) -> [u8; 3] {
    let s = c.to_srgba();
    [(s.red * 255.0).round() as u8, (s.green * 255.0).round() as u8, (s.blue * 255.0).round() as u8]
}

/// Команды поровну, вперемешку. `team[i]` от 0 до k-1.
pub(crate) fn split_into(n: usize, k: usize, rng: &mut GameRng) -> Vec<u8> {
    let mut order: Vec<usize> = (0..n).collect();
    rng.shuffle(&mut order);
    let mut team = vec![0u8; n];
    for (j, &i) in order.iter().enumerate() {
        team[i] = (j % k) as u8;
    }
    team
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Соперник убегает: кто видит его с отставанием, попадает туда, где видел; без отставания — мимо.
    #[test]
    fn push_lands_where_seen() {
        let run = |lag: u8| {
            let mut w = World::new();
            for i in 0..2 {
                let c = Critter::test(i);
                w.spawn((Body { push_cd: 0.0, ..Body::new(i) }, Transform::from_xyz(i as f32 * 12.0, 0.0, 0.0), c));
            }
            let mut intents = Intents::default();
            intents.set(0, Intent { action: true, lag, ..default() });
            let mut hits = vec![];
            let mut s = bevy::ecs::system::SystemState::<Query<(&mut Body, &mut Transform, &mut Critter)>>::new(&mut w);
            for t in 0..12 {
                let mut q = s.get_mut(&mut w).unwrap();
                let mut list = sorted(&mut q);
                if t == 11 {
                    hits = pushes(&mut list, &mut Effects::new(2), &intents, &[]);
                }
                list[1].1.translation.x += 1.1;
            }
            hits
        };
        assert_eq!(run(0), []);
        assert_eq!(run(10), [(0, 1)]);
    }

    /// Из глаз толкает туда, куда смотрит, хотя сам пятится; со стороны — куда идёт.
    #[test]
    fn push_goes_where_you_look() {
        let run = |look: u8| {
            let mut w = World::new();
            for (i, x) in [0.0, 12.0, -12.0].into_iter().enumerate() {
                w.spawn((Body::new(i), Transform::from_xyz(x, 0.0, 0.0), Critter::test(i)));
            }
            let mut intents = Intents::default();
            intents.set(0, Intent { mv: -Vec2::X, action: true, look, ..default() });
            let mut s = bevy::ecs::system::SystemState::<Query<(&mut Body, &mut Transform, &mut Critter)>>::new(&mut w);
            let mut q = s.get_mut(&mut w).unwrap();
            let mut list = sorted(&mut q);
            let mut fx = Effects::new(3);
            // Толчок до ходьбы, в тот же такт, что и разворот.
            pushes(&mut list, &mut fx, &intents, &[])
        };
        assert_eq!(run(Intent::look(0.0)), [(0, 1)]);
        assert_eq!(run(0), [(0, 2)]);
    }

    #[test]
    fn dash_contacts_on_last_fraction_only_once() {
        for hz in [30, 60, 120, 144] {
            let dt = 1. / hz as f32;
            let mut world = World::new();
            let a = Body { dash: dt * 0.5, dash_dir: Vec2::X, ..Body::new(0) };
            world.spawn((a, Transform::default(), Critter::test(0)));
            world.spawn((Body::new(1), Transform::from_xyz(HIT_DIST + 0.1, 0., 0.), Critter::test(1)));
            let mut state = bevy::ecs::system::SystemState::<Query<(&mut Body, &mut Transform, &mut Critter)>>::new(&mut world);
            let mut query = state.get_mut(&mut world).unwrap();
            let mut list = sorted(&mut query);
            walk(&mut list, &Effects::new(2), &default(), dt, 50., Vec2::splat(-100.), Vec2::splat(100.), |_, _| 1.);
            assert_eq!(shoves(&mut list), [(0, 1)]);
            assert!(shoves(&mut list).is_empty());
        }
    }

    /// Лапа, нажатая за шесть тактов до готовности, бьёт сама и один раз; за девять — рано, пропадает.
    #[test]
    fn early_paw_waits_and_hits_once() {
        let run = |ticks: f32| {
            let dt = 1. / 60.;
            let mut b = Body { push_cd: (ticks - 0.5) * dt, ..Body::new(0) };
            let (effects, mut intents) = (Effects::new(1), Intents::default());
            intents.set(0, Intent { action: true, ..default() });
            (0..20).filter(|_| {
                let hit = swings(&mut b, &effects, &intents);
                intents.set(0, default());
                b.push_cd = if hit { PUSH_CD } else { (b.push_cd - dt).max(0.) };
                hit
            }).count()
        };
        assert_eq!([0.5, 6., 9.].map(run), [1, 1, 0]);
        // прыжок до приземления
        let mut hop = Early::default();
        assert!(!hop.take(true, false, 0.05) && !hop.take(false, false, 0.05));
        assert!(hop.take(false, true, 0.) && !hop.take(false, true, 0.));
    }

    #[test]
    fn early_dash_waits_for_cooldown_and_keeps_the_turn() {
        let mut b = Body::new(0);
        let mut it = Intents(vec![Intent { mv: Vec2::Y, alt: true, ..default() }]);
        assert!(!b.try_dash_alt(&it));
        b.cd = 0.;
        assert!(!b.try_dash_alt(&Intents::default()));
        b.cd = 0.05;
        assert!(!b.try_dash_alt(&it));
        it.0[0] = Intent { mv: Vec2::X, ..default() };
        b.cd = 0.;
        assert!(b.try_dash_alt(&it));
        assert_eq!(b.dash_dir, Vec2::Y);
        b.cd = 0.;
        b.dash = 0.;
        assert!(!b.try_dash_alt(&it));
    }

    #[test]
    fn wet_dash_distance_is_frame_independent() {
        for hz in [30, 60, 120, 144] {
            let mut at = Vec2::ZERO;
            let (mut dash, mut lock, mut v) = (0.2, 0., Vec2::ZERO);
            for _ in 0..hz {
                at += skid(&mut dash, &mut lock, &mut v, Vec2::X, Vec2::ZERO, 165., 75., 4.5, 1. / hz as f32);
            }
            let distance = 33. + 75. * (1. - (-3.6_f32).exp_x()) / 4.5;
            assert!((at.x - distance).abs() < 0.002, "{hz} {at}");
        }
    }

    /// Толкнутый секунду не управляется и видно, что оглушён; потом бежит сам. Своего — вдвое короче, с семечками — тоже,
    /// а в домике с места не сдвинуть.
    #[test]
    fn pushed_is_stunned() {
        // когда толкнутый снова пошёл сам и насколько отлетел
        let run = |team: &[u8], gear: fn(&mut Effects)| {
            let mut w = World::new();
            for i in 0..2 {
                w.spawn((Body::new(i), Transform::from_xyz(i as f32 * 12.0, 0.0, 0.0), Critter::test(i)));
            }
            let mut fx = Effects::new(2);
            gear(&mut fx);
            let mut s = bevy::ecs::system::SystemState::<Query<(&mut Body, &mut Transform, &mut Critter)>>::new(&mut w);
            let (dt, far, mut woke) = (1.0 / 60.0, Vec2::splat(500.0), None);
            for t in 0..90 {
                // жмёт вбок всё время: толкают его вправо, значит, любой сдвиг по y — его собственный
                let mut intents = Intents(vec![Intent { action: t == 0, ..default() }, Intent { mv: Vec2::Y, ..default() }]);
                fx.step(&mut intents, 0.0, dt);
                let mut q = s.get_mut(&mut w).unwrap();
                let mut list = sorted(&mut q);
                pushes(&mut list, &mut fx, &intents, team);
                walk(&mut list, &fx, &intents, dt, 50.0, -far, far, |_, _| 1.0);
                let moves = pos(&list[1].1).y > 0.0;
                assert_eq!(list[1].2.anim == Anim::Fail, fx.has(1, Effect::Stun), "{t}");
                if moves {
                    woke.get_or_insert(t as f32 * dt);
                }
            }
            (woke.unwrap(), pos(&w.query::<(&Body, &Transform)>().iter(&w).find(|b| b.0.i == 1).unwrap().1).x - 12.0)
        };
        let (free, flew) = run(&[], |_| {});
        assert!((free - STUN).abs() < 0.03 && flew > 5.0, "{free} {flew}");
        assert!((run(&[1, 1], |_| {}).0 - STUN * 0.5).abs() < 0.03);
        assert!((run(&[], |fx| fx.of_mut(1).unwrap().tough = true).0 - STUN * 0.5).abs() < 0.03);
        assert_eq!(run(&[], |fx| _ = fx.add(1, Effect::Safe, 5.0)), (0.0, 0.0));
    }

    #[test]
    fn survival_places() {
        // 0 вылетел первым, 2 вторым, 1 и 3 дожили: делят первое место
        let r = by_survival(&[Some(3.0), None, Some(7.0), None], |_| 0.0);
        assert_eq!(r.places, vec![3, 0, 2, 0]);
        let mut e = End::default();
        let clock = RoundClock { elapsed: 5.0, limit: 10.0, ..default() };
        e.mark(&clock);
        assert!(!e.due(&clock));
        // между раундами серии паузы нет
        let mut mid = e;
        assert!(mid.due(&RoundClock { more: true, ..clock.clone() }));
        let later = RoundClock { elapsed: 5.0 + END_PAUSE, ..clock };
        assert!(e.due(&later) && !e.due(&later));
        let t = split_into(5, 2, &mut GameRng(rand::SeedableRng::seed_from_u64(1)));
        assert_eq!(t.iter().filter(|&&x| x == 0).count(), 3);
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Body>();
}
