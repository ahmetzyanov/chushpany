//! Общие штуки для всех мини-игр: игроки, намерения (ввод), подлянки-эффекты,
//! зверёк с анимациями и шапкой, частицы, сортировка по глубине, случайность.
use bevy::ecs::schedule::ScheduleLabel;
use bevy::math::ops;
use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::art::{carry_pose, cell_point, frame, hat_pose, Art, Sheet, CELL, FOOT};
use bevy::sprite::Anchor;
use crate::audio::Sfx;
use crate::palette;

/// Размер «экрана» игры в мировых единицах (пикселях).
pub const W: f32 = 320.0;
pub const H: f32 = 180.0;
pub const HALF_W: f32 = W / 2.0;
pub const HALF_H: f32 = H / 2.0;

/// Раз в кадр экрана, после тактов: украшения по настоящему времени (частицы, стрелка «это ты»).
/// Логики игры здесь нет — по сети кадры у всех разные.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub struct EachFrame;

// ---------------------------------------------------------------- игроки

#[derive(Clone, Debug)]
pub struct PlayerInfo {
    pub name: String,
    pub character: usize,
    pub hat: usize,
    pub is_bot: bool,
    /// Крышечки.
    pub caps: i32,
    /// Сколько раз был последним: от этого он всё грязнее.
    pub mess: u32,
    pub color: Color,
    /// Слот игрока в подвале (люди); у ботов None.
    pub slot: Option<u8>,
    /// Это игрок за этим экраном: подсветка, стрелка «это ты», подписи в HUD. На игру не влияет.
    pub you: bool,
}

/// Состав матча: сначала люди из подвала, потом боты.
#[derive(Resource, Clone, Default)]
pub struct Roster {
    pub players: Vec<PlayerInfo>,
}

impl Roster {
    pub fn len(&self) -> usize {
        self.players.len()
    }
    pub fn is_empty(&self) -> bool {
        self.players.is_empty()
    }
    pub fn ids(&self) -> std::ops::Range<usize> {
        0..self.players.len()
    }
    /// Номер игрока за этим экраном (для подписей «ты»).
    pub fn me(&self) -> Option<usize> {
        self.players.iter().position(|p| p.you)
    }
    /// Номер в составе по слоту из подвала.
    pub fn index_of(&self, slot: u8) -> Option<usize> {
        self.players.iter().position(|p| p.slot == Some(slot))
    }
}

/// Сила ботов.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Difficulty {
    Easy,
    #[default]
    Normal,
    Hard,
}

#[derive(Resource, Clone, Default)]
pub struct BotSkill {
    /// 0.0..1.0 на каждого игрока: точность, реакция. Для человека не используется.
    pub skill: Vec<f32>,
}

impl BotSkill {
    pub fn get(&self, i: usize) -> f32 {
        self.skill.get(i).copied().unwrap_or(0.6)
    }
}

// ---------------------------------------------------------------- ввод

/// Что игрок хочет сделать в этом кадре. Заполняется вводом с клавиатуры для людей
/// и ИИ мини-игры для ботов. Мини-игры читают ТОЛЬКО это, никогда клавиатуру напрямую,
/// так что ботов и (потом) сеть можно подключать без правок мини-игр.
#[derive(Clone, Copy, Debug, Default)]
pub struct Intent {
    /// Направление движения. Длина обычно 0..1, после эффектов до 1.3. Не нормализуйте.
    pub mv: Vec2,
    /// Основное действие (Пробел / J): нажато в этом кадре.
    pub action: bool,
    /// Основное действие удерживается.
    pub action_held: bool,
    /// Второе действие (Shift / K): нажато в этом кадре. В подвале — взять, открыть (E).
    pub alt: bool,
    pub alt_held: bool,
    /// «Стрелка»: прыжок (с разбега — нырок) нажат; присед (с разбега — подкат, он есть и в «Футболе») зажат.
    pub jump: bool,
    pub duck: bool,
    /// Там же: перезарядка нажата (в «Сёрфе» и «На крыльях» — вернуться на трассу); взять основной ствол или пистолет (оба сразу — тот, что не в лапах); прицел у глаза удерживается.
    pub reload: bool,
    pub main: bool,
    pub side: bool,
    /// Там же: достать нож; покрутить то, что в лапах, — это видят все.
    pub knife: bool,
    pub show: bool,
    pub ads: bool,
    /// Прицел мышью, по осям −1..1 («Балкон»). Едет в тех же байтах, что `mv`, поэтому вместе с ним не бывает.
    pub aim: Vec2,
    /// Куда смотрит из глаз, пока ходит через `mv`: 1..=63 по кругу, 0 — вид со стороны. Туда толкает и бьёт (`facing`).
    /// Едет в свободных битах, где у `aim` доли, поэтому с ним не бывает: игры с `aim` его не читают.
    pub look: u8,
    /// Чужих игрок видел столько тактов назад (по сети; без сети и у ботов 0). См. `Trail`.
    pub lag: u8,
}

impl Intent {
    /// Поворот головы → `look`.
    pub fn look(yaw: f32) -> u8 {
        (yaw / std::f32::consts::TAU * 63.0).round().rem_euclid(63.0) as u8 + 1
    }
    /// Куда смотрит из глаз; со стороны — никуда, там толкают, куда шли.
    pub fn facing(&self) -> Option<Vec2> {
        let a = self.look.checked_sub(1)? as f32 / 63.0 * std::f32::consts::TAU;
        Some(Vec2::new(a.cos_x(), a.sin_x()))
    }
    /// То же без нажатий: они уже сыграны, осталось то, что зажато.
    pub fn held(self) -> Self {
        Self { action: false, alt: false, jump: false, reload: false, main: false, side: false, knife: false, show: false, ..self }
    }
    /// Новый кадр поверх прошлого: зажатое — из нового, а нажатия копятся, пока их не заберёт такт.
    pub fn after(self, was: Self) -> Self {
        Self {
            action: self.action || was.action,
            alt: self.alt || was.alt,
            jump: self.jump || was.jump,
            reload: self.reload || was.reload,
            main: self.main || was.main,
            side: self.side || was.side,
            knife: self.knife || was.knife,
            show: self.show || was.show,
            ..self
        }
    }
    /// Нажато ли или зажато хоть что-то, кроме хода.
    pub fn any(&self) -> bool {
        self.action || self.action_held || self.alt || self.alt_held || self.jump || self.duck || self.reload || self.main || self.side || self.knife || self.show || self.ads
    }
}

/// Где чушпан стоял в последних тактах. По сети чужие на экране чуть в прошлом, поэтому толчок и касание
/// проверяем там, где соперника видел нажавший (`Intent::lag`), а не где тот уже успел убежать.
/// Дальше `MAX_LAG` не отматываем: иначе игрока с огромным пингом не обогнать.
#[derive(Clone, Debug, Default)]
pub struct Trail(std::collections::VecDeque<Vec2>);

impl Trail {
    /// Четверть секунды: пинг 150 закрыт целиком, 250 — на две трети.
    pub const MAX_LAG: u8 = 15;
    /// Раз в такт, до движения: где стоит сейчас. Прыжок (новый раунд, возрождение) стирает прошлое.
    pub fn record(&mut self, p: Vec2) {
        if self.0.front().is_some_and(|q| q.distance(p) > 40.0) {
            self.0.clear();
        }
        self.0.push_front(p);
        self.0.truncate(Self::MAX_LAG as usize + 1);
    }
    /// Где его видел игрок с отставанием `lag`; `now` — где он сейчас.
    pub fn seen(&self, lag: u8, now: Vec2) -> Vec2 {
        if lag == 0 { now } else { self.0.get(lag.min(Self::MAX_LAG) as usize).or(self.0.back()).copied().unwrap_or(now) }
    }
}

/// Синус и прочее — одинаковые до бита на любой машине и в браузере. Обычные `f32::sin` берут
/// математику системы, у каждой своя, и по сети игра разойдётся. В логике — только эти.
pub trait Exact {
    fn sin_x(self) -> f32;
    fn cos_x(self) -> f32;
    fn exp_x(self) -> f32;
    fn atan2_x(self, x: f32) -> f32;
    fn hypot_x(self, y: f32) -> f32;
    fn cbrt_x(self) -> f32;
}

impl Exact for f32 {
    fn sin_x(self) -> f32 {
        ops::sin(self)
    }
    fn cos_x(self) -> f32 {
        ops::cos(self)
    }
    fn exp_x(self) -> f32 {
        ops::exp(self)
    }
    fn atan2_x(self, x: f32) -> f32 {
        ops::atan2(self, x)
    }
    fn hypot_x(self, y: f32) -> f32 {
        ops::hypot(self, y)
    }
    fn cbrt_x(self) -> f32 {
        ops::cbrt(self)
    }
}

/// Снаряд игрока с этим номером: свой выстрел показываем сразу, не дожидаясь сервера (`net::shadow`).
/// Вешать вместе со `Sprite`.
#[derive(Component, Clone)]
pub struct Shot(pub usize);

/// Полигон — «Стрелка» для проверок: ни часов, ни зоны, все боты — мишени и встают снова.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Range {
    #[default]
    Off,
    /// Мишени стоят, бегают без стрельбы или дерутся как в раунде.
    Still,
    Moving,
    Armed,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum Weapon {
    #[default]
    Ak,
    Pistol,
    Rifle,
    Knife,
}

impl Weapon {
    pub const ALL: [Self; 4] = [Self::Ak, Self::Pistol, Self::Rifle, Self::Knife];
    /// Только стреляющие.
    #[cfg(test)]
    pub const GUNS: [Self; 3] = [Self::Ak, Self::Pistol, Self::Rifle];
}

#[derive(Resource, Default, Clone)]
pub struct Intents(pub Vec<Intent>);

impl Intents {
    pub fn get(&self, i: usize) -> Intent {
        self.0.get(i).copied().unwrap_or_default()
    }
    pub fn set(&mut self, i: usize, it: Intent) {
        if i >= self.0.len() {
            self.0.resize(i + 1, Intent::default());
        }
        self.0[i] = it;
    }
}

// ---------------------------------------------------------------- эффекты подлянок

/// Подлянки из ларька, действуют на следующий раунд.
#[derive(Clone, Debug, Default)]
pub struct PlayerEffects {
    /// Оглушён (подскользнулся) ещё столько секунд: движение и действия выключены.
    pub stun: f32,
    /// Ведро на голове ещё столько секунд: управление перевёрнуто.
    pub bucket: f32,
    /// Множитель скорости на весь раунд (энергетик).
    pub speed: f32,
    /// Банановая кожура сработает в этот момент раунда (секунды от старта).
    pub banana_at: Option<f32>,
    pub hits: Vec<(f32, f32)>, // момент и длительность оглушения
    pub slow: f32,
    pub swap: f32,
    pub belt: f32,
    pub seeds: bool,
    pub laces: bool,
}

impl PlayerEffects {
    pub fn duration(&self, secs: f32) -> f32 {
        if self.seeds { secs * 0.5 } else { secs }
    }

    pub fn hit(&mut self, secs: f32) {
        if self.belt <= 0.0 {
            self.stun = self.stun.max(self.duration(secs));
        }
    }

    fn apply(&mut self, it: &mut Intent, elapsed: f32, dt: f32) -> bool {
        let mut hit = 0.0_f32;
        if self.banana_at.is_some_and(|at| elapsed >= at) {
            self.banana_at = None;
            hit = 2.0;
        }
        self.hits.retain(|&(at, secs)| {
            if elapsed < at { return true; }
            hit = hit.max(secs);
            false
        });
        if self.laces && self.stun <= 0.0 && it.mv != Vec2::ZERO {
            self.laces = false;
            hit = hit.max(1.0);
        }
        let slipped = hit > 0.0 && self.belt <= 0.0;
        if slipped { self.hit(hit); }
        if self.stun > 0.0 {
            self.stun = if self.stun <= dt + 1e-6 { 0.0 } else { self.stun - dt };
            *it = Intent::default();
        } else {
            if self.bucket > 0.0 { (it.mv, it.aim) = (-it.mv, -it.aim); }
            if self.speed > 0.0 { it.mv *= self.speed; }
            if self.slow > 0.0 { it.mv *= 0.7; }
            if self.swap > 0.0 {
                std::mem::swap(&mut it.action, &mut it.alt);
                std::mem::swap(&mut it.action_held, &mut it.alt_held);
            }
        }
        for timer in [&mut self.bucket, &mut self.slow, &mut self.swap, &mut self.belt] {
            *timer = (*timer - dt).max(0.0);
        }
        slipped
    }
}

#[derive(Resource, Default, Clone)]
pub struct Effects(pub Vec<PlayerEffects>);

impl Effects {
    pub fn stunned(&self, i: usize) -> bool {
        self.0.get(i).map(|e| e.stun > 0.0).unwrap_or(false)
    }
    /// Оглушить игрока из мини-игры (удар, падение).
    pub fn stun(&mut self, i: usize, secs: f32) {
        if let Some(e) = self.0.get_mut(i) {
            e.hit(secs);
        }
    }
}

/// Купленные в ларьке подлянки, ждущие следующего раунда.
#[derive(Resource, Default, Clone)]
pub struct PendingPranks(pub Vec<(usize, crate::flow::ShopItem, usize)>); // (покупатель, что, цель)

// ---------------------------------------------------------------- часы раунда

/// Часы текущего раунда. `elapsed` идёт только в состоянии MiniGame.
#[derive(Resource, Default, Clone)]
pub struct RoundClock {
    pub elapsed: f32,
    pub limit: f32,
    /// Номер раунда с 0 и всего раундов.
    pub round: usize,
    pub total_rounds: usize,
    pub is_final: bool,
    /// В серии есть ещё раунд: после решающего события сразу 3·2·1.
    pub more: bool,
}

impl RoundClock {
    /// Пауза после решающего события: `full` секунд перед итогами испытания, между раундами её нет.
    pub fn pause(&self, full: f32) -> f32 {
        if self.more { 0.0 } else { full }
    }
    pub fn left(&self) -> f32 {
        (self.limit - self.elapsed).max(0.0)
    }
    pub fn time_up(&self) -> bool {
        self.elapsed >= self.limit
    }
}

/// Мини-игра заканчивает раунд, отправляя это сообщение.
/// `places[i]` = место игрока i, 0 лучшее. Ничьи разрешены. Длина = число игроков.
#[derive(Message, Clone, Debug, Default)]
pub struct RoundOver {
    pub places: Vec<u32>,
    /// Короткая подпись к итогам («Шнырь сбросил диван!»), можно None.
    pub note: Option<String>,
}

impl RoundOver {
    /// Места из списка «от лучшего к худшему» без ничьих.
    pub fn from_order(order: &[usize], n: usize) -> Self {
        let mut places = vec![(n.saturating_sub(1)) as u32; n];
        for (pos, &p) in order.iter().enumerate() {
            if p < n {
                places[p] = pos as u32;
            }
        }
        RoundOver { places, ..default() }
    }
    /// Места по очкам (больше лучше), равные очки делят место.
    pub fn from_scores(scores: &[f32]) -> Self {
        let n = scores.len();
        let mut places = vec![0u32; n];
        for i in 0..n {
            places[i] = scores.iter().filter(|&&s| s > scores[i] + 1e-4).count() as u32;
        }
        RoundOver { places, ..default() }
    }
}

// ---------------------------------------------------------------- случайность

#[derive(Resource, Clone)]
pub struct GameRng(pub StdRng);

impl Default for GameRng {
    fn default() -> Self {
        GameRng(StdRng::from_os_rng())
    }
}

impl GameRng {
    pub fn f(&mut self) -> f32 {
        self.0.random::<f32>()
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        if b <= a {
            return a;
        }
        self.0.random_range(a..b)
    }
    pub fn int(&mut self, a: i32, b_excl: i32) -> i32 {
        if b_excl <= a {
            return a;
        }
        self.0.random_range(a..b_excl)
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
    pub fn pick<T: Copy>(&mut self, v: &[T]) -> Option<T> {
        if v.is_empty() {
            None
        } else {
            Some(v[self.0.random_range(0..v.len())])
        }
    }
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        use rand::seq::SliceRandom;
        v.shuffle(&mut self.0);
    }
}

/// Случайность для красоты (частицы, дым): у каждого своя, на игру не влияет.
/// Общую `GameRng` трогать из таких систем нельзя — по сети игра у игроков разойдётся.
#[derive(Resource, Default, Clone)]
pub struct FxRng(pub GameRng);

// ---------------------------------------------------------------- зверёк

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Anim {
    #[default]
    Idle,
    Run,
    /// Тащит ящик над головой (`Critter::carry_prop`).
    Carry,
    /// Беда: шлёпнулся, звёздочки, шапка улетела.
    Fail,
    Win,
    Sleep,
    /// Спрятан (невидим), например уехал в мусоровозе.
    Hidden,
}

/// Зверёк игрока. Transform этой сущности = точка НОГ (низ спрайта, центр по x).
/// Мини-игра двигает Transform и выставляет `anim` и `facing_left`, остальное делает
/// система анимации. Можно добавлять свои компоненты на эту же сущность.
#[derive(Component, Clone)]
pub struct Critter {
    pub player: usize,
    pub anim: Anim,
    pub facing_left: bool,
    /// Показывать ящик над головой в Anim::Carry.
    pub carry_prop: bool,
    /// Время в текущей анимации.
    pub t: f32,
    pub last_anim: Anim,
    /// Жест поверх ходьбы. Двигается рисунок, точка опоры и коллизии остаются на месте.
    pub shove: Option<(Vec2, f32)>,
    pub character: usize,
    pub hat: usize,
}

impl Critter {
    #[cfg(test)]
    pub fn test(player: usize) -> Self {
        Critter { player, anim: Anim::Idle, facing_left: false, carry_prop: false, t: 0.0, last_anim: Anim::Idle, shove: None, character: 0, hat: 0 }
    }
    pub fn shove(&mut self, dir: Vec2) {
        self.shove = Some((dir, 0.0));
    }
}

#[derive(Component, Clone)]
pub(crate) struct ShoveArc;

/// Метка при чушпане, но не его ребёнок: хозяин меняется на ходу (кружок, петарда над головой, мяч в лапах).
/// Внутри — номер из `Critter::player` и сдвиг от его ног. По сети метку предсказывает тень, а чужой чушпан
/// нарисован по настоящим тактам, позади: экран ставит метку к нарисованному (`net::smooth::ride`). Вешать через `#[require(Rides)]`.
#[derive(Component, Clone, Copy, Default, PartialEq)]
pub struct Rides(pub Option<(usize, Vec2)>);

/// Чушпан в маске («Двойники»): значки подлянок над ним не вешаем, иначе видно, кто настоящий.
#[derive(Component, Clone)]
pub struct Disguised;

/// Повесьте на сущность, чтобы z считался из y (вид сверху). spawn_critter вешает сам.
#[derive(Component, Clone)]
pub struct YSort {
    /// Базовый слой. Итоговый z = base + (100 - y) * 0.01.
    pub base: f32,
}

#[derive(Component, Clone)]
pub(crate) struct CritterBody;
#[derive(Component, Clone)]
pub(crate) struct CritterHat;
#[derive(Component, Clone)]
pub(crate) struct CritterProp;
#[derive(Component, Clone)]
pub(crate) struct CritterShadow;
#[derive(Component, Clone)]
pub(crate) struct CritterMud(u32);
#[derive(Component, Clone)]
pub(crate) struct CritterBucket;

/// Создаёт зверька игрока `player` в точке `feet`. Возвращает id.
/// Не забудьте повесить `DespawnOnExit(...)` на возвращённую сущность.
pub fn spawn_critter(commands: &mut Commands, art: &Art, roster: &Roster, player: usize, feet: Vec2) -> Entity {
    let info = &roster.players[player];
    spawn_critter_look(commands, art, info.character, info.hat, info.mess, Some((player, info.color)), feet)
}

/// То же, но для «витринных» зверьков (меню, лобби): без привязки к игроку.
pub fn spawn_critter_look(
    commands: &mut Commands,
    art: &Art,
    character: usize,
    hat: usize,
    mess: u32,
    player: Option<(usize, Color)>,
    feet: Vec2,
) -> Entity {
    let pid = player.map(|p| p.0).unwrap_or(usize::MAX);
    let mut e = commands.spawn((
        Critter {
            player: pid,
            anim: Anim::Idle,
            facing_left: false,
            carry_prop: false,
            t: 0.0,
            last_anim: Anim::Idle,
            shove: None,
            character,
            hat,
        },
        YSort { base: 10.0 },
        Transform::from_xyz(feet.x, feet.y, 10.0),
        Visibility::default(),
    ));
    e.with_children(|p| {
        p.spawn((CritterShadow, Sprite { image: art.soft_shadow.clone(), color: Color::srgba(0.02, 0.05, 0.06, 0.6), custom_size: Some(Vec2::new(15.0, 4.6)), ..default() }, Transform::from_xyz(0.0, 0.0, -0.2)));
        if player.is_some() {
            p.spawn((ShoveArc, art.prop(Sheet::Fx, 5, 16.0), Transform::from_xyz(0.0, 0.0, 0.1), Visibility::Hidden));
        }
        p.spawn((CritterBody, art.chushpan(character, frame::IDLE), FOOT, Transform::default()));
        put_hat(p, art, character, hat);
        if mess > 0 {
            // след беды: свой у каждого чушпана, с каждой бедой чуть крупнее
            let size = CELL * (0.28 + 0.04 * (mess.min(4) - 1) as f32);
            p.spawn((CritterMud(mess), art.prop(Sheet::Traces, character, size), Transform::from_translation(cell_point(59.0, 78.0, false).extend(0.002))));
        }
        p.spawn((CritterProp, art.prop(Sheet::Street, 11, CELL * 0.6), Anchor(Vec2::new(0.0, 0.5 - 0.89)), Transform::from_translation(carry_pose(character, false).extend(0.004)), Visibility::Hidden));
        p.spawn((CritterBucket, art.prop(Sheet::Wardrobe, 9, CELL), Transform::from_xyz(0.0, 0.0, 0.0035), Visibility::Hidden));
    });
    e.id()
}

/// Шапка на рисунке чушпана: слои за головой и перед ней.
pub fn put_hat(p: &mut ChildSpawnerCommands, art: &Art, character: usize, hat: usize) {
    for (cell, z) in crate::art::hat_layers(hat) {
        let (at, rot, w) = hat_pose(character, hat, frame::IDLE, false);
        p.spawn((CritterHat, art.prop(Sheet::Hats, cell, w), Transform::from_translation(at.extend(z)).with_rotation(Quat::from_rotation_z(rot))));
    }
}

/// Маркер «это ты»: стрелка над человеком.
#[derive(Component, Clone)]
pub struct YouArrow;

/// Чушпан игрока за этим экраном вне матча (в подвале): над ним стрелка. `true` — он готов, вместо неё галочка.
#[derive(Component, Clone)]
pub struct YouMarker(pub bool);

fn animate_critters(
    time: Res<Time>,
    effects: Res<Effects>,
    mut critters: Query<(&mut Critter, &Children, &mut Visibility)>,
    mut parts: Query<
        (
            &mut Transform,
            &mut Sprite,
            Option<&CritterBody>,
            Option<&CritterHat>,
            Option<&CritterProp>,
            Option<&CritterMud>,
            Option<&CritterBucket>,
            Has<ShoveArc>,
            &mut Visibility,
        ),
        Without<Critter>,
    >,
) {
    use std::f32::consts::TAU;
    let dt = time.delta_secs();
    for (mut c, children, mut vis) in &mut critters {
        if c.anim != c.last_anim {
            c.t = 0.0;
            c.last_anim = c.anim;
        }
        c.t += dt;
        let t = c.t;
        let want = if c.anim == Anim::Hidden { Visibility::Hidden } else { Visibility::Inherited };
        if *vis != want {
            *vis = want;
        }
        if c.anim == Anim::Hidden {
            continue;
        }
        let mut flip = c.facing_left;
        let mut lean = 0.0;
        let mut reach = Vec2::ZERO;
        if let Some((dir, elapsed)) = c.shove {
            if elapsed >= 0.24 || !matches!(c.anim, Anim::Idle | Anim::Run) {
                c.shove = None;
            } else {
                c.shove = Some((dir, elapsed + dt));
                if dir.x.abs() > 0.1 {
                    flip = dir.x < 0.0;
                }
                // Быстрый выпад плечом, затем более медленный возврат.
                let amount = (0.45 + elapsed * 10.0).min(1.0) * ((0.24 - elapsed) / 0.16).min(1.0);
                reach = dir * amount;
                lean = -0.26 * reach.x;
            }
        }
        let bucket_on = c.player != usize::MAX && effects.0.get(c.player).map(|e| e.bucket > 0.0).unwrap_or(false);
        // дышат и моргают вразнобой
        let phase = ((c.player % 17) as f32 * 1.7 + c.character as f32 * 0.9) % TAU;
        let fr = match c.anim {
            _ if reach.length_squared() > 0.1 => frame::RUN + 2,
            Anim::Idle | Anim::Hidden => frame::IDLE,
            Anim::Run => frame::RUN + (t / 0.075) as usize % 6,
            Anim::Carry => frame::CARRY,
            Anim::Fail if t < 0.45 => frame::TRIP,
            Anim::Fail => frame::DOWN,
            Anim::Win => frame::WIN,
            Anim::Sleep => frame::SLEEP,
        };
        let lying = matches!(fr, frame::DOWN | frame::SLEEP | frame::TRIP);

        // смещение и «дыхание» тела
        let (mut body, mut scale) = (Vec2::ZERO, Vec2::ONE);
        match c.anim {
            Anim::Idle => scale.y = 1.0 + 0.022 * (t * TAU / 2.1 + phase).sin(),
            Anim::Sleep => scale.y = 1.0 + 0.03 * (t * TAU / 3.4 + phase).sin(),
            Anim::Carry => body.y = -0.6 * (t * TAU / 0.5).sin().max(0.0),
            Anim::Fail if t < 0.45 => body.x = if (t / 0.06) as i32 % 2 == 0 { 0.6 } else { -0.6 },
            Anim::Win => {
                let hop = [0., 2.4, 4., 4.8, 4.8, 4., 2.4, 0., 0., 0.];
                body.y = hop[((t / 0.13) as usize) % 10];
            }
            _ => {}
        }
        // точка на теле с учётом «дыхания» (растяжение от ног)
        body += reach * 1.5;
        let turn = Rot2::radians(lean);
        let on_body = |p: Vec2| body + turn * (p * scale);

        for child in children.iter() {
            let Ok((mut tf, mut sprite, is_body, is_hat, is_prop, is_mud, is_bucket, arc, mut cvis)) = parts.get_mut(child) else { continue };
            if is_body.is_some() {
                sprite.flip_x = flip;
                if let Some(a) = &mut sprite.texture_atlas
                    && a.index != fr
                {
                    a.index = fr;
                }
                tf.translation.x = body.x;
                tf.translation.y = body.y;
                tf.scale = scale.extend(1.0);
                tf.rotation = Quat::from_rotation_z(lean);
            } else if arc {
                let show = reach.length_squared() > 0.2;
                set_vis(&mut cvis, show);
                if show {
                    let at = Vec2::Y * 9.0 + reach * 10.0;
                    tf.translation = at.extend(0.1);
                    tf.rotation = Quat::from_rotation_z(reach.to_angle());
                    sprite.color = Color::WHITE.with_alpha(reach.length().min(1.0));
                }
            } else if is_hat.is_some() || is_bucket.is_some() {
                let bucket = is_bucket.is_some();
                set_vis(&mut cvis, bucket == bucket_on);
                if bucket != bucket_on {
                    continue;
                }
                let (at, rot, size) = if bucket { crate::art::bucket_pose(c.character, fr, flip) } else { hat_pose(c.character, c.hat, fr, flip) };
                sprite.custom_size = Some(Vec2::splat(size));
                sprite.flip_x = flip;
                tf.translation = on_body(at).extend(tf.translation.z);
                tf.rotation = Quat::from_rotation_z(rot + lean);
                tf.scale = scale.extend(1.0);
            } else if is_prop.is_some() {
                set_vis(&mut cvis, c.anim == Anim::Carry && c.carry_prop);
                tf.translation = on_body(carry_pose(c.character, flip)).extend(tf.translation.z);
            } else if is_mud.is_some() {
                set_vis(&mut cvis, !lying);
                sprite.flip_x = flip;
                tf.translation = on_body(cell_point(59.0, 78.0, flip)).extend(tf.translation.z);
            }
        }
    }
}

/// Видимость без лишних изменений (иначе Bevy каждый кадр пересчитывает видимость всего дерева).
fn set_vis(v: &mut Visibility, on: bool) {
    let want = if on { Visibility::Inherited } else { Visibility::Hidden };
    if *v != want {
        *v = want;
    }
}

/// Частицы-украшения у анимаций: пыль при беге, звёзды при беде, Z при сне, конфетти при победе.
fn critter_fx(
    mut commands: Commands,
    time: Res<Time>,
    art: Res<Art>,
    mut rng: ResMut<FxRng>,
    critters: Query<(&Critter, &GlobalTransform, &InheritedVisibility)>,
    mut acc: Local<f32>,
) {
    *acc += time.delta_secs();
    if *acc < 0.13 {
        return;
    }
    *acc = 0.0;
    for (c, gt, vis) in &critters {
        if !vis.get() {
            continue;
        }
        let p = gt.translation().truncate();
        let z = gt.translation().z + 0.5;
        match c.anim {
            Anim::Run if rng.0.chance(0.35) => {
                let dir = if c.facing_left { 1.0 } else { -1.0 };
                spawn_particle(&mut commands, p + Vec2::new(dir * 5.0, 1.0), Vec2::new(dir * 10.0, 6.0), palette::CURB, 0.35, 0.0, z - 1.0, 1.0);
            }
            Anim::Sleep if rng.0.chance(0.25) => {
                commands.spawn((
                    Particle { vel: Vec2::new(4.0, 10.0), life: 1.2, gravity: 0.0 },
                    Sprite { image: art.zzz.clone(), custom_size: Some(Vec2::new(5.5, 5.0)), ..default() },
                    Transform::from_translation((p + Vec2::new(if c.facing_left { -7.0 } else { 7.0 }, 12.0)).extend(z)),
                ));
            }
            Anim::Win => {
                for _ in 0..2 {
                    let col = *[palette::LAMP, palette::RED, palette::SKY_BLUE].get(rng.0.int(0, 3) as usize).unwrap();
                    let v = Vec2::new(rng.0.range(-30.0, 30.0), rng.0.range(30.0, 70.0));
                    spawn_particle(&mut commands, p + Vec2::new(0.0, 18.0), v, col, 1.2, 90.0, z, 1.2);
                }
            }
            _ => {}
        }
    }
}

/// Простая частица: квадратик, который летит и исчезает.
#[derive(Component, Clone)]
pub struct Particle {
    pub vel: Vec2,
    pub life: f32,
    pub gravity: f32,
}

pub fn spawn_particle(commands: &mut Commands, pos: Vec2, vel: Vec2, color: Color, life: f32, gravity: f32, z: f32, size: f32) {
    commands.spawn((
        Particle { vel, life, gravity },
        Sprite::from_color(color, Vec2::splat(size)),
        Transform::from_translation(pos.extend(z)),
    ));
}

/// Брызги/осколки во все стороны.
pub fn burst(commands: &mut Commands, rng: &mut GameRng, pos: Vec2, color: Color, n: usize, speed: f32, z: f32) {
    for _ in 0..n {
        let a = rng.range(0.0, std::f32::consts::TAU);
        let s = rng.range(speed * 0.4, speed);
        spawn_particle(commands, pos, Vec2::new(a.cos(), a.sin().abs() + 0.3) * s, color, rng.range(0.3, 0.8), 160.0, z, 1.0);
    }
}

fn update_particles(settings: Res<crate::settings::Settings>, mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Particle, &mut Transform)>) {
    let dt = time.delta_secs();
    for (e, mut p, mut tf) in &mut q {
        p.life -= dt;
        if p.life <= 0.0 || !settings.particle(e) {
            commands.entity(e).despawn();
            continue;
        }
        p.vel.y -= p.gravity * dt;
        tf.translation.x += p.vel.x * dt;
        tf.translation.y += p.vel.y * dt;
    }
}

fn ysort(mut q: Query<(&mut Transform, &YSort)>) {
    for (mut tf, ys) in &mut q {
        tf.translation.z = ys.base + (100.0 - tf.translation.y) * 0.01;
    }
}

/// Частицы и украшения общего пользования удаляются при выходе из мини-игры.
fn clear_particles(mut commands: Commands, q: Query<Entity, With<Particle>>) {
    for e in &q {
        commands.entity(e).despawn();
    }
}

// ---------------------------------------------------------------- помощники для мини-игр

/// Ограничить точку прямоугольником.
pub fn clamp_rect(p: Vec2, min: Vec2, max: Vec2) -> Vec2 {
    p.clamp(min, max)
}

/// Расталкивает круги (позиции, радиусы) друг от друга. Удобно для толкотни в видах сверху.
pub fn separate(points: &mut [(Vec2, f32)]) {
    separate_if(points, |_, _| true);
}

pub fn separate_if(points: &mut [(Vec2, f32)], together: impl Fn(usize, usize) -> bool) {
    let n = points.len();
    for i in 0..n {
        for j in (i + 1)..n {
            if !together(i, j) { continue; }
            let d = points[j].0 - points[i].0;
            let min = points[i].1 + points[j].1;
            let len = d.length();
            if len < min && len > 0.0001 {
                let push = d / len * (min - len) * 0.5;
                points[i].0 -= push;
                points[j].0 += push;
            } else if len <= 0.0001 {
                points[j].0.x += 0.5;
            }
        }
    }
}

/// Бот: направление на цель с учётом умения (чем ниже skill, тем больше «шатания»).
pub fn bot_steer(rng: &mut GameRng, from: Vec2, to: Vec2, skill: f32) -> Vec2 {
    let d = to - from;
    if d.length() < 2.0 {
        return Vec2::ZERO;
    }
    let wobble = (1.0 - skill) * 0.9;
    let jitter = Vec2::new(rng.range(-wobble, wobble), rng.range(-wobble, wobble));
    (d.normalize() + jitter).clamp_length_max(1.0)
}

// ---------------------------------------------------------------- набор систем

/// Порядок систем в Update. Мини-игры кладут ИИ ботов в Bots, логику в Logic.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum GameSet {
    /// Клавиатура → Intents (людей). Сюда же сбрасывается всё.
    Input,
    /// ИИ ботов мини-игры пишет в Intents.
    Bots,
    /// Подлянки меняют Intents (оглушение, ведро, энергетик).
    Effects,
    /// Логика мини-игры.
    Logic,
    /// Анимация, частицы, сортировка.
    Visual,
}

pub struct CommonPlugin;

impl Plugin for CommonPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Roster>()
            .init_resource::<Intents>()
            .init_resource::<Effects>()
            .init_resource::<PendingPranks>()
            .init_resource::<RoundClock>()
            .init_resource::<GameRng>()
            .init_resource::<FxRng>()
            .init_resource::<BotSkill>()
            .add_message::<RoundOver>()
            .configure_sets(Update, (GameSet::Input, GameSet::Bots, GameSet::Effects, GameSet::Logic, GameSet::Visual).chain())
            .init_schedule(EachFrame)
            .add_systems(Update, (animate_critters, critter_fx.run_if(flat), ysort).in_set(GameSet::Visual))
            .add_systems(EachFrame, (update_particles, you_arrow.run_if(flat)))
            .add_systems(OnEnter(crate::flow::AppState::Results), clear_particles)
            .add_systems(Update, apply_effects.in_set(GameSet::Effects));
    }
}

/// Обычный плоский экран. В объёме (`space`) пыль и стрелка «это ты» легли бы на асфальт — там свои.
fn flat(cams: Query<&Projection, With<Camera2d>>) -> bool {
    !cams.iter().any(|p| matches!(p, Projection::Perspective(_)))
}

/// Контур своего чушпана или вещи у него в лапах: дочерний спрайт поверх всего (виден и за баком,
/// гаражом, толпой). Внутри — то, что он обводит.
#[derive(Component, Clone)]
pub struct YouOutline(Entity);

/// Над телом, но ниже стрелки «это ты» (z 60) — контур виден сквозь предметы.
const OUTLINE_Z: f32 = 40.0;

#[derive(Default)]
struct YouState {
    /// Сколько стоит на месте; первый шаг после паузы вспыхивает.
    idle: f32,
    flash: f32,
}

/// Что обвести: спрайт тела или вещи (из атласа) в этом кадре.
struct Outlined {
    e: Entity,
    body: bool,
    image: Handle<Image>,
    index: usize,
    size: Vec2,
    anchor: Vec2,
    flip: (bool, bool),
    tf: Transform,
    vis: Visibility,
}

/// Свой чушпан за этим экраном: стрелка над ним, белый контур вокруг него, шапки и вещей в лапах,
/// вспышка на первом шаге после паузы, место поверх тех, кто стоит перед ним.
/// Только картинка, в игру не входит.
#[allow(clippy::type_complexity)]
fn you_arrow(
    mut commands: Commands,
    roster: Res<Roster>,
    time: Res<Time>,
    art: Option<Res<Art>>,
    loader: Option<ResMut<crate::art::ArtLoader>>,
    mut images: ResMut<Assets<Image>>,
    state: Res<State<crate::flow::AppState>>,
    mut critters: Query<(Entity, &Critter, &mut Transform, Option<&YouMarker>, Option<&ChildOf>, &Children, Has<YSort>), Without<YouArrow>>,
    mut parts: Query<
        (&mut Transform, Option<&mut Sprite>, Option<&Anchor>, &mut Visibility, Option<&YouOutline>, Has<CritterBody>, Has<CritterHat>, Has<CritterMud>, Has<ShoveArc>),
        (Without<Critter>, Without<YouArrow>),
    >,
    mut arrows: Query<(&mut Transform, &mut Visibility), (With<YouArrow>, Without<Critter>)>,
    mut st: Local<YouState>,
) {
    let Ok((mut atf, mut avis)) = arrows.single_mut() else { return };
    // в подвале состав старый: стрелка над своим чушпаном из подвала
    let lobby = *state.get() == crate::flow::AppState::Lobby;
    let human = if lobby { None } else { roster.me() };
    let me = critters.iter().find(|(_, c, _, marked, ..)| if lobby { marked.is_some() } else { Some(c.player) == human }).map(|(e, ..)| e);
    let Some(me) = me else {
        *avis = Visibility::Hidden;
        return;
    };
    // поверх чушпанов, что стоят перед своим и закрывают его
    let others: Vec<Vec3> = critters.iter().filter(|o| o.0 != me && o.6 && o.1.anim != Anim::Hidden).map(|o| o.2.translation).collect();
    let (_, c, mut tf, marked, parent, children, sorted) = critters.get_mut(me).unwrap();
    if sorted {
        let p = tf.translation;
        let top = others.iter().filter(|q| (q.x - p.x).abs() < 14.0 && q.y < p.y && p.y - q.y < 20.0).fold(p.z, |z, q| z.max(q.z + 0.001));
        if top != p.z {
            tf.translation.z = top;
        }
    }
    // над тем местом, где чушпан нарисован в этом кадре (сглаженным или предсказанным);
    // спрятанный стоит не там, где его видно (уехал в кузове), — без стрелки
    let feet = parent.and_then(|p| parents_tf(&parts, p.parent())).map_or(tf.translation, |t| t.transform_point(tf.translation));
    let bob = (time.elapsed_secs() * 4.0).sin() * 1.5;
    atf.translation = Vec3::new(feet.x, feet.y + CELL + 5.0 + bob, 60.0);
    let hidden = c.anim == Anim::Hidden;
    *avis = if hidden || marked.is_some_and(|m| m.0) { Visibility::Hidden } else { Visibility::Visible };
    let mut hat = 0;
    let kids: Vec<Entity> = children.iter().collect();

    // что обвести; вещи перед телом (шапка, ящик, пистолет, полоски над головой) — над контуром,
    // чтобы он их не перечёркивал
    let mut todo = vec![];
    let mut twins = vec![];
    for &k in &kids {
        let Ok((mut ptf, sprite, anchor, vis, twin, body, is_hat, mud, arc)) = parts.get_mut(k) else { continue };
        if let Some(t) = twin {
            twins.push((k, t.0));
            continue;
        }
        let z = ptf.translation.z;
        if !body && z > 0.0 && z < 1.5 {
            ptf.translation.z = z + OUTLINE_Z + 0.01;
        }
        // шапка уже в контуре тела; пятно грязи и дуга толчка — на теле, их не обводим
        if is_hat && *vis != Visibility::Hidden {
            hat = c.hat;
        }
        if is_hat || mud || arc {
            continue;
        }
        let (Some(sprite), Some(size)) = (sprite.as_deref(), sprite.as_deref().and_then(|s| s.custom_size)) else { continue };
        let Some(atlas) = &sprite.texture_atlas else { continue };
        todo.push(Outlined {
            e: k,
            body,
            image: sprite.image.clone(),
            index: atlas.index,
            size,
            anchor: anchor.map_or(Vec2::ZERO, |a| a.0),
            flip: (sprite.flip_x, sprite.flip_y),
            tf: *ptf,
            vis: *vis,
        });
    }

    let dt = time.delta_secs();
    let frame_now = todo.iter().find(|o| o.body).map_or(0, |o| o.index);
    if (frame::RUN..frame::RUN + 6).contains(&frame_now) {
        if st.idle > 0.5 && !hidden {
            st.flash = 1.0;
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                spawn_particle(&mut commands, feet.truncate(), Vec2::new(a.cos() * 22.0, a.sin() * 9.0), Color::WHITE, 0.3, 0.0, feet.z + 0.5, 1.2);
            }
        }
        st.idle = 0.0;
    } else {
        st.idle += dt;
    }
    st.flash = (st.flash - dt * 3.0).max(0.0);

    let (Some(art), Some(mut loader)) = (art, loader) else { return };
    // Ведро-подлянка временно прячет шапку. Контур должен смениться вместе с ней.
    let body_outline = loader.outline(&mut images, &art, c.character, hat);
    let color = Color::WHITE.mix(&palette::LAMP, st.flash);
    let place = |o: &Outlined| o.tf.with_translation(o.tf.translation.truncate().extend(if o.body { OUTLINE_Z } else { o.tf.translation.z - 0.005 }));
    for (te, src) in twins {
        let Some(o) = todo.iter().find(|o| o.e == src) else {
            commands.entity(te).despawn();
            continue;
        };
        let Ok((mut ttf, Some(mut ts), _, mut tvis, ..)) = parts.get_mut(te) else { continue };
        if o.body && let Some(image) = &body_outline && ts.image != *image {
            ts.image = image.clone();
        }
        if let Some(a) = &mut ts.texture_atlas
            && a.index != o.index
        {
            a.index = o.index;
        }
        (ts.flip_x, ts.flip_y) = o.flip;
        ts.custom_size = Some(o.size * crate::art::OUTLINE_GROW);
        ts.color = color;
        *ttf = place(o);
        if *tvis != o.vis {
            *tvis = o.vis;
        }
    }
    for o in &todo {
        if parts.iter().any(|p| p.4.is_some_and(|t| t.0 == o.e)) {
            continue;
        }
        // контур тела — вместе с шапкой; пока листы грузятся — без него
        let image = if o.body { body_outline.clone() } else { loader.prop_outline(&mut images, &art, &o.image) };
        let Some(image) = image else { continue };
        commands.entity(me).with_child((
            YouOutline(o.e),
            Sprite {
                image,
                texture_atlas: Some(TextureAtlas { layout: art.outline_grid.clone(), index: o.index }),
                custom_size: Some(o.size * crate::art::OUTLINE_GROW),
                flip_x: o.flip.0,
                flip_y: o.flip.1,
                color,
                ..default()
            },
            Anchor(o.anchor / crate::art::OUTLINE_GROW),
            place(o),
            o.vis,
        ));
    }
}

/// Transform контейнера, в котором сидит чушпан (он не чушпан и не его часть).
#[allow(clippy::type_complexity)]
fn parents_tf(
    parts: &Query<
        (&mut Transform, Option<&mut Sprite>, Option<&Anchor>, &mut Visibility, Option<&YouOutline>, Has<CritterBody>, Has<CritterHat>, Has<CritterMud>, Has<ShoveArc>),
        (Without<Critter>, Without<YouArrow>),
    >,
    e: Entity,
) -> Option<Transform> {
    parts.get(e).ok().map(|p| *p.0)
}

/// Применяет подлянки к намерениям и тикает их таймеры.
fn apply_effects(
    time: Res<Time>,
    clock: Res<RoundClock>,
    state: Res<State<crate::flow::AppState>>,
    mut effects: ResMut<Effects>,
    mut intents: ResMut<Intents>,
    mut sfx: MessageWriter<Sfx>,
) {
    let playing = *state.get() == crate::flow::AppState::MiniGame;
    let dt = if playing { time.delta_secs() } else { 0.0 };
    for (i, e) in effects.0.iter_mut().enumerate() {
        let mut it = intents.get(i);
        if !playing {
            it = Intent::default();
        } else if e.apply(&mut it, clock.elapsed, dt) {
            sfx.write(Sfx::Slip);
        }
        intents.set(i, it);
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Critter>();
    r.comp::<YSort>();
    r.comp::<Shot>();
    r.comp::<Rides>();
    r.comp::<CritterBody>();
    r.comp::<ShoveArc>();
    r.comp::<Disguised>();
    r.comp::<CritterHat>();
    r.comp::<CritterProp>();
    r.comp::<CritterShadow>();
    r.comp::<CritterMud>();
    r.comp::<CritterBucket>();
    r.comp::<YouArrow>();
    r.comp::<YouMarker>();
    r.comp_mapped::<YouOutline>(|o, map| {
        if let Some(&e) = map.get(&o.0) {
            o.0 = e;
        }
    });
    r.comp::<Particle>();
    r.res::<Roster>();
    r.res::<BotSkill>();
    r.res::<Intents>();
    r.res::<Effects>();
    r.res::<PendingPranks>();
    r.res::<RoundClock>();
    r.res::<GameRng>();
    r.res::<FxRng>();
}

#[cfg(test)]
mod shop_effect_tests {
    use super::*;

    /// Отставание отматывает на столько же тактов, не дальше `MAX_LAG`; прыжок прошлое стирает.
    #[test]
    fn trail_rewinds() {
        let mut t = Trail::default();
        for x in 0..30 {
            t.record(Vec2::X * x as f32);
        }
        let now = Vec2::X * 29.0;
        assert_eq!([0, 5, 200].map(|l| t.seen(l, now).x), [29.0, 24.0, 14.0]);
        t.record(Vec2::X * 200.0);
        assert_eq!(t.seen(9, Vec2::X * 200.0).x, 200.0);
    }

    /// Системный `sin` в логике разводит игру у браузера и компьютера: в мини-играх — только `Exact`.
    #[test]
    fn minigames_use_exact_math() {
        let mut bad = vec![];
        for e in std::fs::read_dir("src/minigames").unwrap() {
            let p = e.unwrap().path();
            // `*_view.rs` — только картинка
            if p.to_string_lossy().ends_with("_view.rs") {
                continue;
            }
            for (k, l) in std::fs::read_to_string(&p).unwrap().lines().enumerate() {
                if [".sin()", ".cos()", ".sin_cos()", ".tan()", ".atan()", ".atan2(", ".exp()", ".powf(", ".hypot(", ".cbrt()", ".ln()"].iter().any(|f| l.contains(f)) {
                    bad.push(format!("{}:{}", p.display(), k + 1));
                }
            }
        }
        assert!(bad.is_empty(), "нужны sin_x, exp_x … из common::Exact: {bad:?}");
    }

    #[test]
    fn freeze_lasts_one_second() {
        for hz in [30, 60, 120] {
            let mut e = PlayerEffects::default();
            e.hit(1.0);
            for frame in 0..=hz {
                let mut it = Intent { mv: Vec2::X, action: true, ..default() };
                e.apply(&mut it, frame as f32 / hz as f32, 1.0 / hz as f32);
                assert_eq!(it.action, frame == hz, "{hz} Hz, frame {frame}");
                assert_eq!(it.mv == Vec2::ZERO, frame < hz);
            }
        }
    }

    #[test]
    fn laces_wait_for_motion_and_belt_blocks_delayed_hit() {
        let mut e = PlayerEffects { laces: true, hits: vec![(3.0, 1.0)], belt: 5.0, ..default() };
        let mut idle = Intent::default();
        assert!(!e.apply(&mut idle, 3.0, 5.0));
        assert!(e.hits.is_empty() && e.laces);
        let mut walking = Intent { mv: Vec2::X, ..default() };
        assert!(e.apply(&mut walking, 5.0, 0.1));
        assert!(!e.laces && walking.mv == Vec2::ZERO);
    }

    #[test]
    fn swap_and_slow_expire_together() {
        let mut e = PlayerEffects { slow: 2.5, swap: 2.5, ..default() };
        let input = Intent { mv: Vec2::X, action: true, action_held: true, ..default() };
        let mut it = input;
        e.apply(&mut it, 0.0, 2.5);
        assert!(it.alt && it.alt_held && !it.action && !it.action_held);
        assert_eq!(it.mv, Vec2::X * 0.7);
        it = input;
        e.apply(&mut it, 2.5, 0.1);
        assert!(it.action && it.action_held && !it.alt && !it.alt_held);
        assert_eq!(it.mv, Vec2::X);
    }
}
