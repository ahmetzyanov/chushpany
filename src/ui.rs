//! Интерфейс по UI-киту двора (DESIGN.md, docs/design/style.css).
//!
//! Шрифты: Golos Text — текст и клавиши, Russo One — заголовки, кнопки, таймер (заглавными).
//! Символов, которых в них нет (☠ ▶ ✓ …), хватает из Unifont — он последний в списке шрифтов.
//! Цвета — токены кита: тушь, ночь, бумага, оранжевый, золото, мята, красный.
//! Карточки — бумага с обводкой тушью и жёсткой тенью; выбранная строка — мазок кисти.
//!
//! Меню устроены одинаково: строки `Row(i)` подсвечиваются, когда `Sel.0 == i`;
//! всё, что можно нажать мышью, помечено `Hot(строка, действие)` (см. `flow::mouse_ui`).
use bevy::prelude::*;
use bevy::text::{FontSize, FontSource, FontWeight};
use bevy::ui::RelativeCursorPosition;

pub const FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/GolosText.ttf");
const DISPLAY_BYTES: &[u8] = include_bytes!("../assets/fonts/RussoOne.ttf");
const SYMBOL_BYTES: &[u8] = include_bytes!("../assets/fonts/unifont.otf");
/// Russo One — заголовки и кнопки.
pub const DISPLAY: Handle<Font> = bevy::asset::uuid_handle!("5d481171-06bc-4a40-92c9-2eab7ed91e3d");
/// Unifont — запасной для значков, которых нет в основных шрифтах.
const SYMBOLS: Handle<Font> = bevy::asset::uuid_handle!("a8027e08-395c-4942-b0d7-43460cf2bb39");

/// Встроенный шрифт — Golos Text; рядом Russo One и запасной Unifont.
pub fn install_font(mut fonts: ResMut<Assets<Font>>) {
    let _ = fonts.insert(AssetId::default(), Font::from_bytes(FONT_BYTES.to_vec()));
    let _ = fonts.insert(&DISPLAY, Font::from_bytes(DISPLAY_BYTES.to_vec()));
    let _ = fonts.insert(&SYMBOLS, Font::from_bytes(SYMBOL_BYTES.to_vec()));
}

const fn c(r: u8, g: u8, b: u8) -> Color {
    Color::srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

// токены кита
pub const T_INK: Color = c(0x09, 0x14, 0x16);
pub const T_NIGHT: Color = c(0x10, 0x25, 0x29);
pub const T_TEAL: Color = c(0x2d, 0x66, 0x69);
pub const T_ORANGE: Color = c(0xff, 0x6c, 0x2e);
pub const T_GOLD: Color = c(0xff, 0xbf, 0x42);
pub const T_MINT: Color = c(0xa9, 0xde, 0xb7);
pub const T_RED: Color = c(0xff, 0x81, 0x6b);
// бумага
pub const PAPER: Color = c(0xff, 0xea, 0xc0);
pub const PAPER_LINE: Color = c(0xd9, 0xc0, 0x8e);
pub const TAPE: Color = c(0xe8, 0xd6, 0xa4);
pub const INK: Color = T_INK;
pub const INK_SOFT: Color = c(0x5c, 0x55, 0x45);
pub const MARKER: Color = T_GOLD;
/// Беда на бумаге (печать, ошибка).
pub const STAMP: Color = c(0x90, 0x2e, 0x1a);
pub const INK_GREEN: Color = T_TEAL;
pub const INK_BLUE: Color = c(0x2a, 0x55, 0x7a);
pub const KEY: Color = c(0xff, 0xf4, 0xdc);
// поверх игры
pub const HUD_TEXT: Color = PAPER;
pub const HUD_DIM: Color = c(0xc1, 0xc3, 0xaf);
pub const HUD_ACCENT: Color = T_GOLD;
pub const HUD_BAD: Color = T_RED;
pub const TITLE_SHADOW: Color = T_ORANGE;

/// Мелкий текст: пояснения, подсказки, HUD (в раскладке 1280×720).
pub const SMALL: f32 = 13.0;

fn stack(h: Handle<Font>) -> FontSource {
    FontSource::List(vec![FontSource::Handle(h), FontSource::Handle(SYMBOLS)])
}

/// Golos Text, полужирный: в 1280×720 тонкий текст на тёмном фоне не читается.
pub fn font(size: f32) -> TextFont {
    TextFont { font: stack(Handle::default()), font_size: FontSize::Px(size), weight: FontWeight(650), ..default() }
}

/// Russo One: заголовки, кнопки, таймер.
pub fn display(size: f32) -> TextFont {
    TextFont { font: stack(DISPLAY), font_size: FontSize::Px(size), ..default() }
}

/// Текстовый узел интерфейса.
pub fn text(s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(s), font(size), TextColor(color))
}

/// Текст по центру с переносами.
pub fn text_center(s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(s), font(size), TextColor(color), TextLayout::justify(Justify::Center))
}

/// Надпись Russo заглавными.
pub fn big(s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(s.into().to_uppercase()), display(size), TextColor(color), TextLayout::justify(Justify::Center))
}

/// Жёсткая тень, как в ките (2–3 px вниз-вправо).
pub fn shadow(size: f32, color: Color) -> TextShadow {
    TextShadow { offset: Vec2::splat((size / 14.0).round().clamp(2.0, 4.0)), color }
}

/// Заголовок на бумаге: Russo тушью с оранжевой тенью.
pub fn title(s: impl Into<String>, size: f32) -> impl Bundle {
    (big(s, size, INK), shadow(size, TITLE_SHADOW))
}

/// Надпись поверх игры: светлая с тёмной тенью, читается на любом фоне.
pub fn hud_text(s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (text(s, size, color), shadow(size.min(32.0), INK))
}

/// Заголовок поверх игры: Russo с тенью тушью.
pub fn hud_title(s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(s.into().to_uppercase()), display(size), TextColor(color), shadow(size, INK))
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

/// Карточка: бумага, обводка тушью и жёсткая тень (`.paper` кита). Скотч сверху — `tape`.
pub fn panel(width: f32) -> (Node, BackgroundColor, Outline, BoxShadow) {
    (
        Node {
            width: Val::Px(width),
            flex_direction: FlexDirection::Column,
            padding: UiRect::axes(Val::Px(28.0), Val::Px(22.0)),
            row_gap: Val::Px(8.0),
            ..default()
        },
        BackgroundColor(PAPER),
        Outline::new(Val::Px(3.0), Val::ZERO, INK),
        BoxShadow::new(INK, Val::Px(9.0), Val::Px(10.0), Val::ZERO, Val::ZERO),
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

/// Кнопка рисует наведение сама (карточки игр): `paint_rows` её рамку не трогает.
#[derive(Component, Clone)]
pub struct OwnLook;

/// Тень под карточкой (`.vote` кита).
pub const CARD_SHADOW: Color = Color::srgb(0.012, 0.039, 0.047);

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

/// Мазок кисти под кнопкой или выбранной строкой: картинку (art.brush) ставит `dress_brushes`.
#[derive(Component)]
pub struct Brush(pub Color);

/// Мазок строки меню `.0`: виден, когда строка выбрана.
#[derive(Component)]
pub struct RowBrush(pub usize);

/// Строка меню на тёмном фоне (без бумаги): невыбранная — светлыми буквами.
#[derive(Component)]
pub struct OnDark;

fn brush_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Percent(-4.0),
        top: Val::Percent(-12.0),
        width: Val::Percent(113.0),
        height: Val::Percent(124.0),
        ..default()
    }
}

/// Значок из полосы icons.png (белые, красятся цветом). Порядок — как в tools/art.cjs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Star,
    Cap,
    Play,
    Solo,
    People,
    Book,
    Gear,
    Next,
    Back,
    Check,
    Close,
    Audio,
    Mute,
    Full,
    Pause,
    Skull,
    Duel,
    Teams,
    Heart,
    Clock,
    Menu,
}

/// Узел-значок: картинку ставит `dress_brushes` (помощникам интерфейса не нужен `Art`).
#[derive(Component)]
pub struct Ico(pub Icon, pub Color);

/// Значок размером `size` px.
pub fn ico(icon: Icon, size: f32, color: Color) -> impl Bundle {
    (Ico(icon, color), Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, ..default() })
}

/// Значок и текст рядом: «☠ беда», «⚔ все против всех».
pub fn ico_text(p: &mut ChildSpawnerCommands, icon: Icon, s: impl Into<String>, size: f32, color: Color) {
    p.spawn(hbox(size * 0.35)).with_children(|p| {
        p.spawn(ico(icon, size * 1.15, color));
        p.spawn(text(s, size, color));
    });
}

/// Строке меню — мазок кисти первым ребёнком (рисуется под текстом); кисти — картинку.
pub fn dress_brushes(
    mut commands: Commands,
    art: Option<Res<crate::art::Art>>,
    rows: Query<(Entity, &Row), Added<Row>>,
    brushes: Query<(Entity, &Brush), Without<ImageNode>>,
    icons: Query<(Entity, &Ico), Without<ImageNode>>,
) {
    let Some(art) = art else { return };
    for (e, i) in &icons {
        let atlas = TextureAtlas { layout: art.icons_grid.clone(), index: i.0 as usize };
        commands.entity(e).insert(ImageNode::from_atlas_image(art.icons.clone(), atlas).with_color(i.1));
    }
    for (e, r) in &rows {
        let b = commands.spawn((brush_node(), ImageNode::new(art.brush.clone()).with_color(T_ORANGE).with_mode(NodeImageMode::Stretch), RowBrush(r.0), Visibility::Hidden)).id();
        commands.entity(e).insert_children(0, &[b]);
    }
    for (e, b) in &brushes {
        commands.entity(e).insert(ImageNode::new(art.brush.clone()).with_color(b.0).with_mode(NodeImageMode::Stretch));
    }
}

/// Строка-кнопка меню. `border` — рамка, видная и без выбора (у главной кнопки экрана).
pub fn row_button(p: &mut ChildSpawnerCommands, row: usize, label: impl Into<String>, size: f32, border: Color) {
    p.spawn((
        Node { padding: UiRect::axes(Val::Px(18.0), Val::Px(3.0)), justify_content: JustifyContent::Center, border: UiRect::all(Val::Px(2.0)), ..default() },
        BackgroundColor(Color::NONE),
        BorderColor::all(border),
        Row(row),
        Hot(row, Act::Ok),
    ))
    .with_child((big(label, size, INK), RowText(row, false)));
}

/// Строка меню на тёмном фоне: значок и надпись Russo светлым, выбранная — тушью на мазке.
pub fn dark_row(p: &mut ChildSpawnerCommands, row: usize, icon: Option<Icon>, label: impl Into<String>, size: f32) {
    p.spawn((Node { padding: UiRect::axes(Val::Px(18.0), Val::Px(4.0)), align_self: AlignSelf::Start, ..hbox(size * 0.5) }, Row(row), Hot(row, Act::Ok)))
        .with_children(|p| {
            if let Some(i) = icon {
                p.spawn((ico(i, size * 0.9, PAPER), RowText(row, false), OnDark));
            }
            p.spawn((Text::new(label.into().to_uppercase()), display(size), TextColor(PAPER), RowText(row, false), OnDark));
        });
}

/// Стрелка в конце строки меню: видна у выбранной.
#[derive(Component, Clone)]
pub struct RowArrow(pub usize);

/// Строка главного меню (`.menu-row` кита): все одной ширины, значок и Russo светлым с тенью;
/// выбранная — тушью на оранжевом мазке во всю строку, справа стрелка.
pub fn menu_row(p: &mut ChildSpawnerCommands, row: usize, icon: Icon, label: impl Into<String>) {
    // отступы — полями детей, не padding: мазок (`brush_node`) меряется от края содержимого
    p.spawn((Node { width: Val::Px(455.0), height: Val::Px(58.0), flex_shrink: 0.0, ..hbox(20.0) }, Row(row), Hot(row, Act::Ok)))
        .with_children(|p| {
            p.spawn((Ico(icon, PAPER), Node { width: Val::Px(27.0), height: Val::Px(27.0), flex_shrink: 0.0, margin: UiRect::left(Val::Px(45.0)), ..default() }, RowText(row, false), OnDark));
            p.spawn((Text::new(label.into().to_uppercase()), display(25.0), TextColor(PAPER), TextShadow { offset: Vec2::new(2.0, 3.0), color: MENU_SHADOW }, RowText(row, false), OnDark));
            p.spawn(grow());
            p.spawn((Ico(Icon::Next, INK), Node { width: Val::Px(27.0), height: Val::Px(27.0), flex_shrink: 0.0, margin: UiRect::right(Val::Px(12.0)), ..default() }, RowArrow(row), Visibility::Hidden));
        });
}

/// Тень строк меню на обложке.
const MENU_SHADOW: Color = Color::srgb(0.027, 0.063, 0.067);

/// Главная кнопка-строка (`.btn` кита): Russo тушью на золотом мазке и стрелка; выбрана — мазок оранжевый.
pub fn primary_row(p: &mut ChildSpawnerCommands, row: usize, label: impl Into<String>) {
    p.spawn((Node { padding: UiRect::axes(Val::Px(30.0), Val::Px(10.0)), ..hbox(14.0) }, Hot(row, Act::Ok))).with_children(|p| {
        p.spawn((brush_node(), Brush(T_GOLD)));
        p.spawn(big(label, 22.0, INK));
        p.spawn(ico(Icon::Next, 20.0, INK));
    });
}

/// Главная кнопка экрана («Готов!», «Дальше»): Russo тушью на золотом мазке.
pub fn primary_button(p: &mut ChildSpawnerCommands, label: impl Into<String>, marker: impl Bundle) {
    p.spawn((
        Node { padding: UiRect::axes(Val::Px(34.0), Val::Px(10.0)), justify_content: JustifyContent::Center, align_self: AlignSelf::Center, ..default() },
        Hot(usize::MAX, Act::Ok),
    ))
    .with_children(|p| {
        p.spawn((brush_node(), Brush(T_GOLD)));
        p.spawn(hbox(12.0)).with_children(|p| {
            p.spawn((big(label, 28.0, INK), marker));
            p.spawn(ico(Icon::Next, 22.0, INK));
        });
    });
}

/// Клавиша (`kbd` кита): светлая крышка, тонкая рамка тушью, толстый низ, скруглённая.
pub fn keycap(p: &mut ChildSpawnerCommands, key: impl Into<String>) {
    keycap_with(p, key, ());
}

/// У каждого направления своя клавиша, в том числе после переназначения.
pub fn control_keys(p: &mut ChildSpawnerCommands, settings: &crate::settings::Settings, ctl: crate::settings::Ctl) {
    use crate::settings::{Bind, Ctl};
    if ctl == Ctl::Move {
        p.spawn(hbox(2.0)).with_children(|p| {
            for bind in [Bind::Up, Bind::Left, Bind::Down, Bind::Right] {
                keycap(p, settings.name(bind));
            }
        });
    } else {
        keycap(p, settings.ctl(ctl));
    }
}

pub fn key_shape() -> Node {
    Node {
        min_width: Val::Px(26.0),
        height: Val::Px(27.0),
        padding: UiRect::horizontal(Val::Px(5.0)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border: UiRect { left: Val::Px(2.0), right: Val::Px(2.0), top: Val::Px(2.0), bottom: Val::Px(4.0) },
        border_radius: BorderRadius::all(Val::Px(5.0)),
        flex_shrink: 0.0,
        ..default()
    }
}

/// Клавиша, у надписи которой своя метка (чтобы менять надпись на лету).
pub fn keycap_with(p: &mut ChildSpawnerCommands, key: impl Into<String>, label: impl Bundle) {
    p.spawn((key_shape(), BackgroundColor(KEY), BorderColor::all(INK)))
        .with_child((Text::new(key), TextFont { weight: FontWeight(800), ..font(15.0) }, TextColor(INK), label));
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

/// Подсветка выбранной строки (мазок кисти) и наведённых кнопок. Меняет только то, что поменялось.
pub fn paint_rows(
    sel: Res<Sel>,
    mut brushes: Query<(&RowBrush, &mut Visibility)>,
    mut arrows: Query<(&RowArrow, &mut Visibility), Without<RowBrush>>,
    mut shadows: Query<(&RowText, &mut TextShadow)>,
    mut texts: Query<(&RowText, &mut TextColor, Has<OnDark>)>,
    mut hot: Query<(&Hot, &RelativeCursorPosition, &mut Outline, Option<&Children>), Without<OwnLook>>,
    mut brush: Query<&mut ImageNode, (With<Brush>, Without<RowText>)>,
    mut row_icons: Query<(&RowText, &mut ImageNode, Has<OnDark>), Without<Brush>>,
) {
    // На оранжевом мазке текст и значки печатаются тушью.
    let lit_brush = brushes.iter().any(|(b, _)| b.0 == sel.0);
    let on_brush = |row: usize| row == sel.0 && lit_brush;
    for (t, mut img, dark) in &mut row_icons {
        let col = if on_brush(t.0) || !dark { INK } else { PAPER };
        if img.color != col {
            img.color = col;
        }
    }
    for (b, mut v) in &mut brushes {
        v.set_if_neq(if b.0 == sel.0 { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (a, mut v) in &mut arrows {
        v.set_if_neq(if a.0 == sel.0 { Visibility::Inherited } else { Visibility::Hidden });
    }
    // тень у светлого текста, на мазке — без неё
    for (t, mut sh) in &mut shadows {
        let c = if t.0 == sel.0 { Color::NONE } else { MENU_SHADOW };
        if sh.color != c {
            sh.color = c;
        }
    }
    for (t, mut c, dark) in &mut texts {
        let col = match (on_brush(t.0), t.1, dark) {
            (true, _, _) => INK,
            (false, true, false) => INK_SOFT,
            (false, true, true) => HUD_DIM,
            (false, false, false) => INK,
            (false, false, true) => PAPER,
        };
        c.set_if_neq(TextColor(col));
    }
    for (h, rcp, mut o, kids) in &mut hot {
        let over = rcp.cursor_over();
        // мазок кнопки оранжевеет и под мышью, и когда её строка выбрана с клавиатуры
        let lit = over || (h.0 == sel.0 && h.1 == Act::Ok);
        // у кнопки с мазком наведение красит мазок в оранжевый; строке наведение и так даёт мазок; у остальных — рамка
        let mut painted = false;
        for k in kids.into_iter().flatten() {
            painted |= brushes.contains(*k);
            if let Ok(mut img) = brush.get_mut(*k) {
                let col = if lit { T_ORANGE } else { T_GOLD };
                if img.color != col {
                    img.color = col;
                }
                painted = true;
            }
        }
        let oc = if lit && !painted { T_GOLD } else { Color::NONE };
        if o.color != oc {
            o.color = oc;
        }
    }
}
