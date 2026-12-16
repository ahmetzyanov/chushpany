//! Помощники для интерфейса (экранные координаты, шрифт Unifont с кириллицей).
use bevy::prelude::*;
use bevy::text::FontSize;

pub const FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/unifont.otf");

/// Подменяем встроенный шрифт на Unifont: в нём есть кириллица и он пиксельный.
pub fn install_font(mut fonts: ResMut<Assets<Font>>) {
    let _ = fonts.insert(AssetId::default(), Font::from_bytes(FONT_BYTES.to_vec()));
}

pub const UI_BG: Color = Color::srgba(0.07, 0.06, 0.1, 0.88);
pub const UI_TEXT: Color = Color::srgb(1.0, 0.95, 0.85);
pub const UI_DIM: Color = Color::srgb(0.66, 0.62, 0.72);
pub const UI_ACCENT: Color = Color::srgb(1.0, 0.84, 0.42);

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

/// Панель-карточка.
pub fn panel(width: f32) -> (Node, BackgroundColor, BorderColor) {
    (
        Node {
            width: Val::Px(width),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::all(Val::Px(18.0)),
            row_gap: Val::Px(8.0),
            border: UiRect::all(Val::Px(4.0)),
            ..default()
        },
        BackgroundColor(UI_BG),
        BorderColor::all(Color::srgb(0.12, 0.1, 0.14)),
    )
}
