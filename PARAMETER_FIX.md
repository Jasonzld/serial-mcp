# Serial-MCP 参数扁平化修改说明

## 修改时间
2025-10-24

## 修改原因
原始的serial_MCP.py使用了FastMCP的嵌套参数模式（`input: InputModel`），这与MCP协议的标准参数传递方式不兼容，导致Claude Code无法正确调用工具。

## 修改内容

将所有工具的参数从嵌套对象改为扁平化参数：

### 1. send_hex
- **修改前**: `async def send_hex(input: SendHexInput) -> dict:`
- **修改后**: `async def send_hex(hex_string: str, delay_ms: int = 50) -> dict:`

### 2. init_serial
- **修改前**: `async def init_serial(input: InitSerialInput) -> dict:`
- **修改后**: `async def init_serial(port: str, baudrate: int = 9600, buffer_length: int = 100) -> dict:`

### 3. send_message
- **修改前**: `async def send_message(input: SendMessageInput) -> dict:`
- **修改后**: `async def send_message(message: str, wait_for_response: bool = False, response_timeout: float = 0.5, send_timeout: float = 1.0) -> dict:`

### 4. read_message
- **修改前**: `async def read_message(input: ReadMessageInput) -> dict:`
- **修改后**: `async def read_message(wait: bool = False, timeout: float = 1.0) -> dict:`

### 5. configure_serial
- **修改前**: `async def configure_serial(input: ConfigureSerialInput) -> dict:`
- **修改后**: `async def configure_serial(port: Optional[str] = None, baudrate: Optional[int] = None, list_ports: bool = False) -> dict:`

### 6. delay
- **修改前**: `async def delay(input: DelayInput) -> dict:`
- **修改后**: `async def delay(delay: float) -> dict:`

## 函数体修改
所有函数体内对`input.xxx`的引用都已替换为直接使用参数名`xxx`。

例如：
- `input.hex_string` → `hex_string`
- `input.port` → `port`
- `input.baudrate` → `baudrate`

## 备份信息
原始文件已备份至: `serial_MCP.py.backup`

## 如何启用修改
**需要重启Claude Code应用以重新加载MCP服务器。**

步骤：
1. 保存所有工作
2. 完全退出Claude Code应用
3. 重新启动Claude Code
4. MCP服务器会自动加载修改后的serial_MCP.py

## 验证状态
- ✅ 语法检查通过
- ⏳ 待重启后测试工具调用

## 预期效果
重启后，可以直接使用参数调用MCP工具，无需嵌套input对象。
