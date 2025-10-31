# serial-mcp-rs 安装与部署指南

本文档涵盖在 WSL 和 Windows 环境下部署串口 MCP 服务的快速步骤，并提供一键构建/打包脚本。

## 1. WSL（Linux）环境

### 1.1 预置条件
- Rust 工具链（`rustup`, `cargo`）。若未安装，可执行 `curl https://sh.rustup.rs -sSf | sh`。
- 已拉取本仓库代码 (`serial-mcp` 根目录)。

### 1.2 一键安装

```bash
./scripts/install-wsl.sh
```

脚本会：
- 在 `serial-mcp-rs` 目录执行 `cargo build --release`
- 将生成的 `serial-mcp-rs` 可执行文件复制到 `$HOME/.local/bin`

安装完成后，确保 PATH 包含 `$HOME/.local/bin`：

```bash
export PATH="$HOME/.local/bin:$PATH"
```

运行方式示例：

```bash
serial-mcp-rs --port /home/<user>/ttyCOM12 --baud 115200 --buffer-length 200
```

（端口路径 / 波特率可根据实际场景调整）

如需一次性预配置多串口，可重复传入 `--port-config` 参数，例如：

```bash
serial-mcp-rs \
  --port-config alias=COM12,port=/home/<user>/ttyCOM12,baud=115200 \
  --port-config alias=COM13,port=/home/<user>/ttyCOM13,baud=57600
```

之后在 MCP 工具调用中通过 `port` 字段指定 alias；若仅配置一口可省略。

### 1.3 打包发布

```bash
./scripts/package-release.sh
```

脚本会在 `dist/` 目录生成：
- `serial-mcp-rs-linux-x86_64.tar.gz`
- 若存在 Windows 交叉编译产物，会额外生成 `serial-mcp-rs-windows-x86_64.zip`

解压后即可直接运行 `serial-mcp-rs`（如需放入 PATH，可复制到 `/usr/local/bin` 或 `%USERPROFILE%\.local\bin`）。

## 2. Windows 环境

### 2.1 构建方式

#### 2.1.1 在 WSL 交叉编译（需 mingw）

```bash
rustup target add x86_64-pc-windows-gnu
sudo apt-get install gcc-mingw-w64
cd serial-mcp-rs
cargo build --release --target x86_64-pc-windows-gnu
```

交叉编译完成后，运行 `scripts/package-release.sh` 会自动打包 zip。

#### 2.1.2 在原生 Windows 构建

1. 安装 Rust（MSVC 版）：<https://www.rust-lang.org/tools/install>
2. 打开 PowerShell，运行仓库自带脚本：
   ```powershell
   scripts\windows\build-serial-mcp.ps1
   ```
   如需自定义目录，可传入 `-TargetDir`（指向 `serial-mcp-rs`）和 `-InstallDir`（默认复制到 `%USERPROFILE%\.local\bin`）。
3. 可执行文件位于 `target\release\serial-mcp-rs.exe`，并复制到目标安装目录。

### 2.2 运行

```powershell
serial-mcp-rs.exe --port COM12 --baud 115200 --buffer-length 200
```

同样支持环境变量（`SERIAL_PORT`, `SERIAL_BAUD_RATE`, `SERIAL_BUFFER_LENGTH`）与 CLI 参数灵活指定串口号等配置。

## 3. 实用建议

- 如需保持桥接：
  - Windows 端可运行 `scripts/windows/start-serial-bridge.ps1`，参数示例：
    ```powershell
    # 在 PowerShell 中
    scripts\windows\start-serial-bridge.ps1 -ComPort COM12 -Baud 115200 -TcpPort 1234 -Hub4ComDir "D:\software\hub4com"
    ```
  - WSL 端可运行 `scripts/start-socat-bridge.sh`：
    ```bash
    ./scripts/start-socat-bridge.sh --tcp-port 1234 --link $HOME/ttyCOM12
    ```
  - 两步完成后，在 MCP 中将串口端口指定为上面创建的伪终端（如 `/home/<user>/ttyCOM12`）。
- 自动化：
  - WSL/Linux：`./scripts/setup-socat-service.sh --alias COM12 --tcp-port 1234` 会生成 systemd --user 服务并启动桥接。
  - Windows：`scripts\windows\register-serial-bridge-task.ps1 -ComPort COM12 -TcpPort 1234 -TaskName SerialBridge-COM12` 创建计划任务（默认开机自动运行），`-Remove` 可卸载。
- 可将 `serial-mcp-rs`, `hub4com`, `socat` 整合为脚本或 systemd 服务实现一键启动。
- 若要自动打包，先交叉编译，再运行 `scripts/package-release.sh` 同步生成 Windows/Linux 发布归档。

## 4. 生成 MCP 配置片段

使用 `scripts/generate-mcp-config.py` 自动生成 MCP 配置 JSON（默认输出到 STDOUT）：

```bash
./scripts/generate-mcp-config.py \
  --command $HOME/.local/bin/serial-mcp-rs \
  --name serial-mcp \
  --port-config alias=COM12,port=$HOME/ttyCOM12,baud=115200 \
  --output /tmp/serial-mcp.json
```

得到的 JSON 可直接合并到 Claude Desktop 等 MCP 客户端配置中。

输出示例：
```json
{
  "mcpServers": {
    "serial-mcp": {
      "command": "/home/yourname/.local/bin/serial-mcp-rs",
      "args": [
        "--port-config", "alias=COM12,port=/home/yourname/ttyCOM12,baud=115200"
      ]
    }
  }
}
```

## 5. 一键部署脚本

- **WSL/Linux**：
  ```bash
  ./scripts/install-all.sh \
    --device /home/you/ttyCOM12 \
    --alias COM12 \
    --tcp-port 1234 \
    --mcp-output $HOME/.config/claude/serial-mcp.json
  ```
  - 自动执行构建安装、配置 systemd --user 桥接服务、生成 MCP 配置片段。

- **Windows**：
  ```powershell
  scripts\windows\setup-all.ps1 `
    -ComPorts COM12,COM13 `
    -BaudRates 115200,57600 `
    -StartTcpPort 1234 `
    -Hub4ComDir "D:\software\hub4com" `
    -McpOutput "$env:USERPROFILE\.config\serial-mcp\serial-mcp.json"
  ```
  - 自动构建 `serial-mcp-rs.exe`，为每个串口注册计划任务（桥接到 TCP），并生成 MCP 配置 JSON。

- **交互式向导**：
  ```bash
  ./scripts/setup-wizard.py
  ```
  根据提示输入串口、波特率、TCP 端口等信息，脚本会自动检测当前平台并调用上述“一键”脚本完成构建、桥接和 MCP 配置。

## 6. 常见 MCP 客户端配置示例

生成的 `serial-mcp-rs` 配置 JSON 可以应用到多个 MCP 客户端中，下面给出几个常用 CLI/桌面环境的落地点：

### 6.1 Claude Desktop
- 配置文件：`~/.config/claude/claude.mcp.json`
- 将生成的片段合并到 `"mcpServers"` 节中，例如：
  ```json
  {
    "mcpServers": {
      "serial-mcp": {
        "command": "/home/you/.local/bin/serial-mcp-rs",
        "args": ["--port-config", "alias=COM12,port=/home/you/ttyCOM12,baud=115200"]
      }
    }
  }
  ```
  保存后重启 Claude Desktop 即可。

### 6.2 Claude Code / Claude Code CLI
- CLI 配置通常位于 `~/.config/claude-code/mcp.json`（不同版本可能有差异）。
- 操作方式同上：把 `mcpServers.serial-mcp` 节写入或合并即可。

### 6.3 QoderCLI / CodeBuddyCLI / Gemini CLI 等通用 CLI
- 大多数 MCP 兼容 CLI 采用类似结构（例如 `~/.config/<tool>/mcp.json`）。
- 若工具提供 `--config` 参数，则可直接使用 `scripts/generate-mcp-config.py` 的输出作为独立文件，然后通过命令行指定：
  ```bash
  some-cli --mcp-config /path/to/serial-mcp.json
  ```
- 若 CLI 支持多服务配置，可将 `"serial-mcp"` 子段复制到其公共配置中。

### 6.4 Codex CLI（或其他自定义名称）
- 假设配置路径为 `~/.config/codex/mcp.json`：
  ```bash
  mkdir -p ~/.config/codex
  ./scripts/generate-mcp-config.py --output ~/.config/codex/mcp.json
  ```
- 之后运行 Codex CLI 即会加载 `serial-mcp-rs`。

> **提示**：若客户的 CLI 只允许单个 MCP 服务器，可将 `scripts/generate-mcp-config.py` 输出直接作为其主配置文件；若允许多个，则将 `"serial-mcp"` 节手动合并即可。
