//! OpenClaw QQBot 日志模块
//!
//! 提供基于 tracing 的结构化日志系统，支持灵活的日志级别和过滤。
//!
//! # 示例
//!
//! ```rust
//! use openclaw_qqbot::utils::logger::{init_logger, set_log_level};
//!
//! // 初始化日志系统
//! init_logger("openclaw=debug,hyper=info");
//!
//! // 使用 tracing 宏
//! tracing::info!("服务器启动完成");
//! tracing::warn!("警告信息");
//! tracing::error!("错误信息");
//! ```

use std::str::FromStr;
use tracing_subscriber::prelude::*;
use tracing_subscriber::{fmt, EnvFilter, Layer};

/// 初始化日志系统
///
/// # 参数
/// * `env_filter` - 日志过滤规则，如 "openclaw=debug,hyper=info"
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::utils::logger::init_logger;
///
/// init_logger("openclaw=debug");
/// ```
pub fn init_logger(env_filter: &str) {
    let filter = match EnvFilter::from_str(env_filter) {
        Ok(f) => f,
        Err(e) => {
            eprintln!(
                "Failed to parse log filter '{}': {}. Using default.",
                env_filter, e
            );
            EnvFilter::new("info")
        }
    };

    tracing_subscriber::registry()
        .with(
            fmt::layer()
                .with_target(true)
                .with_thread_ids(true)
                .with_file(true)
                .with_line_number(true),
        )
        .with(filter)
        .init();

    tracing::info!("日志系统初始化完成");
}

/// 设置日志级别（用于测试）
///
/// # 参数
/// * `level` - 日志级别
pub fn set_log_level(level: tracing::Level) {
    let filter = EnvFilter::new(format!("openclaw={}", level));

    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(filter)
        .init();
}

/// 创建一个带前缀的追踪器
///
/// # 参数
/// * `prefix` - 日志前缀，如 "[qqbot:account123]"
///
/// # 返回值
/// 返回一个可用于后续日志记录的字符串前缀
pub fn create_logger_prefix(prefix: &str) -> String {
    format!("[{}]", prefix)
}

/// 带前缀的信息日志
///
/// # 参数
/// * `prefix` - 日志前缀
/// * `message` - 日志消息
pub fn info_with_prefix(prefix: &str, message: &str) {
    tracing::info!("{} {}", prefix, message);
}

/// 带前缀的警告日志
///
/// # 参数
/// * `prefix` - 日志前缀
/// * `message` - 日志消息
pub fn warn_with_prefix(prefix: &str, message: &str) {
    tracing::warn!("{} {}", prefix, message);
}

/// 带前缀的错误日志
///
/// # 参数
/// * `prefix` - 日志前缀
/// * `message` - 日志消息
pub fn error_with_prefix(prefix: &str, message: &str) {
    tracing::error!("{} {}", prefix, message);
}

/// 带前缀和参数的错误日志
///
/// # 参数
/// * `prefix` - 日志前缀
/// * `message` - 日志消息
/// * `error` - 错误详情
pub fn error_with_prefix_and_error(prefix: &str, message: &str, error: &impl std::fmt::Display) {
    tracing::error!("{} {}: {}", prefix, message, error);
}

/// 带前缀的调试日志
///
/// # 参数
/// * `prefix` - 日志前缀
/// * `message` - 日志消息
pub fn debug_with_prefix(prefix: &str, message: &str) {
    tracing::debug!("{} {}", prefix, message);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init_logger() {
        // 测试日志初始化不会 panic
        init_logger("openclaw=debug");
        // 如果能执行到这里，说明初始化成功
        assert!(true);
    }

    #[test]
    fn test_create_logger_prefix() {
        let prefix = create_logger_prefix("qqbot:account123");
        assert_eq!(prefix, "[qqbot:account123]");
    }

    #[test]
    fn test_log_functions() {
        init_logger("openclaw=debug");

        // 测试这些函数不会 panic
        info_with_prefix("[test]", "info message");
        warn_with_prefix("[test]", "warn message");
        error_with_prefix("[test]", "error message");
        debug_with_prefix("[test]", "debug message");

        assert!(true);
    }
}
