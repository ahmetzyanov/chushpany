use super::{Game, kit::End, playing};
use crate::{
    art::{Art, Sheet},
    audio::Sfx,
    common::*,
    flow::HudLine,
    palette, scenery,
};
use bevy::prelude::*;

const G: Game = Game::Raid;
const FLOOR: f32 = -33.;
const FINISH: f32 = 1140.;
const SPEED: f32 = 69.;
const GAPS: [(f32, f32); 6] = [(108., 138.), (283., 321.), (440., 474.), (590., 630.), (795., 828.), (990., 1030.)];
const GUNS: [f32; 5] = [211., 391., 550., 737., 928.];

#[derive(Clone, Default)]
struct Runner {
    x: f32,
    h: f32,
    vy: f32,
    reload: f32,
    dead: bool,
    falling: bool,
    finish: Option<f32>,
    hop: Early,
}

/// Бегут только вбок: зажатое заодно «вверх» или «вниз» скорость не отнимает.
fn run(it: &Intent) -> f32 {
    if it.digital && it.mv.x != 0. { it.mv.length() * it.mv.x.signum() } else { it.mv.x }
}

impl Runner {
    fn running(&self) -> bool {
        !self.dead && self.finish.is_none()
    }
    fn score(&self) -> f32 {
        if let Some(t) = self.finish {
            3. * FINISH - t
        } else if self.dead {
            self.x
        } else {
            FINISH + self.x
        }
    }
    fn step(&mut self, it: Intent, dt: f32) {
        if it.jump && self.h == 0. && self.vy == 0. {
            self.vy = 150.;
        }
        self.x = (self.x + run(&it) * SPEED * dt).max(0.);
        self.h += self.vy * dt - 160. * dt * dt;
        self.vy -= 320. * dt;
        if self.h <= 0. {
            if GAPS.iter().any(|&(a, b)| self.x > a && self.x < b) {
                self.dead = true;
                self.falling = true;
            } else {
                self.h = 0.;
                self.vy = 0.;
            }
        }
    }
    fn pilot(&self, skill: f32, i: usize) -> Intent {
        let jump = GAPS.iter().enumerate().any(|(k, &(a, _))| {
            let early = ((k * 7 + i * 3) % 11) as f32 * (1. - skill) * 2.5;
            (0. ..=10. + early).contains(&(a - self.x))
        });
        Intent {
            mv: Vec2::X * (0.86 + skill * 0.14),
            jump: jump && self.h == 0.,
            action_held: true,
            ..default()
        }
    }
}

#[derive(Clone)]
struct Gun {
    hp: u8,
    wait: f32,
}

#[derive(Clone)]
struct Shot {
    x: f32,
    h: f32,
    enemy: bool,
    range: f32,
}

#[derive(Resource, Clone)]
struct Course {
    runners: Vec<Runner>,
    guns: Vec<Gun>,
    shots: Vec<Shot>,
    end: End,
}

#[derive(Component, Clone)]
enum Part {
    Camera,
    Roof(f32),
    Turret(usize),
    Player(usize),
    Bullet(usize),
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, draw).chain().in_set(GameSet::Logic).run_if(playing(G)));
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut hud: ResMut<HudLine>) {
    scenery::backdrop(&mut commands, "roof", DespawnOnExit(G));
    let mut start = -40.;
    for (end, next) in GAPS.into_iter().chain([(FINISH + 160., 0.)]) {
        let x = (start + end) * 0.5;
        // Кромка крыши нарисована на 9% ниже верхней границы спрайта.
        commands.spawn((
            Part::Roof(x),
            Sprite {
                image: art.garages.clone(),
                custom_size: Some(Vec2::new(end - start, 66.)),
                ..default()
            },
            Transform::from_xyz(x - 120., FLOOR - 27., 1.),
            DespawnOnExit(G),
        ));
        for edge in [start + 2., end - 2.] {
            commands.spawn((
                Part::Roof(edge),
                Sprite::from_color(palette::RED, Vec2::new(3., 5.)),
                Transform::from_xyz(edge - 120., FLOOR - 2.5, 2.),
                DespawnOnExit(G),
            ));
        }
        start = next;
    }
    for (i, x) in GUNS.into_iter().enumerate() {
        commands
            .spawn((
                Part::Turret(i),
                art.prop(Sheet::Garden, 9, 24.),
                Transform::from_xyz(x - 120., FLOOR + 8., 4.),
                DespawnOnExit(G),
            ))
            .with_children(|p| {
                p.spawn((
                    Sprite::from_color(palette::INK, Vec2::new(11., 5.)),
                    Transform::from_xyz(-8., -2., 0.1),
                ));
                p.spawn((
                    Sprite::from_color(palette::RED, Vec2::new(3., 5.)),
                    Transform::from_xyz(-13., -2., 0.2),
                ));
            });
    }
    for (x, y, w, h, color) in [(FINISH, 20., 1.5, 40., palette::CREAM), (FINISH + 9., 34., 18., 12., palette::RED)] {
        commands.spawn((
            Part::Roof(x),
            Sprite::from_color(color, Vec2::new(w, h)),
            Transform::from_xyz(x - 120., FLOOR + y, 3.),
            DespawnOnExit(G),
        ));
    }
    // Сетевая сверка читает Transform чушпана. Сдвигаем только его родителя.
    let camera = commands
        .spawn((
            Part::Camera,
            Transform::from_xyz(-120., 0., 0.),
            Visibility::default(),
            DespawnOnExit(G),
        ))
        .id();
    for i in roster.ids() {
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(0., FLOOR));
        commands
            .entity(e)
            .remove::<YSort>()
            .insert((Part::Player(i), ChildOf(camera)))
            .with_children(|p| {
                p.spawn((art.prop(Sheet::Garden, 8, 13.), Transform::from_xyz(7., 5., 0.3)));
            });
    }
    commands.insert_resource(Course {
        runners: vec![Runner::default(); roster.len()],
        guns: vec![
            Gun {
                hp: 2 + roster.len() as u8 / 2,
                wait: 1.35
            };
            GUNS.len()
        ],
        shots: vec![],
        end: default(),
    });
    hud.0.clear();
}

fn bots(course: Res<Course>, roster: Res<Roster>, skill: Res<BotSkill>, mut intents: ResMut<Intents>) {
    for i in roster.ids().filter(|&i| roster.players[i].is_bot) {
        intents.set(i, course.runners[i].pilot(skill.get(i), i));
    }
}

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    intents: Res<Intents>,
    mut course: ResMut<Course>,
    mut sfx: MessageWriter<Sfx>,
    mut out: MessageWriter<RoundOver>,
) {
    if course.end.due(&clock) {
        out.write(RoundOver::from_scores(
            &course.runners.iter().map(Runner::score).collect::<Vec<_>>(),
        ));
    }
    if course.end.over() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let Course { runners, guns, shots, end } = &mut *course;
    for (i, r) in runners.iter_mut().enumerate() {
        if r.falling {
            r.h = (r.h - dt * 130.).max(-85.);
        }
        if !r.running() {
            continue;
        }
        let mut it = intents.get(i);
        it.jump = r.hop.take(it.jump, r.h == 0. && r.vy == 0., dt);
        if it.jump {
            sfx.write(Sfx::Jump);
        }
        r.step(it, dt);
        if r.dead {
            sfx.write(Sfx::Fail);
            continue;
        }
        if r.x >= FINISH {
            r.finish = Some(clock.elapsed - (r.x - FINISH) / (run(&it) * SPEED));
            sfx.write(Sfx::Win);
            continue;
        }
        r.reload -= dt;
        if (it.action || it.action_held) && r.reload <= 0. {
            shots.push(Shot {
                x: r.x + 6.,
                h: r.h + 6.,
                enemy: false,
                range: 164.,
            });
            r.reload = 0.24;
        }
    }
    for (gun, x) in guns.iter_mut().zip(GUNS) {
        if gun.hp == 0 || !runners.iter().any(|r| r.running() && (0. ..145.).contains(&(x - r.x))) {
            continue;
        }
        gun.wait -= dt;
        if gun.wait <= 0. {
            gun.wait = 1.3;
            shots.push(Shot {
                x: x - 10.,
                h: 6.,
                enemy: true,
                range: 200.,
            });
            sfx.write(Sfx::Whoosh);
        }
    }
    shots.retain_mut(|s| {
        let old = s.x;
        s.range -= (if s.enemy { 82. } else { 185. }) * dt;
        if s.range <= 0. {
            return false;
        }
        if s.enemy {
            s.x -= 82. * dt;
            let mut hit = false;
            for r in runners.iter_mut().filter(|r| r.running()) {
                if r.x >= s.x - 5. && r.x <= old + 5. && r.h < 9. {
                    r.dead = true;
                    hit = true;
                    sfx.write(Sfx::Fail);
                }
            }
            !hit && s.x > 0.
        } else {
            s.x += 185. * dt;
            for (gun, x) in guns.iter_mut().zip(GUNS) {
                if gun.hp > 0 && s.h < 16. && old <= x + 6. && s.x >= x - 6. {
                    gun.hp -= 1;
                    sfx.write(if gun.hp == 0 { Sfx::Splat } else { Sfx::Hit });
                    return false;
                }
            }
            s.x < FINISH
        }
    });
    for r in runners.iter_mut().filter(|r| r.running()) {
        if r.h < 14. && guns.iter().zip(GUNS).any(|(g, x)| g.hp > 0 && (r.x - x).abs() < 9.) {
            r.dead = true;
            sfx.write(Sfx::Fail);
        }
    }
    if runners.iter().all(|r| !r.running()) || clock.time_up() {
        end.mark(&clock);
    }
}

// Камера локальная. Коллизии и очки считаются только в координатах маршрута.
fn draw(
    mut commands: Commands,
    course: Res<Course>,
    roster: Res<Roster>,
    mut hud: ResMut<HudLine>,
    mut q: Query<(Entity, &Part, &mut Transform, Option<&mut Critter>, Option<&mut Sprite>)>,
) {
    let focus = roster.me().filter(|&i| course.runners[i].running()).unwrap_or_else(|| {
        roster
            .ids()
            .max_by(|&a, &b| {
                let key = |i: usize| (course.runners[i].running(), course.runners[i].x as i32);
                key(a).cmp(&key(b))
            })
            .unwrap()
    });
    let offset = (course.runners[focus].x + 58.).clamp(120., FINISH - 85.);
    let me = &course.runners[roster.me().unwrap_or(focus)];
    hud.0 = if let Some(t) = me.finish {
        format!("Финиш {t:.2} с")
    } else if me.dead {
        "Выбыл".into()
    } else {
        format!("{:.0} %", me.x / FINISH * 100.)
    };
    let mut count = 0;
    for (entity, part, mut tf, c, sprite) in &mut q {
        match *part {
            Part::Camera => tf.translation.x = -offset,
            Part::Roof(x) => tf.translation.x = x - offset,
            Part::Turret(i) => {
                let gun = &course.guns[i];
                tf.translation.x = GUNS[i] - offset;
                tf.scale = Vec3::splat(if gun.hp == 0 { 0. } else { 1. });
                sprite.unwrap().color = if gun.wait < 0.45 { palette::RED } else { Color::WHITE };
            }
            Part::Player(i) => {
                let r = &course.runners[i];
                let depth = (i % 4) as f32;
                tf.scale = Vec3::splat(if i == focus { 1. } else { 0.8 });
                tf.translation = Vec3::new(
                    r.x,
                    FLOOR + r.h + depth * 1.2,
                    if i == focus { 15. } else { 14. - depth + i as f32 * 0.01 },
                );
                c.unwrap().anim = if r.dead {
                    Anim::Fail
                } else if r.finish.is_some() {
                    Anim::Win
                } else {
                    Anim::Run
                };
            }
            Part::Bullet(i) => {
                if let Some(s) = course.shots.get(i) {
                    count += 1;
                    tf.translation = Vec3::new(s.x - offset, FLOOR + s.h, 16.);
                    *sprite.unwrap() = projectile(s);
                } else {
                    commands.entity(entity).despawn();
                }
            }
        }
    }
    for (i, s) in course.shots.iter().enumerate().skip(count) {
        commands.spawn((
            Part::Bullet(i),
            projectile(s),
            Transform::from_xyz(s.x - offset, FLOOR + s.h, 16.),
            DespawnOnExit(G),
        ));
    }
}

fn projectile(s: &Shot) -> Sprite {
    if s.enemy {
        Sprite::from_color(palette::RED, Vec2::splat(6.))
    } else {
        Sprite::from_color(palette::LAMP, Vec2::new(5., 2.))
    }
}

pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Course>();
    r.comp::<Part>();
}

#[test]
fn gaps_and_places() {
    let mut r = Runner::default();
    for _ in 0..1200 {
        r.step(r.pilot(1., 0), 1. / 60.);
        assert!(!r.dead);
        if r.x >= FINISH {
            break;
        }
    }
    assert!(r.x >= FINISH);
    let mut fallen = Runner { x: 107., ..default() };
    fallen.step(Intent { mv: Vec2::X, ..default() }, 0.05);
    assert!(fallen.dead);
    let finish = |t| {
        Runner {
            finish: Some(t),
            ..default()
        }
        .score()
    };
    assert!(finish(12.) > finish(13.) && finish(13.) > r.score() && r.score() > fallen.score());
}
