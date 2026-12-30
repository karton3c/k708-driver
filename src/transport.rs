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

            if let Some(response) = parse_protocol_report(&input[..length], request)? {
                return Ok(response);
            }
        }
    }
}

fn parse_protocol_report(
    report: &[u8],
    request: &Request,
) -> Result<Option<Response>, Box<dyn Error>> {
    if report.first() != Some(&REPORT_ID) {
        return Ok(None);
    }

    if report.len() != REPORT_LENGTH {
        return Err(IoError::new(
            ErrorKind::InvalidData,
            format!("Unexpected protocol report length: {}", report.len()),
        )
        .into());
    }

    let response = Response::parse(report)?;
    response.validate_for(request)?;

    Ok(Some(response))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_reports_with_other_report_ids() {
        let request = Request::new(0x03, 1, 0).unwrap();
        let unrelated_report = [0x01, 0x02, 0x03];

        assert!(parse_protocol_report(&unrelated_report, &request)
            .unwrap()
            .is_none());
    }

    #[test]
    fn parses_matching_protocol_report() {
        let request = Request::new(0x03, 1, 0).unwrap();
        let mut report = [0u8; REPORT_LENGTH];
        report[0] = REPORT_ID;
        report[3] = 0x03;
        report[4] = 1;
        report[8] = 0x5a;

        let response = parse_protocol_report(&report, &request).unwrap().unwrap();

        assert_eq!(response.command, 0x03);
        assert_eq!(response.data, [0x5a]);
    }

    #[test]
    fn rejects_short_protocol_reports() {
        let request = Request::new(0x03, 1, 0).unwrap();
        let report = [REPORT_ID; 8];

        let error = parse_protocol_report(&report, &request).unwrap_err();

        assert_eq!(
            error.downcast_ref::<IoError>().map(IoError::kind),
            Some(ErrorKind::InvalidData)
        );
    }
}
