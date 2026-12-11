#![no_std]
#![no_main]

use core::range;

use bootloader::protocol::{Command, Status};
use bootloader::storage::{erase_image, read_image, write_image};
use cortex_m_rt::entry;
use mspm0l2228_hal::pac::Peripherals;
use mspm0l2228_hal::uart::{UartRead, UartWrite};
use mspm0l2228_hal::{dma, flash, gpio, iomux, uart};
use panic_halt as _;
use bootloader::metadata::{ImageMetadata, METADATA_MAGIC, list_images, read_metadata, write_metadata,};
use cortex_m::asm::delay;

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

    
    let metadata = ImageMetadata {
        magic: METADATA_MAGIC,
        slot: 2,
        version: 1,
        length: 1024,
        entry_point: 0x00020000,
        hash: [0xAA; 32],
        signature: [0xBB; 64],
    };
   
    write_metadata(&flash, metadata.slot as usize, &metadata);
     
    delay(16_000_000);
    let md = read_metadata(&flash, 7).ok().unwrap();
    //
    // loop{
    //
    //      delay(16_000_000);
    //
    //     for byte in md.to_bytes(){
    //         uart.write_byte(byte);
    //     }
    // } 
    //
    
    loop {
        match Command::try_from(uart.read_byte_blocking()) {
            Ok(Command::ListImages) => {
                uart.write_byte(Status::Ack as u8);
                uart.write_byte(list_images(&flash)); 

            }

            Ok(Command::UploadImage) => uart.write_byte(Status::Ack as u8),
            Ok(Command::ExecuteImage) => uart.write_byte(Status::Ack as u8),
            Err(error) => uart.write_byte(error as u8),
        }
    }
}
