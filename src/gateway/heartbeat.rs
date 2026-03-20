//! OpenClaw QQBot 心跳机制模块
//!
//! 负责 WebSocket 连接的心跳维护，确保连接活跃。
//!
//! # 模块功能
//!
//! - **心跳发送**: 定期发送心跳包保持连接活跃
//! - **心跳超时检测**: 检测连接是否超时
//! - **心跳间隔管理**: 根据服务器配置调整心跳间隔

use crate::utils::error::Result;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::time::Duration;

/// 心跳配置
#[derive(Debug, Clone)]
pub struct HeartbeatConfig {
    /// 心跳间隔（毫秒）
    pub interval_ms: u64,

    /// 心跳超时（毫秒）
    pub timeout_ms: u64,

    /// 是否启用心跳
    pub enabled: bool,
}

impl Default for HeartbeatConfig {
    fn default() -> Self {
        Self {
            interval_ms: 45000, // 45 秒
            timeout_ms: 60000,  // 60 秒
            enabled: true,
        }
    }
}

/// 心跳控制器
pub struct HeartbeatController {
    config: HeartbeatConfig,
    is_running: Arc<Mutex<bool>>,
    handle: Arc<Mutex<Option<tokio::task::JoinHandle<()>>>>,
}

impl HeartbeatController {
    /// 创建新的心跳控制器
    pub fn new(config: HeartbeatConfig) -> Self {
        Self {
            config,
            is_running: Arc::new(Mutex::new(false)),
            handle: Arc::new(Mutex::new(None)),
        }
    }

    /// 启动心跳，发送信号到指定的通道
    pub async fn start_with_channel(&self, tx: tokio::sync::mpsc::Sender<()>) {
        self.stop().await;

        let interval_ms = self.config.interval_ms;
        let is_running = self.is_running.clone();
        *is_running.lock().await = true;

        let handle = tokio::spawn(async move {
            let mut timer = tokio::time::interval(Duration::from_millis(interval_ms));
            timer.tick().await; // 跳过第一个立即触发的 tick
            loop {
                timer.tick().await;
                if tx.send(()).await.is_err() {
                    log::debug!("[heartbeat] Channel closed, stopping");
                    break;
                }
                log::debug!("[heartbeat] Signal sent");
            }
        });

        *self.handle.lock().await = Some(handle);
    }

    /// 停止心跳
    pub async fn stop(&self) {
        *self.is_running.lock().await = false;
        if let Some(handle) = self.handle.lock().await.take() {
            handle.abort();
        }
    }

    /// 检查心跳是否正在运行
    pub async fn is_running(&self) -> bool {
        *self.is_running.lock().await
    }
}

/// 发送心跳包（构建心跳 JSON 载荷）
pub fn build_heartbeat_payload(seq: Option<u64>) -> String {
    serde_json::json!({
        "op": 1,
        "d": seq
    })
    .to_string()
}

/// 启动心跳定时器
///
/// 返回 JoinHandle 以便调用方可以在需要时取消心跳任务。
pub fn start_heartbeat(interval_ms: u64) -> tokio::task::JoinHandle<()> {
    log::info!(
        "[heartbeat] Starting heartbeat timer (interval={}ms)",
        interval_ms
    );

    tokio::task::spawn(async move {
        let mut timer = tokio::time::interval(Duration::from_millis(interval_ms));
        timer.tick().await; // 跳过第一个立即触发的 tick
        loop {
            timer.tick().await;
            log::debug!("[heartbeat] Heartbeat tick");
        }
    })
}

/// 启动心跳定时器，通过 mpsc 通道发送信号
pub fn spawn_heartbeat_task(
    interval_ms: u64,
    tx: tokio::sync::mpsc::Sender<()>,
) -> tokio::task::JoinHandle<()> {
    log::info!(
        "[heartbeat] Starting heartbeat task (interval={}ms)",
        interval_ms
    );

    tokio::spawn(async move {
        let mut timer = tokio::time::interval(Duration::from_millis(interval_ms));
        timer.tick().await; // 跳过第一个立即触发的 tick
        loop {
            timer.tick().await;
            if tx.send(()).await.is_err() {
                log::debug!("[heartbeat] Channel closed, stopping heartbeat task");
                break;
            }
            log::debug!("[heartbeat] Heartbeat signal sent");
        }
    })
}

/// 发送心跳（简单版本）
pub async fn send_heartbeat(_seq: Option<u64>) -> Result<()> {
    log::debug!("[heartbeat] Heartbeat payload built (seq={:?})", _seq);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_heartbeat_config_default() {
        let config = HeartbeatConfig::default();
        assert_eq!(config.interval_ms, 45000);
        assert_eq!(config.timeout_ms, 60000);
        assert!(config.enabled);
    }

    #[test]
    fn test_heartbeat_config_custom() {
        let config = HeartbeatConfig {
            interval_ms: 30000,
            timeout_ms: 45000,
            enabled: true,
        };

        assert_eq!(config.interval_ms, 30000);
        assert_eq!(config.timeout_ms, 45000);
    }

    #[tokio::test]
    async fn test_heartbeat_controller() {
        let controller = HeartbeatController::new(HeartbeatConfig::default());

        // 初始状态应该为 false
        assert!(!controller.is_running().await);

        // 启动心跳
        let (tx, _rx) = tokio::sync::mpsc::channel(1);
        controller.start_with_channel(tx).await;

        // 停止心跳
        controller.stop().await;
        assert!(!controller.is_running().await);
    }

    #[test]
    fn test_build_heartbeat_payload() {
        let payload = build_heartbeat_payload(Some(42));
        let parsed: serde_json::Value = serde_json::from_str(&payload).unwrap();
        assert_eq!(parsed["op"], 1);
        assert_eq!(parsed["d"], 42);
    }

    #[test]
    fn test_build_heartbeat_payload_null_seq() {
        let payload = build_heartbeat_payload(None);
        let parsed: serde_json::Value = serde_json::from_str(&payload).unwrap();
        assert_eq!(parsed["op"], 1);
        assert!(parsed["d"].is_null());
    }

    #[tokio::test]
    async fn test_spawn_heartbeat_task() {
        let (tx, mut rx) = tokio::sync::mpsc::channel(10);
        let handle = spawn_heartbeat_task(50, tx); // 50ms interval for fast testing

        // 等待几个心跳
        tokio::time::sleep(Duration::from_millis(180)).await;

        // 应该收到至少 2 个信号
        let mut count = 0;
        while rx.try_recv().is_ok() {
            count += 1;
        }
        assert!(count >= 2, "Expected at least 2 heartbeats, got {}", count);

        handle.abort();
    }
}
