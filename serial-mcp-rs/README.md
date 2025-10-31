serial-mcp-rs
=============

概述
- Rust 异步串口 MCP 服务，使用 tokio + tokio-serial + rmcp。
- 与 Python 版 JSON 输出尽量对齐：success/status/mode/ports/messages 等字段一致。

快速开始
- 依赖：Rust 1.74+，Cargo；或直接在 Claude Desktop 作为 MCP 进程使用（stdio）。
- 环境变量（全部可选）：
  - `SERIAL_PORT`：默认空
  - `SERIAL_BAUD_RATE`：默认 9600
  - `SERIAL_BUFFER_LENGTH`：默认 100
  - `SERIAL_FLUSH`：`always|on-demand|never`（默认 `on-demand`）
  - `SERIAL_BINARY_MAX`：二进制消息 JSON 截断上限（默认 4096 字节）
  - `SERIAL_WRITE_QUEUE`：写队列长度（默认 256）
- 运行（stdio）：`cargo run -r -p serial-mcp-rs -- --port /dev/tty.usb* --baud 115200 --buffer-length 200`
  - CLI 会覆盖同名环境变量；端口支持通配符，自动取第一个匹配项。
- 多串口：
  - 启动时可重复传入 `--port-config`（例如 `--port-config alias=COM12,port=COM12,baud=115200,buffer=200`）
  - 省略键名时默认 `alias == port`，如 `--port-config /home/user/ttyCOM12`
  - MCP 工具调用可通过 `port` 参数指定别名；仅配置单口时可省略

提供的工具（Tools）
- `init_serial`：初始化串口（支持通配符端口）。
- `send_message`：发送文本，支持 `wait_for_response` 与 `response_timeout_ms`。
- `send_hex`：发送十六进制字节串。
- `read_message`：读取缓冲，支持 `wait/timeout_ms` 等待模式。
- `list_serial_ports`：列出口与详情，并返回当前已管理的 alias 列表。
- `get_serial_status`：返回所有已管理串口状态、默认 alias、活跃端口数量与缓冲指标。
  - 额外：`buffer_evictions`（环形缓冲裁剪计数）。
- `configure_serial`：热切换端口/波特率或仅列口。
- `set_default_serial`：切换默认 alias（未显式指定 `port` 时使用）。
- `delay`：等待工具（测试/序列化协作）。
- `close_serial`：关闭串口。

日志
- 默认输出到 `logs/serial-mcp-rs.log`（按天滚动）。
- 支持 `RUST_LOG` 环境变量，例如：`RUST_LOG=serial_mcp_rs=debug`。

跨平台构建与安装
- `scripts/install-wsl.sh`：在 WSL/Linux 下构建并安装到 `$HOME/.local/bin`
- `scripts/build.sh` / `scripts/build.ps1`：常见目标构建示例
- `scripts/package-release.sh`：生成 `dist/` 目录可分发压缩包（Linux/Windows）
- `scripts/windows/build-serial-mcp.ps1`：原生 Windows 下一键构建并复制到 `%USERPROFILE%\.local\bin`
- Windows ↔ WSL 串口桥接辅助脚本：
  - `scripts/windows/start-serial-bridge.ps1`
  - `scripts/start-socat-bridge.sh`
  - `scripts/setup-socat-service.sh`：生成并启用 systemd --user 服务
- `scripts/windows/register-serial-bridge-task.ps1`：注册/移除 Windows 计划任务
- “一键”脚本：
  - `scripts/install-all.sh`（WSL/Linux）：构建 + systemd 桥接 + MCP 配置
  - `scripts/windows/setup-all.ps1`：构建 + 计划任务 + MCP 配置
- 交互式向导：`scripts/setup-wizard.py`（自动根据平台调用上面脚本）
- MCP 配置辅助：`scripts/generate-mcp-config.py`
- 常见 MCP CLI/桌面配置路径：详见 `INSTALL.md` 第 6 节（Claude Desktop、Claude Code、Codex CLI、CodeBuddyCLI、QoderCLI、Gemini CLI 等）。

示例：生成 MCP 配置片段
```bash
./scripts/generate-mcp-config.py \\
  --command "$HOME/.local/bin/serial-mcp-rs" \\
  --name serial-mcp \\
  --port-config alias=COM12,port=$HOME/ttyCOM12,baud=115200 \\
  --port-config alias=COM13,port=$HOME/ttyCOM13,baud=57600 \\
  --output /tmp/serial-mcp.json
```
输出示例（可直接合并到 Claude Desktop 的 MCP 配置）
```json
{
  "mcpServers": {
    "serial-mcp": {
      "command": "/home/yourname/.local/bin/serial-mcp-rs",
      "args": [
        "--port-config",
        "alias=COM12,port=/home/yourname/ttyCOM12,baud=115200",
        "--port-config",
        "alias=COM13,port=/home/yourname/ttyCOM13,baud=57600"
      ]
    }
  }
}
```

迁移指南
- 详见 `serial-mcp-rs/MIGRATION_GUIDE_CN.md`。

注意
- 本实现采用 tokio-serial 异步读写；读取回路尽量零拷贝（Bytes）并通过广播通道通知订阅者。
- 文本数据按行分割；非 UTF-8 数据按二进制 hex 记录（包含 `raw_bytes`）。
- 单任务独占串口 + 写请求队列（无锁写入），避免收发互锁；`send_message` 基于订阅仅收集“新消息”。
- 多串口管理：默认 alias 可通过 CLI 或 `set_default_serial` 控制，`get_serial_status` 会返回聚合统计。
