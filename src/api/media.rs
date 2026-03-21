//! QQBot 媒体文件上传模块
//!
//! 负责图片、语音、视频、文件等媒体文件的上传。
//!
//! # 模块功能
//!
//! - **C2C 媒体上传**: 上传媒体文件到私聊会话
//! - **群组媒体上传**: 上传媒体文件到群组会话
//! - 支持 URL 直传和本地文件 Base64 上传

use crate::events::types::{media_file_type, MediaType};
use crate::utils::error::{BotError, Result};
use log::{debug, info};
use serde::Deserialize;

/// 媒体上传结果
#[derive(Debug, Clone)]
pub struct MediaUploadResult {
    /// 文件 UUID
    pub file_uuid: String,
    /// 文件信息（用于后续发送富媒体消息）
    pub file_info: String,
    /// 文件缓存 TTL（秒）
    pub ttl: i64,
    /// 服务端返回的 ID
    pub id: Option<String>,
    /// 媒体类型
    pub media_type: MediaType,
}

/// 媒体上传 API 响应
#[derive(Debug, Deserialize)]
struct MediaUploadResponse {
    #[serde(default)]
    file_uuid: String,
    file_info: String,
    #[serde(default)]
    ttl: i64,
    #[serde(default)]
    id: Option<String>,
}

/// 媒体输入来源
enum MediaInput<'a> {
    /// 公开 URL，由 QQ 服务器直接下载
    Url(&'a str),
    /// Base64 编码的文件数据
    Base64(String),
}

/// 上传 C2C 媒体文件
///
/// # 参数
/// * `access_token` - 访问令牌
/// * `open_id` - 用户 OpenID
/// * `file_path` - 文件路径或 URL（以 http:// 或 https:// 开头则作为 URL 直传）
/// * `media_type` - 媒体类型
pub async fn upload_c2c_media(
    access_token: &str,
    open_id: &str,
    file_path: &str,
    media_type: MediaType,
) -> Result<MediaUploadResult> {
    let file_type = media_type_to_file_type(&media_type);
    let path = format!("/v2/users/{}/files", open_id);

    let input = if is_url(file_path) {
        MediaInput::Url(file_path)
    } else {
        let b64 = read_file_as_base64(file_path).await?;
        MediaInput::Base64(b64)
    };

    let file_name = if media_type == MediaType::File {
        std::path::Path::new(file_path)
            .file_name()
            .and_then(|n| n.to_str())
    } else {
        None
    };

    do_upload_media(access_token, &path, file_type, input, file_name, media_type).await
}

/// 上传群组媒体文件
///
/// # 参数
/// * `access_token` - 访问令牌
/// * `group_openid` - 群组 OpenID
/// * `file_path` - 文件路径或 URL（以 http:// 或 https:// 开头则作为 URL 直传）
/// * `media_type` - 媒体类型
pub async fn upload_group_media(
    access_token: &str,
    group_openid: &str,
    file_path: &str,
    media_type: MediaType,
) -> Result<MediaUploadResult> {
    let file_type = media_type_to_file_type(&media_type);
    let path = format!("/v2/groups/{}/files", group_openid);

    let input = if is_url(file_path) {
        MediaInput::Url(file_path)
    } else {
        let b64 = read_file_as_base64(file_path).await?;
        MediaInput::Base64(b64)
    };

    let file_name = if media_type == MediaType::File {
        std::path::Path::new(file_path)
            .file_name()
            .and_then(|n| n.to_str())
    } else {
        None
    };

    do_upload_media(access_token, &path, file_type, input, file_name, media_type).await
}

/// 核心上传实现
async fn do_upload_media(
    access_token: &str,
    path: &str,
    file_type: u32,
    input: MediaInput<'_>,
    file_name: Option<&str>,
    media_type: MediaType,
) -> Result<MediaUploadResult> {
    let mut body = serde_json::json!({
        "file_type": file_type,
        "srv_send_msg": false,
    });

    match input {
        MediaInput::Url(url) => {
            body["url"] = serde_json::Value::String(url.to_string());
        }
        MediaInput::Base64(data) => {
            body["file_data"] = serde_json::Value::String(data);
        }
    }

    // FILE 类型需要指定文件名
    if file_type == media_file_type::FILE {
        if let Some(name) = file_name {
            body["file_name"] = serde_json::Value::String(name.to_string());
        }
    }

    let timeout_ms = crate::api::FILE_UPLOAD_TIMEOUT;
    let client = crate::api::client::create_client(std::time::Duration::from_millis(timeout_ms))
        .map_err(|e| BotError::Media(e.to_string()))?;

    let url = format!("{}{}", crate::api::API_BASE, path);
    info!("[qqbot-api] >>> POST {} (timeout: {}ms)", url, timeout_ms);

    let response = client
        .post(&url)
        .header("Authorization", format!("QQBot {}", access_token))
        .header("Content-Type", "application/json")
        .header("User-Agent", crate::api::auth::get_user_agent())
        .json(&body)
        .send()
        .await
        .map_err(BotError::Http)?;

    if !response.status().is_success() {
        let status = response.status();
        let error_text = response.text().await.unwrap_or_default();
        return Err(BotError::Media(format!(
            "Upload failed HTTP {}: {}",
            status, error_text
        )));
    }

    let resp: MediaUploadResponse = response.json().await.map_err(BotError::Http)?;

    debug!(
        "[qqbot-api] <<< Upload success: file_uuid={}, ttl={}",
        resp.file_uuid, resp.ttl
    );

    Ok(MediaUploadResult {
        file_uuid: resp.file_uuid,
        file_info: resp.file_info,
        ttl: resp.ttl,
        id: resp.id,
        media_type,
    })
}

/// 判断路径是否为 URL
fn is_url(path: &str) -> bool {
    path.starts_with("http://") || path.starts_with("https://")
}

/// 读取本地文件并编码为 Base64
async fn read_file_as_base64(file_path: &str) -> Result<String> {
    use base64::{engine::general_purpose, Engine as _};

    let bytes = tokio::fs::read(file_path)
        .await
        .map_err(|e| BotError::Media(format!("Failed to read file '{}': {}", file_path, e)))?;

    Ok(general_purpose::STANDARD.encode(&bytes))
}

/// MediaType 转 QQ API file_type 整数
fn media_type_to_file_type(media_type: &MediaType) -> u32 {
    match media_type {
        MediaType::Image => media_file_type::IMAGE,
        MediaType::Video => media_file_type::VIDEO,
        MediaType::Voice => media_file_type::VOICE,
        MediaType::File => media_file_type::FILE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_url() {
        assert!(is_url("https://example.com/image.png"));
        assert!(is_url("http://example.com/image.png"));
        assert!(!is_url("/tmp/image.png"));
        assert!(!is_url("image.png"));
        assert!(!is_url("data:image/png;base64,..."));
    }

    #[test]
    fn test_media_type_to_file_type() {
        assert_eq!(media_type_to_file_type(&MediaType::Image), 1);
        assert_eq!(media_type_to_file_type(&MediaType::Video), 2);
        assert_eq!(media_type_to_file_type(&MediaType::Voice), 3);
        assert_eq!(media_type_to_file_type(&MediaType::File), 4);
    }

    #[test]
    fn test_media_upload_result_fields() {
        let result = MediaUploadResult {
            file_uuid: "uuid-123".to_string(),
            file_info: "file-info-abc".to_string(),
            ttl: 3600,
            id: Some("id-456".to_string()),
            media_type: MediaType::Image,
        };
        assert_eq!(result.file_uuid, "uuid-123");
        assert_eq!(result.file_info, "file-info-abc");
        assert_eq!(result.ttl, 3600);
        assert_eq!(result.id, Some("id-456".to_string()));
    }

    #[test]
    fn test_media_type_as_str() {
        assert_eq!(MediaType::Image.as_str(), "image");
        assert_eq!(MediaType::Voice.as_str(), "voice");
        assert_eq!(MediaType::Video.as_str(), "video");
        assert_eq!(MediaType::File.as_str(), "file");
    }
}
