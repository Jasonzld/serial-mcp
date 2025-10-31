#!/usr/bin/env python3
"""Generate MCP configuration snippet for serial-mcp-rs."""

import argparse
import json
import os
import sys


def parse_port_spec(spec: str) -> str:
    # allow bare device
    if "=" not in spec:
        return spec.strip()
    return spec.strip()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--command", default=os.path.expanduser("~/.local/bin/serial-mcp-rs"), help="Path to serial-mcp-rs executable")
    parser.add_argument("--name", default="serial-mcp", help="Server name in MCP config")
    parser.add_argument("--output", help="Write JSON to file instead of stdout")
    parser.add_argument("--port-config", action="append", default=[], help="Port spec (can repeat). Example alias=COM12,port=/home/user/ttyCOM12,baud=115200")
    parser.add_argument("--extra-arg", action="append", default=[], help="Additional CLI arg (e.g. --baud)")
    args = parser.parse_args()

    server = {
        "command": os.path.abspath(os.path.expanduser(args.command)),
    }

    cmd_args: list[str] = []
    for spec in args.port_config:
        spec_clean = parse_port_spec(spec)
        if not spec_clean:
            continue
        cmd_args.extend(["--port-config", spec_clean])

    cmd_args.extend(args.extra_arg)

    if cmd_args:
        server["args"] = cmd_args

    config = {
        "mcpServers": {
            args.name: server
        }
    }

    output_text = json.dumps(config, indent=2)

    if args.output:
        with open(args.output, "w", encoding="utf-8") as f:
            f.write(output_text)
            f.write("\n")
        print(f"Wrote MCP config to {args.output}")
    else:
        print(output_text)


if __name__ == "__main__":
    main()
