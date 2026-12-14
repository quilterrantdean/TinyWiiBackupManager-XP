// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

// hide console window on Windows in release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod long_operation;
mod message;
mod notifications;
mod osc;
mod state;
mod tasks;
mod ui;
mod update;
mod util;

use crate::{state::AppState, ui::title::title, util::data_dir::get_data_dir};
use lucide_icons::LUCIDE_FONT_BYTES;

#[cfg(any(target_os = "windows", target_os = "linux"))]
#[inline]
fn get_window_icon() -> Option<iced::window::Icon> {
    let rgba8_bytes = image::load_from_memory_with_format(
        include_bytes!("../assets/TinyWiiBackupManager-64x64.png"),
        image::ImageFormat::Png,
    )
    .expect("Failed to load app icon")
    .into_rgba8()
    .into_vec();

    let icon =
        iced::window::icon::from_rgba(rgba8_bytes, 64, 64).expect("Failed to create window icon");

    Some(icon)
}

// Windows XP build (no `wgpu` feature): software rendering only.
#[cfg(not(feature = "wgpu"))]
fn is_gpu_valid() -> bool {
    false
}

#[cfg(feature = "wgpu")]
fn is_gpu_valid() -> bool {
    let instance = wgpu::Instance::default();

    let adapter_options = wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::from_env()
            .unwrap_or(wgpu::PowerPreference::HighPerformance),
        compatible_surface: None,
        force_fallback_adapter: false,
    };

    smol::block_on(instance.request_adapter(&adapter_options)).is_ok_and(|adapter| {
        // https://github.com/iced-rs/iced/issues/3265
        if cfg!(target_os = "linux") && !adapter.features().contains(wgpu::Features::SHADER_F16) {
            return false;
        }

        adapter.get_info().device_type != wgpu::DeviceType::Cpu
    })
}

pub fn main() -> iced::Result {
    // Check the packaged filename with the same logic used by get_data_dir.
    #[cfg(all(target_os = "windows", feature = "dist-windows-xp"))]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--xp-portable-self-test")) {
        std::process::exit(if crate::util::data_dir::is_portable() { 0 } else { 1 });
    }
    // Explicit diagnostic for the XP release: exercise the exact TLS backend
    // and catalogue endpoint without starting the graphical application.
    #[cfg(all(target_os = "windows", feature = "dist-windows-xp"))]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--xp-tls-self-test")) {
        let result = twbm_http::get_bytes("https://hbb1.oscwii.org/api/v4/contents", 30)
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).map_err(Into::into));
        match result {
            Ok(_) => std::process::exit(0),
            Err(error) => {
                eprintln!("Open Shop Channel TLS test failed: {error:#}");
                std::process::exit(1);
            }
        }
    }
    let data_dir = get_data_dir().expect("Unable to get data directory").leak();

    if !is_gpu_valid() {
        unsafe {
            std::env::set_var("ICED_BACKEND", "tiny-skia");
        }
    }

    let settings = iced::Settings {
        default_text_size: 14.into(),
        id: Some("it.mq1.TinyWiiBackupManager".into()),
        fonts: vec![LUCIDE_FONT_BYTES.into()],
        ..Default::default()
    };

    #[cfg(target_os = "macos")]
    let height = 600.0 + 32.0; // compensate for titlebar height on macOS

    #[cfg(not(target_os = "macos"))]
    let height = 600.0;

    let window = iced::window::Settings {
        size: iced::Size::new(800., height),
        min_size: Some(iced::Size::new(800., height)),

        // linux x11 and windows only
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        icon: get_window_icon(),

        // windows 11 only
        #[cfg(target_os = "windows")]
        platform_specific: iced::window::settings::PlatformSpecific {
            corner_preference: iced::window::settings::platform::CornerPreference::Round,
            ..Default::default()
        },

        // macOS only
        #[cfg(target_os = "macos")]
        platform_specific: iced::window::settings::PlatformSpecific {
            titlebar_transparent: true,
            fullsize_content_view: true,
            ..Default::default()
        },

        // linux wayland only
        #[cfg(target_os = "linux")]
        platform_specific: iced::window::settings::PlatformSpecific {
            application_id: "it.mq1.TinyWiiBackupManager".into(),
            ..Default::default()
        },

        ..Default::default()
    };

    iced::application(AppState::boot(data_dir), AppState::update, ui::root::view)
        .settings(settings)
        .window(window)
        .title(title)
        .subscription(AppState::subscription)
        .theme(AppState::theme)
        .run()
}
