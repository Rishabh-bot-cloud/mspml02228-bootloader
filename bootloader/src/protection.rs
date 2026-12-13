use mspm0l2228_hal::mpu::{Mpu, ArrayVec};
use mspm0l2228_hal::mpu::mpu_config::{Region, Size, Subregions, AccessPermission, MemoryAttributes, CachePolicy};
use crate::memory::{APP_RAM_ADDRESS, APP_STACK_TOP, EXECUTION_ADDRESS};


pub fn configure_mpu(mpu : &mut Mpu) {
    let mut regions = ArrayVec::<Region, 8>::new();

    regions.push(Region {
        base_addr: EXECUTION_ADDRESS,
        size: Size::S1K,
        subregions: Subregions::ALL,
        executable: true,
        permissions: AccessPermission::ReadOnly,
        attributes: MemoryAttributes::Normal {
            shareable: false,
            cache_policy: CachePolicy::WriteThrough,
        },
    });

    regions.push(Region {
        base_addr: 0x20200000,
        size: Size::S16K,
        subregions: Subregions::ALL,
        executable: false,
        permissions: AccessPermission::ReadWrite,
        attributes: MemoryAttributes::Normal {
            shareable: false,
            cache_policy: CachePolicy::WriteThrough,
        },
    });

    regions.push(Region {
        base_addr: 0x400A0000,
        size: Size::S16K,
        subregions: Subregions::ALL,
        executable: false,
        permissions: AccessPermission::ReadWrite,
        attributes: MemoryAttributes::Device,
    });

    regions.push(Region {
        base_addr: 0x40428000,
        size: Size::S4K,
        subregions: Subregions::ALL,
        executable: false,
        permissions: AccessPermission::ReadWrite,
        attributes: MemoryAttributes::Device,
    });

    mpu.configure_unprivileged(&regions);
}


pub fn disable_interrupts() {
    cortex_m::interrupt::disable();

    unsafe {
        // Disable all external NVIC interrupts.
        core::ptr::write_volatile(0xE000E180 as *mut u32, 0xFFFFFFFF);

        // Clear all pending external NVIC interrupts.
        core::ptr::write_volatile(0xE000E280 as *mut u32, 0xFFFFFFFF);

        // Disable SysTick.
        core::ptr::write_volatile(0xE000E010 as *mut u32, 0);

        // Clear pending SysTick and PendSV.
        core::ptr::write_volatile(0xE000ED04 as *mut u32, (1 << 25) | (1 << 27));
    }

    cortex_m::asm::dsb();
    cortex_m::asm::isb();
}

pub fn clear_application_ram() {
    let buf = 0x00u32;

    for addr in (APP_RAM_ADDRESS..APP_STACK_TOP).step_by(4) {
        unsafe {
            core::ptr::write_volatile(addr as *mut u32, buf);
        }
    }
}


