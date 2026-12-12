#![no_std]
#![no_main]

use core::range;

use bootloader::crypto::hash_image;
use bootloader::protocol::Status::FlashError;
use bootloader::protocol::{Command, Status};
use bootloader::storage::{erase_image, read_image, write_image};
use cortex_m_rt::entry;
use mspm0l2228_hal::pac::Peripherals;
use mspm0l2228_hal::uart::{UartRead, UartWrite};
use mspm0l2228_hal::{dma, flash, gpio, iomux, uart};
use panic_halt as _;
use bootloader::metadata::{ImageMetadata, METADATA_MAGIC, METADATA_RECORD_SIZE, list_images, read_metadata, write_metadata,};
use cortex_m::asm::delay;
use bootloader::upload::{stage_image_n_metadata, commit_staged_image};
use bootloader::memory::IMAGE_SLOT_SIZE;
use bootloader::crypto::verify_signature;
use bootloader::upload::upload_image;


#[entry]
fn main() -> ! {
    let peripherals = Peripherals::take().unwrap();
    gpio::init(peripherals.gpioa, peripherals.gpiob, peripherals.gpioc);
    let iomux = iomux::Iomux::new(peripherals.iomux);
    let gpio_a = iomux::GpioaPinBundle::new();
    let blue_led = gpio::Pin::new(gpio_a.pa16).into_output(&iomux, iomux::Gpioa16);
    let dma = dma::Dma::new(peripherals.dma);
    let chan_bun = dma.chans();
    let flash = flash::Flash::new(
        peripherals.flashctl,
        peripherals.cpuss,
        peripherals.factoryregion,
        peripherals.sysctl,
    );

    let uart = uart::Uart0::new(
        peripherals.uart0,
        &iomux,
        chan_bun.chan2,
        115200,
        gpio_a.pa11,
        gpio_a.pa10,
    );

    blue_led.set_high();

    let addr: u32 = 0x00002_6800;
    let data: [u32; 2] = [0x12345678, 0xABCDEF01];
    let mut read_buf = [0u8; 8];

    // flash.simple_erase_page(&addr).unwrap();
    // flash.simple_write(&addr, &data).unwrap();
    // flash.simple_read(addr, &mut read_buf);
    //
    // for byte in read_buf {
    //     uart.write_byte(byte);
    // }
    //

    // let test_slot = 7;
    // erase_image(&flash, test_slot);
    // write_image(&flash, test_slot, &data);
    // read_image(&flash, test_slot, &mut read_buf);
    //
    // for byte in read_buf {
    //     uart.write_byte(byte);
    // }
    //

    
    // let metadata = ImageMetadata {
    //     magic: METADATA_MAGIC,
    //     slot: 7,
    //     version: 1,
    //     length: 1001,
    //     entry_point: 0x00020000,
    //     hash: [0xAA; 32],
    //     signature: [0xBB; 64],
    // };
    //
    // let image = [0xABu8; IMAGE_SLOT_SIZE];
    //
    // match stage_image_n_metadata(&flash, &metadata, &image) {
    //     Ok(()) => {
    //         match commit_staged_image(&flash) {
    //             Ok(()) => uart.write_byte(Status::Ack as u8),
    //             Err(error) => uart.write_byte(error as u8),
    //         }
    //     }
    //     Err(error) => uart.write_byte(error as u8),
    // }
    //
    // let mut buf_new = [0u8; IMAGE_SLOT_SIZE];
    // read_image(&flash, 7, &mut buf_new);
    // let md = read_metadata(&flash, metadata.slot as usize).ok().unwrap();
    //
    //
    // delay(16_000_000);
    //
    // let hash = hash_image(b"abc");
    // loop{
    //
    //     for byte in hash{
    //         uart.write_byte(byte);
    //     }
    //
    //     for i in 0..8{
    //         uart.write_byte(0x00);
    //     }
    //
    //
    // }

    // let md = read_metadata(&flash, 7).ok().unwrap();
    ////
    //loop{
    //
    //     delay(16_000_000);
    //
    //    for byte in md.to_bytes(){
    //        uart.write_byte(byte);
    //    }
    //
    //    for b in buf_new{
    //        uart.write_byte(b);
    //    }
    //} 

    
    // loop {
    //     match Command::try_from(uart.read_byte_blocking()) {
    //         Ok(Command::ListImages) => {
    //             uart.write_byte(Status::Ack as u8);
    //             uart.write_byte(list_images(&flash)); 
    //
    //         }
    //
    //         Ok(Command::UploadImage) => uart.write_byte(Status::Ack as u8),
    //         Ok(Command::ExecuteImage) => uart.write_byte(Status::Ack as u8),
    //         Err(error) => uart.write_byte(error as u8),
    //     }
    // }
    //
    //
    //
    // let metadata = ImageMetadata {
    //     magic: METADATA_MAGIC,
    //     slot: 7,
    //     version: 1,
    //     length: 3,
    //     entry_point: 0x00020000,
    //     hash: hash_image(b"abc"),
    //     signature: [
    //         0x08, 0x00, 0x56, 0xb1, 0xf1, 0xc5, 0xb4, 0x80,
    //         0x0b, 0x75, 0x32, 0x12, 0x5e, 0x09, 0x91, 0x79,
    //         0x27, 0x3b, 0xae, 0xf3, 0x02, 0xfa, 0x5a, 0x1e,
    //         0xc0, 0xca, 0x4c, 0x8a, 0x69, 0x3a, 0x0f, 0xa3,
    //         0xd8, 0x1c, 0x48, 0x73, 0x27, 0x70, 0xd5, 0xc7,
    //         0x0a, 0xda, 0x89, 0x9c, 0x5c, 0xae, 0x3f, 0xc0,
    //         0xaf, 0x17, 0x9c, 0xcc, 0x36, 0xcc, 0x20, 0x01,
    //         0x32, 0x33, 0x11, 0x0e, 0x2e, 0x58, 0xfe, 0x0f,
    //     ],
    // };
    //
    // loop {
    //     match verify_signature(&metadata) {
    //         Ok(()) => uart.write_byte(Status::Ack as u8),
    //         Err(error) => uart.write_byte(error as u8),
    //     }
    //
    //     delay(16_000_000);
    // }
    //
    //

    loop {
        match Command::try_from(uart.read_byte_blocking()) {
            Ok(Command::ListImages) => {
                uart.write_byte(Status::Ack as u8);
                uart.write_byte(list_images(&flash));
            }

            Ok(Command::UploadImage) => {
                uart.write_byte(Status::Ack as u8);

                match upload_image(&flash, &uart) {
                    Ok(()) => uart.write_byte(Status::Ack as u8),
                    Err(error) => uart.write_byte(error as u8),
                }
            }

            Ok(Command::ExecuteImage) => {
                uart.write_byte(Status::Ack as u8);
            }

            Err(error) => uart.write_byte(error as u8),
        }
    }

}
