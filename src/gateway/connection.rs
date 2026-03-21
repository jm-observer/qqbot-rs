//! WebSocket 连接管理
//!
//! 负责与 QQ 服务器的 WebSocket 连接的完整生命周期管理，
//! 包括连接建立、消息处理、心跳维护、自动重连等。

use crate::api::auth::{get_access_token, get_gateway_url};
use crate::events::types::{
    BotEvent, C2CMessageEvent, GroupMessageEvent, GuildMessageEvent, HelloData, OpCode, ReadyData,
    WSPayload,
};
use crate::gateway::reconnect::{
    get_reconnect_delay, handle_disconnect_code, is_quick_disconnect, ReconnectStrategy,
};
use crate::gateway::resume;
use crate::utils::error::{BotError, Result};
use crate::utils::time::now_millis;
use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;
use log::{debug, info};
use tokio::sync::RwLock;
use tokio::time::Duration;
use tungstenite::client::IntoClientRequest;
use tungstenite::Message;

/// WebSocket 流类型别名
type WsStream =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;
/// WebSocket 写入端类型别名
type WsSink = futures_util::stream::SplitSink<WsStream, Message>;

/// 网关连接状态
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    /// 初始状态，未连接
    Disconnected,
    /// 正在建立连接
    Connecting,
    /// 已连接，等待 Hello 消息
    Connected,
    /// 已识别（Identify/Resume 完成）
    Identified,
    /// 正在重连
    Reconnecting,
    /// 连接失败，停止
    Failed,
}

/// 网关连接配置
#[derive(Debug, Clone)]
pub struct GatewayConfig {
    /// WebSocket 服务器 URL
    pub ws_url: String,
    /// 应用 ID
    pub app_id: String,
    /// 客户端密钥
    pub client_secret: String,
    /// 意图位（intents）
    pub intents: u32,
    /// 分片信息 [shard_id, num_shards]
    pub shard: [u32; 2],
    /// 最大重连次数
    pub reconnect_max_attempts: u32,
    /// 心跳超时（毫秒）
    pub heartbeat_timeout_ms: u64,
}

impl Default for GatewayConfig {
    fn default() -> Self {
        Self {
            ws_url: "wss://api.sgroup.qq.com".to_string(),
            app_id: String::new(),
            client_secret: String::new(),
            intents: crate::events::types::intents::FULL_INTENTS,
            shard: [0, 1],
            reconnect_max_attempts: 100,
            heartbeat_timeout_ms: 60000,
        }
    }
}

/// 网关连接管理器
///
/// 负责管理 WebSocket 连接的整个生命周期。
pub struct GatewayConnection {
    config: Arc<GatewayConfig>,
    state: Arc<RwLock<ConnectionState>>,
    session_id: Arc<RwLock<Option<String>>>,
    last_seq: Arc<RwLock<Option<u64>>>,
    last_connect_time: Arc<RwLock<i64>>,
}

impl GatewayConnection {
    /// 创建新的网关连接
    pub fn new(config: GatewayConfig) -> Self {
        Self {
            config: Arc::new(config),
            state: Arc::new(RwLock::new(ConnectionState::Disconnected)),
            session_id: Arc::new(RwLock::new(None)),
            last_seq: Arc::new(RwLock::new(None)),
            last_connect_time: Arc::new(RwLock::new(0)),
        }
    }

    /// 获取当前连接状态
    pub async fn get_state(&self) -> ConnectionState {
        *self.state.read().await
    }

    /// 获取 session_id
    pub async fn get_session_id(&self) -> Option<String> {
        self.session_id.read().await.clone()
    }

    /// 获取最后序列号
    pub async fn get_last_seq(&self) -> Option<u64> {
        *self.last_seq.read().await
    }

    /// 获取配置引用
    pub fn config(&self) -> &GatewayConfig {
        &self.config
    }

    /// 启动网关连接
    ///
    /// 自动管理连接生命周期，包括心跳、重连、会话恢复。
    /// 连接断开后会自动使用指数退避策略重连。
    pub async fn start(
        &self,
        event_handler: impl Fn(
                crate::events::types::BotEvent,
            )
                -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'static>>
            + Send
            + Sync
            + 'static,
    ) -> Result<()> {
        log::info!("[gateway] Starting WebSocket Gateway");

        // 尝试从磁盘加载上次的会话状态（支持进程重启后恢复）
        if let Some((session_id, seq)) = resume::load_session(&self.config.app_id).await {
            log::info!(
                "[gateway] Restored session from disk: session_id={}, seq={}",
                session_id,
                seq
            );
            *self.session_id.write().await = Some(session_id);
            *self.last_seq.write().await = Some(seq);
        }

        let mut reconnect_attempts: u32 = 0;
        let mut quick_disconnect_count: u32 = 0;

        loop {
            *self.state.write().await = ConnectionState::Connecting;

            match self.connect_once(&event_handler).await {
                Ok(close_code) => {
                    // 处理关闭码
                    if let Some(code) = close_code {
                        let strategy = handle_disconnect_code(code);
                        match strategy {
                            ReconnectStrategy::Abort => {
                                log::error!(
                                    "[gateway] Aborting, not reconnecting (code={})",
                                    code
                                );
                                *self.state.write().await = ConnectionState::Failed;
                                return Err(BotError::Other(format!(
                                    "Connection aborted by server (code={})",
                                    code
                                )));
                            }
                            ReconnectStrategy::ReIdentify => {
                                log::info!(
                                    "[gateway] Clearing session for re-identify (code={})",
                                    code
                                );
                                *self.session_id.write().await = None;
                                *self.last_seq.write().await = None;
                                // 清除磁盘会话 + 刷新 token（与 TypeScript 版一致）
                                let _ = resume::clear_session(&self.config.app_id).await;
                                crate::api::auth::clear_token_cache(Some(&self.config.app_id)).await;
                            }
                            ReconnectStrategy::RefreshToken => {
                                log::info!("[gateway] Token refresh needed (code={})", code);
                                crate::api::auth::clear_token_cache(Some(&self.config.app_id)).await;
                            }
                            ReconnectStrategy::WaitThenReconnect(ms) => {
                                log::info!(
                                    "[gateway] Waiting {}ms before reconnect (code={})",
                                    ms,
                                    code
                                );
                                tokio::time::sleep(Duration::from_millis(ms)).await;
                            }
                            ReconnectStrategy::Normal => {
                                // 关闭码 1000 表示正常关闭，不重连
                                if code == 1000 {
                                    log::info!(
                                        "[gateway] Normal close (code=1000), not reconnecting"
                                    );
                                    *self.state.write().await = ConnectionState::Disconnected;
                                    return Ok(());
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    log::error!("[gateway] Connection error: {}", e);
                }
            }

            // 如果连接存活了足够长时间，重置重连计数
            let last_connect = *self.last_connect_time.read().await;
            if last_connect > 0 && !is_quick_disconnect(last_connect) {
                reconnect_attempts = 0;
                quick_disconnect_count = 0;
            } else {
                reconnect_attempts += 1;
                quick_disconnect_count += 1;
            }

            if reconnect_attempts >= self.config.reconnect_max_attempts {
                log::error!(
                    "[gateway] Max reconnect attempts ({}) reached",
                    self.config.reconnect_max_attempts
                );
                *self.state.write().await = ConnectionState::Failed;
                return Err(BotError::Other(
                    "Max reconnect attempts reached".to_string(),
                ));
            }

            *self.state.write().await = ConnectionState::Reconnecting;

            // 连续快速断开次数超过阈值，使用限流等待（与 TypeScript 版一致）
            let delay = if quick_disconnect_count
                >= crate::gateway::reconnect::MAX_QUICK_DISCONNECT_COUNT
            {
                quick_disconnect_count = 0;
                log::warn!(
                    "[gateway] Too many quick disconnects, applying rate limit delay"
                );
                crate::gateway::reconnect::RATE_LIMIT_DELAY
            } else {
                get_reconnect_delay(reconnect_attempts)
            };
            log::info!(
                "[gateway] Reconnecting in {}ms (attempt {})",
                delay,
                reconnect_attempts
            );
            tokio::time::sleep(Duration::from_millis(delay)).await;
        }
    }

    /// 单次连接尝试
    ///
    /// 返回 Ok(Some(code)) 如果服务器发送了关闭帧；
    /// 返回 Ok(None) 如果连接正常结束；
    /// 返回 Err 如果发生错误。
    async fn connect_once(
        &self,
        event_handler: &(dyn Fn(
                BotEvent,
            )
                -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'static>>
            + Send
            + Sync),
    ) -> Result<Option<u16>> {
        // 获取 access_token
        let access_token =
            get_access_token(&self.config.app_id, &self.config.client_secret).await?;
        log::info!("[gateway] Access token obtained successfully");

        // 动态获取网关 URL（与 TypeScript 版 getGatewayUrl 对应）
        let gateway_url = get_gateway_url(&access_token).await?;

        log::info!("[gateway] Connecting to {}", gateway_url);
        // 构建带 User-Agent 的 WebSocket 请求（与 TypeScript 版一致）
        let mut request = gateway_url
            .parse::<tungstenite::http::Uri>()
            .map_err(|e| BotError::Other(format!("Invalid gateway URL: {}", e)))?
            .into_client_request()
            .map_err(|e| BotError::Other(format!("Failed to build WS request: {}", e)))?;
        let version = env!("CARGO_PKG_VERSION");
        request.headers_mut().insert(
            "User-Agent",
            tungstenite::http::HeaderValue::from_str(&format!(
                "QQBotPlugin/{} (Rust)",
                version
            ))
            .unwrap_or_else(|_| tungstenite::http::HeaderValue::from_static("QQBotPlugin/0.0.0 (Rust)")),
        );
        let (ws_stream, _) = tokio_tungstenite::connect_async(request).await?;
        let (mut write, mut read) = ws_stream.split();

        *self.state.write().await = ConnectionState::Connected;
        *self.last_connect_time.write().await = now_millis();

        // 心跳信号通道
        let (hb_tx, mut hb_rx) = tokio::sync::mpsc::channel::<()>(1);
        let mut heartbeat_handle: Option<tokio::task::JoinHandle<()>> = None;
        let mut close_code: Option<u16> = None;

        loop {
            tokio::select! {
                msg = read.next() => {
                    match msg {
                        Some(Ok(Message::Text(text))) => {
                            debug!("message {text}");
                            let payload: WSPayload = match serde_json::from_str(&text) {
                                Ok(p) => p,
                                Err(e) => {
                                    log::warn!("[gateway] Failed to parse message: {}", e);
                                    continue;
                                }
                            };

                            // 更新序列号并持久化（与 TypeScript 版一致，每次 seq 更新都保存到磁盘）
                            if let Some(s) = payload.s {
                                *self.last_seq.write().await = Some(s);
                                if let Some(ref sid) = *self.session_id.read().await {
                                    let _ = resume::save_session(
                                        sid,
                                        Some(s),
                                        &self.config.app_id,
                                    )
                                    .await;
                                }
                            }

                            match payload.op {
                                OpCode::Hello => {
                                    let hello: HelloData = serde_json::from_value(payload.d)?;
                                    log::info!(
                                        "[gateway] Hello received, heartbeat_interval={}ms",
                                        hello.heartbeat_interval
                                    );

                                    // 启动心跳
                                    if let Some(h) = heartbeat_handle.take() {
                                        h.abort();
                                    }
                                    let tx = hb_tx.clone();
                                    let interval = hello.heartbeat_interval;
                                    heartbeat_handle = Some(tokio::spawn(async move {
                                        let mut timer =
                                            tokio::time::interval(Duration::from_millis(interval));
                                        timer.tick().await; // 跳过第一个立即触发的 tick
                                        loop {
                                            timer.tick().await;
                                            if tx.send(()).await.is_err() {
                                                break;
                                            }
                                        }
                                    }));

                                    // 发送 Identify 或 Resume
                                    let session = self.session_id.read().await.clone();
                                    let seq = *self.last_seq.read().await;

                                    if let (Some(ref sid), Some(s)) = (&session, seq) {
                                        log::info!("[gateway] Resuming session: {}", sid);
                                        self.send_resume(&mut write, &access_token, sid, s)
                                            .await?;
                                    } else {
                                        self.send_identify(&mut write, &access_token).await?;
                                    }
                                }

                                OpCode::Dispatch => {
                                    if let Some(ref event_type) = payload.t {
                                        match event_type.as_str() {
                                            "READY" => {
                                                info!("[gateway] Ready heartbeat");
                                                let ready: ReadyData =
                                                    serde_json::from_value(payload.d)?;
                                                *self.session_id.write().await =
                                                    Some(ready.session_id.clone());
                                                *self.state.write().await =
                                                    ConnectionState::Identified;
                                                info!(
                                                    "[gateway] Identified, session_id={}",
                                                    ready.session_id
                                                );

                                                // 保存会话
                                                let _ = crate::gateway::resume::save_session(
                                                    &ready.session_id,
                                                    *self.last_seq.read().await,
                                                    &self.config.app_id,
                                                )
                                                .await;
                                            }
                                            "RESUMED" => {
                                                *self.state.write().await =
                                                    ConnectionState::Identified;
                                                log::info!(
                                                    "[gateway] Session resumed successfully"
                                                );

                                                // 保存会话（与 TypeScript 版一致）
                                                if let Some(ref sid) =
                                                    *self.session_id.read().await
                                                {
                                                    let _ = resume::save_session(
                                                        sid,
                                                        *self.last_seq.read().await,
                                                        &self.config.app_id,
                                                    )
                                                    .await;
                                                }
                                            }
                                            _ => {
                                                match Self::parse_dispatch_event(
                                                    event_type,
                                                    payload.d,
                                                ) {
                                                    Ok(event) => {
                                                        log::info!(
                                                            "[gateway] Event: {} (s={:?})",
                                                            event_type,
                                                            payload.s
                                                        );
                                                        let fut = event_handler(event);
                                                        tokio::spawn(fut);
                                                    }
                                                    Err(e) => {
                                                        log::warn!(
                                                            "[gateway] Failed to parse event {}: {}",
                                                            event_type,
                                                            e
                                                        );
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }

                                OpCode::HeartbeatAck => {
                                    log::debug!("[gateway] Heartbeat ACK");
                                }

                                OpCode::Reconnect => {
                                    log::info!("[gateway] Server requested reconnect");
                                    break;
                                }

                                OpCode::InvalidSession => {
                                    let can_resume = payload.d.as_bool().unwrap_or(false);
                                    log::warn!(
                                        "[gateway] Invalid session, can_resume={}",
                                        can_resume
                                    );
                                    if !can_resume {
                                        *self.session_id.write().await = None;
                                        *self.last_seq.write().await = None;
                                        // 清除磁盘会话 + 刷新 token（与 TypeScript 版一致）
                                        let _ = resume::clear_session(&self.config.app_id).await;
                                        crate::api::auth::clear_token_cache(Some(
                                            &self.config.app_id,
                                        )).await;
                                    }
                                    // 等待 3 秒后重连（与 TypeScript 版 scheduleReconnect(3000) 一致）
                                    tokio::time::sleep(Duration::from_millis(3000)).await;
                                    break;
                                }

                                _ => {
                                    log::debug!("[gateway] Unhandled opcode: {}", payload.op);
                                }
                            }
                        }
                        Some(Ok(Message::Ping(data))) => {
                            log::debug!("[gateway] Received ping, sending pong");
                            write.send(Message::Pong(data)).await?;
                        }
                        Some(Ok(Message::Close(frame))) => {
                            if let Some(ref f) = frame {
                                close_code = Some(f.code.into());
                                log::info!(
                                    "[gateway] WebSocket closed: code={}, reason={}",
                                    f.code,
                                    f.reason
                                );
                            } else {
                                log::info!("[gateway] WebSocket closed by server");
                            }
                            break;
                        }
                        Some(Ok(_)) => {}
                        Some(Err(e)) => {
                            log::error!("[gateway] WebSocket error: {}", e);
                            if let Some(h) = heartbeat_handle.take() {
                                h.abort();
                            }
                            return Err(e.into());
                        }
                        None => {
                            log::info!("[gateway] WebSocket stream ended");
                            break;
                        }
                    }
                }
                Some(()) = hb_rx.recv() => {
                    let seq = *self.last_seq.read().await;
                    let payload = serde_json::json!({
                        "op": 1,
                        "d": seq
                    });
                    if let Err(e) = write.send(Message::Text(payload.to_string())).await {
                        log::error!("[gateway] Failed to send heartbeat: {}", e);
                        break;
                    }
                    log::debug!("[gateway] Heartbeat sent (seq={:?})", seq);
                }
            }
        }

        // 清理
        if let Some(h) = heartbeat_handle.take() {
            h.abort();
        }
        *self.state.write().await = ConnectionState::Disconnected;
        Ok(close_code)
    }

    /// 发送 Identify 请求
    async fn send_identify(&self, write: &mut WsSink, access_token: &str) -> Result<()> {
        let payload = serde_json::json!({
            "op": 2,
            "d": {
                "token": format!("QQBot {}", access_token),
                "intents": self.config.intents,
                "shard": self.config.shard,
            }
        });
        write
            .send(Message::Text(payload.to_string()))
            .await
            .map_err(BotError::WebSocket)?;
        log::info!("[gateway] Identify sent (intents={})", self.config.intents);
        Ok(())
    }

    /// 发送 Resume 请求
    async fn send_resume(
        &self,
        write: &mut WsSink,
        access_token: &str,
        session_id: &str,
        seq: u64,
    ) -> Result<()> {
        let payload = serde_json::json!({
            "op": 6,
            "d": {
                "token": format!("QQBot {}", access_token),
                "session_id": session_id,
                "seq": seq,
            }
        });
        write
            .send(Message::Text(payload.to_string()))
            .await
            .map_err(BotError::WebSocket)?;
        log::info!(
            "[gateway] Resume sent (session_id={}, seq={})",
            session_id,
            seq
        );
        Ok(())
    }

    /// 解析分发事件
    fn parse_dispatch_event(event_type: &str, data: serde_json::Value) -> Result<BotEvent> {
        match event_type {
            "C2C_MESSAGE_CREATE" => {
                let e: C2CMessageEvent = serde_json::from_value(data)?;
                Ok(BotEvent::C2CMessageCreate(e))
            }
            "AT_MESSAGE_CREATE" => {
                let e: GuildMessageEvent = serde_json::from_value(data)?;
                Ok(BotEvent::AtMessageCreate(e))
            }
            "DIRECT_MESSAGE_CREATE" => {
                let e: GuildMessageEvent = serde_json::from_value(data)?;
                Ok(BotEvent::DirectMessageCreate(e))
            }
            "GROUP_AT_MESSAGE_CREATE" => {
                let e: GroupMessageEvent = serde_json::from_value(data)?;
                Ok(BotEvent::GroupAtMessageCreate(e))
            }
            _ => Err(BotError::Other(format!(
                "Unknown event type: {}",
                event_type
            ))),
        }
    }
}

impl Clone for GatewayConnection {
    fn clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            state: self.state.clone(),
            session_id: self.session_id.clone(),
            last_seq: self.last_seq.clone(),
            last_connect_time: self.last_connect_time.clone(),
        }
    }
}

/// 建立 WebSocket 连接（便捷函数）
pub async fn connect(config: &GatewayConfig) -> Result<()> {
    let gateway = GatewayConnection::new(config.clone());
    gateway
        .start(|event| {
            Box::pin(async move {
                log::info!("[gateway] Received event: {:?}", event.event_type());
            })
        })
        .await
}

/// 断开 WebSocket 连接
pub async fn disconnect() {
    log::info!("[gateway] Disconnect requested");
}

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

    #[tokio::test]
    async fn test_gateway_clone() {
        let config = GatewayConfig::default();
        let gateway1 = GatewayConnection::new(config);
        let gateway2 = gateway1.clone();

        assert_eq!(gateway1.get_state().await, gateway2.get_state().await);
    }

    #[test]
    fn test_parse_dispatch_event_c2c() {
        let data = serde_json::json!({
            "id": "msg-123",
            "content": "hello",
            "author": {"user_openid": "user-456"},
            "timestamp": "2025-01-01T12:00:00.000Z"
        });

        let event = GatewayConnection::parse_dispatch_event("C2C_MESSAGE_CREATE", data).unwrap();
        assert_eq!(event.event_type(), "C2C_MESSAGE_CREATE");
        assert_eq!(event.message_id(), "msg-123");
        assert_eq!(event.content(), "hello");
    }

    #[test]
    fn test_parse_dispatch_event_group() {
        let data = serde_json::json!({
            "id": "group-msg-789",
            "content": "@bot test",
            "author": {"member_openid": "member-abc"},
            "timestamp": "2025-01-01T12:00:00.000Z",
            "group_openid": "group-xyz"
        });

        let event =
            GatewayConnection::parse_dispatch_event("GROUP_AT_MESSAGE_CREATE", data).unwrap();
        assert_eq!(event.event_type(), "GROUP_AT_MESSAGE_CREATE");
        assert_eq!(event.message_id(), "group-msg-789");
    }

    #[test]
    fn test_parse_dispatch_event_guild() {
        let data = serde_json::json!({
            "id": "guild-msg-101",
            "content": "hello guild",
            "author": {"id": "author-1", "username": "user", "discriminator": "0001"},
            "timestamp": "2025-01-01T12:00:00.000Z",
            "channel_id": "ch-1",
            "guild_id": "guild-1"
        });

        let event =
            GatewayConnection::parse_dispatch_event("AT_MESSAGE_CREATE", data).unwrap();
        assert_eq!(event.event_type(), "AT_MESSAGE_CREATE");
        assert_eq!(event.message_id(), "guild-msg-101");
    }

    #[test]
    fn test_parse_dispatch_event_unknown() {
        let data = serde_json::json!({});
        let result = GatewayConnection::parse_dispatch_event("UNKNOWN_EVENT", data);
        assert!(result.is_err());
    }
}
