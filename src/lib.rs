//! OpenClaw QQBot Rust 实现
//!
//! 基于 Rust 重写 QQBot 插件，提升性能、可靠性和类型安全性。
//!
//! # 模块说明
//!
//! - **gateway**: WebSocket 网关连接管理
//! - **api**: REST API 客户端
//! - **events**: 事件类型定义和处理
//! - **utils**: 工具模块（日志、错误、时间、重试等）
//! - **config**: 配置管理
//!
//! # 示例
//!
//! ```rust
//! use openclaw_qqbot::utils::init_logger;
//!
//! fn main() {
//!     init_logger("openclaw_qqbot=debug");
//!     log::info!("OpenClaw QQBot 启动");
//! }
//! ```

pub mod api;
pub mod config;
pub mod events;
pub mod gateway;
pub mod utils;

pub use utils::error::{OpenClawError, Result};
pub use utils::logger::init_logger;
