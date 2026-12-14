#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dfu_wrapper;
mod hex_parser;
mod progress_bridge;
mod progress_parser;
mod stlink_wrapper;
mod usb_monitor;

#[tauri::command]
fn get_usb_devices() -> Result<Vec<usb_monitor::UsbDeviceInfo>, String> {
    usb_monitor::enumerate_usb_devices()
}

#[tauri::command]
fn inspect_hex_file(
    file_path: String,
    mcu_id: String,
) -> Result<hex_parser::ParsedHexInfo, String> {
    hex_parser::parse_and_validate_hex(&file_path, &mcu_id)
}

#[tauri::command]
async fn flash_firmware_dfu(
    app_handle: tauri::AppHandle,
    firmware_path: String,
    mcu_id: String,
) -> Result<dfu_wrapper::DfuFlashResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        dfu_wrapper::flash_firmware(&app_handle, &firmware_path, &mcu_id)
    })
    .await
    .map_err(|e| format!("DFU flashing task panicked: {}", e))?
}

#[tauri::command]
async fn flash_firmware_stlink(
    app_handle: tauri::AppHandle,
    firmware_path: String,
    mcu_id: String,
) -> Result<stlink_wrapper::StLinkFlashResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        stlink_wrapper::flash_firmware(&app_handle, &firmware_path, &mcu_id)
    })
    .await
    .map_err(|e| format!("ST-Link flashing task panicked: {}", e))?
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_usb_devices,
            inspect_hex_file,
            flash_firmware_dfu,
            flash_firmware_stlink
        ])
        .setup(|app| {
            let app_handle = app.handle().clone();
            usb_monitor::start_usb_monitor(app_handle);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Tauri application");
}
