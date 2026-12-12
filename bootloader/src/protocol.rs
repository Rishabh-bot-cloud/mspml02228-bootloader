#[repr(u8)]
pub enum Command {
    ListImages = 0x01,
    UploadImage = 0x02,
    ExecuteImage = 0x03,
}

#[repr(u8)]
pub enum Status {
    Ack = 0x00,
    InvalidCommand = 0xFF,
    InvalidSlot = 0xFE,
    FlashError = 0xFD,
    InvalidSize = 0xFC,
    InvalidMetadata = 0xFB,
    InvalidEntryPoint = 0xFA,
    InvalidHash = 0xF9,
    InvalidSignature = 0xF8,
    RollbackDetected = 0xF7,
}

impl TryFrom<u8> for Command {
    type Error = Status;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::ListImages),
            2 => Ok(Self::UploadImage),
            3 => Ok(Self::ExecuteImage),
            _ => Err(Status::InvalidCommand),
        }
    }
}
