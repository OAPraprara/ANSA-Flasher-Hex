use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;

use tauri::{AppHandle, Manager};

use crate::hex_parser;
use crate::progress_bridge::{emit_progress, process_output_line};
use crate::progress_parser::ProgressEvent;

const STM32_DFU_VID: &str = "0483";
const STM32_DFU_PID: &str = "DF11";

fn dfu_util_binary_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "dfu-util-windows.exe"
    }
    #[cfg(target_os = "macos")]
    {
        "dfu-util-macos"
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        "dfu-util-linux"
    }
}

fn get_dfu_util_path(app_handle: &AppHandle) -> PathBuf {
    let binary_name = dfu_util_binary_name();

    if let Ok(resource_dir) = app_handle.path().resource_dir() {
        let bundled = resource_dir.join("binaries").join(binary_name);
        if bundled.exists() {
            return bundled;
        }
        let up_bundled = resource_dir.join("_up_").join("binaries").join(binary_name);
        if up_bundled.exists() {
            return up_bundled;
        }
        let direct = resource_dir.join(binary_name);
        if direct.exists() {
            return direct;
        }
    }

    let mut dev_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    dev_path.pop();
    dev_path.push("binaries");
    dev_path.push(binary_name);
    dev_path
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DfuFlashResult {
    pub success: bool,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

pub fn flash_firmware(
    app_handle: &AppHandle,
    firmware_path: &str,
    mcu_id: &str,
) -> Result<DfuFlashResult, String> {
    let dfu_util = get_dfu_util_path(app_handle);

    if !dfu_util.exists() {
        return Err(format!(
            "dfu-util executable not found: {}",
            dfu_util.display()
        ));
    }

    let converted = hex_parser::convert_hex_to_temp_bin(firmware_path, mcu_id)?;
    let bin_path_str = converted
        .path
        .to_str()
        .ok_or_else(|| "Invalid temporary binary path".to_string())?
        .to_string();
    let dfu_addr_arg = format!("{:#010x}:leave", converted.start_address);

    let _ = emit_progress(
        app_handle,
        &ProgressEvent {
            transport: "dfu".to_string(),
            stage: "connecting".to_string(),
            progress: 5,
            message: format!(
                "Converted .hex ({} bytes @ {:#010X}); starting DFU transfer...",
                converted.image_size_bytes, converted.start_address
            ),
            done: false,
            success: None,
        },
    );

    println!("Starting STM32 DFU flashing...");
    println!("dfu-util: {}", dfu_util.display());
    println!("Source .hex: {}", firmware_path);
    println!("Converted .bin: {} ({})", bin_path_str, dfu_addr_arg);

    let mut cmd = Command::new(&dfu_util);
    cmd.args([
        "-d",
        &format!("{}:{}", STM32_DFU_VID, STM32_DFU_PID),
        "-a",
        "0",
        "-s",
        &dfu_addr_arg,
        "-D",
        &bin_path_str,
    ])
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|error| format!("Failed to start dfu-util: {}", error))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Failed to capture dfu-util stdout".to_string())?;

    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "Failed to capture dfu-util stderr".to_string())?;

    let stdout_thread = {
        let app_handle = app_handle.clone();

        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            let mut captured = String::new();

            for line in reader.lines() {
                match line {
                    Ok(line) => {
                        println!("DFU: {}", line);
                        captured.push_str(&line);
                        captured.push('\n');

                        if let Err(error) = process_output_line(&app_handle, "dfu", &line) {
                            eprintln!("Progress event error: {}", error);
                        }
                    }
                    Err(error) => {
                        eprintln!("Failed to read dfu-util stdout: {}", error);
                    }
                }
            }

            captured
        })
    };

    let stderr_thread = {
        let app_handle = app_handle.clone();

        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            let mut captured = String::new();

            for line in reader.lines() {
                match line {
                    Ok(line) => {
                        eprintln!("DFU ERROR: {}", line);
                        captured.push_str(&line);
                        captured.push('\n');

                        if let Err(error) = process_output_line(&app_handle, "dfu", &line) {
                            eprintln!("Progress event error: {}", error);
                        }
                    }
                    Err(error) => {
                        eprintln!("Failed to read dfu-util stderr: {}", error);
                    }
                }
            }

            captured
        })
    };

    let status = child
        .wait()
        .map_err(|error| format!("Failed while waiting for dfu-util: {}", error))?;

    // Explicitly drop converted temp bin after dfu-util finishes.
    drop(converted);

    let stdout = stdout_thread
        .join()
        .map_err(|_| "dfu-util stdout thread failed".to_string())?;

    let stderr = stderr_thread
        .join()
        .map_err(|_| "dfu-util stderr thread failed".to_string())?;

    let success = status.success();

    let result = DfuFlashResult {
        success,
        exit_code: status.code(),
        stdout,
        stderr: stderr.clone(),
    };

    if success {
        println!("DFU flashing completed successfully.");
        let _ = emit_progress(
            app_handle,
            &ProgressEvent {
                transport: "dfu".to_string(),
                stage: "done".to_string(),
                progress: 100,
                message: "DFU flashing complete".to_string(),
                done: true,
                success: Some(true),
            },
        );
        Ok(result)
    } else {
        let lower_err = stderr.to_ascii_lowercase();
        let hint = if lower_err.contains("no dfu capable") || lower_err.contains("cannot open dfu") {
            "Ensure the board is in DFU bootloader mode (BOOT0=1 + Reset) and using the WinUSB driver on Windows."
        } else {
            "DFU flashing failed"
        };
        let _ = emit_progress(
            app_handle,
            &ProgressEvent {
                transport: "dfu".to_string(),
                stage: "error".to_string(),
                progress: 100,
                message: hint.to_string(),
                done: true,
                success: Some(false),
            },
        );
        Err(format!(
            "dfu-util exited with {:?}: {}",
            result.exit_code,
            if stderr.trim().is_empty() { hint } else { stderr.trim() }
        ))
    }
}
