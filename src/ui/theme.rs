use gpui_kit::component::{Theme, ThemeMode as GpuiThemeMode, h_flex};
use gpui_kit::{App, Div, Hsla, ParentElement, Styled, div, px};

use crate::data::grouping::difficulty_visual;
use crate::models::{DifficultyLevel, ThemeMode};

#[cfg(windows)]
pub fn detect_windows_dark_mode() -> bool {
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_READ, REG_DWORD, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };
    let subkey: Vec<u16> =
        "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
            .encode_utf16()
            .collect();
    let value_name: Vec<u16> = "AppsUseLightTheme\0".encode_utf16().collect();
    unsafe {
        let mut hkey = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return true;
        }
        let mut reg_type: u32 = 0;
        let mut val: u32 = 0;
        let mut size: u32 = std::mem::size_of::<u32>() as u32;
        let ok = RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null(),
            &mut reg_type,
            &mut val as *mut u32 as *mut u8,
            &mut size,
        );
        RegCloseKey(hkey);
        ok == 0 && reg_type == REG_DWORD && val == 0
    }
}

#[cfg(not(windows))]
pub fn detect_windows_dark_mode() -> bool {
    true
}

pub fn resolve_dark_mode(mode: ThemeMode) -> bool {
    match mode {
        ThemeMode::Light => false,
        ThemeMode::Dark => true,
        ThemeMode::System => detect_windows_dark_mode(),
    }
}

pub fn apply_theme_mode(mode: ThemeMode, cx: &mut App) {
    let dark = resolve_dark_mode(mode);
    let target = if dark {
        GpuiThemeMode::Dark
    } else {
        GpuiThemeMode::Light
    };
    Theme::change(target, None, cx);
    Theme::update(cx, |theme| {
        theme.font_family = "Microsoft YaHei UI".into();
        theme.font_size = px(15.);
        theme.mono_font_family = "Consolas".into();
        theme.mono_font_size = px(13.5);
        theme.radius = px(8.);
        theme.radius_lg = px(12.);
    });
}

pub fn init_app_theme(cx: &mut App) {
    let data = crate::services::storage::load_persisted_data();
    apply_theme_mode(data.settings.theme, cx);
}

/// Crisp Flexbox-aligned difficulty pill with soft translucent background & colored dot.
pub fn difficulty_pill(diff: DifficultyLevel, dark: bool) -> Div {
    let v = difficulty_visual(diff, dark);
    h_flex()
        .items_center()
        .gap_1p5()
        .px_2p5()
        .py(px(3.))
        .rounded_full()
        .bg(v.bg)
        .border_1()
        .border_color(v.border)
        .flex_shrink_0()
        .child(div().size(px(7.)).rounded_full().bg(v.dot))
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(v.text)
                .child(diff.label()),
        )
}

pub fn status_dot(color: Hsla, size_px: f32) -> Div {
    div()
        .size(px(size_px))
        .rounded_full()
        .bg(color)
        .flex_shrink_0()
}
