//! Стволы «Стрелки»: урон, темп, магазин, разлёт, перезарядка и запасной пистолет.
//! Третьим — нож: левая кнопка режет, правая бьёт с замахом. Только логика: движения лап — в `tricks.rs`.
use super::balkon::view::lift;
use crate::{common::*, net::proto::{R, W}};
use bevy::prelude::*;

/// Смена ствола: половину времени убирает один, половину достаёт другой.
pub(crate) const SWAP: f32 = 0.56;
/// Пустой магазин меняет сам, чуть погодя: видно, что щёлкнул вхолостую.
const DRY: f32 = 0.18;
/// Очередь раскачивает ствол до `HOT`; отпустил — за секунду успокаивается на столько.
const COOL: f32 = 3.2;
const HOT: f32 = 2.;
/// Тяжёлый удар ножом: такой номер в `Arms::cut`, столько секунд до следующего.
pub(crate) const STAB: u8 = 2;
const STAB_EVERY: f32 = 0.85;

pub(crate) struct Make {
    /// Секунд между выстрелами: держишь — стреляет дальше.
    pub every: f32,
    pub mag: u8,
    /// Сколько жизней снимает в туловище; в голову — на одну больше.
    pub hurt: u8,
    /// Разлёт с бедра и в прицеле, рад; сколько добавляет выстрел (1 — вдвое шире).
    loose: f32,
    tight: f32,
    kick: f32,
    /// Перезарядка: ещё есть чем стрелять — и с пустого, с затвором.
    reload: [f32; 2],
}

pub(crate) fn make(gun: Weapon) -> &'static Make {
    match gun {
        Weapon::Ak => &Make { every: 0.115, mag: 30, hurt: 1, loose: 0.03, tight: 0.007, kick: 0.16, reload: [1.6, 1.9] },
        Weapon::Pistol => &Make { every: 0.3, mag: 8, hurt: 1, loose: 0.018, tight: 0.006, kick: 0.3, reload: [1.15, 1.3] },
        Weapon::Rifle => &Make { every: 0.9, mag: 10, hurt: 2, loose: 0.12, tight: 0., kick: 1., reload: [1.9, 2.3] },
        Weapon::Knife => &Make { every: 0.45, mag: 0, hurt: 2, loose: 0., tight: 0., kick: 0., reload: [0.; 2] },
    }
}

/// Перезарядка: сколько уже идёт, с пустого ли, которая по счёту — от неё зависит трюк.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Load {
    pub t: f32,
    pub dry: bool,
    pub n: u32,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Arms {
    pub main: Weapon,
    /// Что в лапах: 0 — основной, 1 — пистолет, 2 — нож; `want` — что достаёт, `last` — что убрал.
    pub hand: u8,
    pub want: u8,
    last: u8,
    /// Идущий удар ножом: который и сколько уже секунд.
    pub cut: Option<(u8, f32)>,
    /// Осталось: в основном и в запасном.
    ammo: [u8; 2],
    cd: f32,
    pub load: Option<Load>,
    loads: u32,
    /// Сколько осталось до конца смены, 0..`SWAP`.
    pub swap: f32,
    /// Насколько поднят к глазу, 0..1.
    pub ads: f32,
    heat: f32,
    shots: u32,
    /// Сколько раз просил покрутить то, что в лапах: сам трюк — дело экрана (`tricks::Flair`).
    pub shows: u32,
}

impl Default for Arms {
    fn default() -> Self {
        Self::new(Weapon::Ak)
    }
}

impl Arms {
    /// Пистолет и нож есть у всех: с ними в лапах — значит, основной калаш.
    pub fn new(gun: Weapon) -> Self {
        let (main, hand) = match gun {
            Weapon::Pistol => (Weapon::Ak, 1),
            Weapon::Knife => (Weapon::Ak, 2),
            _ => (gun, 0),
        };
        Self { main, hand, want: hand, last: 0, cut: None, ammo: [make(main).mag, make(Weapon::Pistol).mag], cd: 0.4, load: None, loads: 0, swap: 0., ads: 0., heat: 0., shots: 0, shows: 0 }
    }
    /// Взял со стенда (или поднял вновь): этот в лапах, магазины полные, остальное своё.
    pub fn take(&mut self, gun: Weapon) {
        let main = if matches!(gun, Weapon::Ak | Weapon::Rifle) { gun } else { self.main };
        let hand = Self::new(gun).hand;
        *self = Self { hand, want: hand, ..Self::new(main) };
    }
    /// Поднял с земли: в магазине столько, сколько в нём оставили («Не глуши»).
    pub fn loaded(gun: Weapon, left: u8) -> Self {
        let mut arms = Self::new(gun);
        arms.ammo[(gun == Weapon::Pistol) as usize] = left;
        arms
    }
    /// Снимок для новичка в подвале.
    pub fn save(&self, w: &mut W) {
        w.u8(self.main as u8).u8(self.hand).u8(self.want).u8(self.last).u8(self.ammo[0]).u8(self.ammo[1]).u32(self.loads).u32(self.shots).u32(self.shows);
        w.f32(self.cd).f32(self.swap).f32(self.ads).f32(self.heat);
        w.bool(self.cut.is_some()).bool(self.load.is_some());
        if let Some((kind, t)) = self.cut {
            w.u8(kind).f32(t);
        }
        if let Some(l) = self.load {
            w.f32(l.t).bool(l.dry).u32(l.n);
        }
    }
    pub fn load(r: &mut R) -> Option<Self> {
        let main = *Weapon::ALL.get(r.u8()? as usize)?;
        let mut hand = || r.u8().filter(|h| *h < 3);
        let (hand, want, last) = (hand()?, hand()?, hand()?);
        let (ammo, loads, shots, shows) = ([r.u8()?, r.u8()?], r.u32()?, r.u32()?, r.u32()?);
        let (cd, swap, ads, heat) = (r.f32()?, r.f32()?, r.f32()?, r.f32()?);
        let (cut, load) = (r.bool()?, r.bool()?);
        let cut = if cut { Some((r.u8()?, r.f32()?)) } else { None };
        let load = if load { Some(Load { t: r.f32()?, dry: r.bool()?, n: r.u32()? }) } else { None };
        Some(Self { main, hand, want, last, cut, ammo, cd, load, loads, swap, ads, heat, shots, shows })
    }
    fn slots(&self) -> [Weapon; 3] {
        [self.main, Weapon::Pistol, Weapon::Knife]
    }
    pub fn inventory(&self, own: u8) -> [Option<Weapon>; 3] {
        let slots = self.slots();
        std::array::from_fn(|i| (own & (1 << i) != 0).then_some(slots[i]))
    }
    pub fn gun(&self) -> Weapon {
        self.slots()[self.hand as usize]
    }
    pub fn side(&self) -> bool {
        self.hand == 1
    }
    /// Сколько жизней снимает нынешний выстрел или удар в туловище.
    pub fn hurt(&self) -> u8 {
        make(self.gun()).hurt + self.cut.is_some_and(|c| c.0 == STAB) as u8
    }
    pub fn left(&self) -> u8 {
        // нож не кончается
        self.ammo.get(self.hand as usize).copied().unwrap_or(1)
    }
    /// Не перезаряжает и не меняет ствол.
    pub fn idle(&self) -> bool {
        self.load.is_none() && self.swap <= 0.
    }
    /// Перезарядка и её доля, 0..1.
    pub fn loading(&self) -> Option<(Load, f32)> {
        self.load.map(|l| (l, l.t / make(self.gun()).reload[l.dry as usize]))
    }

    /// Автоматические действия отправляем как обычный ввод. Решение принимает только владелец.
    pub fn assist(&self, it: &mut Intent, options: &crate::settings::Settings, own: u8, scroll: f32) {
        use crate::settings::Opt;
        if it.main || it.side || it.knife || it.reload || self.swap > 0. {
            return;
        }
        if scroll != 0. && options.on(Opt::Wheel) {
            let delta = if scroll > 0. { 2 } else { 1 };
            if let Some(slot) = (1..3).map(|n| (self.hand + n * delta) % 3).find(|i| own & (1 << i) != 0) {
                (it.main, it.side, it.knife) = (slot == 0, slot == 1, slot == 2);
            }
        } else if self.left() == 0 && self.idle() {
            let other = 1 - self.hand;
            if options.on(Opt::Switch) && own & (1 << other) != 0 && self.ammo[other as usize] > 0 {
                (it.main, it.side) = (other == 0, other == 1);
            } else if options.on(Opt::Reload) && self.cd <= 0. {
                it.reload = true;
            }
        }
    }

    /// Такт. `free` — ствол не опущен на бегу: можно стрелять и целиться; `cue` — щёлкнул раньше, чем поднял. true — выстрелил.
    #[cfg(test)]
    pub fn step(&mut self, it: &Intent, cue: bool, free: bool, dt: f32) -> bool {
        self.tick(it, cue, free, dt, true)
    }

    pub fn tick(&mut self, it: &Intent, cue: bool, free: bool, dt: f32, bot: bool) -> bool {
        // остывает, только когда не стреляет: между пулями одной очереди не успеть
        if self.cd <= 0. {
            self.heat = (self.heat - COOL * dt).max(0.);
        }
        self.cd = (self.cd - dt).max(0.);
        if let Some((_, t)) = &mut self.cut {
            *t += dt;
            if *t >= STAB_EVERY {
                self.cut = None;
            }
        }
        self.shows = self.shows.wrapping_add(it.show as u32);
        // обе сразу (Q) — тот, что не в лапах; из ножа — тот, что был до него
        let ask = match (it.knife, it.main, it.side) {
            (true, ..) => Some(2),
            (_, true, true) => Some(if self.hand == 2 { self.last } else { 1 - self.hand }),
            (_, true, _) => Some(0),
            (_, _, true) => Some(1),
            _ => None,
        };
        if self.swap > 0. {
            let was = self.swap;
            self.swap = (was - dt).max(0.);
            if was > SWAP * 0.5 && self.swap <= SWAP * 0.5 {
                (self.last, self.hand) = (self.hand, self.want);
                (self.cd, self.heat) = (0., 0.);
            }
        } else if let Some(to) = ask.filter(|&to| to != self.hand) {
            (self.want, self.swap, self.load, self.cut) = (to, SWAP, None, None);
        }
        let m = make(self.gun());
        if let Some(l) = &mut self.load {
            l.t += dt;
            if l.t >= m.reload[l.dry as usize] {
                self.ammo[self.hand as usize] = m.mag;
                self.load = None;
            }
        }
        let (idle, left, gun) = (self.idle(), self.left(), self.gun());
        if gun == Weapon::Knife {
            self.ads = 0.;
            let stab = it.ads;
            if !idle || !free || self.cd > 0. || !(stab || it.action || it.action_held || cue) {
                return false;
            }
            self.shots = self.shots.wrapping_add(1);
            // лёгкие — по очереди туда и обратно
            let kind = if stab { STAB } else { (self.cut.map_or(1, |c| c.0) == 0) as u8 };
            self.cut = Some((kind, 0.));
            self.cd = if stab { STAB_EVERY } else { m.every };
            return true;
        }
        lift(&mut self.ads, idle && free && it.ads, gun, dt);
        if idle && left < m.mag && (it.reload || bot && left == 0 && self.cd <= 0.) {
            self.loads += 1;
            self.load = Some(Load { t: 0., dry: left == 0, n: self.loads });
            return false;
        }
        if !idle || !free || self.cd > 0. || left == 0 || !(it.action || it.action_held || cue) {
            return false;
        }
        self.ammo[self.hand as usize] -= 1;
        self.cd = m.every + if left == 1 { DRY } else { 0. };
        self.shots = self.shots.wrapping_add(1);
        true
    }

    /// Насколько сейчас разлетается, рад. `shaky` — во сколько раз хуже на ходу и на лету.
    pub fn wide(&self, shaky: f32) -> f32 {
        let m = make(self.gun());
        (m.loose + (m.tight - m.loose) * self.ads) * (shaky + self.heat)
    }

    /// Куда ушла бы следующая пуля при нынешнем разбросе. Без расхода патрона.
    pub fn next_offset(&self, shaky: f32) -> Vec2 {
        self.offset(self.shots.wrapping_add(1), shaky)
    }

    fn offset(&self, shot: u32, shaky: f32) -> Vec2 {
        let n = shot as f32;
        Vec2::new((n * 2.4).cos_x(), (n * 2.4).sin_x()) * self.wide(shaky) * (n * 0.618_034).fract().sqrt()
    }

    pub fn ready(&self) -> bool {
        self.idle() && self.left() > 0 && self.cd <= 0.
    }

    /// На сколько уводит этот выстрел: вбок и вверх, рад. Без жребия: у всех клиентов и в предсказании — одинаково.
    /// Звать после выстрела: он же и раскачивает ствол.
    pub fn spread(&mut self, shaky: f32) -> Vec2 {
        let offset = self.offset(self.shots, shaky);
        self.heat = (self.heat + make(self.gun()).kick).min(HOT);
        offset
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1. / 60.;

    #[test]
    fn assist_uses_regular_input_and_respects_manual_reload() {
        use crate::settings::{Opt, Settings};
        let mut prefs = Settings::default();
        let mut arms = Arms::new(Weapon::Ak);
        arms.ammo[0] = 0;
        arms.cd = 0.;
        let input = |prefs: &Settings, scroll| {
            let mut it = Intent::default();
            arms.assist(&mut it, prefs, 7, scroll);
            it
        };
        assert!(input(&prefs, 0.).reload);
        prefs.change(Opt::Reload, 0);
        assert!(!input(&prefs, 0.).reload);
        prefs.change(Opt::Switch, 1);
        assert!(input(&prefs, 0.).side);
        prefs.change(Opt::Wheel, 1);
        assert!(input(&prefs, 1.).knife);
        arms.tick(&Intent::default(), false, true, DT, false);
        assert!(arms.load.is_none());
        arms.tick(&Intent { reload: true, ..default() }, false, true, DT, false);
        assert!(arms.load.is_some());
    }

    /// Держишь — стреляет в темпе, магазин кончается и меняется сам; смена бросает перезарядку, на бегу ствол молчит.
    #[test]
    fn shoots_reloads_and_swaps() {
        let fire = Intent { action_held: true, ..default() };
        let wait = |a: &mut Arms, secs: f32| (0..(secs / DT) as usize + 3).for_each(|_| assert!(!a.step(&default(), false, true, DT)));
        for gun in [Weapon::Ak, Weapon::Rifle] {
            let (mut a, m) = (Arms::new(gun), make(gun));
            // темп в тактах: дробный округляется вверх
            let every = (m.every / DT).ceil() as usize + 1;
            let shots = (0..60 + every * m.mag as usize).filter(|_| a.step(&fire, false, true, DT)).count();
            assert!(shots == m.mag as usize && a.load.is_some_and(|l| l.dry), "{gun:?}: {shots} из {}", m.mag);
            wait(&mut a, m.reload[1]);
            assert!(a.left() == m.mag && a.idle());
            // не пустой меняют по кнопке и быстрее
            assert!(a.step(&fire, false, true, 1.));
            a.step(&Intent { reload: true, ..default() }, false, true, DT);
            assert!(!a.load.unwrap().dry && m.reload[0] < m.reload[1]);
            // смена: перезарядка брошена, пистолет в лапах полный
            a.step(&Intent { side: true, ..default() }, false, true, DT);
            assert!(a.load.is_none() && a.gun() == gun);
            wait(&mut a, SWAP);
            assert!(a.gun() == Weapon::Pistol && a.left() == make(Weapon::Pistol).mag);
            assert!(!a.step(&fire, true, false, DT) && a.step(&fire, true, true, DT));
        }
        // 2 — пистолет, 1 — основной; который в лапах, тот и остаётся, а обе сразу — всегда другой
        let mut a = Arms::new(Weapon::Pistol);
        for (main, side, gun) in [(false, true, Weapon::Pistol), (true, false, Weapon::Ak), (true, false, Weapon::Ak), (true, true, Weapon::Pistol), (true, true, Weapon::Ak)] {
            let was = a.gun();
            a.step(&Intent { main, side, ..default() }, false, true, DT);
            assert_eq!(a.idle(), was == gun);
            wait(&mut a, SWAP);
            assert_eq!(a.gun(), gun);
        }
    }

    /// Нож на 3: режет по очереди туда-сюда, правой — тяжёлый, Q возвращает то, что было.
    #[test]
    fn knife_cuts_and_goes_back() {
        let mut a = Arms::new(Weapon::Ak);
        let go = |a: &mut Arms, it: Intent| {
            let hit = a.step(&it, false, true, DT);
            (0..60).for_each(|_| assert!(!a.step(&default(), false, true, DT)));
            hit
        };
        go(&mut a, Intent { side: true, ..default() });
        go(&mut a, Intent { knife: true, ..default() });
        assert!(a.gun() == Weapon::Knife && a.left() > 0 && a.load.is_none());
        let fire = Intent { action_held: true, ..default() };
        let mut kinds = vec![];
        for _ in 0..90 {
            if a.step(&fire, false, true, DT) {
                kinds.push(a.cut.unwrap().0);
            }
        }
        assert!(kinds.len() >= 3 && kinds.windows(2).all(|w| w[0] != w[1]), "{kinds:?}");
        go(&mut a, default());
        assert!(a.step(&Intent { ads: true, ..default() }, false, true, DT) && a.cut.unwrap().0 == STAB && a.hurt() == 3);
        go(&mut a, default());
        go(&mut a, Intent { main: true, side: true, ..default() });
        assert_eq!(a.gun(), Weapon::Pistol);
    }

    /// Просьбы покрутить оружие считает игра, и вошедший посреди матча получает тот же счёт.
    #[test]
    fn shows_survive_a_snapshot() {
        let mut a = Arms::new(Weapon::Ak);
        for show in [true, true, false, true] {
            a.step(&Intent { show, ..default() }, false, true, DT);
        }
        let mut w = W::default();
        a.save(&mut w);
        let r = &mut R(&w.0);
        assert_eq!((a.shows, Arms::load(r).unwrap().shows, r.0.len()), (3, 3, 0));
    }

    #[test]
    fn preview_is_the_actual_next_shot() {
        let mut gun = Arms::new(Weapon::Ak);
        for _ in 0..12 {
            let preview = gun.next_offset(1.4);
            gun.shots += 1;
            assert_eq!(preview, gun.spread(1.4));
        }
    }

    /// Длинная очередь разлетается шире короткой, пауза её успокаивает, в прицеле кучнее, снайперка в оптике бьёт точно.
    #[test]
    fn long_bursts_spread() {
        let fire = Intent { action_held: true, ..default() };
        let burst = |a: &mut Arms, it: &Intent, n: usize| {
            for _ in 0..n {
                while !a.step(it, false, true, DT) {}
                a.spread(1.);
            }
        };
        let mut a = Arms::new(Weapon::Ak);
        let calm = a.wide(1.);
        burst(&mut a, &fire, 3);
        let short = a.wide(1.);
        burst(&mut a, &fire, 15);
        let long = a.wide(1.);
        assert!(short < calm * 1.6 && long > calm * 2.5, "{calm} {short} {long}");
        (0..60).for_each(|_| assert!(!a.step(&default(), false, true, DT)));
        assert_eq!(a.wide(1.), calm);
        for gun in Weapon::GUNS {
            let mut a = Arms::new(gun);
            let hip = a.wide(1.);
            (0..60).for_each(|_| assert!(!a.step(&Intent { ads: true, ..default() }, false, true, DT)));
            assert!(a.wide(1.) < hip * 0.5);
            if gun == Weapon::Rifle {
                assert!(a.wide(1.) < 1e-6);
            }
        }
    }
}
