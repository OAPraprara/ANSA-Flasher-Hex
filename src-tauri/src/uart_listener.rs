use serialport::SerialPort;
use std::io::Read;
use std::time::{Duration, Instant};

pub fn verify_boot_banner(
    port_name: &str,
    baud_rate: u32,
    expected_banner: &str,
    timeout_seconds: u64,
) -> Result<String, String> {
    let mut port = serialport::new(port_name, baud_rate)
        .timeout(Duration::from_millis(100))
        .open()
        .map_err(|e| {
            format!("Failed to open UART port {}: {}", port_name, e)
        })?;

    let start_time = Instant::now();

    let timeout = Duration::from_secs(timeout_seconds);

    let mut buffer: Vec<u8> = Vec::new();

    let mut read_buffer = [0u8; 128];

    while start_time.elapsed() < timeout {
        match port.read(&mut read_buffer) {
            Ok(bytes_read) => {
                buffer.extend_from_slice(&read_buffer[..bytes_read]);

                while let Some(position) =
                    buffer.iter().position(|&byte| byte == b'\n')
                {
                    let line_bytes: Vec<u8> =
                        buffer.drain(..=position).collect();

                    let line = String::from_utf8_lossy(&line_bytes)
                        .trim()
                        .to_string();

                    println!("UART: {}", line);

                    if line.contains(expected_banner) {
                        return Ok(line);
                    }
                }
            }

            Err(ref error)
                if error.kind() == std::io::ErrorKind::TimedOut =>
            {
                // Individual read timeout.
                // Continue waiting until the overall timeout expires.
            }

            Err(error) => {
                return Err(format!("UART read error: {}", error));
            }
        }
    }

    Err(format!(
        "UART boot verification timeout: expected banner '{}' was not received within {} seconds",
        expected_banner,
        timeout_seconds
    ))
}