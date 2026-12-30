mod protocol;
mod transport;

use hidapi::HidApi;
use std::collections::BTreeMap;
use std::error::Error;
use std::process;

const VENDOR_ID: u16 = 0x320f;
const PRODUCT_ID: u16 = 0x511b;

struct HidNode {
    collections: Vec<(u16, u16)>,
    manufacturer: String,
    product: String,
    release_number: u16,
}

fn main() {
    let command = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "help".to_string());

    let result = match command.as_str() {
        "devices" => list_devices(),
        "info" => read_device_info(),
        "settings" => read_settings(),
        "battery" => read_battery(),
        "protocol-check" => protocol_check(),
        "help" | "--help" | "-h" => {
            print_help();
            Ok(())
        }
        _ => {
            eprintln!("Unknown command: {command}");
            print_help();
            process::exit(2);
        }
    };

    if let Err(error) = result {
        eprintln!("Error: {error}");
        process::exit(1);
    }
}

fn print_help() {
    println!("K708 - Redragon Linux Driver");
    println!();
    println!("Usage: k708 <COMMAND>");
    println!();
    println!("Commands:");
    println!("  devices    List matching HID interfaces");
    println!("  info       Read device information");
    println!("  settings   Read keyboard settings");
    println!("  battery    Read battery data");
    println!("  protocol-check    Test packet construction");
    println!("  help       Show this help message");
}

fn list_devices() -> Result<(), Box<dyn Error>> {
    let api = HidApi::new()?;

    let mut nodes: BTreeMap<(String, i32), HidNode> = BTreeMap::new();

    for device in api.device_list() {
        if device.vendor_id() != VENDOR_ID || device.product_id() != PRODUCT_ID {
            continue;
        }

        let path = device.path().to_string_lossy().into_owned();
        let key = (path, device.interface_number());

        let node = nodes.entry(key).or_insert_with(|| HidNode {
            collections: Vec::new(),
            manufacturer: device
                .manufacturer_string()
                .unwrap_or("Unknown")
                .to_string(),
            product: device.product_string().unwrap_or("Unknown").to_string(),
            release_number: device.release_number(),
        });

        let collection = (device.usage_page(), device.usage());

        if !node.collections.contains(&collection) {
            node.collections.push(collection);
        }
    }

    println!("Redragon K708 HID discovery");
    println!("Target: {VENDOR_ID:04x}:{PRODUCT_ID:04x}");
    println!();

    for (index, ((path, interface), node)) in nodes.iter().enumerate() {
        println!("HID node #{}", index + 1);
        println!("  Path: {path}");
        println!("  Interface: {interface}");
        println!("  Manufacturer: {}", node.manufacturer);
        println!("  Product: {}", node.product);
        println!("  Release: 0x{:04x}", node.release_number);
        println!("  Collections:");

        for (page, usage) in &node.collections {
            println!("    Usage page: 0x{page:04x}, usage: 0x{usage:04x}");
        }

        println!();
    }

    println!("Found {} unique HID node(s).", nodes.len());
    println!("No HID reports were read.");
    println!("No device was opened.");

    Ok(())
}

fn protocol_check() -> Result<(), Box<dyn Error>> {
    let request = protocol::Request::new(0x03, 7, 0)?;
    let report = request.encode();

    println!("Protocol self-check (no USB communication)");
    println!("Report ID: 0x{:02x}", report[0]);
    println!("Command: 0x{:02x}", request.command);
    println!("Payload size: {}", request.size);
    println!("Offset: {}", request.offset);
    println!("Checksum: 0x{:04x}", request.checksum());
    println!("Report length: {} bytes", report.len());
    println!("Packet construction successful.");

    Ok(())
}

fn read_device_info() -> Result<(), Box<dyn Error>> {
    let api = HidApi::new()?;
    let transport = transport::HidTransport::open(&api)?;

    let request = protocol::Request::new(0x03, 37, 0)?;

    println!("Reading device information...");
    println!("Command: 0x03");
    println!("Interface: 1");
    println!("Usage page: 0xff1c");
    println!("Usage: 0x0092");

    let response = transport.exchange(&request, std::time::Duration::from_millis(1500))?;

    println!();
    println!("Response received.");
    println!("Status: 0x{:02x} (not interpreted)", response.status);
    println!("Payload length: {}", response.data.len());

    println!("Payload:");

    for (index, chunk) in response.data.chunks(16).enumerate() {
        let hex = chunk
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<Vec<_>>()
            .join(" ");

        println!("{:04x}: {}", index * 16, hex);
    }

    Ok(())
}

fn read_settings() -> Result<(), Box<dyn Error>> {
    let api = HidApi::new()?;
    let transport = transport::HidTransport::open(&api)?;

    let request = protocol::Request::new(0x05, 49, 0)?;

    println!("Reading keyboard settings...");

    let response = transport.exchange(&request, std::time::Duration::from_millis(1500))?;

    println!("Response received.");
    println!("Command: 0x{:02x}", response.command);
    println!("Status: 0x{:02x}", response.status);
    println!("Response checksum: 0x{:04x}", response.checksum);
    println!("Payload length: {}", response.data.len());

    for (index, chunk) in response.data.chunks(16).enumerate() {
        let hex = chunk
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<Vec<_>>()
            .join(" ");

        println!("{:04x}: {}", index * 16, hex);
    }

    let home = std::env::var("HOME")?;
    let snapshot_path = std::path::Path::new(&home).join("k708-dump/settings-05.bin");

    match std::fs::read(&snapshot_path) {
        Ok(expected) if expected == response.data => {
            println!("Snapshot comparison: MATCH");
        }
        Ok(expected) => {
            println!("Snapshot comparison: DIFFERENT");

            let max_length = expected.len().max(response.data.len());

            for index in 0..max_length {
                let old = expected.get(index);
                let new = response.data.get(index);

                if old != new {
                    println!(
                        "Difference at offset 0x{:04x}: {:?} -> {:?}",
                        index, old, new
                    );
                }
            }
        }
        Err(error) => {
            println!("Snapshot unavailable: {error}");
        }
    }

    Ok(())
}

fn read_battery() -> Result<(), Box<dyn Error>> {
    let api = HidApi::new()?;
    let transport = transport::HidTransport::open(&api)?;

    let request = protocol::Request::new(0x1a, 6, 0)?;

    println!("Reading battery data...");

    let response = transport.exchange(&request, std::time::Duration::from_millis(1500))?;

    println!("Response received.");
    println!("Status: 0x{:02x}", response.status);
    println!("Response checksum: 0x{:04x}", response.checksum);
    println!("Raw payload:");

    for (index, byte) in response.data.iter().enumerate() {
        println!("  [{index}] = 0x{byte:02x} ({byte})");
    }

    let path = std::path::Path::new(&std::env::var("HOME")?).join("k708-dump/battery-1a.bin");

    match std::fs::read(path) {
        Ok(expected) if expected == response.data => {
            println!("Snapshot comparison: MATCH");
        }
        Ok(_) => println!("Snapshot comparison: DIFFERENT"),
        Err(error) => println!("Snapshot unavailable: {error}"),
    }

    Ok(())
}
