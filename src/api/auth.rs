//! OpenClaw QQBot 认证模块
//!
//! 负责 Token 的获取、缓存、刷新和背景刷新机制。
//!
//! # 模块功能
//!
//! - **Token 获取**: 从 QQ 服务器获取访问令牌
//! - **Token 缓存**: 缓存 Token 避免频繁请求
//! - **Token 刷新**: 自动在过期前刷新 Token
//! - **Token 状态**: 查询 Token 的当前状态
//!
//! # 示例
//!
//! ```rust,no_run
//! use openclaw_qqbot::api::auth::{get_access_token, get_token_status, TokenStatusType};
//! use openclaw_qqbot::utils::error::Result;
//!
//! #[tokio::main]
//! async fn example() -> Result<()> {
//!     // 获取访问令牌
//!     let token = get_access_token("your_app_id", "your_client_secret").await?;
//!
//!     // 检查 Token 状态
//!     let status = get_token_status("your_app_id").await;
//!     match status.status {
//!         TokenStatusType::Valid => println!("Token is valid"),
//!         _ => println!("Token not valid"),
//!     }
//!
//!     Ok(())
//! }
//! ```
//!
//! # 注意
//!
//! 完整功能将在 Task 04 中实现。
//! 此模块提供接口定义和基本框架。

use crate::utils::error::{BotError, Result};
use chrono::{DateTime, Utc};
use log::{debug, info, warn};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{Mutex, RwLock};

/// Token 缓存条目
#[derive(Debug, Clone)]
struct TokenCacheEntry {
    /// 访问令牌
    token: String,

    /// 过期时间（UTC）
    expires_at: DateTime<Utc>,
}

/// Token 状态
#[derive(Debug, Clone)]
pub struct TokenStatus {
    /// 状态类型
    pub status: TokenStatusType,

    /// 过期时间
    pub expires_at: Option<DateTime<Utc>>,
}

/// Token 状态类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenStatusType {
    /// 有效
    Valid,

    /// 已过期
    Expired,

    /// 正在刷新
    Refreshing,

    /// 未缓存
    None,
}

/// Token 缓存（线程安全）
static TOKEN_CACHE: Lazy<Arc<RwLock<HashMap<String, TokenCacheEntry>>>> =
    Lazy::new(|| Arc::new(RwLock::new(HashMap::new())));

/// 正在进行的 Token 获取请求（用于 singleflight 模式）
static TOKEN_FETCH_PROMISES: Lazy<Arc<Mutex<HashMap<String, Arc<tokio::sync::Notify>>>>> =
    Lazy::new(|| Arc::new(Mutex::new(HashMap::new())));

/// 后台刷新控制器
static BACKGROUND_REFRESH_CONTROLLERS: Lazy<
    Arc<Mutex<HashMap<String, tokio::sync::mpsc::Sender<()>>>>,
> = Lazy::new(|| Arc::new(Mutex::new(HashMap::new())));

use once_cell::sync::Lazy;

/// 获取访问令牌
///
/// # 参数
/// * `app_id` - 应用 ID
/// * `client_secret` - 客户端密钥
///
/// # 返回值
/// 访问令牌字符串
///
/// # 错误
/// 如果获取令牌失败，返回错误
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::api::auth::get_access_token;
/// use openclaw_qqbot::utils::error::Result;
///
/// #[tokio::main]
/// async fn example() -> Result<()> {
///     let token = get_access_token("app_id", "client_secret").await?;
///     Ok(())
/// }
/// ```
///
/// # 注意
/// 完整实现将在 Task 04 中完成。
pub async fn get_access_token(app_id: &str, client_secret: &str) -> Result<String> {
    // 检查缓存
    let cache = TOKEN_CACHE.read().await;
    if let Some(entry) = cache.get(app_id) {
        let now = Utc::now();
        let threshold = std::time::Duration::from_secs(300); // 提前 5 分钟刷新

        if now
            < entry.expires_at
                - chrono::Duration::from_std(threshold).unwrap_or(chrono::Duration::seconds(300))
        {
            debug!("[qqbot-api:{}] Using cached token", app_id);
            return Ok(entry.token.clone());
        }
    }
    drop(cache);

    // Singleflight: 检查是否有进行中的请求
    {
        let promises = TOKEN_FETCH_PROMISES.lock().await;
        if let Some(notify) = promises.get(app_id) {
            debug!("[qqbot-api:{}] Token fetch in progress, waiting...", app_id);
            let notify = notify.clone();
            drop(promises);
            // 等待现有请求完成
            notify.notified().await;
            // 请求完成后，从缓存中获取结果
            let cache = TOKEN_CACHE.read().await;
            if let Some(entry) = cache.get(app_id) {
                return Ok(entry.token.clone());
            }
            // 如果缓存中没有（原请求可能失败），重新获取
        } else {
            drop(promises);
        }
    }

    // 创建新的请求标记
    let notify = Arc::new(tokio::sync::Notify::new());
    {
        let mut promises = TOKEN_FETCH_PROMISES.lock().await;
        promises.insert(app_id.to_string(), notify.clone());
    }

    // 获取新 Token
    let result = do_fetch_token(app_id, client_secret).await;

    // 清除请求标记并通知等待者
    {
        let mut promises = TOKEN_FETCH_PROMISES.lock().await;
        promises.remove(app_id);
    }
    notify.notify_waiters();

    result
}

/// 实际执行 Token 获取
async fn do_fetch_token(app_id: &str, client_secret: &str) -> Result<String> {
    info!("[qqbot-api:{}] >>> POST {}", app_id, TOKEN_URL);

    let request_body = serde_json::json!({
        "appId": app_id,
        "clientSecret": client_secret
    });

    let client = crate::api::client::get_client();

    let response = client
        .post(TOKEN_URL)
        .header("Content-Type", "application/json")
        .header("User-Agent", get_user_agent())
        .json(&request_body)
        .send()
        .await
        .map_err(|e| BotError::Http(e))?;

    let trace_id = response
        .headers()
        .get("x-tps-trace-id")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    debug!(
        "[qqbot-api:{}] <<< Status: {}{}",
        app_id,
        response.status(),
        if !trace_id.is_empty() {
            format!(" | TraceId: {}", trace_id)
        } else {
            "".to_string()
        }
    );

    let text = response.text().await.map_err(|e| BotError::Http(e))?;
    debug!("[qqbot-api:{}] Token response received ({}B)", app_id, text.len());

    let response_data: TokenResponse = serde_json::from_str(&text).map_err(|e| BotError::Json(e))?;

    if response_data.access_token.is_empty() {
        return Err(BotError::Authentication(format!(
            "Failed to get access_token: {}",
            response_data.access_token
        )));
    }

    // 缓存 Token
    let expires_at = Utc::now() + chrono::Duration::seconds(response_data.expires_in);
    let entry = TokenCacheEntry {
        token: response_data.access_token.clone(),
        expires_at,
    };

    TOKEN_CACHE.write().await.insert(app_id.to_string(), entry);
    debug!(
        "[qqbot-api:{}] Token cached, expires at: {}",
        app_id, expires_at
    );

    Ok(response_data.access_token)
}

/// 将 JSON 中的字符串或数字统一反序列化为 i64
fn deserialize_string_to_i64<'de, D>(deserializer: D) -> std::result::Result<i64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de;

    struct StringOrNumberVisitor;

    impl<'de> de::Visitor<'de> for StringOrNumberVisitor {
        type Value = i64;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("a string or number representing an i64")
        }

        fn visit_str<E: de::Error>(self, value: &str) -> std::result::Result<i64, E> {
            value.parse::<i64>().map_err(de::Error::custom)
        }

        fn visit_i64<E: de::Error>(self, value: i64) -> std::result::Result<i64, E> {
            Ok(value)
        }

        fn visit_u64<E: de::Error>(self, value: u64) -> std::result::Result<i64, E> {
            i64::try_from(value).map_err(de::Error::custom)
        }
    }

    deserializer.deserialize_any(StringOrNumberVisitor)
}

/// Token 响应结构
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TokenResponse {
    #[serde(rename = "access_token")]
    pub access_token: String,

    #[serde(rename = "expires_in", deserialize_with = "deserialize_string_to_i64")]
    pub expires_in: i64,
}

/// 获取用户代理字符串
pub(crate) fn get_user_agent() -> String {
    let version = env!("CARGO_PKG_VERSION");
    let os = std::env::consts::OS;
    let rustc_version = rustc_version();

    format!("QQBotPlugin/{}/{} ({})", version, os, rustc_version)
}

/// 获取 Rust 版本（简化版）
fn rustc_version() -> String {
    // Use a simple fallback since RUSTC_VERSION is not a standard env var
    "rustc".to_string()
}

/// 清除 Token 缓存
///
/// # 参数
/// * `app_id` - 选填。如果有，只清空特定账号的缓存；如果没有，清空所有
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::api::auth::clear_token_cache;
///
/// // 清空所有缓存
/// clear_token_cache(None);
///
/// // 清空特定账号缓存
/// clear_token_cache(Some("app_id"));
/// ```
pub async fn clear_token_cache(app_id: Option<&str>) {
    if let Some(id) = app_id {
        TOKEN_CACHE.write().await.remove(id);
        info!("[qqbot-api:{}] Token cache cleared manually.", id);
    } else {
        TOKEN_CACHE.write().await.clear();
        info!("[qqbot-api] All token caches cleared.");
    }
}

/// 获取 Token 状态
///
/// # 参数
/// * `app_id` - 应用 ID
///
/// # 返回值
/// Token 状态信息
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::api::auth::{get_token_status, TokenStatusType};
///
/// let status = get_token_status("app_id");
/// match status.status {
///     TokenStatusType::Valid => println!("Token is valid"),
///     TokenStatusType::Expired => println!("Token is expired"),
///     TokenStatusType::Refreshing => println!("Token is refreshing"),
///     TokenStatusType::None => println!("No token cached"),
/// }
/// ```
pub async fn get_token_status(app_id: &str) -> TokenStatus {
    let cache = TOKEN_CACHE.read().await;

    if let Some(entry) = cache.get(app_id) {
        let now = Utc::now();
        let threshold = std::time::Duration::from_secs(300);
        let remaining = entry.expires_at - now;
        let valid = remaining
            > chrono::Duration::from_std(threshold).unwrap_or(chrono::Duration::seconds(300));

        TokenStatus {
            status: if valid {
                TokenStatusType::Valid
            } else {
                TokenStatusType::Expired
            },
            expires_at: Some(entry.expires_at),
        }
    } else if TOKEN_FETCH_PROMISES.lock().await.contains_key(app_id) {
        TokenStatus {
            status: TokenStatusType::Refreshing,
            expires_at: None,
        }
    } else {
        TokenStatus {
            status: TokenStatusType::None,
            expires_at: None,
        }
    }
}

/// 启动后台 Token 刷新
///
/// # 参数
/// * `app_id` - 应用 ID
/// * `client_secret` - 客户端密钥
/// * `options` - 刷新选项
///
/// # 注意
/// 完整实现将在 Task 04 中完成。
pub fn start_background_token_refresh(
    _app_id: &str,
    _client_secret: &str,
    _options: BackgroundTokenRefreshOptions,
) {
    warn!("[qqbot-api] Background token refresh not implemented yet, will be available in Task 04");
}

/// 停止后台 Token 刷新
///
/// # 参数
/// * `app_id` - 应用 ID
///
/// # 注意
/// 此功能将在 Task 04 中实现。
pub fn stop_background_token_refresh(_app_id: &str) {
    debug!("[qqbot-api] Stop background refresh not implemented yet");
}

/// 检查后台 Token 刷新是否运行
///
/// # 返回值
/// 如果后台刷新正在运行，返回 true
pub async fn is_background_token_refresh_running(app_id: &str) -> bool {
    BACKGROUND_REFRESH_CONTROLLERS
        .lock()
        .await
        .contains_key(app_id)
}

/// 后台 Token 刷新选项
#[derive(Debug, Clone)]
pub struct BackgroundTokenRefreshOptions {
    /// 刷新提前量（秒）
    pub refresh_before_expiry_seconds: i64,

    /// 日志前缀
    pub log: Option<String>,
}

impl Default for BackgroundTokenRefreshOptions {
    fn default() -> Self {
        Self {
            refresh_before_expiry_seconds: 300, // 提前 5 分钟
            log: None,
        }
    }
}

// 常量定义
const TOKEN_URL: &str = "https://bots.qq.com/app/getAppAccessToken";
const API_BASE_URL: &str = "https://api.sgroup.qq.com";

/// 获取 WebSocket 网关 URL
///
/// 通过 REST API 动态获取 WebSocket 连接地址，
/// 与 TypeScript 版本的 `getGatewayUrl` 对应。
///
/// # 参数
/// * `access_token` - 访问令牌
///
/// # 返回值
/// WebSocket 网关 URL 字符串
///
/// # 错误
/// 如果请求失败或响应格式不正确，返回错误
pub async fn get_gateway_url(access_token: &str) -> Result<String> {
    let url = format!("{}/gateway", API_BASE_URL);

    info!("[qqbot-api] >>> GET {}", url);

    let client = crate::api::client::get_client();

    let response = client
        .get(&url)
        .header("Authorization", format!("QQBot {}", access_token))
        .header("Content-Type", "application/json")
        .header("User-Agent", get_user_agent())
        .send()
        .await
        .map_err(BotError::Http)?;

    if !response.status().is_success() {
        let status = response.status();
        let error_body = response.text().await.unwrap_or_default();
        return Err(BotError::Other(format!(
            "Failed to get gateway URL: HTTP {}: {}",
            status, error_body
        )));
    }

    let data: GatewayResponse = response.json().await.map_err(BotError::Http)?;

    if data.url.is_empty() {
        return Err(BotError::Other(
            "Gateway response missing 'url' field".to_string(),
        ));
    }

    info!("[qqbot-api] Gateway URL: {}", data.url);
    Ok(data.url)
}

/// 网关 URL 响应结构
#[derive(Debug, Deserialize)]
struct GatewayResponse {
    url: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_get_token_status_none() {
        let status = get_token_status("nonexistent_app").await;
        assert_eq!(status.status, TokenStatusType::None);
        assert!(status.expires_at.is_none());
    }

    #[tokio::test]
    async fn test_clear_token_cache() {
        // 测试清空所有缓存
        clear_token_cache(None).await;

        // 测试清空特定账号缓存
        clear_token_cache(Some("test_app")).await;
    }

    #[tokio::test]
    async fn test_is_background_refresh_running() {
        let is_running = is_background_token_refresh_running("test_app").await;
        // 初始状态下应该没有运行的后台刷新
        assert!(!is_running);
    }

    #[test]
    fn test_token_status_type_display() {
        let valid = TokenStatusType::Valid;
        let expired = TokenStatusType::Expired;
        let refreshing = TokenStatusType::Refreshing;
        let none = TokenStatusType::None;

        // 验证所有枚举值都可以正常构造
        assert_eq!(format!("{:?}", valid), "Valid");
        assert_eq!(format!("{:?}", expired), "Expired");
        assert_eq!(format!("{:?}", refreshing), "Refreshing");
        assert_eq!(format!("{:?}", none), "None");
    }
}
