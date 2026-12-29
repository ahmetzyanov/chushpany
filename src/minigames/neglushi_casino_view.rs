//! Накладная на рейс и чеки у прилавка. В игре по сети это только
//! представление: цены, кошельки, выбор товара и подписи берутся из Run.
use super::super::{
    casino::{GOODS, PAY},
    hall::{Desk, Yard},
};
use super::*;

const WINE: Color = Color::srgb_u8(101, 28, 50);
const CREAM: Color = Color::srgb_u8(255, 240, 206);
const GOLD: Color = Color::srgb_u8(245, 184, 61);
const INK: Color = Color::srgb_u8(50, 21, 32);

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Bill>();
}

#[derive(Component, Clone, PartialEq)]
pub(super) struct Bill {
    order: u32,
    cases: [bool; 3],
    portraits: Vec<(usize, bool)>,
    paid: bool,
    stamp: bool,
    dispatch: bool,
    price: Option<(u8, u32)>,
    hint: Option<String>,
    button: Option<Ctl>,
    ledger: Vec<(String, Vec<(usize, bool)>)>,
    totals: Option<String>,
}

fn bill(run: &Run, me: usize) -> Bill {
    let shift = &run.shift;
    let account = &shift.accounts[me];
    let m = &run.crew[me];
    let at_gate = Yard::finish(&run.road).crossed(run.spot(me));
    let in_yard = at_gate || shift.order > 1 && Yard::start(&run.road).crossed(run.spot(me));
    let desk = match in_yard.then(|| run.target(me)).flatten() {
        Some(Hold::Desk(d)) if !m.down && m.grip.is_none() => Some(d),
        _ => None,
    };
    let signed = account.confirm.is_some_and(|(d, t)| Some(d) == desk && run.t < t);
    let ready = shift.requested;
    let stamp = run.t - shift.stamped < 3.;
    let current = run.manifest();
    let note = shift.journal.last().filter(|_| shift.paid).unwrap_or(&current);
    let faces = |checks: &[bool], participants: &[bool]| checks.iter().enumerate().filter(|(i, _)| participants[*i]).map(|(i, &ok)| (i, ok)).collect();
    let portraits = if ready {
        shift.ready.iter().copied().enumerate().filter(|(i, _)| run.crew[*i].on).collect()
    } else if at_gate || stamp {
        faces(&note.arrived, &note.participants)
    } else {
        vec![]
    };
    let mut button = None;
    let mut ledger = vec![];
    let mut price = None;
    let mut hint = match desk {
        Some(d) => {
            button = Some(if run.shoots(me) || matches!(d, Desk::Table(_)) { Ctl::Take } else { Ctl::Paw });
            Some(match d {
                Desk::Receive if !shift.paid && !run.parked() => {
                    button = None;
                    "Остановитесь в золотой рамке".into()
                }
                Desk::Receive if !shift.paid && signed => format!("Подписать   ·   +{} каждому", note.pay()),
                Desk::Receive if !shift.paid => "Проверить накладную".into(),
                Desk::Receive => {
                    let len = shift.journal.len();
                    let start = len.saturating_sub(4 * (account.page + 1));
                    let end = len.saturating_sub(4 * account.page);
                    for e in shift.journal[start..end].iter().rev() {
                        let row = format!("{:02} – {:02}   {:.1} км    {}/3    +{}", e.order - 1, e.order, e.metres / 1000., e.boxes(), e.pay());
                        ledger.push((row, faces(&e.arrived, &e.participants)));
                    }
                    if len <= 4 {
                        button = None;
                    }
                    if len > 4 { "Листать журнал".into() } else { "Журнал смены".into() }
                }
                _ if !shift.paid && at_gate => {
                    button = None;
                    "Сначала сдайте груз".into()
                }
                Desk::Dispatch if run.blocked_bay().is_some() => {
                    let number = run.blocked_bay().unwrap() + 1;
                    format!("Освободите место №{number} у лавки")
                }
                Desk::Dispatch if !ready => format!("Взять рейс №{:02}", shift.order + 1),
                Desk::Dispatch if shift.ready[me] => {
                    button = None;
                    "Ждём экипаж".into()
                }
                Desk::Dispatch => "Готов к выезду".into(),
                Desk::Table(_) => "За стол".into(),
                Desk::Shop(k) => {
                    let (_, cost, _) = GOODS[k as usize];
                    price = Some((k, m.coins));
                    match m.coins.checked_sub(cost) {
                        Some(left) if signed => format!("Купить   ·   останется {left}"),
                        Some(left) => format!("Остаток {left}"),
                        None => {
                            button = None;
                            format!("Не хватает {}", cost - m.coins)
                        }
                    }
                }
                Desk::Pickup if account.counter.is_empty() => {
                    button = None;
                    "Выдача".into()
                }
                Desk::Pickup => format!("Забрать   ·   {}", account.counter.len()),
                Desk::Exit if signed => "Подтвердить выход в подвал".into(),
                Desk::Exit => "Закончить смену".into(),
            })
        }
        _ if run.leaving() && run.table.busy() => Some("Последний круг".into()),
        _ if ready && run.blocked_bay().is_some() => Some(format!("Освободите место №{} у лавки", run.blocked_bay().unwrap() + 1)),
        _ if run.van.health < 70. && run.road.garage(run.van.pos) => {
            if run.van.hand && run.van.speed() < 0.2 {
                Some("Ремонт   +".into())
            } else {
                button = Some(Ctl::Handbrake);
                Some("Ремонт".into())
            }
        }
        _ if ready && !shift.ready[me] => Some("Подтвердите выезд у диспетчера".into()),
        _ if !shift.paid && at_gate && run.parked() => Some("Кладовщик ждёт подпись".into()),
        _ if !shift.paid && at_gate => Some("Газель на площадку под семёркой".into()),
        _ if !account.counter.is_empty() && (at_gate || run.starting()) => Some(format!("На выдаче   ·   {}", account.counter.len())),
        _ => None,
    };
    if let Some((text, until)) = account.message
        && run.t < until
    {
        hint = Some(text.into());
        button = None;
    }
    let totals = (!ledger.is_empty()).then(|| format!("Покупки   −{}     Стол   −{}   +{}", account.spent, run.table.wagered(me), run.table.returned(me)));
    Bill { order: shift.order, cases: note.seals, paid: shift.paid, portraits, stamp, dispatch: ready, price, hint, button, ledger, totals }
}

fn square(size: f32) -> Node {
    Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0., ..default() }
}

fn portraits(p: &mut ChildSpawnerCommands, faces: &[(usize, bool)], roster: &Roster, art: &Art, size: f32) {
    if faces.is_empty() {
        return;
    }
    p.spawn(ui::hbox(4.)).with_children(|p| {
        for &(i, ok) in faces {
            let mut face = art.face(roster.players[i].character);
            if !ok {
                face.color = Color::srgb(0.49, 0.38, 0.41);
            }
            p.spawn((face, square(size))).with_child((
                ico(if ok { Icon::Check } else { Icon::Close }, size * 0.53, if ok { ui::T_MINT } else { ui::T_RED }),
                UiTransform::from_translation(Val2::px(size * 0.57, size * 0.55)),
            ));
        }
    });
}

pub(super) fn show(
    mut commands: Commands,
    run: Res<Run>,
    sight: Res<Sight>,
    roster: Res<Roster>,
    art: Res<Art>,
    state: Res<State<AppState>>,
    old: Query<(Entity, &Bill)>,
) {
    let me = sight.who;
    let active = *state.get() == AppState::MiniGame && !run.end.over() && !run.table.seated(me) && !run.reads(me);
    let new = active.then(|| bill(&run, me));
    for (e, prior) in &old {
        if new.as_ref() == Some(prior) {
            return;
        }
        commands.entity(e).despawn();
    }
    let Some(b) = new else { return };
    let root = Node { position_type: PositionType::Absolute, width: Val::Percent(100.), height: Val::Percent(100.), ..default() };
    let mut root = commands.spawn((root, ZIndex(-1), DespawnOnExit(G)));
    let paper = Node {
        position_type: PositionType::Absolute,
        top: Val::Px(66.),
        left: Val::Px(22.),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(6.),
        padding: UiRect::axes(Val::Px(13.), Val::Px(9.)),
        border: UiRect::left(Val::Px(4.)),
        border_radius: BorderRadius::all(Val::Px(5.)),
        ..default()
    };
    let pics = &sight.pics;
    let ink = if b.paid { CREAM } else { WINE };
    root.with_children(|p| {
        p.spawn((paper, BackgroundColor(if b.paid { WINE } else { CREAM }.with_alpha(0.94)), BorderColor::all(GOLD))).with_children(|p| {
            p.spawn(ui::hbox(7.)).with_children(|p| {
                p.spawn((ImageNode::new(pics.brand.clone()), square(27.)));
                p.spawn(ui::big(format!("Семь вёрст   №{:02}", b.order), 15., ink));
            });
            p.spawn(ui::hbox(5.)).with_children(|p| {
                for (k, &ok) in b.cases.iter().enumerate() {
                    let color = if ok { ink } else { ink.with_alpha(0.34) };
                    let (image, ..) = pics.of(Ware::Case(b.order, k as u8 + 1));
                    p.spawn((ImageNode::new(image).with_color(color), square(23.)));
                    p.spawn(ui::big(format!("{}", k + 1), 14., color));
                }
                p.spawn((ImageNode::new(pics.faces[slots::COIN as usize].clone()).with_color(if b.paid { GOLD } else { INK }), square(18.)));
                let amount = if b.paid { format!("+{}", b.cases.iter().filter(|&&x| x).count() as u32 * PAY) } else { format!("×{PAY}") };
                p.spawn(ui::big(amount, 15., ink));
            });
            if b.stamp || b.dispatch {
                let label = if b.dispatch {
                    "К выезду"
                } else if b.paid {
                    "Принято"
                } else {
                    "Загружено"
                };
                p.spawn((ui::big(label, 15., if b.paid { GOLD } else { WINE }), UiTransform::from_rotation(Rot2::degrees(-3.))));
            }
            portraits(p, &b.portraits, &roster, &art, 24.);
            if let Some(totals) = &b.totals {
                p.spawn(ui::big("Журнал смены", 15., GOLD));
                for (row, faces) in &b.ledger {
                    p.spawn(ui::hbox(10.)).with_children(|p| {
                        p.spawn(ui::text(row.clone(), 15., CREAM));
                        portraits(p, faces, &roster, &art, 17.);
                    });
                }
                p.spawn(ui::text(totals.clone(), 14., GOLD));
            }
        });
        if let Some(hint) = &b.hint {
            let center = Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.),
                top: Val::Percent(63.),
                justify_content: JustifyContent::Center,
                ..default()
            };
            p.spawn(center).with_children(|p| {
                let tag = Node {
                    border_radius: BorderRadius::all(Val::Px(8.)),
                    padding: UiRect::axes(Val::Px(14.), Val::Px(7.)),
                    border: UiRect::bottom(Val::Px(2.)),
                    ..ui::hbox(10.)
                };
                p.spawn((tag, BackgroundColor(INK.with_alpha(0.96)), BorderColor::all(GOLD))).with_children(|p| {
                    if let Some(ctl) = b.button {
                        p.spawn(cue_big(Press::Do(ctl), 0.88));
                    }
                    if let Some((k, balance)) = b.price {
                        let (name, price, _) = GOODS[k as usize];
                        p.spawn(ui::big(name, 16., GOLD));
                        p.spawn((ImageNode::new(pics.faces[slots::COIN as usize].clone()).with_color(GOLD), square(19.)));
                        p.spawn(ui::text(format!("{balance} − {price}"), 17., CREAM));
                    }
                    p.spawn(ui::text(hint.clone(), 18., CREAM));
                });
            });
        }
    });
    root.insert(b);
}
