//! Ночной рынок, свет фонарей, сигналы и проезды камеры.
use super::{
    models::{BLUE, GOLD, INK, IRON, Model, TEAL, WHITE},
    *,
};

impl Stage for Walk {
    const GAME: Game = G;
    fn light(&self) -> Light {
        let mut light = Light::new(self.map.lamps.iter().copied(), Vec2::new(280., 970.));
        let beams = self.visitors.iter().filter(|v| v.role.beam > self.time);
        for (i, v) in beams.take(light.beam.len()).enumerate() {
            light.beam[i] = Vec4::new(v.at.x, v.at.y, v.face.x, v.face.y);
            light.decks[i] = v.at.z;
        }
        light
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
    fn thing(&self, i: usize) -> Option<Vec3> {
        self.visitors[i].mask.map(Prop::size)
    }
    fn boxes(&self) -> impl Iterator<Item = [Vec3; 2]> {
        self.map.blocks.iter().map(|b| [b.lo, b.hi])
    }
}

impl Walk {
    pub(super) fn countdown(&self) -> Option<(f32, f32)> {
        self.waiting().then_some((self.hide - self.time, self.hide))
    }
}

pub(super) fn countdown(walk: Res<Walk>, mut hud: crate::ui::HudCountdown) {
    hud.show(walk.countdown());
}

impl Scene for Walk {
    const FREE_LOOK: bool = true;
    fn waiting(&self) -> bool {
        self.visitors[self.local].role.hunter && self.time < self.hide
    }
    fn over(&self) -> bool {
        self.done
    }
    fn shot(&self, _: Vec2) -> (Vec3, Vec3) {
        (Vec3::new(50., -320., 280.), Vec3::ZERO)
    }
    fn chase(&self, at: Vec3, look: Vec2) -> Option<(Vec3, Vec3, f32)> {
        if self.waiting() {
            // Считаем, отвернувшись от рынка, даже если нажать V.
            let eye = Vec3::new(0., -188., 21.);
            return Some((eye, eye + Vec3::new(18., -90., 33.), 1.08));
        }
        if self.tour {
            return Some(tour(self.time));
        }
        let focus = at + Vec3::Z * self.eye_height().min(12.);
        let flat = if self.watching { self.visitors[self.local].face } else { Vec2::from_angle(look.x) };
        let back = -flat.extend((look.y - 0.17).tan()).normalize() * 64.;
        let mut t = self.map.blocks.iter().fold(1_f32, |end, b| b.shorten(focus, back, end));
        if let Some(truck) = self.truck() {
            t = truck.shorten(focus, back, t);
        }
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

#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    walk: Res<Walk>,
    troupe: Res<Troupe>,
    cams: Query<&Transform, With<Camera2d>>,
    mut meshes: ResMut<Assets<Mesh>>,
    painted: Query<&Mesh2d, With<Painted>>,
    mut truck: Query<(&mut Transform, &mut Visibility), (With<Van>, Without<Camera2d>)>,
    mut sheets: ResMut<Assets<Sheet3d>>,
    mut clays: ResMut<Assets<crate::clay::Clay>>,
    mut sound: MessageWriter<crate::audio::SfxAt>,
    mut heard: Local<Option<f32>>,
) {
    let Ok(cam) = cams.single() else { return };
    yard::relight(walk.light(), &walk.sheets, &troupe, &mut sheets, &mut clays);
    let mut s = yard::canvas();
    let me = &walk.visitors[walk.local];

    if let Ok((mut tf, mut visible)) = truck.single_mut() {
        if let Some(bounds) = walk.truck() {
            tf.translation.x = bounds.lo.x + 52.;
        } else if walk.time >= walk.departure {
            *visible = Visibility::Hidden;
        }
    }
    if let Some((time, spots)) = &walk.pulse {
        if *heard != Some(*time) {
            *heard = Some(*time);
            if let Some(p) = walk.last_signal(me.at, 1.) {
                let delta = p - me.at;
                let pan = cam.right().dot(delta.normalize_or_zero());
                sound.write(crate::audio::SfxAt { s: crate::audio::Sfx::Bell, pan, gain: 0.9 });
            }
        }
        if walk.time - time < 1.4 && me.role.hunter {
            for &p in spots {
                signal(&mut s, p + Vec3::Z * (16. + 12. * (walk.time - time)), GOLD);
            }
        }
    } else {
        *heard = None;
    }
    for (i, v) in walk.visitors.iter().enumerate() {
        if v.role.hunter && !walk.waiting() {
            let near = i == walk.local && cam.translation.distance(v.at) < 20.;
            swatter(&mut s, v, cam, near || troupe.hide == Some(i), walk.time);
        }
        if let Some((at, prop)) = v.role.copy {
            prop.draw(&mut s, at);
        }
        if let Some(prop) = v.mask
            && troupe.hide != Some(i)
            && (walk.local != i || cam.translation.distance(v.at) > v.size().z)
        {
            prop.draw(&mut s, v.at);
        }
    }
    // чем станешь по E — видно по стрелке над вещью, а не по подписи
    if !me.role.hunter && me.mask.is_none() && let Some((at, prop)) = walk.map.model(me.at) {
        yard::pin(&mut s, at + Vec3::Z * (prop.size().z + 3.), 0.8, GOLD, walk.time);
    }
    animate(&mut s, &walk);
    yard::show(s, &mut meshes, &painted);
}

fn signal(s: &mut Shape, at: Vec3, c: Vec3) {
    let mut m = Model(s, at);
    m.round([0., 0., 0.], [1.3; 3], c);
    m.line([0., 0., 3.], [0., 0., 9.], 1.15, c);
}

// Клетчатая мухобойка. Из глаз замах идёт от правой руки к центру экрана.
fn swatter(s: &mut Shape, v: &Visitor, cam: &Transform, own: bool, time: f32) {
    let k = ((v.role.swing - time).clamp(0., 0.4) * std::f32::consts::PI / 0.4).sin();
    let start = s.len();
    let mut m = Model(s, Vec3::ZERO);
    m.line([0., 0., 0.], [0., 0., 12.], 0.5, GOLD);
    for i in -2..=2 {
        let x = i as f32 * 1.25;
        m.line([x, 0., 12.], [x, 0., 18.], 0.2, models::RED);
        m.line([-2.5, 0., 15. + x * 1.2], [2.5, 0., 15. + x * 1.2], 0.2, models::RED);
    }
    let tilt = Quat::from_rotation_x(-0.34 - k * 1.3);
    if own {
        let root = Vec3::new(5. - 4. * k, -6. + k * 4., -8.);
        let rot = cam.rotation * Quat::from_rotation_x(-k * 0.4);
        s.warp(start, |p| cam.translation + rot * (root + Vec3::new(p.x, p.z, -p.y) * 0.31));
    } else {
        let right = -v.face.perp().extend(0.);
        let forward = v.face.extend(0.);
        let at = v.at + Vec3::Z * 10. + right * 6. + forward * 5.;
        s.warp(start, |p| {
            let p = tilt * p;
            at + right * p.x + forward * p.y + Vec3::Z * p.z
        });
    }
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
