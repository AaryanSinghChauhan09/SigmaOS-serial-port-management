#![forbid(unsafe_code)]
fn main() {
    let ports = serial_port_management::scan();
    println!("serial ports: {}", ports.len());
    for p in &ports {
        let real = serial_port_management::is_real(&p.name);
        println!(
            "{:<10} {:<10} driver={:?} sysfs={} {}",
            p.dev,
            format!("{:?}", p.kind),
            p.driver,
            real,
            if p.device_path.is_some() {
                "symlink"
            } else {
                ""
            }
        );
    }
    let usb = serial_port_management::usb_ports(&ports);
    if !usb.is_empty() {
        println!("usb-serial ports: {}", usb.len());
    }
}
