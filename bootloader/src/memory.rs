pub const FLASH_SIZE: usize = 256 * 1024; // 256 kb
pub const BOOTLOADER_SIZE: usize = 128 * 1024; // 128 kb
pub const IMAGE_SLOT_SIZE: usize = 1024; // 1kb
pub const NUM_IMAGE_SLOTS: usize = 8; // number of images 

pub const EXECUTION_ADDRESS: usize = 0x00020000;
pub const EXECUTION_SIZE: usize = 1024;

pub const DOWNLOAD_ADDRESS: usize = 0x00026400;
pub const DOWNLOAD_SIZE: usize = 2048;
pub const APP_RAM_ADDRESS: usize = 0x20200000;
pub const APP_RAM_SIZE: usize = 16 * 1024;
pub const APP_STACK_TOP: usize = APP_RAM_ADDRESS + APP_RAM_SIZE;
pub const BOOT_STATE_ADDRESS: usize = 0x26C00;
pub const BOOT_STATE_SIZE: usize = 1024;
pub const BOOT_STATE_MAGIC: u32 = 0xB00757A7;



// Bootloader           0x00000000       0x00020000         128 KiB
// Execution Region     0x00020000       0x00020400           1 KiB
// Metadata Region      0x00020400       0x00024400          16 KiB
// Image Slots          0x00024400       0x00026400           8 KiB
// Download Region      0x00026400       0x00026800           2 KiB
// Reserved Region      0x00026800       0x00040000         101 KiB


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
