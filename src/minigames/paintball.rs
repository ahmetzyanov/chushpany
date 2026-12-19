use super::{Game, kit::*, playing};
use crate::{
    art::{Art, Sheet},
    audio::Sfx,
    common::*,
    flow::HudLine,
    palette, scenery,
};
use bevy::prelude::*;

const G: Game = Game::Paintball;
const CENTER: Vec2 = Vec2::new(0., -12.);
const FIELD: Vec2 = Vec2::new(150., 64.);

#[derive(Clone, Default)]
struct Fighter {
    hp: u8,
    immune: f32,
    out: Option<f32>,
}

#[derive(Resource, Clone)]
struct Arena {
    players: Vec<Fighter>,
    end: End,
}

#[derive(Component, Clone)]
struct Pellet {
    owner: usize,
    velocity: Vec2,
}

#[derive(Component, Clone)]
struct Edge(Vec2);

#[derive(Component, Clone)]
struct Health(usize);

#[derive(Component, Clone)]
struct Gun;

fn bounds(t: f32) -> Vec2 {
    FIELD * ((31. - t) / 23.).clamp(0., 1.)
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, display).chain().in_set(GameSet::Logic).run_if(playing(G)));
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut hud: ResMut<HudLine>) {
    scenery::backdrop(&mut commands, G.info().key, DespawnOnExit(G));
    for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        commands.spawn((
            Edge(d),
            Sprite::from_color(palette::RED, d.abs() + d.perp().abs() * FIELD * 2.),
            Transform::from_translation((CENTER + d * FIELD).extend(2.)),
            DespawnOnExit(G),
        ));
    }
    for i in roster.ids() {
        let dir = Vec2::from_angle(std::f32::consts::TAU * i as f32 / roster.len() as f32);
        let e = spawn_critter(&mut commands, &art, &roster, i, CENTER + dir * FIELD * 0.82);
        commands.entity(e).insert((Body::new(i), DespawnOnExit(G))).with_children(|p| {
            p.spawn((
                Health(i),
                Sprite::from_color(roster.players[i].color, Vec2::new(12., 1.5)),
                Transform::from_xyz(0., 20., 1.),
            ));
            let mut gun = art.prop(Sheet::Garden, 8, 12.);
            gun.flip_x = dir.x > 0.;
            p.spawn((Gun, gun, Transform::from_xyz(-dir.x.signum() * 6., 5., 0.5)));
        });
    }
    commands.insert_resource(Arena {
        players: vec![Fighter { hp: 3, ..default() }; roster.len()],
        end: default(),
    });
    hud.0.clear();
}

fn bots(roster: Res<Roster>, skill: Res<BotSkill>, clock: Res<RoundClock>, mut intents: ResMut<Intents>, q: Query<(&Body, &Transform)>) {
    for (b, tf) in &q {
        if !roster.players[b.i].is_bot || b.out {
            continue;
        }
        let t = clock.elapsed * (1.2 + skill.get(b.i)) + b.i as f32 * 2.4;
        let goal = CENTER + bounds(clock.elapsed + 1.) * Vec2::from_angle(t) * 0.68;
        intents.set(
            b.i,
            Intent {
                mv: (goal - pos(tf)).normalize_or_zero() * (0.55 + 0.45 * skill.get(b.i)),
                action_held: t.sin() < skill.get(b.i),
                ..default()
            },
        );
    }
}

// Ближайшая точка отрезка: быстрый шарик не пролетает сквозь цель между кадрами.
fn contact(start: Vec2, step: Vec2, target: Vec2) -> Option<f32> {
    let t = ((target - start).dot(step) / step.length_squared().max(0.0001)).clamp(0., 1.);
    ((start + step * t).distance_squared(target) <= 36.).then_some(t)
}

#[allow(clippy::too_many_arguments)]
fn logic(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    intents: Res<Intents>,
    mut arena: ResMut<Arena>,
    mut q: Query<(&mut Body, &mut Transform, &mut Critter)>,
    mut shots: Query<(Entity, &Pellet, &mut Transform), Without<Body>>,
    mut sfx: MessageWriter<Sfx>,
    mut hud: ResMut<HudLine>,
    mut out: MessageWriter<RoundOver>,
) {
    if arena.end.due(&clock) {
        out.write(by_survival(&arena.players.iter().map(|p| p.out).collect::<Vec<_>>(), |_| 0.));
    }
    if arena.end.over() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let mut list = sorted(&mut q);
    walk(&mut list, &intents, dt, 70., CENTER - FIELD, CENTER + FIELD, |_, _| 1.);
    let mut hits = vec![false; roster.len()];
    for (e, shot, mut tf) in &mut shots {
        let step = shot.velocity * dt;
        let victim = list
            .iter()
            .filter(|(b, _, _)| !b.out && b.i != shot.owner)
            .filter_map(|(b, t, _)| contact(pos(&tf), step, pos(t) + Vec2::Y * 6.).map(|d| (b.i, d)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        tf.translation += step.extend(0.);
        if let Some((i, _)) = victim {
            hits[i] = true;
        }
        if victim.is_some() || pos(&tf).abs().cmpgt(Vec2::new(160., 90.)).any() {
            commands.entity(e).despawn();
        }
    }
    let safe = bounds(clock.elapsed);
    for (b, t, c) in &mut list {
        if b.out {
            continue;
        }
        let f = &mut arena.players[b.i];
        f.immune -= dt;
        if f.immune <= 0. && (hits[b.i] || (pos(t) - CENTER).abs().cmpge(safe).any()) {
            f.hp -= 1;
            f.immune = 0.52;
            sfx.write(Sfx::Splat);
            if f.hp == 0 {
                b.out = true;
                f.out = Some(clock.elapsed);
                c.anim = Anim::Fail;
            }
        }
    }
    for k in 0..list.len() {
        let (b, t, _) = &list[k];
        if b.out {
            continue;
        }
        let p = pos(t);
        let Some(target) = list
            .iter()
            .filter(|(other, _, _)| !other.out && other.i != b.i)
            .map(|(_, tf, _)| pos(tf))
            .min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)))
        else {
            continue;
        };
        let (b, _, c) = &mut list[k];
        let dir = (target - p).normalize_or_zero();
        c.facing_left = dir.x < 0.;
        b.face = dir;
        let it = intents.get(b.i);
        if b.cd <= 0. && (it.action || it.action_held) {
            b.cd = 0.4;
            commands.spawn((
                Pellet {
                    owner: b.i,
                    velocity: dir * 175.,
                },
                Sprite::from_color(roster.players[b.i].color, Vec2::new(5., 2.6)),
                Transform::from_translation((p + Vec2::Y * 6.).extend(18.)).with_rotation(Quat::from_rotation_z(dir.to_angle())),
                DespawnOnExit(G),
            ));
            if roster.me() == Some(b.i) {
                sfx.write(Sfx::Click);
            }
        }
    }
    let alive = list.iter().filter(|(b, _, _)| !b.out).count();
    hud.0 = format!("В игре {alive}");
    if alive <= 1 || clock.time_up() {
        for (b, _, c) in &mut list {
            if !b.out {
                c.anim = Anim::Win;
            }
        }
        arena.end.mark(&clock);
    }
}

fn display(
    clock: Res<RoundClock>,
    arena: Res<Arena>,
    bodies: Query<&Body>,
    mut guns: Query<(&ChildOf, &mut Transform, &mut Sprite), With<Gun>>,
    mut edges: Query<(&Edge, &mut Transform, &mut Sprite), Without<Gun>>,
    mut bars: Query<(&Health, &mut Sprite), (Without<Edge>, Without<Gun>)>,
) {
    for (parent, mut tf, mut sprite) in &mut guns {
        let Ok(body) = bodies.get(parent.parent()) else { continue };
        let dir = body.face;
        tf.translation = (Vec2::Y * 6. + dir * 6.).extend(0.5);
        tf.rotation = Quat::from_rotation_z(dir.to_angle());
        sprite.flip_x = false;
        sprite.flip_y = dir.x < 0.;
        tf.scale = Vec3::splat(if body.out { 0. } else { 1. });
    }
    let safe = bounds(arena.end.at.unwrap_or(clock.elapsed));
    for (Edge(d), mut tf, mut sprite) in &mut edges {
        tf.translation = (CENTER + *d * safe).extend(2.);
        sprite.custom_size = Some(d.abs() * 1.4 + d.perp().abs() * safe * 2.);
    }
    for (Health(i), mut sprite) in &mut bars {
        let f = &arena.players[*i];
        sprite.custom_size = Some(Vec2::new(f.hp as f32 * 4., if f.immune > 0. { 3. } else { 1.5 }));
    }
}

pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Arena>();
    r.comp::<Pellet>();
    r.comp::<Edge>();
    r.comp::<Health>();
    r.comp::<Gun>();
}

#[test]
fn swept_hit_and_closing_arena() {
    assert!(contact(Vec2::ZERO, Vec2::X * 17., Vec2::X * 9.).is_some());
    assert!(contact(Vec2::ZERO, Vec2::X * 17., Vec2::Y * 7.).is_none());
    assert_eq!(bounds(0.), FIELD);
    assert_eq!(bounds(31.), Vec2::ZERO);
}
