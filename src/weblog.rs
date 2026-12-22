//! Журнал на сайте: события `info!`, `warn!`, `error!` и записи крейта `log` (так пишет wgpu) — в консоль браузера.
//! Свой, а не `LogPlugin` из Bevy: тот ради строки фильтра тащит разбор регулярных выражений.
use std::fmt::{Debug, Write};
use tracing::{Event, Level, Metadata, Subscriber, field::Field, span};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console)]
    fn log(s: &str);
    #[wasm_bindgen(js_namespace = console)]
    fn warn(s: &str);
    #[wasm_bindgen(js_namespace = console)]
    fn error(s: &str);
}

fn print(level: &str, from: &str, line: u32, text: &str) {
    let s = format!("{level} {from}:{line} {text}");
    match level {
        "ERROR" => error(&s),
        "WARN" => warn(&s),
        _ => log(&s),
    }
}

/// Что пишем: не подробнее INFO, а wgpu и naga — как в Bevy, только беды.
fn wanted(target: &str, level: Level) -> bool {
    let max = match target.split("::").next() {
        Some("wgpu") => Level::ERROR,
        Some("naga") => Level::WARN,
        _ => Level::INFO,
    };
    level <= max
}

struct Text(String);

impl tracing::field::Visit for Text {
    fn record_debug(&mut self, f: &Field, v: &dyn Debug) {
        let _ = if f.name() == "message" { write!(self.0, "{v:?}") } else { write!(self.0, " {}={v:?}", f.name()) };
    }
}

struct Console;

impl Subscriber for Console {
    fn enabled(&self, m: &Metadata) -> bool {
        m.is_event() && wanted(m.target(), *m.level())
    }
    fn event(&self, e: &Event) {
        let (m, mut t) = (e.metadata(), Text(String::new()));
        e.record(&mut t);
        print(m.level().as_str(), m.file().unwrap_or(m.target()), m.line().unwrap_or(0), &t.0);
    }
    fn new_span(&self, _: &span::Attributes) -> span::Id {
        span::Id::from_u64(1)
    }
    fn record(&self, _: &span::Id, _: &span::Record) {}
    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
    fn enter(&self, _: &span::Id) {}
    fn exit(&self, _: &span::Id) {}
}

impl log::Log for Console {
    fn enabled(&self, m: &log::Metadata) -> bool {
        let level = match m.level() {
            log::Level::Error => Level::ERROR,
            log::Level::Warn => Level::WARN,
            log::Level::Info => Level::INFO,
            _ => return false,
        };
        wanted(m.target(), level)
    }
    fn log(&self, r: &log::Record) {
        if log::Log::enabled(self, r.metadata()) {
            print(r.level().as_str(), r.file().unwrap_or(r.target()), r.line().unwrap_or(0), &r.args().to_string());
        }
    }
    fn flush(&self) {}
}

pub fn init() {
    let _ = tracing::subscriber::set_global_default(Console);
    let _ = log::set_logger(&Console);
    log::set_max_level(log::LevelFilter::Info);
}
