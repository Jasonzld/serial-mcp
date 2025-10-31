# 迁移指南（Python → Rust）

本指南帮助你将 Python 版 `serial_MCP.py` 平滑迁移到 Rust 版 `serial-mcp-rs`。

## 一、部署方式
- Python 版：通过 `fastmcp` 以进程形式对外暴露 MCP；
- Rust 版：同样以 MCP 进程形式，通过 `stdio` 与客户端通信（Claude Desktop/CLI 等）。

建议在 Claude Desktop 的 `mcpServers` 中配置 Rust 可执行文件（见 `serial-mcp-rs/claude.mcp.json` 示例）。

## 二、工具与返回结构对齐
Rust 版提供等价工具并尽量复用相同字段：
- `init_serial` → `{ success, status, mode, port, baudrate, buffer_length }`
- 新增多串口支持：可在 CLI/环境中预配置多个 alias，在工具调用中通过 `port` 指定别名。
- 新工具 `set_default_serial` 用于切换默认 alias；`get_serial_status` 额外返回 `default_alias/total_ports/active_ports`。
- `send_message` → `{ success, status, mode, bytes_written, messages? }`
- `send_hex` → `{ success, status, mode, bytes_written }`
- `read_message` → `{ success, status, mode, messages: [ {type, timestamp, message, raw_bytes?} ] }`
- `list_serial_ports` → `{ success, status, mode, ports, details, cached }`
- `get_serial_status`/`status` → `{ success, mode, port, baudrate, buffer_length, last_error, available_ports, serial_available, message }`
- `configure_serial` → 重配或列口，语义与 Python 版一致
- `delay`/`help` → 用于编排与自说明

差异：
- `read_message` 消息元素新增 `timestamp` 与 `raw_bytes`（二进制时），文本与二进制的 `message` 均为字符串（文本原文/二进制HEX）。
- `cached` 在 Rust 版当前固定为 `false`（可按需引入缓存）。

## 三、环境变量与CLI
- 环境：`SERIAL_PORT`、`SERIAL_BAUD_RATE`（默认9600）、`SERIAL_BUFFER_LENGTH`（默认100）
  - `SERIAL_FLUSH=always|on-demand|never`（默认 on-demand）
  - `SERIAL_BINARY_MAX` 二进制消息截断上限（默认4096字节）
  - `SERIAL_WRITE_QUEUE` 写队列长度（默认256）
- CLI 覆盖：
  - `--port/-p` 指定端口（支持通配符）
  - `--baud/-b` 指定波特率
  - `--buffer-length/-l` 指定缓冲长度

## 四、性能/稳定性
- 异步IO：`tokio-serial` 基于 epoll/kqueue/IOCP；
- 读环：零拷贝 Bytes 路径，文本按行聚合，二进制直通；
- 单任务独占串口 + 写请求队列（mpsc），消除读写锁争用；
- 超时与退避：写入对 WouldBlock 做短暂退避直至超时；读错误自动关闭并延时重连；
- 日志：`logs/serial-mcp-rs.log` 按天滚动，`RUST_LOG` 控制级别。

## 五、回滚策略
在生产切换时，保留 Python 版配置并并行接入 Rust 版；若工具返回不符预期，可快速回退到 Python 版。两者为进程级隔离，切换风险低。

## 六、桥接自动化脚本
- Windows：
  - `scripts/windows/start-serial-bridge.ps1` 即时启动 hub4com。
  - `scripts/windows/register-serial-bridge-task.ps1` 注册/移除计划任务（默认随登录自动运行）。
- WSL / Linux：
  - `scripts/start-socat-bridge.sh` 直接在当前 shell 启动 `socat`。
  - `scripts/setup-socat-service.sh --alias <name> --tcp-port <port>` 生成并启用 systemd `--user` 服务，实现长期保持。
