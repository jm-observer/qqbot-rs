qqbot-rs/doc/index.md
```

```markdown
# QQBot Rust 重写计划

## 项目概述

本计划旨在将 TypeScript 版本的 QQBot 插件核心通信模块用 Rust 重写，提升性能、可靠性和类型安全性。

### 核心目标

- **WebSocket 网关**: 实现与 QQ 服务器的 WebSocket 连接、心跳、重连和会话恢复
- **REST API 客户端**: 实现消息发送、媒体上传等 HTTP API 调用
- **事件处理**: 实现消息事件的分发和处理
- **会话管理**: 持久化会话状态，支持断线重连后恢复

### 技术栈

| 组件 | 选型 |
|------|------|
| 异步运行时 | tokio |
| WebSocket | tokio-tungstenite |
| HTTP 客户端 | reqwest |
| 序列化 | serde + serde_json |
| 日志 | tracing + tracing-subscriber |
| 错误处理 | thiserror + anyhow |

---

## 任务划分

整个重写工作划分为 **6 个独立任务**，按顺序执行：

| 任务编号 | 任务名称 | 核心内容 | 预估工时 |
|----------|----------|----------|----------|
| [Task 01](tasks/01-project-setup.md) | 项目初始化与基础架构 | Cargo 项目搭建、依赖配置、日志和错误处理框架 | 2 小时 |
| [Task 02](tasks/02-data-types.md) | 数据结构定义 | WebSocket 协议、事件类型、API 请求/响应类型 | 3 小时 |
| [Task 03](tasks/03-websocket-gateway.md) | WebSocket 网关实现 | 连接管理、心跳、重连、会话恢复 | 6 小时 |
| [Task 04](tasks/04-rest-api-client.md) | REST API 客户端 | Token 管理、消息发送、媒体上传 | 5 小时 |
| [Task 05](tasks/05-event-dispatcher.md) | 事件分发与处理 | 事件解析、路由、并发控制 | 4 小时 |
| [Task 06](tasks/06-integration-tests.md) | 集成测试 | 端到端测试、模拟服务器、错误场景测试 | 4 小时 |

**总预估工时**: 24 小时

---

## 执行顺序

```
Task 01 → Task 02 → Task 03 → Task 04 → Task 05 → Task 06
   ↓         ↓         ↓         ↓         ↓         ↓
 基础     数据     网关     API     事件     测试
```

---

## 依赖关系图

```
┌─────────────┐
│  Task 01    │  项目基础（无依赖）
└──────┬──────┘
       ↓
┌─────────────┐
│  Task 02    │  数据结构（依赖 Task 01 的日志/错误处理）
└──────┬──────┘
       ↓
┌─────────────┐
│  Task 03    │  WebSocket 网关（依赖 Task 01 + Task 02）
└──────┬──────┘
       ↓       ↘
┌─────────────┐  ┌─────────────┐
│  Task 05    │  │  Task 04    │  可并行开发
└──────┬──────┘  └──────┬──────┘
       ↓                ↓
       └──────→┌─────────────┐
               │  Task 06    │  集成测试（依赖所有模块）
               └─────────────┘
```

---

## 完成标准

每个任务完成后需满足：

1. ✅ 代码编译通过
2. ✅ 单元测试通过
3. ✅ 文档完整（本目录下的任务文档）
4. ✅ 与 TypeScript 版本功能对齐

---

## 文件结构

```
docs/rust-port/
├── index.md                    # 本文件，任务总览
├── architecture.md             # 整体架构设计
└── tasks/
    ├── 01-project-setup.md     # 任务 1：项目初始化
    ├── 02-data-types.md        # 任务 2：数据结构定义
    ├── 03-websocket-gateway.md # 任务 3：WebSocket 网关
    ├── 04-rest-api-client.md   # 任务 4：REST API 客户端
    ├── 05-event-dispatcher.md  # 任务 5：事件分发与处理
    └── 06-integration-tests.md # 任务 6：集成测试
```

---

## 参考文档

- [QQ 官方 Bot 文档](https://bot.q.qq.com/wiki/)
- [tokio 文档](https://tokio.rs/)
- [tokio-tungstenite 文档](https://docs.rs/tokio-tungstenite/)

---

## 变更记录

| 日期 | 版本 | 说明 |
|------|------|------|
| 2025-01-XX | v0.1 | 初始计划创建 |
```

<tool_call>
<function=edit_file>
<parameter=display_description>
将 doc/tasks/01-project-setup.md 中的 openclaw 替换为 qqbot
</parameter>
<parameter=path>
qqbot-rs/doc/tasks/01-project-setup.md
</parameter>
<parameter=mode>
edit
</parameter>
</function>
</tool_call>