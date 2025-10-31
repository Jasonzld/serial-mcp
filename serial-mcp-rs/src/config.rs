use anyhow::Result;
use serde::Deserialize;
use std::env;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub port: Option<String>,
    pub baud_rate: u32,
    pub buffer_length: usize,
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
