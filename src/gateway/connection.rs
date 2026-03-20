//! WebSocket 连接管理
//!
//! 此模块将在 Task 03 中完整实现。
//! 目前仅定义占位结构。

use super::{ConnectionState, GatewayConfig, GatewayConnection};
use crate::utils::error::Result;

/// 建立 WebSocket 连接
///
/// # 参数
/// * `config` - 网关配置
///
/// # 返回值
/// 连接成功返回 Ok，失败返回 Err
///
/// # 注意
/// 此功能将在 Task 03 中实现
pub async fn connect(_config: &GatewayConfig) -> Result<()> {
    Err(crate::utils::error::OpenClawError::NotInitialized(
        "WebSocket 连接功能尚未实现".to_string(),
    ))
}

/// 断开 WebSocket 连接
///
/// # 注意
/// 此功能将在 Task 03 中实现
pub async fn disconnect() {
    tracing::info!("WebSocket 断开功能尚未实现，请等待 Task 03");
}
