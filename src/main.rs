//! «Чушпаны» — пиксельная пати-игра про ночные игрища двора № 14.
#![allow(clippy::type_complexity, dead_code)]
// в релизе на Windows без чёрного окна консоли рядом с игрой
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// на сайте без журнала Bevy: `info!`, `warn!` и прочие берутся прямо отсюда
#[cfg(target_arch = "wasm32")]
#[macro_use]
extern crate tracing;

mod art;
mod art_data;
mod audio;
mod car_entry;
mod clay;
mod common;
mod cursor;
mod debug;
mod effects;
mod effects_view;
mod emote;
mod flow;
mod lobby;
mod look;
mod minigames;
mod mirrors;
mod motor;
mod net;
mod palette;
mod scenery;
mod settings;
mod sharp;
mod space;
#[cfg(windows)]
mod sticky;
mod synth;
mod ui;
mod update;
mod van_sound;
mod voice;
#[cfg(target_arch = "wasm32")]
mod weblog;
mod zhiguli_car;
mod zhiguli_tune;

use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::window::{PresentMode, WindowResolution};

use flow::{AppState, Config};
use minigames::Game;

fn parse_args() -> (Config, bool, f32, bool, bool, bool, bool, common::Weapon) {
    let mut cfg = Config {
        autoplay: false,
        parking: false,
        effects: false,
        only_game: None,
        rounds: None,
        repeats: None,
        bots: None,
        screenshots: None,
        screenshot_every: 2.0,
        exit_after_match: false,
        matches: 1,
        monkey: false,
        server: std::env::var("CHUSHPANY_SERVER").ok(),
        name: None,
        net_create: false,
        net_join: None,
        net_players: 1,
        quick: false,
        limit: None,
        podium: None,
    };
    let mut mute = false;
    let mut speed = 1.0;
    let mut fullscreen = false;
    let mut headless = false;
    let mut hitboxes = false;
    let mut range = false;
    let mut gun = common::Weapon::Ak;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    let val = |i: usize| args.get(i + 1).cloned().unwrap_or_default();
    while i < args.len() {
        match args[i].as_str() {
            "--autoplay" => cfg.autoplay = true,
            "--monkey" => {
                cfg.autoplay = true;
                cfg.monkey = true;
            }
            "--exit-after-match" => cfg.exit_after_match = true,
            "--mute" => mute = true,
            "--fullscreen" => fullscreen = true,
            "--headless" => headless = true,
            "--hitboxes" => hitboxes = true,
            "--parking" => cfg.parking = true,
            "--effects" => cfg.effects = true,
            "--shukher-map" => {
                cfg.only_game = Some(Game::Shukher);
                cfg.limit = Some(f32::INFINITY);
            }
            "--game" => {
                cfg.only_game = Game::from_key(&val(i));
                if cfg.only_game.is_none() {
                    eprintln!("Неизвестная мини-игра {:?}. Есть: {:?}", val(i), Game::ALL.into_iter().map(|g| g.info().key).collect::<Vec<_>>());
                    std::process::exit(2);
                }
                i += 1;
            }
            // полигон, как в отладочном окне: мишени бегают, часов нет
            "--range" => {
                range = true;
                cfg.only_game = Some(Game::Paintball);
                cfg.limit = Some(f32::INFINITY);
                (cfg.rounds, cfg.repeats) = (Some(1), Some(1));
            }
            "--gun" => {
                gun = match val(i).as_str() {
                    "pistol" => common::Weapon::Pistol,
                    "rifle" => common::Weapon::Rifle,
                    "knife" => common::Weapon::Knife,
                    _ => common::Weapon::Ak,
                };
                i += 1;
            }
            "--rounds" => {
                cfg.rounds = val(i).parse().ok();
                i += 1;
            }
            "--repeats" => {
                cfg.repeats = val(i).parse().ok();
                i += 1;
            }
            "--bots" => {
                cfg.bots = val(i).parse().ok();
                i += 1;
            }
            "--matches" => {
                cfg.matches = val(i).parse().unwrap_or(1);
                i += 1;
            }
            "--speed" => {
                speed = val(i).parse().unwrap_or(1.0);
                i += 1;
            }
            "--screenshots" => {
                cfg.screenshots = Some(val(i));
                i += 1;
            }
            "--server" => {
                cfg.server = Some(val(i));
                i += 1;
            }
            "--name" => {
                cfg.name = Some(val(i));
                i += 1;
            }
            "--net-create" => cfg.net_create = true,
            "--net-join" => {
                cfg.net_join = Some(val(i));
                i += 1;
            }
            "--net-players" => {
                cfg.net_players = val(i).parse().unwrap_or(1);
                i += 1;
            }
            "--podium" => {
                cfg.podium = Some(val(i).split(',').filter_map(|x| x.trim().parse().ok()).collect());
                i += 1;
            }
            "--screenshot-every" => {
                cfg.screenshot_every = val(i).parse().unwrap_or(2.0);
                i += 1;
            }
            "--help" | "-h" => {
                println!(
                    "chushpany [--fullscreen] [--mute] [--server ws://адрес:7714] [--name ИМЯ]\n\
                     Для проверок: --autoplay (все боты, меню сами), --monkey (то же, но игрок 0 жмёт кнопки наугад)\n\
                     --exit-after-match --matches N --headless (без окна и без vsync: быстрее, на экран не лезет; снимки тоже)\n\
                     --game KEY (только эта мини-игра) --rounds N (испытаний) --repeats N (раундов в каждом) --bots N --speed X\n\
                     --shukher-map (прогулка по рынку без охоты и часов)\n\
                     --parking (сразу в подземном паркинге, у двери машины)\n\
                     --effects (все эффекты в ряд, на тебе — по очереди; V — своими глазами; с --game — прямо в мини-игре)\n\
                     --range (полигон: «Стрелка» без часов, мишени встают снова) --gun ak|pistol|rifle|knife (с чем)\n\
                     --screenshots DIR --screenshot-every SECS --hitboxes (как в отладочном окне по F1)\n\
                     --podium 14,12,12,10 (сразу пьедестал: крышечки по игрокам, первый — ты)\n\
                     По сети без меню: --net-create (хозяин стартует, когда людей --net-players N) или --net-join КОД\n\
                     Мини-игры: {}",
                    Game::ALL.into_iter().map(|g| g.info().key).collect::<Vec<_>>().join(", ")
                );
                std::process::exit(0);
            }
            other => eprintln!("Непонятный аргумент: {other}"),
        }
        i += 1;
    }
    #[cfg(all(feature = "dvoyniki-bench", target_arch = "wasm32"))]
    minigames::dvoyniki::bench::configure(&mut cfg);
    (cfg, mute, speed, fullscreen, headless, hitboxes, range, gun)
}

fn main() {
    #[cfg(target_arch = "wasm32")]
    weblog::init();
    #[cfg(not(target_arch = "wasm32"))]
    settings::log_panics();
    let (cfg, mute, speed, fullscreen, headless, hitboxes, range, gun) = parse_args();
    let autoplay = cfg.autoplay;
    if !autoplay && !headless {
        update::check(&net::server_url(&cfg));
    }
    let mut app = App::new();
    let plugins = DefaultPlugins
        .set(ImagePlugin::default_nearest())
        .set(WindowPlugin {
            // без окна приложение само не закрывается: выходит по AppExit (--exit-after-match)
            exit_condition: if headless { bevy::window::ExitCondition::DontExit } else { bevy::window::ExitCondition::OnAllClosed },
            primary_window: (!headless).then(|| Window {
                title: "Чушпаны".into(),
                resolution: WindowResolution::new(1280, 720),
                // в браузере: canvas на всю страницу, стрелки и пробел не листают её
                fit_canvas_to_parent: true,
                prevent_default_event_handling: true,
                present_mode: PresentMode::AutoVsync,
                mode: if fullscreen {
                    bevy::window::WindowMode::BorderlessFullscreen(bevy::window::MonitorSelection::Current)
                } else {
                    bevy::window::WindowMode::Windowed
                },
                ..default()
            }),
            ..default()
        });
    if headless {
        // ни окна, ни vsync: такты крутятся сколько успевает машина (шаг времени автоигры и так фиксирован);
        // CHUSHPANY_FPS=240 — как экран 240 Гц (проверка сглаживания по сети)
        let fps: f64 = std::env::var("CHUSHPANY_FPS").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let wait = if fps > 0.0 { std::time::Duration::from_secs_f64(1.0 / fps) } else { std::time::Duration::ZERO };
        app.add_plugins(plugins.disable::<bevy::winit::WinitPlugin>().add(bevy::app::ScheduleRunnerPlugin::run_loop(wait)));
    } else {
        app.add_plugins(plugins);
    }
    skip_unused_shaders(&mut app);
    // Видеокарта пропала или отвергла кадр: сам Bevy молча закрывает игру (на сайте картинка просто застывает), а паника
    // показывает ☠ и оставляет отчёт
    app.insert_resource(bevy::render::error_handler::RenderErrorHandler(|e, _, _| panic!("видеокарта: {:?} {}", e.ty, e.description)));
    // сцена для отчёта о падении (chushpanyBox в index.html)
    #[cfg(target_arch = "wasm32")]
    app.add_systems(
        Update,
        (|s: Res<State<AppState>>, g: Res<State<Game>>| {
            let _ = js_sys::Reflect::set(&js_sys::global(), &"chushpanyScene".into(), &format!("{:?} {:?}", s.get(), g.get()).into());
        })
        .run_if(state_changed::<AppState>.or_eager(state_changed::<Game>)),
    );
    app.insert_resource(ClearColor(palette::BACKDROP))
    .insert_resource(cfg.clone())
    .insert_resource(space::Eyes { hitboxes, gun, range: if range { common::Range::Moving } else { default() }, ..default() })
    .insert_resource(space::Inside(space::Inside::default().0 || range))
    .add_plugins((
        common::CommonPlugin,
        audio::SfxPlugin { enabled: !mute && !autoplay && !headless },
        voice::plugin,
        settings::SettingsPlugin { persist: !autoplay },
        space::SpacePlugin,
        sharp::SharpPlugin,
        look::LookPlugin,
        mirrors::MirrorsPlugin,
        effects_view::plugin,
        emote::wheel::plugin,
        flow::FlowPlugin,
        lobby::LobbyPlugin,
        minigames::MiniGamesPlugin,
        net::NetPlugin,
        debug::DebugPlugin,
    ));
    // Системы игры — в одном потоке в одном и том же порядке: по сети у всех должна выйти одна игра.
    // ponytail: всё в одном потоке, игре 320×180 хватает; вернуть многопоточность рендеру, если упрёмся
    for (_, s) in app.world_mut().resource_mut::<Schedules>().iter_mut() {
        s.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
    }
    // по сети время игры идёт от тактов, а кадры — по настоящим часам, как у человека
    let net = cfg.net_create || cfg.net_join.is_some();
    if autoplay && !net {
        // ровный шаг времени: результат не зависит от скорости машины
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(speed / 60.0)));
    } else if speed != 1.0 {
        app.add_systems(Startup, move |mut t: ResMut<Time<Virtual>>| t.set_relative_speed(speed));
    }
    if cfg.screenshots.is_some() {
        app.add_systems(Update, screenshots);
    }
    #[cfg(windows)]
    if !headless && !autoplay {
        app.add_systems(Last, sticky::guard);
    }
    // без окна камера рисует в картинку: для снимков и для замера (`CHUSHPANY_PERF=1`, картинка 2560×1440 — как окно 1280×720 на ретине)
    if headless && (cfg.screenshots.is_some() || settings::perf_on()) {
        app.add_systems(PostStartup, offscreen_camera);
    }
    app.run();
}

/// Bevy на старте собирает и шейдеры, которыми мы не рисуем: отложенный свет 3D, тональную коррекцию (у 2D-камеры
/// её нет) и спрайты `Text2d`. В браузере это четверть секунды заставки у нового игрока.
fn skip_unused_shaders(app: &mut App) {
    use bevy::core_pipeline::{deferred::copy_lighting_id::init_copy_deferred_lighting_id_pipeline as light, tonemapping::prepare_view_tonemapping_pipelines as tone};
    use bevy::ecs::schedule::ScheduleCleanupPolicy::RemoveSystemsOnly;
    use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
    use bevy::sprite_render::{ExtractedSprites, queue_sprites};
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    // не нашлось после обновления Bevy — игра работает, просто заставка дольше
    let _ = render.remove_systems_in_set(RenderStartup, light, RemoveSystemsOnly);
    let _ = render.remove_systems_in_set(Render, tone, RemoveSystemsOnly);
    let _ = render.remove_systems_in_set(Render, queue_sprites, RemoveSystemsOnly);
    render.add_systems(Render, queue_sprites.in_set(RenderSystems::Queue).run_if(|s: Res<ExtractedSprites>| !s.sprites.is_empty()));
}

#[allow(clippy::too_many_arguments)]
fn screenshots(
    mut commands: Commands,
    cfg: Res<Config>,
    time: Res<Time>,
    state: Res<State<AppState>>,
    game: Res<State<Game>>,
    mut acc: Local<f32>,
    mut n: Local<u32>,
    off: Option<Res<Offscreen>>,
) {
    let Some(dir) = &cfg.screenshots else { return };
    *acc += time.delta_secs();
    if *acc < cfg.screenshot_every {
        return;
    }
    *acc = 0.0;
    *n += 1;
    let _ = std::fs::create_dir_all(dir);
    let path = format!("{}/{:04}_{:?}_{:?}.png", dir, *n, state.get(), game.get());
    let shot = off.map_or_else(Screenshot::primary_window, |o| Screenshot::image(o.0.clone()));
    commands.spawn(shot).observe(save_to_disk(path));
}

/// Без окна снимки берутся с картинки, в которую рисует камера: окно на macOS чернеет, если его перекрыть.
#[derive(Resource)]
struct Offscreen(Handle<Image>);

fn offscreen_camera(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut ui_scale: ResMut<UiScale>, mut cams: Query<(Entity, &mut Projection), With<Camera2d>>) {
    // вдвое, как на экране с Retina: на мелком снимке не разглядеть того, что видит игрок
    let (width, height) = if settings::perf_on() {
        let size = match std::env::var("CHUSHPANY_PERF_HEIGHT").as_deref() {
            Ok("720") => (1280, 720),
            Ok("1080") => (1920, 1080),
            _ => (2560, 1440),
        };
        println!("PERF target {}x{}", size.0, size.1);
        size
    } else {
        (2560, 1440)
    };
    let k = height as f32 / 720.0;
    ui_scale.0 = k;
    let img = Image::new_target_texture(width, height, bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb, None);
    let h = images.add(img);
    for (e, mut p) in &mut cams {
        commands.entity(e).insert((bevy::camera::RenderTarget::Image(h.clone().into()), IsDefaultUiCamera));
        // Сохраняем область обзора окна 1280×720 при любом разрешении замера.
        if let Projection::Orthographic(o) = &mut *p {
            o.scaling_mode = bevy::camera::ScalingMode::WindowSize;
            o.scale = 0.25 / k;
        }
    }
    commands.insert_resource(Offscreen(h));
}
