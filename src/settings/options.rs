//! Описание параметра одно для меню, файла и сброса.
use super::{CAPS, DEFAULT_KEYS, Settings};

pub(super) const SECTIONS: [&str; 8] = ["Графика", "Управление", "Мышь и камера", "Прицел", "Звук", "Интерфейс", "Игра", "Доступность"];
// Игровой процесс — отдельная вкладка перед доступностью.
pub(super) const GAME: usize = 6;
pub(super) const ACCESS: usize = 7;
pub(super) const YES: &[&str] = &["Выкл", "Вкл"];
const HOLD: &[&str] = &["Удерживать", "Переключать"];
const LEVEL: &[&str] = &["Низкое", "Среднее", "Высокое"];
const COLORS: &[&str] = &["Белый", "Зелёный", "Голубой", "Красный", "Жёлтый", "Розовый"];
pub(super) const RGB: [[u8; 3]; 6] = [[255, 255, 255], [70, 255, 100], [0, 220, 255], [255, 66, 50], [255, 205, 38], [255, 95, 202]];

#[derive(Clone, Copy)]
pub(super) struct Spec {
    pub key: &'static str,
    pub group: usize,
    pub label: &'static str,
    pub min: i32,
    pub max: i32,
    pub initial: i32,
    pub step: i32,
    pub names: &'static [&'static str],
}
macro_rules! options {
    ($($id:ident: $group:expr, $label:literal, $min:literal, $max:literal, $default:literal, $step:literal, $names:expr;)*) => {
        #[repr(usize)]
        #[derive(Clone,Copy,Debug,PartialEq,Eq)]
        pub enum Opt { $($id,)* }
        impl Opt {
            pub(super) const ALL:&'static [Self]=&[$(Self::$id,)*];
            pub(super) fn spec(self)->Spec {
                match self { $(Self::$id=>Spec {key:stringify!($id),group:$group,label:$label,min:$min,max:$max,initial:$default,step:$step,names:$names},)* }
            }
        }
    }
}
options! {
    Window:0,"Режим экрана",0,2,0,1,&["Окно","Без рамки","Полный экран"];
    Resolution:0,"Разрешение окна",0,4,1,1,&["960 × 540","1280 × 720","1600 × 900","1920 × 1080","2560 × 1440"];
    Quality:0,"Качество",0,3,3,1,&["Низкое","Среднее","Высокое","Своё"];
    Adaptive:0,"Динамическая детализация",0,1,0,1,YES;
    Render:0,"Масштаб рендера",50,100,100,5,&[];
    Shadows:0,"Тени",0,2,2,1,&["Выкл","Простые","Полные"];
    Msaa:0,"Сглаживание",0,1,1,1,&["Выкл","MSAA ×4"];
    Detail:0,"Окружение",0,2,2,1,LEVEL;
    Mirror:0,"Отражения в зеркалах",0,3,3,1,&["Выкл","Низкие","Средние","Высокие"];
    Particles:0,"Частицы и эффекты",0,2,2,1,LEVEL;
    Sync:0,"VSync",0,1,1,1,YES;
    Cap:0,"Лимит FPS",0,3,0,1,&["Без лимита","30","60","120"];
    Bright:0,"Яркость",50,150,100,5,&[];
    Sprint:1,"Бег",0,1,0,1,HOLD;
    Crouch:1,"Приседание",0,1,0,1,HOLD;
    Zoom:1,"Прицеливание",0,1,0,1,HOLD;
    AutoRun:1,"Автобег",0,1,0,1,YES;
    Pad:1,"Скорость стика",10,300,100,5,&[];
    LeftZone:1,"Мёртвая зона слева",0,80,25,1,&[];
    RightZone:1,"Мёртвая зона справа",0,80,15,1,&[];
    Sense:2,"Чувствительность",1,400,100,5,&[];
    Ads:2,"При прицеливании",1,300,100,5,&[];
    Scope:2,"Оптика",1,300,100,5,&[];
    Horizontal:2,"По горизонтали",1,300,100,5,&[];
    Vertical:2,"По вертикали",1,300,100,5,&[];
    InvertX:2,"Инверсия X",0,1,0,1,YES;
    InvertY:2,"Инверсия Y",0,1,0,1,YES;
    Smooth:2,"Сглаживание мыши",0,100,0,5,&[];
    Fov:2,"Угол обзора",45,100,90,1,&[];
    CarFov:2,"Угол обзора в машине",45,100,75,1,&[];
    Shake:2,"Тряска камеры",0,100,100,5,&[];
    Slot:3,"Набор",0,2,0,1,&["1","2","3"];
    Backdrop:3,"Фон для проверки",0,2,2,1,&["Светлый","Тёмный","Двор"];
    Palette:3,"Цвет",0,6,0,1,&["Белый","Зелёный","Голубой","Красный","Жёлтый","Розовый","Свой RGB"];
    Shape:3,"Форма",0,3,3,1,&["Точка","Крест","Круг","Крест с точкой"];
    Red:3,"Красный",0,255,255,5,&[];
    Green:3,"Зелёный",0,255,255,5,&[];
    Blue:3,"Синий",0,255,255,5,&[];
    Size:3,"Размер",2,28,9,1,&[];
    Width:3,"Толщина",1,8,2,1,&[];
    Gap:3,"Зазор",0,18,6,1,&[];
    Dot:3,"Центральная точка",1,16,3,1,&[];
    Outline:3,"Обводка",0,5,1,1,&[];
    Opacity:3,"Непрозрачность",0,100,100,5,&[];
    Dynamic:3,"Динамический",0,1,1,1,YES;
    Hide:3,"Скрыть при наведении",0,1,1,1,YES;
    Mark:3,"Метка попадания",0,3,1,1,&["Нет","Крестик","Кольцо","Точка"];
    HitColor:3,"Цвет попадания",0,5,0,1,COLORS;
    Head:3,"Попадание в голову",0,3,1,1,&["Нет","Крестик","Кольцо","Точка"];
    HeadColor:3,"Цвет в голову",0,5,4,1,COLORS;
    Volume:4,"Общая громкость",0,100,80,5,&[];
    Music:4,"Музыка",0,100,35,5,&[];
    Sfx:4,"Все эффекты",0,100,80,5,&[];
    Shots:4,"Выстрелы",0,100,100,5,&[];
    Steps:4,"Шаги",0,100,100,5,&[];
    Ambient:4,"Окружение",0,100,100,5,&[];
    Clicks:4,"Интерфейс",0,100,100,5,&[];
    Hits:4,"Попадания",0,100,100,5,&[];
    Talk:4,"Голос",0,2,0,1,&["Всегда","По кнопке","Выключен"];
    Voices:4,"Голоса других",0,100,100,5,&[];
    Mute:4,"Без звука в фоне",0,1,0,1,YES;
    Fps:5,"Счётчик FPS",0,1,0,1,YES;
    Ping:5,"Пинг",0,1,0,1,YES;
    Scale:5,"Масштаб интерфейса",75,125,100,5,&[];
    Reload:GAME,"Автоперезарядка",0,1,1,1,YES;
    Switch:GAME,"Смена при пустом",0,1,0,1,YES;
    Wheel:GAME,"Смена колёсиком",0,1,0,1,YES;
    Remember:GAME,"Помнить оружие",0,1,0,1,YES;
    Skip:GAME,"Пропуск подсказок",0,1,0,1,YES;
    Confirm:GAME,"Подтверждать выход",0,1,0,1,YES;
    Model:GAME,"Оружие в кадре",0,1,1,1,YES;
    LeftHand:GAME,"Оружие слева",0,1,0,1,YES;
    Vision:ACCESS,"Цветовое зрение",0,3,0,1,&["Обычное","Протанопия","Дейтеранопия","Тританопия"];
    Contrast:ACCESS,"Высокий контраст",0,1,0,1,YES;
    Flashes:ACCESS,"Меньше вспышек",0,1,0,1,YES;
    Still:ACCESS,"Без тряски",0,1,0,1,YES;
    Large:ACCESS,"Крупный текст",0,1,0,1,YES;
    Simple:ACCESS,"Простые эффекты",0,1,0,1,YES;
}

use Opt::*;
pub(super) const COUNT: usize = Opt::ALL.len();
const START: usize = Shape as usize;
const END: usize = HeadColor as usize + 1;
pub(super) const CODE_LENGTH: usize = 2 * (END - START);
type SlotData = [i32; END - START];

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Values {
    data: [i32; COUNT],
    slots: [SlotData; 3],
}
impl Default for Values {
    fn default() -> Self {
        let data = std::array::from_fn(|i| Opt::ALL[i].spec().initial);
        Self { data, slots: [data[START..END].try_into().unwrap(); 3] }
    }
}
impl Settings {
    pub fn val(&self, k: Opt) -> i32 {
        self.values.data[k as usize]
    }
    pub fn on(&self, k: Opt) -> bool {
        self.val(k) != 0
    }
    pub fn factor(&self, k: Opt) -> f32 {
        self.val(k) as f32 * 0.01
    }
    pub fn shake(&self) -> f32 {
        if self.on(Still) { 0. } else { self.factor(Shake) }
    }
    pub fn effects(&self) -> i32 {
        if self.on(Simple) { 0 } else { self.val(Particles) }
    }
    fn sync_slot(&mut self) {
        let i = self.val(Slot) as usize;
        self.values.slots[i].copy_from_slice(&self.values.data[START..END]);
        let rgb = [self.val(Red), self.val(Green), self.val(Blue)];
        self.values.data[Palette as usize] = RGB.iter().position(|v| v.map(i32::from) == rgb).unwrap_or(6) as i32;
    }
    pub(crate) fn change(&mut self, k: Opt, v: i32) {
        let d = k.spec();
        let v = v.clamp(d.min, d.max);
        self.values.data[k as usize] = v;
        match k {
            Slot => self.values.data[START..END].copy_from_slice(&self.values.slots[v as usize]),
            Palette if v < 6 => self.values.data[Red as usize..=Blue as usize].copy_from_slice(&RGB[v as usize].map(i32::from)),
            Quality if v < 3 => {
                for (key, n) in [(Shadows, v), (Detail, v), (Particles, v), (Mirror, v + 1), (Msaa, (v > 0) as i32), (Render, [65, 85, 100][v as usize])] {
                    self.values.data[key as usize] = n;
                }
            }
            Render => {
                self.values.data[Quality as usize] = 3;
            }
            Shadows | Msaa | Detail | Mirror | Particles => self.values.data[Quality as usize] = 3,
            _ => {}
        }
        if d.group == 3 {
            self.sync_slot();
        }
    }
    pub(super) fn reset_group(&mut self, group: usize) {
        let defaults = Values::default();
        for &k in Opt::ALL.iter().filter(|k| k.spec().group == group) {
            self.values.data[k as usize] = defaults.data[k as usize];
        }
        match group {
            1 => self.keys = DEFAULT_KEYS,
            3 => self.values.slots = defaults.slots,
            GAME => self.last_hand = 0,
            _ => {}
        }
    }
    pub(super) fn code(&self, i: usize) -> String {
        self.values.slots[i].iter().map(|x| format!("{x:02X}")).collect()
    }
    pub(super) fn import(&mut self, i: usize, code: &str) -> bool {
        if !code.is_ascii() || code.len() != CODE_LENGTH {
            return false;
        }
        let mut values = [0; END - START];
        for (j, n) in values.iter_mut().enumerate() {
            let Ok(v) = i32::from_str_radix(&code[2 * j..2 * j + 2], 16) else { return false };
            let d = Opt::ALL[START + j].spec();
            if !(d.min..=d.max).contains(&v) {
                return false;
            }
            *n = v;
        }
        self.values.slots[i] = values;
        if self.val(Slot) as usize == i {
            self.change(Slot, i as i32);
        }
        true
    }
    pub(super) fn save_options(&self, s: &mut String) {
        for &k in Opt::ALL {
            if !(START..END).contains(&(k as usize)) && k != Palette {
                s.push_str(&format!("opt.{}={}\n", k.spec().key, self.val(k)));
            }
        }
        for i in 0..3 {
            s.push_str(&format!("cross{i}={}\n", self.code(i)));
        }
        s.push_str(&format!("last_hand={}\n", self.last_hand));
    }
    pub(super) fn load_options(&mut self, text: &str) {
        for (key, v) in text.lines().filter_map(|l| l.split_once('=')) {
            let (k, n) = match key {
                "volume" | "music" | "sfx" => {
                    let Ok(x) = v.parse::<f32>() else { continue };
                    if !x.is_finite() {
                        continue;
                    }
                    (
                        match key {
                            "volume" => Volume,
                            "music" => Music,
                            _ => Sfx,
                        },
                        (x * 100.).round() as i32,
                    )
                }
                "fps" => (Fps, (v == "1") as i32),
                "ping" => (Ping, (v == "1") as i32),
                "vsync" => (Sync, (v != "0") as i32),
                "fps_cap" => (Cap, CAPS.iter().position(|&c| Some(c) == v.parse().ok()).unwrap_or(0) as i32),
                "last_hand" => {
                    self.last_hand = v.parse().ok().filter(|&n| n < 3).unwrap_or(0);
                    continue;
                }
                "cross0" | "cross1" | "cross2" => {
                    self.import((key.as_bytes()[5] - b'0') as usize, v);
                    continue;
                }
                _ => {
                    let Some(k) = key.strip_prefix("opt.").and_then(|key| Opt::ALL.iter().find(|k| k.spec().key == key)) else { continue };
                    let Ok(n) = v.parse() else { continue };
                    (*k, n)
                }
            };
            self.values.data[k as usize] = n.clamp(k.spec().min, k.spec().max);
        }
        // настройки прежней версии про зеркала не знают: берём, как у выбранного качества
        if !text.contains("opt.Mirror=") && self.val(Quality) < 3 {
            self.values.data[Mirror as usize] = self.val(Quality) + 1;
        }
        self.change(Slot, self.val(Slot));
    }
    pub fn fps_cap(&self) -> u16 {
        CAPS[self.val(Cap) as usize]
    }
}
