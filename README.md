# OpenClaw QQBot Rust 实现

基于 Rust 重写 QQBot 插件，提升性能、可靠性和类型安全性。

## 项目概述

本项目将 TypeScript 版本的 OpenClaw QQBot 插件核心通信模块用 Rust 重写，主要包括：

- **WebSocket 网关**: 与 QQ 服务器的 WebSocket 连接、心跳、重连和会话恢复
- **REST API 客户端**: 消息发送、媒体上传等 HTTP API 调用
- **事件处理**: 消息事件的分发和处理
- **会话管理**: 持久化会话状态，支持断线重连后恢复

## 技术栈

| 组件 | 选型 |
|------|------|
| 异步运行时 | tokio |
| WebSocket | tokio-tungstenite |
| HTTP 客户端 | reqwest |
| 序列化 | serde + serde_json |
| 日志 | tracing + tracing-subscriber |
| 错误处理 | thiserror + anyhow |

## 项目结构

```
openclaw-qqbot/
├── src/
│   ├── main.rs              # 程序入口
│   ├── lib.rs               # 库入口
│   ├── gateway/             # WebSocket 网关层
│   │   ├── mod.rs
│   │   ├── connection.rs    # WebSocket 连接管理
│   │   ├── heartbeat.rs     # 心跳机制
│   │   ├── resume.rs        # 会话恢复
│   │   └── reconnect.rs     # 自动重连
│   ├── api/                 # REST API 层
│   │   ├── mod.rs
│   │   ├── auth.rs          # 认证与 Token 管理
│   │   ├── messages.rs      # 消息发送
│   │   ├── media.rs         # 媒体文件上传
│   │   └── client.rs        # HTTP 客户端封装
│   ├── events/              # 事件处理
│   │   ├── mod.rs
│   │   ├── types.rs         # 事件类型定义
│   │   └── dispatcher.rs    # 事件分发
│   ├── utils/               # 工具模块
│   │   ├── mod.rs
│   │   ├── logger.rs        # 日志
│   │   ├── error.rs         # 错误处理
│   │   ├── time.rs          # 时间处理
│   │   ├── retry.rs         # 重试机制
│   │   └── ref_index.rs     # 引用索引
│   └── config/              # 配置管理
│       ├── mod.rs
│       └── types.rs
├── examples/
│   └── websocket_connect.rs  # WebSocket 连接示例
├── tests/                   # 集成测试
├── docs/                    # 项目文档
│   └── rust-port/           # Rust 重写计划
│       ├── index.md
│       └── tasks/
├── Cargo.toml
└── README.md
```

## 快速开始

### 环境要求

- Rust 1.70+ (推荐使用 rustup 安装)
- Cargo (Rust 包管理器)

### 安装 Rust

```bash
# Windows
winget install rust.rustup

# macOS / Linux
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### 编译项目

```bash
# 克隆仓库
git clone https://github.com/tencent-connect/openclaw-qqbot.git
cd openclaw-qqbot/qqbot-rs

# 检查代码
cargo check

# 编译项目
cargo build

# 运行测试
cargo test
```

### 运行示例

```bash
# 设置环境变量（可选）
export RUST_LOG=openclaw_qqbot=debug

# 运行 WebSocket 连接示例
cargo run --example websocket_connect
```

## 开发计划

本项目按任务划分逐步实现，当前进度如下：

| 任务编号 | 任务名称 | 状态 | 说明 |
|----------|----------|------|------|
| Task 01 | 项目初始化与基础架构 | ✅ 完成 | 项目结构、依赖、日志、错误处理 |
| Task 02 | 数据结构定义 | ✅ 完成 | WebSocket 协议、事件类型、API 类型 |
| Task 03 | WebSocket 网关实现 | 🚧 进行中 | 连接管理、心跳、重连、会话恢复 |
| Task 04 | REST API 客户端 | ⏳ 待开始 | Token 管理、消息发送、媒体上传 |
| Task 05 | 事件分发与处理 | ⏳ 待开始 | 事件解析、路由、并发控制 |
| Task 06 | 集成测试 | ⏳ 待开始 | 端到端测试、模拟服务器、错误场景 |

详细的开发计划请参阅 [docs/rust-port/index.md](docs/rust-port/index.md)。

## 运行示例

### WebSocket 连接示例

```bash
# 设置 QQ Bot 凭证（可选，使用默认配置演示流程）
export QQBOT_APP_ID=your_app_id
export QQBOT_CLIENT_SECRET=your_client_secret
export QQBOT_WS_URL=wss://api.sgroup.qq.com

# 运行示例
cargo run --example websocket_connect
```

### 日志级别

```bash
# 调试模式
export RUST_LOG=openclaw_qqbot=debug

# 详细模式
export RUST_LOG=openclaw_qqbot=trace

# 仅显示警告和错误
export RUST_LOG=openclaw_qqbot=warn
```

## 测试

```bash
# 运行所有测试
cargo test

# 运行特定模块的测试
cargo test utils
cargo test gateway
cargo test events

# 显示测试输出
cargo test -- --nocapture

# 代码质量检查
cargo clippy
cargo fmt --check
```

## 贡献指南

### 开发流程

1. Fork 项目
2. 创建特性分支 (`git checkout -b feature/AmazingFeature`)
3. 提交更改 (`git commit -m 'Add some AmazingFeature'`)
4. 推送到分支 (`git push origin feature/AmazingFeature`)
5. 开启 Pull Request

### 代码规范

- 遵循 Rust 官方代码风格
- 使用 `cargo fmt` 格式化代码
- 使用 `cargo clippy` 检查代码质量
- 所有新代码需要包含单元测试

### 提交规范

- `feat`: 新功能
- `fix`: 修复 bug
- `docs`: 文档更新
- `style`: 代码格式调整
- `refactor`: 重构
- `test`: 测试相关
- `chore`: 构建/工具相关

## 文档

- [Rust 重写计划](docs/rust-port/index.md)
- [Task 01: 项目初始化](docs/rust-port/tasks/01-project-setup.md)
- [Task 02: 数据结构定义](docs/rust-port/tasks/02-data-types.md)
- [Task 03: WebSocket 网关实现](docs/rust-port/tasks/03-websocket-gateway.md)

## 相关资源

- [QQ Bot 官方文档](https://bot.q.qq.com/wiki/)
- [tokio 文档](https://tokio.rs/)
- [tokio-tungstenite 文档](https://docs.rs/tokio-tungstenite/)
- [reqwest 文档](https://docs.rs/reqwest/)

## 许可证

本项目采用 MIT 许可证。详见 [LICENSE](LICENSE) 文件。

## 致谢

感谢腾讯连接平台提供的 QQ Bot API 支持。

---

<div align="center">

**Made with ❤️ by OpenClaw Team**

</div>