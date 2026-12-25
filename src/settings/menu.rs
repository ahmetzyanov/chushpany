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
const PAGE: usize = 9;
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
    let pages = rows.len().div_ceil(PAGE);
    let mut page = rows.into_iter().skip(ui.page * PAGE).take(PAGE).collect::<Vec<_>>();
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
    if group == 3 {
        rows.extend([Entry::Copy, Entry::Code]);
    }
    if group == 4 {
        rows.push(Entry::Test)
    }
    rows
}

fn pill(p: &mut ChildSpawnerCommands, row: usize, act: Act, label: &str, w: f32, selected: bool) {
    let ink = if selected { INK } else { CHALK };
    p.spawn((
        Node { width: Val::Px(w), height: Val::Px(29.), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
        Hot(row, act),
        OwnLook,
        BackgroundColor(if selected { T_GOLD } else { T_TEAL }),
    ))
    .with_child(text(label, 15., ink));
}

fn hint(ui: &SettingsUi, s: &Settings, entry: Option<Entry>) -> String {
    match &ui.edit {
        Edit::Reset => "Сбросить все разделы?  Enter — да    Esc — отмена".into(),
        Edit::Bind(..) => "Нажми клавишу или кнопку мыши. Backspace — очистить, Esc — отмена.".into(),
        Edit::Conflict(_, _, key, old) => format!("{} занята («{}»). Перенести?  Enter — да    Esc — нет", key.label(), old.label()),
        Edit::Number(k, value) => format!("{}–{}   {}_     Enter — принять    Esc — отмена", k.spec().min, k.spec().max, value),
        Edit::Code(value) => format!("Код   {value}_    Enter — загрузить    Esc — отмена"),
        Edit::Idle => match entry {
            Some(Entry::Option(k)) => k.spec().hint.into(),
            Some(Entry::Key(_)) => "Выбери ячейку и нажми новую кнопку. Две кнопки на действие.".into(),
            Some(Entry::Code) => format!("{}   •   Enter — ввести другой код", s.code(s.val(Opt::Slot) as usize)),
            Some(Entry::Test) => "Послушать выстрел, шаг и сигнал попадания.".into(),
            _ => "↑ ↓ выбрать    ◀ ▶ изменить    Enter выбрать    Esc закрыть".into(),
        },
    }
}

fn draw(
    commands: &mut Commands,
    ui: &SettingsUi,
    sel: usize,
    s: &Settings,
    rows: &[Entry],
    pages: usize,
    assets: &reticle::Reticles,
    ld: &mut crate::art::ArtLoader,
) {
    let selected = rows.get(sel.wrapping_sub(FIRST)).copied();
    let font = 16.;
    commands.spawn((root_center(), SettingsRoot, Modal(30), GlobalZIndex(30), BackgroundColor(Color::srgba(0., 0., 0., 0.68)))).with_children(|p| {
        p.spawn(panel(986.)).with_children(|p| {
            p.spawn(Node { height: Val::Px(44.), ..hbox(12.) }).with_children(|p| {
                p.spawn(big("НАСТРОЙКИ", 30., CHALK));
                let group = if ui.group == 1 {
                    ["Управление  /  Общие", "Управление  /  Стрельба", "Управление  /  Режимы и геймпад"][ui.page]
                } else {
                    SECTIONS[ui.group]
                };
                p.spawn(text(format!("/  {group}"), 20., T_MINT));
                p.spawn(grow());
                if pages > 1 {
                    p.spawn(text(format!("{} / {pages}", ui.page + 1), 16., PANEL_DIM));
                }
            });
            p.spawn(rule());
            p.spawn(Node { height: Val::Px(331.), align_items: AlignItems::Start, ..hbox(20.) }).with_children(|p| {
                p.spawn(Node { width: Val::Px(202.), flex_direction: FlexDirection::Column, row_gap: Val::Px(3.), ..default() }).with_children(|p| {
                    for (i, name) in SECTIONS.iter().enumerate() {
                        let active = ui.group == i;
                        p.spawn((
                            Node { height: Val::Px(27.), padding: UiRect::horizontal(Val::Px(10.)), ..hbox(6.) },
                            Hot(TAB + i, Act::Ok),
                            OwnLook,
                            BackgroundColor(if sel == TAB + i {
                                T_GOLD
                            } else if active {
                                T_MINT
                            } else {
                                T_NIGHT
                            }),
                        ))
                        .with_child(big(*name, 15., if active || sel == TAB + i { INK } else { CHALK }));
                    }
                    if ui.group == 3 {
                        let back = s.val(Opt::Backdrop);
                        let mut frame = p.spawn((
                            Node {
                                width: Val::Px(202.),
                                height: Val::Px(90.),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BackgroundColor(if back == 0 { PAPER } else { T_INK }),
                        ));
                        if back == 2 {
                            frame.insert(ImageNode::new(ld.map("roof")));
                        }
                        frame.with_children(|p| {
                            p.spawn((
                                ImageNode::new(assets.cross.clone()).with_color(Color::WHITE.with_alpha(s.factor(Opt::Opacity))),
                                Node { width: Val::Px(112.), height: Val::Px(112.), flex_shrink: 0., ..default() },
                            ));
                            for (i, h) in assets.marks.iter().enumerate() {
                                p.spawn((
                                    ImageNode::new(h.clone()),
                                    Node {
                                        position_type: PositionType::Absolute,
                                        width: Val::Px(38.),
                                        height: Val::Px(38.),
                                        left: Val::Px(8. + 148. * i as f32),
                                        ..default()
                                    },
                                ));
                            }
                        });
                    }
                });
                p.spawn(Node { width: Val::Px(700.), flex_direction: FlexDirection::Column, row_gap: Val::Px(3.), ..default() }).with_children(|p| {
                    for (i, &e) in rows.iter().take(PAGE).enumerate() {
                        let row = FIRST + i;
                        let label = match e {
                            Entry::Option(k) => k.spec().label,
                            Entry::Key(b) => b.label(),
                            Entry::Test => "Проверить звук",
                            Entry::Copy => "Скопировать код",
                            Entry::Code => "Ввести код",
                            _ => break,
                        };
                        let active = row == sel;
                        let ink = if active { T_INK } else { CHALK };
                        p.spawn((
                            Node { height: Val::Px(34.), padding: UiRect::horizontal(Val::Px(8.)), ..hbox(5.) },
                            Hot(row, if matches!(e, Entry::Code | Entry::Copy | Entry::Test) { Act::Ok } else { Act::Select }),
                            OwnLook,
                            BackgroundColor(if active { T_MINT } else { T_NIGHT }),
                        ))
                        .with_children(|p| {
                            p.spawn(text(label, font, ink));
                            p.spawn(grow());
                            match e {
                                Entry::Key(b) => {
                                    for col in 0..2 {
                                        let key = if matches!(ui.edit,Edit::Bind(a,c) if a==b && c==col) {
                                            "…"
                                        } else {
                                            s.keys[b as usize][col].map(Button::label).unwrap_or("—")
                                        };
                                        pill(p, row, Act::Pick(col), key, 108., active && col == ui.col);
                                    }
                                }
                                Entry::Option(k) => {
                                    let d = k.spec();
                                    let v = s.val(k);
                                    let label = if d.names.is_empty() {
                                        let progress = (v - d.min) as f32 / (d.max - d.min) as f32;
                                        p.spawn((
                                            Node { width: Val::Px(156.), height: Val::Px(16.), ..default() },
                                            BackgroundColor(T_INK),
                                            Hot(row, Act::Pick(DRAG)),
                                            Slider(k),
                                            OwnLook,
                                        ))
                                        .with_child((
                                            Node { width: Val::Percent(progress * 100.), height: Val::Percent(100.), ..default() },
                                            BackgroundColor(T_GOLD),
                                        ))
                                        .with_child((
                                            Node {
                                                position_type: PositionType::Absolute,
                                                left: Val::Percent(progress * 96.),
                                                top: Val::Px(-3.),
                                                width: Val::Px(7.),
                                                height: Val::Px(22.),
                                                ..default()
                                            },
                                            BackgroundColor(PAPER),
                                        ));
                                        let suffix = match k {
                                            Opt::Fov => "°",
                                            Opt::Red | Opt::Green | Opt::Blue | Opt::Size | Opt::Width | Opt::Gap | Opt::Dot | Opt::Outline => "",
                                            _ => "%",
                                        };
                                        format!("{v}{suffix}")
                                    } else {
                                        d.names[v as usize].to_owned()
                                    };
                                    pill(p, row, Act::Left, "◀", 30., false);
                                    pill(p, row, Act::Ok, &label, if d.names.is_empty() { 86. } else { 190. }, false);
                                    pill(p, row, Act::Right, "▶", 30., false);
                                }
                                Entry::Copy => {
                                    p.spawn(text(s.code(s.val(Opt::Slot) as usize), 14., ink));
                                }
                                _ => {
                                    p.spawn(text("▶", 16., ink));
                                }
                            }
                            if matches!(e, Entry::Option(_) | Entry::Key(_)) {
                                pill(p, row, Act::Pick(RESET), "↺", 34., false);
                            }
                        });
                    }
                });
            });
            p.spawn(Node { height: Val::Px(27.), ..hbox(8.) }).with_children(|p| {
                p.spawn(text(hint(ui, s, selected), 15., T_GOLD));
                if matches!(ui.edit, Edit::Reset | Edit::Conflict(..) | Edit::Number(..) | Edit::Code(_)) {
                    p.spawn(grow());
                    pill(p, usize::MAX, Act::Ok, "Да", 54., false);
                    pill(p, usize::MAX, Act::Back, "Нет", 54., false);
                }
            });
            p.spawn(rule());
            p.spawn(hbox(8.)).with_children(|p| {
                for (i, e) in rows.iter().enumerate() {
                    let (name, w) = match e {
                        Entry::Prev => ("◀", 48.),
                        Entry::Next => ("▶", 48.),
                        Entry::Section => ("Сброс раздела", 170.),
                        Entry::All => ("Сбросить всё", 158.),
                        Entry::Done => {
                            p.spawn(grow());
                            ("Готово", 140.)
                        }
                        _ => continue,
                    };
                    pill(p, FIRST + i, Act::Ok, name, w, sel == FIRST + i);
                }
            });
        });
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
                        if let Some(x) = sliders.iter().find(|(a, _)| a.0 == k).and_then(|(_, r)| r.normalized) {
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
            world.resource_mut::<MenuInput>().pick = press.then_some(DRAG);
            let mut buttons = world.resource_mut::<ButtonInput<MouseButton>>();
            if press {
                buttons.press(MouseButton::Left);
            }
            if !held {
                buttons.release(MouseButton::Left);
            }
            app.update();
            app.world().resource::<Settings>().val(Opt::Volume)
        };
        assert_eq!(frame(-0.25, true, true), 25);
        assert_eq!(frame(0.20, false, true), 70);
        assert_eq!(frame(1.20, false, true), 100);
        assert_eq!(frame(-1.20, false, true), 0);
        assert_eq!(frame(0.10, false, false), 0);
    }

    #[test]
    fn interface_only_has_requested_controls() {
        assert_eq!(entries(5), [Opt::Fps, Opt::Ping, Opt::Scale].map(Entry::Option));
    }
}
