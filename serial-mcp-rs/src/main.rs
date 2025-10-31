mod config;
mod errors;
mod serial;
mod service;
mod transport;

use anyhow::anyhow;
use anyhow::Result;
use clap::Parser;
use rmcp::ServiceExt;
use service::SerialMcpService;
use std::path::PathBuf;
use tokio::pin;
use tokio::signal;
use tracing_appender::rolling;
use tracing_subscriber::{fmt, EnvFilter};

#[derive(Debug, Parser)]
#[command(
    name = "serial-mcp-rs",
    version,
    about = "Rust Serial MCP server (stdio)"
)]
struct Args {
    /// 初始串口（可选，可含通配符）
    #[arg(short = 'p', long = "port")]
    port: Option<String>,
    /// 波特率
    #[arg(short = 'b', long = "baud", default_value_t = 9600)]
    baud: u32,
    /// 缓冲长度
    #[arg(short = 'l', long = "buffer-length", default_value_t = 100)]
    buffer_length: usize,
    /// 额外串口配置（可重复），格式如：alias=COM12,port=COM12,baud=115200,buffer=200
    #[arg(long="port-config", value_name="SPEC", action = clap::ArgAction::Append)]
    port_config: Vec<String>,
}

#[derive(Debug, Clone)]
struct PortCliConfig {
    alias: String,
    device: String,
    baud: u32,
    buffer_length: usize,
}

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();

    let args = Args::parse();
    let mut cfg = config::load_from_env()?;
    if let Some(ref p) = args.port {
        cfg.port = Some(p.clone());
    }
    cfg.baud_rate = args.baud;
    cfg.buffer_length = args.buffer_length;
    tracing::info!(?cfg, "Starting serial-mcp Rust server");

    let hub = serial::SerialHub::new();

    let flush_env = std::env::var("SERIAL_FLUSH").unwrap_or_else(|_| "on-demand".into());
    let policy = match flush_env.to_ascii_lowercase().as_str() {
        "always" => serial::FlushPolicy::Always,
        "never" => serial::FlushPolicy::Never,
        _ => serial::FlushPolicy::OnDemand,
    };
    let bin_max = std::env::var("SERIAL_BINARY_MAX")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(4096);

    let port_specs = collect_port_cli_configs(&cfg, &args)?;
    tracing::info!(?port_specs, "Preconfigured serial ports");

    for spec in &port_specs {
        let manager = hub
            .open_port(&spec.alias, &spec.device, spec.baud, spec.buffer_length)
            .await?;
        manager.set_flush_policy(policy);
        manager.set_binary_max(bin_max);
    }

    let default_port = port_specs.first().map(|p| p.alias.clone());

    let service = SerialMcpService::new(hub.clone(), default_port);
    let server = service.serve(transport::stdio()).await?;

    let cancel_token = server.cancellation_token();
    let wait_fut = server.waiting();
    pin!(wait_fut);

    tokio::select! {
        res = &mut wait_fut => {
            match res {
                Ok(reason) => tracing::info!(?reason, "Stdio peer closed. Shutting down."),
                Err(err) => return Err(err.into()),
            }
        }
        _ = signal::ctrl_c() => {
            tracing::warn!("Received Ctrl+C, cancelling server");
            cancel_token.cancel();
            match wait_fut.await {
                Ok(reason) => tracing::info!(?reason, "Server cancelled"),
                Err(join_err) => return Err(join_err.into()),
            }
        }
    }

    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new("serial_mcp_rs=info,rmcp=info,serial_mcp_rs::serial=info")
    });

    let log_dir = PathBuf::from("logs");
    let _ = std::fs::create_dir_all(&log_dir);
    let file_appender = rolling::daily(log_dir, "serial-mcp-rs.log");
    let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);

    fmt()
        .with_env_filter(filter)
        .with_target(false)
        .with_ansi(false)
        .with_writer(non_blocking)
        .init();
}

fn collect_port_cli_configs(cfg: &config::Config, args: &Args) -> Result<Vec<PortCliConfig>> {
    let mut configs = Vec::new();
    if let Some(device) = cfg.port.clone() {
        configs.push(PortCliConfig {
            alias: device.clone(),
            device,
            baud: cfg.baud_rate,
            buffer_length: cfg.buffer_length,
        });
    }

    for spec in &args.port_config {
        configs.push(parse_port_spec(spec, cfg.baud_rate, cfg.buffer_length)?);
    }

    Ok(configs)
}

fn parse_port_spec(spec: &str, default_baud: u32, default_buffer: usize) -> Result<PortCliConfig> {
    let mut alias: Option<String> = None;
    let mut device: Option<String> = None;
    let mut baud: Option<u32> = None;
    let mut buffer: Option<usize> = None;

    for part in spec.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }

        if let Some((key, value)) = part.split_once('=') {
            let key = key.trim().to_ascii_lowercase();
            let value = value.trim();
            match key.as_str() {
                "alias" | "name" => alias = Some(value.to_string()),
                "port" | "device" => device = Some(value.to_string()),
                "baud" => {
                    baud = Some(
                        value
                            .parse()
                            .map_err(|_| anyhow!("invalid baud in '{spec}'"))?,
                    )
                }
                "buffer" | "buffer_length" => {
                    buffer = Some(
                        value
                            .parse()
                            .map_err(|_| anyhow!("invalid buffer length in '{spec}'"))?,
                    )
                }
                _ => return Err(anyhow!("unrecognized key '{key}' in '{spec}'")),
            }
        } else {
            if device.is_none() {
                device = Some(part.to_string());
                if alias.is_none() {
                    alias = Some(part.to_string());
                }
            } else if alias.is_none() {
                alias = Some(part.to_string());
            } else {
                return Err(anyhow!("unable to parse segment '{part}' in '{spec}'"));
            }
        }
    }

    let device = device.ok_or_else(|| anyhow!("port/device missing in '{spec}'"))?;
    let alias = alias.unwrap_or_else(|| device.clone());
    let baud = baud.unwrap_or(default_baud);
    let buffer_length = buffer.unwrap_or(default_buffer);

    Ok(PortCliConfig {
        alias,
        device,
        baud,
        buffer_length,
    })
}
