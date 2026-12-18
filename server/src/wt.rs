//! Быстрая полоса для браузера: WebTransport рядом с WebSocket. Кадры и ввод идут обеими дорогами,
//! игра берёт ту копию, что пришла раньше. Потерянный TCP-пакет тогда не останавливает игру до пересылки.
//!
//! WebSocket остаётся главным и несёт всё сам: QUIC режут (часть сетей РФ, корпоративные сети),
//! он не поднялся или оборвался посреди игры — игра этого не замечает.
//!
//! Сессия открывает однонаправленный поток и пишет в него ключ из `ToClient::Fast` — так сервер
//! знает, чей это WebSocket. Дальше только датаграммы: несколько «длина u16 LE + сообщение» подряд.

use std::net::SocketAddr;
use std::sync::mpsc;
use std::time::Duration;

use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use wtransport::{Connection, Endpoint, Identity, ServerConfig};

pub const TOKEN: usize = 16;

/// Новые сессии с ключами.
pub type Sessions = mpsc::Receiver<([u8; TOKEN], Conn)>;

pub struct Conn {
    /// Датаграммы клиенту. Канал закрыли (клиент ушёл) — сессия закрывается.
    pub out: UnboundedSender<Vec<u8>>,
    /// Сообщения из датаграмм клиента. Канал оборвался — сессии нет.
    pub rx: mpsc::Receiver<Vec<u8>>,
}

/// Поднять WebTransport на `addr` (UDP). Отдаёт сессии с ключами и SHA-256 сертификата.
pub fn start(addr: SocketAddr, cert: &str, key: &str) -> Result<(Sessions, [u8; 32]), String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    let id = rt.block_on(Identity::load_pemfiles(cert, key)).map_err(|e| format!("сертификат {cert}: {e}"))?;
    let hash = id.certificate_chain().as_slice().first().map(|c| *c.hash().as_ref()).unwrap_or_default();
    let cfg = ServerConfig::builder().with_bind_address(addr).with_identity(id).keep_alive_interval(Some(Duration::from_secs(2))).build();
    let ep = rt.block_on(async { Endpoint::server(cfg) }).map_err(|e| format!("UDP {addr}: {e}"))?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        rt.block_on(async move {
            loop {
                let incoming = ep.accept().await;
                let tx = tx.clone();
                tokio::spawn(async move {
                    if let Ok(req) = incoming.await
                        && let Ok(c) = req.accept().await
                    {
                        session(c, tx).await;
                    }
                });
            }
        })
    });
    Ok((rx, hash))
}

async fn session(c: Connection, tx: mpsc::Sender<([u8; TOKEN], Conn)>) {
    // ключ ждём недолго: чужие и зависшие сессии не копятся
    let token = tokio::time::timeout(Duration::from_secs(5), async {
        let mut s = c.accept_uni().await.ok()?;
        let mut t = [0u8; TOKEN];
        let mut got = 0;
        while got < TOKEN {
            got += s.read(&mut t[got..]).await.ok()??;
        }
        Some(t)
    });
    let Ok(Some(token)) = token.await else {
        println!("быстрая полоса: сессия без ключа");
        return;
    };
    let (out, mut outbox) = unbounded_channel::<Vec<u8>>();
    let (inbox, rx) = mpsc::channel();
    if tx.send((token, Conn { out, rx })).is_err() {
        return;
    }
    let cw = c.clone();
    tokio::spawn(async move {
        while let Some(b) = outbox.recv().await {
            // не влезла или сессия кончается — копия всё равно идёт по WebSocket
            let _ = cw.send_datagram(b);
        }
        cw.close(0u32.into(), b"");
    });
    while let Ok(d) = c.receive_datagram().await {
        for m in split16(&d) {
            if inbox.send(m.to_vec()).is_err() {
                return;
            }
        }
    }
}

/// Датаграмма → сообщения. Обрезок в конце отбрасываем.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_round_trip() {
        let msgs: [&[u8]; 3] = [b"newest", b"mid", b"old"];
        let b = bundle(msgs.into_iter(), 1200);
        assert_eq!(split16(&b), vec![&b"old"[..], b"mid", b"newest"]);
        // не влезает — отбрасываются старые
        let b = bundle(msgs.into_iter(), 2 + 6 + 2 + 3);
        assert_eq!(split16(&b), vec![&b"mid"[..], b"newest"]);
        // обрезанная датаграмма не роняет разбор
        assert_eq!(split16(&b[..b.len() - 1]), vec![&b"mid"[..]]);
    }
}
