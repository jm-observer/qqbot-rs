//! OpenClaw QQBot 引用索引工具模块
//!
//! 提供消息引用索引的解析、生成和格式化功能。
//! 引用索引用于消息之间的引用关系追踪，支持回复、引用等交互场景。
//!
//! # 模块功能
//!
//! - **解析引用索引**: 从消息场景的 ext 字段中解析 ref_idx 和 msg_idx
//! - **格式化引用索引**: 将引用索引格式化为可读字符串
//! - **引用关系管理**: 管理消息之间的引用关系
//!
//! # 示例
//!
//! ```rust
//! use openclaw_qqbot::utils::ref_index::{parse_ref_indices, format_ref_entry};
//!
//! // 解析引用索引
//! let ext = "ref_idx=abc123-def456 msg_idx=789ghi";
//! let indices = parse_ref_indices(ext);
//!
//! assert_eq!(indices.ref_msg_idx, Some("abc123-def456".to_string()));
//! assert_eq!(indices.msg_idx, Some("789ghi".to_string()));
//!
//! // 格式化引用条目
//! let entry = format_ref_entry("abc123", "user123", "Hello world", 1234567890);
//! assert!(entry.contains("abc123"));
//! ```

use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// 正则表达式：解析 ref_idx 和 msg_idx
static REF_IDX_REGEX: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"ref_idx=(?P<ref>[0-9a-zA-Z_-]+)").unwrap());
static MSG_IDX_REGEX: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"msg_idx=(?P<msg>[0-9a-zA-Z_-]+)").unwrap());

/// 引用索引结构
///
/// 包含消息的引用关系信息：
/// - `ref_msg_idx`: 被引用的消息索引（如果有）
/// - `msg_idx`: 当前消息的索引（供将来被引用）
#[derive(Debug, Clone, Default)]
pub struct RefIndices {
    /// 被引用的消息索引
    pub ref_msg_idx: Option<String>,

    /// 当前消息的索引
    pub msg_idx: Option<String>,
}

impl RefIndices {
    /// 创建新的引用索引
    ///
    /// # 参数
    /// * `ref_msg_idx` - 被引用的消息索引（可选）
    /// * `msg_idx` - 当前消息的索引（可选）
    ///
    /// # 示例
    /// ```rust
    /// use openclaw_qqbot::utils::ref_index::RefIndices;
    ///
    /// let indices = RefIndices::new(
    ///     Some("ref-123".to_string()),
    ///     Some("msg-456".to_string())
    /// );
    /// ```
    pub fn new(ref_msg_idx: Option<String>, msg_idx: Option<String>) -> Self {
        Self {
            ref_msg_idx,
            msg_idx,
        }
    }

    /// 检查是否引用了其他消息
    pub fn has_ref(&self) -> bool {
        self.ref_msg_idx.is_some()
    }

    /// 检查是否有自己的索引
    pub fn has_msg_idx(&self) -> bool {
        self.msg_idx.is_some()
    }

}

impl std::fmt::Display for RefIndices {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut parts = Vec::new();

        if let Some(ref_idx) = &self.ref_msg_idx {
            parts.push(format!("ref_idx={}", ref_idx));
        }

        if let Some(msg_idx) = &self.msg_idx {
            parts.push(format!("msg_idx={}", msg_idx));
        }

        write!(f, "{}", parts.join(" "))
    }
}

/// 解析引用索引字符串
///
/// # 参数
/// * `ext` - 消息场景的 ext 字段（包含 ref_idx 和 msg_idx）
///
/// # 返回值
/// 解析后的 RefIndices 结构
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::utils::ref_index::parse_ref_indices;
///
/// let ext = "ref_idx=abc123-def456 msg_idx=789ghi";
/// let indices = parse_ref_indices(ext);
///
/// assert_eq!(indices.ref_msg_idx, Some("abc123-def456".to_string()));
/// assert_eq!(indices.msg_idx, Some("789ghi".to_string()));
/// ```
pub fn parse_ref_indices(ext: &str) -> RefIndices {
    let ref_msg_idx = REF_IDX_REGEX
        .captures(ext)
        .and_then(|c| c.name("ref"))
        .map(|m| m.as_str().to_string());

    let msg_idx = MSG_IDX_REGEX
        .captures(ext)
        .and_then(|c| c.name("msg"))
        .map(|m| m.as_str().to_string());

    RefIndices {
        ref_msg_idx,
        msg_idx,
    }
}

/// 引用索引条目
///
/// 存储消息的完整引用信息，包括内容、发送者、时间等。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefIndexEntry {
    /// 消息内容
    pub content: String,

    /// 发送者 ID
    pub sender_id: String,

    /// 发送者名称（可选）
    #[serde(default)]
    pub sender_name: Option<String>,

    /// 时间戳（毫秒）
    pub timestamp: i64,

    /// 是否为机器人消息
    #[serde(default)]
    pub is_bot: bool,

    /// 消息附件（可选）
    #[serde(default)]
    pub attachments: Vec<RefAttachment>,

    /// 额外元数据（可选）
    #[serde(default)]
    pub metadata: HashMap<String, String>,
}

/// 引用附件信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefAttachment {
    /// 附件类型
    #[serde(rename = "type")]
    pub attachment_type: String,

    /// 本地文件路径
    #[serde(default)]
    pub local_path: Option<String>,

    /// 文件名称
    #[serde(default)]
    pub filename: Option<String>,

    /// 远程 URL
    #[serde(default)]
    pub url: Option<String>,

    /// 转录文本（用于语音）
    #[serde(default)]
    pub transcript: Option<String>,

    /// 转录来源
    #[serde(default)]
    pub transcript_source: Option<String>,
}

impl RefIndexEntry {
    /// 创建新的引用索引条目
    ///
    /// # 参数
    /// * `content` - 消息内容
    /// * `sender_id` - 发送者 ID
    /// * `timestamp` - 时间戳（毫秒）
    ///
    /// # 示例
    /// ```rust
    /// use openclaw_qqbot::utils::ref_index::RefIndexEntry;
    ///
    /// let entry = RefIndexEntry::new(
    ///     "Hello world".to_string(),
    ///     "user123".to_string(),
    ///     1234567890
    /// );
    /// ```
    pub fn new(content: String, sender_id: String, timestamp: i64) -> Self {
        Self {
            content,
            sender_id,
            sender_name: None,
            timestamp,
            is_bot: false,
            attachments: Vec::new(),
            metadata: HashMap::new(),
        }
    }

    /// 设置发送者名称
    pub fn with_sender_name(mut self, name: String) -> Self {
        self.sender_name = Some(name);
        self
    }

    /// 设置为机器人消息
    pub fn with_is_bot(mut self, is_bot: bool) -> Self {
        self.is_bot = is_bot;
        self
    }

    /// 添加附件
    pub fn with_attachment(mut self, attachment: RefAttachment) -> Self {
        self.attachments.push(attachment);
        self
    }

    /// 添加元数据
    pub fn with_metadata(mut self, key: String, value: String) -> Self {
        self.metadata.insert(key, value);
        self
    }

    /// 获取人类可读的时间字符串
    pub fn get_formatted_time(&self) -> String {
        use chrono::{DateTime, Utc};
        let dt: DateTime<Utc> =
            DateTime::from_timestamp_millis(self.timestamp).unwrap_or_else(Utc::now);
        dt.format("%Y-%m-%d %H:%M:%S").to_string()
    }
}

/// 格式化引用索引条目为人类可读的字符串
///
/// # 参数
/// * `msg_idx` - 消息索引
/// * `entry` - 引用索引条目
///
/// # 返回值
/// 格式化的字符串
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::utils::ref_index::{format_ref_entry, RefIndexEntry};
///
/// let entry = RefIndexEntry::new(
///     "Hello".to_string(),
///     "user123".to_string(),
///     1234567890
/// );
///
/// let formatted = format_ref_entry("abc123", &entry);
/// assert!(formatted.contains("Hello"));
/// ```
pub fn format_ref_entry(msg_idx: &str, entry: &RefIndexEntry) -> String {
    let mut parts = Vec::new();

    // 发送者信息
    let sender = entry.sender_name.as_ref().unwrap_or(&entry.sender_id);
    parts.push(format!("[{}: {}]", sender, entry.get_formatted_time()));

    // 消息内容
    parts.push(entry.content.clone());

    // 附件信息
    if !entry.attachments.is_empty() {
        let attachment_names: Vec<String> = entry
            .attachments
            .iter()
            .filter_map(|a| a.filename.clone())
            .collect();

        if !attachment_names.is_empty() {
            parts.push(format!("[附件: {}]", attachment_names.join(", ")));
        }
    }

    format!("{} [ref: {}]", parts.join(" "), msg_idx)
}

/// 生成唯一的消息索引
///
/// # 返回值
/// 唯一的消息索引字符串
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::utils::ref_index::generate_msg_idx;
///
/// let idx1 = generate_msg_idx();
/// let idx2 = generate_msg_idx();
///
/// assert_ne!(idx1, idx2);
/// assert!(idx1.len() > 10);
/// ```
pub fn generate_msg_idx() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_else(|_| std::time::Duration::from_secs(0));

    let timestamp = now.as_nanos();
    let random: u32 = rand_u32();

    format!("{:016x}_{:08x}", timestamp, random)
}

/// 生成随机 u32 值
fn rand_u32() -> u32 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0)
        .wrapping_mul(2654435761) // Knuth's multiplicative hash
}

/// 引用索引存储（内存版）
///
/// 用于临时存储消息的引用索引，支持查询和遍历。
/// 注意：此结构在程序重启后会丢失数据，生产环境应使用持久化存储。
pub struct RefIndexStore {
    store: HashMap<String, RefIndexEntry>,
}

impl RefIndexStore {
    /// 创建新的引用索引存储
    pub fn new() -> Self {
        Self {
            store: HashMap::new(),
        }
    }

    /// 设置引用索引
    pub fn set(&mut self, msg_idx: String, entry: RefIndexEntry) {
        self.store.insert(msg_idx, entry);
    }

    /// 获取引用索引
    pub fn get(&self, msg_idx: &str) -> Option<&RefIndexEntry> {
        self.store.get(msg_idx)
    }

    /// 检查是否包含某个索引
    pub fn contains(&self, msg_idx: &str) -> bool {
        self.store.contains_key(msg_idx)
    }

    /// 移除引用索引
    pub fn remove(&mut self, msg_idx: &str) -> Option<RefIndexEntry> {
        self.store.remove(msg_idx)
    }

    /// 获取所有索引的键
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.store.keys()
    }

    /// 获取所有条目
    pub fn values(&self) -> impl Iterator<Item = &RefIndexEntry> {
        self.store.values()
    }

    /// 清空存储
    pub fn clear(&mut self) {
        self.store.clear();
    }

    /// 获取存储大小
    pub fn len(&self) -> usize {
        self.store.len()
    }

    /// 检查是否为空
    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }
}

impl Default for RefIndexStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_ref_indices_with_both() {
        let ext = "ref_idx=abc123-def456 msg_idx=789ghi";
        let indices = parse_ref_indices(ext);

        assert_eq!(indices.ref_msg_idx, Some("abc123-def456".to_string()));
        assert_eq!(indices.msg_idx, Some("789ghi".to_string()));
    }

    #[test]
    fn test_parse_ref_indices_with_only_ref() {
        let ext = "ref_idx=abc123";
        let indices = parse_ref_indices(ext);

        assert_eq!(indices.ref_msg_idx, Some("abc123".to_string()));
        assert_eq!(indices.msg_idx, None);
    }

    #[test]
    fn test_parse_ref_indices_with_only_msg() {
        let ext = "msg_idx=789ghi";
        let indices = parse_ref_indices(ext);

        assert_eq!(indices.ref_msg_idx, None);
        assert_eq!(indices.msg_idx, Some("789ghi".to_string()));
    }

    #[test]
    fn test_parse_ref_indices_empty() {
        let ext = "";
        let indices = parse_ref_indices(ext);

        assert_eq!(indices.ref_msg_idx, None);
        assert_eq!(indices.msg_idx, None);
    }

    #[test]
    fn test_parse_ref_indices_no_match() {
        let ext = "some random text without indices";
        let indices = parse_ref_indices(ext);

        assert_eq!(indices.ref_msg_idx, None);
        assert_eq!(indices.msg_idx, None);
    }

    #[test]
    fn test_ref_indices_to_string() {
        let indices = RefIndices::new(Some("ref-123".to_string()), Some("msg-456".to_string()));

        let result = indices.to_string();
        assert!(result.contains("ref_idx=ref-123"));
        assert!(result.contains("msg_idx=msg-456"));
    }

    #[test]
    fn test_ref_indices_has_ref() {
        let indices = RefIndices::new(Some("ref-123".to_string()), None);
        assert!(indices.has_ref());

        let indices = RefIndices::new(None, Some("msg-456".to_string()));
        assert!(!indices.has_ref());
    }

    #[test]
    fn test_ref_indices_has_msg_idx() {
        let indices = RefIndices::new(None, Some("msg-456".to_string()));
        assert!(indices.has_msg_idx());

        let indices = RefIndices::new(Some("ref-123".to_string()), None);
        assert!(!indices.has_msg_idx());
    }

    #[test]
    fn test_ref_index_entry_new() {
        let entry =
            RefIndexEntry::new("Hello world".to_string(), "user123".to_string(), 1234567890);

        assert_eq!(entry.content, "Hello world");
        assert_eq!(entry.sender_id, "user123");
        assert_eq!(entry.timestamp, 1234567890);
        assert!(!entry.is_bot);
        assert!(entry.attachments.is_empty());
    }

    #[test]
    fn test_ref_index_entry_with_sender_name() {
        let entry = RefIndexEntry::new("Hello".to_string(), "user123".to_string(), 1234567890)
            .with_sender_name("Alice".to_string());

        assert_eq!(entry.sender_name, Some("Alice".to_string()));
    }

    #[test]
    fn test_ref_index_entry_with_is_bot() {
        let entry = RefIndexEntry::new("Hello".to_string(), "bot123".to_string(), 1234567890)
            .with_is_bot(true);

        assert!(entry.is_bot);
    }

    #[test]
    fn test_ref_index_entry_with_attachment() {
        let attachment = RefAttachment {
            attachment_type: "image".to_string(),
            local_path: Some("/path/to/image.png".to_string()),
            filename: Some("image.png".to_string()),
            url: Some("http://example.com/image.png".to_string()),
            transcript: None,
            transcript_source: None,
        };

        let entry = RefIndexEntry::new(
            "Look at this".to_string(),
            "user123".to_string(),
            1234567890,
        )
        .with_attachment(attachment);

        assert_eq!(entry.attachments.len(), 1);
        assert_eq!(entry.attachments[0].filename, Some("image.png".to_string()));
    }

    #[test]
    fn test_format_ref_entry() {
        let entry =
            RefIndexEntry::new("Hello world".to_string(), "user123".to_string(), 1234567890);

        let formatted = format_ref_entry("abc123", &entry);
        assert!(formatted.contains("Hello world"));
        assert!(formatted.contains("abc123"));
        assert!(formatted.contains("user123"));
    }

    #[test]
    fn test_format_ref_entry_with_attachments() {
        let attachment = RefAttachment {
            attachment_type: "image".to_string(),
            local_path: None,
            filename: Some("image.png".to_string()),
            url: None,
            transcript: None,
            transcript_source: None,
        };

        let entry = RefIndexEntry::new("Check this".to_string(), "user123".to_string(), 1234567890)
            .with_attachment(attachment);

        let formatted = format_ref_entry("abc123", &entry);
        assert!(formatted.contains("Check this"));
        assert!(formatted.contains("image.png"));
    }

    #[test]
    fn test_generate_msg_idx() {
        let idx1 = generate_msg_idx();
        let idx2 = generate_msg_idx();

        assert!(!idx1.is_empty());
        assert!(!idx2.is_empty());
        assert_ne!(idx1, idx2);
        assert!(idx1.contains('_'));
    }

    #[test]
    fn test_ref_index_store_new() {
        let store = RefIndexStore::new();
        assert!(store.is_empty());
        assert_eq!(store.len(), 0);
    }

    #[test]
    fn test_ref_index_store_set_and_get() {
        let mut store = RefIndexStore::new();

        let entry = RefIndexEntry::new("Hello".to_string(), "user123".to_string(), 1234567890);

        store.set("msg-123".to_string(), entry);

        assert!(store.contains("msg-123"));
        assert!(store.get("msg-123").is_some());

        let retrieved = store.get("msg-123").unwrap();
        assert_eq!(retrieved.content, "Hello");
    }

    #[test]
    fn test_ref_index_store_remove() {
        let mut store = RefIndexStore::new();

        let entry = RefIndexEntry::new("Hello".to_string(), "user123".to_string(), 1234567890);

        store.set("msg-123".to_string(), entry);
        assert!(store.contains("msg-123"));

        let removed = store.remove("msg-123");
        assert!(removed.is_some());
        assert!(!store.contains("msg-123"));
    }

    #[test]
    fn test_ref_index_store_clear() {
        let mut store = RefIndexStore::new();

        let entry = RefIndexEntry::new("Hello".to_string(), "user123".to_string(), 1234567890);

        store.set("msg-123".to_string(), entry);
        assert_eq!(store.len(), 1);

        store.clear();
        assert!(store.is_empty());
        assert_eq!(store.len(), 0);
    }

    #[test]
    fn test_ref_index_store_iteration() {
        let mut store = RefIndexStore::new();

        store.set(
            "msg-1".to_string(),
            RefIndexEntry::new("Hello 1".to_string(), "user1".to_string(), 1000),
        );
        store.set(
            "msg-2".to_string(),
            RefIndexEntry::new("Hello 2".to_string(), "user2".to_string(), 2000),
        );

        assert_eq!(store.len(), 2);

        let mut count = 0;
        for _ in store.keys() {
            count += 1;
        }
        assert_eq!(count, 2);

        let mut count = 0;
        for _ in store.values() {
            count += 1;
        }
        assert_eq!(count, 2);
    }
}
