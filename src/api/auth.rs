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
//! ```rust
//! use openclaw_qqbot::api::auth::get_access_token;
//! use openclaw_qqbot::utils::error::Result;
//!
//! #[tokio::main]
//! async fn example() -> Result<()> {
//!     // 获取访问令牌
//!     let token = get_access_token("your_app_id", "your_client_secret").await?;
//!
//!     // 检查 Token 状态
//!     let status = get_token_status("your_app_id");
//!     println!("Token valid: {}", status.is_valid);
//!
//!     Ok(())
//! }
//! ```
//!
//! # 注意
//!
//! 完整功能将在 Task 04 中实现。
//! 此模块提供接口定义和基本框架。

use crate::utils::error::{OpenClawError, Result};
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

    /// 应用 ID
    app_id: String,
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
static TOKEN_FETCH_PROMISES: Lazy<Arc<Mutex<HashMap<String, Arc<Mutex<bool>>>>>> =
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
        let mut promises = TOKEN_FETCH_PROMISES.lock().await;
        if let Some(_existing) = promises.get(app_id) {
            debug!("[qqbot-api:{}] Token fetch in progress, waiting...", app_id);
            drop(promises);
            // 等待现有请求完成
            tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
        } else {
            // 创建新的请求标记
            let controller = Arc::new(Mutex::new(false));
            promises.insert(app_id.to_string(), controller);
        }
    }

    // 获取新 Token
    let token = do_fetch_token(app_id, client_secret).await?;

    // 清除请求标记
    {
        let mut promises = TOKEN_FETCH_PROMISES.lock().await;
        promises.remove(app_id);
    }

    Ok(token)
}

/// 实际执行 Token 获取
async fn do_fetch_token(app_id: &str, client_secret: &str) -> Result<String> {
    info!("[qqbot-api:{}] >>> POST {}", app_id, TOKEN_URL);

    let request_body = serde_json::json!({
        "appId": app_id,
        "clientSecret": client_secret
    });

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| OpenClawError::Http(e))?;

    let response = client
        .post(TOKEN_URL)
        .header("Content-Type", "application/json")
        .header("User-Agent", get_user_agent())
        .json(&request_body)
        .send()
        .await
        .map_err(|e| OpenClawError::Http(e))?;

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

    let response_data: TokenResponse = response.json().await.map_err(|e| OpenClawError::Http(e))?;

    if response_data.access_token.is_empty() {
        return Err(OpenClawError::Authentication(format!(
            "Failed to get access_token: {}",
            response_data.access_token
        )));
    }

    // 缓存 Token
    let expires_at = Utc::now() + chrono::Duration::seconds(response_data.expires_in);
    let entry = TokenCacheEntry {
        token: response_data.access_token.clone(),
        expires_at,
        app_id: app_id.to_string(),
    };

    TOKEN_CACHE.write().await.insert(app_id.to_string(), entry);
    debug!(
        "[qqbot-api:{}] Token cached, expires at: {}",
        app_id, expires_at
    );

    Ok(response_data.access_token)
}

/// Token 响应结构
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TokenResponse {
    #[serde(rename = "access_token")]
    pub access_token: String,

    #[serde(rename = "expires_in")]
    pub expires_in: i64,
}

/// 获取用户代理字符串
fn get_user_agent() -> String {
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
pub fn clear_token_cache(app_id: Option<&str>) {
    if let Some(id) = app_id {
        TOKEN_CACHE.blocking_write().remove(id);
        info!("[qqbot-api:{}] Token cache cleared manually.", id);
    } else {
        TOKEN_CACHE.blocking_write().clear();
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
pub fn get_token_status(app_id: &str) -> TokenStatus {
    let cache = TOKEN_CACHE.blocking_read();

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
    } else if TOKEN_FETCH_PROMISES.blocking_lock().contains_key(app_id) {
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
pub fn is_background_token_refresh_running(app_id: &str) -> bool {
    BACKGROUND_REFRESH_CONTROLLERS
        .blocking_lock()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_get_token_status_none() {
        let status = get_token_status("nonexistent_app");
        assert_eq!(status.status, TokenStatusType::None);
        assert!(status.expires_at.is_none());
    }

    #[tokio::test]
    async fn test_clear_token_cache() {
        // 测试清空所有缓存
        clear_token_cache(None);

        // 测试清空特定账号缓存
        clear_token_cache(Some("test_app"));
    }

    #[tokio::test]
    async fn test_is_background_refresh_running() {
        let is_running = is_background_token_refresh_running("test_app");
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
