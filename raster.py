"""Image -> 1-bit ESC/POS GS v 0 raster bands. Patterns are generated, no third-party images."""
from PIL import Image, ImageDraw, ImageFont
W = 384

def to_rows(img, width=W):
    img = img.convert("L")
    if img.width != width:
        img = img.resize((width, round(img.height * width / img.width)), Image.LANCZOS)
    bw = img.convert("1")  # Floyd-Steinberg
    canvas = Image.new("1", (W, bw.height), 1); canvas.paste(bw, ((W - bw.width) // 2, 0))
    px = canvas.load(); rows = []
    for y in range(canvas.height):
        r = bytearray(W // 8)
        for x in range(W):
            if px[x, y] == 0: r[x >> 3] |= 0x80 >> (x & 7)
        rows.append(bytes(r))
    return rows

def band_cmd(rows):
    bpr = len(rows[0])
    return b"\x1dv0\x00" + bytes([bpr & 255, bpr >> 8, len(rows) & 255, len(rows) >> 8]) + b"".join(rows)

def font(sz):
    for f in ("/System/Library/Fonts/Supplemental/Arial.ttf", "/System/Library/Fonts/Helvetica.ttc"):
        try: return ImageFont.truetype(f, sz)
        except OSError: pass
    return ImageFont.load_default()

def ruler(h=60):
    im = Image.new("L", (W, h), 255); d = ImageDraw.Draw(im)
    for x in range(W):
        if x % 8 == 0: d.line([(x, 0), (x, 10 if x % 32 else 22)], fill=0)
    d.rectangle([0, 0, W - 1, h - 1], outline=0)
    d.text((4, 30), "0", fill=0, font=font(18)); d.text((W - 40, 30), "383", fill=0, font=font(18))
    d.text((W // 2 - 10, 30), "192", fill=0, font=font(18))
    return im

def gradient(h=60):
    im = Image.new("L", (W, h)); im.putdata([int(255 * x / (W - 1)) for y in range(h) for x in range(W)]); return im

def checker(h=48, s=8):
    im = Image.new("L", (W, h), 255); d = ImageDraw.Draw(im)
    for y in range(0, h, s):
        for x in range(0, W, s):
            if (x // s + y // s) % 2 == 0: d.rectangle([x, y, x + s - 1, y + s - 1], fill=0)
    return im

def tall(h=1500, label=""):
    """Numbered stripes every 100 rows so lost/duplicated bands are visible on paper."""
    im = Image.new("L", (W, h), 255); d = ImageDraw.Draw(im); f = font(28)
    for y in range(0, h, 100):
        d.rectangle([0, y, W - 1, y + 3], fill=0)
        d.text((10, y + 20), f"{label} row {y}", fill=0, font=f)
    for x in range(0, W, 48): d.line([(x, 0), (x, h - 1)], fill=0)
    d.rectangle([0, 0, W - 1, h - 1], outline=0)
    return im
