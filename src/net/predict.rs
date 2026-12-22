//! Предсказание своей ходьбы. По сети свой чушпан сдвигается только в кадре сервера, а это пинг
//! и ещё запас. Поэтому рисуем его там, куда его уже отправили нажатия, которые сервер ещё
//! не вернул (номер нажатия сервер отдаёт в кадре). Это только картинка: до тактов всё
//! возвращается как было, игра и отпечаток сдвига не видят.
//!
//! Скорость не прописана по играм, а измерена: как чушпан ходил в последних тактах при каком
//! нажатии (по осям, со знаком: «наоборот» тоже учтётся). Стены — там, где он упёрся.
use std::collections::VecDeque;

use bevy::prelude::*;

use crate::common::{Anim, Critter, Intent, Roster, YouMarker};
use crate::flow::AppState;

/// По скольким тактам меряем скорость: позиции бывают округлены до пикселя.
const SPAN: usize = 6;

#[derive(Resource, Default)]
pub struct Predict {
    seq: u16,
    /// Отправленные, но ещё не учтённые сервером нажатия: (номер, направление, сколько длилось, с).
    sent: VecDeque<(u16, Intent, f32)>,
    /// Последние такты: (место своего чушпана, его нажатие).
    hist: VecDeque<(Vec2, Vec2)>,
    /// Сдвиг за секунду на единицу нажатия по осям.
    gain: Vec2,
    /// Где чушпан упирался: x+, x-, y+, y-.
    walls: [Option<f32>; 4],
    /// Поправка, которую плавно гасим, чтобы промах предсказания не дёргал картинку.
    err: Vec2,
    who: Option<Entity>,
    /// Предсказанное место до тактов этого кадра.
    before: Option<Vec2>,
    /// Что подменили на кадр: вернуть до тактов.
    saved: Vec<(Entity, Transform)>,
    /// Звуки, которые нажатие уже сыграло в предсказании: (номер нажатия, звуки).
    pub early: Vec<(u16, Vec<crate::audio::Sfx>)>,
    /// Для лога: сумма промахов (пикс) и сколько раз сверяли.
    pub miss: (f32, u32),
}

impl Predict {
    /// Новое нажатие уходит на сервер: его номер.
    /// `view` — какой такт на экране; до такта лежит в `Intent::lag`, отставание посчитает `super::lag`.
    pub fn push(&mut self, it: Intent, dt: f32, view: u8) -> u16 {
        // 0 — «отпустил всё» от свёрнутой вкладки (сервер берёт его всегда), им не нумеруем
        self.seq = self.seq.wrapping_add(1).max(1);
        self.sent.push_back((self.seq, Intent { lag: view, ..it }, dt));
        if self.sent.len() > 256 {
            self.sent.pop_front();
        }
        self.seq
    }

    /// Ушедшие на сервер и ещё не учтённые нажатия, по порядку.
    pub fn unacked(&self) -> impl Iterator<Item = &(u16, Intent, f32)> {
        self.sent.iter()
    }

    /// Сервер учёл нажатия до `seq` включительно.
    pub fn ack(&mut self, seq: u16) {
        while self.sent.front().is_some_and(|s| seq.wrapping_sub(s.0) < 0x8000) {
            self.sent.pop_front();
        }
    }

    /// Нажатие `seq` сыграно по-настоящему: какие его звуки уже слышали.
    pub fn heard(&mut self, seq: u16) -> Vec<crate::audio::Sfx> {
        let mut out = vec![];
        self.early.retain_mut(|(s, v)| {
            let done = seq.wrapping_sub(*s) < 0x8000;
            if *s == seq {
                out.append(v);
            }
            !done
        });
        out
    }

    /// После такта: где свой чушпан и с каким нажатием он ходил.
    pub fn observe(&mut self, pos: Vec2, mv: Vec2) {
        self.hist.push_back((pos, mv));
        if self.hist.len() <= SPAN {
            return;
        }
        let (old, _) = self.hist.pop_front().unwrap();
        // нажатие всё время одно и то же — тогда сдвиг говорит о скорости
        if self.hist.iter().any(|(_, m)| (*m - mv).length() > 0.1) {
            return;
        }
        let v = (pos - old) * crate::net::proto::TICK_HZ as f32 / SPAN as f32;
        for ax in 0..2 {
            let (m, v) = (mv[ax], v[ax]);
            if m.abs() < 0.3 {
                continue;
            }
            let side = ax * 2 + (m < 0.0) as usize;
            if v.abs() < 1.0 {
                // давит, а не едет: стена (или стоим — тогда и предсказывать нечего)
                self.walls[side] = Some(pos[ax]);
                continue;
            }
            let g = v / m;
            if g.abs() < 400.0 {
                self.gain[ax] = if self.gain[ax] == 0.0 { g } else { self.gain[ax] * 0.7 + g * 0.3 };
            }
        }
        // ушли за «стену» — значит, её там нет
        for (side, w) in self.walls.iter_mut().enumerate() {
            let (ax, neg) = (side / 2, side % 2 == 1);
            if w.is_some_and(|w| if neg { pos[ax] < w - 0.5 } else { pos[ax] > w + 0.5 }) {
                *w = None;
            }
        }
    }

    /// Куда уедет чушпан от `pos`, когда сервер учтёт все отправленные нажатия и ещё `more`
    /// (нажатие × секунды: зажатое сейчас, на долю такта до следующего нажатия).
    pub fn ahead(&self, pos: Vec2, more: Vec2) -> Vec2 {
        let off: Vec2 = self.sent.iter().map(|(_, it, dt)| it.mv * self.gain * *dt).sum::<Vec2>() + more * self.gain;
        let mut p = pos + off;
        for (side, w) in self.walls.iter().enumerate() {
            let (ax, neg) = (side / 2, side % 2 == 1);
            if let Some(w) = *w {
                p[ax] = if neg { p[ax].max(w.min(pos[ax])) } else { p[ax].min(w.max(pos[ax])) };
            }
        }
        p
    }

    fn reset(&mut self, who: Option<Entity>) {
        *self = Predict { seq: self.seq, sent: std::mem::take(&mut self.sent), early: std::mem::take(&mut self.early), who, miss: self.miss, ..default() };
    }
}

/// Свой чушпан: в подвале с меткой, в мини-игре по номеру в составе.
pub(super) fn mine(world: &mut World) -> Option<(Entity, Vec2, Anim)> {
    let lobby = *world.resource::<State<AppState>>().get() == AppState::Lobby;
    let me = world.resource::<Roster>().me();
    let mut q = world.query::<(Entity, &Critter, &Transform, Has<YouMarker>)>();
    q.iter(world).find(|(_, c, _, m)| if lobby { *m } else { Some(c.player) == me }).map(|(e, c, t, _)| (e, t.translation.truncate(), c.anim))
}

/// CHUSHPANY_TRACE=1: что на экране у своего чушпана в этом кадре (время, такт, нажатие, место, разворот,
/// настоящее место, место первого чужого, доля такта своего, было ли новое: такт или ушедшее нажатие).
pub fn trace(world: &mut World, mv: Vec2, real: Option<Vec2>, own_t: f32, fresh: bool) {
    let (Some((e, shown, _)), Some(real)) = (mine(world), real) else { return };
    let mut q = world.query_filtered::<(&ChildOf, &Sprite), With<crate::common::CritterBody>>();
    let flip = q.iter(world).find(|(p, _)| p.parent() == e).is_some_and(|(_, s)| s.flip_x);
    let tick = world.resource::<super::Net>().tick;
    let mut q = world.query::<(Entity, &Critter, &Transform)>();
    let other = q.iter(world).find(|(o, ..)| *o != e).map_or(Vec2::ZERO, |(_, _, t)| t.translation.truncate());
    info!("TRACE {:.1} {tick} {:.0} {:.0} {:.2} {:.2} {} {:.2} {:.2} {:.2} {:.2} {own_t:.2} {}", super::ws::clock_ms(), mv.x, mv.y, shown.x, shown.y, flip as u8, real.x, real.y, other.x, other.y, fresh as u8);
}

/// До тактов: вернуть настоящие места и запомнить, где был предсказан чушпан.
pub fn restore(world: &mut World) {
    let saved = std::mem::take(&mut world.resource_mut::<Predict>().saved);
    for (e, t) in saved {
        if let Some(mut tf) = world.get_mut::<Transform>(e) {
            *tf = t;
        }
    }
    let me = mine(world);
    let mut p = world.resource_mut::<Predict>();
    p.before = me.filter(|m| Some(m.0) == p.who).map(|m| p.ahead(m.1, Vec2::ZERO));
}

/// После тактов этого кадра: что увидел такт (для оценки скорости).
pub fn after_tick(world: &mut World, mv: Vec2, seq: Option<u16>) {
    let me = mine(world);
    let mut p = world.resource_mut::<Predict>();
    if let Some(s) = seq {
        p.ack(s);
    }
    match me {
        Some((e, pos, _)) if Some(e) == p.who => p.observe(pos, mv),
        // другой чушпан (новая игра) — мерить заново
        other => p.reset(other.map(|m| m.0)),
    }
}

/// После тактов: нарисовать своего чушпана в предсказанном месте (стрелка встанет над ним сама),
/// ещё на `more` вперёд, до точки экрана (`k` точек в пикселе игры).
pub fn show(world: &mut World, dt: f32, more: Vec2, k: f32) {
    let Some((e, pos, anim)) = mine(world) else { return };
    let mut p = world.resource_mut::<Predict>();
    if Some(e) != p.who {
        p.reset(Some(e));
    }
    if matches!(anim, Anim::Fail | Anim::Hidden) {
        p.err = Vec2::ZERO;
        return;
    }
    // дальше своего рисуем здесь, по тактам его не сглаживаем
    world.resource_mut::<super::smooth::Covered>().0.insert(e);
    let mut p = world.resource_mut::<Predict>();
    let target = p.ahead(pos, Vec2::ZERO);
    // промах (сервер вернул не то, что предсказали): не прыгаем, а догоняем
    if let Some(b) = p.before.take() {
        let miss = b - target;
        p.miss.0 += miss.length();
        p.miss.1 += 1;
        p.err = if (p.err + miss).length() < 24.0 { p.err + miss } else { Vec2::ZERO };
    }
    p.err *= (-12.0 * dt).exp();
    let shift = super::smooth::snap(p.ahead(pos, more) + p.err, k) - pos;
    if shift == Vec2::ZERO {
        return;
    }
    let Some(t) = world.get::<Transform>(e).copied() else { return };
    world.resource_mut::<Predict>().saved = vec![(e, t)];
    world.get_mut::<Transform>(e).unwrap().translation += shift.extend(0.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Чушпан идёт вправо 60 пикс/с: оценка скорости ~60, сдвиг = неучтённые нажатия × скорость,
    /// у стены сдвиг не заходит за неё, подтверждённые нажатия из сдвига уходят.
    #[test]
    fn walk_ahead() {
        let mut p = Predict::default();
        let mut x = 0.0;
        for _ in 0..20 {
            x += 1.0;
            p.observe(Vec2::new(x, 0.0), Vec2::X);
        }
        assert!((p.gain.x - 60.0).abs() < 1.0, "{:?}", p.gain);
        assert_eq!(p.gain.y, 0.0);
        for _ in 0..6 {
            p.push(Intent { mv: Vec2::X, ..default() }, 1.0 / 60.0, 0);
        }
        assert!((p.ahead(Vec2::ZERO, Vec2::ZERO).x - 6.0).abs() < 0.1, "{:?}", p.ahead(Vec2::ZERO, Vec2::ZERO));
        // седьмое ушло, сервер подтвердил по третье: в пути четыре
        let s = p.push(Intent { mv: Vec2::X, ..default() }, 1.0 / 60.0, 0);
        p.ack(s.wrapping_sub(4));
        assert!((p.ahead(Vec2::ZERO, Vec2::ZERO).x - 4.0).abs() < 0.1, "{:?}", p.ahead(Vec2::ZERO, Vec2::ZERO));
        // упёрлись в стену на x = 20
        for _ in 0..8 {
            p.observe(Vec2::new(20.0, 0.0), Vec2::X);
        }
        assert_eq!(p.ahead(Vec2::new(20.0, 0.0), Vec2::ZERO).x, 20.0);
        // назад от стены — едем
        assert!(p.ahead(Vec2::new(20.0, 0.0), Vec2::ZERO).x <= 20.0);
        // номера по кругу
        let mut q = Predict { seq: u16::MAX - 1, ..default() };
        let a = q.push(Intent { mv: Vec2::X, ..default() }, 0.1, 0);
        let b = q.push(Intent { mv: Vec2::X, ..default() }, 0.1, 0);
        let _c = q.push(Intent { mv: Vec2::X, ..default() }, 0.1, 0);
        // 0 пропускаем: им свёрнутая вкладка шлёт «отпустил всё»
        assert_eq!((a, b), (u16::MAX, 1));
        q.ack(b);
        assert_eq!(q.sent.len(), 1);
    }
}
