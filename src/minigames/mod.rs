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

pub mod divan;
pub mod domofon;
pub mod duel;
pub mod fortochka;
pub mod kanat;
mod kit;
pub mod kroty;
pub mod kucha;
pub mod luzha;
pub mod melki;
pub mod musorovoz;
pub mod palych;
pub mod petarda;
pub mod pochta;
pub mod shashlyk;
pub mod shelkovitsa;
pub mod skakalka;
pub mod stometrovka;
pub mod stub;
pub mod taburetki;
pub mod tarzanka;
pub mod vyshibaly;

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
    Duel,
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
    /// Управление для подсказок: (кнопка, что делает коротко). Клавиши берутся из настроек.
    pub controls: &'static [(Ctl, &'static str)],
    /// Что происходит с последним.
    pub fail: &'static str,
    /// Лимит времени раунда, секунды.
    pub limit: f32,
}

impl Game {
    pub const ALL: [Game; 20] = [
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
        Game::Duel,
    ];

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
                rules: "Мусоровоз сдаёт задом по полосам двора. Полоса мигает — сейчас поедет: встань в тень за бачком, лавкой или гаражом. Укрытия трескаются и ломаются!",
                controls: &[(Ctl::Move, "бегать")],
                fail: "уезжает в кузове и машет лапкой",
                limit: 45.0,
            },
            Game::Divan => GameInfo {
                key: "divan",
                title: "Тащим диван",
                mode: Mode::CoopBetray,
                rules: "Команды несут диваны на седьмой этаж. Жмите действие, когда метки такта сходятся. Зажмёшь второе действие — отпустишь угол: команда едет вниз, а бонус твой.",
                controls: &[(Ctl::Action, "жать в такт"), (Ctl::Alt, "держать: бросить угол")],
                fail: "едет вниз на диване по ступенькам",
                limit: 45.0,
            },
            Game::Palych => GameInfo {
                key: "palych",
                title: "Палыч проснулся",
                mode: Mode::Ffa,
                rules: "Палыч метёт спиной к двору. Беги к подъезду, пока он метёт. Заворчал — сейчас обернётся: замри! Кто шевельнётся под взглядом, того заметут обратно на старт.",
                controls: &[(Ctl::Move, "бегать, заворчал — замри")],
                fail: "его заметают в совок",
                limit: 45.0,
            },
            Game::Luzha => GameInfo {
                key: "luzha",
                title: "Лужа",
                mode: Mode::Ffa,
                rules: "Сухой пятачок сжимается, со всех сторон наступает лужа. Толкай соседей в воду рывком. Ступил в воду — выбыл. Последний сухой побеждает.",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "толкнуть")],
                fail: "ходит мокрым и грязным до конца матча",
                limit: 45.0,
            },
            Game::Fortochka => GameInfo {
                key: "fortochka",
                title: "Форточка",
                mode: Mode::CoopBetray,
                rules: "Стройте пирамиду из зверей до форточки с колбасой. Не шатайтесь — рухнет! Верхний решает, делиться ли.",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "залезть / поделиться"), (Ctl::Alt, "спрыгнуть / зажать")],
                fail: "застревает в форточке задом наружу",
                limit: 45.0,
            },
            Game::Shashlyk => GameInfo {
                key: "shashlyk",
                title: "Шашлык соседа",
                mode: Mode::Teams,
                rules: "Пары воруют сосиски с мангала в свою миску. Один дразнит собаку, второй таскает. Чем больше украдено, тем злее собака.",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "взять / бросить / стащить"), (Ctl::Alt, "дразнить собаку")],
                fail: "собака утаскивает его за хвост",
                limit: 45.0,
            },
            Game::Pochta => GameInfo {
                key: "pochta",
                title: "Голубиная почта",
                mode: Mode::Ffa,
                rules: "Над двором летают голуби. На асфальте растёт тень — сейчас шлёпнет. Уходи из-под теней и выталкивай туда соседей. Меньше попаданий — выше место.",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "толкнуть")],
                fail: "весь в белых пятнах",
                limit: 45.0,
            },
            Game::Tarzanka => GameInfo {
                key: "tarzanka",
                title: "Тарзанка",
                mode: Mode::CoopBetray,
                rules: "Ловцы висят на тарзанках, прыгуны перелетают по цепочке на тот край стройки. Отпускай, когда пунктир зелёный. Ловец может не поймать и получить +2 крышечки. Роли меняются сменами.",
                controls: &[(Ctl::Action, "прыгнуть / поймать"), (Ctl::Alt, "не ловить (+2 тебе)")],
                fail: "висит на арматуре до следующей игры",
                limit: 45.0,
            },
            // вторая волна: механики взяты из настоящих дворовых игр и известных мини-игр
            Game::Taburetki => GameInfo {
                key: "taburetki",
                title: "Табуретки",
                mode: Mode::Ffa,
                rules: "Музыкальные стулья. Пока играет магнитола — гуляй. Музыка стихла — падают табуретки, их на одну меньше, чем вас (в большой толпе — на две). Сядь на свободную! Кому не хватило — выбыл.",
                controls: &[(Ctl::Move, "бегать, сесть — подбежать"), (Ctl::Action, "рывок, толкнуть")],
                fail: "несёт табуретки обратно бабе Зине на пятый этаж",
                limit: 45.0,
            },
            Game::Petarda => GameInfo {
                key: "petarda",
                title: "Петарда",
                mode: Mode::Ffa,
                rules: "Горячая картошка. У кого-то в лапах горит петарда: коснись соседа — и она у него. Шарахнуло — держащий выбыл. Сразу обратно передать нельзя.",
                controls: &[(Ctl::Move, "бегать, передать — коснуться"), (Ctl::Action, "рывок")],
                fail: "ходит в саже до утра",
                limit: 45.0,
            },
            Game::Kucha => GameInfo {
                key: "kucha",
                title: "Куча песка",
                mode: Mode::Ffa,
                rules: "Царь горы. Стой на макушке кучи — капают очки; стоите толпой — делите. Сталкивай соседей рывком, склон тормозит.",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "рывок, столкнуть")],
                fail: "закапывают в песок по уши",
                limit: 45.0,
            },
            Game::Kanat => GameInfo {
                key: "kanat",
                title: "Канат",
                mode: Mode::Teams,
                rules: "Перетягивание каната над лужей, команда на команду. Жми действие как можно чаще! Перетянули за отметку — проигравшие в луже. Самый ленивый получает беду.",
                controls: &[(Ctl::Action, "тянуть: жми часто")],
                fail: "его вылавливают из лужи сачком",
                limit: 30.0,
            },
            Game::Skakalka => GameInfo {
                key: "skakalka",
                title: "Скакалка",
                mode: Mode::Ffa,
                rules: "Двое крутят длинную скакалку, все прыгают. Прыгай, когда верёвка внизу у ног! Задел — выбыл. Крутят всё быстрее.",
                controls: &[(Ctl::Action, "прыгнуть")],
                fail: "крутит скакалку до утра",
                limit: 45.0,
            },
            Game::Domofon => GameInfo {
                key: "domofon",
                title: "Домофон",
                mode: Mode::Ffa,
                rules: "Повторюшка. Домофон мигает кодом из стрелок: запомни и набери так же. Каждый круг код длиннее. Ошибся или не успел — дверь не открылась, выбыл.",
                controls: &[(Ctl::Move, "набрать стрелку")],
                fail: "ночует под дверью: код так и не вспомнил",
                limit: 45.0,
            },
            Game::Shelkovitsa => GameInfo {
                key: "shelkovitsa",
                title: "Шелковица",
                mode: Mode::Ffa,
                rules: "С шелковицы сыплются ягоды — лови головой. Ягода +1, большая гроздь +3. Майский жук оглушает. Тень на земле — куда упадёт.",
                controls: &[(Ctl::Move, "бегать")],
                fail: "отстирывает фиолетовые пятна",
                limit: 40.0,
            },
            Game::Vyshibaly => GameInfo {
                key: "vyshibaly",
                title: "Вышибалы",
                mode: Mode::Teams,
                rules: "Две команды по сторонам двора. Мяч подбирается сам — кидай во врагов: попал — выбыл. Поймал летящий мяч — выбыл кидавший. Чья команда устоит, та и победила.",
                controls: &[(Ctl::Move, "бегать, целиться"), (Ctl::Action, "бросить"), (Ctl::Alt, "поймать")],
                fail: "сторожит мяч у гаражей до утра",
                limit: 45.0,
            },
            Game::Melki => GameInfo {
                key: "melki",
                title: "Мелки",
                mode: Mode::Ffa,
                rules: "Каждый ведёт мелом линию за собой и не может остановиться. Врезался в линию или в край — выбыл. Отрезай соседям дорогу!",
                controls: &[(Ctl::Move, "повернуть")],
                fail: "отмывает асфальт от мела",
                limit: 45.0,
            },
            Game::Kroty => GameInfo {
                key: "kroty",
                title: "Кроты",
                mode: Mode::Ffa,
                rules: "Бей крота. На грядках бабы Зины вылезают кроты: подбеги и стукни. Крот +1, золотой +3. Ёжика не трогай — колется!",
                controls: &[(Ctl::Move, "бегать"), (Ctl::Action, "стукнуть")],
                fail: "вскапывает бабе Зине грядки",
                limit: 40.0,
            },
            Game::Stometrovka => GameInfo {
                key: "stometrovka",
                title: "Стометровка",
                mode: Mode::Ffa,
                rules: "Забег до ларька с барьерами. Жми два действия по очереди — чем чаще, тем быстрее; одну кнопку дважды — споткнёшься. Перед бордюром прыгай!",
                controls: &[(Ctl::Action, "левой"), (Ctl::Alt, "правой"), (Ctl::Move, "вверх: прыжок")],
                fail: "бежит за хлебом для всех",
                limit: 40.0,
            },
            Game::Duel => GameInfo {
                key: "duel",
                title: "Дуэль",
                mode: Mode::Ffa,
                rules: "Водяные пистолеты, кто быстрее. Ждите: зажглось окно — стреляй! Кошка в окне — обман. Выстрел раньше времени — фальстарт. Пять выстрелов.",
                controls: &[(Ctl::Action, "стрелять")],
                fail: "мокрый с головы до хвоста",
                limit: 45.0,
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
        duel::plugin(app);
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
    duel::sim_types(r);
}
