"""Minimal macOS RFCOMM transport for the MO-5812 (IOBluetooth via pyobjc)."""
import os, time
from Foundation import NSObject, NSRunLoop, NSDate
import IOBluetooth

# Printer address, e.g. MO5812_MAC=AA:BB:CC:DD:EE:FF (see scan.py)
MAC = os.environ.get("MO5812_MAC", "").replace(":", "-")


def pump(secs=0.05):
    NSRunLoop.currentRunLoop().runUntilDate_(NSDate.dateWithTimeIntervalSinceNow_(secs))


class _Del(NSObject):
    def init(self):
        self = objc_super_init(self)
        self.rx = bytearray(); self.closed = False; self.opened = None
        return self
    def rfcommChannelData_data_length_(self, ch, data, n):
        self.rx += bytes(data[:n]) if not isinstance(data, (bytes, bytearray)) else data[:n]
    def rfcommChannelClosed_(self, ch): self.closed = True
    def rfcommChannelOpenComplete_status_(self, ch, st): self.opened = st


def objc_super_init(o):
    import objc
    return objc.super(_Del, o).init()


class Printer:
    def __init__(self, mac=MAC, channel=1):
        self.dev = IOBluetooth.IOBluetoothDevice.deviceWithAddressString_(mac)
        self.channel_id = channel
        self.ch = None
        self.d = _Del.alloc().init()

    def open(self, timeout=15):
        t0 = time.time()
        st, ch = self.dev.openRFCOMMChannelSync_withChannelID_delegate_(None, self.channel_id, self.d)
        self.ch = ch
        if st != 0 or ch is None:
            raise OSError(f"RFCOMM open failed status=0x{st & 0xffffffff:08x}")
        while not ch.isOpen() and time.time() - t0 < timeout:
            pump()
        if not ch.isOpen():
            raise TimeoutError("RFCOMM did not open")
        return time.time() - t0

    @property
    def mtu(self):
        return self.ch.getMTU()

    def write(self, data: bytes):
        mtu = self.mtu
        for i in range(0, len(data), mtu):
            part = data[i:i + mtu]
            st = self.ch.writeSync_length_(part, len(part))
            if st != 0:
                raise OSError(f"write failed 0x{st & 0xffffffff:08x} at {i}")

    def read(self, wait=1.0):
        end = time.time() + wait
        while time.time() < end:
            pump()
        out = bytes(self.d.rx); self.d.rx.clear()
        return out

    def close(self):
        if self.ch is not None:
            self.ch.closeChannel()
            pump(0.2)
        if self.dev.isConnected():
            self.dev.closeConnection()
        pump(0.2)

    def rssi(self):
        return self.dev.rawRSSI() if self.dev.isConnected() else None
