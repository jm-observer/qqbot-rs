//! OpenClaw QQBot 重试模块
//!
//! 提供灵活的重试机制，支持指数退避、最大重试次数、超时控制等功能。
//!
//! # 示例
//!
//! ```rust
//! use openclaw_qqbot::utils::retry::{retry_with_backoff, RetryConfig};
//! use openclaw_qqbot::utils::error::Result;
//!
//! #[tokio::main]
//! async fn example() -> Result<String> {
//!     let config = RetryConfig::default();
//!
//!     let result = retry_with_backoff(config, || async {
//!         // 可能失败的操作
//!         Ok("success".to_string())
//!     }).await?;
//!
//!     Ok(result)
//! }
//! ```

use crate::utils::error::{OpenClawError, Result};
use std::time::Duration;
use tokio::time::sleep;

/// 重试配置
///
/// 控制重试行为的各项参数。
#[derive(Debug, Clone)]
pub struct RetryConfig {
    /// 最大重试次数
    pub max_retries: u32,

    /// 初始延迟（毫秒）
    pub initial_delay_ms: u64,

    /// 最大延迟（毫秒）
    pub max_delay_ms: u64,

    /// 延迟乘数（指数退避）
    pub multiplier: f64,

    /// 随机因子（0.0 - 1.0，用于添加随机抖动）
    pub random_factor: f64,

    /// 是否启用指数退避
    pub exponential_backoff: bool,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            initial_delay_ms: 1000,
            max_delay_ms: 60000,
            multiplier: 2.0,
            random_factor: 0.1,
            exponential_backoff: true,
        }
    }
}

impl RetryConfig {
    /// 创建新的重试配置
    ///
    /// # 参数
    /// * `max_retries` - 最大重试次数
    /// * `initial_delay_ms` - 初始延迟（毫秒）
    ///
    /// # 示例
    /// ```rust
    /// use openclaw_qqbot::utils::retry::RetryConfig;
    ///
    /// let config = RetryConfig::new(5, 2000);
    /// assert_eq!(config.max_retries, 5);
    /// assert_eq!(config.initial_delay_ms, 2000);
    /// ```
    pub fn new(max_retries: u32, initial_delay_ms: u64) -> Self {
        Self {
            max_retries,
            initial_delay_ms,
            ..Default::default()
        }
    }

    /// 设置最大重试次数
    pub fn with_max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = max_retries;
        self
    }

    /// 设置初始延迟
    pub fn with_initial_delay_ms(mut self, delay_ms: u64) -> Self {
        self.initial_delay_ms = delay_ms;
        self
    }

    /// 设置最大延迟
    pub fn with_max_delay_ms(mut self, delay_ms: u64) -> Self {
        self.max_delay_ms = delay_ms;
        self
    }

    /// 设置延迟乘数
    pub fn with_multiplier(mut self, multiplier: f64) -> Self {
        self.multiplier = multiplier;
        self
    }

    /// 设置随机因子
    pub fn with_random_factor(mut self, factor: f64) -> Self {
        self.random_factor = factor;
        self
    }

    /// 设置是否启用指数退避
    pub fn with_exponential_backoff(mut self, enabled: bool) -> Self {
        self.exponential_backoff = enabled;
        self
    }

    /// 计算当前重试次数的延迟时间
    ///
    /// # 参数
    /// * `attempt` - 当前重试次数（从 0 开始）
    ///
    /// # 返回值
    /// 返回应该等待的时长
    fn calculate_delay(&self, attempt: u32) -> Duration {
        let base_delay = self.initial_delay_ms as f64;

        let delay = if self.exponential_backoff {
            // 指数退避：initial_delay * multiplier^attempt
            base_delay * self.multiplier.powi(attempt as i32)
        } else {
            // 固定延迟
            base_delay
        };

        // 添加随机抖动
        let random = if self.random_factor > 0.0 {
            let random_range = delay * self.random_factor;
            let jitter = random_range * rand_f64();
            delay + jitter
        } else {
            0.0
        };

        let final_delay = delay + random;

        // 限制最大延迟
        let capped_delay = final_delay.min(self.max_delay_ms as f64);

        Duration::from_millis(capped_delay as u64)
    }
}

/// 随机生成 0.0 - 1.0 之间的浮点数
fn rand_f64() -> f64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.subsec_nanos() % 10000) as f64 / 10000.0)
        .unwrap_or(0.5)
}

/// 带指数退避的重试函数
///
/// # 参数
/// * `config` - 重试配置
/// * `operation` - 要执行的操作（可能失败）
///
/// # 返回值
/// 操作成功时的结果，或所有重试失败后的错误
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::utils::retry::{retry_with_backoff, RetryConfig};
/// use openclaw_qqbot::utils::error::Result;
///
/// #[tokio::main]
/// async fn example() -> Result<String> {
///     let config = RetryConfig::default();
///
///     let result = retry_with_backoff(config, || async {
///         // 可能失败的操作
///         Ok("success".to_string())
///     }).await?;
///
///     Ok(result)
/// }
/// ```
pub async fn retry_with_backoff<O, F, Fut>(config: RetryConfig, mut operation: F) -> Result<O>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<O>>,
{
    let mut attempt = 0;
    let mut last_error: Option<OpenClawError> = None;

    loop {
        match operation().await {
            Ok(result) => return Ok(result),
            Err(e) => {
                last_error = Some(e);
                attempt += 1;

                if attempt > config.max_retries {
                    log::error!(
                        "All {} retries failed: {:?}",
                        config.max_retries,
                        last_error
                    );
                    return Err(last_error.unwrap());
                }

                let delay = config.calculate_delay(attempt - 1);
                log::warn!(
                    "Retry attempt {}/{} in {:?}: {:?}",
                    attempt,
                    config.max_retries,
                    delay,
                    last_error
                );

                sleep(delay).await;
            }
        }
    }
}

/// 带超时和重试的操作
///
/// # 参数
/// * `config` - 重试配置
/// * `timeout_ms` - 超时时间（毫秒）
/// * `operation` - 要执行的操作
///
/// # 返回值
/// 操作成功时的结果，或超时/重试失败后的错误
pub async fn retry_with_timeout<O, F, Fut>(
    config: RetryConfig,
    timeout_ms: u64,
    mut operation: F,
) -> Result<O>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<O>>,
{
    use tokio::time::Duration;

    let mut attempt = 0;
    let mut last_error: Option<OpenClawError> = None;
    let start_time = std::time::Instant::now();

    loop {
        // 检查总超时
        if start_time.elapsed().as_millis() as u64 >= timeout_ms {
            return Err(OpenClawError::Timeout(format!(
                "Operation timed out after {}ms (retries: {})",
                timeout_ms, attempt
            )));
        }

        match tokio::time::timeout(Duration::from_millis(timeout_ms), operation()).await {
            Ok(result) => match result {
                Ok(result) => return Ok(result),
                Err(e) => {
                    last_error = Some(e);
                    attempt += 1;

                    if attempt > config.max_retries {
                        return Err(last_error.unwrap());
                    }

                    let delay = config.calculate_delay(attempt - 1);
                    log::warn!(
                        "Retry attempt {}/{} in {:?}: {:?}",
                        attempt,
                        config.max_retries,
                        delay,
                        last_error
                    );

                    sleep(delay).await;
                }
            },
            Err(_) => {
                return Err(OpenClawError::Timeout(format!(
                    "Operation timed out after {}ms (retries: {})",
                    timeout_ms, attempt
                )));
            }
        }
    }
}

/// 指数退避延迟计算（不带随机因子）
///
/// # 参数
/// * `initial_delay_ms` - 初始延迟（毫秒）
/// * `multiplier` - 乘数
/// * `attempt` - 当前重试次数
///
/// # 返回值
/// 返回计算后的延迟时长（毫秒）
///
/// # 示例
/// ```rust
/// use openclaw_qqbot::utils::retry::calculate_exponential_delay;
///
/// let delay = calculate_exponential_delay(1000, 2.0, 0);
/// assert_eq!(delay, 1000);
///
/// let delay = calculate_exponential_delay(1000, 2.0, 1);
/// assert_eq!(delay, 2000);
///
/// let delay = calculate_exponential_delay(1000, 2.0, 2);
/// assert_eq!(delay, 4000);
/// ```
pub fn calculate_exponential_delay(initial_delay_ms: u64, multiplier: f64, attempt: u32) -> u64 {
    let delay = initial_delay_ms as f64 * multiplier.powi(attempt as i32);
    delay as u64
}

/// 简单的固定延迟重试
///
/// # 参数
/// * `max_retries` - 最大重试次数
/// * `delay_ms` - 每次重试的延迟（毫秒）
/// * `operation` - 要执行的操作
///
/// # 返回值
/// 操作成功时的结果，或所有重试失败后的错误
pub async fn retry_fixed<O, F, Fut>(max_retries: u32, delay_ms: u64, mut operation: F) -> Result<O>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<O>>,
{
    let mut attempt = 0;
    let mut last_error: Option<OpenClawError> = None;

    loop {
        match operation().await {
            Ok(result) => return Ok(result),
            Err(e) => {
                last_error = Some(e);
                attempt += 1;

                if attempt > max_retries {
                    return Err(last_error.unwrap());
                }

                log::warn!(
                    "Retry attempt {}/{} in {}ms",
                    attempt,
                    max_retries,
                    delay_ms
                );

                sleep(Duration::from_millis(delay_ms)).await;
            }
        }
    }
}

/// 重试结果统计
#[derive(Debug, Clone)]
pub struct RetryStats {
    /// 总尝试次数
    pub total_attempts: u32,

    /// 成功时的重试次数
    pub retries_before_success: u32,

    /// 最终是否成功
    pub succeeded: bool,

    /// 总耗时（毫秒）
    pub total_duration_ms: u64,
}

/// 带统计的重试函数
///
/// # 参数
/// * `config` - 重试配置
/// * `operation` - 要执行的操作
///
/// # 返回值
/// 包含操作结果和统计信息
pub async fn retry_with_stats<O, F, Fut>(
    config: RetryConfig,
    mut operation: F,
) -> (Result<O>, RetryStats)
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<O>>,
{
    let start = std::time::Instant::now();
    let mut attempt = 0;
    let mut last_error: Option<OpenClawError> = None;

    loop {
        match operation().await {
            Ok(result) => {
                let stats = RetryStats {
                    total_attempts: attempt + 1,
                    retries_before_success: attempt,
                    succeeded: true,
                    total_duration_ms: start.elapsed().as_millis() as u64,
                };
                return (Ok(result), stats);
            }
            Err(e) => {
                last_error = Some(e);
                attempt += 1;

                if attempt > config.max_retries {
                    let stats = RetryStats {
                        total_attempts: attempt,
                        retries_before_success: 0,
                        succeeded: false,
                        total_duration_ms: start.elapsed().as_millis() as u64,
                    };
                    return (Err(last_error.unwrap()), stats);
                }

                let delay = config.calculate_delay(attempt - 1);
                log::warn!(
                    "Retry attempt {}/{} in {:?}: {:?}",
                    attempt,
                    config.max_retries,
                    delay,
                    last_error
                );

                sleep(delay).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::error::OpenClawError;

    #[test]
    fn test_retry_config_default() {
        let config = RetryConfig::default();
        assert_eq!(config.max_retries, 3);
        assert_eq!(config.initial_delay_ms, 1000);
        assert_eq!(config.max_delay_ms, 60000);
        assert_eq!(config.multiplier, 2.0);
        assert!(config.exponential_backoff);
    }

    #[test]
    fn test_retry_config_builder() {
        let config = RetryConfig::default()
            .with_max_retries(5)
            .with_initial_delay_ms(2000)
            .with_multiplier(1.5);

        assert_eq!(config.max_retries, 5);
        assert_eq!(config.initial_delay_ms, 2000);
        assert_eq!(config.multiplier, 1.5);
    }

    #[test]
    fn test_calculate_exponential_delay() {
        assert_eq!(calculate_exponential_delay(1000, 2.0, 0), 1000);
        assert_eq!(calculate_exponential_delay(1000, 2.0, 1), 2000);
        assert_eq!(calculate_exponential_delay(1000, 2.0, 2), 4000);
        assert_eq!(calculate_exponential_delay(1000, 2.0, 3), 8000);
    }

    #[test]
    fn test_calculate_delay_with_max_cap() {
        let config = RetryConfig {
            max_retries: 10,
            initial_delay_ms: 1000,
            max_delay_ms: 10000,
            multiplier: 2.0,
            random_factor: 0.0,
            exponential_backoff: true,
        };

        // 第 0 次：1000ms
        assert_eq!(config.calculate_delay(0).as_millis(), 1000);

        // 第 3 次：8000ms
        assert_eq!(config.calculate_delay(3).as_millis(), 8000);

        // 第 4 次：16000ms，但被限制在 10000ms
        assert_eq!(config.calculate_delay(4).as_millis(), 10000);
    }

    #[test]
    fn test_calculate_delay_with_random() {
        let config = RetryConfig {
            max_retries: 3,
            initial_delay_ms: 1000,
            max_delay_ms: 60000,
            multiplier: 2.0,
            random_factor: 0.1,
            exponential_backoff: true,
        };

        // 应该接近 1000ms，但有随机波动
        let delay = config.calculate_delay(0).as_millis();
        assert!(delay >= 900 && delay <= 1100);
    }

    #[tokio::test]
    async fn test_retry_success_first_try() {
        let config = RetryConfig::default();
        let call_count = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let cc = call_count.clone();

        let result = retry_with_backoff(config, || {
            let cc = cc.clone();
            async move {
                cc.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok("success".to_string())
            }
        })
        .await;

        assert!(result.is_ok());
        assert_eq!(call_count.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn test_retry_with_failures() {
        let config = RetryConfig {
            max_retries: 3,
            initial_delay_ms: 100,
            max_delay_ms: 1000,
            multiplier: 1.0,
            random_factor: 0.0,
            exponential_backoff: false,
        };

        let call_count = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let cc = call_count.clone();

        let result = retry_with_backoff(config, || {
            let cc = cc.clone();
            async move {
                let count = cc.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                if count < 3 {
                    Err(OpenClawError::Other("temporary error".to_string()))
                } else {
                    Ok("success".to_string())
                }
            }
        })
        .await;

        assert!(result.is_ok());
        assert_eq!(call_count.load(std::sync::atomic::Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn test_retry_all_failures() {
        let config = RetryConfig {
            max_retries: 2,
            initial_delay_ms: 100,
            max_delay_ms: 1000,
            multiplier: 1.0,
            random_factor: 0.0,
            exponential_backoff: false,
        };

        let call_count = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let cc = call_count.clone();

        let result: Result<String> = retry_with_backoff(config, || {
            let cc = cc.clone();
            async move {
                cc.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Err(OpenClawError::Other("always fails".to_string()))
            }
        })
        .await;

        assert!(result.is_err());
        assert_eq!(call_count.load(std::sync::atomic::Ordering::SeqCst), 3); // 初始尝试 + 2 次重试
    }

    #[tokio::test]
    async fn test_retry_with_stats() {
        let config = RetryConfig {
            max_retries: 3,
            initial_delay_ms: 100,
            max_delay_ms: 1000,
            multiplier: 1.0,
            random_factor: 0.0,
            exponential_backoff: false,
        };

        let call_count = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let cc = call_count.clone();

        let (result, stats) = retry_with_stats(config, || {
            let cc = cc.clone();
            async move {
                let count = cc.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                if count < 2 {
                    Err(OpenClawError::Other("temporary error".to_string()))
                } else {
                    Ok("success".to_string())
                }
            }
        })
        .await;

        assert!(result.is_ok());
        assert_eq!(stats.total_attempts, 2);
        assert_eq!(stats.retries_before_success, 1);
        assert!(stats.succeeded);
        assert!(stats.total_duration_ms > 0);
    }

    #[tokio::test]
    async fn test_retry_fixed() {
        let call_count = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let cc = call_count.clone();

        let result = retry_fixed(2, 100, || {
            let cc = cc.clone();
            async move {
                let count = cc.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                if count < 2 {
                    Err(OpenClawError::Other("temporary error".to_string()))
                } else {
                    Ok("success".to_string())
                }
            }
        })
        .await;

        assert!(result.is_ok());
        assert_eq!(call_count.load(std::sync::atomic::Ordering::SeqCst), 2);
    }
}
