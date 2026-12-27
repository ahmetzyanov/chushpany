//! Трюки со стволом: достал, перезарядил, крутит по F — у каждого по три вида, у пистолета свои. Видны и своими глазами, и со стороны.
//! Только для глаз: выстрел, прицел и бег обрывают трюк на любом кадре. Где патроны настоящие («Стрелка»), перезарядка идёт
//! по часам игры (`reload`) и видна со стороны; у стрелка «Балкона» магазина нет, и он меняет его, когда затихло.
use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::{audio::Sfx, clay::{self, Trick}, common::{Exact, Weapon}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    Draw,
    Reload,
    Show,
}
impl Act {
    pub const ALL: [Self; 3] = [Self::Draw, Self::Reload, Self::Show];
}
/// Сколько видов у каждого трюка.
pub(crate) const KINDS: usize = 3;
/// После скольких выстрелов тянет перезарядить и сколько секунд надо не стрелять.
fn clip(gun: Weapon) -> (u32, f32) {
    match gun {
        Weapon::Ak => (15, 0.55),
        Weapon::Pistol => (8, 0.6),
        Weapon::Rifle => (4, 1.),
        Weapon::Knife => (u32::MAX, 1.),
    }
}

/// Плёнка: каждый кадр помнит прошлый, пишем только то, что сдвинулось.
struct Reel(Vec<(f32, Trick, Option<Sfx>)>);
impl Reel {
    /// С чего начинается.
    fn from(f: impl FnOnce(&mut Trick)) -> Self {
        let mut k = Trick::default();
        f(&mut k);
        Reel(vec![(0., k, None)])
    }
    fn to(mut self, dt: f32, f: impl FnOnce(&mut Trick)) -> Self {
        let (t, mut k, _) = *self.0.last().unwrap();
        f(&mut k);
        self.0.push((t + dt, k, None));
        self
    }
    fn cue(mut self, sound: Sfx) -> Self {
        self.0.last_mut().unwrap().2 = Some(sound);
        self
    }
    // Если кадр затянулся, играем последний пройденный удар.
    fn sound(&self, prev: f32, t: f32) -> Option<Sfx> {
        self.0.iter().rev().find_map(|&(at, _, sound)| {
            sound.filter(|_| at <= t && (at > prev || at == 0. && prev == 0. && t > 0.))
        })
    }
    fn home(self, dt: f32) -> Self {
        self.to(dt, |k| *k = Trick { spin: k.spin, ..default() })
    }
    fn len(&self) -> f32 {
        self.0.last().unwrap().0
    }
    /// Каждое число плавно идёт через свои кадры: дальше в ту же сторону — не тормозит, повернуло или замерло — встаёт.
    /// За кадр не вылетает никогда, поэтому удары остаются ударами.
    fn at(&self, t: f32) -> Trick {
        let n = self.0.partition_point(|k| k.0 <= t).max(1);
        if n == self.0.len() {
            return self.0[n - 1].1;
        }
        let key = |i: usize| self.0.get(i).map(|k| (k.0, flat(&k.1)));
        let near = [n.checked_sub(2).and_then(key), key(n - 1), key(n), key(n + 1)];
        let (Some(a), Some(b)) = (near[1], near[2]) else { unreachable!() };
        let slope = |i: usize, c: usize| {
            let (Some(l), Some(m), Some(r)) = (near[i - 1], near[i], near[i + 1]) else { return 0. };
            let (dl, dr) = (m.0 - l.0, r.0 - m.0);
            // подмена магазина за краем экрана — кадр без длины
            if dl < 1e-4 || dr < 1e-4 {
                return 0.;
            }
            let (l, r) = ((m.1[c] - l.1[c]) / dl, (r.1[c] - m.1[c]) / dr);
            if l * r <= 0. { 0. } else { 2. * l * r / (l + r) }
        };
        let dt = (b.0 - a.0).max(1e-4);
        let u = ((t - a.0) / dt).clamp(0., 1.);
        let s = u * u * (3. - 2. * u);
        let (from, to) = (u * (1. - u) * (1. - u) * dt, u * u * (u - 1.) * dt);
        let mut k = fold(std::array::from_fn(|c| a.1[c] + (b.1[c] - a.1[c]) * s + slope(1, c) * from + slope(2, c) * to));
        // пока левая за магазином или на затворе, ствол в одной правой: он живой, а не прибит
        k.at.y += (t * 9.).sin_x() * 0.15 * k.free;
        k.turn.z += (t * 6.3).sin_x() * 0.05 * k.free;
        k
    }
}
/// Поза числами и обратно: сглаживаем каждое само по себе.
fn flat(k: &Trick) -> [f32; 22] {
    let [a, t, p, r, s] = [k.at, k.turn, k.palm, k.air, k.spin];
    [a.x, a.y, a.z, t.x, t.y, t.z, p.x, p.y, p.z, r.x, r.y, r.z, s.x, s.y, s.z, k.mag.x, k.mag.y, k.mag.z, k.mag.w, k.curl, k.free, k.bolt]
}
fn fold(a: [f32; 22]) -> Trick {
    let v = |i: usize| Vec3::from_slice(&a[i..]);
    Trick { at: v(0), turn: v(3), palm: v(6), air: v(9), spin: v(12), mag: Vec4::from_slice(&a[15..]), curl: a[19], free: a[20], bolt: a[21] }
}

/// Левая от цевья (у пистолета — от рукояти) до магазина, до затвора и за новым магазином, под нижний край экрана.
struct Reach {
    mag: Vec3,
    bolt: Vec3,
    away: Vec3,
    /// Куда выходит магазин.
    out: Vec3,
}
fn reach(gun: Weapon) -> Reach {
    let away = Vec3::new(-3., -5., -9.);
    match gun {
        Weapon::Pistol | Weapon::Knife => Reach { mag: Vec3::new(0.2, -0.6, -3.1), bolt: Vec3::new(-0.1, 2.2, 2.5), away, out: Vec3::new(0., -0.235, -0.97) },
        _ => Reach { mag: Vec3::new(0.2, -1.6, -2.6), bolt: Vec3::new(0.9, -3.9, -0.7), away, out: Vec3::NEG_Z },
    }
}

fn reel(gun: Weapon, act: Act, kind: usize) -> Reel {
    if gun == Weapon::Knife {
        return blade(act, kind);
    }
    let r = reach(gun);
    let v = Vec3::new;
    // магазин едет в лапе: сдвинулся он — сдвинулась и она
    let carry = |k: &mut Trick, by: Vec3, tilt: f32| (k.mag, k.palm) = (by.extend(tilt), r.mag + by);
    match (act, gun == Weapon::Pistol, kind) {
        // из-под полы, завалил набок, дёрнул затвор
        (Act::Draw, false, 0) => Reel::from(|k| (k.at, k.turn, k.palm, k.free, k.curl) = (v(1.5, -9., 3.), v(0.5, -0.7, 0.9), r.bolt, 1., -0.5))
            .cue(Sfx::HandleGun)
            .to(0.32, |k| (k.at, k.turn) = (v(-1.6, 1.3, 0.6), v(0.3, 0.2, 0.75)))
            .cue(Sfx::Pull(gun))
            .to(0.1, |k| (k.bolt, k.palm.y) = (0.92, r.bolt.y - 0.92))
            .to(0.14, |k| k.turn.z = 0.82)
            .to(0.05, |k| (k.bolt, k.at.y, k.turn.y) = (0., 1.5, 0.26))
            .cue(Sfx::Lock(gun))
            .to(0.08, |k| (k.at.y, k.turn.y) = (1.2, 0.18))
            .home(0.3),
        // с плеча одной лапой, второй хлопнул снизу по цевью
        (Act::Draw, false, 1) => Reel::from(|k| (k.at, k.turn, k.palm, k.free) = (v(1., -3., 5.), v(-0.3, 1.5, -0.5), v(-3., -2., -7.), 1.))
            .cue(Sfx::HandleGun)
            .to(0.24, |k| (k.at, k.turn) = (v(-0.5, 1.6, 0.4), v(0.12, 0.42, 0.25)))
            .to(0.12, |k| (k.at.y, k.turn.y) = (0.4, -0.1))
            .to(0.1, |k| (k.palm, k.free, k.at.y, k.turn.y) = (Vec3::ZERO, 0., 0.9, 0.14))
            .cue(Sfx::CatchGun)
            .home(0.22),
        // крутанул вокруг ладони и поймал
        (Act::Draw, false, _) => Reel::from(|k| (k.at, k.turn, k.palm, k.free, k.spin) = (v(0., -10., 1.), v(0.2, 0.2, 0.), v(-3., -2., -7.), 1., v(0., -TAU, 0.)))
            .cue(Sfx::HandleGun)
            .to(0.42, |k| (k.at, k.turn, k.spin.y) = (v(-1., 1.8, -0.4), v(0.15, 0.15, 0.2), -0.35))
            .to(0.08, |k| (k.spin.y, k.at.y) = (0., 0.9))
            .cue(Sfx::CatchGun)
            .to(0.1, |k| (k.palm, k.free, k.at.y) = (Vec3::ZERO, 0., 0.5))
            .to(0.08, |k| (k.at.y, k.turn) = (0.8, v(0.05, 0.05, -0.2)))
            .home(0.2),
        // по уставу: вынул, унёс, вставил, пристукнул снизу
        (Act::Reload, false, 0) => Reel::from(|_| {})
            .cue(Sfx::HandleGun)
            .to(0.24, |k| (k.at, k.turn, k.palm, k.free, k.curl) = (v(-1.8, 1.5, 0.4), v(0.16, 0.3, -0.55), r.mag, 1., -0.5))
            .cue(Sfx::MagOut(gun))
            .to(0.09, |k| carry(k, v(0., 0.25, -0.5), 0.12))
            .to(0.22, |k| { carry(k, r.away, 0.5); k.turn.z = -0.62; })
            .to(0.12, |k| k.at.y = 1.3)
            .to(0.24, |k| { carry(k, v(-0.1, 0.3, -1.5), 0.2); k.turn.z = -0.55; })
            .to(0.09, |k| { carry(k, Vec3::ZERO, 0.); (k.at.y, k.turn.y) = (1.85, 0.36); })
            .cue(Sfx::MagIn(gun))
            .to(0.1, |k| { (k.at.y, k.turn.y) = (1.4, 0.28); k.palm = r.mag + v(0.4, 0.4, -2.6); })
            .to(0.06, |k| { (k.at.y, k.turn.y) = (1.95, 0.38); k.palm = r.mag + v(0.4, 0.4, -1.2); })
            .cue(Sfx::CatchGun)
            .to(0.08, |k| k.at.y = 1.4)
            .home(0.28),
        // выбил старый новым, хлопнул по затворной задержке
        (Act::Reload, false, 1) => Reel::from(|k| k.bolt = 0.92)
            .cue(Sfx::HandleGun)
            .to(0.24, |k| (k.at, k.turn, k.palm, k.free, k.curl) = (v(-2., 1.7, 0.2), v(0.3, 0.42, -0.75), r.away, 1., -0.5))
            .to(0.16, |k| k.palm = r.mag + v(0., -1.2, -1.4))
            .to(0.05, |k| (k.palm, k.mag, k.turn.y) = (r.mag + v(0., 0.4, -0.8), Vec4::new(0., 0.6, -0.4, 0.5), 0.5))
            .cue(Sfx::MagOut(gun))
            .to(0.2, |k| (k.palm, k.mag, k.turn.y) = (r.mag + v(-1.5, -1., -5.), Vec4::new(-2., 9., -7., 3.4), 0.42))
            .to(0.1, |k| (k.palm, k.mag) = (r.mag + r.away, Vec4::new(-3., 13., -14., 5.)))
            .to(0., |k| carry(k, r.away, 0.3))
            .to(0.2, |k| carry(k, v(-0.1, 0.35, -1.4), 0.22))
            .to(0.08, |k| { carry(k, Vec3::ZERO, 0.); (k.at.y, k.turn.y) = (2.1, 0.5); })
            .cue(Sfx::MagIn(gun))
            .to(0.13, |k| (k.at.y, k.turn, k.palm, k.curl) = (1.6, v(0.3, 0.3, -0.35), v(-1.6, -3.4, 0.8), 0.))
            .to(0.06, |k| (k.bolt, k.palm.x, k.at.x, k.turn.x) = (0., -0.1, -1.7, 0.24))
            .cue(Sfx::Lock(gun))
            .to(0.08, |k| (k.palm.x, k.at.x) = (-0.8, -2.))
            .home(0.26),
        // стряхнул магазин рывком, вогнал новый сбоку, передёрнул
        (Act::Reload, false, _) => Reel::from(|k| k.bolt = 0.)
            .cue(Sfx::HandleGun)
            .to(0.16, |k| (k.at, k.turn, k.palm, k.free) = (v(-0.8, 1., 0.), v(0.1, 0.25, 0.5), r.away, 1.))
            .cue(Sfx::MagOut(gun))
            .to(0.1, |k| (k.at, k.turn, k.mag) = (v(-2.2, 2.2, 0.4), v(0.2, 0.45, -1.15), Vec4::new(0., 0.2, -0.8, 0.2)))
            .to(0.24, |k| (k.at, k.mag, k.curl) = (v(-2., 1.9, 0.4), Vec4::new(-3., 1., -16., 2.), -0.5))
            .to(0., |k| carry(k, r.away, 0.3))
            .to(0.2, |k| carry(k, v(-0.1, 0.35, -1.3), 0.2))
            .to(0.07, |k| { carry(k, Vec3::ZERO, 0.); k.at.x = -1.6; })
            .cue(Sfx::MagIn(gun))
            .to(0.2, |k| (k.at, k.turn, k.palm) = (v(-1.7, 1.5, 0.6), v(0.3, 0.2, 0.75), r.bolt))
            .cue(Sfx::Pull(gun))
            .to(0.09, |k| (k.bolt, k.palm.y) = (0.92, r.bolt.y - 0.92))
            .to(0.05, |k| (k.bolt, k.at.y, k.turn.y) = (0., 1.8, 0.28))
            .cue(Sfx::Lock(gun))
            .to(0.07, |k| k.at.y = 1.4)
            .home(0.26),
        // показал один бок, другой, заглянул в патронник
        (Act::Show, false, 0) => Reel::from(|_| {})
            .cue(Sfx::HandleGun)
            .to(0.4, |k| (k.at, k.turn) = (v(-2., 2.2, -0.2), v(-0.15, 0.5, -0.8)))
            .to(0.7, |k| k.turn = v(-0.2, 0.58, -1.))
            .cue(Sfx::HandleGun)
            .to(0.45, |k| (k.at, k.turn, k.palm, k.free, k.curl) = (v(-2.6, 2., 0.4), v(0.75, 0.25, 0.8), r.bolt, 1., -0.5))
            .cue(Sfx::Pull(gun))
            .to(0.3, |k| (k.bolt, k.palm.y) = (0.55, r.bolt.y - 0.55))
            .to(0.45, |k| k.turn = v(0.82, 0.28, 0.92))
            .to(0.06, |k| (k.bolt, k.at.y) = (0., 2.2))
            .cue(Sfx::Lock(gun))
            .home(0.4),
        // подбросил, ствол провернулся вокруг себя, поймал
        (Act::Show, false, 1) => Reel::from(|_| {})
            .to(0.16, |k| (k.at, k.turn) = (v(-1.5, -0.4, 0.), v(0.1, 0.1, 0.)))
            .cue(Sfx::HandleGun)
            .to(0.26, |k| (k.at, k.palm, k.free, k.air, k.spin.z) = (v(-1.8, 1.2, 0.), v(-0.8, 0., -0.9), 1., v(0., 0., 2.6), PI))
            .to(0.24, |k| (k.at, k.palm, k.air, k.spin.z) = (v(-1.7, 0.8, 0.), v(-0.2, 0., -0.2), Vec3::ZERO, TAU))
            .cue(Sfx::CatchGun)
            .to(0.08, |k| (k.at, k.palm, k.free, k.turn.y) = (v(-1.4, -0.3, 0.1), Vec3::ZERO, 0., -0.02))
            .to(0.12, |k| k.at.y = 0.3)
            .home(0.24),
        // стволом в небо, дважды хлопнул по магазину
        (Act::Show, false, _) => Reel::from(|_| {})
            .cue(Sfx::HandleGun)
            .to(0.35, |k| (k.at, k.turn, k.palm, k.free, k.curl) = (v(-1.2, 1., 0.8), v(0.35, 0.85, -0.5), r.mag + v(0., 0., -2.8), 1., -0.5))
            .to(0.07, |k| (k.palm.z, k.at.y) = (r.mag.z - 1.1, 1.4))
            .cue(Sfx::CatchGun)
            .to(0.13, |k| (k.palm.z, k.at.y) = (r.mag.z - 3., 1.))
            .to(0.07, |k| (k.palm.z, k.at.y) = (r.mag.z - 1.1, 1.45))
            .cue(Sfx::CatchGun)
            .to(0.2, |k| (k.palm, k.at.y) = (r.mag, 1.1))
            .to(0.5, |k| k.turn = v(-0.2, 0.7, -0.8))
            .home(0.35),
        // пистолет: передёрнул затвор сверху
        (Act::Draw, true, 0) => Reel::from(|k| (k.at, k.turn, k.palm, k.free, k.curl) = (v(0.5, -8., 2.), v(0., -0.7, 0.4), r.bolt, 1., 1.3))
            .cue(Sfx::HandleGun)
            .to(0.26, |k| (k.at, k.turn) = (v(-2.2, 1.4, 0.8), v(0.15, 0.12, 0.45)))
            .cue(Sfx::Pull(gun))
            .to(0.08, |k| (k.bolt, k.palm.y) = (0.92, r.bolt.y - 0.92))
            .to(0.1, |k| k.turn.z = 0.5)
            .to(0.04, |k| (k.bolt, k.at.y, k.turn.y) = (0., 1.65, 0.2))
            .cue(Sfx::Lock(gun))
            .to(0.08, |k| (k.at.y, k.turn.y) = (1.3, 0.1))
            .home(0.24),
        // дважды крутанул на пальце, как в кино
        (Act::Draw, true, 1) => Reel::from(|k| (k.at, k.turn, k.palm, k.free, k.spin) = (v(0.5, -7., 1.), v(0.1, 0., 0.), v(-2., -2., -7.), 1., v(0., -2. * TAU, 0.)))
            .cue(Sfx::HandleGun)
            .to(0.24, |k| (k.at, k.spin.y) = (v(-1.2, 1.2, 0.3), -PI * 2.6))
            .cue(Sfx::HandleGun)
            .to(0.34, |k| (k.at, k.spin.y) = (v(-1.2, 1.4, 0.3), -0.3))
            .to(0.07, |k| (k.spin.y, k.at.y, k.turn.y) = (0., 0.8, -0.08))
            .cue(Sfx::CatchGun)
            .to(0.12, |k| (k.palm, k.free, k.turn.y) = (Vec3::ZERO, 0., 0.05))
            .home(0.16),
        // показал бок с черепом, проверил патронник
        (Act::Draw, true, _) => Reel::from(|k| (k.at, k.turn, k.palm, k.free) = (v(2., -7., 2.), v(-0.9, 0.3, -1.2), v(-1., -1., -5.), 1.))
            .cue(Sfx::HandleGun)
            .to(0.28, |k| (k.at, k.turn) = (v(-2.4, 1.6, 0.4), v(-0.5, 0.35, -0.85)))
            .to(0.22, |k| (k.turn, k.palm, k.curl) = (v(0.3, 0.2, 0.55), r.bolt, 1.3))
            .cue(Sfx::Pull(gun))
            .to(0.12, |k| (k.bolt, k.palm.y) = (0.45, r.bolt.y - 0.45))
            .to(0.16, |k| k.turn.z = 0.62)
            .to(0.04, |k| (k.bolt, k.at.y) = (0., 1.8))
            .cue(Sfx::Lock(gun))
            .home(0.26),
        // магазин выпал сам, новый снизу ладонью, затвор вперёд
        (Act::Reload, true, 0) => Reel::from(|k| k.bolt = 0.92)
            .cue(Sfx::HandleGun)
            .to(0.18, |k| (k.at, k.turn, k.palm, k.free) = (v(-2., 2., 0.6), v(-0.1, 0.35, -0.5), r.away, 1.))
            .cue(Sfx::MagOut(gun))
            .to(0.2, |k| k.mag = (r.out * 9.).extend(0.))
            .to(0., |k| { carry(k, r.out * 8., 0.); k.curl = -0.5; })
            .to(0.24, |k| carry(k, r.out * 1.8, 0.))
            .to(0.07, |k| { carry(k, Vec3::ZERO, 0.); (k.at.y, k.turn.y) = (2.4, 0.42); })
            .cue(Sfx::MagIn(gun))
            .to(0.1, |k| (k.at.y, k.turn.y) = (1.9, 0.3))
            .to(0.05, |k| (k.bolt, k.turn.y) = (0., 0.22))
            .cue(Sfx::Lock(gun))
            .to(0.07, |k| k.turn.y = 0.3)
            .home(0.24),
        // стряхнул вбок рывком, вогнал новый, передёрнул
        (Act::Reload, true, 1) => Reel::from(|k| k.bolt = 0.)
            .cue(Sfx::HandleGun)
            .to(0.14, |k| (k.at, k.turn, k.palm, k.free) = (v(-1.4, 1.4, 0.3), v(0., 0.2, 0.4), r.away, 1.))
            .cue(Sfx::MagOut(gun))
            .to(0.08, |k| (k.at, k.turn, k.mag) = (v(-2.8, 2.2, 0.6), v(0., 0.4, -1.35), (r.out * 0.6).extend(0.)))
            .to(0.2, |k| k.mag = (r.out * 14.).extend(0.8))
            .to(0., |k| { carry(k, r.out * 8., 0.); k.curl = -0.5; })
            .to(0.2, |k| carry(k, r.out * 1.7, 0.))
            .to(0.06, |k| { carry(k, Vec3::ZERO, 0.); k.at.x = -2.2; })
            .cue(Sfx::MagIn(gun))
            .to(0.18, |k| (k.at, k.turn, k.palm, k.curl) = (v(-2.2, 1.5, 0.8), v(0.15, 0.15, 0.45), r.bolt, 1.3))
            .cue(Sfx::Pull(gun))
            .to(0.07, |k| (k.bolt, k.palm.y) = (0.92, r.bolt.y - 0.92))
            .to(0.04, |k| (k.bolt, k.at.y) = (0., 1.75))
            .cue(Sfx::Lock(gun))
            .to(0.07, |k| k.at.y = 1.4)
            .home(0.22),
        // подкинул магазин и насадил на него пистолет на лету
        (Act::Reload, true, _) => Reel::from(|k| k.bolt = 0.92)
            .cue(Sfx::HandleGun)
            .to(0.16, |k| (k.at, k.turn, k.palm, k.free) = (v(-1.6, 3., 0.2), v(0.1, 0.4, -0.95), r.away, 1.))
            .cue(Sfx::MagOut(gun))
            .to(0.16, |k| k.mag = (r.out * 9.).extend(0.))
            .to(0., |k| k.mag = (r.out * 9.).extend(-TAU))
            .to(0.32, |k| (k.mag, k.at.y, k.turn.y) = ((r.out * 2.4).extend(0.), 4., 0.55))
            .to(0.08, |k| (k.mag, k.at.y, k.turn.y) = (Vec4::ZERO, 2.2, 0.15))
            .cue(Sfx::MagIn(gun))
            .to(0.07, |k| (k.at.y, k.palm) = (2.5, v(-0.5, -0.4, -2.2)))
            .to(0.07, |k| (k.palm, k.bolt, k.at.y) = (v(0.2, 0., -0.6), 0., 2.9))
            .cue(Sfx::Lock(gun))
            .home(0.24),
        // один бок, другой
        (Act::Show, true, 0) => Reel::from(|_| {})
            .cue(Sfx::HandleGun)
            .to(0.35, |k| (k.at, k.turn, k.palm, k.free) = (v(-3., 2.4, 0.2), v(-0.6, 0.4, -0.7), v(-1., -1., -6.), 1.))
            .to(0.7, |k| k.turn = v(-0.7, 0.5, -0.9))
            .cue(Sfx::HandleGun)
            .to(0.4, |k| k.turn = v(0.9, 0.3, 0.6))
            .to(0.6, |k| k.turn = v(1., 0.35, 0.75))
            .home(0.4),
        // три оборота на пальце назад
        (Act::Show, true, 1) => Reel::from(|_| {})
            .to(0.18, |k| (k.at, k.palm, k.free, k.turn) = (v(-1.6, 1.4, 0.3), v(-1., -1., -6.), 1., v(0.1, 0.1, 0.1)))
            .cue(Sfx::HandleGun)
            .to(0.3, |k| k.spin.y = PI * 2.4)
            .cue(Sfx::HandleGun)
            .to(0.5, |k| k.spin.y = PI * 5.8)
            .to(0.08, |k| (k.spin.y, k.at.y, k.turn.y) = (3. * TAU, 0.8, 0.2))
            .cue(Sfx::CatchGun)
            .home(0.24),
        // подбросил с переворотом и поймал
        (Act::Show, true, _) => Reel::from(|_| {})
            .to(0.18, |k| (k.at, k.palm, k.free) = (v(-2., -0.6, 0.), v(-1., -1., -6.), 1.))
            .cue(Sfx::HandleGun)
            .to(0.28, |k| (k.at, k.air, k.spin.y) = (v(-2.2, 1., 0.), v(0., 0., 4.6), PI))
            .to(0.26, |k| (k.at, k.air, k.spin.y) = (v(-2.2, 0.6, 0.), Vec3::ZERO, TAU))
            .cue(Sfx::CatchGun)
            .to(0.07, |k| (k.at.y, k.turn.y) = (-0.6, -0.1))
            .to(0.12, |k| (k.at.y, k.turn.y) = (0.4, 0.05))
            .home(0.24),
    }
}

/// Нож остаётся в кулаке. Свободная кисть движется отдельно, тоже в осях глаза.
fn blade(act: Act, kind: usize) -> Reel {
    let v = Vec3::new;
    if act == Act::Draw {
        // За вторую половину смены оружия (0,28 с) уже в стойке, дальше гасим инерцию.
        let (from, turn, high) = match kind {
            0 => (v(2., -8., 1.), v(-0.4, -0.35, 0.45), v(-0.7, 0.65, -0.8)),
            1 => (v(-4., -8., 1.5), v(-0.75, -0.2, -0.45), v(0.6, 0.45, -0.45)),
            _ => (v(0., -9., 2.), v(0.2, -0.2, 0.3), v(-0.25, 1., -0.25)),
        };
        return Reel::from(|k| (k.at, k.turn, k.palm) = (from, turn, v(-1., -6., 2.)))
            .to(0.12, |k| (k.at, k.turn, k.palm) = (from * 0.32, turn * 0.85, v(-0.4, -3., 1.)))
            .to(0.1, |k| (k.at, k.turn, k.palm) = (high, turn * -0.18, v(0., 0.25, 0.)))
            .to(0.11, |k| (k.at, k.turn, k.palm) = (high * -0.18, turn * 0.04, Vec3::ZERO))
            .home(0.18);
    }
    let show = Reel::from(|_| {})
        .to(0.16, |k| (k.at, k.turn, k.palm) = (v(0.25, -0.5, 0.3), v(-0.12, 0., 0.1), v(-0.5, -0.7, 0.5)));
    match kind {
        // Подставил плоскость клинка свету, провёл бликом от гарды к острию.
        0 => show
            .to(0.32, |k| (k.at, k.turn) = (v(-1.6, 3., 1.2), v(0.32, 0.12, 0.23)))
            .to(0.64, |k| (k.at, k.turn) = (v(-2., 2.8, 1.5), v(0.48, -0.45, 0.32)))
            .to(0.44, |k| (k.at, k.turn) = (v(-1.3, 2.5, 1.), v(0.22, 0.16, 0.12)))
            .home(0.32),
        // Острие вверх, доворот запястья, осмотр насечки.
        1 => show
            .to(0.36, |k| (k.at, k.turn) = (v(-3.4, 0.8, 1.), v(-0.18, 0.23, -0.73)))
            .to(0.48, |k| (k.at, k.turn) = (v(-3.9, 0.45, 1.3), v(0.4, 0.18, -0.92)))
            .to(0.38, |k| (k.at, k.turn) = (v(-2.7, 1.4, 0.6), v(0.12, 0.3, -0.42)))
            .home(0.3),
        // Короткий перехват у груди и проверка баланса на вытянутой руке.
        _ => show
            .to(0.23, |k| (k.at, k.turn, k.palm) = (v(-2.6, 1.4, 1.5), v(0.25, -0.2, 0.2), v(0.5, 0.3, 0.)))
            .to(0.32, |k| (k.at, k.turn) = (v(-2.3, 1.7, 1.2), v(0.35, 0.14, 0.1)))
            .to(0.2, |k| (k.at, k.turn, k.palm) = (v(-1., 1.2, -2.6), v(-0.24, 0.12, -0.25), v(-0.45, -0.5, 0.6)))
            .to(0.16, |k| (k.at, k.turn) = (v(-1.2, 0.8, -2.), v(-0.14, -0.03, 0.04)))
            .home(0.32),
    }
}

/// Замах, быстрый проход через цель, торможение и возврат другой дугой.
/// Левая уходит с траектории до того, как правая пересечёт середину.
fn blow(kind: u8) -> Reel {
    let v = Vec3::new;
    let start = Reel::from(|_| {});
    match kind {
        M9.. => m9(kind - M9),
        // Восходящий по диагонали, справа налево.
        0 => start
            .to(0.055, |k| (k.at, k.turn, k.palm) = (v(1.35, -0.7, 0.9), v(-0.35, -0.28, 0.36), v(-1., -1.5, 1.)))
            .to(0.055, |k| (k.at, k.turn, k.palm) = (v(-2.1, 1.7, -3.6), v(-0.38, 0.08, 0.04), v(-1.4, -2.6, 2.)))
            .to(0.065, |k| (k.at, k.turn) = (v(-7.6, 3.4, -2.8), v(0.2, 0.28, -0.24)))
            .to(0.065, |k| (k.at, k.turn) = (v(-7., 3.1, -1.3), v(0.26, 0.25, -0.35)))
            .to(0.13, |k| (k.at, k.turn, k.palm) = (v(-0.65, -0.5, 0.7), v(-0.1, -0.1, 0.15), v(-0.3, -0.55, 0.5)))
            .home(0.08),
        // Обратный сверху с доводкой кистью.
        1 => start
            .to(0.08, |k| (k.at, k.turn, k.palm) = (v(-5.6, 3.5, 0.6), v(-0.1, 0.26, -0.32), v(-1.4, -2.3, 1.5)))
            .to(0.055, |k| (k.at, k.turn) = (v(-3.35, 2.6, -4.1), v(-0.6, 0.15, 0.24)))
            .to(0.06, |k| (k.at, k.turn) = (v(1.25, 0., -3.), v(-0.63, -0.25, 0.95)))
            .to(0.075, |k| (k.at, k.turn, k.palm) = (v(1.8, -0.8, -0.5), v(-0.48, -0.22, 0.84), v(-0.6, -0.8, 0.5)))
            .to(0.11, |k| (k.at, k.turn) = (v(0.3, 0.4, 0.4), v(0.05, 0.04, -0.08)))
            .home(0.07),
        // Укол: сначала направили остриё, потом распрямили локоть и выдернули клинок.
        _ => start
            .to(0.095, |k| (k.at, k.turn, k.palm) = (v(1.1, 0.6, 1.8), v(-0.48, -0.08, -0.14), v(0.3, 0.45, -0.5)))
            .to(0.065, |k| (k.at, k.turn, k.palm) = (v(-1.8, 1.7, -3.8), v(-0.64, -0.06, 0.), v(-1.2, -1.6, 1.8)))
            .to(0.055, |k| (k.at, k.turn) = (v(-4., 2.35, -7.4), v(-0.68, -0.08, 0.02)))
            .to(0.085, |k| (k.at, k.turn) = (v(-3.8, 2.15, -7.), v(-0.66, -0.12, 0.07)))
            .to(0.17, |k| (k.at, k.turn, k.palm) = (v(0.8, -0.55, 1.1), v(-0.25, -0.12, 0.24), v(-0.2, -0.4, 0.4)))
            .home(0.28),
    }
}
/// То же для `clay::whole`, по образцу M9 из CS: справа налево через весь экран, обратный слева направо и укол с оттяжкой.
/// Кадр: через сколько секунд; где нож (глаз в нуле), куда клинок и доворот вокруг него; куда отошла левая.
fn m9(kind: u8) -> Reel {
    let (home, keys): (f32, &[[f32; 11]]) = match kind {
        0 => (0.12, &[
            [0.045, 8.4, -2.2, -10.8, -0.3, 0.85, -0.4, -0.6, -0.5, -1.2, 0.8],
            [0.05, 2.6, -1.9, -13., -0.8, 0.5, -0.35, -0.6, -1.2, -3.4, 1.8],
            [0.045, -4., -2.4, -12.6, -0.97, 0.2, -0.1, -0.6, -1.6, -5.5, 2.4],
            [0.055, -8.6, -3.9, -10.6, -0.95, 0.1, 0.3, -0.6, -1.8, -6.2, 2.5],
            [0.13, -7.8, -6.2, -9.8, -0.9, 0.4, 0.15, -0.6, -1.7, -5.6, 2.3],
            [0.17, -0.5, -7.4, -10.4, -0.72, 0.68, -0.15, -0.65, -0.8, -2., 1.],
            [0.17, 5.9, -4.8, -11.4, -0.77, 0.54, -0.33, -0.68, 0., 0.2, 0.],
        ]),
        1 => (0.1, &[
            [0.09, -6.4, -2.6, -11.4, -0.85, 0.5, -0.1, -0.6, -1.8, -6., 2.5],
            [0.05, -0.5, -1.5, -13.2, -0.75, 0.6, -0.3, -0.5, -1.6, -5.5, 2.5],
            [0.05, 6., -1.7, -12.8, -0.15, 0.75, -0.65, -0.4, -1.4, -4.5, 2.],
            [0.055, 9.8, -2.9, -10.8, 0.5, 0.8, -0.35, -0.3, -1.2, -3.5, 1.5],
            [0.1, 10.2, -4.6, -10.2, 0.3, 0.9, -0.35, -0.4, -0.8, -2., 1.],
            [0.17, 7.4, -5.6, -10.9, -0.55, 0.75, -0.38, -0.6, -0.3, -0.6, 0.4],
            [0.13, 5.6, -4.2, -11.8, -0.78, 0.52, -0.36, -0.68, 0., 0.15, 0.],
        ]),
        _ => (0.12, &[
            [0.11, 8., -5., -8.8, -0.5, 0.5, -0.7, -0.6, 0.3, 0.5, -0.6],
            [0.055, 4.2, -3., -13.5, -0.42, 0.4, -0.8, -0.6, -1., -2., 1.5],
            [0.045, 1.9, -2.2, -17.2, -0.42, 0.36, -0.83, -0.6, -1.4, -3., 2.],
            [0.09, 2.2, -2.4, -16.6, -0.44, 0.36, -0.82, -0.6, -1.3, -2.8, 2.],
            [0.17, 5., -5.8, -11., -0.6, 0.6, -0.5, -0.65, -0.5, -1., 0.8],
            [0.17, 5.8, -4.5, -11.5, -0.78, 0.52, -0.36, -0.68, 0., 0.1, 0.],
        ]),
    };
    let hew = |r: Reel, &[dt, x, y, z, a, b, c, roll, ref palm @ ..]: &[f32; 11]| {
        let (at, blade) = (Vec3::new(x, y, z), Vec3::new(a, b, c).normalize());
        // щека клинка — как ложится сама, когда предплечье идёт от плеча
        let own = Quat::from_axis_angle(blade, roll) * clay::lay(blade, (at - Vec3::new(8., -9., 1.)).cross(blade));
        let turn = (own * clay::held(true).inverse()).to_euler(EulerRot::YXZ);
        r.to(dt, |k| (k.at, k.turn, k.palm) = (at - KNIFE, turn.into(), Vec3::from_slice(palm)))
    };
    keys.iter().fold(Reel::from(|_| {}), hew).home(home)
}
/// Где нож в стойке, в осях глаза.
pub(crate) const KNIFE: Vec3 = Vec3::new(5.7, -4.35, -11.6);
/// Три удара всех, а за ними те же три для `clay::whole`.
pub(crate) const M9: u8 = 3;
/// Поза удара через `t` секунд после нажатия.
pub(crate) fn cut(kind: u8, t: f32) -> Trick {
    blow(kind).at(t)
}
pub(crate) fn cut_len(kind: u8) -> f32 {
    blow(kind).len()
}
/// Клинок летит: пора чертить след.
pub(crate) fn swinging(kind: u8, t: f32) -> bool {
    let flight = match kind { 0 => 0.055..0.175, 1 => 0.08..0.195, 2 => 0.095..0.215, 3 => 0.05..0.2, 4 => 0.09..0.245, _ => 0.11..0.24 };
    flight.contains(&t)
}

/// Поза на доле `k` настоящей перезарядки, `n`-й по счёту: с пустого — ещё и затвор.
pub(crate) fn reload(gun: Weapon, dry: bool, n: u32, k: f32) -> Trick {
    let kind = way(gun, dry, n);
    let r = reload_reel(gun, dry, kind);
    r.at(k * r.len())
}

fn reload_reel(gun: Weapon, dry: bool, kind: usize) -> Reel {
    let mut r = reel(gun, Act::Reload, kind);
    if gun == Weapon::Pistol && !dry && kind != 1 {
        // Патрон в стволе — затвор не встаёт на задержку и не хлопает.
        for (_, pose, sound) in &mut r.0 {
            pose.bolt = 0.;
            if matches!(sound, Some(Sfx::Lock(_))) {
                *sound = None;
            }
        }
    }
    r
}
/// Каким способом: длинные с непустым магазином затвор не бьют.
fn way(gun: Weapon, dry: bool, n: u32) -> usize {
    let all: &[usize] = match (gun, dry) {
        (Weapon::Pistol, _) => &[0, 1, 2],
        (_, true) => &[1, 2],
        (_, false) => &[0, 2],
    };
    all[n as usize % all.len()]
}
/// Убран вниз, 0..1: одного уже нет, другого ещё нет.
pub(crate) fn stow(k: f32) -> Trick {
    let k = k * k * (3. - 2. * k);
    Trick { at: Vec3::new(-0.6, -9., 2.) * k, turn: Vec3::new(0.3, -0.8, 0.5) * k, ..default() }
}

/// Что чушпан сейчас крутит: у каждого своё (`Gait`), какой из видов выпал — на каждом экране по-своему.
#[derive(Clone, Default)]
pub(crate) struct Flair {
    gun: Option<Weapon>,
    now: Option<(Act, usize, f32)>,
    /// Какой был прошлый раз: дважды подряд не повторяем.
    last: usize,
    /// Насколько трюк виден: сбили — за миг гаснет.
    fade: f32,
    /// Сколько отстрелял: на «Балконе» от этого тянет сменить магазин. В «Стрелке» патроны настоящие, там счёт держат на нуле.
    pub shots: u32,
    calm: f32,
    kick: f32,
    /// Куда увело последним выстрелом.
    jolt: Vec3,
    was: Trick,
    /// Из какой позы начал перезаряжать или замахиваться.
    from: Trick,
    /// Сколько уже длится удар.
    cut: f32,
}
impl Flair {
    /// Раз в кадр. `kick` — отдача, `busy` — бежит или целится, `ask` — попросили покрутить, `dice` — случайное число.
    pub fn step(&mut self, dt: f32, gun: Weapon, kick: f32, busy: bool, ask: bool, dice: u32) -> (Trick, Option<Sfx>) {
        if kick > self.kick + 0.1 {
            let r = |shift: u32| (dice >> shift & 255) as f32 / 127.5 - 1.;
            self.jolt = Vec3::new(r(8) * 0.05, r(16) * 0.03, r(24) * 0.16);
        }
        let (mut k, sound) = self.play(dt, gun, kick, busy, ask, dice);
        self.was = k;
        if !busy {
            k.turn += self.jolt * kick;
        }
        (k, sound)
    }
    /// Настоящая перезарядка вместо `step`: с пустого ли, которая по счёту и её доля, 0..1. Бросил — трюк погаснет в `step`.
    pub fn reload(&mut self, gun: Weapon, (dry, n, part): (bool, u32, f32)) -> (Trick, Option<Sfx>) {
        if !matches!(self.now, Some((Act::Reload, ..))) {
            self.from = Trick { air: Vec3::ZERO, spin: Vec3::ZERO, ..self.was };
        }
        let kind = way(gun, dry, n);
        let r = reload_reel(gun, dry, kind);
        let t = part * r.len();
        let prev = match self.now {
            Some((Act::Reload, old, prev)) if self.gun == Some(gun) && old == kind && prev <= t => prev,
            _ => 0.,
        };
        (self.gun, self.now, self.fade) = (Some(gun), Some((Act::Reload, kind, t)), 1.);
        self.was = self.from.lerp(r.at(t), (t / 0.15).min(1.));
        (self.was, r.sound(prev, t))
    }
    /// Из осмотра сразу в замах, без скачка через стойку.
    pub fn strike(&mut self, gun: Weapon, kind: u8, t: f32) -> Trick {
        // а удар за ударом — оттуда, где нож остался
        let next = kind >= M9 && t < std::mem::replace(&mut self.cut, t);
        if self.now.take().is_some() || next {
            self.from = if self.gun == Some(gun) { self.was } else { default() };
        }
        self.gun = Some(gun);
        let k = cut(kind, t);
        self.was = if t < 0.055 {
            self.from.lerp(k, t / 0.055)
        } else {
            self.from = default();
            k
        };
        self.was
    }
    fn play(&mut self, dt: f32, gun: Weapon, kick: f32, busy: bool, ask: bool, dice: u32) -> (Trick, Option<Sfx>) {
        if self.gun != Some(gun) {
            *self = Flair { gun: Some(gun), last: self.last, ..default() };
            self.start(Act::Draw, dice);
        }
        let shot = kick > self.kick + 0.1;
        self.kick = kick;
        self.shots += shot as u32;
        let stop = shot || busy;
        self.calm = if stop { 0. } else { self.calm + dt };
        if stop && self.fade > 0. {
            self.fade = (self.fade - dt * 9.).min(0.999);
        }
        let Some((act, kind, t)) = &mut self.now else {
            let (full, wait) = clip(gun);
            if self.shots >= full && self.calm > wait {
                self.start(Act::Reload, dice);
            } else if ask && !stop {
                self.start(Act::Show, dice);
            }
            return default();
        };
        // сбитый не возвращается: догорает
        if self.fade < 1. {
            self.fade -= dt * 9.;
        }
        let prev = *t;
        *t += dt;
        let (reel, act, t) = (reel(gun, *act, *kind), *act, *t);
        if t >= reel.len() || self.fade <= 0. {
            if act == Act::Reload && t >= reel.len() {
                self.shots = 0;
            }
            self.now = None;
            return default();
        }
        let k = reel.at(t);
        // оборот не разматываем: крутящийся ствол просто встаёт на место
        let calm = Trick { spin: k.spin, ..default() };
        let sound = reel.sound(prev, t).filter(|_| self.fade >= 1.);
        (calm.lerp(k, self.fade), sound)
    }
    fn start(&mut self, act: Act, dice: u32) {
        self.last = (self.last + 1 + dice as usize % (KINDS - 1)) % KINDS;
        (self.now, self.fade) = (Some((act, self.last, 0.)), 1.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_trick_ends_in_the_usual_stance() {
        for (gun, act, kind) in Weapon::ALL.into_iter().flat_map(|g| Act::ALL.into_iter().flat_map(move |a| (0..KINDS).map(move |k| (g, a, k)))) {
            let (r, name) = (reel(gun, act, kind), format!("{gun:?} {act:?} {kind}"));
            assert!((0.5..3.).contains(&r.len()), "{name}: {} с", r.len());
            let end = r.at(r.len());
            assert_eq!(Trick { spin: Vec3::ZERO, ..end }, Trick::default(), "{name} не вернулся");
            assert!((end.spin / TAU).fract().abs().max_element() < 1e-3, "{name} встал боком");
            if act != Act::Draw {
                assert_eq!(Trick { bolt: 0., ..r.at(0.) }, Trick::default(), "{name} начинается прыжком");
            }
            let mut was = r.at(0.);
            for i in 1..=(r.len() * 240.) as usize {
                let k = r.at(i as f32 / 240.);
                assert!((0. ..0.93).contains(&k.bolt) && (0. ..1.01).contains(&k.free), "{name}: {k:?}");
                // магазин подменяют за краем экрана, а лапы и ствол не скачут никогда
                let jump = k.mag.truncate().distance(was.mag.truncate());
                assert!(jump < 1.2 || k.mag.truncate().length().min(was.mag.truncate().length()) > 7., "{name}: магазин прыгнул на {jump}");
                assert!(k.at.distance(was.at) < 0.6 && k.turn.distance(was.turn) < 0.4, "{name}: ствол прыгнул");
                was = k;
            }
        }
    }

    /// Удары начинаются и кончаются в стойке и не скачут.
    #[test]
    fn cuts_are_smooth() {
        for kind in 0..M9 + 3 {
            let (mut was, len) = (cut(kind, 0.), cut_len(kind));
            assert!(was == Trick::default() && cut(kind, len) == was && len < 0.86);
            // удары M9 длиннее: следующий начинается оттуда, где нож остался
            if kind < super::super::weapons::STAB {
                assert!(len <= super::super::weapons::make(Weapon::Knife).every + 1e-6);
            }
            for i in 1..=(len * 240.) as usize {
                let k = cut(kind, i as f32 / 240.);
                assert!(k.at.distance(was.at) < if kind < M9 { 0.7 } else { 0.9 } && k.turn.distance(was.turn) < 0.4, "{kind}: скачок");
                was = k;
            }
        }
    }

    /// Бьёт без остановки: второй удар подхватывает нож на полпути назад, а не из стойки.
    #[test]
    fn m9_strikes_chain() {
        let every = super::super::weapons::make(Weapon::Knife).every;
        let (mut f, mut was) = (Flair::default(), Trick::default());
        for i in 0..(every * 240. * 4.) as usize {
            let t = i as f32 / 240.;
            let k = f.strike(Weapon::Knife, M9 + (t / every) as u8 % 2, t % every);
            assert!(k.at.distance(was.at) < 0.9 && k.turn.distance(was.turn) < 0.4, "{t}: {} {}", k.at.distance(was.at), k.turn.distance(was.turn));
            was = k;
        }
    }

    #[test]
    fn knife_strike_starts_from_inspection_only_once() {
        let mut f = Flair { gun: Some(Weapon::Knife), now: Some((Act::Show, 0, 0.5)), fade: 1., ..default() };
        let (show, _) = f.step(0.01, Weapon::Knife, 0., false, false, 0);
        assert_eq!(f.strike(Weapon::Knife, 0, 0.), show);
        assert_eq!(f.strike(Weapon::Knife, 0, 0.11), cut(0, 0.11));
        assert_eq!(f.strike(Weapon::Knife, 1, 0.), Trick::default());
    }

    /// Настоящая перезарядка: магазин выходит и встаёт со звуком, бросил на полпути — трюк гаснет, доделал — стойка обычная.
    #[test]
    fn real_reload_follows_the_clock() {
        for (gun, dry, n) in Weapon::GUNS.into_iter().flat_map(|g| [false, true].into_iter().flat_map(move |d| (0..3).map(move |n| (g, d, n)))) {
            let mut f = Flair::default();
            (0..200).for_each(|i| _ = f.step(0.02, gun, 0., i > 100, false, 0));
            let sounds: Vec<_> = (0..=100).filter_map(|i| f.reload(gun, (dry, n, i as f32 / 100.)).1).collect();
            let mut expected = vec![Sfx::HandleGun, Sfx::MagOut(gun), Sfx::MagIn(gun)];
            match (gun, way(gun, dry, n)) {
                (Weapon::Pistol, 1) | (Weapon::Ak | Weapon::Rifle, 2) => expected.extend([Sfx::Pull(gun), Sfx::Lock(gun)]),
                (Weapon::Pistol, _) if !dry => (),
                (_, 0) if gun != Weapon::Pistol => expected.push(Sfx::CatchGun),
                _ => expected.push(Sfx::Lock(gun)),
            }
            assert_eq!(sounds, expected, "{gun:?} {dry} {n}");
            assert!(f.was.at.length() < 0.01 && f.was.free < 0.01);
            f.reload(gun, (dry, n, 0.5));
            for _ in 0..12 {
                assert_eq!(f.step(0.02, gun, 0., true, false, 0).1, None);
            }
            assert!(f.now.is_none() && f.was == default());
        }
    }

    #[test]
    fn draw_and_show_have_sound() {
        for gun in Weapon::GUNS {
            for act in [Act::Draw, Act::Show] {
                for kind in 0..KINDS {
                    let mut f = Flair { gun: Some(gun), now: Some((act, kind, 0.)), fade: 1., ..default() };
                    let mut heard = vec![];
                    for _ in 0..90 {
                        heard.extend(f.step(1. / 30., gun, 0., false, false, 0).1);
                    }
                    assert!(heard.len() >= 2, "{gun:?} {act:?} {kind}: {heard:?}");
                }
            }
        }
    }

    #[test]
    fn a_shot_breaks_the_trick_and_an_empty_clip_starts_one() {
        let (mut f, dt) = (Flair::default(), 1. / 60.);
        let calm = |f: &mut Flair, secs: f32| {
            for i in 0..(secs * 60.) as u32 {
                f.step(dt, Weapon::Pistol, 0., false, false, i);
            }
        };
        calm(&mut f, 0.1);
        assert!(matches!(f.now, Some((Act::Draw, ..))));
        // выстрел гасит трюк за миг
        f.step(dt, Weapon::Pistol, 1., false, false, 7);
        calm(&mut f, 0.2);
        assert!(f.now.is_none() && f.shots == 1);
        for i in 1..clip(Weapon::Pistol).0 {
            assert!(f.now.is_none());
            f.step(dt, Weapon::Pistol, 1., false, false, i);
            f.step(dt, Weapon::Pistol, 0., false, false, i);
        }
        calm(&mut f, 0.8);
        assert!(matches!(f.now, Some((Act::Reload, ..))));
        // не дали дозарядить — вернётся к этому, дозарядил — счёт заново
        f.step(dt, Weapon::Pistol, 0., true, false, 1);
        calm(&mut f, 0.5);
        assert!(f.now.is_none() && f.shots > 0);
        calm(&mut f, 3.);
        assert!(f.shots == 0);
        // сам не крутит, только по просьбе; дважды подряд один вид не показывает
        calm(&mut f, 30.);
        assert!(f.now.is_none());
        let mut seen = vec![];
        for i in 0..20 {
            calm(&mut f, 3.);
            f.step(dt, Weapon::Pistol, 0., false, true, i * 7 / 3);
            seen.push(f.last);
        }
        assert!(seen.windows(2).all(|w| w[0] != w[1]) && (0..KINDS).all(|k| seen.contains(&k)), "{seen:?}");
    }
}
