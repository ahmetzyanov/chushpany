//! Предсказание всей игры («тень»). По сети такт приходит от сервера через пинг, поэтому экран
//! отстаёт от нажатий. Здесь отдельный мир Bevy с теми же системами игры: каждый кадр в него
//! копируется подтверждённое состояние, и он прогоняет вперёд такты, которых сервер ещё не прислал:
//! свои нажатия — какие ушли, чужие — последние известные (кнопки держат, новых нажатий нет).
//! На экран возвращаются только места, картинки, видимость и надписи; до следующих тактов
//! основной мир получает их обратно. Сам основной мир не откатывается и не пересчитывается,
//! поэтому игра у игроков не разойдётся, даже если предсказание ошиблось: ошибка видна на
//! кадр-другой и исправляется настоящими тактами.
//!
//! Свой выстрел (`Shot`), родившийся в предсказании, рисуем копией, а звуки своих нажатий играем сразу
//! (настоящий такт их уже не повторит). Чего тень не показывает: прочие новые сущности (частицы,
//! новый мусоровоз) и чужие звуки — они приходят с настоящими тактами. Предсказание не идёт через смену экрана (конец раунда и т.п.).
use std::collections::HashSet;
use std::time::Duration;

use bevy::ecs::component::{ComponentId, Mutable};
use bevy::ecs::entity::{EntityHashMap, EntityHashSet};
use bevy::ecs::query::QueryBuilder;
use bevy::prelude::*;

use super::{DT_NS, Net, Phase, TickIn, predict::Predict};
use crate::audio::Sfx;
use crate::common::{Intent, Particle, Rides, Roster, Shot};
use crate::flow::{AppState, MenuInput};
use crate::minigames::Game;

/// Вперёд не дальше секунды: пинг 400 с потерями — это ~40 тактов.
const MAX_AHEAD: usize = 60;
/// Промах предсказания не больше этого (пикс игры) гасим плавно, больше — ставим сразу.
const SLIDE: f32 = 160.0;
/// Машина не успевает: столько мс без предсказания всего мира, потом пробуем снова.
const REST_MS: f64 = 5_000.0;

static ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Сейчас идут такты тени: игра не пишет в лог (иначе каждый кадр «раунд окончен»).
pub fn active() -> bool {
    ACTIVE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Метка сущности в тени: чья она копия в основном мире.
#[derive(Component, Clone, Copy)]
struct Mirror(Entity);

/// Как перенести один тип состояния в тень.
trait Kind {
    fn copy_in(&mut self, main: &mut World, sh: &mut World, map: &mut EntityHashMap<Entity>);
    /// Убрать в тени то, чего у копии в основном мире уже нет.
    fn prune(&mut self, _main: &World, _sh: &mut World) {}
    /// Сущности тени с этим типом, которых нет в основном мире (родились в предсказании).
    fn strays(&mut self, _sh: &mut World, _out: &mut Vec<Entity>) {}
}

/// Список всего, что копируется в тень. Модули игры добавляют свои типы в `sim_types`.
#[derive(Default)]
pub struct Reg(Vec<Box<dyn Kind>>);

impl Reg {
    pub fn comp<T: Component<Mutability = Mutable> + Clone>(&mut self) {
        self.comp_mapped::<T>(|_, _| {});
    }
    /// Компонент со ссылками на сущности: `fix` переводит их на сущности тени.
    pub fn comp_mapped<T: Component<Mutability = Mutable> + Clone>(&mut self, fix: fn(&mut T, &EntityHashMap<Entity>)) {
        self.0.push(Box::new(CompKind {
            id: World::register_component::<T>,
            put: Box::new(move |main, e, sh, s, map| {
                let Some(mut c) = main.get::<T>(e).cloned() else { return };
                fix(&mut c, map);
                match sh.get_mut::<T>(s) {
                    Some(mut x) => *x = c,
                    None => {
                        sh.entity_mut(s).insert(c);
                    }
                }
            }),
            main: None,
            shadow: None,
        }));
    }
    pub fn res<T: Resource + Component<Mutability = Mutable> + Clone>(&mut self) {
        self.0.push(Box::new(ResKind::<T>(|r| r.clone())));
    }
    /// Ресурс, который не меняется после запуска (картинки): копируется один раз.
    pub fn res_const<T: Resource + Component<Mutability = Mutable> + Clone>(&mut self) {
        self.0.push(Box::new(ConstKind::<T>(std::marker::PhantomData)));
    }
}

/// Типов больше сотни, поэтому всё общее работает по номеру компонента, а под каждый тип собирается
/// только `put`: иначе одна эта обвязка занимала на сайте два мегабайта.
struct CompKind {
    /// Номер компонента: в основном мире и в тени он разный.
    id: fn(&mut World) -> ComponentId,
    put: Put,
    main: Option<(ComponentId, QueryState<Entity, Without<Particle>>)>,
    shadow: Option<(ComponentId, QueryState<(Entity, &'static Mirror)>, QueryState<Entity, Without<Mirror>>)>,
}

/// Скопировать компонент сущности основного мира её копии в тени.
type Put = Box<dyn Fn(&World, Entity, &mut World, Entity, &EntityHashMap<Entity>)>;

impl CompKind {
    fn shadow(&mut self, sh: &mut World) -> &mut (ComponentId, QueryState<(Entity, &'static Mirror)>, QueryState<Entity, Without<Mirror>>) {
        self.shadow.get_or_insert_with(|| {
            let id = (self.id)(sh);
            (id, QueryBuilder::new(sh).with_id(id).build(), QueryBuilder::new(sh).with_id(id).build())
        })
    }
}

fn mirror_of(e: Entity, sh: &mut World, map: &mut EntityHashMap<Entity>) -> Entity {
    *map.entry(e).or_insert_with(|| sh.spawn(Mirror(e)).id())
}

impl Kind for CompKind {
    fn copy_in(&mut self, main: &mut World, sh: &mut World, map: &mut EntityHashMap<Entity>) {
        let (_, q) = self.main.get_or_insert_with(|| {
            let id = (self.id)(main);
            (id, QueryBuilder::new(main).with_id(id).build())
        });
        for e in q.iter(main) {
            let s = mirror_of(e, sh, map);
            (self.put)(main, e, sh, s, map);
        }
    }
    fn prune(&mut self, main: &World, sh: &mut World) {
        let Some(in_main) = self.main.as_ref().map(|m| m.0) else { return };
        let (id, mirrors, _) = self.shadow(sh);
        let gone: Vec<Entity> = mirrors.iter(sh).filter(|(_, m)| !main.get_entity(m.0).is_ok_and(|e| e.contains_id(in_main))).map(|(s, _)| s).collect();
        for s in gone {
            sh.entity_mut(s).remove_by_id(*id);
        }
    }
    fn strays(&mut self, sh: &mut World, out: &mut Vec<Entity>) {
        out.extend(self.shadow(sh).2.iter(sh));
    }
}

struct ResKind<T: Resource>(fn(&T) -> T);

impl<T: Resource + Component<Mutability = Mutable>> Kind for ResKind<T> {
    fn copy_in(&mut self, main: &mut World, sh: &mut World, _: &mut EntityHashMap<Entity>) {
        match main.get_resource::<T>() {
            Some(r) => {
                let v = (self.0)(r);
                match sh.get_resource_mut::<T>() {
                    Some(mut x) => *x = v,
                    None => sh.insert_resource(v),
                }
            }
            None => {
                sh.remove_resource::<T>();
            }
        }
    }
}

struct ConstKind<T>(std::marker::PhantomData<T>);

impl<T: Resource + Component<Mutability = Mutable> + Clone> Kind for ConstKind<T> {
    fn copy_in(&mut self, main: &mut World, sh: &mut World, _: &mut EntityHashMap<Entity>) {
        if !sh.contains_resource::<T>()
            && let Some(r) = main.get_resource::<T>()
        {
            sh.insert_resource(r.clone());
        }
    }
}

/// Родитель–ребёнок: в тени связь с копией родителя.
struct Parents(Option<QueryState<(Entity, &'static ChildOf), Without<Particle>>>);

impl Kind for Parents {
    fn copy_in(&mut self, main: &mut World, sh: &mut World, map: &mut EntityHashMap<Entity>) {
        let q = self.0.get_or_insert_with(|| main.query_filtered());
        let pairs: Vec<(Entity, Entity)> = q.iter(main).map(|(e, c)| (e, c.parent())).collect();
        for (e, p) in pairs {
            let (s, sp) = (mirror_of(e, sh, map), mirror_of(p, sh, map));
            if sh.get::<ChildOf>(s).map(|c| c.parent()) != Some(sp) {
                sh.entity_mut(s).insert(ChildOf(sp));
            }
        }
    }
}

/// Экран и мини-игра: как в основном мире, без смены (её тень не прогоняет).
struct States;

impl Kind for States {
    fn copy_in(&mut self, main: &mut World, sh: &mut World, _: &mut EntityHashMap<Entity>) {
        let (a, g) = (*main.resource::<State<AppState>>().get(), *main.resource::<State<Game>>().get());
        sh.insert_resource(State::new(a));
        sh.insert_resource(State::new(g));
        sh.insert_resource(NextState::<AppState>::Unchanged);
        sh.insert_resource(NextState::<Game>::Unchanged);
    }
}

/// Сеть в тени — только то, что читает игра (слот, в сети ли).
fn net_view(n: &Net) -> Net {
    Net { online: n.online, phase: Phase::Online, slot: n.slot, code: n.code.clone(), seed: n.seed, tick: n.tick, pings: n.pings.clone(), ..default() }
}

fn registry() -> Reg {
    let mut r = Reg::default();
    r.comp::<Transform>();
    r.comp::<GlobalTransform>();
    r.comp::<Visibility>();
    r.comp::<Sprite>();
    r.comp::<Text>();
    r.comp::<Text2d>();
    r.0.push(Box::new(Parents(None)));
    r.0.push(Box::new(States));
    r.0.push(Box::new(ResKind::<Net>(net_view)));
    r.res::<crate::settings::Settings>();
    r.res_const::<crate::art::Art>();
    crate::common::sim_types(&mut r);
    crate::flow::sim_types(&mut r);
    crate::lobby::sim_types(&mut r);
    crate::minigames::sim_types(&mut r);
    r
}

/// Мир-тень и всё, что нужно для копирования.
struct Shadow {
    app: App,
    reg: Reg,
    map: EntityHashMap<Entity>,
    /// Где играем: при смене экрана или игры проверяем, тянет ли машина.
    scene: (AppState, Game),
    slow: u8,
    /// Упало в этой игре: до её конца без предсказания.
    off: bool,
    /// Машина не успевала: до какого времени (`ws::clock_ms`) отдыхаем.
    rest: f64,
    /// Что показали на экране: такт и места чушпанов (номер игрока → место). Сверяем, когда такт придёт.
    shown: std::collections::VecDeque<(u32, Vec<(usize, Vec2)>)>,
    /// Что показывать до следующего прогона.
    view: View,
    /// Промах предсказания (новый прогон показал не там, где старый на тот же миг): не прыгаем,
    /// а гасим за ~0,1 с, как поправку в Photon Quantum.
    err: EntityHashMap<Vec2>,
}

/// Итог прогона тени: чем такт T отличается от основного мира и что едет к такту T+1.
#[derive(Default)]
struct View {
    tf: Vec<(Entity, Transform)>,
    sprite: Vec<(Entity, Sprite)>,
    vis: Vec<(Entity, Visibility)>,
    text: Vec<(Entity, Text)>,
    text2d: Vec<(Entity, Text2d)>,
    rides: Vec<(Entity, Rides)>,
    /// (сущность, место на T, место на T+1) — между ними сглаживаем по доле такта.
    ahead: Vec<(Entity, Vec3, Vec3)>,
    /// Всё, что рисует тень (кроме чужих чушпанов).
    cover: EntityHashSet,
    /// Свои выстрелы, которых в основном мире ещё нет: картинка, место на T и на T+1.
    ghosts: Vec<(Sprite, Transform, Vec3)>,
    /// С каким зажатым посчитан T+1.
    next: Option<Intent>,
}

/// Для лога: сколько кадров предсказано, сколько на это ушло мс и тактов тени.
#[derive(Resource, Default)]
pub struct Stats {
    pub frames: u32,
    pub ms: f32,
    pub ticks: u32,
    pub entities: u32,
    /// Промах показанного: (свой, чужие) — сумма пикселей и сколько сверили.
    pub own: (f32, u32),
    pub others: (f32, u32),
}

/// Что подменили в основном мире на этот кадр: вернуть до тактов.
#[derive(Resource, Default)]
pub struct Shown {
    tf: Vec<(Entity, Transform)>,
    sprite: Vec<(Entity, Sprite)>,
    vis: Vec<(Entity, Visibility)>,
    text: Vec<(Entity, Text)>,
    text2d: Vec<(Entity, Text2d)>,
    rides: Vec<(Entity, Rides)>,
    ghosts: Vec<Entity>,
}

fn build(main: &World) -> Shadow {
    let mut app = App::new();
    // системы, которым в тени чего-то нет (окна, звука, ввода), просто не идут
    app.set_error_handler(bevy::ecs::error::ignore);
    app.add_plugins((bevy::app::TaskPoolPlugin::default(), bevy::state::app::StatesPlugin))
        .insert_resource(main.resource::<crate::flow::Config>().clone())
        .add_message::<crate::audio::Sfx>()
        // Без очереди пространственных звуков Bevy пропускает lobby::visuals вместе с переносом игрока.
        .add_message::<crate::audio::SfxAt>()
        .add_plugins((crate::common::CommonPlugin, crate::flow::FlowPlugin, crate::lobby::LobbyPlugin, crate::minigames::MiniGamesPlugin, super::NetPlugin));
    app.finish();
    app.cleanup();
    for (_, s) in app.world_mut().resource_mut::<Schedules>().iter_mut() {
        s.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
    }
    Shadow { app, reg: registry(), map: default(), scene: (AppState::Boot, Game::None), slow: 0, off: false, rest: 0.0, shown: default(), view: default(), err: default() }
}

/// До тактов: вернуть основному миру его настоящие места и картинки.
pub fn restore(world: &mut World) {
    let Some(mut s) = world.get_resource_mut::<Shown>() else { return };
    let s = std::mem::take(&mut *s);
    fn back<T: Component<Mutability = Mutable>>(world: &mut World, v: Vec<(Entity, T)>) {
        for (e, t) in v {
            if let Some(mut x) = world.get_mut::<T>(e) {
                *x = t;
            }
        }
    }
    back(world, s.tf);
    back(world, s.sprite);
    back(world, s.vis);
    back(world, s.text);
    back(world, s.text2d);
    back(world, s.rides);
    for e in s.ghosts {
        world.try_despawn(e).ok();
    }
}

/// Нажатия своего игрока по тактам вперёд: какие ушли на сервер и ещё не вернулись.
/// Неучтённые нажатия — по одному на такт: так их берёт сервер. Последние `sent` ушли в этом кадре:
/// с их номером, чтобы сыграть их звуки.
fn own_ticks(p: &Predict, sent: usize) -> Vec<(Intent, Option<u16>)> {
    let old = p.unacked().count().saturating_sub(sent);
    p.unacked().enumerate().map(|(k, (seq, it, _))| (*it, (k >= old).then_some(*seq))).take(MAX_AHEAD).collect()
}

/// Кадр экрана для тени: было ли новое (такт, сколько нажатий ушло), что зажато сейчас (`None` —
/// без сглаживания), доля такта до следующего нажатия, точек экрана в пикселе игры, длина кадра.
pub struct Now {
    pub ticked: bool,
    pub sent: u32,
    pub next: Option<Intent>,
    pub t: f32,
    pub k: f32,
    pub dt: f32,
}

/// После тактов кадра: показать предсказанное. Тень прогоняется, только когда есть новое: пришёл такт,
/// ушло нажатие или сменилось зажатое; между этим экран рисует запомненное. false — не вышло (рисуем как есть).
pub fn predict(world: &mut World, now: Now) -> bool {
    let Now { ticked, sent, next, t, k, dt } = now;
    let scene = (*world.resource::<State<AppState>>().get(), *world.resource::<State<Game>>().get());
    if !matches!(scene.0, AppState::Lobby | AppState::MiniGame) {
        return false;
    }
    let own = own_ticks(world.resource::<Predict>(), sent as usize);
    if own.is_empty() {
        return false;
    }
    let mut sh = match world.remove_non_send::<Shadow>() {
        Some(s) => s,
        None => build(world),
    };
    let moved = sh.scene != scene;
    if moved {
        sh.scene = scene;
        sh.slow = 0;
        sh.off = false;
        sh.shown.clear();
    }
    let resting = super::ws::clock_ms() as f64 <= sh.rest;
    let held = |i: Option<Intent>| i.map(|i| (i.mv, i.aim, i.action_held, i.alt_held, i.duck, i.ads));
    let same = held(sh.view.next) == held(next);
    let stale = ticked || sent > 0 || moved || !same || sh.view.cover.is_empty();
    let fade = (-12.0 * dt).exp();
    sh.err.retain(|_, e| {
        *e *= fade;
        e.length() > 0.01
    });
    // где старый прогон рисовал бы сейчас: каждое ушедшее нажатие сдвигает его такт T на один.
    // Сменилась стрелка — свой чушпан не промахнулся: новое показываем сразу, иначе на развороте пару кадров едет по старой
    let me = super::predict::mine(world).map(|m| m.0);
    let was: Vec<(Entity, Vec2)> = if stale && next.is_some() && !moved { sh.view.ahead.iter().filter(|a| same || Some(a.0) != me).filter_map(|&(e, ..)| place(&sh.view, world, e, t + sent as f32).map(|p| (e, p))).collect() } else { vec![] };
    // ошибка в тени не должна ронять игру: на компьютере ловим и выключаем предсказание
    // (в браузере паника не ловится — там полагаемся на прогоны всех игр по сети)
    if stale && !sh.off && !resting {
        let known = std::mem::take(&mut sh.view.cover);
        check(world, &mut sh);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(world, &mut sh, &own, next)));
        if r.is_err() {
            ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
            error!("Предсказание упало в {:?}, выключаю", sh.scene);
            sh.off = true;
        }
        for (e, p) in was {
            let Some(q) = place(&sh.view, world, e, t) else { continue };
            let far = if world.resource::<super::smooth::Smooth>().jumped(e) { super::smooth::JUMP } else { SLIDE };
            let err = sh.err.entry(e).or_default();
            *err = if (*err + p - q).length() < far { *err + p - q } else { Vec2::ZERO };
        }
        // чужой выстрел: вылетает из руки и быстро догоняет предсказанное место, а не возникает посреди двора
        let i = world.resource::<Roster>().me();
        let mut q = world.query::<(Entity, &Shot, &Transform)>();
        let new: Vec<(Entity, Vec2)> = q.iter(world).filter(|(e, s, _)| Some(s.0) != i && !known.contains(e)).map(|(e, _, t)| (e, t.translation.truncate())).collect();
        for (e, p) in new {
            if let Some(q) = place(&sh.view, world, e, t) {
                sh.err.insert(e, p - q);
            }
        }
    }
    let shown = !sh.off && !resting;
    if shown {
        show(world, &sh.view, &sh.err, t, k);
    } else {
        sh.view = View::default();
    }
    world.insert_non_send(sh);
    shown
}

/// Один такт тени: свой — `mine`, чужих не угадываем — стоят, где их оставил последний такт
/// (на экране они по настоящим тактам).
fn step(w: &mut World, last: &[(u8, Intent)], slot: u8, t: u32, mine: Intent) {
    let mine = Intent { lag: super::lag(t, mine.lag), ..mine };
    // за рулём газ держат долго: фургон угадываем с ним, иначе всех в нём дёргает
    let drives = *w.resource::<State<Game>>().get() == Game::Neglushi;
    let inputs = last.iter().map(|(s, i)| (*s, if *s == slot { mine } else if drives { i.held() } else { Intent { mv: Vec2::ZERO, ..i.held() } })).collect();
    *w.resource_mut::<TickIn>() = TickIn { tick: t, inputs, ..default() };
    let mut time = Time::<()>::default();
    time.advance_to(Duration::from_nanos(DT_NS * (t - 1) as u64));
    time.advance_to(Duration::from_nanos(DT_NS * t as u64));
    w.insert_resource(time);
    w.insert_resource(MenuInput::default());
    w.run_schedule(Update);
}

/// Дальше смена экрана: её покажут настоящие такты.
fn changing(w: &World) -> bool {
    !matches!(*w.resource::<NextState<AppState>>(), NextState::Unchanged) || !matches!(*w.resource::<NextState<Game>>(), NextState::Unchanged)
}

fn run(main: &mut World, sh: &mut Shadow, own: &[(Intent, Option<u16>)], next: Option<Intent>) {
    let started = bevy::platform::time::Instant::now();
    let Shadow { app, reg, map, view, .. } = sh;
    let w = app.world_mut();
    // 1. тень = основной мир
    let mut strays = vec![];
    for k in reg.0.iter_mut() {
        k.strays(w, &mut strays);
    }
    for e in strays {
        w.try_despawn(e).ok();
    }
    map.retain(|e, s| {
        let keep = main.get_entity(*e).is_ok();
        if !keep || w.get_entity(*s).is_err() {
            w.try_despawn(*s).ok();
            return false;
        }
        true
    });
    for k in reg.0.iter_mut() {
        k.copy_in(main, w, map);
    }
    for k in reg.0.iter_mut() {
        k.prune(main, w);
    }
    // 2. такты вперёд: свои — ушедшие нажатия, по одному на такт
    ACTIVE.store(true, std::sync::atomic::Ordering::Relaxed);
    let (slot, tick) = { let n = main.resource::<Net>(); (n.slot, n.tick) };
    let mut last = main.resource::<TickIn>().inputs.clone();
    if !last.iter().any(|(s, _)| *s == slot) {
        last.push((slot, Intent::default()));
    }
    let mut t = tick;
    let mut ended = false;
    for (mine, fresh) in own {
        t += 1;
        w.resource_mut::<Messages<Sfx>>().clear();
        step(w, &last, slot, t, *mine);
        // только что нажал — звук сразу; таймеры, победы и прочее ждут настоящего такта
        if let (Some(seq), true) = (fresh, mine.any()) {
            let own = |s: &Sfx| matches!(s, Sfx::Jump | Sfx::Shot(_) | Sfx::Slash | Sfx::Whoosh | Sfx::Hit | Sfx::Click | Sfx::Slip | Sfx::Splat);
            let s: Vec<Sfx> = w.resource_mut::<Messages<Sfx>>().drain().filter(own).collect();
            if !s.is_empty() {
                main.write_message_batch(s.iter().copied());
                main.resource_mut::<Predict>().early.push((*seq, s));
            }
        }
        if changing(w) {
            ended = true;
            break;
        }
    }
    let mut q = w.query::<(&crate::common::Critter, &Transform)>();
    let at: Vec<(usize, Vec2)> = q.iter(w).map(|(c, t)| (c.player, t.translation.truncate())).collect();
    sh.shown.push_back((t, at));
    if sh.shown.len() > 120 {
        sh.shown.pop_front();
    }
    // 3. что показать с такта T
    let mut at = EntityHashMap::default();
    *view = capture(main, w, &mut at);
    // снаряд в предсказании уже попал — на старом месте его не показываем
    let mut q = main.query_filtered::<Entity, With<Shot>>();
    for e in q.iter(main).filter(|e| map.get(e).is_some_and(|s| w.get_entity(*s).is_err())) {
        view.vis.push((e, Visibility::Hidden));
        view.cover.insert(e);
    }
    let me = main.resource::<Roster>().me();
    let mut q = w.query_filtered::<(Entity, &Shot, &Sprite, &Transform), Without<Mirror>>();
    let born: Vec<(Entity, Sprite, Transform)> = q.iter(w).filter(|(_, s, ..)| Some(s.0) == me).map(|(e, _, s, t)| (e, s.clone(), *t)).collect();
    // 4. и ещё такт с тем, что зажато сейчас: к нему картинка едет до следующего нажатия
    let mut ran = t - tick;
    if let (Some(it), false) = (next, ended) {
        ran += 1;
        step(w, &last, slot, t + 1, it);
        let mut q = w.query::<(&Mirror, &Transform)>();
        for (m, tf) in q.iter(w) {
            if let Some(&p) = at.get(&m.0)
                && p != tf.translation
            {
                view.ahead.push((m.0, p, tf.translation));
            }
        }
    }
    view.ghosts = born.into_iter().map(|(e, s, tf)| (s, tf, w.get::<Transform>(e).map_or(tf.translation, |t| t.translation))).collect();
    view.next = next;
    ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
    // сообщения из предсказания в следующий кадр не тянем
    for _ in 0..2 {
        let _ = w.try_run_schedule(First);
    }
    // медленная машина: три тяжёлых прогона подряд — отдыхаем без предсказания всего мира
    let ms = started.elapsed().as_secs_f32() * 1000.0;
    let entities = sh.app.world().entities().len();
    let mut st = main.get_resource_or_insert_with(Stats::default);
    st.frames += 1;
    st.ms += ms;
    st.ticks += ran;
    st.entities = entities;
    sh.slow = if ms > 8.0 { sh.slow + 1 } else { 0 };
    if sh.slow >= 3 {
        warn!("Предсказание: {ms:.1} мс за прогон в {:?}, отдыхаю", sh.scene);
        sh.slow = 0;
        sh.rest = super::ws::clock_ms() as f64 + REST_MS;
    }
}

/// Такт пришёл: насколько показанное тогда разошлось с настоящим.
fn check(main: &mut World, sh: &mut Shadow) {
    let tick = main.resource::<Net>().tick;
    while sh.shown.front().is_some_and(|s| s.0 < tick) {
        sh.shown.pop_front();
    }
    if sh.shown.front().is_none_or(|s| s.0 != tick) {
        return;
    }
    let (_, at) = sh.shown.pop_front().unwrap();
    let me = main.resource::<crate::common::Roster>().me();
    let lobby = sh.scene.0 == AppState::Lobby;
    let mut q = main.query::<(&crate::common::Critter, &Transform, Has<crate::common::YouMarker>)>();
    let real: Vec<(usize, Vec2, bool)> = q.iter(main).map(|(c, t, y)| (c.player, t.translation.truncate(), if lobby { y } else { Some(c.player) == me })).collect();
    let mut st = main.get_resource_or_insert_with(Stats::default);
    for (p, pos, mine) in real {
        // в подвале у всех один номер: сверяем по самому близкому
        let Some(d) = at.iter().filter(|a| a.0 == p).map(|a| a.1.distance(pos)).min_by(f32::total_cmp) else { continue };
        let e = if mine { &mut st.own } else { &mut st.others };
        e.0 += d;
        e.1 += 1;
    }
}

/// Что показать с такта T: чем тень отличается от основного мира, кроме чужих чушпанов.
/// Чужие — как в CS: по настоящим тактам, чуть в прошлом, зато ровно. Угаданные прыгают, стоит
/// игроку повернуть: его нажатие идёт к нам пинг. `at` — места на T всего, что рисует тень.
fn capture(main: &mut World, sh: &mut World, at: &mut EntityHashMap<Vec3>) -> View {
    let me = super::predict::mine(main).map(|m| m.0);
    let mut q = main.query::<(Entity, &crate::common::Critter, Option<&Children>)>();
    let others: HashSet<Entity> = q.iter(main).filter(|(e, ..)| Some(*e) != me).flat_map(|(e, _, ch)| std::iter::once(e).chain(ch.into_iter().flat_map(|c| c.iter()))).collect();
    let mut v = View::default();
    let mut q = sh.query::<(&Mirror, Option<&Transform>, Option<&Sprite>, Option<&Visibility>, Option<&Text>, Option<&Text2d>, Option<&Rides>)>();
    for (m, tf, sprite, vis, text, text2d, rides) in q.iter(sh) {
        let e = m.0;
        if others.contains(&e) {
            continue;
        }
        v.cover.insert(e);
        if let Some(tf) = tf {
            at.insert(e, tf.translation);
        }
        diff(main, e, tf, &mut v.tf, |a, b| a == b);
        diff(main, e, sprite, &mut v.sprite, same_sprite);
        diff(main, e, vis, &mut v.vis, |a, b| a == b);
        diff(main, e, text, &mut v.text, |a, b| a == b);
        diff(main, e, text2d, &mut v.text2d, |a, b| a.0 == b.0);
        diff(main, e, rides, &mut v.rides, |a, b| a == b);
    }
    v
}

fn same_sprite(a: &Sprite, b: &Sprite) -> bool {
    a.image == b.image && a.flip_x == b.flip_x && a.flip_y == b.flip_y && a.color == b.color && a.custom_size == b.custom_size && a.rect == b.rect && a.texture_atlas.as_ref().map(|t| t.index) == b.texture_atlas.as_ref().map(|t| t.index)
}

fn diff<T: Component + Clone>(main: &World, e: Entity, new: Option<&T>, out: &mut Vec<(Entity, T)>, same: fn(&T, &T) -> bool) {
    let (Some(new), Some(cur)) = (new, main.get::<T>(e)) else { return };
    if !same(cur, new) {
        out.push((e, new.clone()));
    }
}

/// Где тень рисует `e` на доле `t` между T и T+1; без поправки и точки экрана. Прыжок не едет: до T+1 — на старом
/// месте, с T+1 — уже на новом. Иначе следующий прогон примет сам прыжок за промах и повезёт метку через двор.
fn at_t(v: &View, e: Entity, t: f32) -> Option<Vec3> {
    let &(_, a, b) = v.ahead.iter().find(|x| x.0 == e)?;
    let jump = a.truncate().distance(b.truncate()) > super::smooth::JUMP;
    Some(match jump {
        true if t < 1.0 => a,
        true => b,
        false => a.lerp(b, t),
    })
}

fn place(v: &View, main: &World, e: Entity, t: f32) -> Option<Vec2> {
    let tf = || v.tf.iter().find(|x| x.0 == e).map(|x| x.1.translation).or_else(|| main.get::<Transform>(e).map(|t| t.translation));
    at_t(v, e, t).or_else(tf).map(|p| p.truncate())
}

/// Подменить на кадр: такт T, а что едет — точка между T и T+1 на доле `t`, с поправкой, до точки экрана.
fn show(main: &mut World, v: &View, err: &EntityHashMap<Vec2>, t: f32, k: f32) {
    let mut shown = Shown::default();
    let mut tfs: EntityHashMap<Transform> = v.tf.iter().copied().collect();
    let moving: EntityHashSet = v.ahead.iter().map(|x| x.0).chain(err.keys().copied()).collect();
    for e in moving {
        let Some(mut tf) = tfs.get(&e).copied().or_else(|| main.get::<Transform>(e).copied()) else { continue };
        let p = at_t(v, e, t).unwrap_or(tf.translation) + err.get(&e).copied().unwrap_or_default().extend(0.0);
        tf.translation = super::smooth::snap(p.truncate(), k).extend(p.z);
        tfs.insert(e, tf);
    }
    for (e, tf) in &tfs {
        swap(main, *e, Some(tf), &mut shown.tf, |a, b| a == b);
    }
    for (e, s) in &v.sprite {
        swap(main, *e, Some(s), &mut shown.sprite, same_sprite);
    }
    for (e, s) in &v.vis {
        swap(main, *e, Some(s), &mut shown.vis, |a, b| a == b);
    }
    for (e, s) in &v.text {
        swap(main, *e, Some(s), &mut shown.text, |a, b| a == b);
    }
    for (e, s) in &v.text2d {
        swap(main, *e, Some(s), &mut shown.text2d, |a, b| a.0 == b.0);
    }
    for (e, r) in &v.rides {
        swap(main, *e, Some(r), &mut shown.rides, |a, b| a == b);
    }
    for (s, tf, b) in &v.ghosts {
        let p = tf.translation.lerp(*b, t);
        let tf = Transform { translation: super::smooth::snap(p.truncate(), k).extend(p.z), ..*tf };
        shown.ghosts.push(main.spawn((s.clone(), tf)).id());
    }
    main.insert_resource(shown);
    main.resource_mut::<super::smooth::Covered>().0.extend(v.cover.iter().copied());
}

fn swap<T: Component<Mutability = Mutable> + Clone>(main: &mut World, e: Entity, new: Option<&T>, saved: &mut Vec<(Entity, T)>, same: fn(&T, &T) -> bool) {
    let (Some(new), Some(mut cur)) = (new, main.get_mut::<T>(e)) else { return };
    if !same(&cur, new) {
        saved.push((e, cur.clone()));
        *cur = new.clone();
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub fn client(state: AppState) -> App {
        use crate::art;
        let mut seed = World::new();
        seed.init_resource::<crate::flow::Config>();
        let mut app = build(&seed).app;
        let main = app.world_mut();
        // В основной игре эту очередь создаёт SfxPlugin.
        main.init_resource::<Messages<crate::audio::SfxAt>>();
        main.insert_resource(State::new(state));
        main.resource_mut::<Net>().online = true;
        let mut images = Assets::default();
        let mut loader = art::ArtLoader::new(&images);
        main.insert_resource(art::build_art(&mut images, &mut default(), &mut loader));
        main.insert_resource(images);
        main.insert_resource(loader);
        app
    }

    /// Первый шаг в подвале виден до ответа сервера. Подтверждённая позиция при этом не меняется.
    #[test]
    fn lobby_predicts_first_step() {
        use crate::{lobby::LobbySim, net::proto::Joined};

        let mut app = client(AppState::Lobby);
        let main = app.world_mut();
        let mut sim = LobbySim::new(default(), 1);
        sim.join(&Joined { slot: 0, name: "Я".into(), character: 0, hat: 0 });
        sim.players.truncate(1);
        let idle = Intent { aim: crate::minigames::paintball::pack(Vec2::ZERO), ..default() };
        main.insert_resource(sim);
        step(main, &[(0, default())], 0, 1, idle);
        let (me, start, _) = super::super::predict::mine(main).unwrap();

        let mut shadow = build(main);
        for key in [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD] {
            let mut keys = ButtonInput::default();
            keys.press(key);
            let walk = Intent { aim: idle.aim, ..crate::flow::keyboard_intent(Game::Paintball, &default(), &keys, &default()) };
            let mut expected = main.resource::<LobbySim>().clone();
            expected.step(|_| walk, Duration::from_nanos(DT_NS).as_secs_f32());
            let end = expected.players[0].pos;
            assert_ne!(end, start, "{key:?}");
            // Между отправками уже видна половина шага, сразу после отправки — весь.
            for (sent, t, target) in [(idle, 0.5, start.midpoint(end)), (walk, 0., end)] {
                run(main, &mut shadow, &[(sent, None)], Some(walk));
                show(main, &shadow.view, &default(), t, 1000.);
                let shown = main.get::<Transform>(me).unwrap().translation.truncate();
                assert!(shown.distance(target) < 0.001, "{key:?}: {start:?} -> {shown:?}, ожидали {target:?}");
                assert_eq!(main.resource::<LobbySim>().players[0].pos, start);
                restore(main);
                assert_eq!(main.get::<Transform>(me).unwrap().translation.truncate(), start);
            }
        }
    }

    /// До прихода нового такта одно нажатие уже меняет место своего игрока на экране.
    #[test]
    fn minigames_predict_first_step() {
        use crate::common::{Effects, GameRng, PlayerInfo, RoundClock};
        use crate::space::{Depth3d, Ghost3d, Sheet3d};
        use Game::*;

        for g in [
            Kroty, Kucha, Fortochka, Shelkovitsa, Pochta, Shashlyk, Raid, Stometrovka, Palych, Vyshibaly, Futbol,
            Musorovoz, Taburetki, Paintball, Petarda, Balkon, Zelenka, Dvoyniki, Shukher, Luzha, Nozhichki, Neglushi,
        ] {
            let mut app = client(AppState::MiniGame);
            let main = app.world_mut();
            main.init_resource::<Assets<Mesh>>();
            main.init_resource::<Assets<Sheet3d>>();
            main.init_resource::<Assets<Depth3d>>();
            main.init_resource::<Assets<Ghost3d>>();
            main.insert_resource(GameRng(rand::SeedableRng::seed_from_u64(42)));
            main.insert_resource(State::new(g));
            main.insert_resource(RoundClock { limit: g.info().limit, ..default() });
            // Первый игрок на балконе стреляет, а на рынке ждёт. Ходим вторым; в фургоне двое сидят — там третьим.
            let last = if g == Neglushi { 2 } else { 1 };
            main.resource_mut::<Net>().slot = last;
            main.resource_mut::<Roster>().players = (0..=last as usize).map(|i| PlayerInfo {
                name: i.to_string(), character: i, hat: 0, is_bot: false, caps: 0, mess: 0,
                color: Color::WHITE, slot: Some(i as u8), you: i == last as usize,
            }).collect();
            main.insert_resource(Effects::new(last as usize + 1));
            main.run_schedule(OnEnter(g));
            let idle = Intent { aim: crate::minigames::paintball::pack(Vec2::ZERO), ..default() };
            let all: Vec<_> = (0..=last).map(|i| (i, idle)).collect();
            step(main, &all, 1, 1, idle);
            let (me, _, _) = super::super::predict::mine(main).unwrap_or_else(|| panic!("{g:?}: нет игрока"));
            let mut shadow = build(main);
            let mut first = |it: Intent| {
                run(main, &mut shadow, &[(it, Option::None)], Some(it));
                show(main, &shadow.view, &default(), 0., 1000.);
                let pos = main.get::<Transform>(me).unwrap().translation.truncate();
                restore(main);
                pos
            };
            let rest = first(idle);
            // На старте можно упираться в стену, а на крышах ходят только по горизонтали.
            let moved = [KeyCode::KeyD, KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS].into_iter().any(|key| {
                let mut keys = ButtonInput::default();
                keys.press(key);
                let it = crate::flow::keyboard_intent(g, &default(), &keys, &default());
                it.mv != Vec2::ZERO && first(Intent { aim: idle.aim, ..it }).distance(rest) > 0.01
            });
            assert!(moved, "{g:?}: стоит на месте");
        }
    }

    #[derive(Component, Clone, PartialEq, Debug)]
    struct Hp(i32);
    #[derive(Component, Clone)]
    struct Aim(Entity);

    /// Копия в тени повторяет основной мир: новое появляется, изменённое меняется, снятое снимается,
    /// ссылки ведут на копии, частицы не едут, а родившееся в самой тени находится отдельно.
    #[test]
    fn copies_follow_main() {
        let (mut main, mut sh, mut map) = (World::new(), World::new(), EntityHashMap::default());
        // в мирах разный порядок типов: номера компонентов не совпадают
        sh.register_component::<Aim>();
        let mut reg = Reg::default();
        reg.comp::<Hp>();
        reg.comp_mapped::<Aim>(|a, m| a.0 = m[&a.0]);
        let mut sync = |main: &mut World, sh: &mut World| {
            reg.0.iter_mut().for_each(|k| k.copy_in(main, sh, &mut map));
            reg.0.iter_mut().for_each(|k| k.prune(main, sh));
            let mut out = vec![];
            reg.0.iter_mut().for_each(|k| k.strays(sh, &mut out));
            (map.clone(), out)
        };
        let a = main.spawn(Hp(1)).id();
        let b = main.spawn((Hp(2), Aim(a))).id();
        let dust = main.spawn((Hp(3), Particle { vel: Vec2::ZERO, life: 1.0, gravity: 0.0 })).id();
        let (m, out) = sync(&mut main, &mut sh);
        assert!(out.is_empty() && !m.contains_key(&dust) && m.len() == 2);
        assert_eq!((sh.get::<Hp>(m[&a]), sh.get::<Hp>(m[&b])), (Some(&Hp(1)), Some(&Hp(2))));
        assert_eq!(sh.get::<Aim>(m[&b]).unwrap().0, m[&a]);

        *main.get_mut::<Hp>(a).unwrap() = Hp(7);
        main.entity_mut(b).remove::<Hp>();
        let late = main.spawn(Hp(9)).id();
        sh.get_mut::<Hp>(m[&a]).unwrap().0 = -5; // тень уехала вперёд — вернётся к настоящему
        let born = sh.spawn(Hp(0)).id();
        let (m, out) = sync(&mut main, &mut sh);
        assert_eq!((sh.get::<Hp>(m[&a]), sh.get::<Hp>(m[&b]), sh.get::<Hp>(m[&late])), (Some(&Hp(7)), None, Some(&Hp(9))));
        assert!(sh.get::<Aim>(m[&b]).is_some());
        assert_eq!(out, [born]);
    }

    /// Метка прыгнула к другому чушпану: следующий прогон видит её там же, где старый, и гасить нечего.
    #[test]
    fn jump_is_not_a_miss() {
        let mut w = World::new();
        let e = w.spawn_empty().id();
        let view = |b: f32| View { ahead: vec![(e, Vec3::ZERO, Vec3::X * b)], ..default() };
        assert_eq!([0.5, 1.5].map(|t| at_t(&view(40.0), e, t).unwrap().x), [0.0, 40.0]);
        assert_eq!([0.5, 1.5].map(|t| at_t(&view(2.0), e, t).unwrap().x), [1.0, 3.0]);
    }

    /// Всё состояние игры, что объявлено в модулях логики, должно копироваться в тень:
    /// забытый тип даёт предсказание от устаревших данных, а по сети — дёрганье.
    #[test]
    fn every_sim_type_registered() {
        let re = |s: &str| -> Vec<String> {
            let mut out = Vec::new();
            let mut derive = false;
            for line in s.lines().map(str::trim) {
                if line.starts_with("#[derive(") {
                    derive = line.contains("Component") || line.contains("Resource");
                    continue;
                }
                if derive && !line.starts_with("#[") {
                    let w: Vec<&str> = line.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty()).collect();
                    if let Some(i) = w.iter().position(|w| *w == "struct" || *w == "enum") {
                        out.push(w[i + 1].to_string());
                    }
                    derive = false;
                }
            }
            out
        };
        let mut files = vec!["src/common.rs".to_string(), "src/lobby.rs".into(), "src/flow.rs".into()];
        for e in std::fs::read_dir("src/minigames").unwrap() {
            files.push(e.unwrap().path().to_string_lossy().into_owned());
        }
        let mut missing = Vec::new();
        for f in &files {
            let s = std::fs::read_to_string(f).unwrap();
            for t in re(&s) {
                // StartMatch<T> — обобщённый, его тип задаёт сервер, а не логика
                if t != "StartMatch" && !s.contains(&format!("::<{t}>")) {
                    missing.push(format!("{f}: {t}"));
                }
            }
        }
        assert!(missing.is_empty(), "не зарегистрированы в sim_types: {missing:?}");
    }
}
