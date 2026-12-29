//! Подвижная панель Газели. Кнопки, шкала, свет и стёкла берут те же координаты,
//! что и рука. Положение слушателя меняет только звучание, не время песни.
use super::*;
use super::cabin::{BUTTONS, SWITCH, Control};
use crate::{
    zhiguli_car::{self as car, Body, CAR_LEAF, U, van::{self as hull, DOORS}},
    zhiguli_tune::{RUBBER, STEEL, Stuff, brick, glow, matte, rod, turned},
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Detail {
    Mirror(usize),
    Console,
    Switch,
    Lamp(u8),
    Button(Control, Vec3),
    Tuner,
    Dial,
    Horn,
    Pistol,
}

const CREAM: Stuff = glow(0.95, 0.73, 0.4);
const AMBER: Stuff = glow(1.52, 0.39, 0.05);
const GREEN: Stuff = glow(0.15, 1.1, 0.6);
const TRIM: Stuff = matte(0.08, 0.084, 0.097);

fn blank() -> Shape {
    Shape::new(CAR_LEAF)
}

/// Линия на плоскости, обращённой к сидящим. Первая координата — влево.
fn stroke(s: &mut Shape, x: f32, from: [f32; 2], to: [f32; 2], color: Stuff) {
    let p = |[y, z]: [f32; 2]| [x, z, y];
    rod(s, p(from), p(to), 0.0023, color);
}

fn console() -> Shape {
    let mut s = blank();
    // Кассетная магнитола с хромированным ободком, шкалой и клавишами.
    brick(&mut s, [1., 1.06], [1.064, 1.245], [-0.334, -0.029], RUBBER);
    brick(&mut s, [0.994, 1.004], [1.067, 1.242], [-0.331, -0.032], STEEL);
    brick(&mut s, [0.99, 0.998], [1.071, 1.238], [-0.327, -0.036], TRIM);
    brick(&mut s, [0.985, 0.994], [1.158, 1.219], [-0.313, -0.05], matte(0.015, 0.03, 0.018));
    for i in 0..3 {
        let y = -0.1 - i as f32 * 0.082;
        for k in 0..=i {
            let z = y + (k as f32 - i as f32 * 0.5) * 0.009;
            brick(&mut s, [0.982, 0.986], [1.168, 1.183], [z - 0.002, z + 0.002], CREAM);
        }
    }
    // Четыре насечки вокруг ручки выключателя.
    let p = SWITCH;
    turned(&mut s, [1.088, p.z, p.y], [0., p.z, p.y], &[[0.069, 0.], [0.069, 0.067], [0.062, 0.076], [0., 0.076]], 20, RUBBER, 0.04);
    for i in 0..4 {
        let a = setting(i);
        let at = |r: f32| [p.y - a.sin() * r, p.z + a.cos() * r];
        stroke(&mut s, 1.011, at(0.048), at(0.06), CREAM);
    }
    s
}

fn setting(k: u8) -> f32 {
    (k as f32 - 1.5) * 0.98
}

fn switch() -> Shape {
    let mut s = blank();
    turned(&mut s, [0.018, 0., 0.], [-1., 0., 0.], &[[0.043, 0.], [0.043, 0.015], [0.039, 0.024], [0., 0.024]], 20, TRIM, 0.04);
    brick(&mut s, [-0.012, -0.005], [-0.029, 0.036], [-0.008, 0.008], RUBBER);
    brick(&mut s, [-0.014, -0.011], [0.014, 0.035], [-0.003, 0.003], AMBER);
    s
}

/// Зелёные габариты, наклонные линии ближнего, синие лучи дальнего.
fn telltale(mode: u8) -> Shape {
    let mut s = blank();
    let glow = if mode == 3 { glow(0.15, 0.52, 1.8) } else { GREEN };
    let mut line = |a, b| stroke(&mut s, 0., a, b, glow);
    for side in [1., -1.] {
        if side < 0. && mode != 1 {
            continue;
        }
        let off = if mode == 1 { 0.01 * side } else { -0.002 };
        let v = |a: f32| [off - side * 0.01 * a.sin(), 0.014 * a.cos()];
        for i in 0..6 {
            line(v(PI * i as f32 / 6.), v(PI * (i + 1) as f32 / 6.));
        }
        line(v(0.), v(PI));
        for z in [-0.01, 0., 0.01] {
            line([off + 0.006 * side, z], [off + 0.018 * side, if mode == 2 { z - 0.007 } else { z }]);
        }
    }
    s
}

fn button(c: Control) -> Shape {
    let mut s = blank();
    brick(&mut s, [0., 0.021], [-0.028, 0.028], [-0.039, 0.039], RUBBER);
    if c == Control::Power {
        for j in 1..11 {
            let p = |j: i32| { let a = j as f32 * TAU / 12.; [a.sin() * 0.015, a.cos() * 0.015] };
            stroke(&mut s, -0.003, p(j), p(j + 1), AMBER);
        }
        stroke(&mut s, -0.003, [0., 0.003], [0., 0.02], AMBER);
    } else {
        let side = if c == Control::Previous { 1. } else { -1. };
        for sign in [-1., 1.] {
            stroke(&mut s, -0.003, [-0.012 * side, 0.013 * sign], [0.01 * side, 0.], CREAM);
        }
        let y = 0.016 * side;
        stroke(&mut s, -0.003, [y, -0.014], [y, 0.014], CREAM);
    }
    s
}

fn pistol() -> Shape {
    // На подкладке в тёмной нише видна насечка затвора.
    let mut s = blank();
    brick(&mut s, [-0.056, 0.042], [-0.025, -0.02], [-0.113, 0.113], matte(0.32, 0.12, 0.07));
    brick(&mut s, [-0.046, -0.019], [-0.021, 0.063], [-0.078, -0.039], RUBBER);
    brick(&mut s, [-0.052, -0.012], [0.052, 0.076], [-0.09, 0.086], TRIM);
    brick(&mut s, [-0.051, -0.015], [0.075, 0.097], [-0.089, 0.087], matte(0.26, 0.29, 0.31));
    for j in 0..5 {
        let y = -0.08 + j as f32 * 0.006;
        brick(&mut s, [-0.053, -0.05], [0.077, 0.096], [y, y + 0.002], STEEL);
    }
    rod(&mut s, [-0.034, 0.025, -0.045], [-0.034, 0.026, -0.004], 0.004, STEEL);
    rod(&mut s, [-0.034, 0.025, -0.004], [-0.034, 0.061, 0.], 0.004, STEEL);
    s
}

pub(super) fn build(solid: &mut Vec<(scene::Part, Handle<Mesh>)>, add: &mut impl FnMut(Shape) -> Handle<Mesh>) -> Handle<Mesh> {
    let glass = add(hull::mirror());
    for k in 0..2 {
        solid.push((scene::Part::Panel(Detail::Mirror(k)), glass.clone()));
    }
    let mut put = |d, shape| solid.push((scene::Part::Panel(d), add(shape)));
    put(Detail::Console, console());
    put(Detail::Switch, switch());
    put(Detail::Pistol, pistol());
    for k in 1..=3 {
        put(Detail::Lamp(k), telltale(k));
    }
    for (c, at) in BUTTONS {
        put(Detail::Button(c, at), button(c));
    }
    let mut dial = blank();
    for j in 0..=24 {
        let y = -0.06 - j as f32 * 0.01;
        brick(&mut dial, [0.981, 0.985], [1.191, 1.198 + if j % 4 == 0 { 0.008 } else { 0. }], [y, y + 0.003], GREEN);
    }
    put(Detail::Dial, dial);
    let mut slider = blank();
    brick(&mut slider, [0.978, 0.983], [1.188, 1.214], [-0.004, 0.004], AMBER);
    put(Detail::Tuner, slider);
    let mut horn = blank();
    brick(&mut horn, [-0.033, -0.018], [-0.031, 0.027], [-0.049, 0.049], TRIM);
    for sign in [-1., 1.] {
        stroke(&mut horn, -0.034, [0.022, sign * 0.005], [-0.008, sign * 0.014], CREAM);
        stroke(&mut horn, -0.034, [-0.018, sign * 0.007], [-0.028, sign * 0.012], CREAM);
    }
    stroke(&mut horn, -0.034, [-0.008, 0.014], [-0.008, -0.014], CREAM);
    put(Detail::Horn, horn);
    glass
}

/// От петли двери. Снятая дверь опирается на то же крепление, что и установленная.
pub(super) fn mirror(setting: Option<Vec2>, k: usize, flex: f32) -> Option<Transform> {
    let angle = setting?;
    let offset = Body::Gazelle.mirrors()[k + 1].0 - DOORS[k].hinge;
    let rot = Quat::from_rotation_z(-angle.x + flex) * Quat::from_rotation_y(angle.y);
    Some(Transform::from_translation(offset * U).with_rotation(rot))
}

pub(super) fn bounce(flex: f32) -> f32 {
    flex * ((1. - flex) * 18.).sin() * 0.03
}

impl Detail {
    pub(super) fn place(self, run: &Run, view: &scene::Seen, body: Transform) -> (Transform, bool) {
        let cab = &run.cab;
        let at = |p| body * Transform::from_translation(p * U);
        match self {
            Self::Mirror(k) => {
                let Some(t) = mirror(cab.mirror[k], k, bounce(cab.flex[k + 1])) else { return (body, false) };
                let h = DOORS[k];
                (at(h.hinge) * Transform::from_rotation(h.turn(view.doors[k])) * t, run.van.doors[k].on)
            }
            Self::Console => (body, true),
            Self::Pistol => (at(hull::GLOVE_BOX), cab.pistol),
            Self::Switch => (at(SWITCH) * Transform::from_rotation(Quat::from_rotation_x(setting(cab.lights))), true),
            Self::Lamp(k) => (at(Vec3::new(1.052, 0.36, 1.333)), cab.lights == k),
            Self::Button(c, p) => {
                let pressed = cab.press.iter().flatten().any(|&(b, _, t)| b == c && t > 0.045);
                (at(p + Vec3::X * if pressed { 0.009 } else { 0. }), true)
            }
            Self::Dial => (body, cab.radio),
            Self::Tuner => (at(Vec3::Y * (-0.1 - cab.track as f32 * 0.082)), cab.radio),
            Self::Horn => (at(Body::Gazelle.cab()) * car::wheel_at() * Transform::from_rotation(Quat::from_rotation_x(-view.helm))
                * Transform::from_xyz(if run.horn() { 0.006 * U } else { 0. }, 0., 0.), true),
        }
    }
}

use crate::{audio::{AudioSettings, MusicBank, Pcm}, flow::Paused, van_sound::Speaker};

/// За стеной остаётся только отзвук из трёхметрового входа напротив стола.
fn acoustics(p: Vec2) -> (f32, f32) {
    let d = (p - Vec2::new(10., 9.)).abs();
    let room = smooth((9.6 - d.x) / 1.2) * smooth((4.6 - d.y) / 1.2);
    let doorway = 0.52 * smooth(1. - p.distance(Vec2::new(10., 5.)) / 6.);
    let crowd = room.max(doorway);
    let chips = crowd * smooth((6.8 - p.distance(hall::TABLE)) / 5.);
    (crowd, chips)
}

pub(super) fn hall_mix(run: &Run, scene: &Scene, sight: &Sight) -> (f32, f32, f32) {
    let eye = (sight.cam.translation.truncate() + scene.origin) / METRE;
    let mut yard = hall::Yard::finish(&run.road);
    if run.shift.order > 1 && eye.distance_squared(yard.origin) > 30. * 30. {
        yard = hall::Yard::start(&run.road);
    }
    let (crowd, chips) = acoustics(yard.local(eye));
    let to = yard.on(hall::TABLE.x, hall::TABLE.y) - eye;
    let pan = sight.cam.right().truncate().dot(to) / to.length().max(1.4) * 0.8;
    (crowd, chips, pan)
}

#[test]
fn the_hall_fades_through_its_doorway_and_chips_stay_near_the_table() {
    let (people, chips) = acoustics(hall::edge(3));
    assert!(people > 0.9 && chips > 0.9);
    let (shop, distant) = acoustics(hall::shelf(2).0);
    assert!(shop > 0.9 && distant == 0.);
    let door = acoustics(Vec2::new(10., 5.)).0;
    let yard = acoustics(Vec2::new(10., 2.)).0;
    assert!(people > door && door > yard && yard > 0.);
    assert_eq!(acoustics(Vec2::new(0., 9.)), (0., 0.));
    assert_eq!(acoustics(Vec2::new(30., 10.)), (0., 0.));
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(EachFrame, listen.after(super::chat).run_if(on_screen(G)).run_if(resource_exists::<AudioSettings>));
}

fn listen(
    mut commands: Commands,
    (run, scene, sight): (Res<Run>, Res<Scene>, Res<Sight>),
    (settings, paused, state): (Res<AudioSettings>, Res<Paused>, Res<State<AppState>>),
    (bank, audio): (Res<MusicBank>, Res<Assets<Pcm>>),
    (time, voice, mut duck): (Res<Time>, Option<Res<Voice>>, Local<f32>),
    mut sound: ResMut<VanSound>,
    mut speakers: ResMut<Assets<Speaker>>,
    current: Query<(Entity, &AudioPlayer<Speaker>)>,
) {
    let c = &run.cab;
    let live = c.radio && settings.enabled && !paused.0 && *state.get() == AppState::MiniGame && !run.end.over();
    let to = (scene.van.at(BUTTONS[1].1) - sight.cam.translation) / METRE;
    let pan = sight.cam.right().dot(to) / to.length().max(1.25) * 0.77;
    let air = if sight.within { 1. } else {
        run.van.doors.iter().map(|d| if d.on { (d.angle / 0.9).clamp(0., 1.) } else { 1. }).fold(0., f32::max)
    };
    // Быстро уступаем место реплике. В коротких паузах между словами громкость не скачет.
    let speech = voice.as_ref().map_or(0., |v| v.audible());
    *duck = (*duck - time.delta_secs() * 1.7).max((speech * 3.).min(1.));
    let space = 1. - 0.58 * *duck;
    sound.crowd *= space;
    sound.chips *= space;
    let volume = settings.gain(settings.music) * space * (0.12 + air * 0.48) / (1. + to.length_squared() / 49.);
    for (e, player) in &current {
        if live && let Some(src) = speakers.get(&player.0) && src.track == c.track {
            src.set(c.time, pan, volume, air);
            return;
        }
        commands.entity(e).despawn();
    }
    if live && let Some(samples) = bank.samples(c.track, &audio) {
        let src = Speaker::new(c.track, samples);
        src.set(c.time, pan, volume, air);
        commands.spawn((AudioPlayer(speakers.add(src)), PlaybackSettings::DESPAWN, DespawnOnExit(G)));
    }
}
