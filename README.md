# qqbot-rs

基于 Rust 重写的 QQ Bot SDK，复刻自 [openclaw-qqbot](https://github.com/tencent-connect/openclaw-qqbot)（TypeScript 版），致力于提升性能、可靠性和类型安全性。

> 本项目从 openclaw-qqbot 的 TypeScript 实现移植而来，感谢 openclaw-qqbot 项目提供的完整参考实现和架构设计。

## 项目概述

本项目用 Rust 实现 QQ Bot SDK，主要包括：

- **WebSocket 网关**: 与 QQ 服务器的 WebSocket 连接、心跳、重连和会话恢复
- **REST API 客户端**: Token 管理、消息发送、媒体上传等 HTTP API 调用
- **事件处理**: 消息事件的分发和处理
- **会话管理**: 内存会话状态，支持断线重连后恢复

## 技术栈

| 组件 | 选型 |
|------|------|
| 异步运行时 | tokio |
| WebSocket | tokio-tungstenite |
| HTTP 客户端 | reqwest |
| 序列化 | serde + serde_json |
| 错误处理 | thiserror + anyhow |

## 与 TypeScript 版功能对比

### 已完整实现

| 功能 | 说明 |
|------|------|
| WebSocket 连接生命周期 | 连接、断连、重连完整流程 |
| Heartbeat | 服务端指定间隔的心跳机制 |
| Identify / Resume | 会话鉴权与恢复 |
| 重连策略 | 所有 close code（4004-4915）的分策略处理 |
| 指数退避 | 退避延迟 + 快速断连检测 + 速率限制 |
| 序列号追踪 | 每次事件更新序列号并保存会话 |
| Ping/Pong | 显式处理（比 TS 版更明确） |
| Token 管理 | 获取、缓存、singleflight 去重、后台刷新 |
| 事件分发 | C2C、AT、DIRECT、GROUP_AT 四种事件类型 |
| 消息发送 API | C2C / 群组 / 频道消息，支持纯文本和 Markdown |
| 媒体上传 API | C2C / 群组媒体上传，支持 URL 直传和 Base64 |
| 重试机制 | 指数退避重试（API 请求） |

### 尚未实现

#### 关键缺失（应用层功能）

| 功能 | TS 中的位置 | 说明 |
|------|-----------|------|
| 入站消息预处理 | `handleMessage()` | 附件下载、表情解析、引用解析等 |
| STT 语音转文字 | `transcribeAudio()` | WAV 下载 → SILK 转换 → STT 转写 → ASR 兜底 |
| AI Agent 分发 | `dispatchReply...` | 消息路由到 openclaw AI 框架 |
| 出站消息投递 | `deliver()` | 文本分块、富媒体发送、引用回复等完整出站链路 |

#### 重要缺失

| 功能 | 说明 |
|------|------|
| 图床服务器 | 本地 HTTP server 提供图片公共 URL |
| 引用追踪 | refIndex 双向引用/回复存储 |
| 已知用户注册 | 追踪所有与 bot 交互过的用户 |
| 斜杠命令 | `/bot-version`、`/bot-upgrade` 等内置命令 |
| 消息队列 | 按用户的 FIFO 队列（并发控制） |
| 优雅关闭 | AbortSignal 生命周期管理 |
| 应用级配置 | markdownSupport、allowFrom、systemPrompt 等 |

#### 次要缺失

| 功能 | 说明 |
|------|------|
| 启动问候语 | 首次安装或版本更新时发送问候 |
| 诊断检查 | 环境自检 |
| 更新检查 | 后台版本检查 |
| onReady/onError 回调 | 框架级事件传播 |
| Markdown 图片尺寸注入 | 图片像素尺寸标注 |
| 媒体标签解析 | `<qqimg>`/`<qqvoice>` 等 AI 输出标签 |

### 结论

qqbot-rs 的 **WebSocket 连接层**（连接、心跳、重连、session）和 **REST API 层**（Token、消息、媒体）已与 TypeScript 版对齐。TypeScript 版的 `gateway.ts` 不仅是 WebSocket 客户端，还是整个 bot 的消息处理中枢（入站预处理 + AI 分发 + 出站投递）。qqbot-rs 目前定位为一个 **SDK crate**，实现了协议层和 API 层，上层应用逻辑（AI 分发、STT、图床、消息队列等）属于 openclaw 框架层面，不在本 SDK 的职责范围内。

## 开发计划

| 任务编号 | 任务名称 | 状态 | 说明 |
|----------|----------|------|------|
| Task 01 | 项目初始化与基础架构 | ✅ 完成 | 项目结构、依赖、日志、错误处理 |
| Task 02 | 数据结构定义 | ✅ 完成 | WebSocket 协议、事件类型、API 类型 |
| Task 03 | WebSocket 网关实现 | ✅ 完成 | 连接管理、心跳、重连、会话恢复 |
| Task 04 | REST API 实现 | ✅ 完成 | Token 管理、消息发送、媒体上传、Markdown 支持 |

## 运行示例

### WebSocket 连接示例

```bash
# 设置 QQ Bot 凭证
export QQBOT_APP_ID=your_app_id
export QQBOT_CLIENT_SECRET=your_client_secret

# 运行示例
cargo run --example websocket_connect
```

## 相关资源

- [openclaw-qqbot (TypeScript 原版)](https://github.com/tencent-connect/openclaw-qqbot)
- [QQ Bot 官方文档](https://bot.q.qq.com/wiki/)

## 许可证

本项目采用 MIT 许可证。详见 [LICENSE](LICENSE) 文件。
