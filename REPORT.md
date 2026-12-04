# MO-5812 thermal printer — macOS tests, 2026-12-03

Goal: learn what a future Rust print service (Linux + macOS, web UI, CLI, API, on the
tailnet) needs to know. An earlier run on a Debian server (USB CSR-clone dongle, printer in another room) is summarized in the comparison below.

## Environment

| Item | Value |
|---|---|
| Host | MacBook Air M4, macOS 27.0.1 (26A434), internal Bluetooth BCM_4388C2 |
| Stack | Python 3.13 venv + `pyobjc-framework-IOBluetooth`, Pillow. No Homebrew, no sudo |
| Printer | MO-5812, `XX:XX:XX:XX:XX:XX`, class `0x042680`, maker `HAOYIN`, firmware `2.38` (from `GS I`) |
| Distance | Same room, RSSI about −49 dBm |

## Pairing and transport on macOS

- Python on macOS has no `AF_BLUETOOTH`. RFCOMM works through **IOBluetooth**
  (`IOBluetoothDevice.openRFCOMMChannelSync_withChannelID_delegate_`).
- Inquiry found the printer in **3 s**. SDP shows one Serial Port service on **RFCOMM channel 1**.
- **No explicit pairing is needed.** Opening RFCOMM channel 1 on an unpaired device paired it
  silently (SSP, no PIN, no dialog). `IOBluetoothDevicePair` from code got no callbacks
  in 60 s; not needed.
- **No `/dev/cu.*` serial port** is created by macOS for it. A service can't just open a TTY;
  it must use IOBluetooth (or a paired-in-Settings serial port, not tested).
- RFCOMM MTU: **255 bytes**. `writeSync` of larger buffers is chunked to MTU.

## Results

### Connect time and reliability (near, 30 s interval, no printing)

| Run | Attempts | OK | Open time |
|---|---|---|---|
| First text print | 1 | 1 | 1.65 s (includes implicit pairing) |
| Probe near ×12 | 12 | **12** | 0.60–1.15 s (avg ~0.86) |
| Retry ×6 (5 s) | 6 | 5 | 0.51–0.92 s; the 1 failure was another client holding the link |
| All other opens | ~8 | 8 | 0.70–1.67 s |

No `Host is down`-type failures on the Mac. The Mac's RSSI reading stayed at −49 every time, so it's probably a cached value; it's not useful as a live signal.

### Single connection

While one client is connected, a second `open` fails after ~3 s with IOReturn `0xe00002bc`.
The Debian server saw the equivalent `Device or resource busy`. **The service must own the printer
exclusively** and serialize jobs; tools must go through the service, not open RFCOMM themselves.

### Print limits (checked on paper by photo)

| Test | Bands | Pause | Bytes | Send time | Paper |
|---|---|---|---|---|---|
| Ruler/gradient/checker 384 wide | 24 rows | 0.12 s | 8.9 KB | 1.0 s | Full 384 dots visible, both edges; dithering clean |
| Tall 384×1500 | 24 rows | **0** | 72.5 KB | 8.6 s (8.4 KB/s) | All 15 stripes, no loss |
| Tall 384×600 | 255 rows | **0** | 28.8 KB | 0.4 s (72 KB/s) | All 6 stripes; one tiny hairline gap (head, not data) |

- Print width: **384 dots = 48 mm** of the 58 mm paper. Content sits **slightly left of centre**
  (observed by the user): the service needs a configurable X offset.
- Pauses between bands are **not needed**: RFCOMM credit flow control throttles the sender;
  the printer buffers at least ~29 KB. Physical speed ≈ **175 rows/s ≈ 22 mm/s**.
- `GS v 0` raster with 48-byte rows works; band size 24–255 rows both fine.
- Status replies come back immediately, even while a print is running, so a `DLE EOT` reply doesn't mean "finished printing".
  Estimate completion from rows ÷ ~175 rows/s.

### Text encoding (`ESC t n`)

| Table | Result for `ação é ç ÃÇÉ õ ú à` |
|---|---|
| default / t0 CP437 | `ã õ Ã` missing (`?`) |
| t2 CP850 | ✅ |
| t3 CP860 | ✅ |
| t16 CP1252 | ✅ |
| t19 CP858 | ✅ |
| GBK mode (`FS &`) | broken |
| raw UTF-8 | garbage |

Use **`ESC t 16` + CP1252** (covers PT-BR fully, simplest mapping from Unicode), sending `FS .`
first to cancel any Chinese mode. Anything outside CP1252 (emoji, etc.) → render as image.

### Status queries

Answered immediately over the same channel:

| State | DLE EOT 1 | EOT 2 | EOT 3 | EOT 4 | GS r 1 |
|---|---|---|---|---|---|
| Normal | `12` | `12` | `12` | `12` | `00` |
| Cover open | `1a` (offline) | `32` (paper-end stop) | `12` | `72` (paper end) | `0c` |
| No paper, cover closed | `1a` | `32` | `12` | `72` | `00` |
| Recovery after closing | normal within ~2 s | | | | |

- **Cover open and no paper look the same** (cover-open bit in EOT 2 is never set). Report as
  "offline: cover open or out of paper".
- Practical check: `DLE EOT 1` bit 3 (`0x08`) = offline; `DLE EOT 4` bits 5–6 (`0x60`) = paper end.
- `GS I`: `0x41` → `_2.38`, `0x42` → `_HAOYIN`, `0x43` → `_PRINTER` (model name is generic).
- `DLE EOT 3` (error) never changed.

### Not done / pending

- **Distance test** (other room): skipped at user's request. On the Mac, nearby, the instability seen on the Debian server didn't happen, which points to distance or the CSR-clone dongle rather than the printer, but that isn't proven.
- RSSI on macOS: `rawRSSI()` looked cached; a live reading needs `readRSSIForDevice` on the
  host controller (not tried).

### Idle behaviour

| When | Printer untouched for | Result |
|---|---|---|
| Single probe | ~14 min | connected in 1.06 s |
| Rust service, first connect after launch | a few minutes | connected, but took 16.7 s |
| Rust service, reconnects | 30 s–5 min | 0.57–1.6 s |
| 6 probes, 30 s apart (`probe-after-use.csv`) | ~1 min (right after printing) | 6/6 ok, 0.59–1.51 s |

Nearby, the Mac never saw the "stops answering after a few minutes" failure from the Debian server.
Idle periods of hours were not measured.

## Comparison with the Debian server

| | Debian server (CSR-clone dongle, other room) | Mac (internal BT, same room) |
|---|---|---|
| Discovery | Intermittent; minutes | 3 s |
| Pairing | `bluetoothctl`, flaky | Implicit on first RFCOMM open |
| Transport | `socket(AF_BLUETOOTH, RFCOMM)`, ch 1 | IOBluetooth RFCOMM, ch 1 |
| Connect | Frequent `Host is down`, ~45 s after reboot | 100% OK, 0.5–1.7 s |
| Image | 24-row bands + 0.12 s pause | No pause needed |

## Recommendations for the Rust service

- **Transport trait** with two backends:
  - Linux: RFCOMM socket (`bluer` crate's `rfcomm` module, or raw `libc` `AF_BLUETOOTH`), channel 1.
  - macOS: IOBluetooth via `objc2-io-bluetooth`; requires a run loop thread and the app's
    Bluetooth TCC permission.
  - Optional: a TCP raw backend for testing (dump bytes to a file / fake printer).
- **One printer actor**: single owner of the connection, job queue, no concurrent opens.
- **Connection policy**: connect on demand, 10 s timeout, retry ×3 with backoff (1, 3, 8 s);
  close after an idle timeout of about 30–60 s. On Linux, after a timeout, force `disconnect` to clear the stuck ACL link.
  No keep-alive: up to ~15 min idle the printer reconnects in about a second; reconnect on demand with retries.
- **Rendering**: everything is rendered server-side to a 384-px-wide 1-bit image (Floyd–Steinberg)
  for WYSIWYG with the web UI; text-mode ESC/POS (CP1252) only as a fast path for plain text.
  Bands of 255 rows, no sleeps; rely on flow control.
- **Calibration**: X offset (dots) and density/threshold in config.
- **Status API**: query `DLE EOT 1/4` before and after each job; map to
  `ready | offline (cover/paper) | unreachable | busy`.
- **API validation**: width ≤ 384 px; max height configurable (e.g. 4000 rows ≈ 50 cm ≈ 23 s);
  reject empty jobs; text auto-wrapped at 32 chars (Font A, 12×24) or 42 chars (Font B).

## Scripts (this folder)

| File | Purpose |
|---|---|
| `mo5812.py` | macOS IOBluetooth RFCOMM transport (open/write/read/close) |
| `scan.py` | BR/EDR inquiry |
| `pair.py` | Explicit pairing attempt (got no callbacks; not needed) + SDP channel lookup |
| `t_text.py` | One text line |
| `t_status.py`, `t_statuswatch.py` | Status/ID queries, live status watch |
| `probe.py` | Open/close reliability probe → `probe-<label>.csv` |
| `raster.py`, `t_image.py` | Generated test patterns → `GS v 0` bands, timing |
| `t_charset.py` | Code page test |

Run with `.venv/bin/python <script>` (venv: `uv venv && uv pip install pyobjc-framework-IOBluetooth pillow`).
