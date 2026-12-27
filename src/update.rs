//! Обновление игры на компьютере. Сайт и сервер выкладываются вместе, рядом с ними лежит `version.txt`:
//! коммит, имя релиза и суммы его файлов (кладёт CI). Коммит не наш — качаем с GitHub этот релиз,
//! встаём на своё же место и перезапускаемся. Проверяем на заставке и перед каждым входом в подвал.
//! Своя сборка (без `CHUSHPANY_WS`) и чужой сервер (`--server`) не обновляются, в браузере всегда `Fresh`.
use std::path::PathBuf;
use std::sync::Mutex;

use bevy::prelude::*;

use crate::net::ws::clock_ms;

/// Подпись на заставке: пока качается новая версия, она об этом.
#[derive(Component)]
pub struct SplashLine;

/// Столько тишины — и дальше не ждём, мс.
const STALL_MS: u32 = 15_000;

#[derive(Clone)]
enum State {
    Fresh,
    /// Когда начали спрашивать.
    Checking(u32),
    /// Сколько скачано (0..1) и когда пришёл последний кусок.
    Loading(f32, u32),
    /// Новая версия на месте: что запустить и какой это коммит.
    Ready(PathBuf, String),
    Failed(String),
}

static STATE: Mutex<State> = Mutex::new(State::Fresh);

fn set(s: State) {
    *STATE.lock().unwrap() = s;
}

/// Можно ли идти на сервер.
pub enum Gate {
    Go,
    Wait,
    Stop(String),
}

pub fn gate() -> Gate {
    let live = |at: u32| clock_ms().wrapping_sub(at) < STALL_MS;
    match &*STATE.lock().unwrap() {
        State::Checking(at) | State::Loading(_, at) if live(*at) => Gate::Wait,
        State::Ready(..) => Gate::Wait,
        // сайт молчит — пусть о беде скажет сам сервер
        State::Fresh | State::Checking(_) => Gate::Go,
        // ponytail: застрявшую закачку не начинаем заново, её поток сам кончится через 10 минут
        State::Loading(..) => Gate::Stop("Новая версия не качается. Проверь интернет и запусти игру ещё раз".into()),
        State::Failed(why) => Gate::Stop(why.clone()),
    }
}

/// Сколько новой версии скачано (0..1), если она качается.
pub fn part() -> Option<f32> {
    match *STATE.lock().unwrap() {
        State::Loading(p, _) => Some(p),
        _ => None,
    }
}

/// Сверить версию с сервером `url` в фоне; отстала — скачать и поставить.
pub fn check(url: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    if let (Some(mine), true) = (crate::net::commit(), option_env!("CHUSHPANY_WS") == Some(url)) {
        let mut s = STATE.lock().unwrap();
        if matches!(*s, State::Fresh | State::Failed(_)) {
            *s = State::Checking(clock_ms());
            let site = native::site(url);
            std::thread::spawn(move || {
                set(match native::run(&site, mine) {
                    Ok(None) => State::Fresh,
                    Ok(Some((exe, build))) => State::Ready(exe, build),
                    Err(why) => {
                        warn!("обновление: {why}");
                        State::Failed(why)
                    }
                })
            });
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = url;
}

/// Новая версия встала — запустить её вместо себя.
pub fn restart(mut exit: MessageWriter<AppExit>) {
    let State::Ready(exe, build) = STATE.lock().unwrap().clone() else { return };
    match std::process::Command::new(&exe).args(std::env::args_os().skip(1)).env("CHUSHPANY_UPDATED", build).spawn() {
        Ok(_) => {
            exit.write(AppExit::Success);
        }
        Err(e) => set(State::Failed(format!("Новая версия готова, запусти игру ещё раз ({e})"))),
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::{State, clock_ms, set};
    use sha2::{Digest, Sha256};
    use std::fs;
    use std::io::{Read, Write};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    /// Адрес репозитория вшит: с сайта берём только коммит и имя релиза. `CHUSHPANY_RELEASES` — для проверок.
    const RELEASES: &str = match option_env!("CHUSHPANY_RELEASES") {
        Some(url) => url,
        None => "https://github.com/ahmetzyanov/chushpany/releases/download",
    };
    const LATEST: &str = "github.com/ahmetzyanov/chushpany/releases/latest";

    /// Файл релиза для этой системы (имена — в .github/workflows/build.yml).
    const FILE: &str = if cfg!(target_os = "macos") {
        "chushpany-macos-arm64.zip"
    } else if cfg!(windows) {
        "chushpany-windows-x86_64.exe"
    } else {
        "chushpany-linux-x86_64"
    };

    /// `wss://хост/ws` → `https://хост/version.txt`.
    pub fn site(ws: &str) -> String {
        format!("{}/version.txt", ws.replacen("ws", "http", 1).trim_end_matches("/ws"))
    }

    /// Коммит и имя релиза из `version.txt` и сумма файла `file` (строки — как у `sha256sum`).
    fn parse<'a>(text: &'a str, file: &str) -> Option<(&'a str, &'a str, Option<&'a str>)> {
        let mut head = text.lines().map(str::trim);
        let (build, tag) = (head.next()?, head.next()?);
        // имя релиза попадёт в адрес закачки
        let ok = build.len() == 7
            && build.bytes().all(|b| b.is_ascii_hexdigit())
            && tag.strip_prefix('v').is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit() || b == b'.'));
        let sum = text.lines().filter_map(|l| l.split_once("  ")).find(|l| l.1.trim() == file).map(|l| l.0);
        ok.then_some((build, tag, sum))
    }

    /// `None` — версия та же (или сайт не ответил). Иначе новая уже на месте: что запускать и её коммит.
    pub fn run(site: &str, mine: &str) -> Result<Option<(PathBuf, String)>, String> {
        // шифрование то же, что у WebSocket; rustls ворчит, что в ring нет постквантовых алгоритмов
        #[allow(deprecated)]
        let ring = std::sync::Arc::new(rustls::crypto::ring::default_provider());
        let tls = ureq::tls::TlsConfig::builder().unversioned_rustls_crypto_provider(ring).build();
        let agent: ureq::Agent = ureq::Agent::config_builder().tls_config(tls).timeout_connect(Some(Duration::from_secs(5))).timeout_global(Some(Duration::from_secs(600))).build().into();
        let text = match agent.get(site).call().and_then(|mut r| r.body_mut().read_to_string()) {
            Ok(t) => t,
            Err(e) => {
                bevy::log::warn!("не узнал версию сервера: {e}");
                return Ok(None);
            }
        };
        let again = |why: String| format!("Не смог обновиться: {why}. Скачай игру заново: {LATEST}");
        let exe = std::env::current_exe().map_err(|e| again(e.to_string()))?;
        let place = place(&exe);
        // рядом с игрой: переезд внутри одного диска — одно переименование
        let dir = place.map(|p| p.with_file_name(".chushpany-update"));
        if let Some(dir) = &dir {
            // Windows не даёт удалить прежнюю версию, пока она закрывается, — убираем при следующем запуске
            let _ = fs::remove_dir_all(dir);
        }
        let Some((build, tag, sum)) = parse(&text, FILE) else { return Ok(None) };
        if build == mine {
            return Ok(None);
        }
        // уже обновились на неё, а коммит всё равно другой: не ходим по кругу
        if std::env::var("CHUSHPANY_UPDATED").as_deref() == Ok(build) {
            return Err(again("новая версия не встала".into()));
        }
        // скачанную и не перенесённую игру macOS запускает из временной папки только для чтения
        if exe.to_string_lossy().contains("/AppTranslocation/") {
            return Err("Вышла новая версия. Перетащи игру в «Программы» и запусти оттуда — обновится сама".into());
        }
        let (Some(place), Some(dir), Some(sum)) = (place, dir, sum) else { return Err(again("для этой системы её нет".into())) };
        let done = fs::create_dir_all(&dir).map_err(|e| e.to_string()).and_then(|()| {
            let file = dir.join(FILE);
            download(&agent, &format!("{RELEASES}/{tag}/{FILE}"), &file, sum)?;
            swap(place, &unpack(&file)?, &dir.join("old")).map_err(|e| e.to_string())
        });
        let _ = fs::remove_dir_all(&dir);
        done.map_err(again)?;
        Ok(Some((exe, build.to_string())))
    }

    /// Что менять целиком: на macOS — весь .app (подпись у него общая), иначе — сам файл игры.
    fn place(exe: &Path) -> Option<&Path> {
        if cfg!(target_os = "macos") { exe.ancestors().find(|p| p.extension().is_some_and(|x| x == "app")) } else { Some(exe) }
    }

    fn download(agent: &ureq::Agent, url: &str, to: &Path, sum: &str) -> Result<(), String> {
        set(State::Loading(0.0, clock_ms()));
        let res = agent.get(url).call().map_err(|e| e.to_string())?;
        let total = res.body().content_length().unwrap_or(0).max(1);
        let mut body = res.into_body().into_reader();
        let mut out = fs::File::create(to).map_err(|e| e.to_string())?;
        let (mut hash, mut got, mut buf) = (Sha256::new(), 0u64, vec![0; 1 << 16]);
        loop {
            let n = body.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
            out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            got += n as u64;
            set(State::Loading((got as f32 / total as f32).min(1.0), clock_ms()));
        }
        let have: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if have == sum { Ok(()) } else { Err("файл скачался с ошибкой".into()) }
    }

    /// Скачанное → то, что встанет на место игры.
    fn unpack(file: &Path) -> Result<PathBuf, String> {
        #[cfg(target_os = "macos")]
        {
            let dir = file.with_file_name("new");
            let ok = std::process::Command::new("/usr/bin/ditto").args(["-x", "-k"]).args([file, &dir]).status().map_err(|e| e.to_string())?;
            return if ok.success() { Ok(dir.join("Chushpany.app")) } else { Err("архив не распаковался".into()) };
        }
        #[cfg(not(target_os = "macos"))]
        {
            #[cfg(unix)]
            fs::set_permissions(file, std::os::unix::fs::PermissionsExt::from_mode(0o755)).map_err(|e| e.to_string())?;
            Ok(file.to_path_buf())
        }
    }

    /// Запущенную игру и macOS, и Windows дают переименовать, но не переписать. Не вышло — прежняя вернётся.
    fn swap(place: &Path, new: &Path, old: &Path) -> std::io::Result<()> {
        fs::rename(place, old)?;
        fs::rename(new, place).inspect_err(|_| {
            let _ = fs::rename(old, place);
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn version_file() {
            let text = "abc1234\nv0.1.99\nAA  chushpany-macos-arm64.zip\nBB  chushpany-windows-x86_64.exe\n";
            assert_eq!(parse(text, "chushpany-windows-x86_64.exe"), Some(("abc1234", "v0.1.99", Some("BB"))));
            assert_eq!(parse(text, "chushpany-linux-x86_64"), Some(("abc1234", "v0.1.99", None)));
            // страница вместо файла, чужой путь вместо коммита и вместо релиза
            assert_eq!(parse("<!DOCTYPE html>", FILE), None);
            assert_eq!(parse("../../x\nv0.1.99\n", FILE), None);
            assert_eq!(parse("abc1234\nv1/../../x\n", FILE), None);
            assert_eq!(site("wss://a.ru/ws"), "https://a.ru/version.txt");
            assert_eq!(site("ws://127.0.0.1:80/ws"), "http://127.0.0.1:80/version.txt");
        }

        #[test]
        fn failed_swap_keeps_game() {
            let dir = std::env::temp_dir().join(format!("chushpany-swap-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            let (place, new, old) = (dir.join("game"), dir.join("new"), dir.join("old"));
            fs::write(&place, "1").unwrap();
            assert!(swap(&place, &new, &old).is_err());
            assert_eq!(fs::read_to_string(&place).unwrap(), "1");
            fs::write(&new, "2").unwrap();
            swap(&place, &new, &old).unwrap();
            assert_eq!(fs::read_to_string(&place).unwrap(), "2");
            fs::remove_dir_all(&dir).unwrap();
        }
    }
}
