//! WebSocket 连接示例
//!
//! 此示例演示如何建立与 QQ Bot 服务器的 WebSocket 连接。
//!
//! # 运行方式
//!
//! ```bash
//! # 设置日志级别（可选）
//! export RUST_LOG=openclaw_qqbot=debug
//!
//! # 运行示例
//! cargo run --example websocket_connect
//! ```
//!
//! # 注意事项
//!
//! - 此示例使用占位实现，仅演示连接流程
//! - 实际的 WebSocket 连接功能将在 Task 03 中完整实现
//! - 需要配置有效的 appId 和 clientSecret 才能连接真实服务器

use log::{debug, info, warn};
use openclaw_qqbot::events::types::BotEvent;
use openclaw_qqbot::gateway::{GatewayConfig, GatewayConnection};
use openclaw_qqbot::utils::error::Result;
use std::time::Duration;
use log::LevelFilter::Debug;

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志系统

    let _ = custom_utils::logger::logger_feature("app", "debug,rustls=info", Debug, false).build();
    info!("========================================");
    info!("  OpenClaw QQBot WebSocket 连接示例");
    info!("========================================");

    // 从环境变量读取配置，或使用默认值
    let app_id = std::env::var("QQBOT_APP_ID").unwrap_or_else(|_| "your_app_id".to_string());
    let client_secret =
        std::env::var("QQBOT_CLIENT_SECRET").unwrap_or_else(|_| "your_client_secret".to_string());

    if app_id == "your_app_id" || client_secret == "your_client_secret" {
        warn!("⚠️  使用默认配置，无法连接真实服务器");
        warn!("💡 请设置环境变量:");
        warn!("   export QQBOT_APP_ID=your_actual_app_id");
        warn!("   export QQBOT_CLIENT_SECRET=your_actual_client_secret");
        warn!("");
        warn!("📝 本示例将演示连接流程，但不会实际连接服务器");
    }

    // 创建网关配置
    let config = GatewayConfig {
        ws_url: std::env::var("QQBOT_WS_URL")
            .unwrap_or_else(|_| "wss://api.sgroup.qq.com".to_string()),
        app_id,
        client_secret,
        intents: openclaw_qqbot::events::types::intents::FULL_INTENTS,
        shard: [0, 1],
        reconnect_max_attempts: 10,
        heartbeat_timeout_ms: 60000,
    };

    info!("🔧 网关配置:");
    info!("   WebSocket URL: {}", config.ws_url);
    info!("   App ID: {}", config.app_id);
    info!("   Intents: 0b{:04b} (全权限)", config.intents);
    info!("   分片：[{}, {}]", config.shard[0], config.shard[1]);
    info!("   最大重连次数：{}", config.reconnect_max_attempts);

    // 创建网关连接
    let gateway = GatewayConnection::new(config);

    // 检查初始状态
    let initial_state = gateway.get_state().await;
    info!("📊 初始连接状态: {:?}", initial_state);

    // 演示事件处理闭包
    let event_handler = |event: BotEvent| -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'static>> {
        Box::pin(async move {
            info!("📨 收到事件：{}", event.event_type());

            // 打印事件基本信息
            info!("   消息 ID: {}", event.message_id());
            info!(
                "   内容：{}",
                event.content().chars().take(100).collect::<String>()
            );
            info!("   发送者：{}", event.sender_id());

            if let Some(name) = event.sender_name() {
                info!("   发送者名称：{}", name);
            }

            if let Some(attachments) = event.attachments() {
                let count = attachments.len();
                info!("   附件数量：{}", count);
            }
        })
    };

    info!("");
    info!("🚀 启动网关连接...");
    info!("");
    info!("💡 提示:");
    info!("   - 此示例使用了占位实现");
    info!("   - 实际连接功能将在 Task 03 中完成");
    info!("   - 当前状态：{:?}", initial_state);
    info!("");

    // 尝试启动网关（会返回 NotInitialized 错误，因为功能尚未实现）
    match gateway.start(event_handler).await {
        Ok(()) => {
            info!("✅ 网关启动成功");

            // 保持运行，等待连接
            info!("🔄 等待连接...");

            // 定期检查连接状态
            loop {
                tokio::time::sleep(Duration::from_secs(5)).await;
                let state = gateway.get_state().await;
                debug!("当前状态：{:?}", state);
            }
        }
        Err(e) => {
            warn!("⚠️  网关启动返回错误（预期行为）: {}", e);
            info!("");
            info!("📋 下一步:");
            info!("   1. 完成 Task 03: WebSocket 网关实现");
            info!("   2. 配置有效的 appId 和 clientSecret");
            info!("   3. 重新运行此示例");
            info!("");
            info!("🔗 相关文档:");
            info!("   - Task 03 文档：docs/rust-port/tasks/03-websocket-gateway.md");
            info!("   - QQ Bot 文档：https://bot.q.qq.com/wiki/");
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gateway_config_creation() {
        let config = GatewayConfig {
            ws_url: "wss://test.example.com".to_string(),
            app_id: "test_app".to_string(),
            client_secret: "test_secret".to_string(),
            ..Default::default()
        };

        assert_eq!(config.ws_url, "wss://test.example.com");
        assert_eq!(config.app_id, "test_app");
        assert_eq!(
            config.intents,
            openclaw_qqbot::events::types::intents::FULL_INTENTS
        );
    }

    #[tokio::test]
    async fn test_gateway_connection_creation() {
        let config = GatewayConfig::default();
        let gateway = GatewayConnection::new(config);

        assert_eq!(
            gateway.get_state().await,
            openclaw_qqbot::gateway::ConnectionState::Disconnected
        );
        assert!(gateway.get_session_id().await.is_none());
        assert!(gateway.get_last_seq().await.is_none());
    }
}
