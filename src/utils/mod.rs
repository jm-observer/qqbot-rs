//! OpenClaw QQBot 工具模块
//!
//! 包含各种实用工具，如日志、错误处理、时间处理等。
//!
//! # 模块说明
//!
//! - **logger**: 日志系统，基于 tracing 的结构化日志
//! - **error**: 错误类型定义和转换
//! - **time**: 时间戳处理和格式化
//! - **retry**: 重试机制
//! - **ref_index**: 引用索引管理和存储
//!
//! # 示例
//!
//! ```rust
//! use openclaw_qqbot::utils::{init_logger, error::{OpenClawError, Result}};
//!
//! fn main() -> Result<()> {
//!     init_logger("openclaw=debug");
//!     tracing::info!("应用启动完成");
//!     Ok(())
//! }
//! ```

pub mod error;
pub mod logger;
pub mod ref_index;
pub mod retry;
pub mod time;

pub use error::{
    authentication_error, config_error, media_error, message_error, session_error, timeout_error,
    AnyhowResult, OpenClawError, Result,
};
pub use logger::{
    create_logger_prefix, debug_with_prefix, error_with_prefix, info_with_prefix, init_logger,
    set_log_level, warn_with_prefix,
};
pub use ref_index::{
    format_ref_entry, generate_msg_idx, parse_ref_indices, RefAttachment, RefIndexEntry,
    RefIndexStore, RefIndices,
};
