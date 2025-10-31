#!/usr/bin/env bash
# Author: serial-mcp maintainers
# Description: Create/enable a systemd --user service wrapping start-socat-bridge.sh

set -euo pipefail

function usage() {
  cat <<'EOF'
Usage: setup-socat-service.sh --alias NAME --tcp-port PORT [options]

Options:
  --alias NAME        Logical alias (used in service/unit names)
  --tcp-port PORT     TCP port exposed by hub4com/com2tcp
  --link PATH         Local PTY symlink (default: $HOME/tty<ALIAS>)
  --host HOST         Windows host IP (auto-detected if omitted)
  --log FILE          Log file path (default: ~/.local/share/serial-mcp/logs/socat-<alias>.log)
  --service-dir DIR   systemd user dir (default: ~/.config/systemd/user)
  --dry-run           Print service file without enabling
  -h, --help          Show this message

Example:
  ./scripts/setup-socat-service.sh --alias COM12 --tcp-port 1234
EOF
}

ALIAS=""
TCP_PORT=""
LINK=""
HOST=""
LOG_FILE=""
SERVICE_DIR="$HOME/.config/systemd/user"
DRY_RUN=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --alias)
      ALIAS="$2"; shift 2 ;;
    --tcp-port)
      TCP_PORT="$2"; shift 2 ;;
    --link)
      LINK="$2"; shift 2 ;;
    --host)
      HOST="$2"; shift 2 ;;
    --log)
      LOG_FILE="$2"; shift 2 ;;
    --service-dir)
      SERVICE_DIR="$2"; shift 2 ;;
    --dry-run)
      DRY_RUN=1; shift ;;
    -h|--help)
      usage; exit 0 ;;
    *)
      echo "Unknown option: $1" >&2
      usage; exit 1 ;;
  esac
done

if [[ -z "$ALIAS" || -z "$TCP_PORT" ]]; then
  echo "[error] --alias and --tcp-port are required" >&2
  usage
  exit 1
fi

ALIAS_SANITIZED="${ALIAS//[^a-zA-Z0-9_-]/_}"
UNIT_NAME="serial-bridge-${ALIAS_SANITIZED}.service"

if [[ -z "$LINK" ]]; then
  LINK="$HOME/tty${ALIAS_SANITIZED}"
fi

if [[ -z "$HOST" ]]; then
  HOST=$(ip route | awk '/^default/{print $3}' | head -n1)
fi

if [[ -z "$HOST" ]]; then
  echo "[error] unable to detect Windows host IP; use --host" >&2
  exit 1
fi

if [[ -z "$LOG_FILE" ]]; then
  LOG_FILE="$HOME/.local/share/serial-mcp/logs/socat-${ALIAS_SANITIZED}.log"
fi

mkdir -p "$SERVICE_DIR"
mkdir -p "$(dirname "$LOG_FILE")"

START_SCRIPT="$(cd "$(dirname "$0")" && pwd)/start-socat-bridge.sh"
if [[ ! -x "$START_SCRIPT" ]]; then
  echo "[error] start-socat-bridge.sh not found or not executable at $START_SCRIPT" >&2
  exit 1
fi

cat <<EOF > "$SERVICE_DIR/$UNIT_NAME"
[Unit]
Description=serial-mcp socat bridge for $ALIAS_SANITIZED
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
ExecStart=$START_SCRIPT --tcp-host $HOST --tcp-port $TCP_PORT --link $LINK --log-file $LOG_FILE --pid-file /tmp/socat-${ALIAS_SANITIZED}.pid --foreground
Restart=always
RestartSec=3

[Install]
WantedBy=default.target
EOF

echo "[info] systemd user unit written to $SERVICE_DIR/$UNIT_NAME"

if [[ $DRY_RUN -eq 1 ]]; then
  echo "[dry-run] not enabling service"
  exit 0
fi

systemctl --user daemon-reload
systemctl --user enable "$UNIT_NAME"
systemctl --user restart "$UNIT_NAME"

echo "[info] service $UNIT_NAME enabled and started"
echo "  alias:  $ALIAS"
echo "  link:   $LINK"
echo "  host:   $HOST"
echo "  port:   $TCP_PORT"
echo "  logs:   $LOG_FILE"
