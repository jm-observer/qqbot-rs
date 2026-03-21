# Task 03: WebSocket 网关实现

## 任务概述

实现与 QQ 服务器的 WebSocket 连接管理，包括连接建立、心跳机制、自动重连、会话恢复等核心功能。这是插件与服务器通信的核心。

---

## 任务目标

### 1. 连接管理
- 建立 WebSocket 连接到 QQ Gateway
- 处理连接建立（Hello 协议）
- 发送 Identify/Resume 请求
- 管理连接状态机

### 2. 心跳机制
- 自动发送心跳包（Op=1）
- 处理心跳确认（Op=11）
- 检测连接超时

### 3. 会话恢复
- 持久化 session_id 和 seq
- 支持断线后 Resume
- 处理 Invalid Session 情况

### 4. 自动重连
- 指数退避重连策略
- 区分不同断开原因
- 限制重连次数

### 5. 事件分发
- 接收并解析 Dispatch 事件
- 根据事件类型路由到对应处理器
- 维护消息顺序性

---

## 实现方式

### 1. 创建网关模块结构

```
src/gateway/
├── mod.rs              # 模块入口
├── connection.rs       # WebSocket 连接管理
├── heartbeat.rs        # 心跳机制
├── resume.rs           # 会话恢复
├── reconnect.rs        # 自动重连策略
└── dispatcher.rs       # 事件分发
```

### 2. 连接状态机 (src/gateway/connection.rs)

```rust
use std::sync::Arc;
use tokio::sync::RwLock;
use crate::events::BotEvent;

/// 连接状态
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    /// 初始状态
    Disconnected,
    /// 正在连接
    Connecting,
    /// 已连接，等待 Hello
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
    pub ws_url: String,
    pub app_id: String,
    pub client_secret: String,
    pub intents: u32,
    pub shard: [u32; 2],
    pub reconnect_max_attempts: u32,
    pub heartbeat_timeout_ms: u64,
}

impl Default for GatewayConfig {
    fn default() -> Self {
        Self {
            ws_url: String::new(),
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
pub struct GatewayConnection {
    config: Arc<GatewayConfig>,
    state: Arc<RwLock<ConnectionState>>,
    session_id: Arc<RwLock<Option<String>>>,
    last_seq: Arc<RwLock<Option<u64>>>,
    last_connect_time: Arc<RwLock<u64>>,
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

    /// 获取当前状态
    pub async fn get_state(&self) -> ConnectionState {
        *self.state.read().await
    }

    /// 获取 session_id
    pub async fn get_session_id(&self) -> Option<String> {
        self.session_id.read().await.clone()
    }

    /// 获取 last_seq
    pub async fn get_last_seq(&self) -> Option<u64> {
        *self.last_seq.read().await
    }
}
```

### 3. WebSocket 连接实现 (src/gateway/connection.rs 续)

```rust
use crate::api::auth::get_access_token;
use crate::events::types::{HelloData, IdentifyData, ResumeData, WSPayload};
use tokio_tungstenite::tungstenite::Message;
use tokio::time::{sleep, timeout, Duration};

impl GatewayConnection {
    /// 启动网关连接
    pub async fn start(&self, event_handler: impl Fn(BotEvent) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'static>> + Send + Sync + 'static) -> Result<(), crate::utils::error::OpenClawError> {
        tracing::info!("Starting QQ Bot WebSocket Gateway");

        let mut reconnect_attempts = 0;
        let mut is_aborted = false;

        while !is_aborted && reconnect_attempts < self.config.reconnect_max_attempts {
            let state_guard = self.state.write().await;
            *state_guard = ConnectionState::Connecting;
            drop(state_guard);

            match self.connect_once(&event_handler).await {
                Ok(()) => {
                    tracing::info!("WebSocket connection successful");
                    reconnect_attempts = 0; // 连接成功，重置重试计数
                }
                Err(e) => {
                    tracing::error!("WebSocket connection failed: {}", e);
                    reconnect_attempts += 1;
                    
                    if reconnect_attempts >= self.config.reconnect_max_attempts {
                        tracing::error!("Max reconnect attempts reached");
                        *self.state.write().await = ConnectionState::Failed;
                        return Err(e);
                    }

                    let delay = self.get_reconnect_delay(reconnect_attempts);
                    tracing::info!("Reconnecting in {}ms (attempt {})", delay, reconnect_attempts);
                    sleep(Duration::from_millis(delay)).await;
                }
            }
        }

        Ok(())
    }

    /// 单次连接尝试
    async fn connect_once(
        &self,
        event_handler: &(dyn Fn(BotEvent) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'static>> + Send + Sync),
    ) -> Result<(), crate::utils::error::OpenClawError> {
        // 获取 access_token
        let access_token = get_access_token(&self.config.app_id, &self.config.client_secret).await?;
        self.config.ws_url.clone()

        // 建立 WebSocket 连接
        let (ws_stream, _) = tokio_tungstenite::connect_async(&self.config.ws_url).await?;
        let (mut write, mut read) = ws_stream.split();

        *self.state.write().await = ConnectionState::Connected;
        let last_connect_time = crate::events::types::timestamp::now_millis();
        *self.last_connect_time.write().await = last_connect_time as u64;

        // 心跳间隔（从服务器 Hello 获取）
        let mut heartbeat_interval: Option<u64> = None;
        let mut heartbeat_handle: Option<tokio::task::JoinHandle<()>> = None;

        // 处理消息循环
        loop {
            // 读取 WebSocket 消息
            let raw_msg = match timeout(
                Duration::from_secs(30),
                read.next()
            ).await {
                Ok(Some(Ok(msg))) => msg,
                Ok(Some(Err(e))) => {
                    tracing::error!("WebSocket error: {}", e);
                    break;
                }
                Ok(None) => {
                    tracing::info!("WebSocket connection closed");
                    break;
                }
                Err(_) => {
                    tracing::warn!("Read timeout, pinging...");
                    // 心跳超时，发送心跳
                    if let Some(interval) = heartbeat_interval {
                        if let Err(e) = self.send_heartbeat(&mut write, *self.last_seq.read().await).await {
                            tracing::error!("Heartbeat failed: {}", e);
                            break;
                        }
                    }
                    continue;
                }
            };

            // 解析消息
            match raw_msg {
                Message::Text(text) => {
                    let payload: WSPayload = serde_json::from_str(&text)?;
                    tracing::debug!("Received WebSocket message: op={:?}", payload.op);

                    // 更新 seq
                    if let Some(s) = payload.s {
                        *self.last_seq.write().await = Some(s);
                    }

                    // 处理不同操作码
                    match payload.op {
                        OpCode::Hello => {
                            let hello_data: HelloData = serde_json::from_value(payload.d)?;
                            heartbeat_interval = Some(hello_data.heartbeat_interval);

                            // 启动心跳
                            if let Some(handle) = heartbeat_handle {
                                handle.abort();
                            }
                            heartbeat_handle = Some(self.start_heartbeat(
                                write.clone(),
                                hello_data.heartbeat_interval,
                            ).await);

                            // 发送 Identify 或 Resume
                            if let Some(ref session) = *self.session_id.read().await {
                                if let Some(seq) = *self.last_seq.read().await {
                                    tracing::info!("Attempting to resume session: {}", session);
                                    self.send_resume(&mut write, &access_token, session, seq).await?;
                                } else {
                                    self.send_identify(&mut write, &access_token).await?;
                                }
                            } else {
                                self.send_identify(&mut write, &access_token).await?;
                            }
                        }

                        OpCode::Dispatch => {
                            if let Some(event_type) = payload.t {
                                let event: BotEvent = serde_json::from_value(payload.d)?;
                                tracing::info!("Event: {} (s={:?})", event_type, payload.s);
                                
                                // 调用事件处理器
                                event_handler(event).await;
                            }
                        }

                        OpCode::HeartbeatAck => {
                            tracing::debug!("Heartbeat ACK");
                        }

                        OpCode::Reconnect => {
                            tracing::info!("Server requested reconnect");
                            break;
                        }

                        OpCode::InvalidSession => {
                            let can_resume: bool = serde_json::from_value(payload.d)?;
                            tracing::warn!("Invalid session, can_resume={}", can_resume);

                            if !can_resume {
                                // 清除 session，重新 identify
                                *self.session_id.write().await = None;
                                *self.last_seq.write().await = None;
                            }
                            break;
                        }

                        _ => {
                            tracing::debug!("Unhandled opcode: {:?}", payload.op);
                        }
                    }
                }

                Message::Ping(data) => {
                    tracing::debug!("Received ping, responding with pong");
                    write.send(Message::Pong(data)).await?;
                }

                Message::Close(_) => {
                    tracing::info!("WebSocket closed by server");
                    break;
                }

                _ => {}
            }
        }

        // 清理
        if let Some(handle) = heartbeat_handle {
            handle.abort();
        }

        *self.state.write().await = ConnectionState::Disconnected;
        Ok(())
    }
}
```

### 4. 心跳实现 (src/gateway/heartbeat.rs)

```rust
use tokio::time::{interval, Duration};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

/// 启动心跳定时器
pub async fn start_heartbeat(
    mut write: tokio_tungstenite::tungstenite::WebSocketStream<tokio::net::TcpStream>::SplitSink<
        tokio::net::TcpStream,
        Message,
    >,
    interval_ms: u64,
) -> tokio::task::JoinHandle<()> {
    let mut interval_timer = interval(Duration::from_millis(interval_ms));

    tokio::task::spawn(async move {
        loop {
            interval_timer.tick().await;

            let payload = serde_json::json!({
                "op": OpCode::Heartbeat as u8,
                "d": null // 或者 seq
            });

            if let Err(e) = write.send(Message::Text(payload.to_string())).await {
                tracing::error!("Heartbeat failed: {}", e);
                break;
            }

            tracing::debug!("Heartbeat sent");
        }
    })
}

/// 发送心跳（同步版本）
pub async fn send_heartbeat(
    write: &mut tokio_tungstenite::tungstenite::WebSocketStream<tokio::net::TcpStream>::SplitSink<
        tokio::net::TcpStream,
        Message,
    >,
    seq: Option<u64>,
) -> Result<(), crate::utils::error::OpenClawError> {
    let payload = serde_json::json!({
        "op": OpCode::Heartbeat as u8,
        "d": seq
    });

    write.send(Message::Text(payload.to_string())).await?;
    Ok(())
}
```

### 5. 会话恢复 (src/gateway/resume.rs)

```rust
use crate::gateway::GatewayConnection;
use crate::events::types::WSPayload;
use tokio_tungstenite::tungstenite::Message;

/// 恢复会话
pub async fn resume_session(
    ws: &mut tokio_tungstenite::tungstenite::WebSocketStream<tokio::net::TcpStream>,
    access_token: &str,
    session_id: &str,
    seq: u64,
) -> Result<(), crate::utils::error::OpenClawError> {
    let payload = serde_json::json!({
        "op": OpCode::Resume as u8,
        "d": ResumeData {
            token: format!("QQBot {}", access_token),
            session_id: session_id.to_string(),
            seq,
        }
    });

    ws.send(Message::Text(payload.to_string())).await?;
    Ok(())
}

/// 保存会话状态
pub async fn save_session(
    session_id: &str,
    last_seq: u64,
    account_id: &str,
) -> Result<(), crate::utils::error::OpenClawError> {
    use tokio::fs;
    use std::path::Path;

    let data_dir = get_qqbot_data_dir();
    let session_path = Path::new(&data_dir).join(format!("session-{}.json", account_id));

    let session_data = serde_json::json!({
        "session_id": session_id,
        "last_seq": last_seq,
        "last_connected_at": crate::events::types::timestamp::now_millis(),
        "account_id": account_id,
    });

    fs::write(&session_path, serde_json::to_string_pretty(&session_data)?).await?;
    Ok(())
}

/// 加载会话状态
pub async fn load_session(account_id: &str) -> Option<(String, u64)> {
    use tokio::fs;
    use std::path::Path;

    let data_dir = get_qqbot_data_dir();
    let session_path = Path::new(&data_dir).join(format!("session-{}.json", account_id));

    if !session_path.exists() {
        return None;
    }

    match fs::read_to_string(&session_path).await {
        Ok(content) => {
            let data: serde_json::Value = serde_json::from_str(&content).ok()?;
            let session_id = data.get("session_id")?.as_str()?.to_string();
            let last_seq = data.get("last_seq")?.as_u64()?;
            Some((session_id, last_seq))
        }
        Err(_) => None,
    }
}

/// 清除会话状态
pub async fn clear_session(account_id: &str) -> Result<(), crate::utils::error::OpenClawError> {
    use tokio::fs;
    use std::path::Path;

    let data_dir = get_qqbot_data_dir();
    let session_path = Path::new(&data_dir).join(format!("session-{}.json", account_id));

    if session_path.exists() {
        fs::remove_file(&session_path).await?;
    }

    Ok(())
}

/// 获取 QQ Bot 数据目录
fn get_qqbot_data_dir() -> String {
    std::env::var("QQBOT_DATA_DIR")
        .unwrap_or_else(|_| {
            #[cfg(target_os = "windows")]
            return format!("{}\\.openclaw\\qqbot", std::env::var("USERPROFILE").unwrap_or_default());
            
            #[cfg(not(target_os = "windows"))]
            return format!("{}/.openclaw/qqbot", std::env::var("HOME").unwrap_or_default());
        })
}
```

### 6. 重连策略 (src/gateway/reconnect.rs)

```rust
use crate::gateway::ConnectionState;

/// 重连延迟配置（指数退避）
const RECONNECT_DELAYS: &[u64] = &[
    1000,   // 1 秒
    2000,   // 2 秒
    5000,   // 5 秒
    10000,  // 10 秒
    30000,  // 30 秒
    60000,  // 60 秒
];

/// 快速断开阈值（毫秒）
const QUICK_DISCONNECT_THRESHOLD: u64 = 5000;

/// 计算重连延迟
pub fn get_reconnect_delay(attempt: u32) -> u64 {
    let idx = (attempt as usize).min(RECONNECT_DELAYS.len() - 1);
    RECONNECT_DELAYS[idx]
}

/// 判断是否为快速断开
pub fn is_quick_disconnect(last_connect_time: u64) -> bool {
    let now = crate::events::types::timestamp::now_millis() as u64;
    now - last_connect_time < QUICK_DISCONNECT_THRESHOLD
}

/// 错误码对应的处理策略
pub fn handle_disconnect_code(code: u16) -> ReconnectStrategy {
    match code {
        // Token 无效，需要刷新 token
        4004 => ReconnectStrategy::RefreshToken,
        
        // 会话失效，需要重新 identify
        4006 | 4007 | 4009 => ReconnectStrategy::ReIdentify,
        
        // 限流断开
        4008 => ReconnectStrategy::WaitThenReconnect(60000),
        
        // 内部错误，需要重新 identify
        4900..=4913 => ReconnectStrategy::ReIdentify,
        
        // 机器人已下架/封禁，不重连
        4914 | 4915 => ReconnectStrategy::Abort,
        
        // 其他错误，正常重连
        _ => ReconnectStrategy::Normal,
    }
}

/// 重连策略
pub enum ReconnectStrategy {
    /// 正常重连
    Normal,
    
    /// 刷新 token 后重连
    RefreshToken,
    
    /// 重新 identify
    ReIdentify,
    
    /// 等待指定时间后重连
    WaitThenReconnect(u64),
    
    /// 放弃重连
    Abort,
}
```

### 7. 事件分发器 (src/gateway/dispatcher.rs)

```rust
use crate::events::types::{BotEvent, C2CMessageEvent, GuildMessageEvent, GroupMessageEvent};
use crate::utils::error::Result;

/// 事件处理器 trait
pub trait EventHandler: Send + Sync {
    fn handle_c2c_message(&self, event: C2CMessageEvent) -> Result<()>;
    fn handle_guild_message(&self, event: GuildMessageEvent) -> Result<()>;
    fn handle_direct_message(&self, event: GuildMessageEvent) -> Result<()>;
    fn handle_group_message(&self, event: GroupMessageEvent) -> Result<()>;
}

/// 事件分发器
pub struct EventDispatcher {
    handler: Box<dyn EventHandler>,
}

impl EventDispatcher {
    pub fn new(handler: Box<dyn EventHandler>) -> Self {
        Self { handler }
    }

    /// 分发事件
    pub fn dispatch(&self, event: BotEvent) -> Result<()> {
        match event {
            BotEvent::C2CMessageCreate(e) => {
                self.handler.handle_c2c_message(e)
            }
            BotEvent::AtMessageCreate(e) => {
                self.handler.handle_guild_message(e)
            }
            BotEvent::DirectMessageCreate(e) => {
                self.handler.handle_direct_message(e)
            }
            BotEvent::GroupAtMessageCreate(e) => {
                self.handler.handle_group_message(e)
            }
        }
    }
}

/// 事件路由
pub struct EventRouter;

impl EventRouter {
    /// 解析事件类型
    pub fn route(event_type: &str) -> EventType {
        match event_type {
            "C2C_MESSAGE_CREATE" => EventType::C2C,
            "AT_MESSAGE_CREATE" => EventType::Guild,
            "DIRECT_MESSAGE_CREATE" => EventType::Direct,
            "GROUP_AT_MESSAGE_CREATE" => EventType::Group,
            _ => EventType::Unknown,
        }
    }
}

/// 事件类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventType {
    C2C,
    Guild,
    Direct,
    Group,
    Unknown,
}

/// 事件元信息
#[derive(Debug, Clone)]
pub struct EventMetadata {
    pub event_type: String,
    pub sequence: Option<u64>,
    pub timestamp: i64,
    pub message_id: String,
    pub sender_id: String,
}
```

### 8. 模块入口 (src/gateway/mod.rs)

```rust
//! WebSocket 网关模块
//! 
//! 负责与 QQ 服务器的 WebSocket 连接管理。
//! 
//! # 示例
//! ```rust
//! use openclaw_qqbot::gateway::{GatewayConnection, GatewayConfig};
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
//!             tracing::info!("Received event: {:?}", event);
//!         })
//!     }).await?;
//!     
//!     Ok(())
//! }
//! ```

pub mod connection;
pub mod heartbeat;
pub mod resume;
pub mod reconnect;
pub mod dispatcher;

pub use connection::{GatewayConnection, GatewayConfig, ConnectionState};
pub use heartbeat::{start_heartbeat, send_heartbeat};
pub use resume::{resume_session, save_session, load_session, clear_session};
pub use reconnect::{get_reconnect_delay, handle_disconnect_code, ReconnectStrategy};
pub use dispatcher::{EventDispatcher, EventHandler, EventRouter, EventType};
```

---

## 测试方法

### 1. 单元测试

#### 测试 WebSocket 消息解析

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::types::OpCode;

    #[test]
    fn test_hello_payload_deserialization() {
        let json = r#"{
            "op": 10,
            "d": {
                "heartbeat_interval": 45000
            }
        }"#;

        let payload: WSPayload = serde_json::from_str(json).unwrap();
        assert_eq!(payload.op, OpCode::Hello);
    }

    #[test]
    fn test_dispatch_payload_deserialization() {
        let json = r#"{
            "op": 0,
            "s": 123,
            "t": "C2C_MESSAGE_CREATE",
            "d": {
                "id": "msg123",
                "content": "Hello",
                "author": { "user_openid": "user456" },
                "timestamp": "2025-01-01T12:00:00.000Z"
            }
        }"#;

        let payload: WSPayload = serde_json::from_str(json).unwrap();
        assert_eq!(payload.op, OpCode::Dispatch);
        assert_eq!(payload.s, Some(123));
        assert_eq!(payload.t, Some("C2C_MESSAGE_CREATE".to_string()));
    }

    #[test]
    fn test_reconnect_delay_calculation() {
        assert_eq!(get_reconnect_delay(0), 1000);
        assert_eq!(get_reconnect_delay(1), 2000);
        assert_eq!(get_reconnect_delay(2), 5000);
        assert_eq!(get_reconnect_delay(100), 60000); // 超过数组长度，返回最大值
    }

    #[test]
    fn test_disconnect_code_handling() {
        match handle_disconnect_code(4004) {
            ReconnectStrategy::RefreshToken => assert!(true),
            _ => panic!("Expected RefreshToken strategy"),
        }

        match handle_disconnect_code(4914) {
            ReconnectStrategy::Abort => assert!(true),
            _ => panic!("Expected Abort strategy"),
        }
    }
}
```

### 2. 集成测试

#### 模拟 WebSocket 服务器

```rust
#[cfg(test)]
mod integration_tests {
    use super::*;
    use tokio_tungstenite::tungstenite::Message;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn test_gateway_connection() {
        // 启动测试服务器
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        // 启动服务器协程
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let (mut ws_stream, _) = tokio_tungstenite::accept_async(stream).await.unwrap();

            // 发送 Hello 消息
            let hello = serde_json::json!({
                "op": OpCode::Hello as u8,
                "d": { "heartbeat_interval": 5000 }
            });
            ws_stream.send(Message::Text(hello.to_string())).await.unwrap();
        });

        // 客户端连接
        let config = GatewayConfig {
            ws_url: format!("ws://{}", addr),
            app_id: "test_app".to_string(),
            client_secret: "test_secret".to_string(),
            ..Default::default()
        };

        let gateway = GatewayConnection::new(config);
        let state = gateway.get_state().await;
        
        // 测试连接状态
        assert_eq!(state, ConnectionState::Disconnected);
    }

    #[tokio::test]
    async fn test_heartbeat_timer() {
        let heartbeat_interval = 5000u64;
        
        // 测试心跳间隔是否正确
        let start = std::time::Instant::now();
        
        // 这里应该模拟心跳发送
        // 实际测试需要更复杂的 mock
        
        let elapsed = start.elapsed();
        assert!(elapsed.as_millis() < 100); // 测试应该立即完成
    }
}
```

### 3. 端到端测试

```rust
#[cfg(test)]
mod e2e_tests {
    use super::*;
    use std::sync::Arc;
    use tokio::sync::mpsc;

    #[tokio::test]
    async fn test_full_message_flow() {
        let (tx, mut rx) = mpsc::channel::<String>(100);

        // 模拟事件处理器
        let handler = move |event: BotEvent| {
            let tx = tx.clone();
            Box::pin(async move {
                let event_str = match event {
                    BotEvent::C2CMessageCreate(e) => format!("C2C: {}", e.content),
                    BotEvent::AtMessageCreate(e) => format!("Guild: {}", e.content),
                    _ => "Unknown".to_string(),
                };
                tx.send(event_str).await.unwrap();
            })
        };

        // 注意：实际端到端测试需要真实的 QQ 服务器连接
        // 这里仅演示测试结构
        assert!(handler != Box::new(|_| Box::pin(async {})));
    }
}
```

---

## 测试数据

### 1. Hello 事件

```json
{
  "op": 10,
  "d": {
    "heartbeat_interval": 45000
  }
}
```

### 2. Dispatch 事件（C2C 消息）

```json
{
  "op": 0,
  "s": 12345,
  "t": "C2C_MESSAGE_CREATE",
  "d": {
    "id": "msg-abc-123",
    "content": "你好",
    "author": {
      "user_openid": "user-xyz-789"
    },
    "timestamp": "2025-01-01T12:34:56.789Z"
  }
}
```

### 3. 识别请求

```json
{
  "op": 2,
  "d": {
    "token": "QQBot test_token_123",
    "intents": 15,
    "shard": [0, 1]
  }
}
```

### 4. 恢复请求

```json
{
  "op": 6,
  "d": {
    "token": "QQBot test_token_123",
    "session_id": "session-abc-123",
    "seq": 100
  }
}
```

### 5. 心跳请求

```json
{
  "op": 1,
  "d": 100
}
```

### 6. 无效会话响应

```json
{
  "op": 9,
  "d": false
}
```

---

## 验收标准

- [ ] WebSocket 连接能够成功建立
- [ ] Hello 协议能够正确处理
- [ ] Identify 和 Resume 请求能够正确发送
- [ ] 心跳机制正常工作（定时发送）
- [ ] 心跳超时检测生效
- [ ] 事件能够正确解析和分发
- [ ] 会话能够持久化和恢复
- [ ] 自动重连策略正确（指数退避）
- [ ] 不同错误码正确处理（4004, 4006, 4008, 4914, 4915 等）
- [ ] 单元测试全部通过
- [ ] 集成测试通过
- [ ] 代码通过 clippy 检查

---

## 文件结构

```
src/gateway/
├── mod.rs              # 模块入口（包含文档示例）
├── connection.rs       # 连接管理和状态机
├── heartbeat.rs        # 心跳机制
├── resume.rs           # 会话恢复和持久化
├── reconnect.rs        # 重连策略
└── dispatcher.rs       # 事件分发
```

---

## 下一步

完成此任务后，继续执行 [Task 04: REST API 客户端](./04-rest-api-client.md)

此时，WebSocket 网关已完全实现，可以：
1. 与 QQ 服务器建立连接
2. 接收消息事件
3. 自动重连
4. 恢复会话

但还不能发送消息，Task 04 将实现 REST API 客户端。