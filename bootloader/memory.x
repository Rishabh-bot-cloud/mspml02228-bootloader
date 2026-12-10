MEMORY {
    FLASH (rx)      : ORIGIN = 0x00000000, LENGTH = 0x00020000  /* 128 KB */
    RAM  (rwx)     : ORIGIN = 0x20200000, LENGTH = 0x00004000  /* 16 KB     for the main process or bootloader */
    RAM_PSP  (rwx)     : ORIGIN = 0x20204000, LENGTH = 0x00004000  /* 16 KB */
}
