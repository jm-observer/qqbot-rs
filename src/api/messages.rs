//! QQBot 消息发送模块
//!
//! 负责发送各种类型的消息到 QQ 服务器。
//!
//! # 模块功能
//!
//! - **文本消息**: 发送纯文本消息（msg_type=0）
//! - **Markdown 消息**: 发送 Markdown 格式消息（msg_type=2）
//! - **引用消息**: 支持引用其他消息
//! - **主动消息**: 机器人主动发起的消息
//!
//! # 示例
//!
//! ```rust,no_run
//! use qqbot_rs::api::messages::send_c2c_message;
//! use qqbot_rs::utils::error::Result;
//!
//! #[tokio::main]
//! async fn example() -> Result<()> {
//!     let token = "your_access_token";
//!     let open_id = "user_openid";
//!     let content = "Hello, bot!";
//!
//!     let response = send_c2c_message(token, open_id, content, None, None).await?;
//!     println!("Message sent with ID: {}", response.id);
//!
//!     Ok(())
//! }
//! ```

use crate::events::types::MessageResponse;
use crate::utils::error::{BotError, Result};
use crate::utils::retry::{retry_with_backoff, RetryConfig};
use log::info;
use std::sync::atomic::{AtomicBool, Ordering};

/// 消息发送的默认配置
const DEFAULT_MSG_SEQ_MAX: u32 = 65535;

/// Markdown 支持全局开关
static MARKDOWN_SUPPORT: AtomicBool = AtomicBool::new(false);

/// 设置是否启用 Markdown 消息格式
///
/// 启用后，所有消息将使用 msg_type=2（Markdown）发送，
/// 而不是 msg_type=0（纯文本）。
pub fn set_markdown_support(enabled: bool) {
    MARKDOWN_SUPPORT.store(enabled, Ordering::Relaxed);
}

/// 查询 Markdown 支持是否已启用
pub fn is_markdown_support() -> bool {
    MARKDOWN_SUPPORT.load(Ordering::Relaxed)
}

/// 生成消息序列号
///
/// 返回一个 0-65535 范围内的序列号，使用时间戳和纳秒混合生成。
fn generate_msg_seq() -> u32 {
    use std::time::{SystemTime, UNIX_EPOCH};

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_else(|_| std::time::Duration::from_secs(0));

    let time_part = (now.as_nanos() % 100000000) as u32;
    let random_part = (now.subsec_nanos() % 65536) as u32;

    (time_part ^ random_part) % (DEFAULT_MSG_SEQ_MAX + 1)
}

/// 构建消息请求体
///
/// 根据 Markdown 开关自动选择 msg_type 和字段格式。
fn build_message_body(
    content: &str,
    msg_id: Option<&str>,
    msg_seq: u32,
) -> serde_json::Value {
    if MARKDOWN_SUPPORT.load(Ordering::Relaxed) {
        let mut body = serde_json::json!({
            "markdown": { "content": content },
            "msg_type": 2,
            "msg_seq": msg_seq,
        });
        if let Some(id) = msg_id {
            body["msg_id"] = serde_json::Value::String(id.to_string());
        }
        body
    } else {
        let mut body = serde_json::json!({
            "content": content,
            "msg_type": 0,
            "msg_seq": msg_seq,
        });
        if let Some(id) = msg_id {
            body["msg_id"] = serde_json::Value::String(id.to_string());
        }
        body
    }
}

/// 发送 C2C 消息（私聊）
///
/// # 参数
/// * `access_token` - 访问令牌
/// * `open_id` - 用户 OpenID
/// * `content` - 消息内容
/// * `msg_id` - 选填，引用消息的 ID（被动回复时必填）
/// * `ref_idx` - 选填，引用索引
pub async fn send_c2c_message(
    access_token: &str,
    open_id: &str,
    content: &str,
    msg_id: Option<&str>,
    _ref_idx: Option<&str>,
) -> Result<MessageResponse> {
    info!("[qqbot-api] >>> POST /v2/users/{}/messages", open_id);

    let msg_seq = generate_msg_seq();
    let body = build_message_body(content, msg_id, msg_seq);

    let result = api_request(
        access_token,
        "POST",
        &format!("/v2/users/{}/messages", open_id),
        body,
    )
    .await;

    log::debug!("[qqbot-api] <<< Response: {:?}", result);
    result
}

/// 发送 C2C 输入通知（打字中）
///
/// # 参数
/// * `access_token` - 访问令牌
/// * `open_id` - 用户 OpenID
/// * `input_second` - 输入时长（秒）
/// * `msg_id` - 消息 ID
pub async fn send_c2c_input_notify(
    access_token: &str,
    open_id: &str,
    input_second: u32,
    msg_id: &str,
) -> Result<()> {
    log::info!("[qqbot-api] >>> POST /v2/users/{}/typing", open_id);

    let msg_seq = generate_msg_seq();

    let body = serde_json::json!({
        "input_type": 1,
        "input_second": input_second,
        "msg_seq": msg_seq,
        "msg_id": msg_id,
    });

    api_request::<serde_json::Value>(
        access_token,
        "POST",
        &format!("/v2/users/{}/typing", open_id),
        body,
    )
    .await?;

    Ok(())
}

/// 发送频道消息
///
/// # 参数
/// * `access_token` - 访问令牌
/// * `channel_id` - 频道 ID
/// * `content` - 消息内容
/// * `msg_id` - 选填，引用消息的 ID
pub async fn send_channel_message(
    access_token: &str,
    channel_id: &str,
    content: &str,
    msg_id: Option<&str>,
) -> Result<MessageResponse> {
    info!("[qqbot-api] >>> POST /channels/{}/messages", channel_id);

    let msg_seq = generate_msg_seq();
    let body = build_message_body(content, msg_id, msg_seq);

    let result = api_request::<MessageResponse>(
        access_token,
        "POST",
        &format!("/channels/{}/messages", channel_id),
        body,
    )
    .await;

    log::debug!("[qqbot-api] <<< Response: {:?}", result);
    result
}

/// 发送群组消息
///
/// # 参数
/// * `access_token` - 访问令牌
/// * `group_openid` - 群组 OpenID
/// * `content` - 消息内容
/// * `msg_id` - 选填，引用消息的 ID
pub async fn send_group_message(
    access_token: &str,
    group_openid: &str,
    content: &str,
    msg_id: Option<&str>,
) -> Result<MessageResponse> {
    info!("[qqbot-api] >>> POST /v2/groups/{}/messages", group_openid);

    let msg_seq = generate_msg_seq();
    let body = build_message_body(content, msg_id, msg_seq);

    let result = api_request::<MessageResponse>(
        access_token,
        "POST",
        &format!("/v2/groups/{}/messages", group_openid),
        body,
    )
    .await;

    log::debug!("[qqbot-api] <<< Response: {:?}", result);
    result
}

/// 发送主动 C2C 消息（机器人主动发起）
///
/// # 参数
/// * `access_token` - 访问令牌
/// * `open_id` - 用户 OpenID
/// * `content` - 消息内容
pub async fn send_proactive_c2c_message(
    access_token: &str,
    open_id: &str,
    content: &str,
) -> Result<MessageResponse> {
    log::info!(
        "[qqbot-api] >>> POST /v2/users/{}/messages (proactive)",
        open_id
    );

    let msg_seq = generate_msg_seq();
    let body = build_message_body(content, None, msg_seq);

    let result = api_request::<MessageResponse>(
        access_token,
        "POST",
        &format!("/v2/users/{}/messages", open_id),
        body,
    )
    .await;

    log::debug!("[qqbot-api] <<< Response: {:?}", result);
    result
}

/// 发送主动群组消息
///
/// # 参数
/// * `access_token` - 访问令牌
/// * `group_openid` - 群组 OpenID
/// * `content` - 消息内容
pub async fn send_proactive_group_message(
    access_token: &str,
    group_openid: &str,
    content: &str,
) -> Result<MessageResponse> {
    log::info!(
        "[qqbot-api] >>> POST /v2/groups/{}/messages (proactive)",
        group_openid
    );

    let msg_seq = generate_msg_seq();
    let body = build_message_body(content, None, msg_seq);

    let result = api_request::<MessageResponse>(
        access_token,
        "POST",
        &format!("/v2/groups/{}/messages", group_openid),
        body,
    )
    .await;

    log::debug!("[qqbot-api] <<< Response: {:?}", result);
    result
}

/// API 请求封装
async fn api_request<T>(
    access_token: &str,
    method: &str,
    path: &str,
    body: serde_json::Value,
) -> Result<T>
where
    T: serde::de::DeserializeOwned,
{
    let base_url = crate::api::API_BASE;
    let url = format!("{}{}", base_url, path);

    let client = crate::api::client::get_client();

    let response = client
        .request(
            match method {
                "GET" => reqwest::Method::GET,
                "POST" => reqwest::Method::POST,
                "PUT" => reqwest::Method::PUT,
                "DELETE" => reqwest::Method::DELETE,
                _ => {
                    return Err(BotError::Other(format!(
                        "Unsupported method: {}",
                        method
                    )))
                }
            },
            &url,
        )
        .header("Authorization", format!("QQBot {}", access_token))
        .header("Content-Type", "application/json")
        .header("User-Agent", crate::api::auth::get_user_agent())
        .json(&body)
        .send()
        .await
        .map_err(|e| BotError::Http(e))?;

    if !response.status().is_success() {
        let status = response.status();
        let error_body = response.text().await.unwrap_or_default();
        return Err(BotError::Other(format!(
            "HTTP {}: {}",
            status,
            error_body
        )));
    }

    let result: T = response.json().await.map_err(|e| BotError::Http(e))?;
    Ok(result)
}

/// 带重试的 API 请求
///
/// 使用指数退避重试策略（最多 3 次重试）。
pub async fn api_request_with_retry<T>(
    access_token: &str,
    method: &str,
    path: &str,
    body: serde_json::Value,
) -> Result<T>
where
    T: serde::de::DeserializeOwned + std::marker::Send + 'static,
{
    let config = RetryConfig {
        max_retries: 3,
        initial_delay_ms: 1000,
        max_delay_ms: 30000,
        multiplier: 2.0,
        random_factor: 0.1,
        exponential_backoff: true,
    };

    retry_with_backoff(config, || async {
        api_request::<T>(access_token, method, path, body.clone()).await
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_msg_seq() {
        let seq1 = generate_msg_seq();
        let seq2 = generate_msg_seq();

        assert!(seq1 <= DEFAULT_MSG_SEQ_MAX);
        assert!(seq2 <= DEFAULT_MSG_SEQ_MAX);
    }

    #[test]
    fn test_generate_msg_seq_range() {
        for _ in 0..100 {
            let seq = generate_msg_seq();
            assert!(seq <= DEFAULT_MSG_SEQ_MAX);
        }
    }

    #[test]
    fn test_build_message_body_plain() {
        set_markdown_support(false);
        let body = build_message_body("Hello", Some("msg-001"), 42);
        assert_eq!(body["msg_type"], 0);
        assert_eq!(body["content"], "Hello");
        assert_eq!(body["msg_id"], "msg-001");
        assert!(body.get("markdown").is_none());
    }

    #[test]
    fn test_build_message_body_markdown() {
        set_markdown_support(true);
        let body = build_message_body("**Bold**", Some("msg-002"), 43);
        assert_eq!(body["msg_type"], 2);
        assert_eq!(body["markdown"]["content"], "**Bold**");
        assert!(body.get("content").is_none());
        assert_eq!(body["msg_id"], "msg-002");
        set_markdown_support(false); // 重置
    }

    #[test]
    fn test_build_message_body_no_msg_id() {
        set_markdown_support(false);
        let body = build_message_body("Hello", None, 42);
        assert!(body.get("msg_id").is_none());
    }

    #[test]
    fn test_markdown_support_toggle() {
        set_markdown_support(false);
        assert!(!is_markdown_support());
        set_markdown_support(true);
        assert!(is_markdown_support());
        set_markdown_support(false);
    }
}
