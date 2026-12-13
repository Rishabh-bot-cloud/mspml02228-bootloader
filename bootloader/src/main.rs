#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

use mspm0l2228_hal::{gpio, iomux, dma, flash, uart};
use mspm0l2228_hal::pac::Peripherals;
use mspm0l2228_hal::uart::{UartRead, UartWrite};
use mspm0l2228_hal::mpu::Mpu;

use bootloader::protocol::{Command, Status};
use bootloader::metadata::list_images;
use bootloader::upload::upload_image;
use bootloader::execute::{prepare_execution, verify_execution_image, jump_to_image};
use bootloader::protection::{disable_interrupts, clear_application_ram, configure_mpu};
use bootloader::boot_state::{read_boot_state, write_boot_state};

#[entry]
fn main() -> ! {
    let peripherals = Peripherals::take().unwrap();
    let core_peripherals = cortex_m::Peripherals::take().unwrap();

    gpio::init(peripherals.gpioa, peripherals.gpiob, peripherals.gpioc);

    let iomux = iomux::Iomux::new(peripherals.iomux);
    let gpio_a = iomux::GpioaPinBundle::new();
    let gpio_b = iomux::GpiobPinBundle::new();

    let recovery_button = gpio::Pin::new(gpio_b.pb8).into_input(&iomux, iomux::Gpiob8);

    let dma = dma::Dma::new(peripherals.dma);
    let chan_bun = dma.chans();

    let flash = flash::Flash::new(peripherals.flashctl, peripherals.cpuss, peripherals.factoryregion, peripherals.sysctl);

    let uart = uart::Uart0::new(peripherals.uart0, &iomux, chan_bun.chan2, 115200, gpio_a.pa11, gpio_a.pa10);

    let mut mpu = unsafe { Mpu::new(core_peripherals.MPU) };
    let blue_led = gpio::Pin::new(gpio_a.pa16).into_output(&iomux, iomux::Gpioa16);
    let red_led = gpio::Pin::new(gpio_b.pb10).into_output(&iomux, iomux::Gpiob10);
    let green_led = gpio::Pin::new(gpio_b.pb9).into_output(&iomux, iomux::Gpiob9);

    blue_led.set_low();
    red_led.set_low();
    green_led.set_low();


    if !recovery_button.is_low() {
        match read_boot_state(&flash) {
            Some(slot) => {
                match verify_execution_image(&flash, slot) {
                    Ok(md) => {
                        disable_interrupts();
                        clear_application_ram();
                        configure_mpu(&mut mpu);

                        unsafe { jump_to_image(md.entry_point); }
                    }
                    Err(_) => (),
                }
            }
            None => (),
        }
    }

    red_led.set_high();
    blue_led.set_high();
   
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

                let slot = uart.read_byte_blocking() as usize;

                match prepare_execution(&flash, slot) {
                    Ok(md) => {
                        match write_boot_state(&flash, slot) {
                            Ok(()) => {
                                uart.write_byte(Status::Ack as u8);

                                disable_interrupts();
                                clear_application_ram();
                                configure_mpu(&mut mpu);
                                red_led.set_low();
                                blue_led.set_low();

                                unsafe { jump_to_image(md.entry_point); }
                            }
                            Err(error) => uart.write_byte(error as u8),
                        }
                    }
                    Err(error) => uart.write_byte(error as u8),
                }
            }

            Err(error) => uart.write_byte(error as u8),
        }
    }
}
