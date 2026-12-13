use mspm0l2228_hal::flash::Flash;
use crate::memory::{BOOT_STATE_ADDRESS, BOOT_STATE_MAGIC, NUM_IMAGE_SLOTS};
use crate::protocol::Status;

pub fn write_boot_state(flash: &Flash, slot: usize) -> Result<(), Status> {
    if slot >= NUM_IMAGE_SLOTS {
        return Err(Status::InvalidSlot);
    }

    let addr = BOOT_STATE_ADDRESS as u32;
    let words = [BOOT_STATE_MAGIC, slot as u32];

    match flash.simple_erase_page(&addr) {
        Ok(()) => (),
        Err(_) => return Err(Status::FlashError),
    }

    match flash.simple_write(&addr, &words) {
        Ok(()) => Ok(()),
        Err(_) => Err(Status::FlashError),
    }
}

pub fn read_boot_state(flash: &Flash) -> Option<usize> {
    let mut buf = [0u8; 8];

    flash.simple_read(BOOT_STATE_ADDRESS as u32, &mut buf);

    let magic = u32::from_le_bytes(buf[0..4].try_into().unwrap());
    let slot = u32::from_le_bytes(buf[4..8].try_into().unwrap()) as usize;

    if magic != BOOT_STATE_MAGIC || slot >= NUM_IMAGE_SLOTS {
        return None;
    }

    Some(slot)
}
