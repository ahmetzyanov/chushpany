//! Интерфейс по UI-киту двора (DESIGN.md, docs/design/style.css).
//!
//! Шрифты: Golos Text — текст и клавиши, Russo One — заголовки, кнопки, таймер (заглавными).
//! Символов, которых в них нет (☠ ▶ ✓ …), хватает из Unifont — он последний в списке шрифтов.
//! Цвета — токены кита: тушь, ночь, бумага, оранжевый, золото, мята, красный.
//! Окна — тёмные плакаты с рваным краем; выбранная строка — мазок кисти.
//!
//! Меню устроены одинаково: строки `Row(i)` подсвечиваются, когда `Sel.0 == i`;
//! всё, что можно нажать мышью, помечено `Hot(строка, действие)` (см. `flow::mouse_ui`).
use bevy::prelude::*;
use bevy::text::{FontSize, FontSource, FontWeight};
use bevy::ui::{RelativeCursorPosition, VisualBox};

use crate::settings::{Bind, Ctl, Settings};

mod controls;
pub use controls::*;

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
pub const T_NIGHT: Color = c(0x1b, 0x17, 0x15);
pub const T_UMBER: Color = c(0x67, 0x43, 0x2e);
pub const T_ORANGE: Color = c(0xff, 0x6c, 0x2e);
pub const T_GOLD: Color = c(0xff, 0xbf, 0x42);
pub const T_MINT: Color = c(0xa9, 0xde, 0xb7);
pub const T_RED: Color = c(0xff, 0x81, 0x6b);
// бумага
pub const PAPER: Color = c(0xff, 0xea, 0xc0);
// плакат меню
pub const CHALK: Color = c(0xf6, 0xf2, 0xe8);
pub const PANEL_DIM: Color = c(0xc9, 0xbf, 0xae);
pub const PANEL_LINE: Color = c(0x4a, 0x43, 0x38);
pub const PANEL_KEY: Color = c(0xe9, 0xdf, 0xc8);
// тушь на светлых поверхностях
pub const INK: Color = T_INK;
pub const INK_SOFT: Color = c(0x5c, 0x55, 0x45);
pub const MARKER: Color = T_GOLD;
/// Беда на бумаге (печать, ошибка).
pub const STAMP: Color = c(0x90, 0x2e, 0x1a);
pub const KEY: Color = c(0xff, 0xf4, 0xdc);
// поверх игры
pub const HUD_TEXT: Color = PAPER;
pub const HUD_DIM: Color = c(0xc1, 0xc3, 0xaf);
pub const HUD_ACCENT: Color = T_GOLD;
pub const HUD_BAD: Color = T_RED;
pub const TITLE_SHADOW: Color = c(0xab, 0x40, 0x20);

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

/// Заголовок плаката: светлый Russo со смещённым ржавым оттиском.
pub fn title(s: impl Into<String>, size: f32) -> impl Bundle {
    (big(s, size, CHALK), shadow(size, TITLE_SHADOW))
}

/// Надпись поверх игры: светлая с тёмной тенью, читается на любом фоне.
pub fn hud_text(s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (text(s, size, color), shadow(size.min(32.0), INK))
}

/// Заголовок поверх игры: Russo с тенью тушью.
pub fn hud_title(s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(s.into().to_uppercase()), display(size), TextColor(color), shadow(size, INK))
}

#[derive(Component)]
struct CountdownRoot;
#[derive(Component)]
struct CountdownRing;
#[derive(Component)]
struct CountdownSeconds(u32);

/// Один отсчёт по центру экрана. Время задаёт игра, включая паузы и сетевые такты.
pub fn hud_countdown(commands: &mut Commands, scope: impl Bundle, label: &str, hint: &str) {
    use std::f32::consts::TAU;
    let ring = Node {
        width: Val::Px(128.), height: Val::Px(128.), border_radius: BorderRadius::MAX,
        border: UiRect::all(Val::Px(8.)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default()
    };
    // Две остановки на одном угле дают чёткую границу золотой дуги.
    let stops = vec![(T_GOLD, 0.).into(), (T_GOLD, TAU).into(), (PANEL_LINE, TAU).into(), (PANEL_LINE, TAU).into()];
    let arc = ConicGradient::new(UiPosition::CENTER, stops);
    commands.spawn((root_center(), CountdownRoot, Visibility::Hidden, scope)).with_children(|p| {
        p.spawn((ring, CountdownRing, BackgroundColor(INK), BorderGradient::from(arc)))
            .with_child((big("", 68., HUD_TEXT), CountdownSeconds(0)));
        p.spawn(gap(20.));
        p.spawn(Node { padding: UiRect::axes(Val::Px(40.), Val::Px(8.)), ..hbox(12.) }).with_children(|p| {
            p.spawn((brush_node(), Brush(T_GOLD)));
            p.spawn(big(label, 40., INK));
        });
        p.spawn(gap(12.));
        p.spawn(hud_text(hint, 24., HUD_TEXT));
    });
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct HudCountdown<'w, 's> {
    root: Query<'w, 's, &'static mut Visibility, With<CountdownRoot>>,
    ring: Query<'w, 's, &'static mut BorderGradient, With<CountdownRing>>,
    digits: Query<'w, 's, (&'static mut Text, &'static mut CountdownSeconds)>,
}

impl HudCountdown<'_, '_> {
    pub fn show(&mut self, time: Option<(f32, f32)>) {
        let Ok(mut visible) = self.root.single_mut() else { return };
        let Some((left, total)) = time.filter(|&(left, total)| left > 0. && total > 0.) else {
            visible.set_if_neq(Visibility::Hidden);
            return;
        };
        visible.set_if_neq(Visibility::Inherited);
        if let Ok((mut text, mut seconds)) = self.digits.single_mut() {
            let n = left.ceil() as u32;
            if seconds.0 != n {
                seconds.0 = n;
                text.0 = n.to_string();
            }
        }
        if let Ok(mut ring) = self.ring.single_mut()
            && let [Gradient::Conic(arc)] = ring.0.as_mut_slice()
        {
            let angle = std::f32::consts::TAU * (left / total).clamp(0., 1.);
            arc.stops[1].angle = Some(angle);
            arc.stops[2].angle = Some(angle);
        }
    }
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

/// Фон плаката вместе с тенью ставит `dress_brushes`. Размер задаёт содержимое.
#[derive(Component)]
pub struct Panel;

pub fn panel(width: f32) -> (Node, Panel) {
    (
        Node {
            width: Val::Px(width),
            flex_direction: FlexDirection::Column,
            padding: UiRect::axes(Val::Px(32.0), Val::Px(22.0)),
            row_gap: Val::Px(8.0),
            ..default()
        },
        Panel,
    )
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
    (Node { height: Val::Px(2.0), flex_shrink: 0.0, ..default() }, BackgroundColor(PANEL_LINE))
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
pub const CARD_SHADOW: Color = c(0x0e, 0x0a, 0x08);

/// Окно поверх экрана: пока оно открыто, мышь работает только внутри верхнего (с бо́льшим числом).
#[derive(Component)]
pub struct Modal(pub i32);

/// Строка меню: выбранная — тушью на оранжевом мазке.
#[derive(Component)]
pub struct Row(pub usize);

/// Текст или значок строки меню и его цвет без мазка.
#[derive(Component)]
pub struct RowText(pub usize, pub Color);

/// Выбранная строка текущего экрана.
#[derive(Resource, Default)]
pub struct Sel(pub usize);

/// Мазок кисти под кнопкой или выбранной строкой: картинку (art.brush) ставит `dress_brushes`.
#[derive(Component)]
pub struct Brush(pub Color);

/// Мазок строки меню `.0`: виден, когда строка выбрана.
#[derive(Component)]
pub struct RowBrush(pub usize);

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

/// Значок из icons.webp. Порядок — как в tools/art.cjs. Белые красятся цветом; `Check` и всё от `Stick` —
/// цветные, с контуром тушью: их цвет — `Color::WHITE`.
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
    Copy,
    Stick,
    Dpad,
    /// Стрелка у стика: белая, острием вверх.
    Arrow,
    Undo,
    Hanger,
    Bolt,
    Bulb,
    Jump,
    Ball,
    Push,
    /// Вид из глаз и со спины.
    Eye,
    Behind,
    /// Робот: этот чушпан — бот. Белый.
    Bot,
}

/// Узел-значок: картинку ставит `dress_brushes` (помощникам интерфейса не нужен `Art`).
#[derive(Component, PartialEq)]
pub struct Ico(pub Icon, pub Color);

/// Значок размером `size` px.
pub fn ico(icon: Icon, size: f32, color: Color) -> impl Bundle {
    (Ico(icon, color), Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, ..default() })
}

/// Галочка — одна на всю игру: готов, скопировано. Спрятана (`Display::None`); показали — шлёпается с размаху.
#[derive(Component, Clone, Default)]
pub struct Slap(f32);

pub fn tick(size: f32) -> (Ico, Node, Slap) {
    (Ico(Icon::Check, Color::WHITE), Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, display: Display::None, ..default() }, Slap::default())
}

/// Галочка на углу мордочки размером `face`.
pub fn face_tick(face: f32) -> (Ico, Node, Slap) {
    let (i, n, s) = tick(face * 0.72);
    let off = Val::Px(face * -0.3);
    (i, Node { position_type: PositionType::Absolute, top: off, right: off, ..n }, s)
}

/// Размах галочки: через `t` секунд после появления — во сколько раз она больше и на сколько повёрнута.
pub fn slap_at(t: f32) -> (f32, Rot2) {
    let left = (1.0 - t / 0.22).clamp(0.0, 1.0).powi(2);
    (1.0 + 1.1 * left, Rot2::degrees(-24.0 * left))
}

pub fn slap(time: Res<Time<Real>>, mut ticks: Query<(&Node, &mut Slap, &mut UiTransform)>) {
    for (n, mut s, mut tf) in &mut ticks {
        let t = if n.display == Display::None { 0.0 } else { (s.0 + time.delta_secs()).min(1.0) };
        if t.min(s.0) < 1.0 {
            s.0 = t;
            let (k, turn) = slap_at(t);
            tf.scale = Vec2::splat(k);
            tf.rotation = turn;
        }
    }
}

/// Где на экране подсказка «нажми клавишу»: нижняя треть, чтобы не лезть в середину кадра. Одна на подвал и мини-игры.
pub const PROMPT_TOP: Val = Val::Percent(75.0);

/// Обрывок бумаги под содержимым узла: картинку ставит `dress_brushes`.
#[derive(Component, Clone)]
pub struct Scrap;

/// Строка на обрывке: поля — под рваный край и тень справа-снизу.
pub fn scrap_box(gap: f32) -> Node {
    Node { padding: UiRect::new(Val::Px(14.0), Val::Px(17.0), Val::Px(7.0), Val::Px(10.0)), align_self: AlignSelf::FlexStart, ..hbox(gap) }
}

/// Значок и текст рядом: «☠ беда», «⚔ все против всех».
pub fn ico_text(p: &mut ChildSpawnerCommands, icon: Icon, s: impl Into<String>, size: f32, color: Color) {
    p.spawn(hbox(size * 0.35)).with_children(|p| {
        p.spawn(ico(icon, size * 1.15, color));
        p.spawn(text(s, size, color));
    });
}

/// Подставляет графику плакатов и значков, добавляет мазок под текстом строки.
pub fn dress_brushes(
    mut commands: Commands,
    art: Option<Res<crate::art::Art>>,
    panels: Query<(Entity, Has<ImageNode>), With<Panel>>,
    rows: Query<(Entity, &Row, &ChildOf, Has<BoundedRow>), Added<Row>>,
    brushes: Query<(Entity, &Brush), Without<ImageNode>>,
    icons: Query<(Entity, &Ico), Or<(Without<ImageNode>, Changed<Ico>)>>,
    scraps: Query<Entity, (With<Scrap>, Without<ImageNode>)>,
) {
    let Some(art) = art else { return };
    for (e, dressed) in &panels {
        if !dressed {
            let bg = ImageNode::new(art.panel.clone()).with_mode(NodeImageMode::Stretch).with_visual_box(VisualBox::PaddingBox);
            commands.entity(e).insert(bg);
        }
    }
    for e in &scraps {
        commands.entity(e).insert(ImageNode::new(art.scrap.clone()).with_mode(NodeImageMode::Stretch).with_visual_box(VisualBox::PaddingBox));
    }
    for (e, i) in &icons {
        let atlas = TextureAtlas { layout: art.icons_grid.clone(), index: i.0 as usize };
        commands.entity(e).insert(ImageNode::from_atlas_image(art.icons.clone(), atlas).with_color(i.1));
    }
    for (e, r, parent, bounded) in &rows {
        let mut node = brush_node();
        if bounded || panels.contains(parent.parent()) {
            // Короткие концы не выходят за рваный край даже у широких строк настроек.
            node.left = Val::Px(-12.0);
            node.right = Val::Px(-12.0);
            node.width = Val::Auto;
        }
        let b = commands.spawn((node, ImageNode::new(art.brush.clone()).with_color(T_ORANGE).with_mode(NodeImageMode::Stretch), RowBrush(r.0), Visibility::Hidden)).id();
        commands.entity(e).insert_children(0, &[b]);
    }
    for (e, b) in &brushes {
        commands.entity(e).insert(ImageNode::new(art.brush.clone()).with_color(b.0).with_mode(NodeImageMode::Stretch));
    }
}

/// Переключатель на доске или в настройках. Первые буквы должны попасть на сплошную часть мазка.
pub fn setting_row(row: usize, gap: f32) -> impl Bundle {
    (Node { padding: UiRect::axes(Val::Px(28.0), Val::Px(2.0)), ..hbox(gap) }, Row(row), Hot(row, Act::Select))
}

/// У всех команд на плакате одна подсветка — мазок выбранной строки.
pub fn row_button(p: &mut ChildSpawnerCommands, row: usize, label: impl Into<String>, size: f32) {
    p.spawn((
        Node { padding: UiRect::axes(Val::Px(20.0), Val::Px(5.0)), justify_content: JustifyContent::Center, ..default() },
        Row(row),
        Hot(row, Act::Ok),
    ))
    .with_child((big(label, size, CHALK), RowText(row, CHALK)));
}

/// Строка меню на тёмном фоне: значок и надпись Russo светлым, выбранная — тушью на мазке.
pub fn dark_row(p: &mut ChildSpawnerCommands, row: usize, icon: Option<Icon>, label: impl Into<String>, size: f32) {
    p.spawn((Node { padding: UiRect::axes(Val::Px(18.0), Val::Px(4.0)), align_self: AlignSelf::Start, ..hbox(size * 0.5) }, Row(row), Hot(row, Act::Ok)))
        .with_children(|p| {
            if let Some(i) = icon {
                p.spawn((ico(i, size * 0.9, PAPER), RowText(row, PAPER)));
            }
            p.spawn((Text::new(label.into().to_uppercase()), display(size), TextColor(PAPER), RowText(row, PAPER)));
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
            p.spawn((Ico(icon, PAPER), Node { width: Val::Px(27.0), height: Val::Px(27.0), flex_shrink: 0.0, margin: UiRect::left(Val::Px(45.0)), ..default() }, RowText(row, PAPER)));
            p.spawn((Text::new(label.into().to_uppercase()), display(25.0), TextColor(PAPER), TextShadow { offset: Vec2::new(2.0, 3.0), color: MENU_SHADOW }, RowText(row, PAPER)));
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

/// Главная кнопка экрана («Готов!», «Дальше»): Russo тушью на золотом мазке и клавиша, которой её жмут.
pub fn primary_button(p: &mut ChildSpawnerCommands, label: impl Into<String>, marker: impl Bundle) {
    p.spawn((
        Node { padding: UiRect::axes(Val::Px(34.0), Val::Px(10.0)), justify_content: JustifyContent::Center, align_self: AlignSelf::Center, ..default() },
        Hot(usize::MAX, Act::Ok),
    ))
    .with_children(|p| {
        p.spawn((brush_node(), Brush(T_GOLD)));
        p.spawn(hbox(12.0)).with_children(|p| {
            p.spawn((big(label, 28.0, INK), marker));
            p.spawn(cue(Press::Ok));
        });
    });
}

// ---------------------------------------------------------------- подсказки ввода

/// Чем игрок управлял последним: под это рисуются все подсказки. Ставит `flow::read_input`.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Device {
    #[default]
    Keys,
    Pad,
}

/// Что предлагает нажать подсказка. Какая это клавиша или кнопка, решает `dress_cues`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    /// В игре: клавиши из настроек или стик, A, X.
    Do(Ctl),
    Gas,
    Brake,
    Pause,
    /// В меню.
    Ok,
    Back,
    /// Соседняя вкладка.
    Prev,
    Next,
    /// Стрелки меню, каждая на своей клавише («↑↓»); на геймпаде — стороны крестовины.
    Nav(&'static str),
}

/// Подсказка ввода. Хранит смысл, а не надпись: сменился ввод или клавиши в настройках — перерисуется сама.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub struct Cue {
    pub press: Press,
    pub scale: f32,
    /// Нажата: утоплена и золотая.
    pub down: bool,
    /// Подлянка поменяла управление: красная, направления наоборот.
    pub odd: bool,
}

pub fn cue(press: Press) -> (Cue, Node) {
    cue_big(press, 1.0)
}

pub fn cue_big(press: Press, scale: f32) -> (Cue, Node) {
    (Cue { press, scale, down: false, odd: false }, Node { flex_shrink: 0.0, ..hbox(3.0 * scale) })
}

const MOUSE_SIZE: Vec2 = Vec2::new(25., 33.);

#[derive(Resource)]
pub struct MouseIcons {
    idle: Handle<Image>,
    lit: Handle<Image>,
    swapped: Handle<Image>,
    down: Handle<Image>,
}

/// Кнопка и корпус нарисованы в одной маске: при любом масштабе и наклоне
/// заливка остаётся внутри контура. Для ПКМ отражаем картинку целиком.
fn mouse_image(button: Color) -> Image {
    const SCALE: f32 = 4.;
    let size = (MOUSE_SIZE * SCALE).as_uvec2();
    let [ink, paper, active] = [INK, KEY, button].map(|c| c.to_srgba().to_u8_array());
    let mut bytes = Vec::with_capacity((size.x * size.y * 4) as usize);
    for y in 0..size.y {
        for x in 0..size.x {
            let p = (Vec2::new(x as f32, y as f32) + 0.5) / SCALE - MOUSE_SIZE * 0.5;
            let edge = 12. - (p.abs() - (MOUSE_SIZE * 0.5 - 12.)).max(Vec2::ZERO).length();
            let seam = p.y + 2.;
            let mut pixel = if edge < 2. || seam.abs() < 1. || seam < 0. && p.x.abs() < 1. {
                ink
            } else if seam < 0. && p.x < 0. {
                active
            } else {
                paper
            };
            pixel[3] = ((edge * 2. + 0.5).clamp(0., 1.) * 255.) as u8;
            bytes.extend(pixel);
        }
    }
    let mut image = crate::art::rgba_image(size.x, size.y, bytes);
    image.sampler = bevy::image::ImageSampler::linear();
    image
}

pub fn install_mouse(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let [idle, lit, swapped, down] = [KEY, T_ORANGE, T_RED, T_GOLD].map(|color| images.add(mouse_image(color)));
    commands.insert_resource(MouseIcons { idle, lit, swapped, down });
}

/// Рисует подсказки под текущий ввод и настройки.
pub fn dress_cues(mut commands: Commands, device: Res<Device>, settings: Res<Settings>, mouse: Res<MouseIcons>, cues: Query<(Entity, Ref<Cue>)>) {
    let all = device.is_changed() || settings.is_changed();
    for (e, cue) in &cues {
        if all || cue.is_changed() {
            commands.entity(e).despawn_related::<Children>().with_children(|p| match *device {
                Device::Keys => draw_keys(p, &cue, &settings, &mouse),
                Device::Pad => draw_pad(p, &cue),
            });
        }
    }
}

/// Мышь: водить (стрелки по бокам) или щёлкать (горит кнопка, у прицела правая; под гипнозом — другая).
fn draw_mouse(p: &mut ChildSpawnerCommands, it: &Cue, mouse: &MouseIcons, button: Option<MouseButton>) {
    let look = button.is_none();
    let k = it.scale;
    let lit = if it.odd { T_RED } else { T_ORANGE };
    let side = |p: &mut ChildSpawnerCommands, turn: f32| {
        if look {
            p.spawn((ico(Icon::Arrow, 14.0 * k, lit), UiTransform::from_rotation(Rot2::degrees(turn))));
        }
    };
    side(p, 270.0);
    let image = if look { &mouse.idle } else if it.down { &mouse.down } else if it.odd { &mouse.swapped } else { &mouse.lit };
    let body = Node { width: Val::Px(MOUSE_SIZE.x * k), height: Val::Px(MOUSE_SIZE.y * k), flex_shrink: 0., ..default() };
    p.spawn((body, ImageNode { flip_x: button == Some(MouseButton::Right), ..ImageNode::new(image.clone()) }));
    side(p, 90.0);
}

fn draw_keys(p: &mut ChildSpawnerCommands, it: &Cue, s: &Settings, mouse: &MouseIcons) {
    if let Press::Do(ctl @ (Ctl::Look | Ctl::Fire | Ctl::Hit | Ctl::Scope)) = it.press {
        if ctl == Ctl::Hit {
            key(p, s.name(if it.odd { Bind::Alt } else { Bind::Action }), it.scale, it.down, it.odd);
        }
        let bind = if it.odd != (ctl == Ctl::Scope) { Bind::Aim } else { Bind::Fire };
        match s.keys[bind as usize].iter().flatten().next() {
            _ if ctl == Ctl::Look => draw_mouse(p, it, mouse, None),
            Some(crate::settings::Button::Mouse(button @ (MouseButton::Left | MouseButton::Right))) => draw_mouse(p, it, mouse, Some(*button)),
            _ => key(p, s.name(bind), it.scale, it.down, it.odd),
        }
        return;
    }
    let names: Vec<String> = match it.press {
        Press::Do(Ctl::Move) if it.odd => [Bind::Down, Bind::Right, Bind::Up, Bind::Left].map(|b| s.name(b)).into(),
        Press::Do(Ctl::Duck | Ctl::Slide) => vec![s.name(Bind::Duck)],
        Press::Do(Ctl::View) => vec![s.name(Bind::View)],
        Press::Do(Ctl::Reload) => vec![s.name(Bind::Reload)],
        Press::Do(Ctl::Take) => vec![s.name(Bind::Take)],
        Press::Do(Ctl::Swap) => [Bind::Main, Bind::Side, Bind::Knife].map(|b| s.name(b)).into(),
        Press::Do(Ctl::Main) => vec![s.name(Bind::Main)],
        Press::Do(Ctl::Side) => vec![s.name(Bind::Side)],
        Press::Do(Ctl::Knife) => vec![s.name(Bind::Knife)],
        Press::Do(ctl) => ctl.binds().iter().map(|&b| s.name(b)).collect(),
        Press::Gas => vec![s.name(Bind::Up)],
        Press::Brake => vec![s.name(Bind::Down)],
        Press::Pause => vec![s.name(Bind::Pause)],
        Press::Ok => vec!["Enter".into()],
        Press::Back => vec!["Esc".into()],
        Press::Prev => vec!["Q".into()],
        // вкладок две: на клавиатуре хватает одной клавиши
        Press::Next => vec![],
        Press::Nav(arrows) => arrows.chars().map(String::from).collect(),
    };
    for n in names {
        key(p, n, it.scale, it.down, it.odd);
    }
}

fn draw_pad(p: &mut ChildSpawnerCommands, it: &Cue) {
    let (k, white) = (it.scale, Color::WHITE);
    let lit = if it.odd { T_RED } else { T_ORANGE };
    let at = |x: f32, y: f32, w: f32, h: f32| Node { position_type: PositionType::Absolute, left: Val::Px(x * k), top: Val::Px(y * k), width: Val::Px(w * k), height: Val::Px(h * k), ..default() };
    let holder = |w: f32, h: f32, m: f32| Node { width: Val::Px(w * k), height: Val::Px(h * k), margin: UiRect::vertical(Val::Px(m * k)), flex_shrink: 0.0, ..default() };
    let round = |face: Color, side: Color| Cap { width: 31.0, height: 35.0, radius: 16.0, lip: 4.0, face, side };
    let (cap, letter) = match it.press {
        Press::Do(Ctl::Hit) if it.odd => (round(c(0x7c, 0xc3, 0xdd), c(0x3a, 0x7f, 0x9b)), "X"),
        Press::Do(Ctl::Slide) => (round(c(0xff, 0x7a, 0x63), c(0xa9, 0x3a, 0x26)), "B"),
        Press::Do(Ctl::Action | Ctl::Jump | Ctl::Hit | Ctl::Hop) | Press::Ok => (round(c(0x6c, 0xc2, 0x4a), c(0x3f, 0x7d, 0x28)), "A"),
        Press::Do(Ctl::Alt | Ctl::Duck | Ctl::Reload | Ctl::Take) => (round(c(0x7c, 0xc3, 0xdd), c(0x3a, 0x7f, 0x9b)), "X"),
        Press::Do(Ctl::Gestures) | Press::Prev => (Cap { radius: 9.0, ..round(c(0xd9, 0xd6, 0xc8), c(0x7d, 0x80, 0x79)) }, "LB"),
        Press::Gas => (Cap { radius: 9.0, ..round(c(0xd9, 0xd6, 0xc8), c(0x7d, 0x80, 0x79)) }, "RT"),
        Press::Do(Ctl::Fire | Ctl::Scope) => {
            let rt = (it.press == Press::Do(Ctl::Fire)) != it.odd;
            (Cap { radius: 9.0, ..round(c(0xd9, 0xd6, 0xc8), c(0x7d, 0x80, 0x79)) }, if rt { "RT" } else { "LT" })
        }
        Press::Brake => (Cap { radius: 9.0, ..round(c(0xd9, 0xd6, 0xc8), c(0x7d, 0x80, 0x79)) }, "LT"),
        Press::Do(Ctl::Swap | Ctl::Main | Ctl::Side) | Press::Next => (Cap { radius: 9.0, ..round(c(0xd9, 0xd6, 0xc8), c(0x7d, 0x80, 0x79)) }, "RB"),
        Press::Do(Ctl::Knife) => (round(c(0xd9, 0xd6, 0xc8), c(0x7d, 0x80, 0x79)), "R"),
        // левый стик нажать
        Press::Do(Ctl::Run) => (round(c(0xd9, 0xd6, 0xc8), c(0x7d, 0x80, 0x79)), "L"),
        Press::Do(Ctl::View) => (round(c(0xf5, 0xc5, 0x3d), c(0xa8, 0x7c, 0x17)), "Y"),
        Press::Back => (round(c(0xff, 0x7a, 0x63), c(0xa9, 0x3a, 0x26)), "B"),
        Press::Pause => (round(c(0xd9, 0xd6, 0xc8), c(0x7d, 0x80, 0x79)), ""),
        Press::Do(ctl) => {
            // стик и стрелки вокруг него: куда толкать
            p.spawn(holder(44.0, 44.0, -4.0)).with_children(|p| {
                for (dir, turn, x, y) in [(Ctl::Up, 0.0, 14.0, -3.5), (Ctl::Right, 90.0, 31.5, 14.0), (Ctl::Down, 180.0, 14.0, 31.5), (Ctl::Left, 270.0, -3.5, 14.0)] {
                    if ctl == dir || matches!(ctl, Ctl::Move | Ctl::Look) {
                        p.spawn((Ico(Icon::Arrow, lit), at(x, y, 16.0, 16.0), UiTransform::from_rotation(Rot2::degrees(turn))));
                    }
                }
                p.spawn((Ico(Icon::Stick, white), at(8.0, 8.0, 29.0, 29.0), UiTransform::from_rotation(Rot2::degrees(if it.odd { 180.0 } else { 0.0 }))));
                if ctl == Ctl::Look {
                    // правый стик
                    p.spawn(Node { align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..at(8.0, 8.0, 29.0, 29.0) }).with_child((Text::new("R"), display(13.0 * k), TextColor(white)));
                }
            });
            return;
        }
        Press::Nav(arrows) => {
            p.spawn(holder(40.0, 40.0, -3.0)).with_children(|p| {
                p.spawn((Ico(Icon::Dpad, white), at(0.0, 0.0, 40.0, 40.0)));
                for (dir, node) in [('↑', at(15.4, 3.4, 9.2, 9.6)), ('↓', at(15.4, 25.0, 9.2, 9.6)), ('←', at(4.4, 14.4, 9.6, 9.2)), ('→', at(26.0, 14.4, 9.6, 9.2))] {
                    if arrows.contains(dir) {
                        p.spawn((node, BackgroundColor(lit)));
                    }
                }
            });
            return;
        }
    };
    // курок прицела гипноз не трогает: меняются только кнопки мыши
    let ring = Outline::new(Val::Px(2.5 * k), Val::Px(k), if it.odd && it.press != Press::Do(Ctl::Scope) { T_RED } else { Color::NONE });
    p.spawn((cap.side(k, it.down), ring)).with_children(|p| {
        p.spawn(cap.face(k)).with_children(|p| match letter {
            "" => {
                p.spawn(ico(Icon::Menu, 13.0 * k, INK));
            }
            l => {
                p.spawn((Text::new(l), display(16.0 * k), TextColor(INK)));
            }
        });
    });
}

/// Объёмная кнопка: светлая крышка на цветной боковине, контур и жёсткая тень тушью. Размеры — в пикселях раскладки.
struct Cap {
    width: f32,
    height: f32,
    radius: f32,
    /// Высота видимой боковины.
    lip: f32,
    face: Color,
    side: Color,
}

const KEY_CAP: Cap = Cap { width: 28.0, height: 32.0, radius: 7.0, lip: 5.0, face: KEY, side: c(0xb0, 0x8a, 0x55) };

impl Cap {
    /// Нажатая опускается на боковину и теряет тень, место занимает то же.
    fn side(&self, k: f32, down: bool) -> (Node, BackgroundColor, BorderColor, BoxShadow) {
        let sunk = if down { self.lip - 1.0 } else { 0.0 };
        let node = Node {
            min_width: Val::Px(self.width * k),
            height: Val::Px((self.height - sunk) * k),
            margin: UiRect::top(Val::Px(sunk * k)),
            padding: UiRect::bottom(Val::Px((self.lip - sunk) * k)),
            border: UiRect::all(Val::Px(2.0 * k)),
            border_radius: BorderRadius::all(Val::Px(self.radius * k)),
            flex_shrink: 0.0,
            ..default()
        };
        let drop = Val::Px(2.0 * k);
        (node, BackgroundColor(self.side), BorderColor::all(INK), BoxShadow::new(if down { Color::NONE } else { INK }, drop, drop, Val::ZERO, Val::ZERO))
    }

    /// Крышка с бликом по верхнему краю.
    fn face(&self, k: f32) -> (Node, BackgroundColor, BorderColor) {
        let node = Node {
            flex_grow: 1.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::top(Val::Px(1.5 * k)),
            border_radius: BorderRadius::all(Val::Px((self.radius - 2.0) * k)),
            ..default()
        };
        (node, BackgroundColor(self.face), BorderColor::all(Color::WHITE.with_alpha(0.75)))
    }
}

/// Клавиша клавиатуры.
pub fn key(p: &mut ChildSpawnerCommands, label: String, k: f32, down: bool, odd: bool) {
    p.spawn(KEY_CAP.side(k, down)).with_children(|p| {
        let (mut node, _, blick) = KEY_CAP.face(k);
        node.padding = UiRect::horizontal(Val::Px(6.0 * k));
        p.spawn((node, BackgroundColor(if odd { c(0xff, 0xb3, 0xa2) } else if down { T_GOLD } else { KEY }), blick))
            .with_child((Text::new(label), TextFont { weight: FontWeight(800), ..font(15.0 * k) }, TextColor(if odd { STAMP } else { INK })));
    });
}

/// Строка подсказок на плакате: «[клавиша] что делает  [клавиша] что делает».
pub fn hints(p: &mut ChildSpawnerCommands, items: &[(Press, &str)]) {
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, justify_content: JustifyContent::Center, row_gap: Val::Px(6.0), ..hbox(6.0) }).with_children(|p| {
        for (press, what) in items {
            p.spawn(cue(*press));
            p.spawn((text(*what, SMALL, PANEL_DIM), Node { margin: UiRect::right(Val::Px(10.0)), ..default() }));
        }
    });
}

/// Подсветка выбранной строки (мазок кисти) и наведённых кнопок. Меняет только то, что поменялось.
pub fn paint_rows(
    sel: Res<Sel>,
    mut brushes: Query<(&RowBrush, &mut Visibility)>,
    mut arrows: Query<(&RowArrow, &mut Visibility), Without<RowBrush>>,
    mut shadows: Query<(&RowText, &mut TextShadow)>,
    mut texts: Query<(&RowText, &mut TextColor)>,
    mut hot: Query<(&Hot, &RelativeCursorPosition, &mut Outline, Option<&Children>), (Without<OwnLook>, Without<RowText>)>,
    mut brush: Query<&mut ImageNode, (With<Brush>, Without<RowText>)>,
    mut row_icons: Query<(&RowText, &mut ImageNode), Without<Brush>>,
) {
    // На оранжевом мазке текст и значки печатаются тушью.
    let lit_brush = brushes.iter().any(|(b, _)| b.0 == sel.0);
    let on_brush = |row: usize| row == sel.0 && lit_brush;
    for (t, mut img) in &mut row_icons {
        let col = if on_brush(t.0) { INK } else { t.1 };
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
    for (t, mut c) in &mut texts {
        c.set_if_neq(TextColor(if on_brush(t.0) { INK } else { t.1 }));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_rounds_up_but_the_ring_moves_within_a_second() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        world.run_system_once(|mut commands: Commands| hud_countdown(&mut commands, (), "Роль", "Подсказка")).unwrap();
        let mut root = world.query_filtered::<&Visibility, With<CountdownRoot>>();
        assert_eq!(*root.single(&world).unwrap(), Visibility::Hidden);
        for left in [5.75, 5.25] {
            world.run_system_once(move |mut hud: HudCountdown| hud.show(Some((left, 12.)))).unwrap();
            assert_eq!(*root.single(&world).unwrap(), Visibility::Inherited);
            assert_eq!(world.query_filtered::<&Text, With<CountdownSeconds>>().single(&world).unwrap().0, "6");
            let ring = world.query::<&BorderGradient>().single(&world).unwrap();
            let Gradient::Conic(arc) = &ring.0[0] else { panic!() };
            assert_eq!(arc.stops[1].angle, Some(std::f32::consts::TAU * (left / 12.)));
            assert_eq!(arc.stops[1].angle, arc.stops[2].angle);
        }
        world.run_system_once(|mut hud: HudCountdown| hud.show(None)).unwrap();
        assert_eq!(*root.single(&world).unwrap(), Visibility::Hidden);
    }

    fn cue_app() -> App {
        let mut app = App::new();
        app.init_resource::<Device>()
            .init_resource::<Settings>()
            .init_resource::<Assets<Image>>()
            .add_systems(Startup, install_mouse)
            .add_systems(Update, dress_cues);
        app
    }

    #[test]
    fn mouse_fill_never_changes_outline() {
        let idle = mouse_image(KEY).data.unwrap();
        let paper = KEY.to_srgba().to_u8_array();
        for color in [T_ORANGE, T_RED, T_GOLD] {
            let lit = mouse_image(color).data.unwrap();
            assert_ne!(idle, lit);
            for (before, after) in idle.chunks_exact(4).zip(lit.chunks_exact(4)) {
                if before != after {
                    assert_eq!(before, paper);
                    assert_eq!(after, color.to_srgba().to_u8_array());
                }
            }
        }
    }

    #[test]
    fn mouse_tracks_button_and_binding() {
        let mut app = cue_app();
        let e = app.world_mut().spawn(cue(Press::Do(Ctl::Fire))).id();
        let icon = |app: &mut App| {
            app.update();
            let world = app.world();
            let child = world.get::<Children>(e).unwrap()[0];
            let img = world.get::<ImageNode>(child).unwrap();
            (img.flip_x, img.image == world.resource::<MouseIcons>().down)
        };
        assert_eq!(icon(&mut app), (false, false));
        app.world_mut().get_mut::<Cue>(e).unwrap().down = true;
        assert_eq!(icon(&mut app), (false, true));
        app.world_mut().get_mut::<Cue>(e).unwrap().press = Press::Do(Ctl::Scope);
        assert_eq!(icon(&mut app), (true, true));
        app.world_mut().resource_mut::<Settings>().keys.swap(Bind::Fire as usize, Bind::Aim as usize);
        assert_eq!(icon(&mut app), (false, true));
    }

    /// Подсказка перерисовывается сама: сменили клавишу в настройках, взяли геймпад.
    #[test]
    fn cue_follows_settings_and_device() {
        let mut app = cue_app();
        let e = app.world_mut().spawn(cue(Press::Do(Ctl::Jump))).id();
        let labels = |app: &mut App| -> Vec<String> {
            app.update();
            app.world_mut().query::<&Text>().iter(app.world()).map(|t| t.0.clone()).collect()
        };
        assert_eq!(labels(&mut app), ["W", "Пробел"]);
        app.world_mut().resource_mut::<Settings>().keys[Bind::Action as usize][0] = Some(crate::settings::Button::Key(KeyCode::KeyE));
        assert_eq!(labels(&mut app), ["W", "E"]);
        *app.world_mut().resource_mut::<Device>() = Device::Pad;
        assert_eq!(labels(&mut app), ["A"]);
        assert_eq!(app.world().get::<Children>(e).unwrap().len(), 1);
    }
}
