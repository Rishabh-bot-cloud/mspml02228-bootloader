import serial
import struct
import hashlib

from pathlib import Path
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey


def generate_metadata(image, slot, version, entry_point, private_key):
    message = struct.pack(
        "<IIIQI32s",
        0xDEADC0DE,
        slot,
        version,
        len(image),
        entry_point,
        hashlib.sha256(image).digest()
    )

    signature = private_key.sign(message)

    return message + signature


def expect_ack(ser):
    response = ser.read(1)

    if not response:
        raise TimeoutError("Bootloader did not respond")

    if response != b"\x00":
        raise RuntimeError(f"Bootloader returned error: 0x{response.hex()}")

def upload_image(ser, metadata, image):
    ser.write(b"\x02")
    expect_ack(ser)
    print("Bootloader ready")

    ser.write(metadata)
    expect_ack(ser)
    print("Metadata accepted")

    ser.write(image)
    expect_ack(ser)
    print("Image uploaded successfully")

#              KEEEP AWAY 

slot = 7
version = 3
entry_point = 0x20000

image = Path("image.bin").read_bytes()

private_key = Ed25519PrivateKey.from_private_bytes(
    Path(f"keys/vendor_{slot + 1}.key").read_bytes()
)

metadata = generate_metadata(image, slot, version, entry_point, private_key)

with serial.Serial("/dev/ttyACM0", 115200, timeout=30) as ser:
    ser.reset_input_buffer()
    upload_image(ser, metadata, image)


