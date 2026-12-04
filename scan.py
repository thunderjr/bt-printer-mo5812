"""Classic Bluetooth (BR/EDR) inquiry on macOS via IOBluetooth. Usage: scan.py [seconds]"""
import sys, time
import objc
from Foundation import NSObject, NSRunLoop, NSDate
import IOBluetooth

SECS = int(sys.argv[1]) if len(sys.argv) > 1 else 20
found = {}


class Delegate(NSObject):
    def deviceInquiryDeviceFound_device_(self, inq, dev):
        addr = dev.addressString()
        if addr not in found:
            found[addr] = dev
            print(f"{time.strftime('%H:%M:%S')} found {addr} name={dev.name()!r} "
                  f"class=0x{dev.classOfDevice():06x} rssi={dev.rawRSSI()}", flush=True)

    def deviceInquiryDeviceNameUpdated_device_devicesRemaining_(self, inq, dev, rem):
        print(f"  name update {dev.addressString()} -> {dev.name()!r}", flush=True)

    def deviceInquiryComplete_error_aborted_(self, inq, err, aborted):
        print(f"inquiry complete err={err} aborted={aborted}", flush=True)


d = Delegate.alloc().init()
inq = IOBluetooth.IOBluetoothDeviceInquiry.inquiryWithDelegate_(d)
inq.setInquiryLength_(min(SECS, 60))
inq.setUpdateNewDeviceNames_(True)
print("start:", inq.start(), flush=True)
end = time.time() + SECS + 5
while time.time() < end:
    NSRunLoop.currentRunLoop().runUntilDate_(NSDate.dateWithTimeIntervalSinceNow_(0.5))
inq.stop()
print("paired devices:", [(p.addressString(), p.name()) for p in (IOBluetooth.IOBluetoothDevice.pairedDevices() or [])])
