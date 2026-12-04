"""Poll DLE EOT 1-4 + GS r 1 every second over one connection; print on change. Usage: t_statuswatch.py seconds"""
import sys, time
from mo5812 import Printer
Q = [b"\x10\x04\x01", b"\x10\x04\x02", b"\x10\x04\x03", b"\x10\x04\x04", b"\x1dr\x01"]
p = Printer(); print(f"open {p.open():.2f}s", flush=True)
end = time.time() + float(sys.argv[1]); last = None
while time.time() < end:
    vals = []
    for q in Q:
        p.write(q); vals.append(p.read(0.25).hex() or "--")
    if vals != last:
        print(time.strftime("%H:%M:%S"), "eot1..4,gsr1 =", " ".join(vals), flush=True); last = vals
    if not p.ch.isOpen(): print("channel closed"); break
p.close()
