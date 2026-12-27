//! Отладочное окно (F1 или `~`): любая мини-игра с любым числом ботов, параметры ночи, скорость, время раунда,
//! облик, хитбоксы, вид от первого лица (`space::Eyes`) и картинка (`look`) — видно сразу: окно стоит сбоку.
//! Полигон — «Стрелка» без часов и зоны: боты — мишени и встают снова (то же — `--range` в командной строке).
//! Там же на B выбирают основной ствол (`buy`).
//! Только без сети. Пока окно открыто, нажатия до экрана под ним не доходят.
use bevy::prelude::*;

use crate::art::{gun_rect, Art, CHARACTERS, HATS};
use crate::common::{put_hat, Critter, CritterBody, CritterHat, Intent, Range, Roster, RoundClock, Weapon};
use crate::flow::{AppState, Config, LobbySettings, MenuInput, Paused};
use crate::lobby::{LobbySim, Night, MAX_BOTS};
use crate::look::{Look, KINDS};
use crate::minigames::{Game, Mode};
use crate::net::{LocalInput, Net};
use crate::settings::{Settings, SettingsUi};
use crate::space::{Eyes, Inside};
use crate::ui::*;

const SPEEDS: [f32; 6] = [0.25, 0.5, 1.0, 2.0, 4.0, 8.0];
/// Время раунда: 0 — как задано в мини-игре.
const LIMITS: [f32; 7] = [0.0, 5.0, 10.0, 20.0, 35.0, 60.0, 120.0];
const DIFF: [&str; 3] = ["сонные", "бодрые", "злые"];

const RANGES: [(Range, &str); 4] = [(Range::Off, "нет"), (Range::Still, "мишени стоят"), (Range::Moving, "мишени бегают"), (Range::Armed, "отстреливаются")];

const R_GAME: usize = 0;
const R_RANGE: usize = 1;
const R_BOTS: usize = 2;
const R_DIFF: usize = 3;
const R_ROUNDS: usize = 4;
const R_REPEATS: usize = 5;
const R_LIMIT: usize = 6;
const R_SPEED: usize = 7;
const R_WATCH: usize = 8;
const R_GUN: usize = 9;
const R_WHO: usize = 10;
const R_HAT: usize = 11;
const R_BOXES: usize = 12;
const R_FOV: usize = 13;
const R_HANDS: usize = 14;
const R_LOOK: usize = 17;
const R_TORCH: usize = 18;
const R_LENS: usize = 19;
const R_STOPS: usize = 20;
const R_GRAIN: usize = 21;
const R_START: usize = 22;
const R_MENU: usize = 23;
const ROWS: usize = 24;

#[derive(Resource)]
struct Dbg {
    open: bool,
    prev_sel: usize,
    /// 0 — голосование, иначе номер в `Game::selectable()`.
    game: usize,
    night: Night,
    limit: usize,
    speed: usize,
    /// Я тоже бот: смотреть, как играют одни боты (`--autoplay`).
    watch: bool,
    /// Мой облик: чушпан и шапка.
    look: (usize, usize),
}

impl Default for Dbg {
    fn default() -> Self {
        Dbg { open: false, prev_sel: 0, game: 0, night: Night { bots: 3, rounds: 1, repeats: 1, ..default() }, limit: 0, speed: 2, watch: false, look: (0, 0) }
    }
}

impl Dbg {
    fn game(&self) -> Option<Game> {
        self.game.checked_sub(1).and_then(|i| Game::selectable().nth(i))
    }
    /// Ботов так, чтобы командная игра делилась поровну: ближайшее число вверх, иначе вниз.
    fn bots(&self) -> u8 {
        let Some(g) = self.game() else { return self.night.bots };
        let ok = |b: u8| g.team_count(1 + Night { bots: b, ..self.night }.bots_for(1)).is_some();
        (self.night.bots..=MAX_BOTS).chain((0..self.night.bots).rev()).find(|&b| ok(b)).unwrap_or(self.night.bots)
    }
    fn value(&self, view: &Eyes, look: &Look, row: usize) -> String {
        match row {
            R_GAME => match self.game() {
                None => "голосование".into(),
                Some(g) => format!("{} {}", if g.info().mode == Mode::Teams { "◐" } else { "⚔" }, g.info().title),
            },
            R_RANGE => RANGES[view.range as usize].1.into(),
            R_BOTS => {
                let b = Night { bots: self.bots(), ..self.night }.bots_for(1);
                format!("{b} · всего {}", b + 1)
            }
            R_DIFF => DIFF[self.night.difficulty as usize].into(),
            R_ROUNDS => self.night.rounds.to_string(),
            R_REPEATS => self.night.repeats.to_string(),
            R_LIMIT => if LIMITS[self.limit] == 0.0 { "как в игре".into() } else { format!("{} с", LIMITS[self.limit]) },
            R_SPEED => format!("×{}", SPEEDS[self.speed]),
            R_WATCH => if self.watch { "да".into() } else { "нет".into() },
            R_GUN => match view.gun {
                Weapon::Ak => "калаш".into(),
                Weapon::Pistol => "пистолет".into(),
                Weapon::Rifle => "драгуновка".into(),
                Weapon::Knife => "нож".into(),
            },
            R_WHO => CHARACTERS[self.look.0].name.into(),
            R_HAT => HATS[self.look.1].name.into(),
            R_BOXES => if view.hitboxes { "видно".into() } else { "нет".into() },
            R_FOV => format!("{}°", view.fov),
            R_HANDS..R_LOOK => format!("{:+}", view.hands[row - R_HANDS]),
            R_LOOK => KINDS[look.kind as usize].1.into(),
            R_TORCH => if look.torch { "горит".into() } else { "нет".into() },
            R_LENS => format!("{:.0}%", look.lens * 100.0),
            R_STOPS => format!("{:+}", look.stops),
            R_GRAIN => format!("{:.0}%", look.grain * 100.0),
            _ => String::new(),
        }
    }
    fn step(&mut self, view: &mut Eyes, look: &mut Look, row: usize, d: i32) {
        let wrap = |v: usize, n: usize| (v as i32 + d).rem_euclid(n as i32) as usize;
        let n = &mut self.night;
        match row {
            R_GAME => self.game = wrap(self.game, Game::selectable().count() + 1),
            R_RANGE => view.range = RANGES[wrap(view.range as usize, RANGES.len())].0,
            R_BOTS => n.bots = (n.bots as i32 + d).clamp(0, MAX_BOTS as i32) as u8,
            R_DIFF => n.difficulty = wrap(n.difficulty as usize, 3) as u8,
            R_ROUNDS => n.rounds = (n.rounds as i32 + d).clamp(1, 20) as u8,
            R_REPEATS => n.repeats = (n.repeats as i32 + d).clamp(1, 9) as u8,
            R_LIMIT => self.limit = wrap(self.limit, LIMITS.len()),
            R_SPEED => self.speed = (self.speed as i32 + d).clamp(0, SPEEDS.len() as i32 - 1) as usize,
            R_WATCH => self.watch = !self.watch,
            R_GUN => view.gun = Weapon::ALL[wrap(view.gun as usize, Weapon::ALL.len())],
            R_WHO => self.look.0 = wrap(self.look.0, CHARACTERS.len()),
            R_HAT => self.look.1 = wrap(self.look.1, HATS.len()),
            R_BOXES => view.hitboxes = !view.hitboxes,
            R_FOV => view.fov = (view.fov + d as f32 * 5.0).clamp(30.0, 110.0),
            R_HANDS..R_LOOK => {
                let v = &mut view.hands[row - R_HANDS];
                *v = (*v + d as f32 * 0.25).clamp(-5.0, 5.0);
            }
            R_LOOK => look.kind = KINDS[wrap(look.kind as usize, KINDS.len())].0,
            R_TORCH => look.torch = !look.torch,
            R_LENS => look.lens = (look.lens + d as f32 * 0.05).clamp(0.0, 1.0),
            R_STOPS => look.stops = (look.stops + d as f32 * 0.5).clamp(-3.0, 3.0),
            R_GRAIN => look.grain = (look.grain + d as f32 * 0.25).clamp(0.0, 3.0),
            _ => {}
        }
    }
}

#[derive(Component)]
pub struct DbgRoot;
#[derive(Component)]
struct DbgValue(usize);

/// Окно закрыто. Экран под открытым не работает: иначе он прижимает `Sel` к своим строкам, и по окну с клавиатуры не пройти.
pub fn closed(roots: Query<(), With<DbgRoot>>) -> bool {
    roots.is_empty()
}

pub struct DebugPlugin;

impl Plugin for DebugPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Dbg>()
            .add_systems(PreUpdate, (debug_input, buy).chain().after(crate::flow::mouse_ui))
            .add_systems(Update, (paint_values, wear))
            // по сети у всех один бой: свой ствол и полигон остаются дома
            .add_systems(PreUpdate, (|mut view: ResMut<Eyes>| {
                if (view.gun, view.range) != default() {
                    (view.gun, view.range) = default();
                }
            }).run_if(|net: Res<Net>| net.online))
            // в главном меню снова обычная игра, без быстрого старта
            .add_systems(OnEnter(AppState::Menu), |mut cfg: ResMut<Config>| {
                cfg.quick = false;
                cfg.only_game = None;
                cfg.limit = None;
            });
    }
}

fn spawn(commands: &mut Commands) {
    // всегда сбоку и без затемнения: середину не закрывает и не прыгает
    let mut side = root_center();
    side.align_items = AlignItems::FlexStart;
    commands.spawn((side, DbgRoot, Modal(40), GlobalZIndex(40))).with_children(|p| {
        // строк много: плотнее обычного, чтобы влезли в 720 точек
        let (mut node, face) = panel(620.0);
        (node.row_gap, node.padding) = (Val::Px(1.0), UiRect::axes(Val::Px(32.0), Val::Px(12.0)));
        p.spawn((node, face)).with_children(|p| {
            p.spawn(title("Отладка", 32.0));
            for (row, label) in ["Мини-игра", "Полигон", "Ботов", "Боты", "Испытаний", "Раундов", "Время раунда", "Скорость", "Я тоже бот", "Ствол в «Стрелке»", "Чушпан", "Шапка", "Хитбоксы", "Обзор", "Руки вправо", "Руки вверх", "Руки вперёд", "Картинка", "Фонарик", "Рыбий глаз", "Выдержка", "Зерно"].into_iter().enumerate() {
                if row == R_WHO || row == R_LOOK {
                    p.spawn(rule());
                }
                p.spawn(setting_row(row, 4.0)).with_children(|p| {
                    p.spawn((text(label, SMALL, CHALK), RowText(row, CHALK)));
                    p.spawn(grow());
                    p.spawn((text_center("◀", SMALL, CHALK), RowText(row, CHALK), Hot(row, Act::Left), Node { width: Val::Px(28.0), ..default() }));
                    p.spawn((text_center("", SMALL, CHALK), RowText(row, CHALK), DbgValue(row), Hot(row, Act::Right), Node { width: Val::Px(240.0), ..default() }));
                    p.spawn((text_center("▶", SMALL, CHALK), RowText(row, CHALK), Hot(row, Act::Right), Node { width: Val::Px(28.0), ..default() }));
                });
            }
            p.spawn(rule());
            row_button(p, R_START, "Играть", 24.0);
            row_button(p, R_MENU, "В меню", 16.0);
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn debug_input(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut dbg: ResMut<Dbg>,
    mut menu: ResMut<MenuInput>,
    mut local: ResMut<LocalInput>,
    mut sel: ResMut<Sel>,
    mut cfg: ResMut<Config>,
    mut lobby: ResMut<LobbySettings>,
    settings: Res<Settings>,
    (net, sui, paused, state, mut view, mut inside, mut look): (Res<Net>, Res<SettingsUi>, Res<Paused>, Res<State<AppState>>, ResMut<Eyes>, ResMut<Inside>, ResMut<Look>),
    (mut roster, sim): (ResMut<Roster>, Option<ResMut<LobbySim>>),
    mut time: ResMut<Time<Virtual>>,
    mut next: ResMut<NextState<AppState>>,
    mut game: ResMut<NextState<Game>>,
    roots: Query<Entity, With<DbgRoot>>,
) {
    let toggle = keys.just_pressed(KeyCode::F1) || keys.just_pressed(KeyCode::Backquote);
    let close = |commands: &mut Commands, dbg: &mut Dbg, sel: &mut Sel| {
        dbg.open = false;
        sel.0 = dbg.prev_sel;
        for e in &roots {
            commands.entity(e).despawn();
        }
    };
    if !dbg.open {
        // ponytail: только без сети и не поверх паузы/настроек/заставки — у них свои окна
        if toggle && !net.online && !sui.open && !paused.0 && *state.get() != AppState::Boot {
            dbg.open = true;
            dbg.prev_sel = sel.0;
            dbg.watch = cfg.autoplay;
            dbg.look = (lobby.character, lobby.hat);
            sel.0 = R_START;
            spawn(&mut commands);
        }
        return;
    }
    // окно забирает все нажатия: экран под ним стоит
    let input = std::mem::take(&mut *menu);
    local.it = Intent::default();
    if toggle || input.back {
        close(&mut commands, &mut dbg, &mut sel);
        return;
    }
    if input.up {
        sel.0 = (sel.0 + ROWS - 1) % ROWS;
    }
    if input.down {
        sel.0 = (sel.0 + 1) % ROWS;
    }
    let d = input.right as i32 - input.left as i32;
    if d != 0 {
        dbg.step(&mut view, &mut look, sel.0, d);
    } else if input.confirm && sel.0 < R_START {
        dbg.step(&mut view, &mut look, sel.0, 1);
    }
    if dbg.look != (lobby.character, lobby.hat) {
        (lobby.character, lobby.hat) = dbg.look;
        // без сети я — слот 0, даже когда за меня играет бот
        if let Some(me) = roster.index_of(0) {
            (roster.players[me].character, roster.players[me].hat) = dbg.look;
        }
        if let Some(mut sim) = sim {
            sim.look(0, dbg.look.0 as u8, dbg.look.1 as u8);
        }
    }
    time.set_relative_speed(SPEEDS[dbg.speed]);
    if !input.confirm || sel.0 < R_START {
        return;
    }
    if sel.0 == R_START {
        let range = view.range != Range::Off;
        inside.0 |= range;
        cfg.only_game = if range { Some(Game::Paintball) } else { dbg.game() };
        cfg.limit = if range || cfg.only_game == Some(Game::Shukher) && dbg.limit == 0 && !dbg.watch { Some(f32::INFINITY) } else { (LIMITS[dbg.limit] > 0.0).then_some(LIMITS[dbg.limit]) };
        cfg.autoplay = dbg.watch;
        cfg.quick = true;
        lobby.night = Night { bots: if range { dbg.night.bots } else { dbg.bots() }, ..dbg.night };
        commands.insert_resource(crate::lobby::solo(&lobby, &settings));
        next.set(AppState::Lobby);
    } else {
        cfg.autoplay = false;
        next.set(AppState::Menu);
    }
    game.set(Game::None);
    close(&mut commands, &mut dbg, &mut sel);
}

/// Основной ствол на выбор; пистолет на 2 есть всегда.
const MAINS: [(Weapon, &str); 2] = [(Weapon::Ak, "Автомат"), (Weapon::Rifle, "Снайперка")];

/// Окно выбора ствола; помнит, какая строка была выбрана до него.
#[derive(Component)]
struct Buy(usize);

/// Полигон: B — карточки стволов. Берут цифрой, мышью или стрелками с Enter; B и Esc закрывают.
#[allow(clippy::too_many_arguments)]
fn buy(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    art: Option<Res<Art>>,
    (dbg, net, state, game, clock): (Res<Dbg>, Res<Net>, Res<State<AppState>>, Res<State<Game>>, Res<RoundClock>),
    (mut view, mut menu, mut local, mut sel): (ResMut<Eyes>, ResMut<MenuInput>, ResMut<LocalInput>, ResMut<Sel>),
    open: Query<(Entity, &Buy)>,
    modals: Query<(), With<Modal>>,
) {
    let toggle = keys.just_pressed(KeyCode::KeyB);
    let Ok((root, was)) = open.single() else {
        // часов нет только на полигоне
        let range = view.range != Range::Off && !clock.limit.is_finite() && *game.get() == Game::Paintball && *state.get() == AppState::MiniGame && !net.online;
        let Some(art) = art.filter(|_| toggle && range && modals.is_empty()) else { return };
        let mut row = root_center();
        (row.flex_direction, row.column_gap) = (FlexDirection::Row, Val::Px(36.0));
        commands.spawn((row, Buy(sel.0), Modal(30), GlobalZIndex(30), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)), DespawnOnExit(AppState::MiniGame))).with_children(|p| {
            for (i, (gun, name)) in MAINS.into_iter().enumerate() {
                let card = Node { flex_direction: FlexDirection::Column, padding: UiRect::all(Val::Px(18.0)), row_gap: Val::Px(12.0), border_radius: BorderRadius::all(Val::Px(6.0)), ..default() };
                p.spawn((card, Hot(i, Act::Ok), BackgroundColor(PAPER), BoxShadow::new(CARD_SHADOW, Val::Px(6.0), Val::Px(6.0), Val::ZERO, Val::ZERO))).with_children(|p| {
                    p.spawn((ImageNode { rect: Some(gun_rect(gun)), ..ImageNode::new(art.guns.clone()) }, Node { width: Val::Px(384.0), height: Val::Px(144.0), ..default() }));
                    p.spawn(hbox(12.0)).with_children(|p| {
                        key(p, (i + 1).to_string(), 1.0, false, false);
                        p.spawn(big(name, 24.0, INK));
                    });
                });
            }
        });
        sel.0 = MAINS.iter().position(|m| m.0 == view.gun).unwrap_or(0);
        return;
    };
    // пока выбирает — не ходит и не стреляет
    let input = std::mem::take(&mut *menu);
    local.it = Intent::default();
    if input.left || input.right {
        sel.0 = 1 - sel.0.min(1);
    }
    let digit = [KeyCode::Digit1, KeyCode::Digit2].iter().position(|&k| keys.just_pressed(k));
    let pick = digit.or(input.confirm.then_some(sel.0)).and_then(|i| MAINS.get(i));
    if pick.is_none() && !toggle && !input.back && !dbg.open {
        return;
    }
    if let Some(&(gun, _)) = pick {
        // держал пистолет — выбранный всё равно окажется в лапах
        (view.gun, local.it.main) = (gun, true);
    }
    sel.0 = was.0;
    commands.entity(root).despawn();
}

/// Облик сменили посреди раунда: рисунок на экране переодевается (объёмного чушпана переоденет `dress`).
fn wear(mut commands: Commands, dbg: Res<Dbg>, art: Res<Art>, roster: Res<Roster>, mut critters: Query<(Entity, &mut Critter, &Children)>, mut bodies: Query<(&mut Sprite, &Visibility), With<CritterBody>>, hats: Query<(), With<CritterHat>>) {
    let Some(me) = roster.index_of(0).filter(|_| dbg.open) else { return };
    let look = (roster.players[me].character, roster.players[me].hat);
    for (e, mut c, kids) in &mut critters {
        if c.player != me || (c.character, c.hat) == look {
            continue;
        }
        (c.character, c.hat) = look;
        // в объёмной игре рисунок спрятан, шапка ему не нужна
        let mut flat = false;
        for k in kids.iter() {
            if let Ok((mut body, vis)) = bodies.get_mut(k) {
                flat |= *vis != Visibility::Hidden;
                body.image = art.chushpan(look.0, 0).image;
            } else if hats.contains(k) {
                flat = true;
                commands.entity(k).despawn();
            }
        }
        if flat {
            commands.entity(e).with_children(|p| put_hat(p, &art, look.0, look.1));
        }
    }
}

fn paint_values(dbg: Res<Dbg>, view: Res<Eyes>, look: Res<Look>, mut q: Query<(&DbgValue, &mut Text)>) {
    if !dbg.is_changed() && !view.is_changed() && !look.is_changed() {
        return;
    }
    for (v, mut t) in &mut q {
        let s = dbg.value(&view, &look, v.0);
        if t.0 != s {
            t.0 = s;
        }
    }
}

#[cfg(test)]
#[test]
fn bots_split_teams_evenly() {
    let d = |game: Game, bots: u8| Dbg { game: Game::ALL.iter().position(|g| *g == game).unwrap() + 1, night: Night { bots, ..default() }, ..default() }.bots();
    assert_eq!(d(Game::Kanat, 2), 3);
    assert_eq!(d(Game::Kanat, 3), 3);
    assert_eq!(d(Game::Luzha, 2), 2);
    assert!(Game::Kanat.team_count(1 + d(Game::Kanat, MAX_BOTS) as usize).is_some());
}
