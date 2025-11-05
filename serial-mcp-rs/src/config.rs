use anyhow::Result;
use serde::Deserialize;
use std::env;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub port: Option<String>,
    pub baud_rate: u32,
    pub buffer_length: usize,
    pub read_chunk_size: usize,
    pub write_queue_size: usize,
    pub broadcast_channel_size: usize,
    pub binary_max_bytes: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            port: env::var("SERIAL_PORT").ok(),
            baud_rate: env::var("SERIAL_BAUD_RATE")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(9600),
            buffer_length: env::var("SERIAL_BUFFER_LENGTH")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(100),
            read_chunk_size: env::var("SERIAL_READ_CHUNK_SIZE")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(8192),
            write_queue_size: env::var("SERIAL_WRITE_QUEUE_SIZE")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(256),
            broadcast_channel_size: env::var("SERIAL_BROADCAST_CHANNEL_SIZE")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1024),
            binary_max_bytes: env::var("SERIAL_BINARY_MAX_BYTES")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(4096),
        }
    }
}

pub fn load_from_env() -> Result<Config> {
    let mut cfg = Config::default();
    if cfg.buffer_length == 0 {
        anyhow::bail!("SERIAL_BUFFER_LENGTH must be > 0");
    }

    if let Ok(value) = env::var("SERIAL_BAUD_RATE") {
        if let Ok(parsed) = value.parse::<u32>() {
            cfg.baud_rate = parsed;
        }
    }

    if let Ok(port) = env::var("SERIAL_PORT") {
        cfg.port = Some(port);
    }

    Ok(cfg)
}
