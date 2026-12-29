//! Выбор остаётся на этом экране. По сети едет один номер, а движение и момент глотка
//! у всех идут по одним часам симуляции, в том числе у вошедшего посреди движения.
use crate::{audio::Sfx, minigames::Game};

pub mod props;
pub mod wheel;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Wave,
    Beer,
    Shame,
    Dance,
    Facepalm,
    Cigar,
    PlayDead,
    Innocent,
    Squat,
    /// Только у холодильника. После дверцы и полки играет обычная банка.
    Fridge,
}

pub const CLAPS: [f32; 3] = [0.68, 1.64, 2.60];
pub const CRACK: f32 = 1.16;
pub const FETCH: f32 = 1.80;
pub const GRAB: f32 = 1.24;
pub const POP: f32 = 0.72;
pub const SIP: f32 = 1.68;
const DRAW: f32 = 0.80;
pub const PUFF: f32 = 1.10;
const EXHALE: f32 = 1.72;

impl Gesture {
    pub const WHEEL: [Self; 9] =
        [Self::Wave, Self::Beer, Self::Shame, Self::Dance, Self::Facepalm, Self::Cigar, Self::PlayDead, Self::Innocent, Self::Squat];

    pub fn from_pick(pick: u8) -> Option<Self> {
        Self::WHEEL.get(pick as usize).copied()
    }

    pub fn looping(self) -> bool {
        matches!(self, Self::Dance | Self::Squat)
    }

    /// Для повторяющихся жестов — длина одного полного цикла.
    pub fn duration(self) -> f32 {
        match self {
            Self::Wave => 2.2,
            Self::Shame => 3.45,
            Self::PlayDead => 3.65,
            Self::Innocent => 3.4,
            Self::Squat => 2.2,
            Self::Dance => std::f32::consts::PI,
            Self::Facepalm => 2.4,
            Self::Cigar => 3.45,
            Self::Beer => 2.85,
            Self::Fridge => FETCH + Self::Beer.duration(),
        }
    }

    pub fn allowed(game: Game) -> bool {
        game.deep() && !matches!(game, Game::Zhiguli | Game::Rally | Game::Glide | Game::Surf | Game::Kanat | Game::Neglushi)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play {
    pub what: Gesture,
    pub t: f32,
}

impl Play {
    pub fn advance(mut self, dt: f32) -> Option<Self> {
        self.t += dt;
        let span = self.what.duration();
        if !self.what.looping() {
            return (self.t < span).then_some(self);
        }
        // Первый круг включает вход в позу. Оставляем часы в пределах
        // второго круга, чтобы не накапливать погрешность и не вставать на стыке.
        if self.t >= 2. * span {
            self.t = span + self.t % span;
        }
        Some(self)
    }

    pub fn weight(self) -> f32 {
        let enter = ease(0., 0.34, self.t);
        if self.what.looping() { enter } else { enter * ease(0., 0.34, self.what.duration() - self.t) }
    }

    pub fn seed_time(self) -> f32 {
        self.t % Gesture::Squat.duration()
    }

    pub fn beer_time(self) -> Option<f32> {
        match self.what {
            Gesture::Fridge => Some(self.t - FETCH),
            Gesture::Beer => Some(self.t),
            _ => None,
        }
    }
    /// Между кадрами могли прийти несколько тактов. При входе посреди жеста
    /// уже прошедшие звуки оставляем в прошлом.
    pub fn sounds(self, last: Option<Self>, mut play: impl FnMut(Sfx)) {
        let Some(last) = last.filter(|p| p.what == self.what) else { return };
        if self.what == Gesture::Squat {
            let (from, to) = (last.seed_time(), self.seed_time());
            if (from < CRACK && to >= CRACK) || (to < from && (from < CRACK || to >= CRACK)) {
                play(Sfx::Seed);
            }
            return;
        }
        let crossed = |at| last.t < at && self.t >= at;
        if self.beer_time().is_some() {
            let start = if self.what == Gesture::Fridge { FETCH } else { 0. };
            if crossed(start + POP) {
                play(Sfx::Click);
                play(Sfx::Hiss);
            }
            if crossed(start + SIP) {
                play(Sfx::Gulp);
            }
        } else if self.what == Gesture::Shame {
            for at in CLAPS {
                if crossed(at) {
                    play(Sfx::Clap);
                }
            }
        } else if self.what == Gesture::Innocent && crossed(0.78) {
            play(Sfx::Whistle);
        } else if self.what == Gesture::PlayDead && crossed(0.39) {
            play(Sfx::Thud);
        } else if self.what == Gesture::Cigar {
            if crossed(DRAW) {
                play(Sfx::CigarDraw);
            }
            if crossed(EXHALE) {
                play(Sfx::CigarExhale);
            }
        }
    }

    pub fn fetch(self) -> bool {
        self.what == Gesture::Fridge && self.t < FETCH
    }
}

pub fn ease(lo: f32, hi: f32, t: f32) -> f32 {
    let k = ((t - lo) / (hi - lo)).clamp(0., 1.);
    k * k * (3. - 2. * k)
}

#[test]
fn seed_sound_survives_loop_boundaries() {
    let mut p = Play { what: Gesture::Squat, t: 0. };
    let mut count = 0;
    for _ in 0..2200 {
        let next = p.advance(0.01).unwrap();
        next.sounds(Some(p), |s| {
            assert_eq!(s, Sfx::Seed);
            count += 1;
        });
        p = next;
    }
    assert_eq!(count, 10);
}

#[test]
fn sounds_follow_contact_once_even_when_frames_skip_or_repeat() {
    let hear = |what| {
        let mut sounds = vec![];
        let mut last = None;
        for t in [0., 0.6, 0.6, 1.8, 2.4, 2.9, 4.1] {
            let frame = Play { what, t };
            frame.sounds(last, |s| sounds.push(s));
            last = Some(frame);
        }
        sounds
    };
    assert_eq!(hear(Gesture::Shame), [Sfx::Clap; 3]);
    assert_eq!(hear(Gesture::PlayDead), [Sfx::Thud]);
    assert_eq!(hear(Gesture::Innocent), [Sfx::Whistle]);
    assert_eq!(hear(Gesture::Squat), [Sfx::Seed; 2]);
    assert_eq!(hear(Gesture::Cigar), [Sfx::CigarDraw, Sfx::CigarExhale]);
    assert_eq!(hear(Gesture::Beer), [Sfx::Click, Sfx::Hiss, Sfx::Gulp]);
    assert_eq!(hear(Gesture::Beer), hear(Gesture::Fridge));
    Play { what: Gesture::Beer, t: 2. }.sounds(None, |_| panic!("звук до подключения"));
}

#[test]
fn cigar_draw_and_smoke_have_separate_cues() {
    let cigar = |t| Play { what: Gesture::Cigar, t };
    let mut sounds = vec![];
    cigar(PUFF).sounds(Some(cigar(0.)), |s| sounds.push(s));
    assert_eq!(sounds, [Sfx::CigarDraw]);
    sounds.clear();
    cigar(PUFF).sounds(None, |s| sounds.push(s));
    cigar(EXHALE).sounds(Some(cigar(PUFF)), |s| sounds.push(s));
    assert_eq!(sounds, [Sfx::CigarExhale]);
}
