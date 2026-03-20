//! WebSocket 网关模块
//!
//! 负责与 QQ 服务器的 WebSocket 连接管理。
//!
//! # 示例
//!
//! ```rust,no_run
//! use openclaw_qqbot::gateway::{GatewayConnection, GatewayConfig};
//! use openclaw_qqbot::events::types::BotEvent;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let config = GatewayConfig {
//!         ws_url: "wss://api.sgroup.qq.com".to_string(),
//!         app_id: "your_app_id".to_string(),
//!         client_secret: "your_client_secret".to_string(),
//!         ..Default::default()
//!     };
//!
//!     let gateway = GatewayConnection::new(config);
//!
//!     // 启动网关
//!     gateway.start(|event| {
//!         Box::pin(async move {
//!             log::info!("Received event: {:?}", event.event_type());
//!         })
//!     }).await?;
//!
//!     Ok(())
//! }
//! ```

pub mod connection;
pub mod dispatcher;
pub mod heartbeat;
pub mod reconnect;
pub mod resume;

// Re-export common types
pub use connection::{ConnectionState, GatewayConfig, GatewayConnection};
pub use dispatcher::{EventDispatcher, EventHandler, EventRouter, EventType};
pub use heartbeat::{
    build_heartbeat_payload, send_heartbeat, spawn_heartbeat_task, start_heartbeat,
    HeartbeatConfig, HeartbeatController,
};
pub use reconnect::{get_reconnect_delay, handle_disconnect_code, ReconnectStrategy};
pub use resume::{clear_session, load_session, resume_session, save_session};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gateway_config_default() {
        let config = GatewayConfig::default();
        assert_eq!(config.ws_url, "wss://api.sgroup.qq.com");
        assert_eq!(config.shard, [0, 1]);
        assert_eq!(config.reconnect_max_attempts, 100);
    }

    #[test]
    fn test_gateway_config_builder() {
        let config = GatewayConfig {
            ws_url: "wss://custom.example.com".to_string(),
            app_id: "123456".to_string(),
            client_secret: "secret".to_string(),
            ..Default::default()
        };

        assert_eq!(config.ws_url, "wss://custom.example.com");
        assert_eq!(config.app_id, "123456");
        assert_eq!(config.client_secret, "secret");
    }

    #[tokio::test]
    async fn test_gateway_connection_new() {
        let config = GatewayConfig::default();
        let gateway = GatewayConnection::new(config);

        assert_eq!(gateway.get_state().await, ConnectionState::Disconnected);
        assert!(gateway.get_session_id().await.is_none());
        assert!(gateway.get_last_seq().await.is_none());
    }
}
