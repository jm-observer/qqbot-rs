//! OpenClaw QQBot 事件处理模块
//!
//! 包含所有事件类型定义和辅助工具。
//!
//! # 模块结构
//!
//! - **types**: 所有事件和协议类型定义
//! - **dispatcher**: 事件分发逻辑（将在 Task 05 中实现）
//!
//! # 示例
//!
//! ```rust
//! use openclaw_qqbot::events::types::{OpCode, WSPayload};
//!
//! let json = r#"{"op": 10, "d": {"heartbeat_interval": 45000}}"#;
//! let payload: WSPayload = serde_json::from_str(json).unwrap();
//! assert_eq!(payload.op, OpCode::Hello);
//! ```

pub mod dispatcher;
pub mod types;

pub use types::*;
