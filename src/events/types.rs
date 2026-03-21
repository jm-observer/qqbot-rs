//! OpenClaw QQBot 事件类型定义模块
//!
//! 包含所有 WebSocket 协议消息、事件类型、API 请求/响应类型的定义。
//! 这是整个项目的核心类型系统基础。
//!
//! # 模块结构
//!
//! - **WebSocket 协议类型**: OpCode、WSPayload、HelloData 等
//! - **事件类型**: BotEvent、C2CMessageEvent、GuildMessageEvent 等
//! - **API 类型**: TokenRequest、TokenResponse、MessageResponse 等
//! - **辅助类型**: MediaType、时间戳处理、引用索引等
//!
//! # 示例
//!
//! ```rust
//! use openclaw_qqbot::events::types::{WSPayload, OpCode, BotEvent};
//!
//! // 解析 WebSocket 消息
//! let json = r#"{"op": 0, "s": 123, "t": "C2C_MESSAGE_CREATE", "d": {}}"#;
//! let payload: WSPayload = serde_json::from_str(json).unwrap();
//! assert_eq!(payload.op, OpCode::Dispatch);
//! ```

use crate::utils::error::BotError;
use crate::utils::RefIndices;
use serde::{Deserialize, Serialize};
use std::fmt;

// ============================================================================
// WebSocket 协议类型
// ============================================================================

/// WebSocket 操作码
///
/// 定义所有 WebSocket 消息的操作类型。
///
/// QQ 服务器使用整数表示 opcode（如 `{"op": 10, ...}`），
/// 因此使用自定义序列化/反序列化来处理整数值。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpCode {
    /// 服务器推送事件 (数值: 0)
    Dispatch,

    /// 客户端心跳 (数值: 1)
    Heartbeat,

    /// 建立新会话 (数值: 2)
    Identify,

    /// 恢复会话 (数值: 6)
    Resume,

    /// 服务器要求重连 (数值: 7)
    Reconnect,

    /// 会话无效 (数值: 9)
    InvalidSession,

    /// 连接欢迎消息 (数值: 10)
    Hello,

    /// 心跳确认 (数值: 11)
    HeartbeatAck,

    /// 未知操作码
    Unknown(u64),
}

impl Serialize for OpCode {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let value: u64 = match self {
            OpCode::Dispatch => 0,
            OpCode::Heartbeat => 1,
            OpCode::Identify => 2,
            OpCode::Resume => 6,
            OpCode::Reconnect => 7,
            OpCode::InvalidSession => 9,
            OpCode::Hello => 10,
            OpCode::HeartbeatAck => 11,
            OpCode::Unknown(v) => *v,
        };
        serializer.serialize_u64(value)
    }
}

impl<'de> Deserialize<'de> for OpCode {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = u64::deserialize(deserializer)?;
        Ok(match value {
            0 => OpCode::Dispatch,
            1 => OpCode::Heartbeat,
            2 => OpCode::Identify,
            6 => OpCode::Resume,
            7 => OpCode::Reconnect,
            9 => OpCode::InvalidSession,
            10 => OpCode::Hello,
            11 => OpCode::HeartbeatAck,
            v => OpCode::Unknown(v),
        })
    }
}

impl fmt::Display for OpCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpCode::Dispatch => write!(f, "Dispatch (0)"),
            OpCode::Heartbeat => write!(f, "Heartbeat (1)"),
            OpCode::Identify => write!(f, "Identify (2)"),
            OpCode::Resume => write!(f, "Resume (6)"),
            OpCode::Reconnect => write!(f, "Reconnect (7)"),
            OpCode::InvalidSession => write!(f, "Invalid Session (9)"),
            OpCode::Hello => write!(f, "Hello (10)"),
            OpCode::HeartbeatAck => write!(f, "Heartbeat ACK (11)"),
            OpCode::Unknown(v) => write!(f, "Unknown ({})", v),
        }
    }
}

/// WebSocket 消息载荷
///
/// 所有 WebSocket 消息的标准格式。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WSPayload {
    /// 操作码
    pub op: OpCode,

    /// 事件数据（类型取决于 op）
    #[serde(default)]
    pub d: serde_json::Value,

    /// 消息序列号（仅在 Dispatch 事件中存在）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub s: Option<u64>,

    /// 事件类型（仅在 Dispatch 事件中存在）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub t: Option<String>,
}

/// Hello 事件数据
///
/// 连接建立后服务器发送的第一个消息。
#[derive(Debug, Clone, Deserialize)]
pub struct HelloData {
    /// 心跳间隔（毫秒）
    pub heartbeat_interval: u64,
}

/// Identify 事件数据
///
/// 建立新会话时发送的数据。
#[derive(Debug, Clone, Serialize)]
pub struct IdentifyData {
    /// 认证 token
    pub token: String,

    /// 意图位（intents）
    pub intents: u32,

    /// 分片信息 [shard_id, num_shards]
    pub shard: [u32; 2],
}

/// Resume 事件数据
///
/// 恢复会话时发送的数据。
#[derive(Debug, Clone, Serialize)]
pub struct ResumeData {
    /// 认证 token
    pub token: String,

    /// 会话 ID
    pub session_id: String,

    /// 最后的消息序列号
    pub seq: u64,
}

/// Ready 事件数据
///
/// 连接成功后的初始化数据。
#[derive(Debug, Clone, Deserialize)]
pub struct ReadyData {
    /// 会话 ID
    pub session_id: String,

    /// 机器人用户信息
    #[serde(default)]
    pub user: Option<UserInfo>,

    /// 已加入的频道/服务器列表
    #[serde(default)]
    pub guilds: Vec<GuildInfo>,
}

/// 用户信息
/// {"id":"139618562","username":"笔记本","bot":true,"status":1}
#[derive(Debug, Clone, Deserialize)]
pub struct UserInfo {
    /// 用户 ID
    pub id: String,

    /// 用户名
    pub username: String,

    /// 用户区分符（ discriminator）?
    pub discriminator: Option<String>,

    /// 头像 URL
    #[serde(default)]
    pub avatar: Option<String>,

    /// 是否为机器人
    pub bot: bool,
    pub status: usize,
}

/// 频道/服务器信息
#[derive(Debug, Clone, Deserialize)]
pub struct GuildInfo {
    /// 频道/服务器 ID
    pub id: String,

    /// 频道/服务器名称
    pub name: String,
}

// ============================================================================
// Bot 事件类型
// ============================================================================

/// Bot 事件枚举
///
/// 所有可能接收到的事件类型。
/// 使用 serde 的 tag 模式进行反序列化。
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "t", content = "d")]
pub enum BotEvent {
    /// 私聊消息创建
    #[serde(rename = "C2C_MESSAGE_CREATE")]
    C2CMessageCreate(C2CMessageEvent),

    /// 频道 @ 消息创建
    #[serde(rename = "AT_MESSAGE_CREATE")]
    AtMessageCreate(GuildMessageEvent),

    /// 频道私信创建
    #[serde(rename = "DIRECT_MESSAGE_CREATE")]
    DirectMessageCreate(GuildMessageEvent),

    /// 群组 @ 消息创建
    #[serde(rename = "GROUP_AT_MESSAGE_CREATE")]
    GroupAtMessageCreate(GroupMessageEvent),
}

impl BotEvent {
    /// 获取事件类型名称
    pub fn event_type(&self) -> &'static str {
        match self {
            BotEvent::C2CMessageCreate(_) => "C2C_MESSAGE_CREATE",
            BotEvent::AtMessageCreate(_) => "AT_MESSAGE_CREATE",
            BotEvent::DirectMessageCreate(_) => "DIRECT_MESSAGE_CREATE",
            BotEvent::GroupAtMessageCreate(_) => "GROUP_AT_MESSAGE_CREATE",
        }
    }

    /// 获取消息 ID
    pub fn message_id(&self) -> &str {
        match self {
            BotEvent::C2CMessageCreate(e) => &e.id,
            BotEvent::AtMessageCreate(e) => &e.id,
            BotEvent::DirectMessageCreate(e) => &e.id,
            BotEvent::GroupAtMessageCreate(e) => &e.id,
        }
    }

    /// 获取消息内容
    pub fn content(&self) -> &str {
        match self {
            BotEvent::C2CMessageCreate(e) => &e.content,
            BotEvent::AtMessageCreate(e) => &e.content,
            BotEvent::DirectMessageCreate(e) => &e.content,
            BotEvent::GroupAtMessageCreate(e) => &e.content,
        }
    }

    /// 获取发送者 ID
    pub fn sender_id(&self) -> &str {
        match self {
            BotEvent::C2CMessageCreate(e) => &e.author.user_openid,
            BotEvent::AtMessageCreate(e) => &e.author.id,
            BotEvent::DirectMessageCreate(e) => &e.author.id,
            BotEvent::GroupAtMessageCreate(e) => &e.author.member_openid,
        }
    }

    /// 获取发送者名称
    pub fn sender_name(&self) -> Option<&str> {
        match self {
            BotEvent::C2CMessageCreate(_) => None,
            BotEvent::AtMessageCreate(e) => Some(&e.author.username),
            BotEvent::DirectMessageCreate(e) => Some(&e.author.username),
            BotEvent::GroupAtMessageCreate(_) => None,
        }
    }

    /// 获取时间戳
    pub fn timestamp(&self) -> &str {
        match self {
            BotEvent::C2CMessageCreate(e) => &e.timestamp,
            BotEvent::AtMessageCreate(e) => &e.timestamp,
            BotEvent::DirectMessageCreate(e) => &e.timestamp,
            BotEvent::GroupAtMessageCreate(e) => &e.timestamp,
        }
    }

    /// 获取附件列表
    pub fn attachments(&self) -> Option<&Vec<Attachment>> {
        match self {
            BotEvent::C2CMessageCreate(e) => e.attachments.as_ref(),
            BotEvent::AtMessageCreate(e) => e.attachments.as_ref(),
            BotEvent::DirectMessageCreate(e) => e.attachments.as_ref(),
            BotEvent::GroupAtMessageCreate(e) => e.attachments.as_ref(),
        }
    }

    /// 获取消息场景
    pub fn message_scene(&self) -> Option<&MessageScene> {
        match self {
            BotEvent::C2CMessageCreate(e) => e.message_scene.as_ref(),
            BotEvent::AtMessageCreate(e) => e.message_scene.as_ref(),
            BotEvent::DirectMessageCreate(e) => e.message_scene.as_ref(),
            BotEvent::GroupAtMessageCreate(e) => e.message_scene.as_ref(),
        }
    }
}

// ============================================================================
// C2C 消息事件
// ============================================================================

/// 私聊消息事件
#[derive(Debug, Clone, Deserialize)]
pub struct C2CMessageEvent {
    /// 消息 ID
    pub id: String,

    /// 消息内容
    pub content: String,

    /// 消息作者
    pub author: C2CAuthor,

    /// 时间戳（ISO 8601 格式）
    pub timestamp: String,

    /// 消息附件
    #[serde(default)]
    pub attachments: Option<Vec<Attachment>>,

    /// 消息场景（包含引用信息等）
    #[serde(default)]
    pub message_scene: Option<MessageScene>,

    /// 消息序列号
    #[serde(default)]
    pub msg_seq: Option<i64>,
}

/// 私聊消息作者
#[derive(Debug, Clone, Deserialize)]
pub struct C2CAuthor {
    /// 用户 OpenID
    #[serde(rename = "user_openid")]
    pub user_openid: String,
}

// ============================================================================
// 频道消息事件
// ============================================================================

/// 频道消息事件（包括 @ 消息和私信）
#[derive(Debug, Clone, Deserialize)]
pub struct GuildMessageEvent {
    /// 消息 ID
    pub id: String,

    /// 消息内容
    pub content: String,

    /// 消息作者
    pub author: GuildAuthor,

    /// 时间戳（ISO 8601 格式）
    pub timestamp: String,

    /// 频道 ID
    #[serde(rename = "channel_id")]
    pub channel_id: String,

    /// 服务器/频道 ID
    #[serde(rename = "guild_id")]
    pub guild_id: String,

    /// 消息附件
    #[serde(default)]
    pub attachments: Option<Vec<Attachment>>,

    /// 消息场景
    #[serde(default)]
    pub message_scene: Option<MessageScene>,
}

/// 频道消息作者
#[derive(Debug, Clone, Deserialize)]
pub struct GuildAuthor {
    /// 用户 ID
    pub id: String,

    /// 用户名
    pub username: String,

    /// 用户区分符
    pub discriminator: String,

    /// 头像 URL
    #[serde(default)]
    pub avatar: Option<String>,
}

// ============================================================================
// 群组消息事件
// ============================================================================

/// 群组消息事件
#[derive(Debug, Clone, Deserialize)]
pub struct GroupMessageEvent {
    /// 消息 ID
    pub id: String,

    /// 消息内容
    pub content: String,

    /// 消息作者
    pub author: GroupAuthor,

    /// 时间戳（ISO 8601 格式）
    pub timestamp: String,

    /// 群组 OpenID
    #[serde(rename = "group_openid")]
    pub group_openid: String,

    /// 消息附件
    #[serde(default)]
    pub attachments: Option<Vec<Attachment>>,

    /// 消息场景
    #[serde(default)]
    pub message_scene: Option<MessageScene>,
}

/// 群组消息作者
#[derive(Debug, Clone, Deserialize)]
pub struct GroupAuthor {
    /// 成员 OpenID
    #[serde(rename = "member_openid")]
    pub member_openid: String,
}

// ============================================================================
// 消息附件
// ============================================================================

/// 消息附件
#[derive(Debug, Clone, Deserialize)]
pub struct Attachment {
    /// 内容类型（MIME type）
    #[serde(rename = "content_type")]
    pub content_type: Option<String>,

    /// 文件 URL
    pub url: Option<String>,

    /// 文件大小（字节）
    #[serde(rename = "file_size")]
    pub file_size: Option<u64>,

    /// 文件 UUID
    #[serde(rename = "file_uuid")]
    pub file_uuid: Option<String>,

    /// 语音 WAV URL（如果可用）
    #[serde(rename = "voice_wav_url")]
    pub voice_wav_url: Option<String>,

    /// ASR 识别文本（如果可用）
    #[serde(rename = "asr_refer_text")]
    pub asr_refer_text: Option<String>,

    /// 文件名
    pub filename: Option<String>,
}

impl Attachment {
    /// 判断是否为语音附件
    pub fn is_voice(&self) -> bool {
        self.content_type
            .as_ref()
            .map(|t| {
                t.starts_with("audio/")
                    || t.contains("silk")
                    || t.contains("pcm")
                    || t.contains("amr")
            })
            .unwrap_or(false)
    }

    /// 判断是否为图片附件
    pub fn is_image(&self) -> bool {
        self.content_type
            .as_ref()
            .map(|t| t.starts_with("image/"))
            .unwrap_or(false)
    }

    /// 判断是否为视频附件
    pub fn is_video(&self) -> bool {
        self.content_type
            .as_ref()
            .map(|t| t.starts_with("video/"))
            .unwrap_or(false)
    }

    /// 获取音频的 WAV URL（优先使用 wav_url，否则使用原始 url）
    pub fn get_wav_url(&self) -> Option<&str> {
        self.voice_wav_url
            .as_ref()
            .map(|s| s.as_str())
            .or_else(|| self.url.as_ref().map(|s| s.as_str()))
    }

    /// 获取 ASR 文本
    pub fn get_asr_text(&self) -> Option<&str> {
        self.asr_refer_text.as_ref().map(|s| s.as_str())
    }
}

// ============================================================================
// 消息场景
// ============================================================================

/// 消息场景
///
/// 包含消息的额外上下文信息，如引用索引。
#[derive(Debug, Clone, Deserialize)]
pub struct MessageScene {
    /// 扩展字段（字符串数组，每项形如 "ref_msg_idx=..." 或 "msg_idx=..."）
    #[serde(default)]
    pub ext: Vec<String>,

    /// 来源
    #[serde(default)]
    pub source: Option<String>,
}

impl MessageScene {
    /// 解析引用索引
    ///
    /// 将 ext 数组中的各项拼接后解析为 RefIndices。
    pub fn parse_ref_indices(&self) -> RefIndices {
        let combined = self.ext.join(" ");
        crate::utils::ref_index::parse_ref_indices(&combined)
    }
}

// ============================================================================
// 引用索引
// ============================================================================

// 引用索引类型定义已移至 utils/ref_index.rs
// 这里仅保留使用说明：
// use crate::utils::ref_index::RefIndices;

// ============================================================================
// Markdown 消息类型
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

// 模块常量
// ============================================================================

/// 意图位常量
///
/// 与 QQ Bot API 规范一致，参考 TypeScript 版实现。
/// 参见: https://bot.q.qq.com/wiki/develop/api-v2/dev-prepare/interface-framework/event-emit.html
pub mod intents {
    // ---- 基础权限（默认有）----

    /// 频道相关事件
    pub const GUILDS: u32 = 1 << 0;

    /// 频道成员事件
    pub const GUILD_MEMBERS: u32 = 1 << 1;

    /// 频道公开消息事件（公域）
    pub const PUBLIC_GUILD_MESSAGES: u32 = 1 << 30;

    // ---- 需要申请的权限 ----

    /// 频道私信事件
    pub const DIRECT_MESSAGE: u32 = 1 << 12;

    /// 群聊和 C2C 私聊事件（需申请）
    pub const GROUP_AND_C2C: u32 = 1 << 25;

    /// 完整权限位（群聊 + 私信 + 频道）
    /// 等价于 PUBLIC_GUILD_MESSAGES | DIRECT_MESSAGE | GROUP_AND_C2C
    pub const FULL_INTENTS: u32 = PUBLIC_GUILD_MESSAGES | DIRECT_MESSAGE | GROUP_AND_C2C;

    /// 完整权限描述
    pub const FULL_INTENTS_DESC: &str = "群聊+私信+频道";
}

// ============================================================================
// 时间戳处理
// ============================================================================

/// 时间戳处理辅助函数
pub mod timestamp {
    use super::BotError;

    /// 获取当前时间戳（毫秒）
    pub fn now_millis() -> i64 {
        use chrono::Utc;
        Utc::now().timestamp_millis()
    }

    /// 获取当前时间戳（微秒）
    pub fn now_micros() -> i64 {
        use chrono::Utc;
        Utc::now().timestamp_micros()
    }

    /// 解析 ISO 8601 字符串为毫秒时间戳
    pub fn parse_iso8601(s: &str) -> Result<i64, BotError> {
        use chrono::{DateTime, Utc};

        // 尝试解析为 DateTime
        let dt = DateTime::parse_from_rfc3339(s)
            .or_else(|_| DateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.fZ"))
            .or_else(|_| DateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%SZ"))
            .map_err(|e| {
                BotError::Time(format!("Failed to parse timestamp '{}': {}", s, e))
            })?;

        Ok(dt.with_timezone(&Utc).timestamp_millis())
    }
}

// ============================================================================
// 媒体类型
// ============================================================================

/// 媒体文件类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaType {
    /// 图片
    Image,

    /// 语音
    Voice,

    /// 视频
    Video,

    /// 文件
    File,
}

impl MediaType {
    /// 获取媒体类型的字符串表示
    pub fn as_str(&self) -> &'static str {
        match self {
            MediaType::Image => "image",
            MediaType::Voice => "voice",
            MediaType::Video => "video",
            MediaType::File => "file",
        }
    }

    /// 从 MIME type 推断媒体类型
    pub fn from_content_type(content_type: &str) -> Option<MediaType> {
        if content_type.starts_with("image/") {
            Some(MediaType::Image)
        } else if content_type.starts_with("audio/")
            || content_type.contains("silk")
            || content_type.contains("pcm")
        {
            Some(MediaType::Voice)
        } else if content_type.starts_with("video/") {
            Some(MediaType::Video)
        } else {
            Some(MediaType::File)
        }
    }

    /// 从文件扩展名推断媒体类型
    pub fn from_extension(ext: &str) -> Option<MediaType> {
        match ext.to_lowercase().as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" => Some(MediaType::Image),
            "silk" | "pcm" | "wav" | "mp3" | "aac" | "m4a" => Some(MediaType::Voice),
            "mp4" | "avi" | "mov" | "wmv" | "flv" => Some(MediaType::Video),
            _ => Some(MediaType::File),
        }
    }
}

impl fmt::Display for MediaType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// 文件类型常量（对应 QQ 协议）
pub mod media_file_type {
    /// 图片文件类型
    pub const IMAGE: u32 = 1;

    /// 语音文件类型
    pub const VOICE: u32 = 2;

    /// 视频文件类型
    pub const VIDEO: u32 = 3;

    /// 文件类型
    pub const FILE: u32 = 4;
}

// ============================================================================
// API 类型
// ============================================================================

/// Token 请求
#[derive(Debug, Clone, Serialize)]
pub struct TokenRequest {
    /// 应用 ID
    #[serde(rename = "appId")]
    pub app_id: String,

    /// 客户端密钥
    #[serde(rename = "clientSecret")]
    pub client_secret: String,
}

// TokenResponse 定义在 api/auth.rs 中（包含自定义反序列化）
// 使用 crate::api::auth::TokenResponse

/// 消息发送响应
#[derive(Debug, Clone, Deserialize)]
pub struct MessageResponse {
    /// 消息 ID
    pub id: String,

    /// 时间戳
    pub timestamp: String,

    /// 扩展信息
    #[serde(default)]
    pub ext_info: Option<ExtInfo>,
}

/// 扩展信息
#[derive(Debug, Clone, Deserialize)]
pub struct ExtInfo {
    /// 引用索引
    #[serde(rename = "ref_idx")]
    pub ref_idx: Option<String>,
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_opcode_deserialization() {
        // 测试数值形式
        let json_dispatch = r#"{"op": 0}"#;
        let payload: WSPayload = serde_json::from_str(json_dispatch).unwrap();
        assert_eq!(payload.op, OpCode::Dispatch);

        let json_hello = r#"{"op": 10}"#;
        let payload: WSPayload = serde_json::from_str(json_hello).unwrap();
        assert_eq!(payload.op, OpCode::Hello);
    }

    #[test]
    fn test_wspayload_deserialization() {
        let json = r#"{
            "op": 0,
            "s": 123,
            "t": "C2C_MESSAGE_CREATE",
            "d": {"id": "msg123"}
        }"#;

        let payload: WSPayload = serde_json::from_str(json).unwrap();
        assert_eq!(payload.op, OpCode::Dispatch);
        assert_eq!(payload.s, Some(123));
        assert_eq!(payload.t, Some("C2C_MESSAGE_CREATE".to_string()));
    }

    #[test]
    fn test_c2c_message_event() {
        let json = r#"{
            "t": "C2C_MESSAGE_CREATE",
            "op": 0,
            "s": 456,
            "d": {
                "id": "msg-abc-123",
                "content": "你好",
                "author": {"user_openid": "user-xyz-789"},
                "timestamp": "2025-01-01T12:34:56.789Z"
            }
        }"#;

        let payload: WSPayload = serde_json::from_str(json).unwrap();
        assert_eq!(payload.op, OpCode::Dispatch);

        let event: BotEvent = serde_json::from_str(json).unwrap();
        match event {
            BotEvent::C2CMessageCreate(e) => {
                assert_eq!(e.id, "msg-abc-123");
                assert_eq!(e.content, "你好");
                assert_eq!(e.author.user_openid, "user-xyz-789");
            }
            _ => panic!("Expected C2C_MESSAGE_CREATE"),
        }
    }

    #[test]
    fn test_group_message_event() {
        let json = r#"{
            "t": "GROUP_AT_MESSAGE_CREATE",
            "op": 0,
            "d": {
                "id": "group-msg-456",
                "content": "@bot 你好",
                "author": {"member_openid": "member789"},
                "timestamp": "2025-01-01T12:30:00.000Z",
                "group_openid": "group-open-id-123"
            }
        }"#;

        let event: BotEvent = serde_json::from_str(json).unwrap();
        match event {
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
        assert_eq!(
            attachment.get_wav_url(),
            Some("http://example.com/audio.wav")
        );
    }

    #[test]
    fn test_attachment_image_detection() {
        let attachment = Attachment {
            content_type: Some("image/png".to_string()),
            url: Some("http://example.com/image.png".to_string()),
            file_size: Some(102400),
            file_uuid: None,
            voice_wav_url: None,
            asr_refer_text: None,
            filename: Some("image.png".to_string()),
        };

        assert!(attachment.is_image());
        assert!(!attachment.is_voice());
    }

    #[test]
    fn test_media_type_from_content_type() {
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
    fn test_media_type_from_extension() {
        assert_eq!(MediaType::from_extension("png"), Some(MediaType::Image));
        assert_eq!(MediaType::from_extension("silk"), Some(MediaType::Voice));
        assert_eq!(MediaType::from_extension("mp4"), Some(MediaType::Video));
        assert_eq!(MediaType::from_extension("pdf"), Some(MediaType::File));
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
        assert!(json.contains("123456"));
    }

    #[test]
    fn test_message_response_with_ref_idx() {
        let json = r#"{
            "id": "msg-123",
            "timestamp": "2025-01-01T12:00:00.000Z",
            "ext_info": {
                "ref_idx": "abc-def-ghi"
            }
        }"#;

        let response: MessageResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.id, "msg-123");
        assert!(response.ext_info.is_some());
        assert_eq!(
            response.ext_info.unwrap().ref_idx,
            Some("abc-def-ghi".to_string())
        );
    }

    #[test]
    fn test_bot_event_helpers() {
        let json = r#"{
            "t": "C2C_MESSAGE_CREATE",
            "op": 0,
            "d": {
                "id": "msg-123",
                "content": "测试消息",
                "author": {"user_openid": "user-456"},
                "timestamp": "2025-01-01T12:00:00.000Z"
            }
        }"#;

        let event: BotEvent = serde_json::from_str(json).unwrap();

        assert_eq!(event.event_type(), "C2C_MESSAGE_CREATE");
        assert_eq!(event.message_id(), "msg-123");
        assert_eq!(event.content(), "测试消息");
        assert_eq!(event.sender_id(), "user-456");
        assert_eq!(event.timestamp(), "2025-01-01T12:00:00.000Z");
    }

    #[test]
    fn test_intents_constants() {
        // 验证各权限位与 QQ Bot API 规范一致
        assert_eq!(intents::GUILDS, 1 << 0);
        assert_eq!(intents::GUILD_MEMBERS, 1 << 1);
        assert_eq!(intents::PUBLIC_GUILD_MESSAGES, 1 << 30);
        assert_eq!(intents::DIRECT_MESSAGE, 1 << 12);
        assert_eq!(intents::GROUP_AND_C2C, 1 << 25);

        // 完整权限 = 频道公开消息 | 频道私信 | 群聊和C2C
        assert_eq!(
            intents::FULL_INTENTS,
            intents::PUBLIC_GUILD_MESSAGES
                | intents::DIRECT_MESSAGE
                | intents::GROUP_AND_C2C
        );

        // 验证与 TypeScript 版一致: (1<<30) | (1<<12) | (1<<25) = 1107300352
        assert_eq!(intents::FULL_INTENTS, 1_107_300_352);
    }

    #[test]
    fn test_opcode_display() {
        assert_eq!(OpCode::Dispatch.to_string(), "Dispatch (0)");
        assert_eq!(OpCode::Hello.to_string(), "Hello (10)");
        assert_eq!(OpCode::Heartbeat.to_string(), "Heartbeat (1)");
    }

    #[test]
    fn test_media_type_display() {
        assert_eq!(MediaType::Image.to_string(), "image");
        assert_eq!(MediaType::Voice.to_string(), "voice");
        assert_eq!(MediaType::Video.to_string(), "video");
        assert_eq!(MediaType::File.to_string(), "file");
    }
}
