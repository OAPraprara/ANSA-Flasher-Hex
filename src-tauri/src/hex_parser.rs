use ihex::{Reader, Record};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const STM32_FLASH_BASE: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy)]
pub struct McuSpec {
    pub id: &'static str,
    pub probe_rs_target: &'static str,
    pub max_flash_bytes: u32,
}

pub fn get_mcu_spec(mcu_id: &str) -> Result<McuSpec, String> {
    match mcu_id.to_ascii_lowercase().as_str() {
        "stm32f411" | "ansa-blackpill-f411" | "f411" => Ok(McuSpec {
            id: "stm32f411",
            probe_rs_target: "STM32F411CEUx",
            max_flash_bytes: 512 * 1024,
        }),
        "stm32f446re" | "ansa-f446re" | "f446re" => Ok(McuSpec {
            id: "stm32f446re",
            probe_rs_target: "STM32F446RETx",
            max_flash_bytes: 512 * 1024,
        }),
        "stm32f401" | "ansa-f401" | "f401" => Ok(McuSpec {
            id: "stm32f401",
            probe_rs_target: "STM32F401CCUx",
            max_flash_bytes: 512 * 1024,
        }),
        "stm32f103" | "ansa-f103" | "f103" => Ok(McuSpec {
            id: "stm32f103",
            probe_rs_target: "STM32F103C8Tx",
            max_flash_bytes: 128 * 1024,
        }),
        _ => Err(format!("Unsupported target MCU: {}", mcu_id)),
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedHexInfo {
    pub path: String,
    pub name: String,
    pub file_size_bytes: u64,
    pub start_address: u32,
    pub end_address: u32,
    pub image_size_bytes: u32,
    pub segment_count: usize,
}

struct ParsedHexImage {
    info: ParsedHexInfo,
    binary: Vec<u8>,
}

pub struct TempBinFile {
    pub path: PathBuf,
    pub start_address: u32,
    pub image_size_bytes: u32,
}

impl Drop for TempBinFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn parse_hex_internal(hex_path: &str, mcu_id: &str) -> Result<ParsedHexImage, String> {
    let spec = get_mcu_spec(mcu_id)?;
    let path = Path::new(hex_path);

    if !path.exists() {
        return Err(format!("Firmware file not found: {}", hex_path));
    }

    let is_hex = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("hex"))
        .unwrap_or(false);

    if !is_hex {
        return Err("Selected file must have a .hex extension".to_string());
    }

    let metadata = fs::metadata(path)
        .map_err(|e| format!("Failed to read file metadata: {}", e))?;
    let file_size_bytes = metadata.len();

    let contents = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read .hex file as text: {}", e))?;

    let mut base_address: u32 = 0;
    let mut chunks: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut min_addr = u32::MAX;
    let mut max_addr = 0u32;
    let mut saw_eof = false;

    for (idx, record_result) in Reader::new(&contents).enumerate() {
        let record = record_result
            .map_err(|e| format!("Invalid Intel HEX record at entry {}: {}", idx + 1, e))?;

        match record {
            Record::ExtendedLinearAddress(upper) => {
                base_address = (upper as u32) << 16;
            }
            Record::ExtendedSegmentAddress(segment) => {
                base_address = (segment as u32) << 4;
            }
            Record::Data { offset, value } => {
                if value.is_empty() {
                    continue;
                }
                let start = base_address
                    .checked_add(offset as u32)
                    .ok_or_else(|| "Address overflow in Intel HEX record".to_string())?;
                let end = start
                    .checked_add(value.len() as u32)
                    .ok_or_else(|| "Address end overflow in Intel HEX record".to_string())?;

                min_addr = min_addr.min(start);
                max_addr = max_addr.max(end);
                chunks.push((start, value));
            }
            Record::EndOfFile => {
                saw_eof = true;
                break;
            }
            Record::StartLinearAddress(_) | Record::StartSegmentAddress { .. } => {}
        }
    }

    if !saw_eof {
        return Err("Invalid .hex file: missing End-Of-File (:00000001FF) record".to_string());
    }

    if chunks.is_empty() || min_addr >= max_addr {
        return Err("Selected .hex file contains no programmable flash data".to_string());
    }

    let flash_end = STM32_FLASH_BASE + spec.max_flash_bytes;
    if min_addr < STM32_FLASH_BASE || max_addr > flash_end {
        return Err(format!(
            "Firmware address range ({:#010X}..{:#010X}) exceeds {} internal flash bounds ({:#010X}..{:#010X})",
            min_addr, max_addr, spec.id.to_uppercase(), STM32_FLASH_BASE, flash_end
        ));
    }

    let image_size_bytes = max_addr - min_addr;
    if image_size_bytes > spec.max_flash_bytes {
        return Err(format!(
            "Firmware image size ({} bytes) exceeds {} flash capacity ({} bytes)",
            image_size_bytes,
            spec.id.to_uppercase(),
            spec.max_flash_bytes
        ));
    }

    let mut binary = vec![0xFFu8; image_size_bytes as usize];
    for (addr, data) in &chunks {
        let offset = (*addr - min_addr) as usize;
        binary[offset..offset + data.len()].copy_from_slice(data);
    }

    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("firmware.hex")
        .to_string();

    Ok(ParsedHexImage {
        info: ParsedHexInfo {
            path: hex_path.to_string(),
            name,
            file_size_bytes,
            start_address: min_addr,
            end_address: max_addr,
            image_size_bytes,
            segment_count: chunks.len(),
        },
        binary,
    })
}

pub fn parse_and_validate_hex(hex_path: &str, mcu_id: &str) -> Result<ParsedHexInfo, String> {
    Ok(parse_hex_internal(hex_path, mcu_id)?.info)
}

pub fn convert_hex_to_temp_bin(hex_path: &str, mcu_id: &str) -> Result<TempBinFile, String> {
    let parsed = parse_hex_internal(hex_path, mcu_id)?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp_name = format!("ansa_dfu_{}_{}.bin", std::process::id(), nanos);
    let temp_path = std::env::temp_dir().join(temp_name);

    fs::write(&temp_path, &parsed.binary)
        .map_err(|e| format!("Failed to write temporary binary image: {}", e))?;

    Ok(TempBinFile {
        path: temp_path,
        start_address: parsed.info.start_address,
        image_size_bytes: parsed.info.image_size_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_temp_hex(name: &str, content: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("ansa_test_{}_{}.hex", std::process::id(), name));
        fs::write(&path, content).expect("Failed to write temp hex");
        path
    }

    #[test]
    fn parses_valid_stm32_hex_and_converts_with_ff_padding() {
        // :020000040800F2 -> base 0x08000000
        // :0400000001020304F2 -> 4 bytes at 0x08000000
        // :04000800AABBCCDDE6 -> 4 bytes at 0x08000008 (gap of 4 bytes 0xFF)
        // :00000001FF -> EOF
        let hex = "\
:020000040800F2\n\
:0400000001020304F2\n\
:04000800AABBCCDDE6\n\
:00000001FF\n";
        let hex_path = write_temp_hex("valid", hex);
        let path_str = hex_path.to_str().unwrap();

        let info = parse_and_validate_hex(path_str, "stm32f411").expect("Should parse valid hex");
        assert_eq!(info.start_address, 0x0800_0000);
        assert_eq!(info.end_address, 0x0800_000C);
        assert_eq!(info.image_size_bytes, 12);

        let temp_bin = convert_hex_to_temp_bin(path_str, "stm32f411").expect("Should convert");
        let bin_bytes = fs::read(&temp_bin.path).expect("Temp bin should exist");
        assert_eq!(
            bin_bytes,
            vec![0x01, 0x02, 0x03, 0x04, 0xFF, 0xFF, 0xFF, 0xFF, 0xAA, 0xBB, 0xCC, 0xDD]
        );
        let temp_path_copy = temp_bin.path.clone();
        drop(temp_bin);
        assert!(!temp_path_copy.exists(), "Temp bin should be cleaned up on drop");

        let _ = fs::remove_file(hex_path);
    }

    #[test]
    fn rejects_bad_checksum() {
        let hex = ":020000040800FF\n:00000001FF\n";
        let hex_path = write_temp_hex("bad_crc", hex);
        let res = parse_and_validate_hex(hex_path.to_str().unwrap(), "stm32f446re");
        assert!(res.is_err());
        let _ = fs::remove_file(hex_path);
    }

    #[test]
    fn rejects_out_of_bounds_for_f103() {
        // Base 0x08030000 (192 KB offset, exceeds 128 KB max for F103)
        // Checksum for :020000040803EF -> 2+0+0+4+8+3=17=0x11 -> ~0x11+1 = 0xEF
        let hex = "\
:020000040803EF\n\
:0400000001020304F2\n\
:00000001FF\n";
        let hex_path = write_temp_hex("oob_f103", hex);
        let res = parse_and_validate_hex(hex_path.to_str().unwrap(), "stm32f103");
        assert!(res.is_err());
        let _ = fs::remove_file(hex_path);
    }
}
