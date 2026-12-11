pub const FLASH_SIZE: usize = 256 * 1024; // 256 kb
pub const BOOTLOADER_SIZE: usize = 128 * 1024; // 128 kb
pub const IMAGE_SLOT_SIZE: usize = 1024; // 1kb
pub const NUM_IMAGE_SLOTS: usize = 8; // number of images 

pub fn slot_address(slot: usize) -> Option<usize> {
    if slot < NUM_IMAGE_SLOTS {
        Some(0x00024400 + (slot * IMAGE_SLOT_SIZE))
    } else {
        None
    }
}

pub fn metadata_address(slot: usize) -> Option<usize> {
    if slot < NUM_IMAGE_SLOTS {
        Some(0x00020400 + (slot * 1024)) // every slot gets 1kb metadata cause why not  
    } else {
        None
    }
}
