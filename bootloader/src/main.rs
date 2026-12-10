#![no_std]
#![no_main]

use bootloader::protocol::{Command, Status};
use cortex_m_rt::entry;
use mspm0l2228_hal::pac::Peripherals;
use mspm0l2228_hal::uart::{UartRead, UartWrite};
use mspm0l2228_hal::{dma, gpio, iomux, uart};
use panic_halt as _;

#[entry]
fn main() -> ! {
    let peripherals = Peripherals::take().unwrap();
    gpio::init(peripherals.gpioa, peripherals.gpiob, peripherals.gpioc);
    let iomux = iomux::Iomux::new(peripherals.iomux);
    let gpio_a = iomux::GpioaPinBundle::new();
    let blue_led = gpio::Pin::new(gpio_a.pa16).into_output(&iomux, iomux::Gpioa16);
    let dma = dma::Dma::new(peripherals.dma);
    let chan_bun = dma.chans();

    let uart = uart::Uart0::new(
        peripherals.uart0,
        &iomux,
        chan_bun.chan2,
        115200,
        gpio_a.pa11,
        gpio_a.pa10,
    );

    blue_led.set_high();

    loop {
        match Command::try_from(uart.read_byte_blocking()) {
            Ok(Command::ListImages) => uart.write_byte(Status::Ack as u8),
            Ok(Command::UploadImage) => uart.write_byte(Status::Ack as u8),
            Ok(Command::ExecuteImage) => uart.write_byte(Status::Ack as u8),
            Err(error) => uart.write_byte(error as u8),
        }
    }
}
