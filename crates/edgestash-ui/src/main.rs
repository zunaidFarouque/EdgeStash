#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;
use std::sync::Arc;

use edgestash_ui::app::{EdgeStashApp, resolve_default_config_path};
use edgestash_ui::ipc_bridge::bring_existing_window_to_front;
use edgestash_ui::model::EdgeStashUiModel;
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::w;

const WINDOW_TITLE: &str = "EdgeStash Settings";

struct MutexGuard(HANDLE);

impl Drop for MutexGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() && !self.0.0.is_null() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

fn build_app_icon() -> egui::IconData {
    egui::IconData {
        rgba: include_bytes!("../../../assets/edgestash_64.rgba").to_vec(),
        width: 64,
        height: 64,
    }
}

fn main() -> ExitCode {
    let _instance_guard = unsafe {
        match CreateMutexW(None, false, w!("Local\\EdgeStashSettingsMutex")) {
            Ok(h) => {
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    let _ = bring_existing_window_to_front(WINDOW_TITLE);
                    let _ = CloseHandle(h);
                    return ExitCode::SUCCESS;
                }
                Some(MutexGuard(h))
            }
            Err(_) => None,
        }
    };

    let config_path = resolve_default_config_path();
    let model = match EdgeStashUiModel::load_or_create(config_path) {
        Ok(m) => m,
        Err(err) => {
            eprintln!("edgestash-ui config error: {err}");
            return ExitCode::FAILURE;
        }
    };

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([960.0, 680.0])
            .with_min_inner_size([740.0, 520.0])
            .with_icon(Arc::new(build_app_icon())),
        ..Default::default()
    };

    match eframe::run_native(
        WINDOW_TITLE,
        native_options,
        Box::new(|cc| Ok(Box::new(EdgeStashApp::new(cc, model)))),
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("edgestash-ui error: {err}");
            ExitCode::FAILURE
        }
    }
}
