//! QQBot REST API 客户端模块
//!
//! 负责消息发送、媒体上传、Token 管理等 HTTP 接口调用。
//!
//! # 模块结构
//!
//! - **auth**: Token 认证和刷新（含后台自动刷新）
//! - **messages**: 消息发送（文本、Markdown）
//! - **media**: 媒体文件上传（图片、语音、视频、文件）
//! - **client**: HTTP 客户端封装
//!
//! # 示例
//!
//! ```rust,no_run
//! use qqbot_rs::api::auth::get_access_token;
//! use qqbot_rs::utils::error::Result;
//!
//! #[tokio::main]
//! async fn example() -> Result<()> {
//!     let token = get_access_token("your_app_id", "your_client_secret").await?;
//!     Ok(())
//! }
//! ```

pub mod auth;
pub mod client;
pub mod media;
pub mod messages;

pub use auth::{
    clear_token_cache, get_access_token, get_gateway_url, get_token_status,
    is_background_token_refresh_running, start_background_token_refresh,
    stop_background_token_refresh,
};
pub use media::{upload_c2c_media, upload_group_media, MediaUploadResult};
pub use messages::{
    api_request_with_retry, is_markdown_support, send_c2c_input_notify, send_c2c_message,
    send_channel_message, send_group_message, send_proactive_c2c_message,
    send_proactive_group_message, set_markdown_support,
};

pub const API_BASE: &str = "https://api.sgroup.qq.com";
pub const TOKEN_URL: &str = "https://bots.qq.com/app/getAppAccessToken";
pub const DEFAULT_API_TIMEOUT: u64 = 30000;
pub const FILE_UPLOAD_TIMEOUT: u64 = 120000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_api_constants() {
        assert_eq!(API_BASE, "https://api.sgroup.qq.com");
        assert_eq!(TOKEN_URL, "https://bots.qq.com/app/getAppAccessToken");
        assert_eq!(DEFAULT_API_TIMEOUT, 30000);
        assert_eq!(FILE_UPLOAD_TIMEOUT, 120000);
    }
}
