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
    /// Гипноз: «рывок» и «толкнуть» поменялись.
    Swap,
    /// Всем видно, кто это. На управление не влияет.
    Marked,
    Fast,
    /// Ничего плохое не берёт.
    Safe,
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
    pub const ALL: [Self; 7] = [Self::Stun, Self::Slow, Self::Flip, Self::Swap, Self::Marked, Self::Fast, Self::Safe];

    pub fn info(self) -> Info {
        let (word, kind, on, off) = match self {
            Self::Stun => ("стан", Kind::Bad, Sfx::Thud, Sfx::Jump),
            Self::Slow => ("медленно", Kind::Bad, Sfx::Thud, Sfx::Whoosh),
            Self::Flip => ("наоборот", Kind::Bad, Sfx::Honk, Sfx::Cap),
            Self::Swap => ("кнопки", Kind::Bad, Sfx::Hiss, Sfx::Click),
            Self::Marked => ("засекли", Kind::Bad, Sfx::Bark, Sfx::Click),
            Self::Fast => ("быстро", Kind::Good, Sfx::Whoosh, Sfx::Pant),
            Self::Safe => ("в домике", Kind::Guard, Sfx::Cap, Sfx::Click),
        };
        Info { word, kind, on, off }
    }
}

pub const SLOW: f32 = 0.7;
const FAST: f32 = 1.25;
/// Передышка после стана: новый не берёт, иначе из толкучки не встать.
const REST: f32 = 0.6;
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

/// Что сейчас с одним чушпаном.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    timers: [Timer; 7],
    /// Семечки: беда вдвое короче.
    pub tough: bool,
    rest: f32,
    /// Домик только что выдержал удар: столько ещё дрожит.
    pub knock: f32,
    later: Vec<(Effect, f32, When)>,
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
    pub fn waiting(&self, e: Effect) -> bool {
        self.later.iter().any(|l| l.0 == e)
    }
    pub fn clear(&mut self, e: Effect) {
        self.timers[e as usize] = Timer::default();
    }
    /// Во сколько раз он быстрее обычного.
    pub fn pace(&self) -> f32 {
        (if self.has(Effect::Fast) { FAST } else { 1.0 }) * (if self.has(Effect::Slow) { SLOW } else { 1.0 })
    }

    /// Прошло `dt` секунд.
    pub fn tick(&mut self, dt: f32) {
        let stunned = self.has(Effect::Stun);
        let less = |t: f32| if t <= dt + 1e-6 { 0.0 } else { t - dt };
        for t in &mut self.timers {
            t.left = less(t.left);
        }
        (self.rest, self.knock) = (less(self.rest), less(self.knock));
        if stunned && !self.has(Effect::Stun) {
            self.rest = REST;
        }
    }

    /// Такт раунда: отложенному — сработать, управлению — исказиться. `true` — поскользнулся на отложенном.
    fn step(&mut self, it: &mut Intent, elapsed: f32, dt: f32) -> bool {
        let (walks, ready) = (it.mv != Vec2::ZERO && !self.has(Effect::Stun), self.rest <= 0.0);
        let (due, wait) = std::mem::take(&mut self.later).into_iter().partition(|l| ready && match l.2 {
            When::At(t) => elapsed >= t,
            When::Step => walks,
        });
        self.later = wait;
        let due: Vec<_> = due;
        let slipped = due.into_iter().fold(false, |s, (e, secs, _)| self.add(e, secs) | s);
        if self.has(Effect::Stun) {
            *it = Intent::default();
        } else {
            it.mv *= self.pace();
            if self.has(Effect::Flip) {
                (it.mv, it.aim) = (-it.mv, -it.aim);
            }
            if self.has(Effect::Swap) {
                std::mem::swap(&mut it.action, &mut it.alt);
                std::mem::swap(&mut it.action_held, &mut it.alt_held);
            }
        }
        self.tick(dt);
        slipped
    }

    /// Для отпечатка и передачи по сети. Отложенного и семечек вне матча не бывает.
    pub fn pack(&self) -> [f32; 16] {
        std::array::from_fn(|i| match i {
            14 => self.rest,
            15 => self.knock,
            _ if i % 2 == 0 => self.timers[i / 2].left,
            _ => self.timers[i / 2].full,
        })
    }
    pub fn unpack(v: [f32; 16]) -> Self {
        Held { timers: std::array::from_fn(|i| Timer { left: v[i * 2], full: v[i * 2 + 1] }), rest: v[14], knock: v[15], ..default() }
    }
}

/// Что с кем — по номеру игрока в матче. В подвале то же самое лежит в самих игроках.
#[derive(Resource, Default, Clone)]
pub struct Effects(Vec<Held>);

pub static NONE: Held = Held { timers: [Timer { left: 0.0, full: 0.0 }; 7], tough: false, rest: 0.0, knock: 0.0, later: vec![] };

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
    fn swap_and_slow_expire_together() {
        let mut h = Held::default();
        h.add(Slow, 2.5);
        h.add(Swap, 2.5);
        let input = Intent { mv: Vec2::X, action: true, action_held: true, ..default() };
        let mut it = input;
        h.step(&mut it, 0.0, 2.5);
        assert!(it.alt && it.alt_held && !it.action && !it.action_held);
        assert_eq!(it.mv, Vec2::X * SLOW);
        it = input;
        h.step(&mut it, 2.5, 0.1);
        assert!(it.action && it.action_held && !it.alt && !it.alt_held);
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
