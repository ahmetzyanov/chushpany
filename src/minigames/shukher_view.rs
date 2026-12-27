//! Вид рынка в игре и проезды камеры в автоигре.
use super::{
    models::{BLUE, GOLD, INK, IRON, Model, TEAL, WHITE},
    *,
};

impl Stage for Walk {
    const GAME: Game = G;
    fn light(&self) -> Light {
        Light::new(self.map.lamps.iter().copied(), Vec2::new(280., 970.))
    }
    fn armed(&self, _: usize) -> bool {
        false
    }
    fn aim(&self, _: usize) -> Option<Vec3> {
        None
    }
    fn vel(&self, i: usize) -> Vec2 {
        self.visitors[i].face
    }
    fn face(&self, i: usize) -> Vec2 {
        self.vel(i)
    }
    fn tint(&self, _: usize) -> LinearRgba {
        LinearRgba::WHITE
    }
    fn boxes(&self) -> impl Iterator<Item = [Vec3; 2]> {
        self.map.blocks.iter().map(|b| [b.lo, b.hi])
    }
}

impl Scene for Walk {
    const FREE_LOOK: bool = true;
    fn over(&self) -> bool {
        self.done
    }
    fn shot(&self, _: Vec2) -> (Vec3, Vec3) {
        (Vec3::new(50., -320., 280.), Vec3::ZERO)
    }
    fn chase(&self, at: Vec3, look: Vec2) -> Option<(Vec3, Vec3, f32)> {
        if self.tour {
            return Some(tour(self.time));
        }
        let focus = at + Vec3::Z * self.eye_height().min(12.);
        let flat = Vec2::from_angle(look.x);
        let back = -flat.extend((look.y - 0.17).tan()).normalize() * 64.;
        let mut t = self.map.blocks.iter().fold(1_f32, |end, b| b.shorten(focus, back, end));
        if back.z < 0. {
            t = t.min((focus.z - 2.) / -back.z);
        }
        let eye = focus + back * t;
        Some((eye, eye + flat.extend(look.y.tan()) * 80., 1.09))
    }
    fn eye_height(&self) -> f32 {
        (self.visitors[self.local].size().z - 2.).clamp(4., 14.)
    }
}

pub(super) fn paint(
    walk: Res<Walk>,
    troupe: Res<Troupe>,
    cams: Query<&Transform, With<Camera2d>>,
    mut meshes: ResMut<Assets<Mesh>>,
    painted: Query<&Mesh2d, With<Painted>>,
) {
    let Ok(cam) = cams.single() else { return };
    let mut s = yard::canvas();
    for (i, v) in walk.visitors.iter().enumerate() {
        if let Some(prop) = v.mask
            && troupe.hide != Some(i)
            && cam.translation.distance(v.at) > v.size().z
        {
            prop.draw(&mut s, v.at);
        }
    }
    animate(&mut s, &walk);
    yard::show(s, &mut meshes, &painted);
}

// В режиме автоигры — облёт и короткие проезды вдоль рядов.
fn tour(t: f32) -> (Vec3, Vec3, f32) {
    let shots = [
        ([42., -307., 296.], [0., 16., 1.]),
        ([10., -125., 32.], [-10., 18., 23.]),
        ([-126., 18., 24.], [-188., 120., 21.]),
        ([-164., 84., 28.], [-145., 151., 17.]),
        ([-81., 80., 27.], [7., 153., 22.]),
        ([108., 23., 30.], [181., 129., 20.]),
        ([177., 109., 20.], [182., 153., 18.]),
        ([-75., -160., 26.], [-178., -94., 15.]),
        ([82., -182., 43.], [179., -121., 33.]),
        ([-74., -46., 34.], [-18., 8., 18.]),
        ([174., 192., 100.], [5., 38., 26.]),
        ([-58., 103., 81.], [-170., 147., 40.]),
    ];
    let (a, b) = shots[(t / 4.) as usize % shots.len()];
    (Vec3::from(a) + Vec3::X * ((t % 4. - 2.) * 4.), b.into(), 1.08)
}

fn animate(s: &mut Shape, walk: &Walk) {
    for &at in &walk.map.steam {
        for i in 0..3 {
            let t = (walk.time * 0.6 + i as f32 / 3. + at.x * 0.11).rem_euclid(1.);
            let r = (0.32 + t * 0.5) * (1. - t * t);
            if r > 0.04 {
                let mut m = Model(s, at);
                m.round([(t * 7. + at.x).sin() * t * 2., 0., t * 8.], [r, r, r * 1.6], WHITE);
            }
        }
    }
    for i in 0..9 {
        let a = walk.time * 0.66 + i as f32 * 0.62;
        let perch = Vec3::new(167. + i as f32 * 16., -153., 71.);
        let startled = i < 4 && walk.flush > 0.;
        let at = if startled {
            let k = 1. - walk.flush / 4.;
            let h = (k * std::f32::consts::PI).sin();
            perch + Vec3::new((k * std::f32::consts::TAU).sin() * 21., -48. * h, (36. + i as f32 * 6.) * h)
        } else if i < 4 {
            perch
        } else {
            Vec3::new(175. + 83. * a.cos(), -112. + 56. * a.sin(), 96. + a.sin() * 15. + i as f32)
        };
        let perched = i < 4 && !startled;
        let yaw = if perched {
            0.
        } else if startled {
            std::f32::consts::PI * (1. - walk.flush / 4.)
        } else {
            a + std::f32::consts::PI
        };
        let first = s.len();
        let mut m = Model(s, Vec3::ZERO);
        m.round([0., 0., 2.], [2.1, 3.7, 2.], IRON);
        m.round([0., -2.6, 4. + (a * 4.).sin() * 0.5], [1.55; 3], TEAL * 0.5);
        m.line([0., -3., 4.], [0., -5., 3.7], 0.42, GOLD);
        for side in [-1., 1.] {
            let flap = if perched { 0. } else { (a * 17.).sin() };
            m.round([side * 1.23, -3.1, 4.2], [0.25; 3], INK);
            m.line([side, 0., 2.], [side * if perched { 2. } else { 7. }, 1., 2. + 5. * flap], 1.1, BLUE * 0.75);
        }
        s.turn(first, at, yaw);
    }
}
