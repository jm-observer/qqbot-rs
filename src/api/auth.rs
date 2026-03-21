//! QQBot 认证模块
//!
//! 负责 Token 的获取、缓存、刷新和后台刷新机制。
//!
//! # 模块功能
//!
//! - **Token 获取**: 从 QQ 服务器获取访问令牌
//! - **Token 缓存**: 缓存 Token 避免频繁请求
//! - **Token 刷新**: 自动在过期前刷新 Token
//! - **后台刷新**: 后台定时刷新 Token，保证 Token 始终可用
//! - **Token 状态**: 查询 Token 的当前状态
//!
//! # 示例
//!
//! ```rust,no_run
//! use qqbot_rs::api::auth::{get_access_token, get_token_status, TokenStatusType};
//! use qqbot_rs::utils::error::Result;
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

use crate::utils::error::{BotError, Result};
use chrono::{DateTime, Utc};
use log::{debug, info, warn};
use once_cell::sync::Lazy;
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

/// 获取访问令牌
///
/// 优先从缓存获取，如果缓存不存在或即将过期（5 分钟内），
/// 则通过 singleflight 模式从服务器获取新 Token。
///
/// # 参数
/// * `app_id` - 应用 ID
/// * `client_secret` - 客户端密钥
///
/// # 返回值
/// 访问令牌字符串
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
    debug!(
        "[qqbot-api:{}] Token response received ({}B)",
        app_id,
        text.len()
    );

    let response_data: TokenResponse =
        serde_json::from_str(&text).map_err(|e| BotError::Json(e))?;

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

    format!("QQBot/{}/{} ({})", version, os, rustc_version)
}

/// 获取 Rust 版本（简化版）
fn rustc_version() -> String {
    "rustc".to_string()
}

/// 清除 Token 缓存
///
/// # 参数
/// * `app_id` - 选填。如果有，只清空特定账号的缓存；如果没有，清空所有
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
/// 启动一个后台任务，在 Token 过期前自动刷新。
/// 如果已有刷新任务运行中，则直接返回（幂等）。
///
/// # 参数
/// * `app_id` - 应用 ID
/// * `client_secret` - 客户端密钥
/// * `options` - 刷新选项
pub async fn start_background_token_refresh(
    app_id: &str,
    client_secret: &str,
    options: BackgroundTokenRefreshOptions,
) {
    let mut controllers = BACKGROUND_REFRESH_CONTROLLERS.lock().await;

    if controllers.contains_key(app_id) {
        info!(
            "[qqbot-api:{}] Background token refresh already running.",
            app_id
        );
        return;
    }

    let (stop_tx, mut stop_rx) = tokio::sync::mpsc::channel::<()>(1);
    controllers.insert(app_id.to_string(), stop_tx);
    drop(controllers);

    let app_id_owned = app_id.to_string();
    let client_secret_owned = client_secret.to_string();

    tokio::spawn(async move {
        info!(
            "[qqbot-api:{}] Background token refresh started.",
            app_id_owned
        );

        loop {
            match get_access_token(&app_id_owned, &client_secret_owned).await {
                Ok(_) => {
                    // 读取当前 token 的过期时间
                    let expiry = {
                        let cache = TOKEN_CACHE.read().await;
                        cache.get(&app_id_owned).map(|e| e.expires_at)
                    };

                    if let Some(expires_at) = expiry {
                        let now = Utc::now();
                        let secs_until_expiry = (expires_at - now).num_seconds().max(0);
                        let refresh_ahead = options.refresh_before_expiry_seconds;

                        // 随机抖动，最多 30 秒
                        let jitter = rand_jitter(30);

                        let sleep_secs =
                            (secs_until_expiry - refresh_ahead - jitter).max(60) as u64;

                        info!(
                            "[qqbot-api:{}] Background refresh: next in {}s",
                            app_id_owned, sleep_secs
                        );

                        tokio::select! {
                            _ = tokio::time::sleep(std::time::Duration::from_secs(sleep_secs)) => {}
                            _ = stop_rx.recv() => {
                                info!("[qqbot-api:{}] Background token refresh stopped.", app_id_owned);
                                break;
                            }
                        }
                    } else {
                        // 缓存无数据（不应出现），等待后重试
                        tokio::select! {
                            _ = tokio::time::sleep(std::time::Duration::from_secs(60)) => {}
                            _ = stop_rx.recv() => { break; }
                        }
                    }
                }
                Err(e) => {
                    warn!(
                        "[qqbot-api:{}] Background token refresh failed: {}",
                        app_id_owned, e
                    );
                    // 失败后短暂等待再重试
                    tokio::select! {
                        _ = tokio::time::sleep(std::time::Duration::from_secs(5)) => {}
                        _ = stop_rx.recv() => { break; }
                    }
                }
            }
        }

        // 清理控制器
        BACKGROUND_REFRESH_CONTROLLERS
            .lock()
            .await
            .remove(&app_id_owned);
    });
}

/// 停止后台 Token 刷新
///
/// # 参数
/// * `app_id` - 应用 ID
pub async fn stop_background_token_refresh(app_id: &str) {
    let mut controllers = BACKGROUND_REFRESH_CONTROLLERS.lock().await;
    if let Some(tx) = controllers.remove(app_id) {
        let _ = tx.send(()).await;
        debug!(
            "[qqbot-api:{}] Background token refresh stop signal sent.",
            app_id
        );
    } else {
        debug!(
            "[qqbot-api:{}] No background refresh was running.",
            app_id
        );
    }
}

/// 检查后台 Token 刷新是否运行
pub async fn is_background_token_refresh_running(app_id: &str) -> bool {
    BACKGROUND_REFRESH_CONTROLLERS
        .lock()
        .await
        .contains_key(app_id)
}

/// 后台 Token 刷新选项
#[derive(Debug, Clone)]
pub struct BackgroundTokenRefreshOptions {
    /// 提前多少秒刷新 Token（默认 300 秒 = 5 分钟）
    pub refresh_before_expiry_seconds: i64,
}

impl Default for BackgroundTokenRefreshOptions {
    fn default() -> Self {
        Self {
            refresh_before_expiry_seconds: 300,
        }
    }
}

/// 生成随机抖动（秒）
fn rand_jitter(max_secs: i64) -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nano = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    nano as i64 % max_secs.max(1)
}

// 常量定义
const TOKEN_URL: &str = "https://bots.qq.com/app/getAppAccessToken";
const API_BASE_URL: &str = "https://api.sgroup.qq.com";

/// 获取 WebSocket 网关 URL
///
/// 通过 REST API 动态获取 WebSocket 连接地址。
///
/// # 参数
/// * `access_token` - 访问令牌
///
/// # 返回值
/// WebSocket 网关 URL 字符串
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
        clear_token_cache(None).await;
        clear_token_cache(Some("test_app")).await;
    }

    #[tokio::test]
    async fn test_is_background_refresh_running() {
        let is_running = is_background_token_refresh_running("test_app").await;
        assert!(!is_running);
    }

    #[tokio::test]
    async fn test_stop_nonexistent_refresh() {
        // 停止不存在的刷新任务不应 panic
        stop_background_token_refresh("nonexistent_app").await;
    }

    #[test]
    fn test_token_status_type_display() {
        assert_eq!(format!("{:?}", TokenStatusType::Valid), "Valid");
        assert_eq!(format!("{:?}", TokenStatusType::Expired), "Expired");
        assert_eq!(format!("{:?}", TokenStatusType::Refreshing), "Refreshing");
        assert_eq!(format!("{:?}", TokenStatusType::None), "None");
    }

    #[test]
    fn test_rand_jitter() {
        let j = rand_jitter(30);
        assert!(j >= 0 && j < 30);
    }

    #[test]
    fn test_background_refresh_options_default() {
        let opts = BackgroundTokenRefreshOptions::default();
        assert_eq!(opts.refresh_before_expiry_seconds, 300);
    }
}
