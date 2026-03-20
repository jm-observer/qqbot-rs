//! OpenClaw QQBot 会话恢复模块
//!
//! 负责 WebSocket 会话的持久化和恢复，支持断线重连后恢复会话状态。
//!
//! # 模块功能
//!
//! - **会话持久化**: 将 session_id 和 seq 持久化到内存和磁盘
//! - **会话加载**: 从内存缓存或磁盘加载会话状态
//! - **会话恢复**: 使用保存的会话状态恢复连接
//! - **会话清除**: 清除过期或无效的会话数据

use crate::utils::error::Result;
use crate::utils::time::now_millis;
use once_cell::sync::Lazy;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

/// 会话数据
#[derive(Debug, Clone)]
pub struct SessionData {
    /// 会话 ID
    pub session_id: String,

    /// 最后消息序列号
    pub last_seq: Option<u64>,

    /// 最后连接时间（毫秒）
    pub last_connected_at: i64,

    /// 意图级别索引
    pub intent_level_index: u32,

    /// 账号 ID
    pub account_id: String,

    /// 保存时间（毫秒）
    pub saved_at: i64,

    /// 应用 ID
    pub app_id: String,
}

/// 会话存储（内存版）
static SESSION_STORE: Lazy<Arc<Mutex<HashMap<String, SessionData>>>> =
    Lazy::new(|| Arc::new(Mutex::new(HashMap::new())));

/// 保存会话状态（内存 + 文件持久化）
pub async fn save_session(
    session_id: &str,
    last_seq: Option<u64>,
    account_id: &str,
) -> Result<()> {
    let now = now_millis();
    let session_data = SessionData {
        session_id: session_id.to_string(),
        last_seq,
        last_connected_at: now,
        intent_level_index: 0,
        account_id: account_id.to_string(),
        saved_at: now,
        app_id: String::new(),
    };

    // 保存到内存
    SESSION_STORE
        .lock()
        .await
        .insert(account_id.to_string(), session_data.clone());

    // 持久化到文件
    if let Err(e) = persist_session_to_file(&session_data).await {
        log::warn!("[session] Failed to persist session to file: {}", e);
    }

    log::info!("[session] Session saved: account_id={}", account_id);
    Ok(())
}

/// 加载会话状态（优先从内存，回退到文件）
pub async fn load_session(account_id: &str) -> Option<(String, u64)> {
    // 先查内存
    let store = SESSION_STORE.lock().await;
    if let Some(session) = store.get(account_id) {
        return Some((session.session_id.clone(), session.last_seq.unwrap_or(0)));
    }
    drop(store);

    // 回退到文件
    if let Some(session) = load_session_from_file(account_id).await {
        // 缓存到内存
        SESSION_STORE
            .lock()
            .await
            .insert(account_id.to_string(), session.clone());
        return Some((session.session_id, session.last_seq.unwrap_or(0)));
    }

    None
}

/// 清除会话状态
pub async fn clear_session(account_id: &str) -> Result<()> {
    SESSION_STORE.lock().await.remove(account_id);

    // 删除文件
    let data_dir = get_qqbot_data_dir();
    let session_path =
        std::path::Path::new(&data_dir).join(format!("session-{}.json", account_id));
    if session_path.exists() {
        if let Err(e) = tokio::fs::remove_file(&session_path).await {
            log::warn!("[session] Failed to remove session file: {}", e);
        }
    }

    log::info!("[session] Session cleared: account_id={}", account_id);
    Ok(())
}

/// 恢复会话（构建 Resume 载荷）
pub async fn resume_session(
    _access_token: &str,
    _session_id: &str,
    _seq: u64,
) -> Result<()> {
    // Resume 逻辑由 connection.rs 的 send_resume 直接处理
    Ok(())
}

/// 获取数据目录路径
fn get_qqbot_data_dir() -> String {
    std::env::var("QQBOT_DATA_DIR").unwrap_or_else(|_| {
        #[cfg(target_os = "windows")]
        return format!(
            "{}\\.openclaw\\qqbot",
            std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string())
        );

        #[cfg(not(target_os = "windows"))]
        return format!(
            "{}/.openclaw/qqbot",
            std::env::var("HOME").unwrap_or_else(|_| ".".to_string())
        );
    })
}

/// 持久化会话到文件
pub async fn persist_session_to_file(session_data: &SessionData) -> Result<()> {
    let data_dir = get_qqbot_data_dir();
    let dir_path = std::path::Path::new(&data_dir);

    // 确保目录存在
    if !dir_path.exists() {
        tokio::fs::create_dir_all(dir_path).await?;
    }

    let session_path = dir_path.join(format!("session-{}.json", session_data.account_id));

    let json = serde_json::json!({
        "session_id": session_data.session_id,
        "last_seq": session_data.last_seq,
        "last_connected_at": session_data.last_connected_at,
        "account_id": session_data.account_id,
        "saved_at": session_data.saved_at,
        "app_id": session_data.app_id,
    });

    tokio::fs::write(&session_path, serde_json::to_string_pretty(&json)?).await?;
    log::debug!("[session] Session persisted to file: {:?}", session_path);

    Ok(())
}

/// 从文件加载会话
pub async fn load_session_from_file(account_id: &str) -> Option<SessionData> {
    let data_dir = get_qqbot_data_dir();
    let session_path =
        std::path::Path::new(&data_dir).join(format!("session-{}.json", account_id));

    if !session_path.exists() {
        return None;
    }

    match tokio::fs::read_to_string(&session_path).await {
        Ok(content) => {
            let data: serde_json::Value = serde_json::from_str(&content).ok()?;
            let session_id = data.get("session_id")?.as_str()?.to_string();
            let last_seq = data.get("last_seq").and_then(|v| v.as_u64());
            let last_connected_at = data
                .get("last_connected_at")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let account_id_val = data
                .get("account_id")
                .and_then(|v| v.as_str())
                .unwrap_or(account_id)
                .to_string();
            let saved_at = data
                .get("saved_at")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let app_id = data
                .get("app_id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            Some(SessionData {
                session_id,
                last_seq,
                last_connected_at,
                intent_level_index: 0,
                account_id: account_id_val,
                saved_at,
                app_id,
            })
        }
        Err(e) => {
            log::warn!(
                "[session] Failed to read session file {:?}: {}",
                session_path,
                e
            );
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_save_and_load_session() {
        let account_id = "test_account";
        let session_id = "test_session_123";
        let seq = 12345u64;

        // 保存会话
        save_session(session_id, Some(seq), account_id)
            .await
            .unwrap();

        // 加载会话
        let loaded = load_session(account_id).await;
        assert!(loaded.is_some());
        let (loaded_session_id, loaded_seq) = loaded.unwrap();
        assert_eq!(loaded_session_id, session_id);
        assert_eq!(loaded_seq, seq);
    }

    #[tokio::test]
    async fn test_clear_session() {
        let account_id = "test_account_clear";

        // 先保存
        save_session("session123", Some(100), account_id)
            .await
            .unwrap();
        assert!(load_session(account_id).await.is_some());

        // 清除
        clear_session(account_id).await.unwrap();

        // 验证已清除
        assert!(load_session(account_id).await.is_none());
    }

    #[tokio::test]
    async fn test_load_nonexistent_session() {
        let result = load_session("nonexistent_account").await;
        assert!(result.is_none());
    }

    #[test]
    fn test_session_data_creation() {
        let session = SessionData {
            session_id: "test".to_string(),
            last_seq: Some(123),
            last_connected_at: 1234567890,
            intent_level_index: 0,
            account_id: "account".to_string(),
            saved_at: 1234567890,
            app_id: "app".to_string(),
        };

        assert_eq!(session.session_id, "test");
        assert_eq!(session.last_seq, Some(123));
        assert_eq!(session.account_id, "account");
    }

    #[test]
    fn test_get_qqbot_data_dir() {
        let dir = get_qqbot_data_dir();
        assert!(!dir.is_empty());
        assert!(dir.contains(".openclaw") || dir.contains("openclaw"));
    }
}
