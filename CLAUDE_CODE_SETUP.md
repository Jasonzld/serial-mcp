# Serial-MCP 配置到 Claude Code

## ✅ 已完成步骤

1. **Python 依赖安装** - ✅ 已完成
   ```
   pyserial==3.5
   fastmcp==2.12.5
   pydantic==2.12.3
   asyncio==4.0.0
   + 所有相关依赖
   ```

---

## 🔧 配置步骤

### 方法一：使用 Python 直接运行（推荐）

由于我们已经用 pip 安装了所有依赖，可以直接使用 Python 运行，无需 uv。

#### 1. 找到或创建 Claude Code 配置文件

配置文件位置（选择其中之一）：
- **Windows**: `%USERPROFILE%\.claude\claude_desktop_config.json`
- **或**: `%APPDATA%\Claude\claude_desktop_config.json`

如果文件不存在，请创建它。

#### 2. 添加 MCP 服务器配置

在配置文件的 `mcpServers` 部分添加以下内容：

```json
{
  "mcpServers": {
    "serial-mcp": {
      "command": "python",
      "args": [
        "E:/XXXX/serial-mcp/serial_MCP.py"
      ],
      "env": {
        "SERIAL_PORT": "COM3",
        "SERIAL_BAUD_RATE": "115200",
        "SERIAL_BUFFER_LENGTH": "100"
      }
    }
  }
}
```

**重要参数说明**：
- `SERIAL_PORT`: 你的 HMI 屏幕连接的串口号（需要根据实际情况修改）
  - Windows: `COM3`, `COM4`, `COM5` 等
  - Linux/Mac: `/dev/ttyUSB0`, `/dev/ttyACM0` 等
- `SERIAL_BAUD_RATE`: 波特率，HMI 屏幕通常使用 `115200`
- `SERIAL_BUFFER_LENGTH`: 缓冲区长度，默认 `100` 即可

---

### 方法二：使用 uv（原始方法）

如果你安装了 `uv`，可以使用原始配置方法：

```json
{
  "mcpServers": {
    "serial-mcp": {
      "command": "uv",
      "args": [
        "run",
        "--with",
        "fastmcp,pyserial",
        "fastmcp",
        "run",
        "E:/XXXX/serial-mcp/serial_MCP.py"
      ],
      "env": {
        "SERIAL_PORT": "COM3",
        "SERIAL_BAUD_RATE": "115200",
        "SERIAL_BUFFER_LENGTH": "100"
      }
    }
  }
}
```

---

## 🔍 查找串口号

### Windows
```cmd
# 方法1: 使用 Python
python -c "import serial.tools.list_ports; [print(p) for p in serial.tools.list_ports.comports()]"

# 方法2: 设备管理器
打开设备管理器 → 端口(COM 和 LPT) → 查看串口号
```

### Linux/Mac
```bash
ls /dev/tty*
# 或
python -c "import serial.tools.list_ports; [print(p.device) for p in serial.tools.list_ports.comports()]"
```

---

## ✅ 验证安装

### 1. 重启 Claude Code

配置文件修改后，需要重启 Claude Code 使配置生效。

### 2. 测试 MCP 连接

重启后，可以使用以下命令测试：

```python
# 查看可用串口
await list_ports()

# 打开串口连接
await open_serial({
    "port": "COM3",
    "baud_rate": 115200
})

# 发送 HEX 命令（HMI 握手）
await send_hex({
    "hex_string": "EE 04 FF FC FF FF"
})

# 读取串口缓冲区
await get_serial_buffer()
```

---

## 📋 完整配置文件示例

```json
{
  "mcpServers": {
    "serial-mcp": {
      "command": "python",
      "args": [
        "E:/XXXX/serial-mcp/serial_MCP.py"
      ],
      "env": {
        "SERIAL_PORT": "COM3",
        "SERIAL_BAUD_RATE": "115200",
        "SERIAL_BUFFER_LENGTH": "100"
      }
    },
    "其他MCP服务器...": {
      "...": "..."
    }
  },
  "globalShortcut": "Ctrl+Space",
  "其他配置...": {}
}
```

---

## 🎯 用于 HMI 页面设计验证

### 常用功能

1. **发送 HEX 命令**
   ```python
   # 清屏
   await send_hex({"hex_string": "EE 01 FF FC FF FF"})

   # 设置背景色
   await send_hex({"hex_string": "EE 42 00 00 FF FC FF FF"})

   # 绘制矩形
   await send_hex({"hex_string": "EE 54 00 00 00 00 01 00 01 00 FF FC FF FF"})
   ```

2. **批量发送命令**
   ```python
   await send_hex_batch({
       "hex_strings": [
           "EE 01 FF FC FF FF",           # 清屏
           "EE 42 00 00 FF FC FF FF",     # 背景黑色
           "EE 41 FF FF FF FC FF FF"      # 前景白色
       ],
       "delay_ms": 50
   })
   ```

3. **读取 HMI 响应**
   ```python
   await get_serial_buffer()
   ```

---

## 🐛 故障排查

### 问题1: 串口被占用
```
错误: PermissionError: [WinError 5] 拒绝访问
解决: 关闭其他占用串口的程序（如串口调试助手、Arduino IDE等）
```

### 问题2: 找不到串口
```
错误: SerialException: could not open port 'COM3'
解决:
1. 检查串口号是否正确
2. 检查 USB 线缆连接
3. 重新插拔 USB 线
4. 使用 list_ports() 查看可用串口
```

### 问题3: MCP 服务器未启动
```
错误: MCP server not found
解决:
1. 检查配置文件路径是否正确
2. 检查 Python 路径是否正确
3. 重启 Claude Code
4. 查看 MCP 日志: logs/ 目录
```

### 问题4: 数据乱码
```
现象: 接收到的数据不正确
解决:
1. 检查波特率设置是否匹配
2. 使用 send_hex() 而不是 send_text()
3. HMI 屏幕通常使用 GBK 编码
```

---

## 📚 参考文档

- [QUICK_REFERENCE.md](QUICK_REFERENCE.md) - 快速参考
- [USAGE_GUIDE.md](USAGE_GUIDE.md) - 完整使用指南
- [PERFORMANCE_FIX.md](PERFORMANCE_FIX.md) - 性能优化说明
- [README.md](README.md) - 完整 README

---

**安装日期**: 2025-10-24
**版本**: Serial-MCP v2.0
