use mspm0l2228_hal::uart::UartWrite;
use mspm0l2228_hal::{uart::UartRead, flash::Flash};
use crate::memory::{NUM_IMAGE_SLOTS, IMAGE_SLOT_SIZE, EXECUTION_ADDRESS, DOWNLOAD_ADDRESS, metadata_address};
use crate::metadata::{self, ImageMetadata, METADATA_MAGIC, METADATA_RECORD_SIZE, read_metadata, write_metadata};
use crate::protocol::Status;
use crate::storage::{erase_image, write_image};
use crate::crypto::{verify_image_hash, verify_signature};




pub fn receive_metadata(uart: &impl UartRead) -> ImageMetadata{

    let mut buf = [0u8; METADATA_RECORD_SIZE];
    
    for i in 0..METADATA_RECORD_SIZE{
        buf[i] = uart.read_byte_blocking();use crate::crypto::{verify_image_hash, verify_signature};
    }
    
    ImageMetadata::from_bytes(&buf) 
}

pub fn validate_metadata(metadata: &ImageMetadata) -> Result<(), Status> {
    if metadata.magic != METADATA_MAGIC {
        return Err(Status::InvalidMetadata);
    }

    else if metadata.slot >= NUM_IMAGE_SLOTS as u32 {
        return Err(Status::InvalidSlot);
    }

    else if metadata.length == 0 || metadata.length > IMAGE_SLOT_SIZE as u64 {
        return Err(Status::InvalidSize);
    }

    else if metadata.entry_point < EXECUTION_ADDRESS as u32
        || metadata.entry_point as u64 + 2 > EXECUTION_ADDRESS as u64 + metadata.length
        || metadata.entry_point % 2 != 0
    {
        return Err(Status::InvalidEntryPoint);
    }

    else {
        return Ok(());
    }
}

pub fn receive_image(uart: &impl UartRead, length: usize, buf: &mut [u8; IMAGE_SLOT_SIZE]) -> Result<(), Status>{
    
    if length == 0 || length > IMAGE_SLOT_SIZE{
        return Err(Status::InvalidSize);
    }

    for i in 0..length{
        buf[i] = uart.read_byte_blocking();
    }
    
    Ok(())

}

pub fn stage_image_n_metadata(flash: &Flash, metadata: &ImageMetadata, image: &[u8; IMAGE_SLOT_SIZE]) -> Result<(), Status> {

    validate_metadata(metadata)?;

    let length = metadata.length as usize;
    let m_bytes = metadata.to_bytes();

    let mut buf = [0xFFu8; METADATA_RECORD_SIZE + IMAGE_SLOT_SIZE];

    buf[..METADATA_RECORD_SIZE].copy_from_slice(&m_bytes);

    buf[METADATA_RECORD_SIZE..METADATA_RECORD_SIZE + length].copy_from_slice(&image[..length]);

    let padded_length = (METADATA_RECORD_SIZE + length + 7) & !7;

    let mut words = [0u32; (METADATA_RECORD_SIZE + IMAGE_SLOT_SIZE) / 4];

    for i in 0..padded_length / 4 {
        words[i] = u32::from_le_bytes(
            buf[i * 4..(i + 1) * 4].try_into().unwrap()
        );
    }

    match flash.simple_erase_page(&(DOWNLOAD_ADDRESS as u32)) {
        Ok(()) => {
            match flash.simple_erase_page(&((DOWNLOAD_ADDRESS + 1024) as u32)) {
                Ok(()) => {
                    match flash.simple_write(&(DOWNLOAD_ADDRESS as u32), &words[..padded_length / 4],
                    ) {
                        Ok(()) => Ok(()),
                        Err(_) => Err(Status::FlashError),
                    }
                }
                Err(_) => Err(Status::FlashError),
            }
        }
        Err(_) => Err(Status::FlashError),
    }
}


pub fn commit_staged_image(flash: &Flash) -> Result<(), Status> {

    let mut buf = [0xFFu8; METADATA_RECORD_SIZE + IMAGE_SLOT_SIZE];

    flash.simple_read(DOWNLOAD_ADDRESS as u32, &mut buf);

    let metadata = ImageMetadata::from_bytes(buf[..METADATA_RECORD_SIZE].try_into().unwrap());

    match validate_metadata(&metadata) {
        Ok(()) => (),
        Err(error) => return Err(error),
    }

    let length = metadata.length as usize;
    let padded_length = (length + 7) & !7;

    let image_slice = &buf[METADATA_RECORD_SIZE..METADATA_RECORD_SIZE + length];
    
    match verify_signature(&metadata) {
        Ok(()) => (),
        Err(err) => return Err(err),
    }

    match verify_image_hash(image_slice, &metadata){
        Ok(()) => (),
        Err(err2) => return Err(err2),
    }

    match check_rollback(flash, &metadata) {
        Ok(()) => (),
        Err(err3) => return Err(err3),
    }


    let mut words = [0u32; IMAGE_SLOT_SIZE / 4];

    for i in 0..padded_length / 4 {
        words[i] = u32::from_le_bytes(buf[METADATA_RECORD_SIZE + i*4..METADATA_RECORD_SIZE + (i + 1)*4].try_into().unwrap());
    }


    match erase_image(flash, metadata.slot as usize) {
        Ok(()) => {
            match write_image(flash, metadata.slot as usize, &words[..padded_length / 4]) {
                Ok(()) => {
                    match write_metadata(flash, metadata.slot as usize, &metadata) {
                        Ok(()) => Ok(()),
                        Err(error) => Err(error),
                    }
                }
                Err(error) => Err(error),
            }
        }
        Err(error) => Err(error),
    }
}

pub fn check_rollback(flash: &Flash, metadata: &ImageMetadata) -> Result<(), Status> {

    let md_old = match read_metadata(flash, metadata.slot as usize) {
        Ok(md) => md,

        Err(Status::InvalidMetadata) => {
            let addr = match metadata_address(metadata.slot as usize) {
                Some(addr) => addr,
                None => return Err(Status::InvalidSlot),
            };

            let mut buf = [0u8; 1024];
            flash.simple_read(addr as u32, &mut buf);

            if buf.iter().all(|&byte| byte == 0xFF) {
                return Ok(());
            }

            return Err(Status::InvalidMetadata);
        }

        Err(err) => return Err(err),
    };

    if metadata.version <= md_old.version {
        return Err(Status::RollbackDetected);
    }

    Ok(())
}

pub fn upload_image(flash: &Flash, uart: &(impl UartRead + UartWrite)) -> Result<(), Status> {
    let metadata = receive_metadata(uart);

    match validate_metadata(&metadata) {
        Ok(()) => (),
        Err(error) => return Err(error),
    }

    match verify_signature(&metadata) {
        Ok(()) => (),
        Err(error) => return Err(error),
    }

    match check_rollback(flash, &metadata) {
        Ok(()) => (),
        Err(error) => return Err(error),
    }

    uart.write_byte(Status::Ack as u8);

    let mut image = [0xFFu8; IMAGE_SLOT_SIZE];

    match receive_image(uart, metadata.length as usize, &mut image) {
        Ok(()) => (),
        Err(error) => return Err(error),
    }

    match verify_image_hash(&image[..metadata.length as usize], &metadata) {
        Ok(()) => (),
        Err(error) => return Err(error),
    }

    match stage_image_n_metadata(flash, &metadata, &image) {
        Ok(()) => (),
        Err(error) => return Err(error),
    }

    match commit_staged_image(flash) {
        Ok(()) => Ok(()),
        Err(error) => Err(error),
    }
}
