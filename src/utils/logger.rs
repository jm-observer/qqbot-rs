//! OpenClaw QQBot 日志模块
//!
//! 提供基于 `log` crate 的日志系统，支持灵活的日志级别和过滤。
//!
//! # 示例
//!
//! ```rust
//! use openclaw_qqbot::utils::logger::init_logger;
//!
//! fn main() {
//!     init_logger("openclaw_qqbot=debug");
//!     log::info!("应用启动完成");
//! }
//! ```

/// 初始化日志系统
///
/// # 参数
/// * `filter` - 日志过滤规则，如 "openclaw_qqbot=debug,reqwest=info"
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::utils::logger::init_logger;
///
/// init_logger("openclaw_qqbot=debug");
/// ```
pub fn init_logger(filter: &str) {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(filter))
        .format(|buf, record| {
            use std::io::Write;

            let level_style = match record.level() {
                log::Level::Error => "❌",
                log::Level::Warn => "⚠️ ",
                log::Level::Info => "ℹ️ ",
                log::Level::Debug => "🔍 ",
                log::Level::Trace => "🔬 ",
            };

            writeln!(
                buf,
                "[{} {}] {}: {}",
                chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
                level_style,
                record.level(),
                record.args()
            )
        })
        .target(env_logger::Target::Stdout)
        .init();

    log::info!("日志系统初始化完成");
}

/// 设置日志级别（用于测试）
///
/// # 参数
/// * `level` - 日志级别字符串
pub fn set_log_level(level: &str) {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(level)).init();
}

/// 创建一个带前缀的日志消息
///
/// # 参数
/// * `prefix` - 日志前缀，如 "[qqbot:account123]"
/// * `message` - 日志消息
pub fn log_with_prefix(level: log::Level, prefix: &str, message: &str) {
    match level {
        log::Level::Error => log::error!("[{}] {}", prefix, message),
        log::Level::Warn => log::warn!("[{}] {}", prefix, message),
        log::Level::Info => log::info!("[{}] {}", prefix, message),
        log::Level::Debug => log::debug!("[{}] {}", prefix, message),
        log::Level::Trace => log::trace!("[{}] {}", prefix, message),
    }
}

/// 带前缀的信息日志
pub fn info_with_prefix(prefix: &str, message: &str) {
    log_with_prefix(log::Level::Info, prefix, message);
}

/// 带前缀的警告日志
pub fn warn_with_prefix(prefix: &str, message: &str) {
    log_with_prefix(log::Level::Warn, prefix, message);
}

/// 带前缀的错误日志
pub fn error_with_prefix(prefix: &str, message: &str) {
    log_with_prefix(log::Level::Error, prefix, message);
}

/// 带前缀的调试日志
pub fn debug_with_prefix(prefix: &str, message: &str) {
    log_with_prefix(log::Level::Debug, prefix, message);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init_logger() {
        // 测试日志初始化不会 panic
        init_logger("openclaw_qqbot=debug");
        // 如果能执行到这里说明初始化成功
        assert!(true);
    }

    #[test]
    fn test_log_functions() {
        init_logger("openclaw_qqbot=debug");

        // 测试这些函数不会 panic
        info_with_prefix("[test]", "info message");
        warn_with_prefix("[test]", "warn message");
        error_with_prefix("[test]", "error message");
        debug_with_prefix("[test]", "debug message");

        assert!(true);
    }

    #[test]
    fn test_set_log_level() {
        set_log_level("info");
        assert!(true);
    }
}
