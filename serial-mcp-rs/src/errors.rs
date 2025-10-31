use std::io;
use thiserror::Error;

#[allow(dead_code)]
#[derive(Debug, Error)]
pub enum SerialMcpError {
    #[error("串口未打开")]
    NotOpen,
    #[error("无效的十六进制字符串")]
    InvalidHex,
    #[error("超时")]
    Timeout,
    #[error("权限不足: {0}")]
    Permission(String),
    #[error("找不到串口: {0}")]
    PortNotFound(String),
    #[error("配置错误: {0}")]
    Config(String),
    #[error("IO 错误: {0}")]
    Io(#[from] io::Error),
    #[error("未知错误: {0}")]
    Other(String),
}

impl From<anyhow::Error> for SerialMcpError {
    fn from(e: anyhow::Error) -> Self {
        if let Some(ioe) = e.downcast_ref::<io::Error>() {
            return SerialMcpError::Io(ioe.kind().into());
        }
        SerialMcpError::Other(e.to_string())
    }
}

impl From<io::ErrorKind> for SerialMcpError {
    fn from(kind: io::ErrorKind) -> Self {
        use io::ErrorKind::*;
        match kind {
            PermissionDenied => SerialMcpError::Permission("PermissionDenied".into()),
            TimedOut => SerialMcpError::Timeout,
            NotFound => SerialMcpError::PortNotFound("NotFound".into()),
            _ => SerialMcpError::Other(format!("IO error: {kind:?}")),
        }
    }
}
