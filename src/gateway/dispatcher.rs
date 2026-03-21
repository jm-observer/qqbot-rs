//! OpenClaw QQBot 网关事件分发模块
//!
//! 负责将 WebSocket 接收到的事件路由到相应处理器。
//!
//! 此模块从 `events::dispatcher` 重新导出核心类型，
//! 避免重复定义。

// 重新导出 events::dispatcher 中的核心类型
pub use crate::events::dispatcher::{
    EventContext, EventDispatcher, EventHandler, EventMetadata, EventRouter, EventType,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_event_router() {
        assert_eq!(EventRouter::route("C2C_MESSAGE_CREATE"), EventType::C2C);
        assert_eq!(EventRouter::route("AT_MESSAGE_CREATE"), EventType::Guild);
        assert_eq!(
            EventRouter::route("GROUP_AT_MESSAGE_CREATE"),
            EventType::Group
        );
        assert_eq!(EventRouter::route("UNKNOWN"), EventType::Unknown);
    }

    #[test]
    fn test_event_type_names() {
        assert_eq!(format!("{:?}", EventType::C2C), "C2C");
        assert_eq!(format!("{:?}", EventType::Guild), "Guild");
        assert_eq!(format!("{:?}", EventType::Direct), "Direct");
        assert_eq!(format!("{:?}", EventType::Group), "Group");
        assert_eq!(format!("{:?}", EventType::Unknown), "Unknown");
    }
}
