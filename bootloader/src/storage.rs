use crate::{memory::IMAGE_SLOT_SIZE, protocol::Status};
use mspm0l2228_hal::flash::Flash;

use crate::memory::slot_address;

pub fn erase_image(flash: &Flash, slot: usize) -> Result<(), Status> {
    let out = slot_address(slot);
    match out {
        Some(addr) => {
            let addr = addr as u32;
            match flash.simple_erase_page(&addr) {
                Ok(()) => Ok(()),
                Err(_) => Err(Status::FlashError),
            }
        }
        None => Err(Status::InvalidSlot),
    }
}

pub fn read_image(flash: &Flash, slot: usize, buf: &mut [u8]) -> Result<(), Status> {
    if buf.len() > IMAGE_SLOT_SIZE {
        return Err(Status::InvalidSize);
    }

    let out = slot_address(slot);

    match out {
        Some(addr) => {
            let addr = addr as u32;
            flash.simple_read(addr, buf);
            Ok(())
        }

        None => Err(Status::InvalidSlot),
    }
}

pub fn write_image(flash: &Flash, slot: usize, buf: &[u32]) -> Result<(), Status> {
    if buf.is_empty() || buf.len() > IMAGE_SLOT_SIZE / 4 || buf.len() % 2 == 1 {
        return Err(Status::InvalidSize);
    }

    let out = slot_address(slot);

    match out {
        Some(addr) => {
            let addr = addr as u32;
            match flash.simple_write(&addr, buf) {
                Ok(()) => Ok(()),
                Err(_) => Err(Status::FlashError),
            }
        }
        None => Err(Status::InvalidSlot),
    }
}
