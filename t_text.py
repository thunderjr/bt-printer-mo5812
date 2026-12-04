import time, sys
from mo5812 import Printer
p = Printer()
t0 = time.time()
try:
    dt = p.open()
except Exception as e:
    print("open failed", repr(e), f"{time.time()-t0:.1f}s"); sys.exit(1)
print(f"open {dt:.2f}s mtu={p.mtu} rssi={p.rssi()} paired={p.dev.isPaired()}")
p.write(b"\x1b@" + b"m4 macOS: hello MO-5812 " + time.strftime("%H:%M:%S").encode() + b"\n\x1bd\x02")
p.read(2.0)
p.close()
print("done")
