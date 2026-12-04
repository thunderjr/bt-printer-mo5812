# Print Studio — UI design (MO-5812 print service)

Open `print-studio.fig` in OpenPencil (page **Print Studio**). PNGs in `exports/`.

| Frame | What it shows |
|---|---|
| Print Studio — Image | Crop locked to 384 dots wide, fit-to-width, brightness/contrast/gamma/sharpen, dithering mode, recent prints |
| Print Studio — Text | Rendered vs printer-font mode, 384-dot column guide in the editor, CP1252 encoding check, inserts (QR, barcode, date), templates |
| Print Studio — File | Format detection (PDF/PNG/JPG/HEIC/WEBP/SVG/TXT/MD/raw ESC/POS), auto-trim to content bounds, scale to 48 mm, small-text warning, curl/API hint |
| Print Studio — Phone | Same flow on a phone over the tailnet: glass tab bar + separate Print button, adjust sheet |

Style: Liquid Glass. Content (source, editor, paper) sits on the base layer; toolbar, tabs, inspector,
stage tools and print bar are glass floating above it. Color is used only for the Print action, the
selection and status.

Preview rules shown in every tab: paper is 58 mm = 464 px, printable 384 dots = 48 mm at 1 dot = 1 px,
dashed blue print area, **X offset −3 dots** calibration (content was printing slightly left),
stats (dots, mm, time at ~175 rows/s, bytes) and live printer status from `DLE EOT`.

The previews are real: `make_assets.py` generates the source images and runs the same pipeline the
service will (resize to 384, Floyd–Steinberg for photos, threshold for documents, text rendered at 384 dots).

Rebuild: `src/render.sh <screen>.jsx x y [replace_id]` renders `src/prelude.jsx` + the screen into the open document
(needs the OpenPencil app running; `bunx @open-pencil/cli`). Image fills are then set with `set_image_fill`
from `assets/` (fills written in JSX don't render).
