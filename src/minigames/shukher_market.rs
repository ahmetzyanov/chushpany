//! План рынка, от разгрузочной площадки до лазов под прилавками.
use super::{models::*, *};
use crate::minigames::balkon::view::leaf;
use Prop::*;

pub(super) const ROUTE: [Vec2; 8] = [
    Vec2::new(-75., -43.),
    Vec2::new(-90., 48.),
    Vec2::new(-167., 44.),
    Vec2::new(-93., 108.),
    Vec2::new(8., 77.),
    Vec2::new(94., 55.),
    Vec2::new(92., -62.),
    Vec2::new(65., -133.),
];

pub(super) fn area(p: Vec3) -> &'static str {
    match (p.x, p.y) {
        (x, y) if y > 41. && x < -94. => "Фруктовый ряд",
        (x, y) if y > 41. && x > 94. => "Чайная",
        (_, y) if y > 41. => "Шиномонтаж",
        (x, y) if y < -42. && x < -77. => "Барахолка",
        (x, y) if y < -42. && x > 77. => "Голубятня",
        _ => "Ночной привоз",
    }
}

struct Lot {
    map: Market,
    clay: Shape,
    city: Shape,
}

impl Lot {
    fn model(&mut self, x: f32, y: f32, z: f32) -> Model<'_> {
        Model(&mut self.clay, Vec3::new(x, y, z))
    }
    // Координаты центра основания, полные размеры. Столешницу, ножки, стенки и
    // крышу задаём отдельно, чтобы под вещами и внутри оставалось место.
    fn solid(&mut self, at: [f32; 3], size: [f32; 3]) {
        let a = Vec3::from(at);
        let sz = Vec3::from(size);
        let lo = a - sz.with_z(0.) * 0.5;
        self.map.blocks.push(Block { lo, hi: lo + sz });
    }
    fn block(&mut self, at: [f32; 3], size: [f32; 3], c: Vec3) {
        self.solid(at, size);
        self.model(at[0], at[1], at[2]).bar([0., 0., size[2] * 0.5], size, c);
    }
    fn prop(&mut self, x: f32, y: f32, z: f32, kind: Prop) {
        let at = Vec3::new(x, y, z);
        self.solid(at.to_array(), kind.size().to_array());
        self.map.goods.push((at, kind));
        if kind == Samovar || kind == Kettle {
            self.map.steam.push(at + Vec3::Z * kind.size().z);
        }
        kind.draw(&mut self.clay, at);
    }
    fn row(&mut self, x: f32, y: f32, z: f32, step: f32, items: &[Prop]) {
        for (i, &k) in items.iter().enumerate() {
            self.prop(x + step * i as f32, y, z, k);
        }
    }
    fn crates(&mut self, x: f32, y: f32, n: usize) {
        for i in 0..n {
            let z = i as f32 * 12.;
            self.solid([x, y, z], [19., 18., 12.]);
            self.city.solid(
                Vec3::new(x, y, z),
                Vec3::new(19., 18., 12.),
                0.,
                [leaf::CRATE_X, leaf::CRATE_Z, leaf::CRATE_X, leaf::CRATE_Z],
                Some(leaf::CRATE_UP),
                1.,
            );
        }
    }
    fn table(&mut self, x: f32, y: f32, w: f32, c: Vec3) {
        for a in [-1., 1.] {
            for b in [-1., 1.] {
                self.block([x + a * (w * 0.5 - 2.), y + b * 7., 0.], [2., 2., 13.], BROWN);
            }
        }
        self.block([x, y, 13.], [w, 19., 2.], c);
        self.model(x, y, 0.).bar([0., -9.55, 14.], [w, 0.3, 0.6], CREAM);
    }
    fn lamp(&mut self, x: f32, y: f32, z: f32, r: f32) {
        self.map.lamps.push(Vec3::new(x, y, r));
        let mut m = self.model(x, y, z);
        m.drum(2., 1., 3., INK);
        m.round([0., 0., 0.], [2.4, 2.4, 2.9], GLOW);
    }

    fn sign(&mut self, at: [f32; 3], name: &str, size: f32, frame: Vec3) {
        let w = (name.chars().count() * 6 + 2) as f32 * size;
        let [x, y, z] = at;
        self.block([x, y, z], [w, 2., 10. * size], frame);
        let mut m = self.model(x, y, z);
        m.bar([0., -1.05, 5. * size], [w - size, 0.4, 9. * size], INK);
        for (i, ch) in name.chars().enumerate() {
            let rows = match ch {
                'А' => [14, 17, 17, 31, 17, 17, 17],
                'Б' => [31, 16, 16, 30, 17, 17, 30],
                'В' => [30, 17, 17, 30, 17, 17, 30],
                'Г' => [31, 16, 16, 16, 16, 16, 16],
                'Д' => [7, 9, 9, 9, 9, 31, 17],
                'Е' => [31, 16, 16, 30, 16, 16, 31],
                'З' => [14, 17, 1, 6, 1, 17, 14],
                'И' => [17, 17, 19, 21, 25, 17, 17],
                'Й' => [10, 4, 17, 19, 21, 25, 17],
                'К' => [17, 18, 20, 24, 20, 18, 17],
                'Л' => [15, 9, 9, 9, 9, 9, 17],
                'М' => [17, 27, 21, 21, 17, 17, 17],
                'Н' => [17, 17, 17, 31, 17, 17, 17],
                'О' => [14, 17, 17, 17, 17, 17, 14],
                'П' => [31, 17, 17, 17, 17, 17, 17],
                'Р' => [30, 17, 17, 30, 16, 16, 16],
                'С' => [15, 16, 16, 16, 16, 16, 15],
                'Т' => [31, 4, 4, 4, 4, 4, 4],
                'У' => [17, 17, 17, 15, 1, 1, 14],
                'Ф' => [4, 14, 21, 21, 21, 14, 4],
                'Ч' => [17, 17, 17, 15, 1, 1, 1],
                'Ь' => [16, 16, 16, 30, 17, 17, 30],
                'Ы' => [17, 17, 17, 25, 21, 21, 25],
                'Ш' => [21, 21, 21, 21, 21, 21, 31],
                'Я' => [15, 17, 17, 15, 5, 9, 17],
                '1' => [4, 12, 4, 4, 4, 4, 14],
                '4' => [2, 6, 10, 18, 31, 2, 2],
                _ => [0; 7],
            };
            for (j, bits) in rows.into_iter().enumerate() {
                for k in 0..5 {
                    if bits & (16 >> k) != 0 {
                        m.bar([(2. + (i * 6 + k) as f32) * size - w * 0.5, -1.35, (8 - j) as f32 * size], [size * 1.01, 0.4, size * 1.01], GLOW);
                    }
                }
            }
        }
    }

    // У павильонов есть два прохода с торцов, проход за задником и
    // ступени из тары. По дощатому настилу можно уйти через соседнюю крышу.
    fn stall(&mut self, x: f32, fruit: bool) {
        let color = if fruit { RED } else { TEAL };
        self.block([x, 177., 0.], [134., 3., 38.], color * 0.52);
        for dx in [-64., 64.] {
            self.block([x + dx, 123., 0.], [2., 2., 38.], BROWN);
            self.block([x + dx, 165., 0.], [2., 23., 38.], color);
        }
        self.solid([x, 148., 38.], [140., 68., 3.]);
        for i in 0..14 {
            let dx = i as f32 * 10. - 65.;
            let c = if i % 2 == 0 { color } else { CREAM };
            let mut m = self.model(x + dx, 148., 38.);
            m.bar([0., 0., 1.5], [10., 68., 3.], c);
            m.bar([0., -33., -1.8], [10., 2., 4.], c * 0.85);
            m.round([0., -33., -3.], [4.99, 1., 1.8], c * 0.85);
        }
        self.sign([x, 118., 41.], if fruit { "ФРУКТЫ" } else { "ЧАЙНАЯ" }, 2., color);
        for dx in [-47., 0., 47.] {
            self.lamp(x + dx, 133., 34., 77.);
        }
        for z in [1., 17.] {
            self.block([x, 169., z], [124., 12., 1.5], OAK);
            for i in 0..10 {
                let item = if fruit { [Sack, Melon, Pumpkin, Bucket, Parcel][i % 5] } else { [Pot, Bottle, Milk, Kettle, Bucket][i % 5] };
                self.prop(x - 54. + 12. * i as f32, 169., z + 1.5, item);
            }
        }
        for side in [-1., 1.] {
            let cx = x + side * 34.;
            self.table(cx, 126., 50., color);
            if fruit {
                self.row(cx - 16., 126., 15., 16., &[Scale, Melon, Pumpkin]);
            } else {
                self.row(cx - 16., 126., 15., 16., &[Samovar, Bottle, Pot]);
            }
        }
        for (i, n) in [1, 2, 3].into_iter().enumerate() {
            self.crates(x - 58. + i as f32 * 20., 99., n);
        }
        self.row(x + 4., 105., 0., 15., if fruit { &[Sack, Melon, Sack, Sack] } else { &[Stool, Milk, Stool, Bucket] });
        self.row(x - 51., 158., 41., 17., &[Parcel, Parcel, Case]);
        self.prop(x + 53., 149., 41., Drum);
    }

    fn produce(&mut self) {
        self.stall(-180., true);
        for (x, y, c) in [(-221., 55., RED), (-146., 73., GREEN), (-117., 37., GOLD)] {
            // Рейки, разные сорта яблок, ценник на палочке и свободный низ тележки.
            self.table(x, y, 53., OAK);
            let mut m = self.model(x, y, 15.);
            for b in [-9., 9.] {
                m.bar([0., b, 2.], [53., 1., 4.], BROWN);
            }
            for a in [-26., 0., 26.] {
                m.bar([a, 0., 2.], [1., 18., 4.], OAK);
            }
            for i in 0..8 {
                for j in 0..3 {
                    let px = i as f32 * 6. - 21.;
                    let py = j as f32 * 5.4 - 5.4;
                    m.round([px, py, 3.], [2.85; 3], c * (0.72 + 0.09 * ((i + j) % 4) as f32));
                    if (i + j) % 3 == 0 {
                        m.line([px, py, 5.], [px + 1., py, 6.5], 0.39, GREEN);
                    }
                }
            }
            m.line([18., 6., 1.], [18., 6., 12.], 0.48, BROWN);
            m.bar([18., 6., 11.], [10., 0.7, 6.], CREAM);
            m.bar([18., 5.5, 11.], [5., 0.3, 1.5], RED);
            self.solid([x, y, 15.], [53., 18., 5.5]);
        }
        self.row(-257., 27., 0., 13., &[Pumpkin, Melon, Melon, Pumpkin, Bucket]);
        self.row(-260., 75., 0., 14., &[Sack, Sack, Scale, Melon]);
        self.crates(-180., 42., 2);
        self.crates(-160., 42., 1);
        self.prop(-180., 42., 24., Bucket);
    }

    fn tea(&mut self) {
        self.stall(180., false);
        for (x, y) in [(146., 58.), (224., 63.)] {
            self.table(x, y, 44., TEAL);
            self.row(x - 14., y, 15., 14., &[Kettle, Pot, Bottle]);
            for side in [-1., 1.] {
                self.prop(x + side * 12., y - 17., 0., Stool);
                self.prop(x + side * 12., y + 17., 0., Chair);
            }
            let mut m = self.model(x, y, 15.);
            m.bar([0., 0., 0.15], [11., 19.5, 0.3], CREAM);
            for dx in [-4., 4.] {
                m.bar([dx, 0., 0.33], [0.65, 19.5, 0.1], RED);
            }
        }
        self.row(247., 24., 0., 13., &[Milk, Milk]);
        self.prop(180., 66., 0., Flower);
        self.lamp(183., 70., 42., 87.);
        self.model(183., 70., 0.).line([0., 0., 44.], [0., 45., 45.], 0.42, INK);
    }

    fn garage(&mut self) {
        self.block([0., 184., 0.], [142., 4., 49.], BLUE * 0.7);
        for x in [-69., 69.] {
            self.block([x, 150., 0.], [4., 68., 49.], IRON);
            for i in 0..13 {
                self.model(x, 119. + 5. * i as f32, 0.).bar([0., 0., 24.], [5., 1., 48.], BLUE);
            }
        }
        self.block([0., 150., 49.], [148., 76., 3.], IRON);
        for i in -14..=14 {
            self.model(i as f32 * 5., 150., 52.).bar([0., 0., 0.28], [0.8, 75., 0.56], INK);
        }
        self.block([36., 117., 0.], [65., 4., 49.], BLUE);
        for i in 0..11 {
            self.model(36., 114.7, 2. + i as f32 * 4.).bar([0., 0., 0.5], [64., 0.7, 1.], IRON);
        }
        self.block([-31., 117., 38.], [70., 4., 11.], BLUE);
        self.sign([25., 114., 45.], "ШИНЫ", 2.55, RED);
        self.sign([37., 113., 19.], "14", 1.5, BLUE);
        self.lamp(-34., 140., 43., 99.);
        self.model(-34., 140., 46.).line([0., 0., 0.], [0., 0., 3.], 0.45, INK);
        self.model(26., 103., 42.).line([0., 0., 0.], [0., 14., 0.], 0.7, IRON);
        self.lamp(26., 103., 39., 87.);
        self.table(-23., 169., 76., IRON);
        self.row(-49., 169., 15., 17., &[Can, Boots, Set, Can]);
        self.row(23., 170., 0., 17., &[Drum, Drum, Can]);
        // На антресоль можно запрыгнуть с ящика у верстака.
        self.block([38., 148., 24.], [57., 58., 2.], OAK);
        self.crates(0., 142., 1);
        self.row(24., 155., 26., 18., &[Parcel, Case, Can]);
        for (x, y, n) in [(-57., 130., 3), (-57., 147., 4), (-51., 90., 2), (-33., 90., 1), (21., 92., 2), (39., 92., 4), (57., 92., 6)] {
            for i in 0..n {
                self.prop(x, y, i as f32 * 6., Tyre);
            }
        }
        self.row(-10., 93., 0., 15., &[Cone, Can]);
        self.row(-62., 59., 0., 15., &[Cone, Can, Cone]);
        self.crates(70., 68., 1);
        self.crates(51., 68., 2);
        self.crates(31., 68., 3);
        self.crates(11., 68., 4);
        self.block([-15., 77., 46.], [33., 72., 2.], BROWN);
        for j in 0..16 {
            self.model(-15., 43.25 + j as f32 * 4.5, 48.).bar([0., 0., 0.14], [33., 4.25, 0.28], OAK * (0.84 + 0.06 * (j % 4) as f32));
        }
        for x in [-29., -1.] {
            self.block([x, 44., 0.], [2., 2., 46.], IRON);
            self.model(x, 44., 0.).line([0., 0., 33.], [0., 12., 46.], 0.85, IRON);
        }
        self.prop(48., 168., 52., Drum);
        self.prop(30., 168., 52., Drum);
        for x in [-90., 90.] {
            // На переход с палатки надо запрыгнуть. Под ним свободный переулок.
            self.block([x, 148., 43.], [40., 19., 2.], BROWN);
            for j in -4..=4 {
                self.model(x + j as f32 * 4.4, 148., 45.).bar([0., 0., 0.24], [4., 19., 0.48], OAK);
            }
        }
    }

    fn van(&mut self) {
        // За кузовом можно укрыться, внутрь — через задние двери или боковую прорезь.
        // Между осями остаётся десять единиц просвета.
        self.block([-13., 0., 10.], [76., 36., 3.], IRON);
        self.block([-13., 0., 40.], [76., 36., 2.], CREAM);
        self.block([-13., 17., 13.], [76., 2., 27.], CREAM);
        self.block([24., 0., 13.], [2., 34., 27.], CREAM);
        self.block([0., -17., 13.], [50., 2., 27.], CREAM);
        self.block([36., 0., 9.], [23., 33., 23.], GOLD);
        self.block([54., 0., 9.], [13., 32., 10.], GOLD);
        for x in [-34., 42.] {
            for side in [-1., 1.] {
                let y = side * 15.;
                self.solid([x, y, 0.], [15., 7., 15.]);
                let m = self.model(x, y, 7.5);
                for (r, w, c) in [(7.5, 3.5, INK), (4.5, 3.9, IRON), (1.9, 4.3, INK)] {
                    m.0.rod(m.1 - Vec3::Y * w, m.1 + Vec3::Y * w, (r, r), 16, c, mark::SOLID, 0.);
                }
            }
        }
        let mut m = self.model(0., 0., 0.);
        for side in [-1., 1.] {
            // Уплотнитель, блик в форточке, шов двери и порог.
            m.bar([36., 16.54 * side, 25.], [18.5, 0.35, 11.5], INK);
            m.bar([36., 16.6 * side, 25.], [17., 0.6, 10.], BLUE * 0.47);
            m.bar([40., 17. * side, 25.], [0.65, 0.4, 10.], INK);
            m.line([29., 17. * side, 21.], [35., 17. * side, 29.], 0.33, IRON);
            m.line([32., 17. * side, 21.], [38., 17. * side, 29.], 0.17, IRON);
            m.bar([27.5, 16.58 * side, 15.], [0.35, 0.3, 10.], BROWN);
            m.bar([32., 17. * side, 9.], [12., 2., 1.6], INK);
            m.bar([52., 16.1 * side, 16.], [4., 0.7, 1.5], RED);
            m.bar([-13., 18.2 * side, 40.], [77., 0.55, 1.6], IRON);
            m.bar([-13., 18.2 * side, 12.], [77., 0.65, 1.4], INK);
            for x in [-50., -25., 24.] {
                m.bar([x, 18.2 * side, 26.], [1.3, 0.6, 27.], IRON);
                for z in [14., 24., 36.] {
                    m.round([x, 18.6 * side, z], [0.44; 3], INK);
                }
            }
            for x in [-34., 42.] {
                for i in 0..6 {
                    let p = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 6.) * 3.2;
                    m.round([x + p.x, 19. * side, 7.5 + p.y], [0.56; 3], INK);
                }
            }
            for i in 0..7 {
                m.bar([-46. + i as f32 * 11., 18.6 * side, 12.], [4., 0.25, 0.6], if i % 2 == 0 { RED } else { WHITE });
            }
            m.bar([32., 16.7 * side, 17.], [3., 0.7, 0.7], INK);
            m.bar([45., 19. * side, 22.], [2., 5., 1.], INK);
            m.bar([45., 21. * side, 24.], [2., 1.8, 5.], IRON);
            m.bar([60.7, 12. * side, 16.], [1., 6., 4.], GLOW);
            m.bar([-51., 15. * side, 11.], [1., 4., 2.5], RED);
        }
        m.bar([47.7, 0., 25.], [0.7, 29., 10.], BLUE * 0.47);
        m.bar([48.1, 0., 25.], [0.6, 1., 11.], INK);
        for y in [-13., 1.] {
            m.line([48.35, y, 21.], [48.35, y + 9., 24.], 0.3, INK);
        }
        for i in 0..9 {
            m.bar([-47. + 8. * i as f32, 0., 42.2], [0.9, 35., 0.4], IRON);
        }
        m.bar([61., 0., 10.], [2., 35., 3.], INK);
        for z in [13., 15., 17.] {
            m.bar([60.8, 0., z], [1., 14., 1.3], INK);
        }
        m.bar([-51., -17., 26.], [2., 2., 28.], IRON);
        m.bar([0., -18.1, 35.], [50., 0.4, 2.], RED);
        self.sign([0., -18.2, 20.], "ПРИВОЗ", 1.12, RED);
        self.row(-12., 9., 13., 16., &[Case, Parcel]);
        self.prop(12., -6., 13., Sack);
        self.lamp(-14., 0., 37., 76.);
    }

    fn loading(&mut self) {
        self.crates(-67., 12., 1);
        self.crates(-86., 12., 2);
        self.crates(-66., -9., 3);
        self.row(34., -31., 0., 18., &[Cone, Cone, Cone]);
        self.prop(72., 29., 0., Cone);
    }

    fn flea(&mut self) {
        for (x, y) in [(-206., -102.), (-151., -165.)] {
            yard::decal(&mut self.city, Vec2::new(x, y), Vec2::new(103., 63.), 0., 0.14, leaf::RUG);
            self.block([x, y + 12., 0.], [68., 22., 10.], BROWN);
            self.block([x, y + 21., 10.], [68., 5., 14.], TEAL);
            for side in [-1., 1.] {
                self.block([x + side * 31., y + 11., 10.], [6., 22., 7.], TEAL);
            }
            for j in -1..=1 {
                let mut m = self.model(x + j as f32 * 18., y + 9., 10.);
                m.bar([0., 0., 0.5], [17.5, 17., 1.], TEAL * 1.4);
                m.bar([0., 9., 7.5], [17.5, 2., 12.], TEAL * 1.2);
                m.round([0., 7.9, 7.], [0.8; 3], GOLD);
            }
            self.row(x - 18., y - 18., 0., 18., &[Screen, Case, Stool, Set]);
        }
        // Двухсторонние ковры висят на перекладине, между рядами оставлен лаз.
        for (x, y) in [(-207., -56.), (-175., -29.)] {
            self.solid([x, y, 9.], [89., 1.5, 40.]);
            for side in [-1., 1.] {
                self.block([x + side * 46., y, 0.], [2., 2., 51.], BROWN);
                self.city.quad(
                    [[44., 49.], [-44., 49.], [-44., 9.], [44., 9.]].map(|[a, b]| Vec3::new(x + side * a, y + side * 0.65, b)),
                    leaf::CARPET,
                    Vec3::ONE,
                );
            }
            self.model(x, y, 50.).line([-47., 0., 0.], [47., 0., 0.], 1.1, OAK);
        }
        self.table(-117., -68., 64., OAK);
        self.row(-139., -68., 15., 21., &[Screen, Screen, Set]);
        self.row(-145., -88., 0., 17., &[Stool, Chair, Case, Ball]);
        self.row(-258., -178., 0., 17., &[Case, Parcel, Boots]);
        self.crates(-256., -149., 2);
        self.crates(-236., -149., 1);
        self.prop(-256., -149., 24., Screen);
        self.prop(-221., -153., 0., Flower);
        self.lamp(-175., -56., 47., 102.);
        self.lamp(-150., -133., 47., 105.);
        self.block([-150., -133., 0.], [1.8, 1.8, 50.], IRON);
        self.sign([-188., -56., 50.], "МЕБЕЛЬ", 1.52, TEAL);
    }

    fn loft(&mut self) {
        // Голубятня на сваях. Два яруса, лаз в стене, гнёзда и смотровая площадка.
        for x in [151., 239.] {
            for y in [-151., -90.] {
                self.block([x, y, 0.], [4., 4., 70.], BROWN);
            }
        }
        self.block([195., -120., 25.], [97., 74., 3.], OAK);
        self.block([195., -120., 68.], [103., 77., 3.], TEAL);
        for j in -8..=8 {
            self.model(195. + j as f32 * 6., -120., 71.).bar([0., 0., 0.27], [0.7, 76., 0.54], TEAL * 0.5);
        }
        for x in [151., 239.] {
            for y in [-151., -90.] {
                let mut m = self.model(x, y, 0.);
                m.line([0., 0., 14.], [(195. - x) * 0.25, 0., 25.], 1.3, OAK);
                m.line([0., 0., 14.], [0., (-120. - y) * 0.35, 25.], 1.3, OAK);
            }
        }
        self.block([195., -88., 28.], [91., 3., 40.], OAK);
        self.block([239., -121., 28.], [3., 65., 40.], OAK);
        for x in [164., 224.] {
            self.block([x, -151., 28.], [24., 2., 40.], BROWN);
            let mut m = self.model(x, -151., 28.);
            for i in 0..5 {
                m.bar([i as f32 * 4.8 - 9.6, -1., 20.], [4.4, 0.8, 40.], OAK * (0.77 + 0.11 * (i % 3) as f32));
            }
            for z in [3., 35.] {
                m.bar([0., -1.5, z], [24., 1.2, 2.], TEAL);
            }
            m.line([-11., -2., 4.], [11., -2., 34.], 1., BROWN);
        }
        for i in 0..9 {
            let x = 157. + 9.4 * i as f32;
            self.model(x, -89.7, 28.).bar([0., 0., 20.], [1., 0.6, 40.], BROWN);
            for z in [40., 54.] {
                let mut m = self.model(x, -91., z);
                m.bar([0., 0., 0.], [7., 3., 8.], CREAM);
                m.round([0., -1.6, 0.], [2.4, 0.5, 2.9], INK);
                m.bar([0., -3., -3.5], [7., 5., 0.6], BROWN);
            }
        }
        self.row(166., -104., 28., 19., &[Cage, Cage, Sack, Bucket]);
        self.row(165., -99., 0., 16., &[Sack, Sack, Milk, Cage]);
        self.row(183., -146., 0., 17., &[Cage, Bucket, Boots]);
        self.prop(205., -126., 28., Stool);
        self.crates(126., -126., 1);
        self.crates(126., -106., 2);
        self.crates(126., -86., 3);
        self.crates(126., -66., 4);
        self.crates(147., -66., 5);
        self.crates(192., -171., 1);
        self.crates(212., -171., 2);
        self.row(145., -184., 0., 15., &[Sack, Cage, Bucket]);
        self.sign([195., -155., 62.], "ГОЛУБИ", 1.65, RED);
        self.lamp(203., -133., 59., 81.);
        self.lamp(158., -153., 22., 69.);
        self.lamp(112., -57., 50., 86.);
        self.block([108., -57., 0.], [2., 2., 55.], IRON);
        self.model(108., -57., 54.).line([0., 0., 0.], [4., 0., 0.], 1., IRON);
        self.model(203., -133., 62.).line([0., 0., 0.], [0., 0., 6.], 0.45, INK);
        self.solid([232., -97., 71.], [2., 2., 38.]);
        let mut m = self.model(232., -97., 71.);
        m.line([0., 0., 0.], [0., 0., 38.], 0.85, IRON);
        m.line([-15., 0., 32.], [15., 0., 32.], 0.55, IRON);
        for i in -2..=2 {
            m.line([i as f32 * 6., -6., 32.], [i as f32 * 6., 6., 32.], 0.44, IRON);
        }
    }

    fn bike(&mut self, x: f32, y: f32, paint: Vec3) {
        self.solid([x, y, 0.], [35., 4., 19.]);
        let mut m = self.model(x, y, 0.);
        for dx in [-11., 11.] {
            for i in 0..14 {
                let wheel = |j: i32| {
                    let p = Vec2::from_angle(std::f32::consts::TAU * j as f32 / 14.) * 6.6;
                    [dx + p.x, 0., 7. + p.y]
                };
                m.line(wheel(i), wheel(i + 1), 0.76, INK);
                if i % 2 == 0 {
                    m.line([dx, 0., 7.], wheel(i), 0.16, IRON);
                }
            }
        }
        for (a, b) in [
            ([-11., 0., 7.], [-4., 0., 15.]),
            ([-11., 0., 7.], [0., 0., 6.]),
            ([-4., 0., 15.], [0., 0., 6.]),
            ([0., 0., 6.], [8., 0., 15.]),
            ([-4., 0., 15.], [8., 0., 15.]),
            ([11., 0., 7.], [7., 0., 19.]),
        ] {
            m.line(a, b, 0.67, paint);
        }
        m.bar([-4., 0., 16.], [6., 3., 1.6], INK);
        m.line([7., -4., 19.], [7., 4., 19.], 0.55, IRON);
        m.round([0., 0., 6.], [1.5, 1., 1.5], IRON);
        m.line([0., -1., 6.], [2., -1., 4.], 0.46, INK);
        m.bar([2., -1.8, 4.], [1.5, 1.8, 0.6], INK);
    }

    fn backyards(&mut self) {
        // Вдоль западной стены — шкафы, внутри одного из них можно пересидеть погоню.
        let x = -256.;
        for y in [-119., -84.] {
            self.block([x - 8., y, 0.], [2., 28., 37.], BROWN);
            for dy in [-13., 13.] {
                self.block([x, y + dy, 0.], [18., 2., 37.], OAK);
            }
            self.block([x, y, 36.], [19., 28., 2.], BROWN);
            self.block([x, y, 25.], [18., 26., 1.], OAK);
            self.prop(x, y, 26., Set);
        }
        self.prop(-256., -84., 38., Flower);
        self.block([-247., -84., 0.], [2., 25., 36.], OAK);
        self.model(-245.5, -84., 18.).bar([0., 0., 0.], [1., 1., 6.], GOLD);
        // Ремонтная доска с инструментами и вытяжка с колпаком на крыше.
        let mut m = self.model(-24., 181., 36.);
        m.bar([0., 0., 0.], [74., 1., 17.], BROWN);
        for i in 0..9 {
            let x = (i as f32 - 4.) * 8.;
            m.bar([x, -0.9, 0.], [1.2, 1., 10.], if i % 2 == 0 { RED } else { IRON });
            if i % 2 == 0 {
                m.bar([x, -1., 5.], [6., 1.7, 2.4], IRON);
            } else {
                for dx in [-1., 1.] {
                    m.line([x, -1., 4.], [x + dx * 2., -1., 6.], 0.64, IRON);
                }
            }
        }
        self.solid([-46., 165., 52.], [12., 12., 20.]);
        let mut m = self.model(-46., 165., 52.);
        m.drum(0., 4., 8., INK);
        m.drum(4., 13., 5., IRON);
        m.turned(&[(8., 16.), (8., 17.), (1., 20.), (0., 20.)], RED);
        self.bike(216., -42., RED);
        self.bike(173., -40., TEAL);
        self.bike(-29., 194., BLUE);
        self.bike(-132., 192., RED);
        // Ящики обратной тары за прилавками, с двумя проходами вдоль ограды.
        for x in [-244., -226., -185., -83., 85., 112., 188., 207., 246.] {
            self.prop(x, 193., 0., Parcel);
            if x < 0. {
                self.prop(x, 193., 10., Parcel);
            }
        }
        self.row(106., -22., 0., 16., &[Drum, Can, Drum]);
        self.row(230., -182., 0., 17., &[Case, Milk]);
        self.row(-258., -38., 0., 15., &[Sack, Boots]);
        self.row(-90., -125., 0., 14., &[Chair, Set]);
        self.row(-72., -80., 0., 14., &[Case, Parcel]);
        self.row(-41., -73., 0., 14., &[Stool, Bucket]);
        self.row(117., 24., 0., 12., &[Pot, Bottle, Kettle]);
        self.row(200., 24., 0., 15., &[Flower, Stool]);
        self.row(247., -47., 0., 15., &[Cage, Sack]);
        self.row(91., -106., 0., 13., &[Sack, Milk]);
        for (x, y) in [(-260., 148.), (261., 148.), (-262., -190.), (259., -198.)] {
            self.prop(x, y, 0., Flower);
        }
    }

    fn records(&mut self) {
        // Два развала у входа. В середине остаётся прямая видимость до фургона.
        self.table(-44., -101., 55., BROWN);
        self.row(-64., -101., 15., 14., &[Speaker, Vinyl, Alarm, Shade]);
        self.row(-64., -116., 0., 14., &[Books, Tape, Speaker, Doll]);
        self.table(51., -83., 62., TEAL);
        self.row(28., -83., 15., 15., &[Shade, Books, CameraBox, Tape]);
        self.row(30., -102., 0., 14., &[Doll, Alarm, Doll, Books]);
        self.row(27., -65., 0., 17., &[Stool, Case, Chair]);
        self.row(-132., -47., 0., 17., &[Vinyl, Speaker, Tape]);
        self.prop(-209., -93., 10., CameraBox);
        self.prop(-144., -156., 10., Doll);
        for x in [-22., 28.] {
            self.map.lamps.push(Vec3::new(x, -93., 54.));
        }
    }

    fn street(&mut self) {
        for (x, y) in [(-264., -15.), (-87., -47.), (88., -47.), (262., -32.), (-90., 97.), (91., 97.)] {
            self.block([x, y, 0.], [2.4, 2.4, 75.], IRON);
            self.block([x, y, 0.], [5., 5., 7.], INK);
            let mut m = self.model(x, y, 0.);
            m.line([0., 0., 52.], [0., 12., 65.], 1., IRON);
            m.line([0., 0., 65.], [0., 14., 65.], 1.2, IRON);
            self.lamp(x, y + 14., 62., 104.);
        }
        for (a, b) in [
            ([-264., -15., 75.], [-87., -47., 75.]),
            ([-87., -47., 75.], [88., -47., 75.]),
            ([88., -47., 75.], [262., -32., 75.]),
            ([-90., 97., 75.], [91., 97., 75.]),
            ([-87., -47., 75.], [-90., 97., 75.]),
            ([88., -47., 75.], [91., 97., 75.]),
            ([-87., -47., 75.], [-150., -133., 50.]),
            ([-150., -133., 50.], [-264., -15., 75.]),
        ] {
            let a = Vec3::from(a);
            let b = Vec3::from(b);
            let pos = |u: f32| a.lerp(b, u) - Vec3::Z * 48. * u * (1. - u);
            let mut m = self.model(0., 0., 0.);
            for i in 0..14 {
                let p = pos(i as f32 / 14.);
                m.line(p.to_array(), pos((i + 1) as f32 / 14.).to_array(), 0.28, INK);
                if i > 0 {
                    m.line(p.to_array(), (p - Vec3::Z * 2.).to_array(), 0.48, INK);
                    m.round((p - Vec3::Z * 3.).to_array(), [1.2, 1.2, 1.7], [GLOW, Vec3::new(2., 0.17, 0.08), GLOW, Vec3::new(0.22, 1.5, 1.2)][i % 4]);
                }
            }
        }
        for (x, y) in [(-182., -1.), (135., -14.), (51., -101.), (-51., 107.)] {
            yard::decal(&mut self.city, Vec2::new(x, y), Vec2::splat(15.), 0.36, 0.12, leaf::HATCH);
        }
        for x in [-237., -182., -127., 128., 182., 237.] {
            for y in [-21., 15.] {
                self.model(x, y, 0.).bar([0., 0., 0.09], [31., 1.5, 0.15], CREAM * 0.7);
            }
        }
        for x in [-66., 66.] {
            for y in [-125., -107., -89.] {
                self.model(x, y, 0.).bar([0., 0., 0.08], [1.3, 12., 0.13], CREAM);
            }
            self.prop(x, -156., 0., Cone);
        }
        self.prop(-78., -182., 0., Can);
        self.crates(65., -185., 1);
        self.crates(85., -185., 2);
        self.row(-44., -189., 0., 19., &[Parcel, Stool, Milk, Bucket, Parcel]);
    }
}

pub(super) fn build() -> (Market, Shape, Shape, Shape) {
    let mut lot = Lot { map: Market::default(), clay: Shape::new(Vec2::ONE), city: Shape::new(leaf::LEAF) };
    for (x, y, tile) in [(-180., 107., leaf::SLABS), (180., 107., leaf::SLABS), (191., -119., leaf::GRASS)] {
        lay(&mut lot.city, (x - 83., x + 83.), (y - 78., y + 78.), 0.08, tile, Vec2::splat(63.), 1.);
    }
    // За забором: дворы в просветах между пятиэтажками, видимые с крыш.
    use crate::minigames::balkon::Prop as Cover;
    use crate::minigames::balkon::view::{cover, house, tree};
    for side in [-1., 1.] {
        house(&mut lot.city, Vec2::new(side * 350., -401.), (9, 78.), -side * 2.6, 7, 0.85);
        house(&mut lot.city, Vec2::new(side * 521., 238.), (7, 80.), -side * 1.1, 8, 0.75);
        for i in 0..5 {
            tree(&mut lot.city, Vec2::new(side * (186. + i as f32 * 31.), -251. + (i % 2) as f32 * 13.), 90. + i as f32 * 5., i as f32 + side, 8);
        }
        for i in 0..4 {
            cover(&mut lot.city, Cover::Garage, Vec2::new(side * (32. + i as f32 * 65.), -246.));
        }
    }
    for side in [-1., 1.] {
        lot.solid([side * EDGE.x, 0., 0.], [3., EDGE.y * 2., yard::FENCE]);
        lot.solid([0., side * EDGE.y, 0.], [EDGE.x * 2., 3., yard::FENCE]);
    }
    lot.produce();
    lot.tea();
    lot.garage();
    lot.loading();
    lot.flea();
    lot.loft();
    lot.street();
    lot.backyards();
    lot.records();
    // Весь груз и свет фургона идут в конце списков до отъезда.
    lot.map.parked = (lot.map.blocks.len(), lot.map.goods.len(), lot.map.lamps.len());
    let stalls = std::mem::replace(&mut lot.clay, Shape::new(Vec2::ONE));
    lot.van();
    (lot.map, stalls, lot.city, lot.clay)
}
