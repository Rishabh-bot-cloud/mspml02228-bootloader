#![no_std]
#![no_main]

use mspm0l2228_hal::gpio::gpiob_mod::Pin;

use panic_halt as _;

use cortex_m_rt::entry;

use core::arch::asm;
use core::panic;
use ed25519_dalek::{Signature, VerifyingKey};
use mspm0l2228_hal::dma;
use mspm0l2228_hal::flash::Flash;
use mspm0l2228_hal::mpu::mpu_config::{
    AccessPermission, CachePolicy, MemoryAttributes, Region, Size, Subregions,
};
use mspm0l2228_hal::mpu::{ArrayVec, Mpu};
use mspm0l2228_hal::pac::CorePeripherals;
use mspm0l2228_hal::pac::{self, Peripherals};
use mspm0l2228_hal::uart::{Uart0, UartRead};


struct ImageHeader{
    version: u32,
    size: u32,
    hash: [u8; 32],  // firmware hash 
    signature: [u8, 64],  // sign should be a func of version size and hash 
}


#[entry]

fn main() -> ! {



}



