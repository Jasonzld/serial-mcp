#!/usr/bin/env bash
# Combined installer for WSL/Linux:
# 1. Build & install serial-mcp-rs
# 2. Configure socat bridge as systemd --user service
# 3. Generate MCP config snippet

set -euo pipefail

function usage() {
  cat <<'EOF'
Usage: install-all.sh [options]

Options:
  --alias NAME        Logical alias for the serial port (default: value of --device)
  --device PATH       Serial device or PTTY path (required)
  --tcp-port PORT     TCP port exposed by Windows hub4com (default: 1234)
  --tcp-host HOST     Windows host IP (auto-detected if omitted)
  --baud BAUD         Baud rate (default: 115200)
  --buffer N          Buffer length (default: 200)
  --link PATH         Pseudo-terminal symlink (default: $HOME/tty<alias>)
  --mcp-name NAME     MCP server name (default: serial-mcp)
  --mcp-output FILE   Output JSON (default: stdout)
  --no-service        Do not create systemd --user service
  --no-config         Do not generate MCP config
  -h, --help          Show this help

Example:
  ./scripts/install-all.sh \
    --device /home/you/ttyCOM12 \
    --alias COM12 \
    --tcp-port 1234
EOF
}

ALIAS=""
DEVICE=""
TCP_PORT=1234
TCP_HOST=""
BAUD=115200
BUFFER=200
LINK=""
MCP_NAME="serial-mcp"
MCP_OUTPUT=""
CREATE_SERVICE=1
CREATE_CONFIG=1

while [[ $# -gt 0 ]]; do
  case "$1" in
    --alias)
      ALIAS="$2"; shift 2 ;;
    --device)
      DEVICE="$2"; shift 2 ;;
    --tcp-port)
      TCP_PORT="$2"; shift 2 ;;
    --tcp-host)
      TCP_HOST="$2"; shift 2 ;;
    --baud)
      BAUD="$2"; shift 2 ;;
    --buffer)
      BUFFER="$2"; shift 2 ;;
    --link)
      LINK="$2"; shift 2 ;;
    --mcp-name)
      MCP_NAME="$2"; shift 2 ;;
    --mcp-output)
      MCP_OUTPUT="$2"; shift 2 ;;
    --no-service)
      CREATE_SERVICE=0; shift ;;
    --no-config)
      CREATE_CONFIG=0; shift ;;
    -h|--help)
      usage; exit 0 ;;
    *)
      echo "Unknown option: $1" >&2
      usage
      exit 1 ;;
  esac
done

if [[ -z "$DEVICE" ]]; then
  echo "[error] --device is required" >&2
  usage
  exit 1
fi

if [[ -z "$ALIAS" ]]; then
  ALIAS="$DEVICE"
fi

if [[ -z "$LINK" ]]; then
  ALIAS_SANITIZED=${ALIAS//[^a-zA-Z0-9_-]/_}
  LINK="$HOME/tty${ALIAS_SANITIZED}"
fi

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

echo "[1/3] Installing serial-mcp-rs"
"$SCRIPT_DIR/install-wsl.sh"

if [[ $CREATE_SERVICE -eq 1 ]]; then
  echo "[2/3] Setting up socat bridge service"
  SERVICE_ARGS=("$SCRIPT_DIR/setup-socat-service.sh" --alias "$ALIAS" --tcp-port "$TCP_PORT" --link "$LINK")
  [[ -n "$TCP_HOST" ]] && SERVICE_ARGS+=(--tcp-host "$TCP_HOST")
  "${SERVICE_ARGS[@]}"
else
  echo "[info] Skipping systemd service setup"
fi

if [[ $CREATE_CONFIG -eq 1 ]]; then
  echo "[3/3] Generating MCP configuration snippet"
  CONFIG_ARGS=("$SCRIPT_DIR/generate-mcp-config.py" \
    --command "$HOME/.local/bin/serial-mcp-rs" \
    --name "$MCP_NAME" \
    --port-config "alias=$ALIAS,port=$DEVICE,baud=$BAUD,buffer=$BUFFER"
  )
  if [[ -n "$MCP_OUTPUT" ]]; then
    mkdir -p "$(dirname "$MCP_OUTPUT")"
    CONFIG_ARGS+=(--output "$MCP_OUTPUT")
  fi
  "${CONFIG_ARGS[@]}"
else
  echo "[info] Skipping MCP config generation"
fi

cat <<EOF

Done.
- serial-mcp-rs installed to: $HOME/.local/bin/serial-mcp-rs
- Alias:     $ALIAS
- Device:    $DEVICE
- Bridge:    tcp://
EOF
if [[ -n "$TCP_HOST" ]]; then
  echo "             $TCP_HOST:$TCP_PORT (host override)"
else
  echo "             <detected-host>:$TCP_PORT"
fi
echo "- Symlink:   $LINK"
if [[ $CREATE_SERVICE -eq 1 ]]; then
  echo "- systemd --user service serial-bridge-${ALIAS//[^a-zA-Z0-9_-]/_}.service enabled"
fi
if [[ $CREATE_CONFIG -eq 1 ]]; then
  if [[ -n "$MCP_OUTPUT" ]]; then
    echo "- MCP config written to $MCP_OUTPUT"
  else
    echo "- MCP config printed above"
  fi
fi
echo "
Next steps:
  - 在 Windows 上运行 scripts\windows\start-serial-bridge.ps1 或 register-serial-bridge-task.ps1
  - 在 MCP 客户端中引入上述配置即可使用 serial-mcp-rs"
