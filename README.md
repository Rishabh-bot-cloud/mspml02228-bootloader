# MSPM0L2228 Secure Bootloader

A `no_std` Rust bootloader for the TI MSPM0L2228 (Arm Cortex-M0+), built on the `mspm0l2228-hal` HAL. It supports authenticated firmware installation over UART, eight persistent image slots, per-vendor Ed25519 signatures, SHA-256 integrity verification, and isolated application execution.

**Status:** V1 functional implementation complete; integration and security validation in progress. Authenticated uploads and flash storage have been hardware-tested. The execution path has been implemented, including the revised SVC handoff, persistent boot selection and recovery button. Full end-to-end execution, reset and isolation tests still need to be recorded. V1 is not a production-ready or fully power-loss-atomic secure bootloader.

## Features

- Eight independently addressed 1 KiB image slots, each associated with a trusted vendor public key.
- Signed metadata binding the slot, version, payload length, entry point and SHA-256 hash.
- Strictly increasing per-slot versions during normal updates.
- Flash staging and authentication before modifying persistent image storage.
- Reauthentication before execution, including verification of the copied execution image.
- Fixed execution address, application PSP, separate bootloader MSP, MPU permissions and unprivileged Thread mode.
- SVC-based exception return into the authenticated application entry point.
- Persistent boot selection and automatic authentication on reset, without rewriting the execution sector.
- Active-low PB8 recovery button and purple LED indication for UART/bootloader mode.
- Interactive Python utility for listing, signing, uploading and executing images.
- Fixed-size buffers; no heap allocator required.

## Getting started

### Requirements

- TI MSPM0L2228 LaunchPad and its UART/debug connection.
- Rust toolchain with the `thumbv6m-none-eabi` target.
- OpenOCD and `arm-none-eabi-objcopy`; ARM GNU binutils are useful for debugging and application builds.
- Python 3 with `pyserial` and `cryptography`.
- The existing [`mspm0l2228-hal`](https://github.com/exploiitm/mspm0l2228-hal) workspace and board configuration.

```sh
rustup target add thumbv6m-none-eabi
python3 -m pip install pyserial cryptography
```

From the bootloader directory in the HAL workspace:

```sh
cargo check --release
cargo build --release
cargo run --release
```

The configured runner converts the ELF into `firmware.bin` and programs it at `0x00000000` using OpenOCD. Keep the bootloader within its 128 KiB flash region. The runner has been observed to preserve stored metadata across reflashing; a mass erase will destroy persistent images and boot state.

UART: **115200 baud, 8 data bits, no parity, 1 stop bit (8N1)**. The default serial port is `/dev/ttyACM0`. Close other serial readers before opening the host utility.

## Host utility

```sh
python3 uploader.py
```

```text
Serial port [/dev/ttyACM0]:

================================
      MSPM0 Secure Bootloader
================================
[1] List images
[2] Upload image
[3] Execute image
[4] Exit
================================
```

Press Enter to select the default port. Use slots 0–7.

### Upload an image

Select option 2 and enter the slot, image version, path to the binary, private key path and entry point. For example:

```text
Image slot (0-7): 3
Image version: 2
Binary image path: ./image.bin
Private key path: keys/vendor_3.key
Entry point [0x20000]: 0x200c0
Proceed with upload? [Y/n]: Y
```

The host utility calculates the payload hash and signs the serialized metadata using a raw 32-byte Ed25519 private key. The key must correspond to the selected slot's compiled-in public key. The development key files have been renamed to zero-based numbering (`vendor_0.key` through `vendor_7.key` for the supported slots); these names are illustrative of the local signing setup, not files that should be committed.

Use a version strictly greater than the installed version when replacing an image. A successful upload stores the image but does not execute it or select it for automatic boot.

### Execute an image

Select option 3 and enter an occupied slot. The device authenticates the stored image, prepares the execution region, persists the selected slot and sends its final status before transferring control. The CLI exits on a successful handoff. An ACK means preparation and boot-state storage succeeded; it does not prove the application ran successfully.

After execution, the bootloader no longer controls the UART. Hold PB8 while resetting the board to enter recovery mode before running the host utility again.

### Reset and recovery

| Condition at reset | Behaviour |
|---|---|
| PB8 held (active-low) | Enter UART command mode, regardless of boot state |
| No valid boot-state record | Enter UART command mode |
| Boot state exists, but execution image fails authentication | Enter UART command mode |
| PB8 released and execution image authenticates | Launch the selected image automatically |

The recovery button is sampled during boot; pressing it alone while an application is running does not initiate recovery. The selected slot is not erased by entering recovery mode. Red and blue LEDs together indicate bootloader mode (purple); the bootloader clears its LED indications before application handoff. An application can then configure and drive the LEDs itself.

## Source layout

```text
bootloader/
├── Cargo.toml
├── build.rs
├── memory.x
├── uploader.py
└── src/
    ├── main.rs         # Peripheral setup, boot policy and command dispatcher
    ├── lib.rs          # no_std module declarations
    ├── memory.rs       # Memory layout and address calculations
    ├── protocol.rs     # Commands and status codes
    ├── storage.rs      # Persistent payload operations
    ├── metadata.rs     # Metadata serialization and persistence
    ├── upload.rs       # Reception, staging, rollback checks and installation
    ├── crypto.rs       # SHA-256 and Ed25519 verification
    ├── vendor_keys.rs  # Trusted public keys
    ├── execute.rs      # Image authentication, execution copy and SVC handoff
    ├── protection.rs   # MPU, interrupt cleanup and application SRAM clearing
    └── boot_state.rs   # Persistent selection of the active slot
```

## Memory layout

All end addresses are exclusive. Flash sectors are 1 KiB and programming uses 64-bit (8-byte) units.

### Flash (256 KiB)

| Region | Start | End | Size |
|---|---|---|---:|
| Bootloader | `0x00000000` | `0x00020000` | 128 KiB |
| Execution region | `0x00020000` | `0x00020400` | 1 KiB |
| Metadata region | `0x00020400` | `0x00024400` | 16 KiB |
| Image slots | `0x00024400` | `0x00026400` | 8 KiB |
| Download / staging region | `0x00026400` | `0x00026C00` | 2 KiB |
| Boot state | `0x00026C00` | `0x00027000` | 1 KiB |
| Reserved | `0x00027000` | `0x00040000` | 100 KiB |

Each slot has one dedicated 1 KiB metadata sector and one 1 KiB payload sector. The first 8 KiB of the metadata region is used; the remaining 8 KiB is reserved for future redundancy.

For slot `i` (0–7):

```text
metadata address = 0x20400 + i * 1024
image address    = 0x24400 + i * 1024
```

The staging region holds a 120-byte metadata record followed by the payload, starting at `0x26478`. Both staging sectors are erased before writing. Data is padded with `0xFF` to an 8-byte boundary; padding is not included in the payload hash.

### SRAM (32 KiB)

| Region | Start | End | Initial stack pointer |
|---|---|---|---|
| Application RAM | `0x20200000` | `0x20204000` | PSP = `0x20204000` |
| Bootloader RAM | `0x20204000` | `0x20208000` | MSP = `0x20208000` |

Both stacks grow downward. The bootloader's linker script must use the upper SRAM region as `RAM`, since `cortex-m-rt` places the bootloader stack, `.data` and `.bss` there.

```ld
MEMORY {
    FLASH   (rx)  : ORIGIN = 0x00000000, LENGTH = 0x00020000
    RAM_PSP (rwx) : ORIGIN = 0x20200000, LENGTH = 0x00004000
    RAM     (rwx) : ORIGIN = 0x20204000, LENGTH = 0x00004000
}
```

The bootloader vector table remains at the bootloader's flash base. The initial MSP word at `0x00000000` has been verified as `0x20208000` on hardware.

## Image format

The wire and flash metadata format is explicitly serialized in little-endian order, independent of Rust struct alignment.

| Offset | Field | Type | Bytes |
|---:|---|---|---:|
| 0 | Magic (`0xDEADC0DE`) | `u32` | 4 |
| 4 | Slot | `u32` | 4 |
| 8 | Version | `u32` | 4 |
| 12 | Payload length | `u64` | 8 |
| 20 | Entry point | `u32` | 4 |
| 24 | SHA-256 hash | `[u8; 32]` | 32 |
| 56 | Ed25519 signature | `[u8; 64]` | 64 |
| | **Total** | | **120** |

The Ed25519 signature covers bytes 0–55 (magic, slot, version, length, entry point and SHA-256 hash). Python's equivalent packing format is `<IIIQI32s`. The hash covers exactly the payload length, not flash padding. Magic identifies recognizable metadata and is not an authentication mechanism.

### Building compatible applications

- Link code for the fixed execution address `0x00020000` and data/stack for lower SRAM (`0x20200000–0x20204000`).
- The payload must fit within 1024 bytes. The entry address must be even, inside the payload and leave at least two bytes available for instruction fetch.
- A standalone Thumb assembly image whose entry instruction starts at the beginning may use `0x20000` as its entry point. A Rust application with a vector table normally uses a later reset-handler address.
- The application runs unprivileged; its startup and drivers must respect the MPU policy. Application interrupt handlers are not installed into the trusted vector table.

Inspect the entry address of an ELF:

```sh
arm-none-eabi-readelf -h image.elf | grep 'Entry point'
```

If only a vector-table-based binary is available:

```sh
xxd -e -g 4 -l 8 image.bin
```

For example, `20204000 000200c1` indicates a stack top of `0x20204000` and a Thumb reset handler at `0x200C0`. Enter the even address `0x200C0` into the host tool. A raw binary without a vector table does not encode its entry point; use its linker configuration or known entry offset.

```sh
arm-none-eabi-objdump -D -b binary -m arm -M force-thumb --adjust-vma=0x20000 image.bin
```

## UART protocol

Commands and statuses are single bytes. The host must wait for each response before proceeding to the next phase.

| Command | Value | Behaviour |
|---|---|---|
| `ListImages` | `0x01` | ACK followed by one occupancy bitmap byte |
| `UploadImage` | `0x02` | Three-phase authenticated upload |
| `ExecuteImage` | `0x03` | Authenticate, prepare, persist selection and execute a slot |

### List images

Send `01`; on success the device returns `00 <bitmap>`. Bit 0 represents slot 0 and bit 7 represents slot 7. For example, `00 84` represents occupied slots 2 and 7. Listing recognizes stored metadata; it does not cryptographically authenticate all listed images.

### Upload image

| Step | Host → Device | Device → Host |
|---|---|---|
| 1 | `02` | ACK: ready for metadata |
| 2 | 120-byte signed metadata | ACK: ready for payload, or error |
| 3 | Exactly `metadata.length` bytes | ACK: committed, or error |

The bootloader validates metadata bounds, verifies its signature and checks the installed version before accepting the payload. After receiving the payload it verifies its hash, stages metadata and payload, and revalidates the staged record before modifying permanent storage. The destination image is erased and programmed, then the destination metadata is written last.

### Execute image

| Step | Host → Device | Device → Host |
|---|---|---|
| 1 | `03` | ACK: ready for slot number |
| 2 | One slot byte (`00`–`07`) | ACK: execution preparation and boot-state write succeeded, or error |

On success the bootloader transfers control to the application; no further command response is expected. Reset into recovery mode to issue more commands.

### Status codes

| Value | Rust variant | Meaning |
|---|---|---|
| `00` | `Ack` | Success / ready for next phase |
| `FF` | `InvalidCommand` | Unknown command |
| `FE` | `InvalidSlot` | Slot outside 0–7 |
| `FD` | `FlashError` | Flash erase/program operation failed |
| `FC` | `InvalidSize` | Invalid length or buffer size |
| `FB` | `InvalidMetadata` | Unrecognized or malformed metadata |
| `FA` | `InvalidEntryPoint` | Invalid instruction address |
| `F9` | `InvalidHash` | Payload hash mismatch |
| `F8` | `InvalidSignature` | Signature or key verification failed |
| `F7` | `RollbackDetected` | Version is not strictly newer |

## Execution architecture

### Explicit execution

1. Read and validate the selected slot's metadata and verify its Ed25519 signature.
2. Read the stored payload and verify its SHA-256 hash.
3. Erase and program the fixed execution sector, padding unused bytes with `0xFF`.
4. Read back the execution payload and verify its hash.
5. Persist the selected slot and acknowledge the host.
6. Clear bootloader LED indications, mask and clear interrupts, clear application SRAM and configure the MPU.
7. Enter the trusted SVC handler and return into unprivileged Thread mode at the authenticated entry point.

### Automatic execution on reset

The hardware reset vector always enters the trusted bootloader. Unless PB8 is held, the bootloader reads the persistent selection, authenticates the corresponding metadata and checks the existing execution image against its signed hash. Successful verification leads to the same protected handoff, without erasing or programming flash again. Invalid selection or verification failure falls through to the UART command loop.

The boot-state sector contains an eight-byte record:

| Offset | Field | Type |
|---:|---|---|
| 0 | Magic (`0xB00757A7`) | `u32` |
| 4 | Selected slot (0–7) | `u32` |

This record is a selection hint, not proof of authenticity. If a selected slot is updated but the old execution copy no longer matches the new authenticated metadata, the next reset enters recovery rather than running the old copy. Explicitly execute the updated slot to refresh the execution region.

### Privilege transition

The SVC handler is defined with `global_asm!` as the `SVCall` symbol referenced by the `cortex-m-rt` exception vector table. `jump_to_image()` supplies the application stack top and even entry address in R0 and R1 and triggers SVC with interrupts enabled.

The trusted handler checks that the exception originated from Thread mode using MSP (`EXC_RETURN = 0xFFFFFFF9`), builds a basic eight-word exception frame on application SRAM, clears general-purpose register state and initializes PSP. It sets `CONTROL.nPRIV` and uses `EXC_RETURN = 0xFFFFFFFD` to enter Thread mode using PSP. The stacked xPSR contains the Thumb-state bit and the stacked PC contains the authenticated even entry address.

The SVC design avoids the instruction-fetch fault caused by dropping privilege while still executing instructions in protected bootloader flash. The bootloader's vector table and MSP remain trusted; the application is not given its own privileged exception handlers.

### MPU policy

The following is the core policy from the most recently inspected compiled configuration. Verify `protection.rs` against this table if peripheral permissions are changed.

| Region | Base | Size | Unprivileged permissions |
|---|---|---|---|
| Execution flash | `0x00020000` | 1 KiB | Read, execute |
| Application SRAM | `0x20200000` | 16 KiB | Read, write; execute-never |
| GPIOA + GPIOB | `0x400A0000` | 16 KiB | Read, write; execute-never |
| IOMUX | `0x40428000` | 4 KiB | Read, write; execute-never |

The GPIO and IOMUX permissions allow existing applications to initialize their own pins. Other unprivileged accesses are denied unless an additional region is explicitly enabled. A UART0 operational-register window at `0x40109100` (256 bytes, RW/XN) was used in earlier development; it is not part of the last inspected four-region configuration. Do not assume UART is available to application code without checking the current MPU configuration.

Privileged code uses the default background memory map where no MPU region matches. The bootloader flash, upper SRAM, stored image slots, metadata, flash controller, DMA controller and system control peripherals are not exposed to unprivileged code by this allowlist. This is the intended CPU-side protection policy, not a completed adversarial validation of the SoC.

The bootloader uses polling UART; DMA transfers are not intentionally started. Explicit DMA shutdown/idle verification remains outstanding. Broad GPIO/IOMUX permissions also require a review of event generation, pin remapping and recovery behaviour.

## API reference

Flash functions use `mspm0l2228_hal::flash::Flash`; UART functions use `UartRead` and `UartWrite`. Operational errors are represented by `Result<_, Status>` rather than reset or panic on ordinary invalid requests.

### `memory.rs`

| Function | Purpose |
|---|---|
| `slot_address(slot: usize) -> Option<usize>` | Resolve the payload sector of a valid slot. |
| `metadata_address(slot: usize) -> Option<usize>` | Resolve the corresponding metadata sector. |

Key constants: `FLASH_SIZE`, `BOOTLOADER_SIZE`, `IMAGE_SLOT_SIZE`, `NUM_IMAGE_SLOTS`, `EXECUTION_ADDRESS`, `EXECUTION_SIZE`, `DOWNLOAD_ADDRESS`, `DOWNLOAD_SIZE`, `APP_RAM_ADDRESS`, `APP_RAM_SIZE`, `APP_STACK_TOP`, `BOOT_STATE_ADDRESS`, `BOOT_STATE_SIZE`, `BOOT_STATE_MAGIC`.

### `storage.rs`

| Function | Purpose |
|---|---|
| `erase_image(flash: &Flash, slot: usize) -> Result<(), Status>` | Erase one payload sector. |
| `read_image(flash: &Flash, slot: usize, buf: &mut [u8]) -> Result<(), Status>` | Read up to 1024 bytes. |
| `write_image(flash: &Flash, slot: usize, buf: &[u32]) -> Result<(), Status>` | Program an erased sector; requires a nonempty, even number of words, at most 256. |

These are storage primitives, not authentication APIs. Do not expose them directly to an untrusted host.

### `metadata.rs`

| Function | Purpose |
|---|---|
| `ImageMetadata::to_bytes(&self) -> [u8; METADATA_RECORD_SIZE]` | Serialize the complete record. |
| `ImageMetadata::from_bytes(buf: &[u8; METADATA_RECORD_SIZE]) -> Self` | Deserialize without authentication. |
| `read_metadata(flash: &Flash, slot: usize) -> Result<ImageMetadata, Status>` | Read and recognize a stored record. |
| `write_metadata(flash: &Flash, slot: usize, metadata: &ImageMetadata) -> Result<(), Status>` | Check basic identity, erase and program metadata. |
| `list_images(flash: &Flash) -> u8` | Return an eight-slot occupancy bitmap. |

Constants: `METADATA_MAGIC = 0xDEADC0DE`, `METADATA_RECORD_SIZE = 120`.

### `crypto.rs`

| Function | Purpose |
|---|---|
| `hash_image(image: &[u8]) -> [u8; 32]` | Calculate SHA-256. |
| `verify_image_hash(image: &[u8], metadata: &ImageMetadata) -> Result<(), Status>` | Check exact payload length and hash. |
| `verify_signature(metadata: &ImageMetadata) -> Result<(), Status>` | Select the per-slot public key and verify the signed 56-byte message using Ed25519 `verify_strict`. |

`VENDOR_KEYS` contains eight 32-byte public keys compiled into the bootloader. Slot `i` selects `VENDOR_KEYS[i]`. Signing private keys are never required on the microcontroller.

### `upload.rs`

| Function | Purpose |
|---|---|
| `receive_metadata(uart: &impl UartRead) -> ImageMetadata` | Blocking read of 120 bytes, followed by deserialization. |
| `validate_metadata(metadata: &ImageMetadata) -> Result<(), Status>` | Validate identity, slot, length and entry point before using untrusted fields. |
| `receive_image(uart: &impl UartRead, length: usize, buf: &mut [u8; IMAGE_SLOT_SIZE]) -> Result<(), Status>` | Receive exactly the validated payload length. |
| `stage_image_n_metadata(flash: &Flash, metadata: &ImageMetadata, image: &[u8; IMAGE_SLOT_SIZE]) -> Result<(), Status>` | Erase and program the combined staged record. |
| `check_rollback(flash: &Flash, metadata: &ImageMetadata) -> Result<(), Status>` | Require a strictly newer version or a fully erased metadata sector for first installation. |
| `commit_staged_image(flash: &Flash) -> Result<(), Status>` | Authenticate staged data, check rollback and program the destination. |
| `upload_image(flash: &Flash, uart: &(impl UartRead + UartWrite)) -> Result<(), Status>` | Coordinate the upload workflow and send the intermediate ACK. |

### `execute.rs`

| Function | Purpose |
|---|---|
| `verify_stored_image(flash: &Flash, slot: usize) -> Result<ImageMetadata, Status>` | Authenticate metadata and payload in persistent storage. |
| `prepare_execution(flash: &Flash, slot: usize) -> Result<ImageMetadata, Status>` | Authenticate, copy into the execution sector and verify readback. |
| `verify_execution_image(flash: &Flash, slot: usize) -> Result<ImageMetadata, Status>` | Authenticate the existing execution copy against stored metadata, without writing flash. |
| `unsafe fn jump_to_image(entry_point: u32) -> !` | Trigger the SVC-based privilege transition. Caller must authenticate the entry point, prepare memory and configure protection first. |

### `protection.rs`

| Function | Purpose |
|---|---|
| `disable_interrupts()` | Mask interrupts, disable/clear NVIC interrupts, stop SysTick and clear pending SysTick/PendSV. |
| `clear_application_ram()` | Zero lower 16 KiB of SRAM without touching bootloader RAM. |
| `configure_mpu(mpu: &mut Mpu)` | Configure application executable, data and permitted peripheral regions. |

### `boot_state.rs`

| Function | Purpose |
|---|---|
| `write_boot_state(flash: &Flash, slot: usize) -> Result<(), Status>` | Erase the selection sector and store the magic and selected slot. |
| `read_boot_state(flash: &Flash) -> Option<usize>` | Return a recognizable, in-range selection or `None`. |

### `protocol.rs`

`Command::try_from(u8)` decodes commands as `Result<Command, Status>`. Commands and statuses use `#[repr(u8)]` for explicit wire values.

## Trust model and rollback

The signing authority for each slot is trusted to authorize its firmware and assign version numbers. The UART host, transport and application execution environment are not trusted. The signature binds the payload hash, version, slot, length and entry address. Even a correctly signed application runs with restricted CPU permissions.

Versions are per slot, not per binary. A different binary signed for an already occupied slot must still have a strictly higher version. A vendor deliberately signing older code with a higher version is an authorized update under this trust model. The device does not maintain an independent history of binary identities.

## Validation status

Development hardware tests reported successful:

- Flash erase/program/read and metadata persistence across reflashing.
- Slot bitmap listing and cross-sector staging (including a 1001-byte payload).
- SHA-256 known-answer test (`abc`) and Ed25519 verification tests.
- End-to-end authenticated upload and rejection of a mismatched signing key; earlier negative tests also covered payload modification and non-increasing versions.
- Execution-region copying and readback; debugger confirmation of the authenticated entry address, correct MSP/PSP and enabled MPU before the original handoff.
- Hardware verification of corrected bootloader stack placement and active-low PB8 input.

The original direct-branch handoff failed after dropping privilege in bootloader flash; the revised SVC handoff addresses that failure. The complete post-fix integration checklist below remains to be recorded rather than assumed passed.

- [ ] Successful application execution using the revised SVC handoff.
- [ ] Automatic authenticated execution after normal reset.
- [ ] PB8 + reset enters UART mode and preserves boot selection.
- [ ] Execute another slot and confirm persistence across reset.
- [ ] Reject stale, same-version and wrongly signed uploads on the final build.
- [ ] Reject a modified stored or execution image.
- [ ] Confirm permitted GPIO/IOMUX operations and denial of protected flash, RAM and peripheral accesses.
- [ ] Test exception handling and recovery from a faulting application.
- [ ] Test interrupted writes and truncated serial transfers.

## Known limitations and remaining work

- **Non-atomic updates:** Staging protects the old image during reception and authentication, but the destination image and metadata are erased/programmed in place. An interruption can destroy the previous valid image. Automatic resumption of interrupted installations is not implemented.
- **Rollback persistence:** An interrupted metadata erase/write can lose the version watermark. Normal-operation rollback protection is implemented; a durable authenticated version journal or equivalent mechanism is required for power-loss-safe rollback protection.
- **Boot-state persistence:** The selection record uses a single erase/program operation sequence. A torn record can cause recovery mode. It is not an atomic transaction with the execution image.
- **Fault handling:** Add a trusted HardFault/recovery policy that avoids repeated boot loops and retains a usable recovery path. Default halt behaviour is not a complete recovery mechanism.
- **Isolation:** Verify the revised handoff and MPU on hardware, audit permitted peripheral operations, explicitly quiesce DMA and review hardware memory aliases and interrupt state. Debug access is still available for development and must be locked down appropriately before deployment.
- **Execution padding:** The full 1 KiB execution region is executable, but the signed hash covers only the declared payload. Verify erased padding on reset or authenticate the complete execution sector to ensure no unauthenticated trailing instructions remain accessible. The entry-point range check does not prove a valid instruction boundary.
- **UART recovery:** Reads are blocking. A truncated command can leave the device waiting for bytes; introduce timeouts or framing/resynchronization. The host timeout alone does not reset the device's parser state.
- **Flash protection:** Review hardware write protection of trusted firmware and key provisioning, including debug/programming interfaces. Rotate development keys before deployment and never commit private keys to Git.

## Dependencies

The existing workspace uses `cortex-m`, `cortex-m-rt`, `panic-halt`, `mspm0l2228-hal`, `sha2` (0.10, default features disabled) and `ed25519-dalek` (3, default features disabled). See `Cargo.toml` for the complete dependency list. Host dependencies are `pyserial` and `cryptography`.
