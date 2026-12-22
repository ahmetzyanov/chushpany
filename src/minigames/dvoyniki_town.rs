//! Двор «Двойников»: структурная генерация. Квартал режется улицами на участки, у каждого участка
//! своё назначение (рынок, огород, бельё…), и внутри всё стоит рядами или вокруг середины, а не вразброс.
//! Здесь же места, у которых толпа останавливается, и поля расстояний до них: по ним ходят болванчики.
//!
//! Только целые числа и простые дроби: по сети двор и пути у всех совпадают до бита.
use crate::common::GameRng;
use bevy::prelude::*;

/// Клетка двора и его размер в клетках: 704×416 — около пяти экранов.
pub(super) const C: f32 = 16.;
pub(super) const GW: i32 = 44;
pub(super) const GH: i32 = 26;
pub(super) const HALF: Vec2 = Vec2::new(GW as f32 * C * 0.5, GH as f32 * C * 0.5);
/// Полуразмер ног: ходим точкой опоры, а не всем рисунком.
const FOOT: Vec2 = Vec2::new(4., 3.);
/// Цена шага прямо и наискосок.
const STEP: u16 = 10;
const SLANT: u16 = 14;
pub(super) const FAR: u16 = u16::MAX;
/// Подъезды дома сверху и калитки снизу (клетки по x).
pub(super) const DOORS: [i32; 6] = [3, 11, 18, 25, 33, 40];
pub(super) const GATES: [i32; 2] = [12, 31];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Theme {
    Playground,
    Market,
    Garden,
    Laundry,
    Square,
    Parking,
    Sport,
    Dump,
}

const THEMES: [Theme; 8] =
    [Theme::Playground, Theme::Market, Theme::Garden, Theme::Laundry, Theme::Square, Theme::Parking, Theme::Sport, Theme::Dump];

/// Что стоит во дворе. Порядок — как в `SPECS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(super) enum Kind {
    Slide,
    Swing,
    Sandbox,
    Carousel,
    Linen,
    Domino,
    Flowers,
    Dovecote,
    Bread,
    Stall,
    News,
    Kvass,
    Cabbage,
    Greenhouse,
    Carpet,
    Tree,
    Lamp,
    Bench,
    Urn,
    Hedge,
    Fence,
    Tyres,
    Hoop,
    Transformer,
    Garages,
    Sedan,
    Van,
    Dumpsters,
    Crates,
    Container,
    Pipes,
}

/// Подходят ли к предмету: никак, спереди или со всех сторон.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Visit {
    No,
    Front,
    Around,
}

/// (клеток в ширину, в глубину, как подходят)
const SPECS: [(i32, i32, Visit); 31] = {
    use Visit::*;
    [
        (2, 1, Front),
        (3, 1, Front),
        (2, 2, Around),
        (2, 2, Around),
        (4, 1, Front),
        (2, 1, Around),
        (2, 2, Around),
        (1, 1, Front),
        (3, 2, Front),
        (4, 1, Front),
        (2, 1, Front),
        (2, 1, Front),
        (4, 1, Front),
        (3, 2, Front),
        (2, 1, Front),
        (1, 1, No),
        (1, 1, No),
        (2, 1, Front),
        (1, 1, No),
        (3, 1, No),
        (3, 1, No),
        (1, 1, No),
        (1, 1, Front),
        (2, 1, No),
        (5, 2, Front),
        (4, 1, Front),
        (4, 1, Front),
        (4, 1, Front),
        (3, 1, Front),
        (5, 1, Front),
        (4, 1, Front),
    ]
};

impl Kind {
    pub(super) fn foot(self) -> (i32, i32) {
        let (w, h, _) = SPECS[self as usize];
        (w, h)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Prop {
    pub kind: Kind,
    /// Середина нижнего края: от неё рисуем и по ней сортируем глубину.
    pub at: Vec2,
}

/// Участок в клетках.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Lot {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub theme: Theme,
}

impl Lot {
    pub(super) fn rect(&self) -> Rect {
        let min = Vec2::new(self.x as f32, self.y as f32) * C - HALF;
        Rect { min, max: min + Vec2::new(self.w as f32, self.h as f32) * C }
    }
}

/// Место, где останавливаются: у прилавка, на лавке, у качелей.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Spot {
    pub cell: (i32, i32),
    /// Куда смотреть: влево ли предмет.
    pub left: bool,
    pub lot: Option<usize>,
    /// Цена пути сюда из каждой клетки.
    pub field: Vec<u16>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Town {
    solid: Vec<bool>,
    pub lots: Vec<Lot>,
    pub props: Vec<Prop>,
    pub spots: Vec<Spot>,
    /// Путь до ближайшего подъезда или калитки.
    pub home: Vec<u16>,
}

fn index(x: i32, y: i32) -> usize {
    (y * GW + x) as usize
}

pub(super) fn center((x, y): (i32, i32)) -> Vec2 {
    (Vec2::new(x as f32, y as f32) + 0.5) * C - HALF
}

pub(super) fn cell(p: Vec2) -> (i32, i32) {
    let c = ((p + HALF) / C).floor().as_ivec2();
    (c.x.clamp(0, GW - 1), c.y.clamp(0, GH - 1))
}

impl Town {
    pub(super) fn new(rng: &mut GameRng) -> Self {
        let mut t = Town { solid: vec![false; (GW * GH) as usize], lots: vec![], props: vec![], spots: vec![], home: vec![] };
        // Кольцевая улица в две клетки, внутри — участки, между ними такие же улицы.
        let mut plots = vec![];
        split(rng, (2, 2, GW - 4, GH - 4), &mut plots);
        let mut themes = THEMES;
        rng.shuffle(&mut themes);
        t.lots = plots.iter().enumerate().map(|(i, &(x, y, w, h))| Lot { x, y, w, h, theme: themes[i % THEMES.len()] }).collect();
        for i in 0..t.lots.len() {
            t.furnish(i, rng);
            t.trim(i, rng);
        }
        t.street(rng);
        t.finish();
        t
    }

    pub(super) fn free(&self, x: i32, y: i32) -> bool {
        (0..GW).contains(&x) && (0..GH).contains(&y) && !self.solid[index(x, y)]
    }

    /// Поставить предмет левым нижним углом в клетку. Не влезает — ничего не делаем.
    fn put(&mut self, kind: Kind, x: i32, y: i32) -> bool {
        let (w, h) = kind.foot();
        if (0..h).any(|dy| (0..w).any(|dx| !self.free(x + dx, y + dy))) {
            return false;
        }
        for dy in 0..h {
            for dx in 0..w {
                self.solid[index(x + dx, y + dy)] = true;
            }
        }
        let at = Vec2::new(x as f32 + w as f32 * 0.5, y as f32) * C - HALF;
        self.props.push(Prop { kind, at });
        true
    }

    /// Ряды с проходами в две клетки: прилавки, грядки, верёвки, машины. В ряду — одно и то же.
    fn rows(&mut self, rng: &mut GameRng, r: (i32, i32, i32, i32), kinds: &[Kind]) {
        let (x, y, w, h) = r;
        let mut top = y + h;
        let mut last = None;
        loop {
            let fits: Vec<Kind> = kinds.iter().copied().filter(|k| k.foot().0 <= w && top - k.foot().1 >= y).collect();
            // соседние ряды разные, если есть из чего выбрать
            let other: Vec<Kind> = fits.iter().copied().filter(|k| Some(*k) != last).collect();
            let Some(kind) = rng.pick(if other.is_empty() { &fits } else { &other }) else { break };
            last = Some(kind);
            let (kw, kh) = kind.foot();
            let n = (w + 1) / (kw + 1);
            let left = x + (w - (n * (kw + 1) - 1)) / 2;
            let skip = if n > 2 && rng.chance(0.4) { rng.int(0, n) } else { -1 };
            for i in (0..n).filter(|&i| i != skip) {
                self.put(kind, left + i * (kw + 1), top - kh);
            }
            top -= kh + 2;
        }
    }

    /// Изгородь по верхнему и нижнему краю с проходом посередине. Возвращает, что осталось внутри.
    fn hem(&mut self, lot: Lot, kind: Kind) -> (i32, i32, i32, i32) {
        let Lot { x, y, w, h, .. } = lot;
        if h < 9 {
            return (x, y, w, h);
        }
        let n = (w - 2) / 2 / 3;
        for row in [y, y + h - 1] {
            for i in 0..n {
                self.put(kind, x + i * 3, row);
                self.put(kind, x + w - 3 - i * 3, row);
            }
        }
        (x, y + 2, w, h - 4)
    }

    fn furnish(&mut self, i: usize, rng: &mut GameRng) {
        use Kind::*;
        let lot = self.lots[i];
        let Lot { x, y, w, h, theme } = lot;
        match theme {
            Theme::Market => self.rows(rng, (x, y, w, h), &[Bread, Stall, Stall, News, Kvass]),
            Theme::Garden => {
                let r = self.hem(lot, Fence);
                self.rows(rng, r, &[Cabbage, Cabbage, Greenhouse]);
            }
            Theme::Laundry => self.rows(rng, (x, y, w, h), &[Linen, Linen, Carpet]),
            Theme::Parking => self.rows(rng, (x, y, w, h), &[Garages, Sedan, Sedan, Van]),
            Theme::Dump => self.rows(rng, (x, y, w, h), &[Dumpsters, Crates, Container, Pipes, Transformer]),
            Theme::Playground => {
                // четыре снаряда по четвертям, между ними крестом проход
                let (x, y, w, h) = self.hem(lot, Hedge);
                let mut toys = [Slide, Swing, Sandbox, Carousel];
                rng.shuffle(&mut toys);
                for (k, toy) in toys.into_iter().enumerate() {
                    let (tw, th) = toy.foot();
                    let (qx, qy) = (x + (k as i32 % 2) * (w / 2 + 1), y + (k as i32 / 2) * (h / 2 + 1));
                    let (qw, qh) = (w / 2 - 1, h / 2 - 1);
                    self.put(toy, qx + (qw - tw).max(0) / 2, qy + (qh - th).max(0) / 2);
                }
            }
            Theme::Square => {
                // середина — клумба или голубятня, вокруг столы и лавки зеркально
                let (x, y, w, h) = self.hem(lot, Hedge);
                let mid = rng.pick(&[Flowers, Dovecote]).unwrap();
                let (mw, mh) = mid.foot();
                self.put(mid, x + (w - mw) / 2, y + (h - mh) / 2);
                let seat = rng.pick(&[Domino, Bench]).unwrap();
                for (kind, dy) in [(seat, h - 1), (if seat == Domino { Bench } else { Domino }, 0)] {
                    self.put(kind, x + 1, y + dy);
                    self.put(kind, x + w - 3, y + dy);
                }
                for tx in [x, x + w - 1] {
                    self.put(Tree, tx, y + h / 2);
                }
            }
            Theme::Sport => {
                self.put(Hoop, x + 1, y + h / 2);
                self.put(Hoop, x + w - 2, y + h / 2);
                for k in 0..w / 5 {
                    self.put(if k % 2 == 0 { Bench } else { Carpet }, x + 2 + k * 5, y + h - 1);
                }
            }
        }
    }

    /// Дозаполнить пустоты мелочью по теме, зеркально слева и справа. Вокруг — две свободные клетки.
    fn trim(&mut self, i: usize, rng: &mut GameRng) {
        use Kind::*;
        let Lot { x, y, w, h, theme } = self.lots[i];
        let kinds: &[Kind] = match theme {
            Theme::Playground => &[Bench, Tree, Tyres],
            Theme::Square => &[Tree, Bench, Flowers],
            Theme::Sport => &[Bench, Tyres],
            Theme::Garden => &[Tree, Urn],
            Theme::Laundry => &[Tree, Bench],
            Theme::Market => &[Crates, Bench, Urn],
            Theme::Parking | Theme::Dump => &[Tyres, Crates],
        };
        for dy in 0..h {
            // середина спортплощадки остаётся полем
            if theme == Theme::Sport && dy != 0 && dy != h - 1 {
                continue;
            }
            for dx in 0..w / 2 {
                let kind = rng.pick(kinds).unwrap();
                let (kw, kh) = kind.foot();
                for px in [x + dx, x + w - dx - kw] {
                    let roomy = (-2..kh + 2).all(|a| (-2..kw + 2).all(|b| self.free(px + b, y + dy + a)));
                    if roomy && px >= x && px + kw <= x + w && dy + kh <= h {
                        self.put(kind, px, y + dy);
                    }
                }
            }
        }
    }

    /// Уличная мелочь в ритме: фонари на углах участков, вдоль забора лавки, урны и деревья.
    fn street(&mut self, rng: &mut GameRng) {
        for lot in self.lots.clone() {
            for (x, y) in [(lot.x, lot.y), (lot.x + lot.w - 1, lot.y + lot.h - 1)] {
                self.put(Kind::Lamp, x, y);
            }
        }
        let shift = rng.int(0, 3);
        for x in (5 + shift..GW - 3).step_by(7) {
            // у дома — лавки между подъездами, внизу — деревья между калитками
            if DOORS.iter().all(|d| !(x - 1..=x + 2).contains(d)) {
                self.put(Kind::Bench, x, GH - 1);
                self.put(Kind::Urn, x + 2, GH - 1);
            }
            if GATES.iter().all(|g| (g - x).abs() > 2) {
                self.put(if x % 2 == 0 { Kind::Tree } else { Kind::Bench }, x, 0);
            }
        }
        for y in (4 + shift..GH - 4).step_by(6) {
            for x in [0, GW - 1] {
                self.put(rng.pick(&[Kind::Tree, Kind::Tyres, Kind::Urn]).unwrap(), x, y);
            }
        }
    }

    /// Закрыть недостижимое, собрать места остановок и посчитать пути.
    fn finish(&mut self) {
        let homes: Vec<_> = DOORS.iter().map(|&x| (x, GH - 1)).chain(GATES.iter().map(|&x| (x, 0))).filter(|&(x, y)| self.free(x, y)).collect();
        self.home = self.field(&homes);
        for i in 0..self.solid.len() {
            self.solid[i] |= self.home[i] == FAR;
        }
        let mut seen: Vec<(i32, i32)> = vec![];
        for p in self.props.clone() {
            let (w, h, visit) = SPECS[p.kind as usize];
            let (x, y) = cell(p.at + Vec2::new(-w as f32 * C * 0.5 + 1., 1.));
            let mut near: Vec<(i32, i32)> = vec![];
            if visit != Visit::No {
                near.extend((0..w).map(|dx| (x + dx, y - 1)));
            }
            if visit == Visit::Around {
                near.extend((0..w).map(|dx| (x + dx, y + h)));
                near.extend((0..h).flat_map(|dy| [(x - 1, y + dy), (x + w, y + dy)]));
            }
            for c in near {
                if self.free(c.0, c.1) && !seen.contains(&c) {
                    seen.push(c);
                    let lot = self.lots.iter().position(|l| (l.x - 1..=l.x + l.w).contains(&c.0) && (l.y - 1..=l.y + l.h).contains(&c.1));
                    let field = self.field(&[c]);
                    self.spots.push(Spot { cell: c, left: center(c).x > p.at.x, lot, field });
                }
            }
        }
    }

    /// Цена пути до ближайшей из `goals` из каждой клетки. Шаг стоит не больше `SLANT`, поэтому вместо кучи —
    /// кольцо корзин по цене: полей во дворе полсотни, и болванчики считают свои на ходу.
    pub(super) fn field(&self, goals: &[(i32, i32)]) -> Vec<u16> {
        const RING: usize = SLANT as usize + 1;
        let mut d = vec![FAR; self.solid.len()];
        let mut ring: [Vec<(i32, i32)>; RING] = Default::default();
        for &(x, y) in goals {
            d[index(x, y)] = 0;
            ring[0].push((x, y));
        }
        let (mut cost, mut left) = (0u16, goals.len());
        while left > 0 {
            while let Some((x, y)) = ring[cost as usize % RING].pop() {
                left -= 1;
                if cost > d[index(x, y)] {
                    continue;
                }
                for (nx, ny, step) in self.around(x, y) {
                    let next = cost + step;
                    if next < d[index(nx, ny)] {
                        d[index(nx, ny)] = next;
                        ring[next as usize % RING].push((nx, ny));
                        left += 1;
                    }
                }
            }
            cost += 1;
        }
        d
    }

    /// Соседние клетки и цена шага. Наискосок — только если не режем угол.
    fn around(&self, x: i32, y: i32) -> impl Iterator<Item = (i32, i32, u16)> + '_ {
        const NEAR: [(i32, i32); 8] = [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)];
        NEAR.into_iter().filter_map(move |(dx, dy)| {
            let slant = dx != 0 && dy != 0;
            let ok = self.free(x + dx, y + dy) && (!slant || self.free(x + dx, y) && self.free(x, y + dy));
            ok.then_some((x + dx, y + dy, if slant { SLANT } else { STEP }))
        })
    }

    pub(super) fn cost(&self, field: &[u16], p: Vec2) -> u16 {
        let (x, y) = cell(p);
        field[index(x, y)]
    }

    /// Следующая клетка по полю. Из равных берём ту, что ближе к прежнему ходу: меньше петляния.
    pub(super) fn next(&self, field: &[u16], p: Vec2, dir: Vec2) -> Option<(i32, i32)> {
        let (x, y) = cell(p);
        self.around(x, y)
            .filter(|&(nx, ny, _)| field[index(nx, ny)] != FAR)
            .min_by_key(|&(nx, ny, step)| {
                let turn = 2. - Vec2::new((nx - x) as f32, (ny - y) as f32).normalize().dot(dir);
                (field[index(nx, ny)] + step, (turn * 8.) as i32)
            })
            .map(|(nx, ny, _)| (nx, ny))
    }

    fn fits(&self, p: Vec2) -> bool {
        [Vec2::new(-1., -1.), Vec2::new(1., -1.), Vec2::new(-1., 1.), Vec2::new(1., 1.)].into_iter().all(|k| {
            let c = ((p + k * FOOT + HALF) / C).floor().as_ivec2();
            self.free(c.x, c.y)
        })
    }

    /// Шаг с упором: оси раздельно, вдоль стены скользим.
    pub(super) fn walk(&self, mut p: Vec2, delta: Vec2) -> Vec2 {
        for axis in 0..2 {
            let d = delta[axis];
            if d == 0. {
                continue;
            }
            let mut to = p;
            to[axis] += d;
            if self.fits(to) {
                p = to;
                continue;
            }
            // до грани клетки, в которую упёрлись
            let foot = FOOT[axis] + 0.01;
            let edge = to[axis] + d.signum() * FOOT[axis] + HALF[axis];
            to[axis] = if d > 0. { (edge / C).floor() * C - HALF[axis] - foot } else { (edge / C).ceil() * C - HALF[axis] + foot };
            if (to[axis] - p[axis]) * d > 0. && self.fits(to) {
                p = to;
            }
        }
        p
    }
}

/// Делим улицей в две клетки, пока участок не станет соразмерным.
fn split(rng: &mut GameRng, r: (i32, i32, i32, i32), out: &mut Vec<(i32, i32, i32, i32)>) {
    const ROAD: i32 = 2;
    const MIN: (i32, i32) = (9, 8);
    let (x, y, w, h) = r;
    let (wide, tall) = (w > 17, h > 12);
    if wide && (!tall || rng.chance(0.65)) {
        let a = rng.int(MIN.0, w - ROAD - MIN.0 + 1);
        split(rng, (x, y, a, h), out);
        split(rng, (x + a + ROAD, y, w - a - ROAD, h), out);
    } else if tall {
        let a = rng.int(MIN.1, h - ROAD - MIN.1 + 1);
        split(rng, (x, y, w, a), out);
        split(rng, (x, y + a + ROAD, w, h - a - ROAD), out);
    } else {
        out.push(r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn town(seed: u64) -> Town {
        Town::new(&mut GameRng(rand::rngs::StdRng::seed_from_u64(seed)))
    }

    #[test]
    fn town_is_reproducible_connected_and_full() {
        assert_ne!(town(1).props, town(2).props);
        // самый долгий тест: те же 200 дворов в четыре потока
        std::thread::scope(|threads| {
            for part in 0..4 {
                threads.spawn(move || {
                    for seed in (part..200).step_by(4) {
                        let t = town(seed);
                        assert_eq!(t, town(seed));
                        assert!((4..=8).contains(&t.lots.len()), "{seed}: участков {}", t.lots.len());
                        assert!(t.props.len() >= 40, "{seed}: предметов {}", t.props.len());
                        assert!(t.spots.len() >= 40, "{seed}: мест {}", t.spots.len());
                        // назначение участков не повторяется, на каждом есть где остановиться
                        for (i, l) in t.lots.iter().enumerate() {
                            assert!(t.lots[..i].iter().all(|m| m.theme != l.theme), "{seed}: {:?}", l.theme);
                            assert!(t.spots.iter().filter(|s| s.lot == Some(i)).count() >= 2, "{seed}: пустой {l:?}");
                        }
                        // из любой свободной клетки дойти можно куда угодно, и свободного места достаточно
                        let free: Vec<usize> = (0..t.solid.len()).filter(|&i| !t.solid[i]).collect();
                        assert!(free.len() > t.solid.len() / 2);
                        assert!(free.iter().all(|&i| t.home[i] != FAR));
                        for s in &t.spots {
                            assert!(free.iter().all(|&i| s.field[i] != FAR), "{seed}: не дойти до {:?}", s.cell);
                        }
                        // подъезды и калитки не заставлены
                        assert!(DOORS.iter().all(|&x| t.free(x, GH - 1)) && GATES.iter().all(|&x| t.free(x, 0)), "{seed}");
                    }
                });
            }
        });
    }

    #[test]
    fn field_leads_home_and_walls_stop() {
        let t = town(3);
        for s in &t.spots {
            let (mut p, mut dir, mut left) = (center(s.cell), Vec2::X, 400);
            while t.cost(&t.home, p) > 0 {
                let next = center(t.next(&t.home, p, dir).unwrap());
                assert!(t.cost(&t.home, next) < t.cost(&t.home, p));
                dir = (next - p).normalize();
                // между соседними клетками ноги нигде не цепляются
                assert!(t.walk(p, next - p).abs_diff_eq(next, 0.02));
                p = next;
                left -= 1;
                assert!(left > 0);
            }
        }
        for d in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            let mut p = center(t.spots[0].cell);
            for _ in 0..2000 {
                p = t.walk(p, d * 1.6);
                assert!(t.fits(p));
            }
            assert!(!t.fits(p + d * 1.));
        }
    }
}
