//! «Тащим диван»: у каждого свой подъезд. Один такт — одна ступенька.
use bevy::prelude::*;

use super::{on_screen, playing, Game};
use crate::art::{self, Art};
use crate::audio::Sfx;
use crate::common::*;
use crate::palette::*;
use crate::scenery;

const G: Game = Game::Divan;
const FLOORS: usize = 7;
/// Ступеней в одном пролёте (пролёт = этаж).
const STEPS: f32 = 6.0;
/// Сколько ступеней до верхнего этажа.
const TOP: f32 = (FLOORS - 1) as f32 * STEPS;
/// Высота этажа.
const FH: f32 = 60.0;
/// Ширина пролёта и его начало (в локальных координатах подъезда 0..160).
const SPAN: f32 = 100.0;
const LX0: f32 = 30.0;
/// Где на экране стоит лестница под диваном.
const ANCHOR: f32 = -58.0;
/// Период такта и полуширина окна попадания.
const BEAT: f32 = 0.62;
const WIN: f32 = 0.16;
/// Первый такт.
const LEAD: f32 = 1.2;
/// Бетон ступеней — в тон полу на рисунке подъезда.
const STEP: Color = Color::srgb(0.46, 0.43, 0.37);

#[derive(Default, Clone)]
struct Climb {
    steps: f32,
    shown: f32,
    finish: Option<f32>,
    pressed: bool,
    bot_at: f32,
}

impl Climb {
    fn score(&self) -> f32 {
        self.finish.map_or(self.steps, |t| TOP + G.info().limit - t)
    }
}

#[derive(Resource, Clone)]
struct Divan {
    players: Vec<Climb>,
    beat: f32,
    end: super::kit::End,
}

#[derive(Resource, Clone)]
struct DivanArt {
    digits: Vec<Handle<Image>>,
}

#[derive(Component, Clone)]
struct Stairwell(usize);
#[derive(Component, Clone)]
struct Sofa(usize);
#[derive(Component, Clone)]
struct Carrier(usize);
#[derive(Component, Clone)]
struct BeatMark(f32);
#[derive(Component, Clone)]
struct BeatBox;
#[derive(Component, Clone)]
struct FloorDigit(usize);

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, logic.in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, visuals.in_set(GameSet::Visual).run_if(on_screen(G)));
}

// ---------------------------------------------------------------- геометрия

/// Точка пути дивана (локально в подъезде) и направление пролёта.
fn path(p: f32) -> (Vec2, f32) {
    let p = p.clamp(0.0, TOP);
    let fl = (p / STEPS).floor().min((FLOORS - 2) as f32);
    let frac = p / STEPS - fl;
    let dir = if (fl as i32) % 2 == 0 { 1.0 } else { -1.0 };
    let x = if dir > 0.0 { LX0 + frac * SPAN } else { LX0 + SPAN - frac * SPAN };
    (Vec2::new(x, fl * FH + frac * FH), dir)
}

fn lane_x(i: usize, n: usize) -> f32 {
    -160.0 + 320.0 * i as f32 / n as f32
}

fn floor_of(prog: f32) -> usize {
    ((prog / STEPS + 1e-3).floor() as usize + 1).min(FLOORS)
}

// ---------------------------------------------------------------- сцена

fn build_art(images: &mut Assets<Image>) -> DivanArt {
    let w = [255u8, 255, 255];
    let d: [[&str; 5]; 10] = [
        ["www", "w.w", "w.w", "w.w", "www"],
        [".w.", "ww.", ".w.", ".w.", "www"],
        ["www", "..w", "www", "w..", "www"],
        ["www", "..w", ".ww", "..w", "www"],
        ["w.w", "w.w", "www", "..w", "..w"],
        ["www", "w..", "www", "..w", "www"],
        ["www", "w..", "www", "w.w", "www"],
        ["www", "..w", "..w", ".w.", ".w."],
        ["www", "w.w", "www", "w.w", "www"],
        ["www", "w.w", "www", "..w", "www"],
    ];
    let digits = d.iter().map(|g| art::make(images, g, &[('w', w)])).collect();
    DivanArt { digits }
}

fn lrect(p: &mut ChildSpawnerCommands, x: f32, y: f32, w: f32, h: f32, col: Color, z: f32) {
    // x,y — левый нижний угол в локальных координатах подъезда
    p.spawn((Sprite::from_color(col, Vec2::new(w, h)), Transform::from_xyz(x + w / 2.0, y + h / 2.0, z)));
}

#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    art: Res<Art>,
    roster: Res<Roster>,
    mut images: ResMut<Assets<Image>>,
    dart: Option<Res<DivanArt>>,
    mut ld: ResMut<art::ArtLoader>,
) {
    let wall = ld.map("divan");
    let dart = match dart {
        Some(d) => d.clone(),
        None => {
            let d = build_art(&mut images);
            commands.insert_resource(d.clone());
            d
        }
    };
    let n = roster.len();
    let scope = DespawnOnExit(G);

    let st = Divan { players: vec![Climb::default(); n], beat: LEAD, end: default() };
    let scale = 2.0 / n as f32;
    // небо за домом (видно над крышей)
    scenery::sky(&mut commands, scope.clone(), 320.0, 180.0, &[NIGHT, NIGHT, DUSK, DUSK, PLUM], -1.0);
    scenery::stars(&mut commands, scope.clone(), 5, 30, 90.0, -0.9);

    for t in 0..n {
        commands
            .spawn((Stairwell(t), Transform::from_xyz(lane_x(t, n), ANCHOR, 0.0).with_scale(Vec3::new(scale, 1.0, 1.0)), Visibility::default(), scope.clone()))
            .with_children(|p| {
                let roof = (FLOORS - 1) as f32 * FH + 52.0;
                // стены этажей — рисунок подъезда: в каждой подъезде листа три этажа по ~314 px
                let row_h = 941.0 / 3.0;
                for f in 0..FLOORS {
                    let row = (2 - f % 3) as f32;
                    let x0 = (t % 2) as f32 * 836.0;
                    p.spawn((
                        Sprite { image: wall.clone(), rect: Some(Rect::new(x0, row * row_h, x0 + 836.0, (row + 1.0) * row_h)), custom_size: Some(Vec2::new(160.0, FH)), ..default() },
                        Transform::from_xyz(80.0, f as f32 * FH + FH / 2.0, 1.0),
                    ));
                }
                // подвал
                lrect(p, 0.0, -80.0, 160.0, 80.0, Color::srgb(0.17, 0.14, 0.19), 0.5);
                // стены: внизу краска, сверху побелка
                for f in 0..FLOORS {
                    let y = f as f32 * FH;
                    // табличка с номером этажа
                    lrect(p, 26.0, y + 36.0, 9.0, 9.0, INK, 1.3);
                    lrect(p, 27.0, y + 37.0, 7.0, 7.0, CREAM, 1.31);
                    p.spawn((
                        Sprite { image: dart.digits[(f + 1) % 10].clone(), color: INK, ..default() },
                        Transform::from_xyz(30.5, y + 40.5, 1.32),
                    ));
                    // плиты площадок (кроме пролёта)
                    lrect(p, 0.0, y - 5.0, LX0, 5.0, STEP, 2.0);
                    lrect(p, LX0 + SPAN, y - 5.0, 160.0 - LX0 - SPAN, 5.0, STEP, 2.0);
                    lrect(p, 0.0, y - 5.0, LX0, 1.0, INK, 2.01);
                    lrect(p, LX0 + SPAN, y - 5.0, 160.0 - LX0 - SPAN, 1.0, INK, 2.01);
                    // пролёт
                    if f + 1 < FLOORS {
                        let dir = if f % 2 == 0 { 1.0 } else { -1.0 };
                        let sw = SPAN / STEPS;
                        let sh = FH / STEPS;
                        // дальний марш (влево) темнее, чтобы марши не путались
                        let far = dir < 0.0;
                        let (c_step, c_edge, c_under, c_rail) = if far {
                            (Color::srgb(0.22, 0.25, 0.24), Color::srgb(0.36, 0.38, 0.34), Color::srgb(0.13, 0.16, 0.16), Color::srgb(0.25, 0.16, 0.12))
                        } else {
                            (STEP, Color::srgb(0.86, 0.78, 0.6), Color::srgb(0.27, 0.26, 0.23), Color::srgb(0.55, 0.27, 0.15))
                        };
                        let zf = if far { -0.5 } else { 0.0 };
                        for j in 0..STEPS as usize {
                            let x = if dir > 0.0 { LX0 + j as f32 * sw } else { LX0 + SPAN - (j as f32 + 1.0) * sw };
                            let top = y + (j as f32 + 1.0) * sh;
                            lrect(p, x, top - sh - 6.0, sw, sh + 6.0, c_step, 2.0 + zf);
                            lrect(p, x, top - 1.0, sw, 1.0, c_edge, 2.02 + zf);
                            lrect(p, x, top - sh - 6.0, sw, 2.0, c_under, 2.01 + zf);
                            // перила: стойки и поручень ступеньками (у дальнего марша — за спиной)
                            let px = if dir > 0.0 { x + 2.0 } else { x + sw - 3.0 };
                            let zr = if far { 1.5 } else { 9.0 };
                            lrect(p, px, top, 1.0, 22.0, if far { Color::srgb(0.16, 0.2, 0.2) } else { INK }, zr);
                            lrect(p, x, top + 22.0, sw, 2.0, c_rail, zr + 0.01);
                        }
                    }
                }
                // крыша
                lrect(p, 0.0, roof, 160.0, 6.0, PANEL_DARK, 2.0);
                lrect(p, 0.0, roof + 6.0, 160.0, 2.0, INK, 2.0);
            });
    }
    for i in 0..n {
        let x = lane_x(i, n);
        if i > 0 {
            commands.spawn((Sprite::from_color(INK, Vec2::new(2.0, 180.0)), Transform::from_xyz(x, 0.0, 30.0), scope.clone()));
        }
        commands.spawn((FloorDigit(i), Sprite { image: dart.digits[1].clone(), color: LAMP, ..default() }, Transform::from_xyz(x + 8.0, -58.0, 31.0).with_scale(Vec3::splat(1.6)), scope.clone()));
        commands.spawn((Sofa(i), art.prop(art::Sheet::Street, 5, (scale * 62.0).clamp(20.0, 46.0)), Transform::default(), scope.clone()));
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x + 20.0, ANCHOR));
        commands.entity(e).remove::<YSort>().insert((Carrier(i), scope.clone()));
    }
    commands.spawn((Sprite::from_color(INK, Vec2::new(124.0, 10.0)), Transform::from_xyz(0.0, -83.0, 40.0), scope.clone()));
    commands.spawn((BeatBox, Sprite::from_color(PANEL_DARK, Vec2::new(30.0, 8.0)), Transform::from_xyz(0.0, -83.0, 40.2), scope.clone()));
    for side in [-1.0, 1.0] {
        commands.spawn((BeatMark(side), Sprite::from_color(LAMP, Vec2::new(4.0, 6.0)), Transform::from_xyz(0.0, -83.0, 40.3), scope.clone()));
    }
    commands.insert_resource(st);
}

fn bots(clock: Res<RoundClock>, roster: Res<Roster>, skill: Res<BotSkill>, mut st: ResMut<Divan>, mut intents: ResMut<Intents>, mut rng: ResMut<GameRng>) {
    let beat = st.beat;
    for (i, p) in st.players.iter_mut().enumerate() {
        if !roster.players[i].is_bot {
            continue;
        }
        if p.bot_at == 0.0 {
            p.bot_at = beat + rng.range(-1.0, 1.0) * (0.32 - 0.19 * skill.get(i));
        }
        let action = clock.elapsed >= p.bot_at;
        if action {
            p.bot_at = f32::INFINITY;
        }
        intents.set(i, Intent { action, ..default() });
    }
}

fn logic(time: Res<Time>, clock: Res<RoundClock>, intents: Res<Intents>, mut st: ResMut<Divan>, mut sfx: MessageWriter<Sfx>, mut out: MessageWriter<RoundOver>) {
    if st.end.over() {
        if st.end.due(&clock) {
            out.write(RoundOver::from_scores(&st.players.iter().map(Climb::score).collect::<Vec<_>>()));
        }
        return;
    }
    let delta = clock.elapsed - st.beat;
    for (i, p) in st.players.iter_mut().enumerate() {
        if p.finish.is_none() && !p.pressed && intents.get(i).action {
            p.pressed = true;
            if delta.abs() <= WIN {
                p.steps += 1.0;
                if p.steps >= TOP {
                    p.finish = Some(clock.elapsed);
                    sfx.write(Sfx::Win);
                }
            }
        }
    }
    if delta >= 0.0 && delta < time.delta_secs() {
        sfx.write(Sfx::Click);
    }
    if delta >= WIN {
        st.beat += BEAT;
        for p in &mut st.players {
            p.pressed = false;
            p.bot_at = 0.0;
        }
    }
    if clock.time_up() || st.players.iter().all(|p| p.finish.is_some()) {
        st.end.mark(&clock);
    }
}

#[allow(clippy::too_many_arguments)]
fn visuals(
    time: Res<Time>, clock: Res<RoundClock>, st: Option<ResMut<Divan>>, dart: Option<Res<DivanArt>>,
    mut roots: Query<(&Stairwell, &mut Transform)>,
    mut sofas: Query<(&Sofa, &mut Transform), Without<Stairwell>>,
    mut carriers: Query<(&Carrier, &mut Transform, &mut Critter), (Without<Stairwell>, Without<Sofa>)>,
    mut marks: Query<(&BeatMark, &mut Transform), (Without<Stairwell>, Without<Sofa>, Without<Carrier>)>,
    mut boxes: Query<&mut Sprite, With<BeatBox>>,
    mut digits: Query<(&FloorDigit, &mut Sprite), Without<BeatBox>>,
) {
    let (Some(mut st), Some(dart)) = (st, dart) else { return };
    let n = st.players.len();
    for p in &mut st.players {
        p.shown = (p.shown + time.delta_secs() * 6.0).min(p.steps);
    }
    for (r, mut tf) in &mut roots {
        tf.translation.y = ANCHOR - path(st.players[r.0].shown).0.y;
    }
    let pose = |i: usize| {
        let (pos, dir) = path(st.players[i].shown);
        let offset = (pos.x * 2.0 / n as f32).clamp(11.0, 320.0 / n as f32 - 11.0);
        (lane_x(i, n) + offset, dir)
    };
    for (s, mut tf) in &mut sofas {
        let (x, dir) = pose(s.0);
        tf.translation = Vec3::new(x, ANCHOR + 34.0, 11.0);
        tf.rotation = Quat::from_rotation_z(dir * 0.18);
    }
    for (id, mut tf, mut c) in &mut carriers {
        let (x, dir) = pose(id.0);
        tf.translation = Vec3::new(x, ANCHOR, 10.0);
        c.facing_left = dir < 0.0;
        c.anim = if st.players[id.0].finish.is_some() { Anim::Win } else { Anim::Carry };
    }
    let delta = (clock.elapsed - st.beat).abs();
    for (m, mut tf) in &mut marks {
        tf.translation.x = m.0 * 58.0 * (delta / BEAT).min(1.0);
    }
    for mut sp in &mut boxes {
        sp.color = if delta <= WIN { GRASS } else { PANEL_DARK };
    }
    for (d, mut sp) in &mut digits {
        sp.image = dart.digits[floor_of(st.players[d.0].steps)].clone();
    }
}

#[test]
fn finish_time_breaks_ties_only_at_the_top() {
    let score = |steps, finish| Climb { steps, finish, ..default() }.score();
    let scores = [score(21.0, None), score(TOP, Some(31.0)), score(21.0, None), score(TOP, Some(24.0)), score(20.0, None)];
    assert_eq!(RoundOver::from_scores(&scores).places, [2, 1, 2, 0, 4]);
}

pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Stairwell>();
    r.comp::<Sofa>();
    r.comp::<Carrier>();
    r.comp::<BeatMark>();
    r.comp::<BeatBox>();
    r.comp::<FloorDigit>();
    r.res::<Divan>();
    r.res::<DivanArt>();
}
