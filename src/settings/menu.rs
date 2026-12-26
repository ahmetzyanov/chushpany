//! Левая колонка — разделы, правая — одна страница. Ввод не уходит под модальное окно.
use super::Button;
use super::options::SECTIONS;
use super::*;
use bevy::input::{
    keyboard::{Key, KeyboardInput},
    mouse::MouseWheel,
};
use bevy::ui::RelativeCursorPosition;

const TAB: usize = 100;
const FIRST: usize = TAB + SECTIONS.len();
const BODY: f32 = 360.;
const RESET: usize = 2;
const DRAG: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Entry {
    Option(Opt),
    Key(Bind),
    Test,
    Code,
    Copy,
    Prev,
    Next,
    Section,
    All,
    Done,
}
#[derive(Clone, PartialEq, Debug, Default)]
enum Edit {
    #[default]
    Idle,
    Bind(Bind, usize),
    Conflict(Bind, usize, Button, Bind),
    Number(Opt, String),
    Code(String),
    Reset,
}
#[derive(Resource, Default)]
pub struct SettingsUi {
    pub open: bool,
    prev: usize,
    group: usize,
    page: usize,
    col: usize,
    edit: Edit,
    drag: Option<Opt>,
    drawn: Option<(usize, usize, usize, usize, Edit)>,
}
#[derive(Component)]
pub struct SettingsRoot;
#[derive(Component)]
pub struct Slider(Opt);

pub fn open_settings(_: &mut Commands, ui: &mut SettingsUi, sel: &mut Sel) {
    *ui = SettingsUi { open: true, prev: sel.0, ..default() };
    sel.0 = FIRST;
}

fn page_entries(ui: &SettingsUi) -> (Vec<Entry>, usize) {
    let rows = entries(ui.group);
    // Разделяем экран и частоту кадров, общие клавиши и стрельбу.
    let count = match ui.group {
        0 | 1 => 9,
        2 => 11,
        _ => 10,
    };
    let pages = rows.len().div_ceil(count);
    let mut page = rows.into_iter().skip(ui.page * count).take(count).collect::<Vec<_>>();
    match ui.group {
        3 => page.extend([Entry::Copy, Entry::Code]),
        4 => page.push(Entry::Test),
        _ => {}
    }
    if pages > 1 {
        page.extend([Entry::Prev, Entry::Next]);
    }
    page.extend([Entry::Section, Entry::All, Entry::Done]);
    (page, pages)
}

fn entries(group: usize) -> Vec<Entry> {
    let mut rows = Vec::new();
    if group == 1 {
        rows.extend(Bind::ALL.map(Entry::Key));
    }
    for &k in Opt::ALL {
        if k.spec().group != group || cfg!(target_arch = "wasm32") && matches!(k, Opt::Sync | Opt::Window | Opt::Resolution) {
            continue;
        }
        rows.push(Entry::Option(k));
    }
    rows
}

fn preview(p: &mut ChildSpawnerCommands, s: &Settings, assets: &reticle::Reticles, ld: &mut crate::art::ArtLoader) {
    let back = s.val(Opt::Backdrop);
    let mut frame = p.spawn((
        Node {
            width: Val::Px(236.),
            height: Val::Px(92.),
            align_self: AlignSelf::Center,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(3.)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(if back == 0 { PAPER } else { T_NIGHT }),
        BorderColor::all(PANEL_KEY),
    ));
    frame.with_children(|p| {
        if back == 2 {
            let map = ld.map("roof");
            ld.hurry("maps/roof.webp");
            p.spawn((
                ImageNode::new(map).with_mode(NodeImageMode::Stretch),
                Node { position_type: PositionType::Absolute, width: Val::Percent(100.), height: Val::Percent(100.), ..default() },
            ));
        }
        p.spawn((
            ImageNode::new(assets.cross.clone()).with_color(Color::WHITE.with_alpha(s.factor(Opt::Opacity))),
            Node { width: Val::Px(112.), height: Val::Px(112.), flex_shrink: 0., ..default() },
        ));
        for (i, h) in assets.marks.iter().enumerate() {
            p.spawn((
                ImageNode::new(h.clone()),
                Node { position_type: PositionType::Absolute, width: Val::Px(38.), height: Val::Px(38.), left: Val::Px(12. + 168. * i as f32), ..default() },
            ));
        }
    });
}

fn option(p: &mut ChildSpawnerCommands, row: usize, s: &Settings, k: Opt, edit: &Edit) {
    let d = k.spec();
    let v = s.val(k);
    if d.names == options::YES {
        toggle(p, row, v != 0);
        return;
    }
    if let Edit::Number(key, value) = edit
        && k == *key
    {
        p.spawn((chip(PANEL_KEY, INK), Hot(usize::MAX, Act::Ok), OwnLook)).with_child(text(format!("{value}_"), 18., INK));
        p.spawn((cue_big(Press::Ok, 0.85), Hot(usize::MAX, Act::Ok), OwnLook));
        p.spawn((cue_big(Press::Back, 0.85), Hot(usize::MAX, Act::Back), OwnLook));
        return;
    }
    control_arrow(p, row, false);
    if d.names.is_empty() {
        let progress = (v - d.min) as f32 / (d.max - d.min) as f32;
        slider(p, 184., progress, (Hot(row, Act::Pick(DRAG)), Slider(k)));
        let suffix = match k {
            Opt::Fov | Opt::CarFov => "°",
            Opt::Red | Opt::Green | Opt::Blue | Opt::Size | Opt::Width | Opt::Gap | Opt::Dot | Opt::Outline => "",
            _ => "%",
        };
        control_value(p, row, &format!("{v}{suffix}"), 64.);
    } else {
        if k == Opt::Palette {
            let [r, g, b] = [Opt::Red, Opt::Green, Opt::Blue].map(|key| s.val(key) as u8);
            p.spawn(swatch(Color::srgb_u8(r, g, b)));
        }
        control_value(p, row, d.names[v as usize], if k == Opt::Palette { 172. } else { 192. });
    }
    control_arrow(p, row, true);
}

fn settings_row(p: &mut ChildSpawnerCommands, row: usize, entry: Entry, height: f32, ui: &SettingsUi, s: &Settings, selected: bool) {
    let (label, changed, action) = match entry {
        Entry::Option(k) => {
            let d = k.spec();
            (d.label, s.val(k) != d.initial, if d.names == options::YES { Act::Ok } else { Act::Select })
        }
        Entry::Key(b) => (b.label(), s.keys[b as usize] != DEFAULT_KEYS[b as usize], Act::Select),
        _ => return,
    };
    p.spawn(control_row(row, height, action)).with_children(|p| {
        p.spawn((text(label, 18., CHALK), RowText(row, CHALK)));
        p.spawn(grow());
        match entry {
            Entry::Key(b) => {
                for col in 0..2 {
                    let key = if matches!(ui.edit,Edit::Bind(a,c) if a==b && c==col) { "Нажми…" } else { s.keys[b as usize][col].map(Button::label).unwrap_or("—") };
                    key_slot(p, key, selected && ui.col == col, Hot(row, Act::Pick(col)));
                }
            }
            Entry::Option(k) => option(p, row, s, k, &ui.edit),
            _ => unreachable!(),
        }
        let mut reset = p.spawn(Node { width: Val::Px(32.), height: Val::Px(32.), justify_content: JustifyContent::Center, ..hbox(0.) });
        if changed {
            reset.insert((Hot(row, Act::Pick(RESET)), OwnLook)).with_child(ico(Icon::Undo, 22., Color::WHITE));
        }
    });
}

fn dialog(p: &mut ChildSpawnerCommands, edit: &Edit) {
    let (label, action) = match edit {
        Edit::Reset => ("Сбросить все настройки?".to_owned(), "Сбросить"),
        Edit::Conflict(_, _, button, old) => (format!("{} уже занята — «{}»", button.label(), old.label()), "Перенести"),
        Edit::Code(_) => ("Код прицела".to_owned(), "Загрузить"),
        _ => return,
    };
    p.spawn((root_center(), Modal(31), GlobalZIndex(31), BackgroundColor(Color::BLACK.with_alpha(0.68)))).with_children(|p| {
        p.spawn(panel(620.)).with_children(|p| {
            p.spawn(title(label, 28.));
            if let Edit::Code(value) = edit {
                p.spawn(chip(PANEL_KEY, INK)).with_child(text(format!("{value}_"), 19., INK));
            }
            p.spawn(rule());
            p.spawn(Node { justify_content: JustifyContent::SpaceAround, ..hbox(16.) }).with_children(|p| {
                for (label, press, act) in [("Отмена", Press::Back, Act::Back), (action, Press::Ok, Act::Ok)] {
                    p.spawn((hbox(12.), Hot(usize::MAX, act))).with_children(|p| {
                        p.spawn(cue(press));
                        p.spawn(big(label, 20., PAPER));
                    });
                }
            });
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn draw(commands: &mut Commands, ui: &SettingsUi, sel: usize, s: &Settings, rows: &[Entry], pages: usize, assets: &reticle::Reticles, ld: &mut crate::art::ArtLoader) {
    let id = |entry| FIRST + rows.iter().position(|&e| e == entry).unwrap();
    let count = rows.iter().take_while(|e| matches!(e, Entry::Option(_) | Entry::Key(_))).count();
    let icons = [Icon::Full, Icon::Gear, Icon::Eye, Icon::Duel, Icon::Audio, Icon::Menu, Icon::Play, Icon::Heart];
    commands.spawn((root_center(), SettingsRoot, Modal(30), GlobalZIndex(30), BackgroundColor(Color::BLACK.with_alpha(0.65)))).with_children(|p| {
        p.spawn(panel(996.)).with_children(|p| {
            p.spawn(Node { height: Val::Px(56.), ..hbox(12.) }).with_children(|p| {
                p.spawn(title("Настройки", 40.));
                p.spawn(grow());
                if pages > 1 {
                    let headings: &[&str] = match ui.group {
                        0 => &["Экран и качество", "Частота и яркость"],
                        1 => &["Основные клавиши", "Стрельба", "Режимы и геймпад"],
                        3 => &["Форма и цвет", "Метки и поведение"],
                        _ => &[],
                    };
                    if let Some(heading) = headings.get(ui.page) {
                        p.spawn(big(*heading, 18., PANEL_DIM));
                    }
                    for (entry, icon) in [(Entry::Prev, Icon::Back), (Entry::Next, Icon::Next)] {
                        let row = id(entry);
                        p.spawn(control_row(row, 32., Act::Ok)).with_child((ico(icon, 18., T_GOLD), RowText(row, T_GOLD)));
                        if entry == Entry::Prev {
                            p.spawn(big(format!("{} / {pages}", ui.page + 1), 18., CHALK));
                        }
                    }
                }
                if ui.group == 4 {
                    poster_action(p, id(Entry::Test), Some(Icon::Audio), "Проверить звук", PAPER);
                }
            });
            p.spawn(rule());
            p.spawn(Node { height: Val::Px(BODY), align_items: AlignItems::Stretch, ..hbox(16.) }).with_children(|p| {
                p.spawn(Node { width: Val::Px(260.), flex_direction: FlexDirection::Column, ..default() }).with_children(|p| {
                    for (i, name) in SECTIONS.iter().enumerate() {
                        section_row(p, TAB + i, icons[i], name, i == ui.group, if ui.group == 3 { 32. } else { 44. });
                    }
                    if ui.group == 3 {
                        p.spawn(grow());
                        preview(p, s, assets, ld);
                    }
                });
                p.spawn((Node { width: Val::Px(2.), ..default() }, BackgroundColor(PANEL_LINE)));
                p.spawn(Node { width: Val::Px(638.), flex_direction: FlexDirection::Column, ..default() }).with_children(|p| {
                    for (i, &entry) in rows[..count].iter().enumerate() {
                        settings_row(p, FIRST + i, entry, (BODY / count as f32).min(52.), ui, s, sel == FIRST + i);
                    }
                });
            });
            p.spawn(rule());
            p.spawn(hbox(12.)).with_children(|p| {
                poster_action(p, id(Entry::Section), None, "Сброс раздела", PANEL_DIM);
                poster_action(p, id(Entry::All), None, "Сбросить всё", PANEL_DIM);
                if ui.group == 3 {
                    poster_action(p, id(Entry::Copy), Some(Icon::Copy), "Копировать", PAPER);
                    poster_action(p, id(Entry::Code), None, "Ввести код", PAPER);
                }
                p.spawn(grow());
                primary_row(p, id(Entry::Done), "Готово");
            });
        });
        dialog(p, &ui.edit);
    });
}

fn assign(s: &mut Settings, b: Bind, col: usize, key: Button) {
    for slot in s.keys.iter_mut().flatten() {
        if *slot == Some(key) {
            *slot = None;
        }
    }
    s.keys[b as usize][col] = Some(key);
}

#[allow(clippy::too_many_arguments)]
pub fn settings_update(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut typed: MessageReader<KeyboardInput>,
    mut wheel: MessageReader<MouseWheel>,
    input: Res<MenuInput>,
    mut ui: ResMut<SettingsUi>,
    mut sel: ResMut<Sel>,
    mut s: ResMut<Settings>,
    roots: Query<Entity, With<SettingsRoot>>,
    sliders: Query<(&Slider, &RelativeCursorPosition)>,
    mut sfx: MessageWriter<Sfx>,
    assets: Res<reticle::Reticles>,
    mut ld: ResMut<crate::art::ArtLoader>,
) {
    if !ui.open {
        typed.clear();
        wheel.clear();
        return;
    }
    let chars: String = typed
        .read()
        .filter(|e| e.state.is_pressed())
        .filter_map(|e| match &e.logical_key {
            Key::Character(c) => Some(c.as_str()),
            _ => None,
        })
        .collect();
    let scroll = wheel.read().map(|m| m.y).sum::<f32>();
    let (page, pages) = page_entries(&ui);
    let mut redraw = ui.drawn.is_none();
    if ui.drawn.is_some() {
        let back = keys.just_pressed(KeyCode::Escape) || input.back && !keys.just_pressed(KeyCode::Backspace);
        let enter = keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) || input.click || (input.confirm && chars.is_empty());
        let clear = keys.just_pressed(KeyCode::Backspace);
        let edit = std::mem::take(&mut ui.edit);
        if back && edit != Edit::Idle {
            // Отмена сохраняет старое значение.
        } else {
            match edit {
                Edit::Bind(b, c) => {
                    let key = keys
                        .get_just_pressed()
                        .copied()
                        .find(|k| KEY_NAMES.iter().any(|(a, _)| a == k))
                        .map(Button::Key)
                        .or_else(|| mouse.get_just_pressed().copied().find(|m| !matches!(m, MouseButton::Other(_))).map(Button::Mouse));
                    if clear {
                        s.keys[b as usize][c] = None;
                    } else if let Some(key) = key {
                        if let Some(old) = Bind::ALL.into_iter().find(|&a| a != b && s.keys[a as usize].contains(&Some(key))) {
                            ui.edit = Edit::Conflict(b, c, key, old);
                        } else {
                            assign(&mut s, b, c, key);
                        }
                    } else {
                        ui.edit = Edit::Bind(b, c);
                    }
                }
                Edit::Conflict(b, c, k, old) => {
                    if input.confirm {
                        assign(&mut s, b, c, k)
                    } else {
                        ui.edit = Edit::Conflict(b, c, k, old)
                    }
                }
                Edit::Reset => {
                    if input.confirm {
                        for group in 0..SECTIONS.len() {
                            s.reset_group(group);
                        }
                    } else {
                        ui.edit = Edit::Reset
                    }
                }
                Edit::Number(k, mut value) => {
                    if clear {
                        value.pop();
                    }
                    value.extend(chars.chars().filter(char::is_ascii_digit).take(3usize.saturating_sub(value.len())));
                    if enter {
                        if let Ok(v) = value.parse() {
                            s.change(k, v);
                        }
                    } else {
                        ui.edit = Edit::Number(k, value);
                    }
                }
                Edit::Code(mut value) => {
                    if clear {
                        value.pop();
                    }
                    value.extend(chars.chars().filter(char::is_ascii_hexdigit).take(super::options::CODE_LENGTH.saturating_sub(value.len())));
                    let slot = s.val(Opt::Slot) as usize;
                    if !enter || !s.import(slot, &value) {
                        if enter {
                            sfx.write(Sfx::Fail);
                        }
                        ui.edit = Edit::Code(value);
                    }
                }
                Edit::Idle => {
                    let end = FIRST + page.len();
                    if !(TAB..end).contains(&sel.0) {
                        sel.0 = FIRST;
                    }
                    if keys.just_pressed(KeyCode::Tab) {
                        sel.0 = if sel.0 < FIRST { FIRST } else { TAB + ui.group };
                    }
                    if input.up {
                        sel.0 = if sel.0 == TAB { end - 1 } else { sel.0 - 1 };
                    }
                    if input.down {
                        sel.0 = if sel.0 + 1 == end { TAB } else { sel.0 + 1 };
                    }
                    let entry = page.get(sel.0.wrapping_sub(FIRST)).copied();
                    let d = input.right as i32 - input.left as i32;
                    let reset = input.pick == Some(RESET) || keys.just_pressed(KeyCode::Delete);
                    if !mouse.pressed(MouseButton::Left) {
                        ui.drag = None;
                    }
                    if input.pick == Some(DRAG)
                        && let Some(Entry::Option(k)) = entry
                    {
                        ui.drag = Some(k);
                    }
                    if input.back || input.confirm && entry == Some(Entry::Done) {
                        ui.open = false;
                        sel.0 = ui.prev;
                    } else if pages > 1 && (scroll != 0. || input.confirm && matches!(entry, Some(Entry::Prev | Entry::Next))) {
                        let prev = if scroll != 0. { scroll > 0. } else { entry == Some(Entry::Prev) };
                        ui.page = (ui.page + if prev { pages - 1 } else { 1 }) % pages;
                        sel.0 = FIRST;
                        ui.drag = None;
                    } else if let Some(k) = ui.drag {
                        if let Some((index, x)) = page.iter().position(|e| *e == Entry::Option(k)).zip(sliders.iter().find(|(a, _)| a.0 == k).and_then(|(_, r)| r.normalized)) {
                            sel.0 = FIRST + index;
                            let spec = k.spec();
                            let n = spec.min + ((x.x + 0.5).clamp(0., 1.) * (spec.max - spec.min) as f32).round() as i32;
                            if s.val(k) != n {
                                s.change(k, n);
                            }
                        }
                    } else if sel.0 < FIRST && (input.confirm || input.right) {
                        ui.group = sel.0 - TAB;
                        ui.page = 0;
                        sel.0 = FIRST;
                    } else if let Some(e) = entry {
                        match e {
                            Entry::Option(k) => {
                                let spec = k.spec();
                                if reset {
                                    s.change(k, spec.initial);
                                } else if input.confirm && spec.names.is_empty() {
                                    ui.edit = Edit::Number(k, String::new());
                                } else if d != 0 || input.confirm {
                                    let n = s.val(k) + if d == 0 { 1 } else { d * spec.step };
                                    s.change(k, if spec.names.is_empty() { n } else { n.rem_euclid(spec.max + 1) });
                                }
                            }
                            Entry::Key(b) => {
                                if d != 0 {
                                    ui.col = (d > 0) as usize;
                                }
                                if reset {
                                    s.keys[b as usize] = [None; 2];
                                    for (col, button) in DEFAULT_KEYS[b as usize].into_iter().enumerate() {
                                        if let Some(key) = button {
                                            assign(&mut s, b, col, key);
                                        }
                                    }
                                } else if input.confirm || input.pick.is_some() {
                                    ui.col = input.pick.unwrap_or(ui.col).min(1);
                                    ui.edit = Edit::Bind(b, ui.col);
                                }
                            }
                            Entry::Section if input.confirm => s.reset_group(ui.group),
                            Entry::All if input.confirm => ui.edit = Edit::Reset,
                            Entry::Copy if input.confirm => {
                                crate::net::ws::copy(&s.code(s.val(Opt::Slot) as usize));
                            }
                            Entry::Code if input.confirm => ui.edit = Edit::Code(String::new()),
                            Entry::Test if input.confirm => {
                                sfx.write(Sfx::Shot(crate::common::Weapon::Pistol));
                                sfx.write(Sfx::Patter);
                                sfx.write(Sfx::Hit);
                            }
                            _ => {}
                        }
                    }
                    if input.confirm || d != 0 || input.up || input.down {
                        sfx.write(Sfx::Click);
                    }
                }
            }
        }
    }
    let state = (ui.group, ui.page, sel.0, ui.col, ui.edit.clone());
    redraw |= assets.is_changed() || s.is_changed() || ui.drawn.as_ref() != Some(&state) || !ui.open;
    if !redraw {
        return;
    }
    for e in &roots {
        commands.entity(e).despawn();
    }
    if !ui.open {
        return;
    }
    let (page, pages) = page_entries(&ui);
    draw(&mut commands, &ui, sel.0, &s, &page, pages, &assets, &mut ld);
    ui.drawn = Some(state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_volume_keeps_capture_outside_track_and_stops_on_release() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_message::<KeyboardInput>()
            .add_message::<MouseWheel>()
            .add_message::<Sfx>()
            .init_resource::<reticle::Reticles>()
            .init_resource::<Settings>()
            .init_resource::<MenuInput>()
            .insert_resource(crate::art::ArtLoader::new(&Assets::<Image>::default()))
            .insert_resource(Sel(FIRST))
            .insert_resource(SettingsUi { open: true, group: 4, ..default() })
            .add_systems(Update, settings_update);
        app.update();
        let mut frame = |x: f32, press: bool, held: bool| {
            let world = app.world_mut();
            for (slider, mut cursor) in world.query::<(&Slider, &mut RelativeCursorPosition)>().iter_mut(world) {
                if slider.0 == Opt::Volume {
                    cursor.normalized = Some(Vec2::new(x, 0.));
                }
            }
            if held && !press {
                // При перетаскивании курсор может попасть на соседнюю строку.
                world.resource_mut::<Sel>().0 = FIRST + 1;
            }
            world.resource_mut::<MenuInput>().pick = press.then_some(DRAG);
            let mut buttons = world.resource_mut::<ButtonInput<MouseButton>>();
            if press {
                buttons.press(MouseButton::Left);
            }
            if !held {
                buttons.release(MouseButton::Left);
            }
            app.update();
            assert_eq!(app.world().resource::<Sel>().0, FIRST);
            app.world().resource::<Settings>().val(Opt::Volume)
        };
        assert_eq!(frame(-0.25, true, true), 25);
        assert_eq!(frame(0.20, false, true), 70);
        assert_eq!(frame(1.20, false, true), 100);
        assert_eq!(frame(-1.20, false, true), 0);
        assert_eq!(frame(0.10, false, false), 0);
    }

    #[test]
    fn pages_cover_each_setting_once_and_keep_related_actions_together() {
        for group in 0..SECTIONS.len() {
            let mut ui = SettingsUi { group, ..default() };
            let pages = page_entries(&ui).1;
            let mut seen = Vec::new();
            for page in 0..pages {
                ui.page = page;
                let (rows, _) = page_entries(&ui);
                assert!(rows.ends_with(&[Entry::Section, Entry::All, Entry::Done]));
                assert_eq!(rows.contains(&Entry::Prev) && rows.contains(&Entry::Next), pages > 1);
                assert_eq!(rows.contains(&Entry::Copy) && rows.contains(&Entry::Code), group == 3);
                assert_eq!(rows.contains(&Entry::Test), group == 4);
                let controls = rows.into_iter().take_while(|e| matches!(e, Entry::Key(_) | Entry::Option(_))).collect::<Vec<_>>();
                assert!((1..=11).contains(&controls.len()));
                seen.extend(controls);
            }
            assert_eq!(seen, entries(group));
            if matches!(group, 2 | 4) {
                assert_eq!(pages, 1);
            }
        }
    }

    #[test]
    fn interface_only_has_requested_controls() {
        assert_eq!(entries(5), [Opt::Fps, Opt::Ping, Opt::Scale].map(Entry::Option));
    }
}
