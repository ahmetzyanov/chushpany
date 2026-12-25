//! Элементы плаката. Выбор рисует общий paint_rows, действия получает mouse_ui.
use super::*;

/// В колонке длинный хвост мазка заезжал бы на соседний элемент.
#[derive(Component)]
pub struct BoundedRow;

pub fn control_row(row: usize, height: f32, action: Act) -> impl Bundle {
    (Node { height: Val::Px(height), flex_shrink: 0., padding: UiRect::horizontal(Val::Px(20.)), ..hbox(8.) }, Row(row), BoundedRow, Hot(row, action))
}

/// Активный раздел отмечен стрелкой даже когда фокус в другой колонке.
pub fn section_row(p: &mut ChildSpawnerCommands, row: usize, icon: Icon, label: &str, current: bool, height: f32) {
    let color = if current { T_GOLD } else { PAPER };
    p.spawn(control_row(row, height, Act::Ok)).with_children(|p| {
        p.spawn((ico(icon, 19., color), RowText(row, color)));
        p.spawn((big(label, 16., color), RowText(row, color)));
        if current {
            p.spawn((
                Ico(Icon::Next, color),
                Node { position_type: PositionType::Absolute, right: Val::Px(12.), width: Val::Px(16.), height: Val::Px(16.), ..default() },
                RowText(row, color),
            ));
        }
    });
}

/// Команда на плакате, со значком или без него.
pub fn poster_action(p: &mut ChildSpawnerCommands, row: usize, icon: Option<Icon>, label: &str, color: Color) {
    p.spawn((Node { height: Val::Px(36.), padding: UiRect::horizontal(Val::Px(12.)), ..hbox(8.) }, Row(row), BoundedRow, Hot(row, Act::Ok))).with_children(|p| {
        if let Some(icon) = icon {
            p.spawn((ico(icon, 18., color), RowText(row, color)));
        }
        p.spawn((big(label, 15., color), RowText(row, color)));
    });
}

pub fn control_arrow(p: &mut ChildSpawnerCommands, row: usize, right: bool) {
    let (icon, act) = if right { (Icon::Next, Act::Right) } else { (Icon::Back, Act::Left) };
    p.spawn((Node { width: Val::Px(32.), height: Val::Px(32.), justify_content: JustifyContent::Center, ..hbox(0.) }, Hot(row, act), OwnLook))
        .with_child((ico(icon, 16., T_GOLD), RowText(row, T_GOLD)));
}

pub fn control_value(p: &mut ChildSpawnerCommands, row: usize, value: &str, width: f32) {
    p.spawn((Node { width: Val::Px(width), height: Val::Px(32.), justify_content: JustifyContent::Center, ..hbox(0.) }, Hot(row, Act::Ok), OwnLook))
        .with_child((text_center(value, 17., PAPER), RowText(row, PAPER)));
}

/// Галочка готовности из общего атласа. Нажимается вся строка.
pub fn toggle(p: &mut ChildSpawnerCommands, row: usize, on: bool) {
    let color = if on { PAPER } else { PANEL_DIM };
    p.spawn((text(if on { "Вкл" } else { "Выкл" }, 16., color), RowText(row, color)));
    p.spawn((
        Node { width: Val::Px(20.), height: Val::Px(20.), border: UiRect::all(Val::Px(2.)), border_radius: BorderRadius::all(Val::Px(4.)), ..default() },
        BackgroundColor(T_INK),
        BorderColor::all(PANEL_KEY),
    ))
    .with_children(|p| {
        if on {
            p.spawn((
                Ico(Icon::Check, Color::WHITE),
                Node { position_type: PositionType::Absolute, left: Val::Px(-4.), bottom: Val::Px(-3.), width: Val::Px(28.), height: Val::Px(28.), ..default() },
            ));
        }
    });
}

/// Ползунок с объёмным бегунком из той же формы, что у клавиш.
/// Координаты курсора берём с полной области захвата, включая поля над и под дорожкой.
pub fn slider(p: &mut ChildSpawnerCommands, width: f32, fraction: f32, grab: impl Bundle) {
    let progress = Val::Percent(100. * fraction.clamp(0., 1.));
    let rail = Node { width: Val::Percent(100.), height: Val::Px(10.), border: UiRect::all(Val::Px(2.)), border_radius: BorderRadius::all(Val::Px(5.)), ..hbox(0.) };
    p.spawn((Node { width: Val::Px(width), height: Val::Px(32.), flex_shrink: 0., ..hbox(0.) }, grab, OwnLook)).with_children(|p| {
        p.spawn((rail, BackgroundColor(PANEL_LINE), BorderColor::all(INK))).with_children(|p| {
            p.spawn((Node { width: progress, height: Val::Percent(100.), border_radius: BorderRadius::all(Val::Px(3.)), ..default() }, BackgroundColor(T_GOLD)));
            let cap = Cap { width: 16., height: 23., radius: 5., lip: 4., ..KEY_CAP };
            let (side, bg, line, shadow) = cap.side(1., false);
            p.spawn((Node { position_type: PositionType::Absolute, left: progress, margin: UiRect::left(Val::Px(-8.)), ..side }, bg, line, shadow)).with_child(cap.face(1.));
        });
    });
}

pub fn key_slot(p: &mut ChildSpawnerCommands, label: &str, selected: bool, target: Hot) {
    let (node, bg, line, shadow) = KEY_CAP.side(0.86, false);
    let (face, _, shine) = KEY_CAP.face(0.86);
    p.spawn((Node { width: Val::Px(112.), ..node }, bg, line, shadow, OwnLook, target)).with_children(|p| {
        p.spawn((face, BackgroundColor(if selected { T_GOLD } else { KEY }), shine)).with_child(text_center(label, 14., INK));
    });
}
