//! Мелкий товар. Для маскировки и настоящих вещей используется одна и та же модель.
use super::*;
use std::f32::consts::TAU;

pub(super) const INK: Vec3 = Vec3::new(0.023, 0.022, 0.037);
pub(super) const RED: Vec3 = Vec3::new(0.84, 0.066, 0.045);
pub(super) const TEAL: Vec3 = Vec3::new(0.027, 0.39, 0.39);
pub(super) const BLUE: Vec3 = Vec3::new(0.09, 0.18, 0.38);
pub(super) const GREEN: Vec3 = Vec3::new(0.19, 0.49, 0.08);
pub(super) const CREAM: Vec3 = Vec3::new(0.98, 0.83, 0.54);
pub(super) const WHITE: Vec3 = Vec3::new(0.84, 0.88, 0.79);
pub(super) const GOLD: Vec3 = Vec3::new(1., 0.53, 0.046);
pub(super) const IRON: Vec3 = Vec3::new(0.27, 0.33, 0.36);
pub(super) const OAK: Vec3 = Vec3::new(0.52, 0.225, 0.087);
pub(super) const BROWN: Vec3 = Vec3::new(0.24, 0.081, 0.043);
pub(super) const GLOW: Vec3 = Vec3::new(2.5, 1.28, 0.34);

pub(super) struct Model<'a>(pub &'a mut Shape, pub Vec3);

impl Model<'_> {
    pub fn bar(&mut self, at: [f32; 3], size: [f32; 3], c: Vec3) {
        let tf = Transform::from_translation(self.1 + Vec3::from(at));
        self.0.bar(&tf, size.into(), c, if c.max_element() > 1.1 { mark::CAST } else { mark::SOLID }, 0.);
    }
    pub fn line(&mut self, a: [f32; 3], b: [f32; 3], r: f32, c: Vec3) {
        self.0.rod(self.1 + Vec3::from(a), self.1 + Vec3::from(b), (r, r), 6, c, mark::SOLID, 0.);
    }
    pub fn round(&mut self, at: [f32; 3], r: [f32; 3], c: Vec3) {
        self.0.orb(self.1 + Vec3::from(at), r.into(), 4, c, if c.max_element() > 1.1 { mark::CAST } else { mark::GLOSS }, 0.);
    }
    pub fn drum(&mut self, z: f32, h: f32, r: f32, c: Vec3) {
        let a = self.1 + Vec3::Z * z;
        self.0.rod(a, a + Vec3::Z * h, (r, r), 12, c, mark::SOLID, 0.);
    }
    pub fn turned(&mut self, points: &[(f32, f32)], c: Vec3) {
        let profile: Vec<_> = points.iter().map(|&(x, z)| Vec2::new(x, z)).collect();
        self.0.lathe(&Transform::from_translation(self.1), &profile, 12, c, mark::GLOSS, 0.);
    }
}

// У каждой вещи габариты от земли. Так можно прыгнуть и на табурет, и на телевизор.
macro_rules! goods {
    ($($kind:ident $name:literal $x:literal $y:literal $z:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(super) enum Prop { $($kind),* }
        impl Prop {
            pub fn size(self) -> Vec3 { match self { $(Self::$kind => Vec3::new($x,$y,$z)),* } }
            pub fn name(self) -> &'static str { match self { $(Self::$kind => $name),* } }
        }
    }
}
goods! {
    Pot "Кастрюля" 9. 8. 7., Bucket "Ведро" 9. 9. 10., Kettle "Чайник" 10. 8. 9.,
    Melon "Арбуз" 10. 10. 9., Pumpkin "Тыква" 10. 10. 8., Sack "Мешок" 11. 10. 13.,
    Stool "Табуретка" 11. 11. 11., Chair "Стул" 12. 12. 20., Screen "Телевизор" 16. 11. 14.,
    Set "Радиола" 13. 7. 9., Case "Чемодан" 15. 8. 11., Tyre "Покрышка" 15. 15. 6.,
    Cone "Конус" 10. 10. 13., Can "Канистра" 10. 7. 13., Drum "Бочка" 15. 15. 20.,
    Milk "Бидон" 10. 10. 14., Samovar "Самовар" 12. 10. 17., Bottle "Термос" 5. 5. 10.,
    Parcel "Посылка" 13. 11. 10., Flower "Герань" 9. 9. 14., Cage "Клетка" 14. 12. 15.,
    Vinyl "Проигрыватель" 15. 13. 5., Speaker "Колонка" 10. 9. 16., Alarm "Будильник" 10. 6. 11.,
    Books "Стопка книг" 10. 8. 7., Doll "Матрёшка" 7. 7. 12., Shade "Лампа" 11. 11. 16.,
    Tape "Магнитофон" 16. 6. 11., CameraBox "Фотоаппарат" 10. 7. 7.,
    Scale "Весы" 11. 8. 11., Boots "Сапоги" 9. 9. 10., Ball "Мяч" 8. 8. 8.,
}

impl Prop {
    pub fn draw(self, shape: &mut Shape, at: Vec3) {
        use Prop::*;
        let mut m = Model(shape, at);
        match self {
            Pot | Kettle => {
                m.turned(&[(0., 0.), (3.4, 0.), (4., 1.), (4., 4.5), (3.5, 5.), (0., 5.7)], WHITE);
                m.drum(4.5, 0.55, 4.2, TEAL);
                m.drum(5.7, 1., 1., INK);
                for side in [-1., 1.] {
                    m.round([0., side * 3.93, 2.5], [0.93, 0.24, 1.1], RED);
                    if self == Pot {
                        m.bar([side * 4.55, 0., 4.], [2., 3., 0.7], TEAL);
                    }
                }
                if self == Kettle {
                    m.line([3., 0., 2.], [6., 0., 6.], 1., WHITE);
                    for x in [-3., 3.] {
                        m.line([x, 0., 4.], [x, 0., 8.], 0.4, INK);
                    }
                    m.line([-3., 0., 8.], [3., 0., 8.], 0.7, INK);
                }
            }
            Bucket | Flower => {
                let c = if self == Flower { BROWN } else { BLUE };
                m.turned(&[(0., 0.), (3.3, 0.), (4.4, 8.), (3.8, 8.), (3.4, 2.), (0., 2.)], c);
                m.drum(7.7, 0.5, 4.55, if self == Flower { OAK } else { WHITE });
                m.drum(8.2, 0.08, 3.85, INK);
                if self == Flower {
                    for i in 0..6 {
                        let p = Vec2::from_angle(i as f32 * 2.4) * 3.;
                        m.round([p.x, p.y, 9.4], [2., 1.6, 1.7], GREEN * 0.6);
                        m.round([p.x * 0.7, p.y * 0.7, 11. + i as f32 % 3.], [1.4; 3], if i % 2 == 0 { RED } else { GOLD });
                    }
                } else {
                    for x in [-4., 4.] {
                        m.line([x, 0., 7.], [x, -3., 9.5], 0.24, IRON);
                    }
                    m.line([-4., -3., 9.5], [4., -3., 9.5], 0.42, IRON);
                }
            }
            Melon | Pumpkin | Ball => {
                let (r, h, c, stripe) = match self {
                    Melon => (5., 4.5, GREEN * 0.35, GREEN),
                    Pumpkin => (5., 3.7, RED * 0.85, GOLD),
                    _ => (4., 4., CREAM, RED),
                };
                m.round([0., 0., h], [r, r, h], c);
                for i in 0..8 {
                    let d = Vec2::from_angle(TAU * i as f32 / 8.);
                    let p = |a: f32| (d * r * a.sin_x()).extend(h + h * a.cos_x());
                    for k in 0..4 {
                        let a = k as f32 * TAU / 8.;
                        m.line(p(a).to_array(), p(a + TAU / 8.).to_array(), 0.29, stripe);
                    }
                }
                if self != Ball {
                    m.line([0., 0., h * 2. - 0.7], [0.7, 0., h * 2. + 0.5], 0.45, BROWN);
                }
            }
            Sack => {
                m.turned(&[(0., 0.), (4.8, 0.), (5.6, 5.), (4.6, 9.), (1.6, 11.), (2.6, 13.), (0., 12.)], CREAM * 0.8);
                m.drum(10.7, 0.9, 2., RED);
                m.bar([0., -5.2, 5.], [4., 0.7, 3.], BROWN);
            }
            Stool | Chair => {
                for x in [-4., 4.] {
                    for y in [-4., 4.] {
                        m.bar([x, y, 5.], [1.4, 1.4, 10.], OAK);
                    }
                    m.bar([x, 0., 4.], [1., 8., 1.], BROWN);
                    if self == Chair {
                        m.bar([x, 4., 15.], [1.4, 1.4, 10.], OAK);
                    }
                }
                if self == Chair {
                    m.bar([0., 4., 17.], [11., 1.5, 4.], TEAL);
                }
                m.bar([0., 0., 10.], [11., 11., 2.], if self == Chair { TEAL } else { GOLD });
            }
            Screen | Set => {
                let tv = self == Screen;
                let [w, d, h] = self.size().to_array();
                m.bar([0., 0., h * 0.48], [w, d, h * 0.96], if tv { BROWN } else { OAK });
                m.bar([-1.5, -d * 0.5, h * 0.49], [w - 4.5, 0.7, h - 2.8], INK);
                if tv {
                    m.round([-1.5, -d * 0.5, 7.], [5.2, 1.1, 4.9], Vec3::new(0.15, 0.31, 0.35));
                    m.bar([0., d * 0.5, 7.], [10., 1., 8.], INK);
                } else {
                    for i in 0..5 {
                        m.bar([-1.5, -3.95, 2. + i as f32], [7.5, 0.4, 0.35], CREAM);
                    }
                }
                for k in [0.3, 0.65] {
                    m.round([w * 0.5 - 1.7, -d * 0.5, h * k], [0.9; 3], IRON);
                }
            }
            Case | Parcel => {
                let [w, d, h] = self.size().to_array();
                m.bar([0., 0., h * 0.49], [w, d, h * 0.98], if self == Case { BROWN } else { OAK });
                for x in [-w * 0.31, w * 0.31] {
                    m.bar([x, 0., h * 0.5], [1., d + 0.3, h], CREAM);
                }
                m.bar([0., -d * 0.5, h * 0.6], [4., 0.4, 2.5], WHITE);
                if self == Case {
                    m.bar([0., 0., h], [5., 1., 1.8], INK);
                }
            }
            Tyre => {
                m.turned(&[(3.6, 0.), (6.5, 0.), (7.5, 1.), (7.5, 5.), (6.5, 6.), (3.6, 6.), (3.6, 0.)], INK);
                for z in [1.6, 3.9] {
                    m.turned(&[(7.55, z), (7.55, z + 0.55)], IRON * 0.25);
                }
            }
            Cone => {
                m.bar([0., 0., 0.7], [10., 10., 1.4], INK);
                m.turned(&[(4.5, 1.), (0.8, 13.), (0., 13.)], RED);
                m.turned(&[(3., 6.), (2., 9.)], WHITE);
            }
            Can => {
                m.bar([0., 0., 5.5], [10., 7., 11.], RED);
                m.bar([1., 0., 11.8], [6., 3., 2.2], INK);
                m.bar([-3.5, 0., 11.5], [2., 2., 1.6], GOLD);
                for x in [-3., 3.] {
                    m.line([x, -3.5, 2.], [-x, -3.5, 9.], 0.42, BROWN);
                }
            }
            Drum | Milk | Bottle => {
                let (r, h, c) = match self {
                    Drum => (7.5, 20., TEAL),
                    Milk => (5., 14., IRON),
                    _ => (2.5, 10., RED),
                };
                m.turned(&[(0., 0.), (r, 0.), (r, h * 0.75), (r * 0.73, h * 0.9), (r * 0.73, h), (0., h)], c);
                for z in [0.07, 0.65, 0.94] {
                    m.drum(z * h, 0.65, if z > 0.9 { r * 0.8 } else { r + 0.2 }, if self == Drum { INK } else { CREAM });
                }
                if self == Milk {
                    for x in [-4.8, 4.8] {
                        m.bar([x, 0., 10.], [2.2, 3., 1.5], INK);
                    }
                }
            }
            Samovar => {
                m.turned(&[(0., 0.), (4., 0.), (2., 3.), (5., 5.), (5., 10.), (3., 12.), (5., 13.), (1.8, 14.), (1.8, 17.), (0., 17.)], GOLD);
                m.line([0., -4., 6.], [0., -8., 6.], 0.65, GOLD);
                m.line([0., -7., 5.], [0., -7., 8.], 0.6, INK);
                for x in [-5., 5.] {
                    m.bar([x, 0., 9.], [3., 1.5, 2.], BROWN);
                }
            }
            Cage => {
                for z in [0.7, 14.3] {
                    m.bar([0., 0., z], [14., 12., 1.4], OAK);
                }
                for sign in [-1., 1.] {
                    for i in -3..=3 {
                        m.bar([i as f32 * 2., sign * 5., 7.5], [0.36, 0.36, 14.], IRON);
                        m.bar([sign * 6., i as f32 * 1.6, 7.5], [0.36, 0.36, 14.], IRON);
                    }
                }
                m.bar([0., 0., 5.], [13., 1., 1.], BROWN);
            }
            Books => {
                for (i, c) in [RED, TEAL, BROWN, BLUE].into_iter().enumerate() {
                    let x = if i % 2 == 0 { 0.4 } else { -0.4 };
                    let z = i as f32 * 1.7;
                    m.bar([x, 0., z + 0.85], [9., 8., 1.7], c);
                    m.bar([x, -0.3, z + 0.85], [8.6, 7.6, 1.1], CREAM);
                }
            }
            Shade => {
                m.drum(0., 1., 3.4, BROWN);
                m.drum(1., 10., 0.66, GOLD);
                m.turned(&[(5.5, 9.), (3., 16.), (0., 16.)], RED);
                m.drum(9., 0.7, 5.55, GLOW);
                m.drum(15., 0.5, 3.4, GOLD);
            }
            Doll => {
                m.turned(&[(0., 0.), (2.6, 0.), (3.6, 3.), (3., 6.), (2., 7.), (3., 9.), (2., 11.), (0., 12.)], RED);
                m.round([0., -2.3, 9.], [2.1, 0.65, 2.1], CREAM);
                for x in [-0.8, 0.8] {
                    m.round([x, -2.91, 9.], [0.26; 3], INK);
                }
                m.round([0., -3.4, 3.5], [1.2, 0.3, 1.5], GOLD);
            }
            Alarm => {
                m.round([0., 0., 5.], [4.5, 2.4, 4.5], RED);
                m.round([0., -1.45, 5.], [3.9, 1.2, 3.9], CREAM);
                for x in [-3., 3.] {
                    m.round([x, 0., 9.], [2., 1.6, 1.3], GOLD);
                    m.line([x, 0., 0.], [x * 0.6, 0., 2.], 0.54, INK);
                }
                m.line([0., -2.7, 5.], [2., -2.7, 5.6], 0.22, INK);
                m.line([0., -2.7, 5.], [-1., -2.7, 7.7], 0.22, INK);
            }
            Vinyl => {
                m.bar([0., 0., 2.], [15., 13., 4.], BROWN);
                m.bar([0., 0., 3.9], [14., 12., 0.3], IRON);
                m.drum(4., 0.36, 5.8, INK);
                m.drum(4.36, 0.2, 1.8, RED);
                m.line([6., 5., 4.6], [4., -2., 4.6], 0.32, CREAM);
                m.bar([4., -2., 4.6], [1.5, 1.2, 0.7], WHITE);
            }
            Tape | Speaker | CameraBox => {
                let [w, d, h] = self.size().to_array();
                let y = -d * 0.5;
                let base = if self == Tape { h - 2. } else { h };
                m.bar([0., 0., base * 0.5], [w, d, base], if self == Speaker { BROWN } else { IRON });
                m.bar([0., y, base * 0.5], [w - 0.8, 0.45, base - 1.], INK);
                let mut cone = |x, z, r| {
                    m.round([x, y - 0.2, z], [r, 0.45, r], IRON);
                    m.round([x, y - 0.5, z], [r * 0.71, 0.36, r * 0.71], INK);
                    m.round([x, y - 0.76, z], [r * 0.29, 0.18, r * 0.29], BLUE);
                };
                if self == Tape {
                    cone(-4.8, 4., 2.7);
                    cone(4.8, 4., 2.7);
                    m.bar([0., y - 0.3, 4.], [3.8, 0.48, 2.4], CREAM);
                    for x in [-5., 5.] {
                        m.bar([x, 0., 9.5], [0.8, 1., 2.], INK);
                    }
                    m.bar([0., 0., 10.6], [10., 1., 0.8], INK);
                } else if self == Speaker {
                    cone(0., 5., 3.9);
                    cone(0., 12., 2.4);
                } else {
                    cone(0., 3.4, 2.65);
                    m.bar([3.2, y - 0.4, 5.3], [1.7, 0.45, 1.2], WHITE);
                    m.bar([-3., 0., 7.], [1.4, 1.4, 0.65], RED);
                }
            }
            Scale => {
                m.bar([0., 0., 1.], [11., 8., 2.], TEAL);
                m.bar([0., 0., 5.], [6., 4., 7.], TEAL);
                m.round([0., -2., 5.], [3., 0.6, 3.], WHITE);
                m.line([0., -2.65, 5.], [1., -2.65, 7.], 0.23, RED);
                m.turned(&[(0., 8.), (3., 8.), (5.4, 11.), (0., 10.)], IRON);
            }
            Boots => {
                for x in [-2.3, 2.3] {
                    m.bar([x, 1.8, 5.], [4., 4.4, 10.], GREEN * 0.4);
                    m.round([x, -1., 1.9], [2.1, 3.6, 1.9], GREEN * 0.4);
                    m.bar([x, -0.2, 0.4], [4.2, 8.4, 0.8], INK);
                }
            }
        }
    }
}
