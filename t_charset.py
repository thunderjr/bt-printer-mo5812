"""Try ESC t n code pages for Portuguese accents."""
from mo5812 import Printer
TXT = "ação é ç ÃÇÉ õ ú à"
PAGES = [(0, "cp437"), (2, "cp850"), (3, "cp860"), (16, "cp1252"), (19, "cp858")]
p = Printer(); p.open()
out = b"\x1b@\x1c."   # FS . = cancel Chinese (GBK) mode
for n, enc in PAGES:
    out += b"\x1bt" + bytes([n]) + f"t{n} {enc}: ".encode() + TXT.encode(enc, "replace") + b"\n"
out += b"\x1b@\x1c&" + "GBK mode: ".encode() + TXT.encode("gbk", "replace") + b"\n\x1c."
out += b"\x1b@" + "UTF-8 raw: ".encode() + TXT.encode() + b"\n\x1bd\x03"
p.write(out); p.read(1.5); p.close(); print("sent", len(out), "bytes")
