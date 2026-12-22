//! Сглаживание между тактами. По сети мир меняется только в такте, 60 раз в секунду, а экран рисует
//! сколько может (120, 144, 240 Гц): без сглаживания лишние кадры повторяют прошлый, и на 144 Гц
//! движение ещё и дёргается. Как `partialTick` в Minecraft: после каждого такта запоминаем места, а
//! перед отрисовкой ставим сущности в точку между двумя последними тактами по доле прошедшего такта.
//!
//! Это только картинка. До тактов места возвращаются бит в бит: в мини-играх `Transform` чушпана —
//! само состояние игры, он идёт в отпечаток. Что рисует предсказание (тень или своя ходьба), оно
//! сглаживает само, здесь его не трогаем (`Covered`).
use std::sync::OnceLock;

use bevy::ecs::entity::{EntityHashMap, EntityHashSet};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::common::{Particle, YouArrow, H, W};

/// Сдвиг за такт больше этого (пикс игры) — прыжок: новый раунд, возрождение. Не сглаживаем.
pub const JUMP: f32 = 16.0;

/// Для проверок: `CHUSHPANY_SMOOTH=0` — картинка по тактам, как раньше.
pub fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHUSHPANY_SMOOTH").map_or(true, |v| v != "0"))
}

#[derive(Resource, Default)]
pub struct Smooth {
    /// Места после предпоследнего и последнего такта.
    prev: EntityHashMap<Vec3>,
    cur: EntityHashMap<Vec3>,
    /// Что подменили на кадр: вернуть до тактов.
    saved: Vec<(Entity, Vec3)>,
}

impl Smooth {
    /// В последнем такте сущность прыгнула и по-настоящему (новый раунд, возрождение).
    pub fn jumped(&self, e: Entity) -> bool {
        matches!((self.prev.get(&e), self.cur.get(&e)), (Some(a), Some(b)) if a.truncate().distance(b.truncate()) > JUMP)
    }
}

/// Сущности, которые в этом кадре рисует предсказание: их по тактам не сглаживаем.
#[derive(Resource, Default)]
pub struct Covered(pub EntityHashSet);

/// После такта: запомнить, где что стоит. Частицы летят сами каждый кадр, стрелку ставит кадр.
pub fn after_tick(world: &mut World) {
    if world.resource::<super::Net>().catching_up() {
        let mut s = world.resource_mut::<Smooth>();
        s.prev.clear();
        s.cur.clear();
        return;
    }
    let mut cur = std::mem::take(&mut world.resource_mut::<Smooth>().prev);
    cur.clear();
    let mut q = world.query_filtered::<(Entity, &Transform), (Without<Node>, Without<Particle>, Without<YouArrow>)>();
    cur.extend(q.iter(world).map(|(e, t)| (e, t.translation)));
    let mut s = world.resource_mut::<Smooth>();
    s.prev = std::mem::replace(&mut s.cur, cur);
}

/// Сколько точек экрана в пикселе игры (как `flow::pixel_perfect`); без окна — 4, как у снимков.
pub fn screen_k(world: &mut World) -> f32 {
    // в объёме точка экрана вблизи мельче единицы игры, а до какой округлять — зависит от дальности: не округляем
    let mut cams = world.query::<&Projection>();
    if cams.iter(world).any(|p| matches!(p, Projection::Perspective(_))) {
        return 1000.0;
    }
    let mut q = world.query_filtered::<&Window, With<PrimaryWindow>>();
    q.iter(world).next().map_or(4.0, |w| (w.physical_width() as f32 / W).min(w.physical_height() as f32 / H).max(0.25))
}

/// До точки экрана: спрайт не дрожит на полпикселя между кадрами.
pub fn snap(v: Vec2, k: f32) -> Vec2 {
    (v * k).round() / k
}

/// Точка между `a` и `b` на доле `t`, до точки экрана; прыжок — `None`.
pub fn between(a: Vec3, b: Vec3, t: f32, k: f32) -> Option<Vec3> {
    if a.truncate().distance(b.truncate()) > JUMP {
        return None;
    }
    let v = a.lerp(b, t);
    Some(snap(v.truncate(), k).extend(v.z))
}

/// Перед отрисовкой: подтверждённое — в точку между двумя последними тактами (`t` — доля такта).
pub fn show(world: &mut World, t: f32, k: f32) {
    let Some(mut s) = world.remove_resource::<Smooth>() else { return };
    let cover = world.remove_resource::<Covered>().unwrap_or_default();
    for (e, &b) in &s.cur {
        let Some(&a) = s.prev.get(e) else { continue };
        if a == b || cover.0.contains(e) {
            continue;
        }
        let Some(v) = between(a, b, t, k) else { continue };
        let Some(mut tf) = world.get_mut::<Transform>(*e) else { continue };
        // уже подменил кто-то другой — не трогаем
        if tf.translation != b {
            continue;
        }
        s.saved.push((*e, b));
        tf.translation = v;
    }
    world.insert_resource(cover);
    world.insert_resource(s);
}

/// До тактов: вернуть настоящие места.
pub fn restore(world: &mut World) {
    let saved = std::mem::take(&mut world.resource_mut::<Smooth>().saved);
    for (e, v) in saved {
        if let Some(mut tf) = world.get_mut::<Transform>(e) {
            tf.translation = v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Между тактами — точка на доле такта до точки экрана; прыжок и предсказанное не трогаем;
    /// возврат — бит в бит.
    #[test]
    fn smooth_restores_exactly() {
        let mut w = World::new();
        w.init_resource::<super::super::Net>();
        w.init_resource::<Smooth>();
        w.init_resource::<Covered>();
        let walk = w.spawn(Transform::from_xyz(0.0, 0.0, 1.0)).id();
        let jump = w.spawn(Transform::from_xyz(0.0, 0.0, 1.0)).id();
        let mine = w.spawn(Transform::from_xyz(0.0, 0.0, 1.0)).id();
        let set = |w: &mut World, e: Entity, x: f32| w.get_mut::<Transform>(e).unwrap().translation.x = x;
        after_tick(&mut w);
        let real = 1.2_f32 + 1e-7;
        set(&mut w, walk, real);
        set(&mut w, jump, 30.0);
        set(&mut w, mine, 1.2);
        after_tick(&mut w);
        w.resource_mut::<Covered>().0.insert(mine);
        show(&mut w, 0.5, 4.0);
        let x = |w: &World, e: Entity| w.get::<Transform>(e).unwrap().translation.x;
        // 0.6 → до четверти пикселя игры (k = 4)
        assert_eq!(x(&w, walk), 0.5);
        assert_eq!(x(&w, jump), 30.0);
        assert_eq!(x(&w, mine), 1.2);
        restore(&mut w);
        assert_eq!(x(&w, walk).to_bits(), real.to_bits());
        assert_eq!(between(Vec3::ZERO, Vec3::X, 1.0, 6.0), Some(Vec3::X));
        assert_eq!(between(Vec3::ZERO, Vec3::X * 2.0, -0.25, 2.0), Some(Vec3::X * -0.5));
    }
}
