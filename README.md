# QQBot Rust 实现

基于 Rust 重写 QQBot，提升性能、可靠性和类型安全性。

## 项目概述

本项目用 Rust 写QQBot，主要包括：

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
| 错误处理 | thiserror + anyhow |

## 开发计划

本项目按任务划分逐步实现，当前进度如下：

| 任务编号 | 任务名称 | 状态 | 说明 |
|----------|----------|------|------|
| Task 01 | 项目初始化与基础架构 | ✅ 完成 | 项目结构、依赖、日志、错误处理 |
| Task 02 | 数据结构定义 | ✅ 完成 | WebSocket 协议、事件类型、API 类型 |
| Task 03 | WebSocket 网关实现 | ✅ 完成 | 连接管理、心跳、重连、会话恢复 |

## 运行示例

### WebSocket 连接示例

```bash
# 设置 QQ Bot 凭证（可选，使用默认配置演示流程）
export QQBOT_APP_ID=your_app_id
export QQBOT_CLIENT_SECRET=your_client_secret

# 运行示例
cargo run --example websocket_connect
```

## 相关资源

- [QQ Bot 官方文档](https://bot.q.qq.com/wiki/)

## 许可证

本项目采用 MIT 许可证。详见 [LICENSE](LICENSE) 文件。
