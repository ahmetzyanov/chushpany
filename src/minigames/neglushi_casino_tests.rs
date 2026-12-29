//! Смена между филиалами. Проверяем и сами переходы, и путь через прицел и кнопки.
use super::*;
use hall::{Desk, Yard};

fn yard(n: usize) -> Play {
    let mut p = Play::new(n);
    p.run.stage_casino("delivery");
    p.aim = p.run.crew.iter().map(|m| m.look).collect();
    p
}

fn sign(p: &mut Play, desk: Desk) {
    p.run.visit(0, desk);
    p.run.visit(0, desk);
}

fn case(p: &Play, number: u8) -> usize {
    p.run.things.iter().position(|t| t.ware == Ware::Case(p.run.shift.order, number)).unwrap()
}

#[test]
fn unloading_counts_seals_once_at_signature_and_medic_sees_only_arrivals() {
    let mut p = yard(4);
    let yard = Yard::finish(&p.run.road);
    let near = yard.on(8., 2.);
    let k = case(&p, 1);
    p.run.things[k].at = At::World;
    p.run.things[k].pos = near;
    // Номера в руках, старых накладных и дубликаты не прибавляют денег.
    let held = case(&p, 3);
    p.run.pick(1, held as u16);
    p.run.things.push(Thing::new(Ware::Case(1, 1), At::World, near));
    p.run.things.push(Thing::new(Ware::Case(0, 3), At::World, near));
    p.run.climb(2, Vec2::new(-1.4, 0.3));
    p.run.crew[2].down = true;
    p.run.crew[3].pos = p.run.road.pose(0, p.run.road.len - 100., 0.).0;
    p.run.crew[3].down = true;
    p.run.crew.iter_mut().for_each(|m| m.coins = 15);
    p.click(0, Hold::Desk(Desk::Receive));
    assert!(!p.run.shift.paid && p.run.verdict().is_none());
    p.click(0, Hold::Desk(Desk::Receive));
    let receipt = &p.run.shift.journal[0];
    assert_eq!(receipt.seals, [true, true, false]);
    assert_eq!(receipt.arrived, [true, true, true, false]);
    assert_eq!(receipt.pay(), 40);
    assert!(!p.run.crew[2].down && p.run.crew[3].down);
    assert!(p.run.crew[1].item.is_none());
    assert!(p.run.things.iter().all(|t| !matches!(t.ware, Ware::Case(..)) || t.at == At::Gone));
    p.run.roll_call(|i| i != 1);
    p.run.roll_call(|_| true);
    sign(&mut p, Desk::Receive);
    assert_eq!(p.run.shift.journal.len(), 1);
    assert!(p.run.crew.iter().all(|m| m.coins == 55));
    assert_eq!(p.run.verdict(), None);
    p.run.visit(0, Desk::Dispatch);
    assert!(p.run.crew.iter().all(|m| !m.down && yard.crossed(m.pos)));
    sign(&mut p, Desk::Exit);
    p.tick();
    assert_eq!(p.run.verdict(), Some(true));
    assert!(p.run.summary(true).ends_with(" 2"));
}

#[test]
fn gates_stop_the_storm_but_require_parking_and_a_signature() {
    let mut p = yard(2);
    p.run.storm = p.run.road.len - 0.01;
    p.run.t = HEAD_START + 1.;
    p.wait(1.);
    assert_eq!(p.run.storm, p.run.road.len);
    assert!(p.run.van.health > 99. && p.run.verdict().is_none());
    let mut other = p.run.van.clone();
    other.pos = Yard::finish(&p.run.road).on(1., 0.);
    p.run.van = other;
    sign(&mut p, Desk::Receive);
    assert!(!p.run.shift.paid);
    let k = case(&p, 1);
    p.run.things[k].at = At::World;
    p.run.things[k].pos = p.run.road.pose(0, p.run.road.len - DEEP - 2., 0.).0;
    p.tick();
    assert_eq!(p.run.things[k].at, At::Gone);
}

#[test]
fn bankrupt_crew_can_continue_with_damage_same_gear_and_an_explicit_departure() {
    let mut p = yard(8);
    for m in &mut p.run.crew {
        m.coins = 0;
    }
    for n in 1..=3 {
        let k = case(&p, n);
        p.run.things[k].at = At::Gone;
    }
    p.run.van.health = 46.;
    p.run.van.fuel = 0.;
    p.run.van.battery = true;
    p.run.van.doors[2].on = false;
    p.run.cab.mirror[1] = None;
    p.run.cab.pistol = false;
    p.run.van.glass = 0.67;
    p.give(5, Ware::Can(0.32));
    p.give(6, Ware::Gun(Weapon::Rifle, 4));
    let old = p.run.road.clone();
    sign(&mut p, Desk::Receive);
    assert_eq!(p.run.shift.journal[0].pay(), 0);
    assert_eq!(p.run.verdict(), None);
    p.run.visit(0, Desk::Dispatch);
    let blocker = p.run.things.len();
    p.run.things.push(Thing::new(Ware::Water(0.25), At::Cargo, casino::BAYS[1]));
    assert_eq!(p.run.blocked_bay(), Some(1));
    p.run.visit(0, Desk::Dispatch);
    assert!(!p.run.shift.ready[0]);
    assert_eq!(p.run.things[blocker].pos, casino::BAYS[1]);
    p.run.things[blocker].pos = Vec2::new(-1.55, 0.1);
    for i in 0..7 {
        p.run.visit(i, Desk::Dispatch);
    }
    p.run.visit(0, Desk::Dispatch);
    p.tick();
    assert_eq!(p.run.shift.order, 1);
    p.run.visit(7, Desk::Dispatch);
    p.tick();
    assert_eq!(p.run.shift.order, 2);
    assert!(!Arc::ptr_eq(&p.run.road, &old));
    assert_ne!(p.run.road.pose(0, 2000., 0.).0, old.pose(0, 2000., 0.).0);
    assert!(p.run.van.dead && p.run.van.external && p.run.van.battery);
    assert!(!p.run.van.doors[2].on && p.run.cab.mirror[1].is_none() && !p.run.cab.pistol);
    assert_eq!((p.run.van.health, p.run.van.glass), (46., 0.67));
    assert!(p.run.van.fuel > p.run.road.first_fuel() / road::TANK && p.run.van.fuel < 1.);
    assert!(p.run.van.crank(&mut vec![]) && p.run.van.battery);
    assert_eq!(p.run.ware(5), Some(Ware::Can(0.32)));
    assert_eq!(p.run.ware(6), Some(Ware::Gun(Weapon::Rifle, 4)));
    assert!(p.run.things.iter().any(|t| t.ware == Ware::Water(0.25) && t.at == At::Cargo));
    assert_eq!(p.run.manifest().boxes(), 3);
    assert_eq!(p.run.things.iter().filter(|t| matches!(t.ware, Ware::Case(..))).count(), 3);
    assert_eq!(p.run.shift.journal.len(), 1);
    assert!(p.run.crew.iter().all(|m| m.on && !m.down && m.coins == 0));
    assert_eq!(p.run.storm, START - 180.);
    assert_eq!(p.run.t, 0.);
}

#[test]
fn counter_holds_paid_goods_without_replacing_inventory_or_charging_twice() {
    let mut p = yard(2);
    p.run.crew[0].coins = 0;
    sign(&mut p, Desk::Receive);
    let others = p.run.crew[1].coins;
    for w in [Ware::Medkit, Ware::Water(0.5), Ware::Book] {
        p.give(0, w);
    }
    let bag = p.run.crew[0].bag;
    p.run.visit(0, Desk::Shop(0));
    assert_eq!(p.run.crew[0].coins, 60);
    p.run.visit(0, Desk::Shop(0));
    sign(&mut p, Desk::Shop(4));
    assert_eq!(p.run.crew[0].coins, 35);
    assert_eq!(p.run.shift.accounts[0].spent, 25);
    p.run.visit(0, Desk::Pickup);
    p.run.visit(1, Desk::Pickup);
    assert_eq!(p.run.shift.accounts[0].counter.len(), 2);
    assert_eq!(p.run.crew[0].bag, bag);
    p.run.drop_item(0);
    p.run.visit(0, Desk::Pickup);
    assert_eq!(p.run.ware(0), Some(Ware::Medkit));
    p.run.wield(0, None);
    p.run.visit(0, Desk::Pickup);
    assert_eq!(p.run.ware(0), Some(Ware::Wheel(Tyre::Whole)));
    sign(&mut p, Desk::Shop(8));
    assert_eq!(p.run.crew[0].coins, 35);
    assert_eq!(p.run.crew[1].coins, others);
    assert!(p.run.shift.accounts[0].counter.is_empty());
}

#[test]
fn roulette_debits_the_buyers_wallet_and_settles_before_the_next_route() {
    let mut p = yard(2);
    p.run.crew[0].coins = 15;
    let k = case(&p, 3);
    p.run.things[k].at = At::Gone;
    sign(&mut p, Desk::Receive);
    sign(&mut p, Desk::Shop(0));
    p.run.visit(0, Desk::Table(0));
    let aim = roulette::tile(46).1.center() * 2. / roulette::SIZE - 1.;
    let mut input = [Intent { aim, main: true, action: true, ..default() }, Intent::default()];
    p.run.tick(&input, &mut p.rng, DT);
    assert_eq!(p.run.crew[0].coins, 40);
    input[0] = Intent { alt: true, ..default() };
    p.run.tick(&input, &mut p.rng, DT);
    assert!(!p.run.table.seated(0) && p.run.table.busy());
    p.run.visit(1, Desk::Dispatch);
    for i in 0..2 {
        p.run.visit(i, Desk::Dispatch);
    }
    p.wait(1.);
    assert!(p.run.table.closed && p.run.shift.order == 1);
    p.wait(26.);
    assert_eq!(p.run.shift.order, 2);
    assert_eq!(p.run.table.wagered(0), 5);
    assert_eq!(p.run.crew[0].coins, 40 + p.run.table.returned(0));
    assert_eq!(p.run.table.wagered(1), 0);
    assert_eq!(p.run.shift.accounts[0].spent, 10);
}

#[test]
fn full_crew_aims_at_dispatcher_then_visits_a_different_branch() {
    let mut p = yard(8);
    sign(&mut p, Desk::Receive);
    p.run.visit(0, Desk::Dispatch);
    for i in 0..8 {
        p.click(i, Hold::Desk(Desk::Dispatch));
    }
    assert_eq!(p.run.shift.order, 2);
    assert!(p.run.crew.iter().all(|m| Yard::start(&p.run.road).crossed(m.pos)));
    assert_eq!(p.run.shift.journal.len(), 1);
    assert!(p.run.things.iter().all(|t| !matches!(t.ware, Ware::Case(1, _))));
    p.run.stage_casino("delivery");
    sign(&mut p, Desk::Receive);
    assert_eq!(p.run.shift.journal.len(), 2);
    assert_eq!(p.run.shift.journal[1].order, 2);
    assert_eq!(p.run.shift.journal[1].pay(), 60);
}
