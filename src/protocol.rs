use std::error::Error;
use std::fmt;

pub const REPORT_ID: u8 = 0x04;
pub const REPORT_LENGTH: usize = 64;
pub const HEADER_LENGTH: usize = 8;
pub const MAX_PAYLOAD: usize = REPORT_LENGTH - HEADER_LENGTH;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    command: u8,
    size: u8,
    offset: u16,
}

impl Request {
    pub fn new(command: u8, size: usize, offset: u16) -> Result<Self, ProtocolError> {
        if size > MAX_PAYLOAD {
            return Err(ProtocolError::PayloadTooLarge(size));
        }

        Ok(Self {
            command,
            size: size as u8,
            offset,
        })
    }

    pub fn command(&self) -> u8 {
        self.command
    }

    pub fn size(&self) -> u8 {
        self.size
    }

    pub fn offset(&self) -> u16 {
        self.offset
    }

    pub fn encode(&self) -> [u8; REPORT_LENGTH] {
        let mut report = [0u8; REPORT_LENGTH];

        report[0] = REPORT_ID;
        report[3] = self.command;
        report[4] = self.size;
        report[5] = self.offset as u8;
        report[6] = (self.offset >> 8) as u8;

        let checksum: u16 = report[3..].iter().map(|&byte| u16::from(byte)).sum();

        report[1..3].copy_from_slice(&checksum.to_le_bytes());

        report
    }

    pub fn checksum(&self) -> u16 {
        let report = self.encode();
        u16::from_le_bytes([report[1], report[2]])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub checksum: u16,
    pub command: u8,
    pub size: u8,
    pub offset: u16,
    pub status: u8,
    pub data: Vec<u8>,
}

impl Response {
    pub fn parse(report: &[u8]) -> Result<Self, ProtocolError> {
        if report.len() != REPORT_LENGTH {
            return Err(ProtocolError::InvalidLength(report.len()));
        }

        if report[0] != REPORT_ID {
            return Err(ProtocolError::UnexpectedReportId(report[0]));
        }

        let size = report[4] as usize;

        if size > MAX_PAYLOAD {
            return Err(ProtocolError::PayloadTooLarge(size));
        }

        let checksum = u16::from_le_bytes([report[1], report[2]]);
        let offset = u16::from_le_bytes([report[5], report[6]]);

        Ok(Self {
            checksum,
            command: report[3],
            size: report[4],
            offset,
            status: report[7],
            data: report[HEADER_LENGTH..HEADER_LENGTH + size].to_vec(),
        })
    }

    pub fn validate_for(&self, request: &Request) -> Result<(), ProtocolError> {
        if self.command != request.command {
            return Err(ProtocolError::CommandMismatch {
                expected: request.command,
                actual: self.command,
            });
        }

        if self.size != request.size {
            return Err(ProtocolError::SizeMismatch {
                expected: request.size,
                actual: self.size,
            });
        }

        if self.offset != request.offset {
            return Err(ProtocolError::OffsetMismatch {
                expected: request.offset,
                actual: self.offset,
            });
        }

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolError {
    InvalidLength(usize),
    UnexpectedReportId(u8),
    PayloadTooLarge(usize),
    CommandMismatch { expected: u8, actual: u8 },
    SizeMismatch { expected: u8, actual: u8 },
    OffsetMismatch { expected: u16, actual: u16 },
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength(length) => write!(f, "Invalid report length: {length}"),
            Self::UnexpectedReportId(id) => write!(f, "Unexpected report ID: 0x{id:02x}"),
            Self::PayloadTooLarge(size) => write!(f, "Payload exceeds maximum size: {size}"),
            Self::CommandMismatch { expected, actual } => write!(
                f,
                "Command mismatch: expected 0x{expected:02x}, got 0x{actual:02x}"
            ),
            Self::SizeMismatch { expected, actual } => {
                write!(f, "Size mismatch: expected {expected}, got {actual}")
            }
            Self::OffsetMismatch { expected, actual } => {
                write!(f, "Offset mismatch: expected {expected}, got {actual}")
            }
        }
    }
}

impl Error for ProtocolError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_device_info_request() {
        let request = Request::new(0x03, 7, 0).unwrap();
        let report = request.encode();

        assert_eq!(report.len(), 64);
        assert_eq!(report[0], 0x04);
        assert_eq!(&report[1..3], &[0x0a, 0x00]);
        assert_eq!(&report[3..8], &[0x03, 0x07, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn parses_known_device_info_response() {
        let request = Request::new(0x03, 7, 0).unwrap();

        let captured = [
            0x04, 0x0a, 0x00, 0x03, 0x07, 0x00, 0x00, 0x00, 0xaa, 0x55, 0x00, 0x00, 0x03, 0x80,
            0x18,
        ];

        let mut report = [0u8; REPORT_LENGTH];
        report[..captured.len()].copy_from_slice(&captured);

        let response = Response::parse(&report).unwrap();

        assert_eq!(response.command, 0x03);
        assert_eq!(response.status, 0x00);
        assert_eq!(response.data, [0xaa, 0x55, 0x00, 0x00, 0x03, 0x80, 0x18]);

        response.validate_for(&request).unwrap();
    }

    #[test]
    fn rejects_wrong_report_id() {
        let mut report = [0u8; REPORT_LENGTH];
        report[0] = 0x01;

        assert_eq!(
            Response::parse(&report),
            Err(ProtocolError::UnexpectedReportId(0x01))
        );
    }

    #[test]
    fn rejects_oversized_payload() {
        assert_eq!(
            Request::new(0x03, 57, 0),
            Err(ProtocolError::PayloadTooLarge(57))
        );
    }

    #[test]
    fn rejects_short_reports() {
        assert_eq!(
            Response::parse(&[0x04; 15]),
            Err(ProtocolError::InvalidLength(15))
        );
    }
    // Test helper. Response checksum validation is not implemented yet.
    fn make_response_report(
        command: u8,
        size: u8,
        offset: u16,
        payload: &[u8],
    ) -> [u8; REPORT_LENGTH] {
        assert_eq!(usize::from(size), payload.len());
        assert!(payload.len() <= MAX_PAYLOAD);

        let mut report = [0u8; REPORT_LENGTH];
        report[0] = REPORT_ID;
        report[3] = command;
        report[4] = size;
        report[5..7].copy_from_slice(&offset.to_le_bytes());
        report[8..8 + payload.len()].copy_from_slice(payload);
        report
    }

    #[test]
    fn rejects_response_with_wrong_command() {
        let request = Request::new(0x03, 7, 0).unwrap();
        let report = make_response_report(0x05, 7, 0, &[0; 7]);
        let response = Response::parse(&report).unwrap();

        assert_eq!(
            response.validate_for(&request),
            Err(ProtocolError::CommandMismatch {
                expected: 0x03,
                actual: 0x05,
            })
        );
    }

    #[test]
    fn rejects_response_with_wrong_size() {
        let request = Request::new(0x03, 7, 0).unwrap();
        let report = make_response_report(0x03, 6, 0, &[0; 6]);
        let response = Response::parse(&report).unwrap();

        assert_eq!(
            response.validate_for(&request),
            Err(ProtocolError::SizeMismatch {
                expected: 7,
                actual: 6,
            })
        );
    }

    #[test]
    fn rejects_response_with_wrong_offset() {
        let request = Request::new(0x03, 7, 0).unwrap();
        let report = make_response_report(0x03, 7, 1, &[0; 7]);
        let response = Response::parse(&report).unwrap();

        assert_eq!(
            response.validate_for(&request),
            Err(ProtocolError::OffsetMismatch {
                expected: 0,
                actual: 1,
            })
        );
    }

    #[test]
    fn parses_maximum_payload() {
        let payload = (0..MAX_PAYLOAD)
            .map(|index| index as u8)
            .collect::<Vec<_>>();
        let report = make_response_report(0x03, MAX_PAYLOAD as u8, 0, &payload);

        let response = Response::parse(&report).unwrap();

        assert_eq!(response.data.len(), MAX_PAYLOAD);
        assert_eq!(response.data, payload);
    }

    #[test]
    fn rejects_reports_with_lengths_63_and_65() {
        for length in [63, 65] {
            let mut report = vec![0u8; length];
            report[0] = REPORT_ID;

            assert_eq!(
                Response::parse(&report),
                Err(ProtocolError::InvalidLength(length))
            );
        }
    }

    #[test]
    fn rejects_response_with_oversized_declared_payload() {
        let mut report = [0u8; REPORT_LENGTH];
        report[0] = REPORT_ID;
        report[4] = (MAX_PAYLOAD + 1) as u8;

        assert_eq!(
            Response::parse(&report),
            Err(ProtocolError::PayloadTooLarge(MAX_PAYLOAD + 1))
        );
    }
}
