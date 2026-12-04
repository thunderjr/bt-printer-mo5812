# Print Studio

Print images, text and files on the **MO-5812** 58 mm Bluetooth thermal printer, from a web UI,
a CLI or an HTTP API. One Rust binary (`print-studio`) runs the service and is also the CLI.
The UI is a Yew (WebAssembly) app embedded in the binary.

On macOS it runs as a launchd service on a random local port, exposed to your tailnet with `tailscale serve`
(`https://<machine>.<tailnet>.ts.net:<port>`).

## Layout

| Path | What |
|---|---|
| `crates/api` | Types shared by server, CLI and web (`JobOptions`, `PreviewResponse`, …) |
| `crates/core` | Pipeline: decode (PNG/JPEG/WEBP/GIF/BMP/TIFF, PDF via poppler, HEIC via sips, SVG via resvg, TXT/MD, raw ESC/POS) → crop/rotate/fit to 384 dots → levels/brightness/contrast/gamma/sharpen → Floyd–Steinberg / Atkinson / threshold / ordered → ESC/POS `GS v 0`. Text rendered with system fonts (cosmic-text) or sent in the printer font as CP1252 |
| `crates/printer` | Transports (macOS IOBluetooth RFCOMM, Linux RFCOMM socket, mock) and the single-owner printer worker: queue, retries (3 tries, 0/2/5 s), status via `DLE EOT 1/4` before each job, link closed after `idle_secs` |
| `crates/server` | `print-studio` binary: axum API + embedded UI + CLI |
| `web` | Yew UI (Liquid Glass design from `../design`) |
| `scripts/install-macos.sh` | Build + install + launchd + `tailscale serve` (re-run to upgrade) |
| `scripts/print-studio.service` | systemd user unit for Linux |

## CLI

```sh
print-studio print photo.jpg                     # waits until printed
print-studio print ticket.pdf --page 2 --boost
print-studio print --text "# Lista\n[ ] café\n---\nobrigado" --size 30
echo "hello" | print-studio print -
tail -f app.log | print-studio print - --follow       # stream: print lines as they arrive, Ctrl-C to finish
print-studio print photo.jpg --dither atkinson --contrast 20 --preview out.png   # preview only
print-studio status | jobs | test-page | config
print-studio render file.pdf -o preview.png        # local, no service
```
From another machine: `PRINT_STUDIO_URL=https://<machine>.<tailnet>.ts.net:<port> print-studio print …`.

## API

| Method | Path | |
|---|---|---|
| GET | `/api/status?refresh=1` | Printer state (`ready/offline/unreachable/printing/unknown`). Without `refresh` it never touches the printer |
| GET | `/api/info`, `/api/fonts` | Server info + settings; font families |
| GET/PUT | `/api/settings` | `{ "x_offset": 0, "idle_secs": 30 }` (offset ±64 dots, + = right) |
| POST | `/api/uploads` | multipart `file` → `UploadInfo` (format, size, pages, detected photo/document/text/raw, content bounds, suggested options) |
| GET | `/api/uploads/{id}/source?page=N` | JPEG of the source for cropping |
| POST | `/api/preview` | `{upload_id?, options}` → 1-bit PNG data URL + size, bytes, time, warnings |
| POST | `/api/print?wait=1` | JSON `{upload_id?, options}` **or** multipart `file` / `text` / `options` (JSON) / simple fields (`fit, width, dither, threshold, brightness, contrast, gamma, rotate, invert, trim, boost, page, size, font, bold, align, printer_font, copies, feed, title`) |
| POST | `/api/test-page` | Calibration page (borders + ruler) |
| GET | `/api/jobs`, `/api/jobs/{id}`, `/api/jobs/{id}/preview.png` | History (last 100, persisted) |
| POST | `/api/jobs/{id}/reprint` | |

```sh
curl -F file=@photo.jpg -F dither=atkinson "https://<machine>.<tailnet>.ts.net:<port>/api/print?wait=1"
curl -F 'text=Olá ✓' -F size=40 -F align=center https://<machine>.<tailnet>.ts.net:<port>/api/print
```

## Operations (macOS)

- Service: `launchctl kickstart -k gui/$(id -u)/dev.print-studio` · logs `~/Library/Logs/print-studio.log`
- Config: `~/Library/Application Support/print-studio/config.toml` (port, printer address, offset). Data/history next to it.
- Tailnet: `tailscale serve --https=<port> off` removes the exposure. The service itself only listens on 127.0.0.1.
- Stop: `launchctl bootout gui/$(id -u)/dev.print-studio`
- Install: `PRINTER_ADDRESS=AA:BB:CC:DD:EE:FF ./scripts/install-macos.sh` (find the address with `../scan.py`). Upgrade: re-run it; port and settings are kept.
- Dev: `cd web && trunk build`, then `cargo run -p print-studio -- serve --mock --port 18765`.

## Notes from the hardware tests (../REPORT.md)

- macOS: IOBluetooth must run on the **main thread** (run loop); on a background thread `openRFCOMMChannelSync` fails with `0xe00002bc`.
  The worker owns the main thread; HTTP runs on another. The first connect after process start can take ~15 s; later ones 0.5–1 s.
- One connection at a time: everything goes through the service queue.
- No pauses needed between raster bands; RFCOMM flow control paces the sender (~175 rows/s on paper).
- Cover open and no paper report the same (`DLE EOT 1` bit 3); jobs fail fast with "cover open or out of paper".
