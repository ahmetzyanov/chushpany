//! WebSocket-клиент: на компьютере — tungstenite в своём потоке, в браузере — `web_sys::WebSocket`.
//! Снаружи одинаково: `connect`, `send`, `poll`.
//!
//! Свёрнутая вкладка браузера (и свёрнутое окно) кадров не крутит, и игра молчит. Чтобы сервер
//! не выкинул, сокет сам отвечает `keepalive`, если игра больше секунды ничего не слала:
//! в браузере — из обработчика входящих (он работает и в фоне), на компьютере — из своего потока.
//! Вернувшись, игра догоняет пропущенные такты.
//! ponytail: заморозку вкладки (энергосбережение Chrome, телефон в фоне) это не переживёт — сервер выкинет через 10 с

pub enum WsEvent {
    Open,
    /// Сообщение и когда оно пришло (`clock_ms`): пинг меряем по приходу, а не по кадру игры.
    Msg(Vec<u8>, u32),
    Closed(String),
}

/// Часы для пинга, мс (идут по кругу — сравнивать через `wrapping_sub`).
pub fn clock_ms() -> u32 {
    #[cfg(target_arch = "wasm32")]
    return web_sys::window().and_then(|w| w.performance()).map_or_else(js_sys::Date::now, |p| p.now()) as u64 as u32;
    #[cfg(not(target_arch = "wasm32"))]
    {
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u32
    }
}

/// Код подвала из ссылки-приглашения (`…/#0386`).
pub fn invite_code() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let hash = web_sys::window()?.location().hash().ok()?;
        let code = hash.trim_start_matches('#');
        return super::proto::valid_code(code).then(|| code.to_string());
    }
    #[cfg(not(target_arch = "wasm32"))]
    None
}

/// В браузере сохраняем путь до игры. В нативной сборке сайт находится рядом с /ws.
pub fn invite_link(code: &str, server: &str) -> Option<String> {
    if !super::proto::valid_code(code) {
        return None;
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = server;
        let loc = web_sys::window()?.location();
        Some(format!("{}{}#{code}", loc.origin().ok()?, loc.pathname().ok()?))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let host = server.strip_prefix("wss://")?.strip_suffix("/ws")?;
        Some(format!("https://{host}/#{code}"))
    }
}

/// В браузере результат асинхронный. При отказе показываем текст для ручного копирования.
#[cfg(target_arch = "wasm32")]
pub fn copy(text: &str) -> bool {
    let Some(f) = web_sys::window().and_then(|w| js_sys::Reflect::get(&w, &"chushpanyCopy".into()).ok()).and_then(|f| wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(f).ok()) else {
        return false;
    };
    f.call1(&wasm_bindgen::JsValue::NULL, &text.into()).is_ok()
}
#[cfg(target_arch = "wasm32")]
pub fn copied() -> Option<bool> {
    let window = web_sys::window()?;
    js_sys::Reflect::get(&window, &"chushpanyCopied".into()).ok()?.as_bool()
}
#[cfg(not(target_arch = "wasm32"))]
pub fn copied() -> Option<bool> {
    Some(true)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn copy(text: &str) -> bool {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let candidates: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("/usr/bin/pbcopy", &[])]
    } else if cfg!(windows) {
        &[("clip.exe", &[])]
    } else {
        &[("wl-copy", &[]), ("xclip", &["-selection", "clipboard"]), ("xsel", &["--clipboard", "--input"])]
    };
    for (cmd, args) in candidates {
        let Ok(mut child) = Command::new(cmd).args(*args).stdin(Stdio::piped()).spawn() else { continue };
        let sent = child.stdin.take().is_some_and(|mut pipe| pipe.write_all(text.as_bytes()).is_ok());
        if child.wait().is_ok_and(|r| r.success()) && sent {
            return true;
        }
    }
    false
}

/// Адрес сервера по умолчанию. В браузере — тот же хост, что отдал страницу. На компьютере — вшитый
/// при сборке (`CHUSHPANY_WS`, его ставит CI); своя сборка ходит к своему серверу.
pub fn default_url() -> String {
    #[cfg(target_arch = "wasm32")]
    if let Some(loc) = web_sys::window().map(|w| w.location()) {
        let proto = loc.protocol().unwrap_or_default();
        if proto == "https:" {
            // за https сервер стоит за прокси на /ws (см. server/src/main.rs)
            return format!("wss://{}/ws", loc.host().unwrap_or_default());
        }
        return format!("ws://{}:{}", loc.hostname().unwrap_or_else(|_| "127.0.0.1".into()), super::proto::DEFAULT_PORT);
    }
    option_env!("CHUSHPANY_WS").filter(|s| !s.is_empty()).map_or_else(|| format!("ws://127.0.0.1:{}", super::proto::DEFAULT_PORT), String::from)
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::Socket;
#[cfg(target_arch = "wasm32")]
pub use web::Socket;

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::WsEvent;
    use super::super::proto::{bundle, split16};
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::io::ErrorKind;
    use std::net::{TcpStream, ToSocketAddrs};
    use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
    use std::time::{Duration, Instant};
    use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
    use tungstenite::Message;

    pub struct Socket {
        tx: Sender<Vec<u8>>,
        rx: Receiver<WsEvent>,
        inbox: Sender<WsEvent>,
        url: String,
        /// Быстрая полоса: сюда нажатия. Канал закрыли — поток полосы кончается.
        lane: RefCell<Option<UnboundedSender<Vec<u8>>>>,
    }

    impl Socket {
        pub fn connect(url: &str, keepalive: Vec<u8>) -> Socket {
            let (tx, out) = mpsc::channel();
            let (inbox, rx) = mpsc::channel();
            let (url, to) = (url.to_string(), inbox.clone());
            let sock = Socket { tx, rx, inbox, url: url.clone(), lane: RefCell::default() };
            std::thread::spawn(move || {
                if let Err(e) = run(&url, out, &to, &keepalive) {
                    let _ = to.send(WsEvent::Closed(e));
                }
            });
            sock
        }
        pub fn send(&self, b: Vec<u8>) {
            let _ = self.tx.send(b);
        }
        /// Сервер позвал на быструю полосу. Не поднимется (UDP режут) — живём на WebSocket.
        pub fn fast(&self, port: u16, hash: &[u8], token: &[u8]) {
            let uri = self.url.parse::<tungstenite::http::Uri>().ok();
            let own = option_env!("WT_HOST").filter(|h| !h.is_empty() && self.url == super::default_url());
            let Some(host) = own.or(uri.as_ref().and_then(|u| u.host())) else { return };
            if self.lane.borrow().is_some() {
                return;
            }
            let (tx, out) = unbounded_channel();
            *self.lane.borrow_mut() = Some(tx);
            let (url, hash, token, inbox) = (format!("https://{host}:{port}/"), hash.to_vec(), token.to_vec(), self.inbox.clone());
            std::thread::spawn(move || {
                let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
                match rt.block_on(lane(&url, &hash, &token, out, inbox)) {
                    Ok(()) => {}
                    Err(e) => bevy::log::info!("быстрая полоса не вышла: {e}"),
                }
            });
        }
        pub fn send_gram(&self, b: Vec<u8>) {
            if let Some(l) = &*self.lane.borrow() {
                let _ = l.send(b);
            }
        }
        pub fn poll(&self) -> Option<WsEvent> {
            self.rx.try_recv().ok()
        }
    }

    /// Быстрая полоса, как `chushpanyFast` в index.html: ключ потоком, дальше датаграммы по четыре последних.
    async fn lane(url: &str, hash: &[u8], token: &[u8], mut out: UnboundedReceiver<Vec<u8>>, inbox: Sender<WsEvent>) -> Result<(), String> {
        use wtransport::{ClientConfig, Endpoint, tls::Sha256Digest};
        let cfg = ClientConfig::builder().with_bind_default();
        let cfg = match <[u8; 32]>::try_from(hash) {
            Ok(h) => cfg.with_server_certificate_hashes([Sha256Digest::new(h)]),
            Err(_) => cfg.with_native_certs(),
        };
        let ep = Endpoint::client(cfg.keep_alive_interval(Some(Duration::from_secs(2))).build()).map_err(|e| e.to_string())?;
        let c = tokio::time::timeout(Duration::from_secs(5), ep.connect(url)).await.map_err(|_| "UDP молчит")?.map_err(|e| e.to_string())?;
        let mut s = c.open_uni().await.map_err(|e| e.to_string())?.await.map_err(|e| e.to_string())?;
        s.write_all(token).await.map_err(|e| e.to_string())?;
        // сервер дочитывает ключ и сам закрывает поток: ответа не ждём
        let _ = s.finish().await;
        bevy::log::info!("быстрая полоса поднялась");
        let read = async {
            while let Ok(d) = c.receive_datagram().await {
                for m in split16(&d) {
                    if inbox.send(WsEvent::Msg(m.to_vec(), super::clock_ms())).is_err() {
                        return;
                    }
                }
            }
        };
        let write = async {
            let mut last: VecDeque<Vec<u8>> = VecDeque::new();
            while let Some(b) = out.recv().await {
                last.push_front(b);
                last.truncate(4);
                let _ = c.send_datagram(bundle(last.iter().map(|m| &m[..]), 1200));
            }
        };
        // что кончится первым — сервер закрыл или игрок вышел
        let (mut read, mut write) = (std::pin::pin!(read), std::pin::pin!(write));
        std::future::poll_fn(|cx| if read.as_mut().poll(cx).is_ready() || write.as_mut().poll(cx).is_ready() { std::task::Poll::Ready(()) } else { std::task::Poll::Pending }).await;
        Ok(())
    }

    fn quiet(e: &tungstenite::Error) -> bool {
        matches!(e, tungstenite::Error::Io(io) if matches!(io.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut))
    }

    fn run(url: &str, out: Receiver<Vec<u8>>, inbox: &Sender<WsEvent>, keepalive: &[u8]) -> Result<(), String> {
        let uri: tungstenite::http::Uri = url.parse().map_err(|_| format!("Непонятный адрес сервера: {url}"))?;
        let host = uri.host().ok_or("В адресе сервера нет хоста")?;
        let port = uri.port_u16().unwrap_or(if uri.scheme_str() == Some("wss") { 443 } else { 80 });
        let addr = (host, port).to_socket_addrs().ok().and_then(|mut a| a.next()).ok_or_else(|| format!("Не нашёл сервер {host}"))?;
        let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5)).map_err(|e| format!("Сервер {host}:{port} не отвечает ({e})"))?;
        // мелкие сообщения сразу, без склейки: иначе +40 мс к пингу
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        // тот же сокет под шифрованием: меняем ему тайм-аут чтения
        let raw = stream.try_clone().map_err(|e| e.to_string())?;
        let (mut ws, _) = tungstenite::client_tls(url, stream).map_err(|e| format!("Сервер не принял соединение ({e})"))?;
        // дальше читаем короткими заходами, чтобы между ними отправлять своё
        let _ = raw.set_read_timeout(Some(Duration::from_millis(2)));
        if inbox.send(WsEvent::Open).is_err() {
            return Ok(());
        }
        let (mut sent, mut heard) = (Instant::now(), false);
        loop {
            if heard && sent.elapsed() > Duration::from_secs(1) {
                ws.write(Message::binary(keepalive.to_vec())).map_err(|e| format!("Связь оборвалась ({e})"))?;
                sent = Instant::now();
            }
            loop {
                match out.try_recv() {
                    Ok(b) => {
                        ws.write(Message::binary(b)).map_err(|e| format!("Связь оборвалась ({e})"))?;
                        sent = Instant::now();
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        let _ = ws.close(None);
                        let _ = ws.flush();
                        return Ok(());
                    }
                }
            }
            match ws.flush() {
                Err(e) if !quiet(&e) => return Err(format!("Связь оборвалась ({e})")),
                _ => {}
            }
            match ws.read() {
                Ok(Message::Binary(b)) => {
                    heard = true;
                    if inbox.send(WsEvent::Msg(b.to_vec(), super::clock_ms())).is_err() {
                        return Ok(());
                    }
                }
                Ok(Message::Close(_)) => return Err("Сервер закрыл соединение".into()),
                Ok(_) => {}
                Err(e) if quiet(&e) => {}
                Err(e) => return Err(format!("Связь оборвалась ({e})")),
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::WsEvent;
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;
    use std::rc::Rc;
    use js_sys::{Function, Reflect, Uint8Array};
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};
    use web_sys::{BinaryType, CloseEvent, Event, MessageEvent, WebSocket};

    type Inbox = Rc<RefCell<VecDeque<WsEvent>>>;

    pub struct Socket {
        ws: Option<WebSocket>,
        inbox: Inbox,
        /// Когда игра последний раз что-то слала (мс, `Date.now`).
        sent: Rc<Cell<f64>>,
        _cbs: Vec<Closure<dyn FnMut(JsValueEvent)>>,
        url: String,
        /// Быстрая полоса из `chushpanyFast` (index.html): `send(bytes)`, `close()`.
        fast: RefCell<Option<JsValue>>,
        fast_cb: RefCell<Option<Closure<dyn FnMut(Uint8Array)>>>,
    }

    /// Все обработчики получают `Event`, нужный тип достаём `dyn_into`.
    type JsValueEvent = Event;

    impl Socket {
        pub fn connect(url: &str, keepalive: Vec<u8>) -> Socket {
            let inbox: Inbox = Rc::default();
            let sent = Rc::new(Cell::new(js_sys::Date::now()));
            let Ok(ws) = WebSocket::new(url) else {
                inbox.borrow_mut().push_back(WsEvent::Closed(format!("Непонятный адрес сервера: {url}")));
                return Socket { ws: None, inbox, sent, _cbs: vec![], url: url.into(), fast: RefCell::default(), fast_cb: RefCell::default() };
            };
            ws.set_binary_type(BinaryType::Arraybuffer);
            let cb = |inbox: &Inbox, f: fn(Event) -> Option<WsEvent>| {
                let inbox = inbox.clone();
                Closure::<dyn FnMut(Event)>::new(move |e: Event| {
                    if let Some(ev) = f(e) {
                        inbox.borrow_mut().push_back(ev);
                    }
                })
            };
            let open = cb(&inbox, |_| Some(WsEvent::Open));
            let msg = {
                let (inbox, sent, sock) = (inbox.clone(), sent.clone(), ws.clone());
                Closure::<dyn FnMut(Event)>::new(move |e: Event| {
                    let Some(buf) = e.dyn_into::<MessageEvent>().ok().and_then(|m| m.data().dyn_into::<js_sys::ArrayBuffer>().ok()) else { return };
                    inbox.borrow_mut().push_back(WsEvent::Msg(js_sys::Uint8Array::new(&buf).to_vec(), super::clock_ms()));
                    let now = js_sys::Date::now();
                    if now - sent.get() > 1000.0 {
                        sent.set(now);
                        let _ = sock.send_with_u8_array(&keepalive);
                    }
                })
            };
            let close = cb(&inbox, |e| {
                let code = e.dyn_into::<CloseEvent>().map(|c| c.code()).unwrap_or(0);
                Some(WsEvent::Closed(if code == 1006 { "Сервер не отвечает".into() } else { format!("Связь закрыта (код {code})") }))
            });
            ws.set_onopen(Some(open.as_ref().unchecked_ref()));
            ws.set_onmessage(Some(msg.as_ref().unchecked_ref()));
            ws.set_onclose(Some(close.as_ref().unchecked_ref()));
            Socket { ws: Some(ws), inbox, sent, _cbs: vec![open, msg, close], url: url.into(), fast: RefCell::default(), fast_cb: RefCell::default() }
        }
        /// Сервер позвал на быструю полосу. Не поднимется (нет WebTransport, QUIC режут) — живём на WebSocket.
        pub fn fast(&self, port: u16, hash: &[u8], token: &[u8]) {
            let Some(f) = web_sys::window().and_then(|w| Reflect::get(&w, &"chushpanyFast".into()).ok()).and_then(|f| f.dyn_into::<Function>().ok()) else { return };
            if self.fast.borrow().is_some() {
                return;
            }
            let inbox = self.inbox.clone();
            let on = Closure::<dyn FnMut(Uint8Array)>::new(move |b: Uint8Array| inbox.borrow_mut().push_back(WsEvent::Msg(b.to_vec(), super::clock_ms())));
            let args = js_sys::Array::new();
            for a in [JsValue::from(self.url.as_str()), port.into(), Uint8Array::from(hash).into(), Uint8Array::from(token).into(), on.as_ref().clone()] {
                args.push(&a);
            }
            if let Ok(lane) = f.apply(&JsValue::NULL, &args)
                && lane.is_object()
            {
                *self.fast.borrow_mut() = Some(lane);
                *self.fast_cb.borrow_mut() = Some(on);
            }
        }
        pub fn send_gram(&self, b: Vec<u8>) {
            if let Some(lane) = &*self.fast.borrow() {
                call(lane, "send", &Uint8Array::from(&b[..]).into());
            }
        }
        pub fn send(&self, b: Vec<u8>) {
            if let Some(ws) = &self.ws {
                if ws.ready_state() == WebSocket::OPEN {
                    self.sent.set(js_sys::Date::now());
                    let _ = ws.send_with_u8_array(&b);
                }
            }
        }
        pub fn poll(&self) -> Option<WsEvent> {
            self.inbox.borrow_mut().pop_front()
        }
    }

    fn call(obj: &JsValue, name: &str, arg: &JsValue) {
        if let Ok(f) = Reflect::get(obj, &name.into()).and_then(|f| f.dyn_into::<Function>().map_err(JsValue::from)) {
            let _ = f.call1(obj, arg);
        }
    }

    impl Drop for Socket {
        fn drop(&mut self) {
            if let Some(lane) = self.fast.borrow_mut().take() {
                call(&lane, "close", &JsValue::UNDEFINED);
            }
            if let Some(ws) = &self.ws {
                ws.set_onopen(None);
                ws.set_onmessage(None);
                ws.set_onclose(None);
                let _ = ws.close();
            }
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn invite_keeps_leading_zeroes_and_server() {
    assert_eq!(invite_link("0386", "wss://example.org/ws").as_deref(), Some("https://example.org/#0386"));
    assert!(invite_link("0386", "ws://localhost:7714").is_none());
    assert!(invite_link("bad", "wss://example.org/ws").is_none());
}
