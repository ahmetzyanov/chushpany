//! Интерфейс: шрифт Unifont с кириллицей и общий стиль.
//!
//! Стиль «объявления на подъезде»: карточки — кремовая бумага, тушь, полоска скотча,
//! жёлтый маркер для выбранного и своего, красная печать для беды. Никаких полупрозрачных
//! плашек. HUD поверх игры — голые надписи с жёсткой тенью, как на аркадных автоматах.
//!
//! Меню устроены одинаково: строки `Row(i)` подсвечиваются, когда `Sel.0 == i`;
//! всё, что можно нажать мышью, помечено `Hot(строка, действие)` (см. `flow::mouse_ui`).
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::ui::RelativeCursorPosition;

pub const FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/unifont.otf");

/// Подменяем встроенный шрифт на Unifont: в нём есть кириллица и он пиксельный.
pub fn install_font(mut fonts: ResMut<Assets<Font>>) {
    let _ = fonts.insert(AssetId::default(), Font::from_bytes(FONT_BYTES.to_vec()));
}

const fn c(r: u8, g: u8, b: u8) -> Color {
    Color::srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

// бумага
pub const PAPER: Color = c(0xff, 0xf1, 0xc4);
pub const PAPER_LINE: Color = c(0xe3, 0xcf, 0x9c);
pub const TAPE: Color = c(0xd8, 0xc8, 0x9a);
pub const INK: Color = c(0x1e, 0x1a, 0x22);
pub const INK_SOFT: Color = c(0x75, 0x66, 0x5c);
pub const MARKER: Color = c(0xff, 0xd6, 0x6b);
pub const STAMP: Color = c(0xc8, 0x3c, 0x32);
pub const INK_GREEN: Color = c(0x2f, 0x7a, 0x4a);
pub const INK_BLUE: Color = c(0x2f, 0x5f, 0x8a);
pub const KEY: Color = c(0xfb, 0xf7, 0xee);
// поверх игры
pub const HUD_TEXT: Color = c(0xff, 0xf1, 0xc4);
pub const HUD_DIM: Color = c(0xc4, 0xb8, 0xcc);
pub const HUD_ACCENT: Color = c(0xff, 0xd6, 0x6b);
pub const HUD_BAD: Color = c(0xff, 0x6f, 0x59);
pub const TITLE_SHADOW: Color = c(0xff, 0x6f, 0x59);

/// Мелкий текст: пояснения, подсказки, HUD. Unifont рисован под 16, но 16 в интерфейсе 1280×720 — крупно.
pub const SMALL: f32 = 12.0;

pub fn font(size: f32) -> TextFont {
    TextFont { font_size: FontSize::Px(size), ..default() }
}

/// Текстовый узел интерфейса.
pub fn text(s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(s), font(size), TextColor(color))
}

/// Текст по центру с переносами.
pub fn text_center(s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(s), font(size), TextColor(color), TextLayout::justify(Justify::Center))
}

/// Тень в два пикселя шрифта.
pub fn shadow(size: f32, color: Color) -> TextShadow {
    TextShadow { offset: Vec2::splat((size / 16.0).round().max(2.0)), color }
}

/// Заголовок на бумаге: тушь с красной тенью, как на афише.
pub fn title(s: impl Into<String>, size: f32) -> impl Bundle {
    (text_center(s, size, INK), shadow(size, TITLE_SHADOW))
}

/// Надпись поверх игры: светлая с тёмной тенью, читается на любом фоне.
pub fn hud_text(s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (text(s, size, color), shadow(size.min(32.0), INK))
}

/// Полноэкранный корень, содержимое по центру.
pub fn root_center() -> Node {
    Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        position_type: PositionType::Absolute,
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

/// Строка: элементы в ряд, по вертикали по центру.
pub fn hbox(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: Val::Px(gap), ..default() }
}

/// Пустое место.
pub fn gap(h: f32) -> Node {
    Node { height: Val::Px(h), flex_shrink: 0.0, ..default() }
}

/// Заполнитель: растягивается и отталкивает соседей к краям строки.
pub fn grow() -> Node {
    Node { flex_grow: 1.0, ..default() }
}

/// Карточка-объявление: бумага, рамка тушью, жёсткая тень. Скотч сверху — `tape`.
pub fn panel(width: f32) -> (Node, BackgroundColor, BorderColor, BoxShadow) {
    (
        Node {
            width: Val::Px(width),
            flex_direction: FlexDirection::Column,
            padding: UiRect::axes(Val::Px(24.0), Val::Px(20.0)),
            row_gap: Val::Px(8.0),
            border: UiRect::all(Val::Px(4.0)),
            ..default()
        },
        BackgroundColor(PAPER),
        BorderColor::all(INK),
        BoxShadow::new(INK, Val::Px(8.0), Val::Px(8.0), Val::ZERO, Val::ZERO),
    )
}

/// Полоска скотча на верхнем крае карточки.
pub fn tape(p: &mut ChildSpawnerCommands) {
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(-16.0),
            left: Val::Percent(50.0),
            margin: UiRect::left(Val::Px(-56.0)),
            width: Val::Px(112.0),
            height: Val::Px(24.0),
            ..default()
        },
        BackgroundColor(TAPE),
    ));
}

/// Рамка вокруг содержимого (бейдж-печать, фишка игрока).
pub fn chip(bg: Color, border: Color) -> (Node, BackgroundColor, BorderColor) {
    (
        Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(1.0)), border: UiRect::all(Val::Px(2.0)), align_items: AlignItems::Center, column_gap: Val::Px(8.0), flex_shrink: 0.0, ..default() },
        BackgroundColor(bg),
        BorderColor::all(border),
    )
}

/// Печать: красная (или другая) рамка и текст того же цвета.
pub fn stamp(p: &mut ChildSpawnerCommands, label: impl Into<String>, color: Color) {
    p.spawn(chip(Color::NONE, color)).with_child(text(label, SMALL, color));
}

/// Разделитель-линейка.
pub fn rule() -> (Node, BackgroundColor) {
    (Node { height: Val::Px(2.0), flex_shrink: 0.0, ..default() }, BackgroundColor(PAPER_LINE))
}

/// Картинка из спрайтов игры (пиксели без сглаживания).
pub fn icon(img: Handle<Image>, w: f32, h: f32) -> impl Bundle {
    (ImageNode::new(img), Node { width: Val::Px(w), height: Val::Px(h), flex_shrink: 0.0, ..default() })
}

/// Квадратик цвета игрока.
pub fn swatch(color: Color) -> impl Bundle {
    (Node { width: Val::Px(12.0), height: Val::Px(12.0), border: UiRect::all(Val::Px(2.0)), flex_shrink: 0.0, ..default() }, BackgroundColor(color), BorderColor::all(INK))
}

// ---------------------------------------------------------------- меню и мышь

/// Что делает нажатие на элемент мышью.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    /// Только выбрать строку.
    Select,
    Ok,
    Left,
    Right,
    Back,
    /// Выбрать элемент строки (цель в ларьке, ячейку клавиши).
    Pick(usize),
}

/// Нажимается мышью. Первое поле — строка меню, которую выбирает наведение (`usize::MAX` — никакую).
#[derive(Component)]
#[require(RelativeCursorPosition, Outline = Outline::new(Val::Px(2.0), Val::ZERO, Color::NONE))]
pub struct Hot(pub usize, pub Act);

/// Окно поверх экрана: пока оно открыто, мышь работает только внутри верхнего (с бо́льшим числом).
#[derive(Component)]
pub struct Modal(pub i32);

/// Строка меню: выбранная — тушью наоборот (тёмный фон, светлые буквы).
#[derive(Component)]
pub struct Row(pub usize);

/// Текст строки меню `.0`; `.1` — второстепенный или недоступный (бледный).
#[derive(Component)]
pub struct RowText(pub usize, pub bool);

/// Выбранная строка текущего экрана.
#[derive(Resource, Default)]
pub struct Sel(pub usize);

/// Строка-кнопка меню. `border` — рамка, видная и без выбора (у главной кнопки экрана).
pub fn row_button(p: &mut ChildSpawnerCommands, row: usize, label: impl Into<String>, size: f32, border: Color) {
    p.spawn((
        Node { padding: UiRect::axes(Val::Px(16.0), Val::Px(2.0)), justify_content: JustifyContent::Center, border: UiRect::all(Val::Px(2.0)), ..default() },
        BackgroundColor(Color::NONE),
        BorderColor::all(border),
        Row(row),
        Hot(row, Act::Ok),
    ))
    .with_child((text_center(label, size, INK), RowText(row, false)));
}

/// Главная кнопка экрана («Готов!», «Дальше»): красная, с тенью.
pub fn primary_button(p: &mut ChildSpawnerCommands, label: impl Into<String>, marker: impl Bundle) {
    p.spawn((
        Node { padding: UiRect::axes(Val::Px(24.0), Val::Px(4.0)), justify_content: JustifyContent::Center, border: UiRect::all(Val::Px(4.0)), align_self: AlignSelf::Center, ..default() },
        BackgroundColor(STAMP),
        BorderColor::all(INK),
        BoxShadow::new(INK, Val::Px(4.0), Val::Px(4.0), Val::ZERO, Val::ZERO),
        Hot(usize::MAX, Act::Ok),
    ))
    .with_child((text_center(label, 32.0, PAPER), marker));
}

/// Клавиша: светлая крышка, рамка тушью, толстый низ.
pub fn keycap(p: &mut ChildSpawnerCommands, key: impl Into<String>) {
    keycap_with(p, key, ());
}

/// Клавиша, у надписи которой своя метка (чтобы менять надпись на лету).
pub fn keycap_with(p: &mut ChildSpawnerCommands, key: impl Into<String>, label: impl Bundle) {
    p.spawn((
        Node {
            padding: UiRect::axes(Val::Px(6.0), Val::ZERO),
            border: UiRect { left: Val::Px(2.0), right: Val::Px(2.0), top: Val::Px(2.0), bottom: Val::Px(4.0) },
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(KEY),
        BorderColor::all(INK),
    ))
    .with_child((text(key, SMALL, INK), label));
}

/// Строка подсказок на бумаге: «[клавиша] что делает  [клавиша] что делает».
pub fn hints(p: &mut ChildSpawnerCommands, items: &[(String, &str)]) {
    p.spawn(Node { flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, justify_content: JustifyContent::Center, align_items: AlignItems::Center, column_gap: Val::Px(6.0), row_gap: Val::Px(6.0), ..default() })
        .with_children(|p| {
            for (k, what) in items {
                keycap(p, k.clone());
                p.spawn((text(*what, SMALL, INK_SOFT), Node { margin: UiRect::right(Val::Px(10.0)), ..default() }));
            }
        });
}

/// Подсветка выбранной строки и наведённых кнопок.
pub fn paint_rows(
    sel: Res<Sel>,
    mut rows: Query<(&Row, &mut BackgroundColor)>,
    mut texts: Query<(&RowText, &mut TextColor)>,
    mut hot: Query<(&RelativeCursorPosition, &mut Outline), With<Hot>>,
) {
    for (r, mut bg) in &mut rows {
        bg.0 = if r.0 == sel.0 { INK } else { Color::NONE };
    }
    for (t, mut c) in &mut texts {
        c.0 = if t.0 == sel.0 { PAPER } else if t.1 { INK_SOFT } else { INK };
    }
    for (rcp, mut o) in &mut hot {
        o.color = if rcp.cursor_over() { STAMP } else { Color::NONE };
    }
}
