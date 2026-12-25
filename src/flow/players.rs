//! Список по Tab. В подвале состав живёт в LobbySim, с начала ночи — в Roster.
use super::*;
use crate::lobby::LobbySim;
use Val::Px;

#[derive(Component)]
pub(super) struct PlayerList;

#[derive(PartialEq, Debug)]
enum Link {
    Bot,
    Local,
    Waiting,
    Away,
    Ping(u16),
}

fn link(net: &Net, slot: Option<u8>, bot: bool) -> Link {
    if bot {
        return Link::Bot;
    }
    if !net.online {
        return Link::Local;
    }
    let ms = net.pings.iter().find(|p| Some(p.0) == slot).map(|p| p.1);
    match ms {
        Some(u16::MAX) => Link::Away,
        None => Link::Waiting,
        Some(ms) => Link::Ping(ms),
    }
}

#[derive(PartialEq)]
pub(super) struct Entry {
    name: String,
    character: usize,
    you: bool,
    link: Link,
}

pub(super) fn overlay(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<AppState>>,
    settings: Res<SettingsUi>,
    sim: Option<Res<LobbySim>>,
    roster: Res<Roster>,
    net: Res<Net>,
    art: Res<Art>,
    root: Query<Entity, With<PlayerList>>,
    mut last: Local<Vec<Entry>>,
) {
    let mut rows = Vec::new();
    if keys.pressed(KeyCode::Tab) && !settings.open {
        match state.get() {
            AppState::Boot | AppState::Menu | AppState::Net => {}
            AppState::Lobby => {
                if let Some(sim) = sim {
                    rows.extend(sim.players.iter().map(|p| Entry {
                        name: p.name.clone(),
                        character: p.character as usize,
                        you: !p.bot() && p.slot == net.slot,
                        link: link(&net, Some(p.slot), p.bot()),
                    }));
                }
            }
            _ => rows.extend(roster.players.iter().map(|p| Entry {
                name: p.name.clone(),
                character: p.character,
                you: p.you,
                link: link(&net, p.slot, p.is_bot),
            })),
        }
    }
    if *last == rows {
        return;
    }
    if let Ok(e) = root.single() {
        commands.entity(e).despawn();
    }
    *last = rows;
    if last.is_empty() {
        return;
    }
    commands.spawn((root_center(), PlayerList, GlobalZIndex(25), BackgroundColor(INK.with_alpha(0.42)))).with_children(|p| {
        let (mut node, panel) = panel(510.0);
        node.row_gap = Px(4.0);
        p.spawn((node, panel)).with_children(|p| {
            p.spawn(hbox(10.0)).with_children(|p| {
                p.spawn(ico(Icon::People, 36.0, T_GOLD));
                p.spawn(title("Игроки", 34.0));
                p.spawn(big(last.len().to_string(), 28.0, T_GOLD));
            });
            p.spawn(hbox(0.0)).with_children(|p| {
                p.spawn(big("Ник", SMALL, PANEL_DIM));
                p.spawn(grow());
                p.spawn(big("Пинг", SMALL, PANEL_DIM));
            });
            p.spawn(rule());
            for (i, row) in last.iter().enumerate() {
                draw_row(p, &art, i, row);
            }
        });
    });
}

fn draw_row(p: &mut ChildSpawnerCommands, art: &Art, i: usize, row: &Entry) {
    let color = if row.you { INK } else { CHALK };
    let node = Node { height: Px(48.0), ..hbox(12.0) };
    p.spawn(node).with_children(|p| {
        if row.you {
            p.spawn((Node { position_type: PositionType::Absolute, left: Px(-10.0), right: Px(90.0), top: Px(-2.0), bottom: Px(-2.0), ..default() }, Brush(T_GOLD)));
        }
        let face = Node { width: Px(38.0), height: Px(38.0), flex_shrink: 0.0, ..default() };
        p.spawn((face, art.face(row.character), Outline::new(Px(2.0), Val::ZERO, palette::player_color(i))));
        let name = if row.link == Link::Bot { row.name.trim_end_matches(" (бот)") } else { &row.name };
        let size = if name.chars().count() > 10 { 16.0 } else { 18.0 };
        p.spawn((text(name, size, color), TextLayout::no_wrap()));
        if row.you {
            stamp(p, "ТЫ", STAMP);
        }
        p.spawn(grow());
        let (label, tint) = match row.link {
            Link::Bot => ("БОТ".into(), PANEL_DIM),
            Link::Local => ("—".into(), PANEL_DIM),
            Link::Waiting => ("…".into(), PANEL_DIM),
            Link::Away => ("Отошёл".into(), T_RED),
            Link::Ping(ms) => (format!("{ms} мс"), if ms >= 150 { T_RED } else { T_MINT }),
        };
        p.spawn(text(label, 16.0, tint));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_follows_slot_even_when_a_bot_takes_over() {
        let mut net = Net::default();
        assert_eq!(link(&net, Some(0), false), Link::Local);
        net.online = true;
        net.pings = vec![(7, 62), (2, u16::MAX)];
        assert_eq!(link(&net, Some(7), false), Link::Ping(62));
        assert_eq!(link(&net, Some(2), false), Link::Away);
        assert_eq!(link(&net, Some(0), false), Link::Waiting);
        assert_eq!(link(&net, Some(7), true), Link::Bot);
        assert_eq!(link(&net, None, true), Link::Bot);
    }
}
