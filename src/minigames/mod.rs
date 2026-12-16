//! Реестр мини-игр. Каждая мини-игра живёт в своём файле и регистрируется функцией `plugin`.
//!
//! Контракт мини-игры (см. docs/MINIGAMES.md):
//! * сцена создаётся в `OnEnter(Game::X)`, все сущности помечаются `DespawnOnExit(Game::X)`;
//! * ИИ ботов в `GameSet::Bots`, логика в `GameSet::Logic`, с условием `playing(Game::X)`;
//! * ввод только из `Intents`, игроки из `Roster`, время из `RoundClock`;
//! * конец раунда: `MessageWriter<RoundOver>` ровно один раз.
use bevy::prelude::*;

use crate::flow::AppState;

pub mod divan;
pub mod fortochka;
pub mod luzha;
pub mod musorovoz;
pub mod palych;
pub mod pochta;
pub mod shashlyk;
pub mod stub;
pub mod tarzanka;

#[derive(States, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Game {
    #[default]
    None,
    Musorovoz,
    Divan,
    Palych,
    Luzha,
    Fortochka,
    Shashlyk,
    Pochta,
    Tarzanka,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Ffa,
    CoopBetray,
    Teams,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Ffa => "все против всех",
            Mode::CoopBetray => "кооп с подлянкой",
            Mode::Teams => "командами",
        }
    }
}

pub struct GameInfo {
    pub key: &'static str,
    pub title: &'static str,
    pub mode: Mode,
    /// Правила, которые читаются за пять секунд.
    pub rules: &'static str,
    /// Подсказка по управлению.
    pub controls: &'static str,
    /// Что происходит с последним.
    pub fail: &'static str,
    /// Лимит времени раунда, секунды.
    pub limit: f32,
}

impl Game {
    pub const ALL: [Game; 8] = [
        Game::Musorovoz,
        Game::Divan,
        Game::Palych,
        Game::Luzha,
        Game::Fortochka,
        Game::Shashlyk,
        Game::Pochta,
        Game::Tarzanka,
    ];

    pub fn from_key(k: &str) -> Option<Game> {
        Game::ALL.into_iter().find(|g| g.info().key == k)
    }

    pub fn info(self) -> GameInfo {
        match self {
            Game::None => GameInfo { key: "none", title: "", mode: Mode::Ffa, rules: "", controls: "", fail: "", limit: 1.0 },
            Game::Musorovoz => GameInfo {
                key: "musorovoz",
                title: "Мусоровоз",
                mode: Mode::Ffa,
                rules: "Мусоровоз сдаёт задом по полосам двора. Полоса мигает — сейчас поедет: встань в тень за бачком, лавкой или гаражом. Укрытия трескаются и ломаются!",
                controls: "Стрелки/WASD: бегать",
                fail: "уезжает в кузове и машет лапкой",
                limit: 60.0,
            },
            Game::Divan => GameInfo {
                key: "divan",
                title: "Тащим диван",
                mode: Mode::CoopBetray,
                rules: "Команды несут диваны на девятый этаж. Жмите действие, когда метки такта сходятся. Удержишь Shift — отпустишь угол: команда едет вниз, а бонус твой.",
                controls: "Пробел: в такт, держать Shift: отпустить угол",
                fail: "едет вниз на диване по ступенькам",
                limit: 75.0,
            },
            Game::Palych => GameInfo {
                key: "palych",
                title: "Палыч проснулся",
                mode: Mode::Ffa,
                rules: "Палыч метёт спиной к двору. Беги к подъезду, пока он метёт. Заворчал — сейчас обернётся: замри! Кто шевельнётся под взглядом, того заметут обратно на старт.",
                controls: "Стрелки/WASD: бегать",
                fail: "его заметают в совок",
                limit: 60.0,
            },
            Game::Luzha => GameInfo {
                key: "luzha",
                title: "Лужа",
                mode: Mode::Ffa,
                rules: "Сухой пятачок сжимается, со всех сторон наступает лужа. Толкай соседей в воду рывком. Ступил в воду — выбыл. Последний сухой побеждает.",
                controls: "Стрелки/WASD: бегать, Пробел: толкнуть",
                fail: "ходит мокрым и грязным до конца матча",
                limit: 60.0,
            },
            Game::Fortochka => GameInfo {
                key: "fortochka",
                title: "Форточка",
                mode: Mode::CoopBetray,
                rules: "Стройте пирамиду из зверей до форточки с колбасой. Не шатайтесь — рухнет! Верхний решает, делиться ли.",
                controls: "Стрелки: бегать, Пробел: залезть, наверху Пробел/Shift: поделиться/зажать, Shift в пирамиде: спрыгнуть",
                fail: "застревает в форточке задом наружу",
                limit: 60.0,
            },
            Game::Shashlyk => GameInfo {
                key: "shashlyk",
                title: "Шашлык соседа",
                mode: Mode::Teams,
                rules: "Пары воруют сосиски с мангала в свою миску. Один дразнит собаку, второй таскает. Чем больше украдено, тем злее собака.",
                controls: "Стрелки/WASD: бегать, Пробел: схватить/положить/бросить (держать у чужой миски — стащить), Shift у собаки: дразнить",
                fail: "собака утаскивает его за хвост",
                limit: 60.0,
            },
            Game::Pochta => GameInfo {
                key: "pochta",
                title: "Голубиная почта",
                mode: Mode::Ffa,
                rules: "Над двором летают голуби. На асфальте растёт тень — сейчас шлёпнет. Уходи из-под теней и выталкивай туда соседей. Меньше попаданий — выше место.",
                controls: "Стрелки/WASD: бегать, Пробел: толкнуть",
                fail: "весь в белых пятнах",
                limit: 45.0,
            },
            Game::Tarzanka => GameInfo {
                key: "tarzanka",
                title: "Тарзанка",
                mode: Mode::CoopBetray,
                rules: "Ловцы висят на тарзанках, прыгуны перелетают по цепочке на тот край стройки. Отпускай, когда пунктир зелёный. Ловец может не поймать и получить +2 крышечки. Роли меняются сменами.",
                controls: "Пробел: прыгнуть/отпустить/поймать, Shift (ловцу): не ловить",
                fail: "висит на арматуре до следующей игры",
                limit: 75.0,
            },
        }
    }
}

/// Условие: мини-игра `g` активна И идёт игра (не заставка правил, не пауза).
pub fn playing(g: Game) -> impl FnMut(Res<State<Game>>, Res<State<AppState>>) -> bool + Clone {
    move |game: Res<State<Game>>, app: Res<State<AppState>>| *game.get() == g && *app.get() == AppState::MiniGame
}

/// Условие: сцена мини-игры `g` на экране (в том числе во время заставки с правилами).
pub fn on_screen(g: Game) -> impl FnMut(Res<State<Game>>) -> bool + Clone {
    move |game: Res<State<Game>>| *game.get() == g
}

pub struct MiniGamesPlugin;

impl Plugin for MiniGamesPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<Game>();
        musorovoz::plugin(app);
        divan::plugin(app);
        palych::plugin(app);
        luzha::plugin(app);
        fortochka::plugin(app);
        shashlyk::plugin(app);
        pochta::plugin(app);
        tarzanka::plugin(app);
    }
}
