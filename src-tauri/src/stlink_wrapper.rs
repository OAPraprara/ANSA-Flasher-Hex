use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tauri::AppHandle;

use probe_rs::flashing::{
    download_file_with_options, DownloadOptions, FlashProgress, Format,
    ProgressEvent as ProbeProgress, ProgressOperation,
};
use probe_rs::probe::WireProtocol;
use probe_rs::{Session, SessionConfig};

use crate::hex_parser;
use crate::progress_bridge::emit_progress;
use crate::progress_parser::ProgressEvent;

#[derive(Debug, Clone, serde::Serialize)]
pub struct StLinkFlashResult {
    pub success: bool,
    pub target: String,
    pub message: String,
}

fn operation_stage(op: ProgressOperation) -> &'static str {
    match op {
        ProgressOperation::Fill => "erasing",
        ProgressOperation::Erase => "erasing",
        ProgressOperation::Program => "flashing",
        ProgressOperation::Verify => "verifying",
    }
}

fn operation_range(op: ProgressOperation) -> (u8, u8) {
    match op {
        ProgressOperation::Fill => (10, 15),
        ProgressOperation::Erase => (15, 40),
        ProgressOperation::Program => (40, 88),
        ProgressOperation::Verify => (88, 98),
    }
}

pub fn flash_firmware(
    app_handle: &AppHandle,
    firmware_path: &str,
    mcu_id: &str,
) -> Result<StLinkFlashResult, String> {
    let spec = hex_parser::get_mcu_spec(mcu_id)?;
    let parsed_info = hex_parser::parse_and_validate_hex(firmware_path, mcu_id)?;

    let _ = emit_progress(
        app_handle,
        &ProgressEvent {
            transport: "stlink".to_string(),
            stage: "connecting".to_string(),
            progress: 5,
            message: format!("Connecting to {} via ST-Link (SWD)...", spec.probe_rs_target),
            done: false,
            success: None,
        },
    );

    let session_config = SessionConfig {
        protocol: Some(WireProtocol::Swd),
        ..Default::default()
    };

    let mut session = Session::auto_attach(spec.probe_rs_target, session_config).map_err(|err| {
        let msg = format!("Failed to attach ST-Link to {}: {}", spec.probe_rs_target, err);
        let _ = emit_progress(
            app_handle,
            &ProgressEvent {
                transport: "stlink".to_string(),
                stage: "error".to_string(),
                progress: 100,
                message: msg.clone(),
                done: true,
                success: Some(false),
            },
        );
        msg
    })?;

    #[derive(Default)]
    struct OpTracker {
        totals: HashMap<&'static str, u64>,
        done: HashMap<&'static str, u64>,
    }

    let tracker = Arc::new(Mutex::new(OpTracker::default()));
    let progress_app = app_handle.clone();
    let tracker_ref = Arc::clone(&tracker);
    let fallback_total = parsed_info.image_size_bytes.max(1) as u64;

    let flash_progress = FlashProgress::new(move |event| match event {
        ProbeProgress::AddProgressBar { operation, total } => {
            if let Ok(mut state) = tracker_ref.lock() {
                let stage = operation_stage(operation);
                state.totals.insert(stage, total.unwrap_or(fallback_total).max(1));
                state.done.insert(stage, 0);
            }
        }
        ProbeProgress::Started(operation) => {
            let stage = operation_stage(operation);
            let (start_pct, _) = operation_range(operation);
            let label = match operation {
                ProgressOperation::Fill => "Preparing flash sectors...",
                ProgressOperation::Erase => "Erasing target flash...",
                ProgressOperation::Program => "Programming .hex image...",
                ProgressOperation::Verify => "Verifying flashed memory...",
            };
            let _ = emit_progress(
                &progress_app,
                &ProgressEvent {
                    transport: "stlink".to_string(),
                    stage: stage.to_string(),
                    progress: start_pct,
                    message: label.to_string(),
                    done: false,
                    success: None,
                },
            );
        }
        ProbeProgress::Progress { operation, size, .. } => {
            let stage = operation_stage(operation);
            let (start_pct, end_pct) = operation_range(operation);
            if let Ok(mut state) = tracker_ref.lock() {
                let done = state.done.entry(stage).or_insert(0);
                *done += size;
                let done_val = *done;
                let total = *state.totals.get(stage).unwrap_or(&fallback_total);
                let span = (end_pct - start_pct) as u64;
                let pct = start_pct + ((done_val * span) / total.max(1)).min(span) as u8;
                let _ = emit_progress(
                    &progress_app,
                    &ProgressEvent {
                        transport: "stlink".to_string(),
                        stage: stage.to_string(),
                        progress: pct,
                        message: format!(
                            "{} ({} / {} bytes)...",
                            match operation {
                                ProgressOperation::Fill => "Preparing",
                                ProgressOperation::Erase => "Erasing",
                                ProgressOperation::Program => "Programming",
                                ProgressOperation::Verify => "Verifying",
                            },
                            done_val.min(total),
                            total
                        ),
                        done: false,
                        success: None,
                    },
                );
            }
        }
        ProbeProgress::Finished(operation) => {
            let stage = operation_stage(operation);
            let (_, end_pct) = operation_range(operation);
            let _ = emit_progress(
                &progress_app,
                &ProgressEvent {
                    transport: "stlink".to_string(),
                    stage: stage.to_string(),
                    progress: end_pct,
                    message: format!("Finished {} phase", stage),
                    done: false,
                    success: None,
                },
            );
        }
        _ => {}
    });

    let mut options = DownloadOptions::default();
    options.verify = true;
    options.progress = flash_progress;

    if let Err(err) = download_file_with_options(&mut session, firmware_path, Format::Hex, options) {
        let msg = format!("ST-Link flashing failed: {}", err);
        let _ = emit_progress(
            app_handle,
            &ProgressEvent {
                transport: "stlink".to_string(),
                stage: "error".to_string(),
                progress: 100,
                message: msg.clone(),
                done: true,
                success: Some(false),
            },
        );
        return Err(msg);
    }

    // Reset target so new firmware begins running immediately.
    if let Ok(mut core) = session.core(0) {
        let _ = core.reset();
    }

    let success_msg = format!(
        "Flashed {} bytes to {} via ST-Link",
        parsed_info.image_size_bytes, spec.probe_rs_target
    );

    let _ = emit_progress(
        app_handle,
        &ProgressEvent {
            transport: "stlink".to_string(),
            stage: "done".to_string(),
            progress: 100,
            message: success_msg.clone(),
            done: true,
            success: Some(true),
        },
    );

    Ok(StLinkFlashResult {
        success: true,
        target: spec.probe_rs_target.to_string(),
        message: success_msg,
    })
}

#[cfg(test)]
mod tests {
    use crate::hex_parser::get_mcu_spec;
    use probe_rs::config::Registry;

    #[test]
    fn probe_rs_registry_contains_all_four_targets() {
        let registry = Registry::from_builtin_families();
        for mcu_id in ["stm32f411", "stm32f446re", "stm32f401", "stm32f103"] {
            let spec = get_mcu_spec(mcu_id).expect("MCU spec should exist");
            assert!(
                registry.get_target_by_name(spec.probe_rs_target).is_ok(),
                "probe-rs target {} for {} should exist in builtin registry",
                spec.probe_rs_target,
                mcu_id
            );
        }
    }
}
