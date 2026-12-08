#![forbid(unsafe_code)]
//! SigmaOS-serial-port-management — UART/serial device inventory.
//!
//! Scans /dev/ttyS*, ttyUSB*, ttyACM*, ttyAMA*, ttyXRUSB* and
//! enriches via /sys/class/tty + device symlinks, reports port
//! params from stty where readable.

/// One serial port.
#[derive(Debug, Clone)]
pub struct SerialPort {
    pub dev: String,  // "/dev/ttyS0"
    pub name: String, // "ttyS0"
    pub kind: PortKind,
    pub driver: Option<String>,
    pub device_path: Option<String>, // sysfs device symlink target
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortKind {
    Uart,
    UsbSerial,
    UsbAcm,
    ArmPl011,
    Other,
}

pub fn classify(name: &str) -> PortKind {
    if name.starts_with("ttyS") {
        PortKind::Uart
    } else if name.starts_with("ttyUSB") {
        PortKind::UsbSerial
    } else if name.starts_with("ttyACM") {
        PortKind::UsbAcm
    } else if name.starts_with("ttyAMA") {
        PortKind::ArmPl011
    } else {
        PortKind::Other
    }
}

/// Enumerate serial devices in /dev.
pub fn scan() -> Vec<SerialPort> {
    let mut out = Vec::new();
    let patterns = ["ttyS*", "ttyUSB*", "ttyACM*", "ttyAMA*", "ttyXRUSB*"];
    for pat in patterns {
        for entry in glob_simple("/dev", pat) {
            let name = entry
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            // skip pseudo: ttyS* only real if in sysfs
            let sysfs = format!("/sys/class/tty/{name}");
            let driver = std::fs::read_link(format!("{sysfs}/device/driver"))
                .ok()
                .map(|p| {
                    p.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string()
                });
            let device = std::fs::read_link(sysfs)
                .ok()
                .map(|p| p.to_string_lossy().to_string());
            out.push(SerialPort {
                dev: format!("/dev/{name}"),
                name,
                kind: classify(&entry.file_name().unwrap_or_default().to_string_lossy()),
                driver,
                device_path: device,
            });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Minimal glob for /dev/tty* prefixes.
fn glob_simple(dir: &str, pat: &str) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if simple_match(pat, &n) {
                out.push(e.path());
            }
        }
    }
    out
}

fn simple_match(pat: &str, s: &str) -> bool {
    let prefix = pat.trim_end_matches('*');
    s.starts_with(prefix) && !s.contains('.') // skip .something lock files handled elsewhere
}

/// Is this tty backed by real hardware (exists in /sys/class/tty)?
pub fn is_real(name: &str) -> bool {
    std::path::Path::new(&format!("/sys/class/tty/{name}")).exists()
}

/// Read stty params for a port (baud, parity, etc.) via `stty -F`.
pub fn stty_params(dev: &str) -> Option<String> {
    let out = std::process::Command::new("stty")
        .args(["-F", dev, "-a"])
        .output()
        .ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        None
    }
}

/// UART hardware info from sysfs device (uartclk, port type).
pub fn uart_info(name: &str) -> Option<(String, String)> {
    // e.g. /sys/class/tty/ttyS0/device/uartclk? actual: device is platform device
    let base = format!("/sys/class/tty/{name}/device");
    let clk = std::fs::read_to_string(format!("{base}/uartclk"))
        .ok()
        .map(|s| s.trim().to_string());
    let devtype = std::fs::read_to_string(format!("{base}/../uevent"))
        .ok()
        .and_then(|t| {
            t.lines()
                .find(|l| l.starts_with("DRIVER="))
                .map(|l| l[7..].to_string())
        });
    clk.map(|c| (c, devtype.unwrap_or_default()))
}

/// Ports with USB devices (hot-pluggable).
pub fn usb_ports(ports: &[SerialPort]) -> Vec<&SerialPort> {
    ports
        .iter()
        .filter(|p| matches!(p.kind, PortKind::UsbSerial | PortKind::UsbAcm))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_names() {
        assert_eq!(classify("ttyS0"), PortKind::Uart);
        assert_eq!(classify("ttyUSB0"), PortKind::UsbSerial);
        assert_eq!(classify("ttyACM0"), PortKind::UsbAcm);
        assert_eq!(classify("ttyAMA0"), PortKind::ArmPl011);
    }

    #[test]
    fn match_glob() {
        assert!(simple_match("ttyS*", "ttyS0"));
        assert!(!simple_match("ttyS*", "ttyUSB0"));
    }

    #[test]
    fn scan_finds_ttyS() {
        let p = scan();
        assert!(p.iter().any(|x| x.name.starts_with("ttyS")));
    }
}
