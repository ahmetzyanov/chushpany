//! Порядок совпадает с ячейками badges.svg. По сети передаём индекс на общей полке.
use super::{Effects, GameRng, PendingPranks, Roster};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopItem {
    Banana,
    Bucket,
    Energy,
    Steal,
    Brick,
    Firecracker,
    Slipper,
    Laces,
    Hypnosis,
    Cap,
    Mirror,
    Seeds,
    Belt,
    Lottery,
    Bet,
    Influence,
    Police,
    Magnet,
    Chaos,
    Blat,
}

use ShopItem::*;

impl ShopItem {
    fn info(self) -> (&'static str, &'static str, i32) {
        match self {
            Banana => ("Кожура", "Соперник поскользнётся", 2),
            Bucket => ("Ведро", "Инверсия на 3 секунды", 2),
            Energy => ("Бодрячок", "Тебе +25% к скорости", 2),
            Steal => ("Стырить", "Забрать до 3 крышек", 3),
            Brick => ("Кирпич в рюкзак", "−30% скорости на 5 с", 2),
            Firecracker => ("Петарда", "Через 3 с оглушит на 1 с", 2),
            Slipper => ("Бабушкин тапок", "Собьёт на 1,5 с внезапно", 2),
            Laces => ("Шнурки узлом", "Споткнётся на первом шаге", 2),
            Hypnosis => ("Цыганский гипноз", "Поменять кнопки на 5 с", 3),
            Cap => ("Пацанская кепка", "Блок одной подлянки", 2),
            Mirror => ("Зеркальце", "Вернуть одну подлянку", 3),
            Seeds => ("Семки", "Помехи вдвое короче", 1),
            Belt => ("Батин ремень", "5 с без оглушений и падений", 3),
            Lottery => ("Лотерейка", "Выигрыш от 0 до 4 крышек", 1),
            Bet => ("Спор на слабо", "+6 крышек за победу в серии", 2),
            Influence => ("Авторитет", "Твой голос идёт за три", 2),
            Police => ("Менты!", "Все соперники замрут на 1 с", 4),
            Magnet => ("Магнит на верёвке", "До 2 крышек с каждого", 4),
            Chaos => ("В натуре рандом", "Подлянки летят в кого угодно", 1),
            Blat => ("Блат", "Решают владельцы «Блата»", 5),
        }
    }
    pub fn name(self) -> &'static str {
        self.info().0
    }
    pub fn desc(self) -> &'static str {
        self.info().1
    }
    pub fn price(self) -> i32 {
        self.info().2
    }
    pub fn targeted(self) -> bool {
        ATTACK.contains(&self)
    }
}

const ATTACK: [ShopItem; 8] = [Banana, Bucket, Steal, Brick, Firecracker, Slipper, Laces, Hypnosis];
const DEFENSE: [ShopItem; 5] = [Energy, Cap, Mirror, Seeds, Belt];

pub(super) fn shelf(previous: &[ShopItem], voting: bool, rng: &mut GameRng) -> Vec<ShopItem> {
    // Первые три места всегда свежие, четвёртое допускает один повтор.
    let mut attacks: Vec<_> = ATTACK.into_iter().filter(|x| !previous.contains(x)).collect();
    let buffs: Vec<_> = DEFENSE.into_iter().filter(|x| !previous.contains(x)).collect();
    rng.shuffle(&mut attacks);
    let mut items = vec![attacks[0], attacks[1], rng.pick(&buffs).unwrap()];
    let mut pool = if rng.chance(0.1) {
        vec![Police, Magnet, Chaos, Blat]
    } else {
        [ATTACK.as_slice(), &DEFENSE, &[Lottery, Bet, Influence]].concat()
    };
    pool.retain(|x| !items.contains(x) && (voting || !matches!(x, Blat | Influence)));
    items.push(rng.pick(&pool).unwrap());
    rng.shuffle(&mut items);
    items
}

/// Полка на каждого: своя случайная, двух одинаковых наборов нет.
pub(super) fn shelves(previous: &[Vec<ShopItem>], n: usize, voting: bool, rng: &mut GameRng) -> Vec<Vec<ShopItem>> {
    let mut all: Vec<Vec<ShopItem>> = vec![];
    for i in 0..n {
        let previous = previous.get(i).map_or(&[][..], Vec::as_slice);
        let mut items = shelf(previous, voting, rng);
        while all.iter().any(|other| items.iter().all(|x| other.contains(x))) {
            items = shelf(previous, voting, rng);
        }
        all.push(items);
    }
    all
}

/// Что вышло из покупки: записи на ставне ларька и журнал на карточке правил.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// Подлянка дошла до цели (у «Ментов» цель — все соперники).
    Hit,
    /// Цель отразила зеркальцем: прилетело покупателю.
    Reflected,
    /// Цель закрылась кепкой.
    Blocked,
    /// Стащил столько крышек (у «Магнита» — со всех вместе).
    Stole(i32),
    /// Товар на себя.
    Own,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub buyer: usize,
    pub item: ShopItem,
    /// Кого задело; None — себя или всех сразу.
    pub target: Option<usize>,
    pub fate: Fate,
}

/// Все успевают купить защиту до расчёта атак. Отражение не запускает цепочку зеркал.
/// Возвращает исходы по порядку покупок. Неиспользованные кепки и зеркальца в них не попадают.
pub(super) fn settle(pending: &mut PendingPranks, roster: &mut Roster, rng: &mut GameRng) -> Vec<Outcome> {
    let purchases = std::mem::take(&mut pending.0);
    let mut log = vec![];
    let mut shields = vec![None; roster.len()];
    let chaos = purchases.iter().any(|x| x.1 == Chaos);
    for &(buyer, item, _) in &purchases {
        if matches!(item, Cap | Mirror) {
            shields[buyer] = Some(item);
        }
    }
    for (buyer, item, target) in purchases {
        let note = |target, fate| Outcome { buyer, item, target, fate };
        if !item.targeted() && !matches!(item, Police | Magnet) {
            if matches!(item, Energy | Seeds | Belt | Bet) {
                pending.0.push((buyer, item, buyer));
            }
            if !matches!(item, Cap | Mirror) {
                log.push(note(None, Fate::Own));
            }
            continue;
        }
        let targets = if item.targeted() {
            let t = if chaos { rng.int(0, roster.len() as i32) as usize } else { target };
            t..t + 1
        } else {
            roster.ids()
        };
        let mut stolen = 0;
        for victim in targets {
            if victim == buyer && !item.targeted() {
                continue;
            }
            let (source, t) = match shields[victim].take() {
                Some(Cap) => {
                    log.push(note(Some(victim), Fate::Blocked));
                    continue;
                }
                Some(Mirror) => {
                    log.push(note(Some(victim), Fate::Reflected));
                    (victim, buyer)
                }
                _ => (buyer, victim),
            };
            if matches!(item, Steal | Magnet) {
                let amount = roster.players[t].caps.min(if item == Steal { 3 } else { 2 });
                roster.players[t].caps -= amount;
                roster.players[source].caps += amount;
                if source == buyer {
                    stolen += amount;
                }
            } else {
                pending.0.push((source, item, t));
            }
            if source == buyer && item.targeted() {
                log.push(note(Some(t), if item == Steal { Fate::Stole(stolen) } else { Fate::Hit }));
            }
        }
        // «Менты» и «Магнит» бьют всех: одна запись на всех, отдельные — только у кепок и зеркал
        if !item.targeted() {
            log.push(note(None, if item == Magnet { Fate::Stole(stolen) } else { Fate::Hit }));
        }
    }
    log
}

pub(super) fn activate(purchases: &[(usize, ShopItem, usize)], effects: &mut Effects, rng: &mut GameRng, limit: f32) {
    for &(i, item, _) in purchases {
        match item {
            Seeds => effects.0[i].seeds = true,
            Belt => effects.0[i].belt = 5.0,
            Energy => effects.0[i].speed = 1.25,
            _ => {}
        }
    }
    for &(_, item, target) in purchases {
        let e = &mut effects.0[target];
        match item {
            Banana => e.banana_at = Some(rng.range(4.0, (limit * 0.6).max(6.0))),
            Bucket => e.bucket = e.duration(3.0),
            Brick => e.slow = e.duration(5.0),
            Hypnosis => e.swap = e.duration(5.0),
            Laces => e.laces = true,
            Firecracker => e.hits.push((3.0, 1.0)),
            Slipper => e.hits.push((rng.range(1.0, limit * 0.7), 1.5)),
            Police => e.hit(1.0),
            _ => {}
        }
    }
}
