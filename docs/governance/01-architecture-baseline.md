# APIX 架构基线

- 基线版本：Baseline 0.2
- 日期：2026-12-22（0.1 冻结于 2026-12-21；0.2 追加 2026-12-22 确认的架构约束）
- 适用范围：M0 起全部开发任务
- 关联：决策映射 `07-decision-register.md`（D-014–D-063）；目标设计 `docs/tdd/01`–`10`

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

## 11. 2026-12-22 确认的架构约束（D-014–D-063，摘要；完整见 `07-decision-register.md`）

### 11.1 分层与调用链（D-016/D-017/D-028/D-046）

- 五层逻辑架构：Presentation（React+TS）→ Application Services（用例）→ Domain → Execution（执行器/引擎）→ Infrastructure；另设 Intelligence（Harness/MCP/Tool Runtime）。
- 外部入口三条路径共用同一套 Application Services：`UI → Tauri Command → Application`、`MCP → Tool Runtime → Application`、`Agent → Harness → Tool Runtime → Application`；Plugin 经 Plugin Host 受限 IPC → Application。
- **Tool Runtime** 只做“ToolSpec 校验 + 权限裁决（Policy）+ 审批 + 审计”，不承载执行/压测/Mock 调度；**Permission Manager 是策略裁决服务**，不是 Application 与 Executor 之间的中间层。
- **Tauri capabilities 只管 WebView→Command 入口，不是进程内信任边界**：Domain/Application/Execution/Agent/MCP/Plugin/外部引擎都需在模块内显式强制安全边界（路径、白名单、脱敏、权限）。
- 架构守护测试：每个 ToolSpec 恰好映射一个 Application 用例；新增 Command/Tool 必须声明映射；禁止绕过用例直达 Executor。

### 11.2 多协议执行模型（D-020/D-022/D-023）

- 统一资产外壳 + 协议判别扩展体（`protocol` 枚举 + 每协议结构体 + JSON Schema）；`assertions` 移出 `RequestDefinition`，由 `TestCase` 引用 `requestId`；`scripts` 保留不执行直到沙箱评审（D-006 仍有效）。
- 执行内核与结果出口拆分：`InteractiveSink`（预览+Blob+历史）/`BatchSink`（测试/压测聚合）/`AgentSink`（摘要+executionId 引用）/`DryRunSink`；测试/压测/Agent 不复用 `Application::request_execute`。
- 格式升级 `formatVersion: 2` 独立里程碑（迁移器 + 备份 + 旧格式只读）；v0.1 仅 HTTP 适配器，模型预留 8 协议枚举。

### 11.3 MCP（D-024–D-027）

- 独立 MCP Server 进程（STDIO，stdout 仅 JSON-RPC 帧，日志走 stderr）；经 Local IPC（Named Pipe / UDS，不用裸 loopback TCP）连 Core owner。
- v0.1 Core owner = 方案 A：MCP 只附着已运行 Core（未运行返回明确错误）；v0.2 评估 B（headless core，Tauri 与 MCP 都做客户端）；**禁止 C（MCP 内嵌 Core 直连工作区）**。
- 能力点（`namespace.动作`）+ 默认拒绝 + 未授权工具从 `tools/list` 隐藏 + 执行期强制；每客户端 profile + 会话令牌；Agent 任务权限 = 调用者 ∩ 任务 ∩ 全局上限，冻结不可回涨；对外工具名用下划线（`api_execute`），内部 `namespace.action`；审计 append-only。

### 11.4 Harness 与 Model Gateway（D-028–D-032）

- 自建 Rust Harness Core（`apix-agent`）；Model Gateway 与 Harness 分离；外部 Agent 框架只经进程边界适配，不内嵌 Python/Node 运行时；Agent 跑在 Core 宿主进程。
- 完整任务状态集（CREATED/PLANNING/EXECUTING/VERIFYING/COMPLETED/FAILED/DIAGNOSING/RETRYING/WAITING_APPROVAL/PAUSED/CANCELLED/NEEDS_INPUT）；挂起态可中途进入并记精确断点；`tool_operations` 表（started/succeeded/failed/unknown）先写意图再执行，`unknown` 禁止自动重放；COMPLETED 过 VERIFYING 或显式记录跳过；重试有界。
- 三种模式是 Policy 输入不是豁免；预授权为结构化对象（工具/范围/上限/过期）；可自动降级不可升级；硬限制不由模式豁免。
- Gateway：能力注册表（工具调用/结构化输出/上下文/流式/缓存）+ 进上下文前统一脱敏 + 不做跨任务语义缓存 + 故障切换仅可重试错误；密钥只进 Keychain；首批 OpenAI Compatible 先行。

### 11.5 测试 / Mock / 压测（D-033–D-041）

- 测试：DAG + 有界循环（`maxIterations` 强制）+ 受限条件表达式 + 作用域隔离；独立 `test_runs`/`test_run_steps`/`test_reports` 表；中断不自动续跑；JUnit XML；JS 后置到沙箱 PoC 后，先声明式断言/提取/表达式（测试与 Mock 共用）。
- Mock：Core 托管 Axum，仅 127.0.0.1，每项目一端口；规则 `mocks/`、日志 SQLite；规则优先级+特异性；未匹配 404+诊断；动态数据 seed 可复现；场景状态机与 JS 规则后置；Agent 生成=草稿+审批。
- 压测：`PerformancePlan` 唯一模型；Native 默认 + JMeter L1/L2/L3 + 外部引擎进程适配器；**不做 JMX 无损承诺**；JMeter 按等级/文件选引擎（不按组件混合执行）；四量分别上报；可合并直方图；独立 `load_runs` 表；七项硬限制；外部引擎无法被本机白名单约束须明示；k6 许可确认前不打包。

### 11.6 数据与安全（D-014/D-015/D-018/D-045）

- 项目资产真相源 = YAML 文件（逐请求）+ 项目目录 + `project.json` 元数据（YAML 内核不换 JSON）；运行态（锁/恢复/Blob/SQLite）留 `.apix/`；`MyWorkspace/` 多项目布局迁移单独立项（W0）。
- 敏感值只存 SecretRef，明文进 OS Keychain；统一脱敏层覆盖日志/事件/报告/审计/Agent 上下文/导出；项目快照备份（时间戳+哈希清单+二次确认）；审计 append-only（Agent 无删除权）；SQLite WAL 不上共享盘，团队协作走服务端 API。
- 三条禁令：SQLite WAL 不用于共享网络盘；Agent/MCP 不得绕过 Tool Runtime 与 Application 直接操作 SQLite/项目文件/Keychain/传输层；敏感变量/密钥不得明文写入 Git 友好项目文件。

### 11.7 技术选型与命名（D-019/D-052）

- 选型按 v0.1 需要逐项加：`tracing`、`keyring` 先行，CodeMirror 6 次之；不引 Tailwind（与 05 Token 冲突）；SQLite 继续 `rusqlite`（不轻易换 SQLx）；i18n 继续现有 `src/i18n.ts`。
- 显示名 `apix-rust`；crate `apix-*`、`apix.yaml`、`.apix/` 保留；Tauri identifier/安装包 productName/可执行文件名在首次对外分发前一次性确定；导航模块名保留 “API Studio”。

> 以上为摘要，条款全文以 `07-decision-register.md` 与 `docs/proposals/2026-12-22-*.md` 为准；与本文 1–10 节冲突时，以本文 1–10 节的既有硬约束为准并回写本节。
