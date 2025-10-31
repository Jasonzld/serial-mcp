# Serial-MCP 快速参考卡片

## 🚀 快速开始

```python
import sys
import asyncio
sys.path.append(r'E:\XXXX\serial-mcp')
from serial_MCP import serial_client

# 连接 → 发送 → 断开
await serial_client.init("COM48", 115200, 100)
serial_client.serial_port.write(bytes.fromhex("EE01FFFCFFFF"))
await serial_client.close()
```

## 📋 HMI 常用命令速查

| 功能 | 命令 |
|------|------|
| 清屏 | `EE 01 FF FC FF FF` |
| 背景色(黑) | `EE 02 00 00 FF FC FF FF` |
| 背景色(蓝) | `EE 02 00 1F FF FC FF FF` |
| 红色矩形框 | `EE 05 00 0A 00 0A 00 64 00 32 F8 00 FF FC FF FF` |
| 绿色填充 | `EE 06 00 0A 00 0A 00 64 00 32 07 E0 FF FC FF FF` |

## 🎨 RGB565 颜色速查

```python
BLACK   = 0x0000  # 黑色
WHITE   = 0xFFFF  # 白色
RED     = 0xF800  # 红色
GREEN   = 0x07E0  # 绿色
BLUE    = 0x001F  # 蓝色
YELLOW  = 0xFFE0  # 黄色
```

## 🔧 命令格式模板

### 矩形框
```
EE 05 [xH] [xL] [yH] [yL] [wH] [wL] [hH] [hL] [colorH] [colorL] FF FC FF FF
```

### 填充矩形
```
EE 06 [xH] [xL] [yH] [yL] [wH] [wL] [hH] [hL] [colorH] [colorL] FF FC FF FF
```

## 💡 坐标/颜色转换

```python
# 16位数值 → 高低字节
x = 100  # 0x0064
xH = (x >> 8) & 0xFF  # 0x00
xL = x & 0xFF         # 0x64

# RGB565 颜色
color = 0xF800  # 红色
colorH = (color >> 8) & 0xFF  # 0xF8
colorL = color & 0xFF         # 0x00
```

## 📊 性能数据

| 指标 | 值 |
|------|-----|
| CPU 占用 | ~3% |
| 命令延迟 | 2-5ms |
| 帧率 | ~50 FPS |

## 🛠️ 调试技巧

```python
# 1. 查看发送的 hex
hex_display = ' '.join(f'{b:02X}' for b in data_bytes)
print(f"发送: {hex_display}")

# 2. 查看接收的数据
response = await serial_client.read(wait=False)
for msg in response.get("messages", []):
    print(f"{msg['type']}: {msg['message']}")

# 3. 检查串口状态
ports = await serial_client.list_ports()
print(f"可用串口: {[p['device'] for p in ports['ports']]}")
```

## ⚡ 批量操作

```python
# 连续发送多个命令
commands = [
    "EE01FFFCFFFF",              # 清屏
    "EE020000FFFCFFFF",          # 黑色背景
    "EE05000A000A006400320F800FFFCFFFF",  # 红框
]

for cmd in commands:
    serial_client.serial_port.write(bytes.fromhex(cmd))
    serial_client.serial_port.flush()
    await asyncio.sleep(0.02)
```

## 📞 常见问题

| 问题 | 解决方案 |
|------|----------|
| 连接失败 | 检查串口号和波特率 |
| HMI 无响应 | 确认 115200 波特率 |
| 命令无效 | 验证 hex 格式正确 |
| CPU 占用高 | 确认修复版本 (v2.0) |

## 📚 完整文档

- **USAGE_GUIDE.md** - 详细使用指南
- **PERFORMANCE_FIX.md** - 性能优化报告
- **hmi_control_demo.py** - 完整演示代码

---
**版本**: v2.0 | **更新**: 2025-01-08
