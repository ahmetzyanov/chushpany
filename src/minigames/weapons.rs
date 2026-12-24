//! Стволы «Пейнтбола»: урон, темп, магазин, разлёт, перезарядка и запасной пистолет.
//! Только логика: движения лап — в `tricks.rs`.
use super::balkon::view::lift;
use crate::common::*;
use bevy::prelude::*;

/// Смена ствола: половину времени убирает один, половину достаёт другой.
pub(super) const SWAP: f32 = 0.56;
/// Пустой магазин меняет сам, чуть погодя: видно, что щёлкнул вхолостую.
const DRY: f32 = 0.18;
/// Очередь раскачивает ствол до `HOT`; отпустил — за секунду успокаивается на столько.
const COOL: f32 = 3.2;
const HOT: f32 = 2.;

pub(super) struct Make {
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

pub(super) fn make(gun: Weapon) -> &'static Make {
    match gun {
        Weapon::Ak => &Make { every: 0.115, mag: 30, hurt: 1, loose: 0.03, tight: 0.007, kick: 0.16, reload: [1.6, 1.9] },
        Weapon::Pistol => &Make { every: 0.3, mag: 8, hurt: 1, loose: 0.018, tight: 0.006, kick: 0.3, reload: [1.15, 1.3] },
        Weapon::Rifle => &Make { every: 0.9, mag: 10, hurt: 2, loose: 0.12, tight: 0., kick: 1., reload: [1.9, 2.3] },
    }
}

/// Перезарядка: сколько уже идёт, с пустого ли, которая по счёту — от неё зависит трюк.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Load {
    pub t: f32,
    pub dry: bool,
    pub n: u32,
}

#[derive(Clone)]
pub(super) struct Arms {
    pub main: Weapon,
    /// В лапах запасной пистолет.
    side: bool,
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
}

impl Default for Arms {
    fn default() -> Self {
        Self::new(Weapon::Ak)
    }
}

impl Arms {
    /// Пистолет есть у всех: с ним в лапах — значит, основной калаш.
    pub fn new(gun: Weapon) -> Self {
        let side = gun == Weapon::Pistol;
        let main = if side { Weapon::Ak } else { gun };
        Self { main, side, ammo: [make(main).mag, make(Weapon::Pistol).mag], cd: 0.4, load: None, loads: 0, swap: 0., ads: 0., heat: 0., shots: 0 }
    }
    pub fn gun(&self) -> Weapon {
        if self.side { Weapon::Pistol } else { self.main }
    }
    pub fn side(&self) -> bool {
        self.side
    }
    pub fn left(&self) -> u8 {
        self.ammo[self.side as usize]
    }
    /// Не перезаряжает и не меняет ствол.
    pub fn idle(&self) -> bool {
        self.load.is_none() && self.swap <= 0.
    }
    /// Перезарядка и её доля, 0..1.
    pub fn loading(&self) -> Option<(Load, f32)> {
        self.load.map(|l| (l, l.t / make(self.gun()).reload[l.dry as usize]))
    }

    /// Такт. `free` — ствол не опущен на бегу: можно стрелять и целиться; `cue` — щёлкнул раньше, чем поднял. true — выстрелил.
    pub fn step(&mut self, it: &Intent, cue: bool, free: bool, dt: f32) -> bool {
        // остывает, только когда не стреляет: между пулями одной очереди не успеть
        if self.cd <= 0. {
            self.heat = (self.heat - COOL * dt).max(0.);
        }
        self.cd = (self.cd - dt).max(0.);
        if self.swap > 0. {
            let was = self.swap;
            self.swap = (was - dt).max(0.);
            if was > SWAP * 0.5 && self.swap <= SWAP * 0.5 {
                self.side = !self.side;
                (self.cd, self.heat) = (0., 0.);
            }
        } else if if self.side { it.main } else { it.side } {
            (self.swap, self.load) = (SWAP, None);
        }
        let m = make(self.gun());
        if let Some(l) = &mut self.load {
            l.t += dt;
            if l.t >= m.reload[l.dry as usize] {
                self.ammo[self.side as usize] = m.mag;
                self.load = None;
            }
        }
        let (idle, left, gun) = (self.idle(), self.left(), self.gun());
        lift(&mut self.ads, idle && free && it.ads, gun, dt);
        if idle && left < m.mag && (it.reload || left == 0 && self.cd <= 0.) {
            self.loads += 1;
            self.load = Some(Load { t: 0., dry: left == 0, n: self.loads });
            return false;
        }
        if !idle || !free || self.cd > 0. || left == 0 || !(it.action || it.action_held || cue) {
            return false;
        }
        self.ammo[self.side as usize] -= 1;
        self.cd = m.every + if left == 1 { DRY } else { 0. };
        self.shots = self.shots.wrapping_add(1);
        true
    }

    /// Насколько сейчас разлетается, рад. `shaky` — во сколько раз хуже на ходу и на лету.
    pub fn wide(&self, shaky: f32) -> f32 {
        let m = make(self.gun());
        (m.loose + (m.tight - m.loose) * self.ads) * (shaky + self.heat)
    }

    /// На сколько уводит этот выстрел: вбок и вверх, рад. Без жребия: у всех клиентов и в предсказании — одинаково.
    /// Звать после выстрела: он же и раскачивает ствол.
    pub fn spread(&mut self, shaky: f32) -> Vec2 {
        let (r, n) = (self.wide(shaky), self.shots as f32);
        self.heat = (self.heat + make(self.gun()).kick).min(HOT);
        Vec2::new((n * 2.4).cos_x(), (n * 2.4).sin_x()) * r * (n * 0.618_034).fract().sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1. / 60.;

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
        for gun in Weapon::ALL {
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
