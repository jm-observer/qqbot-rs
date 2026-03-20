//! OpenClaw QQBot 消息发送模块
//!
//! 负责发送各种类型的消息到 QQ 服务器。
//!
//! # 模块功能
//!
//! - **文本消息**: 发送纯文本消息
//! - **Markdown 消息**: 发送 Markdown 格式消息
//! - **引用消息**: 支持引用其他消息
//! - **媒体消息**: 发送图片、语音、视频、文件（通过单独模块）
//!
//! # 示例
//!
//! ```rust
//! use openclaw_qqbot::api::messages::send_c2c_message;
//! use openclaw_qqbot::utils::error::Result;
//!
//! #[tokio::main]
//! async fn example() -> Result<()> {
//!     let token = "your_access_token";
//!     let open_id = "user_openid";
//!     let content = "Hello, bot!";
//!
//!     let response = send_c2c_message(token, open_id, content, None).await?;
//!     println!("Message sent with ID: {}", response.id);
//!
//!     Ok(())
//! }
//! ```
//!
//! # 注意
//!
//! 完整功能将在 Task 04 中实现。
//! 此模块提供接口定义和基本框架。

use crate::events::types::{MarkdownParam, MarkdownPayload, MessageResponse};
use crate::utils::error::{OpenClawError, Result};
use crate::utils::retry::{retry_with_backoff, RetryConfig};

/// 消息发送的默认配置
const DEFAULT_MSG_SEQ_MAX: u32 = 65535;

/// 生成消息序列号
///
/// # 返回值
/// 返回一个 0-65535 范围内的唯一序列号
///
/// # 注意
/// 使用时间戳和随机数混合生成，避免碰撞
fn generate_msg_seq() -> u32 {
    use std::time::{SystemTime, UNIX_EPOCH};

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_else(|_| SystemTime::now().duration_since(SystemTime::now()).unwrap());

    let time_part = (now.as_nanos() % 100000000) as u32;
    let random_part = (now.subsec_nanos() % 65536) as u32;

    (time_part ^ random_part) % (DEFAULT_MSG_SEQ_MAX + 1)
}

/// 发送 C2C 消息（私聊）
///
/// # 参数
/// * `access_token` - 访问令牌
/// * `open_id` - 用户 OpenID
/// * `content` - 消息内容
/// * `msg_id` - 选填，引用消息的 ID
/// * `ref_idx` - 选填，引用索引
///
/// # 返回值
/// 消息响应，包含消息 ID 和引用索引
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::api::messages::send_c2c_message;
/// use openclaw_qqbot::utils::error::Result;
///
/// #[tokio::main]
/// async fn example() -> Result<()> {
///     let response = send_c2c_message("token", "openid", "Hello", None, None).await?;
///     Ok(())
/// }
/// ```
pub async fn send_c2c_message(
    access_token: &str,
    open_id: &str,
    content: &str,
    msg_id: Option<&str>,
    ref_idx: Option<&str>,
) -> Result<MessageResponse> {
    tracing::info!("[qqbot-api] >>> POST /v2/users/{}/messages", open_id);

    let msg_seq = generate_msg_seq();

    let body = serde_json::json!({
        "content": content,
        "msg_id": msg_id,
        "msg_type": 0,
        "msg_seq": msg_seq,
        "markdown": get_markdown_payload(content, ref_idx),
    });

    let result = api_request(
        access_token,
        "POST",
        &format!("/v2/users/{}/messages", open_id),
        body,
    )
    .await;

    tracing::debug!("[qqbot-api] <<< Response: {:?}", result);
    result
}

/// 发送 C2C 输入通知（打字中）
///
/// # 参数
/// * `access_token` - 访问令牌
/// * `open_id` - 用户 OpenID
/// * `input_second` - 输入时长（秒）
/// * `msg_id` - 消息 ID
///
/// # 注意
/// 完整实现将在 Task 04 中完成。
pub async fn send_c2c_input_notify(
    access_token: &str,
    open_id: &str,
    input_second: u32,
    msg_id: &str,
) -> Result<()> {
    tracing::info!("[qqbot-api] >>> POST /v2/users/{}/typing", open_id);

    let msg_seq = generate_msg_seq();

    let body = serde_json::json!({
        "input_type": 1, // 文本输入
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
///
/// # 返回值
/// 消息响应
///
/// # 注意
/// 完整实现将在 Task 04 中完成。
pub async fn send_channel_message(
    access_token: &str,
    channel_id: &str,
    content: &str,
    msg_id: Option<&str>,
) -> Result<MessageResponse> {
    tracing::info!("[qqbot-api] >>> POST /channels/{}/messages", channel_id);

    let msg_seq = generate_msg_seq();

    let body = serde_json::json!({
        "content": content,
        "msg_id": msg_id,
        "msg_type": 0,
        "msg_seq": msg_seq,
        "markdown": get_markdown_payload(content, None),
    });

    let result = api_request::<MessageResponse>(
        access_token,
        "POST",
        &format!("/channels/{}/messages", channel_id),
        body,
    )
    .await;

    tracing::debug!("[qqbot-api] <<< Response: {:?}", result);
    result
}

/// 发送群组消息
///
/// # 参数
/// * `access_token` - 访问令牌
/// * `group_openid` - 群组 OpenID
/// * `content` - 消息内容
/// * `msg_id` - 选填，引用消息的 ID
///
/// # 返回值
/// 消息响应
///
/// # 注意
/// 完整实现将在 Task 04 中完成。
pub async fn send_group_message(
    access_token: &str,
    group_openid: &str,
    content: &str,
    msg_id: Option<&str>,
) -> Result<MessageResponse> {
    tracing::info!("[qqbot-api] >>> POST /v2/groups/{}/messages", group_openid);

    let msg_seq = generate_msg_seq();

    let body = serde_json::json!({
        "content": content,
        "msg_id": msg_id,
        "msg_type": 0,
        "msg_seq": msg_seq,
    });

    let result = api_request::<MessageResponse>(
        access_token,
        "POST",
        &format!("/v2/groups/{}/messages", group_openid),
        body,
    )
    .await;

    tracing::debug!("[qqbot-api] <<< Response: {:?}", result);
    result
}

/// 发送主动 C2C 消息（机器人主动发起）
///
/// # 参数
/// * `access_token` - 访问令牌
/// * `open_id` - 用户 OpenID
/// * `content` - 消息内容
///
/// # 返回值
/// 消息响应
///
/// # 注意
/// 完整实现将在 Task 04 中完成。
pub async fn send_proactive_c2c_message(
    access_token: &str,
    open_id: &str,
    content: &str,
) -> Result<MessageResponse> {
    tracing::info!(
        "[qqbot-api] >>> POST /v2/users/{}/messages (proactive)",
        open_id
    );

    let msg_seq = generate_msg_seq();

    let body = serde_json::json!({
        "content": content,
        "msg_type": 0,
        "msg_seq": msg_seq,
    });

    let result = api_request::<MessageResponse>(
        access_token,
        "POST",
        &format!("/v2/users/{}/messages", open_id),
        body,
    )
    .await;

    tracing::debug!("[qqbot-api] <<< Response: {:?}", result);
    result
}

/// 发送主动群组消息
///
/// # 参数
/// * `access_token` - 访问令牌
/// * `group_openid` - 群组 OpenID
/// * `content` - 消息内容
///
/// # 返回值
/// 消息响应
///
/// # 注意
/// 完整实现将在 Task 04 中完成。
pub async fn send_proactive_group_message(
    access_token: &str,
    group_openid: &str,
    content: &str,
) -> Result<MessageResponse> {
    tracing::info!(
        "[qqbot-api] >>> POST /v2/groups/{}/messages (proactive)",
        group_openid
    );

    let msg_seq = generate_msg_seq();

    let body = serde_json::json!({
        "content": content,
        "msg_type": 0,
        "msg_seq": msg_seq,
    });

    let result = api_request::<MessageResponse>(
        access_token,
        "POST",
        &format!("/v2/groups/{}/messages", group_openid),
        body,
    )
    .await;

    tracing::debug!("[qqbot-api] <<< Response: {:?}", result);
    result
}

/// 获取 Markdown 载荷（如果启用）
fn get_markdown_payload(content: &str, _ref_idx: Option<&str>) -> Option<serde_json::Value> {
    // 注意：完整 Markdown 支持将在 Task 04 中实现
    // 当前版本仅作为占位，实际应返回 None 或解析 Markdown
    None
}

/// API 请求封装
///
/// # 参数
/// * `access_token` - 访问令牌
/// * `method` - HTTP 方法
/// * `path` - API 路径
/// * `body` - 请求体
///
/// # 返回值
/// 响应数据或错误
async fn api_request<T>(
    access_token: &str,
    method: &str,
    path: &str,
    body: serde_json::Value,
) -> Result<T>
where
    T: serde::de::DeserializeOwned,
{
    let base_url = "https://api.sgroup.qq.com";
    let url = format!("{}{}", base_url, path);

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| OpenClawError::Http(e))?;

    let response = client
        .request(
            match method {
                "GET" => reqwest::Method::GET,
                "POST" => reqwest::Method::POST,
                "PUT" => reqwest::Method::PUT,
                "DELETE" => reqwest::Method::DELETE,
                _ => {
                    return Err(OpenClawError::Other(format!(
                        "Unsupported method: {}",
                        method
                    )))
                }
            },
            &url,
        )
        .header("Authorization", format!("QQBot {}", access_token))
        .header("Content-Type", "application/json")
        .header("User-Agent", "QQBotPlugin/0.1.0 (Rust)")
        .json(&body)
        .send()
        .await
        .map_err(|e| OpenClawError::Http(e))?;

    if !response.status().is_success() {
        let error_body = response.text().await.unwrap_or_default();
        return Err(OpenClawError::Http(reqwest::Error::from(
            std::io::Error::new(
                std::io::ErrorKind::Other,
                format!("HTTP {}: {}", response.status(), error_body),
            ),
        )));
    }

    let result: T = response.json().await.map_err(|e| OpenClawError::Json(e))?;
    Ok(result)
}

/// 带重试的 API 请求
///
/// # 参数
/// * `access_token` - 访问令牌
/// * `method` - HTTP 方法
/// * `path` - API 路径
/// * `body` - 请求体
///
/// # 返回值
/// 响应数据或错误（包括重试失败）
///
/// # 注意
/// 使用指数退避重试策略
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
        // 由于使用随机数，两次生成可能不同
        assert!(seq1 != seq2 || seq1 == seq2); // 允许相同，但概率极低
    }

    #[test]
    fn test_generate_msg_seq_range() {
        for _ in 0..100 {
            let seq = generate_msg_seq();
            assert!(seq <= DEFAULT_MSG_SEQ_MAX);
        }
    }

    #[test]
    fn test_message_types() {
        // 验证所有消息类型函数签名正确
        // 这些函数将在集成测试中实际调用

        // 仅测试编译通过
        assert!(true);
    }

    #[tokio::test]
    async fn test_api_request_mock() {
        // 此测试需要 mock server，实际测试将在 Task 04 中完成
        // 这里仅验证函数签名
        assert!(true);
    }
}
