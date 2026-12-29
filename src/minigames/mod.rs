//! Реестр мини-игр. Каждая мини-игра живёт в своём файле и регистрируется функцией `plugin`.
//!
//! Контракт мини-игры (см. docs/MINIGAMES.md):
//! * сцена создаётся в `OnEnter(Game::X)`, все сущности помечаются `DespawnOnExit(Game::X)`;
//! * ИИ ботов в `GameSet::Bots`, логика в `GameSet::Logic`, с условием `playing(Game::X)`;
//! * ввод только из `Intents`, игроки из `Roster`, время из `RoundClock`;
//! * конец раунда: `MessageWriter<RoundOver>` ровно один раз.
use bevy::prelude::*;

use crate::flow::AppState;
use crate::settings::Ctl;

pub mod balkon;
mod court;
pub mod divan;
pub mod domofon;
pub mod duel;
pub mod dvoyniki;
pub mod fortochka;
pub mod futbol;
pub mod kanat;
pub(crate) mod hit;
mod kit;
pub(crate) use kit::split_into;
pub mod kroty;
pub mod kucha;
pub mod luzha;
pub(crate) mod moves;
pub mod melki;
pub mod musorovoz;
pub(crate) mod neglushi;
pub mod nozhichki;
pub mod palych;
pub mod petarda;
pub mod petarda3d;
pub mod pochta;
pub mod shashlyk;
pub mod shelkovitsa;
pub mod skakalka;
pub mod stometrovka;
pub mod paintball;
pub mod raid;
pub mod zhiguli;
pub mod surf;
mod shukher;
pub mod glide;
pub mod stub;
pub(crate) mod tricks;
pub(crate) mod weapons;
pub mod taburetki;
pub mod tarzanka;
pub mod vyshibaly;
#[path = "yard_view.rs"]
pub(crate) mod yard;
pub mod zelenka;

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
    Taburetki,
    Petarda,
    Kucha,
    Kanat,
    Skakalka,
    Domofon,
    Shelkovitsa,
    Vyshibaly,
    Melki,
    Kroty,
    Stometrovka,
    Paintball,
    Raid,
    Zhiguli,
    Duel,
    Zelenka,
    Futbol,
    Dvoyniki,
    Nozhichki,
    Balkon,
    Surf,
    Glide,
    /// Прятки на ночном рынке. Пойманные помогают охотнику.
    Shukher,
    Rally,
    /// Кооператив: все в одном фургоне, места общие.
    Neglushi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Ffa,
    Teams,
    /// Все заодно: место у всех одно — доехали или нет.
    Coop,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Ffa => "все против всех",
            Mode::Teams => "командами",
            Mode::Coop => "все вместе",
        }
    }
    /// Значок режима на карточках: мечи — все против всех, половинки — команды.
    pub fn icon(self) -> &'static str {
        match self {
            Mode::Ffa => "⚔",
            Mode::Teams => "◐",
            Mode::Coop => "●",
        }
    }
}

pub struct GameInfo {
    pub key: &'static str,
    pub title: &'static str,
    pub mode: Mode,
    /// Правило — одна фраза-цель (до ~55 знаков). Клавиши и раунды показываются отдельно, значками.
    pub rules: &'static str,
    /// Управление для подсказок: (кнопка, что делает коротко). Клавиши берутся из настроек.
    pub controls: &'static [(Ctl, &'static str)],
    /// Лимит времени раунда, секунды.
    pub limit: f32,
}

impl Game {
    pub const ALL: [Game; 33] = [
        Game::Musorovoz,
        Game::Divan,
        Game::Palych,
        Game::Luzha,
        Game::Fortochka,
        Game::Shashlyk,
        Game::Pochta,
        Game::Tarzanka,
        Game::Taburetki,
        Game::Petarda,
        Game::Kucha,
        Game::Kanat,
        Game::Skakalka,
        Game::Domofon,
        Game::Shelkovitsa,
        Game::Vyshibaly,
        Game::Melki,
        Game::Kroty,
        Game::Stometrovka,
        Game::Paintball,
        Game::Raid,
        Game::Zhiguli,
        Game::Duel,
        Game::Zelenka,
        Game::Futbol,
        Game::Dvoyniki,
        Game::Nozhichki,
        Game::Balkon,
        Game::Surf,
        Game::Glide,
        Game::Shukher,
        Game::Rally,
        Game::Neglushi,
    ];

    /// Игра в объёме: на афише билет «3D».
    pub fn deep(self) -> bool {
        matches!(self, Game::Neglushi | Game::Shukher | Game::Surf | Game::Glide | Game::Zhiguli | Game::Rally | Game::Paintball | Game::Balkon | Game::Luzha | Game::Futbol | Game::Kanat | Game::Vyshibaly | Game::Palych | Game::Taburetki | Game::Musorovoz | Game::Zelenka | Game::Dvoyniki) || self == Game::Petarda && petarda3d::on()
    }
    /// Закреплённый вид: из глаз или сбоку. Не зависит от голосования в прошлой игре.
    pub fn fixed_view(self) -> Option<bool> {
        match self {
            Game::Petarda | Game::Palych | Game::Neglushi => Some(true),
            Game::Kanat | Game::Vyshibaly => Some(false),
            _ => None,
        }
    }
    /// Перед игрой выбирают вид, а в ней работает V.
    pub fn two_views(self) -> bool {
        self.deep() && self.fixed_view().is_none()
    }

    /// Сколько команд бывает, по предпочтению. Пусто — все против всех.
    fn team_counts(self) -> &'static [usize] {
        match self {
            Game::Kanat | Game::Vyshibaly | Game::Futbol => &[2],
            Game::Paintball => &[4, 3, 2],
            Game::Shashlyk => &[3, 2],
            _ => &[],
        }
    }

    /// На сколько команд делить `n` игроков строго поровну; `None` — так не делится, не играем.
    /// Все против всех — одна «команда».
    pub fn team_count(self, n: usize) -> Option<usize> {
        // в фургон больше восьми не лезет
        if self == Game::Neglushi && n > 8 {
            return None;
        }
        let ks = self.team_counts();
        if ks.is_empty() {
            return Some(1);
        }
        ks.iter().copied().find(|&k| n >= k && n % k == 0)
    }

    pub fn from_key(k: &str) -> Option<Game> {
        Game::ALL.into_iter().find(|g| g.info().key == k)
    }

    pub fn info(self) -> GameInfo {
        match self {
            Game::None => GameInfo { key: "none", title: "", mode: Mode::Ffa, rules: "", controls: &[], limit: 1.0 },
            Game::Musorovoz => GameInfo {
                key: "musorovoz",
                title: "Мусоровоз",
                mode: Mode::Ffa,
                rules: "Полоса горит — беги вбок или прячься за укрытие",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Alt, "рывок"), (Ctl::Hit, "толкнуть"), (Ctl::View, "вид")],
                limit: 35.0,
            },
            Game::Divan => GameInfo {
                key: "divan",
                title: "Тащим диван",
                mode: Mode::Ffa,
                rules: "Жми в такт и первым затащи свой диван наверх",
                controls: &[(Ctl::Action, "жать в такт")],
                limit: 35.0,
            },
            Game::Palych => GameInfo {
                key: "palych",
                title: "Палыч проснулся",
                mode: Mode::Ffa,
                rules: "Беги к подъезду. Заворчал — замри",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Look, "смотреть")],
                limit: 35.0,
            },
            Game::Luzha => GameInfo {
                key: "luzha",
                title: "Лужа",
                mode: Mode::Ffa,
                rules: "Толкай соседей в воду. Последний сухой побеждает",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Alt, "рывок"), (Ctl::Hit, "толкнуть"), (Ctl::View, "вид")],
                limit: 35.0,
            },
            Game::Fortochka => GameInfo {
                key: "fortochka",
                title: "Форточка",
                mode: Mode::Ffa,
                rules: "Стройте пирамиду до колбасы",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "залезть"), (Ctl::Alt, "спрыгнуть")],
                limit: 35.0,
            },
            Game::Shashlyk => GameInfo {
                key: "shashlyk",
                title: "Шашлык соседа",
                mode: Mode::Teams,
                rules: "Один дразнит собаку, второй тащит сосиски в миску",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "взять / бросить / стащить"), (Ctl::Alt, "дразнить собаку")],
                limit: 35.0,
            },
            Game::Pochta => GameInfo {
                key: "pochta",
                title: "Голубиная почта",
                mode: Mode::Ffa,
                rules: "Уходи из-под теней, толкай туда соседей",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "толкнуть")],
                limit: 30.0,
            },
            Game::Tarzanka => GameInfo {
                key: "tarzanka",
                title: "Тарзанка",
                mode: Mode::Ffa,
                rules: "Отпускай на зелёном, прыгай дальше всех",
                controls: &[(Ctl::Action, "отпустить")],
                limit: 35.0,
            },
            // вторая волна: механики взяты из настоящих дворовых игр и известных мини-игр
            Game::Taburetki => GameInfo {
                key: "taburetki",
                title: "Табуретки",
                mode: Mode::Ffa,
                rules: "Стихла музыка — сядь и усиди до звонка",
                controls: &[(Ctl::Move, "бегать, сесть — подбежать"), (Ctl::Alt, "рывок"), (Ctl::Hit, "толкнуть, согнать"), (Ctl::View, "вид")],
                limit: 75.0,
            },
            Game::Petarda if petarda3d::on() => GameInfo {
                key: "petarda",
                title: "Петарда",
                mode: Mode::Ffa,
                rules: "Сорви бомбу с лица и кинь в соседа",
                controls: &[(Ctl::Move, "ходить"), (Ctl::Look, "смотреть"), (Ctl::Fire, "толкнуть / зажать и отпустить"), (Ctl::Alt, "бежать: держи")],
                limit: 210.0,
            },
            Game::Petarda => GameInfo {
                key: "petarda",
                title: "Петарда",
                mode: Mode::Ffa,
                rules: "Коснись соседа — петарда у него. Не держи, когда шарахнет",
                controls: &[(Ctl::Move, "бегать, передать — коснуться"), (Ctl::Alt, "рывок"), (Ctl::Action, "толкнуть")],
                limit: 85.0,
            },
            Game::Kucha => GameInfo {
                key: "kucha",
                title: "Куча песка",
                mode: Mode::Ffa,
                rules: "Проведи больше всех времени на макушке",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "рывок, столкнуть")],
                limit: 25.0,
            },
            Game::Kanat => GameInfo {
                key: "kanat",
                title: "Канат",
                mode: Mode::Teams,
                rules: "Жми чаще всех — тяни соперников в лужу",
                controls: &[(Ctl::Action, "тянуть: жми часто")],
                limit: 30.0,
            },
            Game::Skakalka => GameInfo {
                key: "skakalka",
                title: "Скакалка",
                mode: Mode::Ffa,
                rules: "Прыгай, когда верёвка у ног",
                controls: &[(Ctl::Action, "прыгнуть")],
                limit: 35.0,
            },
            Game::Domofon => GameInfo {
                key: "domofon",
                title: "Домофон",
                mode: Mode::Ffa,
                rules: "Запомни стрелки и набери так же",
                controls: &[(Ctl::Move, "набрать стрелку")],
                limit: 35.0,
            },
            Game::Shelkovitsa => GameInfo {
                key: "shelkovitsa",
                title: "Шелковица",
                mode: Mode::Ffa,
                rules: "Лови ягоды головой, жуков обходи",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "толкнуть")],
                limit: 30.0,
            },
            Game::Vyshibaly => GameInfo {
                key: "vyshibaly",
                title: "Вышибалы",
                mode: Mode::Teams,
                rules: "Попади мячом во врага",
                controls: &[(Ctl::Move, "бегать, целиться"), (Ctl::Alt, "рывок"), (Ctl::Action, "бросить, толкнуть")],
                limit: 35.0,
            },
            Game::Melki => GameInfo {
                key: "melki",
                title: "Мелки",
                mode: Mode::Ffa,
                rules: "Не врезайся в линии, отрезай дорогу соседям",
                controls: &[(Ctl::Move, "повернуть")],
                limit: 35.0,
            },
            Game::Kroty => GameInfo {
                key: "kroty",
                title: "Кроты",
                mode: Mode::Ffa,
                rules: "Стукай кротов, ёжика не трогай",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "стукнуть")],
                limit: 30.0,
            },
            Game::Stometrovka => GameInfo {
                key: "stometrovka",
                title: "Стометровка",
                mode: Mode::Ffa,
                rules: "Чередуй шаги, перепрыгивай бордюры",
                controls: &[(Ctl::Left, "левой"), (Ctl::Right, "правой"), (Ctl::Action, "прыжок")],
                limit: 35.0,
            },
            Game::Paintball => GameInfo {
                key: "paintball",
                title: "Стрелка",
                mode: Mode::Teams,
                rules: "Останься последним внутри сужающейся арены",
                controls: &[(Ctl::Move, "ходить"), (Ctl::Look, "смотреть"), (Ctl::Fire, "огонь"), (Ctl::Scope, "прицел"), (Ctl::Reload, "магазин"), (Ctl::Swap, "ствол"), (Ctl::Run, "бег"), (Ctl::Hop, "прыжок"), (Ctl::Slide, "подкат"), (Ctl::View, "вид")],
                limit: 45.0,
            },
            Game::Raid => GameInfo {
                key: "raid",
                title: "По крышам",
                mode: Mode::Ffa,
                rules: "Перепрыгни провалы и первым доберись живым до флага",
                controls: &[(Ctl::Left, "влево"), (Ctl::Right, "вправо"), (Ctl::Jump, "прыжок"), (Ctl::Alt, "стрелять")],
                limit: 35.0,
            },
            Game::Rally => GameInfo {
                key: "rally",
                title: "Ралли",
                mode: Mode::Ffa,
                rules: "Объезжай глубокую грязь и финишируй первым",
                controls: &[(Ctl::Move, "газ, тормоз, руль"), (Ctl::Action, "ручник"), (Ctl::View, "вид")],
                limit: 65.,
            },
            Game::Zhiguli => GameInfo {
                key: "zhiguli",
                title: "Жигули",
                mode: Mode::Ffa,
                rules: "Проедь все круги вокруг двора и приди первым",
                controls: &[(Ctl::Move, "газ, тормоз, руль"), (Ctl::Action, "ручник"), (Ctl::View, "вид")],
                // на раунд из настроек, то есть на два круга
                limit: 75.0,
            },
            Game::Dvoyniki => GameInfo {
                key: "dvoyniki",
                title: "Двойники",
                mode: Mode::Ffa,
                rules: "Слейся с толпой. Найди и стукни настоящих",
                controls: &[(Ctl::Move, "ходить"), (Ctl::Hit, "стукнуть"), (Ctl::Alt, "бежать: держи"), (Ctl::View, "вид")],
                limit: 60.0,
            },
            Game::Zelenka => GameInfo {
                key: "zelenka",
                title: "Зелёнка",
                mode: Mode::Ffa,
                rules: "Убегай от зелёных. Позеленел — лови остальных!",
                controls: &[(Ctl::Move, "бегать, заражать касанием"), (Ctl::View, "вид")],
                limit: 45.0,
            },
            Game::Nozhichki => GameInfo {
                key: "nozhichki",
                title: "Ножички",
                mode: Mode::Ffa,
                rules: "Обведи кусок земли и вернись. Хвост береги",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Alt, "рывок")],
                limit: 45.0,
            },
            Game::Shukher => GameInfo {
                key: "shukher",
                title: "Шухер!",
                mode: Mode::Ffa,
                rules: "Прячься среди вещей! Кого поймали, тоже ищет",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "прыгать"), (Ctl::Alt, "облик / удар"), (Ctl::Reload, "копия / фонарь"), (Ctl::View, "вид")],
                limit: 72.,
            },
            Game::Surf => GameInfo {
                key: "surf",
                title: "Сёрф",
                mode: Mode::Ffa,
                rules: "Жми в сторону гребня и долети до финиша первым",
                controls: &[(Ctl::Left, "на правом скате"), (Ctl::Right, "на левом"), (Ctl::Look, "рулить"), (Ctl::Reload, "вернуться"), (Ctl::View, "вид")],
                limit: 60.0,
            },
            Game::Glide => GameInfo {
                key: "glide",
                title: "На крыльях",
                mode: Mode::Ffa,
                rules: "Облетай дома и первым пройди все кольца по порядку",
                controls: &[(Ctl::Move, "рулить"), (Ctl::Up, "набор высоты"), (Ctl::Down, "пике"), (Ctl::Look, "рулить"), (Ctl::Reload, "вернуться"), (Ctl::View, "вид")],
                limit: 32.,
            },
            Game::Balkon => GameInfo {
                key: "balkon",
                title: "Балкон",
                mode: Mode::Ffa,
                rules: "Добеги до подъезда. Стрелок — не пусти никого",
                controls: &[(Ctl::Move, "бегать, целиться"), (Ctl::Hit, "толкнуть, стрелять"), (Ctl::Duck, "присесть"), (Ctl::Alt, "прицел"), (Ctl::View, "вид")],
                limit: 45.0,
            },
            Game::Futbol => GameInfo {
                key: "futbol",
                title: "Футбол",
                mode: Mode::Teams,
                rules: "Забей больше голов, чем соперники",
                controls: &[(Ctl::Move, "ходить, целиться"), (Ctl::Alt, "бег"), (Ctl::Slide, "подкат"), (Ctl::Hit, "пнуть, толкнуть"), (Ctl::View, "вид")],
                limit: 35.0,
            },
            Game::Neglushi => GameInfo {
                key: "neglushi",
                title: "Не глуши",
                mode: Mode::Coop,
                rules: "Доведите фургон до конца дороги, пока не догнала буря",
                controls: &[(Ctl::Move, "ходить, рулить"), (Ctl::Fire, "навести точку: взять, открыть, работать"), (Ctl::Take, "сесть, слезть; взяться со стволом в лапах"), (Ctl::Swap, "слоты"), (Ctl::Blade, "нож"), (Ctl::Reload, "магазин"), (Ctl::Run, "бежать")],
                // часов нет, торопит буря: она проходит всю дорогу за полчаса, а это — запас
                limit: 3600.0,
            },
            Game::Duel => GameInfo {
                key: "duel",
                title: "Дуэль",
                mode: Mode::Ffa,
                rules: "Окно зажглось — стреляй. Кошка в окне — обман",
                controls: &[(Ctl::Action, "стрелять")],
                limit: 35.0,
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
        yard::cooldowns(app);
        musorovoz::plugin(app);
        divan::plugin(app);
        palych::plugin(app);
        luzha::plugin(app);
        fortochka::plugin(app);
        shashlyk::plugin(app);
        pochta::plugin(app);
        tarzanka::plugin(app);
        taburetki::plugin(app);
        petarda::plugin(app);
        petarda3d::plugin(app);
        kucha::plugin(app);
        kanat::plugin(app);
        skakalka::plugin(app);
        domofon::plugin(app);
        shelkovitsa::plugin(app);
        vyshibaly::plugin(app);
        melki::plugin(app);
        kroty::plugin(app);
        stometrovka::plugin(app);
        paintball::plugin(app);
        raid::plugin(app);
        zhiguli::plugin(app);
        duel::plugin(app);
        zelenka::plugin(app);
        dvoyniki::plugin(app);
        futbol::plugin(app);
        nozhichki::plugin(app);
        balkon::plugin(app);
        surf::plugin(app);
        glide::plugin(app);
        shukher::plugin(app);
        neglushi::plugin(app);
    }
}

#[cfg(test)]
#[test]
fn teams_split_evenly() {
    for g in Game::ALL {
        assert_eq!(g.team_counts().is_empty(), g.info().mode != Mode::Teams, "{g:?}: режим и команды");
        for n in 2..=crate::net::proto::MAX_PLAYERS {
            if let Some(k) = g.team_count(n) {
                assert_eq!(n % k, 0, "{g:?} на {n}");
            }
        }
    }
    let ok = |g: Game| (2..=10).filter(|&n| g.team_count(n).is_some()).collect::<Vec<_>>();
    assert_eq!(ok(Game::Kanat), [2, 4, 6, 8, 10]);
    assert_eq!(ok(Game::Futbol), [2, 4, 6, 8, 10]);
    assert_eq!(ok(Game::Paintball), [2, 3, 4, 6, 8, 9, 10]);
    assert_eq!(ok(Game::Shashlyk), [2, 3, 4, 6, 8, 9, 10]);
    assert_eq!((Game::Paintball.team_count(8), Game::Shashlyk.team_count(6)), (Some(4), Some(3)));
}

#[cfg(test)]
#[test]
fn rules_are_one_phrase() {
    for g in Game::ALL {
        let n = g.info().rules.chars().count();
        assert!(n <= 60, "{g:?}: правило {n} знаков — одна фраза, до ~55");
    }
}

/// Состояние всех мини-игр — для предсказания (`net::shadow`).
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    kit::sim_types(r);
    stub::sim_types(r);
    yard::sim_types(r);
    hit::sim_types(r);
    musorovoz::sim_types(r);
    divan::sim_types(r);
    palych::sim_types(r);
    luzha::sim_types(r);
    fortochka::sim_types(r);
    shashlyk::sim_types(r);
    pochta::sim_types(r);
    tarzanka::sim_types(r);
    taburetki::sim_types(r);
    petarda::sim_types(r);
    petarda3d::sim_types(r);
    kucha::sim_types(r);
    kanat::sim_types(r);
    skakalka::sim_types(r);
    domofon::sim_types(r);
    shelkovitsa::sim_types(r);
    vyshibaly::sim_types(r);
    melki::sim_types(r);
    kroty::sim_types(r);
    stometrovka::sim_types(r);
    paintball::sim_types(r);
    raid::sim_types(r);
    zhiguli::sim_types(r);
    duel::sim_types(r);
    zelenka::sim_types(r);
    dvoyniki::sim_types(r);
    futbol::sim_types(r);
    nozhichki::sim_types(r);
    balkon::sim_types(r);
    surf::sim_types(r);
    glide::sim_types(r);
    shukher::sim_types(r);
    neglushi::sim_types(r);
}
