"""Open/close RFCOMM every N s without printing; log time, RSSI, status. Usage: probe.py label interval count"""
import sys, time, csv
from mo5812 import Printer, pump
label, interval, count = sys.argv[1], float(sys.argv[2]), int(sys.argv[3])
out = open(f"probe-{label}.csv", "a", newline=""); w = csv.writer(out)
for i in range(count):
    t = time.time(); p = Printer(); row = [label, time.strftime("%H:%M:%S"), i]
    try:
        dt = p.open(); p.write(b"\x10\x04\x01"); st = p.read(0.5)
        row += ["ok", f"{dt:.2f}", p.rssi(), st.hex()]
    except Exception as e:
        row += ["fail", f"{time.time()-t:.2f}", None, repr(e)]
    finally:
        try: p.close()
        except Exception: pass
    w.writerow(row); out.flush(); print(*row, flush=True)
    if i < count - 1:
        while time.time() - t < interval: pump(0.5)
