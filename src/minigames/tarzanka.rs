//! «Тарзанка»: по одной верёвке на чушпана. За каждый мах — одна попытка.
use bevy::prelude::*;
use std::f32::consts::TAU;

use super::{Game, on_screen, playing, kit::End};
use crate::art::{Art, Sheet};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;

const G: Game = Game::Tarzanka;
const LENGTH: f32 = 52.0;
const PERIOD: f32 = 3.2;
const FIRST: f32 = PERIOD / 2.0;
const GREEN: f32 = 0.62;
const LAND: f32 = -49.0;
const FLIGHT: f32 = 0.72;

#[derive(Clone, Default)]
struct Jumper {
    score: f32,
    jump: Option<(f32, Vec2, f32)>,
    bot_at: Option<f32>,
}

#[derive(Resource, Clone)]
struct Swing {
    players: Vec<Jumper>,
    peak: f32,
    end: End,
}

impl Swing {
    fn quality(&self, t: f32) -> f32 {
        ((t - self.peak) * TAU / PERIOD).cos_x().max(0.0)
    }

    fn width(&self) -> f32 {
        320.0 / self.players.len() as f32
    }

    fn anchor(&self, i: usize) -> Vec2 {
        Vec2::new(-160.0 + (i as f32 + 0.35) * self.width(), 46.0)
    }

    fn grip(&self, i: usize, t: f32) -> Vec2 {
        let angle = ((t - self.peak) * TAU / PERIOD).sin_x() * (self.width() * 0.005).min(0.65);
        self.anchor(i) + Vec2::new(angle.sin_x(), -angle.cos_x()) * LENGTH
    }

    fn landing(&self, i: usize, quality: f32) -> Vec2 {
        self.anchor(i) + Vec2::new(self.width() * (0.49 * quality - 0.05), LAND - 46.0)
    }
}

#[derive(Component, Clone)]
struct Rider(usize);
#[derive(Component, Clone)]
struct Rope(usize);
#[derive(Component, Clone)]
struct Signal(usize);

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, logic.in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, sync.in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>) {
    let scope = DespawnOnExit(G);
    let st = Swing { players: vec![Jumper::default(); roster.len()], peak: FIRST, end: default() };
    crate::scenery::backdrop(&mut commands, G.info().key, scope.clone());
    for i in roster.ids() {
        let anchor = st.anchor(i);
        commands.spawn((art.prop(Sheet::Rigging, 5, 11.0), Transform::from_translation(anchor.extend(9.5)), scope.clone()));
        commands.spawn((Rope(i), art.rope(LENGTH), Transform::default(), scope.clone()));
        let ring = Sprite { image: art.ring_hd.clone(), custom_size: Some(Vec2::splat(18.0)), ..default() };
        commands.spawn((Signal(i), ring, Transform::default(), scope.clone()));
        let target = st.landing(i, 0.85);
        commands.spawn((art.prop(Sheet::Teams, 10, (st.width() * 0.48).min(58.0)), Transform::from_xyz(target.x, LAND - (st.width() * 0.48).min(58.0) * 0.23, 3.0), scope.clone()));
        let e = spawn_critter(&mut commands, &art, &roster, i, anchor);
        commands.entity(e).insert((Rider(i), scope.clone())).remove::<YSort>();
    }
    commands.insert_resource(st);
}

fn bots(clock: Res<RoundClock>, roster: Res<Roster>, skill: Res<BotSkill>, mut st: ResMut<Swing>, mut intents: ResMut<Intents>, mut rng: ResMut<GameRng>) {
    let peak = st.peak;
    for (i, p) in st.players.iter_mut().enumerate() {
        if roster.players[i].is_bot {
            let at = p.bot_at.get_or_insert_with(|| peak + rng.range(-1.0, 1.0) * (0.64 - 0.48 * skill.get(i)));
            intents.set(i, Intent { action: p.jump.is_none() && clock.elapsed >= *at, ..default() });
        }
    }
}

fn logic(clock: Res<RoundClock>, intents: Res<Intents>, mut st: ResMut<Swing>, mut sfx: MessageWriter<Sfx>, mut out: MessageWriter<RoundOver>) {
    if st.end.over() {
        if st.end.due(&clock) {
            out.write(RoundOver::from_scores(&st.players.iter().map(|p| p.score).collect::<Vec<_>>()));
        }
        return;
    }
    let t = clock.elapsed;
    if t >= st.peak + PERIOD * 0.5 {
        st.peak += PERIOD;
        for p in &mut st.players {
            p.jump = None;
            p.bot_at = None;
        }
    }
    let q = st.quality(t);
    for i in 0..st.players.len() {
        if intents.get(i).action && st.players[i].jump.is_none() && t <= st.peak + PERIOD * 0.25 {
            let start = st.grip(i, t) - Vec2::Y * 17.0;
            st.players[i].jump = Some((t, start, q));
            if q >= GREEN {
                st.players[i].score += (q * 100.0).round();
            }
            sfx.write(if q >= GREEN { Sfx::Jump } else { Sfx::Fail });
        }
    }
    if clock.time_up() {
        st.end.mark(&clock);
    }
}

fn sync(
    clock: Res<RoundClock>, roster: Res<Roster>, st: Option<Res<Swing>>, mut hud: ResMut<HudLine>,
    mut riders: Query<(&Rider, &mut Transform, &mut Critter)>,
    mut ropes: Query<(&Rope, &mut Transform), Without<Rider>>,
    mut signals: Query<(&Signal, &mut Transform, &mut Sprite), (Without<Rider>, Without<Rope>)>,
    mut shadows: Query<&mut Visibility, With<CritterShadow>>,
) {
    let Some(st) = st else { return };
    let t = clock.elapsed;
    for mut v in &mut shadows {
        *v = Visibility::Hidden;
    }
    for (id, mut tf) in &mut ropes {
        let a = st.anchor(id.0);
        let b = st.grip(id.0, t);
        tf.translation = a.midpoint(b).extend(9.0);
        tf.rotation = Quat::from_rotation_z((b - a).to_angle());
    }
    for (id, mut tf, mut sprite) in &mut signals {
        tf.translation = st.grip(id.0, t).extend(14.0);
        sprite.color = if st.players[id.0].jump.is_some() { Color::NONE } else if st.quality(t) >= GREEN { Color::srgb(0.26, 1.0, 0.36) } else { palette::RED };
    }
    for (id, mut tf, mut c) in &mut riders {
        let i = id.0;
        let pos = if let Some((at, start, q)) = st.players[i].jump {
            let u = ((t - at) / FLIGHT).clamp(0.0, 1.0);
            let mut target = st.landing(i, q);
            if q < GREEN {
                target.y = -81.0;
            }
            c.anim = if u < 1.0 { Anim::Run } else if q >= GREEN { Anim::Win } else { Anim::Fail };
            start.lerp(target, u) + Vec2::Y * (120.0 * u * (1.0 - u))
        } else {
            c.anim = Anim::Carry;
            st.grip(i, t) - Vec2::Y * 17.0
        };
        tf.translation = pos.extend(12.0);
    }
    let best = st.players.iter().map(|p| p.score).fold(0.0, f32::max);
    hud.0 = roster.me().map_or_else(|| format!("Лучший {best}"), |i| format!("Ты: {} · лучший {best}", st.players[i].score));
}

#[test]
fn green_window_repeats_and_rewards_precise_jumps() {
    let st = Swing { players: vec![Jumper::default(); 10], peak: FIRST, end: default() };
    assert!(st.quality(FIRST - 0.6) < GREEN);
    assert!(st.quality(FIRST - 0.3) >= GREEN);
    assert_eq!(st.quality(FIRST), st.quality(FIRST + PERIOD));
    for i in 0..10 {
        assert!(st.landing(i, GREEN).x < st.landing(i, 1.0).x);
        assert!(st.landing(i, 1.0).x < -160.0 + (i + 1) as f32 * st.width());
    }
}

pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Rider>();
    r.comp::<Rope>();
    r.comp::<Signal>();
    r.res::<Swing>();
}
