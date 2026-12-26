//! Только отдельная веб-сборка для замеров. Обычная партия и сеть не меняют размер толпы.
use super::*;
use crate::{flow::Config, minigames::balkon::view::{Skin, Troupe}};
use bevy::{platform::time::Instant, render::{Render, RenderApp, RenderSystems}};
use rand::{SeedableRng, rngs::StdRng};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/tools/dvoyniki.js")]
extern "C" {
    fn count() -> usize;
    fn decisions() -> u32;
    fn mode() -> String;
    fn begin();
    fn stage(name: &str, ms: f64);
    fn world(seconds: f32, ready: usize, visible: usize, scale: f32);
    fn prepared();
    fn submitted();
}

const SEED: u32 = 42;

fn game() -> Option<Game> {
    if count() == 0 {
        return None;
    }
    Game::from_key(&mode()).filter(|g| g.deep())
}

/// Внешность соперников лобби выбирает своим генератором, отдельно от GameRng.
pub(crate) fn lobby_seed() -> Option<u32> {
    game().map(|_| SEED)
}

pub(crate) fn configure(cfg: &mut Config) {
    if let Some(g) = game() {
        cfg.only_game = Some(g);
        cfg.autoplay = true;
        cfg.bots = Some(if g == G { 1 } else { count() });
        cfg.rounds = Some(1);
        cfg.repeats = Some(1);
    }
}

pub(super) fn scenario(n: usize, rng: &mut GameRng) -> Option<Yard> {
    let bots = count();
    if bots == 0 {
        return None;
    }
    assert_eq!(n, 2);
    rng.0 = StdRng::seed_from_u64(SEED.into());
    let mut yard = Yard::with_count(n, bots + 1, rng);
    // Одна и та же сетка при любом размере толпы.
    yard.mask = (0, 1);
    let seed = decisions();
    if seed != 0 {
        rng.0 = StdRng::seed_from_u64(seed.into());
    }
    Some(yard)
}

pub(super) fn install(app: &mut App) {
    let Some(g) = game() else { return };
    if app.get_sub_app(RenderApp).is_none() {
        return;
    }
    app.insert_resource(GameRng(StdRng::seed_from_u64(SEED.into())))
        .add_systems(First, || begin())
        .add_systems(Last, sample.run_if(super::super::on_screen(g)));
    app.sub_app_mut(RenderApp).add_systems(Render, (
        (|| prepared()).after(RenderSystems::Prepare).before(RenderSystems::Render),
        (|| submitted()).after(RenderSystems::Render).before(RenderSystems::Cleanup),
    ));
}

fn sample(clock: Res<RoundClock>, troupe: Res<Troupe>, skins: Query<&ViewVisibility, With<Skin>>, sharp: Res<crate::sharp::Sharp>) {
    let ready = troupe.gait.iter().filter(|g| g.look.is_some()).count();
    world(clock.elapsed, ready, skins.iter().filter(|v| v.get()).count(), sharp.part);
}

pub(crate) struct Timer(&'static str, Instant);

impl Timer {
    pub(crate) fn new(name: &'static str) -> Self {
        Self(name, Instant::now())
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        stage(self.0, self.1.elapsed().as_secs_f64() * 1000.);
    }
}
