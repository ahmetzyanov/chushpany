//! Игровой автомат: монета, три барабана и надежда. Изредка встречается у дороги (`neglushi_sites.rs`).
use super::crew::{At, Thing};
use super::*;

/// Сколько крутится, с; барабаны встают по одному.
pub(super) const SPIN: f32 = 2.4;
/// Картинки на барабане.
pub(super) const SEVEN: u8 = 0;
pub(super) const COIN: u8 = 1;
pub(super) const AMMO: u8 = 3;
pub(super) const FACES: u8 = 6;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) struct Slot {
    /// Сколько ещё крутиться; ноль — стоит.
    pub t: f32,
    pub reels: [u8; 3],
    who: u8,
}

/// Что выпало: сколько монет и какая вещь.
pub(super) fn prize(r: [u8; 3]) -> (u8, Option<Ware>) {
    let coins = r.iter().filter(|&&x| x == COIN).count();
    if r[0] != r[1] || r[1] != r[2] {
        return (if coins == 2 { 2 } else { 0 }, None);
    }
    match r[0] {
        SEVEN => (20, None),
        COIN => (10, None),
        2 => (0, Some(Ware::Can(1.))),
        3 => (0, Some(Ware::Ammo)),
        4 => (0, Some(Ware::Wheel(Tyre::Whole))),
        _ => (0, Some(Ware::Gun(Weapon::Ak, 30))),
    }
}

/// Три барабана. Шансы — здесь: монетами в среднем возвращается чуть меньше, чем взято, остальное — вещами.
fn roll(rng: &mut GameRng) -> [u8; 3] {
    let mut p = rng.f();
    for (face, odds) in [(SEVEN, 0.015), (COIN, 0.04), (2, 0.045), (3, 0.045), (4, 0.03), (5, 0.02)] {
        p -= odds;
        if p < 0. {
            return [face; 3];
        }
    }
    if p < 0.1 {
        let mut r = [COIN; 3];
        r[rng.int(0, 3) as usize] = if rng.chance(0.5) { SEVEN } else { 2 };
        return r;
    }
    // мимо: лишь бы не сошлось само
    loop {
        let r = std::array::from_fn(|_| rng.int(0, FACES as i32) as u8);
        if prize(r) == (0, None) {
            return r;
        }
    }
}

impl Run {
    /// Монета в щель, рычаг вниз. Что выпадет, решит `spin_slots`.
    pub(super) fn pull(&mut self, i: usize, k: u8) {
        let s = &mut self.slots[k as usize];
        if s.t > 0. || self.crew[i].coins == 0 {
            return self.say(Fx::Slip(i as u8));
        }
        self.crew[i].coins -= 1;
        (s.t, s.who) = (SPIN, i as u8);
        self.say(Fx::Spin(k));
    }

    pub(super) fn spin_slots(&mut self, rng: &mut GameRng, dt: f32) {
        for k in 0..self.slots.len() {
            let s = &mut self.slots[k];
            if s.t <= 0. {
                continue;
            }
            if s.t == SPIN {
                s.reels = roll(rng);
            }
            s.t = (s.t - dt).max(0.);
            if s.t > 0. {
                continue;
            }
            let (coins, ware) = prize(s.reels);
            let wallet = &mut self.crew[s.who as usize].coins;
            *wallet = wallet.saturating_add(coins as u32);
            if let Some(w) = ware {
                // вываливается из лотка вбок, где свободно: не под ноги и не между глазом и автоматом
                let (at, face) = self.road.slots[k];
                let free = |s: f32| self.road.near(at, 2.).all(|o| o.push(at + face * 0.5 + face.perp() * s * 0.9, 0.3).is_none());
                let side = face.perp() * if free(1.) { 1. } else { -1. };
                self.things.push(Thing { vel: side * 0.4, z: 0.35, ..Thing::new(w, At::World, at + face * 0.5 + side * 0.65) });
            }
            self.say(Fx::Pay(k as u8, if ware.is_some() { 255 } else { coins }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    /// Дом в плюсе, но не грабит: монетами возвращается 80–100 %, каждая восьмая ставка — вещь.
    #[test]
    fn odds_are_fair_enough() {
        let mut rng = GameRng(rand::rngs::StdRng::seed_from_u64(5));
        let n = 40_000;
        let (mut coins, mut wares) = (0f32, 0f32);
        for _ in 0..n {
            let (c, w) = prize(roll(&mut rng));
            (coins, wares) = (coins + c as f32, wares + w.is_some() as u8 as f32);
        }
        let (coins, wares) = (coins / n as f32, wares / n as f32);
        assert!((0.8..1.).contains(&coins) && (0.11..0.17).contains(&wares), "{coins} {wares}");
    }
}
