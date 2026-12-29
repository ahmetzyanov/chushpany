//! «Семь вёрст». Одна рулетка на весь зал. Ввод, приём и расчёт фишек идут в общих тактах Run.
//! Координаты сукна используются для наведения, рисования сверху и уменьшенной копии в зале.
use super::*;

pub(super) const SIZE: Vec2 = Vec2::new(1600., 900.);
const GRID: Vec2 = Vec2::new(660., 210.);
const CELL: Vec2 = Vec2::new(60., 72.);
const DIMS: Vec2 = Vec2::new(14., 5.);
pub(super) const DENOMS: [u32; 5] = [1, 5, 10, 25, 50];
pub(super) const BETTING: f32 = 20.;
pub(super) const SPIN: f32 = 6.;
pub(super) const REVEAL: f32 = 4.;
/// Порядок карманов по часовой стрелке. Двойной ноль на проводе не нужен, в игре это 37.
pub(super) const SECTORS: [u8; 38] = [0, 28, 9, 26, 30, 11, 7, 20, 32, 17, 5, 22, 34, 15, 3, 24, 36, 13, 1, 37, 27, 10, 25, 29, 12, 8, 19, 31, 18, 6, 21, 33, 16, 4, 23, 35, 14, 2];
pub(super) const ARC: f32 = TAU / SECTORS.len() as f32;

pub(super) fn red(n: u8) -> bool {
    matches!(n, 1 | 3 | 5 | 7 | 9 | 12 | 14 | 16 | 18 | 19 | 21 | 23 | 25 | 27 | 30 | 32 | 34 | 36)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Field {
    Number(u8),
    Dozen(u8),
    Column(u8),
    Low,
    Even,
    Red,
    Black,
    Odd,
    High,
}

impl Field {
    pub fn multiplier(self) -> u32 {
        match self {
            Self::Number(_) => 36,
            Self::Dozen(_) | Self::Column(_) => 3,
            _ => 2,
        }
    }

    pub fn wins(self, n: u8) -> bool {
        match self {
            Self::Number(k) => n == k,
            _ if n == 0 || n == 37 => false,
            Self::Dozen(k) => (n - 1) / 12 == k,
            Self::Column(k) => (n - 1) % 3 == k,
            Self::Low => n <= 18,
            Self::High => n > 18,
            Self::Even => n % 2 == 0,
            Self::Odd => n % 2 == 1,
            Self::Red => red(n),
            Self::Black => !red(n),
        }
    }
}

/// Одна запись на каждый допустимый вид ставки. Стыки клеток отдельными ставками не считаются.
const FIELDS: usize = 50;
pub(super) fn tile(k: usize) -> (Field, Rect) {
    let rect = |x, y, w, h| {
        let min = GRID + CELL * Vec2::new(x, y);
        Rect::from_corners(min, min + CELL * Vec2::new(w, h))
    };
    match k {
        0 | 37 => (Field::Number(k as u8), rect(0., if k == 0 { 0. } else { 1.5 }, 1., 1.5)),
        1..=36 => (Field::Number(k as u8), rect(1. + ((k - 1) / 3) as f32, 2. - ((k - 1) % 3) as f32, 1., 1.)),
        38..=40 => (Field::Column((k - 38) as u8), rect(13., (40 - k) as f32, 1., 1.)),
        41..=43 => (Field::Dozen((k - 41) as u8), rect(1. + (k - 41) as f32 * 4., 3., 4., 1.)),
        _ => {
            let field = [Field::Low, Field::Even, Field::Red, Field::Black, Field::Odd, Field::High][k - 44];
            (field, rect(1. + (k - 44) as f32 * 2., 4., 2., 1.))
        }
    }
}

pub(super) fn tiles() -> impl Iterator<Item = (Field, Rect)> {
    (0..FIELDS).map(tile)
}

pub(super) fn hit(aim: Vec2) -> Option<usize> {
    let p = (aim + 1.) * SIZE * 0.5;
    tiles().position(|(_, r)| r.contains(p))
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Phase {
    #[default]
    Ready,
    Open(f32),
    /// Оставшееся время и индекс кармана. До остановки расчёта ещё нет.
    Spin(f32, usize),
    Result(f32),
}

#[derive(Clone, Debug, Default)]
struct Seat {
    here: bool,
    aim: Vec2,
    denomination: usize,
    /// Свой стек для отмены. Сумма уже вычтена из кошелька и остаётся в игре даже при выходе.
    chips: Vec<(usize, u32)>,
    /// Итог за всю смену, без фишек незаконченного круга.
    wagered: u32,
    returned: u32,
    payout: u32,
    refused: f32,
    tap: f32,
}

#[derive(Clone)]
pub(super) struct Table {
    seats: Vec<Seat>,
    pub phase: Phase,
    pub history: VecDeque<u8>,
    pub closed: bool,
}

impl Table {
    pub fn new(n: usize) -> Self {
        Self { seats: vec![Seat::default(); n], phase: Phase::Ready, history: VecDeque::new(), closed: false }
    }

    /// Сцена для снимков. Те же нажатия, списания и срок расчёта, что за обычным столом.
    pub fn demo(&mut self, crew: &mut [Mate]) {
        self.history = [17, 1, 37, 9, 28, 16, 13].into();
        for (i, m) in crew.iter_mut().enumerate().filter(|(_, m)| m.on) {
            self.sit(i);
            for k in [7 + (i % 8) * 4, 44 + i % 6, 41 + i % 3] {
                let aim = tile(k).1.center() * 2. / SIZE - 1.;
                self.play(i, Intent { main: true, action: true, aim, ..default() }, &mut m.coins);
            }
            self.seats[i].aim = Vec2::new(0.33 + 0.125 * (i as f32 - 3.5), 0.28);
        }
    }

    pub fn seated(&self, i: usize) -> bool {
        self.seats[i].here
    }
    pub fn sit(&mut self, i: usize) {
        self.seats[i].here = true;
    }
    pub fn leave(&mut self, i: usize) {
        self.seats[i].here = false;
    }
    pub fn cursor(&self, i: usize) -> Vec2 {
        self.seats[i].aim
    }
    pub fn wagered(&self, i: usize) -> u32 {
        self.seats[i].wagered
    }
    pub fn returned(&self, i: usize) -> u32 {
        self.seats[i].returned
    }
    pub fn payout(&self, i: usize) -> u32 {
        self.seats[i].payout
    }
    pub fn stake(&self, i: usize) -> u32 {
        self.seats[i].chips.iter().map(|b| b.1).sum()
    }
    pub fn denomination(&self, i: usize) -> usize {
        self.seats[i].denomination
    }
    pub fn refused(&self, i: usize) -> bool {
        self.seats[i].refused > 0.
    }
    pub fn tap(&self, i: usize) -> f32 {
        self.seats[i].tap
    }

    pub fn busy(&self) -> bool {
        matches!(self.phase, Phase::Open(_) | Phase::Spin(..))
    }

    pub fn accepting(&self) -> bool {
        !self.closed && matches!(self.phase, Phase::Ready | Phase::Open(_))
    }

    pub fn result(&self) -> Option<u8> {
        self.history.front().copied()
    }

    /// Положение каждой стопки на разметке, от -1 до 1. В одной клетке может лежать восемь разных стопок.
    pub fn stacks(&self) -> impl Iterator<Item = (usize, Vec2, u32)> + '_ {
        self.piles().map(|(i, k, a)| {
            let uv = (tile(k).1.center() - GRID) / (CELL * DIMS) * 2. - 1.;
            (i, uv, a)
        })
    }

    pub fn piles(&self) -> impl Iterator<Item = (usize, usize, u32)> + '_ {
        self.seats.iter().enumerate().flat_map(|(i, s)| {
            let mut amounts = [0; FIELDS];
            for &(k, value) in &s.chips {
                amounts[k] += value;
            }
            amounts.into_iter().enumerate().filter(|&(_, a)| a > 0).map(move |(k, a)| (i, k, a))
        })
    }

    pub fn location(uv: Vec2) -> Vec2 {
        GRID + (uv + 1.) * 0.5 * CELL * DIMS
    }

    /// Вращение диска, угол шарика от верхней точки и радиус орбиты. К моменту остановки
    /// выбранный карман проходит ровно под шариком. У стола в зале и на сукне одинаковые углы.
    pub fn wheel(&self) -> (f32, f32, f32) {
        let last = self.result().and_then(|n| SECTORS.iter().position(|&x| x == n)).unwrap_or(0);
        let from = -(last as f32) * ARC;
        let Phase::Spin(left, winner) = self.phase else { return (from, 0., 0.62) };
        let t = 1. - left / SPIN;
        let u = (t * 1.18).min(1.);
        let spin = TAU * 3. - winner as f32 * ARC - from;
        let disk = from + spin * (1. - (1. - t).powi(2));
        let ball = -TAU * 5. * (1. - (1. - t).powi(3));
        let r = 0.62 + 0.26 * (t * 12.).min(1.) * ((1. - u) * 3.).min(1.);
        let bounce = ((t - 0.72).max(0.) * 90.).sin_x().abs() * (1. - t);
        (disk, ball + 0.24 * bounce, r + bounce * 0.12)
    }

    fn play(&mut self, i: usize, it: Intent, purse: &mut u32) {
        let open = self.accepting();
        let s = &mut self.seats[i];
        s.aim = it.aim;
        if it.alt {
            self.leave(i);
            return;
        }
        if it.main != it.side {
            let step = if it.main { 1 } else { DENOMS.len() - 1 };
            s.denomination = (s.denomination + step) % DENOMS.len();
        }
        if !open {
            return;
        }
        if it.duck_press {
            if let Some((_, value)) = s.chips.pop() {
                *purse = purse.saturating_add(value);
                s.tap = 1.;
            }
        } else if it.action
            && let Some(k) = hit(it.aim)
        {
            let value = DENOMS[s.denomination];
            if *purse < value {
                s.refused = 0.8;
                return;
            }
            *purse -= value;
            s.chips.push((k, value));
            s.tap = 1.;
            s.refused = 0.;
            if self.phase == Phase::Ready {
                self.phase = Phase::Open(BETTING);
            }
        }
    }

    fn advance(&mut self, crew: &mut [Mate], rng: &mut GameRng, dt: f32) {
        for s in &mut self.seats {
            s.refused = (s.refused - dt).max(0.);
            s.tap = (s.tap - dt * 6.).max(0.);
        }
        self.phase = match self.phase {
            Phase::Ready => Phase::Ready,
            Phase::Open(left) if left > dt && !self.closed => Phase::Open(left - dt),
            Phase::Open(_) => Phase::Spin(SPIN, rng.int(0, SECTORS.len() as i32) as usize),
            Phase::Spin(left, winner) if left > dt => Phase::Spin(left - dt, winner),
            Phase::Spin(_, winner) => {
                let n = SECTORS[winner];
                self.history.push_front(n);
                self.history.truncate(7);
                for (m, s) in crew.iter_mut().zip(&mut self.seats) {
                    s.payout = 0;
                    for &(k, value) in &s.chips {
                        s.wagered = s.wagered.saturating_add(value);
                        let field = tile(k).0;
                        if field.wins(n) {
                            s.payout = s.payout.saturating_add(field.multiplier() * value);
                        }
                    }
                    s.returned = s.returned.saturating_add(s.payout);
                    m.coins = m.coins.saturating_add(s.payout);
                }
                Phase::Result(REVEAL)
            }
            Phase::Result(left) if left > dt => Phase::Result(left - dt),
            Phase::Result(_) => {
                for s in &mut self.seats {
                    s.chips.clear();
                    s.payout = 0;
                }
                Phase::Ready
            }
        }
    }
}

impl Run {
    pub(super) fn roulette(&mut self, its: &mut [Intent], rng: &mut GameRng, dt: f32, closed: bool) {
        let table = &mut self.table;
        table.closed = closed;
        table.advance(&mut self.crew, rng, dt);
        for (i, (m, it)) in self.crew.iter_mut().zip(its).enumerate() {
            if !table.seated(i) {
                continue;
            }
            let input = std::mem::take(it);
            if m.on && !m.down && !m.away {
                table.play(i, input, &mut m.coins);
                // В зале видно, кто играет и куда тянет лапу. После E место сразу свободно.
                if table.seated(i)
                    && let Some(k) = self.shift.seats[i]
                {
                    let yard = hall::Yard::finish(&self.road);
                    let inward = hall::inward(k);
                    let at = hall::edge(k) - inward * 0.36;
                    m.pos = yard.on(at.x, at.y);
                    m.stand = Stand::Ground;
                    m.m = Moves { ground: true, ..default() };
                    (m.vel, m.pace) = (Vec2::ZERO, Vec2::ZERO);
                    let aim = table.cursor(i) * Vec2::new(1., -1.);
                    let direction = yard.axis * inward.x + yard.axis.perp() * inward.y;
                    let swivel = inward.perp_dot(aim) * 0.24;
                    m.look = Vec2::new(wrap(direction.y.atan2_x(direction.x) + swivel), -0.32);
                }
            } else {
                table.leave(i);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn click(k: usize) -> Intent {
        Intent { action: true, aim: tile(k).1.center() * 2. / SIZE - 1., ..default() }
    }

    fn players() -> [Mate; 2] {
        std::array::from_fn(|_| Mate::new(true, Stand::Ground, Vec2::ZERO, 0.).paid(15))
    }

    #[test]
    fn all_cells_round_trip_and_pay_correctly() {
        let mut pockets = SECTORS;
        pockets.sort_unstable();
        assert_eq!(pockets, std::array::from_fn(|k| k as u8));
        for (k, (field, r)) in tiles().enumerate() {
            assert_eq!(hit(click(k).aim), Some(k));
            assert_eq!(tiles().filter(|(_, b)| b.contains(r.center())).count(), 1);
            // 36/38 для любой клетки, без выигрышей по чётности и цвету на обоих нулях.
            let count = SECTORS.into_iter().filter(|&n| field.wins(n)).count();
            assert_eq!(count as u32 * field.multiplier(), 36, "{field:?}");
        }
        for n in [0, 37] {
            assert_eq!(tiles().filter(|(f, _)| f.wins(n)).map(|(f, _)| f).collect::<Vec<_>>(), [Field::Number(n)]);
        }
        assert!(Field::Red.wins(7) && Field::Odd.wins(7) && Field::Low.wins(7));
        assert!(Field::Black.wins(28) && Field::Even.wins(28) && Field::High.wins(28));
        assert!(Field::Column(2).wins(36) && Field::Dozen(1).wins(13));
        assert!(hit(Vec2::NEG_ONE).is_none());
    }

    #[test]
    fn same_sector_independent_wallets_and_private_undo() {
        let mut t = Table::new(2);
        let mut crew = players();
        let mut rng = GameRng(rand::rngs::StdRng::seed_from_u64(73));
        let undo = Intent { duck_press: true, ..default() };
        for i in 0..2 {
            t.sit(i);
            t.play(i, Intent { main: true, ..click(46) }, &mut crew[i].coins);
        }
        assert_eq!(t.phase, Phase::Open(BETTING));
        assert_eq!(t.stacks().count(), 2);
        assert_eq!(crew[0].coins, 10);
        t.advance(&mut crew, &mut rng, BETTING - 1.);
        t.play(0, click(13), &mut crew[0].coins);
        t.play(0, undo, &mut crew[0].coins);
        assert_eq!((crew[0].coins, t.stake(0)), (10, 5));
        t.play(0, undo, &mut crew[0].coins);
        t.play(0, undo, &mut crew[0].coins);
        assert_eq!((crew[0].coins, t.stake(1)), (15, 5));
        t.play(0, click(46), &mut crew[0].coins);
        t.advance(&mut crew, &mut rng, 1.);
        assert!(matches!(t.phase, Phase::Spin(..)));
        t.play(0, undo, &mut crew[0].coins);
        t.play(0, click(46), &mut crew[0].coins);
        t.play(1, Intent { alt: true, ..default() }, &mut crew[1].coins);
        assert_eq!(crew[0].coins, 10);
        assert!(!t.seated(1));
        crew[1].on = false;
        t.phase = Phase::Spin(0.1, SECTORS.iter().position(|&n| n == 7).unwrap());
        t.advance(&mut crew, &mut rng, 0.1);
        assert_eq!(t.result(), Some(7));
        assert_eq!((crew[0].coins, crew[1].coins), (20, 20));
        assert_eq!((t.wagered(0), t.returned(0)), (5, 10));
        t.advance(&mut crew, &mut rng, REVEAL);
        assert!(!t.busy());
        assert_eq!(t.stacks().count(), 0);
        crew[1].on = true;
        t.sit(1);
        t.play(1, undo, &mut crew[1].coins);
        t.advance(&mut crew, &mut rng, SPIN);
        assert_eq!((crew[0].coins, crew[1].coins, t.history.len()), (20, 20, 1));
    }

    #[test]
    fn closed_table_finishes_pending_round_once_and_cannot_overdraw() {
        let mut run = Run::new(47, &[true, true], &mut GameRng(rand::rngs::StdRng::seed_from_u64(5)));
        let mut rng = GameRng(rand::rngs::StdRng::seed_from_u64(17));
        run.crew[0].coins = 1;
        run.table.sit(0);
        let mut its = [click(37), click(19)];
        run.roulette(&mut its, &mut rng, 0.05, false);
        assert!(!its[0].any() && its[1].action);
        run.roulette(&mut [click(37), default()], &mut rng, 0.05, false);
        assert!(run.table.refused(0));
        assert_eq!((run.crew[0].coins, run.table.stake(0)), (0, 1));
        run.roulette(&mut [Intent { duck_press: true, ..default() }, default()], &mut rng, 0.05, true);
        assert!(matches!(run.table.phase, Phase::Spin(..)));
        assert_eq!(run.crew[0].coins, 0);
        run.table.phase = Phase::Spin(SPIN, 19);
        run.roulette(&mut [default(); 2], &mut rng, SPIN, true);
        assert_eq!(run.crew[0].coins, 36);
        assert!(!run.table.busy());
        run.roulette(&mut [click(37), default()], &mut rng, REVEAL, true);
        assert_eq!((run.crew[0].coins, run.table.stake(0)), (36, 0));
    }

    #[test]
    fn ball_stops_in_the_announced_pocket() {
        let mut t = Table::new(0);
        for k in 0..38 {
            t.phase = Phase::Spin(0., k);
            let (disk, ball, radius) = t.wheel();
            assert!((radius - 0.62).abs() < 0.001);
            assert!(wrap(disk + k as f32 * ARC - ball).abs() < 0.001);
            t.history.push_front(SECTORS[k]);
        }
    }

    #[test]
    fn full_table_uses_eight_distinct_positions_outside_the_rail() {
        let mut rng = GameRng(rand::rngs::StdRng::seed_from_u64(29));
        let mut run = Run::new(23, &[true; 8], &mut rng);
        run.stage("roulette");
        run.roulette(&mut [default(); 8], &mut rng, 1. / 60., false);
        let yard = hall::Yard::finish(&run.road);
        for (i, m) in run.crew.iter().enumerate() {
            let p = yard.local(m.pos);
            assert!(run.crew[..i].iter().all(|other| m.pos.distance(other.pos) > 2. * crew::R));
            assert!(!run.road.near(m.pos, crew::R).any(|s| s.hard() && s.push(m.pos, crew::R).is_some()));
            let toward = hall::edge(i as u8) - p;
            let gaze = dir(m.look.x);
            let local = Vec2::new(gaze.dot(yard.axis), gaze.dot(yard.axis.perp()));
            assert!(toward.normalize().dot(local) > 0.99, "место {i}");
        }
    }
}
