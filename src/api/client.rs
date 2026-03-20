//! OpenClaw QQBot HTTP 客户端模块
//!
//! 提供 HTTP 客户端的通用封装和配置。
//!
//! # 注意
//!
//! 完整功能将在 Task 04 中实现。

use crate::utils::error::{OpenClawError, Result};
use reqwest::Client;

/// HTTP 客户端实例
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
///
/// # 返回值
/// 新的 HTTP 客户端
pub fn create_client(timeout: std::time::Duration) -> Result<Client> {
    Client::builder()
        .timeout(timeout)
        .build()
        .map_err(|e| OpenClawError::Http(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_client() {
        let _client = get_client();
        // Client exists if we got here without panicking
    }

    #[test]
    fn test_create_client() {
        let client = create_client(std::time::Duration::from_secs(60));
        assert!(client.is_ok());
    }
}
