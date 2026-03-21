//! QQBot HTTP 客户端模块
//!
//! 提供全局共享的 HTTP 客户端和自定义超时客户端工厂。

use crate::utils::error::{BotError, Result};
use reqwest::Client;

/// HTTP 客户端实例（30 秒超时）
static HTTP_CLIENT: once_cell::sync::Lazy<Client> = once_cell::sync::Lazy::new(|| {
    Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .expect("Failed to create HTTP client")
});

/// 获取全局 HTTP 客户端
pub fn get_client() -> &'static Client {
    &HTTP_CLIENT
}

/// 创建新的 HTTP 客户端
///
/// # 参数
/// * `timeout` - 请求超时时间
pub fn create_client(timeout: std::time::Duration) -> Result<Client> {
    Client::builder()
        .timeout(timeout)
        .build()
        .map_err(|e| BotError::Http(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_client() {
        let _client = get_client();
    }

    #[test]
    fn test_create_client() {
        let client = create_client(std::time::Duration::from_secs(60));
        assert!(client.is_ok());
    }
}
