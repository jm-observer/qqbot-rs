//! OpenClaw QQBot 事件分发模块
//!
//! 此模块负责将 WebSocket 接收到的事件路由到相应处理器。
//! 完整实现将在 Task 05 中完成。
//!
//! # 模块结构
//!
//! - **EventDispatcher**: 事件分发器核心
//! - **EventHandler**: 事件处理器 trait
//! - **EventRouter**: 事件路由逻辑

use crate::events::types::BotEvent;
use crate::utils::error::Result;

/// 事件类型枚举
///
/// 代表不同类型的 Bot 事件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventType {
    /// 私聊消息
    C2C,
    /// 频道消息
    Guild,
    /// 频道私信
    Direct,
    /// 群组消息
    Group,
    /// 未知事件类型
    Unknown,
}

/// 事件处理器 trait
///
/// 所有事件处理器都必须实现此 trait。
pub trait EventHandler: Send + Sync {
    /// 处理事件
    fn handle_event(&self, event: BotEvent) -> Result<()>;
}

/// 事件元数据
///
/// 包含事件的通用信息。
#[derive(Debug, Clone)]
pub struct EventMetadata {
    /// 事件类型
    pub event_type: String,
    /// 消息序列号
    pub sequence: Option<u64>,
    /// 时间戳
    pub timestamp: i64,
    /// 消息 ID
    pub message_id: String,
    /// 发送者 ID
    pub sender_id: String,
}

/// 事件路由器
///
/// 负责将事件类型字符串解析为 EventType。
pub struct EventRouter;

impl EventRouter {
    /// 根据事件类型字符串解析 EventType
    ///
    /// # 参数
    /// * `event_type` - 事件类型字符串，如 "C2C_MESSAGE_CREATE"
    ///
    /// # 返回值
    /// 对应的 EventType
    ///
    /// # 示例
    /// ```rust
    /// use openclaw_qqbot::events::dispatcher::{EventRouter, EventType};
    ///
    /// let event_type = EventRouter::route("C2C_MESSAGE_CREATE");
    /// assert_eq!(event_type, EventType::C2C);
    /// ```
    pub fn route(event_type: &str) -> EventType {
        match event_type {
            "C2C_MESSAGE_CREATE" => EventType::C2C,
            "AT_MESSAGE_CREATE" => EventType::Guild,
            "DIRECT_MESSAGE_CREATE" => EventType::Direct,
            "GROUP_AT_MESSAGE_CREATE" => EventType::Group,
            _ => EventType::Unknown,
        }
    }

    /// 从事件元数据提取 EventType
    pub fn route_from_metadata(metadata: &EventMetadata) -> EventType {
        Self::route(&metadata.event_type)
    }
}

/// 事件分发器
///
/// 负责将事件路由到对应处理器。
///
/// # 注意
/// 完整功能将在 Task 05 中实现
pub struct EventDispatcher {
    handler: Box<dyn EventHandler>,
}

impl EventDispatcher {
    /// 创建新的事件分发器
    pub fn new(handler: Box<dyn EventHandler>) -> Self {
        Self { handler }
    }

    /// 分发事件到对应处理器
    ///
    /// # 注意
    /// 完整功能将在 Task 05 中实现
    pub fn dispatch(&self, event: BotEvent) -> Result<()> {
        self.handler.handle_event(event)
    }
}

/// 事件上下文
///
/// 包含处理事件所需的上下文信息。
#[derive(Debug, Clone)]
pub struct EventContext {
    /// 事件类型
    pub event_type: EventType,
    /// 元数据
    pub metadata: EventMetadata,
    /// 是否引用了其他消息
    pub is_quote: bool,
    /// 引用消息的 ID
    pub quote_message_id: Option<String>,
}

impl EventContext {
    /// 创建新的事件上下文
    pub fn new(event_type: EventType, metadata: EventMetadata) -> Self {
        Self {
            event_type,
            metadata,
            is_quote: false,
            quote_message_id: None,
        }
    }

    /// 设置为引用消息
    pub fn with_quote(mut self, quote_message_id: String) -> Self {
        self.is_quote = true;
        self.quote_message_id = Some(quote_message_id);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_event_router_c2c() {
        let event_type = EventRouter::route("C2C_MESSAGE_CREATE");
        assert_eq!(event_type, EventType::C2C);
    }

    #[test]
    fn test_event_router_guild() {
        let event_type = EventRouter::route("AT_MESSAGE_CREATE");
        assert_eq!(event_type, EventType::Guild);
    }

    #[test]
    fn test_event_router_group() {
        let event_type = EventRouter::route("GROUP_AT_MESSAGE_CREATE");
        assert_eq!(event_type, EventType::Group);
    }

    #[test]
    fn test_event_router_direct() {
        let event_type = EventRouter::route("DIRECT_MESSAGE_CREATE");
        assert_eq!(event_type, EventType::Direct);
    }

    #[test]
    fn test_event_router_unknown() {
        let event_type = EventRouter::route("UNKNOWN_EVENT");
        assert_eq!(event_type, EventType::Unknown);
    }

    #[test]
    fn test_event_context_new() {
        let metadata = EventMetadata {
            event_type: "C2C_MESSAGE_CREATE".to_string(),
            sequence: Some(123),
            timestamp: 1234567890,
            message_id: "msg-123".to_string(),
            sender_id: "user-456".to_string(),
        };

        let ctx = EventContext::new(EventType::C2C, metadata);
        assert_eq!(ctx.event_type, EventType::C2C);
        assert!(!ctx.is_quote);
        assert!(ctx.quote_message_id.is_none());
    }

    #[test]
    fn test_event_context_with_quote() {
        let metadata = EventMetadata {
            event_type: "C2C_MESSAGE_CREATE".to_string(),
            sequence: Some(123),
            timestamp: 1234567890,
            message_id: "msg-123".to_string(),
            sender_id: "user-456".to_string(),
        };

        let ctx = EventContext::new(EventType::C2C, metadata).with_quote("quote-789".to_string());

        assert!(ctx.is_quote);
        assert_eq!(ctx.quote_message_id, Some("quote-789".to_string()));
    }
}
