
use crate::memory::{NUM_IMAGE_SLOTS, metadata_address};
use crate::protocol::Status;
use mspm0l2228_hal::flash::Flash;

pub const METADATA_MAGIC: u32 = 0xdeadc0de;
pub const METADATA_RECORD_SIZE: usize = 120;

pub struct ImageMetadata {
    pub magic: u32,
    pub slot: u32,
    pub version: u32,
    pub length: u64,
    pub entry_point: u32,
    pub hash: [u8; 32],
    pub signature: [u8; 64],
}

impl ImageMetadata {
    pub fn to_bytes(&self) -> [u8; METADATA_RECORD_SIZE] {
        let mut result = [0u8; METADATA_RECORD_SIZE];

        result[0..4].copy_from_slice(&self.magic.to_le_bytes());
        result[4..8].copy_from_slice(&self.slot.to_le_bytes());
        result[8..12].copy_from_slice(&self.version.to_le_bytes());
        result[12..20].copy_from_slice(&self.length.to_le_bytes());
        result[20..24].copy_from_slice(&self.entry_point.to_le_bytes());
        result[24..56].copy_from_slice(&self.hash);
        result[56..120].copy_from_slice(&self.signature);

        result
    }

    pub fn from_bytes(buf: &[u8; METADATA_RECORD_SIZE]) -> Self {
        Self {
            magic: u32::from_le_bytes(buf[0..4].try_into().unwrap()),
            slot: u32::from_le_bytes(buf[4..8].try_into().unwrap()),
            version: u32::from_le_bytes(buf[8..12].try_into().unwrap()),
            length: u64::from_le_bytes(buf[12..20].try_into().unwrap()),
            entry_point: u32::from_le_bytes(buf[20..24].try_into().unwrap()),
            hash: buf[24..56].try_into().unwrap(),
            signature: buf[56..120].try_into().unwrap(),
        }
    }
}

pub fn read_metadata(flash: &Flash, slot: usize) -> Result<ImageMetadata, Status> {
    let mut buf = [0u8; METADATA_RECORD_SIZE];

    let out = metadata_address(slot);

    match out {
        Some(addr) => {
            flash.simple_read(addr as u32, &mut buf);
            let metadata = ImageMetadata::from_bytes(&buf);
            if metadata.magic == METADATA_MAGIC {
                return Ok(metadata);
            } else {
                return Err(Status::InvalidMetadata);
            }
        }
        None => Err(Status::InvalidSlot),
    }
}

pub fn write_metadata(flash: &Flash, slot: usize, metadata: &ImageMetadata) -> Result<(), Status> {
    if metadata.magic != METADATA_MAGIC || metadata.slot != (slot as u32) {
        return Err(Status::InvalidMetadata);
    }
    let out = metadata_address(slot);

    match out {
        Some(addr) => {
            let addr = addr as u32;
            let bytes = metadata.to_bytes();
            let mut words = [0u32; METADATA_RECORD_SIZE / 4];

            for i in 0..words.len() {
                words[i] = u32::from_le_bytes(bytes[i * 4..(i + 1) * 4].try_into().unwrap());
            }

            match flash.simple_erase_page(&addr) {
                Ok(()) => {
                    match flash.simple_write(&addr, &words){
                        Ok(()) => Ok(()),
                        Err(_) => Err(Status::FlashError),
                    }
                }
                 Err(_) => Err(Status::FlashError),
            }
        }

        None => Err(Status::InvalidSlot),
    }
}

pub fn list_images(flash: &Flash) -> u8 {
    // msb ..... lsb , lsb corresponds to the 0th slot and msb to the 7th slot

    let mut b_map = 0;

    for i in 0..NUM_IMAGE_SLOTS{
        let out = read_metadata(flash, i);
        match out{
            Ok(_) => b_map += 2_u8.pow(i as u32),
            Err(_) => continue, 
        }
    }
    b_map
}
