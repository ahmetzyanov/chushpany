//! Сервер подвалов «Чушпанов».
//!
//! Игру не считает: собирает нажатия игроков и 60 раз в секунду рассылает всем в подвале
//! один и тот же кадр (см. `src/net/proto.rs`). Новичку состояние подвала отдаёт старейший игрок.
//!
//! Учёт в SQLite: открыто не больше `--max-lobbies` подвалов (по умолчанию 2),
//! один игрок — не больше одного подвала. Игрок узнаётся по случайному id, который игра
//! хранит у себя в настройках: это не вход по паролю, а защита от случайных дублей.
//!
//! Запуск: `chushpany-server --listen 0.0.0.0:7714 --db chushpany.db --max-lobbies 2`.
//! Для браузера по https нужен wss: прокиньте `/ws` на этот порт (nginx, caddy).
//! Быстрая полоса для браузера (по желанию): `--wt 0.0.0.0:7714 --wt-cert fullchain.pem --wt-key privkey.pem`,
//! UDP-порт открыт наружу напрямую, мимо nginx. См. `wt.rs`.

#[path = "../../src/net/proto.rs"]
#[allow(dead_code)]
mod proto;
mod wt;

use std::collections::hash_map::RandomState;
use std::collections::{HashMap, VecDeque};
use std::hash::{BuildHasher, Hasher};
use std::io::ErrorKind;
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use proto::*;
use rusqlite::{Connection, OptionalExtension, params};
use tungstenite::{Message, WebSocket};

/// Молчит дольше — отключаем.
const TIMEOUT: Duration = Duration::from_secs(10);
/// Кадров в памяти подвала: новичок догоняет по ним после снимка (30 с).
const HISTORY: usize = 30 * TICK_HZ as usize;
/// Ночь, на которую пускают посреди игры: новичок получает подвал на её начало и все кадры с тех пор.
// ponytail: ~100 байт на кадр в памяти, час на подвал из 10 — ~30 МБ; длиннее — новые ждут рассвета
const NIGHT_LOG: usize = 60 * 60 * TICK_HZ as usize;
/// Сколько ждать снимок подвала перед стартом ночи; не пришёл — ночь без входа посреди.
const BASE_WAIT: Duration = Duration::from_secs(3);
const MAX_SNAPSHOT: usize = 64 * 1024;
/// Кусков голоса в секунду от игрока: говорящий шлёт 50, остальное — запас на рывок сети.
const VOICE_RATE: u16 = 60;
/// Нажатий нет столько тактов подряд — связь у игрока встала: отпускаем за него кнопки, чтобы чушпан
/// не убежал сам в стену или под машину. Меньше нельзя: на пинге 250 один потерянный пакет — это ~0,3 с тишины.
const RELEASE: u16 = TICK_HZ as u16 / 2;
/// Отпечатки такта сверяем, когда их прислали все, или через столько тактов.
const SUMS_WAIT: u32 = 3 * TICK_HZ;
/// Столько раз за подвал лечим рассинхрон игрока перезаходом; дальше только предупреждаем.
const HEALS: u8 = 2;

// ================================================================= база

pub struct Db(Connection);

fn now_s() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

impl Db {
    pub fn open(path: &str) -> rusqlite::Result<Db> {
        let c = Connection::open(path)?;
        c.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS users (
                 id TEXT PRIMARY KEY, name TEXT NOT NULL, first_seen INTEGER NOT NULL, last_seen INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS lobbies (
                 id INTEGER PRIMARY KEY, code TEXT NOT NULL, owner TEXT NOT NULL, build TEXT NOT NULL,
                 created_at INTEGER NOT NULL, closed_at INTEGER);
             CREATE TABLE IF NOT EXISTS members (
                 lobby INTEGER NOT NULL REFERENCES lobbies(id), user TEXT NOT NULL,
                 joined_at INTEGER NOT NULL, left_at INTEGER);
             CREATE INDEX IF NOT EXISTS lobbies_open ON lobbies(closed_at);
             CREATE INDEX IF NOT EXISTS members_user ON members(user, left_at);",
        )?;
        // подвалы живут в памяти: после перезапуска все прежние закрыты
        let t = now_s();
        c.execute("UPDATE lobbies SET closed_at = ?1 WHERE closed_at IS NULL", [t])?;
        c.execute("UPDATE members SET left_at = ?1 WHERE left_at IS NULL", [t])?;
        Ok(Db(c))
    }

    pub fn touch_user(&self, id: &str, name: &str) -> rusqlite::Result<()> {
        let t = now_s();
        self.0.execute(
            "INSERT INTO users (id, name, first_seen, last_seen) VALUES (?1, ?2, ?3, ?3)
             ON CONFLICT(id) DO UPDATE SET name = ?2, last_seen = ?3",
            params![id, name, t],
        )?;
        Ok(())
    }

    pub fn open_lobbies(&self) -> rusqlite::Result<usize> {
        self.0.query_row("SELECT COUNT(*) FROM lobbies WHERE closed_at IS NULL", [], |r| r.get::<_, i64>(0)).map(|n| n as usize)
    }

    /// Код открытого подвала, где сейчас игрок.
    pub fn lobby_of(&self, user: &str) -> rusqlite::Result<Option<String>> {
        self.0
            .query_row(
                "SELECT l.code FROM members m JOIN lobbies l ON l.id = m.lobby
                 WHERE m.user = ?1 AND m.left_at IS NULL AND l.closed_at IS NULL LIMIT 1",
                [user],
                |r| r.get(0),
            )
            .optional()
    }

    pub fn create_lobby(&self, code: &str, owner: &str, build: &str) -> rusqlite::Result<i64> {
        self.0.execute("INSERT INTO lobbies (code, owner, build, created_at) VALUES (?1, ?2, ?3, ?4)", params![code, owner, build, now_s()])?;
        Ok(self.0.last_insert_rowid())
    }

    pub fn join(&self, lobby: i64, user: &str) -> rusqlite::Result<()> {
        self.0.execute("INSERT INTO members (lobby, user, joined_at) VALUES (?1, ?2, ?3)", params![lobby, user, now_s()])?;
        Ok(())
    }

    pub fn leave(&self, lobby: i64, user: &str) -> rusqlite::Result<()> {
        self.0.execute("UPDATE members SET left_at = ?3 WHERE lobby = ?1 AND user = ?2 AND left_at IS NULL", params![lobby, user, now_s()])?;
        Ok(())
    }

    pub fn close(&self, lobby: i64) -> rusqlite::Result<()> {
        let t = now_s();
        self.0.execute("UPDATE members SET left_at = ?2 WHERE lobby = ?1 AND left_at IS NULL", params![lobby, t])?;
        self.0.execute("UPDATE lobbies SET closed_at = ?2 WHERE id = ?1", params![lobby, t])?;
        Ok(())
    }
}

/// Ошибку базы пишем в лог и считаем ответ «нельзя»: лимиты важнее удобства.
fn db_ok<T>(r: rusqlite::Result<T>, what: &str) -> Option<T> {
    r.map_err(|e| eprintln!("БД: {what}: {e}")).ok()
}

// ================================================================= подвалы

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
enum St {
    /// Ждёт конца ночи: в игре его ещё нет.
    Waiting,
    /// Уже в игре (пришёл в кадре `join_tick`), ждёт снимок подвала.
    Syncing { join_tick: u32 },
    Live,
}

struct Member {
    conn: u64,
    slot: u8,
    user: String,
    name: String,
    character: u8,
    hat: u8,
    input: NetInput,
    /// Пришедшие нажатия: по одному на такт, по порядку (как usercmd в CS). Тогда игрок знает,
    /// в какой такт попадёт каждое его нажатие, и предсказание не ошибается от разброса сети.
    queue: VecDeque<NetInput>,
    /// Сколько тактов подряд в очереди оставался запас.
    full: u16,
    /// Сколько тактов подряд нажатий не было.
    quiet: u16,
    /// Разошёлся и уже отправлен входить заново: дальше его отпечатки не смотрим.
    healing: bool,
    rtt: u16,
    /// Когда пришёл последний пинг: игра шлёт его раз в секунду, свёрнутая вкладка — нет.
    pinged: Instant,
    /// Голос: с какого момента считаем секунду и сколько кусков в ней пришло.
    voice: (Instant, u16),
    st: St,
}

impl Member {
    /// Нажатие пришло (с быстрой полосой — дважды и вперемешку): каждый номер один раз и по порядку.
    /// Номер 0 — «отпустил всё» от свёрнутой вкладки: сразу, мимо очереди.
    fn queue_input(&mut self, i: NetInput) {
        let last = self.queue.back().map_or(self.input.seq, |q| q.seq);
        if i.seq == 0 {
            self.queue.clear();
            self.input = NetInput { duck_press: self.input.duck_press || i.duck_press, pressed: self.input.pressed | i.pressed, seq: self.input.seq, ..i };
        } else if last == 0 || (1..0x8000).contains(&i.seq.wrapping_sub(last)) {
            self.queue.push_back(i);
        }
    }

    /// Нажатие на этот такт: следующее из очереди; её нет — держим прошлое (опоздало по сети).
    fn next_input(&mut self) -> NetInput {
        let take = |m: &mut Member| {
            if let Some(n) = m.queue.pop_front() {
                m.input = NetInput { duck_press: m.input.duck_press || n.duck_press, pressed: m.input.pressed | n.pressed, ..n };
            }
        };
        self.quiet = if self.queue.is_empty() { self.quiet.saturating_add(1) } else { 0 };
        if self.quiet > RELEASE {
            self.input = NetInput { mx: 0, my: 0, held: 0, aim: [0; 2], throw_held: false, ..self.input };
        }
        take(self);
        // запас держится секунду подряд или вырос после рывка — в этот такт берём ещё одно:
        // задержка ввода не копится
        self.full = if self.queue.is_empty() { 0 } else { self.full + 1 };
        while self.queue.len() > 2 || (self.full >= TICK_HZ as u16 && !self.queue.is_empty()) {
            take(self);
            self.full = 0;
        }
        let i = self.input;
        self.input.pressed = 0;
        self.input.duck_press = false;
        i
    }

    /// Можно ли раздать ещё кусок голоса: лишнее сверх `VOICE_RATE` в секунду выбрасываем.
    fn voice_ok(&mut self) -> bool {
        if self.voice.0.elapsed() >= Duration::from_secs(1) {
            self.voice = (Instant::now(), 0);
        }
        self.voice.1 = self.voice.1.saturating_add(1);
        self.voice.1 <= VOICE_RATE
    }

    /// Пинг для всех; `u16::MAX` — игра свёрнута (живы только сокетом).
    fn rtt_now(&self) -> u16 {
        if self.pinged.elapsed() > Duration::from_secs(3) { u16::MAX } else { self.rtt }
    }
}

struct Lobby {
    db_id: i64,
    code: String,
    seed: u64,
    build: String,
    tick: u32,
    next_slot: u8,
    in_game: bool,
    /// Такт кадра со стартом ночи: «вернулся в подвал» раньше него — старое, не верим.
    start_tick: Option<u32>,
    /// Старт отложен, пока новичок не получит снимок: слот хозяина, что его прислал.
    start_from: Option<u8>,
    /// Кто раньше зашёл, ждущие — в конце: первый — хозяин. Вышел — хозяин следующий, а вернувшийся встаёт в конец,
    /// хоть слот у него и прежний. В игре порядок тот же (`LobbySim::host`), иначе ночь не начнёт никто.
    members: Vec<Member>,
    cmds: Vec<(u8, Cmd)>,
    joins: Vec<Joined>,
    leaves: Vec<u8>,
    history: VecDeque<Frame>,
    snap_asked: Option<Instant>,
    sums: VecDeque<Sums>,
    /// Сколько раз лечили рассинхрон у игрока (по id).
    heals: HashMap<String, u8>,
    /// Подвал на такт перед стартом ночи; пока он есть, `history` хранит всю ночь.
    base: Option<(u32, Vec<u8>)>,
    base_asked: Option<Instant>,
    /// Слоты ушедших: вернулся — получит свой, и игра отдаст ему его чушпана.
    gone: HashMap<String, u8>,
}

impl Lobby {
    fn host(&self) -> Option<&Member> {
        self.members.iter().find(|m| m.st != St::Waiting)
    }
    fn in_play(&self) -> impl Iterator<Item = &Member> {
        self.members.iter().filter(|m| m.st != St::Waiting)
    }
}

/// Отпечатки одного такта: (слот, отпечаток) и решение, какой верный.
struct Sums {
    tick: u32,
    got: Vec<(u8, u64)>,
    right: Option<u64>,
}

/// Верный отпечаток — у большинства; поровну — у хозяина, а без него — у младшего слота.
fn verdict(got: &[(u8, u64)], host: Option<u8>) -> Option<u64> {
    let votes = |h: u64| got.iter().filter(|g| g.1 == h).count();
    got.iter().max_by_key(|g| (votes(g.1), Some(g.0) == host, std::cmp::Reverse(g.0))).map(|g| g.1)
}

/// Причина ухода для лога: закрыл сам или связь оборвалась.
fn gone(e: &tungstenite::Error) -> String {
    use tungstenite::Error as E;
    match e {
        E::ConnectionClosed | E::AlreadyClosed => "закрыл соединение".into(),
        E::Io(io) if matches!(io.kind(), ErrorKind::BrokenPipe | ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted | ErrorKind::UnexpectedEof) => "связь оборвалась".into(),
        e => e.to_string(),
    }
}

struct Client {
    ws: WebSocket<TcpStream>,
    /// Ключ быстрой полосы: им сессия WebTransport говорит, что она этого игрока.
    token: [u8; wt::TOKEN],
    /// Быстрая полоса, если браузер её поднял. Нет её — всё идёт по `ws`, как всегда.
    fast: Option<wt::Conn>,
    seen: Instant,
    user: Option<String>,
    lobby: Option<String>,
    /// Почему закрываем соединение (пишем в лог при уходе); `None` — живой.
    dead: Option<String>,
}

struct Server {
    db: Db,
    max_lobbies: usize,
    clients: HashMap<u64, Client>,
    lobbies: HashMap<String, Lobby>,
    next_id: u64,
    rand: RandomState,
    start: Instant,
    /// Только для проверок: искусственная сеть — задержка в одну сторону и разброс, мс.
    lag: (f64, f64),
    /// Сообщения в пути при искусственной сети: (когда дойдёт, клиент, к клиенту?, датаграмма?, байты).
    wire: Vec<(Instant, u64, bool, bool, Vec<u8>)>,
    /// Когда дойдёт последнее по потоку (клиент, к клиенту?): поток отдаёт по порядку.
    wire_last: HashMap<(u64, bool), Instant>,
    /// Только для проверок: доля потерянных пакетов.
    loss: f64,
    /// Только для проверок: с этого момента QUIC режут (датаграммы пропадают в обе стороны).
    quic_cut: Option<Instant>,
    /// Быстрая полоса поднята: UDP-порт и отпечаток сертификата для браузера (пусто — обычный сертификат).
    fast: Option<(u16, Vec<u8>)>,
}

impl Server {
    fn random(&mut self) -> u64 {
        let mut h = self.rand.build_hasher();
        h.write_u64(self.next_id);
        h.write_u128(self.start.elapsed().as_nanos());
        self.next_id += 1;
        h.finish()
    }

    fn send(&mut self, id: u64, m: &ToClient) {
        if self.lag.0 > 0.0 {
            self.delay(id, true, false, m.encode());
            return;
        }
        self.send_now(id, m.encode());
    }

    /// Датаграмма быстрой полосой, если она есть у клиента.
    fn send_gram(&mut self, id: u64, b: Vec<u8>) {
        if self.lag.0 > 0.0 {
            self.delay(id, true, true, b);
            return;
        }
        self.gram_now(id, b);
    }

    fn rand01(&mut self) -> f64 {
        (self.random() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Искусственная сеть: сообщение дойдёт через задержку с разбросом. Поток (WebSocket) — по порядку,
    /// потерянный пакет приходит после пересылки и держит всё за собой; датаграмма просто пропадает.
    fn delay(&mut self, id: u64, out: bool, gram: bool, b: Vec<u8>) {
        let u = self.rand01();
        let mut ms = self.lag.0 - self.lag.1 * (1.0 - u).ln();
        let lost = self.rand01() < self.loss;
        let at = if gram {
            if lost || self.quic_cut.is_some_and(|t| t <= Instant::now()) {
                return;
            }
            Instant::now() + Duration::from_secs_f64(ms / 1000.0)
        } else {
            if lost {
                // повтор после трёх следующих пакетов и пути обратно: ~пинг + 3 такта
                ms += 2.0 * self.lag.0 + 3000.0 / TICK_HZ as f64;
            }
            let last = self.wire_last.get(&(id, out)).copied().unwrap_or(self.start);
            let at = (Instant::now() + Duration::from_secs_f64(ms / 1000.0)).max(last);
            self.wire_last.insert((id, out), at);
            at
        };
        self.wire.push((at, id, out, gram, b));
    }

    fn deliver(&mut self) {
        let now = Instant::now();
        let mut due: Vec<_> = self.wire.extract_if(.., |w| w.0 <= now).collect();
        // по времени; равные — в порядке отправки
        due.sort_by_key(|w| w.0);
        for (_, id, out, gram, b) in due {
            match (out, gram) {
                (true, false) => self.send_now(id, b),
                (true, true) => self.gram_now(id, b),
                (false, _) if self.clients.contains_key(&id) => self.on_bytes(id, &b),
                _ => {}
            }
        }
    }

    fn gram_now(&mut self, id: u64, b: Vec<u8>) {
        if let Some(f) = self.clients.get(&id).and_then(|c| c.fast.as_ref()) {
            let _ = f.out.send(b);
        }
    }

    /// Сессия WebTransport назвала ключ: прицепить её к игроку. Чужой ключ — сессия закроется сама.
    fn attach(&mut self, token: [u8; wt::TOKEN], conn: wt::Conn) {
        match self.clients.values_mut().find(|c| c.token == token && c.dead.is_none()) {
            Some(c) => {
                println!("подвал {}: быстрая полоса у {}", c.lobby.as_deref().unwrap_or("-"), c.user.as_deref().unwrap_or("-"));
                c.fast = Some(conn);
            }
            None => println!("быстрая полоса: чужой ключ"),
        }
    }

    fn send_now(&mut self, id: u64, b: Vec<u8>) {
        let Some(c) = self.clients.get_mut(&id) else { return };
        if c.dead.is_some() {
            return;
        }
        match c.ws.send(Message::binary(b)) {
            Ok(()) => {}
            // не влезло в сокет — допишем в flush
            Err(tungstenite::Error::Io(e)) if e.kind() == ErrorKind::WouldBlock => {}
            Err(e) => c.dead = Some(gone(&e)),
        }
    }

    fn refuse(&mut self, id: u64, why: impl Into<String>) {
        let why = why.into();
        // мимо искусственной задержки: соединение закроется сразу, отказ должен успеть
        self.send_now(id, ToClient::Refused(why.clone()).encode());
        if let Some(c) = self.clients.get_mut(&id) {
            // успеть дописать отказ, потом закрыть
            let _ = c.ws.flush();
            c.dead = Some(format!("отказ: {why}"));
        }
    }

    fn add_client(&mut self, ws: WebSocket<TcpStream>) {
        let id = self.next_id;
        self.next_id += 1;
        let mut token = [0u8; wt::TOKEN];
        token[..8].copy_from_slice(&self.random().to_le_bytes());
        token[8..].copy_from_slice(&self.random().to_le_bytes());
        self.clients.insert(id, Client { ws, token, fast: None, seen: Instant::now(), user: None, lobby: None, dead: None });
    }

    fn read_all(&mut self) {
        let (mut inbox, mut grams) = (vec![], vec![]);
        for (&id, c) in &mut self.clients {
            if c.dead.is_some() {
                continue;
            }
            loop {
                match c.ws.read() {
                    Ok(Message::Binary(b)) => {
                        c.seen = Instant::now();
                        inbox.push((id, b.to_vec()));
                    }
                    // 1005 — вышел сам в игре; 1001 — страницы не стало: закрыл вкладку, обновил или она упала (docs/SERVER.md)
                    Ok(Message::Close(f)) => {
                        c.dead = Some(format!("закрыл соединение, код {}", f.map_or(1005, |f| f.code.into())));
                        break;
                    }
                    Ok(_) => c.seen = Instant::now(),
                    Err(tungstenite::Error::Io(e)) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(e) => {
                        c.dead = Some(gone(&e));
                        break;
                    }
                }
            }
            // быстрая полоса: только копии ввода; оборвалась — и ладно, всё есть в ws
            if let Some(f) = &c.fast {
                loop {
                    match f.rx.try_recv() {
                        Ok(b) => grams.push((id, b)),
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => {
                            c.fast = None;
                            break;
                        }
                    }
                }
            }
        }
        for (gram, (id, b)) in inbox.into_iter().map(|m| (false, m)).chain(grams.into_iter().map(|m| (true, m))) {
            if self.lag.0 > 0.0 {
                self.delay(id, false, gram, b);
            } else {
                self.on_bytes(id, &b);
            }
        }
    }

    fn on_bytes(&mut self, id: u64, b: &[u8]) {
        match ToServer::decode(b) {
            Some(m) => self.handle(id, m),
            None => self.refuse(id, "Непонятное сообщение: обнови игру"),
        }
    }

    fn handle(&mut self, id: u64, m: ToServer) {
        let Some(c) = self.clients.get(&id) else { return };
        if c.dead.is_some() {
            return;
        }
        let code = c.lobby.clone();
        match m {
            ToServer::Hello { version, build, user, name, character, hat, join } => {
                if c.user.is_some() {
                    return;
                }
                self.hello(id, version, build, user, clean_name(&name), character, hat, join);
            }
            ToServer::Ping { t, rtt } => {
                self.send(id, &ToClient::Pong { t });
                if let Some(m) = code.and_then(|k| self.lobbies.get_mut(&k)).and_then(|l| l.members.iter_mut().find(|m| m.conn == id)) {
                    m.rtt = rtt;
                    m.pinged = Instant::now();
                }
            }
            other => {
                let Some(code) = code else { return };
                self.lobby_msg(id, &code, other);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn hello(&mut self, id: u64, version: u16, build: String, user: String, name: String, character: u8, hat: u8, join: Option<String>) {
        if version != VERSION {
            return self.refuse(id, "Версия игры не совпадает с сервером: обнови страницу или игру");
        }
        if !(8..=32).contains(&user.len()) || !user.bytes().all(|b| b.is_ascii_hexdigit()) {
            return self.refuse(id, "Плохой id игрока");
        }
        db_ok(self.db.touch_user(&user, &name), "игрок");
        // один игрок — один подвал (по базе)
        let Some(mine) = db_ok(self.db.lobby_of(&user), "подвал игрока") else {
            return self.refuse(id, "Сервер не смог проверить, где ты сейчас. Попробуй ещё раз");
        };
        if let Some(mine) = mine {
            let same_lobby = join.as_deref() == Some(mine.as_str());
            // тот же подвал — это переподключение: старое соединение выгоняем
            let old = self.lobbies.get(&mine).and_then(|l| l.members.iter().find(|m| m.user == user)).map(|m| m.conn);
            match (same_lobby, old) {
                (true, Some(old)) => {
                    self.refuse(old, "Ты зашёл в подвал с другого окна");
                    self.drop_client(old);
                }
                _ => {
                    return self.refuse(id, format!("Ты уже в подвале {mine}: можно только в одном. Вышел оттуда — подожди 10 секунд"));
                }
            }
        }
        let Some(c) = self.clients.get_mut(&id) else { return };
        c.user = Some(user.clone());
        let member = Member { conn: id, slot: 0, user: user.clone(), name, character, hat, input: NetInput::default(), queue: VecDeque::new(), full: 0, quiet: 0, healing: false, rtt: 0, pinged: Instant::now(), voice: (Instant::now(), 0), st: St::Waiting };
        let code = match join {
            None => {
                let Some(open) = db_ok(self.db.open_lobbies(), "счёт подвалов") else {
                    return self.refuse(id, "Сервер не смог посчитать подвалы. Попробуй ещё раз");
                };
                if open >= self.max_lobbies {
                    return self.refuse(id, format!("Все подвалы заняты ({open} из {}). Подожди или зайди к другу по коду", self.max_lobbies));
                }
                let code = loop {
                    let c = format!("{:04}", self.random() % 10_000);
                    if !self.lobbies.contains_key(&c) {
                        break c;
                    }
                };
                let Some(db_id) = db_ok(self.db.create_lobby(&code, &user, &build), "новый подвал") else {
                    return self.refuse(id, "Сервер не смог открыть подвал. Попробуй ещё раз");
                };
                let seed = self.random();
                self.lobbies.insert(
                    code.clone(),
                    Lobby {
                        db_id,
                        code: code.clone(),
                        seed,
                        build,
                        tick: 0,
                        next_slot: 0,
                        in_game: false,
                        start_tick: None,
                        start_from: None,
                        members: vec![],
                        cmds: vec![],
                        joins: vec![],
                        leaves: vec![],
                        history: VecDeque::new(),
                        snap_asked: None,
                        sums: VecDeque::new(),
                        heals: HashMap::new(),
                        base: None,
                        base_asked: None,
                        gone: HashMap::new(),
                    },
                );
                println!("подвал {code} открыт ({})", user);
                code
            }
            Some(code) => {
                let Some(l) = self.lobbies.get(&code) else {
                    return self.refuse(id, format!("Подвала с кодом {code} нет. Проверь цифры"));
                };
                if l.build != build {
                    return self.refuse(id, format!("У хозяина подвала другая сборка игры ({}), у тебя {build}. Обновите игру у обоих", l.build));
                }
                if l.members.len() >= MAX_PLAYERS {
                    return self.refuse(id, format!("Подвал полон: {MAX_PLAYERS} из {MAX_PLAYERS}"));
                }
                code
            }
        };
        let l = self.lobbies.get_mut(&code).unwrap();
        db_ok(self.db.join(l.db_id, &user), "вход в подвал");
        l.members.push(member);
        self.clients.get_mut(&id).unwrap().lobby = Some(code.clone());
        if let Some((port, hash)) = self.fast.clone() {
            let token = self.clients[&id].token.to_vec();
            self.send(id, &ToClient::Fast { port, hash, token });
        }
        if self.lobbies[&code].in_game && self.lobbies[&code].base.is_none() {
            self.send(id, &ToClient::Waiting("Ночь уже идёт. Пустим в подвал, как все вернутся с рассвета".into()));
        } else {
            self.admit(&code, id);
        }
    }

    /// Впустить в игру: приход уходит в следующий кадр, новичку нужен снимок подвала.
    fn admit(&mut self, code: &str, conn: u64) {
        let Some(l) = self.lobbies.get_mut(code) else { return };
        let has_live = l.members.iter().any(|m| m.st == St::Live);
        if !has_live {
            // подвал пуст: начинаем с чистого
            l.history.clear();
        }
        let join_tick = l.tick + 1;
        let Some(user) = l.members.iter().find(|m| m.conn == conn).map(|m| m.user.clone()) else { return };
        // вернулся после обрыва — его прежний слот: в ночи за ним остался чушпан (пока играет бот)
        let back = l.gone.remove(&user).filter(|s| !l.members.iter().any(|o| o.slot == *s && o.st != St::Waiting));
        let slot = back.unwrap_or_else(|| {
            l.next_slot = l.next_slot.wrapping_add(1);
            l.next_slot.wrapping_sub(1)
        });
        let night = l.base.clone().filter(|_| has_live);
        let Some(m) = l.members.iter_mut().find(|m| m.conn == conn) else { return };
        m.slot = slot;
        m.st = if has_live && night.is_none() { St::Syncing { join_tick } } else { St::Live };
        l.joins.push(Joined { slot, name: m.name.clone(), character: m.character, hat: m.hat });
        println!("подвал {}: зашёл {} (слот {slot})", l.code, m.name);
        // порядок прихода сортировка не трогает
        l.members.sort_by_key(|m| m.st == St::Waiting);
        let w = ToClient::Welcome { slot, code: l.code.clone(), seed: l.seed, tick: l.tick, snapshot: has_live };
        let frames: Vec<Frame> = if night.is_some() { l.history.iter().cloned().collect() } else { vec![] };
        self.send(conn, &w);
        if let Some((tick, data)) = night {
            // ночь идёт: подвал на её начало и все кадры с тех пор — игра прогонит их и догонит остальных.
            // Свой приход он увидит следующим кадром, уже вживую.
            self.send(conn, &ToClient::Snapshot { tick, data });
            for f in frames {
                self.send(conn, &ToClient::Frame(f));
            }
        } else if has_live {
            self.ask_snapshot(code);
        }
    }

    fn ask_snapshot(&mut self, code: &str) {
        let Some(l) = self.lobbies.get_mut(code) else { return };
        let need = l.members.iter().filter_map(|m| if let St::Syncing { join_tick } = m.st { Some(join_tick) } else { None }).max();
        let Some(min_tick) = need else {
            l.snap_asked = None;
            return;
        };
        // снимок — у самого отзывчивого: свёрнутая вкладка отвечает раз в секунду
        let Some(anchor) = l.members.iter().filter(|m| m.st == St::Live).min_by_key(|m| m.rtt_now()).map(|m| m.conn) else {
            // старожилы ушли, пока новичок заходил: состояния взять негде
            let late: Vec<u64> = l.members.iter().filter(|m| matches!(m.st, St::Syncing { .. })).map(|m| m.conn).collect();
            for c in late {
                self.refuse(c, "Подвал опустел, пока ты заходил. Создай свой");
            }
            return;
        };
        l.snap_asked = Some(Instant::now());
        self.send(anchor, &ToClient::SnapshotReq { min_tick });
    }

    fn lobby_msg(&mut self, id: u64, code: &str, m: ToServer) {
        let Some(l) = self.lobbies.get_mut(code) else { return };
        let is_host = l.host().map(|h| h.conn) == Some(id);
        let Some(me) = l.members.iter_mut().find(|m| m.conn == id) else { return };
        if me.st == St::Waiting {
            return;
        }
        let slot = me.slot;
        match m {
            ToServer::Marker { to, at } => {
                // Метки не входят в историю тактов. Свою игрок уже видит у себя.
                if me.st != St::Live || to.len() > MAX_PLAYERS {
                    return;
                }
                let peers: Vec<_> = l.members.iter().filter(|m| m.st == St::Live && m.conn != id && to.contains(&m.slot)).map(|m| m.conn).collect();
                for peer in peers {
                    self.send(peer, &ToClient::Marker { slot, at });
                }
            }
            ToServer::Input(i) => {
                // с быстрой полосой ввод приходит дважды и вперемешку: каждый номер — один раз и по порядку.
                // Номер 0 — «отпустил всё» от свёрнутой вкладки, его берём всегда.
                me.queue_input(i);
            }
            ToServer::Cmd(c) => {
                // ночь начинает и настраивает только хозяин: игра проверит то же самое
                if matches!(c, Cmd::Start | Cmd::Night { .. }) && !is_host {
                    return;
                }
                if c == Cmd::Start {
                    if l.in_game {
                        return;
                    }
                    // если кто-то ещё грузит подвал — стартуем после. И сначала снимок подвала на такт до старта:
                    // с ним пустим посреди ночи (новичка и того, у кого пропал интернет)
                    l.in_game = true;
                    l.start_from = Some(slot);
                    l.base_asked = Some(Instant::now());
                    let anchor = l.members.iter().filter(|m| m.st == St::Live).min_by_key(|m| m.rtt_now()).map(|m| m.conn);
                    let min_tick = l.tick + 1;
                    if let Some(a) = anchor {
                        self.send(a, &ToClient::SnapshotReq { min_tick });
                    }
                    return;
                }
                l.cmds.push((slot, c));
            }
            ToServer::Snapshot { tick, data } => {
                if me.st != St::Live || data.len() > MAX_SNAPSHOT {
                    return;
                }
                if l.start_from.is_some() && l.base.is_none() && l.base_asked.is_some() {
                    l.base = Some((tick, data.clone()));
                    l.history.retain(|f| f.tick > tick);
                }
                self.deliver_snapshot(code, tick, data);
            }
            ToServer::InLobby { tick } => {
                if l.in_game && l.start_tick.is_some_and(|s| tick > s) {
                    l.start_tick = None;
                    l.in_game = false;
                    l.base = None;
                    l.base_asked = None;
                    println!("подвал {code}: все снова в подвале");
                    let waiting: Vec<u64> = l.members.iter().filter(|m| m.st == St::Waiting).map(|m| m.conn).collect();
                    for c in waiting {
                        self.admit(code, c);
                    }
                }
            }
            ToServer::Checksum { tick, hash } => {
                // догоняющий шлёт отпечатки старых тактов: сверять уже не с чем, а свежие из окна вытеснят
                if tick + 60 * TICK_HZ < l.tick {
                    return;
                }
                if me.healing {
                    return;
                }
                let k = l.sums.iter().position(|s| s.tick == tick).unwrap_or_else(|| {
                    l.sums.push_back(Sums { tick, got: vec![], right: None });
                    if l.sums.len() > 256 {
                        l.sums.pop_front();
                    }
                    l.sums.len() - 1
                });
                // вернувшийся пересчитывает ночь и шлёт те же такты ещё раз: берём последний ответ
                l.sums[k].got.retain(|g| g.0 != slot);
                l.sums[k].got.push((slot, hash));
                let all = l.members.iter().filter(|m| m.st == St::Live && !m.healing).count();
                self.judge(code, k, all);
            }
            ToServer::Voice { seq, data } => {
                // что внутри, сервер не смотрит; в `history` не кладём: вернувшемуся старые слова ни к чему
                if me.st != St::Live || data.len() > MAX_VOICE || !me.voice_ok() {
                    return;
                }
                let to: Vec<u64> = l.members.iter().filter(|m| m.st == St::Live && m.conn != id).map(|m| m.conn).collect();
                let msg = ToClient::Voice { slot, seq, data };
                for c in to {
                    self.send(c, &msg);
                }
            }
            ToServer::Hello { .. } | ToServer::Ping { .. } => {}
        }
    }

    /// Сверить отпечатки такта `k`, если пришло не меньше `need`: кто не как большинство — входит заново
    /// и пересчитывает ночь с начала. Один сбой не портит партию остальным.
    fn judge(&mut self, code: &str, k: usize, need: usize) {
        let Some(l) = self.lobbies.get_mut(code) else { return };
        let host = l.host().map(|m| m.slot);
        let s = &mut l.sums[k];
        if s.right.is_none() {
            if s.got.len() < need.max(2) {
                return;
            }
            s.right = verdict(&s.got, host);
        }
        let (tick, right) = (s.tick, s.right);
        let wrong: Vec<u8> = s.got.iter().filter(|g| Some(g.1) != right).map(|g| g.0).collect();
        // заново пустят только в подвал или в ночь, начало которой сохранили
        let can = !l.in_game || l.base.is_some();
        let mut out = vec![];
        for m in l.members.iter_mut().filter(|m| wrong.contains(&m.slot) && m.st == St::Live && !m.healing) {
            m.healing = true;
            let n = l.heals.entry(m.user.clone()).or_default();
            let heal = can && *n < HEALS;
            *n = n.saturating_add(1);
            eprintln!("подвал {code}: РАССИНХРОН на такте {tick} у {} (слот {}){}", m.name, m.slot, if heal { ", входит заново" } else { "" });
            out.push((m.conn, ToClient::Desync { tick, heal }));
        }
        for (c, m) in out {
            self.send(c, &m);
        }
    }

    fn deliver_snapshot(&mut self, code: &str, tick: u32, data: Vec<u8>) {
        let Some(l) = self.lobbies.get_mut(code) else { return };
        let ready: Vec<u64> = l.members.iter().filter(|m| matches!(m.st, St::Syncing { join_tick } if join_tick <= tick)).map(|m| m.conn).collect();
        if ready.is_empty() {
            return;
        }
        let first = l.history.front().map(|f| f.tick).unwrap_or(l.tick + 1);
        let complete = first <= tick + 1;
        let tail: Vec<Frame> = l.history.iter().filter(|f| f.tick > tick).cloned().collect();
        for c in ready {
            if !complete {
                self.refuse(c, "Не успели передать подвал. Зайди ещё раз");
                continue;
            }
            self.send(c, &ToClient::Snapshot { tick, data: data.clone() });
            for f in &tail {
                self.send(c, &ToClient::Frame(f.clone()));
            }
            if let Some(m) = self.lobbies.get_mut(code).and_then(|l| l.members.iter_mut().find(|m| m.conn == c)) {
                m.st = St::Live;
            }
        }
        self.ask_snapshot(code);
    }

    /// Такт: каждому подвалу — кадр с нажатиями, командами, приходами и уходами.
    fn tick(&mut self) {
        let mut out = vec![];
        for l in self.lobbies.values_mut() {
            if l.in_play().next().is_none() {
                continue;
            }
            l.tick += 1;
            let syncing = l.members.iter().any(|m| matches!(m.st, St::Syncing { .. }));
            let base_ready = l.base.is_some() || l.base_asked.is_none_or(|t| t.elapsed() > BASE_WAIT);
            if let (Some(s), false, true) = (l.start_from, syncing, base_ready) {
                l.start_from = None;
                l.start_tick = Some(l.tick);
                l.cmds.push((s, Cmd::Start));
                println!("подвал {}: ночь началась (такт {})", l.code, l.tick);
            }
            let inputs = l
                .members
                .iter_mut()
                .filter(|m| m.st != St::Waiting)
                .map(|m| (m.slot, m.next_input()))
                .collect();
            let f = Frame { tick: l.tick, inputs, cmds: std::mem::take(&mut l.cmds), joins: std::mem::take(&mut l.joins), leaves: std::mem::take(&mut l.leaves) };
            l.history.push_back(f.clone());
            if l.base.is_some() && l.history.len() > NIGHT_LOG {
                l.base = None;
            }
            while l.history.len() > if l.base.is_some() { usize::MAX } else { HISTORY } {
                l.history.pop_front();
            }
            let msg = ToClient::Frame(f);
            // быстрой полосой — четыре последних кадра: пропала датаграмма — кадр придёт в следующей
            let recent: Vec<Vec<u8>> = l.history.iter().rev().take(4).map(|f| ToClient::Frame(f.clone()).encode()).collect();
            let gram = wt::bundle(recent.iter().map(|v| v.as_slice()), 1100);
            for m in l.members.iter().filter(|m| m.st == St::Live) {
                out.push((m.conn, msg.clone(), gram.clone()));
            }
        }
        for (c, m, gram) in out {
            self.send(c, &m);
            if self.clients.get(&c).is_some_and(|c| c.fast.is_some()) {
                self.send_gram(c, gram);
            }
        }
    }

    /// Раз в секунду: пинги всем, проверка молчунов и зависших снимков.
    fn housekeeping(&mut self) {
        let mut out = vec![];
        let mut reask = vec![];
        for l in self.lobbies.values() {
            let pings = ToClient::Pings(l.in_play().map(|m| (m.slot, m.rtt_now())).collect());
            // и заходящим: им видно, что все внутри свернули игру
            for m in l.in_play() {
                out.push((m.conn, pings.clone()));
            }
            if l.snap_asked.is_some_and(|t| t.elapsed() > Duration::from_secs(5)) {
                reask.push(l.code.clone());
            }
        }
        for (c, m) in out {
            self.send(c, &m);
        }
        for code in reask {
            self.ask_snapshot(&code);
        }
        // кто-то отпечаток не прислал (свернул игру) — сверяем тех, кто есть
        let late: Vec<(String, usize)> = self
            .lobbies
            .values()
            .flat_map(|l| l.sums.iter().enumerate().filter(|(_, s)| s.right.is_none() && s.tick + SUMS_WAIT < l.tick).map(|(k, _)| (l.code.clone(), k)))
            .collect();
        for (code, k) in late {
            self.judge(&code, k, 2);
        }
        let silent: Vec<u64> = self.clients.iter().filter(|(_, c)| c.seen.elapsed() > TIMEOUT).map(|(&id, _)| id).collect();
        for id in silent {
            if let Some(c) = self.clients.get_mut(&id) {
                c.dead = Some(format!("молчал больше {} с", TIMEOUT.as_secs()));
            }
        }
    }

    fn flush(&mut self) {
        for c in self.clients.values_mut() {
            match c.ws.flush() {
                Ok(()) => {}
                Err(tungstenite::Error::Io(e)) if e.kind() == ErrorKind::WouldBlock => {}
                // причину и код закрытия уже знаем из read_all — не затираем
                Err(e) => {
                    c.dead.get_or_insert_with(|| gone(&e));
                }
            }
        }
    }

    fn reap(&mut self) {
        let dead: Vec<u64> = self.clients.iter().filter(|(_, c)| c.dead.is_some()).map(|(&id, _)| id).collect();
        for id in dead {
            self.drop_client(id);
        }
    }

    /// Проверка обрыва: последний вошедший в идущей ночи теряет связь. false — ночи пока нет.
    fn cut_one(&mut self) -> bool {
        let night = self.lobbies.values().filter(|l| l.start_tick.is_some());
        let Some(id) = night.flat_map(|l| l.members.iter().filter(|m| m.st == St::Live)).max_by_key(|m| m.slot).map(|m| m.conn) else { return false };
        if let Some(c) = self.clients.get_mut(&id) {
            println!("проверка: рву связь {}", c.user.as_deref().unwrap_or("-"));
            c.dead = Some("проверка: обрыв связи".into());
        }
        true
    }

    fn drop_client(&mut self, id: u64) {
        let Some(c) = self.clients.remove(&id) else { return };
        let Some(code) = c.lobby else { return };
        let Some(l) = self.lobbies.get_mut(&code) else { return };
        let Some(pos) = l.members.iter().position(|m| m.conn == id) else { return };
        let m = l.members.remove(pos);
        let when = if l.start_tick.is_some() { "ночью" } else { "из подвала" };
        println!("подвал {code}: ушёл {} {when} ({})", m.name, c.dead.as_deref().unwrap_or("сервер закрыл"));
        db_ok(self.db.leave(l.db_id, &m.user), "выход из подвала");
        if m.st != St::Waiting {
            l.leaves.push(m.slot);
            l.gone.insert(m.user.clone(), m.slot);
        }
        if l.members.is_empty() {
            let l = self.lobbies.remove(&code).unwrap();
            db_ok(self.db.close(l.db_id), "закрытие подвала");
            println!("подвал {code} закрыт");
            return;
        }
        if l.in_play().next().is_none() {
            // играть некому, остались ждущие: начинаем подвал заново с ними
            l.in_game = false;
            l.start_tick = None;
            l.start_from = None;
            l.base = None;
            l.base_asked = None;
            let waiting: Vec<u64> = l.members.iter().map(|m| m.conn).collect();
            for c in waiting {
                self.admit(&code, c);
            }
        } else if matches!(m.st, St::Live) {
            // мог уйти тот, у кого просили снимок
            if self.lobbies[&code].snap_asked.is_some() {
                self.ask_snapshot(&code);
            }
        }
    }
}

fn handshake(stream: TcpStream, tx: mpsc::Sender<WebSocket<TcpStream>>) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let Ok(ws) = tungstenite::accept(stream) else { return };
    if ws.get_ref().set_nonblocking(true).is_ok() {
        let _ = tx.send(ws);
    }
}

fn main() {
    let mut listen = format!("0.0.0.0:{DEFAULT_PORT}");
    let mut db = "chushpany.db".to_string();
    let mut max_lobbies = 2usize;
    let mut lag = (0.0, 0.0);
    let (mut loss, mut quic_block, mut cut) = (0.0, None::<f64>, None::<f64>);
    let (mut wt_addr, mut wt_cert, mut wt_key, mut wt_pin) = (None::<SocketAddr>, String::new(), String::new(), false);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let v = args.get(i + 1).cloned().unwrap_or_default();
        match args[i].as_str() {
            "--listen" => listen = v,
            "--db" => db = v,
            "--max-lobbies" => max_lobbies = v.parse().unwrap_or(max_lobbies),
            // для проверок: пинг и разброс в мс, «--rtt 70 --jitter 4»
            "--rtt" => lag.0 = v.parse::<f64>().unwrap_or(0.0) / 2.0,
            "--jitter" => lag.1 = v.parse().unwrap_or(0.0),
            // для проверок: потери в процентах; «QUIC режут» через столько секунд (0 — сразу, рукопожатие тоже)
            "--loss" => loss = v.parse::<f64>().unwrap_or(0.0) / 100.0,
            "--quic-block" => quic_block = v.parse().ok(),
            // для проверок: через столько секунд оборвать связь последнему вошедшему (ночь должна идти)
            "--cut" => cut = v.parse().ok(),
            "--wt" => wt_addr = v.parse().ok(),
            "--wt-cert" => wt_cert = v,
            "--wt-key" => wt_key = v,
            // самоподписанный сертификат (до 14 дней): отпечаток уходит браузеру
            "--wt-pin" => {
                wt_pin = true;
                i -= 1;
            }
            _ => {
                println!(
                    "chushpany-server [--listen 0.0.0.0:{DEFAULT_PORT}] [--db chushpany.db] [--max-lobbies 2]\n\
                     \x20 [--wt 0.0.0.0:{DEFAULT_PORT} --wt-cert fullchain.pem --wt-key privkey.pem [--wt-pin]]\n\
                     \x20 [--rtt МС --jitter МС --loss % --quic-block С --cut С]"
                );
                return;
            }
        }
        i += 2;
    }
    let db = Db::open(&db).unwrap_or_else(|e| panic!("не открыл базу {db}: {e}"));
    let listener = TcpListener::bind(&listen).unwrap_or_else(|e| panic!("не открыл {listen}: {e}"));
    println!("Сервер «Чушпанов» на {listen}, подвалов не больше {max_lobbies}");
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || handshake(s, tx));
        }
    });
    let start = Instant::now();
    let quic_cut = quic_block.map(|s| start + Duration::from_secs_f64(s));
    let mut cut = cut.map(|s| start + Duration::from_secs_f64(s));
    let mut fast = None;
    let mut sessions = None;
    if let Some(addr) = wt_addr {
        if quic_block == Some(0.0) {
            // проверка «QUIC режут»: порт молча глотает всё, рукопожатие не проходит
            let sink = UdpSocket::bind(addr).unwrap_or_else(|e| panic!("не открыл UDP {addr}: {e}"));
            std::thread::spawn(move || {
                let mut b = [0u8; 2048];
                while sink.recv(&mut b).is_ok() {}
            });
            fast = Some((addr.port(), vec![0; 32]));
            println!("Быстрая полоса на UDP {addr}: QUIC режут (порт молчит)");
        } else {
            let (rx, hash) = wt::start(addr, &wt_cert, &wt_key).unwrap_or_else(|e| panic!("быстрая полоса: {e}"));
            let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
            println!("Быстрая полоса (WebTransport) на UDP {addr}, сертификат {hex}");
            fast = Some((addr.port(), if wt_pin { hash.to_vec() } else { vec![] }));
            sessions = Some(rx);
        }
    }
    let mut srv = Server {
        db,
        max_lobbies,
        clients: HashMap::new(),
        lobbies: HashMap::new(),
        next_id: 1,
        rand: RandomState::new(),
        start,
        lag,
        wire: vec![],
        wire_last: HashMap::new(),
        loss,
        quic_cut,
        fast,
    };
    if lag.0 > 0.0 {
        println!("Искусственная сеть: пинг {:.0} мс, разброс {:.0} мс, потери {:.1}%", lag.0 * 2.0, lag.1, loss * 100.0);
    }
    let step = Duration::from_secs_f64(1.0 / TICK_HZ as f64);
    let mut next_tick = Instant::now() + step;
    let mut next_house = Instant::now() + Duration::from_secs(1);
    loop {
        while let Ok(ws) = rx.try_recv() {
            srv.add_client(ws);
        }
        while let Some(Ok((token, conn))) = sessions.as_ref().map(|s| s.try_recv()) {
            srv.attach(token, conn);
        }
        srv.read_all();
        srv.deliver();
        let now = Instant::now();
        if cut.is_some_and(|t| now >= t) && srv.cut_one() {
            cut = None;
        }
        if now >= next_tick {
            srv.tick();
            next_tick += step;
            // проспали много (сервер подвис) — не догоняем пачкой
            if now > next_tick + step * 10 {
                next_tick = now + step;
            }
        }
        if now >= next_house {
            srv.housekeeping();
            next_house = now + Duration::from_secs(1);
        }
        srv.flush();
        srv.reap();
        std::thread::sleep(Duration::from_millis(1).min(next_tick.saturating_duration_since(Instant::now())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Нажатия — по одному на такт и по порядку; дубль не берём; опоздало — держим прошлое;
    /// пачка после рывка и лишний запас склеиваются; номер 0 отпускает всё сразу.
    #[test]
    fn input_queue_one_per_tick() {
        let mut m = Member { conn: 0, slot: 0, user: String::new(), name: String::new(), character: 0, hat: 0, input: NetInput::default(), queue: VecDeque::new(), full: 0, quiet: 0, healing: false, rtt: 0, pinged: Instant::now(), voice: (Instant::now(), 0), st: St::Live };
        let at = |seq, mx, pressed| NetInput { mx, pressed, seq, ..NetInput::default() };
        for i in [at(1, 1, 1), at(2, -1, 0), at(1, 1, 1), at(3, 0, 0)] {
            m.queue_input(i);
        }
        let got: Vec<(u16, i8, u8)> = (0..4).map(|_| m.next_input()).map(|i| (i.seq, i.mx, i.pressed)).collect();
        assert_eq!(got, [(1, 1, 1), (2, -1, 0), (3, 0, 0), (3, 0, 0)]);
        // пачка из пяти: за такт берём столько, чтобы в запасе осталось два
        for k in 4..9 {
            m.queue_input(at(k, 1, (k == 4) as u8));
        }
        let i = m.next_input();
        assert_eq!((i.seq, i.pressed, m.queue.len()), (6, 1, 2));
        // запас в одно нажатие секунду подряд — съедаем его
        for k in 0..TICK_HZ as u16 {
            assert!(!m.queue.is_empty(), "такт {k}");
            m.queue_input(at(9 + k, 1, 0));
            m.next_input();
        }
        assert!(m.queue.len() <= 1, "{}", m.queue.len());
        // свёрнутая вкладка: очередь долой, стоим, номер прежний
        let seq = m.input.seq;
        m.queue_input(at(0, 0, 0));
        let i = m.next_input();
        assert_eq!((i.seq, i.mx, m.queue.len()), (seq, 0, 0));
    }

    /// Связь встала: полсекунды держим последнее нажатие, дальше отпускаем; ожила — снова слушаемся.
    #[test]
    fn silent_player_stops() {
        let mut m = Member { conn: 0, slot: 0, user: String::new(), name: String::new(), character: 0, hat: 0, input: NetInput::default(), queue: VecDeque::new(), full: 0, quiet: 0, healing: false, rtt: 0, pinged: Instant::now(), voice: (Instant::now(), 0), st: St::Live };
        m.queue_input(NetInput { mx: 100, held: 1, throw_held: true, seq: 1, ..NetInput::default() });
        let mx: Vec<i8> = (0..RELEASE + 5).map(|_| {
            let it = m.next_input();
            assert_eq!(it.throw_held, it.mx != 0);
            it.mx
        }).collect();
        assert!(mx[..RELEASE as usize].iter().all(|x| *x == 100), "{mx:?}");
        assert_eq!((mx[RELEASE as usize + 1], m.input.held, m.input.seq), (0, 0, 1));
        m.queue_input(NetInput { mx: -100, seq: 2, ..NetInput::default() });
        assert_eq!(m.next_input().mx, -100);
    }

    /// Прав тот, кого большинство; один на один — хозяин.
    #[test]
    fn desync_verdict() {
        assert_eq!(verdict(&[(0, 7), (1, 9), (2, 9)], Some(0)), Some(9));
        assert_eq!(verdict(&[(3, 9), (1, 7)], Some(1)), Some(7));
        assert_eq!(verdict(&[(3, 9), (1, 7)], Some(3)), Some(9));
        assert_eq!(verdict(&[], None), None);
    }

    fn server() -> Server {
        Server {
            db: Db::open(":memory:").unwrap(),
            max_lobbies: 1,
            clients: HashMap::new(),
            lobbies: HashMap::new(),
            next_id: 1,
            rand: RandomState::new(),
            start: Instant::now(),
            lag: (0.0, 0.0),
            wire: vec![],
            wire_last: HashMap::new(),
            loss: 0.0,
            quic_cut: None,
            fast: None,
        }
    }

    /// Игрок вошёл: его номер и дальний конец провода.
    fn enter(srv: &mut Server, user: &str, join: Option<String>) -> (u64, TcpStream) {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let far = TcpStream::connect(door.local_addr().unwrap()).unwrap();
        let id = srv.next_id;
        srv.add_client(WebSocket::from_raw_socket(door.accept().unwrap().0, tungstenite::protocol::Role::Server, None));
        srv.handle(id, ToServer::Hello { version: VERSION, build: "web".into(), user: user.into(), name: "Шнырь".into(), character: 0, hat: 0, join });
        (id, far)
    }

    /// Голос слышат все в подвале, кроме самого говорящего и того, кто ещё входит; в историю он не попадает.
    /// Лишнее (длинное, чаще 60 раз в секунду) пропадает, но никого не выкидывает.
    #[test]
    fn voice_goes_to_others() {
        let mut srv = server();
        let (a, far_a) = enter(&mut srv, "aaaaaaaa", None);
        let code = srv.clients[&a].lobby.clone().unwrap();
        let (b, far_b) = enter(&mut srv, "bbbbbbbb", Some(code.clone()));
        srv.handle(a, ToServer::Voice { seq: 1, data: vec![1; 163] }); // b ещё без подвала
        srv.handle(b, ToServer::Voice { seq: 1, data: vec![1; 163] });
        srv.handle(a, ToServer::Snapshot { tick: 1, data: vec![] });
        srv.handle(a, ToServer::Voice { seq: 2, data: vec![2; MAX_VOICE + 1] });
        for seq in 3..200 {
            srv.handle(a, ToServer::Voice { seq, data: vec![3; 163] });
        }
        srv.handle(b, ToServer::Voice { seq: 7, data: vec![] });
        let heard = |far: TcpStream| {
            far.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
            let mut ws = WebSocket::from_raw_socket(far, tungstenite::protocol::Role::Client, None);
            let mut v = vec![];
            while let Ok(m) = ws.read() {
                if let Some(ToClient::Voice { slot, seq, data }) = ToClient::decode(&m.into_data()) {
                    v.push((slot, seq, data.len()));
                }
            }
            v
        };
        // первый кусок и ещё 59: длинный в счёт не идёт
        assert_eq!(heard(far_b), (3..62).map(|seq| (0, seq, 163)).collect::<Vec<_>>());
        assert_eq!(heard(far_a), [(1, 7, 0)]);
        assert!(srv.clients.values().all(|c| c.dead.is_none()) && srv.lobbies[&code].history.is_empty());
    }

    /// Хозяин вышел и вернулся на свой слот: ночь начинает уже следующий, а его старт не берём.
    #[test]
    fn host_passes_on() {
        let mut srv = server();
        let mut far = vec![];
        let mut enter = |srv: &mut Server, user: &str, join: Option<String>| {
            let (id, end) = enter(srv, user, join);
            far.push(end);
            id
        };
        let a = enter(&mut srv, "aaaaaaaa", None);
        let code = srv.clients[&a].lobby.clone().unwrap();
        let b = enter(&mut srv, "bbbbbbbb", Some(code.clone()));
        // без снимка от первого второй ещё не в подвале
        srv.handle(a, ToServer::Snapshot { tick: 1, data: vec![] });
        let host = |srv: &Server| srv.lobbies[&code].host().map(|m| (m.conn, m.slot));
        assert_eq!(host(&srv), Some((a, 0)));
        srv.drop_client(a);
        assert_eq!(host(&srv), Some((b, 1)));
        let a = enter(&mut srv, "aaaaaaaa", Some(code.clone()));
        assert!(srv.lobbies[&code].members.iter().any(|m| (m.conn, m.slot) == (a, 0)));
        assert_eq!(host(&srv), Some((b, 1)));
        srv.handle(a, ToServer::Cmd(Cmd::Start));
        assert!(!srv.lobbies[&code].in_game);
        srv.handle(b, ToServer::Cmd(Cmd::Start));
        assert!(srv.lobbies[&code].in_game);
    }

    #[test]
    fn limits_in_db() {
        let db = Db::open(":memory:").unwrap();
        db.touch_user("aaaaaaaa", "Шнырь").unwrap();
        let a = db.create_lobby("0001", "aaaaaaaa", "web").unwrap();
        db.join(a, "aaaaaaaa").unwrap();
        assert_eq!(db.open_lobbies().unwrap(), 1);
        assert_eq!(db.lobby_of("aaaaaaaa").unwrap().as_deref(), Some("0001"));
        assert_eq!(db.lobby_of("bbbbbbbb").unwrap(), None);
        let b = db.create_lobby("0002", "bbbbbbbb", "web").unwrap();
        db.join(b, "bbbbbbbb").unwrap();
        db.join(b, "cccccccc").unwrap();
        assert_eq!(db.open_lobbies().unwrap(), 2);
        db.leave(b, "cccccccc").unwrap();
        assert_eq!(db.lobby_of("cccccccc").unwrap(), None);
        db.close(a).unwrap();
        assert_eq!(db.open_lobbies().unwrap(), 1);
        assert_eq!(db.lobby_of("aaaaaaaa").unwrap(), None);
    }
}
