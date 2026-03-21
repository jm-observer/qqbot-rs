//! OpenClaw QQBot 配置类型定义
//!
//! 包含所有配置相关的类型定义。
//!
//! # 注意
//!
//! 完整功能将在后续任务中实现。

use serde::{Deserialize, Serialize};

/// 机器人配置
///
/// 包含 QQ Bot 运行所需的所有配置项。
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BotConfig {
    /// 应用 ID
    #[serde(rename = "appId")]
    pub app_id: String,

    /// 客户端密钥
    #[serde(rename = "clientSecret")]
    pub client_secret: String,

    /// 是否支持 Markdown 消息
    #[serde(rename = "markdownSupport", default)]
    pub markdown_support: bool,

    /// 系统提示词（可选）
    #[serde(default)]
    pub system_prompt: Option<String>,

    /// 允许访问的用户 ID 列表
    /// 如果为空，则允许所有用户
    #[serde(rename = "allowFrom", default)]
    pub allow_from: Vec<String>,

    /// 音频格式策略
    #[serde(rename = "audioFormatPolicy", default)]
    pub audio_format_policy: AudioFormatPolicy,

    /// 图床服务器基础 URL（可选）
    #[serde(rename = "imageServerBaseUrl", default)]
    pub image_server_base_url: Option<String>,
}

/// 音频格式策略
///
/// 控制音频文件的处理和上传方式。
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AudioFormatPolicy {
    /// STT 直接支持的格式列表
    #[serde(rename = "sttDirectFormats", default)]
    pub stt_direct_formats: Vec<String>,

    /// 直接上传的格式列表
    #[serde(rename = "uploadDirectFormats", default)]
    pub upload_direct_formats: Vec<String>,

    /// 是否启用转码
    #[serde(rename = "transcodeEnabled", default = "default_true")]
    pub transcode_enabled: bool,
}

impl Default for AudioFormatPolicy {
    fn default() -> Self {
        Self {
            stt_direct_formats: vec!["wav".to_string(), "mp3".to_string()],
            upload_direct_formats: vec!["silk".to_string(), "wav".to_string()],
            transcode_enabled: true,
        }
    }
}

/// 默认返回 true
fn default_true() -> bool {
    true
}

impl Default for BotConfig {
    fn default() -> Self {
        Self {
            app_id: String::new(),
            client_secret: String::new(),
            markdown_support: false,
            system_prompt: None,
            allow_from: Vec::new(),
            audio_format_policy: AudioFormatPolicy::default(),
            image_server_base_url: None,
        }
    }
}

impl BotConfig {
    /// 检查配置是否有效
    ///
    /// # 返回值
    /// 如果 app_id 和 client_secret 都非空，返回 true
    pub fn is_valid(&self) -> bool {
        !self.app_id.is_empty() && !self.client_secret.is_empty()
    }

    /// 检查是否允许特定用户
    ///
    /// # 参数
    /// * `user_id` - 用户 ID
    ///
    /// # 返回值
    /// 如果 allow_from 为空（允许所有）或包含该用户，返回 true
    pub fn is_user_allowed(&self, user_id: &str) -> bool {
        self.allow_from.is_empty()
            || self
                .allow_from
                .iter()
                .any(|uid| uid.to_uppercase() == user_id.to_uppercase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bot_config_default() {
        let config = BotConfig::default();

        assert!(config.app_id.is_empty());
        assert!(config.client_secret.is_empty());
        assert!(!config.markdown_support);
        assert!(config.system_prompt.is_none());
        assert!(config.allow_from.is_empty());
        assert!(config.audio_format_policy.transcode_enabled);
    }

    #[test]
    fn test_bot_config_is_valid() {
        // 无效配置
        let config = BotConfig::default();
        assert!(!config.is_valid());

        // 有效配置
        let config = BotConfig {
            app_id: "123456".to_string(),
            client_secret: "secret".to_string(),
            ..Default::default()
        };
        assert!(config.is_valid());
    }

    #[test]
    fn test_bot_config_is_user_allowed_empty_list() {
        let config = BotConfig::default();

        // 空列表表示允许所有
        assert!(config.is_user_allowed("user123"));
        assert!(config.is_user_allowed("anyone"));
    }

    #[test]
    fn test_bot_config_is_user_allowed_with_list() {
        let config = BotConfig {
            app_id: "123".to_string(),
            client_secret: "secret".to_string(),
            allow_from: vec!["user1".to_string(), "user2".to_string()],
            ..Default::default()
        };

        assert!(config.is_user_allowed("user1"));
        assert!(config.is_user_allowed("user2"));
        assert!(!config.is_user_allowed("user3"));
    }

    #[test]
    fn test_bot_config_case_insensitive() {
        let config = BotConfig {
            app_id: "123".to_string(),
            client_secret: "secret".to_string(),
            allow_from: vec!["ADMIN".to_string()],
            ..Default::default()
        };

        // 不区分大小写
        assert!(config.is_user_allowed("admin"));
        assert!(config.is_user_allowed("Admin"));
        assert!(config.is_user_allowed("ADMIN"));
    }

    #[test]
    fn test_audio_format_policy_default() {
        let policy = AudioFormatPolicy::default();

        assert!(policy.stt_direct_formats.contains(&"wav".to_string()));
        assert!(policy.stt_direct_formats.contains(&"mp3".to_string()));
        assert!(policy.upload_direct_formats.contains(&"silk".to_string()));
        assert!(policy.upload_direct_formats.contains(&"wav".to_string()));
        assert!(policy.transcode_enabled);
    }

    #[test]
    fn test_bot_config_json_deserialization() {
        let json = r#"{
            "appId": "123456",
            "clientSecret": "secret789",
            "markdownSupport": true,
            "allowFrom": ["user1", "user2"],
            "audioFormatPolicy": {
                "sttDirectFormats": ["wav"],
                "uploadDirectFormats": ["silk", "wav"],
                "transcodeEnabled": true
            }
        }"#;

        let config: BotConfig = serde_json::from_str(json).unwrap();

        assert_eq!(config.app_id, "123456");
        assert_eq!(config.client_secret, "secret789");
        assert!(config.markdown_support);
        assert_eq!(config.allow_from.len(), 2);
        assert!(config.is_valid());
        assert_eq!(config.audio_format_policy.stt_direct_formats, vec!["wav"]);
        assert_eq!(config.audio_format_policy.upload_direct_formats, vec!["silk", "wav"]);
    }

    #[test]
    fn test_bot_config_json_serialization() {
        let config = BotConfig {
            app_id: "123".to_string(),
            client_secret: "secret".to_string(),
            markdown_support: true,
            ..Default::default()
        };

        let json = serde_json::to_string(&config).unwrap();

        assert!(json.contains("appId"));
        assert!(json.contains("clientSecret"));
        assert!(json.contains("true"));
    }
}
