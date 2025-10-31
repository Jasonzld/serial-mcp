#!/usr/bin/env python3
"""
测试MCP工具参数传递格式
"""
import json
import asyncio
from serial_MCP import mcp, send_hex, init_serial, SendHexInput, InitSerialInput

async def test_tool_schemas():
    """查看工具的JSON Schema定义"""
    print("=== MCP Tool Schemas ===\n")

    # 获取所有工具
    tools = mcp._tools

    for tool_name, tool_func in tools.items():
        print(f"Tool: {tool_name}")

        # 获取工具的签名信息
        import inspect
        sig = inspect.signature(tool_func)
        print(f"Signature: {sig}")

        # 获取参数信息
        for param_name, param in sig.parameters.items():
            print(f"  Parameter: {param_name}, Type: {param.annotation}")

        print()

async def test_direct_call():
    """测试直接调用工具"""
    print("=== Testing Direct Tool Call ===\n")

    # 测试1：使用input对象
    try:
        input_obj = SendHexInput(hex_string="EE 04 FF FC FF FF", delay_ms=50)
        print(f"Input object created: {input_obj}")
        print(f"Input object dict: {input_obj.model_dump()}")
    except Exception as e:
        print(f"Error creating input object: {e}")

    print()

if __name__ == "__main__":
    asyncio.run(test_tool_schemas())
    asyncio.run(test_direct_call())
