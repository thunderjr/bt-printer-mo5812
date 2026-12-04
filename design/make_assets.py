"""Generate mockup assets: a colour source scene, and 1-bit 384-wide previews (real Floyd-Steinberg)."""
import math, random
from PIL import Image, ImageDraw, ImageFont, ImageFilter, ImageEnhance
A = "assets/"
def font(sz, bold=False):
    for f in (["/System/Library/Fonts/Supplemental/Arial Bold.ttf"] if bold else []) + ["/System/Library/Fonts/Supplemental/Arial.ttf"]:
        try: return ImageFont.truetype(f, sz)
        except OSError: pass
def mono(sz):
    for f in ("/System/Library/Fonts/SFNSMono.ttf", "/System/Library/Fonts/Menlo.ttc", "/System/Library/Fonts/Monaco.ttf"):
        try: return ImageFont.truetype(f, sz)
        except OSError: pass

# 1. Source scene: generated mountain sunset with a cat-ish silhouette-free landscape
W, H = 1400, 1050
im = Image.new("RGB", (W, H)); px = im.load()
for y in range(H):
    t = y / H
    c = (int(40 + 215 * t ** 0.8), int(60 + 120 * t), int(150 - 40 * t))
    for x in range(W): px[x, y] = c
d = ImageDraw.Draw(im)
d.ellipse([820, 300, 1100, 580], fill=(255, 214, 120))
random.seed(4)
def ridge(base, amp, col, seed):
    random.seed(seed); pts = [(0, H)]
    y = base
    for x in range(0, W + 20, 20):
        y = base + amp * math.sin(x / 140 + seed) + random.uniform(-14, 14); pts.append((x, y))
    pts.append((W, H)); d.polygon(pts, fill=col)
ridge(560, 60, (92, 70, 120), 1); ridge(680, 45, (60, 44, 88), 2); ridge(800, 35, (30, 24, 52), 3)
for i in range(14):
    x = 120 + i * 90 + random.randint(-20, 20); h = random.randint(70, 130)
    d.polygon([(x, 900 - h), (x - 26, 900), (x + 26, 900)], fill=(16, 18, 30))
d.rectangle([0, 900, W, H], fill=(16, 18, 30))
im = im.filter(ImageFilter.GaussianBlur(0.6))
im.save(A + "source.jpg", quality=90)

def dither(img, w=384, contrast=1.25, bright=1.05):
    g = img.convert("L")
    g = ImageEnhance.Brightness(g).enhance(bright); g = ImageEnhance.Contrast(g).enhance(contrast)
    g = g.resize((w, round(g.height * w / g.width)), Image.LANCZOS)
    return g.convert("1")
# crop box used in the mockup (x 0.12..0.88, y 0.10..0.92 of the source)
crop = im.crop((int(W*.12), int(H*.10), int(W*.88), int(H*.92)))
dither(crop).convert("L").save(A + "preview-image.png")

# 2. Text tab: real render of the text at 384 dots
lines = [("Lista do mercado", 40, True), ("qui, 03 dez · 21:40", 20, False), ("", 10, False),
         ("[ ] pão francês ×6", 26, False), ("[ ] café em grão", 26, False), ("[ ] maçã, limão, açaí", 26, False),
         ("[x] feijão + arroz", 26, False), ("[ ] pilhas AA", 26, False), ("", 10, False),
         ("— não esquecer a sacola —", 22, False)]
canvas = Image.new("L", (384, 470), 255); d = ImageDraw.Draw(canvas); y = 8
for t, s, b in lines:
    f = font(s, b)
    if t:
        tw = d.textlength(t, font=f); x = (384 - tw) / 2 if s != 26 else 8
        d.text((x, y), t, fill=0, font=f)
    y += int(s * 1.35)
d.line([(8, y + 6), (376, y + 6)], fill=0, width=2)
canvas.convert("1", dither=Image.NONE).convert("L").crop((0, 0, 384, y + 20)).save(A + "preview-text.png")

# 3. File tab: a fake A4-ish "concert ticket" PDF page (generated), plus its fit-to-width dither
P = Image.new("RGB", (1240, 1754), "white"); d = ImageDraw.Draw(P)
d.rectangle([90, 90, 1150, 1100], outline=(30, 30, 30), width=6)
d.rectangle([90, 90, 1150, 330], fill=(232, 72, 45))
d.text((140, 150), "NOITE DE SYNTH", fill="white", font=font(96, True))
d.text((140, 260), "Casa Aurora · Sala 2", fill="white", font=font(40))
for i, (k, v) in enumerate([("DATA", "12 dez 2026"), ("PORTAS", "20:00"), ("SETOR", "Pista"), ("FILA", "—")]):
    d.text((140 + (i % 2) * 500, 400 + (i // 2) * 170), k, fill=(110, 110, 110), font=font(34))
    d.text((140 + (i % 2) * 500, 445 + (i // 2) * 170), v, fill=(20, 20, 20), font=font(64, True))
random.seed(9)
for r in range(25):
    for c in range(25):
        if random.random() < .5 or (r < 7 and c < 7) or (r < 7 and c > 17) or (r > 17 and c < 7):
            d.rectangle([140 + c * 14, 760 + r * 14, 153 + c * 14, 773 + r * 14], fill=0)
d.text((560, 800), "Apresente este QR\nna entrada.", fill=(40, 40, 40), font=font(44))
d.text((90, 1200), "Termos: ingresso pessoal e intransferível. Página 1 de 1", fill=(120, 120, 120), font=font(28))
P.save(A + "file-page.png")
ticket = P.crop((70, 70, 1170, 1120))  # auto-trimmed to content
g = ticket.convert("L").resize((384, round(ticket.height*384/ticket.width)), Image.LANCZOS)
g.point(lambda v: 255 if v > 150 else 0).save(A + "preview-file.png")  # document mode: threshold, no dither
for f in ("source.jpg", "preview-image.png", "preview-text.png", "file-page.png", "preview-file.png"):
    print(f, Image.open(A + f).size)
