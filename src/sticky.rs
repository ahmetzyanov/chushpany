//! Windows: пять Shift подряд открывают «залипание клавиш», а Shift у нас рывок. Пока окно игры в фокусе,
//! вызов с клавиатуры выключен; потерял фокус или закрылся — всё как было. Кому залипание нужно
//! и уже включено, тех не трогаем: https://learn.microsoft.com/windows/win32/dxtecharts/disabling-shortcut-keys-in-games
// ponytail: пишем без SPIF_UPDATEINIFILE — после сбоя игры прежнее вернёт следующий вход в систему.
use bevy::{prelude::*, window::PrimaryWindow};
use std::ffi::c_void;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StickyKeys {
    size: u32,
    flags: u32,
}

const GET: u32 = 0x3A;
const SET: u32 = 0x3B;
const ON: u32 = 1;
/// Вызов пятью Shift и вопрос о нём.
const HOTKEY: u32 = 4 | 8;

#[link(name = "user32")]
unsafe extern "system" {
    fn SystemParametersInfoW(action: u32, param: u32, data: *mut c_void, ini: u32) -> i32;
}

fn call(action: u32, keys: &mut StickyKeys) -> bool {
    // Windows читает и пишет ровно `size` байт структуры, живой до конца вызова
    unsafe { SystemParametersInfoW(action, keys.size, (keys as *mut StickyKeys).cast(), 0) != 0 }
}

/// `was` — как было до нас; есть, только пока выключено нами.
pub fn guard(windows: Query<&Window, With<PrimaryWindow>>, mut exit: MessageReader<AppExit>, mut was: Local<Option<StickyKeys>>) {
    let play = exit.read().next().is_none() && windows.single().is_ok_and(|w| w.focused);
    if !play {
        if let Some(mut old) = was.take() {
            call(SET, &mut old);
        }
    } else if was.is_none() {
        let mut now = StickyKeys { size: size_of::<StickyKeys>() as u32, flags: 0 };
        if call(GET, &mut now) && now.flags & ON == 0 && now.flags & HOTKEY != 0 {
            *was = Some(now);
            now.flags &= !HOTKEY;
            call(SET, &mut now);
        }
    }
}
