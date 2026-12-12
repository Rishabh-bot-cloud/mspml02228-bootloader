# MSPM0L2228 Secure Bootloader

A Rust-based secure bootloader for the TI MSPM0L2228, built on the `mspm0l2228-hal` HAL. It supports authenticated firmware uploads over UART, eight persistent image slots, vendor-specific Ed25519 signatures and SHA-256 integrity checks.

**Status:** V1 in development. Image upload and storage are hardware-tested; image execution and isolation are not yet implemented.

## Features

- Eight independently addressed 1 KiB image slots.
- Signed image metadata with per-slot trusted public keys.
- SHA-256 verification of the actual image payload.
- Strictly increasing image versions during normal updates.
- Persistent flash staging before committing an authenticated image.
- UART commands for image listing and uploading.
- Fixed-size buffers; no heap allocator required.

## Getting started

### Requirements

- TI MSPM0L2228 LaunchPad and its UART/debug connection.
- Rust toolchain with the `thumbv6m-none-eabi` target.
- OpenOCD and `arm-none-eabi-objcopy`.
- Python 3 with `pyserial` and `cryptography` for the host uploader.
- The existing `mspm0l2228-hal` workspace and board configuration.

```sh
rustup target add thumbv6m-none-eabi
python3 -m pip install pyserial cryptography
```

From the bootloader directory in the HAL workspace:

```sh
cargo check --release    # Check types and compilation constraints
cargo build --release    # Build the firmware
cargo r --release        # Build and flash using the configured runner
```

The existing runner converts the ELF to `firmware.bin` and uses OpenOCD to program it at `0x00000000`. Keep the bootloader binary within 128 KiB. The current runner has been observed to preserve the metadata region across reflashing; do not use a mass erase if stored images must be retained.

UART configuration: **115200 baud, 8 data bits, no parity, 1 stop bit**. The examples use `/dev/ttyACM0`; adjust for your host. Close other serial readers before running the uploader.

## Source layout

```text
bootloader/
├── Cargo.toml
├── build.rs
├── memory.x
├── uploader.py
└── src/
    ├── main.rs         # Peripheral setup and UART command dispatcher
    ├── lib.rs          # Module declarations (no_std)
    ├── memory.rs       # Flash layout and address calculation
    ├── protocol.rs     # Commands and status codes
    ├── storage.rs      # Persistent image flash operations
    ├── metadata.rs     # Metadata format, storage and image listing
    ├── upload.rs       # Reception, validation, staging and commit
    ├── crypto.rs       # SHA-256 and Ed25519 verification
    └── vendor_keys.rs  # Trusted Ed25519 public keys
```

## Memory layout

All end addresses are exclusive. The flash sector size is 1 KiB and programming uses 64-bit (8-byte) units.

| Region | Start | End | Size |
|---|---|---|---:|
| Bootloader | `0x00000000` | `0x00020000` | 128 KiB |
| Execution region (planned) | `0x00020000` | `0x00020400` | 1 KiB |
| Metadata region | `0x00020400` | `0x00024400` | 16 KiB |
| Image slots | `0x00024400` | `0x00026400` | 8 KiB |
| Download / staging region | `0x00026400` | `0x00026C00` | 2 KiB |
| Reserved | `0x00026C00` | `0x00040000` | 101 KiB |

Each slot has one dedicated 1 KiB metadata sector and one 1 KiB payload sector. Only the first 8 KiB of the metadata region is currently used; the rest is reserved for future redundancy.

For slot `i` (0–7):

```text
metadata address = 0x20400 + i * 1024
image address    = 0x24400 + i * 1024
```

The staging region stores the 120-byte metadata record immediately followed by the payload. The payload begins at `0x26478`. Both staging sectors are erased before a new staged write. Data is padded with `0xFF` to an 8-byte boundary for programming; padding is not part of the image hash.

Planned SRAM split: lower 16 KiB (`0x20200000–0x20204000`) for application RAM/PSP, upper 16 KiB (`0x20204000–0x20208000`) for bootloader RAM/MSP. Runtime isolation is not yet implemented or verified.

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

The signature covers bytes **0–55**, including the magic, slot, version, length, entry point and payload hash. The signature itself is not included in the signed message. Python's equivalent packing format is `<IIIQI32s`.

An entry point must be even (the manifest stores the instruction address, not the Thumb-state bit), lie within the actual payload mapped at `0x20000`, and have at least two bytes remaining. The payload cannot exceed 1024 bytes. Magic identifies recognizable metadata; it is not an authentication mechanism.

## UART protocol

The host must wait for each response before sending the next part of an upload. All commands and status codes are single bytes.

| Command | Value | Behaviour |
|---|---|---|
| `ListImages` | `0x01` | ACK followed by one occupancy bitmap byte |
| `UploadImage` | `0x02` | Three-phase authenticated upload |
| `ExecuteImage` | `0x03` | Placeholder only; currently ACKs, does not execute |

### List images

Send `01`. On success the device replies `00 <bitmap>`. Bit 0 represents slot 0 and bit 7 represents slot 7. For example, `00 85` indicates metadata in slots 0, 2 and 7. Listing checks recognizable metadata, not cryptographic validity of each stored image.

### Upload image

| Step | Host → Device | Device → Host |
|---|---|---|
| 1 | `02` | ACK: ready for metadata |
| 2 | 120-byte signed metadata | ACK: ready for payload, or error |
| 3 | Exactly `metadata.length` payload bytes | ACK: committed, or error |

The bootloader validates the metadata, verifies its signature and checks the installed version before accepting the payload. It then verifies the payload hash, stages the data in flash and revalidates the staged record before modifying permanent storage. The destination image is erased and programmed, then its metadata is written last.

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

## API reference

The functions below are the current bootloader interfaces. Flash functions use `mspm0l2228_hal::flash::Flash`; UART functions use the HAL's `UartRead` and `UartWrite` traits. Functions returning `Result` should have their errors handled by the caller.

### `memory.rs`

| Function | Purpose |
|---|---|
| `slot_address(slot: usize) -> Option<usize>` | Get a payload slot's base address; `None` for an invalid slot. |
| `metadata_address(slot: usize) -> Option<usize>` | Get the corresponding metadata sector address. |

Key constants: `FLASH_SIZE`, `BOOTLOADER_SIZE`, `IMAGE_SLOT_SIZE`, `NUM_IMAGE_SLOTS`, `EXECUTION_ADDRESS`, `EXECUTION_SIZE`, `DOWNLOAD_ADDRESS`, `DOWNLOAD_SIZE`.

### `storage.rs`

| Function | Purpose |
|---|---|
| `erase_image(flash: &Flash, slot: usize) -> Result<(), Status>` | Erase one payload sector. |
| `read_image(flash: &Flash, slot: usize, buf: &mut [u8]) -> Result<(), Status>` | Read up to 1024 bytes into the caller's buffer. |
| `write_image(flash: &Flash, slot: usize, buf: &[u32]) -> Result<(), Status>` | Program an already-erased slot. Requires a nonempty, even number of words, at most 256. |

These are low-level storage primitives, not authentication APIs. Do not expose them directly to an untrusted host.

```rust
// Example: read 32 bytes from slot 0 (inside firmware with initialized flash).
let mut buf = [0u8; 32];
match read_image(&flash, 0, &mut buf) {
    Ok(()) => { /* use buf */ }
    Err(error) => { /* handle error */ }
}
```

### `metadata.rs`

| Function | Purpose |
|---|---|
| `ImageMetadata::to_bytes(&self) -> [u8; METADATA_RECORD_SIZE]` | Serialize all 120 bytes. |
| `ImageMetadata::from_bytes(buf: &[u8; METADATA_RECORD_SIZE]) -> Self` | Deserialize a fixed-size record; does not validate it. |
| `read_metadata(flash: &Flash, slot: usize) -> Result<ImageMetadata, Status>` | Read and recognize a stored record. Does not authenticate it. |
| `write_metadata(flash: &Flash, slot: usize, metadata: &ImageMetadata) -> Result<(), Status>` | Validate basic identity, erase the metadata sector and program the record. |
| `list_images(flash: &Flash) -> u8` | Return the eight-slot metadata presence bitmap. |

Constants: `METADATA_MAGIC = 0xDEADC0DE`, `METADATA_RECORD_SIZE = 120`.

### `crypto.rs`

| Function | Purpose |
|---|---|
| `hash_image(image: &[u8]) -> [u8; 32]` | Calculate SHA-256 using RustCrypto. |
| `verify_image_hash(image: &[u8], metadata: &ImageMetadata) -> Result<(), Status>` | Check exact payload length and hash. Exclude all padding. |
| `verify_signature(metadata: &ImageMetadata) -> Result<(), Status>` | Select the trusted key by slot and verify the signed 56-byte message using Ed25519 `verify_strict`. |

`VENDOR_KEYS` is an eight-entry table of 32-byte public keys compiled into the trusted bootloader firmware. Slot `i` uses vendor `i + 1`. Private keys belong only on the signing host, never on the microcontroller or in the repository.

### `upload.rs`

| Function | Purpose |
|---|---|
| `receive_metadata(uart: &impl UartRead) -> ImageMetadata` | Blocking read of exactly 120 bytes and deserialization. |
| `validate_metadata(metadata: &ImageMetadata) -> Result<(), Status>` | Check magic, slot, length and entry point before using untrusted fields. |
| `receive_image(uart: &impl UartRead, length: usize, buf: &mut [u8; IMAGE_SLOT_SIZE]) -> Result<(), Status>` | Receive exactly the specified payload length. |
| `stage_image_n_metadata(flash: &Flash, metadata: &ImageMetadata, image: &[u8; IMAGE_SLOT_SIZE]) -> Result<(), Status>` | Serialize metadata and payload, pad, erase both staging sectors and program them. Not an authentication boundary by itself. |
| `check_rollback(flash: &Flash, metadata: &ImageMetadata) -> Result<(), Status>` | Require a newer version than installed; allow first installation into a fully erased metadata sector. |
| `commit_staged_image(flash: &Flash) -> Result<(), Status>` | Read staging into SRAM, validate and authenticate it, check rollback, then program the destination image and metadata. |
| `upload_image(flash: &Flash, uart: &(impl UartRead + UartWrite)) -> Result<(), Status>` | Run the upload workflow; sends the intermediate ACK. The dispatcher sends initial and final statuses. |

### `protocol.rs`

`Command::try_from(u8)` decodes an incoming command and returns `Result<Command, Status>`. `Command` and `Status` use `#[repr(u8)]` for explicit wire values. See the protocol tables above.

## Host-side usage

The current `uploader.py` uses a raw 32-byte Ed25519 private key file and an image binary. Configure the slot, version, entry point and serial device in the script, then run `python3 uploader.py`. Choose an unused slot or a version strictly higher than the installed version.

A minimal host example (matches the implemented handshake):

```python
import hashlib
import struct
from pathlib import Path
import serial
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey


def generate_metadata(image, slot, version, entry_point, private_key):
    message = struct.pack(
        "<IIIQI32s", 0xDEADC0DE, slot, version, len(image),
        entry_point, hashlib.sha256(image).digest()
    )
    return message + private_key.sign(message)


def expect_ack(ser):
    response = ser.read(1)
    if not response:
        raise TimeoutError("Bootloader did not respond")
    if response != b"\x00":
        raise RuntimeError(f"Bootloader error: 0x{response.hex()}")


def upload_image(ser, metadata, image):
    ser.write(b"\x02")
    expect_ack(ser)
    ser.write(metadata)
    expect_ack(ser)
    ser.write(image)
    expect_ack(ser)


slot = 7
version = 3  # Choose a version newer than the installed image.
entry_point = 0x20000
image = Path("image.bin").read_bytes()
assert 2 <= len(image) <= 1024
key = Ed25519PrivateKey.from_private_bytes(
    Path(f"vendor_{slot + 1}.key").read_bytes()
)
metadata = generate_metadata(image, slot, version, entry_point, key)
assert len(metadata) == 120

with serial.Serial("/dev/ttyACM0", 115200, timeout=30) as ser:
    ser.reset_input_buffer()
    upload_image(ser, metadata, image)
    print("Image uploaded successfully")
    ser.write(b"\x01")
    expect_ack(ser)
    bitmap = ser.read(1)
    if len(bitmap) != 1:
        raise TimeoutError("Missing image bitmap")
    print("Occupied slots:", [i for i in range(8) if bitmap[0] & (1 << i)])
```

The example uploads bytes; it does not execute them. Executable payloads will need to be linked for the fixed execution region when execution support is added.

## Testing and current limitations

Hardware tests reported successful during development:

- Flash erase/program/read and metadata persistence across reflashing.
- Slot bitmap listing.
- Cross-sector staging and transfer of a 1001-byte payload with padding.
- SHA-256 known-answer test (`abc`).
- Ed25519 valid signature acceptance and tampering/wrong-key rejection.
- End-to-end authenticated upload and rejection tests for invalid signatures, modified payloads, invalid slots and non-increasing versions.

### Remaining work

- Implement `ExecuteImage`, reauthenticate stored images before execution, and verify the final execution copy.
- Configure MPU, unprivileged execution, stack handoff and peripheral access restrictions.
- Implement reset-to-image and bootloader-entry button behaviour.
- Protect trusted bootloader flash and disable unauthorized debug access.
- Add UART receive timeouts and protocol recovery for truncated transfers.
- Implement power-loss-safe updates and persistent rollback tracking.

**Security limitations:** The current single-slot erase/program sequence is not atomic. A power failure can destroy the previously installed image or metadata. An erased metadata sector may be mistaken for a first installation, losing the rollback watermark. Staging survives successful writes but automatic recovery of interrupted commits is not implemented. The current implementation must not be described as fully compliant with atomic update requirements or as production-ready. Rotate the development signing keys before deployment; keep private key files out of Git.

## Dependencies

The existing workspace uses `cortex-m`, `cortex-m-rt`, `panic-halt`, `mspm0l2228-hal`, `sha2` (0.10, default features disabled) and `ed25519-dalek` (3, default features disabled). See `Cargo.toml` for the complete dependency list.
