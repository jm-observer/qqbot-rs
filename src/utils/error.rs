//! OpenClaw QQBot 错误处理模块
//!
//! 提供统一的错误类型定义和转换，使用 `thiserror` 进行错误定义，
//! `anyhow` 进行灵活错误处理。
//!
//! # 示例
//!
//! ```rust
//! use openclaw_qqbot::utils::error::{OpenClawError, Result};
//!
//! fn example() -> Result<()> {
//!     // 可能失败的操作
//!     let result = Ok("success");
//!     Ok(())
//! }
//! ```

use thiserror::Error;

/// 核心错误类型
///
/// 定义了 OpenClaw QQBot 可能遇到的所有错误类型。
/// 所有内部错误都会转换为这个类型对外暴露。
#[derive(Error, Debug)]
pub enum OpenClawError {
    /// WebSocket 连接错误
    ///
    /// 包含底层 tungstenite 库的错误信息。
    #[error("WebSocket error: {0}")]
    WebSocket(#[from] tungstenite::Error),

    /// HTTP 请求错误
    ///
    /// 包含 reqwest 库的错误信息。
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    /// JSON 序列化/反序列化错误
    ///
    /// 包含 serde_json 的错误信息。
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// 配置错误
    ///
    /// 当配置缺失、格式错误或验证失败时抛出。
    #[error("Configuration error: {0}")]
    Config(String),

    /// 会话错误
    ///
    /// 包括会话 ID 无效、序列号错误等。
    #[error("Session error: {0}")]
    Session(String),

    /// 认证错误
    ///
    /// Token 无效、过期或权限不足。
    #[error("Authentication error: {0}")]
    Authentication(String),

    /// 消息处理错误
    ///
    /// 消息发送、接收或处理失败。
    #[error("Message error: {0}")]
    Message(String),

    /// 媒体文件错误
    ///
    /// 文件上传、下载或转换失败。
    #[error("Media error: {0}")]
    Media(String),

    /// 文件 I/O 错误
    ///
    /// 读写文件时发生的系统错误。
    #[error("File I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// 时间处理错误
    ///
    /// 时间戳解析、格式化失败。
    #[error("Time error: {0}")]
    Time(String),

    /// 正则表达式错误
    ///
    /// 正则表达式编译或匹配失败。
    #[error("Regex error: {0}")]
    Regex(#[from] regex::Error),

    /// 未初始化错误
    ///
    /// 在组件未初始化时被调用。
    #[error("Not initialized: {0}")]
    NotInitialized(String),

    /// 通道通信错误
    ///
    /// tokio 通道发送/接收失败。
    #[error("Channel error: {0}")]
    Channel(String),

    /// 超时错误
    ///
    /// 操作超过预期时间。
    #[error("Timeout error: {0}")]
    Timeout(String),

    /// 其他未分类错误
    ///
    /// 用于无法归类到其他类型的错误。
    #[error("Other error: {0}")]
    Other(String),
}

/// 便捷结果类型
///
/// 使用 `OpenClawError` 作为错误类型的 `Result` 别名。
pub type Result<T> = std::result::Result<T, OpenClawError>;

/// 扩展错误类型，用于 anyhow 风格
///
/// 在需要更灵活错误处理的上下文中使用。
pub type AnyhowResult<T> = anyhow::Result<T>;

// ========== 错误转换实现 ==========

/// 从 anyhow 错误转换
impl From<anyhow::Error> for OpenClawError {
    fn from(err: anyhow::Error) -> Self {
        OpenClawError::Other(err.to_string())
    }
}

/// 从字符串转换
impl From<String> for OpenClawError {
    fn from(err: String) -> Self {
        OpenClawError::Other(err)
    }
}

/// 从 &str 转换
impl From<&str> for OpenClawError {
    fn from(err: &str) -> Self {
        OpenClawError::Other(err.to_string())
    }
}

/// 从 chrono 解析错误转换
impl From<chrono::ParseError> for OpenClawError {
    fn from(err: chrono::ParseError) -> OpenClawError {
        OpenClawError::Time(err.to_string())
    }
}

/// 从 url 解析错误转换
impl From<url::ParseError> for OpenClawError {
    fn from(err: url::ParseError) -> OpenClawError {
        OpenClawError::Other(format!("URL parse error: {}", err))
    }
}

// ========== 辅助函数 ==========

/// 创建一个配置错误
///
/// # 参数
/// * `msg` - 错误消息
///
/// # 返回值
/// 返回一个配置错误
pub fn config_error(msg: impl Into<String>) -> OpenClawError {
    OpenClawError::Config(msg.into())
}

/// 创建一个会话错误
///
/// # 参数
/// * `msg` - 错误消息
///
/// # 返回值
/// 返回一个会话错误
pub fn session_error(msg: impl Into<String>) -> OpenClawError {
    OpenClawError::Session(msg.into())
}

/// 创建一个认证错误
///
/// # 参数
/// * `msg` - 错误消息
///
/// # 返回值
/// 返回一个认证错误
pub fn authentication_error(msg: impl Into<String>) -> OpenClawError {
    OpenClawError::Authentication(msg.into())
}

/// 创建一个消息错误
///
/// # 参数
/// * `msg` - 错误消息
///
/// # 返回值
/// 返回一个消息错误
pub fn message_error(msg: impl Into<String>) -> OpenClawError {
    OpenClawError::Message(msg.into())
}

/// 创建一个媒体错误
///
/// # 参数
/// * `msg` - 错误消息
///
/// # 返回值
/// 返回一个媒体错误
pub fn media_error(msg: impl Into<String>) -> OpenClawError {
    OpenClawError::Media(msg.into())
}

/// 创建一个超时错误
///
/// # 参数
/// * `msg` - 错误消息
///
/// # 返回值
/// 返回一个超时错误
pub fn timeout_error(msg: impl Into<String>) -> OpenClawError {
    OpenClawError::Timeout(msg.into())
}

// ========== 测试 ==========

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_websocket_error() {
        let ws_err = tungstenite::Error::ConnectionClosed;
        let err: OpenClawError = ws_err.into();

        assert!(matches!(err, OpenClawError::WebSocket(_)));
        assert!(err.to_string().contains("WebSocket error"));
    }

    #[test]
    fn test_http_error() {
        let http_err = reqwest::Error::from_boxed(std::io::Error::new(
            std::io::ErrorKind::ConnectionRefused,
            "connection refused",
        ));
        let err: OpenClawError = http_err;

        assert!(matches!(err, OpenClawError::Http(_)));
    }

    #[test]
    fn test_json_error() {
        let json_err = serde_json::from_str::<()>("invalid json").unwrap_err();
        let err: OpenClawError = json_err;

        assert!(matches!(err, OpenClawError::Json(_)));
    }

    #[test]
    fn test_config_error() {
        let err = config_error("missing app_id");

        assert!(matches!(err, OpenClawError::Config(_)));
        assert_eq!(err.to_string(), "Configuration error: missing app_id");
    }

    #[test]
    fn test_session_error() {
        let err = session_error("invalid session_id");

        assert!(matches!(err, OpenClawError::Session(_)));
        assert_eq!(err.to_string(), "Session error: invalid session_id");
    }

    #[test]
    fn test_string_conversion() {
        let err: OpenClawError = "custom error".to_string().into();

        assert!(matches!(err, OpenClawError::Other(_)));
        assert_eq!(err.to_string(), "Other error: custom error");
    }

    #[test]
    fn test_str_conversion() {
        let err: OpenClawError = "custom error".into();

        assert!(matches!(err, OpenClawError::Other(_)));
        assert_eq!(err.to_string(), "Other error: custom error");
    }

    #[test]
    fn test_anyhow_conversion() {
        let anyhow_err = anyhow::anyhow!("anyhow error message");
        let err: OpenClawError = anyhow_err;

        assert!(matches!(err, OpenClawError::Other(_)));
    }

    #[test]
    fn test_io_error_conversion() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");
        let err: OpenClawError = io_err;

        assert!(matches!(err, OpenClawError::Io(_)));
    }

    #[test]
    fn test_regex_error_conversion() {
        let regex_err = regex::Regex::new("[invalid").unwrap_err();
        let err: OpenClawError = regex_err;

        assert!(matches!(err, OpenClawError::Regex(_)));
    }

    #[test]
    fn test_error_chain() {
        // 测试错误链：多个错误可以组合
        let err = OpenClawError::Message("outer".to_string());
        let err: OpenClawError = err.to_string().into();

        assert!(matches!(err, OpenClawError::Other(_)));
    }
}
