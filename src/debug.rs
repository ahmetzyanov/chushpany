//! Отладочное окно (F1 или `~`): любая мини-игра с любым числом ботов, параметры ночи, скорость, время раунда.
//! Только без сети. Пока окно открыто, нажатия до экрана под ним не доходят.
use bevy::prelude::*;

use crate::common::Intent;
use crate::flow::{AppState, Config, LobbySettings, MenuInput, Paused};
use crate::lobby::{Night, MAX_BOTS};
use crate::minigames::{Game, Mode};
use crate::net::{LocalInput, Net};
use crate::settings::{Settings, SettingsUi};
use crate::ui::*;

const SPEEDS: [f32; 6] = [0.25, 0.5, 1.0, 2.0, 4.0, 8.0];
/// Время раунда: 0 — как задано в мини-игре.
const LIMITS: [f32; 7] = [0.0, 5.0, 10.0, 20.0, 35.0, 60.0, 120.0];
const DIFF: [&str; 3] = ["сонные", "бодрые", "злые"];

const R_GAME: usize = 0;
const R_BOTS: usize = 1;
const R_DIFF: usize = 2;
const R_ROUNDS: usize = 3;
const R_REPEATS: usize = 4;
const R_LIMIT: usize = 5;
const R_SPEED: usize = 6;
const R_WATCH: usize = 7;
const R_START: usize = 8;
const R_MENU: usize = 9;
const ROWS: usize = 10;

#[derive(Resource)]
struct Dbg {
    open: bool,
    prev_sel: usize,
    /// 0 — голосование, иначе `Game::ALL[game - 1]`.
    game: usize,
    night: Night,
    limit: usize,
    speed: usize,
    /// Я тоже бот: смотреть, как играют одни боты (`--autoplay`).
    watch: bool,
}

impl Default for Dbg {
    fn default() -> Self {
        Dbg { open: false, prev_sel: 0, game: 0, night: Night { bots: 3, rounds: 1, repeats: 1, ..default() }, limit: 0, speed: 2, watch: false }
    }
}

impl Dbg {
    fn game(&self) -> Option<Game> {
        self.game.checked_sub(1).map(|i| Game::ALL[i])
    }
    /// Ботов так, чтобы командная игра делилась поровну: ближайшее число вверх, иначе вниз.
    fn bots(&self) -> u8 {
        let Some(g) = self.game() else { return self.night.bots };
        let ok = |b: u8| g.team_count(1 + Night { bots: b, ..self.night }.bots_for(1)).is_some();
        (self.night.bots..=MAX_BOTS).chain((0..self.night.bots).rev()).find(|&b| ok(b)).unwrap_or(self.night.bots)
    }
    fn value(&self, row: usize) -> String {
        match row {
            R_GAME => match self.game() {
                None => "голосование".into(),
                Some(g) => format!("{} {}", if g.info().mode == Mode::Teams { "◐" } else { "⚔" }, g.info().title),
            },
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
            _ => String::new(),
        }
    }
    fn step(&mut self, row: usize, d: i32) {
        let wrap = |v: usize, n: usize| (v as i32 + d).rem_euclid(n as i32) as usize;
        let n = &mut self.night;
        match row {
            R_GAME => self.game = wrap(self.game, Game::ALL.len() + 1),
            R_BOTS => n.bots = (n.bots as i32 + d).clamp(0, MAX_BOTS as i32) as u8,
            R_DIFF => n.difficulty = wrap(n.difficulty as usize, 3) as u8,
            R_ROUNDS => n.rounds = (n.rounds as i32 + d).clamp(1, 20) as u8,
            R_REPEATS => n.repeats = (n.repeats as i32 + d).clamp(1, 9) as u8,
            R_LIMIT => self.limit = wrap(self.limit, LIMITS.len()),
            R_SPEED => self.speed = (self.speed as i32 + d).clamp(0, SPEEDS.len() as i32 - 1) as usize,
            R_WATCH => self.watch = !self.watch,
            _ => {}
        }
    }
}

#[derive(Component)]
struct DbgRoot;
#[derive(Component)]
struct DbgValue(usize);

pub struct DebugPlugin;

impl Plugin for DebugPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Dbg>()
            .add_systems(PreUpdate, debug_input.after(crate::flow::mouse_ui))
            .add_systems(Update, paint_values)
            // в главном меню снова обычная игра, без быстрого старта
            .add_systems(OnEnter(AppState::Menu), |mut cfg: ResMut<Config>| {
                cfg.quick = false;
                cfg.only_game = None;
                cfg.limit = None;
            });
    }
}

fn spawn(commands: &mut Commands) {
    commands.spawn((root_center(), DbgRoot, Modal(40), GlobalZIndex(40), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)))).with_children(|p| {
        p.spawn(panel(620.0)).with_children(|p| {
            p.spawn(title("Отладка", 40.0));
            for (row, label) in ["Мини-игра", "Ботов", "Боты", "Испытаний", "Раундов", "Время раунда", "Скорость", "Я тоже бот"].into_iter().enumerate() {
                p.spawn(setting_row(row, 6.0)).with_children(|p| {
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
    (net, sui, paused, state): (Res<Net>, Res<SettingsUi>, Res<Paused>, Res<State<AppState>>),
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
        dbg.step(sel.0, d);
    } else if input.confirm && sel.0 < R_START {
        dbg.step(sel.0, 1);
    }
    time.set_relative_speed(SPEEDS[dbg.speed]);
    if !input.confirm || sel.0 < R_START {
        return;
    }
    if sel.0 == R_START {
        cfg.only_game = dbg.game();
        cfg.limit = (LIMITS[dbg.limit] > 0.0).then_some(LIMITS[dbg.limit]);
        cfg.autoplay = dbg.watch;
        cfg.quick = true;
        lobby.night = Night { bots: dbg.bots(), ..dbg.night };
        commands.insert_resource(crate::lobby::solo(&lobby, &settings));
        next.set(AppState::Lobby);
    } else {
        cfg.autoplay = false;
        next.set(AppState::Menu);
    }
    game.set(Game::None);
    close(&mut commands, &mut dbg, &mut sel);
}

fn paint_values(dbg: Res<Dbg>, mut q: Query<(&DbgValue, &mut Text)>) {
    if !dbg.is_changed() {
        return;
    }
    for (v, mut t) in &mut q {
        let s = dbg.value(v.0);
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
