"""Print a generated image in bands. Usage: t_image.py kind band pause [height]"""
import sys, time
from mo5812 import Printer, pump
import raster
kind, band, pause = sys.argv[1], int(sys.argv[2]), float(sys.argv[3])
h = int(sys.argv[4]) if len(sys.argv) > 4 else 1500
if kind == "patterns":
    from PIL import Image
    parts = [raster.ruler(), raster.gradient(), raster.checker()]
    img = Image.new("L", (384, sum(p.height for p in parts) + 16), 255); y = 0
    for p in parts: img.paste(p, (0, y)); y += p.height + 8
else:
    img = raster.tall(h, f"b{band} p{pause}")
rows = raster.to_rows(img)
p = Printer(); print(f"open {p.open():.2f}s mtu={p.mtu}")
p.write(b"\x1b@\x1ba\x00" + f"{kind} band={band} pause={pause}\n".encode())
t0 = time.time(); nbytes = 0
for i in range(0, len(rows), band):
    cmd = raster.band_cmd(rows[i:i + band]); p.write(cmd); nbytes += len(cmd)
    if pause: pump(pause)
ts = time.time() - t0
p.write(b"\n" + f"sent {len(rows)} rows {nbytes}B in {ts:.2f}s\n".encode() + b"\x1bd\x03")
st = p.read(0.3)
# wait until printer drains: poll DLE EOT; replies queue behind print data
t1 = time.time(); p.write(b"\x10\x04\x01"); r = b""
while not r and time.time() - t1 < 60: r = p.read(0.2)
tt = time.time() - t0
p.close()
print(f"rows={len(rows)} bytes={nbytes} send={ts:.2f}s ({nbytes/ts:.0f} B/s) status_after={r.hex()} "
      f"reply_at={tt:.2f}s (~{len(rows)/tt:.0f} rows/s if reply waits for print)")
