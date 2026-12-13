import serial
import struct
import hashlib
from pathlib import Path
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

MAGIC = 0xDEADC0DE
MAX_IMAGE_SIZE = 1024
EXECUTION_ADDRESS = 0x20000

STATUS = {
    0x00: "Success",
    0xFF: "Invalid command",
    0xFE: "Invalid slot",
    0xFD: "Flash error",
    0xFC: "Invalid image size",
    0xFB: "Invalid metadata",
    0xFA: "Invalid entry point",
    0xF9: "Invalid hash",
    0xF8: "Invalid signature",
    0xF7: "Rollback detected",
}


def read_exact(ser, size):
    data = ser.read(size)

    if len(data) != size:
        raise TimeoutError("Device did not respond.")

    return data


def check_status(ser):
    status = read_exact(ser, 1)[0]

    if status != 0:
        raise RuntimeError(
            STATUS.get(status, f"Unknown status: 0x{status:02X}")
        )


def send_command(ser, command):
    ser.reset_input_buffer()
    ser.write(bytes([command]))
    ser.flush()
    check_status(ser)


def get_slot():
    slot = int(input("Image slot (0-7): "))

    if not 0 <= slot <= 7:
        raise ValueError("Invalid slot number.")

    return slot


def list_images(ser):
    send_command(ser, 0x01)

    bitmap = read_exact(ser, 1)[0]

    print("\nStored images")
    print("----------------------")

    for slot in range(8):
        present = bitmap & (1 << slot)
        status = "Occupied" if present else "Empty"
        print(f"Slot {slot}: {status}")

    print("----------------------")
    print(f"{bitmap.bit_count()}/8 slots occupied")


def upload_image(ser):
    print("\n=== Upload Image ===\n")

    slot = get_slot()
    version = int(input("Image version: "), 0)

    image_path = Path(
        input("Binary image path: ").strip()
    ).expanduser()

    key_path = Path(
        input("Private key path: ").strip()
    ).expanduser()

    entry = input(
        "Entry point [0x20000]: "
    ).strip()

    entry_point = int(entry or "0x20000", 0)

    image = image_path.read_bytes()

    if not 0 < len(image) <= MAX_IMAGE_SIZE:
        raise ValueError("Image must contain 1-1024 bytes.")

    if not 0 <= version <= 0xFFFFFFFF:
        raise ValueError("Invalid version.")

    if (
        entry_point < EXECUTION_ADDRESS
        or entry_point + 2 > EXECUTION_ADDRESS + len(image)
        or entry_point % 2 != 0
    ):
        raise ValueError("Invalid entry point.")

    private_key = Ed25519PrivateKey.from_private_bytes(
        key_path.read_bytes()
    )

    image_hash = hashlib.sha256(image).digest()

    metadata = struct.pack(
        "<IIIQI32s",
        MAGIC,
        slot,
        version,
        len(image),
        entry_point,
        image_hash
    )

    signature = private_key.sign(metadata)

    if len(signature) != 64:
        raise ValueError("Expected an Ed25519 signing key.")

    metadata += signature

    print("\nImage details")
    print(f"Slot:        {slot}")
    print(f"Version:     {version}")
    print(f"Size:        {len(image)} bytes")
    print(f"Entry point: 0x{entry_point:08X}")
    print(f"SHA-256:     {image_hash.hex()}")

    confirm = input("\nProceed with upload? [Y/n]: ").lower()

    if confirm not in ("", "y", "yes"):
        print("Upload cancelled.")
        return

    send_command(ser, 0x02)

    print("\nSending signed metadata...")
    ser.write(metadata)
    ser.flush()
    check_status(ser)

    print("Metadata accepted.")
    print("Uploading image...")

    ser.write(image)
    ser.flush()
    check_status(ser)

    print("Image uploaded successfully.")


def execute_image(ser):
    print("\n=== Execute Image ===\n")

    slot = get_slot()

    send_command(ser, 0x03)

    print("Authenticating image...")

    ser.write(bytes([slot]))
    ser.flush()
    check_status(ser)

    print("Image authenticated successfully.")
    print("Execution handoff accepted.")
    print("Reset the board to return to the image starting / press PB8 and reset together to go to recovery mode.")

    return True


def menu():
    print("\n================================")
    print("      MSPM0 Secure Bootloader")
    print("================================")
    print("[1] List images")
    print("[2] Upload image")
    print("[3] Execute image")
    print("[4] Exit")
    print("================================")


def main():
    port = input("Serial port [/dev/ttyACM0]: ").strip()
    port = port or "/dev/ttyACM0"

    try:
        with serial.Serial(
            port,
            115200,
            timeout=30,
            write_timeout=10
        ) as ser:

            ser.reset_input_buffer()
            print(f"\nConnected to {port}")

            while True:
                menu()
                choice = input("Select an option: ").strip()

                try:
                    if choice == "1":
                        list_images(ser)

                    elif choice == "2":
                        upload_image(ser)

                    elif choice == "3":
                        if execute_image(ser):
                            break

                    elif choice == "4":
                        print("Disconnected.")
                        break

                    else:
                        print("Invalid option.")

                except TimeoutError as error:
                    print(f"\nError: {error}")
                    print("Reset the board before reconnecting.")
                    break

                except (ValueError, RuntimeError, OSError) as error:
                    print(f"\nError: {error}")

    except serial.SerialException as error:
        print(f"Serial error: {error}")

    except KeyboardInterrupt:
        print("\nDisconnected.")


if __name__ == "__main__":
    main()
