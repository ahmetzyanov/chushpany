//! Движения поверх шага. Оси фигуры: вправо, вперёд, вверх. Кисти ведут
//! предмет по одной траектории с крышкой, локти достраивает обычный решатель лап.
use super::*;
use crate::emote::{
    CLAPS, CRACK, GRAB, Gesture, Play, ease,
    props::{self, Prop},
};

/// Край губы или кончик клюва в исходной сетке. Точка движется с головой
/// и при наклоне, и при повороте. У крота сбоку, чтобы обойти длинный нос.
fn lip(who: &str) -> Vec3 {
    let v = Vec3::new;
    match who {
        "enot" => v(0., 6.8, 11.95),
        "golub" => v(0., 6.9, 12.95),
        "krysa" => v(0.65, 7.65, 11.6),
        "vorona" => v(0., 8.25, 12.8),
        "zhaba" => v(0., 7.2, 11.55),
        "opossum" => v(0.45, 8.1, 11.85),
        "chayka" => v(0., 8.65, 13.65),
        "mysh" => v(0., 5., 10.32),
        "lisa" => v(0., 7.65, 13.24),
        "blokha" => v(0.5, 7.45, 12.24),
        "mol" => v(0., 4.03, 10.65),
        "krot" => v(1.4, 5.2, 9.95),
        _ => v(0., 6., 12.),
    }
}

impl Model {
    pub(crate) fn gesture(&self, who: &str, pose: &mut Pose, base: Transform, play: Play, first: bool) -> Option<Prop> {
        let t = play.t;
        let strength = play.weight();
        let v = Vec3::new;
        let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
        let beer = play.beer_time().unwrap_or(0.);
        let drink = ease(1.05, 1.5, beer) * (1. - ease(2.09, 2.57, beer));
        let puff = ease(0.36, 0.85, t) * (1. - ease(1.41, 1.91, t));
        let kick = (t * 8.).sin();
        let seed = play.seed_time();
        let bite = ease(0.61, CRACK - 0.06, seed) * (1. - ease(CRACK + 0.07, 1.69, seed));
        let chew = ease(CRACK, 1.31, seed) * (1. - ease(1.82, 2.06, seed));
        let glance = ease(0.16, 0.87, t) - 1.83 * ease(1.64, 2.46, t);
        let nod = match play.what {
            Gesture::Cigar => v(0.16 * puff, 0.09, -0.1),
            Gesture::Beer | Gesture::Fridge => v(-0.22 + 0.61 * drink, 0., 0.07 * drink),
            Gesture::Facepalm => v(-0.41, 0.18, 0.14 * (t * 8.).sin()),
            Gesture::Dance => v(0.09 * (t * 16.).sin(), kick * 0.21, -kick * 0.25),
            Gesture::Shame => v(0.1, -0.20, 0.23 * (t * 4.5).sin()),
            Gesture::Innocent => v(0.26 + 0.04 * (t * 7.).sin(), -0.12 * glance, 0.94 * glance),
            Gesture::Squat => v(-0.18 + 0.18 * bite + 0.07 * chew * (seed * 25.).sin(), 0.06, 0.1 * (1. - bite)),
            Gesture::PlayDead => v(-0.12, 0.28, 0.),
            Gesture::Wave => v(0., 0.17, -0.08),
        };
        self.bend(pose, NECK, Quat::from_scaled_axis(nod * strength));
        if play.what == Gesture::Dance {
            self.bend(pose, 1, Quat::from_rotation_z(0.32 * kick * strength));
        }
        if play.what == Gesture::Innocent {
            self.bend(pose, 1, Quat::from_rotation_z(0.43 * glance * strength));
        }
        if play.what == Gesture::Shame {
            pose.lid = pose.lid.max(0.49 * strength);
        }
        if play.what == Gesture::Facepalm {
            pose.lid = pose.lid.max(strength);
        }
        let (face, turn) = self.face(pose);
        // У Базара клюв в покое раскрыт почти на прямой угол. Поджимаем
        // нижнюю челюсть вместе с языком, пока он держит сигару или пьёт.
        if who == "chayka" && !first {
            let close = match play.what {
                Gesture::Cigar => puff,
                Gesture::Squat => bite.max(chew * (0.83 + 0.16 * (seed * 25.).sin())),
                Gesture::Innocent => strength,
                _ => drink,
            };
            if close > 0. {
                let jaw = self.gun - 1;
                let old = Quat::from_vec4(pose.bones[jaw * 2]);
                let grip = turn * Quat::from_rotation_x(-0.16);
                self.bend(pose, jaw, old.slerp(grip, close) * old.inverse());
            }
        }
        // Глубину хвата подбираем так, чтобы при открытии банка и лапа
        // проходили перед подбородком, а у Карги ещё и сбоку от ключа.
        let rest = match who {
            _ if first => v(1.4, 9.1, 11.85),
            "zhaba" => v(2.4, 9.45, 8.3),
            "krot" => v(3.55, 7.45, 8.),
            "krysa" | "opossum" | "blokha" | "lisa" => v(3.05, 7.45, 8.85),
            "golub" | "chayka" | "vorona" => v(2.6, 6.9, 9.15),
            _ => v(1.8, 6.4, 9.15),
        };
        let mouth = if first { v(0.2, 2.65, 12.7) } else { pose.spot(self.head, lip(who)) };
        let mut q: Vec<_> = (0..self.bones.len()).map(|b| Quat::from_vec4(pose.bones[2 * b])).collect();
        let mut pos: Vec<_> = self.bones.iter().enumerate().map(|(b, bone)| pose.spot(b, bone.rest)).collect();
        let world = |point: Vec3| base.rotation.inverse() * (point - base.translation) / base.scale;
        let mut hand = |i: usize, center: Vec3, fingers: Vec3, thumb: Vec3, curl: f32, weight: f32| {
            let k = weight * strength;
            if k <= 0. {
                return;
            }
            let arm = ARMS[i];
            let palm = arm + 2;
            let old = pos[palm];
            let rot = q[palm].slerp(self.palm(palm, fingers, thumb), k);
            let wrist = old.lerp(center - rot * (self.knuckles(palm) - self.bones[palm].rest), k);
            let delta = rot * q[palm].inverse();
            self.carry(&mut q, &mut pos, palm, usize::MAX, old, wrist, delta);
            self.unfold(&mut q, &mut pos, palm, 1. - (1. - curl) * k);
            let side = if i == 0 { 1. } else { -1. };
            self.limb(&mut q, &mut pos, arm, wrist, v(0.8 * side, -0.55, -1.));
            self.follow(&mut q, &mut pos, arm);
        };
        let mut prop = None;
        let item = |at| Prop {
            play,
            seed: None,
            at: base * at,
            mouth: base.transform_point(mouth),
            forward: base.rotation * v(0., 1., 0.21).normalize(),
        };
        match play.what {
            Gesture::Wave => {
                let wave = (t * 11.5).sin();
                let to = if first { v(4., 8.5, 14.) } else { v(6.9, 3.75, 14.65) };
                hand(0, to + v(wave * 1.55, 0., -0.45 * wave * wave), v(wave * 0.6, 0., 1.), -x, 0., 1.);
            }
            Gesture::Shame => {
                // Левая ладонь ждёт. Правая бьёт с размаху и медленно отводится.
                let gap =
                    CLAPS.into_iter().map(|at| if t < at { ease(0., 0.32, at - t) } else { ease(0.09, 0.63, t - at) }).fold(1., f32::min);
                let mid = if first { v(-0.74, 8.8, 12.65) } else { v(-0.95, rest.y, 9.95) };
                hand(1, mid + v(-0.75 - 0.62 * gap, 0., -0.28), v(0.14, 0.82, 0.54), z, 0.08, 1.);
                hand(0, mid + v(0.67 + 4.8 * gap, -0.84 * gap, 0.28 + gap * 1.75), v(-0.23, 0.72, 0.7), z, 0.12, 1.);
            }
            Gesture::PlayDead => {
                // После взмаха со стороны тело подхватывает физика падения.
                for (i, side) in [(0, 1.), (1, -1.)] {
                    let at = if first { v(4.7 * side, 8.6, 14.6 - 4.5 * ease(0.22, 0.57, t)) } else { v(6. * side, 3.2, 14.) };
                    hand(i, at, v(side * 0.55, 0.8, 0.7), -side * x, 0.06, 1.);
                }
            }
            Gesture::Innocent => {
                // Сначала обе лапы «ничего не знаю», потом складываются за спиной.
                let hide = ease(0.38, 0.91, t);
                let aside = (PI * hide).sin();
                for (i, side) in [(0, 1.), (1, -1.)] {
                    let shrug = if first { v(4.9 * side, 9., 13.) } else { v(7.2 * side, 3., 11.7) };
                    let back = if first { v(8. * side, 2., 4.) } else { v(side * 1.15, -5.3, 7.2 + 0.55 * side) };
                    let at = shrug.lerp(back, hide) + x * (side * 3.6 * aside);
                    hand(i, at, v(0.62 * side, 1., 0.3).lerp(v(-side, -0.22, -0.4), hide), z, 0.15 + 0.4 * hide, 1.);
                }
                if (0.78..2.94).contains(&t) {
                    let pos = if first { v(2.4, 9.4, 13.2) } else { mouth + turn * v(0., 1.5, 0.1) };
                    prop = Some(item(Transform::from_translation(pos)));
                }
            }
            Gesture::Squat => {
                let bag = if first { v(-2.45, 9.6, 11.55) } else { v(-2.55, rest.y, (mouth.z - 3.8).max(3.5)) };
                let bag = bag - z * (1. - strength) * 5.;
                let pick = ease(0.23, 0.51, seed) * (1. - ease(0.54, 0.82, seed));
                let rest = if first { v(3.4, 8.9, 11.4) } else { v(4.3, bag.y - 0.8, bag.z) };
                let pinch = rest.lerp(bag + z * 1.3, pick).lerp(mouth, bite) + z * (PI * bite).sin() * 0.95;
                hand(1, bag + v(-1., -0.21, -0.06), v(0.6, 1., 0.06), z, 0.78, 1.);
                hand(0, pinch + v(1.07, -0.1, -0.61), v(-1., 0.34, 0.43), z, 0.68, 1.);
                if strength > 0.04 {
                    let mut cone = item(Transform::from_translation(bag));
                    cone.seed = (0.51..CRACK).contains(&seed).then(|| base.transform_point(pinch));
                    prop = Some(cone);
                }
            }
            Gesture::Facepalm => {
                let at = if first { v(0.45, 4., 14.5) } else { face + turn * v(0.45, self.girth + 0.35, 0.4) };
                hand(0, at, v(-0.75, 0., 1.), x, 0.1, 1.);
            }
            Gesture::Dance => {
                for (i, side) in [(0, 1.), (1, -1.)] {
                    let lift = kick * side;
                    let at = if first { v(5.6 * side, 8., 12.6) } else { v(7.1 * side, 2., 8.25) };
                    hand(i, at + v(0., -lift, lift * 2.35), v(side, 0.35, lift * 0.75), y, 0.35, 1.);
                }
            }
            Gesture::Cigar => {
                let end = if first { v(1.8, 7.2, 11.55) } else { v(4.7, rest.y - 1.65, 9.3) };
                let dir =
                    if first { v(1., 0.38 + 0.45 * puff, 0.29 - 0.33 * puff) } else { v(0.50 + 0.38 * puff, 0.9, 0.34 - 0.41 * puff) }
                        .normalize();
                let tip = end.lerp(mouth, puff) - z * 5. * (1. - strength);
                let tf = Transform::from_translation(tip).with_rotation(Quat::from_rotation_arc(z, dir));
                hand(0, tip + dir * 3.15 + v(0.65, -0.15, -0.57), -x + y * 0.55, z, 0.73, 1.);
                if strength > 0.03 {
                    prop = Some(item(tf));
                }
            }
            Gesture::Fridge | Gesture::Beer => {
                let pull = ease(0.49, 0.79, beer) * (1. - ease(0.80, 1.16, beer));
                let tilt = drink * (1.59 + 0.21 * ((beer - 1.53) * 11.).sin());
                let mut rot = Quat::from_rotation_x(tilt - 0.13 + 0.12 * pull);
                if !first && matches!(who, "krot" | "blokha" | "krysa" | "opossum") {
                    rot = Quat::from_rotation_z(-0.43 * drink) * rot;
                }
                let mut at = (rest - z * (0.33 * pull)).lerp(mouth - rot * v(0., -0.8, 2.32), drink);
                if play.what == Gesture::Fridge {
                    // Правой толкает дверцу дальше, обходит её край, лезет на полку и возвращается с банкой.
                    let handle = props::door(t.min(0.76)).transform_point(props::HANDLE).lerp(v(-7., -5.5, 12.), ease(0.68, 0.84, t));
                    hand(0, world(handle), y, z, 0.84, ease(0.23, 0.53, t) * (1. - ease(0.83, 1.14, t)));
                    if t < crate::emote::FETCH {
                        let get = ease(GRAB, 1.72, t);
                        let shelf = world(props::SHELF);
                        at = shelf.lerp(at, get) + z * (1.1 * (PI * get).sin());
                        rot = base.rotation.inverse().slerp(rot, get);
                    }
                }
                if play.what == Gesture::Beer || beer > 0. {
                    at.z -= 5. * (1. - strength);
                }
                let reach = if play.what == Gesture::Fridge { ease(0.86, GRAB, t) } else { 1. };
                hand(0, at + rot * v(1.16, -0.28, -0.30), rot * v(-0.45, 1., 0.), rot * z, 0.86, reach);
                hand(
                    1,
                    at + rot * v(-0.58, 0.32, 2.69 + pull * 0.68),
                    v(1., 0.25, 0.17),
                    -y,
                    0.48,
                    ease(0.19, 0.56, beer) * (1. - ease(0.82, 1.15, beer)),
                );
                if (play.what == Gesture::Beer || t >= GRAB) && strength > 0.03 {
                    prop = Some(item(Transform::from_translation(at).with_rotation(rot)));
                }
            }
        }
        for (b, bone) in self.bones.iter().enumerate().filter(|(b, _)| ARMS.iter().any(|&arm| self.under(*b, arm))) {
            pose.set(b, q[b], pos[b] - q[b] * bone.rest);
        }
        prop
    }
}

#[test]
fn props_touch_the_face_when_taking_a_puff_or_sip() {
    use crate::emote::{FETCH, PUFF, SIP};
    let base = Transform::from_xyz(3., -4., 2.).with_rotation(Quat::from_rotation_z(1.7));
    for c in crate::art::CHARACTERS {
        let m = Model::new(&crate::art::raw(&format!("clay/{}.png", c.key)));
        let mouth = lip(c.key);
        // Даже при точном хвате точка контакта может оказаться в воздухе после смены сетки.
        let near_head = m
            .pos
            .iter()
            .zip(&m.bone)
            .any(|(p, bone)| bone[0] as usize == m.head && (Vec3::from_slice(&p.map(f32::from)) / m.grain).distance(mouth) < 0.8);
        assert!(near_head, "{}", c.key);
        let rim = Vec3::new(0., -0.8, 2.32);
        for (what, t, point) in [(Gesture::Cigar, PUFF, Vec3::ZERO), (Gesture::Beer, SIP, rim), (Gesture::Fridge, FETCH + SIP, rim)] {
            let mut pose = m.pose(None, |_| Quat::IDENTITY, &[(IDLE, t, 1.)], None);
            let prop = m.gesture(c.key, &mut pose, base, Play { what, t }, false).unwrap();
            let target = base.transform_point(pose.spot(m.head, mouth));
            assert!(prop.at.transform_point(point).distance(target) < 0.001, "{} {what:?}", c.key);
            if c.key == "chayka" {
                let jaw = m.gun - 1;
                assert_eq!(m.bones[jaw].up, m.head);
                let turn = |b: usize| Quat::from_vec4(pose.bones[b * 2]);
                assert!(turn(jaw).angle_between(turn(m.head)) < 0.25, "{what:?}");
            }
        }
    }
}

#[test]
fn gesture_poses_and_props_are_finite_for_every_character() {
    let base = Transform::from_translation(props::STAND.extend(0.)).with_rotation(Quat::from_rotation_z(-0.22));
    for c in crate::art::CHARACTERS {
        let m = Model::new(&crate::art::raw(&format!("clay/{}.png", c.key)));
        let idle = m.pose(None, |_| Quat::IDENTITY, &[(IDLE, 0., 1.)], None);
        for what in Gesture::WHEEL.into_iter().chain([Gesture::Fridge]) {
            for first in [true, false] {
                for frame in 0..=24 {
                    let t = if what == Gesture::Fridge && frame == 6 { GRAB } else { what.duration() * frame as f32 / 24. };
                    let mut pose = idle.clone();
                    let prop = m.gesture(c.key, &mut pose, base, Play { what, t }, first);
                    assert!(pose.bones.iter().all(|b| b.is_finite()), "{} {what:?} {t}", c.key);
                    if let Some(p) = prop {
                        assert!(p.at.translation.is_finite() && p.at.rotation.is_normalized());
                    }
                    if what == Gesture::Fridge && t <= GRAB {
                        assert_eq!(prop.is_some(), t == GRAB);
                        if let Some(p) = prop {
                            assert!(p.at.translation.distance(props::SHELF) < 0.001);
                        }
                    }
                }
            }
        }
    }
}
