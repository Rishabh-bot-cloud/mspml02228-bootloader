use mspm0l2228_hal::flash::Flash;
use crate::memory::{APP_STACK_TOP,EXECUTION_ADDRESS, IMAGE_SLOT_SIZE, NUM_IMAGE_SLOTS};
use crate::metadata::{self, ImageMetadata, read_metadata};
use crate::storage::{read_image, write_image};
use crate::upload::validate_metadata;
use crate::crypto::{verify_signature, verify_image_hash};
use crate::protocol::Status;
use core::arch::asm;



pub fn verify_stored_image(flash: &Flash, slot: usize) -> Result<ImageMetadata, Status> {
    if slot >= NUM_IMAGE_SLOTS {
        return Err(Status::InvalidSlot);
    }

    let md = match read_metadata(flash, slot) {
        Ok(metadata) => metadata,
        Err(err) => return Err(err),
    };

    match validate_metadata(&md) {
        Ok(()) => {
            match verify_signature(&md) {
                Ok(()) => (),
                Err(err3) => return Err(err3),
            }
        }
        Err(err2) => return Err(err2),
    }

    let mut image = [0xFFu8; IMAGE_SLOT_SIZE];

    match read_image(flash, slot, &mut image) {
        Ok(()) => (),
        Err(err) => return Err(err),
    }

    match verify_image_hash(&image[..md.length as usize], &md) {
        Ok(()) => Ok(md),
        Err(err4) => Err(err4),
    }
}


pub fn prepare_execution(flash: &Flash, slot: usize) -> Result<ImageMetadata, Status> {
    let md = verify_stored_image(flash, slot)?;

    let mut image = [0xFFu8; IMAGE_SLOT_SIZE];
    read_image(flash, slot, &mut image)?;

    image[md.length as usize..].fill(0xFF);

    let mut words = [0u32; IMAGE_SLOT_SIZE / 4];

    for i in 0..words.len() {
        words[i] = u32::from_le_bytes(
            image[i * 4..(i + 1) * 4].try_into().unwrap()
        );
    }

    match flash.simple_erase_page(&(EXECUTION_ADDRESS as u32)) {
        Ok(()) => (),
        Err(_) => return Err(Status::FlashError),
    }

    match flash.simple_write(&(EXECUTION_ADDRESS as u32), &words) {
        Ok(()) => (),
        Err(_) => return Err(Status::FlashError),
    }

    flash.simple_read(EXECUTION_ADDRESS as u32, &mut image);

    verify_image_hash(&image[..md.length as usize], &md)?;

    Ok(md)
}



core::arch::global_asm!(
    ".section .text.SVCall, \"ax\"",
    ".global SVCall",
    ".thumb_func",
    "SVCall:",

    "mov r2, lr",
    "ldr r3, =0xFFFFFFF9",
    "cmp r2, r3",
    "bne .Lsvc_ignore",

    "ldr r0, [sp, #0]",
    "ldr r1, [sp, #4]",

    "subs r0, r0, #32",
    "movs r2, #0",

    "str r2, [r0, #0]",
    "str r2, [r0, #4]",
    "str r2, [r0, #8]",
    "str r2, [r0, #12]",
    "str r2, [r0, #16]",
    "str r2, [r0, #20]",
    "str r1, [r0, #24]",

    "movs r3, #1",
    "lsls r3, r3, #24",
    "str r3, [r0, #28]",

    "mov r4, r2",
    "mov r5, r2",
    "mov r6, r2",
    "mov r7, r2",
    "mov r8, r2",
    "mov r9, r2",
    "mov r10, r2",
    "mov r11, r2",

    "msr PSP, r0",

    "movs r0, #1",
    "msr CONTROL, r0",
    "isb",

    "ldr r0, =0xFFFFFFFD",
    "bx r0",

    ".Lsvc_ignore:",
    "bx lr",

    ".ltorg",
);

pub unsafe fn jump_to_image(entry_point: u32) -> ! {
    unsafe {
        core::arch::asm!(
            "cpsie i",
            "svc 0",
            in("r0") APP_STACK_TOP as u32,
            in("r1") entry_point & !1u32,
            options(noreturn)
        );
    }
}

pub fn verify_execution_image(flash: &Flash, slot: usize) -> Result<ImageMetadata, Status> {
    let md = read_metadata(flash, slot)?;
    validate_metadata(&md)?;
    verify_signature(&md)?;

    let mut image = [0u8; IMAGE_SLOT_SIZE];
    flash.simple_read(EXECUTION_ADDRESS as u32, &mut image);

    verify_image_hash(&image[..md.length as usize], &md)?;
    Ok(md)
}
