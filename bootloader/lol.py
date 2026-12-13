import serial

with serial.Serial("/dev/ttyACM0", 115200, timeout=2) as ser:
    ser.reset_input_buffer()
    ser.write(b"\x01")
    print(ser.read(2).hex())
