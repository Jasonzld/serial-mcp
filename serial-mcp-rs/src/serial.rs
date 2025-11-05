use anyhow::{Context, Result};
use bytes::Bytes;
use chrono::{DateTime, Utc};
use parking_lot::Mutex;
use serialport::SerialPortInfo;
use std::collections::HashMap;
use std::collections::VecDeque;
use std::io::{self};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::RwLock;
use tokio::sync::{broadcast, mpsc, oneshot, Mutex as AsyncMutex};
use tokio::task::JoinHandle;
use tokio_serial::{SerialPortBuilderExt, SerialStream};

// Configurable performance parameters (can be overridden via environment variables)
const READ_CHUNK: usize = 8192; // Increased from 4096 for better throughput
const DEFAULT_WRITE_QUEUE: usize = 512; // Increased from 256
const DEFAULT_BROADCAST_SIZE: usize = 1024; // Increased from 512

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlushPolicy {
    Always,
    OnDemand,
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionMode {
    Real,
    Disconnected,
}

#[derive(Debug, Clone)]
pub struct SerialMessage {
    pub timestamp: DateTime<Utc>,
    pub data: SerialData,
}

#[derive(Debug, Clone)]
pub enum SerialData {
    Text(String),
    Binary(Bytes),
}

#[derive(Debug, Clone)]
pub struct SerialManager {
    pub(crate) inner: Arc<SerialState>,
}

#[derive(Debug, Clone, Default)]
pub struct SerialHub {
    inner: Arc<HubState>,
}

#[derive(Debug)]
pub struct SerialState {
    port: AsyncMutex<Option<SerialStream>>,
    buffer: Mutex<VecDeque<SerialMessage>>,
    buffer_capacity: Mutex<usize>,
    broadcaster: broadcast::Sender<SerialMessage>,
    mode: Mutex<ConnectionMode>,
    last_error: Mutex<Option<String>>,
    partial_text: Mutex<String>,
    pending_utf8: Mutex<Vec<u8>>,
    current_port: Mutex<Option<String>>,
    binary_max: Mutex<usize>,
    flush_policy: Mutex<FlushPolicy>,
    write_tx: AsyncMutex<Option<mpsc::Sender<WriteReq>>>,
    io_task: Mutex<Option<JoinHandle<()>>>,
    metrics_buffer_evictions: AtomicU64,
}

#[derive(Debug, Default)]
struct HubState {
    ports: RwLock<HashMap<String, SerialManager>>,
}

#[derive(Debug)]
struct WriteReq {
    data: Bytes,
    flush: bool,
    resp: oneshot::Sender<Result<usize>>, // written bytes
}

impl SerialManager {
    pub fn new() -> Self {
        // Use environment variable for broadcast channel size if available
        let broadcast_size = std::env::var("SERIAL_BROADCAST_CHANNEL_SIZE")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(DEFAULT_BROADCAST_SIZE);

        let (tx, _rx) = broadcast::channel(broadcast_size);
        Self {
            inner: Arc::new(SerialState {
                port: AsyncMutex::new(None),
                buffer: Mutex::new(VecDeque::with_capacity(broadcast_size)),
                buffer_capacity: Mutex::new(100),
                broadcaster: tx,
                mode: Mutex::new(ConnectionMode::Disconnected),
                last_error: Mutex::new(None),
                partial_text: Mutex::new(String::new()),
                pending_utf8: Mutex::new(Vec::new()),
                current_port: Mutex::new(None),
                binary_max: Mutex::new(4096),
                flush_policy: Mutex::new(FlushPolicy::OnDemand),
                write_tx: AsyncMutex::new(None),
                io_task: Mutex::new(None),
                metrics_buffer_evictions: AtomicU64::new(0),
            }),
        }
    }

    pub async fn open_async(
        &self,
        port_name: &str,
        baud_rate: u32,
        buffer_length: usize,
    ) -> Result<()> {
        {
            let mut guard = self.inner.buffer_capacity.lock();
            *guard = buffer_length.max(1);
        }

        // 支持通配符端口（优先第一个匹配）
        let resolved_port =
            resolve_port_pattern(port_name).unwrap_or_else(|| port_name.to_string());

        let stream = tokio_serial::new(&resolved_port, baud_rate)
            .timeout(Duration::from_millis(100))
            .open_native_async()
            .with_context(|| format!("Failed to open port {resolved_port}"))?;

        {
            let mut lock = self.inner.port.lock().await;
            *lock = Some(stream);
        }
        *self.inner.mode.lock() = ConnectionMode::Real;
        self.inner.set_last_error(None);
        *self.inner.current_port.lock() = Some(resolved_port);

        // 启动IO任务（独占端口，处理读写）
        self.inner.spawn_io_task().await;
        Ok(())
    }

    pub fn close(&self) {
        let state = self.inner.clone();
        tokio::spawn(async move {
            state.close_port().await;
        });
    }

    pub async fn send_text(&self, message: &str, timeout: Duration) -> Result<usize> {
        self.send_bytes(message.as_bytes(), timeout, false).await
    }

    pub async fn send_text_with_options(
        &self,
        message: &str,
        timeout: Duration,
        flush: bool,
    ) -> Result<usize> {
        self.send_bytes(message.as_bytes(), timeout, flush).await
    }

    pub async fn send_hex(&self, hex: &str, timeout: Duration) -> Result<usize> {
        let mut clean = hex.replace("0x", "");
        clean.retain(|c| !c.is_whitespace());
        if clean.len() % 2 != 0 {
            anyhow::bail!("Hex string must have even length");
        }
        let bytes = hex::decode(&clean).context("Invalid hex string")?;
        self.send_bytes(&bytes, timeout, false).await
    }

    async fn send_bytes(
        &self,
        bytes: &[u8],
        timeout: Duration,
        force_flush: bool,
    ) -> Result<usize> {
        let tx_opt = { self.inner.write_tx.lock().await.clone() };
        let Some(tx) = tx_opt else {
            anyhow::bail!("Serial port not open");
        };
        let (resp_tx, resp_rx) = oneshot::channel();
        let req = WriteReq {
            data: Bytes::copy_from_slice(bytes),
            flush: force_flush,
            resp: resp_tx,
        };
        tx.send(req)
            .await
            .map_err(|_| anyhow::anyhow!("write queue closed"))?;
        match tokio::time::timeout(timeout, resp_rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => Err(anyhow::anyhow!("write response dropped")),
            Err(_) => Err(anyhow::anyhow!("send timeout")),
        }
    }

    pub fn drain_buffer(&self) -> Vec<SerialMessage> {
        let mut guard = self.inner.buffer.lock();
        guard.drain(..).collect()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<SerialMessage> {
        self.inner.broadcaster.subscribe()
    }

    pub fn list_ports(&self) -> Result<Vec<SerialPortInfo>> {
        Ok(serialport::available_ports().unwrap_or_default())
    }

    pub fn mode(&self) -> ConnectionMode {
        *self.inner.mode.lock()
    }
    pub fn last_error(&self) -> Option<String> {
        self.inner.last_error.lock().clone()
    }
    pub fn current_port(&self) -> Option<String> {
        self.inner.current_port.lock().clone()
    }
    pub fn metrics_buffer_evictions(&self) -> u64 {
        self.inner.metrics_buffer_evictions.load(Ordering::Relaxed)
    }

    pub fn set_flush_policy(&self, policy: FlushPolicy) {
        *self.inner.flush_policy.lock() = policy;
    }
    pub fn set_binary_max(&self, max_bytes: usize) {
        *self.inner.binary_max.lock() = max_bytes.max(64);
    }
}

impl SerialState {
    fn set_last_error(&self, err: Option<String>) {
        *self.last_error.lock() = err;
    }

    async fn close_port(&self) {
        let mut guard = self.port.lock().await;
        if let Some(_port) = guard.take() {
            // drop closes
        }
        *self.mode.lock() = ConnectionMode::Disconnected;
        *self.current_port.lock() = None;
        // 停止IO任务/写队列
        if let Some(handle) = self.io_task.lock().take() {
            handle.abort();
        }
        let mut w = self.write_tx.lock().await;
        *w = None;
        self.partial_text.lock().clear();
        self.pending_utf8.lock().clear();
    }

    fn push_incoming(&self, data: &[u8]) {
        // 增量 UTF-8 解码：先处理等待中的 UTF-8 片段
        if !self.pending_utf8.lock().is_empty() {
            let mut pend = self.pending_utf8.lock();
            pend.extend_from_slice(data);
            match std::str::from_utf8(&pend) {
                Ok(text) => {
                    self.process_text(text);
                    pend.clear();
                    return;
                }
                Err(e) => {
                    if e.error_len().is_none() {
                        // 仍需更多字节
                        return;
                    } else {
                        // 非法序列，按二进制输出并清空
                        let bin = pend.split_off(0);
                        self.enqueue_binary(&bin);
                    }
                }
            }
        }

        // 直接尝试把当前块当作文本
        match std::str::from_utf8(data) {
            Ok(text) => self.process_text(text),
            Err(e) => {
                if e.error_len().is_none() {
                    // 末尾不完整，先缓存等待下一块
                    self.pending_utf8.lock().extend_from_slice(data);
                } else {
                    // 明确非法，作为二进制
                    self.enqueue_binary(data);
                }
            }
        }
    }

    fn enqueue(&self, msg: SerialMessage) {
        {
            let mut buffer = self.buffer.lock();
            buffer.push_back(msg.clone());
            let capacity = *self.buffer_capacity.lock();
            while buffer.len() > capacity {
                buffer.pop_front();
                self.metrics_buffer_evictions
                    .fetch_add(1, Ordering::Relaxed);
            }
        }
        let _ = self.broadcaster.send(msg);
    }

    fn enqueue_binary(&self, bytes: &[u8]) {
        let max = *self.binary_max.lock();
        let slice = if bytes.len() > max {
            &bytes[..max]
        } else {
            bytes
        };
        self.enqueue(SerialMessage {
            timestamp: Utc::now(),
            data: SerialData::Binary(Bytes::copy_from_slice(slice)),
        });
    }

    fn process_text(&self, text: &str) {
        let mut pending = self.partial_text.lock();
        pending.push_str(text);
        let mut start = 0usize;
        while let Some(pos) = pending[start..].find('\n') {
            let idx = start + pos;
            let line = pending[start..idx].trim().to_string();
            start = idx + 1;
            if !line.is_empty() {
                self.enqueue(SerialMessage {
                    timestamp: Utc::now(),
                    data: SerialData::Text(line),
                });
            }
        }
        let remainder = pending[start..].to_string();
        pending.clear();
        pending.push_str(&remainder);
    }

    async fn spawn_io_task(self: &Arc<Self>) {
        if let Some(handle) = self.io_task.lock().take() {
            handle.abort();
        }
        {
            let mut guard = self.write_tx.lock().await;
            *guard = None;
        }

        // 构建写队列
        let capacity = std::env::var("SERIAL_WRITE_QUEUE")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(DEFAULT_WRITE_QUEUE);
        let (tx, mut rx) = mpsc::channel::<WriteReq>(capacity);
        *self.write_tx.lock().await = Some(tx);

        let mut port = match self.port.lock().await.take() {
            Some(p) => p,
            None => return,
        };
        let state = self.clone();
        let handle = tokio::spawn(async move {
            // Use configurable read chunk size
            let read_chunk_size = std::env::var("SERIAL_READ_CHUNK_SIZE")
                .ok()
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(READ_CHUNK);
            let mut read_buf = vec![0u8; read_chunk_size];

            loop {
                tokio::select! {
                    // 读取路径 - optimized with configurable buffer
                    read_res = port.read(&mut read_buf) => {
                        match read_res {
                            Ok(0) => { /* no data */ }
                            Ok(n) => { state.push_incoming(&read_buf[..n]); }
                            Err(e) if e.kind() == io::ErrorKind::TimedOut => { /* ignore */ }
                            Err(e) => {
                                tracing::error!(error=%e, "Serial read error; closing port");
                                state.set_last_error(Some(format!("read error: {e}")));
                                break;
                            }
                        }
                    }
                    // 写入路径 - batch multiple writes if possible
                    maybe_req = rx.recv() => {
                        match maybe_req {
                            Some(req) => {
                                let write_res = async {
                                    port.write_all(&req.data).await?;
                                    let policy = *state.flush_policy.lock();
                                    if matches!(policy, FlushPolicy::Always) || req.flush {
                                        port.flush().await.ok();
                                    }
                                    Ok::<usize, io::Error>(req.data.len())
                                }.await;
                                let _ = req.resp.send(write_res.map_err(|e| e.into()));
                            }
                            None => {
                                // 写队列关闭，结束任务
                                break;
                            }
                        }
                    }
                }
            }

            // 退出后，重置状态
            *state.mode.lock() = ConnectionMode::Disconnected;
            *state.current_port.lock() = None;
            let mut tx_guard = state.write_tx.lock().await;
            *tx_guard = None;
        });
        *self.io_task.lock() = Some(handle);
    }
}

fn resolve_port_pattern(input: &str) -> Option<String> {
    if input.contains('*') || input.contains('?') {
        if let Ok(paths) = glob::glob(input) {
            for path in paths.flatten() {
                if let Some(s) = path.to_str() {
                    return Some(s.to_string());
                }
            }
        }
    }
    None
}

impl SerialHub {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(HubState {
                ports: RwLock::new(HashMap::new()),
            }),
        }
    }

    pub async fn open_port(
        &self,
        alias: &str,
        device: &str,
        baud: u32,
        buffer: usize,
    ) -> Result<SerialManager> {
        if let Some(existing) = self.get_port(alias).await {
            existing.open_async(device, baud, buffer).await?;
            return Ok(existing);
        }

        let manager = SerialManager::new();
        match manager.open_async(device, baud, buffer).await {
            Ok(()) => {
                let mut map = self.inner.ports.write().await;
                map.insert(alias.to_string(), manager.clone());
                Ok(manager)
            }
            Err(e) => Err(e),
        }
    }

    pub async fn get_port(&self, alias: &str) -> Option<SerialManager> {
        let map = self.inner.ports.read().await;
        map.get(alias).cloned()
    }

    pub async fn aliases(&self) -> Vec<String> {
        let map = self.inner.ports.read().await;
        map.keys().cloned().collect()
    }

    pub async fn entries(&self) -> Vec<(String, SerialManager)> {
        let map = self.inner.ports.read().await;
        map.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    pub async fn close_port(&self, alias: &str) -> Result<()> {
        if let Some(manager) = self.remove(alias).await {
            manager.close();
            Ok(())
        } else {
            anyhow::bail!("port '{alias}' not initialized")
        }
    }

    pub async fn remove(&self, alias: &str) -> Option<SerialManager> {
        let mut map = self.inner.ports.write().await;
        map.remove(alias)
    }
}
