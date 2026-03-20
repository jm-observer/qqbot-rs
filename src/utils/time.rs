//! OpenClaw QQBot 时间处理模块
//!
//! 提供统一的时间戳处理、格式化、解析等功能。
//!
//! # 示例
//!
//! ```rust
//! use openclaw_qqbot::utils::time::{now_millis, format_iso8601, parse_iso8601};
//!
//! // 获取当前时间戳（毫秒）
//! let now = now_millis();
//!
//! // 格式化时间为 ISO 8601
//! let formatted = format_iso8601(now);
//!
//! // 解析 ISO 8601 字符串
//! let parsed = parse_iso8601("2025-01-01T12:34:56.789Z").unwrap();
//! ```

use crate::utils::error::{OpenClawError, Result};
use chrono::{DateTime, LocalResult, NaiveDateTime, Utc};

/// 获取当前时间戳（毫秒）
///
/// # 返回值
/// 返回当前 Unix 时间戳的毫秒数
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::utils::time::now_millis;
///
/// let now = now_millis();
/// assert!(now > 0);
/// ```
pub fn now_millis() -> i64 {
    Utc::now().timestamp_millis()
}

/// 获取当前时间戳（微秒）
///
/// # 返回值
/// 返回当前 Unix 时间戳的微秒数
pub fn now_micros() -> i64 {
    Utc::now().timestamp_micros()
}

/// 获取当前时间戳（纳秒）
///
/// # 返回值
/// 返回当前 Unix 时间戳的纳秒数
pub fn now_nanos() -> i64 {
    Utc::now().timestamp_nanos_opt().unwrap_or(0)
}

/// 获取当前 DateTime<Utc>
///
/// # 返回值
/// 返回当前的 UTC 时间
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::utils::time::now_utc;
///
/// let now = now_utc();
/// assert!(now > chrono::UNIX_EPOCH.into());
/// ```
pub fn now_utc() -> DateTime<Utc> {
    Utc::now()
}

/// 格式化时间为 ISO 8601 字符串
///
/// # 参数
/// * `timestamp_ms` - 毫秒时间戳
///
/// # 返回值
/// 返回 ISO 8601 格式的字符串，如 "2025-01-01T12:34:56.789Z"
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::utils::time::{now_millis, format_iso8601};
///
/// let now = now_millis();
/// let formatted = format_iso8601(now);
/// assert!(formatted.contains("T"));
/// assert!(formatted.ends_with("Z"));
/// ```
pub fn format_iso8601(timestamp_ms: i64) -> String {
    let dt = DateTime::from_timestamp_millis(timestamp_ms).unwrap_or_else(|| Utc::now());
    dt.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// 格式化时间为 ISO 8601 字符串（带纳秒精度）
///
/// # 参数
/// * `timestamp_ns` - 纳秒时间戳
///
/// # 返回值
/// 返回 ISO 8601 格式的字符串，如 "2025-01-01T12:34:56.789012345Z"
pub fn format_iso8601_nanos(timestamp_ns: i64) -> String {
    let dt = DateTime::from_timestamp_nanos(timestamp_ns);
    dt.to_rfc3339_opts(chrono::SecondsFormat::Nanos, true)
}

/// 解析 ISO 8601 字符串为时间戳
///
/// # 参数
/// * `s` - ISO 8601 格式的时间字符串
///
/// # 返回值
/// 返回解析后的毫秒时间戳，如果解析失败返回错误
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::utils::time::parse_iso8601;
///
/// let result = parse_iso8601("2025-01-01T12:34:56.789Z");
/// assert!(result.is_ok());
/// ```
pub fn parse_iso8601(s: &str) -> Result<i64> {
    parse_iso8601_to_datetime(s).map(|dt| dt.timestamp_millis())
}

/// 解析 ISO 8601 字符串为 DateTime<Utc>
///
/// # 参数
/// * `s` - ISO 8601 格式的时间字符串
///
/// # 返回值
/// 返回解析后的 DateTime<Utc>
pub fn parse_iso8601_to_datetime(s: &str) -> Result<DateTime<Utc>> {
    // 尝试多种格式
    let formats = [
        "%Y-%m-%dT%H:%M:%S%.fZ",
        "%Y-%m-%dT%H:%M:%SZ",
        "%Y-%m-%dT%H:%M:%S%.f%:z",
        "%Y-%m-%dT%H:%M:%S%:z",
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S",
    ];

    for fmt in &formats {
        if let Ok(dt) = NaiveDateTime::parse_from_str(s, fmt) {
            return Ok(DateTime::<Utc>::from_naive_utc_and_offset(dt, Utc));
        }
    }

    // 尝试 RFC 3339 解析
    match DateTime::parse_from_rfc3339(s) {
        Ok(dt) => Ok(dt.with_timezone(&Utc)),
        Err(e) => Err(OpenClawError::Time(format!(
            "Failed to parse timestamp '{}': {}",
            s, e
        ))),
    }
}

/// 将 i64 毫秒时间戳转换为 DateTime<Utc>
///
/// # 参数
/// * `timestamp_ms` - 毫秒时间戳
///
/// # 返回值
/// 返回对应的 DateTime<Utc>
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::utils::time::{timestamp_millis_to_datetime, now_millis};
///
/// let now = now_millis();
/// let dt = timestamp_millis_to_datetime(now);
/// assert_eq!(dt.timestamp_millis(), now);
/// ```
pub fn timestamp_millis_to_datetime(timestamp_ms: i64) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(timestamp_ms).unwrap_or_else(Utc::now)
}

/// 计算时间差（毫秒）
///
/// # 参数
/// * `start` - 起始时间戳（毫秒）
/// * `end` - 结束时间戳（毫秒）
///
/// # 返回值
/// 返回时间差（毫秒）
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::utils::time::time_diff_millis;
///
/// let start = 1000;
/// let end = 1500;
/// assert_eq!(time_diff_millis(start, end), 500);
/// ```
pub fn time_diff_millis(start: i64, end: i64) -> i64 {
    end - start
}

/// 计算时间差（秒）
///
/// # 参数
/// * `start` - 起始时间戳（毫秒）
/// * `end` - 结束时间戳（毫秒）
///
/// # 返回值
/// 返回时间差（秒）
pub fn time_diff_seconds(start: i64, end: i64) -> i64 {
    (end - start) / 1000
}

/// 检查时间戳是否在指定时间范围内
///
/// # 参数
/// * `timestamp` - 要检查的时间戳（毫秒）
/// * `duration_ms` - 允许的时长（毫秒）
///
/// # 返回值
/// 如果时间戳在从现在开始往前 `duration_ms` 范围内返回 true
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::utils::time::{is_within_duration, now_millis};
///
/// let now = now_millis();
/// assert!(is_within_duration(now, 60000)); // 1 分钟内
/// ```
pub fn is_within_duration(timestamp: i64, duration_ms: i64) -> bool {
    let now = now_millis();
    let age = now - timestamp;
    age <= duration_ms && age >= 0
}

/// 获取人类可读的时间字符串
///
/// # 参数
/// * `timestamp_ms` - 毫秒时间戳
///
/// # 返回值
/// 返回人类可读的日期时间字符串
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::utils::time::{now_millis, format_pretty};
///
/// let now = now_millis();
/// let pretty = format_pretty(now);
/// assert!(!pretty.is_empty());
/// ```
pub fn format_pretty(timestamp_ms: i64) -> String {
    let dt = timestamp_millis_to_datetime(timestamp_ms);
    dt.format("%Y-%m-%d %H:%M:%S").to_string()
}

/// 格式化相对时间
///
/// # 参数
/// * `timestamp_ms` - 毫秒时间戳
///
/// # 返回值
/// 返回相对时间的字符串描述，如 "5 分钟前"、"2 小时前"
pub fn format_relative(timestamp_ms: i64) -> String {
    let now = now_millis();
    let diff = now - timestamp_ms;

    if diff < 60_000 {
        "刚刚".to_string()
    } else if diff < 3600_000 {
        let minutes = diff / 60_000;
        format!("{}分钟前", minutes)
    } else if diff < 86400_000 {
        let hours = diff / 3600_000;
        format!("{}小时前", hours)
    } else if diff < 604800_000 {
        let days = diff / 86400_000;
        format!("{}天前", days)
    } else {
        format_pretty(timestamp_ms)
    }
}

/// 生成唯一的时间戳 ID
///
/// # 返回值
/// 返回基于当前时间的唯一 ID 字符串
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::utils::time::generate_timestamp_id;
///
/// let id1 = generate_timestamp_id();
/// let id2 = generate_timestamp_id();
/// assert_ne!(id1, id2);
/// ```
pub fn generate_timestamp_id() -> String {
    let now = now_millis();
    let rand = rand_u16();
    format!("{}_{:04x}", now, rand)
}

/// 生成随机 u16 值（用于时间戳 ID）
fn rand_u16() -> u16 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.subsec_nanos() % 65536) as u16)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Datelike, Timelike};

    #[test]
    fn test_now_millis() {
        let now = now_millis();
        assert!(now > 0);
        assert!(now < i64::MAX);
    }

    #[test]
    fn test_now_utc() {
        let now = now_utc();
        let epoch = DateTime::<Utc>::from_timestamp(0, 0).unwrap();
        assert!(now > epoch);
    }

    #[test]
    fn test_format_iso8601() {
        let now = now_millis();
        let formatted = format_iso8601(now);

        assert!(formatted.contains("T"));
        assert!(formatted.ends_with("Z") || formatted.contains("+"));
        assert!(formatted.len() >= 20);
    }

    #[test]
    fn test_parse_iso8601() {
        let test_cases = vec![
            "2025-01-01T12:34:56.789Z",
            "2025-01-01T12:34:56Z",
            "2025-01-01T12:34:56.789+08:00",
            "2025-01-01T12:34:56+08:00",
        ];

        for s in test_cases {
            let result = parse_iso8601(s);
            assert!(result.is_ok(), "Failed to parse: {}", s);
            let timestamp = result.unwrap();
            assert!(timestamp > 0);
        }
    }

    #[test]
    fn test_parse_iso8601_to_datetime() {
        let s = "2025-01-01T12:34:56.789Z";
        let result = parse_iso8601_to_datetime(s);
        assert!(result.is_ok());
        let dt = result.unwrap();
        assert_eq!(dt.year(), 2025);
        assert_eq!(dt.month(), 1);
        assert_eq!(dt.day(), 1);
        assert_eq!(dt.hour(), 12);
        assert_eq!(dt.minute(), 34);
        assert_eq!(dt.second(), 56);
    }

    #[test]
    fn test_timestamp_conversion() {
        let timestamp = 1704067200000; // 2024-01-01 00:00:00 UTC
        let dt = timestamp_millis_to_datetime(timestamp);

        assert_eq!(dt.timestamp_millis(), timestamp);
        assert_eq!(dt.year(), 2024);
        assert_eq!(dt.month(), 1);
        assert_eq!(dt.day(), 1);
    }

    #[test]
    fn test_time_diff() {
        let start = 1000;
        let end = 1500;

        assert_eq!(time_diff_millis(start, end), 500);
        assert_eq!(time_diff_seconds(start, end), 0); // 不足 1 秒

        let start = 1000;
        let end = 3500;
        assert_eq!(time_diff_seconds(start, end), 2);
    }

    #[test]
    fn test_is_within_duration() {
        let now = now_millis();

        // 当前时间肯定在 1 分钟内
        assert!(is_within_duration(now, 60000));

        // 1 秒前的时间也在 1 分钟内
        assert!(is_within_duration(now - 1000, 60000));

        // 2 小时前的时间不在 1 分钟内
        assert!(!is_within_duration(now - 7200000, 60000));
    }

    #[test]
    fn test_format_pretty() {
        let now = now_millis();
        let pretty = format_pretty(now);

        // 格式应为 "YYYY-MM-DD HH:MM:SS"
        assert_eq!(pretty.len(), 19);
        assert!(pretty.contains('-'));
        assert!(pretty.contains(':'));
    }

    #[test]
    fn test_format_relative() {
        let now = now_millis();

        // 刚刚
        assert_eq!(format_relative(now), "刚刚");

        // 5 分钟前
        let five_min_ago = now - 300_000;
        let rel = format_relative(five_min_ago);
        assert!(rel.contains("分钟"));

        // 2 小时前
        let two_hours_ago = now - 7200_000;
        let rel = format_relative(two_hours_ago);
        assert!(rel.contains("小时"));

        // 3 天前
        let three_days_ago = now - 259200_000;
        let rel = format_relative(three_days_ago);
        assert!(rel.contains("天"));
    }

    #[test]
    fn test_format_iso8601_nanos() {
        let now = now_nanos();
        let formatted = format_iso8601_nanos(now);

        assert!(formatted.contains("T"));
        assert!(formatted.len() >= 29); // 纳秒精度会更长
    }

    #[test]
    fn test_generate_timestamp_id() {
        let id1 = generate_timestamp_id();
        let id2 = generate_timestamp_id();

        assert!(!id1.is_empty());
        assert!(id1.contains('_'));
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_error_on_invalid_timestamp() {
        let result = parse_iso8601("not-a-timestamp");
        assert!(result.is_err());
    }
}
