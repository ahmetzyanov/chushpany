//! Заглушка мини-игры: зверьки бегают, через несколько секунд случайные места.
//! Используется, пока настоящая мини-игра не написана.
use bevy::prelude::*;

use super::{on_screen, playing, Game};
use crate::art::Art;
use crate::common::*;
use crate::scenery;

#[derive(Component, Clone)]
struct StubPlayer(usize);

pub fn register(app: &mut App, g: Game) {
    app.add_systems(OnEnter(g), move |mut commands: Commands, art: Res<Art>, roster: Res<Roster>| {
        scenery::spawn_yard_backdrop(&mut commands, DespawnOnExit(g));
        let n = roster.len();
        for i in 0..n {
            let x = -120.0 + 240.0 * (i as f32 + 0.5) / n as f32;
            let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, -40.0));
            commands.entity(e).insert((StubPlayer(i), DespawnOnExit(g)));
        }
    })
    .add_systems(
        Update,
        (
            (move |mut q: Query<(&StubPlayer, &mut Transform, &mut Critter)>, intents: Res<Intents>, time: Res<Time>| {
                for (p, mut tf, mut c) in &mut q {
                    let it = intents.get(p.0);
                    tf.translation += (it.mv * 60.0 * time.delta_secs()).extend(0.0);
                    tf.translation.x = tf.translation.x.clamp(-150.0, 150.0);
                    tf.translation.y = tf.translation.y.clamp(-80.0, 20.0);
                    c.anim = if it.mv.length() > 0.1 { Anim::Run } else { Anim::Idle };
                    if it.mv.x.abs() > 0.1 {
                        c.facing_left = it.mv.x < 0.0;
                    }
                }
            })
            .in_set(GameSet::Logic),
            (move |clock: Res<RoundClock>, roster: Res<Roster>, mut rng: ResMut<GameRng>, mut out: MessageWriter<RoundOver>, mut done: Local<bool>| {
                if clock.elapsed < 0.1 {
                    *done = false;
                }
                if !*done && clock.elapsed > 3.0 {
                    *done = true;
                    let mut order: Vec<usize> = roster.ids().collect();
                    rng.shuffle(&mut order);
                    out.write(RoundOver::from_order(&order, roster.len()));
                }
            })
            .in_set(GameSet::Logic),
        )
            .run_if(playing(g)),
    )
    .add_systems(
        Update,
        (move |roster: Res<Roster>, mut intents: ResMut<Intents>, mut rng: ResMut<GameRng>| {
            for i in roster.ids() {
                if roster.players[i].is_bot && rng.chance(0.05) {
                    intents.set(i, Intent { mv: Vec2::new(rng.range(-1., 1.), rng.range(-1., 1.)), ..default() });
                }
            }
        })
        .in_set(GameSet::Bots)
        .run_if(on_screen(g)),
    );
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<StubPlayer>();
}
