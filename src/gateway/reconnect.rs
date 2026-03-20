//! OpenClaw QQBot 重连策略模块
//!
//! 负责 WebSocket 连接断开后的自动重连逻辑。
//!
//! # 模块功能
//!
//! - **重连策略**: 实现指数退避重连算法
//! - **错误码处理**: 根据不同错误码采取不同重连策略
//! - **重连状态管理**: 跟踪重连次数和状态
//!
//! # 注意
//!
//! 完整功能将在 Task 03 中实现。
//! 此模块提供接口定义和基本框架。

use crate::utils::error::{OpenClawError, Result};

/// 重连延迟配置（指数退避）
pub const RECONNECT_DELAYS: &[u64] = &[
    1000,  // 1 秒
    2000,  // 2 秒
    5000,  // 5 秒
    10000, // 10 秒
    30000, // 30 秒
    60000, // 60 秒
];

/// 快速断开阈值（毫秒）
pub const QUICK_DISCONNECT_THRESHOLD: u64 = 5000;

/// 最大重连次数
pub const MAX_RECONNECT_ATTEMPTS: u32 = 100;

/// 计算重连延迟
///
/// # 参数
/// * `attempt` - 当前重试次数
///
/// # 返回值
/// 返回应该等待的时长（毫秒）
pub fn get_reconnect_delay(attempt: u32) -> u64 {
    let idx = (attempt as usize).min(RECONNECT_DELAYS.len() - 1);
    RECONNECT_DELAYS[idx]
}

/// 判断是否为快速断开
///
/// # 参数
/// * `last_connect_time` - 上次连接成功的时间（毫秒）
///
/// # 返回值
/// 如果连接在 QUICK_DISCONNECT_THRESHOLD 内断开，返回 true
pub fn is_quick_disconnect(last_connect_time: u64) -> bool {
    use crate::utils::time::now_millis;
    let now = now_millis() as u64;
    now - last_connect_time < QUICK_DISCONNECT_THRESHOLD
}

/// 错误码对应的处理策略
pub fn handle_disconnect_code(code: u16) -> ReconnectStrategy {
    match code {
        // Token 无效，需要刷新 token
        4004 => ReconnectStrategy::RefreshToken,

        // 会话失效，需要重新 identify
        4006 | 4007 | 4009 => ReconnectStrategy::ReIdentify,

        // 限流断开
        4008 => ReconnectStrategy::WaitThenReconnect(60000),

        // 内部错误，需要重新 identify
        4900..=4913 => ReconnectStrategy::ReIdentify,

        // 机器人已下架/封禁，不重连
        4914 | 4915 => ReconnectStrategy::Abort,

        // 其他错误，正常重连
        _ => ReconnectStrategy::Normal,
    }
}

/// 重连策略
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReconnectStrategy {
    /// 正常重连
    Normal,

    /// 刷新 token 后重连
    RefreshToken,

    /// 重新 identify
    ReIdentify,

    /// 等待指定时间后重连
    WaitThenReconnect(u64),

    /// 放弃重连
    Abort,
}

/// 重连状态
#[derive(Debug, Clone)]
pub struct ReconnectState {
    /// 当前重试次数
    pub attempt: u32,

    /// 最后连接时间（毫秒）
    pub last_connect_time: u64,

    /// 快速断开计数
    pub quick_disconnect_count: u32,

    /// 是否需要刷新 token
    pub should_refresh_token: bool,

    /// 是否需要重新 identify
    pub should_reidentify: bool,
}

impl Default for ReconnectState {
    fn default() -> Self {
        Self {
            attempt: 0,
            last_connect_time: 0,
            quick_disconnect_count: 0,
            should_refresh_token: false,
            should_reidentify: false,
        }
    }
}

impl ReconnectState {
    /// 创建新的重连状态
    pub fn new() -> Self {
        Self::default()
    }

    /// 重置重连状态
    pub fn reset(&mut self) {
        self.attempt = 0;
        self.quick_disconnect_count = 0;
        self.should_refresh_token = false;
        self.should_reidentify = false;
    }

    /// 记录一次重连尝试
    pub fn record_attempt(&mut self) {
        self.attempt += 1;
    }

    /// 检查是否达到最大重试次数
    pub fn is_max_attempts_reached(&self) -> bool {
        self.attempt >= MAX_RECONNECT_ATTEMPTS
    }

    /// 记录断开
    pub fn record_disconnect(&mut self, last_connect_time: u64) {
        if is_quick_disconnect(last_connect_time) {
            self.quick_disconnect_count += 1;
        } else {
            self.quick_disconnect_count = 0;
        }
    }
}

/// 重连控制器
pub struct ReconnectController {
    state: ReconnectState,
}

impl ReconnectController {
    /// 创建新的重连控制器
    pub fn new() -> Self {
        Self {
            state: ReconnectState::default(),
        }
    }

    /// 获取当前状态
    pub fn state(&self) -> &ReconnectState {
        &self.state
    }

    /// 处理断开连接
    ///
    /// # 参数
    /// * `code` - 断开原因代码
    /// * `last_connect_time` - 上次连接成功的时间
    ///
    /// # 返回值
    /// 重连策略
    pub fn handle_disconnect(&mut self, code: u16, last_connect_time: u64) -> ReconnectStrategy {
        self.state.record_disconnect(last_connect_time);
        let strategy = handle_disconnect_code(code);

        match strategy {
            ReconnectStrategy::RefreshToken => {
                self.state.should_refresh_token = true;
            }
            ReconnectStrategy::ReIdentify => {
                self.state.should_reidentify = true;
            }
            _ => {}
        }

        strategy
    }

    /// 记录重连成功
    pub fn record_success(&mut self) {
        self.state.reset();
    }

    /// 获取下一次重连延迟
    pub fn get_next_delay(&self) -> u64 {
        get_reconnect_delay(self.state.attempt)
    }
}

impl Default for ReconnectController {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_reconnect_delay() {
        assert_eq!(get_reconnect_delay(0), 1000);
        assert_eq!(get_reconnect_delay(1), 2000);
        assert_eq!(get_reconnect_delay(2), 5000);
        assert_eq!(get_reconnect_delay(100), 60000); // 超过数组长度，返回最大值
    }

    #[test]
    fn test_handle_disconnect_code() {
        match handle_disconnect_code(4004) {
            ReconnectStrategy::RefreshToken => assert!(true),
            _ => panic!("Expected RefreshToken strategy"),
        }

        match handle_disconnect_code(4914) {
            ReconnectStrategy::Abort => assert!(true),
            _ => panic!("Expected Abort strategy"),
        }

        match handle_disconnect_code(4008) {
            ReconnectStrategy::WaitThenReconnect(60000) => assert!(true),
            _ => panic!("Expected WaitThenReconnect strategy"),
        }
    }

    #[test]
    fn test_reconnect_state_default() {
        let state = ReconnectState::default();
        assert_eq!(state.attempt, 0);
        assert_eq!(state.quick_disconnect_count, 0);
        assert!(!state.should_refresh_token);
        assert!(!state.should_reidentify);
    }

    #[test]
    fn test_reconnect_state_record_attempt() {
        let mut state = ReconnectState::default();
        state.record_attempt();
        assert_eq!(state.attempt, 1);

        state.record_attempt();
        assert_eq!(state.attempt, 2);
    }

    #[test]
    fn test_reconnect_state_is_max_attempts_reached() {
        let mut state = ReconnectState::default();

        // 未达到最大值
        assert!(!state.is_max_attempts_reached());

        // 达到最大值
        state.attempt = MAX_RECONNECT_ATTEMPTS;
        assert!(state.is_max_attempts_reached());

        // 超过最大值
        state.attempt = MAX_RECONNECT_ATTEMPTS + 1;
        assert!(state.is_max_attempts_reached());
    }

    #[test]
    fn test_reconnect_state_reset() {
        let mut state = ReconnectState {
            attempt: 5,
            last_connect_time: 12345,
            quick_disconnect_count: 3,
            should_refresh_token: true,
            should_reidentify: true,
        };

        state.reset();

        assert_eq!(state.attempt, 0);
        assert_eq!(state.quick_disconnect_count, 0);
        assert!(!state.should_refresh_token);
        assert!(!state.should_reidentify);
    }

    #[test]
    fn test_reconnect_controller() {
        let mut controller = ReconnectController::new();

        // 初始状态
        assert_eq!(controller.state().attempt, 0);
        assert_eq!(controller.get_next_delay(), 1000);

        // 处理断开
        let strategy = controller.handle_disconnect(4004, 100000);
        assert_eq!(strategy, ReconnectStrategy::RefreshToken);
        assert!(controller.state().should_refresh_token);

        // 记录成功
        controller.record_success();
        assert_eq!(controller.state().attempt, 0);
    }
}
