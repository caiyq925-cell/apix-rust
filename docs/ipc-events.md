# APIX IPC 契约与执行事件（M0-002 / M0-003 / V0.1-002 / V0.1-003 / V0.1-005 / V0.1-006 / V0.1-007 / V0.1-008 / V0.1-009 / V0.1-010）

- 契约唯一来源：`crates/apix-core/src/contract.rs`
- 生成文件：`src/contract/generated.ts`（`pnpm contract:generate` 生成，`pnpm typecheck` 字节级 `--check` 防漂移）
- IPC 契约版本：`IPC_CONTRACT_VERSION = "2"`（M0-002 冻结修正后由 `1` 递增；M0-003 保持不变，不新增 Command）
- 工作区文件格式版本：`WORKSPACE_FORMAT_VERSION = 1`（与 IPC 版本独立，M0-003 保持不变；V0.1-001/V0.1-002/V0.1-003 仍为 `1`，仅做向后兼容扩展）
- 前端唯一 IPC 入口：`src/contract/client.ts`（不暴露 SQL、任意路径、任意文件读写或通用网络代理）

## 1. 线格式冻结规则

| 规则 | 实现 | 测试 |
| --- | --- | --- |
| Rust `u64` 统一十进制字符串 | `contract::DecimalU64`：序列化为 `"18446744073709551615"`；反序列化只接受规范十进制字符串（仅 ASCII 数字、无正负号、无前导零，`"0"` 允许），`u64::MAX` 溢出拒绝；JSON 数字/浮点/null 拒绝 | `contract.rs::decimal_u64_*`、`src/workbench.test.ts`、桌面契约测试中 `sequence/durationMs/receivedBytes` 线格式断言 |
| 执行事件单一判别 tagged union | `contract::ExecutionEvent`：`#[serde(tag = "type")]` 的枚举；每个变体自带 `executionId/sequence/timestamp` envelope 与自身数据。已移除 `ExecutionEventType` 与 `ExecutionPayload.kind` 双判别，无 `payload`/`kind` 字段 | `contract.rs::execution_event_*`（往返、未知 tag、缺字段、错配 payload 拒绝）、生成 TS 仅含 `type` 联合 |
| 统一 UTC RFC 3339 时间 | 领域 `domain::Timestamp` 归一化为 UTC；契约 `contract::UtcTimestamp` 序列化为 `...Z`；反序列化用 `time` 的 RFC 3339 解析并在边界拒绝非法日期/缺时区/空串；API 输出前均经时间类型 | `domain.rs::timestamp_*`、`contract.rs::utc_timestamp_*` |
| Domain/DTO 显式转换 | `contract.rs` 中 `From<domain::*>` / `From<contract DTO>` 双向实现；领域模型不引入 serde/ts-rs/Tauri；Application 用例只接收/返回 domain 类型与端口；Tauri Command 仅做 DTO↔domain 映射与转发 | `contract.rs::explicit_contract_domain_conversions_*`、`domain_event_converts_to_wire_and_back`、桌面 Command 契约测试 |

`ApiError` 固定五字段：`code`、`message`、`retryable`、`fieldErrors[]`、`details`（无内容时为 `null`）；错误与详情默认不含密钥、正文或文件绝对路径。

### V0.1-001 向后兼容扩展（IPC `"2"` / formatVersion `1` 不变）

- **BodyKind**：新增 `formUrlEncoded`（TS 联合 `"none" | "json" | "raw" | "formUrlEncoded"`）；既有 `none`/`json`/`raw` 序列化不变。
- **RequestDraft / RequestDefinition**：新增 `formFields: KeyValue[]`（复用 `key`/`value`/`enabled` 语义，保留顺序、重复项与禁用行）；既有字段形状不变，Rust 反序列化对缺失的 `formFields` 使用 `#[serde(default)]`（空数组）。YAML 对应字段名为 `formFields`，缺省兼容见 `docs/workspace-format.md` §4。
- **method**：DTO 仍为 `string`；领域白名单为 `GET/POST/PUT/DELETE/PATCH/HEAD/OPTIONS`，大小写不敏感，保存/读取/执行统一转大写；空/非法方法返回 `INVALID_INPUT`（字段 `method`）。
- **formUrlEncoded 冲突规则**：无启用 `Content-Type` 时执行快照补充 `application/x-www-form-urlencoded`；兼容的启用 `Content-Type`（忽略大小写与参数）保留；冲突的启用 `Content-Type` 在保存与执行时返回 `INVALID_INPUT`（字段 `headers[i].value`）。
- **响应 JSON 格式化**：纯前端视图态，不新增 Command/DTO/事件，不改变 `execution.preview` 或历史正文数据。执行结果依据 `responseMetadata.headers` 的 `Content-Type`（`application/json`、`text/json` 或 `*/*+json`）；M0 历史不持久化响应头，因此历史正文以“当前已加载分片是否为 JSON 形态/可解析”作为展示条件，解析仅作用于已加载区间，不额外拉取整包，解析失败回退原文并以 Toast 呈现错误。

### V0.1-002 向后兼容扩展（IPC `"2"` / formatVersion `1` 不变）

- 仅新增 5 个环境 Command 与对应 DTO/常量，**不修改**既有 Command 的参数/返回形状、`WorkspaceOpenResponse`、`ExecutionEvent` tagged union、`RequestDraft`/`RequestDefinition` 既有字段语义；`IPC_CONTRACT_VERSION` 保持 `"2"`，`WORKSPACE_FORMAT_VERSION` 保持 `1`。
- **新增 DTO**（`contract.rs` 与生成 TS）：
  - `Environment { id, name, revision, variables: KeyValue[] }`
  - `EnvironmentListResponse { environments: Environment[], activeEnvironmentId: string | null }`
  - `EnvironmentCreateParams { name }`
  - `EnvironmentUpdateParams { environmentId, name, variables: KeyValue[], baseRevision: string | null }`
  - `EnvironmentDeleteParams { environmentId }`、`EnvironmentSetActiveParams { environmentId }`
- **新增错误码**：`VARIABLE_UNRESOLVED`、`ENVIRONMENT_NOT_FOUND`（均为 `retryable=false`）；环境更新乐观并发复用 `SAVE_CONFLICT`（`details.currentRevision`）。
- 既有 `request_save` / `request_execute` 在保存校验与执行快照两处新增 `VARIABLE_UNRESOLVED` 拦截；成功路径仍按原形状返回 `RequestDefinition` / `ExecuteResponse`。
- 环境变量仅存 YAML，不进入 SQLite/Blob，不新增任何 `ExecutionEvent` 事件类型。

### V0.1-003 向后兼容扩展（IPC `"2"` / formatVersion `1` 不变）

- 新增 6 个认证 Command 与对应 DTO/常量，**不修改**既有 Command 参数/返回、`WorkspaceOpenResponse`、`ExecutionEvent` tagged union、`RequestDraft`/`RequestDefinition` 既有字段语义；`IPC_CONTRACT_VERSION` 保持 `"2"`，`WORKSPACE_FORMAT_VERSION` 保持 `1`。
- **新增 DTO**（`contract.rs` 与生成 TS）：
  - `AuthType = "bearer" | "basic" | "apiKey"`、`ApiKeyLocation = "header" | "query"`
  - `AuthConfig { id, name, type: AuthType, revision, tokenSecretRef: string | null, username: string | null, passwordSecretRef: string | null, apiKeyName: string | null, apiKeyLocation: ApiKeyLocation | null, apiKeyValueSecretRef: string | null, secretConfigured: boolean }`（`type` 为线名，Rust 字段 `auth_type`，无 `authType` 字段；前端/JS 侧不得添加明文密钥字段）
  - `AuthListResponse { authConfigs: AuthConfig[] }`（6 个认证 Command 统一返回该形状）
  - `AuthCreateParams { name, type, username?, apiKeyName?, apiKeyLocation? }`、`AuthUpdateParams { authId, name, type, username?, apiKeyName?, apiKeyLocation?, baseRevision }`、`AuthDeleteParams { authId }`、`AuthSetSecretParams { authId, value }`、`AuthClearSecretParams { authId }`
- **可选字段**：`RequestDraft` 与 `RequestDefinition` 新增 `authRef: string | null`（Rust 反序列化 `#[serde(default)]`，缺失即 `null`/无认证；不改变既有字段语义）。
- **新增错误码**（`retryable=false`，固定消息）：`AUTH_NOT_FOUND`（`Authentication configuration was not found`）、`KEYCHAIN_UNAVAILABLE`（`OS keychain is unavailable`）、`SECRET_NOT_FOUND`（`Secret was not found`）；认证更新冲突复用 `SAVE_CONFLICT`（`details.currentRevision`）。
- 认证密钥仅存 OS Keychain，文件只存 `keychain://apix-rust/<account>` SecretRef；新增 DTO/错误/事件均不含密钥明文，不新增任何 `ExecutionEvent` 事件类型。

M0-003 在 `domain::error_codes` 与 `contract` 常量中新增两个错误码（不改 `ApiError` 形状，不改事件 tagged union，`generated.ts` 不含错误码常量因而无漂移）：

| 错误码 | `retryable` | 固定 `message` | 出现位置 | 脱敏约束 |
| --- | --- | --- | --- | --- |
| `WORKSPACE_LOCKED` | `true` | `Workspace is locked by another process` | `workspace_open`、`request_save`（等待 OS 工作区锁超时，默认 2 秒） | 不携带路径、凭据或其他内部信息；超时时不写任何文件 |
| `TLS_ERROR` | `false` | `TLS handshake failed` | `request_execute` 的 `failed` 终态事件与历史 `errorMessage` | 不泄露证书链、底层错误串、URL query/凭据、Header、Cookie；任何运行时开关/环境变量/UI 均不可关闭证书校验 |

契约测试：`contract.rs::workspace_locked_and_tls_error_codes_keep_frozen_api_error_shape` 固定上述五字段形状、消息、`retryable` 与版本常量，并断言生成 TS 不含错误码常量。

### V0.1-007 向后兼容扩展（IPC `"2"` / formatVersion `1` 不变）

- **不新增 Command、不新增 `ExecutionEvent` 字段或事件类型、不新增权限**：只扩展现有 `request_load` / `request_save` / `request_execute`、`example_load` / `example_save` 与 `workspace_open` 涉及的 `RequestDraft` / `RequestDefinition` / `SavedExampleRequest` DTO 字段，以及前端本地响应工作区行为。
- **BodyKind**：TS 联合扩展为 `"none" | "json" | "raw" | "formUrlEncoded" | "xml" | "binary" | "graphql" | "formData"`（旧值序列化/反序列化不变；UI 把 `raw` 显示为 Text）。
- **新增 DTO**：`MultipartFieldKind = "text" | "file"`；`MultipartField { key, kind: MultipartFieldKind, value, fileName: string | null, contentType: string | null, enabled: boolean }`（camelCase 线格式；`fileName`/`contentType` 可为空）。
- **DTO 扩展**：`RequestDraft`、`RequestDefinition`、`SavedExampleRequest` 新增 `pathParams: KeyValue[]`、`multipartFields: MultipartField[]`、`bodyFileName: string | null`、`graphqlVariables: string`、`graphqlOperationName: string | null`。Rust 反序列化对旧载荷缺省使用 `#[serde(default)]`（`[]`/`[]`/`null`/`""`/`null`）；响应线格式包含这些字段（前端夹具/契约测试已同步）。`workspace_open` 的 `RequestSummary` 不新增字段。
- **新增导出常量（Rust → TS 数值常量，供前端输入限制与解算）**：`MAX_PATH_PARAMS=64`、`MAX_PATH_PARAM_VALUE_BYTES=2048`、`MAX_MULTIPART_FIELDS=32`、`MAX_MULTIPART_TEXT_BYTES=65536`、`MAX_MULTIPART_FILE_BYTES=2097152`、`MAX_MULTIPART_TOTAL_FILE_BYTES=4194304`、`MAX_BINARY_BODY_BYTES=2097152`、`MAX_FILE_NAME_BYTES=255`、`MAX_GRAPHQL_VARIABLES_BYTES=262144`、`MAX_GRAPHQL_OPERATION_NAME_BYTES=128`、`MAX_MULTIPART_KEY_BYTES=128`。`IPC_CONTRACT_VERSION="2"`、`WORKSPACE_FORMAT_VERSION=1` 保持不变。
- **语义**：Path 占位符只从 URL path 提取（`:name` 与 `{name}`，忽略 `{{envVar}}`），缺失启用行返回 `INVALID_INPUT` 字段 `pathParams.<name>`；执行快照在变量解析后、`resolve_url` 前替换并做 UTF-8 path-segment 编码。Binary 正文在保存/执行校验规范标准 Base64 与 2 MiB；GraphQL 校验变量为合法 JSON 对象并编码 JSON envelope；multipart 校验键/文本/文件/总数上限与文件名，执行生成 `multipart/form-data; boundary=...` 并移除冲突的手写 `Content-Type`（冲突在保存/执行返回 `INVALID_INPUT` 字段 `headers[i].value`）。新增错误文案在 `src/Toasts.tsx` 的 `FIELD_ERROR_KEYS` 做中英文映射；错误/日志/历史摘要不含原始 multipart/binary 正文。
- **前端本地响应工作区（无 IPC 变更）**：HTML Preview 用 `iframe sandbox=""` + `srcDoc` CSP（`default-src 'none'` 等）本地渲染，不发起额外请求，并在生成 `srcDoc` 前移除/转义 `<meta http-equiv="refresh">`、`<base>`、`iframe`/`frame`/`object`/`embed` 等导航元素；Search 在当前显示文本（Raw 或 Formatted）上安全渲染 `<mark>` 高亮、当前命中独立样式与 `scrollIntoView` 定位，Filter 激活时只搜索过滤后的可见行并在工具栏显示“仅搜索过滤后的行”，命中数变化钳制索引；Filter/Wrap 是纯视图态并在响应来源/正文变化时重置；Download 走既有 `execution_read_body` 分页（每页 `BODY_PAGE_MAX_BYTES`，前端 64 MiB 上限）或示例保存的预览正文（显式提示）；响应工具栏 Save Response 复用 `example_save` 生成当前请求的新 Example（响应快照沿用 V0.1-006 校验与脱敏）。
- **契约测试**：`contract.rs::request_builder_contract_roundtrips_new_fields_body_kinds_and_legacy_defaults`；`src/contract/client.test.ts` 扩展夹具/断言；`src/requestBuilder.test.tsx` 覆盖请求编辑与响应工作区。

## 2. Commands 映射（Rust 标识 snake_case ↔ JS 调用）

| 用例 | Rust Command | JS `invoke` 参数 | 返回 | 可预期错误码 |
| --- | --- | --- | --- | --- |
| 健康检查 | `health_check` | 无 | `HealthResponse` | — |
| 打开/初始化默认工作区 | `workspace_open` | 无 | `WorkspaceOpenResponse` | `WORKSPACE_LOCKED`、`STORAGE_ERROR`、`UNSUPPORTED_FORMAT` |
| 读取请求 | `request_load` | `{ params: { requestId } }` | `RequestDefinition` | `INVALID_INPUT`、`REQUEST_NOT_FOUND`、`UNSUPPORTED_FORMAT`（只读路径不加工作区锁） |
| 保存请求（乐观并发） | `request_save` | `{ params: { draft } }` | `RequestDefinition` | `INVALID_INPUT`、`VARIABLE_UNRESOLVED`、`AUTH_NOT_FOUND`、`SECRET_NOT_FOUND`、`KEYCHAIN_UNAVAILABLE`、`SAVE_CONFLICT`、`REQUEST_NOT_FOUND`、`WORKSPACE_LOCKED`、`STORAGE_ERROR` |
| 执行请求（立即返回） | `request_execute` | `{ params: { draft }, onEvent: Channel<ExecutionEvent> }` | `ExecuteResponse { executionId }` | `INVALID_INPUT`、`VARIABLE_UNRESOLVED`、`AUTH_NOT_FOUND`、`SECRET_NOT_FOUND`、`KEYCHAIN_UNAVAILABLE`、`STORAGE_ERROR` |
| 取消执行 | `request_cancel` | `{ params: { executionId } }` | `CancelResponse` | `INVALID_INPUT`、`EXECUTION_NOT_FOUND` |
| 历史分页 | `history_list` | `{ params: { cursor, limit } }` | `HistoryPage` | `INVALID_INPUT`（游标或 limit 越界） |
| 读取正文区间 | `execution_read_body` | `{ params: { executionId, offset, length } }` | `BodySlice` | `INVALID_INPUT`、`EXECUTION_NOT_FOUND`、`BODY_NOT_AVAILABLE`、`RANGE_OUT_OF_BOUNDS` |
| 列出环境与激活项 | `environment_list` | 无 | `EnvironmentListResponse` | `WORKSPACE_LOCKED`、`STORAGE_ERROR` |
| 新建环境（追加并激活） | `environment_create` | `{ params: { name } }` | `EnvironmentListResponse` | `INVALID_INPUT`、`WORKSPACE_LOCKED`、`STORAGE_ERROR` |
| 更新环境（乐观并发） | `environment_update` | `{ params: { environmentId, name, variables, baseRevision } }`（`variables` 为 `EnvironmentVariable[]`） | `EnvironmentListResponse` | `INVALID_INPUT`、`ENVIRONMENT_NOT_FOUND`、`SAVE_CONFLICT`、`WORKSPACE_LOCKED`、`STORAGE_ERROR` |
| 删除环境（激活项回落） | `environment_delete` | `{ params: { environmentId } }` | `EnvironmentListResponse` | `INVALID_INPUT`、`ENVIRONMENT_NOT_FOUND`、`WORKSPACE_LOCKED`、`STORAGE_ERROR` |
| 切换激活环境 | `environment_set_active` | `{ params: { environmentId } }` | `EnvironmentListResponse` | `INVALID_INPUT`、`ENVIRONMENT_NOT_FOUND`、`WORKSPACE_LOCKED`、`STORAGE_ERROR` |
| 写入/覆盖环境变量密钥 | `environment_set_secret` | `{ params: { environmentId, key, value } }` | `EnvironmentListResponse`（仅 `secretConfigured` 状态） | `INVALID_INPUT`、`ENVIRONMENT_NOT_FOUND`、`KEYCHAIN_UNAVAILABLE`、`WORKSPACE_LOCKED`、`STORAGE_ERROR` |
| 清除环境变量密钥（幂等） | `environment_clear_secret` | `{ params: { environmentId, key } }` | `EnvironmentListResponse`（仅 `secretConfigured` 状态） | `INVALID_INPUT`、`ENVIRONMENT_NOT_FOUND`、`KEYCHAIN_UNAVAILABLE`、`WORKSPACE_LOCKED`、`STORAGE_ERROR` |
| 列出认证配置与密钥状态 | `auth_list` | 无 | `AuthListResponse` | `WORKSPACE_LOCKED`、`STORAGE_ERROR`（列表失败仅体现在 `secretConfigured=false`，不暴露密钥值） |
| 新建认证配置 | `auth_create` | `{ params: { name, type, username?, apiKeyName?, apiKeyLocation? } }` | `AuthListResponse` | `INVALID_INPUT`、`WORKSPACE_LOCKED`、`STORAGE_ERROR` |
| 更新认证配置（乐观并发，不可改 type） | `auth_update` | `{ params: { authId, name, type, username?, apiKeyName?, apiKeyLocation?, baseRevision } }` | `AuthListResponse` | `INVALID_INPUT`、`AUTH_NOT_FOUND`、`SAVE_CONFLICT`、`WORKSPACE_LOCKED`、`STORAGE_ERROR` |
| 删除认证配置（级联清理密钥） | `auth_delete` | `{ params: { authId } }` | `AuthListResponse` | `INVALID_INPUT`、`AUTH_NOT_FOUND`、`WORKSPACE_LOCKED`、`STORAGE_ERROR` |
| 写入/覆盖认证密钥 | `auth_set_secret` | `{ params: { authId, value } }` | `AuthListResponse`（只回状态） | `INVALID_INPUT`、`AUTH_NOT_FOUND`、`KEYCHAIN_UNAVAILABLE`、`STORAGE_ERROR` |
| 清除认证密钥（幂等） | `auth_clear_secret` | `{ params: { authId } }` | `AuthListResponse` | `INVALID_INPUT`、`AUTH_NOT_FOUND`、`KEYCHAIN_UNAVAILABLE`、`STORAGE_ERROR` |

Tauri 参数键默认 camelCase（`on_event` → `onEvent`）。`request_cancel` 的 `outcome` 为 `requested` / `alreadyRequested` / `alreadyFinished`：运行中首次取消为 `requested`；已请求取消但尚未终态为 `alreadyRequested`；终态或已清理后为 `alreadyFinished`；未知 ID 返回 `EXECUTION_NOT_FOUND`。取消同时清理活动注册表条目。

所有新增有参 Command 均有 Rust 桌面端调用测试（参数、返回值结构、错误字段）和前端 `client.test.ts` 的参数键/返回值/错误透传测试，不仅依赖 `invoke<T>` 编译断言。权限位于 `src-tauri/permissions/health.toml` 与 `workspace.toml`，`capabilities/main.json` 只授予 `main` 窗口，不启用 fs/http/sql/shell 插件。

M0-003 启动清理与实例锁：桌面宿主 `setup` 通过 `compose_with_report(workspace_root)` 组合应用，组合期间调用一次 `run_startup_cleanup`（触发点、实例锁 `.apix/instance.lock` 与失败处理见 `docs/workspace-format.md` 第 7 节）。清理不新增任何 IPC Command/DTO；`CleanupReport` 不通过 IPC 暴露，桌面宿主把 `startup_report.errors` 逐条以 `apix startup cleanup: <message>` 写入 stderr，清理失败不阻止启动。运行中事件重放/重连查询未实现（见第 6 节）。

## 3. ExecutionEvent 事件流

统一管线：`Validate → Resolve → Policy → Snapshot → PreHook(disabled) → Transport → Stream/Persist → PostHook(disabled) → Result`。

`execute` 命令完成校验/快照/取消注册后立即返回 `executionId`，后续事件通过 Tauri `Channel` 推送。所有事件共享 envelope：

```json
{
  "executionId": "exec-...",
  "sequence": "1",
  "timestamp": "2026-12-21T00:00:00Z",
  "type": "started"
}
```

`sequence` 从 `"1"` 开始，每个事件严格 +1，十进制字符串；`timestamp` 为 UTC RFC 3339。`type` 是唯一判别字段：

| `type` | 附加数据 | 含义 |
| --- | --- | --- |
| `started` | — | 执行已进入管线并开始等待传输 |
| `responseMetadata` | `statusCode: number`，`headers: KeyValue[]` | 已收到响应头（含重复响应头，顺序为底层迭代顺序）；正文随后写 Blob |
| `progress` | `receivedBytes: string` | 合并后的累计已接收正文原始字节数 |
| `preview` | `text: string`，`truncated: boolean`，`invalidUtf8: boolean` | 有界预览文本增量；文本 UTF-8 字节数 ≤ `PREVIEW_EVENT_MAX_BYTES`；`truncated`/`invalidUtf8` 为当前已观察到的粘性状态 |
| `completed` | `statusCode`，`durationMs: string`，`bodySizeBytes: string`，`previewTruncated`，`previewInvalidUtf8` | HTTP 响应已完整读取（**包含 4xx/5xx**；非 2xx 不是传输失败） |
| `failed` | `error: ApiError`，`durationMs`，`bodySizeBytes`，`httpStatus: number \| null`，`previewTruncated`，`previewInvalidUtf8` | 传输前/中失败：`CONNECT_FAILED`、`TLS_ERROR`、`TRANSPORT_ERROR`、`TIMEOUT`、`STORAGE_ERROR` |
| `cancelled` | `durationMs`，`bodySizeBytes`，`httpStatus: number \| null`，`previewTruncated`，`previewInvalidUtf8` | 用户取消产生的真实终态；保留已接收部分正文与元数据 |

终态与历史状态：

- `completed` + 2xx → 历史 `success`；`completed` + 非 2xx → 历史 `httpError`（`httpStatus` 记录状态码）。
- `failed` → 历史 `transportFailed`（`errorCode` 如 `TIMEOUT`/`CONNECT_FAILED`/`TLS_ERROR`/`STORAGE_ERROR`）。
- `cancelled` → 历史 `cancelled`（`errorCode: CANCELLED`）。

TLS 失败（B3）与普通网络失败区分：

- 默认客户端（系统/webpki 信任库）对 HTTPS 服务执行证书校验；不可信/自签/过期/主机名不匹配等 TLS 握手或证书校验失败产生唯一终态 `failed`，`error.code = TLS_ERROR`、`retryable = false`、`message = "TLS handshake failed"`，`body_size_bytes = 0`；不产生 `responseMetadata`/`preview`/`completed`（仅 `started` + `failed` 两个事件）。
- 历史记录为 `transportFailed`、`errorCode = TLS_ERROR`、`blobRef = null`、`bodySizeBytes = 0`，`execution_read_body` 返回 `BODY_NOT_AVAILABLE`；不创建 Blob 文件。
- 事件、历史与错误消息不得包含证书细节、底层错误串（如 `UnknownIssuer`/`Unknown CA`）、URL query 值、Authorization/Cookie/Header 凭据（有本地 TLS 测试逐项断言）。
- 普通连接被拒/无法建立连接仍为 `CONNECT_FAILED`；请求超时（等待响应头或正文）仍为 `TIMEOUT`；其他传输错误仍为 `TRANSPORT_ERROR`。
- 仅通过测试/构造器 seam `ReqwestTransport::with_test_root_certificate_der` 注入测试根 CA 以访问本地自签 TLS 测试服务；生产 `ReqwestTransport::new()` 不改变默认信任库，不提供任何关闭证书校验的运行开关、环境变量或 UI 选项。测试服务 `apix-test-server` 的 TLS 模式只允许绑定 loopback 地址，使用 `crates/apix-test-server/testdata/` 中明确标注 `O=APIX TEST ONLY` 的测试证书夹具（非真实密钥）。

存储阶段失败不变量（B1）：

- Blob 创建失败、流中 `write_chunk` 失败、`finish` 失败（含取消/超时路径上的 `finish` 失败）或历史 `insert` 失败，均只产生唯一终态 `failed`（`code = STORAGE_ERROR`、`retryable = true`，固定脱敏消息），绝不产生 `completed`/`cancelled` 成功态；不存在指向缺失/不可读 Blob 的非空引用。
- Blob 阶段失败：清理活动注册表 `blobRef` 并尽力删除本次半成品 Blob；若历史写入成功，历史为 `transportFailed`、`errorCode = STORAGE_ERROR`、`blobRef = null`、`bodySizeBytes = 0`，`execution_read_body` 返回 `BODY_NOT_AVAILABLE`（消息 `Failed to persist response body`）。
- 历史 `insert` 失败：终态 `failed`（`STORAGE_ERROR`，`body_size_bytes = 0`，消息 `Failed to persist execution metadata`），SQLite 无该记录，`request_cancel`/`execution_read_body` 对未知执行返回 `EXECUTION_NOT_FOUND`；已完成的 Blob 保留为孤儿，由下次启动清理回收；UI/历史不会显示为成功。
- 取消/超时路径保留已接收部分 Blob 的既有语义不变（成功 `finish` 时照常记录 `cancelled` 与部分正文）。

预览与字节语义：

- 预览只保留正文**前 `PREVIEW_LIMIT_BYTES = 65536` 个原始字节**；超过后 `truncated=true`，不把完整正文放入事件或 React 状态。
- 预览增量按 UTF-8 字符边界增量解码，多字节字符跨网络分块时不会误报非法；非法 UTF-8 序列替换为 `U+FFFD` 并置 `invalidUtf8=true` / 终态 `previewInvalidUtf8=true`。
- 取消会停止后续读取并丢弃预览尾部未完成的多字节残片；已写 Blob 的部分保留。
- `durationMs` 为单调时钟毫秒；`bodySizeBytes` / `receivedBytes` 均为原始字节数（下载中取消/超时则为已持久化的部分字节数）；`httpStatus` 为 `null` 表示响应头尚未到达。
- 进度合并：累计新增 ≥ `PROGRESS_STEP_BYTES = 32768` 或距上次进度 ≥ `PROGRESS_INTERVAL_MS = 100ms` 时才发出 `progress`；小响应可能没有独立 progress 事件，终态仍带最终大小。

## 4. 正文区间读取

```ts
executionReadBody({ executionId, offset: "0", length: "65536" })
// -> { executionId, offset, returnedBytes, totalBytes, eof, utf8Valid, dataBase64 }
```

- `offset`/`length`/`returnedBytes`/`totalBytes` 均为十进制字符串（`DecimalU64`）。
- `length` 必须为 `1..=65536`（`BODY_PAGE_MAX_BYTES`），否则 `INVALID_INPUT`。
- `offset > totalBytes` 返回 `RANGE_OUT_OF_BOUNDS`；`offset == totalBytes` 返回空数据、`eof: true`。
- `dataBase64` 是所请求区间的**原始字节**（标准 Base64），不包含截断外的任何数据；`eof` 表示 `offset + returnedBytes >= totalBytes`。
- `utf8Valid` 只描述本次返回切片本身是否为合法 UTF-8：若分页边界恰好切开多字节字符，该页可能为 `false`，客户端按字节拼接后整体仍有效。预览文本/二进制提示使用各自的 `invalidUtf8` 标记。
- 读取只能通过 `executionId` 定位数据库/注册表中的 `blob_ref`；Blob 适配器校验 ref 必须是 `executions/exec-*.bin` 且无路径穿越。

## 5. 配置常量与上限

| 配置 | 值 | 位置 |
| --- | ---: | --- |
| 预览上限 | 65536 字节 | `domain::limits::PREVIEW_LIMIT_BYTES` / 生成 TS `PREVIEW_LIMIT_BYTES` |
| 单条预览事件文本上限 | 16384 字节 | `PREVIEW_EVENT_MAX_BYTES` |
| 正文分页上限 | 65536 字节 | `BODY_PAGE_MAX_BYTES` |
| 进度合并步长/间隔 | 32768 字节 / 100 ms | `PROGRESS_STEP_BYTES` / `PROGRESS_INTERVAL_MS` |
| 历史分页 | 默认 20，最大 50 | `DEFAULT_HISTORY_PAGE_SIZE` / `MAX_HISTORY_PAGE_SIZE` |
| 超时 | 默认 30000 ms，范围 1..300000 ms | `DEFAULT_TIMEOUT_MS` / `MIN_TIMEOUT_MS` / `MAX_TIMEOUT_MS` |
| URL / Header 行上限 | 8192 字节 / 256 行 | `MAX_URL_BYTES` / `MAX_HEADERS` |
| Path 参数行/值上限 | 64 行 / 2048 字节 | `MAX_PATH_PARAMS` / `MAX_PATH_PARAM_VALUE_BYTES` |
| Multipart 字段/文本/文件/总计上限 | 32 行 / 65536 / 2097152 / 4194304 字节 | `MAX_MULTIPART_FIELDS` / `MAX_MULTIPART_TEXT_BYTES` / `MAX_MULTIPART_FILE_BYTES` / `MAX_MULTIPART_TOTAL_FILE_BYTES` |
| Multipart 键/文件名上限 | 128 / 255 字节 | `MAX_MULTIPART_KEY_BYTES` / `MAX_FILE_NAME_BYTES` |
| Binary 正文上限 | 2097152 字节 | `MAX_BINARY_BODY_BYTES` |
| GraphQL 变量/操作名上限 | 262144 / 128 字节 | `MAX_GRAPHQL_VARIABLES_BYTES` / `MAX_GRAPHQL_OPERATION_NAME_BYTES` |

测试证据：`crates/apix-adapters/tests/integration.rs::large_response_has_bounded_preview_events_and_paged_blob_reads` 断言预览总量恰为 65536、单事件 ≤16384、事件数有界、progress 数量有界、2 MiB 正文分页重建一致、SQLite 体积远小于正文；`chunked_close_delimited_and_invalid_utf8_binary_responses_stream_correctly` 覆盖二进制/非法 UTF-8 与分块/无长度响应。

## 6. UI 断连/重连行为（M0-003 冻结语义）

- 执行在 Rust 后端任务中运行；`Channel` 发送失败（WebView 刷新/重载、窗口关闭或 UI 事件 sink 断开）被忽略，**不会取消后台执行**，执行继续读取/写入 Blob，终态仍写入 SQLite 历史与 Blob。`request_execute` 返回的 `executionId` 与已发事件不依赖 UI 接收。
- 测试证据：`crates/apix-adapters/tests/integration.rs::disconnected_ui_sink_does_not_cancel_execution_or_lose_history`（全程 sink 断开仍成功落历史与 Blob）与 `mid_stream_ui_disconnect_keeps_executing_and_persists_terminal_history_and_blob`（首个事件后 UI 通道断开，大正文继续执行完成，历史 `success`、`bodySizeBytes = 200000`、Blob 可按区间读取）。
- WebView 重载后的确定性行为：后端执行继续运行；**M0 明确不实现运行中事件重放或事件缓冲**——重载前的事件不会补发，重载后的 UI 通过 `workspace_open` + `history_list` 重新加载；已结束执行的终态以 SQLite 历史为唯一权威，正文通过 `execution_read_body` 分页读取（含取消产生的部分正文）。
- WebView 重载时若执行仍在运行：UI 不会自动重新附着实时事件流，也不会查询“运行中执行”状态；该执行完成后其历史记录与正文才会出现在历史中。恢复实时重连/运行中状态查询登记为后续风险（v0.1），不在本轮新增 IPC Command、事件缓冲或任何以 sleep/轮询伪装重连的机制。

## 7. 安全与错误

- 前端无任意 SQL、任意路径读写、任意网络 API；HTTP 只通过 `request_execute` 的受校验草稿经统一应用层发出，仅允许 `http/https` 绝对 URL。
- 历史摘要脱敏：URL 去掉 userinfo，敏感查询参数值替换为 `[REDACTED]`；敏感请求头（Authorization/Cookie/Set-Cookie/api-key/token/password/secret 等）值替换为 `[REDACTED]`；请求正文不进入历史或 SQLite。
- 响应正文只写入 `.apix/blobs/executions/<executionId>.bin`，SQLite 只存 `blob_ref` 与大小/状态/耗时/脱敏摘要；大正文测试确认 SQLite 体积不随正文增长。
- 传输错误只保存固定脱敏消息与错误码，不保存原始 URL 凭据或底层错误字符串。
- TLS 证书校验始终启用（生产默认信任库）；测试根证书只经 Rust 构造器 seam 注入，前端/环境变量/配置均无法关闭校验或指定任意 CA。
- `WORKSPACE_LOCKED` 与所有锁/存储错误消息均为固定文案（不含工作区绝对路径、sqlite 路径或锁文件内容）；`TLS_ERROR` 消息固定 `TLS handshake failed`，不包含证书、TLS 内部错误、URL query 或 Header 值。
- 变量未解析错误（`VARIABLE_UNRESOLVED`）仅包含字段路径与变量名/固定语法描述，不包含变量值、完整 URL 或 query 串；环境变量为明文 YAML（非 SQLite），只允许 `{{name}}` 本地插值，不导出到历史/日志/错误。
- 启动清理只删除严格匹配本应用模式（`.<base>.<32 lowercase hex>.tmp`、`exec-<safe id>.bin`）且未被历史引用的文件；引用读取失败时不删除任何 Blob；符号链接与不匹配的用户文件永不被清理。

## 8. UI 启动握手与事件归属契约（M0-002-R1）

`request_execute` 立即返回 `{ executionId }`，同时事件可能先于 Promise resolve 到达；前端冻结以下契约（`src/workbench.ts` + `src/App.tsx`）：

- **单活动上下文**：每个 Channel 回调绑定本地 `runId`，只作用于同一 `runId` 上下文；旧执行回调/迟到事件被忽略。新 Send 仅在上一上下文进入终态且 `request_execute` Promise 已 settle 后接受。
- **身份绑定**：`Starting` 阶段 `executionId = null`；首条到达的事件或 execute 返回值绑定 `executionId`；之后 `event.executionId` 不等于当前 ID 的事件忽略，重复/小于等于 `lastSequence` 的事件忽略，终态后事件忽略。
- **时序**：`Started` 先到 → 绑定 ID、`starting→running`，handshake 仍 pending；`execute` 后到 → 只置 handshake settled。`execute` 先到 → 绑定 ID、`starting→running`、settled；`Started` 后到保持 running。终态先到 → 直接终态，`execute` 后到不覆盖终态，只置 settled 后解锁下一次 Send。
- **取消**：点击取消只记录 `cancelRequested`，不改变 phase；ID 未知时排队，ID 到达（Started 或 execute 返回）后发送一次 `request_cancel`；重复点击在 intent/in-flight/终态下均被忽略。仅真实 `requested`/`alreadyRequested` 触发 `running→cancelling`；`alreadyFinished` 不伪造取消态，等待终态事件；`cancelled` 只由真实终态事件产生。`/hang-headers`（等待响应头）阶段取消同样走该路径。
- **异步保存/加载**（同属 UI 状态契约）：保存响应按 `draftContextRef` + `draftContentVersionRef` 决定是否覆盖草稿（新编辑只接受 id/baseRevision，保留内容与 Dirty）；`request_load` 响应按 `loadSeqRef` 丢弃过期选择；`workspace_open` 刷新按 `workspace_seq` 丢弃过期列表。
- 上述规则由 `src/workbench.test.ts`、`src/contract/client.test.ts`、`src/App.test.tsx` 与真实桌面 `/hang-headers`、`/stall-body` smoke 验证。

## 9. M0-003 加固契约与 UI 行为

- **错误码与契约**：仅新增 `WORKSPACE_LOCKED`（`retryable=true`，`Workspace is locked by another process`）与 `TLS_ERROR`（`retryable=false`，`TLS handshake failed`）；IPC 版本仍为 `"2"`、`formatVersion` 仍为 `1`、Command 数量不变、DTO 字段与事件 tagged union 不变。
- **工作区 OS 锁 / 事务恢复 / 临时文件清理**：见 `docs/workspace-format.md` 第 5、6 节（`.apix/workspace.lock`、`.apix/pending-tx.json`、恢复规则与严格 `.tmp` 模式）。
- **启动清理**：见 `docs/workspace-format.md` 第 7 节（`.apix/instance.lock` 非阻塞独占；锁被占用时跳过破坏性清理且不删除任何文件；清理失败记入 `CleanupReport.errors` 并由桌面宿主写 stderr，不阻止启动）。
- **UI TLS 文案与状态区分**：`errorText` 将 `TLS_ERROR` 映射为 `i18n.ts::tlsFailed`（中文“TLS 证书校验失败，未建立安全连接。”／英文 “TLS certificate verification failed; no secure connection was established.”），不再落入通用“网络传输失败”；`WORKSPACE_LOCKED` 映射为 `workspaceLocked`（中英文）。执行失败横幅显示 TLS 原因与 `(TLS_ERROR)`；响应摘要 chip 与历史列表 chip 在 `errorCode=TLS_ERROR` 时显示 `tlsFailedShort`（“TLS 错误”/“TLS error”，红色 failed 样式）；打开无正文的失败历史记录时展示其错误原因（不再只显示“没有正文”），不会显示为成功。
- **冲突确认框键盘可访问性**：`role="alertdialog"` 且 `aria-modal="true"`；打开时初始焦点落在安全选项“保留草稿（取消重新加载）”；`Escape` 等同保留草稿并关闭；`Tab`/`Shift+Tab` 在两个选项间循环、焦点不逃出对话框；关闭（保留草稿/确认重新加载）后焦点回到“重新加载最新版本”触发按钮；确认前不重载、不丢草稿的既有语义不变。
- **过期异步结果守卫**：`handleSave` 失败分支按 `draftContextRef` 过滤——保存 A 期间切到 B 后 A 的失败不会把错误横幅/字段错误显示到 B；`loadInitialWorkspace` 对 `workspaceSeqRef` 守卫 `finally` 的 loading 清理与 `loadHistory` 之后的步骤——过期刷新不会提前清除新请求的 loading，也不会覆盖新结果。`handleSave` 保存成功后的 `workspace_open` 列表刷新也继续使用 `workspaceSeqRef` 序号守卫。
- **`cancelling` 瞬态披露**：保持既有语义——`requested`/`alreadyRequested` 才进入 `cancelling`；终态事件可直接把 `running`（或 `cancelling`）置为 `cancelled`，不伪造 `cancelling` 帧、不加 sleep。`workbench.test.ts` 同时覆盖直接 `running→cancelled`（含 execute promise 尚未 settle 的终态先到场景）与 `cancelling` 路径（晚到 preview 保持 `cancelling`）。

## 10. V0.1-002 环境与变量契约

### 10.1 环境 Commands 语义

- 所有环境 Command 返回统一 `EnvironmentListResponse`（创建/更新/删除/切换后的最新列表与 `activeEnvironmentId`），便于前端原子刷新；错误统一 `ApiError` 五字段形状。
- `environment_list`：无参数；按 `apix.yaml` 顺序列出环境（每个含完整变量数组与 revision）及激活 id（可为 `null`）；每个变量 DTO 为 `{ key, enabled, valueKind: "plain"|"secret", value: string|null, secretRef: string|null, secretConfigured: boolean }`（secret 行 `value=null`、`secretConfigured` 由 Keychain 探测布尔得出，任何错误视为 `false`，不泄漏明文或细节）；开头重试清理账本。
- `environment_create`：`name` 去除首尾空白后 1..=128 字节、无控制字符（否则 `INVALID_INPUT` 字段 `name`）；生成 `env-<32hex>`，追加到列表末尾并设为激活环境。
- `environment_update`：`environmentId` 必须为合法 `env-` ID（否则 `INVALID_INPUT` 字段 `environmentId`）；`baseRevision` 必须存在且等于当前 revision，否则 `SAVE_CONFLICT`（`details.currentRevision` 为当前值，不写入任何字节）；`name` 与启用变量名校验同创建（`variables[i].key`）；plain 行必须有 `value` 且无 `secretRef`，secret 行必须无 `value` 且**不得由调用方提供 `secretRef`**（服务端按 `env/<envId>/<normalizedKey>` 推导，否则 `INVALID_INPUT` 字段 `variables[i].value` / `variables[i].secretRef`）；旧客户端省略 `valueKind` 默认 `plain`；成功后 revision 更新并返回列表（含最新 `secretConfigured`）。
- `environment_delete`：删除指定环境；若为激活环境则 `activeEnvironment` 回落为剩余列表第一个（否则 `null`）；删除最后一个环境后合法状态为 `environments: []` + `activeEnvironment: null`，重启不重建默认环境；不存在返回 `ENVIRONMENT_NOT_FOUND`；删除后 best-effort 级联清理该环境 Keychain 密钥（规范账号 + `env/<envId>/` 前缀），失败写入清理账本待后续列表调用重试。
- `environment_set_active`：目标必须存在且环境文件有效，仅原子更新 `apix.yaml`；不存在返回 `ENVIRONMENT_NOT_FOUND`。
- `environment_set_secret`：`environmentId` 合法且环境存在、`key` 为合法变量名且对应已保存的 secret 行（否则 `INVALID_INPUT` 字段 `key` / `ENVIRONMENT_NOT_FOUND`）；`value` 1..=4096 字节且不含 NUL/CR/LF（否则 `INVALID_INPUT` 字段 `value`）；写入/覆盖规范账号 `env/<envId>/<normalizedKey>`，返回列表只含 `secretConfigured` 状态，任何返回/错误/事件/存储均不回显明文；Keychain 不可用返回 `KEYCHAIN_UNAVAILABLE`。
- `environment_clear_secret`：同上定位；删除规范账号，密钥不存在时幂等成功；Keychain 不可用返回 `KEYCHAIN_UNAVAILABLE`。不提供读取环境密钥明文的 Command。
- 所有写操作持既有 `.apix/workspace.lock` 锁、原子替换文件、多文件创建/删除走 `.apix/pending-tx.json` 恢复（详见 `docs/workspace-format.md` 第 6.4、10 节）；列表/读取也执行 `prepare_workspace()` 旧工作区兼容迁移。

### 10.2 变量插值与错误

- 插值时机：`request_save` 在内容校验前、`request_execute` 在 `prepare_snapshot` 的 Resolve 阶段（先插值 → 方法大写 → 对解析后内容校验 → `resolve_url` 合并 query 并重新校验最终 URL）；仅使用当前激活环境的启用变量，按顺序首个同名 key 胜出，禁用行不参与，替换值不递归扫描。
- 扫描字段：URL、query key/value（含禁用行）、headers key/value（含禁用行）、JSON/Raw 的 body 文本、FormUrlEncoded 的 formFields key/value；转义 `\{{`/`\}}` 输出字面 `{{`/`}}`，未闭合/空名/非法名/未定义均返回 `VARIABLE_UNRESOLVED`（`retryable=false`）。
- 错误仅带字段路径与变量名（或固定语法描述），不携带变量值、完整 URL 或 query；保存/执行失败不产生请求发送、执行事件或历史记录。
- 保存始终写入原始模板（不写解析后的值）；执行快照解析后的 URL/Header 进入历史时沿用既有脱敏（query 值 `[REDACTED]`、敏感 Header 值 `[REDACTED]`），SQLite 不含环境变量值。
- 契约测试：`contract.rs` 环境 DTO 往返/命令常量/错误码与 TS 声明断言，`src-tauri/src/lib.rs` 5 个环境 Command 参数/返回/冲突/错误测试与未解析变量拦截测试，`src/contract/client.test.ts` 5 个 Command 参数键与错误透传测试，`crates/apix-adapters/tests/integration.rs::environment_crud_resolves_variables_per_active_environment_and_redacts_history` 端到端测试。

### 10.3 前端环境 UI 契约（无新增事件）

- 启动：`workspace_open` 成功后调用 `environment_list`；列表加载失败仅显示环境错误 Toast，不阻断工作区与请求加载。
- `src/contract/client.ts` 暴露 `environmentList()`、`environmentCreate({ name })`、`environmentUpdate(params)`、`environmentDelete({ environmentId })`、`environmentSetActive({ environmentId })`，唯一走 Tauri `invoke`；权限位于 `src-tauri/permissions/workspace.toml`。
- topbar 环境下拉：空列表显示“无环境”与“新建环境”入口（打开面板并聚焦新建输入框）；有环境显示下拉与“管理环境”非模态面板（`role="dialog"`）。
- 面板复用 `KeyValueEditor` 编辑变量；支持新建、重命名、还原、脏标记（环境未保存/环境已保存）、保存、删除确认；有未保存环境编辑时禁止切换/新建并提示先保存或还原。
- 删除确认沿用统一 Toast 的交互确认：`role="alertdialog"`、默认焦点在“取消删除”、`Tab`/`Shift+Tab` 循环、`Escape` 取消、关闭后焦点归还“删除环境”按钮，确认后应用后端返回的回落环境列表。
- 未解析变量：保存/发送失败时 `VARIABLE_UNRESOLVED` 字段 Toast 标题为“存在未解析的变量 / Unresolved variables”，仅列出字段路径与变量名；`ENVIRONMENT_NOT_FOUND` 与 `SAVE_CONFLICT` 映射本地化文案。
- 全部样式消费 `--apix-*` Token（`styles.guard.test.ts` 守护），800×600 下 topbar 与环境面板无裁切/溢出，中英文与明暗主题生效。

## 11. V0.1-003 认证与密钥契约

### 11.1 认证 Commands 语义

- 6 个认证 Command（`auth_list`、`auth_create`、`auth_update`、`auth_delete`、`auth_set_secret`、`auth_clear_secret`）全部返回最新 `AuthListResponse`，错误统一 `ApiError` 五字段形状。
- `auth_create`：只接收非敏感字段与 `type`；`name` 1..=128 字节无首尾空白/控制字符；`type` 与字段严格互斥（bearer 不接受 username/apiKey*，basic 必须带合法 `username`，apiKey 必须带合法 `apiKeyName` + `apiKeyLocation`）；SecretRef 由服务端按 `auth-<32hex>` 与 type 推导，不接受调用方传入引用或明文。成功返回列表（新项 `secretConfigured=false`）。
- `auth_update`：`authId` 必须合法（否则 `INVALID_INPUT` 字段 `authId`）；`baseRevision` 必填且等于当前 revision，否则 `SAVE_CONFLICT`（`details.currentRevision`）；不允许改 `type`（否则 `INVALID_INPUT` 字段 `type`）；可更新 `name`、basic `username`、apiKey `apiKeyName`/`apiKeyLocation`；不改变 SecretRef 账号，也不修改密钥值。
- `auth_delete`：删除配置并 best-effort 清理该配置名下 Keychain 密钥（规范账号 + `auth/<authId>/` 前缀匹配）；清理失败不阻塞删除，遗留写入 `.apix/keychain-cleanup.json` 并由后续 `auth_list` 重试（详见 `docs/workspace-format.md` §11）。
- `auth_set_secret`：写/覆盖一个认证配置的密钥。`value` 必须 1..=4096 字节且不含 NUL/CR/LF（否则 `INVALID_INPUT` 字段 `value`）；返回列表只含 `secretConfigured` 状态，**任何返回、错误、Toast、事件或存储均不回显明文**；Keychain 不可用返回 `KEYCHAIN_UNAVAILABLE`，不落盘、不降级。
- `auth_clear_secret`：删除密钥；密钥本就不存在时幂等成功；Keychain 不可用返回 `KEYCHAIN_UNAVAILABLE`。不提供 `auth_read_secret`；明文只在执行期 `prepare_snapshot` 内部读取并直接进入请求头/URL。
- `auth_list`：读取配置列表并探测每个配置的密钥状态（只保留布尔值）；开头会重试 `.apix/keychain-cleanup.json` 的遗留清理（`environment_list` 同样重试，账本同时接受 auth/env 前缀）。

### 11.2 请求 `authRef` 与执行注入

- `RequestDraft.authRef`（以及保存后的 `RequestDefinition.authRef`）：缺省/`null`/空字符串表示无认证；其他值必须是合法 `auth-<32hex>`（否则 `INVALID_INPUT` 字段 `authRef`）。保存与执行都要求引用的配置存在，悬空返回 `AUTH_NOT_FOUND`。
- **注入顺序**（`prepare_snapshot`）：变量插值 → 内容校验 → 认证 Header 冲突校验 → 读取 Keychain 密钥 → 注入 query/header → `resolve_url` 合并 query 并保序编码 → 构造 headers/body。认证在变量插值之后、`resolve_url` 之前生效。
- 注入规则：`bearer` → `Authorization: Bearer <token>`；`basic` → `Authorization: Basic base64(username:password)`（标准 Base64）；`apiKey` + `header` → `<apiKeyName>: <value>`；`apiKey` + `query` → 在既有 URL query 与启用的独立 query 行之后追加 `<apiKeyName>=<value>`，按既有 `resolve_url` 规则编码并保序。
- **Header 冲突（冻结契约 6）**：认证实际注入的 Header 名（`Authorization` 或 API Key 自定义头名）与用户手写同名且启用的 Header（忽略大小写）冲突时，保存校验与执行快照均返回 `INVALID_INPUT`，`fieldErrors[].field = "headers[i].value"`，`message = "Header conflicts with authentication"`；不静默覆盖、不静默追加；禁用行不冲突；API Key query 位置不与 Header 冲突。
- 密钥读取失败（`SECRET_NOT_FOUND` / `KEYCHAIN_UNAVAILABLE` / `STORAGE_ERROR`）在快照阶段直接返回错误：不发送请求、不产生 `started` 或任何执行事件、不写入历史。
- 注入值校验：Bearer/Header 值必须满足合法 Header 值字符（不含 CR/LF/NUL 等），否则 `INVALID_INPUT`（字段 `authRef`）；Basic 使用结构化编码避免头注入。

### 11.3 历史与存储脱敏（认证注入）

- 执行快照显式记录认证注入的 Header 名（含自定义 API Key 头名）与 query 名（含自定义 API Key 参数名）为敏感名；`finish_execution` 使用 `request_digest_with_redactions` 强制把这些名字的值替换为 `[REDACTED]`，因此即使自定义头/参数名不匹配通用敏感词表，历史 SQLite 也不会出现密钥明文；`ExecutionSnapshot` 的手写 `Debug` 同样对这些 Header/URL query/body 做脱敏（仅输出长度）。V0.1-004 起还额外记录解析出的全部 secret 明文值集合并做值替换（见 §12.3）。
- 密钥明文不进入任何 YAML、`apix.yaml`、SQLite、Blob、日志、历史、事件 payload、错误消息、导出或证据文件；认证文件只保存 SecretRef。Rust 集成测试 `execution_injects_bearer_basic_and_api_key_and_redacts_history_and_storage` 扫描工作区全部文件与 SQLite 断言零命中；桌面证据另做 grep 脱敏检查。

### 11.4 前端认证 UI 契约（无新增事件）

- 启动：`workspace_open` 成功后依次调用 `environment_list` 与 `auth_list`；认证列表加载失败只显示 `auth` 错误 Toast，不阻断工作区/请求/环境加载。
- `src/contract/client.ts` 暴露 `authList()`、`authCreate(params)`、`authUpdate(params)`、`authDelete({ authId })`、`authSetSecret({ authId, value })`、`authClearSecret({ authId })`，唯一走 Tauri `invoke`；权限位于 `src-tauri/permissions/workspace.toml`。
- 请求标签栏右侧提供“请求认证”下拉（`无认证` + 全部认证配置）以及“管理认证”按钮；选择会写入草稿 `authRef` 并标记未保存。
- 认证面板（`role="dialog"`，`aria-label` 认证配置）支持：列表（名称、类型徽标、密钥状态“已设置/未设置”）、新建（名称 + bearer/basic/apiKey 与对应非敏感字段）、编辑重命名（可改 basic username / apiKey 名称与位置，`type` 只读）、删除（走统一 Toast 交互确认）、密钥输入（`type="password"`，保存后立即清空输入并仅显示状态，永不回显明文；支持覆盖更新与清除）。面板可通过关闭按钮或 `Escape` 关闭；与顶栏环境面板互斥打开。
- 删除认证确认复用统一 Toast 交互确认：`key = "auth-confirm"`、`role="alertdialog"`、默认焦点在“取消删除”、`Tab`/`Shift+Tab` 循环、`Escape` 取消、关闭后焦点归还触发删除按钮；确认删除成功后若当前草稿 `authRef` 指向被删配置则清空选择并标记未保存。
- 错误文案：`errorText` 将 `AUTH_NOT_FOUND`、`KEYCHAIN_UNAVAILABLE`、`SECRET_NOT_FOUND` 映射为本地化文案；保存/发送返回的 `INVALID_INPUT` 字段错误中 `Header conflicts with authentication` 在 Toast 中本地化为“请求头与认证注入冲突 / Header conflicts with authentication”；`SAVE_CONFLICT` 复用认证保存冲突文案并刷新列表。
- 全部样式消费 `--apix-*` Token（`styles.guard.test.ts` 守护），800×600 下认证下拉与面板无裁切/重叠，中英文与明暗主题生效。
- 契约/UI 测试：`contract.rs` 认证 DTO 往返/互斥/TS 声明断言；`src-tauri/src/lib.rs::auth_commands_map_params_results_conflicts_and_errors`；`src/contract/client.test.ts` 6 个 Command 参数键与错误透传；`src/toast.test.ts` 认证确认 Toast 保护；`src/App.test.tsx` 的 V0.1-003 测试块（列表/新建/重命名/删除确认与焦点归还、密钥状态与不回显、更新/清除、请求认证下拉、冲突与错误文案、中英文）。

## 12. V0.1-004 敏感环境变量契约（向后兼容扩展）

### 12.1 DTO 与 Commands（IPC `"2"`、`formatVersion: 1` 不变）

- `EnvironmentVariableKind = "plain" | "secret"`；`EnvironmentVariable { key, enabled, valueKind, value: string | null, secretRef: string | null, secretConfigured: boolean }`。`Environment.variables` 与 `EnvironmentUpdateParams.variables` 由 `KeyValue[]` 扩展为 `EnvironmentVariable[]`：旧字段 `key/enabled/value` 语义对 plain 行保持不变，新字段为增量；旧 JSON 缺 `valueKind` 默认 `plain`。
- 新增 2 个 Command：`environment_set_secret`（`EnvironmentSetSecretParams { environmentId, key, value }`）与 `environment_clear_secret`（`EnvironmentClearSecretParams { environmentId, key }`），均返回最新 `EnvironmentListResponse`；已加入 `permissions/workspace.toml`。
- 不提供 `environment_read_secret`/批量导出明文入口；远端事件 tagged union 未改。新增可选字段不改变既有 Command 参数/返回形状；`EnvironmentUpdateParams` 反序列化旧载荷（缺 `valueKind`/`secretRef`/`secretConfigured`）保持兼容。
- 契约测试：`contract.rs::environment_contract_roundtrips_domain_lists_and_keeps_legacy_open_shape`、`environment_secret_contract_exposes_command_params_types_and_rejects_bad_refs`；`src-tauri/src/lib.rs::environment_secret_commands_map_params_statuses_and_errors`；`src/contract/client.test.ts` 2 个新 Command 参数键断言。

### 12.2 解析与失败语义

- `request_save`/`request_execute` 共用变量解析：plain 与 V0.1-002 完全一致；secret 变量仅在 `{{name}}` 实际引用时从 Keychain 读取（`KeychainPort::get_secret(secretRef.account())`，仅内存），未引用不读取；引用点覆盖 URL/query key+value/header key+value/body 文本/formFields，插值后对 URL 重新校验。
- secret 读取失败返回 `SECRET_NOT_FOUND`（`Secret was not found`）/`KEYCHAIN_UNAVAILABLE`（`OS keychain is unavailable`）/`STORAGE_ERROR`，`retryable=false`，错误消息/字段均不含 secret 值或整段 URL；保存与执行两处拦截，不发送、不产生执行事件或历史。

### 12.3 脱敏（敏感值集合 + 既有强制名）

- `ExecutionSnapshot` 新增 `sensitive_values`（本次解析出的全部 secret 明文值，含认证密钥），仅内存用于脱敏，手写 `Debug` 不输出该集合且对 URL/Header 应用值替换；`request_digest_with_redactions(..., sensitive_values)` 在 `finish_execution` 中对 URL（含 percent-encoded 的 query/path/fragment）、Header key/value 替换敏感值，并保留 `sensitive_headers`/`sensitive_queries` 强制名整值替换。
- 错误消息、事件 payload、历史摘要、SQLite、YAML、Blob、日志与证据不得出现 secret 明文；UI 写入密钥成功后清空输入，仅显示 `secretConfigured` 对应的“已设置/未设置”。

### 12.4 前端环境 secret UI 契约（无新增事件）

- 环境面板变量编辑器每行支持 `valueKind` 切换（plain/secret）；plain 行沿用文本值输入；secret 行为 `type="password"` 输入框 + `保存密钥`/`清除密钥` + 锁标识 + 状态徽标（已设置 success 语义色 / 未设置 muted，均使用 `--apix-*` Token）；输入为空禁用保存、未设置禁用清除、环境未保存时禁用密钥操作并提示先保存环境；写入成功清空输入且永不回显明文；支持覆盖更新、清除与错误 Toast。
- 删除含 secret 变量的环境时确认 Toast 文案说明会清理系统 Keychain 密钥，交互沿用 `env-confirm`（`role="alertdialog"`、安全默认焦点取消、Tab 循环、Escape、焦点归还）。
- 启动仍为 `workspace_open` → `environment_list` → `auth_list`；`src/contract/client.ts` 新增 `environmentSetSecret`/`environmentClearSecret`；i18n 中英文覆盖新控件/状态/错误文案；`styles.guard.test.ts` 守护通过。

## 13. V0.1-005 集合树契约（IPC `"2"` / formatVersion `1` 不变）

- **新增 Command（8 个）**：`collection_create`、`collection_update`、`collection_delete`、`folder_create`、`folder_update`、`folder_delete`、`tree_move`、`request_delete`。除 `request_save` 继续返回 `RequestDefinition` 外，8 个新增 Command 均返回最新 `WorkspaceOpenResponse`，供前端一次原子刷新树与请求摘要。Command 已加入 Rust 契约常量、`src-tauri/build.rs` 清单、`src-tauri/permissions/workspace.toml`、`src/contract/client.ts` 与 Rust/前端契约测试。
- **DTO 扩展**：
  - `CollectionNode = { kind: "folder"; id; name; children: CollectionNode[] } | { kind: "request"; requestId }`
  - `CollectionSummary { id, name, revision: string | null, nodes: CollectionNode[], requestIds: string[] }`（`requestIds` 保留并按 `nodes` DFS 前序派生）
  - `RequestPlacement { collectionId, parentFolderId: string | null, index: number | null, baseRevision: string | null }`
  - `RequestSaveParams { draft, placement?: RequestPlacement }`（缺省保持旧行为；提供时仅允许 `draft.id == null`）
  - `RequestDraft` / `RequestDefinition` / `RequestSummary` 新增可选 `name?: string`；旧载荷不传可正常反序列化，缺失即无名称。
  - `CollectionCreateParams { name }`、`CollectionUpdateParams { collectionId, name, baseRevision }`、`CollectionDeleteParams { collectionId }`、`FolderCreateParams { collectionId, parentFolderId, name, baseRevision }`、`FolderUpdateParams { collectionId, folderId, name, baseRevision }`、`FolderDeleteParams { collectionId, folderId, baseRevision }`、`TreeMoveParams { collectionId, nodeKind: "folder"|"request", nodeId, targetParentFolderId, targetIndex, baseRevision }`、`RequestDeleteParams { requestId }`。
- **`tree_move` 语义**：同一集合内移动；`targetIndex` 先移除被移动节点、再按目标父节点剩余子项 0-based 插入，`targetIndex == 目标剩余子项数` 为末尾；越界 `INVALID_INPUT`（字段 `targetIndex`）。禁止移入自身/后代、重复引用、超深度；无跨集合移动；不提供自动排序。
- **集合/文件夹/请求约束**：集合 ID `col-<32hex>`（兼容 `col-default`）、文件夹 ID `fld-<32hex>`（服务端生成）、请求 ID `req-`；名称去除首尾空白后 1..=128 字节、无控制字符；单集合最多 5000 节点，文件夹最大嵌套深度 8。`collection_delete` 仅允许空集合且工作区至少保留一个集合；`folder_delete` 仅允许空文件夹；非空删除返回 `INVALID_INPUT`（字段 `collectionId`/`folderId`）。
- **新增错误码**：`COLLECTION_NOT_FOUND`（`Collection was not found`）、`FOLDER_NOT_FOUND`（`Folder was not found`），均 `retryable=false`；非法输入统一 `INVALID_INPUT`；并发冲突 `SAVE_CONFLICT`（`details.currentRevision` 为当前 revision，旧集合为 `"null"`）；请求不存在沿用 `REQUEST_NOT_FOUND`；存储/恢复失败 `STORAGE_ERROR`；锁冲突 `WORKSPACE_LOCKED`。
- **安全与架构**：domain 不依赖 Tauri/适配器；Application 仅调用 `WorkspaceRepository` 端口；React 仅经 `src/contract/client.ts` Tauri Command 访问；不引入任意路径/SQL/网络能力与新依赖。

## 14. V0.1-006 Saved Example 契约（IPC `"2"` / formatVersion `1` 不变）

- **新增 Command（4 个）**：`example_list`、`example_load`、`example_save`、`example_delete`。Command 常量与参数/返回 DTO 进入 Rust `contract.rs`、`src/contract/generated.ts`、`src-tauri/build.rs` 清单、`src-tauri/permissions/workspace.toml`、`src/contract/client.ts`（`exampleList/exampleLoad/exampleSave/exampleDelete`）、Rust/前端契约测试。不修改任何既有 Command 的参数/返回形状、`WorkspaceOpenResponse`、`RequestDraft/Definition/Summary`、`collection.yaml`/`apix.yaml` 字段语义；不新增任何 `ExecutionEvent` 类型。

| Command | 参数 | 成功返回 | 关键错误 |
| --- | --- | --- | --- |
| `example_list` | `ExampleListParams { requestId }` | `SavedExampleListResponse` | `INVALID_INPUT`、`REQUEST_NOT_FOUND`、`STORAGE_ERROR`（只读，不创建目录/不写字节） |
| `example_load` | `ExampleLoadParams { requestId, exampleId }` | `SavedExample` | `EXAMPLE_NOT_FOUND`、`REQUEST_NOT_FOUND`、`INVALID_INPUT`、`STORAGE_ERROR`（只读） |
| `example_save` | `ExampleSaveParams { draft: SavedExampleDraft }` | `SavedExample` | `INVALID_INPUT`、`REQUEST_NOT_FOUND`、`EXAMPLE_NOT_FOUND`、`SAVE_CONFLICT`、`AUTH_NOT_FOUND`、`VARIABLE_UNRESOLVED`、`SECRET_NOT_FOUND`、`KEYCHAIN_UNAVAILABLE`、`WORKSPACE_LOCKED`、`STORAGE_ERROR` |
| `example_delete` | `ExampleDeleteParams { requestId, exampleId }` | `SavedExampleListResponse` | `EXAMPLE_NOT_FOUND`、`REQUEST_NOT_FOUND`、`INVALID_INPUT`、`WORKSPACE_LOCKED`、`STORAGE_ERROR` |

- **新增 DTO（camelCase）**：
  - `SavedExampleRequest { method, url, query: KeyValue[], headers: KeyValue[], bodyKind: BodyKind, body, formFields: KeyValue[], preRequestScript: string|null, postResponseScript: string|null, timeoutMs: DecimalU64, authRef: string|null }`
  - `SavedResponseHeader { key, value }`
  - `SavedExampleResponse { status: number, headers: SavedResponseHeader[], body, bodyTruncated: boolean, bodyInvalidUtf8: boolean, bodyBytes: DecimalU64, durationMs: DecimalU64|null }`
  - `SavedExampleSummary { id, requestId, name, revision, order: number, responseStatus: number|null }`
  - `SavedExampleListResponse { requestId, examples: SavedExampleSummary[] }`
  - `SavedExample { formatVersion: number, id, requestId, revision, order: number, name, request: SavedExampleRequest, response: SavedExampleResponse|null }`
  - `SavedExampleDraft { id: string|null, requestId, name, request: SavedExampleRequest, response: SavedExampleResponse|null, baseRevision: string|null }`
  - 参数 DTO：`ExampleListParams { requestId }`、`ExampleLoadParams { requestId, exampleId }`、`ExampleSaveParams { draft }`、`ExampleDeleteParams { requestId, exampleId }`
- **新增错误码**：`EXAMPLE_NOT_FOUND`（`retryable=false`，固定脱敏消息 `Saved example was not found`）。`SAVE_CONFLICT` 复用既有五字段 `ApiError`，`details.currentRevision` 为当前 revision（新建冲突为 `"null"`）。`timeoutMs/bodyBytes/durationMs` 继续遵循 `DecimalU64` 线格式（规范十进制字符串，拒绝数字/前导零/溢出）。
- **语义**：`example_list` 按 `order` 升序、同序按 `id` 升序返回摘要，只读路径在目录枚举后跳过被并发删除而消失的条目（避免整表失败）；`example_load` 返回完整请求/响应快照；`example_save` 新建要求 `id=null, baseRevision=null` 且生成新 `ex-*`/`rev-*`/末尾 `order`，更新要求合法 `id`、`baseRevision` 匹配当前 revision 并保留 `order`、禁止改变 `requestId`；请求内容在 Application 复用 `request_save` 的解析后校验流水线并保存未解析模板，存储层只做与变量解析无关的结构校验（允许 `{{payload}}` Body、动态 Header 名/值、模板 URL）；响应头校验（合法 token key、无 CR/LF/NUL 的 value、≤256 个、总字节 ≤65536）先于敏感头脱敏，敏感头（大小写不敏感）替换为 `[REDACTED]`；`response.body` 上限 262144 字节、`status` 100..=599；`example_delete` 返回删除后的最新列表。`request_delete` 提交点后级联删除请求文件与 `<requestId>/` 示例目录，失败保留 `pending-tx.json` 供下次 `open` 重试。
- **契约测试**：`contract.rs::saved_example_contract_roundtrips_dtos_decimals_and_commands`；`domain.rs::saved_example_ids_names_validation_and_response_redaction`；`crates/apix-adapters/tests/examples.rs`（13 项，覆盖旧工作区字节不变、CRUD/排序/同名/复制、并发冲突、校验、文件中严格解析、200 上限、级联与恢复、空集合删除、变量模板保存/list/load/重启、并发 list/delete、响应 Header 校验与脱敏顺序）；`apix-adapters` 单元测试 `example_list_skips_entries_removed_after_directory_enumeration`；`src-tauri/src/lib.rs::example_commands_map_params_results_conflicts_and_errors` 与 `build_manifest_and_permission_files_list_all_commands`；`src/contract/client.test.ts` 4 个 Command 参数键/返回值/错误透传。`IPC_CONTRACT_VERSION` 仍为 `"2"`，`WORKSPACE_FORMAT_VERSION` 仍为 `1`。

## 15. V0.1-007 请求编辑器与响应工作区契约（IPC `"2"` / formatVersion `1` 不变）

- 与 §1 的「V0.1-007 向后兼容扩展」一致：不新增 Command 与 `ExecutionEvent`，仅扩展现有请求/示例快照 DTO 与前端本地响应视图；`request_execute` 事件流、`execution_read_body` 分页、`history_*` 形状未变。
- **请求编辑 UI 契约**：Params 页拆为查询参数与 Path 参数（检测 `:name`/`{name}` 占位符、显示缺失提示与“添加缺失项”）；Headers 页提供 Bulk Edit 对话框（解析错误本地化、Escape/应用/取消、应用后保留 enabled 语义）；Body 页提供 8 种 `BodyKind`（无/JSON/Text/XML/GraphQL/Form（multipart）/URL Encoded/Binary），切换模式保留各模式草稿；Binary 单文件选择/清除与 2 MiB 上限、multipart 文本/文件行（选择/清除/启用/删除/添加/总计 4 MiB）、GraphQL Query/Variables/Operation Name 与长度限制、XML/Text/JSON 文本域。全部样式消费 `--apix-*` Token，`styles.guard.test.ts` 新增 BUG-001 根容器/窗口约束断言。
- **响应工作区 UI 契约**：响应正文工具栏提供 原文/格式化（仅 JSON 可格式化）/预览（仅 `text/html` 或 `application/xhtml+xml`）、搜索（计数、上一处/下一处、清除）、过滤行（显示行数/空结果）、自动换行、下载与保存响应。预览使用 `sandbox=""` iframe + `srcDoc` CSP：`default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:; form-action 'none'; base-uri 'none'; frame-src 'none'; object-src 'none'; script-src 'none'`，禁止脚本/表单/外部网络；搜索/过滤在响应来源或正文变化时重置。下载：实时/历史响应分页读取 `execution_read_body` 并拼接为 Blob（>64 MiB 禁用并提示），文件名优先安全化解析 `Content-Disposition`、再 URL 最后路径段、回退 `response-<status>`；示例响应只下载已保存预览文本并在按钮/Toast 明确说明截断状态；不引入任意本地路径写入。响应工具栏“保存响应”复用 `example_save`，仅对实时 completed 且有状态码的响应启用，对话框标题“保存当前响应为用例”，请求快照来自当前草稿、响应快照沿用 V0.1-006 截断/非法 UTF-8 标志与脱敏；已有响应示例行的保存响应仍走安全覆盖确认 Toast。
- **BUG-001 窗口稳定性**：前端根 `html, body, #root` 固定 `width/height:100%`、`min-width/min-height:0`、`overflow:hidden`；`.apix-app` 限制 `max-width/max-height:100%` 且 `min-*:0`；不调用任何窗口 `resizeTo/setSize/setMinSize/LogicalSize/PhysicalSize/innerSize().setSize`；`src-tauri/tauri.conf.json` 保留 `minWidth: 800 / minHeight: 600`。`styles.guard.test.ts` 守卫这些约束，真实 Windows 11 + WebView2 以 Win32 `GetWindowRect/GetClientRect/SetWindowPos` + WebView `innerWidth/innerHeight/scroll*` 验证 800×600/960×600/1280×800 多操作前后窗口外框与 WebView 视口不变。
- **测试与证据**：`src/requestBuilder.test.tsx`（6 项：Path/Bulk Edit、8 种 Body 与独立草稿/文件限制/GraphQL、预览 CSP/搜索高亮定位/过滤联动/换行重置、分页下载与示例预览/文件名安全化/64 MiB 禁用、响应保存与失败保留/历史禁用、新建/切换请求/示例加载清缓存）；`src/workbench.test.ts`、`src/responseFormat.test.ts`（含 Search 匹配与预览导航消毒）、`src/styles.guard.test.ts` 增量；`docs/reviews/evidence/V0.1-007-desktop-smoke.json`（184/184 checks PASS，117 个 BUG-001 原生步骤，17 张截图，`consoleErrors=[]`、`exceptions=[]`）。

## 16. V0.1-008 变量作用域与动态变量契约（IPC `"2"` / formatVersion `1` 不变）

- **边界**：不新增 IPC 版本、不引入 v2 信封、不新增 `ExecutionEvent` 类型、不新增错误码（复用 `INVALID_INPUT`/`SAVE_CONFLICT`/`STORAGE_ERROR`/`WORKSPACE_LOCKED`/`COLLECTION_NOT_FOUND`/`VARIABLE_UNRESOLVED`）；新增 4 个 Command 与变量作用域 DTO，并对现有请求/示例 Command 做可选参数向后兼容扩展。
- **新增 Command（4 个）**：`globals_load`、`globals_update`、`collection_variables_load`、`collection_variables_update`。Command 常量/DTO 同步进入 Rust `contract.rs`、`src/contract/generated.ts`、`src-tauri/src/lib.rs`（注册与薄 wrapper）、`src-tauri/build.rs`、`src-tauri/permissions/workspace.toml` 与 `permissions/autogenerated/<command>.toml`、`src/contract/client.ts`（`globalsLoad/globalsUpdate/collectionVariablesLoad/collectionVariablesUpdate`）与契约测试。

| Command | 参数 | 成功返回 | 关键错误 |
| --- | --- | --- | --- |
| `globals_load` | 无 | `PlainVariableScope` | `STORAGE_ERROR`、`WORKSPACE_LOCKED`（只读；缺失返回空变量/revision null，不创建文件） |
| `globals_update` | `GlobalsUpdateParams { variables: KeyValue[], baseRevision: string\|null }` | `PlainVariableScope` | `INVALID_INPUT`、`SAVE_CONFLICT`、`STORAGE_ERROR`、`WORKSPACE_LOCKED` |
| `collection_variables_load` | `CollectionVariablesLoadParams { collectionId }` | `PlainVariableScope` | `COLLECTION_NOT_FOUND`、`INVALID_INPUT`、`STORAGE_ERROR`（只读；缺失返回空/revision null） |
| `collection_variables_update` | `CollectionVariablesUpdateParams { collectionId, variables: KeyValue[], baseRevision: string\|null }` | `PlainVariableScope` | `INVALID_INPUT`、`COLLECTION_NOT_FOUND`、`SAVE_CONFLICT`、`STORAGE_ERROR`、`WORKSPACE_LOCKED` |

- **新增 DTO（camelCase）**：
  - `PlainVariableScope { variables: KeyValue[], revision: string|null }`
  - `GlobalsUpdateParams { variables: KeyValue[], baseRevision: string|null }`
  - `CollectionVariablesLoadParams { collectionId: string }`
  - `CollectionVariablesUpdateParams { collectionId: string, variables: KeyValue[], baseRevision: string|null }`
- **既有 DTO 向后兼容扩展**：
  - `RequestDraft`、`RequestDefinition`、`SavedExampleRequest` 新增 `variables: KeyValue[]`；旧载荷缺省默认 `[]`（serde default），空数组在 YAML 中省略。`RequestDraft/Definition` 与 `SavedExampleRequest` 的字段转换双向保留顺序/重复/disabled 行。
  - `RequestSaveParams` 新增可选 `temporaryVariables?: KeyValue[]`（缺省 `[]`）；`RequestExecuteParams` 新增可选 `collectionId?: string|null` 与 `temporaryVariables?: KeyValue[]`（缺省 `null`/`[]`）；`ExampleSaveParams` 新增可选 `temporaryVariables?: KeyValue[]`（缺省 `[]`）。旧调用缺字段保持兼容；`RequestExecuteParams.collectionId` 用于新请求/无 requestId 草稿，已有 requestId 按请求所属集合定位。
  - `SAVE_CONFLICT` 响应复用既有五字段 `ApiError`，`details.currentRevision` 为当前 revision 字符串（文件不存在时为 `"null"`）；变量作用域冲突不写任何字节、保留调用方草稿语义。
- **解析与校验契约**：五层固定优先级 `Temporary > 当前 Environment > Request > Collection > Global`，同层首个 enabled 同名行生效、disabled 保留不参与、高作用域完整遮蔽低作用域；`request_save`/`example_save`/`request_execute` 共用同一装配/解析路径，保存与 Example 校验使用确定性动态值，执行使用真实动态值并在单次解析内缓存同一动态 token。Environment secret 仅在赢得优先级且被引用时读取 Keychain，读出值进入脱敏集合；Temporary 值仅本次调用有效并进入脱敏集合，不写回工作区/历史/日志。错误只含变量名/字段路径/固定本地化描述。
- **前端 UI 契约**：顶栏“变量”按钮打开 `#variables-panel`（Route A Token 样式，固定右上浮层，不撑大文档 scrollWidth/scrollHeight），与 Environment/Auth/Example 面板互斥；面板含 Environment 摘要与“管理环境”入口、Globals/Collection/Request/Temporary 四个作用域分区、Globals/Collection 独立草稿/Save/Revert/冲突保留+Reload（`baseRevision` 乐观并发）、Request 直接编辑 `draft.variables` 随主 Save 并置 dirty、Temporary 会话内存编辑/清空不置 dirty、只读“生效顺序”摘要（Environment secret 只显示已设置/未设置，不显示值）与 5 个动态变量可复制引用。关闭面板或切换作用域存在未保存 Globals/Collection 草稿时使用统一交互 Toast（key `variables-confirm`，`role="alertdialog"`、默认焦点“保留草稿”、Tab 循环、Escape 取消、焦点归还；取消保留草稿）。Collection 作用域状态绑定 `collectionId` 与独立 load/save 代次：未保存 Collection 草稿时切换 active collection（树点击、键盘 Enter、新建请求）、刷新工作区、关闭面板/切换作用域或切换其他面板均先走同一 `variables-confirm` 安全确认；取消保留原集合与草稿并中止导航，确认后丢弃并加载目标集合；目标加载前不显示旧集合行，加载失败显示目标集合空态；保存响应仅在当前集合 ID 与保存代次均未变化时应用，旧响应与 `finally` 均按代次丢弃。收到 `VARIABLE_UNRESOLVED` 时前端切到对应参数/Headers/Body 页签、聚焦第一项字段并临时高亮，Toast 列出变量名与本地化字段描述；secret 明文不进入面板 DOM/Toast。
- **测试与证据**：`contract.rs::variable_scope_contracts_defaults_commands_and_typescript_bindings`；`src-tauri/src/tests/variable_command_tests.rs::variable_scope_commands_map_params_results_conflicts_and_temporary_params`、`build_manifest_and_permission_files_list_all_commands`；`src/contract/client.test.ts` 变量作用域 Command 参数/返回/错误映射；`src/variables.test.tsx`（13 项：面板四区/环境摘要/生效顺序/动态名、Globals/Collection 保存/冲突/Revert/重载、未保存关闭与切换安全确认、Request dirty 随主保存、Temporary 跨请求/清空/工作区重载清空、本地 key 校验/未知动态错误、8 类字段未解析切页聚焦高亮与零网络/无 secret）；`src/variablesCollection.test.tsx`（5 项 C1 跨集合回归：A dirty 点 B 确认取消/确认、键盘 Enter、A/B 在途保存丢弃旧响应、B 加载失败不显示 A、工作区刷新守卫、关闭重开在途保存）；`src/features/variables/collectionScope.test.ts`、`validation.test.ts`、`src/features/toast/toastHelpers.test.ts`（抽象纯函数直接单测）；`docs/reviews/evidence/V0.1-008-desktop-smoke.json`（R1 最终源码 171 项真实桌面 checks：phase1 105 + R1 跨集合/真实 OS 锁在途保存 16 + restart1 25 + restart2 25，19 张截图，两次重启，`consoleErrors=[]`、`exceptions=[]`）。

## 17. V0.1-009 网络设置与 Cookie Jar 契约（IPC `"2"` / formatVersion `1` 不变）

- **边界**：不新增 IPC 版本、不新增 `ExecutionEvent` 类型、不新增错误码（复用 `INVALID_INPUT`/`SAVE_CONFLICT`/`STORAGE_ERROR`/`WORKSPACE_LOCKED`/`TLS_ERROR`）；新增 6 个 Command 与网络 DTO，对请求/Example DTO 做可选 `network` 向后兼容扩展。
- **新增 Command（6 个）**：`network_load`、`network_update`、`network_certificate_set`、`network_certificate_clear`、`cookie_jar_list`、`cookie_jar_clear`。同步 Rust `contract.rs`/`contract/network.rs`、`src/contract/generated.ts`、`src-tauri/src/{lib,network}.rs`、`src-tauri/build.rs`、`src-tauri/permissions/workspace.toml` + `permissions/autogenerated/<command>.toml`、`src/contract/client.ts` 与 Rust/前端契约测试。

| Command | 参数 | 成功返回 | 关键错误 |
| --- | --- | --- | --- |
| `network_load` | 无 | `NetworkLoadResponse { revision: string\|null, settings: NetworkSettings, certificates: { caConfigured, clientIdentityConfigured } }` | `STORAGE_ERROR`（只读；缺失返回默认值 + revision null，不创建/不取写锁） |
| `network_update` | `NetworkUpdateParams { settings: NetworkSettings, baseRevision: string\|null }` | `NetworkLoadResponse` | `INVALID_INPUT`（字段级）、`SAVE_CONFLICT`（`details.currentRevision` 为当前 revision 或 `"null"`）、`STORAGE_ERROR`、`WORKSPACE_LOCKED` |
| `network_certificate_set` | `NetworkCertificateSetParams { kind: "ca"\|"clientIdentity", pem: string }` | `NetworkCertificateStatus { caConfigured, clientIdentityConfigured }` | `INVALID_INPUT`（非空/≤64 KiB/UTF-8/PEM 标记；不回显 PEM） |
| `network_certificate_clear` | `NetworkCertificateKindParams { kind: "ca"\|"clientIdentity" }` | `NetworkCertificateStatus` | `INVALID_INPUT`（kind 非法；未配置视为已清除） |
| `cookie_jar_list` | 无 | `CookieJarListResponse { cookies: CookieView[] }` | `STORAGE_ERROR`（仅内存视图，不落盘） |
| `cookie_jar_clear` | `CookieJarClearParams { domain: string\|null }` | `CookieJarListResponse` | `INVALID_INPUT`（domain 为空/超过 253 字节）、`STORAGE_ERROR` |

- **新增 DTO（camelCase）**：
  - `NetworkProxyMode = "none" | "custom"`、`RequestNetworkProxyMode = "inherit" | "direct"`
  - `NetworkRetrySettings { maxAttempts: number, backoffMs: DecimalU64, maxBackoffMs: DecimalU64, jitter: boolean, totalDeadlineMs: DecimalU64|null, allowNonIdempotent: boolean }`
  - `NetworkTlsSettings { insecureSkipVerify: boolean }`、`NetworkProxySettings { mode, url: string|null, noProxy: string[] }`、`NetworkCookieJarSettings { enabled, domainsAllowlist: string[] }`
  - `NetworkSettings { followRedirects, maxRedirects: number, preserveMethodOnRedirect, preserveAuthorizationOnCrossHost, removeRefererOnRedirect, retry, tls, proxy, cookieJar }`
  - `RequestNetwork { followRedirects?, maxRedirects?: number, preserveMethodOnRedirect?, preserveAuthorizationOnCrossHost?, removeRefererOnRedirect?, retryMaxAttempts?: number, retryAllowNonIdempotent?, tlsInsecureSkipVerify?, cookieJarDisabled?, proxyMode?: "inherit"|"direct" }`
  - `NetworkLoadResponse`、`NetworkUpdateParams`、`NetworkCertificateKind = "ca"|"clientIdentity"`、`NetworkCertificateSetParams`、`NetworkCertificateKindParams`、`NetworkCertificateStatus`
  - `CookieView { domain, path, name, valueMasked, secure, httpOnly, sameSite: string|null, hostOnly, expiresAt: UtcTimestamp|null }`、`CookieJarListResponse`、`CookieJarClearParams`
- **既有 DTO 向后兼容扩展**：`RequestDraft`、`RequestDefinition`、`SavedExampleRequest` 新增可选 `network?: RequestNetwork`（缺省无覆盖=继承；空对象在请求 YAML 中省略；显式 `false`/`0` 保留）。`timeoutMs`、`retry` 毫秒在线格式继续使用 `DecimalU64` 字符串；Cookie `expiresAt` 使用 `UtcTimestamp`。
- **语义与脱敏**：`network_update` 复用 `.apix/workspace.lock`、进程内互斥、`prepare_workspace()`、原子写与乐观并发；`network_load`/`cookie_jar_list` 不创建任何文件。证书 PEM 只驻留当前工作区会话内存，响应仅返回布尔配置状态；PEM 解析/身份构建失败在执行时映射固定 `TLS_ERROR`（`TLS handshake failed`），不泄漏 PEM/私钥。Cookie Jar 只在进程内按工作区保存，`CookieView.valueMasked` 固定 `••••`，不返回原始 value；执行请求中的 Jar Cookie 不进入快照/历史摘要，手动 `Cookie` 与 `Set-Cookie` 保持既有强制脱敏；Cookie 值不进入日志、错误、YAML、SQLite、Blob、历史或证据。工作区重启/切换或显式清除后会话证书与 Cookie Jar 清空。
- **前端 UI 契约**：顶栏“网络”按钮打开 `#network-panel`（Route A Token、固定右上浮层、Escape 关闭、焦点归还），与变量/环境/Auth/Example 面板互斥；包含重定向/重试/TLS 校验（持续风险提示）/CA 与客户端证书 PEM 文件选择（只显示已配置/未配置与清除，标注仅本次会话有效）/代理/Cookie Jar 开关与域名白名单；Save/Revert、乐观冲突保留草稿+Reload；关闭/切换面板/刷新工作区未保存草稿复用统一 Toast 焦点/键盘契约（key `network-confirm`）；Cookie Jar 表格仅显示脱敏值，支持按域名清除与清除全部，并在打开面板与执行终态刷新。请求编辑器新增“网络”页签，提供继承/覆盖三态与覆盖输入、显式 false/0、继承全局摘要、`insecureSkipVerify` 风险提示，随请求主保存并随 Example 恢复。全部新文案中英文成对、`--apix-*` Token、`styles.guard.test.ts` 守护通过。

## 18. V0.1-010 Auth 扩展与继承契约（IPC `"2"` / `formatVersion: 1` 不变）

- **边界**：新增 1 个错误码 `AUTH_REFRESH_FAILED`（`retryable=false`，固定消息 `OAuth2 token refresh failed`）与 6 个 Command；不新增 `ExecutionEvent` 类型、不新增 workspace 格式版本、不改写既有 bearer/basic/apiKey 语义。同步 Rust `contract.rs`/`contract/auth.rs`（`mod auth` 重导出）、`src/contract/generated.ts`、`src-tauri/src/{lib,auth_commands,core_commands,build}.rs`、`src-tauri/permissions/workspace.toml`、`src/contract/client.ts` 与契约/命令/前端测试。
- **新增 Command（6 个）**：

| Command | 参数 | 成功返回 | 关键错误 |
| --- | --- | --- | --- |
| `tree_auth_update` | `TreeAuthUpdateParams { collectionId, nodeKind: "collection"\|"folder", nodeId?: string\|null, authMode: "inherit"\|"none"\|"config", authRef?: string\|null, baseRevision?: string\|null }` | `WorkspaceOpenResponse` | `INVALID_INPUT`（collection 不允许 inherit、config 缺 ref、nodeKind/nodeId）、`AUTH_NOT_FOUND`、`FOLDER_NOT_FOUND`、`SAVE_CONFLICT`（`details.currentRevision`）、`WORKSPACE_LOCKED`、`STORAGE_ERROR` |
| `auth_oauth2_begin` | `AuthOAuth2Params { authId }` | `AuthOAuth2BeginResponse { authUrl, state, expiresAt: UtcTimestamp }` | `INVALID_INPUT`（非 authorizationCode/无效 id）、`AUTH_NOT_FOUND` |
| `auth_oauth2_complete` | `AuthOAuth2CompleteParams { authId, callbackUrl }` | `AuthListResponse` | `INVALID_INPUT`（回调格式/state/过期/单次使用）、`AUTH_REFRESH_FAILED`（授权被拒/Token endpoint 失败）、`SECRET_NOT_FOUND`、`KEYCHAIN_UNAVAILABLE` |
| `auth_oauth2_acquire` | `AuthOAuth2Params { authId }` | `AuthListResponse` | `INVALID_INPUT`（非 clientCredentials）、`AUTH_REFRESH_FAILED`、`SECRET_NOT_FOUND`、`KEYCHAIN_UNAVAILABLE` |
| `auth_oauth2_refresh` | `AuthOAuth2Params { authId }` | `AuthListResponse` | `INVALID_INPUT`（非 oauth2）、`SECRET_NOT_FOUND`（无 refresh token/secret）、`AUTH_REFRESH_FAILED` |
| `auth_oauth2_clear` | `AuthOAuth2Params { authId }` | `AuthListResponse` | `INVALID_INPUT`（非 oauth2）、`AUTH_NOT_FOUND`、`KEYCHAIN_UNAVAILABLE` |

- **新增/扩展 DTO（camelCase）**：
  - `AuthType` 扩展为 `"bearer" | "basic" | "apiKey" | "oauth2" | "jwtBearer"`；新增 `AuthMode = "inherit" | "none" | "config"`、`TreeAuthNodeKind = "collection" | "folder"`、`OAuth2GrantType = "authorizationCode" | "clientCredentials"`、`TokenEndpointAuthMethod = "none" | "clientSecretBasic" | "clientSecretPost"`。
  - `OAuth2Config { grantType, authorizationUrl: string|null, tokenUrl, clientId, scopes: string[], redirectUri: string|null, tokenEndpointAuthMethod, pkce: boolean, audience: string|null, extraParams: { [key: string]: string } }`；`JwtBearerConfig { algorithm: string, keyId: string|null, issuer: string|null, subject: string|null, audience: string|null, ttlSeconds: number, claims: { [key: string]: JsonValue } }`；生成 TS 含 `JsonValue` 递归联合类型。
  - `AuthOAuth2Status { accessTokenConfigured, refreshTokenConfigured, expiresAt: UtcTimestamp|null }`；`AuthConfig` 增加可选 `oauth2?`、`jwtBearer?`、`oauth2Status?`（既有字段保留）；`AuthCreateParams`/`AuthUpdateParams` 增加可选 `oauth2?`、`jwtBearer?`（缺省省略，`auth_update` 仍禁止改 `type`）。
  - `RequestDraft`/`RequestDefinition`/`SavedExampleRequest` 增加可选 `authMode?: AuthMode`；`CollectionSummary` 增加可选 `authMode?`/`authRef?`；`CollectionNode` 的 folder 变体增加可选 `authMode?`/`authRef?`。旧文件/旧 IPC 缺省保持旧语义（请求旧 `authRef` → config，否则 none）。
  - `RequestExecuteParams` 增加可选 `parentFolderId?: string | null`（Rust `serde(default, skip_serializing_if = "Option::is_none")`，缺省省略序列化为 `null` 语义；`IPC_CONTRACT_VERSION` 保持 `"2"`）。仅用于 `draft.id = null` 的待保存草稿：后端校验该 ID 为目标集合内真实文件夹，非法/不存在/跨集合/把请求当文件夹返回 `INVALID_INPUT`（`fieldErrors[].field = "parentFolderId"`）且零网络发送；`null`/缺省表示集合根。已保存请求忽略外部值，按持久化树位置解析文件夹链。
- **脱敏与错误**：新增 `AUTH_REFRESH_FAILED` 固定消息不含响应体/token/code/verifier；`auth_list` 只返回布尔状态与非敏感 `expiresAt`；`auth_set_secret` 校验 JWT 签名密钥 32..=4096 字节、public OAuth2 返回 `INVALID_INPUT`；OAuth2 Token 请求复用工作区网络设置（TLS/CA/insecureSkipVerify/proxy/noProxy，不写 Cookie Jar/历史，超时 ≤30s、响应 ≤64 KiB）；OAuth2 access token、refresh token、JWT 签名密钥与生成 JWT 均不进入 YAML/SQLite/Blob/日志/历史/事件/错误/Toast/导出/证据。有效认证 Header 冲突与既有契约一致：`INVALID_INPUT`，`fieldErrors[].field = "headers[i].value"`，`message = "Header conflicts with authentication"`。
- **前端 UI 契约**：`#auth-panel` 新增 OAuth2/JWT 创建与编辑、状态徽标（client secret/access/refresh/过期时间）、密钥设置/清除（密码框不回显）、授权 URL 复制 + 粘贴回调 URL 完成授权、获取/刷新/清除 Token、JWT 配置与签名密钥管理、`AUTH_REFRESH_FAILED` 本地化；请求标签栏认证控件改为三态（继承上级/无认证/认证配置）+ 配置选择 + 有效认证来源摘要（请求/文件夹/集合/无）+ 缺失配置/Header 冲突提示，旧请求默认显示无认证；集合/文件夹树菜单新增“认证…”对话框（集合 none/config、文件夹 inherit/none/config，缺失配置明确提示，乐观冲突保留选择并可重新加载）；Example 加载恢复原始 `authMode`/`authRef` 并按当前树解析。未保存新草稿的有效来源/缺失配置/Header 冲突按 `pendingPlacement.parentFolderId` 从目标文件夹向上构造最近优先链，与后端执行共用同一继承顺序；文件夹 `none` 显示“无认证”且不提示集合根冲突。发送时 `handleExecute` 固定启动时上下文，新草稿传 `collectionId` 与 `parentFolderId`（集合根传 `null`），已保存请求不携带 placement。新文案中英文成对、字段错误映射覆盖新校验/新错误码、`--apix-*` Token、`styles.guard.test.ts` 守护通过。

## 19. V0.1-011 导入导出契约（IPC `"2"` / `formatVersion: 1` 不变）

新增 4 个 Command 与 DTO；`contract:check` 校验 `src/contract/generated.ts`。未新增事件或 SQLite 表。

### 19.1 Commands

| Command | 输入 `params` | 返回 | 语义 |
| --- | --- | --- | --- |
| `import_plan_create` | `{ expectedKind?: "auto"\|"curl"\|"har"\|"postmanV21"\|"postmanV3"\|"openapi", displayName?: string, text?: string, files?: [{ path: string, content: string }] }` | `ImportPlanResponse` | 纯解析生成内存导入计划；**不写工作区任何文件**。`text` 与 `files` 二选一；路径只接受相对路径。 |
| `import_plan_discard` | `{ planId: string }` | `{ discarded: true }` | 释放内存计划（含已应用缓存）。未知 plan 返回 `IMPORT_PLAN_NOT_FOUND`，过期返回 `IMPORT_PLAN_EXPIRED`。 |
| `import_apply` | `{ planId, selectedItemIds: string[], collectionName: string, conflictPolicy: "skip"\|"keepBoth", variables?: KeyValue[] }` | `ImportApplyResponse` | 仅创建新集合；先校验选择/名称/变量/请求内容，再持锁原子落盘。同一 plan 成功应用一次，重试幂等返回同一 `collectionId`/请求 ID（忽略重试参数），不重复创建。 |
| `request_export_curl` | `{ requestId?: string, draft?: RequestDraft }`（二选一） | `{ curl, redactedFields, diagnostics, authNotExported }` | 导出已保存请求或当前草稿 cURL；不解析 Keychain 秘密、不写任意路径。 |

### 19.2 DTO 语义

- `ImportPlanResponse`：`planId, format, version, sourceName, collectionName, collectionNameExists, items[], collectionVariables[], variablesToConfirm[], mappingReport, conflicts[]`。
  - `ImportPlanItem`：`itemId, sourcePath, folderPath[], name, method, url`（脱敏预览 URL）, `selected, status: MappingCategory, diagnostics[]`。
  - `MappingCategory`：`complete | partial | unsupported | lostScript | unrecognizedAuth | variableToConfirm | sourceConflict | targetConstraint`。
  - `ImportMappingReportDto`：`summary` 含上述类别计数（及 `total`），`entries[]` 每项带 `category, sourcePath, message, preserved`。
  - `conflicts[]`：`itemId, sourcePath, sourceKind, sourceKey, existingRequestId, action`。
  - `variablesToConfirm[]`：`key, suggestedValue, sourcePath`；`collectionVariables` 为完整可编辑集合变量集合，`import_apply.variables` 可携带确认后的完整行（省略则沿用计划值）。
- `ImportApplyResponse`：`collectionId, collectionName, created[]`（`itemId, requestId, name, sourcePath`）, `skipped[]`（`itemId, sourcePath, reason, existingRequestId`）, `conflicts[]`, `mappingReport`, `workspace: WorkspaceOpenResponse`, `firstRequestId`。
- `RequestExportCurlResponse`：`curl`、`redactedFields[]`、`diagnostics[]`（同诊断 DTO）、`authNotExported`；认证配置存在时 `curl` 以 `# AUTH_NOT_EXPORTED` 注释说明且 `redactedFields`/诊断列出，不输出秘密。
- `RequestDefinition` 新增可选 `importSource?: { kind: ImportFormat, key: string }`；缺省省略保持旧线形状兼容。

### 19.3 错误码

| 错误码 | 场景 | 说明 |
| --- | --- | --- |
| `IMPORT_INVALID` | 输入为空/格式畸形、非法路径、重复路径、选择为空或未知、集合/变量/请求校验失败 | 消息与字段错误脱敏，不含来源原文或凭据 |
| `IMPORT_UNSUPPORTED` | 未识别/不支持格式与版本、Postman v3 YAML anchor/alias、OpenAPI 外部 `$ref` 或不支持特性 | 可继续用其他格式/文件重试 |
| `IMPORT_TOO_LARGE` | > 50 MiB、> 1000 文件、> 10000 条目/操作、OpenAPI `$ref` 深度 > 32、计划会话满 4 个 | 资源硬上限 |
| `IMPORT_PLAN_NOT_FOUND` | 未知/已丢弃 `planId` | 非重试 |
| `IMPORT_PLAN_EXPIRED` | 超过 30 分钟 TTL 或已失效 | 需重新解析预览 |
| `IMPORT_CONFLICT` | 新集合名称已存在且策略为 `skip`（`details.collectionName`） | 改名或选择 `keepBoth`；来源键冲突按策略 skip/keepBoth 处理 |
| `EXPORT_INVALID` | 缺少/同时提供 `requestId` 与 `draft`、已保存请求不存在或无效、草稿缺少 method/URL | 不写盘、不泄密 |

### 19.4 限制与安全

- 单次导入总量 ≤ 50 MiB、文件数 ≤ 1000、条目/操作 ≤ 10000；OpenAPI `$ref` 仅文档内 `#/...`、深度 ≤ 32 且环检测；OpenAPI 只支持本地 `.json`/`.yaml` 单文件，不抓取 URL，不解析 `http(s)`/`file` 外部引用。
- 计划会话最多 4 个、TTL 30 分钟；`workspace_open` 检测工作区 ID 变化后清空全部会话；进程退出自然失效。
- 预览/报告/导出不包含 Authorization、Proxy-Authorization、Cookie、Set-Cookie、Userinfo、`-u`/`--proxy-user`、Postman auth 秘密、敏感集合变量值或敏感 JSON/form 字段的明文；文件引用（cURL `@path`、Postman file/formdata、v3 examples/scripts）不读取本地文件、不执行脚本。

## 20. V0.2-001 S1a 常量导出（IPC `"2"` / Command 不变）

- 工作区只读加载/模型映射在 S1a 尚未接入任何 Command；`IPC_CONTRACT_VERSION` 保持 `"2"`，Command 数量、参数形状、DTO、事件与错误结构均不变。
- `generate-contract` 新增导出数值常量 `WORKSPACE_FORMAT_VERSION_V2 = 2`（`WORKSPACE_FORMAT_VERSION = 1` 仍为既有 v1 写入版本）；前端 `src/contract/client.ts` 同步重新导出。
- 新增错误码 `WORKSPACE_READ_ONLY`（`retryable=false`，固定消息 `Workspace formatVersion 1 is read-only; migrate to formatVersion 2 before writing`）与 `MIGRATION_CONFLICT`（`retryable=false`，固定消息 `Workspace migration plan has conflicts`）；均不进入 `generated.ts` 常量。
- 技术细节见 `docs/workspace-format.md` §19；六步迁移编排/备份/原子替换/回滚与 Command 接入归 S1b 及后续批次。

## 21. V0.2-001 S1b 迁移编排（无 IPC 变化）

- 六步迁移编排/崩溃恢复/离线回滚为纯 Rust 入口 `apix_adapters::workspace::v2::{migrate_workspace_v1_to_v2, resume_migration, rollback_migration}`，未接入 Tauri Command；`IPC_CONTRACT_VERSION` 保持 `"2"`，Command 数量/参数/DTO/事件/错误结构均不变。
- `ensure_writable()` 对 `formatVersion: 2` 工作区返回 `Ok`；单文件 v2 写入留 S2。技术细节见 `docs/workspace-format.md` §20。

## 22. V0.2-001 S3 Endpoint Command 接线与只读树展示（IPC `"2"` / 新增可选字段）

- `IPC_CONTRACT_VERSION` 保持 `"2"`；`workspace_open` 响应新增可选字段 `endpointTrees?: EndpointTreeSummary[]`：仅 `formatVersion: 2` 工作区返回（无端点树时为 `[]`），v1 响应通过 `skip_serializing_if = "Option::is_none"` 完全省略该键；`formatVersion` 字段既有不变。
- 新增 7 个 Command（`stringify!`/`generate_handler!`/`build.rs` AppManifest/`permissions/workspace.toml` 同步，`src/contract/client.ts` 对应方法）：`endpoint_list`、`endpoint_load`、`endpoint_create`、`endpoint_update`、`endpoint_delete`、`endpoint_folder_create`、`endpoint_folder_update`；全部经 `Application` 的 `EndpointWorkspacePort`（适配器实现见 `crates/apix-adapters/src/workspace/v2/endpoint_port.rs`）调用 S2 `V2Workspace` endpoint store，Command 不直接打开 `V2Workspace`。
- DTO（`crates/apix-core/src/contract/endpoint*.rs` 与生成 `src/contract/generated.ts`）：`EndpointTreeSummary`/`EndpointTreeNodeSummary`、`EndpointListParams`/`EndpointListResponse`（含 `collectionId`/`treeRevision`/`endpoints`）、`EndpointSummary`、`EndpointLoadParams`/`EndpointLoadResponse`（`endpoint` + `effective`）、`EndpointDto`/`EndpointDraftDto`/`EndpointOperationDto`/`EndpointHttpExtensionDto`/`EndpointAuthEnvelopeDto`/`EndpointScriptsDto`/`EndpointExecutionDto`/`EndpointMetadataDto`/`EndpointUpdatedBy`/`ProtocolType`）、`EndpointCreateParams`/`EndpointUpdateParams`/`EndpointDeleteParams`/`EndpointFolderCreateParams`/`EndpointFolderUpdateParams`、`EndpointFolderDto`/`EndpointNodeDto`、三态覆盖 `EndpointVariablesOverride`/`EndpointScriptSlotOverride`/`EndpointScriptsOverride`/`EndpointNetworkOverride`/`EndpointTimeoutOverride`（`{mode:"inherit"}`/`{mode:"clear"}`/`{mode:"set", value}`）、`EffectiveEndpointDto`/`EffectiveEndpointAuthDto`/`EffectiveEndpointAuthSource`。`timeoutMs` 仍为 `DecimalU64` 十进制字符串；未知字段由 Rust 严格拒绝。
- 错误码：`ENDPOINT_NOT_FOUND`、`ENDPOINT_FOLDER_NOT_FOUND` 进入生成常量 `ENDPOINT_NOT_FOUND_ERROR_CODE` / `ENDPOINT_FOLDER_NOT_FOUND_ERROR_CODE`（`src/contract/generated.ts`）；`SAVE_CONFLICT`（`details.currentRevision`）、`WORKSPACE_READ_ONLY`、`WORKSPACE_LOCKED`、`STORAGE_ERROR`、`INVALID_INPUT` 沿用既有形状。
- 前端：侧栏在 `endpointTrees` 存在时渲染 Folder + Endpoint 混合树行（`endpoint-folder:<id>` / `endpoint:<id>` 键），点击端点复用既有 `RequestTabs` 打开只读标签并渲染 `EndpointPlaceholder`（name/method/path/protocol/有效 auth 摘要，右上角“v2 端点”，无编辑控件）；auth 摘要复用 `authModel.resolveEffectiveAuth`，入参由 Endpoint `operation.auth` 与 `EffectiveEndpoint.auth` 拼接；v1 工作区因 `endpointTrees === undefined` 不渲染任何端点节点。步骤与证据见 `docs/reviews/V0.2-001-S3-summary.md` 与 `docs/reviews/evidence/V0.2-001-S3-*`。

## 23. V0.2-002 S2 DataModel / ResponseMap Command 与只读展示（IPC `"2"`）

- `IPC_CONTRACT_VERSION` 保持 `"2"`；`workspace_open` 形状不变。新增 9 个 Command（`stringify!`/`generate_handler!`/`build.rs`/`permissions/workspace.toml`/`src/contract/client.ts` 同步）：`datamodel_list`、`datamodel_load`、`datamodel_create`、`datamodel_update`、`datamodel_delete`、`response_map_load`、`response_map_create`、`response_map_update`、`response_map_delete`。全部经 `Application` 的 `DataModelWorkspacePort`（适配器 `crates/apix-adapters/src/workspace/v2/datamodel_port.rs`）调用 S1 `V2Workspace` store。
- 参数：`datamodel_list({ collectionId })`；`datamodel_load({ datamodelId })` 按工作区定位、允许跨集合；`datamodel_create({ collectionId, draft })`；`datamodel_update({ datamodel, baseRevision })`；`datamodel_delete({ datamodelId, baseRevision })`；ResponseMap 命令均带 `collectionId`，load/create/delete 另带 `endpointId`。Schema 线上形状为 JSON Schema 对象（与 §22 落盘一致），由 S1 `schema_from_value`/`schema_to_value` 转换，不暴露内部 tagged enum。
- 错误码：`DATAMODEL_NOT_FOUND`、`RESPONSE_MAP_NOT_FOUND` 进入生成常量；`SAVE_CONFLICT`（`details.currentRevision`）、`WORKSPACE_READ_ONLY`、`STORAGE_ERROR`、`INVALID_INPUT`、`WORKSPACE_LOCKED` 沿用既有形状。v1：`datamodel_list` 返回空列表，写命令 `WORKSPACE_READ_ONLY`。
- 前端本批只读：v2 集合下列出 DataModel，点击打开只读详情（name、schema 对象、examples、`$ref` 目标 id）；Endpoint 只读占位展示已绑定 ResponseMap 的状态码与 body `$ref`。不改 Endpoint 编辑器，不提供前端写入口。

## 24. V0.2-002 S5 响应实例校验 Command（IPC `"2"`）

- `IPC_CONTRACT_VERSION` 保持 `"2"`；`workspace_open` 与既有 9 个 DataModel/ResponseMap Command 形状不变。新增 1 个只读 Command `response_map_validate`（`stringify!`/`generate_handler!`/`build.rs`/`permissions/workspace.toml`/`src/contract/client.ts` 同步，`lib.rs` 行数不增长）；全部经 `Application` 的 `DataModelWorkspacePort` 转发到 `V2Workspace` read-only 实例校验，不写 YAML、历史或文件。
- 参数：`response_map_validate({ collectionId, endpointId, statusCode, headersJson, bodyJson })`。`statusCode` 为 1–599 整数；`headersJson` 为空文本时按 `{}`，否则必须是 JSON 对象文本；`bodyJson` 为任意合法 JSON 文本。
- 返回 `ResponseMapValidateResponse`：`{ passed, statusCode, matchedEntryIndex?: number, issues: ResponseValidationIssueDto[] }`，其中 `ResponseValidationIssueDto = { target: "status" | "headers" | "body" | "contract", path, message }`。字段路径口径如 `statusCode`、`headers.x-request-id`、`body.user.email`、`body.items[0].id`；无匹配 Entry 时 `target="status"`、`path="statusCode"` 且 `matchedEntryIndex` 省略。
- 语义：按状态码命中唯一 Entry；`headersSchema`/`bodySchema` 为无契约（省略、`null`、`{"type":"null"}`）时跳过该侧实例校验；复用 S1 Schema 子集与 `$ref` 解析，`pattern` 对实例字符串匹配；`additionalProperties:false` 额外字段失败、`true` 放行；非法 JSON、无匹配状态码、契约解析失败均返回 `passed:false` 结构化失败。v1 返回 `WORKSPACE_READ_ONLY`；未绑定返回 `RESPONSE_MAP_NOT_FOUND`；工作区损坏/悬空或循环 `$ref` 沿用 `STORAGE_ERROR`。
- 前端：校验面板位于 Endpoint 只读占位 ResponseMap 区的 `ready` 分支；未绑定/编辑模式无入口；ResponseMap 草稿 dirty 时禁用并清空上次结果，保存/删除后按 revision 重置；只展示通过/失败与字段错误，不新增写入口。详见 `docs/reviews/V0.2-002-S5-summary.md` 与 `docs/reviews/evidence/V0.2-002-S5-*`。
