# Task 01: 项目初始化与基础架构

## 任务概述

建立 Rust 项目的根基，包括 Cargo 项目结构、核心依赖配置、日志和错误处理框架。这是后续所有任务的基础。

---

## 任务目标

### 1. 项目结构搭建
- 创建标准的 Rust 项目结构
- 配置 `Cargo.toml` 依赖
- 建立模块划分

### 2. 依赖配置
| 依赖 | 版本 | 用途 |
|------|------|------|
| `tokio` | 1.x | 异步运行时 |
| `tokio-tungstenite` | 0.20+ | WebSocket 客户端 |
| `reqwest` | 0.11+ | HTTP 客户端 |
| `serde` | 1.0+ | 序列化/反序列化 |
| `serde_json` | 1.0+ | JSON 处理 |
| `tracing` | 0.1+ | 结构化日志 |
| `tracing-subscriber` | 0.3+ | 日志输出 |
| `thiserror` | 1.0+ | 错误类型定义 |
| `anyhow` | 1.0+ | 灵活错误处理 |
| `url` | 2.x | URL 处理 |
| `bytes` | 1.x | 字节缓冲 |

### 3. 日志框架
- 配置 `tracing` 日志系统
- 设置日志级别（DEBUG/INFO/WARN/ERROR）
- 实现结构化日志输出

### 4. 错误处理框架
- 定义核心错误类型
- 实现错误转换（`From` trait）
- 统一错误处理策略

---

## 实现方式

### 1. 项目初始化

```bash
# 创建库项目（不是 binary，因为最终要嵌入到更大的系统中）
cargo new openclaw-qqbot-rs --lib

# 进入项目目录
cd openclaw-qqbot-rs
```

### 2. Cargo.toml 配置

```toml
[package]
name = "openclaw-qqbot"
version = "0.1.0"
edition = "2021"
description = "QQ Bot plugin for OpenClaw, written in Rust"
license = "MIT"

[dependencies]
# 异步运行时
tokio = { version = "1.35", features = ["full", "macros", "rt-multi-thread"] }

# WebSocket
tokio-tungstenite = "0.21"
tungstenite = "0.21"

# HTTP 客户端
reqwest = { version = "0.11", features = ["json", "rustls-tls"] }

# 序列化
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"

# 日志
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter", "fmt"] }

# 错误处理
thiserror = "1.0"
anyhow = "1.0"

# 工具
url = "2.5"
bytes = "1.5"
chrono = { version = "0.4", features = ["serde"] }

[dev-dependencies]
tokio-test = "0.4"
mockito = "1.2"
```

### 3. 模块结构

```
src/
├── lib.rs                  # 库入口
├── main.rs                 # 二进制入口（用于独立测试）
├── gateway/                # WebSocket 网关（预留）
│   └── mod.rs
├── api/                    # REST API（预留）
│   └── mod.rs
├── events/                 # 事件处理（预留）
│   └── mod.rs
├── utils/                  # 工具模块
│   ├── mod.rs
│   ├── logger.rs           # 日志初始化
│   └── error.rs            # 错误定义
└── config/                 # 配置（预留）
    └── mod.rs
```

### 4. 日志模块实现 (src/utils/logger.rs)

```rust
use tracing_subscriber::{fmt, EnvFilter};

/// 初始化日志系统
/// 
/// # 参数
/// * `env_filter` - 日志过滤规则，如 "openclaw=debug,hyper=info"
/// 
/// # 示例
/// ```rust
/// init_logger("openclaw=debug");
/// ```
pub fn init_logger(env_filter: &str) {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::from_default_env()
                .add_directive(env_filter.parse().expect("Invalid filter directive"))
        )
        .with_target(true)
        .with_thread_ids(true)
        .init();
}

/// 设置日志级别（用于测试）
pub fn set_log_level(level: tracing::Level) {
    let filter = EnvFilter::new(format!("openclaw={}", level));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .init();
}
```

### 5. 错误处理模块 (src/utils/error.rs)

```rust
use thiserror::Error;

/// 核心错误类型
#[derive(Error, Debug)]
pub enum OpenClawError {
    /// WebSocket 连接错误
    #[error("WebSocket error: {0}")]
    WebSocket(#[from] tokio_tungstenite::tungstenite::Error),
    
    /// HTTP 请求错误
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    
    /// JSON 序列化/反序列化错误
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    
    /// 配置错误
    #[error("Configuration error: {0}")]
    Config(String),
    
    /// 会话错误
    #[error("Session error: {0}")]
    Session(String),
    
    /// 未初始化的错误
    #[error("Not initialized: {0}")]
    NotInitialized(String),
    
    /// 其他错误
    #[error("Other error: {0}")]
    Other(String),
}

/// 便捷结果类型
pub type Result<T> = std::result::Result<T, OpenClawError>;
```

### 6. 库入口 (src/lib.rs)

```rust
//! OpenClaw QQBot Rust 实现
//! 
//! # 示例
//! ```rust
//! use openclaw_qqbot::utils::{init_logger, error::Result};
//! 
//! fn main() -> Result<()> {
//!     init_logger("openclaw=debug");
//!     tracing::info!("OpenClaw QQBot started");
//!     Ok(())
//! }
//! ```

pub mod gateway;
pub mod api;
pub mod events;
pub mod utils;
pub mod config;

pub use utils::logger::init_logger;
pub use utils::error::{OpenClawError, Result};
```

### 7. 二进制入口 (src/main.rs)

```rust
use openclaw_qqbot::{init_logger, Result};

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    let env_filter = std::env::var("RUST_LOG")
        .unwrap_or_else(|_| "openclaw=debug,hyper=info".to_string());
    init_logger(&env_filter);

    tracing::info!("OpenClaw QQBot Rust 启动");

    // TODO: 后续任务中实现实际的网关连接逻辑
    tracing::warn!("WebSocket 网关尚未实现，请等待 Task 03");

    Ok(())
}
```

### 8. 占位模块文件

所有预留模块创建空的 `mod.rs`：

```rust
// src/gateway/mod.rs
//! WebSocket 网关模块
//! 
//! 负责与 QQ 服务器的 WebSocket 连接管理。

// TODO: 在 Task 03 中实现

// src/api/mod.rs
//! REST API 客户端模块
//! 
//! 负责消息发送、媒体上传等 HTTP 接口调用。

// TODO: 在 Task 04 中实现

// src/events/mod.rs
//! 事件处理模块
//! 
//! 负责事件解析、分发和处理。

// TODO: 在 Task 05 中实现

// src/config/mod.rs
//! 配置管理模块
//! 
//! 负责加载和验证运行时配置。

// TODO: 后续任务中实现
```

---

## 测试方法

### 1. 编译测试

```bash
# 检查代码语法
cargo check

# 编译项目
cargo build

# 编译发行版本
cargo build --release
```

### 2. 单元测试

```rust
// tests/utils_test.rs
use openclaw_qqbot::utils::error::{OpenClawError, Result};

#[test]
fn test_error_display() {
    let err = OpenClawError::Config("test error".to_string());
    assert_eq!(err.to_string(), "Configuration error: test error");
}

#[test]
fn test_error_from_websocket() {
    let ws_err = tokio_tungstenite::tungstenite::Error::Url(
        tokio_tungstenite::tungstenite::error::UrlError::UnsupportedUrlScheme
    );
    let err: OpenClawError = ws_err.into();
    assert!(matches!(err, OpenClawError::WebSocket(_)));
}
```

### 3. 集成测试

```rust
// tests/integration_test.rs
use openclaw_qqbot::{init_logger, Result};

#[tokio::test]
async fn test_logger_initialization() -> Result<()> {
    init_logger("openclaw=debug");
    tracing::info!("Logger initialized successfully");
    // 如果能执行到这里说明日志初始化成功
    Ok(())
}
```

### 4. 运行测试

```bash
# 运行所有测试
cargo test

# 运行特定模块的测试
cargo test utils

# 显示测试输出
cargo test -- --nocapture
```

### 5. 代码质量检查

```bash
# 格式化代码
cargo fmt --check

# 静态分析
cargo clippy

# 检查未使用的依赖
cargo clippy -- -D warnings
```

---

## 测试数据

### 1. 环境变量配置

创建 `.env` 文件（用于测试）：

```bash
# 日志级别
RUST_LOG=openclaw=debug,hyper=info

# 测试模式
OPENCLAW_TEST_MODE=true
```

### 2. 日志输出示例

期望的日志输出格式：

```
2025-01-XXTXX:XX:XX+08:00  INFO openclaw_qqbot::utils::logger: OpenClaw QQBot Rust 启动
2025-01-XXTXX:XX:XX+08:00  DEBUG tokio::runtime: Runtime initialized
2025-01-XXTXX:XX:XX+08:00  WARN openclaw_qqbot: WebSocket 网关尚未实现，请等待 Task 03
```

---

## 验收标准

- [ ] 项目能够成功编译 (`cargo build`)
- [ ] 所有测试通过 (`cargo test`)
- [ ] 代码格式化正确 (`cargo fmt`)
- [ ] 没有 Clippy 警告 (`cargo clippy`)
- [ ] 日志系统正常工作
- [ ] 错误类型定义完整
- [ ] 模块结构清晰，预留了后续任务的扩展点

---

## 完成标志

1. ✅ `cargo build` 成功
2. ✅ `cargo test` 全部通过
3. ✅ `cargo clippy` 无警告
4. ✅ 文档完整

---

## 下一步

完成此任务后，继续执行 [Task 02: 数据结构定义](./02-data-types.md)