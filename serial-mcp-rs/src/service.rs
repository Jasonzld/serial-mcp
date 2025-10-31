use crate::errors::SerialMcpError;
use crate::serial::{ConnectionMode, FlushPolicy, SerialData, SerialHub, SerialManager};
use anyhow::Error;
use parking_lot::Mutex;
use rmcp::ErrorData;
use rmcp::{
    handler::server::{tool::ToolRouter, wrapper::Parameters, ServerHandler},
    model::*,
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;

type ToolResult<T> = std::result::Result<T, ErrorData>;

#[derive(Clone)]
pub struct SerialMcpService {
    hub: SerialHub,
    tool_router: ToolRouter<Self>,
    default_port: Arc<Mutex<Option<String>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct InitSerialParams {
    #[schemars(description = "Logical alias for the port (defaults to port if omitted)")]
    pub alias: Option<String>,
    pub port: Option<String>,
    pub baudrate: Option<u32>,
    pub buffer_length: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SendMessageParams {
    pub port: Option<String>,
    pub message: String,
    pub wait_for_response: Option<bool>,
    pub response_timeout_ms: Option<u64>,
    pub send_timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SendHexParams {
    pub port: Option<String>,
    pub hex_string: String,
    pub delay_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ReadMessageParams {
    pub port: Option<String>,
    pub wait: Option<bool>,
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ConfigureSerialParams {
    pub alias: Option<String>,
    pub port: Option<String>,
    pub baudrate: Option<u32>,
    pub buffer_length: Option<usize>,
    pub list_ports: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DelayParams {
    pub delay: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CloseSerialParams {
    pub port: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SetDefaultSerialParams {
    pub port: String,
}

#[tool_router]
impl SerialMcpService {
    pub fn new(hub: SerialHub, default_port: Option<String>) -> Self {
        Self {
            hub,
            tool_router: Self::tool_router(),
            default_port: Arc::new(Mutex::new(default_port)),
        }
    }

    #[tool(name = "init_serial", description = "Initialize serial connection")]
    async fn init_serial(
        &self,
        Parameters(params): Parameters<InitSerialParams>,
    ) -> ToolResult<CallToolResult> {
        let baud = params.baudrate.unwrap_or(9600);
        let buffer_len = params.buffer_length.unwrap_or(100);

        let alias = params
            .alias
            .clone()
            .or_else(|| params.port.clone())
            .or_else(|| self.default_port.lock().clone());

        let alias = match alias {
            Some(a) => a,
            None => {
                let content = Self::json_content(serde_json::json!({
                    "success": false,
                    "status": "error",
                    "error": "alias or port must be provided"
                }))?;
                return Ok(CallToolResult::success(vec![content]));
            }
        };

        let device = if let Some(path) = params
            .port
            .clone()
            .or_else(|| std::env::var("SERIAL_PORT").ok())
        {
            Some(path)
        } else if let Some(existing) = self.hub.get_port(&alias).await {
            existing.current_port()
        } else {
            None
        };

        let device = match device {
            Some(d) => d,
            None => {
                let content = Self::json_content(serde_json::json!({
                    "success": false,
                    "status": "error",
                    "error": "port is required"
                }))?;
                return Ok(CallToolResult::success(vec![content]));
            }
        };

        let manager = match self.hub.open_port(&alias, &device, baud, buffer_len).await {
            Ok(m) => m,
            Err(e) => {
                let err = SerialMcpError::from(e);
                let content = Self::json_content(serde_json::json!({
                    "success": false,
                    "status": "error",
                    "error_type": format!("{:?}", err),
                    "error": err.to_string(),
                }))?;
                return Ok(CallToolResult::success(vec![content]));
            }
        };

        let flush_env = std::env::var("SERIAL_FLUSH").unwrap_or_else(|_| "on-demand".into());
        let policy = match flush_env.to_ascii_lowercase().as_str() {
            "always" => FlushPolicy::Always,
            "never" => FlushPolicy::Never,
            _ => FlushPolicy::OnDemand,
        };
        manager.set_flush_policy(policy);

        let bin_max = std::env::var("SERIAL_BINARY_MAX")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(4096);
        manager.set_binary_max(bin_max);

        let mut guard = self.default_port.lock();
        if guard.is_none() {
            *guard = Some(alias.clone());
        }
        drop(guard);

        let content = Self::json_content(serde_json::json!({
            "success": true,
            "status": "initialized",
            "alias": alias,
            "mode": Self::mode_str_for(&manager),
            "device": device,
            "baudrate": baud,
            "buffer_length": buffer_len,
            "flush_policy": flush_env,
            "binary_max": bin_max
        }))?;
        Ok(CallToolResult::success(vec![content]))
    }

    #[tool(name = "send_message", description = "Send text message over serial")]
    async fn send_message(
        &self,
        Parameters(params): Parameters<SendMessageParams>,
    ) -> ToolResult<CallToolResult> {
        let timeout = Duration::from_millis(params.send_timeout_ms.unwrap_or(1000));
        // 基于订阅的响应收集：在发送前订阅，确保只收集“新消息”
        let alias = self.resolve_port(params.port.clone()).await?;
        let manager = self.get_port_handle(&alias).await?;
        let mut rx = manager.subscribe();
        let flush_on_send = params.wait_for_response.unwrap_or(false);
        let send_result = if flush_on_send {
            manager
                .send_text_with_options(&params.message, timeout, true)
                .await
        } else {
            manager.send_text(&params.message, timeout).await
        };

        match send_result {
            Ok(written) => {
                let mut response_messages = vec![];
                if params.wait_for_response.unwrap_or(false) {
                    let total = Duration::from_millis(params.response_timeout_ms.unwrap_or(500));
                    let start = std::time::Instant::now();
                    loop {
                        let elapsed = start.elapsed();
                        if elapsed >= total {
                            break;
                        }
                        let rem = total - elapsed;
                        match tokio::time::timeout(rem, rx.recv()).await {
                            Ok(Ok(msg)) => response_messages.push(self.msg_to_json(msg)),
                            Ok(Err(_)) => break,
                            Err(_) => break,
                        }
                    }
                }
                let content = Self::json_content(serde_json::json!({
                    "success": true,
                    "status": "success",
                    "alias": alias,
                    "mode": Self::mode_str_for(&manager),
                    "bytes_written": written,
                    "messages": response_messages
                }))?;
                Ok(CallToolResult::success(vec![content]))
            }
            Err(e) => {
                let err = SerialMcpError::from(e);
                let content = Self::json_content(serde_json::json!({
                    "success": false,
                    "status": "error",
                    "error_type": format!("{:?}", err),
                    "error": err.to_string()
                }))?;
                Ok(CallToolResult::success(vec![content]))
            }
        }
    }

    #[tool(name = "send_hex", description = "Send hex bytes over serial")]
    async fn send_hex(
        &self,
        Parameters(params): Parameters<SendHexParams>,
    ) -> ToolResult<CallToolResult> {
        let alias = self.resolve_port(params.port.clone()).await?;
        let manager = self.get_port_handle(&alias).await?;
        match manager
            .send_hex(&params.hex_string, Duration::from_millis(1000))
            .await
        {
            Ok(written) => {
                if let Some(delay) = params.delay_ms {
                    tokio::time::sleep(Duration::from_millis(delay)).await;
                }
                let content = Self::json_content(serde_json::json!({
                    "success": true,
                    "status": "success",
                    "alias": alias,
                    "mode": Self::mode_str_for(&manager),
                    "bytes_written": written
                }))?;
                Ok(CallToolResult::success(vec![content]))
            }
            Err(e) => {
                let err = SerialMcpError::from(e);
                let content = Self::json_content(serde_json::json!({
                    "success": false,
                    "status": "error",
                    "error_type": format!("{:?}", err),
                    "error": err.to_string()
                }))?;
                Ok(CallToolResult::success(vec![content]))
            }
        }
    }

    #[tool(name = "read_message", description = "Read buffered serial messages")]
    async fn read_message(
        &self,
        Parameters(params): Parameters<ReadMessageParams>,
    ) -> ToolResult<CallToolResult> {
        let alias = self.resolve_port(params.port.clone()).await?;
        let mut payload = self.collect_messages_for(&alias).await?;
        if payload.is_empty() && params.wait.unwrap_or(false) {
            let manager = self.get_port_handle(&alias).await?;
            let mut rx = manager.subscribe();
            let timeout = Duration::from_millis(params.timeout_ms.unwrap_or(1000));
            if let Ok(Ok(msg)) = tokio::time::timeout(timeout, rx.recv()).await {
                payload.push(self.msg_to_json(msg));
            }
        }

        let content = Self::json_content(serde_json::json!({
            "success": true,
            "status": "success",
            "alias": alias,
            "messages": payload
        }))?;
        Ok(CallToolResult::success(vec![content]))
    }

    #[tool(
        name = "list_serial_ports",
        description = "List available serial ports"
    )]
    async fn list_serial_ports(&self) -> ToolResult<CallToolResult> {
        let ports = SerialManager::new()
            .list_ports()
            .map_err(Self::map_serial_err)?;
        let managed = self.hub.aliases().await;
        let details: Vec<_> = ports
            .iter()
            .map(|p| {
                serde_json::json!({
                    "device": p.port_name,
                    "name": p.port_name,
                    "description": format!("{:?}", p.port_type),
                    "hwid": "UNKNOWN"
                })
            })
            .collect();
        let list: Vec<_> = ports.iter().map(|p| p.port_name.clone()).collect();
        let content = Self::json_content(serde_json::json!({
            "success": true,
            "status": "success",
            "ports": list,
            "details": details,
            "cached": false,
            "managed_aliases": managed,
            "message": format!("Found {} serial ports", list.len())
        }))?;
        Ok(CallToolResult::success(vec![content]))
    }

    #[tool(name = "close_serial", description = "Close current serial connection")]
    async fn close_serial(
        &self,
        Parameters(params): Parameters<CloseSerialParams>,
    ) -> ToolResult<CallToolResult> {
        let alias = self.resolve_port(params.port).await?;
        if let Err(err) = self.hub.close_port(&alias).await {
            return Err(Self::map_serial_err(err));
        }
        let next_default = self.hub.aliases().await.into_iter().next();
        {
            let mut guard = self.default_port.lock();
            if guard.as_ref() == Some(&alias) {
                *guard = next_default.clone();
            }
        }
        let content = Self::json_content(serde_json::json!({
            "success": true,
            "status": "closed",
            "alias": alias
        }))?;
        Ok(CallToolResult::success(vec![content]))
    }

    #[tool(name = "get_serial_status", description = "Get current serial status")]
    async fn get_serial_status(&self) -> ToolResult<CallToolResult> {
        let aliases = self.hub.entries().await;
        let statuses: Vec<_> = aliases
            .into_iter()
            .map(|(alias, manager)| self.port_status_json(alias.clone(), manager))
            .collect();

        let total = statuses.len();
        let active = statuses
            .iter()
            .filter(|entry| entry.get("mode") == Some(&serde_json::json!("real")))
            .count();
        let default_alias = self.default_port.lock().clone();

        let content = Self::json_content(serde_json::json!({
            "success": true,
            "status": "success",
            "default_alias": default_alias,
            "total_ports": total,
            "active_ports": active,
            "ports": statuses
        }))?;
        Ok(CallToolResult::success(vec![content]))
    }

    // 兼容短名：status
    #[tool(name = "status", description = "Alias of get_serial_status")]
    async fn status(&self) -> ToolResult<CallToolResult> {
        self.get_serial_status().await
    }

    #[tool(
        name = "set_default_serial",
        description = "Set default serial alias for subsequent operations"
    )]
    async fn set_default_serial(
        &self,
        Parameters(params): Parameters<SetDefaultSerialParams>,
    ) -> ToolResult<CallToolResult> {
        let manager = self.get_port_handle(&params.port).await?;
        {
            let mut guard = self.default_port.lock();
            *guard = Some(params.port.clone());
        }
        let content = Self::json_content(serde_json::json!({
            "success": true,
            "status": "success",
            "alias": params.port,
            "mode": Self::mode_str_for(&manager)
        }))?;
        Ok(CallToolResult::success(vec![content]))
    }

    #[tool(
        name = "configure_serial",
        description = "Reconfigure / list serial ports"
    )]
    async fn configure_serial(
        &self,
        Parameters(params): Parameters<ConfigureSerialParams>,
    ) -> ToolResult<CallToolResult> {
        if params.list_ports.unwrap_or(false) {
            return self.list_serial_ports().await;
        }
        let alias = params.alias.clone();
        let init_params = InitSerialParams {
            alias,
            port: params.port.clone(),
            baudrate: params.baudrate,
            buffer_length: params.buffer_length,
        };
        self.init_serial(Parameters(init_params)).await
    }

    #[tool(name = "delay", description = "Wait for seconds")]
    async fn delay(
        &self,
        Parameters(params): Parameters<DelayParams>,
    ) -> ToolResult<CallToolResult> {
        let d = params.delay.max(0.0);
        let start = std::time::Instant::now();
        tokio::time::sleep(Duration::from_secs_f64(d)).await;
        let actual = start.elapsed().as_secs_f64();
        let content = Self::json_content(serde_json::json!({
            "success": true,
            "status": "completed",
            "requested_delay": d,
            "actual_delay": actual,
            "message": format!("Waited for {:.3} seconds", actual)
        }))?;
        Ok(CallToolResult::success(vec![content]))
    }

    #[tool(name = "help", description = "Usage help")]
    async fn help(&self) -> ToolResult<CallToolResult> {
        // 为简洁起见输出简版帮助，与 Python 版字段对应
        let content = Self::json_content(serde_json::json!({
            "success": true,
            "status": "success",
            "tools": ["init_serial","send_message","send_hex","read_message","list_serial_ports","get_serial_status","configure_serial","set_default_serial","delay","close_serial"],
            "notes": [
                "可以通过 init_serial/init_port 配置多个串口(alias 与 port)",
                "所有命令可通过 'port' 参数指定别名；若仅配置一口则可省略",
                "set_default_serial 切换默认 alias，close_serial 会自动选择下一个",
                "read_message 支持 wait/timeout",
                "list_serial_ports 返回 ports 和 details",
                "get_serial_status 返回所有串口状态汇总",
                "configure_serial 可热切换端口/波特率"
            ]
        }))?;
        Ok(CallToolResult::success(vec![content]))
    }
}

#[tool_handler]
impl ServerHandler for SerialMcpService {
    fn get_info(&self) -> ServerInfo {
        let mut info = ServerInfo::default();
        info.capabilities = ServerCapabilities::builder().enable_tools().build();
        info.server_info = Implementation {
            name: "serial-mcp-rs".into(),
            title: Some("Rust Serial MCP".into()),
            version: env!("CARGO_PKG_VERSION").into(),
            icons: None,
            website_url: None,
        };
        info.instructions = Some(
            "Use init_serial to open a port, then send_message/send_hex/read_message for IO."
                .into(),
        );
        info
    }
}

impl SerialMcpService {
    fn json_content(value: serde_json::Value) -> ToolResult<Content> {
        Content::json(value)
    }

    fn map_serial_err(err: Error) -> ErrorData {
        ErrorData::internal_error(
            "serial operation failed",
            Some(serde_json::json!({"reason": err.to_string()})),
        )
    }

    fn msg_to_json(&self, msg: crate::serial::SerialMessage) -> serde_json::Value {
        match msg.data {
            SerialData::Text(text) => serde_json::json!({
                "type": "text",
                "timestamp": msg.timestamp.to_rfc3339(),
                "message": text
            }),
            SerialData::Binary(bytes) => serde_json::json!({
                "type": "binary",
                "timestamp": msg.timestamp.to_rfc3339(),
                "message": bytes.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join(" "),
                "raw_bytes": bytes.to_vec()
            }),
        }
    }

    async fn resolve_port(&self, port: Option<String>) -> ToolResult<String> {
        if let Some(alias) = port {
            return Ok(alias);
        }

        if let Some(default) = self.default_port.lock().clone() {
            return Ok(default);
        }

        let aliases = self.hub.aliases().await;
        match aliases.len() {
            0 => Err(ErrorData::invalid_params(
                "no port initialized, call init_serial first",
                None,
            )),
            1 => Ok(aliases.into_iter().next().unwrap()),
            _ => Err(ErrorData::invalid_params(
                "multiple ports available; specify 'port' parameter",
                None,
            )),
        }
    }

    async fn get_port_handle(&self, alias: &str) -> ToolResult<SerialManager> {
        match self.hub.get_port(alias).await {
            Some(manager) => Ok(manager),
            None => Err(ErrorData::invalid_params(
                format!("port '{alias}' is not initialized"),
                Some(serde_json::json!({"alias": alias})),
            )),
        }
    }

    async fn collect_messages_for(&self, alias: &str) -> ToolResult<Vec<serde_json::Value>> {
        let manager = self.get_port_handle(alias).await?;
        let msgs = manager.drain_buffer();
        Ok(msgs.into_iter().map(|m| self.msg_to_json(m)).collect())
    }

    fn port_status_json(&self, alias: String, manager: SerialManager) -> serde_json::Value {
        serde_json::json!({
            "alias": alias,
            "mode": Self::mode_str_for(&manager),
            "device": manager.current_port(),
            "serial_available": manager.mode() != ConnectionMode::Disconnected,
            "last_error": manager.last_error(),
            "buffer_evictions": manager.metrics_buffer_evictions()
        })
    }

    fn mode_str_for(manager: &SerialManager) -> &'static str {
        match manager.mode() {
            ConnectionMode::Real => "real",
            ConnectionMode::Disconnected => "disconnected",
        }
    }
}
