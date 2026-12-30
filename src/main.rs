pub mod image_pipeline;
pub mod keymap;
pub mod led_map;
mod protocol;
pub mod rgb565;
pub mod screen_protocol;
pub mod screen_transfer;
mod transport;

use hidapi::HidApi;
use std::collections::BTreeMap;
use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;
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
        "image-convert" => image_convert(&std::env::args_os().skip(2).collect::<Vec<_>>()),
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
    println!("  image-convert <INPUT> <OUTPUT.rgb565> (--fit|--fill)");
    println!("  help       Show this help message");
}

struct ImageConvertArgs {
    input: PathBuf,
    output: PathBuf,
    mode: image_pipeline::ResizeMode,
}

fn parse_image_convert_args(args: &[OsString]) -> Result<ImageConvertArgs, io::Error> {
    if args.len() != 3 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Usage: k708 image-convert <INPUT> <OUTPUT.rgb565> (--fit|--fill)",
        ));
    }

    for (index, label) in [(0, "input"), (1, "output")] {
        if args[index].to_string_lossy().starts_with("--") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "Unexpected option in {label} path: {}",
                    args[index].to_string_lossy()
                ),
            ));
        }
    }

    let mode = match args[2].to_str() {
        Some("--fit") => image_pipeline::ResizeMode::Fit,
        Some("--fill") => image_pipeline::ResizeMode::Fill,
        Some(value) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Invalid resize mode or option: {value}; expected --fit or --fill"),
            ));
        }
        None => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Resize mode must be --fit or --fill",
            ));
        }
    };

    Ok(ImageConvertArgs {
        input: PathBuf::from(&args[0]),
        output: PathBuf::from(&args[1]),
        mode,
    })
}

fn image_convert(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    let args = parse_image_convert_args(args)?;
    let image = image_pipeline::load_and_resize(&args.input, args.mode)?;
    let pixels =
        rgb565::rgba_to_rgb565_be(image.rgba8(), rgb565::SCREEN_WIDTH, rgb565::SCREEN_HEIGHT)?;

    if pixels.len() != rgb565::SCREEN_PIXEL_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "Unexpected RGB565 output length: expected {} bytes, got {}",
                rgb565::SCREEN_PIXEL_BYTES,
                pixels.len()
            ),
        )
        .into());
    }

    write_new_output(&args.output, &pixels)?;
    println!(
        "Wrote {} RGB565 big-endian pixel bytes to {}",
        pixels.len(),
        args.output.display()
    );

    Ok(())
}

fn write_new_output(path: &std::path::Path, bytes: &[u8]) -> Result<(), io::Error> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;

    let write_result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);

    if let Err(write_error) = write_result {
        return match fs::remove_file(path) {
            Ok(()) => Err(write_error),
            Err(cleanup_error) => Err(io::Error::other(format!(
                "{write_error}; failed to remove partial output {}: {cleanup_error}",
                path.display()
            ))),
        };
    }

    Ok(())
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
    println!("Command: 0x{:02x}", request.command());
    println!("Payload size: {}", request.size());
    println!("Offset: {}", request.offset());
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

    compare_snapshot(&response.data, "settings-05.bin");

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
    compare_snapshot(&response.data, "battery-1a.bin");

    Ok(())
}

fn compare_snapshot(payload: &[u8], filename: &str) {
    let Some(home) = std::env::var_os("HOME") else {
        println!("Snapshot unavailable: HOME is not set");
        return;
    };

    let path = std::path::Path::new(&home).join("k708-dump").join(filename);

    match std::fs::read(path) {
        Ok(expected) if expected == payload => println!("Snapshot comparison: MATCH"),
        Ok(_) => println!("Snapshot comparison: DIFFERENT"),
        Err(error) => println!("Snapshot unavailable: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, Rgba, RgbaImage};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("k708-image-convert-{}-{id}", process::id()));
            fs::create_dir(&path).expect("create temporary test directory");
            Self(path)
        }

        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn args(input: &str, output: &str, mode: &str) -> Vec<OsString> {
        [input, output, mode].map(OsString::from).to_vec()
    }

    fn create_png(path: &std::path::Path, color: [u8; 4]) {
        RgbaImage::from_pixel(
            rgb565::SCREEN_WIDTH as u32,
            rgb565::SCREEN_HEIGHT as u32,
            Rgba(color),
        )
        .save_with_format(path, ImageFormat::Png)
        .expect("write PNG test image");
    }

    #[test]
    fn parses_fit_and_fill_modes_and_paths_with_spaces() {
        let fit =
            parse_image_convert_args(&args("input image.png", "output image.rgb565", "--fit"))
                .unwrap();
        assert_eq!(fit.input, PathBuf::from("input image.png"));
        assert_eq!(fit.output, PathBuf::from("output image.rgb565"));
        assert_eq!(fit.mode, image_pipeline::ResizeMode::Fit);

        let fill = parse_image_convert_args(&args("input.jpg", "output.rgb565", "--fill")).unwrap();
        assert_eq!(fill.mode, image_pipeline::ResizeMode::Fill);
    }

    #[test]
    fn rejects_missing_extra_and_unknown_arguments() {
        for values in [
            vec![],
            vec![OsString::from("input.png")],
            vec![OsString::from("input.png"), OsString::from("output.rgb565")],
            args("input.png", "output.rgb565", "--unknown"),
            args("--unknown", "output.rgb565", "--fit"),
            vec![
                OsString::from("input.png"),
                OsString::from("output.rgb565"),
                OsString::from("--fit"),
                OsString::from("extra"),
            ],
        ] {
            assert!(parse_image_convert_args(&values).is_err());
        }
    }

    #[test]
    fn writes_exact_rgb565_pixels_from_image_pipeline() {
        let temp = TempDir::new();
        let input = temp.path().join("source image.png");
        let output = temp.path().join("converted image.rgb565");
        create_png(&input, [255, 0, 0, 255]);

        image_convert(&args(
            input.to_str().unwrap(),
            output.to_str().unwrap(),
            "--fit",
        ))
        .unwrap();

        let bytes = fs::read(output).unwrap();
        assert_eq!(bytes.len(), rgb565::SCREEN_PIXEL_BYTES);
        let rgba = [255, 0, 0, 255].repeat(rgb565::SCREEN_WIDTH * rgb565::SCREEN_HEIGHT);
        let expected =
            rgb565::rgba_to_rgb565_be(&rgba, rgb565::SCREEN_WIDTH, rgb565::SCREEN_HEIGHT).unwrap();
        assert_eq!(bytes, expected);
    }

    #[test]
    fn does_not_overwrite_existing_output() {
        let temp = TempDir::new();
        let input = temp.path().join("source.png");
        let output = temp.path().join("existing.rgb565");
        create_png(&input, [0, 0, 255, 255]);
        fs::write(&output, b"preserve this").unwrap();

        let error = image_convert(&args(
            input.to_str().unwrap(),
            output.to_str().unwrap(),
            "--fill",
        ))
        .unwrap_err();

        assert_eq!(
            error.downcast_ref::<io::Error>().map(io::Error::kind),
            Some(io::ErrorKind::AlreadyExists)
        );
        assert_eq!(fs::read(output).unwrap(), b"preserve this");
    }
}
