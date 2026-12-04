"""Pair the MO-5812 from code on macOS (IOBluetoothDevicePair). Usage: pair.py [MAC]"""
import os, sys, time
from Foundation import NSObject, NSRunLoop, NSDate
import IOBluetooth

MAC = (sys.argv[1] if len(sys.argv) > 1 else os.environ["MO5812_MAC"]).replace(":", "-")
done = {}


def pump(secs):
    end = time.time() + secs
    while time.time() < end and not done:
        NSRunLoop.currentRunLoop().runUntilDate_(NSDate.dateWithTimeIntervalSinceNow_(0.2))


class D(NSObject):
    def devicePairingStarted_(self, s): print("pairing started", flush=True)
    def devicePairingConnecting_(self, s): print("connecting", flush=True)
    def devicePairingConnected_(self, s): print("connected", flush=True)
    def devicePairingPINCodeRequest_(self, s):
        print("PIN requested -> 0000", flush=True)
        s.replyPINCode_PINCode_(4, (ord("0"),) * 4 + (0,) * 12)
    def devicePairingUserConfirmationRequest_numericValue_(self, s, v):
        print("SSP confirm", v, "-> yes", flush=True); s.replyUserConfirmation_(True)
    def devicePairingUserPasskeyNotification_passkey_(self, s, k): print("passkey", k, flush=True)
    def devicePairingFinished_error_(self, s, err):
        print("finished err", err, flush=True); done["err"] = err
    def deviceSimplePairingComplete_status_(self, s, st): print("SSP complete", st, flush=True)


dev = IOBluetooth.IOBluetoothDevice.deviceWithAddressString_(MAC)
print("already paired:", dev.isPaired(), flush=True)
t0 = time.time()
p = IOBluetooth.IOBluetoothDevicePair.pairWithDevice_(dev)
p.setDelegate_(D.alloc().init())
print("start:", p.start(), flush=True)
pump(60)
print(f"elapsed {time.time()-t0:.1f}s paired={dev.isPaired()} result={done}")
# SDP: list services and RFCOMM channels
st = dev.performSDPQuery_(None)
pump_until = time.time() + 10
while time.time() < pump_until:
    NSRunLoop.currentRunLoop().runUntilDate_(NSDate.dateWithTimeIntervalSinceNow_(0.3))
    if dev.services(): break
for rec in dev.services() or []:
    ok, ch = rec.getRFCOMMChannelID_(None)
    print("service", rec.getServiceName(), "rfcomm" if ok == 0 else "", ch if ok == 0 else "")
