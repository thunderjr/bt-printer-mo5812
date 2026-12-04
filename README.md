# MO-5812 Bluetooth thermal printer

Tests, design and the Print Studio service for a 58 mm MO-5812 (HAOYIN) Bluetooth printer.

| Path | What |
|---|---|
| `REPORT.md` | Hardware tests from macOS: pairing, RFCOMM, limits, encoding, status bytes |
| `*.py` | Python/IOBluetooth test scripts used for the report (`uv venv .venv && uv pip install pyobjc-framework-IOBluetooth pillow`) |
| `design/` | OpenPencil design of the web UI (Liquid Glass) and its exports |
| `print-studio/` | The Rust service: web UI (Yew), HTTP API and CLI. See `print-studio/README.md` |
