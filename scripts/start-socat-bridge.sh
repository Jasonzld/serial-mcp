#!/usr/bin/env bash
# Helper to start a persistent socat bridge inside WSL/Linux.

set -euo pipefail

function usage() {
  cat <<'EOF'
Usage: start-socat-bridge.sh [options]

Options:
  --tcp-host HOST        Windows host IP (default: auto-detect via default route)
  --tcp-port PORT        TCP port exposed by hub4com/com2tcp (default: 1234)
  --link PATH            Path of the pseudo TTY to create (default: $HOME/ttyCOM)
  --log-file FILE        Redirect socat output to FILE (default: /tmp/socat-bridge.log)
  --pid-file FILE        Write background pid to FILE (default: /tmp/socat-bridge.pid)
  --foreground           Run socat in foreground (no nohup/background)
  -h, --help             Show this help message

Example:
  start-socat-bridge.sh --tcp-port 1234 --link $HOME/ttyCOM12

EOF
}

TCP_PORT=1234
TTY_LINK="$HOME/ttyCOM"
LOG_FILE="/tmp/socat-bridge.log"
PID_FILE="/tmp/socat-bridge.pid"
FOREGROUND=0
TCP_HOST=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --tcp-host)
      TCP_HOST="$2"; shift 2 ;;
    --tcp-port)
      TCP_PORT="$2"; shift 2 ;;
    --link)
      TTY_LINK="$2"; shift 2 ;;
    --log-file)
      LOG_FILE="$2"; shift 2 ;;
    --pid-file)
      PID_FILE="$2"; shift 2 ;;
    --foreground)
      FOREGROUND=1; shift ;;
    -h|--help)
      usage; exit 0 ;;
    *)
      echo "Unknown option: $1" >&2
      usage; exit 1 ;;
  esac
done

if [[ -z "$TCP_HOST" ]]; then
  TCP_HOST=$(ip route | awk '/^default/{print $3}' | head -n1)
fi

if [[ -z "$TCP_HOST" ]]; then
  echo "[error] unable to detect Windows host IP. Use --tcp-host manually." >&2
  exit 1
fi

CMD=(socat pty,link="$TTY_LINK",raw,echo=0 tcp:"$TCP_HOST":$TCP_PORT)

if [[ $FOREGROUND -eq 1 ]]; then
    echo "[socat] starting in foreground: ${CMD[*]}"
    exec "${CMD[@]}"
else
    echo "[socat] starting in background: ${CMD[*]}"
    nohup "${CMD[@]}" >"$LOG_FILE" 2>&1 &
    echo $! > "$PID_FILE"
    echo "PID saved to $PID_FILE, logs in $LOG_FILE"
fi
