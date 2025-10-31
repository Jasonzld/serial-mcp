#!/usr/bin/env python3
"""Interactive setup wizard for serial-mcp deployment."""

import os
import platform
import subprocess
import sys


def is_windows() -> bool:
    return os.name == "nt"


def prompt(question: str, default: str | None = None) -> str:
    if default:
        q = f"{question} [{default}]: "
    else:
        q = f"{question}: "
    ans = input(q).strip()
    return ans or (default or "")


def run(cmd: list[str]) -> None:
    print("[wizard] running:", " ".join(cmd))
    subprocess.run(cmd, check=True)


def main() -> None:
    print("serial-mcp setup wizard")
    print("Detected platform:", platform.system())
    if is_windows():
        hub_dir = prompt("Path to hub4com directory", "D:/software/hub4com")
        com_ports = prompt("Comma separated COM ports", "COM12")
        baud_rates = prompt("Comma separated baud rates (optional)", "")
        start_port = prompt("Starting TCP port", "1234")
        mcp_out = prompt("MCP config output path", f"{os.environ['USERPROFILE']}\\.config\\serial-mcp\\serial-mcp.json")

        script = os.path.join(os.path.dirname(__file__), "windows", "setup-all.ps1")
        args = [
            "powershell.exe",
            "-NoLogo",
            "-NoProfile",
            "-File",
            script,
            "-ComPorts",
            com_ports,
            "-StartTcpPort",
            start_port,
            "-Hub4ComDir",
            hub_dir,
            "-McpOutput",
            mcp_out,
        ]
        if baud_rates:
            args.extend(["-BaudRates", baud_rates])
        run(args)
    else:
        device = prompt("Serial device/path", os.path.expanduser("~/ttyCOM12"))
        alias = prompt("Alias", "COM12")
        tcp_port = prompt("TCP port", "1234")
        host = prompt("Windows host IP (blank for auto)", "")
        mcp_out = prompt("MCP config output (blank=stdout)", "")

        script = os.path.join(os.path.dirname(__file__), "install-all.sh")
        args = [script, "--device", device, "--alias", alias, "--tcp-port", tcp_port]
        if host:
            args.extend(["--tcp-host", host])
        if mcp_out:
            args.extend(["--mcp-output", mcp_out])
        run(args)

    print("Wizard finished. You can rerun scripts for more ports as needed.")


if __name__ == "__main__":
    main()
