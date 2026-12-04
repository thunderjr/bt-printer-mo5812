"""Probe status/ID queries. Prints raw replies."""
import time
from mo5812 import Printer
Q = {
 "DLE EOT 1 (printer)": b"\x10\x04\x01", "DLE EOT 2 (offline)": b"\x10\x04\x02",
 "DLE EOT 3 (error)": b"\x10\x04\x03", "DLE EOT 4 (paper)": b"\x10\x04\x04",
 "GS r 1 (paper sensor)": b"\x1dr\x01", "GS r 2 (drawer)": b"\x1dr\x02",
 "GS I 1 (model id)": b"\x1dI\x01", "GS I 2 (type id)": b"\x1dI\x02", "GS I 3 (rom ver)": b"\x1dI\x03",
 "GS I 65 (firmware)": b"\x1dI\x41", "GS I 66 (maker)": b"\x1dI\x42", "GS I 67 (model name)": b"\x1dI\x43",
 "ESC v (paper, old)": b"\x1bv",
}
p = Printer(); print(f"open {p.open():.2f}s")
p.write(b"\x1b@"); p.read(0.3)
for k, q in Q.items():
    p.write(q); r = p.read(0.8)
    print(f"{k:24s} -> {r.hex(' ') or '(none)'} {r!r}" if r else f"{k:24s} -> (none)")
p.close()
