import serial


ser = serial.Serial("/dev/ttyACM0",115200,timeout=2)

# ser.write(b"\x01")
print(ser.read(1).hex())

# ser.write(b"\x10")
print(ser.read(1).hex())

while True:
    print(ser.read(1).hex())
