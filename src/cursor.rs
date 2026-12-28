//! Захват мыши у всех камер от первого лица. В браузере запрос и факт захвата — разные вещи.
use bevy::{prelude::Mut, window::CursorOptions};
#[cfg(not(target_arch = "wasm32"))]
use bevy::window::CursorGrabMode;
#[cfg(target_arch = "wasm32")]
use bevy::prelude::DetectChangesMut;

/// `want` — игре нужны относительные движения мыши; `hide` — отдельный прицел вместо курсора.
/// На сайте `held` отвечает только за фактически захваченную мышь (не за отправленный запрос).
pub(crate) fn sync(c: &mut Mut<'_, CursorOptions>, want: bool, hide: bool, click: bool, held: &mut bool) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let visible = !(want || hide);
        if c.visible != visible || *held != want || want && click {
            (c.visible, c.grab_mode) = (visible, if want { CursorGrabMode::Locked } else { CursorGrabMode::None });
        }
        *held = want;
    }
    #[cfg(target_arch = "wasm32")]
    {
        // Запоминаем, есть ли свой прицел, без повторного set_cursor_grab от Bevy.
        c.bypass_change_detection().visible = !(want || hide);
        let _ = click;
        *held = browser(want, hide);
    }
}

pub(crate) fn release(c: &mut Mut<'_, CursorOptions>) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        (c.visible, c.grab_mode) = (true, CursorGrabMode::None);
    }
    #[cfg(target_arch = "wasm32")]
    {
        c.bypass_change_detection().visible = true;
        browser(false, false);
    }
}

#[cfg(target_arch = "wasm32")]
fn browser(want: bool, hide: bool) -> bool {
    use wasm_bindgen::{JsCast, JsValue};

    let Some(window) = web_sys::window() else { return false };
    let Ok(f) = js_sys::Reflect::get(&window, &"chushpanyCursor".into()) else { return false };
    let Ok(f) = f.dyn_into::<js_sys::Function>() else { return false };
    f.call2(&JsValue::NULL, &want.into(), &hide.into()).ok().and_then(|v| v.as_bool()).unwrap_or(false)
}

/// Браузер может сам забрать Escape. Получаем запрос открыть паузу один раз.
#[cfg(target_arch = "wasm32")]
pub(crate) fn unlocked() -> bool {
    use wasm_bindgen::{JsCast, JsValue};
    let Some(window) = web_sys::window() else { return false };
    let Ok(f) = js_sys::Reflect::get(&window, &"chushpanyPause".into()) else { return false };
    let Ok(f) = f.dyn_into::<js_sys::Function>() else { return false };
    f.call0(&JsValue::NULL).ok().and_then(|v| v.as_bool()).unwrap_or(false)
}
