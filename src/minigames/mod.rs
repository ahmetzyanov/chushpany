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
pub mod divan;
pub mod domofon;
pub mod duel;
pub mod dvoyniki;
pub mod fortochka;
pub mod futbol;
pub mod kanat;
mod kit;
pub mod kroty;
pub mod kucha;
pub mod luzha;
pub mod melki;
pub mod musorovoz;
pub mod nozhichki;
pub mod palych;
pub mod petarda;
pub mod pochta;
pub mod shashlyk;
pub mod shelkovitsa;
pub mod skakalka;
pub mod stometrovka;
pub mod paintball;
pub mod raid;
pub mod zhiguli;
pub mod stub;
pub mod taburetki;
pub mod tarzanka;
pub mod vyshibaly;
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Ffa,
    Teams,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Ffa => "все против всех",
            Mode::Teams => "командами",
        }
    }
    /// Значок режима на карточках: мечи — все против всех, половинки — команды.
    pub fn icon(self) -> &'static str {
        match self {
            Mode::Ffa => "⚔",
            Mode::Teams => "◐",
        }
    }
}

pub struct GameInfo {
    pub key: &'static str,
    pub title: &'static str,
    pub mode: Mode,
    /// Правило — одна фраза-цель (до ~55 знаков). Клавиши, беда, раунды показываются отдельно, значками.
    pub rules: &'static str,
    /// Управление для подсказок: (кнопка, что делает коротко). Клавиши берутся из настроек.
    pub controls: &'static [(Ctl, &'static str)],
    /// Что происходит с последним.
    pub fail: &'static str,
    /// Лимит времени раунда, секунды.
    pub limit: f32,
}

impl Game {
    pub const ALL: [Game; 28] = [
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
    ];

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
            Game::None => GameInfo { key: "none", title: "", mode: Mode::Ffa, rules: "", controls: &[], fail: "", limit: 1.0 },
            Game::Musorovoz => GameInfo {
                key: "musorovoz",
                title: "Мусоровоз",
                mode: Mode::Ffa,
                rules: "Полоса мигает — прячься в тень за укрытием",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Alt, "рывок"), (Ctl::Action, "толкнуть")],
                fail: "уезжает в кузове и машет лапкой",
                limit: 35.0,
            },
            Game::Divan => GameInfo {
                key: "divan",
                title: "Тащим диван",
                mode: Mode::Ffa,
                rules: "Жми в такт и первым затащи свой диван наверх",
                controls: &[(Ctl::Action, "жать в такт")],
                fail: "едет вниз на диване по ступенькам",
                limit: 35.0,
            },
            Game::Palych => GameInfo {
                key: "palych",
                title: "Палыч проснулся",
                mode: Mode::Ffa,
                rules: "Беги к подъезду. Заворчал — замри",
                controls: &[(Ctl::Move, "бегать, заворчал — замри")],
                fail: "его заметают в совок",
                limit: 35.0,
            },
            Game::Luzha => GameInfo {
                key: "luzha",
                title: "Лужа",
                mode: Mode::Ffa,
                rules: "Толкай соседей в воду. Последний сухой побеждает",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Alt, "рывок"), (Ctl::Action, "толкнуть")],
                fail: "ходит мокрым и грязным до конца матча",
                limit: 35.0,
            },
            Game::Fortochka => GameInfo {
                key: "fortochka",
                title: "Форточка",
                mode: Mode::Ffa,
                rules: "Стройте пирамиду до колбасы",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "залезть"), (Ctl::Alt, "спрыгнуть")],
                fail: "застревает в форточке задом наружу",
                limit: 35.0,
            },
            Game::Shashlyk => GameInfo {
                key: "shashlyk",
                title: "Шашлык соседа",
                mode: Mode::Teams,
                rules: "Один дразнит собаку, второй тащит сосиски в миску",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "взять / бросить / стащить"), (Ctl::Alt, "дразнить собаку")],
                fail: "собака утаскивает его за хвост",
                limit: 35.0,
            },
            Game::Pochta => GameInfo {
                key: "pochta",
                title: "Голубиная почта",
                mode: Mode::Ffa,
                rules: "Уходи из-под теней, толкай туда соседей",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "толкнуть")],
                fail: "весь в белых пятнах",
                limit: 30.0,
            },
            Game::Tarzanka => GameInfo {
                key: "tarzanka",
                title: "Тарзанка",
                mode: Mode::Ffa,
                rules: "Отпускай на зелёном, прыгай дальше всех",
                controls: &[(Ctl::Action, "отпустить")],
                fail: "висит на арматуре до следующей игры",
                limit: 35.0,
            },
            // вторая волна: механики взяты из настоящих дворовых игр и известных мини-игр
            Game::Taburetki => GameInfo {
                key: "taburetki",
                title: "Табуретки",
                mode: Mode::Ffa,
                rules: "Музыка стихла — садись. Кому не хватило — выбыл",
                controls: &[(Ctl::Move, "бегать, сесть — подбежать"), (Ctl::Alt, "рывок"), (Ctl::Action, "толкнуть, согнать")],
                fail: "несёт табуретки обратно бабе Зине на пятый этаж",
                limit: 75.0,
            },
            Game::Petarda => GameInfo {
                key: "petarda",
                title: "Петарда",
                mode: Mode::Ffa,
                rules: "Коснись соседа — петарда у него. Не держи, когда шарахнет",
                controls: &[(Ctl::Move, "бегать, передать — коснуться"), (Ctl::Alt, "рывок"), (Ctl::Action, "толкнуть")],
                fail: "ходит в саже до утра",
                limit: 85.0,
            },
            Game::Kucha => GameInfo {
                key: "kucha",
                title: "Куча песка",
                mode: Mode::Ffa,
                rules: "Проведи больше всех времени на макушке",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "рывок, столкнуть")],
                fail: "закапывают в песок по уши",
                limit: 25.0,
            },
            Game::Kanat => GameInfo {
                key: "kanat",
                title: "Канат",
                mode: Mode::Teams,
                rules: "Жми чаще всех — тяни соперников в лужу",
                controls: &[(Ctl::Action, "тянуть: жми часто")],
                fail: "его вылавливают из лужи сачком",
                limit: 30.0,
            },
            Game::Skakalka => GameInfo {
                key: "skakalka",
                title: "Скакалка",
                mode: Mode::Ffa,
                rules: "Прыгай, когда верёвка у ног",
                controls: &[(Ctl::Action, "прыгнуть")],
                fail: "крутит скакалку до утра",
                limit: 35.0,
            },
            Game::Domofon => GameInfo {
                key: "domofon",
                title: "Домофон",
                mode: Mode::Ffa,
                rules: "Запомни стрелки и набери так же",
                controls: &[(Ctl::Move, "набрать стрелку")],
                fail: "ночует под дверью: код так и не вспомнил",
                limit: 35.0,
            },
            Game::Shelkovitsa => GameInfo {
                key: "shelkovitsa",
                title: "Шелковица",
                mode: Mode::Ffa,
                rules: "Лови ягоды головой, жуков обходи",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "толкнуть")],
                fail: "отстирывает фиолетовые пятна",
                limit: 30.0,
            },
            Game::Vyshibaly => GameInfo {
                key: "vyshibaly",
                title: "Вышибалы",
                mode: Mode::Teams,
                rules: "Попади мячом во врага",
                controls: &[(Ctl::Move, "бегать, целиться"), (Ctl::Alt, "рывок"), (Ctl::Action, "бросить, толкнуть")],
                fail: "сторожит мяч у гаражей до утра",
                limit: 35.0,
            },
            Game::Melki => GameInfo {
                key: "melki",
                title: "Мелки",
                mode: Mode::Ffa,
                rules: "Не врезайся в линии, отрезай дорогу соседям",
                controls: &[(Ctl::Move, "повернуть")],
                fail: "отмывает асфальт от мела",
                limit: 35.0,
            },
            Game::Kroty => GameInfo {
                key: "kroty",
                title: "Кроты",
                mode: Mode::Ffa,
                rules: "Стукай кротов, ёжика не трогай",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "стукнуть")],
                fail: "вскапывает бабе Зине грядки",
                limit: 30.0,
            },
            Game::Stometrovka => GameInfo {
                key: "stometrovka",
                title: "Стометровка",
                mode: Mode::Ffa,
                rules: "Чередуй шаги, перепрыгивай бордюры",
                controls: &[(Ctl::Left, "левой"), (Ctl::Right, "правой"), (Ctl::Action, "прыжок")],
                fail: "бежит за хлебом для всех",
                limit: 35.0,
            },
            Game::Paintball => GameInfo {
                key: "paintball",
                title: "Пейнтбол",
                mode: Mode::Teams,
                rules: "Останься последним внутри сужающейся арены",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "огонь по ближайшему")],
                fail: "отмывает краску с гаражей",
                limit: 45.0,
            },
            Game::Raid => GameInfo {
                key: "raid",
                title: "По крышам",
                mode: Mode::Ffa,
                rules: "Перепрыгни провалы и первым доберись живым до флага",
                controls: &[(Ctl::Left, "влево"), (Ctl::Right, "вправо"), (Ctl::Up, "прыжок"), (Ctl::Action, "прыжок"), (Ctl::Alt, "стрелять")],
                fail: "остаётся чинить крыши",
                limit: 35.0,
            },
            Game::Zhiguli => GameInfo {
                key: "zhiguli",
                title: "Жигули",
                mode: Mode::Ffa,
                rules: "Проедь все круги вокруг двора и приди первым",
                controls: &[(Ctl::Up, "газ"), (Ctl::Left, "влево"), (Ctl::Down, "тормоз / назад"), (Ctl::Right, "вправо"), (Ctl::Action, "ручник")],
                fail: "толкает Жигули до гаража",
                // на раунд из настроек, то есть на два круга
                limit: 75.0,
            },
            Game::Dvoyniki => GameInfo {
                key: "dvoyniki",
                title: "Двойники",
                mode: Mode::Ffa,
                rules: "Слейся с толпой. Найди и стукни настоящих",
                controls: &[(Ctl::Move, "ходить"), (Ctl::Action, "стукнуть"), (Ctl::Alt, "бежать: держи")],
                fail: "маска слетела, все видели",
                limit: 60.0,
            },
            Game::Zelenka => GameInfo {
                key: "zelenka",
                title: "Зелёнка",
                mode: Mode::Ffa,
                rules: "Убегай от зелёных. Позеленел — лови остальных!",
                controls: &[(Ctl::Move, "бегать, заражать касанием")],
                fail: "отмывает зелёнку до утра",
                limit: 45.0,
            },
            Game::Nozhichki => GameInfo {
                key: "nozhichki",
                title: "Ножички",
                mode: Mode::Ffa,
                rules: "Обведи кусок земли и вернись. Хвост береги",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "метнуть нож"), (Ctl::Alt, "рывок")],
                fail: "сидит на бордюре без земли",
                limit: 45.0,
            },
            Game::Balkon => GameInfo {
                key: "balkon",
                title: "Балкон",
                mode: Mode::Ffa,
                rules: "Добеги до подъезда сухим. Стрелок — не пусти никого",
                controls: &[(Ctl::Move, "бегать, целиться"), (Ctl::Action, "толкнуть, стрелять"), (Ctl::Alt, "прицел")],
                fail: "сохнет на верёвке до утра",
                limit: 45.0,
            },
            Game::Futbol => GameInfo {
                key: "futbol",
                title: "Футбол",
                mode: Mode::Teams,
                rules: "Забей больше голов, чем соперники",
                controls: &[(Ctl::Move, "бегать, целиться"), (Ctl::Alt, "рывок"), (Ctl::Action, "пнуть, толкнуть")],
                fail: "лезет за мячом на крышу гаража",
                limit: 35.0,
            },
            Game::Duel => GameInfo {
                key: "duel",
                title: "Дуэль",
                mode: Mode::Ffa,
                rules: "Окно зажглось — стреляй. Кошка в окне — обман",
                controls: &[(Ctl::Action, "стрелять")],
                fail: "мокрый с головы до хвоста",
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
    }
}

#[cfg(test)]
#[test]
fn teams_split_evenly() {
    for g in Game::ALL {
        assert_eq!(g.team_counts().is_empty(), g.info().mode == Mode::Ffa, "{g:?}: режим и команды");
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
}
