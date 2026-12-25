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
    pub cd: f32,
    /// Оглушён толчком: не ходит, не толкается.
    pub stun: f32,
    pub push_cd: f32,
    /// Где стоял в последних тактах и насколько в прошлом видит чужих сам: толчки честны при пинге.
    pub trail: Trail,
    pub lag: u8,
}

impl Body {
    pub fn new(i: usize) -> Self {
        Body { i, face: Vec2::X, cd: 0.5, ..default() }
    }
    /// Рывок по действию, если перезарядился. true — рванул.
    pub fn try_dash(&mut self, intents: &Intents) -> bool {
        let it = intents.get(self.i);
        self.dash_on(it.action, it.mv)
    }
    /// Рывок по второй кнопке (Shift) — там, где Пробел толкает.
    pub fn try_dash_alt(&mut self, intents: &Intents) -> bool {
        let it = intents.get(self.i);
        self.dash_on(it.alt, it.mv)
    }
    fn dash_on(&mut self, pressed: bool, mv: Vec2) -> bool {
        if !pressed || self.cd > 0.0 || self.dash > 0.0 || self.out || self.stun > 0.0 {
            return false;
        }
        self.dash = DASH_T;
        self.dash_dir = if mv.length() > 0.2 { mv.normalize() } else { self.face };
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
pub(super) fn walk(list: &mut Bodies, intents: &Intents, dt: f32, speed: f32, min: Vec2, max: Vec2, speed_of: impl Fn(usize, Vec2) -> f32) {
    for (b, tf, c) in list.iter_mut() {
        b.cd = (b.cd - dt).max(0.0);
        b.push_cd = (b.push_cd - dt).max(0.0);
        b.lag = intents.get(b.i).lag;
        if b.out {
            continue;
        }
        let dazed = b.stun > 0.0;
        let it = if dazed { Intent::default() } else { intents.get(b.i) };
        b.stun = (b.stun - dt).max(0.0);
        if it.mv.length() > 0.2 {
            b.face = it.mv.normalize();
        }
        b.face = it.facing().unwrap_or(b.face);
        let v = if b.dash > 0.0 {
            if b.dash == DASH_T {
                c.shove(b.dash_dir);
            }
            b.dash -= dt;
            b.dash_dir * DASH_V
        } else {
            it.mv * speed * speed_of(b.i, pos(tf)) + b.knock
        };
        b.knock *= (-FRICTION * dt).exp_x();
        tf.translation.x += v.x * dt;
        tf.translation.y += v.y * dt;
        // оглушённый лежит, даже пока скользит от толчка: иначе кажется, что он бежит дальше
        if b.stun > 0.0 {
            c.anim = Anim::Fail;
        } else if dazed || c.anim != Anim::Fail {
            c.anim = if v.length() > 6.0 { Anim::Run } else { Anim::Idle };
        }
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
        if list[a].0.dash <= 0.0 || list[a].0.out {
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
            list[a].0.dash = 0.0;
            list[a].0.knock = -dir * 25.0;
            hits.push((list[a].0.i, list[b].0.i));
        }
    }
    hits
}

/// Толчок без разбега (Пробел): ближайший перед мордой отлетает и на `STUN` замирает.
/// Промах тоже тратит перезарядку. Возвращает пары (кто, кого).
pub(super) fn pushes(list: &mut Bodies, intents: &Intents) -> Vec<(usize, usize)> {
    let mut hits = vec![];
    for a in 0..list.len() {
        let b = &list[a].0;
        if b.out || b.stun > 0.0 || b.push_cd > 0.0 || !intents.get(b.i).action {
            continue;
        }
        let (pa, face, lag) = (pos(&list[a].1), b.face, intents.get(b.i).lag);
        let target = (0..list.len())
            .filter(|&v| v != a && !list[v].0.out)
            .map(|v| (v, seen(list, v, lag) - pa))
            .filter(|(_, d)| d.length() < PUSH_R && (d.length() < BODY_R * 2.0 || d.dot(face) > 0.0))
            .min_by(|x, y| x.1.length().total_cmp(&y.1.length()));
        let who = b.i;
        list[a].0.push_cd = PUSH_CD;
        list[a].2.shove(face);
        if let Some((v, d)) = target {
            let victim = &mut list[v].0;
            victim.knock = d.normalize_or(face) * KNOCK;
            victim.dash = 0.0;
            victim.stun = STUN;
            hits.push((who, victim.i));
        }
    }
    hits
}

/// Командные игры, сразу после `pushes`: свой от толчка своего замирает вдвое короче.
pub(super) fn spare_mates(list: &mut Bodies, hits: &[(usize, usize)], team: &[u8]) {
    for &(a, v) in hits {
        if team[a] == team[v] {
            list[v].0.stun = STUN * 0.5;
        }
    }
}

/// Звёздочки над головой, пока чушпан оглушён толчком.
#[derive(Component, Clone)]
pub(super) struct StunStars;

/// Повесить звёздочки на чушпана (скрыты, пока не оглушат). Вызывать в `setup` игр с `pushes`.
pub(super) fn add_stun_stars(commands: &mut Commands, art: &crate::art::Art, critter: Entity) {
    commands.entity(critter).with_child((StunStars, art.prop(crate::art::Sheet::Fx, 9, 14.0), Transform::from_xyz(0.0, 22.0, 0.5), Visibility::Hidden));
}

/// Звёздочки видны и кружатся, пока идёт стан.
pub(super) fn stun_stars(time: Res<Time>, bodies: Query<(&Body, &Children)>, mut stars: Query<(&mut Transform, &mut Visibility), With<StunStars>>) {
    for (b, kids) in &bodies {
        for &k in kids {
            if let Ok((mut tf, mut vis)) = stars.get_mut(k) {
                let on = b.stun > 0.0 && !b.out;
                *vis = if on { Visibility::Inherited } else { Visibility::Hidden };
                tf.rotation = Quat::from_rotation_z(time.elapsed_secs() * 8.0);
            }
        }
    }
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

/// Команды поровну, вперемешку. `team[i]` — 0 или 1.
pub(super) fn split_teams(n: usize, rng: &mut GameRng) -> Vec<u8> {
    split_into(n, 2, rng)
}

/// То же на `k` команд: `team[i]` от 0 до k-1.
pub(super) fn split_into(n: usize, k: usize, rng: &mut GameRng) -> Vec<u8> {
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
                    hits = pushes(&mut list, &intents);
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
            walk(&mut list, &intents, 1.0 / 60.0, 50.0, Vec2::splat(-500.0), Vec2::splat(500.0), |_, _| 1.0);
            pushes(&mut list, &intents)
        };
        assert_eq!(run(Intent::look(0.0)), [(0, 1)]);
        assert_eq!(run(0), [(0, 2)]);
    }

    /// Толкнутый секунду не управляется и видно, что оглушён; потом бежит сам.
    #[test]
    fn pushed_is_stunned() {
        let mut w = World::new();
        for i in 0..2 {
            w.spawn((Body::new(i), Transform::from_xyz(i as f32 * 12.0, 0.0, 0.0), Critter::test(i)));
        }
        let mut intents = Intents::default();
        intents.set(0, Intent { action: true, ..default() });
        // жмёт вбок всё время: толкают его вправо, значит, любой сдвиг по y — его собственный
        intents.set(1, Intent { mv: Vec2::Y, ..default() });
        let mut s = bevy::ecs::system::SystemState::<Query<(&mut Body, &mut Transform, &mut Critter)>>::new(&mut w);
        let (dt, far) = (1.0 / 60.0, Vec2::splat(500.0));
        for t in 0..90 {
            let mut q = s.get_mut(&mut w).unwrap();
            let mut list = sorted(&mut q);
            if t == 0 {
                assert_eq!(pushes(&mut list, &intents), [(0, 1)]);
                intents.set(0, Intent::default());
            }
            walk(&mut list, &intents, dt, 50.0, -far, far, |_, _| 1.0);
            let (p, anim, now) = (pos(&list[1].1), list[1].2.anim, (t + 1) as f32 * dt);
            if now < STUN - 0.02 {
                assert!(p.y == 0.0, "{now}: идёт сам, {p}");
                assert!(anim == Anim::Fail, "{now}: {anim:?}");
            } else if now > STUN + 0.05 {
                assert!(p.y > 0.0 && anim == Anim::Run, "{now}: {p} {anim:?}");
            }
        }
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
        let t = split_teams(5, &mut GameRng(rand::SeedableRng::seed_from_u64(1)));
        assert_eq!(t.iter().filter(|&&x| x == 0).count(), 3);
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Body>();
    r.comp::<StunStars>();
}
