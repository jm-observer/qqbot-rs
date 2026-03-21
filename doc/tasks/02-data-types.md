# Task 02: 数据结构定义

## 任务概述

定义完整的类型系统，包括 WebSocket 协议消息、事件类型、API 请求/响应类型。这是后续网关和 API 实现的基础。

---

## 任务目标

### 1. WebSocket 协议类型
- 定义所有 WebSocket 操作码（OpCode）
- 定义 Hello、Identify、Resume 等消息结构
- 定义心跳数据结构

### 2. 事件类型
- C2C_MESSAGE_CREATE（私聊消息）
- AT_MESSAGE_CREATE（频道@消息）
- DIRECT_MESSAGE_CREATE（频道私信）
- GROUP_AT_MESSAGE_CREATE（群组@消息）

### 3. API 类型
- Token 请求/响应
- 消息发送请求/响应
- 媒体上传请求/响应

### 4. 辅助类型
- 时间戳处理
- 附件类型
- 用户信息结构

---

## 实现方式

### 1. 创建模块文件

在 `src/events/types.rs` 中定义所有类型。

### 2. WebSocket 协议消息

```rust
/// WebSocket 操作码
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OpCode {
    /// 服务器推送事件
    #[serde(rename = "0")]
    Dispatch = 0,
    
    /// 客户端心跳
    #[serde(rename = "1")]
    Heartbeat = 1,
    
    /// 建立新会话
    #[serde(rename = "2")]
    Identify = 2,
    
    /// 恢复会话
    #[serde(rename = "6")]
    Resume = 6,
    
    /// 服务器要求重连
    #[serde(rename = "7")]
    Reconnect = 7,
    
    /// 会话无效
    #[serde(rename = "9")]
    InvalidSession = 9,
    
    /// 连接欢迎消息
    #[serde(rename = "10")]
    Hello = 10,
    
    /// 心跳确认
    #[serde(rename = "11")]
    HeartbeatAck = 11,
}

/// WebSocket 消息载荷
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WSPayload {
    pub op: OpCode,
    pub d: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub s: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub t: Option<String>,
}

/// Hello 事件数据
#[derive(Debug, Clone, Deserialize)]
pub struct HelloData {
    pub heartbeat_interval: u64, // 毫秒
}

/// Identify 事件数据
#[derive(Debug, Clone, Serialize)]
pub struct IdentifyData {
    pub token: String,
    pub intents: u32,
    pub shard: [u32; 2],
}

/// Resume 事件数据
#[derive(Debug, Clone, Serialize)]
pub struct ResumeData {
    pub token: String,
    pub session_id: String,
    pub seq: u64,
}

/// Ready 事件数据
#[derive(Debug, Clone, Deserialize)]
pub struct ReadyData {
    pub session_id: String,
    pub user: Option<UserInfo>,
    pub guilds: Vec<GuildInfo>,
}

/// 用户信息
#[derive(Debug, Clone, Deserialize)]
pub struct UserInfo {
    pub id: String,
    pub username: String,
    pub discriminator: String,
    pub avatar: Option<String>,
    pub bot: bool,
}

/// 频道/服务器信息
#[derive(Debug, Clone, Deserialize)]
pub struct GuildInfo {
    pub id: String,
    pub name: String,
}
```

### 3. 事件类型定义

```rust
/// Bot 事件枚举
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "t")]
pub enum BotEvent {
    #[serde(rename = "C2C_MESSAGE_CREATE")]
    C2CMessageCreate(C2CMessageEvent),
    
    #[serde(rename = "AT_MESSAGE_CREATE")]
    AtMessageCreate(GuildMessageEvent),
    
    #[serde(rename = "DIRECT_MESSAGE_CREATE")]
    DirectMessageCreate(GuildMessageEvent),
    
    #[serde(rename = "GROUP_AT_MESSAGE_CREATE")]
    GroupAtMessageCreate(GroupMessageEvent),
}

/// 私聊消息事件
#[derive(Debug, Clone, Deserialize)]
pub struct C2CMessageEvent {
    pub id: String,
    pub content: String,
    pub author: C2CAuthor,
    pub timestamp: String,
    pub attachments: Option<Vec<Attachment>>,
    pub message_scene: Option<MessageScene>,
    pub msg_seq: Option<i64>,
}

/// 私聊消息作者
#[derive(Debug, Clone, Deserialize)]
pub struct C2CAuthor {
    pub user_openid: String,
}

/// 频道消息事件
#[derive(Debug, Clone, Deserialize)]
pub struct GuildMessageEvent {
    pub id: String,
    pub content: String,
    pub author: GuildAuthor,
    pub timestamp: String,
    pub channel_id: String,
    pub guild_id: String,
    pub attachments: Option<Vec<Attachment>>,
    pub message_scene: Option<MessageScene>,
}

/// 频道消息作者
#[derive(Debug, Clone, Deserialize)]
pub struct GuildAuthor {
    pub id: String,
    pub username: String,
    pub discriminator: String,
    pub avatar: Option<String>,
}

/// 群组消息事件
#[derive(Debug, Clone, Deserialize)]
pub struct GroupMessageEvent {
    pub id: String,
    pub content: String,
    pub author: GroupAuthor,
    pub timestamp: String,
    pub group_openid: String,
    pub attachments: Option<Vec<Attachment>>,
    pub message_scene: Option<MessageScene>,
}

/// 群组消息作者
#[derive(Debug, Clone, Deserialize)]
pub struct GroupAuthor {
    pub member_openid: String,
}

/// 消息引用场景
#[derive(Debug, Clone, Deserialize)]
pub struct MessageScene {
    #[serde(default)]
    pub ext: String,
}

/// 消息附件
#[derive(Debug, Clone, Deserialize)]
pub struct Attachment {
    #[serde(rename = "content_type")]
    pub content_type: Option<String>,
    pub url: Option<String>,
    #[serde(rename = "file_size")]
    pub file_size: Option<u64>,
    #[serde(rename = "file_uuid")]
    pub file_uuid: Option<String>,
    #[serde(rename = "voice_wav_url")]
    pub voice_wav_url: Option<String>,
    #[serde(rename = "asr_refer_text")]
    pub asr_refer_text: Option<String>,
    pub filename: Option<String>,
}

/// 音频附件判断辅助方法
impl Attachment {
    pub fn is_voice(&self) -> bool {
        self.content_type
            .as_ref()
            .map(|t| t.starts_with("audio/") || t.contains("silk") || t.contains("pcm"))
            .unwrap_or(false)
    }
    
    pub fn is_image(&self) -> bool {
        self.content_type
            .as_ref()
            .map(|t| t.starts_with("image/"))
            .unwrap_or(false)
    }
}
```

### 4. API 类型定义

#### 4.1 Token 相关

```rust
/// Token 请求
#[derive(Debug, Clone, Serialize)]
pub struct TokenRequest {
    #[serde(rename = "appId")]
    pub app_id: String,
    
    #[serde(rename = "clientSecret")]
    pub client_secret: String,
}

/// Token 响应
#[derive(Debug, Clone, Deserialize)]
pub struct TokenResponse {
    #[serde(rename = "access_token")]
    pub access_token: String,
    
    #[serde(rename = "expires_in")]
    pub expires_in: i64,
}

/// Token 状态
#[derive(Debug, Clone)]
pub struct TokenStatus {
    pub token: String,
    pub expires_at: chrono::DateTime<chrono::Utc>,
    pub is_valid: bool,
}
```

#### 4.2 消息发送

```rust
/// 消息发送响应
#[derive(Debug, Clone, Deserialize)]
pub struct MessageResponse {
    pub id: String,
    pub timestamp: String,
    #[serde(default)]
    pub ext_info: Option<ExtInfo>,
}

/// 扩展信息
#[derive(Debug, Clone, Deserialize)]
pub struct ExtInfo {
    #[serde(rename = "ref_idx")]
    pub ref_idx: Option<String>,
}

/// C2C 消息发送请求
#[derive(Debug, Clone, Serialize)]
pub struct C2CMessageRequest {
    pub open_id: String,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub msg_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub markdown: Option<MarkdownPayload>,
}

/// 频道消息发送请求
#[derive(Debug, Clone, Serialize)]
pub struct ChannelMessageRequest {
    pub channel_id: String,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub msg_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub markdown: Option<MarkdownPayload>,
}

/// 群组消息发送请求
#[derive(Debug, Clone, Serialize)]
pub struct GroupMessageRequest {
    pub group_open_id: String,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub msg_id: Option<String>,
}

/// Markdown 消息载荷
#[derive(Debug, Clone, Serialize)]
pub struct MarkdownPayload {
    pub template_id: u32,
    pub params: Vec<MarkdownParam>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MarkdownParam {
    pub key: String,
    pub values: Vec<String>,
}
```

#### 4.3 媒体上传

```rust
/// 媒体文件类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaType {
    Image,
    Voice,
    Video,
    File,
}

impl MediaType {
    pub fn as_str(&self) -> &'static str {
        match self {
            MediaType::Image => "image",
            MediaType::Voice => "voice",
            MediaType::Video => "video",
            MediaType::File => "file",
        }
    }
    
    pub fn from_content_type(content_type: &str) -> Option<MediaType> {
        if content_type.starts_with("image/") {
            Some(MediaType::Image)
        } else if content_type.starts_with("audio/") || content_type.contains("silk") {
            Some(MediaType::Voice)
        } else if content_type.starts_with("video/") {
            Some(MediaType::Video)
        } else {
            Some(MediaType::File)
        }
    }
}

/// 媒体上传请求
#[derive(Debug, Clone, Serialize)]
pub struct MediaUploadRequest {
    #[serde(rename = "file_type")]
    pub file_type: u32,
    
    #[serde(rename = "srv_send_msg")]
    pub srv_send_msg: bool,
    
    #[serde(rename = "file_data")]
    pub file_data: String, // Base64 编码
}

/// 媒体上传响应
#[derive(Debug, Clone, Deserialize)]
pub struct MediaUploadResponse {
    #[serde(rename = "file_uuid")]
    pub file_uuid: String,
    
    #[serde(rename = "file_info")]
    pub file_info: String,
    
    #[serde(rename = "file_size")]
    pub file_size: u64,
    
    pub ttl: i64,
}

/// C2C 媒体消息请求
#[derive(Debug, Clone, Serialize)]
pub struct C2CMediaMessageRequest {
    pub open_id: String,
    pub msg_id: String,
    pub content: String,
    pub media: MediaInfo,
}

/// 媒体信息
#[derive(Debug, Clone, Serialize)]
pub struct MediaInfo {
    pub file_type: u32,
    pub file_uuid: String,
    pub file_info: String,
    pub ttl: i64,
}

/// 群组媒体消息请求
#[derive(Debug, Clone, Serialize)]
pub struct GroupMediaMessageRequest {
    pub group_open_id: String,
    pub msg_id: String,
    pub content: String,
    pub media: MediaInfo,
}

/// 文件类型常量（对应 QQ 协议）
pub mod media_file_type {
    pub const IMAGE: u32 = 1;
    pub const VOICE: u32 = 2;
    pub const VIDEO: u32 = 3;
    pub const FILE: u32 = 4;
}
```

### 5. 辅助工具类型

```rust
/// 时间戳处理
pub mod timestamp {
    use chrono::{DateTime, Utc};
    
    /// 将 ISO 8601 字符串解析为时间戳
    pub fn parse_iso8601(s: &str) -> Result<DateTime<Utc>, chrono::ParseError> {
        // 处理多种时间格式
        let formats = [
            "%Y-%m-%dT%H:%M:%S%.fZ",
            "%Y-%m-%dT%H:%M:%SZ",
            "%Y-%m-%dT%H:%M:%S%.f%:z",
        ];
        
        for fmt in &formats {
            if let Ok(dt) = DateTime::parse_from_str(s, fmt) {
                return Ok(dt.with_timezone(&Utc));
            }
        }
        
        // 尝试使用 chrono 的自动解析
        DateTime::parse_from_rfc3339(s).map(|dt| dt.with_timezone(&Utc))
    }
    
    /// 获取当前时间戳（毫秒）
    pub fn now_millis() -> i64 {
        Utc::now().timestamp_millis()
    }
}

/// 引用索引解析
pub mod ref_index {
    use regex::Regex;
    use once_cell::sync::Lazy;
    
    static REF_IDX_REGEX: Lazy<Regex> = 
        Lazy::new(|| Regex::new(r"ref_idx=(?P<ref>[0-9a-fA-F-]+)").unwrap());
    static MSG_IDX_REGEX: Lazy<Regex> = 
        Lazy::new(|| Regex::new(r"msg_idx=(?P<msg>[0-9a-fA-F-]+)").unwrap());
    
    #[derive(Debug, Clone)]
    pub struct RefIndices {
        pub ref_msg_idx: Option<String>,
        pub msg_idx: Option<String>,
    }
    
    pub fn parse_ref_indices(ext: &str) -> RefIndices {
        let ref_msg_idx = REF_IDX_REGEX
            .captures(ext)
            .and_then(|c| c.name("ref"))
            .map(|m| m.as_str().to_string());
        
        let msg_idx = MSG_IDX_REGEX
            .captures(ext)
            .and_then(|c| c.name("msg"))
            .map(|m| m.as_str().to_string());
        
        RefIndices { ref_msg_idx, msg_idx }
    }
}

/// 网关意图常量
pub mod intents {
    /// 完整权限位
    pub const FULL_INTENTS: u32 = 0b1111;
    
    /// 权限描述
    pub const FULL_INTENTS_DESC: &str = "c2c_message,at_message,group_message,direct_message";
}
```

### 6. 配置类型

```rust
/// 机器人配置
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BotConfig {
    #[serde(rename = "appId")]
    pub app_id: String,
    
    #[serde(rename = "clientSecret")]
    pub client_secret: String,
    
    #[serde(default)]
    pub markdown_support: bool,
    
    #[serde(default)]
    pub system_prompt: Option<String>,
    
    #[serde(default)]
    pub allow_from: Vec<String>,
    
    #[serde(default)]
    pub audio_format_policy: AudioFormatPolicy,
    
    #[serde(default)]
    pub image_server_base_url: Option<String>,
}

/// 音频格式策略
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AudioFormatPolicy {
    #[serde(default)]
    pub stt_direct_formats: Vec<String>,
    
    #[serde(default)]
    pub upload_direct_formats: Vec<String>,
    
    #[serde(default = "default_true")]
    pub transcode_enabled: bool,
}

fn default_true() -> bool {
    true
}

impl Default for AudioFormatPolicy {
    fn default() -> Self {
        Self {
            stt_direct_formats: vec!["wav".to_string(), "mp3".to_string()],
            upload_direct_formats: vec!["silk".to_string(), "wav".to_string()],
            transcode_enabled: true,
        }
    }
}
```

---

## 测试方法

### 1. JSON 反序列化测试

```rust
#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_c2c_message_deserialize() {
        let json = r#"{
            "t": "C2C_MESSAGE_CREATE",
            "s": 123,
            "op": 0,
            "d": {
                "id": "msg123",
                "content": "Hello, bot!",
                "author": {
                    "user_openid": "user123"
                },
                "timestamp": "2025-01-01T12:00:00.000Z",
                "message_scene": {
                    "ext": "ref_idx=abc123"
                }
            }
        }"#;
        
        let event: WSPayload = serde_json::from_str(json).unwrap();
        assert_eq!(event.op, OpCode::Dispatch);
        assert_eq!(event.s, Some(123));
        
        // 进一步验证事件内容
        let bot_event: BotEvent = serde_json::from_str(json).unwrap();
        match bot_event {
            BotEvent::C2CMessageCreate(e) => {
                assert_eq!(e.id, "msg123");
                assert_eq!(e.content, "Hello, bot!");
                assert_eq!(e.author.user_openid, "user123");
            }
            _ => panic!("Expected C2C_MESSAGE_CREATE"),
        }
    }
    
    #[test]
    fn test_group_message_deserialize() {
        let json = r#"{
            "t": "GROUP_AT_MESSAGE_CREATE",
            "op": 0,
            "d": {
                "id": "group-msg-456",
                "content": "@bot 你好",
                "author": {
                    "member_openid": "member789"
                },
                "timestamp": "2025-01-01T12:30:00.000Z"
            }
        }"#;
        
        let bot_event: BotEvent = serde_json::from_str(json).unwrap();
        match bot_event {
            BotEvent::GroupAtMessageCreate(e) => {
                assert_eq!(e.id, "group-msg-456");
                assert_eq!(e.author.member_openid, "member789");
            }
            _ => panic!("Expected GROUP_AT_MESSAGE_CREATE"),
        }
    }
    
    #[test]
    fn test_attachment_voice_detection() {
        let attachment = Attachment {
            content_type: Some("audio/silk".to_string()),
            url: Some("http://example.com/audio.silk".to_string()),
            file_size: None,
            file_uuid: None,
            voice_wav_url: Some("http://example.com/audio.wav".to_string()),
            asr_refer_text: None,
            filename: Some("voice.silk".to_string()),
        };
        
        assert!(attachment.is_voice());
        assert!(!attachment.is_image());
    }
    
    #[test]
    fn test_media_type_detection() {
        assert_eq!(
            MediaType::from_content_type("image/png"),
            Some(MediaType::Image)
        );
        assert_eq!(
            MediaType::from_content_type("audio/silk"),
            Some(MediaType::Voice)
        );
        assert_eq!(
            MediaType::from_content_type("video/mp4"),
            Some(MediaType::Video)
        );
        assert_eq!(
            MediaType::from_content_type("application/pdf"),
            Some(MediaType::File)
        );
    }
    
    #[test]
    fn test_ref_index_parsing() {
        let ext = "ref_idx=abc123-def456 msg_idx=789ghi";
        let indices = ref_index::parse_ref_indices(ext);
        
        assert_eq!(indices.ref_msg_idx, Some("abc123-def456".to_string()));
        assert_eq!(indices.msg_idx, Some("789ghi".to_string()));
    }
    
    #[test]
    fn test_token_request_serialization() {
        let request = TokenRequest {
            app_id: "123456".to_string(),
            client_secret: "secret789".to_string(),
        };
        
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("appId"));
        assert!(json.contains("clientSecret"));
    }
    
    #[test]
    fn test_media_file_type_constants() {
        assert_eq!(media_file_type::IMAGE, 1);
        assert_eq!(media_file_type::VOICE, 2);
        assert_eq!(media_file_type::VIDEO, 3);
        assert_eq!(media_file_type::FILE, 4);
    }
}
```

### 2. 集成测试 - 端到端 JSON 解析

```rust
#[cfg(test)]
mod integration_tests {
    use super::*;
    
    #[test]
    fn test_full_ws_payload_dispatch() {
        let json = r#"{
            "op": 0,
            "s": 42,
            "t": "C2C_MESSAGE_CREATE",
            "d": {
                "id": "test-123",
                "content": "Test message",
                "author": { "user_openid": "user-456" },
                "timestamp": "2025-01-01T00:00:00.000Z"
            }
        }"#;
        
        let payload: WSPayload = serde_json::from_str(json).unwrap();
        assert_eq!(payload.op, OpCode::Dispatch);
        assert_eq!(payload.s, Some(42));
        assert_eq!(payload.t, Some("C2C_MESSAGE_CREATE".to_string()));
    }
}
```

---

## 测试数据

### 1. 完整的消息事件示例

```json
{
  "op": 0,
  "s": 12345,
  "t": "C2C_MESSAGE_CREATE",
  "d": {
    "id": "msg-abc-123",
    "content": "你好，请帮我查一下天气",
    "author": {
      "user_openid": "user-xyz-789"
    },
    "timestamp": "2025-01-01T12:34:56.789Z",
    "message_scene": {
      "ext": "ref_idx=def456-ghi789"
    },
    "attachments": [
      {
        "content_type": "audio/silk",
        "url": "//multimedia.ctapi.wx.qq.com/xxx.silk",
        "voice_wav_url": "//multimedia.ctapi.wx.qq.com/xxx.wav",
        "asr_refer_text": "你好，请帮我查一下天气",
        "filename": "voice_123.silk",
        "file_size": 10240
      }
    ]
  }
}
```

### 2. 媒体上传响应示例

```json
{
  "file_uuid": "uuid-123-abc",
  "file_info": "info-xyz-789",
  "file_size": 524288,
  "ttl": 86400
}
```

### 3. Token 响应示例

```json
{
  "access_token": "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9...",
  "expires_in": 7200
}
```

---

## 验收标准

- [ ] 所有类型能够正确序列化/反序列化
- [ ] 单元测试全部通过
- [ ] 类型定义覆盖所有消息类型
- [ ] 媒体类型检测正确
- [ ] 引用索引解析正确
- [ ] 时间戳处理正确
- [ ] 代码通过 clippy 检查

---

## 文件结构

```
src/events/
├── mod.rs              # 模块入口
└── types.rs            # 所有类型定义

src/api/
└── types.rs            # API 相关类型（可选，也可放在 events/types.rs）
```

### src/events/mod.rs

```rust
//! 事件处理模块
//! 
//! 包含所有事件类型定义和辅助工具。

pub mod types;

pub use types::*;
```

---

## 下一步

完成此任务后，继续执行 [Task 03: WebSocket 网关实现](./03-websocket-gateway.md)