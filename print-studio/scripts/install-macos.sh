#!/bin/sh
# Build and install Print Studio as a per-user launchd service, exposed on the tailnet with `tailscale serve`.
# Re-run to upgrade; the port and settings in the config file are kept.
set -eu
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
LABEL=dev.print-studio
BIN="$HOME/.local/bin/print-studio"
CONF_DIR="$HOME/Library/Application Support/print-studio"
CONF="$CONF_DIR/config.toml"
PLIST="$HOME/Library/LaunchAgents/$LABEL.plist"
LOG="$HOME/Library/Logs/print-studio.log"
TS=/Applications/Tailscale.app/Contents/MacOS/Tailscale
command -v tailscale >/dev/null 2>&1 && TS=$(command -v tailscale)

echo "==> building web UI (trunk) and service (cargo)"
(cd "$ROOT/web" && trunk build --release)
touch "$ROOT/crates/server/src/server.rs"   # re-embed web/dist
(cd "$ROOT" && cargo build --release -p print-studio)
mkdir -p "$(dirname "$BIN")" "$CONF_DIR" "$(dirname "$PLIST")"
install -m 0755 "$ROOT/target/release/print-studio" "$BIN"

if [ -f "$CONF" ] && grep -q '^port' "$CONF"; then
  PORT=$(sed -n 's/^port *= *\([0-9]*\).*/\1/p' "$CONF")
else
  # random free port that nothing listens on
  while :; do
    PORT=$(( 20000 + $(od -An -N2 -tu2 /dev/urandom | tr -d ' ') % 20000 ))
    lsof -iTCP:"$PORT" -sTCP:LISTEN >/dev/null 2>&1 || break
  done
  : "${PRINTER_ADDRESS:?set PRINTER_ADDRESS=AA:BB:CC:DD:EE:FF (the printer Bluetooth address) for the first install}"
  DNS=$("$TS" status --self --json 2>/dev/null | sed -n 's/.*"DNSName": *"\([^"]*\)\.".*/\1/p' | head -1)
  cat > "$CONF" <<CONF
# Print Studio — MO-5812 print service
bind = "127.0.0.1"
port = $PORT
public_url = "https://$DNS:$PORT"
printer = "bluetooth"
address = "$PRINTER_ADDRESS"
channel = 1

[settings]
x_offset = 0
idle_secs = 30
CONF
fi

cat > "$PLIST" <<PL
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>$LABEL</string>
  <key>ProgramArguments</key><array><string>$BIN</string><string>serve</string></array>
  <key>EnvironmentVariables</key><dict>
    <key>PATH</key><string>/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin</string>
    <key>RUST_LOG</key><string>info</string>
  </dict>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>ThrottleInterval</key><integer>5</integer>
  <key>ProcessType</key><string>Interactive</string>
  <key>StandardOutPath</key><string>$LOG</string>
  <key>StandardErrorPath</key><string>$LOG</string>
</dict></plist>
PL

echo "==> (re)starting launchd service $LABEL"
launchctl bootout "gui/$(id -u)/$LABEL" 2>/dev/null || true
sleep 1
launchctl bootstrap "gui/$(id -u)" "$PLIST"

echo "==> exposing on the tailnet: https port $PORT -> 127.0.0.1:$PORT"
"$TS" serve --bg --https="$PORT" "http://127.0.0.1:$PORT"

for i in 1 2 3 4 5 6 7 8 9 10; do curl -fsS "http://127.0.0.1:$PORT/api/info" >/dev/null 2>&1 && break; sleep 1; done
echo
echo "Print Studio is running."
echo "  local:   http://127.0.0.1:$PORT"
echo "  tailnet: $(sed -n 's/^public_url *= *"\(.*\)"/\1/p' "$CONF")"
echo "  config:  $CONF"
echo "  logs:    $LOG"
