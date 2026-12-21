# APIX 架构基线

- 基线版本：Baseline 0.1
- 日期：2026-12-21
- 适用范围：M0 起全部开发任务

## 1. 架构原则

> APIX 是本地 API 引擎，Tauri 只是 Desktop 宿主。

采用模块化单体，不采用微服务。通过领域模型、应用用例、端口接口和基础设施适配器隔离依赖。长期模块可以逐步拆 Crate，但 M0 不为了目录数量牺牲交付速度。

## 2. 依赖方向

```text
React UI
  → Typed IPC Client
    → Tauri Commands（薄适配器）
      → Application Use Cases
        → Domain Model + Ports
          → File/SQLite/Blob/Keychain/HTTP Adapters

CLI / MCP / Agent
  → 同一 Application Use Cases
```

禁止反向依赖：

- Domain 不得依赖 Tauri、React、SQLx、reqwest 或具体文件布局。
- Application 不得依赖 React 或 Tauri Command。
- React 不得直接访问 SQLite、任意文件系统或任意网络。
- Tauri Command 不得承载变量解析、认证继承、历史记录等业务规则。
- 后续 MCP/Agent 不得直接调用 Transport 或 SecretStore 绕过权限层。

## 3. 建议逻辑模块

| 模块 | 责任 | M0 要求 |
| --- | --- | --- |
| domain | 请求、集合、环境、执行、错误等纯模型 | 建立最小模型 |
| contract | IPC DTO、事件、分页、错误、版本 | 建立并生成/校验 TS 类型 |
| application | 工作区、保存、执行、取消、历史用例 | 建立最小用例 |
| execution | 解析快照、管线、Hook 占位、取消 | 建立统一入口 |
| transport-http | HTTP 与流式响应实现 | 可执行 GET/POST |
| store | Workspace/State/Blob/Secret 端口及实现 | 文件+SQLite+Blob；Keychain 可后续任务 |
| desktop | Tauri Command、窗口、权限、Channel | 薄适配器 |
| web | React 工作台、草稿、查询、事件处理 | 最小可用 UI |

M0 可合并物理 Crate，但必须在文档中说明映射；后续按复用需要拆分，禁止提前创建大量空 Crate。

## 4. 数据真相源

| 数据 | 权威来源 | 约束 |
| --- | --- | --- |
| 集合、文件夹、请求、环境、Spec、Mock | Git 友好 YAML 文件 | 稳定 ID、formatVersion、原子写、冲突检测 |
| 历史、执行元数据、索引、恢复状态 | SQLite WAL | 可重建/可清理，不反向成为集合真相源 |
| 大请求/响应正文 | Blob 文件 | SQLite 保存引用、大小、摘要等元数据 |
| Token、密码、API Key、私钥 | OS Keychain | 文件仅保存 SecretRef |

同一类数据只能有一个权威写入路径。M0 不要求文件 watcher 完整实现，但保存接口必须支持 `baseRevision` 或等价的乐观并发控制，不能留下静默覆盖设计。

建议工作区布局：

```text
workspace/
  apix.yaml
  collections/
    <collection>/
      collection.yaml
      requests/
        <request>.yaml
  environments/
  specs/        # v0.2
  mocks/        # v0.2
  .apix/        # 本地缓存，Git 忽略
```

文件名不是对象身份；重命名不得改变 ID。M0 可采用单文件集合快照作为过渡，但必须记录迁移路径，不能默认为最终逐请求布局。

## 5. 请求模型约束

- Query、Headers、urlencoded、multipart 使用有序数组，保留重复项、空值和 `enabled`。
- JSON/Raw Body 保留原始文本，不自动重排。
- URL 中 Query 与独立 Query 编辑器的合并规则必须唯一且有测试。
- 变量优先级固定为：执行临时变量 > 当前环境 > 集合 > 全局。
- 认证继承固定为：请求 > 文件夹 > 集合 > No Auth。
- 未解析变量默认失败，不静默发送。
- 执行前形成不可变 `ResolvedRequest`；持久化副本必须脱敏。
- v0.1 脚本只保留不执行，管线预留 pre/post hook，但不得提前运行 JavaScript。

## 6. 执行与流式契约

统一管线：

```text
Validate → Resolve → Policy → Snapshot → PreHook(disabled)
→ Transport → Stream/Persist → PostHook(disabled) → Result
```

- `request.execute` 立即返回 `executionId`。
- 事件至少包含 `executionId`、`sequence`、`timestamp`、`type`、`payload`。
- 状态至少覆盖 started、responseMetadata、progress/preview、completed、failed、cancelled。
- 大正文持续写 Blob；UI 只接收有界预览和合并后的进度。
- 正文读取采用 `executionId + offset + length` 或等价分页方式。
- 取消必须中断网络流和后续持久化，不只是修改 UI 状态。
- UI 断连不能默认取消后台执行；重连语义需显式设计。

## 7. IPC 规则

- Command 按用例命名，如 `workspace.open`、`request.save`、`request.execute`；实际 Tauri 标识可用 snake_case，但文档需保持映射。
- DTO 统一 camelCase；ID 为字符串；时间为 UTC RFC 3339；耗时字段带单位；字节数明确语义。
- 列表采用游标分页，禁止无界 `listAll`。
- 错误统一包含 `code/message/retryable/fieldErrors/details`，不得包含密钥。
- Rust 为契约源头，TS 类型通过生成或契约测试避免双份漂移。
- 文件格式版本和 IPC 契约版本独立管理。

## 8. 安全边界

- 不向前端暴露任意 SQL、任意路径读写、任意 URL 代理能力。
- Tauri v2 capabilities 只开放必要 Command 和窗口权限。
- 日志、事件、错误、历史、导出默认脱敏。
- 远程 Spec `$ref` 默认禁止任意本地文件与内网访问。
- Mock/MCP HTTP 默认仅绑定 `127.0.0.1`。
- 自动更新必须验签；M0 可只留接入点，不伪造已完成更新。
- 脚本、MCP、Agent 未进入当前版本，不得为了占位引入可执行后门。

## 9. 长期扩展约束

- OpenAPI 使用 SpecSource/SpecRevision/Operation 与生成请求关联，重导入不得覆盖用户修改。
- Mock、MCP 绑定稳定 operationKey，不绑定数组位置或文件名。
- ToolSpec 是内部统一模型，MCP SDK 类型不得进入 Domain。
- ModelProvider 与 OpenAPI Parser 完全分离。
- 云同步只能作为独立适配器，不改变本地内核可离线运行的事实。

## 10. M0 允许的有界简化

- 仅一个内置本地工作区，但接口按多工作区设计。
- 仅基础 GET/POST、JSON/Raw Body，但模型不得堵死其他方法和 Body。
- 可使用内存取消注册表，但必须处理执行结束清理。
- SQLite 可先保存历史元数据，复杂搜索索引后续实现。
- UI 可使用轻量组件，不提前建设完整设计系统。

所有简化必须写入开发总结，不得以“长期架构”为名隐藏临时实现。
