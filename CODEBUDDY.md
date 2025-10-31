# CODEBUDDY.md This file provides guidance to CodeBuddy Code when working with code in this repository.

## Project setup
- Install dependencies: `pip install -r requirements.txt`
- Optional uv-based launch (matches README snippet): `uv run --with fastmcp,pyserial fastmcp run serial_MCP.py`

## Common commands
- Run the MCP server locally: `python serial_MCP.py`
- Exercise MCP tool signatures and schema dumps: `python test_mcp_params.py`
- Start the server with logging to stderr plus rotation via uv: `uv run --with fastmcp,pyserial fastmcp run serial_MCP.py`

## Architecture overview
- `serial_MCP.py` hosts everything: a `FastMCP` server definition plus a long-lived `SerialClient` managing async serial I/O, buffering, and tool implementations.
  - `SerialClient` (`serial_MCP.py:124-414`) wraps pyserial, keeps shared state in an asyncio-friendly way (locks, receive loop), and exposes helpers for init, send, read, close, and port discovery.
  - `ServerState` (`serial_MCP.py:64-108`) tracks global connection metadata, last error, and cached port listings; tool responses pull from this shared object.
  - The MCP tool decorators at the bottom (`serial_MCP.py:621-1243`) map directly to operations (`init_serial`, `send_message`, `send_hex`, `read_message`, `list_serial_ports`, etc.), each using `SerialClient` plus additional response-shaping logic.
  - Startup (`serial_MCP.py:1245-1269`) prints availability diagnostics to stderr before calling `mcp.run()`.
- `test_mcp_params.py` offers ad-hoc inspection utilities for tool signatures and for instantiating Pydantic inputs when needed.

## Configuration notes
- Environment variables consumed during init: `SERIAL_PORT`, `SERIAL_BAUD_RATE`, `SERIAL_BUFFER_LENGTH` (`serial_MCP.py:48-56`, `serial_MCP.py:975-1000`).
- Logs write to `logs/serial_MCP.log` automatically; the directory is created on startup (`serial_MCP.py:21-37`).
- `CLAUDE_CODE_SETUP.md` documents the expected Claude Desktop `mcpServers` configuration, including Python vs. uv launcher variants and required env entries.
- `PARAMETER_FIX.md` summarizes the flattened FastMCP parameter style—keep new tools consistent with the existing positional/keyword signature approach.
