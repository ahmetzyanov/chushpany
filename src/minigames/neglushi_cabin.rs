//! Одна панель на двоих. Положение органов управления, зеркал и ленты магнитолы
//! считается в игре. Экран лишь ставит их на место и смешивает звук для своего слушателя.
use super::*;
use crate::van_sound::VanSfx;
use crate::zhiguli_car::{Body as Model, van::{DOORS, GLOVE_BOX, GLOVE_LID}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Control {
    Light,
    Power,
    Previous,
    Next,
    Horn,
    Mirror(u8),
    Pistol,
}
use Control::*;

pub(super) const SWITCH: Vec3 = Vec3::new(1., 0.081, 1.218);
pub(super) const BUTTONS: [(Control, Vec3); 3] = [
    (Power, Vec3::new(0.973, -0.088, 1.111)),
    (Previous, Vec3::new(0.973, -0.182, 1.111)),
    (Next, Vec3::new(0.973, -0.275, 1.111)),
];
const PISTOL: Ware = Ware::Gun(Weapon::Pistol, 8);
const LIMIT: Vec2 = Vec2::new(0.32, 0.22);
/// Рывок должен начаться уже на упоре. Порог — радианы за такт и в секунду.
fn jerk(distance: f32, dt: f32) -> bool {
    distance > 0.115 && distance > dt * 7.
}

#[derive(Clone, Debug)]
pub(super) struct Cab {
    /// Выкл., габариты, ближний, дальний.
    pub lights: u8,
    pub radio: bool,
    pub track: usize,
    pub time: f32,
    pub lid: bool,
    pub pistol: bool,
    pub mirror: [Option<Vec2>; 2],
    /// Нажатая кнопка на каждом месте и остаток времени движения лапы.
    pub press: [Option<(Control, Vec3, f32)>; 2],
    /// Отскок на упоре крышки и двух зеркал.
    pub flex: [f32; 3],
    /// Куда идёт крышка после щелчка, пока за неё не потянули.
    swing: f32,
}

impl Default for Cab {
    fn default() -> Self {
        Self {
            lights: 2, radio: false, track: 0, time: 0., lid: true, pistol: true,
            mirror: [Some(Vec2::ZERO); 2], press: [None; 2], flex: [0.; 3], swing: 0.,
        }
    }
}

impl Cab {
    fn change_track(&mut self, step: usize) {
        self.track = (self.track + step) % crate::synth::PLAYLIST.len();
        self.time = 0.;
    }

    fn play(&mut self, dt: f32) {
        if self.radio {
            self.time += dt;
            let (bpm, bars) = crate::synth::PLAYLIST[self.track];
            let end = (60. / bpm) * 4. * bars as f32;
            if self.time >= end {
                let extra = self.time - end;
                self.change_track(1);
                self.time = extra;
            }
        }
        for slot in &mut self.press {
            if let Some((_, _, left)) = slot {
                *left -= dt;
                if *left <= 0. {
                    *slot = None;
                }
            }
        }
        for x in &mut self.flex {
            *x = (*x - dt * 3.).max(0.);
        }
    }
}

impl Run {
    pub(super) fn horn(&self) -> bool {
        self.driver().is_some_and(|i| self.crew[i].grip == Some(Hold::Panel(Horn)))
    }

    fn mirror_at(&self, k: usize) -> Vec3 {
        let h = DOORS[k];
        let p = Model::Gazelle.mirrors()[k + 1].0;
        let q = turn((p - h.hinge).truncate(), -self.van.doors[k].angle * h.hinge.y.signum());
        (h.hinge.truncate() + q).extend(p.z)
    }

    pub(super) fn cabin_spots(&self, i: usize, add: &mut impl FnMut(Hold, Vec2, f32, f32)) {
        let Stand::Seat(side @ 0..=1) = self.crew[i].stand else { return };
        let k = side as usize;
        add(Hold::Panel(Light), SWITCH.truncate(), SWITCH.z, 0.052);
        for (c, p) in BUTTONS {
            add(Hold::Panel(c), p.truncate(), p.z, 0.035);
        }
        if side == 0 {
            let h = Model::Gazelle.cab() + crate::zhiguli_car::wheel_at().translation / crate::zhiguli_car::U;
            add(Hold::Panel(Horn), h.truncate(), h.z, 0.078);
        }
        if self.cab.mirror[k].is_some() && self.van.doors[k].on {
            let p = self.mirror_at(k);
            add(Hold::Panel(Mirror(side)), p.truncate(), p.z, 0.094);
        }
        if self.cab.lid {
            // Ручка откидывается к пассажиру вместе с крышкой.
            let a = self.van.glove * 1.2;
            let grip = GLOVE_LID + Vec3::new(-0.10 * a.cos_x() - 0.20 * a.sin_x(), 0., 0.20 * a.cos_x() - 0.10 * a.sin_x());
            add(Hold::Glove, grip.truncate(), grip.z, 0.072);
        }
        if self.cab.pistol && self.van.glove >= 0.73 && self.crew[i].bag.contains(&None) {
            add(Hold::Panel(Pistol), GLOVE_BOX.truncate(), GLOVE_BOX.z + 0.07, 0.065);
        }
    }

    pub(super) fn cabin_press(&mut self, i: usize, h: Hold, firm: bool) {
        let Stand::Seat(side @ 0..=1) = self.crew[i].stand else { return };
        let k = side as usize;
        let Some((_, at, _)) = self.spots(i).into_iter().find(|s| s.0 == h) else { return };
        match h {
            Hold::Glove => {
                self.cab.swing = if self.van.glove < 0.5 { 1. } else { -1. };
                self.crew[i].grip = Some(h);
            }
            Hold::Panel(c) => {
                match c {
                    Light => self.cab.lights = (self.cab.lights + 1) % 4,
                    Power => self.cab.radio ^= true,
                    Previous => self.cab.change_track(crate::synth::PLAYLIST.len() - 1),
                    Next => self.cab.change_track(1),
                    Horn | Mirror(_) => {
                        self.crew[i].grip = Some(h);
                        // Клаксон звучит только под пальцем, никогда не защёлкивается.
                        self.crew[i].firm = firm && c != Horn;
                        return;
                    }
                    Pistol => {
                        self.cab.pistol = false;
                        self.things.push(Thing::new(PISTOL, At::Cargo, Vec2::ZERO));
                        self.pick(i, self.things.len() as u16 - 1);
                    }
                }
                self.crew[i].firm = false;
                self.cab.press[k] = Some((c, at, 0.18));
            }
            _ => return,
        }
        self.say(Fx::Cab(VanSfx::Latch));
    }

    fn strain(&mut self, k: usize) {
        if self.cab.flex[k] <= 0. {
            self.cab.flex[k] = 1.;
            self.say(Fx::Cab(VanSfx::Hinge));
        }
    }

    fn pull_lid(&mut self, i: usize, pull: f32, dt: f32) {
        if !self.cab.lid {
            return self.release(i);
        }
        self.crew[i].work += pull.abs();
        if self.crew[i].work < 0.035 {
            return;
        }
        self.cab.swing = 0.;
        if self.van.glove >= 1. && pull > 0. {
            if jerk(pull, dt) {
                self.cab.lid = false;
                // Под передними сиденьями нет физики пола. Вещи скользят в проход кузова.
                for (w, side) in [(Ware::Lid, -0.29), (PISTOL, -0.04)] {
                    if w == PISTOL && !std::mem::take(&mut self.cab.pistol) {
                        continue;
                    }
                    self.things.push(Thing { z: 0.48, vz: 0.55, vel: Vec2::new(-1.1, 0.18),
                        ..Thing::new(w, At::Cargo, Vec2::new(crew::WALL, side)) });
                }
                self.say(Fx::Cab(VanSfx::TornOff));
                return self.release(i);
            }
            self.strain(0);
        }
        self.van.glove = (self.van.glove + 1.65 * pull).clamp(0., 1.);
    }

    fn adjust_mirror(&mut self, i: usize, side: u8, d: Vec2, dt: f32) {
        let k = side as usize;
        let Some(at) = self.cab.mirror[k].filter(|_| self.van.doors[k].on) else { return self.release(i) };
        let mut push: f32 = 0.;
        for axis in 0..2 {
            if at[axis].abs() >= LIMIT[axis] {
                push = push.max(d[axis] * at[axis].signum());
            }
        }
        if jerk(push, dt) {
            self.cab.mirror[k] = None;
            let p = self.mirror_at(k);
            let outward = Vec2::Y * p.y.signum();
            let vel = self.van.flow(p.truncate()) + turn(outward * 2., self.van.yaw);
            self.things.push(Thing { vel, z: p.z, vz: 0.55, ..Thing::new(Ware::Mirror(side), At::World, self.van.world(p.truncate() + outward * 0.1)) });
            self.say(Fx::Cab(VanSfx::TornOff));
            self.release(i);
        } else {
            if push > 0. {
                self.strain(k + 1);
            }
            self.cab.mirror[k] = Some((at + d * 0.66).clamp(-LIMIT, LIMIT));
        }
    }

    pub(super) fn cabin_tick(&mut self, dt: f32) {
        self.cab.play(dt);
        for i in 0..self.crew.len() {
            let m = &self.crew[i];
            if !m.on || !m.works || !matches!(m.stand, Stand::Seat(0 | 1)) {
                continue;
            }
            match m.grip {
                Some(Hold::Glove) => self.pull_lid(i, -m.d.y, dt),
                Some(Hold::Panel(Mirror(side))) => self.adjust_mirror(i, side, m.d, dt),
                _ => {}
            }
        }
        if self.cab.swing != 0. {
            self.van.glove = (self.van.glove + self.cab.swing * dt * 5.).clamp(0., 1.);
            if self.van.glove == 0. || self.van.glove == 1. {
                self.cab.swing = 0.;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1. / 60.;

    fn rng() -> GameRng {
        GameRng(rand::SeedableRng::seed_from_u64(19))
    }

    fn pair() -> Run {
        Run::new(19, &[true; 2], &mut rng())
    }

    /// Целимся настоящим лучом и округляем взгляд как на проводе.
    fn aim(run: &Run, i: usize, h: Hold) -> Vec2 {
        let (_, p, _) = run.spots(i).into_iter().find(|s| s.0 == h).unwrap();
        paintball::pack(run.gaze(i, p))
    }

    fn press(run: &mut Run, i: usize, h: Hold) {
        let mut keys = [Intent::default(); 2];
        keys[i].aim = aim(run, i, h);
        run.tick(&keys, &mut rng(), DT);
        assert_eq!(run.target(i), Some(h), "место {i}, цель {h:?}");
        (keys[i].action, keys[i].action_held) = (true, true);
        run.tick(&keys, &mut rng(), DT);
    }

    #[test]
    fn both_seats_reach_every_switch_and_share_the_tape() {
        let mut r = pair();
        for i in 0..2 {
            let other = 1 - i;
            for h in [Hold::Key, Hold::Panel(Horn)] {
                assert_eq!(r.spots(i).iter().any(|s| s.0 == h), i == 0);
            }
            assert!(!r.spots(i).iter().any(|s| s.0 == Hold::Panel(Mirror(other as u8))));
            for lights in [3, 0, 1, 2] {
                press(&mut r, i, Hold::Panel(Light));
                assert_eq!(r.cab.lights, lights);
            }
            press(&mut r, i, Hold::Panel(Power));
            assert!(r.cab.radio);
            r.cabin_tick(0.5);
            press(&mut r, other, Hold::Panel(Power));
            let frozen = r.cab.time;
            r.cabin_tick(0.5);
            assert_eq!(r.cab.time, frozen);
            press(&mut r, i, Hold::Panel(Power));
            assert!(r.cab.time > frozen);
            press(&mut r, i, Hold::Panel(Next));
            assert_eq!((r.cab.track, r.cab.time), (1, DT));
            press(&mut r, i, Hold::Panel(Previous));
            assert_eq!((r.cab.track, r.cab.time), (0, DT));
            press(&mut r, i, Hold::Panel(Power));
            assert!(!r.cab.radio);
        }
        press(&mut r, 0, Hold::Panel(Horn));
        assert!(r.horn());
        r.tick(&[Intent::default(); 2], &mut rng(), DT);
        assert!(!r.horn());
    }

    #[test]
    fn mirror_requires_a_jerk_after_the_stop_and_moves_with_its_door() {
        let mut r = pair();
        for i in 0..2 {
            let control = Hold::Panel(Mirror(i as u8));
            press(&mut r, i, control);
            let initial = r.mirror_at(i);
            for _ in 0..120 {
                r.adjust_mirror(i, i as u8, Vec2::splat(0.02), DT);
            }
            for _ in 0..60 {
                r.adjust_mirror(i, i as u8, Vec2::ZERO, DT);
            }
            assert_eq!(r.cab.mirror[i], Some(LIMIT));
            r.van.doors[i].angle = 0.45;
            assert_ne!(initial, r.mirror_at(i));
            r.van.doors[i].on = false;
            assert!(!r.spots(i).iter().any(|s| s.0 == control));
            r.van.doors[i].on = true;
            assert_eq!(r.cab.mirror[i], Some(LIMIT));
            r.adjust_mirror(i, i as u8, Vec2::new(0.25, 0.), DT);
            assert_eq!(r.cab.mirror[i], None);
            assert!(!r.spots(i).iter().any(|s| s.0 == control));
            assert_eq!(r.things.iter().filter(|t| t.ware == Ware::Mirror(i as u8) && t.at == At::World).count(), 1);
            if i == 0 {
                assert_eq!(r.cab.mirror[1], Some(Vec2::ZERO));
            }
        }
    }

    #[test]
    fn repeated_opening_never_clones_the_pistol() {
        for take in [false, true] {
            let mut r = pair();
            let before = r.things.len();
            for j in 0..10 {
                press(&mut r, j % 2, Hold::Glove);
                r.release(j % 2);
                for _ in 0..18 { r.cabin_tick(DT); }
                assert_eq!(r.van.glove, (j % 2 == 0) as u8 as f32);
                assert!(r.cab.lid && r.cab.pistol);
            }
            assert_eq!(before, r.things.len());
            press(&mut r, 0, Hold::Glove);
            for _ in 0..90 { r.pull_lid(0, 0.02, DT); }
            assert_eq!(r.van.glove, 1.);
            assert!(r.cab.lid);
            if take {
                r.release(0);
                let mut its = [Intent::default(); 2];
                for (i, it) in its.iter_mut().enumerate() {
                    *it = Intent { action: true, action_held: true, aim: aim(&r, i, Hold::Panel(Pistol)), ..default() };
                }
                r.tick(&its, &mut rng(), DT);
                assert!(!r.cab.pistol);
            }
            r.pull_lid(0, 0.23, DT);
            assert!(!r.cab.lid && !r.cab.pistol);
            assert!(!r.spots(1).iter().any(|s| matches!(s.0, Hold::Glove | Hold::Panel(Pistol))));
            for ware in [Ware::Lid, PISTOL] {
                assert_eq!(r.things[before..].iter().filter(|t| t.ware == ware).count(), 1);
            }
        }
    }
}
