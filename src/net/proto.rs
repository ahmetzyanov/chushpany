//! Сетевой протокол: общий для игры и сервера (сервер подключает этот файл через `#[path]`),
//! поэтому здесь только std, без Bevy.
//!
//! Схема — «общий такт»: сервер 60 раз в секунду рассылает кадр с нажатиями всех игроков,
//! командами и приходами/уходами. Каждый клиент считает одну и ту же игру из одних и тех же
//! кадров, по сети ходят только нажатия. Новичку в подвале отдаёт состояние старейший игрок.
//!
//! Кодировка двоичная: тег u8, поля по порядку, числа little-endian.

pub const VERSION: u16 = 17;
pub const TICK_HZ: u32 = 60;
pub const MAX_PLAYERS: usize = 10;
pub const DEFAULT_PORT: u16 = 7714;
/// Кусок голоса (`src/voice.rs`) не длиннее: больше сервер не возьмёт.
pub const MAX_VOICE: usize = 256;
/// Код подвала: 4 цифры, их легко продиктовать и набрать на любой раскладке.
pub const CODE_LEN: usize = 4;

/// Нажатия игрока за такт. `mx, my` — направление ×100, кнопки битами: 1 — действие, 2 — второе.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NetInput {
    pub mx: i8,
    pub my: i8,
    /// Каждая ось прицела занимает своё знаковое слово.
    pub aim: [i16; 2],
    pub digital: bool,
    pub duck_press: bool,
    /// Прыжок зажат: в `held` свободных битов нет.
    pub jump_held: bool,
    /// Замах для броска. Как и прыжок, передаётся в байте флагов.
    pub throw_held: bool,
    pub held: u8,
    /// Нажато с прошлого такта (сервер копит, пока не разошлёт кадр).
    pub pressed: u8,
    /// Номер нажатия у игрока; в кадре — последнее, что сервер от него получил к такту.
    pub seq: u16,
    /// Какой такт (младшие 8 бит) был на экране у игрока, когда он нажал: чужих он видел там.
    /// По нему толчки и касания проверяются там, где соперника видел нажавший (`common::Trail`).
    pub view: u8,
}

pub const BTN_ACTION: u8 = 1;
pub const BTN_ALT: u8 = 2;
/// Кнопки «Стрелки» едут в свободных битах `pressed`: серверу всё равно, что в них, поэтому протокол прежний.
pub const BTN_JUMP: u8 = 4;
pub const BTN_RELOAD: u8 = 8;
pub const BTN_MAIN: u8 = 16;
pub const BTN_SIDE: u8 = 128;
/// Нож — все три разом: свободных битов не осталось, а нажать так в один такт некому.
pub const BTN_KNIFE: u8 = BTN_RELOAD | BTN_MAIN | BTN_SIDE;
/// Покрутить оружие — перезарядка с основным, без пистолета.
pub const BTN_SHOW: u8 = BTN_RELOAD | BTN_MAIN;
/// Присед и прицел не нажаты, а зажаты. Повторяя опоздавшее нажатие, сервер обнуляет `pressed`, — тогда берём из прошлого такта.
pub const BTN_DUCK: u8 = 32;
pub const BTN_ADS: u8 = 64;

/// Решения игрока, которые меняют общую игру (меню у каждого своё, а покупка — общая).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// Один выбор на колесе жестов, по порядку с верхнего сектора.
    Gesture { pick: u8 },
    /// «Готов» на карточке, в итогах, в ларьке («ухожу») и на пьедестале («в подвал»).
    Ready,
    /// Покупка в ларьке: товар и цель (номер в составе матча).
    Buy { item: u8, target: u8 },
    /// Настройки ночи с доски объявлений (только хозяин подвала).
    /// `van` — едем в «Не глуши», а не играем ночь мини-игр.
    Night { bots: u8, difficulty: u8, rounds: u8, repeats: u8, van: bool },
    /// Хозяин: все у двери, отсчёт прошёл — начинаем ночь.
    Start,
    /// Голос за мини-игру перед испытанием: номер варианта 0..3.
    Vote { pick: u8 },
    /// Голос за вид в игре в объёме: 0 — от третьего лица, 1 — от первого.
    View { pick: u8 },
    /// Гардероб в подвале: свой чушпан и шапка (номера в `CHARACTERS` и `HATS`).
    Look { character: u8, hat: u8 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Joined {
    pub slot: u8,
    pub name: String,
    pub character: u8,
    pub hat: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub tick: u32,
    pub inputs: Vec<(u8, NetInput)>,
    pub cmds: Vec<(u8, Cmd)>,
    /// Сначала приходы, потом уходы.
    pub joins: Vec<Joined>,
    pub leaves: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToServer {
    /// `join: None` — создать подвал. `build` должен совпасть у всех: иначе игра разойдётся.
    Hello { version: u16, build: String, user: String, name: String, character: u8, hat: u8, join: Option<String> },
    Input(NetInput),
    Cmd(Cmd),
    /// Состояние подвала для новичка (после такта `tick`).
    Snapshot { tick: u32, data: Vec<u8> },
    /// `t` — время клиента в мс, `rtt` — его последний замер пинга.
    Ping { t: u32, rtt: u16 },
    /// Клиент вернулся в подвал после ночи на такте `tick`: можно пускать ждущих.
    InLobby { tick: u32 },
    /// Отпечаток состояния: сервер сверяет, что игра у всех одна.
    Checksum { tick: u32, hash: u64 },
    /// Метка в мире, координаты ×16. Составы команд известны только игре.
    Marker { to: Vec<u8>, at: [i32; 3] },
    /// 20 мс голоса (`src/voice.rs`): сервер сразу раздаёт остальным и нигде не хранит. `seq` — номер куска у говорящего.
    Voice { seq: u16, data: Vec<u8> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToClient {
    /// `snapshot: false` — подвал пустой, начинай с такта `tick`; иначе жди `Snapshot`.
    Welcome { slot: u8, code: String, seed: u64, tick: u32, snapshot: bool },
    Refused(String),
    /// Пока нельзя войти (идёт ночь), подождите.
    Waiting(String),
    Frame(Frame),
    SnapshotReq { min_tick: u32 },
    Snapshot { tick: u32, data: Vec<u8> },
    Pong { t: u32 },
    /// Пинг каждого игрока, мс.
    Pings(Vec<(u8, u16)>),
    /// Твоя игра разошлась с остальными. `heal` — войди заново: сервер отдаст ночь с начала, и она
    /// пересчитается; иначе (уже пробовали, не помогло) — только предупреждение.
    Desync { tick: u32, heal: bool },
    /// Быстрая полоса: WebTransport на UDP `port` того же хоста, кадры и ввод там ещё и датаграммами.
    /// `hash` — SHA-256 самоподписанного сертификата (пусто — обычный), `token` — чей это WebSocket.
    Fast { port: u16, hash: Vec<u8>, token: Vec<u8> },
    Marker { slot: u8, at: [i32; 3] },
    /// Голос игрока `slot`: идёт мимо тактов, на игру не влияет.
    Voice { slot: u8, seq: u16, data: Vec<u8> },
}

// ---------------------------------------------------------------- байты

#[derive(Default)]
pub struct W(pub Vec<u8>);

impl W {
    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }
    pub fn i8(&mut self, v: i8) -> &mut Self {
        self.u8(v as u8)
    }
    pub fn u16(&mut self, v: u16) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    /// f32 побитно: у всех клиентов ровно то же число.
    pub fn f32(&mut self, v: f32) -> &mut Self {
        self.u32(v.to_bits())
    }
    pub fn bool(&mut self, v: bool) -> &mut Self {
        self.u8(v as u8)
    }
    /// Строка до 255 байт (длиннее обрезается по границе символа).
    pub fn str(&mut self, s: &str) -> &mut Self {
        let mut end = s.len().min(255);
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        self.u8(end as u8);
        self.0.extend_from_slice(&s.as_bytes()[..end]);
        self
    }
    pub fn bytes(&mut self, b: &[u8]) -> &mut Self {
        self.u32(b.len() as u32);
        self.0.extend_from_slice(b);
        self
    }
}

pub struct R<'a>(pub &'a [u8]);

impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.0.len() < n {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    pub fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    pub fn i8(&mut self) -> Option<i8> {
        self.u8().map(|v| v as i8)
    }
    pub fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }
    pub fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_le_bytes(b.try_into().unwrap()))
    }
    pub fn u64(&mut self) -> Option<u64> {
        self.take(8).map(|b| u64::from_le_bytes(b.try_into().unwrap()))
    }
    pub fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }
    pub fn bool(&mut self) -> Option<bool> {
        self.u8().map(|v| v != 0)
    }
    pub fn str(&mut self) -> Option<String> {
        let n = self.u8()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }
    pub fn bytes(&mut self) -> Option<Vec<u8>> {
        let n = self.u32()? as usize;
        self.take(n).map(|b| b.to_vec())
    }
    /// Длина списка с защитой от мусора: элемент не короче байта.
    pub fn len(&mut self) -> Option<usize> {
        let n = self.u16()? as usize;
        (n <= self.0.len()).then_some(n)
    }
}

fn w_input(w: &mut W, i: &NetInput) {
    w.i8(i.mx).i8(i.my).u16(i.aim[0] as u16).u16(i.aim[1] as u16)
        .u8(i.digital as u8 | (i.duck_press as u8) << 1 | (i.jump_held as u8) << 2 | (i.throw_held as u8) << 3)
        .u8(i.held).u8(i.pressed).u16(i.seq).u8(i.view);
}

fn r_input(r: &mut R) -> Option<NetInput> {
    let (mx, my, aim, flags) = (r.i8()?, r.i8()?, [r.u16()? as i16, r.u16()? as i16], r.u8()?);
    Some(NetInput { mx, my, aim, digital: flags & 1 != 0, duck_press: flags & 2 != 0, jump_held: flags & 4 != 0, throw_held: flags & 8 != 0,
        held: r.u8()?, pressed: r.u8()?, seq: r.u16()?, view: r.u8()? })
}

fn w_cmd(w: &mut W, c: &Cmd) {
    match c {
        Cmd::Gesture { pick } => { w.u8(7).u8(*pick); }
        Cmd::Ready => {
            w.u8(0);
        }
        Cmd::Buy { item, target } => {
            w.u8(1).u8(*item).u8(*target);
        }
        Cmd::Night { bots, difficulty, rounds, repeats, van } => {
            w.u8(2).u8(*bots).u8(*difficulty).u8(*rounds).u8(*repeats).bool(*van);
        }
        Cmd::Start => {
            w.u8(3);
        }
        Cmd::Vote { pick } => {
            w.u8(4).u8(*pick);
        }
        Cmd::Look { character, hat } => {
            w.u8(5).u8(*character).u8(*hat);
        }
        Cmd::View { pick } => {
            w.u8(6).u8(*pick);
        }
    }
}

fn r_cmd(r: &mut R) -> Option<Cmd> {
    Some(match r.u8()? {
        0 => Cmd::Ready,
        1 => Cmd::Buy { item: r.u8()?, target: r.u8()? },
        2 => Cmd::Night { bots: r.u8()?, difficulty: r.u8()?, rounds: r.u8()?, repeats: r.u8()?, van: r.bool()? },
        3 => Cmd::Start,
        4 => Cmd::Vote { pick: r.u8()? },
        5 => Cmd::Look { character: r.u8()?, hat: r.u8()? },
        6 => Cmd::View { pick: r.u8()? },
        7 => Cmd::Gesture { pick: r.u8()? },
        _ => return None,
    })
}

pub fn w_frame(w: &mut W, f: &Frame) {
    w.u32(f.tick).u16(f.inputs.len() as u16);
    for (s, i) in &f.inputs {
        w.u8(*s);
        w_input(w, i);
    }
    w.u16(f.cmds.len() as u16);
    for (s, c) in &f.cmds {
        w.u8(*s);
        w_cmd(w, c);
    }
    w.u16(f.joins.len() as u16);
    for j in &f.joins {
        w.u8(j.slot).str(&j.name).u8(j.character).u8(j.hat);
    }
    w.u16(f.leaves.len() as u16);
    for s in &f.leaves {
        w.u8(*s);
    }
}

pub fn r_frame(r: &mut R) -> Option<Frame> {
    let tick = r.u32()?;
    let mut f = Frame { tick, ..Default::default() };
    for _ in 0..r.len()? {
        f.inputs.push((r.u8()?, r_input(r)?));
    }
    for _ in 0..r.len()? {
        f.cmds.push((r.u8()?, r_cmd(r)?));
    }
    for _ in 0..r.len()? {
        f.joins.push(Joined { slot: r.u8()?, name: r.str()?, character: r.u8()?, hat: r.u8()? });
    }
    for _ in 0..r.len()? {
        f.leaves.push(r.u8()?);
    }
    Some(f)
}

impl ToServer {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = W::default();
        match self {
            ToServer::Hello { version, build, user, name, character, hat, join } => {
                w.u8(0).u16(*version).str(build).str(user).str(name).u8(*character).u8(*hat);
                match join {
                    Some(c) => w.u8(1).str(c),
                    None => w.u8(0),
                };
            }
            ToServer::Input(i) => {
                w.u8(1);
                w_input(&mut w, i);
            }
            ToServer::Cmd(c) => {
                w.u8(2);
                w_cmd(&mut w, c);
            }
            ToServer::Snapshot { tick, data } => {
                w.u8(3).u32(*tick).bytes(data);
            }
            ToServer::Ping { t, rtt } => {
                w.u8(4).u32(*t).u16(*rtt);
            }
            ToServer::InLobby { tick } => {
                w.u8(5).u32(*tick);
            }
            ToServer::Checksum { tick, hash } => {
                w.u8(6).u32(*tick).u64(*hash);
            }
            ToServer::Marker { to, at: [x, y, z] } => {
                w.u8(8).bytes(to).u32(*x as u32).u32(*y as u32).u32(*z as u32);
            }
            ToServer::Voice { seq, data } => {
                w.u8(7).u16(*seq).bytes(data);
            }
        }
        w.0
    }

    pub fn decode(b: &[u8]) -> Option<Self> {
        let r = &mut R(b);
        let m = match r.u8()? {
            0 => ToServer::Hello {
                version: r.u16()?,
                build: r.str()?,
                user: r.str()?,
                name: r.str()?,
                character: r.u8()?,
                hat: r.u8()?,
                join: if r.bool()? { Some(r.str()?) } else { None },
            },
            1 => ToServer::Input(r_input(r)?),
            2 => ToServer::Cmd(r_cmd(r)?),
            3 => ToServer::Snapshot { tick: r.u32()?, data: r.bytes()? },
            4 => ToServer::Ping { t: r.u32()?, rtt: r.u16()? },
            5 => ToServer::InLobby { tick: r.u32()? },
            6 => ToServer::Checksum { tick: r.u32()?, hash: r.u64()? },
            8 => ToServer::Marker { to: r.bytes()?, at: [r.u32()? as i32, r.u32()? as i32, r.u32()? as i32] },
            7 => ToServer::Voice { seq: r.u16()?, data: r.bytes()? },
            _ => return None,
        };
        r.0.is_empty().then_some(m)
    }
}

impl ToClient {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = W::default();
        match self {
            ToClient::Welcome { slot, code, seed, tick, snapshot } => {
                w.u8(0).u8(*slot).str(code).u64(*seed).u32(*tick).bool(*snapshot);
            }
            ToClient::Refused(s) => {
                w.u8(1).str(s);
            }
            ToClient::Waiting(s) => {
                w.u8(2).str(s);
            }
            ToClient::Frame(f) => {
                w.u8(3);
                w_frame(&mut w, f);
            }
            ToClient::SnapshotReq { min_tick } => {
                w.u8(4).u32(*min_tick);
            }
            ToClient::Snapshot { tick, data } => {
                w.u8(5).u32(*tick).bytes(data);
            }
            ToClient::Pong { t } => {
                w.u8(6).u32(*t);
            }
            ToClient::Pings(v) => {
                w.u8(7).u16(v.len() as u16);
                for (s, p) in v {
                    w.u8(*s).u16(*p);
                }
            }
            ToClient::Desync { tick, heal } => {
                w.u8(8).u32(*tick).bool(*heal);
            }
            ToClient::Fast { port, hash, token } => {
                w.u8(9).u16(*port).bytes(hash).bytes(token);
            }
            ToClient::Marker { slot, at: [x, y, z] } => {
                w.u8(11).u8(*slot).u32(*x as u32).u32(*y as u32).u32(*z as u32);
            }
            ToClient::Voice { slot, seq, data } => {
                w.u8(10).u8(*slot).u16(*seq).bytes(data);
            }
        }
        w.0
    }

    pub fn decode(b: &[u8]) -> Option<Self> {
        let r = &mut R(b);
        let m = match r.u8()? {
            0 => ToClient::Welcome { slot: r.u8()?, code: r.str()?, seed: r.u64()?, tick: r.u32()?, snapshot: r.bool()? },
            1 => ToClient::Refused(r.str()?),
            2 => ToClient::Waiting(r.str()?),
            3 => ToClient::Frame(r_frame(r)?),
            4 => ToClient::SnapshotReq { min_tick: r.u32()? },
            5 => ToClient::Snapshot { tick: r.u32()?, data: r.bytes()? },
            6 => ToClient::Pong { t: r.u32()? },
            7 => {
                let mut v = vec![];
                for _ in 0..r.len()? {
                    v.push((r.u8()?, r.u16()?));
                }
                ToClient::Pings(v)
            }
            8 => ToClient::Desync { tick: r.u32()?, heal: r.bool()? },
            9 => ToClient::Fast { port: r.u16()?, hash: r.bytes()?, token: r.bytes()? },
            11 => ToClient::Marker { slot: r.u8()?, at: [r.u32()? as i32, r.u32()? as i32, r.u32()? as i32] },
            10 => ToClient::Voice { slot: r.u8()?, seq: r.u16()?, data: r.bytes()? },
            _ => return None,
        };
        r.0.is_empty().then_some(m)
    }
}

/// Датаграмма быстрой полосы → сообщения («длина u16 LE + сообщение» подряд). Обрезок в конце отбрасываем.
pub fn split16(mut d: &[u8]) -> Vec<&[u8]> {
    let mut out = vec![];
    while d.len() >= 2 {
        let len = u16::from_le_bytes([d[0], d[1]]) as usize;
        if d.len() < 2 + len {
            break;
        }
        out.push(&d[2..2 + len]);
        d = &d[2 + len..];
    }
    out
}

/// Последние сообщения в одну датаграмму, старые первыми; самые старые не влезли — без них.
pub fn bundle<'a>(newest_first: impl Iterator<Item = &'a [u8]>, max: usize) -> Vec<u8> {
    let mut parts: Vec<&[u8]> = vec![];
    let mut size = 0;
    for m in newest_first {
        if size + 2 + m.len() > max {
            break;
        }
        size += 2 + m.len();
        parts.push(m);
    }
    let mut v = Vec::with_capacity(size);
    for m in parts.iter().rev() {
        v.extend_from_slice(&(m.len() as u16).to_le_bytes());
        v.extend_from_slice(m);
    }
    v
}

/// Имя игрока: без управляющих символов, до 12 букв, не пустое.
pub fn clean_name(s: &str) -> String {
    let n: String = s.chars().filter(|c| !c.is_control()).collect();
    let n: String = n.trim().chars().take(12).collect();
    let n = n.trim_end().to_string();
    if n.is_empty() { "Чушпан".into() } else { n }
}

pub fn valid_code(s: &str) -> bool {
    s.len() == CODE_LEN && s.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let f = Frame {
            tick: 77,
            inputs: vec![(0, NetInput { mx: -100, my: 71, held: 3, pressed: 1, seq: 65535, view: 9, aim: [-21000, 1234], digital: true, duck_press: true, jump_held: true, throw_held: true }), (5, NetInput::default())],
            cmds: vec![(0, Cmd::Ready), (2, Cmd::Gesture { pick: 5 }), (1, Cmd::View { pick: 1 }), (5, Cmd::Buy { item: 2, target: 4 }), (0, Cmd::Night { bots: 3, difficulty: 2, rounds: 5, repeats: 3, van: true }), (0, Cmd::Start), (3, Cmd::Vote { pick: 2 }), (4, Cmd::Look { character: 11, hat: 7 })],
            joins: vec![Joined { slot: 5, name: "Дохлик".into(), character: 3, hat: 1 }],
            leaves: vec![2],
        };
        for m in [
            ToClient::Frame(f),
            ToClient::Welcome { slot: 1, code: "0420".into(), seed: u64::MAX, tick: 5, snapshot: true },
            ToClient::Pings(vec![(0, 31), (1, 250)]),
            ToClient::Marker { slot: 7, at: [-123, 0, 84000] },
            ToClient::Snapshot { tick: 9, data: vec![1, 2, 3] },
            ToClient::Refused("нет".into()),
            ToClient::Desync { tick: 7, heal: true },
            ToClient::Fast { port: 7714, hash: vec![7; 32], token: vec![1; 16] },
            ToClient::Voice { slot: 9, seq: 65535, data: vec![5; 163] },
        ] {
            assert_eq!(ToClient::decode(&m.encode()), Some(m));
        }
        for m in [
            ToServer::Hello { version: VERSION, build: "web".into(), user: "abc".into(), name: "Шнырь".into(), character: 1, hat: 0, join: Some("1234".into()) },
            ToServer::Hello { version: VERSION, build: "web".into(), user: "abc".into(), name: "Шнырь".into(), character: 1, hat: 0, join: None },
            ToServer::Input(NetInput { mx: 1, my: -1, held: 2, pressed: 2, seq: 7, view: 9, aim: [-21000, 1234], digital: true, duck_press: true, jump_held: true, throw_held: true }),
            ToServer::Checksum { tick: 120, hash: 42 },
            ToServer::Marker { to: vec![1, 23], at: [420, -543, 17] },
            ToServer::Voice { seq: 65535, data: vec![5; 163] },
            ToServer::Voice { seq: 0, data: vec![] },
        ] {
            assert_eq!(ToServer::decode(&m.encode()), Some(m));
        }
        // мусор и обрезки не роняют разбор
        assert_eq!(ToClient::decode(&[3, 1, 0]), None);
        assert_eq!(ToServer::decode(&[0, 1]), None);
        assert_eq!(ToClient::decode(&[3, 0, 0, 0, 0, 255, 255]), None);
        assert_eq!(ToServer::decode(&[7, 1, 0, 255, 255, 255, 255, 9]), None);
        assert_eq!(ToClient::decode(&[10, 1, 0]), None);
        assert_eq!(clean_name("  \u{7}Ёжик-Пыжик-Длинный  "), "Ёжик-Пыжик-Д");
        assert!(valid_code("0042") && !valid_code("42a1") && !valid_code("123"));
    }
}
