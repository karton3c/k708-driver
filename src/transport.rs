use hidapi::{HidApi, HidDevice};
use std::error::Error;
use std::io::{Error as IoError, ErrorKind};
use std::time::{Duration, Instant};

use crate::protocol::{Request, Response, REPORT_ID, REPORT_LENGTH};

const VENDOR_ID: u16 = 0x320f;
const PRODUCT_ID: u16 = 0x511b;

const INTERFACE_NUMBER: i32 = 1;
const USAGE_PAGE: u16 = 0xff1c;
const USAGE: u16 = 0x0092;

pub struct HidTransport {
    device: HidDevice,
}

impl HidTransport {
    pub fn open(api: &HidApi) -> Result<Self, Box<dyn Error>> {
        let info = api.device_list().find(|device| {
            device.vendor_id() == VENDOR_ID
                && device.product_id() == PRODUCT_ID
                && device.interface_number() == INTERFACE_NUMBER
                && device.usage_page() == USAGE_PAGE
                && device.usage() == USAGE
        });

        let info = info.ok_or_else(|| {
            IoError::new(
                ErrorKind::NotFound,
                "K708 vendor protocol interface not found",
            )
        })?;

        let device = api.open_path(info.path())?;

        Ok(Self { device })
    }

    pub fn exchange(
        &self,
        request: &Request,
        timeout: Duration,
    ) -> Result<Response, Box<dyn Error>> {
        let report = request.encode();

        let written = self.device.write(&report)?;

        if written != REPORT_LENGTH {
            return Err(IoError::new(
                ErrorKind::WriteZero,
                format!("Incomplete HID write: {written}/{REPORT_LENGTH} bytes"),
            )
            .into());
        }

        let started = Instant::now();

        loop {
            let remaining = timeout.saturating_sub(started.elapsed());

            if remaining.is_zero() {
                return Err(IoError::new(
                    ErrorKind::TimedOut,
                    "Timed out waiting for device response",
                )
                .into());
            }

            let timeout_ms = remaining.as_millis().clamp(1, i32::MAX as u128) as i32;

            let mut input = [0u8; REPORT_LENGTH];

            let length = self.device.read_timeout(&mut input, timeout_ms)?;

            if length == 0 {
                return Err(
                    IoError::new(ErrorKind::TimedOut, "No device response received").into(),
                );
            }

            // Ignore keyboard, mouse and other unrelated reports.
            // Their contents are never printed or stored.
            if input[0] != REPORT_ID {
                continue;
            }

            if length != REPORT_LENGTH {
                return Err(IoError::new(
                    ErrorKind::InvalidData,
                    format!("Unexpected protocol report length: {length}"),
                )
                .into());
            }

            let response = Response::parse(&input[..length])?;
            response.validate_for(request)?;

            return Ok(response);
        }
    }
}
