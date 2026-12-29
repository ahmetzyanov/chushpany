//! Всё, что бывает с чушпаном: стан, ведро, «в домике»… Один список на все игры и подвал.
//!
//! Мини-игра только вешает: `effects.add(i, Effect::Stun, 1.0)` — и спрашивает `effects.has(i, Effect::Stun)`.
//! Своих таймеров, звёзд и подкрасок не заводит: ввод портит `apply`, рисует `effects_view.rs` — на теле, перед
//! глазами и на полке, — оттуда же и звук. Посмотреть все разом: `cargo run -- --effects --mute`.
//!
//! Новое в игре: отличается только причиной или длительностью — бери готовый эффект. Правило игры, а не то, что
//! случилось с чушпаном (водит, выбыл), — рисует сама игра. Иначе — строка здесь (слово до десяти букв)
//! и рисунок в `effects_view.rs`.
use bevy::prelude::*;

use crate::{
    audio::Sfx,
    emote::{Gesture, Play, PUFF, SIP},
    common::{Intent, Intents, RoundClock},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Effect {
    /// Лежит и не управляется.
    Stun,
    /// Кирпич на верёвке.
    Slow,
    /// Ведро на голове: вперёд — это назад.
    Flip,
    /// Гипноз: лапа и прыжок поменялись.
    Swap,
    /// Всем видно, кто это. На управление не влияет.
    Marked,
    Fast,
    /// Ничего плохое не берёт.
    Safe,
    Dizzy,
}

/// Форма рамки на полке: беда — восьмиугольник, польза — круг, защита — домик.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bad,
    Good,
    Guard,
}

pub struct Info {
    pub word: &'static str,
    pub kind: Kind,
    /// Началось и кончилось.
    pub on: Sfx,
    pub off: Sfx,
}

impl Effect {
    pub const ALL: [Self; 8] = [Self::Stun, Self::Slow, Self::Flip, Self::Swap, Self::Marked, Self::Fast, Self::Safe, Self::Dizzy];

    pub fn info(self) -> Info {
        let (word, kind, on, off) = match self {
            Self::Stun => ("стан", Kind::Bad, Sfx::Thud, Sfx::Jump),
            Self::Slow => ("медленно", Kind::Bad, Sfx::Thud, Sfx::Whoosh),
            Self::Flip => ("наоборот", Kind::Bad, Sfx::Honk, Sfx::Cap),
            Self::Swap => ("кнопки", Kind::Bad, Sfx::Hiss, Sfx::Click),
            Self::Marked => ("засекли", Kind::Bad, Sfx::Bark, Sfx::Click),
            Self::Fast => ("быстро", Kind::Good, Sfx::Whoosh, Sfx::Pant),
            Self::Dizzy => ("кружится", Kind::Bad, Sfx::Hiss, Sfx::Click),
            Self::Safe => ("в домике", Kind::Guard, Sfx::Cap, Sfx::Click),
        };
        Info { word, kind, on, off }
    }
}

pub const SLOW: f32 = 0.7;
const FAST: f32 = 1.25;
/// Затяжка и глоток: столько ускоряют, а голова кружится ещё `HANGOVER`.
const BUZZ: f32 = 6.;
const HANGOVER: f32 = 1.;
const TIMERS: usize = Effect::ALL.len() * 2;
pub const PACKED: usize = TIMERS + 7;
/// Передышка после стана: новый не берёт, иначе из толкучки не встать.
const REST: f32 = 0.6;
const HOP: f32 = 0.36;
/// Сколько домик дрожит от удара, который не взял.
pub const KNOCK: f32 = 0.35;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Timer {
    left: f32,
    full: f32,
}

/// Когда сработает отложенное.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum When {
    /// В эту секунду раунда.
    At(f32),
    /// На первом шаге: шнурки связаны.
    Step,
}

/// Где важна сила действия или скорость симуляции, длину вектора ввода не меняем.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Control {
    #[default]
    Walk,
    Pull,
    Shooter,
    Paintball,
    Stride,
    Drive,
    Flight,
    Arrows,
    Turn,
}

/// Что сейчас с одним чушпаном.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    timers: [Timer; Effect::ALL.len()],
    pub play: Option<Play>,
    /// Сколько ещё кружит; ускорение кончается на `HANGOVER` раньше.
    cigar: f32,
    beer: f32,
    beers: u8,
    /// Семечки: беда вдвое короче.
    pub tough: bool,
    pub(crate) control: Control,
    pub(crate) paused: bool,
    paused_for: f32,
    rest: f32,
    /// Домик только что выдержал удар: столько ещё дрожит.
    pub knock: f32,
    later: Vec<(Effect, f32, When)>,
    /// Прыжок в этой игре ничего не решает, но кнопка не молчит: чушпан подскакивает, на исход это не влияет.
    pub(crate) hops: bool,
    hop: f32,
}

impl Held {
    /// Повесить на `secs` секунд; дольший заменяет, не складывается. `false` — не взяло.
    pub fn add(&mut self, e: Effect, mut secs: f32) -> bool {
        if e.info().kind == Kind::Bad {
            if self.guard() || (e == Effect::Stun && self.rest > 0.0) {
                return false;
            }
            if self.tough {
                secs *= 0.5;
            }
        }
        if e == Effect::Stun {
            self.play = None;
        }
        let t = &mut self.timers[e as usize];
        if secs > t.left {
            *t = Timer { left: secs, full: secs };
        }
        true
    }
    /// То же, но потом: до срока видит только он сам, на своей полке.
    pub fn later(&mut self, e: Effect, secs: f32, when: When) {
        self.later.push((e, secs, when));
    }
    /// Бьют: `true` — в домике, удар не взял.
    pub fn guard(&mut self) -> bool {
        let safe = self.has(Effect::Safe);
        if safe {
            self.knock = KNOCK;
        }
        safe
    }
    pub fn has(&self, e: Effect) -> bool {
        self.timers[e as usize].left > 0.0
    }
    /// Сколько осталось: 1 — только началось, 0 — нет.
    pub fn left(&self, e: Effect) -> f32 {
        let t = self.timers[e as usize];
        if t.left.is_finite() { t.left / t.full.max(1e-6) } else { 1.0 }
    }
    /// То же в секундах; на весь раунд — бесконечность.
    pub fn secs(&self, e: Effect) -> f32 {
        self.timers[e as usize].left
    }
    /// Насколько сейчас подскочил.
    pub fn hop(&self) -> f32 {
        let k = self.hop / HOP;
        28. * k * (1. - k)
    }
    pub fn waiting(&self, e: Effect) -> bool {
        self.later.iter().any(|l| l.0 == e)
    }
    pub fn clear(&mut self, e: Effect) {
        self.timers[e as usize] = Timer::default();
    }
    pub fn gesture_input(&mut self, it: &Intent) {
        // Мёртвую зону стика уже применили при чтении ввода.
        let moving = it.mv != Vec2::ZERO || it.jump || it.duck_press;
        let stationary = it.gesture.or(self.play.map(|p| p.what)).is_some_and(|g| g.looping() || g == Gesture::PlayDead);
        self.request(it.gesture, it.interrupts_gesture() || (stationary && moving));
    }

    pub fn request(&mut self, gesture: Option<Gesture>, busy: bool) {
        if busy || self.has(Effect::Stun) {
            self.play = None;
        } else if let Some(what) = gesture && !self.play.is_some_and(Play::fetch) {
            let stop = what.looping() && self.play.is_some_and(|p| p.what == what);
            self.play = (!stop).then_some(Play { what, t: 0. });
        }
    }

    pub fn dizziness(&self) -> u16 {
        if self.has(Effect::Dizzy) { (self.beers as u16 + (self.cigar > 0.) as u16).max(1) } else { 0 }
    }

    /// Энергетик и ускорение от жестов показываем одним значком.
    pub fn speed_secs(&self) -> f32 {
        if matches!(self.control, Control::Pull | Control::Shooter | Control::Arrows | Control::Turn) {
            return self.secs(Effect::Fast);
        }
        self.secs(Effect::Fast).max(self.cigar.max(self.beer) - HANGOVER)
    }

    /// Самый сильный источник целиком, остальные по убыванию — половина, четверть…
    /// Замедления применяются отдельно, рывки и отлёт не меняем.
    pub fn pace_with(&self, extra: f32) -> f32 {
        let mut bonus = [
            if self.has(Effect::Fast) { FAST - 1. } else { 0. },
            if self.beer > HANGOVER { 0.15 } else { 0. },
            if self.cigar > HANGOVER { 0.10 } else { 0. },
            extra,
        ];
        bonus.sort_unstable_by(|a, b| b.total_cmp(a));
        let [a, b, c, d] = bonus;
        (1. + a + 0.5 * b + 0.25 * c + 0.125 * d) * if self.has(Effect::Slow) { SLOW } else { 1. }
    }

    /// Предметы меняют темп стрельбы и силу тяги, жесты — только скорость движения.
    pub fn item_pace(&self) -> f32 {
        let fast = if self.has(Effect::Fast) { FAST } else { 1. };
        fast * if self.has(Effect::Slow) { SLOW } else { 1. }
    }

    pub fn pace(&self) -> f32 {
        self.pace_with(0.)
    }

    /// В мини-игре `step` уже умножил ход на `pace`.
    pub fn extra(&self, bonus: f32) -> f32 {
        self.pace_with(bonus) / self.pace()
    }

    /// Прошло `dt` секунд.
    pub fn tick(&mut self, dt: f32) {
        let stunned = self.has(Effect::Stun);
        let less = |t: f32| if t <= dt + 1e-6 { 0.0 } else { t - dt };
        for t in &mut self.timers {
            t.left = less(t.left);
        }
        (self.cigar, self.beer) = (less(self.cigar), less(self.beer));
        if self.beer == 0. {
            self.beers = 0;
        }
        if let Some(play) = self.play {
            let crossed = |t: f32, at: f32| t < at && t + dt >= at;
            let puff = play.what == Gesture::Cigar && crossed(play.t, PUFF);
            let sip = play.beer_time().is_some_and(|t| crossed(t, SIP));
            if puff || sip {
                if puff {
                    self.cigar = BUZZ + HANGOVER;
                } else {
                    self.beer = BUZZ + HANGOVER;
                    self.beers = self.beers.saturating_add(1);
                }
                // Домик и семечки защищают от чужих подлянок, а это сделал сам.
                self.timers[Effect::Dizzy as usize] = Timer { left: BUZZ + HANGOVER, full: BUZZ + HANGOVER };
            }
            self.play = play.advance(dt);
        }
        (self.rest, self.knock, self.hop) = (less(self.rest), less(self.knock), less(self.hop));
        if stunned && !self.has(Effect::Stun) {
            self.rest = REST;
        }
    }

    // Не теряем вторую подлянку, если срок пришёл во время первой.
    fn trigger(&mut self, due: impl Fn(When) -> bool) -> bool {
        if self.has(Effect::Stun) || self.rest > 0. {
            return false;
        }
        let Some(i) = self.later.iter().position(|l| due(l.2)) else { return false };
        let (e, secs, _) = self.later.remove(i);
        self.add(e, secs)
    }

    /// Шнурки у стрелка — только при готовом оружии, даже если огонь зажали заранее.
    pub fn trip_on_shot(&mut self) -> bool {
        self.trigger(|when| when == When::Step)
    }

    /// Такт раунда: отложенному — сработать, управлению — исказиться. `true` — поскользнулся на отложенном.
    fn step(&mut self, it: &mut Intent, elapsed: f32, dt: f32) -> bool {
        if self.paused {
            self.paused_for += dt;
            *it = Intent::default();
            return false;
        }
        if self.has(Effect::Swap) {
            std::mem::swap(&mut it.action, &mut it.jump);
            std::mem::swap(&mut it.action_held, &mut it.jump_held);
        }
        let first = match self.control {
            Control::Pull => it.tap(),
            Control::Shooter => false,
            Control::Stride => it.mv.x.abs() > 0.3,
            Control::Arrows => it.mv.length() >= 0.6,
            Control::Turn => it.mv.length() >= 0.5,
            _ => it.mv != Vec2::ZERO,
        };
        let active = elapsed - self.paused_for;
        let slipped = self.trigger(|when| match when {
            When::At(t) => active >= t,
            When::Step => first,
        });
        self.gesture_input(it);
        if self.has(Effect::Stun) {
            *it = Intent::default();
        } else {
            if self.hops && it.jump && self.hop == 0. {
                self.hop = HOP;
            }
            if matches!(self.control, Control::Walk | Control::Paintball) {
                it.mv *= self.pace();
            }
            if self.has(Effect::Flip) {
                (it.mv, it.aim) = (-it.mv, -it.aim);
            }
        }
        self.tick(dt);
        slipped
    }

    /// Для отпечатка и передачи по сети. Отложенного и семечек вне матча не бывает.
    pub fn pack(&self) -> [f32; PACKED] {
        let (kind, t) = self.play.map_or((0., 0.), |p| (p.what as u8 as f32 + 1., p.t));
        let tail = [self.rest, self.knock, self.cigar, self.beer, self.beers as f32, kind, t];
        std::array::from_fn(|i| match i {
            i if i >= TIMERS => tail[i - TIMERS],
            _ if i % 2 == 0 => self.timers[i / 2].left,
            _ => self.timers[i / 2].full,
        })
    }
    pub fn unpack(v: [f32; PACKED]) -> Self {
        let what = (v[TIMERS + 5] as u8).checked_sub(1).and_then(|i| {
            if i == Gesture::Fridge as u8 { Some(Gesture::Fridge) } else { Gesture::from_pick(i) }
        });
        Held {
            timers: std::array::from_fn(|i| Timer { left: v[i * 2], full: v[i * 2 + 1] }),
            rest: v[TIMERS], knock: v[TIMERS + 1], cigar: v[TIMERS + 2], beer: v[TIMERS + 3], beers: v[TIMERS + 4] as u8,
            play: what.map(|what| Play { what, t: v[TIMERS + 6] }), ..default()
        }
    }
}

/// Что с кем — по номеру игрока в матче. В подвале то же самое лежит в самих игроках.
#[derive(Resource, Default, Clone)]
pub struct Effects(Vec<Held>);

pub static NONE: Held = Held { timers: [Timer { left: 0.0, full: 0.0 }; Effect::ALL.len()], play: None, cigar: 0., beer: 0., beers: 0, tough: false, control: Control::Walk, paused: false, paused_for: 0., rest: 0.0, knock: 0.0, later: vec![], hops: false, hop: 0. };

impl Effects {
    /// Новый матч или раунд: ни на ком ничего.
    pub fn new(players: usize) -> Self {
        Effects(vec![Held::default(); players])
    }
    /// Пришёл посреди ночи.
    pub fn join(&mut self) {
        self.0.push(Held::default());
    }
    /// У фигур без игрока (толпа, номер `usize::MAX`) — ничего.
    pub fn of(&self, i: usize) -> &Held {
        self.0.get(i).unwrap_or(&NONE)
    }
    pub fn of_mut(&mut self, i: usize) -> Option<&mut Held> {
        self.0.get_mut(i)
    }
    pub fn add(&mut self, i: usize, e: Effect, secs: f32) -> bool {
        self.of_mut(i).is_some_and(|h| h.add(e, secs))
    }
    pub fn has(&self, i: usize, e: Effect) -> bool {
        self.of(i).has(e)
    }
    /// Удар, который не просто вешает эффект: `true` — игрок в домике, бить нечего.
    pub fn guard(&mut self, i: usize) -> bool {
        self.of_mut(i).is_some_and(Held::guard)
    }
    /// До обработки ввода: на этом такте у игрока нет управления по правилам игры.
    pub fn set_paused(&mut self, i: usize, paused: bool) {
        if let Some(h) = self.of_mut(i) {
            h.paused = paused;
        }
    }
    /// Такт для всех. `true` — кто-то поскользнулся.
    pub fn step(&mut self, intents: &mut Intents, elapsed: f32, dt: f32) -> bool {
        let mut slipped = false;
        for (i, h) in self.0.iter_mut().enumerate() {
            let mut it = intents.get(i);
            slipped |= h.step(&mut it, elapsed, dt);
            intents.set(i, it);
        }
        slipped
    }
}

/// Меняет намерения и отнимает время — перед логикой игры.
pub fn apply(
    time: Res<Time>,
    clock: Res<RoundClock>,
    state: Res<State<crate::flow::AppState>>,
    cfg: Res<crate::flow::Config>,
    mut effects: ResMut<Effects>,
    mut intents: ResMut<Intents>,
    mut sfx: MessageWriter<Sfx>,
) {
    if *state.get() != crate::flow::AppState::MiniGame {
        intents.0.fill(Intent::default());
        return;
    }
    // `--effects --game КЛЮЧ`: у каждого свой, раз в пять секунд — следующий
    if cfg.effects && clock.elapsed % 5. < time.delta_secs() {
        for i in 0..effects.0.len() {
            effects.add(i, Effect::ALL[(i + (clock.elapsed / 5.) as usize) % Effect::ALL.len()], 4.);
        }
    }
    if effects.step(&mut intents, clock.elapsed, time.delta_secs()) {
        sfx.write(Sfx::Slip);
    }
}

#[cfg(test)]
mod tests {
    use super::{Effect::*, *};

    fn finish(h: &mut Held, what: Gesture) {
        h.request(Some(what), false);
        for _ in 0..(what.duration() * 60.).ceil() as usize + 1 {
            h.tick(1. / 60.);
        }
    }

    #[test]
    fn gesture_bonuses_are_ranked_but_dizziness_adds() {
        let mut h = Held::default();
        finish(&mut h, Gesture::Cigar);
        finish(&mut h, Gesture::Cigar);
        assert_eq!((h.pace(), h.dizziness()), (1.1, 1));
        finish(&mut h, Gesture::Beer);
        assert!((h.pace() - 1.20).abs() < 1e-6);
        assert_eq!(h.dizziness(), 2);
        h.add(Fast, 2.);
        assert!((h.pace() - 1.35).abs() < 1e-6);
        assert!((h.pace_with(0.35) - 1.525).abs() < 1e-6);
        h.add(Slow, 0.5);
        assert!((h.pace() - 1.35 * SLOW).abs() < 1e-6);
        finish(&mut h, Gesture::Beer);
        assert_eq!((h.pace(), h.dizziness()), (1.15, 2));
        finish(&mut h, Gesture::Beer);
        assert_eq!((h.pace(), h.dizziness()), (1.15, 3));
        // ускорение кончилось, а голова кружится ещё секунду
        h.tick(h.speed_secs());
        assert_eq!((h.pace(), h.speed_secs(), h.dizziness()), (1., 0., 3));
        h.tick(HANGOVER);
        assert_eq!((h.pace(), h.dizziness()), (1., 0));
    }

    #[test]
    fn a_new_gesture_can_replace_the_last_except_at_the_fridge() {
        let mut h = Held::default();
        h.request(Some(Gesture::Wave), false);
        h.tick(Gesture::Wave.duration() - 0.1);
        h.request(Some(Gesture::Shame), false);
        assert_eq!(h.play.unwrap().what, Gesture::Shame);
        h.request(Some(Gesture::Fridge), false);
        h.tick(0.5);
        h.request(Some(Gesture::Cigar), false);
        assert!(h.play.unwrap().fetch());
        h.tick(crate::emote::FETCH);
        h.request(Some(Gesture::Cigar), false);
        h.tick(PUFF);
        assert_eq!((h.pace(), h.dizziness()), (1.1, 1));
    }

    #[test]
    fn loops_stay_in_pose_until_cancelled_and_never_give_a_bonus() {
        for what in [Gesture::Squat, Gesture::Dance] {
            let mut h = Held::default();
            let choose = Intent { gesture: Some(what), ..default() };
            h.gesture_input(&choose);
            for _ in 0..3000 {
                h.tick(0.1);
                let p = h.play.unwrap();
                assert_eq!(p.what, what);
                assert!(p.t < 2. * what.duration());
                if p.t > 0.35 { assert_eq!(p.weight(), 1.); }
            }
            assert_eq!(Held::unpack(h.pack()), h);
            assert!(!h.tough && h.pace() == 1. && h.dizziness() == 0);
            for mut stop in [choose, Intent { mv: Vec2::X, ..default() }, Intent { jump: true, ..default() }, Intent { action: true, ..default() }] {
                let mut copy = h.clone();
                copy.step(&mut stop, 0., 0.016);
                assert!(copy.play.is_none());
            }
            h.request(Some(Gesture::Wave), false);
            assert_eq!(h.play.unwrap().what, Gesture::Wave);
            h.tick(3.);
            assert!(h.play.is_none());
        }
    }

    #[test]
    fn gesture_waits_for_contact_and_can_be_interrupted() {
        let mut h = Held::default();
        h.request(Some(Gesture::Beer), false);
        h.tick(SIP - 0.01);
        assert_eq!(h.pace(), 1.);
        h.add(Stun, 0.5);
        h.tick(3.);
        assert_eq!(h.dizziness(), 0);
        h.add(Safe, 9.);
        h.request(Some(Gesture::Beer), false);
        h.tick(SIP);
        assert_eq!((h.pace(), h.dizziness()), (1.15, 1));
        assert_eq!(Held::unpack(h.pack()), h);
    }

    #[test]
    fn freeze_lasts_one_second() {
        for hz in [30, 60, 120] {
            let mut h = Held::default();
            h.add(Stun, 1.0);
            for frame in 0..=hz {
                let mut it = Intent { mv: Vec2::X, action: true, ..default() };
                h.step(&mut it, frame as f32 / hz as f32, 1.0 / hz as f32);
                assert_eq!(it.action, frame == hz, "{hz} Hz, frame {frame}");
                assert_eq!(it.mv == Vec2::ZERO, frame < hz);
            }
        }
    }

    #[test]
    fn belt_stops_all_bad_seeds_halve_it() {
        let mut h = Held::default();
        h.add(Safe, 5.0);
        for e in Effect::ALL {
            assert_eq!(h.add(e, 1.0), e.info().kind != Kind::Bad, "{e:?}");
        }
        assert!(h.knock > 0.0 && !h.has(Stun) && h.has(Fast));
        let mut h = Held { tough: true, ..default() };
        h.add(Slow, 5.0);
        h.add(Safe, 5.0);
        assert_eq!((h.secs(Slow), h.secs(Safe)), (2.5, 5.0));
    }

    /// Дольший заменяет, не складывается; встал — перевёл дух, и только потом его снова можно уронить.
    #[test]
    fn stun_does_not_pile_up() {
        let mut h = Held::default();
        h.add(Stun, 1.0);
        h.add(Stun, 0.4);
        h.tick(0.5);
        assert_eq!((h.secs(Stun), h.left(Stun)), (0.5, 0.5));
        h.tick(0.5);
        assert!(!h.has(Stun) && !h.add(Stun, 1.0));
        h.tick(REST);
        assert!(h.add(Stun, 1.0));
        h.add(Fast, f32::INFINITY);
        h.tick(100.0);
        assert!(h.has(Fast) && h.left(Fast) == 1.0);
    }

    #[test]
    fn laces_wait_for_motion_and_belt_blocks_delayed_hit() {
        let mut h = Held::default();
        h.add(Safe, 5.0);
        h.later(Stun, 1.0, When::Step);
        h.later(Stun, 1.0, When::At(3.0));
        let mut idle = Intent::default();
        assert!(!h.step(&mut idle, 3.0, 5.0));
        assert!(h.waiting(Stun) && h.later.len() == 1);
        let mut walking = Intent { mv: Vec2::X, ..default() };
        assert!(h.step(&mut walking, 5.0, 0.1));
        assert!(!h.waiting(Stun) && walking.mv == Vec2::ZERO);
    }

    #[test]
    fn blocked_controls_do_not_spend_protection_or_delayed_hits() {
        for delay in [3.65, 12.] {
            let mut fx = Effects::new(2);
            fx.add(0, Flip, 3.);
            fx.add(1, Safe, 5.);
            fx.of_mut(0).unwrap().later(Stun, 1., When::At(3.));
            let input = Intent { mv: Vec2::X, ..default() };
            let mut intents = Intents(vec![input; 2]);
            for i in 0..2 { fx.set_paused(i, true); }
            assert!(!fx.step(&mut intents, delay, delay));
            assert_eq!(intents.get(0).mv, Vec2::ZERO);
            assert_eq!(fx.of(0).secs(Flip), 3.);
            assert_eq!(fx.of(1).secs(Safe), 5.);
            fx.set_paused(0, false);
            intents.set(0, input);
            assert!(!fx.step(&mut intents, delay + 0.1, 0.1));
            assert_eq!(intents.get(0).mv, -Vec2::X);
            assert!(fx.step(&mut intents, delay + 3.1, 0.1));
        }
    }

    #[test]
    fn any_button_pulls_and_running_does_not() {
        let mut h = Held { control: Control::Pull, ..default() };
        h.later(Stun, 1., When::Step);
        h.add(Swap, 5.);
        let mut wrong = Intent { mv: Vec2::Y, ..default() };
        assert!(!h.step(&mut wrong, 0., 0.1));
        let mut pull = Intent { jump: true, ..default() };
        assert!(h.step(&mut pull, 0.1, 0.1));
        assert!(!pull.tap());
    }

    #[test]
    fn speed_items_leave_steering_and_analog_thresholds_alone() {
        for (effect, pace) in [(Fast, 1.25), (Slow, 0.7)] {
            for control in [Control::Stride, Control::Flight, Control::Drive, Control::Pull] {
                let mut h = Held { control, ..default() };
                h.add(effect, 5.);
                let mut it = Intent { mv: Vec2::new(0.31, 0.75), ..default() };
                h.step(&mut it, 0., 0.1);
                assert_eq!(it.mv.x, 0.31);
                assert_eq!(it.mv.y, 0.75);
                assert_eq!(h.item_pace(), pace);
            }
        }
    }

    #[test]
    fn swap_and_slow_expire_together() {
        let mut h = Held::default();
        h.add(Slow, 2.5);
        h.add(Swap, 2.5);
        let input = Intent { mv: Vec2::X, action: true, action_held: true, ..default() };
        let mut it = input;
        h.step(&mut it, 0.0, 2.5);
        assert!(it.jump && it.jump_held && !it.action && !it.action_held);
        assert_eq!(it.mv, Vec2::X * SLOW);
        it = input;
        h.step(&mut it, 2.5, 0.1);
        assert!(it.action && it.action_held && !it.jump && !it.jump_held);
        assert_eq!(it.mv, Vec2::X);
    }

    #[test]
    fn packs_whole() {
        let mut h = Held::default();
        h.add(Safe, 5.0);
        h.add(Stun, 1.0);
        h.tick(0.3);
        assert_eq!(Held::unpack(h.pack()), h);
        assert!(Effect::ALL.iter().enumerate().all(|(k, e)| *e as usize == k && e.info().word.chars().count() <= 10));
    }

    /// Свой таймер эффекта в мини-игре — это ещё одни звёзды, ещё одно «сколько осталось» и пояс, который не спас.
    #[test]
    fn minigames_use_effect_registry() {
        const ROOTS: [&str; 8] = ["stun", "froz", "immun", "invul", "exposed", "reveal", "down_until", "trip"];
        // Список только сокращается: тест упал — переводи игру на `Effects`, а не дописывай её сюда.
        // Толпа «Двойников» — не игроки; остальные игры плоские и ждут переноса.
        const OLD: [&str; 3] = ["dvoyniki.rs down_until", "shashlyk.rs immune", "stometrovka.rs trip"];
        let mut own = vec![];
        for e in std::fs::read_dir("src/minigames").unwrap() {
            let p = e.unwrap().path();
            let file = p.file_name().unwrap().to_string_lossy().into_owned();
            // `*_view.rs` — только картинка
            if !file.ends_with(".rs") || file.ends_with("_view.rs") {
                continue;
            }
            for l in std::fs::read_to_string(&p).unwrap().lines() {
                let Some((name, "f32,")) = l.trim().split_once(": ") else { continue };
                let name = name.rsplit(' ').next().unwrap();
                if ROOTS.iter().any(|r| name.starts_with(r)) {
                    own.push(format!("{file} {name}"));
                }
            }
        }
        own.sort();
        assert_eq!(own, OLD, "своих таймеров эффектов не заводим: effects.add(i, Effect::Stun, secs), список — src/effects.rs; в OLD не дописывать");
    }
}
