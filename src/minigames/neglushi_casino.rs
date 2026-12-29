//! У каждого заказа свой номер. Подпись на приёмке закрывает его навсегда,
//! а новая дорога меняет только окружение и список придорожных находок.
use super::*;
use hall::{Desk, Yard};

pub(super) const PAY: u32 = 20;
pub(super) const BAYS: [Vec2; 3] = [Vec2::new(-0.83, -0.42), Vec2::new(-0.83, 0.), Vec2::new(-0.83, 0.42)];
pub(super) const GOODS: [(&str, u32, Option<Ware>); 14] = [
    ("Аптечка", 10, Some(Ware::Medkit)),
    ("Бензин", 10, Some(Ware::Can(1.))),
    ("Вода", 5, Some(Ware::Water(1.))),
    ("Домкрат", 15, Some(Ware::Jack)),
    ("Запаска", 15, Some(Ware::Wheel(Tyre::Whole))),
    ("Патроны", 5, Some(Ware::Ammo)),
    ("Пистолет", 15, Some(Ware::Gun(Weapon::Pistol, 8))),
    ("Автомат", 35, Some(Ware::Gun(Weapon::Ak, 30))),
    ("Винтовка", 40, Some(Ware::Gun(Weapon::Rifle, 10))),
    ("Провода", 10, Some(Ware::Wires)),
    ("Аккумулятор", 25, Some(Ware::Battery)),
    ("Зеркало", 5, Some(Ware::Mirror(0))),
    ("Дверь", 15, Some(Ware::Door(0, 100.))),
    ("Ремонт кузова", 20, None),
];

pub(super) fn load(things: &mut Vec<Thing>, order: u32) {
    for (k, p) in BAYS.into_iter().enumerate() {
        things.push(Thing { yaw: 0., ..Thing::new(Ware::Case(order, k as u8 + 1), At::Cargo, p) });
    }
}

#[derive(Clone)]
pub(super) struct Receipt {
    pub order: u32,
    pub metres: f32,
    pub seals: [bool; 3],
    pub participants: Vec<bool>,
    pub arrived: Vec<bool>,
}

impl Receipt {
    pub fn boxes(&self) -> u32 {
        self.seals.iter().filter(|&&ok| ok).count() as u32
    }
    pub fn pay(&self) -> u32 {
        PAY * self.boxes()
    }
}

#[derive(Clone, Default)]
pub(super) struct Account {
    pub spent: u32,
    pub page: usize,
    pub counter: VecDeque<Ware>,
    pub confirm: Option<(Desk, f32)>,
    pub message: Option<(&'static str, f32)>,
}

#[derive(Clone)]
pub(super) struct Shift {
    pub order: u32,
    pub participants: Vec<bool>,
    pub journal: Vec<Receipt>,
    pub accounts: Vec<Account>,
    pub paid: bool,
    pub requested: bool,
    pub ready: Vec<bool>,
    pub ending: bool,
    pub finished: bool,
    pub seats: Vec<Option<u8>>,
    pub metres: f32,
    pub stamped: f32,
}

impl Shift {
    pub fn new(on: &[bool]) -> Self {
        Shift {
            order: 1,
            participants: on.to_vec(),
            journal: vec![],
            accounts: vec![default(); on.len()],
            paid: false,
            requested: false,
            ready: vec![false; on.len()],
            ending: false,
            finished: false,
            seats: vec![None; on.len()],
            metres: 0.,
            stamped: -10.,
        }
    }
}

impl Run {
    pub(super) fn parked(&self) -> bool {
        self.van.speed() < 0.35 && Yard::finish(&self.road).parked(self.van.pos)
    }

    pub(super) fn manifest(&self) -> Receipt {
        let mut seals = [false; 3];
        let yard = Yard::finish(&self.road);
        for t in &self.things {
            if let Ware::Case(order, n @ 1..=3) = t.ware
                && order == self.shift.order
                && (t.at == At::Cargo || t.at == At::World && yard.parked(t.pos) && t.z <= 0.05 && t.vz.abs() < 0.3)
            {
                seals[n as usize - 1] = true;
            }
        }
        let arrived = self.crew.iter().enumerate().map(|(i, m)| m.on && !m.away && yard.crossed(if m.rides() { self.van.pos } else { self.spot(i) })).collect();
        Receipt { order: self.shift.order, metres: self.shift.metres, seals, participants: self.shift.participants.clone(), arrived }
    }

    pub(super) fn blocked_bay(&self) -> Option<usize> {
        BAYS.iter().position(|p| self.things.iter().any(|t| t.at == At::Cargo && p.distance_squared(t.pos) < (t.ware.wide() + 0.18).powi(2)))
    }

    pub(super) fn leaving(&self) -> bool {
        self.shift.ending || self.shift.requested && self.crew.iter().enumerate().all(|(i, m)| !m.on || self.shift.ready[i])
    }

    // На новом участке лавка и выдача доступны, пока фургон стоит во дворе.
    pub(super) fn desk_spots(&self, i: usize, add: &mut impl FnMut(Hold, Vec2, f32, f32)) {
        let at = self.crew[i].pos;
        let finish = Yard::finish(&self.road);
        let start = Yard::start(&self.road);
        let end = finish.crossed(at);
        let yard = if end {
            finish
        } else if self.shift.order > 1 && start.crossed(at) && start.parked(self.van.pos) {
            start
        } else {
            return;
        };
        for (desk, p, z) in yard.points() {
            if at.distance_squared(p) > (if desk == Desk::Dispatch && self.shift.requested { 6.25 } else { 3. })
                || !end && !matches!(desk, Desk::Shop(_) | Desk::Pickup)
                || self.walled(at, p)
            {
                continue;
            }
            let q = self.off(p, z);
            add(Hold::Desk(desk), q.truncate(), q.z, if matches!(desk, Desk::Table(_)) { 0.4 } else { 0.31 });
        }
    }

    fn tell(&mut self, i: usize, message: &'static str) {
        self.shift.accounts[i].message = Some((message, self.t + 2.6));
    }

    fn sign(&mut self, i: usize, desk: Desk) -> bool {
        let account = &mut self.shift.accounts[i];
        if account.confirm.take().is_some_and(|(old, until)| old == desk && self.t < until) {
            return true;
        }
        account.confirm = Some((desk, self.t + 5.));
        self.say(Fx::Tick(i as u8));
        false
    }

    pub(super) fn visit(&mut self, i: usize, desk: Desk) {
        self.crew[i].firm = false;
        if self.shift.ending || self.crew[i].down || !self.crew[i].on {
            return;
        }
        self.shift.accounts[i].message = None;
        if !self.shift.paid && self.shift.order > 1 && Yard::start(&self.road).crossed(self.spot(i)) {
            match desk {
                Desk::Shop(k) => self.shop(i, k),
                Desk::Pickup => self.collect(i),
                _ => {}
            }
            return;
        }
        if !self.shift.paid {
            if desk != Desk::Receive {
                return self.tell(i, "Сначала сдайте груз");
            }
            if !self.parked() {
                return self.tell(i, "Поставьте Газель в золотую рамку");
            }
            if self.sign(i, desk) {
                self.receive();
            }
            return;
        }
        match desk {
            Desk::Receive => {
                let page = &mut self.shift.accounts[i].page;
                *page = (*page + 1) % self.shift.journal.len().div_ceil(4);
            }
            Desk::Shop(k) => self.shop(i, k),
            Desk::Pickup => self.collect(i),
            Desk::Table(k) => {
                if self.leaving() {
                    return;
                }
                if self.shift.seats.iter().enumerate().any(|(j, seat)| *seat == Some(k) && self.table.seated(j)) {
                    return self.tell(i, "Место занято");
                }
                self.shift.seats[i] = Some(k);
                self.table.sit(i);
                self.say(Fx::Grab(i as u8));
            }
            Desk::Dispatch => {
                if !self.parked() {
                    return self.tell(i, "Верните Газель на площадку");
                }
                if self.blocked_bay().is_some() {
                    return self.tell(i, "Освободите место у лавки");
                }
                if !self.shift.requested {
                    self.shift.requested = true;
                    // Никто не пропускает следующий рейс. За столом доигрывают свой круг.
                    for j in 0..self.crew.len() {
                        if self.crew[j].on && !self.table.seated(j) {
                            self.gather_at(j, Yard::finish(&self.road));
                        }
                    }
                    self.say(Fx::Stamp(self.spot(i)));
                    return;
                }
                self.shift.ready[i] = true;
                self.say(Fx::Tick(i as u8));
            }
            Desk::Exit if self.sign(i, desk) => self.shift.ending = true,
            Desk::Exit => {}
        }
    }

    fn receive(&mut self) {
        if self.shift.paid || !self.parked() {
            return;
        }
        let entry = self.manifest();
        for (i, m) in self.crew.iter_mut().enumerate() {
            if entry.participants[i] {
                m.coins = m.coins.saturating_add(entry.pay());
            }
            if entry.arrived[i] {
                m.down = false;
            }
            if m.item.is_some_and(|k| matches!(self.things[k as usize].ware, Ware::Case(..))) {
                m.item = None;
            }
        }
        for t in &mut self.things {
            if matches!(t.ware, Ware::Case(..)) {
                t.at = At::Gone;
            }
        }
        self.shift.paid = true;
        self.shift.stamped = self.t;
        self.shift.journal.push(entry);
        self.van.on = false;
        self.van.hand = true;
        self.say(Fx::Stamp(self.van.pos));
    }

    fn shop(&mut self, i: usize, k: u8) {
        let (name, price, item) = GOODS[k as usize];
        if item == Some(Ware::Ammo) && self.mags == u8::MAX {
            return self.tell(i, "Запас патронов полон");
        }
        if self.crew[i].coins < price {
            return self.tell(i, "Не хватает монет");
        }
        if !self.sign(i, Desk::Shop(k)) {
            return;
        }
        match item {
            None if self.van.health >= 100. => return self.tell(i, "Кузов цел"),
            None => self.van.health = (self.van.health + 25.).min(100.),
            Some(Ware::Mirror(_)) => {
                let Some(side) = (0..2).find(|&k| self.van.doors[k].on && self.cab.mirror[k].is_none()) else {
                    return self.tell(i, "Нужна дверь без зеркала");
                };
                self.cab.mirror[side] = Some(Vec2::ZERO);
            }
            Some(Ware::Door(..)) => {
                let Some(door) = self.van.doors.iter().position(|d| !d.on) else { return self.tell(i, "Все двери на месте") };
                self.van.doors[door] = Door::new(self.hinges[door]);
            }
            Some(w) => self.shift.accounts[i].counter.push_back(w),
        }
        self.crew[i].coins -= price;
        self.shift.accounts[i].spent = self.shift.accounts[i].spent.saturating_add(price);
        self.say(Fx::Coin(i as u8));
        let queued = matches!(item, Some(w) if !matches!(w, Ware::Door(..) | Ware::Mirror(_)));
        if queued && item.is_some_and(|w| !w.big()) && self.shift.accounts[i].counter.len() == 1 {
            self.collect(i);
        } else {
            self.tell(i, if queued { "Заберите на выдаче" } else { name });
        }
    }

    fn collect(&mut self, i: usize) {
        let Some(&w) = self.shift.accounts[i].counter.front() else { return self.tell(i, "Всё забрали") };
        let m = &self.crew[i];
        if w.big() && (m.item.is_some() || m.knife) || !w.big() && w != Ware::Ammo && !m.bag.contains(&None) {
            return self.tell(i, "Покупка на выдаче · освободите лапы или слот");
        }
        self.shift.accounts[i].counter.pop_front();
        self.things.push(Thing::new(w, At::World, self.spot(i)));
        self.pick(i, (self.things.len() - 1) as u16);
    }

    fn gather_at(&mut self, i: usize, yard: Yard) {
        self.release(i);
        let m = &mut self.crew[i];
        let mut fresh = Mate::new(m.on, Stand::Ground, yard.gather(i), yard.facing()).paid(m.coins);
        (fresh.item, fresh.bag, fresh.arms, fresh.knife) = (m.item, m.bag, m.arms.clone(), m.knife);
        *m = fresh;
    }

    pub(super) fn service(&mut self, rng: &mut GameRng, dt: f32) {
        if !self.shift.paid {
            self.shift.metres += self.van.speed() * dt;
            for t in &mut self.things {
                if t.at == At::World && matches!(t.ware, Ware::Case(..)) && self.storm - self.road.find(t.pos).d >= DEEP {
                    t.at = At::Gone;
                }
            }
            return;
        }
        let yard = Yard::finish(&self.road);
        for i in 0..self.crew.len() {
            let m = &self.crew[i];
            if m.on && m.down && yard.crossed(self.spot(i)) {
                self.crew[i].down = false;
            }
        }
        if self.leaving() && !self.table.busy() && self.slots.iter().all(|s| s.t <= 0.) {
            if self.shift.ending {
                self.shift.finished = true;
            } else if self.parked() && self.blocked_bay().is_none() {
                self.depart(rng);
            }
        }
    }

    fn depart(&mut self, rng: &mut GameRng) {
        let old = Yard::finish(&self.road);
        let mut road = Road::new(rand::Rng::random(&mut rng.0));
        hall::build(&mut road, true);
        let start = Yard::start(&road);
        // Координаты в кузове не меняются. Оставшиеся во дворе вещи переезжают
        // вместе с ним. Не тащим за собой весь лут всех предыдущих участков.
        let mut keep = Vec::new();
        let mut ids = vec![None; self.things.len()];
        for (k, mut t) in self.things.drain(..).enumerate() {
            match t.at {
                At::World if old.crossed(t.pos) => {
                    let p = old.local(t.pos);
                    t.pos = start.on(p.x, p.y);
                    t.vel = turn(t.vel, start.facing() - old.facing());
                    t.yaw = wrap(t.yaw + start.facing() - old.facing());
                }
                At::Cargo | At::Rack(_) | At::Hands(_) => {}
                At::Gone if self.van.jack.is_some() && k == self.jack as usize => {}
                _ => continue,
            }
            ids[k] = Some(keep.len() as u16);
            keep.push(t);
        }
        if self.van.jack.is_some() {
            self.jack = ids[self.jack as usize].unwrap();
        }
        for i in 0..self.crew.len() {
            self.table.leave(i);
            self.gather_at(i, start);
            let m = &mut self.crew[i];
            m.item = m.item.and_then(|k| ids[k as usize]);
            m.bag = m.bag.map(|s| s.and_then(|k| ids[k as usize]));
            self.shift.participants[i] = m.on;
            self.shift.accounts[i].page = 0;
            self.shift.accounts[i].confirm = None;
            self.shift.accounts[i].message = None;
        }
        let s = &mut self.shift;
        s.order += 1;
        (s.ready, s.seats) = (vec![false; self.crew.len()], vec![None; self.crew.len()]);
        (s.paid, s.requested, s.metres, s.stamped) = (false, false, 0., 0.);
        load(&mut keep, s.order);
        Self::stock_road(&mut keep, &road);
        self.things = keep;
        (self.foes, self.bars) = Self::enlist(&road);
        self.slots = vec![default(); road.slots.len()];
        self.t = 0.;
        self.met = 0;
        self.fx.clear();
        self.storm = START - 180.;
        let v = &mut self.van;
        v.pos = road.pose(0, START, 0.).0;
        v.yaw = wrap(start.facing() - PI * 0.5);
        v.spot = road.find(v.pos);
        v.settle(&road);
        (v.spin, v.acc, v.vel, v.key, v.storm) = (0., Vec2::ZERO, Vec2::ZERO, 0., false);
        (v.on, v.hand, v.external, v.wired, v.flash) = (false, true, true, None, 0.);
        // До первой колонки от осевой ещё 10 м. Учитываем разгон и манёвр
        // под навесом, иначе при средней скорости 10 м/с бак пустеет на въезде.
        let distance = road.first_fuel() + 10.;
        let fuel = distance / road::TANK + (distance / 10. + 10.) * 0.0002;
        v.fuel = v.fuel.max(fuel.min(1.));
        self.road = Arc::new(road);
        self.say(Fx::Stamp(self.van.pos));
    }

    pub(super) fn summary(&self, won: bool) -> String {
        let boxes = self.shift.journal.iter().map(Receipt::boxes).sum::<u32>();
        let metres = self.shift.journal.iter().map(|e| e.metres).sum::<f32>() + if self.shift.paid { 0. } else { self.shift.metres };
        let reason = match () {
            _ if won => "Семь вёрст",
            _ if self.van.health <= 0. => "Фургон развалился",
            _ => "Поднять некому",
        };
        format!("{reason}   ·   {:.1} км   ·   Ящиков доставлено  {boxes}", metres / 1000.)
    }

    pub(super) fn stage_casino(&mut self, what: &str) {
        let yard = Yard::finish(&self.road);
        self.van = Van::new(&self.road, self.road.len + 10., self.hinges);
        self.van.dead = true;
        self.storm = self.road.len - 450.;
        self.met = self.van.spot.piece;
        self.shift.metres = self.road.len;
        if what != "delivery" {
            self.receive();
        }
        for i in 0..self.crew.len() {
            self.gather_at(i, yard);
        }
        if what == "roulette" {
            for (i, m) in self.crew.iter_mut().enumerate().filter(|(_, m)| m.on) {
                m.coins = 100;
                let k = i as u8 % 8;
                let at = hall::edge(k) - hall::inward(k) * 0.48;
                m.pos = yard.on(at.x, at.y);
                self.shift.seats[i] = Some(k);
            }
            self.table.demo(&mut self.crew);
            return;
        }
        let m = &mut self.crew[0];
        m.pos = match what {
            "delivery" => yard.on(6., 3.1),
            _ => yard.on(10., 5.6),
        };
        m.look.y = if what == "delivery" { -0.28 } else { 0.06 };
    }
}
